use crate::error::StorageError;
use crate::sqlite::SqliteStorage;
use founderos_domain::{Asset, AssetStatus, Chunk, VectorRecord};
use rusqlite::{params, Connection, Transaction};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct IndexedAssetState {
    pub id: Uuid,
    pub file_size: u64,
    pub status: AssetStatus,
}

impl SqliteStorage {
    pub(crate) fn configure_connection(conn: &Connection) -> Result<(), StorageError> {
        // `PRAGMA journal_mode = WAL` and `busy_timeout` return rows; consume via query_row / busy_timeout().
        let _: Result<String, _> = conn.query_row("PRAGMA journal_mode = WAL;", [], |r| r.get(0));
        let _ = conn.busy_timeout(std::time::Duration::from_secs(5));
        conn.execute_batch(
            "PRAGMA synchronous = NORMAL;
             PRAGMA temp_store = MEMORY;
             PRAGMA cache_size = -32000;",
        )
        .map_err(|e| StorageError::Database(e.to_string()))
    }

    pub(crate) fn configure_reader(conn: &Connection) -> Result<(), StorageError> {
        let _ = conn.busy_timeout(std::time::Duration::from_secs(5));
        conn.execute_batch(
            "PRAGMA query_only = ON;
             PRAGMA temp_store = MEMORY;
             PRAGMA cache_size = -32000;",
        )
        .map_err(|e| StorageError::Database(e.to_string()))
    }

    pub fn list_asset_index_state(&self) -> Result<HashMap<String, IndexedAssetState>, StorageError> {
        self.with_reader(|conn| {
            let mut stmt = conn
                .prepare("SELECT id, file_path, file_size, status FROM assets")
                .map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    let id_str: String = row.get(0)?;
                    let file_path: String = row.get(1)?;
                    let file_size: i64 = row.get(2)?;
                    let status = parse_asset_status(row.get::<_, String>(3)?.as_str());
                    Ok((
                        file_path,
                        IndexedAssetState {
                            id: Uuid::parse_str(&id_str).unwrap_or_default(),
                            file_size: file_size.max(0) as u64,
                            status,
                        },
                    ))
                })
                .map_err(|e| StorageError::Database(e.to_string()))?;
            let mut map = HashMap::new();
            for row in rows {
                let (path, state) = row.map_err(|e| StorageError::Database(e.to_string()))?;
                map.insert(path, state);
            }
            Ok(map)
        })
    }

    /// Deletes a batch of assets and child records inside a single WAL transaction.
    pub fn delete_assets_batch(&self, asset_ids: &[Uuid]) -> Result<usize, StorageError> {
        if asset_ids.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        delete_assets_tx(&tx, asset_ids)?;
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))?;
        Ok(asset_ids.len())
    }

    /// Atomically deletes replaced assets and persists new bundles in a single WAL transaction.
    pub fn replace_asset_bundles<'a>(
        &self,
        delete_ids: &[Uuid],
        bundles: &[(&'a Asset, &'a [Chunk], &'a [VectorRecord])],
    ) -> Result<(), StorageError> {
        if delete_ids.is_empty() && bundles.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        delete_assets_tx(&tx, delete_ids)?;
        for (asset, chunks, vectors) in bundles {
            Self::insert_asset_with(&tx, asset)?;
            insert_chunks_tx(&tx, asset.id, chunks, vectors)?;
            insert_vectors_tx(&tx, vectors)?;
        }
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))
    }

    /// Persists one or more completed assets (chunks, FTS entries, vectors) in a single WAL transaction.
    pub fn save_asset_bundles<'a>(
        &self,
        bundles: &[(&'a Asset, &'a [Chunk], &'a [VectorRecord])],
    ) -> Result<(), StorageError> {
        self.replace_asset_bundles(&[], bundles)
    }

    pub fn save_asset_bundle(
        &self,
        asset: &Asset,
        chunks: &[Chunk],
        vectors: &[VectorRecord],
    ) -> Result<(), StorageError> {
        self.save_asset_bundles(&[(asset, chunks, vectors)])
    }
}

fn delete_assets_tx(tx: &Transaction<'_>, asset_ids: &[Uuid]) -> Result<(), StorageError> {
    if asset_ids.is_empty() {
        return Ok(());
    }
    let mut del_fts = tx.prepare_cached("DELETE FROM chunks_fts WHERE asset_id = ?1").map_err(|e| StorageError::Database(e.to_string()))?;
    let mut del_vec = tx.prepare_cached("DELETE FROM vectors WHERE asset_id = ?1").map_err(|e| StorageError::Database(e.to_string()))?;
    let mut del_chk = tx.prepare_cached("DELETE FROM chunks WHERE asset_id = ?1").map_err(|e| StorageError::Database(e.to_string()))?;
    let mut del_ast = tx.prepare_cached("DELETE FROM assets WHERE id = ?1").map_err(|e| StorageError::Database(e.to_string()))?;
    for id in asset_ids {
        let s = id.to_string();
        for stmt in [&mut del_fts, &mut del_vec, &mut del_chk, &mut del_ast] {
            stmt.execute(params![&s]).map_err(|e| StorageError::Database(e.to_string()))?;
        }
    }
    Ok(())
}

