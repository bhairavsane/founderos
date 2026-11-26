use crate::error::StorageError;
use crate::sqlite::SqliteStorage;
use crate::sqlite_batch::insert_vectors_tx;
use chrono::Utc;
use founderos_domain::VectorRecord;
use rusqlite::{params, Connection};
use std::collections::HashSet;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingEmbedChunk {
    pub chunk_id: Uuid,
    pub asset_id: Uuid,
    pub text_content: String,
}

/// Adds `embed_status` to pre-existing databases using additive expand migration.
pub(crate) fn migrate_chunks_embed_status(conn: &Connection) -> Result<(), StorageError> {
    let mut stmt = conn
        .prepare("PRAGMA table_info(chunks)")
        .map_err(|e| StorageError::Database(e.to_string()))?;
    let cols = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| StorageError::Database(e.to_string()))?;
    let mut has_embed_status = false;
    for c in cols {
        if c.map_err(|e| StorageError::Database(e.to_string()))? == "embed_status" {
            has_embed_status = true;
            break;
        }
    }
    if !has_embed_status {
        conn.execute(
            "ALTER TABLE chunks ADD COLUMN embed_status TEXT NOT NULL DEFAULT 'indexed'",
            [],
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;
    }
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_chunks_embed_status ON chunks(embed_status);
         CREATE INDEX IF NOT EXISTS idx_vectors_chunk_id ON vectors(chunk_id);",
    )
    .map_err(|e| StorageError::Database(e.to_string()))?;
    Ok(())
}

