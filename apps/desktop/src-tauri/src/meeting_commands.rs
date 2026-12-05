use crate::meeting_audio::now_epoch_secs_i64;
use crate::meeting_native::apply_screen_share_stealth;
use crate::meeting_session::{begin_recording_in_core, DetectorPhase, DetectorSnapshot, MeetingServiceState};
use crate::meeting_stt_worker::{process_meeting_turn, spawn_live_stt_worker};
use nodra_domain::{
    ActionProofBundle, CommitmentStatus, MeetingDossier, MeetingPlatform, MeetingStatus,
    MeetingSummaryRow, SpeakerChannel,
};
use nodra_pipeline::meeting_compiler::{compile_meeting_dossier, CompileDossierInput};
use nodra_pipeline::HybridRetriever;
use nodra_storage::meeting_store::FinalizeMeetingInput;
use nodra_storage::{MmapVectorStore, SqliteStorage};
use serde::Deserialize;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{Emitter, Manager};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitTurnPayload {
    pub speaker_channel: SpeakerChannel,
    pub speaker_label: String,
    pub start_sec: f64,
    pub end_sec: f64,
    pub transcript: String,
    pub turn_latency_ms: Option<u32>,
    pub rms_energy_ratio: Option<f32>,
    pub keyframe_path: Option<String>,
}

#[tauri::command]
pub fn get_meeting_detector_status(state: tauri::State<'_, Arc<MeetingServiceState>>) -> DetectorSnapshot {
    let pre = state.audio.pre_roll.lock().map(|b| b.buffered_seconds()).unwrap_or(0.0);
    let now = now_epoch_secs_i64();
    state.core.lock().map(|c| c.snapshot(now, pre)).unwrap_or(DetectorSnapshot {
        phase: DetectorPhase::Idle, platform: None, title: None, pre_roll_secs: 0.0,
        brain_load: None, active_meeting_id: None, elapsed_secs: 0.0, monologue_nudge: None,
        live_recall: None, live_contradictions: Vec::new(), wrapup_rescue: Vec::new(), stealth_enabled: true, stt_warning: None,
    })
}

