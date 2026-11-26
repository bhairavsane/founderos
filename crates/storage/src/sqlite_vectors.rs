use crate::error::StorageError;
use crate::sqlite::SqliteStorage;
use founderos_domain::{Modality, VectorRecord, VectorSignature};
use rusqlite::{params, Connection};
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
        self.with_reader(|conn| load_matching_vectors(conn, target_sig))
    }

    pub fn load_vector_metadata_by_signature(
        &self,
        target_sig: &VectorSignature,
    ) -> Result<Vec<(Uuid, Uuid, Modality)>, StorageError> {
        self.with_reader(|conn| {
            let sig_strings = find_matching_signature_strings(conn, target_sig)?;
            if sig_strings.is_empty() {
                return Ok(Vec::new());
            }
            let mut results = Vec::new();
            let mut stmt = conn
                .prepare("SELECT chunk_id, asset_id, modality FROM vectors WHERE signature = ?1")
                .map_err(|e| StorageError::Database(e.to_string()))?;
            for sig_str in sig_strings {
                let rows = stmt
                    .query_map(params![sig_str], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                        ))
                    })
                    .map_err(|e| StorageError::Database(e.to_string()))?;
                for r in rows {
                    let (chunk_str, asset_str, mod_str) =
                        r.map_err(|e| StorageError::Database(e.to_string()))?;
                    results.push((
                        Uuid::parse_str(&chunk_str).unwrap_or_default(),
                        Uuid::parse_str(&asset_str).unwrap_or_default(),
                        parse_modality(&mod_str),
                    ));
                }
            }
            Ok(results)
        })
    }
}

fn parse_modality(mod_str: &str) -> Modality {
    match mod_str {
        "image" => Modality::Image,
        "audio" => Modality::Audio,
        "video" => Modality::Video,
        _ => Modality::Text,
    }
}

fn find_matching_signature_strings(
    conn: &Connection,
    target_sig: &VectorSignature,
) -> Result<Vec<String>, StorageError> {
    let mut stmt = conn
        .prepare("SELECT DISTINCT signature FROM vectors")
        .map_err(|e| StorageError::Database(e.to_string()))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| StorageError::Database(e.to_string()))?;
    let mut matching = Vec::new();
    for r in rows {
        let sig_str = r.map_err(|e| StorageError::Database(e.to_string()))?;
        if let Ok(parsed) = serde_json::from_str::<VectorSignature>(&sig_str) {
            if parsed == *target_sig {
                matching.push(sig_str);
            }
        }
    }
    Ok(matching)
}

fn load_matching_vectors(
    conn: &Connection,
    target_sig: &VectorSignature,
) -> Result<Vec<VectorRecord>, StorageError> {
    let sig_strings = find_matching_signature_strings(conn, target_sig)?;
    if sig_strings.is_empty() {
        return Ok(Vec::new());
    }
    let mut results = Vec::new();
    let mut stmt = conn
        .prepare(
            "SELECT id, chunk_id, asset_id, modality, embedding
             FROM vectors WHERE signature = ?1",
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;

    for sig_str in sig_strings {
        let rows = stmt
            .query_map(params![sig_str], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Vec<u8>>(4)?,
                ))
            })
            .map_err(|e| StorageError::Database(e.to_string()))?;

        for r in rows {
            let (id_str, chunk_str, asset_str, mod_str, blob) =
                r.map_err(|e| StorageError::Database(e.to_string()))?;
            let embedding: Vec<f32> = blob
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect();
            let modality = parse_modality(&mod_str);
            results.push(VectorRecord {
                id: Uuid::parse_str(&id_str).unwrap_or_default(),
                chunk_id: Uuid::parse_str(&chunk_str).unwrap_or_default(),
                asset_id: Uuid::parse_str(&asset_str).unwrap_or_default(),
                modality,
                signature: target_sig.clone(),
                embedding,
            });
        }
    }
    Ok(results)
}
