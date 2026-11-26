use crate::error::StorageError;
use crate::fts::{build_fts_query, extract_active_keywords};
use crate::sqlite::SqliteStorage;
use crate::vector_rebuild::chunk_uuid_to_u64;
use founderos_domain::VectorSignature;
use rusqlite::{params, Connection, Transaction};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use uuid::Uuid;

pub const MAX_CLIPBOARD_TEXT_BYTES: usize = 64 * 1024;
pub const MEMORY_ID_NAMESPACE_BIT: u64 = 1u64 << 62;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MemoryItem {
    pub id: u64, pub kind: String, pub content: String, pub content_hash: String,
    pub source_app: Option<String>, pub source_domain: Option<String>,
    pub embed_status: String, pub created_at: i64, pub updated_at: i64, pub expires_at: i64,
}
const MEMORY_COLS: &str = "id, kind, content, content_hash, source_app, source_domain, embed_status, created_at, updated_at, expires_at";

pub fn harden_sqlite_permissions(db_path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Some(dir) = db_path.parent() {
            if dir.exists() { let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)); }
        }
        for suffix in ["", "-wal", "-shm"] {
            let p = if suffix.is_empty() { db_path.to_path_buf() } else { Path::new(&format!("{}{suffix}", db_path.display())).to_path_buf() };
            if p.exists() { let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)); }
        }
    }
    #[cfg(not(unix))]
    let _ = db_path;
}

pub fn init_memory_schema(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS memory_items (id INTEGER PRIMARY KEY, kind TEXT NOT NULL, content TEXT NOT NULL, content_hash TEXT NOT NULL, source_app TEXT, source_domain TEXT, embed_status TEXT NOT NULL DEFAULT 'pending_embed', created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, expires_at INTEGER NOT NULL);
         CREATE INDEX IF NOT EXISTS idx_memory_items_expires_at ON memory_items(expires_at);
         CREATE INDEX IF NOT EXISTS idx_memory_items_hash ON memory_items(content_hash);
         CREATE INDEX IF NOT EXISTS idx_memory_items_embed_status ON memory_items(embed_status);
         CREATE TABLE IF NOT EXISTS memory_vectors (memory_id INTEGER PRIMARY KEY, signature TEXT NOT NULL, embedding BLOB NOT NULL);
         CREATE VIRTUAL TABLE IF NOT EXISTS memory_items_fts USING fts5(item_id UNINDEXED, content, tokenize='porter unicode61');",
    ).map_err(|e| StorageError::Database(e.to_string()))
}

pub fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes { return s.to_string(); }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) { end -= 1; }
    s[..end].to_string()
}

