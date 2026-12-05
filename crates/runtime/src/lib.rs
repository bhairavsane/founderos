pub mod chat_adapter;
pub mod chat_clean;
pub mod chat_stream;
pub mod embedding_adapter;
pub mod engine_manager;
pub mod error;
pub mod feasibility_gate;
pub mod model_downloader;
pub mod model_manifest;
pub mod ollama_tags;
pub mod parallel_downloader;
pub mod provider;
pub mod sidecar_adapter;
pub mod sidecar_chat_adapter;
pub mod sidecar_manifest;
pub mod sidecar_server;
pub mod stt_adapter;
pub mod stt_manifest;
pub mod types;
pub mod unified_chat_adapter;

pub use chat_adapter::{ChatAdapter, OllamaChatAdapter, SidecarChatAdapter, UnifiedChatAdapter};
pub use chat_stream::chat_model_priority;
pub use embedding_adapter::{to_base64, EmbeddingAdapter, OllamaEmbeddingAdapter};
pub use engine_manager::{EngineStatus, InferenceEngineManager};
pub use error::RuntimeError;
pub use feasibility_gate::{FeasibilityGateRunner, GateTestResult, Phase0Report};
pub use model_downloader::{DownloadProgress, ModelDownloader};
pub use model_manifest::{ModelArtifact, PinnedModelManifest};
pub use ollama_tags::{fetch_ollama_tags_cached, invalidate_ollama_tags_cache};
pub use parallel_downloader::download_parallel;
pub use provider::{
    DeterministicSidecarProvider, HealthStatus, HybridInferenceProvider, InferenceConfigSnapshot,
    InferenceProvider, SharedInferenceConfig, SidecarEndpoint, TaskType,
};
pub use sidecar_adapter::SidecarEmbeddingAdapter;
pub use sidecar_manifest::{
    discover_sidecar_binary, ensure_sidecar_runtime_installed, llama_cpp_runtime_artifact,
};
pub use sidecar_server::{write_models_preset_ini, SidecarPresetSummary, SidecarServer};
pub use stt_adapter::{discover_stt_binary, LocalSttAdapter, SttEngineKind, SttProvider, SttStatusPayload};
pub use stt_manifest::{sherpa_onnx_runtime_artifact, PinnedSttManifest};
pub use types::{HardwareProfile, ModelInfo, OllamaChatMessage, OllamaChatRequest, OllamaEmbedRequest};
