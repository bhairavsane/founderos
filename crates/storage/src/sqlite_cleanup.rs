use crate::error::StorageError;
use crate::sqlite::SqliteStorage;
use crate::sqlite_library::CleanupReport;

impl SqliteStorage {
    /// Purges duplicate asset paths, pre-filter venv/pyc/lockfile bloat, and corrupt binary chunks.
    pub fn clean_index_bloat(&self) -> Result<CleanupReport, StorageError> {
        let _ = self.ensure_indexes();
        let mut conn = self
            .conn
            .lock()
            .map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn
            .transaction()
            .map_err(|e| StorageError::Database(e.to_string()))?;

        tx.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS _dup_ids (id TEXT PRIMARY KEY);
             DELETE FROM _dup_ids;
             INSERT INTO _dup_ids(id)
             SELECT a.id FROM assets a
             WHERE a.rowid NOT IN (
                 SELECT MAX(rowid) FROM assets GROUP BY file_path
             );",
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;

        let removed_duplicates: usize = tx
            .query_row("SELECT COUNT(*) FROM _dup_ids", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0)
            .max(0) as usize;

        tx.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS _bloat_ids (id TEXT PRIMARY KEY);
             DELETE FROM _bloat_ids;
             INSERT OR IGNORE INTO _bloat_ids(id)
             SELECT id FROM assets WHERE
                file_path LIKE '%\\venv\\%' OR file_path LIKE '%/.venv/%'
                OR file_path LIKE '%\\.venv\\%' OR file_path LIKE '%/venv/%'
                OR file_path LIKE '%\\site-packages\\%' OR file_path LIKE '%/site-packages/%'
                OR file_path LIKE '%\\node_modules\\%' OR file_path LIKE '%/node_modules/%'
                OR file_name LIKE '%.pyc' OR file_name LIKE '%.pyo'
                OR file_name IN ('package-lock.json', 'yarn.lock', 'pnpm-lock.yaml', 'Cargo.lock');",
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;

        let removed_bloat: usize = tx
            .query_row(
                "SELECT COUNT(*) FROM _bloat_ids WHERE id NOT IN (SELECT id FROM _dup_ids)",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
            .max(0) as usize;

        tx.execute_batch(
            "DELETE FROM vectors WHERE asset_id IN (SELECT id FROM _dup_ids UNION SELECT id FROM _bloat_ids);
             DELETE FROM chunks WHERE asset_id IN (SELECT id FROM _dup_ids UNION SELECT id FROM _bloat_ids);
             DELETE FROM assets WHERE id IN (SELECT id FROM _dup_ids UNION SELECT id FROM _bloat_ids);",
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;

        let removed_corrupt_chunks = remove_corrupt_chunks_tx(&tx)?;
        let did_modify = removed_duplicates > 0 || removed_bloat > 0 || removed_corrupt_chunks > 0;

        if did_modify {
            // Rebuild FTS5 sequentially from surviving chunks instead of scanning 487k inverted-index rows per delete.
            tx.execute_batch(
                "DROP TABLE IF EXISTS chunks_fts;
                 CREATE VIRTUAL TABLE chunks_fts USING fts5(chunk_id UNINDEXED, asset_id UNINDEXED, content, tokenize='porter unicode61');
                 INSERT INTO chunks_fts(chunk_id, asset_id, content)
                 SELECT id, asset_id, text_content FROM chunks WHERE text_content IS NOT NULL;",
            )
            .map_err(|e| StorageError::Database(e.to_string()))?;
        }

        tx.commit().map_err(|e| StorageError::Database(e.to_string()))?;
        if did_modify {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }

        Ok(CleanupReport {
            removed_duplicates,
            removed_bloat,
            removed_corrupt_chunks,
        })
    }

    /// Removes indexed SQL database dumps/backups and returns deleted chunk UUIDs for vector tombstoning.
    pub fn purge_sql_dump_assets(&self) -> Result<Vec<uuid::Uuid>, StorageError> {
        let has_candidates: bool = self.with_reader(|conn| {
            let found: i64 = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM assets WHERE LOWER(file_name) LIKE '%.sql%' OR LOWER(file_name) LIKE '%.dump')",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            Ok(found != 0)
        })?;
        if !has_candidates {
            return Ok(Vec::new());
        }
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        tx.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS _sql_dump_assets (id TEXT PRIMARY KEY);
             DELETE FROM _sql_dump_assets;
             INSERT OR IGNORE INTO _sql_dump_assets(id)
             SELECT DISTINCT a.id FROM assets a
             LEFT JOIN chunks c ON c.asset_id = a.id
             WHERE LOWER(a.file_name) LIKE '%backup%.sql'
                OR LOWER(a.file_name) LIKE '%export%.sql'
                OR LOWER(a.file_name) LIKE '%dump%.sql'
                OR LOWER(a.file_name) LIKE '%\\_db\\_%.sql' ESCAPE '\\'
                OR LOWER(a.file_name) LIKE '%.sql.bak'
                OR LOWER(a.file_name) LIKE '%.dump'
                OR (LOWER(a.file_name) LIKE '%.sql' AND (
                    LOWER(COALESCE(c.text_content, '')) LIKE '%mysql dump%'
                    OR LOWER(COALESCE(c.text_content, '')) LIKE '%postgresql database dump%'
                    OR LOWER(COALESCE(c.text_content, '')) LIKE '%pg_dump%'
                    OR LOWER(COALESCE(c.text_content, '')) LIKE '%set statement_timeout%'
                    OR LOWER(COALESCE(c.text_content, '')) LIKE '%lock tables%'
                ));",
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;

        let chunk_ids: Vec<uuid::Uuid> = {
            let mut stmt = tx
                .prepare("SELECT id FROM chunks WHERE asset_id IN (SELECT id FROM _sql_dump_assets)")
                .map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| StorageError::Database(e.to_string()))?;
            rows.filter_map(Result::ok).filter_map(|s| uuid::Uuid::parse_str(&s).ok()).collect()
        };

        let asset_count: i64 = tx
            .query_row("SELECT COUNT(*) FROM _sql_dump_assets", [], |r| r.get(0))
            .unwrap_or(0);
        if asset_count > 0 {
            tx.execute_batch(
                "DELETE FROM vectors WHERE asset_id IN (SELECT id FROM _sql_dump_assets);
                 DELETE FROM chunks WHERE asset_id IN (SELECT id FROM _sql_dump_assets);
                 DELETE FROM assets WHERE id IN (SELECT id FROM _sql_dump_assets);
                 DROP TABLE IF EXISTS chunks_fts;
                 CREATE VIRTUAL TABLE chunks_fts USING fts5(chunk_id UNINDEXED, asset_id UNINDEXED, content, tokenize='porter unicode61');
                 INSERT INTO chunks_fts(chunk_id, asset_id, content)
                 SELECT id, asset_id, text_content FROM chunks WHERE text_content IS NOT NULL;",
            )
            .map_err(|e| StorageError::Database(e.to_string()))?;
        }
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))?;
        if asset_count > 0 {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
        Ok(chunk_ids)
    }

    pub fn has_indexed_asset_path(&self, file_path: &str) -> Result<bool, StorageError> {
        let normalized = file_path.replace('\\', "/").to_ascii_lowercase();
        self.with_reader(|conn| {
            let found: i64 = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM assets WHERE LOWER(REPLACE(file_path, '\\', '/')) = ?1)",
                    [&normalized],
                    |r| r.get(0),
                )
                .map_err(|e| StorageError::Database(e.to_string()))?;
            Ok(found != 0)
        })
    }
}

