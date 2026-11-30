use crate::meeting_audio::{compute_rms, now_epoch_secs_i64, SAMPLE_RATE_HZ};
use crate::meeting_commands::SubmitTurnPayload;
use crate::meeting_session::{DetectorSnapshot, MeetingServiceState};
use founderos_domain::{MeetingSegment, SpeakerChannel};
use founderos_pipeline::meeting_claims::{bind_deictic_keyframes, has_deictic_cue, verify_claim_against_vault};
use founderos_pipeline::meeting_questions::silent_ear_recall;
use founderos_pipeline::meeting_subtext::{analyze_turn_advisory, check_monologue_nudge};
use founderos_pipeline::HybridRetriever;
use founderos_runtime::{LocalSttAdapter, SttEngineKind, SttProvider};
use founderos_storage::SqliteStorage;
use std::io::Read;
use std::process::{Command, Stdio};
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
            if !self.active {
                self.active = true;
                self.start_sec = self.elapsed_sec;
            }
            self.silent_chunks = 0;
            self.buf.extend_from_slice(samples);
        } else if self.active {
            self.silent_chunks += 1;
            self.buf.extend_from_slice(samples);
        }
        self.elapsed_sec += dur;
        let max_len = SAMPLE_RATE_HZ * 10;
        if self.active && (self.silent_chunks >= 3 || self.buf.len() >= max_len) {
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
    app: &tauri::AppHandle,
    state: &Arc<MeetingServiceState>,
    storage: &SqliteStorage,
    retriever: &Arc<HybridRetriever>,
    payload: SubmitTurnPayload,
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

fn spawn_ffmpeg_mic_pcm() -> Option<std::process::Child> {
    let mut cmd = Command::new("ffmpeg");
    #[cfg(target_os = "windows")]
    cmd.args(["-f", "dshow", "-i", "audio=default"]);
    #[cfg(target_os = "macos")]
    cmd.args(["-f", "avfoundation", "-i", ":0"]);
    #[cfg(target_os = "linux")]
    cmd.args(["-f", "pulse", "-i", "default"]);
    cmd.args(["-ac", "1", "-ar", "16000", "-f", "s16le", "-loglevel", "error", "pipe:1"])
        .stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.spawn().ok()
}

pub fn spawn_live_stt_worker(app: tauri::AppHandle) {
    let adapter = LocalSttAdapter::new(crate::paths::get_models_dir());
    if adapter.status(None).active_engine == SttEngineKind::Unavailable {
        return;
    }
    let Some(mut child) = spawn_ffmpeg_mic_pcm() else { return; };
    let Some(mut stdout) = child.stdout.take() else { let _ = child.kill(); return; };
    let state = app.state::<Arc<MeetingServiceState>>().inner().clone();
    let storage = app.state::<SqliteStorage>().inner().clone();
    let retriever = app.state::<Arc<HybridRetriever>>().inner().clone();

    tauri::async_runtime::spawn(async move {
        let mut vad = VadUtteranceChunker::default();
        let mut raw = vec![0u8; SAMPLE_RATE_HZ]; // 0.5s of i16 mono
        while state.audio.is_capturing.load(Ordering::Relaxed) {
            let Ok(n) = tokio::task::block_in_place(|| stdout.read(&mut raw)) else { break };
            if n < 2 { break; }
            let samples: Vec<i16> = raw[..n - (n % 2)].as_chunks::<2>().0.iter().copied().map(i16::from_le_bytes).collect();
            let _ = state.audio.record_probe_chunk(&samples, &[], None);
            if let Some((start_sec, end_sec, pcm, _rms)) = vad.push_frame(&samples) {
                if let Ok(text) = adapter.transcribe_pcm_i16(&pcm, SAMPLE_RATE_HZ as u32, None).await {
                    if !text.trim().is_empty() {
                        let _ = process_meeting_turn(&app, &state, &storage, &retriever, SubmitTurnPayload {
                            speaker_channel: SpeakerChannel::You, speaker_label: "You".into(),
                            start_sec, end_sec, transcript: text,
                            turn_latency_ms: None, rms_energy_ratio: None, keyframe_path: None,
                        }).await;
                    }
                }
            }
        }
        let _ = child.kill();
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
