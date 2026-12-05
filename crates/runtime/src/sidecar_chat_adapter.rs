use crate::chat_adapter::{clean_model_answer, ChatAdapter, OllamaChatAdapter, RAG_SYSTEM_PROMPT};
use crate::chat_stream::{chat_model_priority, is_embed_only_model, stream_openai_chat};
use crate::embedding_adapter::to_base64;
use crate::error::RuntimeError;
use async_trait::async_trait;
use nodra_domain::Citation;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

pub struct SidecarChatAdapter {
    base_url: String,
    api_key: String,
    pub(crate) available_models: Vec<String>,
    client: reqwest::Client,
}

impl SidecarChatAdapter {
    pub fn new(base_url: String, api_key: String, available_models: Vec<String>) -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(90))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            base_url,
            api_key,
            available_models,
            client,
        }
    }

    pub fn select_best_chat_model(&self) -> Option<String> {
        let mut names: Vec<String> = self
            .available_models
            .iter()
            .filter(|n| !is_embed_only_model(n))
            .cloned()
            .collect();
        names.sort_by_key(|n| chat_model_priority(n));
        names.into_iter().next()
    }

    fn build_openai_messages(
        &self,
        model: &str,
        query: &str,
        context_chunks: &[String],
        history: &[(String, String)],
        image_attachments: &[Vec<u8>],
    ) -> Vec<serde_json::Value> {
        let is_mm = OllamaChatAdapter::check_multimodal_heuristic(model);
        let mut prompt_content = OllamaChatAdapter::build_prompt(query, context_chunks);
        if model.to_ascii_lowercase().contains("qwen3") {
            prompt_content.push_str("\n/no_think");
        }
        let mut msgs = vec![serde_json::json!({
            "role": "system",
            "content": RAG_SYSTEM_PROMPT,
        })];
        for (role, text) in history.iter().rev().take(4).rev() {
            let clipped: String = text.chars().take(400).collect();
            msgs.push(serde_json::json!({
                "role": role,
                "content": clipped,
            }));
        }
        if is_mm && !image_attachments.is_empty() {
            let mut parts = vec![serde_json::json!({ "type": "text", "text": prompt_content })];
            for img in image_attachments {
                parts.push(serde_json::json!({
                    "type": "image_url",
                    "image_url": { "url": format!("data:image/jpeg;base64,{}", to_base64(img)) }
                }));
            }
            msgs.push(serde_json::json!({ "role": "user", "content": parts }));
        } else {
            msgs.push(serde_json::json!({ "role": "user", "content": prompt_content }));
        }
        msgs
    }

    fn build_request_body(
        &self,
        model: &str,
        messages: Vec<serde_json::Value>,
        stream: bool,
    ) -> serde_json::Value {
        serde_json::json!({
            "model": model,
            "messages": messages,
            "stream": stream,
            "temperature": 0.0,
            "max_tokens": 160,
            "stop": ["### Sources", "### Sources & Evidence", "### Evidence", "\nSources:", "[Source:"],
            "reasoning_effort": "none",
            "chat_template_kwargs": { "enable_thinking": false }
        })
    }
}

#[async_trait]
impl ChatAdapter for SidecarChatAdapter {
    fn is_model_multimodal(&self, model: &str) -> bool {
        OllamaChatAdapter::check_multimodal_heuristic(model)
    }

    async fn resolve_model(&self, model: &str) -> String {
        if model.is_empty() || model == "auto" {
            self.select_best_chat_model().unwrap_or_default()
        } else {
            model.to_string()
        }
    }

    async fn generate_answer(
        &self,
        model: &str,
        query: &str,
        context_chunks: &[String],
        image_attachments: &[Vec<u8>],
        _citations: &[Citation],
    ) -> Result<String, RuntimeError> {
        let chosen = self.resolve_model(model).await;
        if chosen.is_empty() {
            return Err(RuntimeError::ModelNotFound("No local chat model installed".into()));
        }
        let messages = self.build_openai_messages(&chosen, query, context_chunks, &[], image_attachments);
        let body = self.build_request_body(&chosen, messages, false);
        let url = format!("{}/v1/chat/completions", self.base_url.trim_end_matches('/'));
        let mut req = self.client.post(&url).json(&body);
        if !self.api_key.is_empty() {
            req = req.bearer_auth(&self.api_key);
        }
        let res = req
            .send()
            .await
            .map_err(|e| RuntimeError::OllamaConnection(e.to_string()))?;
        if !res.status().is_success() {
            let status = res.status();
            let err_txt = res.text().await.unwrap_or_default();
            return Err(RuntimeError::Inference(format!("Sidecar chat error {status}: {err_txt}")));
        }
        let json: serde_json::Value = res
            .json()
            .await
            .map_err(|e| RuntimeError::Serialization(e.to_string()))?;
        let raw = json
            .get("choices")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_str())
            .unwrap_or_default();
        Ok(clean_model_answer(raw))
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
        let chosen = self.resolve_model(model).await;
        if chosen.is_empty() {
            return Err(RuntimeError::ModelNotFound("No local chat model installed".into()));
        }
        let messages = self.build_openai_messages(&chosen, query, context_chunks, history, &[]);
        let body = self.build_request_body(&chosen, messages, true);
        let url = format!("{}/v1/chat/completions", self.base_url.trim_end_matches('/'));
        stream_openai_chat(&self.client, &url, &self.api_key, &body, is_cancelled, on_token).await?;
        Ok(chosen)
    }
}
