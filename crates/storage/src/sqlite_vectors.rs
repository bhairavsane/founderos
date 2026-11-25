use crate::error::StorageError;
use crate::sqlite::SqliteStorage;
use founderos_domain::{Modality, VectorRecord, VectorSignature};
use rusqlite::params;
use uuid::Uuid;

impl SqliteStorage {
    pub fn save_vectors(&self, records: &[VectorRecord]) -> Result<(), StorageError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn
            .transaction()
            .map_err(|e| StorageError::Database(e.to_string()))?;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO vectors (id, chunk_id, asset_id, modality, signature, embedding)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET embedding=excluded.embedding",
                )
                .map_err(|e| StorageError::Database(e.to_string()))?;
            for rec in records {
                let sig_json = serde_json::to_string(&rec.signature)
                    .map_err(|e| StorageError::Database(e.to_string()))?;
                let blob: Vec<u8> = rec.embedding.iter().flat_map(|f| f.to_le_bytes()).collect();
                stmt.execute(params![
                    rec.id.to_string(),
                    rec.chunk_id.to_string(),
                    rec.asset_id.to_string(),
                    rec.modality.to_string(),
                    sig_json,
                    blob,
                ])
                .map_err(|e| StorageError::Database(e.to_string()))?;
            }
        }
        tx.commit()
            .map_err(|e| StorageError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn load_vectors_by_signature(
        &self,
        target_sig: &VectorSignature,
    ) -> Result<Vec<VectorRecord>, StorageError> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| StorageError::Database(e.to_string()))?;
        let mut stmt = conn
            .prepare("SELECT id, chunk_id, asset_id, modality, signature, embedding FROM vectors")
            .map_err(|e| StorageError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                let id_str: String = row.get(0)?;
                let chunk_str: String = row.get(1)?;
                let asset_str: String = row.get(2)?;
                let mod_str: String = row.get(3)?;
                let sig_str: String = row.get(4)?;
                let blob: Vec<u8> = row.get(5)?;
                Ok((id_str, chunk_str, asset_str, mod_str, sig_str, blob))
            })
            .map_err(|e| StorageError::Database(e.to_string()))?;

        let mut results = Vec::new();
        let mut cached_sig: Option<(String, VectorSignature, bool)> = None;
        for r in rows {
            let (id_str, chunk_str, asset_str, mod_str, sig_str, blob) =
                r.map_err(|e| StorageError::Database(e.to_string()))?;
            let (sig, matches) = match cached_sig {
                Some((ref prev_str, ref prev_sig, prev_match)) if *prev_str == sig_str => {
                    (prev_sig.clone(), prev_match)
                }
                _ => {
                    let parsed: VectorSignature =
                        serde_json::from_str(&sig_str).unwrap_or_else(|_| target_sig.clone());
                    let is_match = parsed == *target_sig;
                    cached_sig = Some((sig_str, parsed.clone(), is_match));
                    (parsed, is_match)
                }
            };
            if !matches {
                continue;
            }
            let embedding: Vec<f32> = blob
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect();
            let modality = match mod_str.as_str() {
                "image" => Modality::Image,
                "audio" => Modality::Audio,
                "video" => Modality::Video,
                _ => Modality::Text,
            };
            results.push(VectorRecord {
                id: Uuid::parse_str(&id_str).unwrap_or_default(),
                chunk_id: Uuid::parse_str(&chunk_str).unwrap_or_default(),
                asset_id: Uuid::parse_str(&asset_str).unwrap_or_default(),
                modality,
                signature: sig,
                embedding,
            });
        }
        Ok(results)
    }
}