fn remove_corrupt_chunks_tx(tx: &rusqlite::Transaction<'_>) -> Result<usize, StorageError> {
    let corrupt_pattern = format!("%{}%", '\u{FFFD}');
    tx.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS _corrupt_cids (id TEXT PRIMARY KEY, asset_id TEXT);
         DELETE FROM _corrupt_cids;",
    )
    .map_err(|e| StorageError::Database(e.to_string()))?;

    tx.execute(
        "INSERT OR IGNORE INTO _corrupt_cids(id, asset_id)
         SELECT id, asset_id FROM chunks WHERE text_content LIKE ?1",
        rusqlite::params![corrupt_pattern],
    )
    .map_err(|e| StorageError::Database(e.to_string()))?;

    let count: usize = tx
        .query_row("SELECT COUNT(*) FROM _corrupt_cids", [], |r| r.get::<_, i64>(0))
        .unwrap_or(0)
        .max(0) as usize;

    if count > 0 {
        tx.execute_batch(
            "DELETE FROM vectors WHERE asset_id IN (SELECT DISTINCT asset_id FROM _corrupt_cids)
               AND chunk_id IN (SELECT id FROM _corrupt_cids);
             DELETE FROM chunks WHERE id IN (SELECT id FROM _corrupt_cids);",
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;
    }
    Ok(count)
}
