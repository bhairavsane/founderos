use crate::error::StorageError;
use crate::sqlite::SqliteStorage;

impl SqliteStorage {
    /// Clears legacy PDF chunks polluted with raw PDF object/stream syntax and flags affected assets.
    pub fn clean_corrupt_pdf_chunks(&self) -> Result<usize, StorageError> {
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;

        tx.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS _raw_pdf_cids (id TEXT PRIMARY KEY, asset_id TEXT);
             DELETE FROM _raw_pdf_cids;
             INSERT OR IGNORE INTO _raw_pdf_cids(id, asset_id)
             SELECT c.id, c.asset_id FROM chunks c
             JOIN assets a ON a.id = c.asset_id
             WHERE LOWER(a.file_name) LIKE '%.pdf' AND c.text_content IS NOT NULL AND (
                LOWER(c.text_content) LIKE '%endobj%'
                OR LOWER(c.text_content) LIKE '%endstream%'
                OR LOWER(c.text_content) LIKE '% 0 obj%'
                OR LOWER(c.text_content) LIKE '%/flatedecode%'
                OR LOWER(c.text_content) LIKE '%startxref%'
             );",
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;

        let count: usize = tx
            .query_row("SELECT COUNT(*) FROM _raw_pdf_cids", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0)
            .max(0) as usize;

        if count > 0 {
            tx.execute_batch(
                "UPDATE assets SET status = 'needs_reindex'
                 WHERE id IN (SELECT DISTINCT asset_id FROM _raw_pdf_cids);
                 UPDATE chunks SET text_content = NULL
                 WHERE id IN (SELECT id FROM _raw_pdf_cids);
                 DROP TABLE IF EXISTS chunks_fts;
                 CREATE VIRTUAL TABLE chunks_fts USING fts5(chunk_id UNINDEXED, asset_id UNINDEXED, content, tokenize='porter unicode61');
                 INSERT INTO chunks_fts(chunk_id, asset_id, content)
                 SELECT id, asset_id, text_content FROM chunks WHERE text_content IS NOT NULL;",
            )
            .map_err(|e| StorageError::Database(e.to_string()))?;
        }

        tx.commit().map_err(|e| StorageError::Database(e.to_string()))?;
        if count > 0 {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
        Ok(count)
    }
}
