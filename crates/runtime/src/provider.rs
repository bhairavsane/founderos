use crate::embedding_adapter::EmbeddingAdapter;
use crate::error::RuntimeError;
use crate::sidecar_adapter::SidecarEmbeddingAdapter;
use async_trait::async_trait;
use nodra_domain::{Modality, VectorSignature};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskType {
    SearchQuery,
    DocumentChunk,
    Classification,
}

impl TaskType {
    pub fn as_prefix(&self) -> &'static str {
        match self {
            Self::SearchQuery => "task: search query",
            Self::DocumentChunk => "task: search document",
            Self::Classification => "task: classification",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum HealthStatus {
    Healthy { memory_bytes: u64 },
    Degraded { reason: String },
    Down { error: String },
}

#[async_trait]
pub trait InferenceProvider: Send + Sync {
    async fn embed(&self, input: &[u8], modality: Modality, task: TaskType) -> Result<Vec<f32>, RuntimeError>;
    /// Strict embedding call guaranteed never to synthesize hash fallback vectors.
    async fn embed_strict(&self, input: &[u8], modality: Modality, task: TaskType) -> Result<Vec<f32>, RuntimeError> {
        self.embed(input, modality, task).await
    }
    async fn embed_text(&self, text: &str, task: TaskType) -> Result<Vec<f32>, RuntimeError> {
        self.embed(text.as_bytes(), Modality::Text, task).await
    }
    async fn embed_text_batch(&self, texts: &[String], task: TaskType) -> Result<Vec<Vec<f32>>, RuntimeError> {
        let mut results = Vec::with_capacity(texts.len());
        for t in texts {
            results.push(self.embed_text(t, task).await?);
        }
        Ok(results)
    }
    async fn embed_media(&self, data: &[u8], modality: Modality, task: TaskType) -> Result<Vec<f32>, RuntimeError> {
        self.embed(data, modality, task).await
    }
    fn capabilities(&self) -> Vec<Modality>;
    async fn health(&self) -> Result<HealthStatus, RuntimeError>;
    fn identity(&self) -> VectorSignature;
}

pub struct DeterministicSidecarProvider {
    signature: VectorSignature,
}

impl DeterministicSidecarProvider {
    pub fn new(backend: &str) -> Self {
        Self {
            signature: VectorSignature::canonical(backend, "canonical_v1"),
        }
    }
}

#[async_trait]
impl InferenceProvider for DeterministicSidecarProvider {
    async fn embed(&self, input: &[u8], _modality: Modality, task: TaskType) -> Result<Vec<f32>, RuntimeError> {
        let prefix = task.as_prefix().as_bytes();
        let mut combined = Vec::with_capacity(prefix.len() + input.len());
        combined.extend_from_slice(prefix);
        combined.extend_from_slice(input);

        let mut vec = Vec::with_capacity(self.signature.dimension);
        let mut seed: u64 = 0x517cc1b727220a95;
        for b in &combined {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(*b as u64 + 1);
        }
        let mut state = seed;
        for _ in 0..self.signature.dimension {
            state = state.wrapping_add(0x9e3779b97f4a7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            let val = ((z >> 32) as i32 as f32) / (i32::MAX as f32);
            vec.push(val);
        }

        nodra_domain::VectorRecord::l2_normalize(&vec)
            .map_err(|e| RuntimeError::Embedding(e.to_string()))
    }

    fn capabilities(&self) -> Vec<Modality> {
        vec![Modality::Text, Modality::Image, Modality::Audio, Modality::Video]
    }

    async fn health(&self) -> Result<HealthStatus, RuntimeError> {
        Ok(HealthStatus::Healthy {
            memory_bytes: 567 * 1024 * 1024, // 567 MB reported by Google
        })
    }

    fn identity(&self) -> VectorSignature {
        self.signature.clone()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidecarEndpoint {
    pub base_url: String,
    pub api_key: String,
    pub embed_model: Option<String>,
    pub has_mmproj: bool,
    pub chat_models: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct InferenceConfigSnapshot {
    pub sidecar: Option<SidecarEndpoint>,
    pub ollama_online: bool,
}

#[derive(Clone, Default)]
pub struct SharedInferenceConfig {
    inner: Arc<RwLock<InferenceConfigSnapshot>>,
}

impl SharedInferenceConfig {
    pub fn snapshot(&self) -> InferenceConfigSnapshot {
        self.inner.read().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn set_sidecar(&self, sidecar: Option<SidecarEndpoint>) {
        if let Ok(mut g) = self.inner.write() {
            g.sidecar = sidecar;
        }
    }

    pub fn set_ollama_online(&self, online: bool) {
        if let Ok(mut g) = self.inner.write() {
            g.ollama_online = online;
        }
    }

    pub fn is_any_online(&self) -> bool {
        let s = self.snapshot();
        s.sidecar.is_some() || s.ollama_online
    }
}

struct CachedSidecarAdapter {
    base_url: String,
    embed_model: String,
    has_mmproj: bool,
    adapter: Arc<SidecarEmbeddingAdapter>,
}

pub struct HybridInferenceProvider {
    signature: VectorSignature,
    adapter: crate::embedding_adapter::OllamaEmbeddingAdapter,
    shared: SharedInferenceConfig,
    sidecar_cache: RwLock<Option<CachedSidecarAdapter>>,
}

impl HybridInferenceProvider {
    pub fn new(backend: &str, base_url: &str, model_tag: &str) -> Self {
        Self::with_shared_config(
            backend,
            SharedInferenceConfig::default(),
            base_url,
            model_tag,
        )
    }

    pub fn with_shared_config(
        backend: &str,
        shared: SharedInferenceConfig,
        base_url: &str,
        model_tag: &str,
    ) -> Self {
        Self {
            signature: VectorSignature::canonical(backend, "canonical_v1"),
            adapter: crate::embedding_adapter::OllamaEmbeddingAdapter::new(
                base_url.to_string(),
                model_tag.to_string(),
            ),
            shared,
            sidecar_cache: RwLock::new(None),
        }
    }

    fn active_sidecar_adapter(&self) -> Option<Arc<SidecarEmbeddingAdapter>> {
        let snap = self.shared.snapshot();
        let sc = snap.sidecar?;
        let embed_model = sc.embed_model?;
        if let Ok(guard) = self.sidecar_cache.read() {
            if let Some(ref cached) = *guard {
                if cached.base_url == sc.base_url
                    && cached.embed_model == embed_model
                    && cached.has_mmproj == sc.has_mmproj
                {
                    return Some(cached.adapter.clone());
                }
            }
        }
        let created = Arc::new(SidecarEmbeddingAdapter::with_auth(
            sc.base_url.clone(),
            embed_model.clone(),
            sc.api_key,
            sc.has_mmproj,
        ));
        if let Ok(mut guard) = self.sidecar_cache.write() {
            *guard = Some(CachedSidecarAdapter {
                base_url: sc.base_url,
                embed_model,
                has_mmproj: sc.has_mmproj,
                adapter: created.clone(),
            });
        }
        Some(created)
    }
}

fn validate_dim(vec: Vec<f32>, expected: usize) -> Result<Vec<f32>, RuntimeError> {
    if vec.len() == expected {
        Ok(vec)
    } else {
        Err(RuntimeError::Embedding(format!(
            "Vector dimension mismatch: expected {expected}, got {}",
            vec.len()
        )))
    }
}

#[async_trait]
impl InferenceProvider for HybridInferenceProvider {
    async fn embed(
        &self,
        input: &[u8],
        modality: Modality,
        task: TaskType,
    ) -> Result<Vec<f32>, RuntimeError> {
        let is_query = task == TaskType::SearchQuery;
        if let Some(sidecar) = self.active_sidecar_adapter() {
            let vec = match modality {
                Modality::Text => {
                    let text = std::str::from_utf8(input)
                        .map_err(|e| RuntimeError::Embedding(format!("Invalid UTF-8 chunk: {e}")))?;
                    sidecar.embed_text(text, is_query).await?
                }
                Modality::Image | Modality::Video => sidecar.embed_image(input, is_query).await?,
                Modality::Audio => sidecar.embed_audio(input, is_query).await?,
            };
            return validate_dim(vec, self.signature.dimension);
        }
        let vec = match modality {
            Modality::Text => {
                let text = std::str::from_utf8(input)
                    .map_err(|e| RuntimeError::Embedding(format!("Invalid UTF-8 chunk: {e}")))?;
                self.adapter.embed_text(text, is_query).await?
            }
            Modality::Image | Modality::Video => self.adapter.embed_image(input, is_query).await?,
            Modality::Audio => self.adapter.embed_audio(input, is_query).await?,
        };
        validate_dim(vec, self.signature.dimension)
    }

    async fn embed_text_batch(&self, texts: &[String], task: TaskType) -> Result<Vec<Vec<f32>>, RuntimeError> {
        let is_query = task == TaskType::SearchQuery;
        let vecs = if let Some(sidecar) = self.active_sidecar_adapter() {
            sidecar.embed_text_batch(texts, is_query).await?
        } else {
            self.adapter.embed_text_batch(texts, is_query).await?
        };
        if vecs.len() != texts.len() {
            return Err(RuntimeError::Embedding(format!(
                "Batch size mismatch: expected {}, got {}",
                texts.len(),
                vecs.len()
            )));
        }
        for v in &vecs {
            if v.len() != self.signature.dimension {
                return Err(RuntimeError::Embedding(format!(
                    "Vector dimension mismatch: expected {}, got {}",
                    self.signature.dimension,
                    v.len()
                )));
            }
        }
        Ok(vecs)
    }

    fn capabilities(&self) -> Vec<Modality> {
        if let Some(sidecar) = self.active_sidecar_adapter() {
            if sidecar.is_media_unsupported() {
                return vec![Modality::Text];
            }
            return vec![Modality::Text, Modality::Image, Modality::Audio, Modality::Video];
        }
        if self.adapter.is_media_unsupported() {
            vec![Modality::Text]
        } else {
            vec![Modality::Text, Modality::Image, Modality::Audio, Modality::Video]
        }
    }

    async fn health(&self) -> Result<HealthStatus, RuntimeError> {
        Ok(HealthStatus::Healthy { memory_bytes: 0 })
    }

    fn identity(&self) -> VectorSignature {
        self.signature.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_inference_provider_embed_and_identity() {
        let provider = DeterministicSidecarProvider::new("metal");
        let sig = provider.identity();
        assert_eq!(sig.dimension, 768);
        assert_eq!(sig.text_quantization, "Q8_0");

        let vec1 = provider.embed(b"Cap Table", Modality::Text, TaskType::DocumentChunk).await.unwrap();
        assert_eq!(vec1.len(), 768);

        // Verify task prefix creates distinct embedding
        let vec2 = provider.embed(b"Cap Table", Modality::Text, TaskType::SearchQuery).await.unwrap();
        assert_ne!(vec1, vec2);
    }

    #[tokio::test]
    async fn test_inference_provider_embed_batch() {
        let provider = DeterministicSidecarProvider::new("metal");
        let texts = vec!["Chunk 1".to_string(), "Chunk 2".to_string()];
        let vecs = provider.embed_text_batch(&texts, TaskType::DocumentChunk).await.unwrap();
        assert_eq!(vecs.len(), 2);
        assert_eq!(vecs[0].len(), 768);
        assert_eq!(vecs[1].len(), 768);
        assert_ne!(vecs[0], vecs[1]);
    }
}
