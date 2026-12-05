use nodra_domain::{CitationType, MatchType, Modality};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CitationDto {
    pub file_name: String,
    pub file_path: String,
    pub citation_type: CitationType,
    pub evidence: String,
    pub timestamp_or_page: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AskResponsePayload {
    pub answer: String,
    pub citations: Vec<CitationDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResultDto {
    pub id: String,
    pub asset_id: String,
    pub file_name: String,
    pub file_path: String,
    pub modality: Modality,
    pub snippet: String,
    pub timestamp_or_page: Option<String>,
    pub score: f32,
    pub match_type: MatchType,
    #[serde(default)]
    pub duplicate_count: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupStatusPayload {
    pub vectors_loaded: bool,
    pub vector_count: usize,
    pub engine_ready: bool,
    #[serde(default)]
    pub engine_checked: bool,
    pub ollama_online: bool,
    pub active_chat_model: Option<String>,
    pub active_embed_model: Option<String>,
}

#[derive(Clone, Default)]
pub struct SharedStartupStatus(
    pub std::sync::Arc<std::sync::RwLock<StartupStatusPayload>>,
);

#[derive(Clone, Default)]
pub struct SharedIndexingProgress(
    pub std::sync::Arc<std::sync::RwLock<Option<nodra_pipeline::IndexingProgress>>>,
);

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatusPayload {
    pub ollama_connected: bool,
    pub embedding_model: String,
    pub dimension: usize,
    pub chat_model: String,
    pub available_chat_models: Vec<String>,
    pub is_chat_multimodal: bool,
    pub storage_budget_gb: f64,
    pub storage_used_gb: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledModelInfo {
    pub name: String,
    pub filename: String,
    pub installed: bool,
    pub size_bytes: u64,
    pub engine_version: String,
}

#[derive(Default)]
pub struct ActiveDownloads(
    pub std::sync::Mutex<std::collections::HashMap<String, tokio::sync::watch::Sender<bool>>>,
);

#[derive(Clone, Default)]
pub struct ActiveIndexingRuns(
    pub  std::sync::Arc<
        std::sync::Mutex<
            std::collections::HashMap<String, std::sync::Arc<nodra_pipeline::IndexingQueue>>,
        >,
    >,
);

#[derive(Clone, Default)]
pub struct ActiveAskStreams(
    pub  std::sync::Arc<
        std::sync::Mutex<
            std::collections::HashMap<String, std::sync::Arc<std::sync::atomic::AtomicBool>>,
        >,
    >,
);

#[derive(Default)]
pub struct ActiveSearchStream {
    pub latest_request_id: std::sync::Arc<std::sync::atomic::AtomicU64>,
    pub phase2_abort: std::sync::Mutex<Option<tokio::task::AbortHandle>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SearchStreamEvent {
    #[serde(rename_all = "camelCase")]
    Phase1 {
        request_id: u64,
        hits: Vec<SearchResultDto>,
        elapsed_ms: u64,
    },
    #[serde(rename_all = "camelCase")]
    Phase2 {
        request_id: u64,
        hits: Vec<SearchResultDto>,
        elapsed_ms: u64,
    },
    #[serde(rename_all = "camelCase")]
    SemanticUnavailable { request_id: u64, reason: String },
    #[serde(rename_all = "camelCase")]
    Done { request_id: u64 },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetItemDto {
    pub id: String,
    pub file_name: String,
    pub file_path: String,
    pub mime_type: String,
    pub file_size: u64,
    pub status: String,
    pub indexed_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetPageDto {
    pub items: Vec<AssetItemDto>,
    pub total: usize,
}

#[derive(Debug, Clone, Default)]
pub struct SelectedChatModel(pub std::sync::Arc<std::sync::RwLock<Option<String>>>);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupStatusPayload {
    pub is_cleaning: bool,
    pub message: Option<String>,
}

#[derive(Clone, Default)]
pub struct SharedCleanupStatus(
    pub std::sync::Arc<std::sync::RwLock<CleanupStatusPayload>>,
);
