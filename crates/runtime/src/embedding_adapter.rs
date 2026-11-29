use crate::error::RuntimeError;
use crate::types::{OllamaEmbedRequest, OllamaEmbedResponse};
use async_trait::async_trait;
use founderos_domain::VectorRecord;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::RwLock;

pub fn to_base64(data: &[u8]) -> String {
    const CHARSET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = match chunk.len() {
            3 => ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32),
            2 => ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8),
            1 => (chunk[0] as u32) << 16,
            _ => unreachable!(),
        };
        out.push(CHARSET[((b >> 18) & 63) as usize] as char);
        out.push(CHARSET[((b >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(CHARSET[((b >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(CHARSET[(b & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[async_trait]
pub trait EmbeddingAdapter: Send + Sync {
    async fn embed_text(&self, text: &str, is_query: bool) -> Result<Vec<f32>, RuntimeError>;
    async fn embed_image(
        &self,
        image_bytes: &[u8],
        is_query: bool,
    ) -> Result<Vec<f32>, RuntimeError>;
    async fn embed_audio(
        &self,
        audio_bytes: &[u8],
        is_query: bool,
    ) -> Result<Vec<f32>, RuntimeError>;
    fn dimension(&self) -> usize;
    fn model_tag(&self) -> &str;
}

pub struct OllamaEmbeddingAdapter {
    base_url: String,
    initial_tag: String,
    active_tag: RwLock<String>,
    media_unsupported: AtomicBool,
    dimension: usize,
    client: reqwest::Client,
}

impl OllamaEmbeddingAdapter {
    pub fn new(base_url: String, model_tag: String) -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(2))
            .timeout(std::time::Duration::from_secs(25))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            base_url,
            initial_tag: model_tag.clone(),
            active_tag: RwLock::new(model_tag),
            media_unsupported: AtomicBool::new(false),
            dimension: VectorRecord::CANONICAL_DIM,
            client,
        }
    }

    pub fn is_media_unsupported(&self) -> bool {
        self.media_unsupported.load(Ordering::Relaxed)
    }

    fn format_prefix(content: &str, is_query: bool) -> String {
        if is_query {
            format!("task: search query | {content}")
        } else {
            format!("task: search result | {content}")
        }
    }

    pub async fn select_best_embed_model(&self) -> String {
        let names = crate::ollama_tags::fetch_ollama_tags_cached(&self.client, &self.base_url).await;
        for pref in &[
            "founderos-embed",
            "embeddinggemma",
            "nomic-embed",
            "bge",
            "mxbai-embed",
            "all-minilm",
            "snowflake-arctic-embed",
        ] {
            if let Some(m) = names.iter().find(|n| n.to_ascii_lowercase().contains(pref)) {
                return m.clone();
            }
        }
        self.initial_tag.clone()
    }

    pub async fn embed_text_batch(
        &self,
        texts: &[String],
        is_query: bool,
    ) -> Result<Vec<Vec<f32>>, RuntimeError> {
        let prefixed: Vec<serde_json::Value> = texts
            .iter()
            .map(|t| serde_json::Value::String(Self::format_prefix(t, is_query)))
            .collect();
        self.call_embed_batch(serde_json::Value::Array(prefixed))
            .await
    }

    async fn call_embed_batch(
        &self,
        input_val: serde_json::Value,
    ) -> Result<Vec<Vec<f32>>, RuntimeError> {
        let active = self
            .active_tag
            .read()
            .map(|l| l.clone())
            .unwrap_or_else(|_| self.initial_tag.clone());
        let url = format!("{}/api/embed", self.base_url);
        let embed_opts = serde_json::json!({ "num_ctx": 1024, "num_batch": 512 });
        let req = OllamaEmbedRequest {
            model: active.clone(),
            input: input_val.clone(),
            truncate: Some(true),
            keep_alive: Some("30m".to_string()),
            options: Some(embed_opts.clone()),
        };
        let res = self
            .client
            .post(&url)
            .json(&req)
            .send()
            .await
            .map_err(|e| RuntimeError::OllamaConnection(e.to_string()))?;

        // Only look up fallback model on 404 (model missing); 501/400 indicate unsupported modality or bad input.
        let res = if res.status() == reqwest::StatusCode::NOT_FOUND {
            crate::ollama_tags::invalidate_ollama_tags_cache(&self.base_url);
            let fallback_model = self.select_best_embed_model().await;
            if fallback_model != active {
                if let Ok(mut lock) = self.active_tag.write() {
                    *lock = fallback_model.clone();
                }
                let req_fallback = OllamaEmbedRequest {
                    model: fallback_model,
                    input: input_val,
                    truncate: Some(true),
                    keep_alive: Some("30m".to_string()),
                    options: Some(embed_opts),
                };
                self.client
                    .post(&url)
                    .json(&req_fallback)
                    .send()
                    .await
                    .map_err(|e| RuntimeError::OllamaConnection(e.to_string()))?
            } else {
                res
            }
        } else {
            res
        };

        if !res.status().is_success() {
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            return Err(RuntimeError::Inference(format!(
                "Ollama error {status}: {text}"
            )));
        }

        let parsed: OllamaEmbedResponse = res
            .json()
            .await
            .map_err(|e| RuntimeError::Serialization(e.to_string()))?;

        Ok(parsed.embeddings)
    }

    async fn call_embed(&self, input_val: serde_json::Value) -> Result<Vec<f32>, RuntimeError> {
        let embeddings = self.call_embed_batch(input_val).await?;
        embeddings
            .into_iter()
            .next()
            .ok_or_else(|| RuntimeError::Inference("Empty embedding returned".to_string()))
    }
}

#[async_trait]
impl EmbeddingAdapter for OllamaEmbeddingAdapter {
    async fn embed_text(&self, text: &str, is_query: bool) -> Result<Vec<f32>, RuntimeError> {
        let prefixed = Self::format_prefix(text, is_query);
        self.call_embed(serde_json::Value::String(prefixed)).await
    }

    async fn embed_image(
        &self,
        image_bytes: &[u8],
        _is_query: bool,
    ) -> Result<Vec<f32>, RuntimeError> {
        if self.is_media_unsupported() {
            return Err(RuntimeError::Inference("Media embedding unsupported".into()));
        }
        let payload = serde_json::json!([{ "image": to_base64(image_bytes) }]);
        self.call_embed(payload).await.inspect_err(|e| {
            if matches!(e, RuntimeError::Inference(_)) {
                self.media_unsupported.store(true, Ordering::Relaxed);
            }
        })
    }

    async fn embed_audio(
        &self,
        audio_bytes: &[u8],
        _is_query: bool,
    ) -> Result<Vec<f32>, RuntimeError> {
        if self.is_media_unsupported() {
            return Err(RuntimeError::Inference("Media embedding unsupported".into()));
        }
        let payload = serde_json::json!([{ "audio": to_base64(audio_bytes) }]);
        self.call_embed(payload).await.inspect_err(|e| {
            if matches!(e, RuntimeError::Inference(_)) {
                self.media_unsupported.store(true, Ordering::Relaxed);
            }
        })
    }

    fn dimension(&self) -> usize {
        self.dimension
    }

    fn model_tag(&self) -> &str {
        &self.initial_tag
    }
}
