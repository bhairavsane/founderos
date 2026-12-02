use crate::meeting_audio::now_epoch_secs_i64;
use crate::meeting_native::{probe_active_meeting_windows, DetectedWindowSignal};
use crate::meeting_session::{DetectorCore, DetectorPhase, DetectorSnapshot, MeetingServiceState};
use founderos_storage::SqliteStorage;
use std::sync::Arc;
use std::time::Duration;
use tauri::{Emitter, Manager};

impl DetectorCore {
    pub fn tick(&mut self, signals: &[DetectedWindowSignal], now_epoch: i64, storage: &SqliteStorage) -> bool {
        let active_sig = signals.iter().find(|s| s.mic_active).cloned();
        let prev_phase = self.phase;
        match self.phase {
            DetectorPhase::Idle => {
                if let Some(sig) = active_sig {
                    self.phase = DetectorPhase::Candidate;
                    self.candidate_since = Some(now_epoch);
                    self.signal = Some(sig);
                }
            }
            DetectorPhase::Candidate => {
                if let Some(sig) = active_sig {
                    self.signal = Some(sig.clone());
                    if now_epoch.saturating_sub(self.candidate_since.unwrap_or(now_epoch)) >= 2 {
                        self.phase = DetectorPhase::PreRollPrompt;
                        self.brain_load = storage.build_precall_brain_load(&sig.title, now_epoch).ok();
                    }
                } else {
                    self.phase = DetectorPhase::Idle;
                    self.candidate_since = None;
                    self.signal = None;
                }
            }
            DetectorPhase::PreRollPrompt => {
                if active_sig.is_none() {
                    self.phase = DetectorPhase::Idle;
                    self.signal = None;
                    self.brain_load = None;
                }
            }
            DetectorPhase::Recording => {
                if active_sig.is_some() {
                    self.missing_since = None;
                } else if self.missing_since.is_none() {
                    self.missing_since = Some(now_epoch);
                }
            }
            DetectorPhase::Cooldown => {
                if active_sig.is_none() {
                    self.phase = DetectorPhase::Idle;
                    self.signal = None;
                }
            }
            DetectorPhase::Finalizing => {}
        }
        self.phase != prev_phase
    }

    pub fn snapshot(&self, now_epoch: i64, pre_roll_secs: f64) -> DetectorSnapshot {
        let (active_meeting_id, elapsed_secs, monologue_nudge, live_recall, live_contradictions, wrapup_rescue) =
            if let Some(ref s) = self.session {
                (
                    Some(s.meeting_id),
                    now_epoch.saturating_sub(s.started_at).max(0) as f64,
                    s.monologue_nudge.clone(),
                    s.latest_recall.clone(),
                    s.contradictions.clone(),
                    s.wrapup_rescue.clone(),
                )
            } else {
                (None, 0.0, None, None, Vec::new(), Vec::new())
            };
        DetectorSnapshot {
            phase: self.phase,
            platform: self.session.as_ref().map(|s| s.platform).or_else(|| self.signal.as_ref().map(|s| s.platform)),
            title: self.session.as_ref().map(|s| s.title.clone()).or_else(|| self.signal.as_ref().map(|s| s.title.clone())),
            pre_roll_secs,
            brain_load: self.brain_load.clone(),
            active_meeting_id,
            elapsed_secs,
            monologue_nudge,
            live_recall,
            live_contradictions,
            wrapup_rescue,
            stealth_enabled: self.stealth_enabled,
        }
    }
}

pub fn spawn_meeting_detector_loop(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let state = app.state::<Arc<MeetingServiceState>>();
            let storage = app.state::<SqliteStorage>();
            let signals = tokio::task::spawn_blocking(probe_active_meeting_windows).await.unwrap_or_default();
            let now = now_epoch_secs_i64();
            let (changed, snap) = {
                let Ok(mut core) = state.core.lock() else { continue };
                let changed = core.tick(&signals, now, &storage);
                let pre = state.audio.pre_roll.lock().map(|b| b.buffered_seconds()).unwrap_or(0.0);
                (changed, core.snapshot(now, pre))
            };
            if changed {
                let _ = app.emit("meeting-detector-updated", &snap);
                if snap.phase == DetectorPhase::PreRollPrompt {
                    if let Some(main_win) = app.get_webview_window("main") {
                        let _ = crate::meeting_native::apply_screen_share_stealth(&main_win, snap.stealth_enabled);
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use founderos_domain::MeetingPlatform;

    #[test]
    fn three_signal_detector_requires_sustained_mic_call_and_ignores_transient() {
        let storage = SqliteStorage::open_in_memory().unwrap();
        let mut core = DetectorCore::default();
        let sig = DetectedWindowSignal {
            platform: MeetingPlatform::GoogleMeet,
            title: "Meet - abc-defg-hij".into(),
            process_name: "chrome".into(),
            mic_active: true,
        };
        assert!(core.tick(std::slice::from_ref(&sig), 100, &storage));
        assert_eq!(core.phase, DetectorPhase::Candidate);
        assert!(!core.tick(std::slice::from_ref(&sig), 101, &storage));
        assert!(core.tick(std::slice::from_ref(&sig), 102, &storage));
        assert_eq!(core.phase, DetectorPhase::PreRollPrompt);

        let mut passive_core = DetectorCore::default();
        let yt = DetectedWindowSignal {
            platform: MeetingPlatform::Other, title: "YouTube".into(), process_name: "chrome".into(), mic_active: false,
        };
        assert!(!passive_core.tick(&[yt], 200, &storage));
        assert_eq!(passive_core.phase, DetectorPhase::Idle);
    }
}
