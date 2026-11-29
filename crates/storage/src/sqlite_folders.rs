use crate::error::StorageError;
use crate::sqlite::SqliteStorage;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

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
        self.with_reader(scan_library_summary_single_pass)
    }
}

fn is_bloat_asset(path: &str, name: &str) -> bool {
    let lp = path.to_ascii_lowercase();
    let ln = name.to_ascii_lowercase();
    lp.contains("\\venv\\")
        || lp.contains("/venv/")
        || lp.contains("\\.venv\\")
        || lp.contains("/.venv/")
        || lp.contains("\\site-packages\\")
        || lp.contains("/site-packages/")
        || lp.contains("\\node_modules\\")
        || lp.contains("/node_modules/")
        || ln.ends_with(".pyc")
        || ln.ends_with(".pyo")
        || matches!(
            ln.as_str(),
            "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml" | "cargo.lock"
        )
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

fn scan_library_summary_single_pass(conn: &Connection) -> Result<LibrarySummary, StorageError> {
    let mut stmt = conn
        .prepare(
            "SELECT file_path, file_name, mime_type, file_size, status, COALESCE(indexed_at, modified_at)
             FROM assets",
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?.max(0) as u64,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })
        .map_err(|e| StorageError::Database(e.to_string()))?;

    let mut total_assets = 0usize;
    let mut docs_count = 0usize;
    let mut media_count = 0usize;
    let mut attention_count = 0usize;
    let mut bloat_count = 0usize;
    let mut seen_paths: HashSet<String> = HashSet::new();
    let mut folder_map: HashMap<String, (usize, u64, String)> = HashMap::new();

    for r in rows {
        let (path, name, mime, size, status, ts) =
            r.map_err(|e| StorageError::Database(e.to_string()))?;
        total_assets += 1;
        let is_media =
            mime.starts_with("image/") || mime.starts_with("audio/") || mime.starts_with("video/");
        if is_media {
            media_count += 1;
        } else {
            docs_count += 1;
        }
        if status == "failed" || status == "pending" {
            attention_count += 1;
        }
        let is_dup = !seen_paths.insert(path.clone());
        if is_dup || is_bloat_asset(&path, &name) {
            bloat_count += 1;
        }
        let root = extract_root_folder(&path);
        let entry = folder_map.entry(root).or_insert((0, 0, ts.clone()));
        entry.0 += 1;
        entry.1 += size;
        if ts > entry.2 {
            entry.2 = ts;
        }
    }

    let mut folders: Vec<FolderSummary> = folder_map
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

    Ok(LibrarySummary {
        total_assets,
        docs_count,
        media_count,
        attention_count,
        bloat_count,
        folders,
    })
}
