use crate::error::StorageError;
use crate::sqlite::{ChunkLocation, SqliteStorage};
use chrono::{DateTime, Utc};
use founderos_domain::{Asset, AssetStatus};
use rusqlite::{params, types::Value, Row};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetPage {
    pub items: Vec<Asset>,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupReport {
    pub removed_duplicates: usize,
    pub removed_bloat: usize,
    pub removed_corrupt_chunks: usize,
}

impl SqliteStorage {
    pub fn query_assets_page(
        &self,
        offset: usize,
        limit: usize,
        search: Option<&str>,
        category: Option<&str>,
        folder_prefix: Option<&str>,
    ) -> Result<AssetPage, StorageError> {
        self.with_reader(|conn| {
            let (where_sql, mut args) = build_asset_filters(search, category, folder_prefix);

            let count_sql = format!("SELECT COUNT(*) FROM assets {where_sql}");
            let total: i64 = conn
                .query_row(&count_sql, rusqlite::params_from_iter(args.iter()), |r| r.get(0))
                .map_err(|e| StorageError::Database(e.to_string()))?;

            let page_sql = format!(
                "SELECT id, file_path, file_name, mime_type, file_size, sha256, created_at, modified_at, indexed_at, status, metadata
                 FROM assets {where_sql}
                 ORDER BY COALESCE(indexed_at, modified_at) DESC
                 LIMIT ? OFFSET ?"
            );
            args.push(Value::Integer(limit as i64));
            args.push(Value::Integer(offset as i64));

            let mut stmt = conn
                .prepare(&page_sql)
                .map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt
                .query_map(rusqlite::params_from_iter(args.iter()), parse_asset_row)
                .map_err(|e| StorageError::Database(e.to_string()))?;
            let mut items = Vec::new();
            for r in rows {
                items.push(r.map_err(|e| StorageError::Database(e.to_string()))?);
            }
            Ok(AssetPage {
                items,
                total: total.max(0) as usize,
            })
        })
    }

    pub fn list_attention_assets(&self, limit: usize) -> Result<Vec<Asset>, StorageError> {
        self.with_reader(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, file_path, file_name, mime_type, file_size, sha256, created_at, modified_at, indexed_at, status, metadata
                     FROM assets WHERE status IN ('failed', 'pending')
                     ORDER BY modified_at DESC LIMIT ?1",
                )
                .map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt
                .query_map(params![limit as i64], parse_asset_row)
                .map_err(|e| StorageError::Database(e.to_string()))?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r.map_err(|e| StorageError::Database(e.to_string()))?);
            }
            Ok(out)
        })
    }

    pub fn get_chunk_text(&self, chunk_id: &Uuid) -> Result<Option<String>, StorageError> {
        self.with_reader(|conn| {
            let mut stmt = conn
                .prepare("SELECT text_content FROM chunks WHERE id = ?1")
                .map_err(|e| StorageError::Database(e.to_string()))?;
            let mut rows = stmt
                .query_map(params![chunk_id.to_string()], |row| row.get(0))
                .map_err(|e| StorageError::Database(e.to_string()))?;
            Ok(rows.next().and_then(|r| r.ok()).flatten())
        })
    }

    pub fn get_chunk_location(&self, chunk_id: &Uuid) -> Result<ChunkLocation, StorageError> {
        self.with_reader(|conn| {
            let mut stmt = conn
                .prepare("SELECT page_number, timestamp_start, timestamp_end FROM chunks WHERE id = ?1")
                .map_err(|e| StorageError::Database(e.to_string()))?;
            let mut rows = stmt
                .query_map(params![chunk_id.to_string()], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })
                .map_err(|e| StorageError::Database(e.to_string()))?;
            Ok(rows.next().and_then(|r| r.ok()).unwrap_or((None, None, None)))
        })
    }

    pub fn get_asset_page_preview(&self, asset_id: &str, page: u32) -> Result<Option<(String, u32)>, StorageError> {
        self.with_reader(|conn| {
            let max_page: i64 = conn.query_row("SELECT COALESCE(MAX(page_number), 0) FROM chunks WHERE asset_id = ?1 AND page_number IS NOT NULL", params![asset_id], |r| r.get(0)).map_err(|e| StorageError::Database(e.to_string()))?;
            if max_page <= 0 { return Ok(None); }
            let mut stmt = conn.prepare("SELECT text_content FROM chunks WHERE asset_id = ?1 AND page_number = ?2 AND text_content IS NOT NULL ORDER BY chunk_index ASC").map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt.query_map(params![asset_id, page as i64], |r| r.get::<_, String>(0)).map_err(|e| StorageError::Database(e.to_string()))?;
            let parts: Vec<String> = rows.filter_map(Result::ok).collect();
            Ok(Some((parts.join("\n\n"), max_page as u32)))
        })
    }
}

fn build_asset_filters(
    search: Option<&str>,
    category: Option<&str>,
    folder_prefix: Option<&str>,
) -> (String, Vec<Value>) {
    let mut clauses = Vec::new();
    let mut args: Vec<Value> = Vec::new();

    if let Some(q) = search.map(str::trim).filter(|s| !s.is_empty()) {
        let p = format!("%{q}%");
        clauses.push("(file_name LIKE ? OR file_path LIKE ?)");
        args.push(Value::Text(p.clone()));
        args.push(Value::Text(p));
    }
    if let Some(folder) = folder_prefix.map(str::trim).filter(|s| !s.is_empty()) {
        let clean = folder.trim_end_matches(['\\', '/']);
        clauses.push("(file_path = ? OR file_path LIKE ? OR file_path LIKE ?)");
        args.push(Value::Text(clean.to_string()));
        args.push(Value::Text(format!("{clean}\\%")));
        args.push(Value::Text(format!("{clean}/%")));
    }
    match category {
        Some("docs") => clauses.push(
            "(mime_type NOT LIKE 'image/%' AND mime_type NOT LIKE 'audio/%' AND mime_type NOT LIKE 'video/%')",
        ),
        Some("media") => clauses.push(
            "(mime_type LIKE 'image/%' OR mime_type LIKE 'audio/%' OR mime_type LIKE 'video/%')",
        ),
        _ => {}
    }

    let where_sql = if clauses.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", clauses.join(" AND "))
    };
    (where_sql, args)
}

fn parse_asset_row(row: &Row<'_>) -> rusqlite::Result<Asset> {
    let status = match row.get::<_, String>(9)?.as_str() {
        "indexed" => AssetStatus::Indexed,
        "processing" => AssetStatus::Processing,
        "failed" => AssetStatus::Failed,
        _ => AssetStatus::Pending,
    };
    let created_s: String = row.get(6)?;
    let modified_s: String = row.get(7)?;
    let indexed_s: Option<String> = row.get(8)?;
    Ok(Asset {
        id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
        file_path: row.get(1)?,
        file_name: row.get(2)?,
        mime_type: row.get(3)?,
        file_size: row.get::<_, i64>(4)?.max(0) as u64,
        sha256: row.get(5)?,
        created_at: DateTime::parse_from_rfc3339(&created_s)
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now()),
        modified_at: DateTime::parse_from_rfc3339(&modified_s)
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now()),
        indexed_at: indexed_s.and_then(|s| {
            DateTime::parse_from_rfc3339(&s)
                .map(|d| d.with_timezone(&Utc))
                .ok()
        }),
        status,
        metadata: serde_json::from_str(&row.get::<_, String>(10)?).unwrap_or(serde_json::json!({})),
    })
}
