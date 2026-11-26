use async_trait::async_trait;
use founderos_domain::{AssetStatus, Modality, SearchQuery, VectorSignature};
use founderos_pipeline::{
    FileScanner, HybridRetriever, IndexingProgress, IndexingQueue, IngestionPipeline, ProgressPublisher,
};
use founderos_runtime::{
    DeterministicSidecarProvider, HealthStatus, HybridInferenceProvider, InferenceProvider,
    RuntimeError, TaskType,
};
use founderos_storage::{InMemoryVectorStore, SqliteStorage, VectorRepository};
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

struct ToggleableProvider {
    inner: DeterministicSidecarProvider,
    online: AtomicBool,
}

impl ToggleableProvider {
    fn new(online: bool) -> Self {
        Self {
            inner: DeterministicSidecarProvider::new("cpu"),
            online: AtomicBool::new(online),
        }
    }

    fn set_online(&self, online: bool) {
        self.online.store(online, Ordering::SeqCst);
    }
}

#[async_trait]
impl InferenceProvider for ToggleableProvider {
    async fn embed(&self, input: &[u8], modality: Modality, task: TaskType) -> Result<Vec<f32>, RuntimeError> {
        if !self.online.load(Ordering::SeqCst) {
            return Err(RuntimeError::OllamaConnection("Simulated offline engine".into()));
        }
        if std::str::from_utf8(input).is_ok_and(|s| s.contains("__POISON__")) {
            return Err(RuntimeError::Inference("Ollama error 400: invalid input".into()));
        }
        self.inner.embed(input, modality, task).await
    }

    async fn embed_text_batch(&self, texts: &[String], task: TaskType) -> Result<Vec<Vec<f32>>, RuntimeError> {
        if !self.online.load(Ordering::SeqCst) {
            return Err(RuntimeError::OllamaConnection("Simulated offline engine".into()));
        }
        if texts.iter().any(|t| t.contains("__POISON__")) {
            return Err(RuntimeError::Inference("Ollama error 400: batch contains poison chunk".into()));
        }
        self.inner.embed_text_batch(texts, task).await
    }

    fn capabilities(&self) -> Vec<Modality> {
        self.inner.capabilities()
    }

    async fn health(&self) -> Result<HealthStatus, RuntimeError> {
        self.inner.health().await
    }

    fn identity(&self) -> VectorSignature {
        self.inner.identity()
    }
}

#[tokio::test]
async fn pending_embed_offline_strict_provider_never_returns_hash_vectors() {
    let provider = HybridInferenceProvider::new("cpu", "http://127.0.0.1:9", "founderos-embed");
    let err_single = provider
        .embed(b"confidential pitch deck", Modality::Text, TaskType::DocumentChunk)
        .await;
    assert!(err_single.is_err(), "HybridInferenceProvider must error instead of emitting hash vectors");

    let err_batch = provider
        .embed_text_batch(&["offline note".to_string()], TaskType::DocumentChunk)
        .await;
    assert!(err_batch.is_err(), "Batch embed must error cleanly when Ollama is down");
}

