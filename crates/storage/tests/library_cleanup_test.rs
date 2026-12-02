use founderos_domain::{Asset, AssetStatus, Chunk, Modality, VectorRecord, VectorSignature};
use founderos_storage::{InMemoryVectorStore, SqliteStorage, VectorRepository};

fn insert_doc(storage: &SqliteStorage, path: &str, name: &str, text: &str, sig: &VectorSignature) {
    let asset = Asset::new(path.to_string(), name.to_string(), "text/plain".to_string(), text.len() as u64, "h".into());
    storage.insert_asset(&asset).unwrap();
    let chunk = Chunk::new_text(asset.id, 0, text.to_string(), Some(1));
    storage.insert_chunk(&chunk).unwrap();
    let mut vec = vec![0.0f32; 768];
    vec[0] = 1.0;
    let rec = VectorRecord::new(chunk.id, asset.id, Modality::Text, sig, vec).unwrap();
    storage.save_vectors(&[rec]).unwrap();
}

#[test]
fn test_library_pagination_summary_and_bloat_cleanup() {
    let storage = SqliteStorage::open_in_memory().unwrap();
    let sig = VectorSignature::canonical("cpu", "canonical_v1");

    // 1. Insert valid doc + duplicate copy of same path + pyc + venv + lockfile + corrupt PDF chunk
    insert_doc(&storage, r"D:\Proj\app\README.md", "README.md", "Valid readme overview", &sig);
    insert_doc(&storage, r"D:\Proj\app\README.md", "README.md", "Newer readme overview", &sig);
    insert_doc(&storage, r"D:\Proj\app\venv\Lib\mod.py", "mod.py", "venv code", &sig);
    insert_doc(&storage, r"D:\Proj\app\mod.pyc", "mod.pyc", "bytecode", &sig);
    insert_doc(&storage, r"D:\Proj\app\package-lock.json", "package-lock.json", "lockfile", &sig);
    insert_doc(&storage, r"D:\Proj\app\bad.pdf", "bad.pdf", "corrupt\u{FFFD}pdf stream", &sig);

    let summary_before = storage.query_library_summary().unwrap();
    assert_eq!(summary_before.total_assets, 6);
    assert!(summary_before.bloat_count >= 4, "Expected dup + bloat detected");

    let page1 = storage.query_assets_page(0, 2, None, None, None).unwrap();
    assert_eq!(page1.items.len(), 2);
    assert_eq!(page1.total, 6);

    let filtered = storage.query_assets_page(0, 10, Some("README"), None, None).unwrap();
    assert_eq!(filtered.total, 2);

    let report = storage.clean_index_bloat().unwrap();
    assert_eq!(report.removed_duplicates, 1);
    assert_eq!(report.removed_bloat, 3);
    assert_eq!(report.removed_corrupt_chunks, 1);

    let page_after = storage.query_assets_page(0, 10, None, None, None).unwrap();
    assert_eq!(page_after.total, 2); // README.md (1 deduplicated copy) + bad.pdf (asset without corrupt chunk)

    let fts_hits = storage.search_fts("readme", 10).unwrap();
    assert_eq!(fts_hits.len(), 1, "Surviving asset text must remain searchable after FTS rebuild");
}

#[tokio::test]
async fn test_vector_signature_fast_miss_and_replace_records() {
    let storage = SqliteStorage::open_in_memory().unwrap();
    let cpu_sig = VectorSignature::canonical("cpu", "canonical_v1");
    let metal_sig = VectorSignature::canonical("metal", "canonical_v1");

    insert_doc(&storage, r"D:\Proj\notes.txt", "notes.txt", "Architecture plan", &cpu_sig);

    storage.ensure_indexes().unwrap();
    assert!(storage.load_vectors_by_signature(&metal_sig).unwrap().is_empty());
    let loaded = storage.load_vectors_by_signature(&cpu_sig).unwrap();
    assert_eq!(loaded.len(), 1);

    let store = InMemoryVectorStore::new(cpu_sig);
    assert_eq!(store.count().await.unwrap(), 0);
    assert_eq!(store.replace_records(loaded).unwrap(), 1);
    assert_eq!(store.count().await.unwrap(), 1);
}

#[test]
fn test_attention_assets_filters_failed_and_pending() {
    let storage = SqliteStorage::open_in_memory().unwrap();
    let mut failed = Asset::new("/a/fail.pdf".into(), "fail.pdf".into(), "application/pdf".into(), 100, "h1".into());
    failed.status = AssetStatus::Failed;
    storage.insert_asset(&failed).unwrap();

    let mut ok = Asset::new("/a/ok.md".into(), "ok.md".into(), "text/markdown".into(), 100, "h2".into());
    ok.status = AssetStatus::Indexed;
    storage.insert_asset(&ok).unwrap();

    let attention = storage.list_attention_assets(20).unwrap();
    assert_eq!(attention.len(), 1);
    assert_eq!(attention[0].file_name, "fail.pdf");
}
