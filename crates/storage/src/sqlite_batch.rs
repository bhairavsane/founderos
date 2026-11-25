use crate::error::StorageError;
use crate::sqlite::SqliteStorage;
use founderos_domain::{Asset, AssetStatus, Chunk, VectorRecord};
use rusqlite::{params, Connection, Transaction};
use std::collections::HashMap;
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

    pub fn list_asset_index_state(&self) -> Result<HashMap<String, IndexedAssetState>, StorageError> {
        let conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let mut stmt = conn
            .prepare("SELECT id, file_path, file_size, status FROM assets")
            .map_err(|e| StorageError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                let id_str: String = row.get(0)?;
                let file_path: String = row.get(1)?;
                let file_size: i64 = row.get(2)?;
                let status = parse_asset_status(row.get::<_, String>(3)?.as_str());
                let entry = IndexedAssetState {
                    id: Uuid::parse_str(&id_str).unwrap_or_default(),
                    file_size: file_size.max(0) as u64,
                    status,
                };
                Ok((file_path, entry))
            })
            .map_err(|e| StorageError::Database(e.to_string()))?;

        let mut map = HashMap::new();
        for row in rows {
            let (path, state) = row.map_err(|e| StorageError::Database(e.to_string()))?;
            map.insert(path, state);
        }
        Ok(map)
    }

    /// Persists one or more completed assets (chunks, FTS entries, vectors) in a single WAL transaction.
    pub fn save_asset_bundles<'a>(
        &self,
        bundles: &[(&'a Asset, &'a [Chunk], &'a [VectorRecord])],
    ) -> Result<(), StorageError> {
        if bundles.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        for (asset, chunks, vectors) in bundles {
            Self::insert_asset_with(&tx, asset)?;
            insert_chunks_tx(&tx, asset.id, chunks)?;
            insert_vectors_tx(&tx, vectors)?;
        }
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))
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

fn parse_asset_status(s: &str) -> AssetStatus {
    match s {
        "indexed" => AssetStatus::Indexed,
        "processing" => AssetStatus::Processing,
        "failed" => AssetStatus::Failed,
        _ => AssetStatus::Pending,
    }
}

fn insert_chunks_tx(tx: &Transaction<'_>, asset_id: Uuid, chunks: &[Chunk]) -> Result<(), StorageError> {
    let mut chunk_stmt = tx
        .prepare_cached(
            "INSERT INTO chunks (id, asset_id, chunk_index, modality, text_content, page_number, timestamp_start, timestamp_end, metadata)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
                chunk_index=excluded.chunk_index, modality=excluded.modality, text_content=excluded.text_content,
                page_number=excluded.page_number, timestamp_start=excluded.timestamp_start, timestamp_end=excluded.timestamp_end,
                metadata=excluded.metadata",
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;
    let mut fts_stmt = tx
        .prepare_cached("INSERT INTO chunks_fts (chunk_id, asset_id, content) VALUES (?1, ?2, ?3)")
        .map_err(|e| StorageError::Database(e.to_string()))?;
    let asset_id_str = asset_id.to_string();

    for chunk in chunks {
        let chunk_id_str = chunk.id.to_string();
        chunk_stmt
            .execute(params![
                chunk_id_str, asset_id_str, chunk.chunk_index, chunk.modality.as_str(),
                chunk.text_content, chunk.page_number, chunk.timestamp_start,
                chunk.timestamp_end, chunk.metadata.to_string(),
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

fn insert_vectors_tx(tx: &Transaction<'_>, vectors: &[VectorRecord]) -> Result<(), StorageError> {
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
