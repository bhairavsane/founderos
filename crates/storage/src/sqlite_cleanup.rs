use crate::error::StorageError;
use crate::sqlite::SqliteStorage;
use crate::sqlite_library::CleanupReport;

impl SqliteStorage {
    /// Purges duplicate asset paths, pre-filter venv/pyc/lockfile bloat, and corrupt binary chunks.
    pub fn clean_index_bloat(&self) -> Result<CleanupReport, StorageError> {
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
             DELETE FROM chunks_fts WHERE asset_id IN (SELECT id FROM _dup_ids UNION SELECT id FROM _bloat_ids);
             DELETE FROM chunks WHERE asset_id IN (SELECT id FROM _dup_ids UNION SELECT id FROM _bloat_ids);
             DELETE FROM assets WHERE id IN (SELECT id FROM _dup_ids UNION SELECT id FROM _bloat_ids);",
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;

        let removed_corrupt_chunks = remove_corrupt_chunks_tx(&tx)?;
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))?;

        Ok(CleanupReport {
            removed_duplicates,
            removed_bloat,
            removed_corrupt_chunks,
        })
    }
}

fn remove_corrupt_chunks_tx(tx: &rusqlite::Transaction<'_>) -> Result<usize, StorageError> {
    let corrupt_pattern = format!("%{}%", '\u{FFFD}');
    tx.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS _corrupt_cids (id TEXT PRIMARY KEY);
         DELETE FROM _corrupt_cids;",
    )
    .map_err(|e| StorageError::Database(e.to_string()))?;

    tx.execute(
        "INSERT OR IGNORE INTO _corrupt_cids(id) SELECT id FROM chunks WHERE text_content LIKE ?1",
        rusqlite::params![corrupt_pattern],
    )
    .map_err(|e| StorageError::Database(e.to_string()))?;

    let count: usize = tx
        .query_row("SELECT COUNT(*) FROM _corrupt_cids", [], |r| r.get::<_, i64>(0))
        .unwrap_or(0)
        .max(0) as usize;

    if count > 0 {
        tx.execute_batch(
            "DELETE FROM vectors WHERE chunk_id IN (SELECT id FROM _corrupt_cids);
             DELETE FROM chunks_fts WHERE chunk_id IN (SELECT id FROM _corrupt_cids);
             DELETE FROM chunks WHERE id IN (SELECT id FROM _corrupt_cids);",
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;
    }
    Ok(count)
}