pub fn compute_content_hash(kind: &str, content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(kind.as_bytes());
    hasher.update(b":");
    hasher.update(content.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn next_memory_id(tx: &Transaction<'_>) -> u64 {
    loop {
        let cand = (chunk_uuid_to_u64(&Uuid::new_v4()) & 0x3FFF_FFFF_FFFF_FFFF) | MEMORY_ID_NAMESPACE_BIT;
        let exists: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM memory_items WHERE id = ?1)", params![cand as i64], |r| r.get(0)).unwrap_or(false);
        if !exists { return cand; }
    }
}

fn parse_memory_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MemoryItem> {
    Ok(MemoryItem {
        id: row.get::<_, i64>(0)? as u64, kind: row.get(1)?, content: row.get(2)?, content_hash: row.get(3)?,
        source_app: row.get(4)?, source_domain: row.get(5)?, embed_status: row.get(6)?,
        created_at: row.get(7)?, updated_at: row.get(8)?, expires_at: row.get(9)?,
    })
}

impl SqliteStorage {
    pub fn upsert_memory_item(&self, kind: &str, raw_content: &str, source_app: Option<&str>, source_domain: Option<&str>, now_epoch: i64, ttl_secs: i64) -> Result<MemoryItem, StorageError> {
        let content = truncate_utf8_bytes(raw_content, MAX_CLIPBOARD_TEXT_BYTES);
        let hash = compute_content_hash(kind, &content);
        let expires_at = now_epoch.saturating_add(ttl_secs.max(1));
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        let existing: Option<i64> = tx.query_row("SELECT id FROM memory_items WHERE content_hash = ?1 AND expires_at > ?2 LIMIT 1", params![&hash, now_epoch], |r| r.get(0)).ok();
        let id = if let Some(old_id) = existing {
            tx.execute("UPDATE memory_items SET updated_at = ?2, expires_at = ?3, source_app = COALESCE(?4, source_app), source_domain = COALESCE(?5, source_domain) WHERE id = ?1", params![old_id, now_epoch, expires_at, source_app, source_domain]).map_err(|e| StorageError::Database(e.to_string()))?;
            old_id
        } else {
            let new_id = next_memory_id(&tx) as i64;
            tx.execute("INSERT INTO memory_items (id, kind, content, content_hash, source_app, source_domain, embed_status, created_at, updated_at, expires_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending_embed', ?7, ?7, ?8)", params![new_id, kind, &content, &hash, source_app, source_domain, now_epoch, expires_at]).map_err(|e| StorageError::Database(e.to_string()))?;
            tx.execute("INSERT INTO memory_items_fts (item_id, content) VALUES (?1, ?2)", params![new_id.to_string(), &content]).map_err(|e| StorageError::Database(e.to_string()))?;
            new_id
        };
        let item = tx.query_row(&format!("SELECT {MEMORY_COLS} FROM memory_items WHERE id = ?1"), params![id], parse_memory_row).map_err(|e| StorageError::Database(e.to_string()))?;
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))?;
        Ok(item)
    }

    pub fn prune_expired(&self, now_epoch: i64) -> Result<Vec<u64>, StorageError> {
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        let ids: Vec<i64> = tx.prepare("SELECT id FROM memory_items WHERE expires_at <= ?1").map_err(|e| StorageError::Database(e.to_string()))?.query_map(params![now_epoch], |r| r.get(0)).map_err(|e| StorageError::Database(e.to_string()))?.filter_map(Result::ok).collect();
        for &id in &ids {
            tx.execute("DELETE FROM memory_items_fts WHERE item_id = ?1", params![id.to_string()]).map_err(|e| StorageError::Database(e.to_string()))?;
            tx.execute("DELETE FROM memory_vectors WHERE memory_id = ?1", params![id]).map_err(|e| StorageError::Database(e.to_string()))?;
            tx.execute("DELETE FROM memory_items WHERE id = ?1", params![id]).map_err(|e| StorageError::Database(e.to_string()))?;
        }
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))?;
        Ok(ids.into_iter().map(|i| i as u64).collect())
    }

    pub fn delete_memory_item(&self, id: u64) -> Result<bool, StorageError> {
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        tx.execute("DELETE FROM memory_items_fts WHERE item_id = ?1", params![(id as i64).to_string()]).map_err(|e| StorageError::Database(e.to_string()))?;
        tx.execute("DELETE FROM memory_vectors WHERE memory_id = ?1", params![id as i64]).map_err(|e| StorageError::Database(e.to_string()))?;
        let removed = tx.execute("DELETE FROM memory_items WHERE id = ?1", params![id as i64]).map_err(|e| StorageError::Database(e.to_string()))?;
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))?;
        Ok(removed > 0)
    }

    pub fn clear_memory_items(&self) -> Result<Vec<u64>, StorageError> {
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        let ids: Vec<i64> = tx.prepare("SELECT id FROM memory_items").map_err(|e| StorageError::Database(e.to_string()))?.query_map([], |r| r.get(0)).map_err(|e| StorageError::Database(e.to_string()))?.filter_map(Result::ok).collect();
        tx.execute_batch("DELETE FROM memory_items_fts; DELETE FROM memory_vectors; DELETE FROM memory_items;").map_err(|e| StorageError::Database(e.to_string()))?;
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))?;
        Ok(ids.into_iter().map(|i| i as u64).collect())
    }

    pub fn list_memory_items(&self, now_epoch: i64, limit: usize) -> Result<Vec<MemoryItem>, StorageError> {
        self.with_reader(|conn| {
            let mut stmt = conn.prepare(&format!("SELECT {MEMORY_COLS} FROM memory_items WHERE expires_at > ?1 ORDER BY updated_at DESC LIMIT ?2")).map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt.query_map(params![now_epoch, limit as i64], parse_memory_row).map_err(|e| StorageError::Database(e.to_string()))?;
            Ok(rows.filter_map(Result::ok).collect())
        })
    }

    pub fn search_memory_fts(&self, query: &str, now_epoch: i64, limit: usize) -> Result<Vec<(MemoryItem, f32)>, StorageError> {
        let active = extract_active_keywords(query);
        if active.is_empty() || limit == 0 { return Ok(Vec::new()); }
        let match_expr = build_fts_query(&active, " OR ");
        self.with_reader(|conn| {
            let mut stmt = conn.prepare("SELECT m.id, m.kind, m.content, m.content_hash, m.source_app, m.source_domain, m.embed_status, m.created_at, m.updated_at, m.expires_at, bm25(memory_items_fts) as rank FROM memory_items_fts f JOIN memory_items m ON m.id = CAST(f.item_id AS INTEGER) WHERE memory_items_fts MATCH ?1 AND m.expires_at > ?2 ORDER BY rank ASC LIMIT ?3").map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt.query_map(params![&match_expr, now_epoch, limit as i64], |r| Ok((parse_memory_row(r)?, (-(r.get::<_, f64>(10)? as f32)).max(0.01)))).map_err(|e| StorageError::Database(e.to_string()))?;
            Ok(rows.filter_map(Result::ok).collect())
        })
    }

    pub fn list_pending_embed_memory_items(&self, now_epoch: i64, limit: usize) -> Result<Vec<(u64, String)>, StorageError> {
        self.with_reader(|conn| {
            let mut stmt = conn.prepare("SELECT id, content FROM memory_items WHERE embed_status = 'pending_embed' AND expires_at > ?1 AND LENGTH(TRIM(content)) > 0 ORDER BY updated_at DESC LIMIT ?2").map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt.query_map(params![now_epoch, limit as i64], |r| Ok((r.get::<_, i64>(0)? as u64, r.get(1)?))).map_err(|e| StorageError::Database(e.to_string()))?;
            Ok(rows.filter_map(Result::ok).collect())
        })
    }

    pub fn mark_memory_items_embedded(&self, items: &[(u64, &VectorSignature, &[f32])]) -> Result<usize, StorageError> {
        if items.is_empty() { return Ok(0); }
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        for (id, sig, vec) in items {
            let sig_json = serde_json::to_string(sig).map_err(|e| StorageError::Database(e.to_string()))?;
            let blob: Vec<u8> = vec.iter().flat_map(|f| f.to_le_bytes()).collect();
            tx.execute("INSERT INTO memory_vectors (memory_id, signature, embedding) VALUES (?1, ?2, ?3) ON CONFLICT(memory_id) DO UPDATE SET signature=excluded.signature, embedding=excluded.embedding", params![*id as i64, sig_json, blob]).map_err(|e| StorageError::Database(e.to_string()))?;
            tx.execute("UPDATE memory_items SET embed_status = 'embedded' WHERE id = ?1", params![*id as i64]).map_err(|e| StorageError::Database(e.to_string()))?;
        }
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))?;
        Ok(items.len())
    }

    pub fn get_memory_items_by_ids(&self, ids: &[u64], now_epoch: i64) -> Result<Vec<MemoryItem>, StorageError> {
        if ids.is_empty() { return Ok(Vec::new()); }
        self.with_reader(|conn| {
            let mut stmt = conn.prepare(&format!("SELECT {MEMORY_COLS} FROM memory_items WHERE id = ?1 AND expires_at > ?2 LIMIT 1")).map_err(|e| StorageError::Database(e.to_string()))?;
            Ok(ids.iter().filter_map(|id| stmt.query_row(params![*id as i64, now_epoch], parse_memory_row).ok()).collect())
        })
    }

    pub fn load_active_memory_vectors(&self, sig: &VectorSignature, now_epoch: i64) -> Result<Vec<(u64, Vec<f32>)>, StorageError> {
        let sig_json = serde_json::to_string(sig).map_err(|e| StorageError::Database(e.to_string()))?;
        self.with_reader(|conn| {
        let mut stmt = conn.prepare("SELECT v.memory_id, v.embedding FROM memory_vectors v JOIN memory_items m ON m.id = v.memory_id WHERE v.signature = ?1 AND m.expires_at > ?2").map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt.query_map(params![sig_json, now_epoch], |r| {
                let blob: Vec<u8> = r.get(1)?;
                Ok((r.get::<_, i64>(0)? as u64, blob.as_chunks::<4>().0.iter().copied().map(f32::from_le_bytes).collect()))
            }).map_err(|e| StorageError::Database(e.to_string()))?;
            Ok(rows.filter_map(Result::ok).collect())
        })
    }
}
