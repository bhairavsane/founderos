use founderos_domain::{Modality, VectorSignature};
use founderos_pipeline::{
    DiscoveredFile, IndexingProgress, IndexingQueue, IngestionPipeline, ProgressPublisher,
};
use founderos_runtime::DeterministicSidecarProvider;
use founderos_storage::{InMemoryVectorStore, SqliteStorage};
use std::fs;
use std::sync::Arc;

#[tokio::test]
async fn test_skipped_and_failed_fixtures_tracking() {
    let temp_dir = std::env::temp_dir().join("founderos_t1_3_test");
    fs::create_dir_all(&temp_dir).unwrap();

    // 1. Zero-byte file
    let zero_path = temp_dir.join("empty.txt");
    fs::write(&zero_path, b"").unwrap();

    // 2. Corrupt / unreadable file (simulated by missing or corrupted data)
    let corrupt_path = temp_dir.join("corrupt_doc.pdf");
    fs::write(&corrupt_path, b"%PDF-1.4 corrupt header without EOF").unwrap();

    // 3. Valid normal file
    let valid_path = temp_dir.join("valid.txt");
    fs::write(&valid_path, b"Valid business operational content").unwrap();

    let files = vec![
        DiscoveredFile {
            path: zero_path,
            name: "empty.txt".to_string(),
            mime_type: "text/plain".to_string(),
            modality: Modality::Text,
            size_bytes: 0,
        },
        DiscoveredFile {
            path: corrupt_path,
            name: "corrupt_doc.pdf".to_string(),
            mime_type: "application/pdf".to_string(),
            modality: Modality::Text,
            size_bytes: 35,
        },
        DiscoveredFile {
            path: valid_path,
            name: "valid.txt".to_string(),
            mime_type: "text/plain".to_string(),
            modality: Modality::Text,
            size_bytes: 34,
        },
    ];

    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let storage = SqliteStorage::open_in_memory().unwrap();
    let vector_repo = Arc::new(InMemoryVectorStore::new(sig));
    let provider = Arc::new(DeterministicSidecarProvider::new("cpu"));
    let pipeline = Arc::new(IngestionPipeline::new(storage, vector_repo, provider));
    let queue = IndexingQueue::new(pipeline);

    let run_id = "test-skipped-failed-1".to_string();
    let initial = IndexingProgress::new_initial(run_id.clone());
    let (publisher, mut rx) = ProgressPublisher::new(initial, 10);

    let completed = queue
        .process_batch(files, Some(publisher), run_id)
        .await
        .unwrap();

    let final_progress = rx.borrow_and_update().clone();
    println!("Final progress snapshot: {:?}", final_progress);

    assert_eq!(
        final_progress.skipped, 1,
        "Zero-byte file must be counted in skipped"
    );
    assert!(final_progress
        .issues
        .iter()
        .any(|i| i.file_name == "empty.txt" && i.reason.contains("Zero bytes")));
    assert_eq!(
        completed, 2,
        "Processed non-zero items (1 corrupt parsed via fallback + 1 valid)"
    );

    // Cleanup
    let _ = fs::remove_dir_all(&temp_dir);
}
