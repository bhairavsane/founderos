use crate::chat_stream::{chat_model_priority, is_embed_only_model, stream_ollama_chat, stream_openai_chat};
pub use crate::chat_clean::{clean_model_answer, contains_stop_heading};
use crate::embedding_adapter::to_base64;
use crate::error::RuntimeError;
use crate::provider::SharedInferenceConfig;
use crate::types::{OllamaChatMessage, OllamaChatRequest, OllamaChatResponse};
use async_trait::async_trait;
use nodra_domain::Citation;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

#[async_trait]
pub trait ChatAdapter: Send + Sync {
    async fn generate_answer(
        &self,
        model: &str,
        query: &str,
        context_chunks: &[String],
        image_attachments: &[Vec<u8>],
        citations: &[Citation],
    ) -> Result<String, RuntimeError>;

    async fn resolve_model(&self, model: &str) -> String {
        model.to_string()
    }

    async fn generate_answer_stream(
        &self,
        model: &str,
        query: &str,
        context_chunks: &[String],
        image_attachments: &[Vec<u8>],
        _is_cancelled: &AtomicBool,
        on_token: &mut (dyn FnMut(String) + Send),
    ) -> Result<String, RuntimeError> {
        let resolved = self.resolve_model(model).await;
        let full = self
            .generate_answer(&resolved, query, context_chunks, image_attachments, &[])
            .await?;
        on_token(full);
        Ok(resolved)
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
        let _ = history;
        self.generate_answer_stream(model, query, context_chunks, &[], is_cancelled, on_token).await
    }

    fn is_model_multimodal(&self, model: &str) -> bool;
}

pub const RAG_SYSTEM_PROMPT: &str = "\
You are Nodra, a concise private company intelligence assistant.\n\
Summarize and answer using ONLY the numbered sources [1]..[N] and the [Corpus Inventory] below.\n\
When asked how many matching files or resumes exist, state the exact count from [Corpus Inventory] first.\n\
For resumes or candidates, lead each bullet with the person's Full Name and Role (never use raw hash filenames as headings), followed by concrete skills, companies, and location with inline citation [1].\n\
Keep responses concise (1 takeaway sentence + up to 4 short bullet points). Never output raw code blocks unless the user explicitly asks for code.\n\
Never write filler like 'Likely contains...', 'You can review this resume...', or PDF metadata like 'Color Profile'.\n\
Never infer or invent locations, names, or facts not explicitly written in the cited source.\n\
If the provided sources do not contain enough evidence, say 'I could not find enough detail in these files to answer completely.'";

pub struct OllamaChatAdapter {
    base_url: String,
    client: reqwest::Client,
}

