use crate::meeting_audio::{compute_rms, now_epoch_secs_i64, SAMPLE_RATE_HZ};
use crate::meeting_commands::SubmitTurnPayload;
use crate::meeting_session::{DetectorSnapshot, MeetingServiceState};
use nodra_domain::{MeetingSegment, SpeakerChannel};
use nodra_pipeline::meeting_claims::{bind_deictic_keyframes, has_deictic_cue, verify_claim_against_vault};
use nodra_pipeline::meeting_questions::silent_ear_recall;
use nodra_pipeline::meeting_subtext::{analyze_turn_advisory, check_monologue_nudge};
use nodra_pipeline::HybridRetriever;
use nodra_runtime::{LocalSttAdapter, SttEngineKind, SttProvider};
use nodra_storage::SqliteStorage;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{Emitter, Manager};
use uuid::Uuid;

pub struct VadUtteranceChunker {
    buf: Vec<i16>,
    active: bool,
    silent_chunks: usize,
    start_sec: f64,
    elapsed_sec: f64,
}

impl Default for VadUtteranceChunker {
    fn default() -> Self {
        Self { buf: Vec::new(), active: false, silent_chunks: 0, start_sec: 0.0, elapsed_sec: 0.0 }
    }
}

impl VadUtteranceChunker {
    pub fn push_frame(&mut self, samples: &[i16]) -> Option<(f64, f64, Vec<i16>, f32)> {
        let dur = samples.len() as f64 / SAMPLE_RATE_HZ as f64;
        let rms = compute_rms(samples);
        if rms >= 0.015 {
            if !self.active { self.active = true; self.start_sec = self.elapsed_sec; }
            self.silent_chunks = 0;
            self.buf.extend_from_slice(samples);
        } else if self.active {
            self.silent_chunks += 1;
            self.buf.extend_from_slice(samples);
        }
        self.elapsed_sec += dur;
        if self.active && (self.silent_chunks >= 3 || self.buf.len() >= SAMPLE_RATE_HZ * 10) {
            let pcm = std::mem::take(&mut self.buf);
            self.active = false;
            self.silent_chunks = 0;
            let avg_rms = compute_rms(&pcm);
            return Some((self.start_sec, self.elapsed_sec, pcm, avg_rms));
        }
        None
    }
}

pub async fn process_meeting_turn(
    app: &tauri::AppHandle, state: &Arc<MeetingServiceState>, storage: &SqliteStorage,
    retriever: &Arc<HybridRetriever>, payload: SubmitTurnPayload,
) -> Result<DetectorSnapshot, String> {
    let (meeting_id, asset_id, chunk_index) = {
        let core = state.core.lock().map_err(|_| "Detector lock poisoned".to_string())?;
        let s = core.session.as_ref().ok_or_else(|| "No active meeting session".to_string())?;
        (s.meeting_id, s.asset_id, s.chunk_index)
    };
    let is_them = payload.speaker_channel == SpeakerChannel::Them;
    let advisory = is_them.then(|| analyze_turn_advisory(payload.turn_latency_ms, payload.rms_energy_ratio, &payload.transcript)).flatten();
    let recall = if is_them { silent_ear_recall(retriever, &payload.transcript).await } else { None };
    let contradiction = verify_claim_against_vault(retriever, &payload.transcript, Some(asset_id)).await;

    let mut seg = MeetingSegment {
        id: Uuid::new_v4(), meeting_id, chunk_id: Uuid::new_v4(),
        speaker_channel: payload.speaker_channel, speaker_label: payload.speaker_label,
        start_sec: payload.start_sec, end_sec: payload.end_sec, transcript: payload.transcript.clone(),
        turn_latency_ms: payload.turn_latency_ms, rms_energy_ratio: payload.rms_energy_ratio,
        advisory, keyframe_path: payload.keyframe_path.clone(),
    };
    if let Some(ref kf) = payload.keyframe_path {
        bind_deictic_keyframes(std::slice::from_mut(&mut seg), &[(payload.start_sec, kf.clone())]);
    } else if has_deictic_cue(&payload.transcript) {
        seg.keyframe_path = Some(format!("deictic://window/{:.1}", payload.start_sec));
    }
    storage.append_meeting_segment(asset_id, &seg, chunk_index).map_err(|e| e.to_string())?;

    let now = now_epoch_secs_i64();
    let snap = {
        let mut core = state.core.lock().map_err(|_| "Detector lock poisoned".to_string())?;
        if let Some(ref mut s) = core.session {
            s.chunk_index += 1;
            if !is_them {
                s.continuous_you_secs += (payload.end_sec - payload.start_sec).max(0.0);
                s.monologue_nudge = check_monologue_nudge(s.continuous_you_secs);
                s.question_tracker.track_local_question(payload.start_sec, &payload.transcript);
            } else {
                s.continuous_you_secs = 0.0;
                s.monologue_nudge = None;
                s.question_tracker.observe_remote_response(&payload.transcript);
            }
            let rescue = s.question_tracker.check_wrapup_rescue(&payload.transcript, ((now % 3600) / 60) as u32);
            if !rescue.is_empty() { s.wrapup_rescue = rescue; }
            if let Some(r) = recall { s.latest_recall = Some(r); }
            if let Some(c) = contradiction { s.contradictions.push(c); }
            s.segments.push(seg);
        }
        core.snapshot(now, 0.0)
    };
    let _ = app.emit("meeting-detector-updated", &snap);
    Ok(snap)
}

