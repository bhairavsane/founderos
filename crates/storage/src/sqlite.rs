use crate::error::StorageError;
use chrono::Utc;
use founderos_domain::{Asset, AssetStatus, Chunk, Modality};
use rusqlite::{params, Connection};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub type ChunkLocation = (Option<u32>, Option<f64>, Option<f64>);

#[derive(Clone)]
pub struct SqliteStorage {
    pub(crate) conn: Arc<Mutex<Connection>>,
    pub(crate) readers: Vec<Arc<Mutex<Connection>>>,
    pub(crate) reader_seq: Arc<AtomicUsize>,
}

impl SqliteStorage {
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory().map_err(|e| StorageError::Database(e.to_string()))?;
        let storage = Self {
            conn: Arc::new(Mutex::new(conn)),
            readers: Vec::new(),
            reader_seq: Arc::new(AtomicUsize::new(0)),
        };
        storage.initialize_schema()?;
        Ok(storage)
    }

    pub fn open(path: &str) -> Result<Self, StorageError> {
        let conn = Connection::open(path).map_err(|e| StorageError::Database(e.to_string()))?;
        let mut storage = Self {
            conn: Arc::new(Mutex::new(conn)),
            readers: Vec::new(),
            reader_seq: Arc::new(AtomicUsize::new(0)),
        };
        storage.initialize_schema()?;
        crate::clipboard_store::harden_sqlite_permissions(std::path::Path::new(path));
        for _ in 0..4 {
            if let Ok(r_conn) = Connection::open(path) {
                if Self::configure_reader(&r_conn).is_ok() {
                    storage.readers.push(Arc::new(Mutex::new(r_conn)));
                }
            }
        }
        Ok(storage)
    }

    pub(crate) fn with_reader<T>(&self, f: impl FnOnce(&Connection) -> Result<T, StorageError>) -> Result<T, StorageError> {
        if !self.readers.is_empty() {
            let start = self.reader_seq.fetch_add(1, Ordering::Relaxed);
            for offset in 0..self.readers.len() {
                if let Ok(guard) = self.readers[(start + offset) % self.readers.len()].try_lock() {
                    return f(&guard);
                }
            }
            let guard = self.readers[start % self.readers.len()].lock().map_err(|e| StorageError::Database(e.to_string()))?;
            return f(&guard);
        }
        let conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        f(&conn)
    }

    fn initialize_schema(&self) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        Self::configure_connection(&conn)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS assets (
                id TEXT PRIMARY KEY, file_path TEXT NOT NULL, file_name TEXT NOT NULL,
                mime_type TEXT NOT NULL, file_size INTEGER NOT NULL, sha256 TEXT NOT NULL,
                created_at TEXT NOT NULL, modified_at TEXT NOT NULL, indexed_at TEXT,
                status TEXT NOT NULL, metadata TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS chunks (
                id TEXT PRIMARY KEY, asset_id TEXT NOT NULL, chunk_index INTEGER NOT NULL,
                modality TEXT NOT NULL, text_content TEXT, page_number INTEGER,
                timestamp_start REAL, timestamp_end REAL, metadata TEXT NOT NULL,
                embed_status TEXT NOT NULL DEFAULT 'indexed',
                FOREIGN KEY(asset_id) REFERENCES assets(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS vectors (
                id TEXT PRIMARY KEY, chunk_id TEXT NOT NULL, asset_id TEXT NOT NULL,
                modality TEXT NOT NULL, signature TEXT NOT NULL, embedding BLOB NOT NULL,
                FOREIGN KEY(asset_id) REFERENCES assets(id) ON DELETE CASCADE
            );
            CREATE VIRTUAL TABLE IF NOT EXISTS chunks_fts USING fts5(chunk_id UNINDEXED, asset_id UNINDEXED, content, tokenize='porter unicode61');",
        ).map_err(|e| StorageError::Database(e.to_string()))?;
        crate::sqlite_pending::migrate_chunks_embed_status(&conn)?;
        crate::clipboard_store::init_memory_schema(&conn)?;
        crate::sqlite_embed_cache::init_embed_cache_schema(&conn)?;
        crate::meeting_store::init_meeting_schema(&conn)?;
        Ok(())
    }

    pub fn ensure_indexes(&self) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_vectors_signature ON vectors(signature);
             CREATE INDEX IF NOT EXISTS idx_vectors_sig_meta ON vectors(signature, chunk_id, asset_id, modality);
             CREATE INDEX IF NOT EXISTS idx_vectors_asset_id ON vectors(asset_id);
             CREATE INDEX IF NOT EXISTS idx_assets_file_path ON assets(file_path);
             CREATE INDEX IF NOT EXISTS idx_assets_status ON assets(status);
             CREATE INDEX IF NOT EXISTS idx_assets_modified_at ON assets(modified_at DESC);
             CREATE INDEX IF NOT EXISTS idx_chunks_asset_id ON chunks(asset_id);
             CREATE INDEX IF NOT EXISTS idx_chunks_embed_status ON chunks(embed_status);",
        ).map_err(|e| StorageError::Database(e.to_string()))
    }

    pub fn insert_asset(&self, asset: &Asset) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        Self::insert_asset_with(&conn, asset)
    }

    pub(crate) fn insert_asset_with(conn: &Connection, asset: &Asset) -> Result<(), StorageError> {
        let status_str = match asset.status {
            AssetStatus::Pending => "pending",
            AssetStatus::Processing => "processing",
            AssetStatus::Indexed => "indexed",
            AssetStatus::Failed => "failed",
        };
        conn.execute(
            "INSERT INTO assets (id, file_path, file_name, mime_type, file_size, sha256, created_at, modified_at, indexed_at, status, metadata)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(id) DO UPDATE SET
                file_path=excluded.file_path, file_name=excluded.file_name, mime_type=excluded.mime_type,
                file_size=excluded.file_size, sha256=excluded.sha256, modified_at=excluded.modified_at,
                indexed_at=excluded.indexed_at, status=excluded.status, metadata=excluded.metadata",
            params![
                asset.id.to_string(), asset.file_path, asset.file_name, asset.mime_type,
                asset.file_size as i64, asset.sha256, asset.created_at.to_rfc3339(),
                asset.modified_at.to_rfc3339(), asset.indexed_at.map(|t| t.to_rfc3339()),
                status_str, asset.metadata.to_string(),
            ],
        ).map_err(|e| StorageError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn insert_chunk(&self, chunk: &Chunk) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        conn.execute(
            "INSERT INTO chunks (id, asset_id, chunk_index, modality, text_content, page_number, timestamp_start, timestamp_end, metadata)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
                chunk_index=excluded.chunk_index, modality=excluded.modality, text_content=excluded.text_content,
                page_number=excluded.page_number, timestamp_start=excluded.timestamp_start, timestamp_end=excluded.timestamp_end,
                metadata=excluded.metadata",
            params![
                chunk.id.to_string(), chunk.asset_id.to_string(), chunk.chunk_index,
                chunk.modality.as_str(), chunk.text_content, chunk.page_number,
                chunk.timestamp_start, chunk.timestamp_end, chunk.metadata.to_string(),
            ],
        ).map_err(|e| StorageError::Database(e.to_string()))?;

        if let Some(ref text) = chunk.text_content {
            conn.execute(
                "INSERT INTO chunks_fts (chunk_id, asset_id, content) VALUES (?1, ?2, ?3)",
                params![chunk.id.to_string(), chunk.asset_id.to_string(), text],
            ).map_err(|e| StorageError::Database(e.to_string()))?;
        }
        Ok(())
    }

    pub fn search_fts(&self, query: &str, limit: usize) -> Result<Vec<(Uuid, Uuid, f32, String)>, StorageError> {
        self.with_reader(|conn| crate::fts::search_fts_internal(conn, query, limit))
    }

    fn row_to_asset(row: &rusqlite::Row<'_>) -> rusqlite::Result<Asset> {
        let status = match row.get::<_, String>(9)?.as_str() {
            "indexed" => AssetStatus::Indexed,
            "processing" => AssetStatus::Processing,
            "failed" => AssetStatus::Failed,
            _ => AssetStatus::Pending,
        };
        Ok(Asset {
            id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
            file_path: row.get(1)?, file_name: row.get(2)?, mime_type: row.get(3)?,
            file_size: row.get::<_, i64>(4)? as u64, sha256: row.get(5)?,
            created_at: Utc::now(), modified_at: Utc::now(), indexed_at: None, status,
            metadata: serde_json::from_str(&row.get::<_, String>(10)?).unwrap_or(serde_json::json!({})),
        })
    }

    pub fn get_asset(&self, id: &Uuid) -> Result<Option<Asset>, StorageError> {
        self.with_reader(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, file_path, file_name, mime_type, file_size, sha256, created_at, modified_at, indexed_at, status, metadata
                 FROM assets WHERE id = ?1",
            ).map_err(|e| StorageError::Database(e.to_string()))?;
            let mut rows = stmt.query(params![id.to_string()]).map_err(|e| StorageError::Database(e.to_string()))?;
            match rows.next().map_err(|e| StorageError::Database(e.to_string()))? {
                Some(row) => Ok(Some(Self::row_to_asset(row).map_err(|e| StorageError::Database(e.to_string()))?)),
                None => Ok(None),
            }
        })
    }

    pub fn list_chunks_for_asset(&self, asset_id: Uuid) -> Result<Vec<Chunk>, StorageError> {
        self.with_reader(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, chunk_index, modality, text_content, page_number, timestamp_start, timestamp_end, metadata
                 FROM chunks WHERE asset_id = ?1 ORDER BY chunk_index ASC",
            ).map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt.query_map(params![asset_id.to_string()], |row| {
                let modality_str: String = row.get(2)?;
                let meta_str: String = row.get(7)?;
                Ok(Chunk {
                    id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    asset_id, chunk_index: row.get(1)?,
                    modality: Modality::from_mime_type(&format!("{modality_str}/plain")),
                    text_content: row.get(3)?, page_number: row.get(4)?,
                    timestamp_start: row.get(5)?, timestamp_end: row.get(6)?,
                    metadata: serde_json::from_str(&meta_str).unwrap_or(serde_json::json!({})),
                })
            }).map_err(|e| StorageError::Database(e.to_string()))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| StorageError::Database(e.to_string()))
        })
    }

    pub fn list_all_assets(&self) -> Result<Vec<Asset>, StorageError> {
        self.with_reader(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, file_path, file_name, mime_type, file_size, sha256, created_at, modified_at, indexed_at, status, metadata
                 FROM assets ORDER BY modified_at DESC",
            ).map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt.query_map([], Self::row_to_asset).map_err(|e| StorageError::Database(e.to_string()))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| StorageError::Database(e.to_string()))
        })
    }

    pub fn delete_asset(&self, id: &Uuid) -> Result<(), StorageError> {
        self.delete_assets_batch(std::slice::from_ref(id))?;
        Ok(())
    }

    pub fn shrink_memory(&self) {
        if let Ok(c) = self.conn.try_lock() { let _ = c.execute_batch("PRAGMA shrink_memory;"); }
        for r in &self.readers {
            if let Ok(c) = r.try_lock() { let _ = c.execute_batch("PRAGMA shrink_memory;"); }
        }
    }
}
