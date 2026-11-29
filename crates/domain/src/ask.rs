use crate::modality::Modality;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceChunk {
    pub chunk_id: String,
    pub asset_id: String,
    pub file_path: String,
    pub display_name: String,
    pub modality: Modality,
    pub page_number: Option<u32>,
    pub timestamp_start: Option<f64>,
    pub timestamp_end: Option<f64>,
    pub excerpt: String,
    pub score: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AskStreamEvent {
    Sources { chunks: Vec<SourceChunk> },
    #[serde(rename_all = "camelCase")]
    Status {
        model: String,
        used_fallback: bool,
        warning: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Flash {
        summary: String,
        facts: Vec<String>,
    },
    Token { text: String },
    Done { cancelled: bool },
    Error { code: String, message: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ask_stream_event_serialization() {
        let event = AskStreamEvent::Token {
            text: "Hello".to_string(),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("\"type\":\"token\""));
        assert!(json.contains("\"text\":\"Hello\""));
    }
}
