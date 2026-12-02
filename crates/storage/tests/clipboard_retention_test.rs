use founderos_domain::VectorSignature;
use founderos_storage::{MmapVectorStore, SqliteStorage, MAX_CLIPBOARD_TEXT_BYTES};
use std::path::PathBuf;

fn temp_store(name: &str) -> (PathBuf, SqliteStorage, MmapVectorStore, VectorSignature) {
    let dir = std::env::temp_dir().join(format!("founderos_clip_{name}_{}", uuid::Uuid::new_v4()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let storage = SqliteStorage::open(dir.join("clip.db").to_str().unwrap()).unwrap();
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let vec_store = MmapVectorStore::new(dir.join("clip.slab"), sig.clone());
    vec_store.init_from_storage(&storage).unwrap();
    (dir, storage, vec_store, sig)
}

#[test]
fn clipboard_retention_migration_idempotent_and_unix_0600_perms() {
    let (dir, storage, _, _) = temp_store("mig");
    drop(storage);
    let reopened = SqliteStorage::open(dir.join("clip.db").to_str().unwrap()).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(std::fs::metadata(dir.join("clip.db")).unwrap().permissions().mode() & 0o777, 0o600);
    }
    assert!(reopened.list_memory_items(0, 10).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clipboard_retention_hash_dedup_refreshes_expiry_and_caps_64kb() {
    let (dir, storage, _, _) = temp_store("dedup");
    let now = 1_700_000_000i64;
    let first = storage.upsert_memory_item("text", "Q4 hiring budget memo", Some("Notes"), None, now, 7 * 86_400).unwrap();
    let dedup = storage.upsert_memory_item("text", "Q4 hiring budget memo", Some("Notes"), None, now + 100, 30 * 86_400).unwrap();
    assert_eq!(first.id, dedup.id);
    assert_eq!(dedup.expires_at, now + 100 + 30 * 86_400);
    assert_eq!(storage.list_memory_items(now + 100, 10).unwrap().len(), 1);

    let huge = "x".repeat(MAX_CLIPBOARD_TEXT_BYTES + 2048);
    let capped = storage.upsert_memory_item("text", &huge, None, None, now + 200, 7 * 86_400).unwrap();
    assert!(capped.content.len() <= MAX_CLIPBOARD_TEXT_BYTES);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clipboard_retention_prune_purges_fts_and_tombstones_vector_index() {
    let (dir, storage, vec_store, sig) = temp_store("prune");
    let now = 1_700_000_000i64;
    let item = storage.upsert_memory_item("text", "board compensation structure", Some("Mail"), None, now, 7 * 86_400).unwrap();
    let mut unit = vec![0.0f32; 768];
    unit[0] = 1.0;
    storage.mark_memory_items_embedded(&[(item.id, &sig, &unit)]).unwrap();
    vec_store.upsert_raw_vectors(&[(item.id, &unit)]).unwrap();

    assert_eq!(storage.search_memory_fts("compensation", now + 10, 5).unwrap().len(), 1);
    assert!(vec_store.search_raw_ids(&unit, 5).unwrap().iter().any(|h| h.id == item.id));

    let pruned = storage.prune_expired(now + 8 * 86_400).unwrap();
    assert_eq!(pruned, vec![item.id]);
    vec_store.remove_vector_ids(&pruned).unwrap();
    assert!(storage.search_memory_fts("compensation", now, 5).unwrap().is_empty());
    assert!(vec_store.search_raw_ids(&unit, 5).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clipboard_retention_window_switching_and_clear_purges_all() {
    let (dir, storage, vec_store, sig) = temp_store("clear");
    let now = 1_700_000_000i64;
    let a = storage.upsert_memory_item("text", "short 7d entry", None, None, now, 7 * 86_400).unwrap();
    let b = storage.upsert_memory_item("link", "https://founderos.local/deck", Some("Chrome"), Some("founderos.local"), now, 30 * 86_400).unwrap();
    let mut unit = vec![0.0f32; 768];
    unit[1] = 1.0;
    storage.mark_memory_items_embedded(&[(a.id, &sig, &unit), (b.id, &sig, &unit)]).unwrap();
    vec_store.upsert_raw_vectors(&[(a.id, &unit), (b.id, &unit)]).unwrap();

    let pruned_10d = storage.prune_expired(now + 10 * 86_400).unwrap();
    assert_eq!(pruned_10d, vec![a.id]);
    vec_store.remove_vector_ids(&pruned_10d).unwrap();
    assert_eq!(storage.list_memory_items(now + 10 * 86_400, 10).unwrap().len(), 1);

    let cleared = storage.clear_memory_items().unwrap();
    assert_eq!(cleared, vec![b.id]);
    vec_store.remove_vector_ids(&cleared).unwrap();
    assert!(storage.list_memory_items(0, 10).unwrap().is_empty());
    assert!(vec_store.search_raw_ids(&unit, 5).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
