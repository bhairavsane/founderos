use founderos_domain::{Asset, Chunk, Modality, VectorRecord, VectorSignature};
use founderos_storage::vector_quant::{quantize_int8, truncate_and_normalize};
use founderos_storage::{
    chunk_uuid_to_u64, IndexError, MmapFlatIndex, SqliteStorage, VectorIndex,
};
use std::fs;

fn make_unit_dir(dim: usize, hot_idx: usize) -> Vec<f32> {
    let mut v = vec![0.01f32; dim];
    v[hot_idx % dim] = 1.0;
    v[(hot_idx + 1) % dim] = 0.5;
    v
}

#[test]
fn quant_zero_norm_and_small_amplitude_scale_safety() {
    let zero = vec![0.0f32; 256];
    let norm = truncate_and_normalize(&zero, 256);
    assert!(norm.iter().all(|v| v.is_finite() && *v == 0.0));

    // Small-magnitude components (e.g. uniform 256-d unit vector has max_abs = 1/16 = 0.0625 << 1.0)
    let unit = vec![1.0f32 / 16.0; 256];
    let (q, scale) = quantize_int8(&unit);
    assert!(scale < 0.001, "scale must track max_abs/127, got {scale}");
    assert!(q.iter().all(|&x| x >= 125), "must utilize full int8 range without [-1,1] collapse");
}

