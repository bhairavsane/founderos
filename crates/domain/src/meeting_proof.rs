use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubtextAdvisory {
    pub advisory_tag: String,
    pub recommendation: String,
    pub turn_latency_ms: Option<u32>,
    pub rms_energy_ratio: Option<f32>,
    pub hedge_phrases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContradictionAlert {
    pub spoken_claim: String,
    pub evidence_file: String,
    pub evidence_excerpt: String,
    pub asset_id: Uuid,
    pub chunk_id: Uuid,
    pub timestamp_or_page: Option<String>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurveballRecallCard {
    pub question_text: String,
    pub answer_excerpt: String,
    pub source_file: String,
    pub asset_id: Uuid,
    pub timestamp_or_page: Option<String>,
    pub score: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionStatus {
    Open,
    Addressed,
    UnresolvedCheck,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedQuestion {
    pub id: Uuid,
    pub asked_at_sec: f64,
    pub question_text: String,
    pub status: QuestionStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommitmentDirection {
    OutboundByMe,
    InboundToMe,
}

impl CommitmentDirection {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::OutboundByMe => "outbound_by_me",
            Self::InboundToMe => "inbound_to_me",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        if s == "outbound_by_me" { Self::OutboundByMe } else { Self::InboundToMe }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommitmentStatus {
    Open,
    Fulfilled,
    Drifted,
    Dismissed,
}

impl CommitmentStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Fulfilled => "fulfilled",
            Self::Drifted => "drifted",
            Self::Dismissed => "dismissed",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "fulfilled" => Self::Fulfilled,
            "drifted" => Self::Drifted,
            "dismissed" => Self::Dismissed,
            _ => Self::Open,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionProofBundle {
    pub id: Uuid,
    pub meeting_id: Uuid,
    pub direction: CommitmentDirection,
    pub owner_label: String,
    pub action_text: String,
    pub due_hint: Option<String>,
    pub status: CommitmentStatus,
    pub slip_count: u32,
    pub attached_asset_ids: Vec<Uuid>,
    pub attached_file_names: Vec<String>,
    pub staged_draft: String,
    pub evidence_start_sec: f64,
    pub evidence_end_sec: f64,
    pub advisory: Option<SubtextAdvisory>,
    pub created_at: i64,
}
