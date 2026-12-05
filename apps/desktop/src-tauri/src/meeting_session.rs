use crate::meeting_audio::LiveAudioState;
use crate::meeting_native::DetectedWindowSignal;
use nodra_domain::{
    BrainLoadFlashcard, ContradictionAlert, CurveballRecallCard, MeetingPlatform, MeetingSegment,
    MeetingStatus, TrackedQuestion,
};
use nodra_pipeline::meeting_questions::QuestionTracker;
use nodra_storage::SqliteStorage;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetectorPhase {
    Idle,
    Candidate,
    PreRollPrompt,
    Recording,
    Paused,
    Finalizing,
    Cooldown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectorSnapshot {
    pub phase: DetectorPhase,
    pub platform: Option<MeetingPlatform>,
    pub title: Option<String>,
    pub pre_roll_secs: f64,
    pub brain_load: Option<BrainLoadFlashcard>,
    pub active_meeting_id: Option<Uuid>,
    pub elapsed_secs: f64,
    pub monologue_nudge: Option<String>,
    pub live_recall: Option<CurveballRecallCard>,
    pub live_contradictions: Vec<ContradictionAlert>,
    pub wrapup_rescue: Vec<TrackedQuestion>,
    pub stealth_enabled: bool,
    pub stt_warning: Option<String>,
}

pub struct ActiveMeetingSession {
    pub meeting_id: Uuid,
    pub asset_id: Uuid,
    pub title: String,
    pub platform: MeetingPlatform,
    pub started_at: i64,
    pub chunk_index: u32,
    pub continuous_you_secs: f64,
    pub monologue_nudge: Option<String>,
    pub question_tracker: QuestionTracker,
    pub segments: Vec<MeetingSegment>,
    pub contradictions: Vec<ContradictionAlert>,
    pub latest_recall: Option<CurveballRecallCard>,
    pub wrapup_rescue: Vec<TrackedQuestion>,
    pub stt_warning: Option<String>,
}

pub struct DetectorCore {
    pub phase: DetectorPhase,
    pub candidate_since: Option<i64>,
    pub missing_since: Option<i64>,
    pub signal: Option<DetectedWindowSignal>,
    pub brain_load: Option<BrainLoadFlashcard>,
    pub session: Option<ActiveMeetingSession>,
    pub stealth_enabled: bool,
}

impl Default for DetectorCore {
    fn default() -> Self {
        Self {
            phase: DetectorPhase::Idle,
            candidate_since: None,
            missing_since: None,
            signal: None,
            brain_load: None,
            session: None,
            stealth_enabled: true,
        }
    }
}

pub struct MeetingServiceState {
    pub core: Mutex<DetectorCore>,
    pub audio: Arc<LiveAudioState>,
}

impl Default for MeetingServiceState {
    fn default() -> Self {
        Self { core: Mutex::new(DetectorCore::default()), audio: Arc::new(LiveAudioState::default()) }
    }
}

pub type PreRollPcm = (Vec<i16>, Vec<i16>);

pub fn begin_recording_in_core(
    core: &mut DetectorCore,
    storage: &SqliteStorage,
    audio: &LiveAudioState,
    platform_override: Option<MeetingPlatform>,
    title_override: Option<String>,
    now_epoch: i64,
) -> Result<(Uuid, PreRollPcm), String> {
    let platform = platform_override
        .or_else(|| core.signal.as_ref().map(|s| s.platform))
        .unwrap_or(MeetingPlatform::Other);
    let title = title_override
        .filter(|t| !t.trim().is_empty())
        .or_else(|| core.signal.as_ref().map(|s| s.title.clone()))
        .unwrap_or_else(|| "Live Meeting".to_string());
    let meeting_id = Uuid::new_v4();
    let asset_id = Uuid::new_v4();
    storage
        .upsert_meeting_session(meeting_id, asset_id, &title, platform, now_epoch, MeetingStatus::Recording)
        .map_err(|e| e.to_string())?;
    let pre_pcm = audio.pre_roll.lock().map(|mut b| b.drain_all()).unwrap_or_default();
    audio.is_preroll_capturing.store(false, std::sync::atomic::Ordering::SeqCst);
    audio.is_paused.store(false, std::sync::atomic::Ordering::SeqCst);
    audio.is_capturing.store(true, std::sync::atomic::Ordering::SeqCst);
    core.phase = DetectorPhase::Recording;
    core.missing_since = None;
    core.session = Some(ActiveMeetingSession {
        meeting_id, asset_id, title, platform, started_at: now_epoch, chunk_index: 0,
        continuous_you_secs: 0.0, monologue_nudge: None, question_tracker: QuestionTracker::default(),
        segments: Vec::new(), contradictions: Vec::new(), latest_recall: None, wrapup_rescue: Vec::new(),
        stt_warning: None,
    });
    Ok((meeting_id, pre_pcm))
}
