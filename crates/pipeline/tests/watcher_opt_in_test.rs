use founderos_pipeline::WatcherManager;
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
