use async_trait::async_trait;
use founderos_domain::{Modality, VectorSignature};
use founderos_pipeline::{FileScanner, IndexingProgress, IndexingQueue, IngestionPipeline, ProgressPublisher};
use founderos_runtime::{DeterministicSidecarProvider, HealthStatus, InferenceProvider, RuntimeError, TaskType};
use founderos_storage::{InMemoryVectorStore, SqliteStorage, VectorRepository};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

struct CountingProvider {
    inner: DeterministicSidecarProvider,
    batch_calls: AtomicUsize,
    single_calls: AtomicUsize,
    texts_embedded: AtomicUsize,
}

impl CountingProvider {
    fn new() -> Self {
        Self {
            inner: DeterministicSidecarProvider::new("cpu"),
            batch_calls: AtomicUsize::new(0),
            single_calls: AtomicUsize::new(0),
            texts_embedded: AtomicUsize::new(0),
        }
    }

    fn reset_counts(&self) {
        self.batch_calls.store(0, Ordering::SeqCst);
        self.single_calls.store(0, Ordering::SeqCst);
        self.texts_embedded.store(0, Ordering::SeqCst);
    }
}

#[async_trait]
impl InferenceProvider for CountingProvider {
    async fn embed(&self, input: &[u8], modality: Modality, task: TaskType) -> Result<Vec<f32>, RuntimeError> {
        self.single_calls.fetch_add(1, Ordering::SeqCst);
        self.inner.embed(input, modality, task).await
    }

