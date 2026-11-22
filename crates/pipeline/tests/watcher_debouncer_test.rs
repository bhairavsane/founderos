use founderos_pipeline::{check_file_stability, is_ignored_path, PathDebouncer};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

#[tokio::test]
async fn test_atomic_save_sequence_debounces_to_single_event() {
    let debouncer = PathDebouncer::new(Duration::from_millis(80));
    let target_file = PathBuf::from("/workspace/tacitly/notes.txt");

    // Simulate an editor atomic save sequence:
    // 1. Create temporary file
    debouncer.record_event(PathBuf::from("/workspace/tacitly/notes.txt.tmp"));
    // 2. Overwrite target file
    debouncer.record_event(target_file.clone());
    // 3. Flush target file
    debouncer.record_event(target_file.clone());
    // 4. Change attributes on target file
    debouncer.record_event(target_file.clone());

    // Immediately check: not ready yet (duration hasn't elapsed)
    let immediate = debouncer.take_ready_paths();
    assert!(
        immediate.is_empty(),
        "Should not be ready before debounce duration"
    );

    // Wait 100ms
    tokio::time::sleep(Duration::from_millis(100)).await;

    // After debounce window settles: exactly ONE event for the target file
    let ready = debouncer.take_ready_paths();
    assert_eq!(
        ready.len(),
        1,
        "Atomic save sequence must produce exactly 1 ready event"
    );
    assert_eq!(ready[0], target_file);

    // Queue should now be empty
    assert_eq!(debouncer.pending_count(), 0);
}

#[test]
fn test_ignored_patterns_never_enter_queue() {
    let debouncer = PathDebouncer::new(Duration::from_millis(50));

    let ignored_samples = [
        "/repo/.git/index",
        "/repo/node_modules/pkg/index.js",
        "/repo/target/debug/app.exe",
        "/repo/.env",
        "/repo/.env.local",
        "/repo/id_rsa",
        "/repo/secret_key.pem",
        "/repo/.DS_Store",
        "/repo/archive.part",
        "/repo/download.crdownload",
    ];

    for path in &ignored_samples {
        let p = PathBuf::from(path);
        assert!(
            is_ignored_path(&p),
            "Path should be classified as ignored: {path}"
        );
        let accepted = debouncer.record_event(p);
        assert!(!accepted, "Ignored path must not be recorded");
    }

    assert_eq!(
        debouncer.pending_count(),
        0,
        "No ignored files should reach pending queue"
    );
}

#[tokio::test]
async fn test_file_stability_check_on_stable_and_growing_file() {
    let temp_file =
        std::env::temp_dir().join(format!("founderos_stability_{}.txt", std::process::id()));
    {
        let mut f = std::fs::File::create(&temp_file).unwrap();
        f.write_all(b"initial payload").unwrap();
    }

    // 1. Static file is stable
    let stable = check_file_stability(&temp_file, Duration::from_millis(20)).await;
    assert!(stable, "Unchanging file must pass stability check");

    // 2. Growing file is unstable during writes
    let path_clone = temp_file.clone();
    let writer_handle = tokio::spawn(async move {
        for _ in 0..5 {
            tokio::time::sleep(Duration::from_millis(10)).await;
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&path_clone) {
                let _ = f.write_all(b" more chunks...");
            }
        }
    });

    let unstable = check_file_stability(&temp_file, Duration::from_millis(30)).await;
    let _ = writer_handle.await;

    assert!(!unstable, "Actively growing file must fail stability check");
    let _ = std::fs::remove_file(&temp_file);
}
