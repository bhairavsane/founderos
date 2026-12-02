use crate::embedding_adapter::EmbeddingAdapter;
use crate::error::RuntimeError;
use async_trait::async_trait;
use founderos_domain::VectorRecord;

pub struct SidecarEmbeddingAdapter {
    sidecar_path: String,
    model_tag: String,
    dimension: usize,
    client: reqwest::Client,
}

impl SidecarEmbeddingAdapter {
    pub fn new(sidecar_path: String, model_tag: String) -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(2))
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            sidecar_path,
            model_tag,
            dimension: VectorRecord::CANONICAL_DIM,
            client,
        }
    }

    pub fn sidecar_path(&self) -> &str {
        &self.sidecar_path
    }

    async fn call_http_embed(&self, input: &str) -> Result<Vec<f32>, RuntimeError> {
        if !self.sidecar_path.starts_with("http://") && !self.sidecar_path.starts_with("https://") {
            return Err(RuntimeError::Inference(
                "Sidecar endpoint not running (start SidecarServer first)".into(),
            ));
        }
        let url = format!("{}/v1/embeddings", self.sidecar_path.trim_end_matches('/'));
        let body = serde_json::json!({ "model": self.model_tag, "input": input });
        let res = self
            .client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| RuntimeError::OllamaConnection(e.to_string()))?;
        if !res.status().is_success() {
            return Err(RuntimeError::Inference(format!("Sidecar HTTP {}", res.status())));
        }
        let json = res
            .json::<serde_json::Value>()
            .await
            .map_err(|e| RuntimeError::Serialization(e.to_string()))?;
        let vec = json
            .get("data")
            .and_then(|d| d.get(0))
            .and_then(|item| item.get("embedding"))
            .and_then(|e| e.as_array())
            .ok_or_else(|| RuntimeError::Serialization("Missing sidecar embedding vector".into()))?;
        let parsed: Vec<f32> = vec.iter().filter_map(|v| v.as_f64().map(|f| f as f32)).collect();
        if parsed.len() != self.dimension {
            return Err(RuntimeError::Embedding(format!(
                "Sidecar dimension mismatch: expected {}, got {}",
                self.dimension,
                parsed.len()
            )));
        }
        Ok(parsed)
    }
}

#[async_trait]
impl EmbeddingAdapter for SidecarEmbeddingAdapter {
    async fn embed_text(&self, text: &str, _is_query: bool) -> Result<Vec<f32>, RuntimeError> {
        self.call_http_embed(text).await
    }

    async fn embed_image(&self, _image_bytes: &[u8], _is_query: bool) -> Result<Vec<f32>, RuntimeError> {
        Err(RuntimeError::Inference("Sidecar image embedding requires multimodal endpoint".into()))
    }

    async fn embed_audio(&self, _audio_bytes: &[u8], _is_query: bool) -> Result<Vec<f32>, RuntimeError> {
        Err(RuntimeError::Inference("Sidecar audio embedding requires multimodal endpoint".into()))
    }

    fn dimension(&self) -> usize { self.dimension }
    fn model_tag(&self) -> &str { &self.model_tag }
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
        assert!(err.is_err(), "Unstarted sidecar must fail closed instead of synthesizing random vectors");
    }
}