    async fn embed_text_batch(&self, texts: &[String], task: TaskType) -> Result<Vec<Vec<f32>>, RuntimeError> {
        self.batch_calls.fetch_add(1, Ordering::SeqCst);
        self.texts_embedded.fetch_add(texts.len(), Ordering::SeqCst);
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
async fn test_incremental_skip_and_cross_file_batching() {
    let dir = std::env::temp_dir().join(format!("founderos_perf_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let db_path = dir.join("test.db");
    let storage = SqliteStorage::open(db_path.to_str().unwrap()).unwrap();
    let vector_repo = Arc::new(InMemoryVectorStore::new(VectorSignature::canonical("cpu", "canonical_v1")));
    let provider = Arc::new(CountingProvider::new());
    let pipeline = Arc::new(IngestionPipeline::new(storage.clone(), vector_repo.clone(), provider.clone()));
    let queue = IndexingQueue::new(pipeline);

    for i in 0..25 {
        fs::write(dir.join(format!("doc_{i:02}.txt")), format!("FounderOS strategic record {i}")).unwrap();
    }

    // First pass: 25 separate small text files should pack into 1 cross-file batch call!
    let files = FileScanner::default().scan_directory(&dir).unwrap();
    assert_eq!(files.len(), 25);
    let initial = IndexingProgress::new_initial("run-1".into());
    let (pub1, _rx1) = ProgressPublisher::new(initial, 50);
    let count1 = queue.process_batch(files, Some(pub1), "run-1".into()).await.unwrap();
    assert_eq!(count1, 25);
    assert_eq!(provider.batch_calls.load(Ordering::SeqCst), 1, "25 small files must coalesce into 1 HTTP batch");
    assert_eq!(provider.texts_embedded.load(Ordering::SeqCst), 25);
    assert_eq!(storage.list_all_assets().unwrap().len(), 25);

    // Second pass: unchanged files must incur ZERO embedding calls and create ZERO duplicate DB rows!
    provider.reset_counts();
    let files2 = FileScanner::default().scan_directory(&dir).unwrap();
    let (pub2, _rx2) = ProgressPublisher::new(IndexingProgress::new_initial("run-2".into()), 50);
    let count2 = queue.process_batch(files2, Some(pub2), "run-2".into()).await.unwrap();
    assert_eq!(count2, 25);
    assert_eq!(provider.batch_calls.load(Ordering::SeqCst), 0, "Unchanged files must skip embedding completely");
    assert_eq!(storage.list_all_assets().unwrap().len(), 25, "Re-indexing must not create duplicate assets");

    // Third pass: modify 1 file size -> ONLY that 1 file re-embeds, total assets stays 25!
    provider.reset_counts();
    fs::write(dir.join("doc_05.txt"), "FounderOS updated longer strategic record with new revenue metrics").unwrap();
    let files3 = FileScanner::default().scan_directory(&dir).unwrap();
    let (pub3, _rx3) = ProgressPublisher::new(IndexingProgress::new_initial("run-3".into()), 50);
    queue.process_batch(files3, Some(pub3), "run-3".into()).await.unwrap();
    assert_eq!(provider.batch_calls.load(Ordering::SeqCst), 1);
    assert_eq!(provider.texts_embedded.load(Ordering::SeqCst), 1);
    assert_eq!(storage.list_all_assets().unwrap().len(), 25);
    assert_eq!(vector_repo.count().await.unwrap(), 25);

    drop(queue);
    drop(storage);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_bloat_and_lockfile_exclusions() {
    let dir = std::env::temp_dir().join(format!("founderos_bloat_filter_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("graphify-out")).unwrap();
    fs::create_dir_all(dir.join(".next")).unwrap();

    fs::write(dir.join("notes.md"), "Important architecture doc").unwrap();
    fs::write(dir.join("config.json"), r#"{"name": "app"}"#).unwrap();
    fs::write(dir.join("package-lock.json"), "{}").unwrap();
    fs::write(dir.join("Cargo.lock"), "").unwrap();
    fs::write(dir.join("diagram.svg"), "<svg></svg>").unwrap();
    fs::write(dir.join("bundle.min.js"), "console.log(1)").unwrap();
    fs::write(dir.join("server.log"), "log line").unwrap();
    fs::write(dir.join("graphify-out").join("graph.json"), "{}").unwrap();
    fs::write(dir.join(".next").join("build.js"), "x").unwrap();
    fs::write(dir.join("huge_dump.json"), "x".repeat(600 * 1024)).unwrap();

    let files = FileScanner::default().scan_directory(&dir).unwrap();
    let names: Vec<String> = files.into_iter().map(|f| f.name).collect();
    assert_eq!(names.len(), 2, "Unexpected files discovered: {names:?}");
    assert!(names.contains(&"notes.md".to_string()));
    assert!(names.contains(&"config.json".to_string()));

    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_wal_batched_throughput_and_zero_partial_on_cancel() {
    let dir = std::env::temp_dir().join(format!("founderos_wal_cancel_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let db_path = dir.join("wal_test.db");
    let storage = SqliteStorage::open(db_path.to_str().unwrap()).unwrap();
    let vector_repo = Arc::new(InMemoryVectorStore::new(VectorSignature::canonical("cpu", "canonical_v1")));
    let provider = Arc::new(CountingProvider::new());
    let pipeline = Arc::new(IngestionPipeline::new(storage.clone(), vector_repo.clone(), provider));
    let queue = Arc::new(IndexingQueue::new(pipeline));

    // Create 150 small files to verify WAL batched ingestion completes rapidly on disk.
    for i in 0..150 {
        fs::write(dir.join(format!("batch_{i:03}.txt")), format!("Operational note section {i}")).unwrap();
    }
    let files = FileScanner::default().scan_directory(&dir).unwrap();
    let t0 = std::time::Instant::now();
    let done = queue.process_batch(files, None, "wal-run".into()).await.unwrap();
    let elapsed_ms = t0.elapsed().as_millis();
    assert_eq!(done, 150);
    assert_eq!(vector_repo.count().await.unwrap(), 150);
    assert!(elapsed_ms < 5000, "WAL batched disk ingestion took too long: {elapsed_ms}ms");

    // Verify cancelling mid-run on new large file leaves ZERO partial chunks/assets.
    let large_path = dir.join("large_cancel.txt");
    fs::write(&large_path, "Detailed financial line item entry. ".repeat(3000)).unwrap();
    let new_files = FileScanner::default().scan_directory(&dir).unwrap();
    let q_clone = queue.clone();
    q_clone.cancel();
    let res = q_clone.process_batch(new_files, None, "cancel-run".into()).await.unwrap();
    assert_eq!(res, 0);
    assert_eq!(storage.list_all_assets().unwrap().len(), 150);

    drop(queue);
    drop(storage);
    let _ = fs::remove_dir_all(&dir);
}
