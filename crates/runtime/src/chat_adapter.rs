use crate::embedding_adapter::to_base64;
use crate::error::RuntimeError;
use crate::types::{OllamaChatMessage, OllamaChatRequest, OllamaChatResponse};
use async_trait::async_trait;
use founderos_domain::Citation;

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

    fn is_model_multimodal(&self, model: &str) -> bool;
}

pub const RAG_SYSTEM_PROMPT: &str = "\
You are FounderOS, a private company intelligence assistant.\n\
Answer the question in plain language in 1 to 5 short sentences or bullets.\n\
Cite inline as [n] using only the provided numbered sources.\n\
Never write a sources section or bibliography.\n\
Never repeat or quote the context block.\n\
If the evidence does not answer the question, say 'I could not find this in your files.'";

pub fn clean_model_answer(raw: &str) -> String {
    let mut cleaned = raw.to_string();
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
        Self {
            base_url,
            client: reqwest::Client::new(),
        }
    }

    pub fn check_multimodal_heuristic(model: &str) -> bool {
        let l = model.to_ascii_lowercase();
        l.contains("vision") || l.contains("llava") || l.contains("minicpm")
            || l.contains("moondream") || l.contains("qwen-vl") || l.contains("vl")
    }

    pub fn build_prompt(query: &str, context_chunks: &[String]) -> String {
        let mut prompt = String::new();
        for (i, chunk) in context_chunks.iter().enumerate() {
            prompt.push_str(&format!("[{}] {}\n", i + 1, chunk));
        }
        prompt.push_str(&format!("\nQuestion: {query}\n"));
        prompt
    }

    pub async fn select_best_chat_model(&self) -> String {
        let url = format!("{}/api/tags", self.base_url);
        if let Ok(res) = self.client.get(&url).send().await {
            if let Ok(tags) = res.json::<crate::types::OllamaTagsResponse>().await {
                let names: Vec<String> = tags.models.into_iter().map(|m| m.name).collect();
                for pref in &["founderos-chat", "smollm2", "qwen2.5-coder:3b", "qwen3", "qwen", "llama"] {
                    if let Some(m) = names.iter().find(|n| n.to_ascii_lowercase().contains(pref)) {
                        return m.clone();
                    }
                }
                if let Some(first) = names.first() {
                    return first.clone();
                }
            }
        }
        "qwen2.5-coder:3b".to_string()
    }

    async fn send_chat_request(
        &self,
        model: &str,
        messages: &[OllamaChatMessage],
        options: Option<serde_json::Value>,
    ) -> Result<OllamaChatResponse, RuntimeError> {
        let url = format!("{}/api/chat", self.base_url);
        let req = OllamaChatRequest {
            model: model.to_string(),
            messages: messages.to_vec(),
            stream: false,
            options: options.clone(),
        };
        let res = self.client.post(&url).json(&req).send().await
            .map_err(|e| RuntimeError::OllamaConnection(e.to_string()))?;

        let res = if !res.status().is_success() {
            let fallback_model = self.select_best_chat_model().await;
            if fallback_model != model {
                let req_fb = OllamaChatRequest {
                    model: fallback_model,
                    messages: messages.to_vec(),
                    stream: false,
                    options,
                };
                self.client.post(&url).json(&req_fb).send().await
                    .map_err(|e| RuntimeError::OllamaConnection(e.to_string()))?
            } else {
                res
            }
        } else {
            res
        };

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

    async fn generate_answer(
        &self,
        model: &str,
        query: &str,
        context_chunks: &[String],
        image_attachments: &[Vec<u8>],
        _citations: &[Citation],
    ) -> Result<String, RuntimeError> {
        let is_mm = self.is_model_multimodal(model);
        let prompt_content = Self::build_prompt(query, context_chunks);
        if std::env::var("FOUNDEROS_DUMP_PROMPT").as_deref() == Ok("1") {
            eprintln!("[DEV_PROMPT_DUMP query=\"{query}\"]\n{prompt_content}\n[/DEV_PROMPT_DUMP]");
        }

        let images = if is_mm && !image_attachments.is_empty() {
            Some(image_attachments.iter().map(|b| to_base64(b)).collect())
        } else {
            None
        };

        let chosen_model = if model.is_empty() || model == "auto" {
            self.select_best_chat_model().await
        } else {
            model.to_string()
        };

        let messages = vec![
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
        ];
        let options = Some(serde_json::json!({
            "temperature": 0.1,
            "stop": ["### Sources", "### Sources & Evidence", "### Evidence", "\nSources:", "\nSource:", "[Source:"]
        }));

        let chat_res = self.send_chat_request(&chosen_model, &messages, options).await?;
        let answer = clean_model_answer(&chat_res.message.content);
        Ok(answer)
    }
}
