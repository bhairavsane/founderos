use crate::embedding_adapter::{to_base64, EmbeddingAdapter};
use crate::error::RuntimeError;
use async_trait::async_trait;
use nodra_domain::VectorRecord;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct SidecarEmbeddingAdapter {
    sidecar_path: String,
    model_tag: String,
    api_key: String,
    media_unsupported: AtomicBool,
    dimension: usize,
    client: reqwest::Client,
}

impl SidecarEmbeddingAdapter {
    pub fn new(sidecar_path: String, model_tag: String) -> Self {
        Self::with_auth(sidecar_path, model_tag, String::new(), true)
    }

    pub fn with_auth(
        sidecar_path: String,
        model_tag: String,
        api_key: String,
        media_supported: bool,
    ) -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(2))
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            sidecar_path,
            model_tag,
            api_key,
            media_unsupported: AtomicBool::new(!media_supported),
            dimension: VectorRecord::CANONICAL_DIM,
            client,
        }
    }

    pub fn sidecar_path(&self) -> &str {
        &self.sidecar_path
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

    fn detect_image_mime(bytes: &[u8]) -> &'static str {
        if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
            "image/png"
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            "image/webp"
        } else if bytes.starts_with(b"GIF8") {
            "image/gif"
        } else {
            "image/jpeg"
        }
    }

    fn detect_audio_format(bytes: &[u8]) -> &'static str {
        if bytes.starts_with(b"RIFF") {
            "wav"
        } else if bytes.starts_with(b"fLaC") {
            "flac"
        } else {
            "mp3"
        }
    }

    pub async fn embed_text_batch(
        &self,
        texts: &[String],
        is_query: bool,
    ) -> Result<Vec<Vec<f32>>, RuntimeError> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let prefixed: Vec<serde_json::Value> = texts
            .iter()
            .map(|t| serde_json::Value::String(Self::format_prefix(t, is_query)))
            .collect();
        self.call_http_embed_batch(serde_json::Value::Array(prefixed))
            .await
    }

    async fn call_http_embed_batch(
        &self,
        input: serde_json::Value,
    ) -> Result<Vec<Vec<f32>>, RuntimeError> {
        if !self.sidecar_path.starts_with("http://") && !self.sidecar_path.starts_with("https://") {
            return Err(RuntimeError::Inference(
                "Sidecar endpoint not running (start SidecarServer first)".into(),
            ));
        }
        let url = format!("{}/v1/embeddings", self.sidecar_path.trim_end_matches('/'));
        let body = serde_json::json!({
            "model": self.model_tag,
            "input": input,
            "encoding_format": "float"
        });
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
            return Err(RuntimeError::Inference(format!(
                "Sidecar HTTP {status}: {err_txt}"
            )));
        }
        let json = res
            .json::<serde_json::Value>()
            .await
            .map_err(|e| RuntimeError::Serialization(e.to_string()))?;
        let data = json
            .get("data")
            .and_then(|d| d.as_array())
            .ok_or_else(|| RuntimeError::Serialization("Missing sidecar embedding data".into()))?;

        let mut indexed: Vec<(usize, Vec<f32>)> = Vec::with_capacity(data.len());
        for (fallback_idx, item) in data.iter().enumerate() {
            let idx = item
                .get("index")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize)
                .unwrap_or(fallback_idx);
            let vec_arr = item
                .get("embedding")
                .and_then(|e| e.as_array())
                .ok_or_else(|| {
                    RuntimeError::Serialization("Missing sidecar embedding vector".into())
                })?;
            let parsed: Vec<f32> = vec_arr
                .iter()
                .filter_map(|v| v.as_f64().map(|f| f as f32))
                .collect();
            if parsed.len() != self.dimension {
                return Err(RuntimeError::Embedding(format!(
                    "Sidecar dimension mismatch: expected {}, got {}",
                    self.dimension,
                    parsed.len()
                )));
            }
            indexed.push((idx, parsed));
        }
        indexed.sort_by_key(|(idx, _)| *idx);
        Ok(indexed.into_iter().map(|(_, v)| v).collect())
    }

    async fn call_http_embed_single(
        &self,
        input: serde_json::Value,
    ) -> Result<Vec<f32>, RuntimeError> {
        self.call_http_embed_batch(input)
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| RuntimeError::Inference("Empty sidecar embedding returned".into()))
    }
}

#[async_trait]
impl EmbeddingAdapter for SidecarEmbeddingAdapter {
    async fn embed_text(&self, text: &str, is_query: bool) -> Result<Vec<f32>, RuntimeError> {
        let prefixed = Self::format_prefix(text, is_query);
        self.call_http_embed_single(serde_json::Value::String(prefixed))
            .await
    }

    async fn embed_image(
        &self,
        image_bytes: &[u8],
        _is_query: bool,
    ) -> Result<Vec<f32>, RuntimeError> {
        if self.is_media_unsupported() {
            return Err(RuntimeError::Inference(
                "Sidecar image embedding requires multimodal projector".into(),
            ));
        }
        let mime = Self::detect_image_mime(image_bytes);
        let data_uri = format!("data:{mime};base64,{}", to_base64(image_bytes));
        let payload = serde_json::json!([{
            "content": [{
                "type": "image_url",
                "image_url": { "url": data_uri }
            }]
        }]);
        self.call_http_embed_single(payload)
            .await
            .inspect_err(|e| {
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
            return Err(RuntimeError::Inference(
                "Sidecar audio embedding requires multimodal projector".into(),
            ));
        }
        let fmt = Self::detect_audio_format(audio_bytes);
        let payload = serde_json::json!([{
            "content": [{
                "type": "input_audio",
                "input_audio": { "data": to_base64(audio_bytes), "format": fmt }
            }]
        }]);
        self.call_http_embed_single(payload)
            .await
            .inspect_err(|e| {
                if matches!(e, RuntimeError::Inference(_)) {
                    self.media_unsupported.store(true, Ordering::Relaxed);
                }
            })
    }

    fn dimension(&self) -> usize {
        self.dimension
    }
    fn model_tag(&self) -> &str {
        &self.model_tag
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sidecar_fails_closed_when_not_started() {
        let adapter = SidecarEmbeddingAdapter::new(
            "/usr/local/bin/llama-sidecar".to_string(),
            "embeddinggemma-2:740m".to_string(),
        );
        let err = adapter.embed_text("sample founder pitch deck", true).await;
        assert!(
            err.is_err(),
            "Unstarted sidecar must fail closed instead of synthesizing random vectors"
        );
    }
}