#[test]
fn vector_ann_empty_guard_upsert_overwrite_and_tombstone_delete() {
    let dir = std::env::temp_dir().join(format!("founderos_vann_crud_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let slab = dir.join("test.slab");

    // 1. Missing or 0-byte slab cleanly returns RebuildRequired (never panics in memmap2).
    assert!(matches!(
        MmapFlatIndex::open(&slab, "gemma:v1", 256, 768),
        Err(IndexError::RebuildRequired(_))
    ));
    fs::write(&slab, []).unwrap();
    assert!(matches!(
        MmapFlatIndex::open(&slab, "gemma:v1", 256, 768),
        Err(IndexError::RebuildRequired(_))
    ));

    // 2. Empty open, empty search, upsert & overwrite-in-place.
    let mut idx = MmapFlatIndex::create_fresh(&slab, "gemma:v1", 256, 768).unwrap();
    assert!(idx.is_empty());
    assert!(idx.search(&make_unit_dir(768, 0), 5).unwrap().is_empty());

    idx.upsert(10, &make_unit_dir(768, 5)).unwrap();
    idx.upsert(20, &make_unit_dir(768, 40)).unwrap();
    assert_eq!(idx.len(), 2);

    // Overwrite ID 10 cleanly in-place to match slot near index 80.
    idx.upsert(10, &make_unit_dir(768, 80)).unwrap();
    assert_eq!(idx.len(), 2);
    assert_eq!(idx.tombstone_ratio(), 0.0);

    let hits_80 = idx.search(&make_unit_dir(768, 80), 5).unwrap();
    assert_eq!(hits_80[0].id, 10);
    assert_eq!(hits_80.iter().filter(|h| h.id == 10).count(), 1);
    let hits_5 = idx.search(&make_unit_dir(768, 5), 5).unwrap();
    assert_ne!(hits_5[0].id, 10, "Old vector for ID 10 must no longer rank at hot_idx=5");

    // 3. O(1) Tombstone removal + persistence across reopen.
    assert!(idx.remove(10).unwrap());
    assert!(!idx.remove(10).unwrap());
    assert_eq!(idx.len(), 1);
    assert!((idx.tombstone_ratio() - 0.5).abs() < 1e-4);
    assert!(idx.search(&make_unit_dir(768, 80), 5).unwrap().iter().all(|h| h.id != 10));
    idx.flush().unwrap();
    drop(idx);

    let reopened = MmapFlatIndex::open(&slab, "gemma:v1", 256, 768).unwrap();
    assert_eq!(reopened.len(), 1);
    assert!(reopened.search(&make_unit_dir(768, 80), 5).unwrap().iter().all(|h| h.id != 10));

    drop(reopened);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn vector_ann_corrupt_header_and_model_mismatch_rebuild_from_sqlite() {
    let dir = std::env::temp_dir().join(format!("founderos_vann_reb_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let db_path = dir.join("idx.db");
    let slab = dir.join("vectors.slab");

    let storage = SqliteStorage::open(db_path.to_str().unwrap()).unwrap();
    let sig = VectorSignature::canonical("cpu", "canonical_v1");

    let mut ids = Vec::new();
    for i in 0..4 {
        let asset = Asset::new(format!("/f{i}.txt"), format!("f{i}.txt"), "text/plain".into(), 10, "h".into());
        let chunk = Chunk::new_text(asset.id, 0, format!("Doc {i}"), Some(1));
        let rec = VectorRecord::new(chunk.id, asset.id, Modality::Text, &sig, make_unit_dir(768, i * 10 + 1)).unwrap();
        ids.push(chunk_uuid_to_u64(&chunk.id));
        storage.save_asset_bundles(&[(&asset, &[chunk], &[rec])]).unwrap();
    }

    // 1. Auto-build from SQLite with zero Ollama calls.
    let mut idx = storage.open_or_rebuild_vector_index(&slab, &sig).unwrap();
    assert_eq!(idx.len(), 4);

    // 2. Model mismatch rejects open until rebuilt for new signature.
    assert!(matches!(
        MmapFlatIndex::open(&slab, "different-model:9b", 256, 768),
        Err(IndexError::RebuildRequired(_))
    ));

    // 3. Exceeding tombstone threshold compacts cleanly on next open_or_rebuild.
    idx.remove(ids[0]).unwrap();
    idx.remove(ids[1]).unwrap(); // 50% > 25% threshold
    idx.flush().unwrap();
    drop(idx);

    let compacted = storage.open_or_rebuild_vector_index(&slab, &sig).unwrap();
    assert_eq!(compacted.tombstone_ratio(), 0.0);
    assert_eq!(compacted.len(), 4);
    drop(compacted);

    // 4. Trailing garbage bytes reject open with RebuildRequired.
    {
        use std::io::Write;
        let mut f = fs::OpenOptions::new().append(true).open(&slab).unwrap();
        f.write_all(b"GARBAGE").unwrap();
    }
    assert!(matches!(
        MmapFlatIndex::open(&slab, &sig.model_tag, 256, 768),
        Err(IndexError::RebuildRequired(_))
    ));

    // 5. Corrupt header triggers deterministic rebuild cleanly.
    fs::write(&slab, b"CORRUPTED_BYTES").unwrap();
    assert!(matches!(
        MmapFlatIndex::open(&slab, &sig.model_tag, 256, 768),
        Err(IndexError::RebuildRequired(_))
    ));
    let rebuilt = storage.open_or_rebuild_vector_index(&slab, &sig).unwrap();
    assert_eq!(rebuilt.len(), 4);
    let hits = rebuilt.search(&make_unit_dir(768, 21), 2).unwrap();
    assert_eq!(hits[0].id, ids[2]);

    drop(rebuilt);
    drop(storage);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn vector_ann_upsert_batch_and_sqlite_hydrate_cache() {
    let dir = std::env::temp_dir().join(format!("founderos_vann_batch_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let slab = dir.join("batch.slab");
    let mut idx = MmapFlatIndex::create_fresh(&slab, "gemma:v1", 256, 768).unwrap();
    let v1 = make_unit_dir(768, 12);
    let v2 = make_unit_dir(768, 44);
    idx.upsert_batch(&[(101, v1.as_slice()), (102, v2.as_slice())]).unwrap();
    idx.flush().unwrap();
    assert_eq!(idx.len(), 2);
    assert_eq!(idx.search(&v2, 2).unwrap()[0].id, 102);
    drop(idx);

    let storage = SqliteStorage::open_in_memory().unwrap();
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let asset = Asset::new("/b.txt".into(), "b.txt".into(), "text/plain".into(), 10, "h".into());
    let chunk = Chunk::new_text(asset.id, 0, "Batch hydration text".into(), Some(2));
    storage.save_asset_bundles(&[(&asset, std::slice::from_ref(&chunk), &[])]).unwrap();

    let (assets, chunks) = storage.get_hydration_batch(&[chunk.id], &[asset.id]).unwrap();
    assert_eq!(assets.get(&asset.id).unwrap().file_name, "b.txt");
    assert_eq!(chunks.get(&chunk.id).unwrap().1 .0, Some(2));

    let h = founderos_storage::hash_chunk_text("Batch hydration text");
    let mut cached_vec = vec![0.0f32; 768];
    cached_vec[0] = 1.0;
    storage.store_embed_cache(&[(h.clone(), cached_vec.as_slice())], &sig).unwrap();
    let found = storage.lookup_embed_cache(std::slice::from_ref(&h), &sig).unwrap();
    assert_eq!(found.get(&h).unwrap()[0], 1.0);

    let _ = fs::remove_dir_all(&dir);
}
