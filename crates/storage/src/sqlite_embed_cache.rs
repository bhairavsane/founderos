use crate::error::StorageError;
use crate::sqlite::SqliteStorage;
use founderos_domain::VectorSignature;
use rusqlite::{params, types::Value, Connection};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

pub(crate) fn init_embed_cache_schema(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS embed_cache (
            content_hash TEXT NOT NULL,
            signature TEXT NOT NULL,
            embedding BLOB NOT NULL,
            PRIMARY KEY (content_hash, signature)
        );",
    )
    .map_err(|e| StorageError::Database(e.to_string()))
}

pub fn hash_chunk_text(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.trim().as_bytes());
    format!("{:x}", hasher.finalize())
}

impl SqliteStorage {
    pub fn lookup_embed_cache(
        &self,
        hashes: &[String],
        sig: &VectorSignature,
    ) -> Result<HashMap<String, Vec<f32>>, StorageError> {
        if hashes.is_empty() {
            return Ok(HashMap::new());
        }
        let sig_json = serde_json::to_string(sig).map_err(|e| StorageError::Database(e.to_string()))?;
        self.with_reader(|conn| {
            let mut out = HashMap::new();
            for group in hashes.chunks(128) {
                let placeholders = std::iter::repeat_n("?", group.len()).collect::<Vec<_>>().join(",");
                let sql = format!(
                    "SELECT content_hash, embedding FROM embed_cache WHERE signature = ? AND content_hash IN ({placeholders})"
                );
                let mut args: Vec<Value> = Vec::with_capacity(group.len() + 1);
                args.push(Value::Text(sig_json.clone()));
                for h in group {
                    args.push(Value::Text(h.clone()));
                }
                let mut stmt = conn.prepare(&sql).map_err(|e| StorageError::Database(e.to_string()))?;
                let rows = stmt
                    .query_map(rusqlite::params_from_iter(args.iter()), |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?))
                    })
                    .map_err(|e| StorageError::Database(e.to_string()))?;
                for r in rows {
                    let (hash, blob) = r.map_err(|e| StorageError::Database(e.to_string()))?;
                    let vec: Vec<f32> = blob.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
                    if vec.len() == sig.dimension {
                        out.insert(hash, vec);
                    }
                }
            }
            Ok(out)
        })
    }

    pub fn store_embed_cache(
        &self,
        entries: &[(String, &[f32])],
        sig: &VectorSignature,
    ) -> Result<(), StorageError> {
        if entries.is_empty() {
            return Ok(());
        }
        let sig_json = serde_json::to_string(sig).map_err(|e| StorageError::Database(e.to_string()))?;
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        {
            let mut stmt = tx
                .prepare_cached(
                    "INSERT INTO embed_cache (content_hash, signature, embedding)
                     VALUES (?1, ?2, ?3)
                     ON CONFLICT(content_hash, signature) DO NOTHING",
                )
                .map_err(|e| StorageError::Database(e.to_string()))?;
            for (hash, vec) in entries {
                let blob: Vec<u8> = vec.iter().flat_map(|f| f.to_le_bytes()).collect();
                stmt.execute(params![hash, &sig_json, blob])
                    .map_err(|e| StorageError::Database(e.to_string()))?;
            }
        }
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))
    }
}