#[tauri::command]
pub fn start_meeting_recording(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<MeetingServiceState>>,
    storage: tauri::State<'_, SqliteStorage>,
    platform: Option<MeetingPlatform>,
    title: Option<String>,
) -> Result<DetectorSnapshot, String> {
    let now = now_epoch_secs_i64();
    let (pre_pcm, snap) = {
        let mut core = state.core.lock().map_err(|_| "Detector lock poisoned".to_string())?;
        let (_, pre_pcm) = begin_recording_in_core(&mut core, &storage, &state.audio, platform, title, now)?;
        (pre_pcm, core.snapshot(now, 0.0))
    };
    spawn_live_stt_worker(app.clone(), pre_pcm);
    crate::meeting_popup::sync_meeting_popup(&app, &snap);
    let _ = app.emit("meeting-detector-updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn pause_meeting_recording(app: tauri::AppHandle, state: tauri::State<'_, Arc<MeetingServiceState>>) -> Result<DetectorSnapshot, String> {
    state.audio.is_paused.store(true, Ordering::SeqCst);
    let now = now_epoch_secs_i64();
    let snap = {
        let mut core = state.core.lock().map_err(|_| "Detector lock poisoned".to_string())?;
        if core.phase == DetectorPhase::Recording { core.phase = DetectorPhase::Paused; }
        core.snapshot(now, 0.0)
    };
    crate::meeting_popup::sync_meeting_popup(&app, &snap);
    let _ = app.emit("meeting-detector-updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn resume_meeting_recording(app: tauri::AppHandle, state: tauri::State<'_, Arc<MeetingServiceState>>) -> Result<DetectorSnapshot, String> {
    state.audio.is_paused.store(false, Ordering::SeqCst);
    let now = now_epoch_secs_i64();
    let snap = {
        let mut core = state.core.lock().map_err(|_| "Detector lock poisoned".to_string())?;
        if core.phase == DetectorPhase::Paused { core.phase = DetectorPhase::Recording; }
        core.snapshot(now, 0.0)
    };
    crate::meeting_popup::sync_meeting_popup(&app, &snap);
    let _ = app.emit("meeting-detector-updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn dismiss_meeting_prompt(app: tauri::AppHandle, state: tauri::State<'_, Arc<MeetingServiceState>>) -> Result<DetectorSnapshot, String> {
    if let Ok(mut buf) = state.audio.pre_roll.lock() { buf.zeroize_wipe(); }
    state.audio.is_preroll_capturing.store(false, Ordering::SeqCst);
    state.audio.is_paused.store(false, Ordering::SeqCst);
    state.audio.is_capturing.store(false, Ordering::SeqCst);
    let now = now_epoch_secs_i64();
    let snap = {
        let mut core = state.core.lock().map_err(|_| "Detector lock poisoned".to_string())?;
        core.phase = DetectorPhase::Cooldown;
        core.brain_load = None;
        core.snapshot(now, 0.0)
    };
    crate::meeting_popup::sync_meeting_popup(&app, &snap);
    let _ = app.emit("meeting-detector-updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn submit_meeting_turn(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<MeetingServiceState>>,
    storage: tauri::State<'_, SqliteStorage>,
    retriever: tauri::State<'_, Arc<HybridRetriever>>,
    payload: SubmitTurnPayload,
) -> Result<DetectorSnapshot, String> {
    process_meeting_turn(&app, state.inner(), storage.inner(), retriever.inner(), payload).await
}

#[tauri::command]
pub async fn incinerate_last_minute(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<MeetingServiceState>>,
    storage: tauri::State<'_, SqliteStorage>,
    vector_repo: tauri::State<'_, Arc<MmapVectorStore>>,
) -> Result<usize, String> {
    state.audio.incinerate_tail_seconds_safe(60);
    let (meeting_id, now_sec) = {
        let mut core = state.core.lock().map_err(|_| "Detector lock poisoned".to_string())?;
        let s = core.session.as_mut().ok_or_else(|| "No active meeting session".to_string())?;
        let max_end = s.segments.iter().map(|seg| seg.end_sec).fold(0.0f64, f64::max);
        s.segments.retain(|seg| seg.end_sec < (max_end - 60.0).max(0.0));
        (s.meeting_id, max_end)
    };
    let removed = storage.incinerate_meeting_window(meeting_id, (now_sec - 60.0).max(0.0), now_sec).map_err(|e| e.to_string())?;
    let u64_ids: Vec<u64> = removed.iter().map(nodra_storage::chunk_uuid_to_u64).collect();
    if !u64_ids.is_empty() { let _ = vector_repo.remove_vector_ids(&u64_ids); }
    let snap = get_meeting_detector_status(state);
    let _ = app.emit("meeting-detector-updated", &snap);
    Ok(removed.len())
}

#[tauri::command]
pub async fn stop_meeting_recording(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<MeetingServiceState>>,
    storage: tauri::State<'_, SqliteStorage>,
    retriever: tauri::State<'_, Arc<HybridRetriever>>,
) -> Result<MeetingDossier, String> {
    state.audio.is_paused.store(false, Ordering::SeqCst);
    state.audio.is_capturing.store(false, Ordering::SeqCst);
    if let Ok(mut buf) = state.audio.pre_roll.lock() { buf.zeroize_wipe(); }
    let (meeting_id, title, segments, contradictions, unresolved) = {
        let mut core = state.core.lock().map_err(|_| "Detector lock poisoned".to_string())?;
        core.phase = DetectorPhase::Finalizing;
        let s = core.session.take().ok_or_else(|| "No active meeting session".to_string())?;
        (s.meeting_id, s.title, s.segments, s.contradictions, s.question_tracker.unresolved_items())
    };
    let now = now_epoch_secs_i64();
    let compiled = compile_meeting_dossier(&retriever, &storage, CompileDossierInput {
        meeting_id, title: &title, segments: &segments, contradictions: &contradictions, unresolved_questions: &unresolved, now_epoch: now,
    }).await;
    storage.upsert_meeting_commitments(&compiled.commitments).map_err(|e| e.to_string())?;
    storage.finalize_meeting(FinalizeMeetingInput {
        meeting_id, ended_at: now, status: MeetingStatus::Completed, private_md: &compiled.private_dossier_md,
        external_md: &compiled.external_recap_md, contradictions: &contradictions, unresolved: &unresolved,
    }).map_err(|e| e.to_string())?;
    if let Ok(mut core) = state.core.lock() { core.phase = DetectorPhase::Cooldown; core.brain_load = None; }
    let snap = get_meeting_detector_status(state);
    crate::meeting_popup::sync_meeting_popup(&app, &snap);
    let _ = app.emit("meeting-detector-updated", &snap);
    storage.get_meeting_dossier(meeting_id).map_err(|e| e.to_string())?.ok_or_else(|| "Missing compiled dossier".to_string())
}

#[tauri::command]
pub fn open_meeting_copilot(app: tauri::AppHandle) {
    crate::tray::show_main_window(&app);
    let _ = app.emit("nodra:navigate-tab", "meetings");
}

#[tauri::command]
pub fn list_meetings(storage: tauri::State<'_, SqliteStorage>) -> Result<Vec<MeetingSummaryRow>, String> {
    storage.list_meetings(50).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_meeting_dossier(storage: tauri::State<'_, SqliteStorage>, meeting_id: Uuid) -> Result<Option<MeetingDossier>, String> {
    storage.get_meeting_dossier(meeting_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_open_commitments(storage: tauri::State<'_, SqliteStorage>) -> Result<Vec<ActionProofBundle>, String> {
    storage.list_open_commitments(64).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn resolve_commitment(storage: tauri::State<'_, SqliteStorage>, commitment_id: Uuid, status: CommitmentStatus) -> Result<bool, String> {
    storage.resolve_commitment_status(commitment_id, status).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_meeting_stealth(app: tauri::AppHandle, state: tauri::State<'_, Arc<MeetingServiceState>>, enabled: bool) -> bool {
    if let Ok(mut core) = state.core.lock() { core.stealth_enabled = enabled; }
    for label in ["main", "hud", "meeting-popup"] {
        if let Some(win) = app.get_webview_window(label) { let _ = apply_screen_share_stealth(&win, enabled); }
    }
    enabled
}