impl SqliteStorage {
    pub fn list_pending_embed_chunks(&self, limit: usize) -> Result<Vec<PendingEmbedChunk>, StorageError> {
        self.with_reader(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, asset_id, text_content
                     FROM chunks
                     WHERE embed_status = 'pending_embed'
                       AND modality = 'text'
                       AND text_content IS NOT NULL
                     ORDER BY rowid ASC
                     LIMIT ?1",
                )
                .map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt
                .query_map(params![limit as i64], |row| {
                    let cid: String = row.get(0)?;
                    let aid: String = row.get(1)?;
                    let text: String = row.get(2)?;
                    Ok(PendingEmbedChunk {
                        chunk_id: Uuid::parse_str(&cid).unwrap_or_default(),
                        asset_id: Uuid::parse_str(&aid).unwrap_or_default(),
                        text_content: text,
                    })
                })
                .map_err(|e| StorageError::Database(e.to_string()))?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r.map_err(|e| StorageError::Database(e.to_string()))?);
            }
            Ok(out)
        })
    }

    pub fn count_pending_embed_chunks(&self) -> Result<usize, StorageError> {
        self.with_reader(|conn| {
            let cnt: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM chunks WHERE embed_status = 'pending_embed'",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| StorageError::Database(e.to_string()))?;
            Ok(cnt.max(0) as usize)
        })
    }

    /// Persists backfilled vectors, marks chunks `indexed`, and promotes completed assets.
    pub fn mark_chunks_embedded(&self, vectors: &[VectorRecord]) -> Result<usize, StorageError> {
        if vectors.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        {
            let mut del_dup = tx
                .prepare_cached("DELETE FROM vectors WHERE chunk_id = ?1")
                .map_err(|e| StorageError::Database(e.to_string()))?;
            for rec in vectors {
                del_dup
                    .execute(params![rec.chunk_id.to_string()])
                    .map_err(|e| StorageError::Database(e.to_string()))?;
            }
        }
        insert_vectors_tx(&tx, vectors)?;

        let mut asset_ids = HashSet::new();
        {
            let mut upd_chunk = tx
                .prepare_cached("UPDATE chunks SET embed_status = 'indexed' WHERE id = ?1")
                .map_err(|e| StorageError::Database(e.to_string()))?;
            for rec in vectors {
                upd_chunk
                    .execute(params![rec.chunk_id.to_string()])
                    .map_err(|e| StorageError::Database(e.to_string()))?;
                asset_ids.insert(rec.asset_id);
            }
        }

        let now = Utc::now().to_rfc3339();
        {
            let mut upd_asset = tx
                .prepare_cached(
                    "UPDATE assets SET status = 'indexed', indexed_at = COALESCE(indexed_at, ?2)
                     WHERE id = ?1
                       AND NOT EXISTS (
                           SELECT 1 FROM chunks WHERE asset_id = ?1 AND embed_status != 'indexed'
                       )",
                )
                .map_err(|e| StorageError::Database(e.to_string()))?;
            for aid in asset_ids {
                upd_asset
                    .execute(params![aid.to_string(), &now])
                    .map_err(|e| StorageError::Database(e.to_string()))?;
            }
        }
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))?;
        Ok(vectors.len())
    }

    /// Marks permanently invalid chunks `failed_embed` so poison-pill inputs do not retry infinitely.
    pub fn mark_chunks_embed_failed(&self, chunk_ids: &[Uuid]) -> Result<usize, StorageError> {
        if chunk_ids.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        {
            let mut upd = tx
                .prepare_cached("UPDATE chunks SET embed_status = 'failed_embed' WHERE id = ?1")
                .map_err(|e| StorageError::Database(e.to_string()))?;
            for cid in chunk_ids {
                upd.execute(params![cid.to_string()])
                    .map_err(|e| StorageError::Database(e.to_string()))?;
            }
        }
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))?;
        Ok(chunk_ids.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use founderos_domain::{Asset, Chunk};

    #[test]
    fn migrate_adds_embed_status_to_legacy_chunks_table() {
        let dir = std::env::temp_dir().join(format!("founderos_mig_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("legacy.db");

        {
            let raw = Connection::open(&db).unwrap();
            raw.execute_batch(
                "CREATE TABLE assets (
                    id TEXT PRIMARY KEY, file_path TEXT NOT NULL, file_name TEXT NOT NULL,
                    mime_type TEXT NOT NULL, file_size INTEGER NOT NULL, sha256 TEXT NOT NULL,
                    created_at TEXT NOT NULL, modified_at TEXT NOT NULL, indexed_at TEXT,
                    status TEXT NOT NULL, metadata TEXT NOT NULL
                );
                CREATE TABLE chunks (
                    id TEXT PRIMARY KEY, asset_id TEXT NOT NULL, chunk_index INTEGER NOT NULL,
                    modality TEXT NOT NULL, text_content TEXT, page_number INTEGER,
                    timestamp_start REAL, timestamp_end REAL, metadata TEXT NOT NULL
                );
                CREATE TABLE vectors (
                    id TEXT PRIMARY KEY, chunk_id TEXT NOT NULL, asset_id TEXT NOT NULL,
                    modality TEXT NOT NULL, signature TEXT NOT NULL, embedding BLOB NOT NULL
                );
                CREATE VIRTUAL TABLE chunks_fts USING fts5(chunk_id UNINDEXED, asset_id UNINDEXED, content);",
            )
            .unwrap();
            raw.execute(
                "INSERT INTO chunks VALUES ('c1', 'a1', 0, 'text', 'old row', 1, NULL, NULL, '{}')",
                [],
            )
            .unwrap();
        }

        let storage = SqliteStorage::open(db.to_str().unwrap()).unwrap();
        assert_eq!(storage.count_pending_embed_chunks().unwrap(), 0);
        drop(storage);

        // Re-opening must remain idempotent and keep legacy rows valid.
        let reopened = SqliteStorage::open(db.to_str().unwrap()).unwrap();
        assert_eq!(reopened.count_pending_embed_chunks().unwrap(), 0);

        let asset = Asset::new("x.txt".into(), "x.txt".into(), "text/plain".into(), 5, "h".into());
        let chunk = Chunk::new_text(asset.id, 0, "new unembedded".into(), Some(1));
        reopened.save_asset_bundles(&[(&asset, std::slice::from_ref(&chunk), &[])]).unwrap();
        assert_eq!(reopened.count_pending_embed_chunks().unwrap(), 1);

        // Duplicate-safe backfill on restart.
        let sig = founderos_domain::VectorSignature::canonical("cpu", "canonical_v1");
        let mut raw = vec![0.0f32; 768];
        raw[0] = 1.0;
        let rec1 = VectorRecord::new(chunk.id, asset.id, founderos_domain::Modality::Text, &sig, raw.clone()).unwrap();
        let rec2 = VectorRecord::new(chunk.id, asset.id, founderos_domain::Modality::Text, &sig, raw).unwrap();
        reopened.mark_chunks_embedded(&[rec1]).unwrap();
        reopened.mark_chunks_embedded(&[rec2]).unwrap();
        assert_eq!(reopened.load_vectors_by_signature(&sig).unwrap().len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
