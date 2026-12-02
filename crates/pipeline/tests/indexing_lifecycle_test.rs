use founderos_domain::{Modality, VectorSignature};
use founderos_pipeline::{
    DiscoveredFile, IndexingProgress, IndexingQueue, IngestionPipeline, ProgressPublisher, RunState,
};
use founderos_runtime::DeterministicSidecarProvider;
use founderos_storage::{InMemoryVectorStore, SqliteStorage};
use std::sync::Arc;
use std::time::Duration;

fn create_test_files(dir: &std::path::Path, count: usize) -> Vec<DiscoveredFile> {
    (0..count)
        .map(|i| {
            let p = dir.join(format!("test_file_{i}.txt"));
            let _ = std::fs::write(&p, b"Test content for lifecycle indexing");
            DiscoveredFile {
                path: p,
                name: format!("test_file_{i}.txt"),
                mime_type: "text/plain".to_string(),
                modality: Modality::Text,
                size_bytes: 35,
            }
        })
        .collect()
}

fn setup_test_pipeline() -> (Arc<IngestionPipeline>, SqliteStorage) {
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let storage = SqliteStorage::open_in_memory().unwrap();
    let vector_repo = Arc::new(InMemoryVectorStore::new(sig));
    let provider = Arc::new(DeterministicSidecarProvider::new("cpu"));
    let pipeline = Arc::new(IngestionPipeline::new(
        storage.clone(),
        vector_repo,
        provider,
    ));
    (pipeline, storage)
}

#[tokio::test]
async fn test_indexing_pause_resume_lifecycle() {
    let temp_dir = std::env::temp_dir().join("founderos_lifecycle_pause");
    let _ = std::fs::create_dir_all(&temp_dir);
    let (pipeline, _storage) = setup_test_pipeline();
    let queue = Arc::new(IndexingQueue::new(pipeline));
    let files = create_test_files(&temp_dir, 20);

    let run_id = "lifecycle-run-1".to_string();
    let initial = IndexingProgress::new_initial(run_id.clone());
    let (publisher, _rx) = ProgressPublisher::new(initial, 10);

    let q_clone = queue.clone();
    let handle =
        tokio::spawn(async move { q_clone.process_batch(files, Some(publisher), run_id).await });

    // Pause after 10ms
    tokio::time::sleep(Duration::from_millis(10)).await;
    queue.set_paused(true);

    // Let it stay paused for 100ms
    tokio::time::sleep(Duration::from_millis(100)).await;

    // Resume
    queue.set_paused(false);

    let res = handle.await.expect("join failed").expect("batch failed");
    let _ = std::fs::remove_dir_all(&temp_dir);
    assert_eq!(res, 20, "All 20 files should complete after resume");
}

#[tokio::test]
async fn test_indexing_cancel_lifecycle() {
    let temp_dir = std::env::temp_dir().join("founderos_lifecycle_cancel");
    let _ = std::fs::create_dir_all(&temp_dir);
    let (pipeline, _storage) = setup_test_pipeline();
    let queue = Arc::new(IndexingQueue::new(pipeline));
    let files = create_test_files(&temp_dir, 50);

    let run_id = "cancel-run-1".to_string();
    let initial = IndexingProgress::new_initial(run_id.clone());
    let (publisher, mut rx) = ProgressPublisher::new(initial, 10);

    // Immediately cancel
    queue.cancel();

    let res = queue
        .process_batch(files, Some(publisher), run_id)
        .await
        .unwrap();
    let _ = std::fs::remove_dir_all(&temp_dir);
    assert_eq!(
        res, 0,
        "No files should be processed when cancelled beforehand"
    );

    // Watch channel should observe Cancelled state
    let mut observed_cancelled = false;
    while rx.changed().await.is_ok() {
        if rx.borrow().state == RunState::Cancelled {
            observed_cancelled = true;
            break;
        }
    }
    assert!(
        observed_cancelled,
        "Progress publisher must emit Cancelled state"
    );
}