#[tokio::test]
async fn pending_embed_saves_fts_immediately_and_backfills_on_recovery() {
    let dir = std::env::temp_dir().join(format!("founderos_pending_embed_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    fs::write(
        dir.join("runbook.txt"),
        "Emergency treasury quorum requires dual founder approval before wire release.",
    )
    .unwrap();

    let db_path = dir.join("test.db");
    let storage = SqliteStorage::open(db_path.to_str().unwrap()).unwrap();
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let vector_repo = Arc::new(InMemoryVectorStore::new(sig.clone()));
    let provider = Arc::new(ToggleableProvider::new(false));
    let pipeline = Arc::new(IngestionPipeline::new(storage.clone(), vector_repo.clone(), provider.clone()));
    let queue = IndexingQueue::new(pipeline.clone());

    let files = FileScanner::default().scan_directory(&dir).unwrap();
    let (pub1, _rx) = ProgressPublisher::new(IndexingProgress::new_initial("pending-run".into()), 10);
    let processed = queue.process_batch(files, Some(pub1), "pending-run".into()).await.unwrap();
    assert_eq!(processed, 1);

    // 1. Offline: zero vectors saved, pending_embed queued, asset Pending, FTS5 immediately searchable.
    assert_eq!(vector_repo.count().await.unwrap(), 0, "Zero fake vectors may be indexed offline");
    assert_eq!(storage.load_vectors_by_signature(&sig).unwrap().len(), 0);
    assert_eq!(storage.count_pending_embed_chunks().unwrap(), 1);
    let assets = storage.list_all_assets().unwrap();
    assert_eq!(assets[0].status, AssetStatus::Pending);

    let fts_hits = storage.search_fts("treasury quorum", 10).unwrap();
    assert_eq!(fts_hits.len(), 1, "Pending chunks must be searchable via FTS5 immediately");

    let retriever_offline = HybridRetriever::new(storage.clone(), vector_repo.clone(), provider.clone());
    let offline_results = retriever_offline
        .search(&SearchQuery {
            text: Some("treasury quorum".into()),
            media_bytes: None,
            target_modalities: vec![Modality::Text],
            limit: 5,
        })
        .await
        .unwrap();
    assert_eq!(offline_results.len(), 1, "HybridRetriever must return pending_embed FTS5 hits offline");

    // 2. Recovery: engine returns online -> backfill embeds chunk, promotes asset, updates vectors.
    provider.set_online(true);
    let backfilled = pipeline.backfill_pending_embeddings(16).await.unwrap();
    assert_eq!(backfilled, 1);
    assert_eq!(storage.count_pending_embed_chunks().unwrap(), 0);
    assert_eq!(storage.load_vectors_by_signature(&sig).unwrap().len(), 1);
    assert_eq!(vector_repo.count().await.unwrap(), 1);
    let assets_after = storage.list_all_assets().unwrap();
    assert_eq!(assets_after[0].status, AssetStatus::Indexed);

    let retriever = HybridRetriever::new(storage, vector_repo, provider);
    let results = retriever
        .search(&SearchQuery {
            text: Some("dual founder approval".into()),
            media_bytes: None,
            target_modalities: vec![Modality::Text],
            limit: 5,
        })
        .await
        .unwrap();
    assert_eq!(results.len(), 1);

    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn pending_embed_isolates_non_transient_poison_chunk_without_infinite_retry() {
    let dir = std::env::temp_dir().join(format!("founderos_poison_embed_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    fs::write(dir.join("good.txt"), "Valid strategic investor note").unwrap();
    fs::write(dir.join("bad.txt"), "Poisoned __POISON__ payload chunk").unwrap();

    let db_path = dir.join("poison.db");
    let storage = SqliteStorage::open(db_path.to_str().unwrap()).unwrap();
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let vector_repo = Arc::new(InMemoryVectorStore::new(sig.clone()));
    let provider = Arc::new(ToggleableProvider::new(false));
    let pipeline = Arc::new(IngestionPipeline::new(storage.clone(), vector_repo.clone(), provider.clone()));
    let queue = IndexingQueue::new(pipeline.clone());

    let files = FileScanner::default().scan_directory(&dir).unwrap();
    let (pub1, _rx) = ProgressPublisher::new(IndexingProgress::new_initial("poison-run".into()), 10);
    queue.process_batch(files, Some(pub1), "poison-run".into()).await.unwrap();
    assert_eq!(storage.count_pending_embed_chunks().unwrap(), 2);

    provider.set_online(true);
    let embedded = pipeline.backfill_pending_embeddings(16).await.unwrap();
    assert_eq!(embedded, 1, "Healthy chunk must embed while poison chunk is isolated");
    assert_eq!(storage.count_pending_embed_chunks().unwrap(), 0, "Failed chunk must stop retrying");
    assert_eq!(pipeline.backfill_pending_embeddings(16).await.unwrap(), 0);
    assert_eq!(storage.load_vectors_by_signature(&sig).unwrap().len(), 1);

    let _ = fs::remove_dir_all(&dir);
}
