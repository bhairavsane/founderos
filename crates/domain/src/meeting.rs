use crate::meeting_proof::{
    ActionProofBundle, ContradictionAlert, SubtextAdvisory, TrackedQuestion,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeetingPlatform {
    Zoom,
    GoogleMeet,
    MsTeams,
    Other,
}

impl MeetingPlatform {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Zoom => "zoom",
            Self::GoogleMeet => "google_meet",
            Self::MsTeams => "ms_teams",
            Self::Other => "other",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "zoom" => Self::Zoom,
            "google_meet" => Self::GoogleMeet,
            "ms_teams" => Self::MsTeams,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeetingStatus {
    Recording,
    Processing,
    Completed,
    Failed,
}

impl MeetingStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Recording => "recording",
            Self::Processing => "processing",
            Self::Completed => "completed",
            Self::Failed => "failed",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "recording" => Self::Recording,
            "processing" => Self::Processing,
            "completed" => Self::Completed,
            _ => Self::Failed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeakerChannel {
    You,
    Them,
}

impl SpeakerChannel {
    pub fn as_str(&self) -> &'static str {
        if matches!(self, Self::You) { "you" } else { "them" }
    }

    pub fn from_db_str(s: &str) -> Self {
        if s == "you" { Self::You } else { Self::Them }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSegment {
    pub id: Uuid,
    pub meeting_id: Uuid,
    pub chunk_id: Uuid,
    pub speaker_channel: SpeakerChannel,
    pub speaker_label: String,
    pub start_sec: f64,
    pub end_sec: f64,
    pub transcript: String,
    pub turn_latency_ms: Option<u32>,
    pub rms_energy_ratio: Option<f32>,
    pub advisory: Option<SubtextAdvisory>,
    pub keyframe_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSummaryRow {
    pub id: Uuid,
    pub asset_id: Uuid,
    pub title: String,
    pub platform: MeetingPlatform,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub status: MeetingStatus,
    pub commitment_count: usize,
    pub contradiction_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingDossier {
    pub id: Uuid,
    pub asset_id: Uuid,
    pub title: String,
    pub platform: MeetingPlatform,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub status: MeetingStatus,
    pub private_dossier_md: Option<String>,
    pub external_recap_md: Option<String>,
    pub segments: Vec<MeetingSegment>,
    pub contradictions: Vec<ContradictionAlert>,
    pub commitments: Vec<ActionProofBundle>,
    pub unresolved_questions: Vec<TrackedQuestion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrainLoadFlashcard {
    pub previous_sealed_note: Option<String>,
    pub last_meeting_title: Option<String>,
    pub last_outcome: Option<String>,
    pub open_by_me: usize,
    pub open_to_me: usize,
    pub drifted_count: usize,
    pub top_drifted_items: Vec<String>,
}
