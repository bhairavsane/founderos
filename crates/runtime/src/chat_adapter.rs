use crate::chat_stream::{
    chat_model_priority, is_embed_only_model, stream_ollama_chat, strip_think_blocks,
};
use crate::embedding_adapter::to_base64;
use crate::error::RuntimeError;
use crate::types::{OllamaChatMessage, OllamaChatRequest, OllamaChatResponse};
use async_trait::async_trait;
use founderos_domain::Citation;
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

    fn is_model_multimodal(&self, model: &str) -> bool;
}

pub const RAG_SYSTEM_PROMPT: &str = "\
You are FounderOS, a concise private company intelligence assistant.\n\
Summarize and answer using ONLY the numbered sources below.\n\
Format cleanly with a crisp 1-sentence takeaway followed by 2-4 brief Markdown bullets when helpful.\n\
Cite facts inline as [1], [2]. Never write a separate Sources or Bibliography section.\n\
If the provided sources do not contain enough evidence, say 'I could not find enough detail in these files to answer completely.'";

pub(crate) fn contains_stop_heading(text: &str) -> bool {
    const STOPS: &[&str] = &[
        "### Sources",
        "### Sources & Evidence",
        "### Evidence",
        "\nSources:",
        "[Source:",
    ];
    STOPS.iter().any(|s| text.contains(s))
}

pub fn clean_model_answer(raw: &str) -> String {
    let mut cleaned = strip_think_blocks(raw);
    for stop in &[
        "### Sources",
        "### Sources & Evidence",
        "### Evidence",
        "Sources & Evidence:",
        "Sources:",
    ] {
        if let Some(pos) = cleaned.find(stop) {
            cleaned.truncate(pos);
        }
    }

    let filtered: Vec<&str> = cleaned
        .lines()
        .filter(|line| {
            let t = line.trim();
            !t.starts_with("[Source:")
                && !t.starts_with("[Evidence")
                && !t.starts_with("Evidence:")
                && !t.starts_with(
                    "FounderOS, a private company intelligence assistant, provides evidence-based",
                )
        })
        .collect();
    filtered.join("\n").trim().to_string()
}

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
        let url = format!("{}/api/tags", self.base_url);
        let Ok(res) = self.client.get(&url).timeout(Duration::from_millis(800)).send().await else {
            return Vec::new();
        };
        let Ok(tags) = res.json::<crate::types::OllamaTagsResponse>().await else {
            return Vec::new();
        };
        let mut names: Vec<String> = tags
            .models
            .into_iter()
            .map(|m| m.name)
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

    fn build_messages(&self, model: &str, query: &str, context_chunks: &[String], image_attachments: &[Vec<u8>]) -> Vec<OllamaChatMessage> {
        let is_mm = self.is_model_multimodal(model);
        let prompt_content = Self::build_prompt(query, context_chunks);
        let images = if is_mm && !image_attachments.is_empty() {
            Some(image_attachments.iter().map(|b| to_base64(b)).collect())
        } else {
            None
        };
        vec![
            OllamaChatMessage {
                role: "system".to_string(),
                content: RAG_SYSTEM_PROMPT.to_string(),
                images: None,
            },
            OllamaChatMessage {
                role: "user".to_string(),
                content: prompt_content,
                images,
            },
        ]
    }

    fn default_options() -> serde_json::Value {
        serde_json::json!({
            "temperature": 0.15,
            "num_predict": 320,
            "stop": ["### Sources", "### Sources & Evidence", "### Evidence", "\nSources:", "[Source:"]
        })
    }

    async fn send_chat_request(&self, model: &str, messages: &[OllamaChatMessage], options: Option<serde_json::Value>) -> Result<OllamaChatResponse, RuntimeError> {
        let url = format!("{}/api/chat", self.base_url);
        let req = OllamaChatRequest {
            model: model.to_string(),
            messages: messages.to_vec(),
            stream: false,
            keep_alive: Some("10m".to_string()),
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
        let messages = self.build_messages(&chosen, query, context_chunks, image_attachments);
        let chat_res = self.send_chat_request(&chosen, &messages, Some(Self::default_options())).await?;
        Ok(clean_model_answer(&chat_res.message.content))
    }

    async fn generate_answer_stream(
        &self,
        model: &str,
        query: &str,
        context_chunks: &[String],
        image_attachments: &[Vec<u8>],
        is_cancelled: &AtomicBool,
        on_token: &mut (dyn FnMut(String) + Send),
    ) -> Result<String, RuntimeError> {
        let chosen = self.resolve_model(model).await;
        let messages = self.build_messages(&chosen, query, context_chunks, image_attachments);
        let url = format!("{}/api/chat", self.base_url);
        let req = OllamaChatRequest {
            model: chosen.clone(),
            messages,
            stream: true,
            keep_alive: Some("10m".to_string()),
            options: Some(Self::default_options()),
        };
        stream_ollama_chat(&self.client, &url, &req, is_cancelled, on_token).await?;
        Ok(chosen)
    }
}