fn parse_asset_status(s: &str) -> AssetStatus {
    match s {
        "indexed" => AssetStatus::Indexed,
        "processing" => AssetStatus::Processing,
        "failed" => AssetStatus::Failed,
        _ => AssetStatus::Pending,
    }
}

fn insert_chunks_tx(
    tx: &Transaction<'_>,
    asset_id: Uuid,
    chunks: &[Chunk],
    vectors: &[VectorRecord],
) -> Result<(), StorageError> {
    let embedded_ids: HashSet<Uuid> = vectors.iter().map(|v| v.chunk_id).collect();
    let mut chunk_stmt = tx
        .prepare_cached(
            "INSERT INTO chunks (id, asset_id, chunk_index, modality, text_content, page_number, timestamp_start, timestamp_end, metadata, embed_status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(id) DO UPDATE SET
                chunk_index=excluded.chunk_index, modality=excluded.modality, text_content=excluded.text_content,
                page_number=excluded.page_number, timestamp_start=excluded.timestamp_start, timestamp_end=excluded.timestamp_end,
                metadata=excluded.metadata, embed_status=excluded.embed_status",
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;
    let mut fts_stmt = tx
        .prepare_cached("INSERT INTO chunks_fts (chunk_id, asset_id, content) VALUES (?1, ?2, ?3)")
        .map_err(|e| StorageError::Database(e.to_string()))?;
    let asset_id_str = asset_id.to_string();

    for chunk in chunks {
        let chunk_id_str = chunk.id.to_string();
        let embed_status = if embedded_ids.contains(&chunk.id) { "indexed" } else { "pending_embed" };
        chunk_stmt
            .execute(params![
                chunk_id_str, asset_id_str, chunk.chunk_index, chunk.modality.as_str(),
                chunk.text_content, chunk.page_number, chunk.timestamp_start,
                chunk.timestamp_end, chunk.metadata.to_string(), embed_status,
            ])
            .map_err(|e| StorageError::Database(e.to_string()))?;
        if let Some(ref text) = chunk.text_content {
            fts_stmt
                .execute(params![chunk_id_str, asset_id_str, text])
                .map_err(|e| StorageError::Database(e.to_string()))?;
        }
    }
    Ok(())
}

pub(crate) fn insert_vectors_tx(tx: &Transaction<'_>, vectors: &[VectorRecord]) -> Result<(), StorageError> {
    if vectors.is_empty() {
        return Ok(());
    }
    let mut vec_stmt = tx
        .prepare_cached(
            "INSERT INTO vectors (id, chunk_id, asset_id, modality, signature, embedding)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET embedding=excluded.embedding",
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;
    let sig_json = serde_json::to_string(&vectors[0].signature)
        .map_err(|e| StorageError::Database(e.to_string()))?;

    for rec in vectors {
        let blob: Vec<u8> = rec.embedding.iter().flat_map(|f| f.to_le_bytes()).collect();
        vec_stmt
            .execute(params![
                rec.id.to_string(),
                rec.chunk_id.to_string(),
                rec.asset_id.to_string(),
                rec.modality.to_string(),
                sig_json,
                blob,
            ])
            .map_err(|e| StorageError::Database(e.to_string()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedicated_wal_reader_never_blocks_when_writer_lock_held() {
        let dir = std::env::temp_dir().join(format!("founderos_wal_lock_{}", std::process::id()));
        let db = dir.join("lock_free_reader.db");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let storage = SqliteStorage::open(db.to_str().unwrap()).unwrap();
        let asset = Asset::new("/a.txt".into(), "a.txt".into(), "text/plain".into(), 10, "h".into());
        let chunk = Chunk::new_text(asset.id, 0, "board memo confidentiality".into(), Some(1));
        storage.save_asset_bundles(&[(&asset, std::slice::from_ref(&chunk), &[])]).unwrap();

        let writer_conn = storage.conn.lock().unwrap();
        writer_conn.execute_batch("BEGIN IMMEDIATE;").unwrap();
        let reader_clone = storage.clone();
        let (hits, state, elapsed_ms) = std::thread::spawn(move || {
            let t0 = std::time::Instant::now();
            (reader_clone.search_fts("board memo", 5).unwrap(), reader_clone.list_asset_index_state().unwrap(), t0.elapsed().as_millis())
        }).join().unwrap();
        writer_conn.execute_batch("ROLLBACK;").unwrap();
        drop(writer_conn);

        assert_eq!((hits.len(), state.len()), (1, 1));
        assert!(elapsed_ms < 15, "Reader blocked with writer lock held: {elapsed_ms}ms");
        drop(storage);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
