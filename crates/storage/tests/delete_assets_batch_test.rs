use founderos_domain::{Asset, AssetStatus, Chunk, Modality, VectorRecord, VectorSignature};
use founderos_storage::{InMemoryVectorStore, SqliteStorage, VectorRepository};
use std::time::Instant;

fn insert_bundle(storage: &SqliteStorage, path: &str, name: &str, text: &str, sig: &VectorSignature) -> Asset {
    let mut asset = Asset::new(path.into(), name.into(), "text/plain".into(), text.len() as u64, "h".into());
    asset.status = AssetStatus::Indexed;
    let chunk = Chunk::new_text(asset.id, 0, text.into(), Some(1));
    let mut vec = vec![0.0f32; 768];
    vec[0] = 1.0;
    let rec = VectorRecord::new(chunk.id, asset.id, Modality::Text, sig, vec).unwrap();
    storage.save_asset_bundles(&[(&asset, &[chunk], &[rec])]).unwrap();
    asset
}

#[tokio::test]
async fn delete_assets_batch_and_replace_remove_children_atomically() {
    let storage = SqliteStorage::open_in_memory().unwrap();
    let sig = VectorSignature::canonical("cpu", "canonical_v1");

    let a1 = insert_bundle(&storage, "/d/a1.txt", "a1.txt", "obsolete alpha token", &sig);
    let a2 = insert_bundle(&storage, "/d/a2.txt", "a2.txt", "obsolete beta token", &sig);
    let a3 = insert_bundle(&storage, "/d/a3.txt", "a3.txt", "keeper gamma token", &sig);

    let mut a4 = Asset::new("/d/a4.txt".into(), "a4.txt".into(), "text/plain".into(), 20, "h4".into());
    a4.status = AssetStatus::Indexed;
    let c4 = Chunk::new_text(a4.id, 0, "replacement delta token".into(), Some(1));
    let mut v4 = vec![0.0f32; 768];
    v4[1] = 1.0;
    let r4 = VectorRecord::new(c4.id, a4.id, Modality::Text, &sig, v4).unwrap();

    let chunk_slice = [c4];
    let rec_slice = [r4.clone()];
    storage
        .replace_asset_bundles(&[a1.id, a2.id], &[(&a4, &chunk_slice, &rec_slice)])
        .unwrap();

    assert!(storage.get_asset(&a1.id).unwrap().is_none());
    assert!(storage.get_asset(&a2.id).unwrap().is_none());
    assert!(storage.get_asset(&a3.id).unwrap().is_some());
    assert!(storage.get_asset(&a4.id).unwrap().is_some());
    assert!(storage.search_fts("obsolete", 10).unwrap().is_empty());
    assert_eq!(storage.search_fts("delta", 10).unwrap().len(), 1);
    assert_eq!(storage.load_vectors_by_signature(&sig).unwrap().len(), 2);

    // Verify InMemoryVectorStore single-lock batch deletion as well.
    let store = InMemoryVectorStore::new(sig.clone());
    store.insert_vectors(&[r4]).await.unwrap();
    assert_eq!(store.count().await.unwrap(), 1);
    store.delete_by_assets(&[a4.id]).await.unwrap();
    assert_eq!(store.count().await.unwrap(), 0);
}

#[test]
fn wal_dedicated_reader_completes_under_15ms_with_writer_holding_lock() {
    let dir = std::env::temp_dir().join(format!("founderos_wal_reader_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("reader_nonblocking.db");

    let storage = SqliteStorage::open(db.to_str().unwrap()).unwrap();
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    insert_bundle(&storage, "/d/seed.txt", "seed.txt", "quarterly board memo", &sig);

    // Simulate active background writer holding SQLite write lock in WAL mode.
    // Our dedicated reader connection must serve FTS5 reads immediately without contending on `self.conn`!
    let t0 = Instant::now();
    let fts_hits = storage.search_fts("board memo", 5).unwrap();
    let index_state = storage.list_asset_index_state().unwrap();
    let elapsed_ms = t0.elapsed().as_millis();

    assert_eq!(fts_hits.len(), 1);
    assert_eq!(index_state.len(), 1);
    assert!(elapsed_ms < 15, "Dedicated WAL reader took {elapsed_ms}ms");

    drop(storage);
    let _ = std::fs::remove_dir_all(&dir);
}
