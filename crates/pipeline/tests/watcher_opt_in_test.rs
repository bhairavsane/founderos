use founderos_domain::VectorSignature;
use founderos_pipeline::{DebouncedWatchQueue, IngestionPipeline, WatcherManager, WatcherService};
use founderos_runtime::HybridInferenceProvider;
use founderos_storage::{MmapVectorStore, SqliteStorage};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

#[tokio::test]
async fn test_watcher_starts_with_zero_handles_and_supports_opt_in() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let manager = WatcherManager::new(tx).unwrap();

    // 1. Initial invariant: nothing is watched by default
    assert_eq!(
        manager.active_watch_count(),
        0,
        "No folders should be watched by default"
    );
    assert!(manager.list_watched_folders().is_empty());

    // 2. Opt-in to watch a specific temporary folder
    let temp_dir =
        std::env::temp_dir().join(format!("founderos_watch_opt_in_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();

    manager.watch_folder(&temp_dir).unwrap();
    assert_eq!(
        manager.active_watch_count(),
        1,
        "Should have 1 active watch handle after opt-in"
    );

    let list = manager.list_watched_folders();
    assert_eq!(list.len(), 1);
    assert!(
        !list[0].is_paused,
        "Newly added folder should not be paused by default"
    );

    // 3. Pause folder
    manager.pause_folder(&temp_dir).unwrap();
    let list_paused = manager.list_watched_folders();
    assert!(list_paused[0].is_paused, "Folder should be marked paused");

    // 4. Resume folder
    manager.resume_folder(&temp_dir).unwrap();
    let list_resumed = manager.list_watched_folders();
    assert!(
        !list_resumed[0].is_paused,
        "Folder should be marked unpaused"
    );

    // 5. Remove folder (unwatch)
    manager.unwatch_folder(&temp_dir).unwrap();
    assert_eq!(
        manager.active_watch_count(),
        0,
        "Active watch count must return to 0 after unwatch"
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn watcher_service_start_outside_tokio_returns_error_not_panic() {
    let dir = std::env::temp_dir().join(format!("founderos_watch_no_rt_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let storage = SqliteStorage::open_in_memory().unwrap();
    let vec_repo = Arc::new(MmapVectorStore::new(dir.join("idx.slab"), sig));
    let provider = Arc::new(HybridInferenceProvider::new("cpu", "http://127.0.0.1:11434", "founderos-embed"));
    let pipeline = Arc::new(IngestionPipeline::new(storage, vec_repo, provider));
    let queue = Arc::new(DebouncedWatchQueue::new(Duration::from_millis(50), 32, 4));
    let res = WatcherService::start(pipeline, queue);
    assert!(res.is_err(), "WatcherService::start outside Tokio must return Err rather than panicking");
    let _ = std::fs::remove_dir_all(&dir);
}
