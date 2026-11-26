use crate::error::StorageError;
use crate::sqlite::SqliteStorage;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderSummary {
    pub path: String,
    pub name: String,
    pub file_count: usize,
    pub total_size_bytes: u64,
    pub last_indexed: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySummary {
    pub total_assets: usize,
    pub docs_count: usize,
    pub media_count: usize,
    pub attention_count: usize,
    pub bloat_count: usize,
    pub folders: Vec<FolderSummary>,
}

impl SqliteStorage {
    pub fn query_library_summary(&self) -> Result<LibrarySummary, StorageError> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| StorageError::Database(e.to_string()))?;
        let (total_assets, docs_count, media_count, attention_count) = query_counts(&conn)?;
        let bloat_count = count_bloat_rows(&conn)?;
        let folders = aggregate_root_folders(&conn)?;
        Ok(LibrarySummary {
            total_assets,
            docs_count,
            media_count,
            attention_count,
            bloat_count,
            folders,
        })
    }
}

fn query_counts(conn: &Connection) -> Result<(usize, usize, usize, usize), StorageError> {
    let row = conn
        .query_row(
            "SELECT
                COUNT(*),
                COALESCE(SUM(CASE WHEN mime_type NOT LIKE 'image/%' AND mime_type NOT LIKE 'audio/%' AND mime_type NOT LIKE 'video/%' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN mime_type LIKE 'image/%' OR mime_type LIKE 'audio/%' OR mime_type LIKE 'video/%' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status IN ('failed', 'pending') THEN 1 ELSE 0 END), 0)
             FROM assets",
            [],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)),
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;
    Ok((
        row.0.max(0) as usize,
        row.1.max(0) as usize,
        row.2.max(0) as usize,
        row.3.max(0) as usize,
    ))
}

fn count_bloat_rows(conn: &Connection) -> Result<usize, StorageError> {
    let dups: i64 = conn
        .query_row("SELECT COUNT(*) - COUNT(DISTINCT file_path) FROM assets", [], |r| r.get(0))
        .unwrap_or(0);
    let junk: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM assets WHERE
                file_path LIKE '%\\venv\\%' OR file_path LIKE '%/.venv/%'
                OR file_path LIKE '%\\.venv\\%' OR file_path LIKE '%/venv/%'
                OR file_path LIKE '%\\site-packages\\%' OR file_path LIKE '%/site-packages/%'
                OR file_path LIKE '%\\node_modules\\%' OR file_path LIKE '%/node_modules/%'
                OR file_name LIKE '%.pyc' OR file_name LIKE '%.pyo'
                OR file_name IN ('package-lock.json', 'yarn.lock', 'pnpm-lock.yaml', 'Cargo.lock')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    Ok((dups.max(0) + junk.max(0)) as usize)
}

fn extract_root_folder(file_path: &str) -> String {
    let sep = if file_path.contains('\\') { '\\' } else { '/' };
    let parts: Vec<&str> = file_path.split(['\\', '/']).filter(|s| !s.is_empty()).collect();
    if parts.len() <= 1 {
        return file_path.to_string();
    }
    if parts[0].ends_with(':') {
        let take_n = parts.len().saturating_sub(1).clamp(2, 3);
        return parts[..take_n].join(&sep.to_string());
    }
    let take_n = parts.len().saturating_sub(1).clamp(1, 3);
    format!("/{}", parts[..take_n].join("/"))
}

fn aggregate_root_folders(conn: &Connection) -> Result<Vec<FolderSummary>, StorageError> {
    let mut stmt = conn
        .prepare("SELECT file_path, file_size, COALESCE(indexed_at, modified_at) FROM assets")
        .map_err(|e| StorageError::Database(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?.max(0) as u64,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(|e| StorageError::Database(e.to_string()))?;
    let mut map: HashMap<String, (usize, u64, String)> = HashMap::new();
    for r in rows {
        let (path, size, ts) = r.map_err(|e| StorageError::Database(e.to_string()))?;
        let root = extract_root_folder(&path);
        let entry = map.entry(root).or_insert((0, 0, ts.clone()));
        entry.0 += 1;
        entry.1 += size;
        if ts > entry.2 {
            entry.2 = ts;
        }
    }
    let mut folders: Vec<FolderSummary> = map
        .into_iter()
        .map(|(path, (file_count, total_size_bytes, last_indexed))| {
            let name = path
                .rsplit(['\\', '/'])
                .find(|s| !s.is_empty())
                .unwrap_or(&path)
                .to_string();
            FolderSummary {
                path,
                name,
                file_count,
                total_size_bytes,
                last_indexed,
            }
        })
        .collect();
    folders.sort_by_key(|a| std::cmp::Reverse(a.file_count));
    folders.truncate(24);
    Ok(folders)
}
