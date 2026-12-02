use founderos_domain::Asset;
use founderos_pipeline::WatcherQueue;
use founderos_storage::SqliteStorage;
use std::io::Write;
use std::path::PathBuf;

#[test]
fn test_watcher_queue_capacity_bounds() {
    let queue = WatcherQueue::new(3);

    assert!(queue.push(PathBuf::from("/file1.txt"), "event 1"));
    assert!(queue.push(PathBuf::from("/file2.txt"), "event 2"));
    assert!(queue.push(PathBuf::from("/file3.txt"), "event 3"));

    // Exceed capacity
    let overflow = queue.push(PathBuf::from("/file4.txt"), "event 4");
    assert!(!overflow, "Push beyond capacity must be rejected");
    assert_eq!(queue.len(), 3);
}

#[tokio::test]
async fn test_reconciliation_repairs_dropped_event_and_logs_activity() {
    let storage = SqliteStorage::open_in_memory().unwrap();
    let queue = WatcherQueue::new(50);

    let temp_dir = std::env::temp_dir().join(format!("founderos_reconcile_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();

    let file_known = temp_dir.join("known.txt");
    let file_missed = temp_dir.join("missed.txt");

    {
        let mut f1 = std::fs::File::create(&file_known).unwrap();
        f1.write_all(b"already indexed file").unwrap();

        let mut f2 = std::fs::File::create(&file_missed).unwrap();
        f2.write_all(b"dropped event file on disk").unwrap();
    }

    // Only register file_known in SQLite
    let asset = Asset::new(
        file_known.to_string_lossy().to_string(),
        "known.txt".to_string(),
        "text/plain".to_string(),
        100,
        "hash".to_string(),
    );
    storage.insert_asset(&asset).unwrap();

    // Run reconciliation scan
    let repaired = queue.reconcile_folder(&temp_dir, &storage).unwrap();

    assert_eq!(repaired.len(), 1, "Must find exactly 1 missed file");
    assert_eq!(repaired[0], file_missed);

    // Queue must now contain the missed file
    assert_eq!(queue.len(), 1);
    assert_eq!(queue.pop().unwrap(), file_missed);

    // Check activity log: contains file_path and reason without document content
    let activity = queue.get_recent_activity();
    assert!(!activity.is_empty());
    let last = activity.last().unwrap();
    assert_eq!(last.action, "queued");
    assert_eq!(last.reason, "reconciliation repair");
    assert!(last.file_path.contains("missed.txt"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}