struct SttWorkerCtx {
    app: tauri::AppHandle,
    state: Arc<MeetingServiceState>,
    storage: SqliteStorage,
    retriever: Arc<HybridRetriever>,
    adapter: LocalSttAdapter,
}

async fn flush_vad_segments(
    ctx: &SttWorkerCtx,
    vad: &mut VadUtteranceChunker,
    samples: &[i16],
    channel: SpeakerChannel,
    ratio: Option<f32>,
) {
    for chunk in samples.chunks(SAMPLE_RATE_HZ / 2) {
        if let Some((start_sec, end_sec, pcm, _)) = vad.push_frame(chunk) {
            if let Ok(text) = ctx.adapter.transcribe_pcm_i16(&pcm, SAMPLE_RATE_HZ as u32, None).await {
                if !text.trim().is_empty() {
                    let label = if channel == SpeakerChannel::You { "You" } else { "Counterparty" }.to_string();
                    let _ = process_meeting_turn(&ctx.app, &ctx.state, &ctx.storage, &ctx.retriever, SubmitTurnPayload {
                        speaker_channel: channel, speaker_label: label, start_sec, end_sec, transcript: text,
                        turn_latency_ms: None, rms_energy_ratio: ratio, keyframe_path: None,
                    }).await;
                }
            }
        }
    }
}

pub fn spawn_live_stt_worker(app: tauri::AppHandle, pre_roll: crate::meeting_session::PreRollPcm) {
    let adapter = LocalSttAdapter::new(crate::paths::get_models_dir());
    let status = adapter.status(None);
    let state = app.state::<Arc<MeetingServiceState>>().inner().clone();
    if status.active_engine == SttEngineKind::Unavailable {
        let msg = status.reason.unwrap_or_else(|| "Speech engine unavailable.".into());
        crate::app_logger::log_event("WARN", "meetings", &msg);
        if let Ok(mut core) = state.core.lock() {
            if let Some(ref mut s) = core.session { s.stt_warning = Some(msg); }
            let snap = core.snapshot(now_epoch_secs_i64(), 0.0);
            drop(core);
            let _ = app.emit("meeting-detector-updated", &snap);
        }
        return;
    }
    let ctx = SttWorkerCtx {
        storage: app.state::<SqliteStorage>().inner().clone(),
        retriever: app.state::<Arc<HybridRetriever>>().inner().clone(),
        app,
        state: state.clone(),
        adapter,
    };
    tauri::async_runtime::spawn(async move {
        let (mut vad_you, mut vad_them) = (VadUtteranceChunker::default(), VadUtteranceChunker::default());
        flush_vad_segments(&ctx, &mut vad_you, &pre_roll.0, SpeakerChannel::You, None).await;
        flush_vad_segments(&ctx, &mut vad_them, &pre_roll.1, SpeakerChannel::Them, None).await;
        let mut rx = crate::meeting_capture::spawn_capture_stream(state.clone());
        while state.audio.is_capturing.load(Ordering::Relaxed) {
            let Some((ch0, ch1)) = rx.recv().await else { break };
            if state.audio.is_paused.load(Ordering::Relaxed) {
                continue;
            }
            let metrics = state.audio.record_probe_chunk(&ch0, &ch1, None);
            flush_vad_segments(&ctx, &mut vad_you, &ch0, SpeakerChannel::You, None).await;
            flush_vad_segments(&ctx, &mut vad_them, &ch1, SpeakerChannel::Them, metrics.ch1_energy_ratio).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vad_chunker_flushes_speech_segment_after_silence_tail() {
        let mut vad = VadUtteranceChunker::default();
        let speech = vec![4000i16; SAMPLE_RATE_HZ / 2];
        let silence = vec![0i16; SAMPLE_RATE_HZ / 2];
        assert!(vad.push_frame(&speech).is_none());
        assert!(vad.push_frame(&silence).is_none());
        assert!(vad.push_frame(&silence).is_none());
        let (s, e, pcm, rms) = vad.push_frame(&silence).expect("expected VAD flush");
        assert!(e > s && !pcm.is_empty() && rms > 0.0);
    }
}
