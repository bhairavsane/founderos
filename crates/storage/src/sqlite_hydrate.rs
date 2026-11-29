use crate::error::StorageError;
use crate::sqlite::{ChunkLocation, SqliteStorage};
use chrono::{DateTime, Utc};
use founderos_domain::{Asset, AssetStatus};
use rusqlite::{types::Value, Connection};
use std::collections::HashMap;
use uuid::Uuid;

pub type ChunkHydrationMap = HashMap<Uuid, (Option<String>, ChunkLocation)>;

impl SqliteStorage {
    /// Fetches assets and chunk texts/locations in 2 batched queries instead of N+1 roundtrips.
    pub fn get_hydration_batch(
        &self,
        chunk_ids: &[Uuid],
        asset_ids: &[Uuid],
    ) -> Result<(HashMap<Uuid, Asset>, ChunkHydrationMap), StorageError> {
        self.with_reader(|conn| {
            let assets = fetch_assets_in(conn, asset_ids)?;
            let chunks = fetch_chunks_in(conn, chunk_ids)?;
            Ok((assets, chunks))
        })
    }

    pub fn list_pinned_memory_items(
        &self,
        now_epoch: i64,
        limit: usize,
    ) -> Result<Vec<crate::clipboard_store::MemoryItem>, StorageError> {
        self.with_reader(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, kind, content, content_hash, source_app, source_domain, embed_status, created_at, updated_at, expires_at
                     FROM memory_items WHERE kind = 'pin' AND expires_at > ?1 ORDER BY updated_at DESC LIMIT ?2",
                )
                .map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt
                .query_map(rusqlite::params![now_epoch, limit as i64], |row| {
                    Ok(crate::clipboard_store::MemoryItem {
                        id: row.get::<_, i64>(0)? as u64,
                        kind: row.get(1)?,
                        content: row.get(2)?,
                        content_hash: row.get(3)?,
                        source_app: row.get(4)?,
                        source_domain: row.get(5)?,
                        embed_status: row.get(6)?,
                        created_at: row.get(7)?,
                        updated_at: row.get(8)?,
                        expires_at: row.get(9)?,
                    })
                })
                .map_err(|e| StorageError::Database(e.to_string()))?;
            Ok(rows.filter_map(Result::ok).collect())
        })
    }
}

fn fetch_assets_in(conn: &Connection, ids: &[Uuid]) -> Result<HashMap<Uuid, Asset>, StorageError> {
    let mut map = HashMap::new();
    for group in ids.chunks(128) {
        if group.is_empty() { continue; }
        let ph = std::iter::repeat_n("?", group.len()).collect::<Vec<_>>().join(",");
        let sql = format!(
            "SELECT id, file_path, file_name, mime_type, file_size, sha256, created_at, modified_at, indexed_at, status, metadata
             FROM assets WHERE id IN ({ph})"
        );
        let args: Vec<Value> = group.iter().map(|id| Value::Text(id.to_string())).collect();
        let mut stmt = conn.prepare(&sql).map_err(|e| StorageError::Database(e.to_string()))?;
        let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), |row| {
            let status = match row.get::<_, String>(9)?.as_str() {
                "indexed" => AssetStatus::Indexed,
                "processing" => AssetStatus::Processing,
                "failed" => AssetStatus::Failed,
                _ => AssetStatus::Pending,
            };
            let parse_dt = |s: String| DateTime::parse_from_rfc3339(&s).map(|d| d.with_timezone(&Utc)).unwrap_or_else(|_| Utc::now());
            Ok(Asset {
                id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                file_path: row.get(1)?, file_name: row.get(2)?, mime_type: row.get(3)?,
                file_size: row.get::<_, i64>(4)?.max(0) as u64, sha256: row.get(5)?,
                created_at: parse_dt(row.get(6)?), modified_at: parse_dt(row.get(7)?),
                indexed_at: row.get::<_, Option<String>>(8)?.and_then(|s| DateTime::parse_from_rfc3339(&s).ok().map(|d| d.with_timezone(&Utc))),
                status,
                metadata: serde_json::from_str(&row.get::<_, String>(10)?).unwrap_or(serde_json::json!({})),
            })
        }).map_err(|e| StorageError::Database(e.to_string()))?;
        for r in rows {
            let asset = r.map_err(|e| StorageError::Database(e.to_string()))?;
            map.insert(asset.id, asset);
        }
    }
    Ok(map)
}

fn fetch_chunks_in(conn: &Connection, ids: &[Uuid]) -> Result<ChunkHydrationMap, StorageError> {
    let mut map = HashMap::new();
    for group in ids.chunks(128) {
        if group.is_empty() { continue; }
        let ph = std::iter::repeat_n("?", group.len()).collect::<Vec<_>>().join(",");
        let sql = format!(
            "SELECT id, text_content, page_number, timestamp_start, timestamp_end FROM chunks WHERE id IN ({ph})"
        );
        let args: Vec<Value> = group.iter().map(|id| Value::Text(id.to_string())).collect();
        let mut stmt = conn.prepare(&sql).map_err(|e| StorageError::Database(e.to_string()))?;
        let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), |row| {
            Ok((
                Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                row.get::<_, Option<String>>(1)?,
                (row.get::<_, Option<u32>>(2)?, row.get::<_, Option<f64>>(3)?, row.get::<_, Option<f64>>(4)?),
            ))
        }).map_err(|e| StorageError::Database(e.to_string()))?;
        for r in rows {
            let (id, text, loc) = r.map_err(|e| StorageError::Database(e.to_string()))?;
            map.insert(id, (text, loc));
        }
    }
    Ok(map)
}
