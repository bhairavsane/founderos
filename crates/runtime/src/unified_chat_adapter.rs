use crate::chat_adapter::{ChatAdapter, OllamaChatAdapter};
use crate::error::RuntimeError;
use crate::provider::SharedInferenceConfig;
use crate::sidecar_chat_adapter::SidecarChatAdapter;
use async_trait::async_trait;
use nodra_domain::Citation;
use std::sync::atomic::AtomicBool;

/// Routes chat requests to the managed `llama-server` sidecar when a downloaded GGUF chat
/// model is active, or falls back to Ollama when Ollama models are used.
pub struct UnifiedChatAdapter {
    shared: SharedInferenceConfig,
    ollama_url: String,
}

impl UnifiedChatAdapter {
    pub fn new(shared: SharedInferenceConfig, ollama_url: String) -> Self {
        Self { shared, ollama_url }
    }

    fn sidecar_adapter(&self) -> Option<SidecarChatAdapter> {
        let snap = self.shared.snapshot();
        let sc = snap.sidecar?;
        if sc.chat_models.is_empty() {
            return None;
        }
        Some(SidecarChatAdapter::new(sc.base_url, sc.api_key, sc.chat_models))
    }

    fn sidecar_owns_model(&self, model: &str) -> Option<SidecarChatAdapter> {
        let adapter = self.sidecar_adapter()?;
        if model.is_empty() || model == "auto" {
            return Some(adapter);
        }
        if adapter.available_models.iter().any(|m| m == model) {
            return Some(adapter);
        }
        None
    }
}

#[async_trait]
impl ChatAdapter for UnifiedChatAdapter {
    fn is_model_multimodal(&self, model: &str) -> bool {
        OllamaChatAdapter::check_multimodal_heuristic(model)
    }

    async fn resolve_model(&self, model: &str) -> String {
        if let Some(sc) = self.sidecar_owns_model(model) {
            let resolved = sc.resolve_model(model).await;
            if !resolved.is_empty() {
                return resolved;
            }
        }
        let ollama = OllamaChatAdapter::new(self.ollama_url.clone());
        ollama.resolve_model(model).await
    }

    async fn generate_answer(
        &self,
        model: &str,
        query: &str,
        context_chunks: &[String],
        image_attachments: &[Vec<u8>],
        citations: &[Citation],
    ) -> Result<String, RuntimeError> {
        if let Some(sc) = self.sidecar_owns_model(model) {
            return sc
                .generate_answer(model, query, context_chunks, image_attachments, citations)
                .await;
        }
        let ollama = OllamaChatAdapter::new(self.ollama_url.clone());
        ollama
            .generate_answer(model, query, context_chunks, image_attachments, citations)
            .await
    }

    async fn generate_answer_stream(
        &self,
        model: &str,
        query: &str,
        context_chunks: &[String],
        _image_attachments: &[Vec<u8>],
        is_cancelled: &AtomicBool,
        on_token: &mut (dyn FnMut(String) + Send),
    ) -> Result<String, RuntimeError> {
        self.generate_answer_stream_with_history(model, query, context_chunks, &[], is_cancelled, on_token)
            .await
    }

    async fn generate_answer_stream_with_history(
        &self,
        model: &str,
        query: &str,
        context_chunks: &[String],
        history: &[(String, String)],
        is_cancelled: &AtomicBool,
        on_token: &mut (dyn FnMut(String) + Send),
    ) -> Result<String, RuntimeError> {
        if let Some(sc) = self.sidecar_owns_model(model) {
            return sc
                .generate_answer_stream_with_history(
                    model,
                    query,
                    context_chunks,
                    history,
                    is_cancelled,
                    on_token,
                )
                .await;
        }
        let ollama = OllamaChatAdapter::new(self.ollama_url.clone());
        ollama
            .generate_answer_stream_with_history(
                model,
                query,
                context_chunks,
                history,
                is_cancelled,
                on_token,
            )
            .await
    }
}