impl OllamaChatAdapter {
    pub fn new(base_url: String) -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(45))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { base_url, client }
    }

    pub fn check_multimodal_heuristic(model: &str) -> bool {
        let l = model.to_ascii_lowercase();
        l.contains("vision") || l.contains("llava") || l.contains("minicpm")
            || l.contains("moondream") || l.contains("qwen-vl") || l.contains("-vl")
    }

    pub fn build_prompt(query: &str, context_chunks: &[String]) -> String {
        let mut prompt = String::new();
        for (i, chunk) in context_chunks.iter().enumerate() {
            prompt.push_str(&format!("[{}] {}\n", i + 1, chunk));
        }
        prompt.push_str(&format!("\nQuestion: {query}\n"));
        prompt
    }

    pub async fn list_chat_models(&self) -> Vec<String> {
        let mut names: Vec<String> =
            crate::ollama_tags::fetch_ollama_tags_cached(&self.client, &self.base_url)
                .await
                .into_iter()
                .filter(|n| !is_embed_only_model(n))
                .collect();
        names.sort_by_key(|n| chat_model_priority(n));
        names
    }

    pub async fn select_best_chat_model(&self) -> String {
        let models = self.list_chat_models().await;
        if let Some(best) = models.into_iter().next() {
            return best;
        }
        "qwen2.5-coder:3b".to_string()
    }

    fn build_messages(&self, model: &str, query: &str, context_chunks: &[String], history: &[(String, String)], image_attachments: &[Vec<u8>]) -> Vec<OllamaChatMessage> {
        let is_mm = self.is_model_multimodal(model);
        let mut prompt_content = Self::build_prompt(query, context_chunks);
        if model.to_ascii_lowercase().contains("qwen3") {
            prompt_content.push_str("\n/no_think");
        }
        let images = (is_mm && !image_attachments.is_empty()).then(|| image_attachments.iter().map(|b| to_base64(b)).collect());
        let mut msgs = vec![OllamaChatMessage { role: "system".to_string(), content: RAG_SYSTEM_PROMPT.to_string(), images: None }];
        for (role, text) in history.iter().rev().take(4).rev() {
            msgs.push(OllamaChatMessage { role: role.clone(), content: text.chars().take(400).collect(), images: None });
        }
        msgs.push(OllamaChatMessage { role: "user".to_string(), content: prompt_content, images });
        msgs
    }

    fn default_options() -> serde_json::Value {
        serde_json::json!({
            "temperature": 0.0,
            "num_ctx": 1536,
            "num_predict": 280,
            "stop": ["### Sources", "### Sources & Evidence", "### Evidence", "\nSources:", "[Source:"]
        })
    }

    async fn send_chat_request(&self, model: &str, messages: &[OllamaChatMessage], options: Option<serde_json::Value>) -> Result<OllamaChatResponse, RuntimeError> {
        let url = format!("{}/api/chat", self.base_url);
        let req = OllamaChatRequest {
            model: model.to_string(),
            messages: messages.to_vec(),
            stream: false,
            keep_alive: Some("30m".to_string()),
            think: Some(false),
            options: options.clone(),
        };
        let res = self.client.post(&url).json(&req).send().await
            .map_err(|e| RuntimeError::OllamaConnection(e.to_string()))?;
        if !res.status().is_success() {
            let status = res.status();
            let err_txt = res.text().await.unwrap_or_default();
            return Err(RuntimeError::Inference(format!("Chat error {status}: {err_txt}")));
        }
        res.json().await.map_err(|e| RuntimeError::Serialization(e.to_string()))
    }
}

#[async_trait]
impl ChatAdapter for OllamaChatAdapter {
    fn is_model_multimodal(&self, model: &str) -> bool {
        Self::check_multimodal_heuristic(model)
    }

    async fn resolve_model(&self, model: &str) -> String {
        if model.is_empty() || model == "auto" {
            self.select_best_chat_model().await
        } else {
            model.to_string()
        }
    }

    async fn generate_answer(&self, model: &str, query: &str, context_chunks: &[String], image_attachments: &[Vec<u8>], _citations: &[Citation]) -> Result<String, RuntimeError> {
        let chosen = self.resolve_model(model).await;
        let messages = self.build_messages(&chosen, query, context_chunks, &[], image_attachments);
        let chat_res = self.send_chat_request(&chosen, &messages, Some(Self::default_options())).await?;
        Ok(clean_model_answer(&chat_res.message.content))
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
        self.generate_answer_stream_with_history(model, query, context_chunks, &[], is_cancelled, on_token).await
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
        let messages = self.build_messages(&chosen, query, context_chunks, history, &[]);
        let url = format!("{}/api/chat", self.base_url);
        let req = OllamaChatRequest {
            model: chosen.clone(),
            messages,
            stream: true,
            keep_alive: Some("30m".to_string()),
            think: Some(false),
            options: Some(Self::default_options()),
        };
        stream_ollama_chat(&self.client, &url, &req, is_cancelled, on_token).await?;
        Ok(chosen)
    }
}

pub struct SidecarChatAdapter {
    base_url: String,
    api_key: String,
    available_models: Vec<String>,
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
            "max_tokens": 280,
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
