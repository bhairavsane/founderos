use crate::error::StorageError;
use rusqlite::{Connection, OpenFlags};
use std::collections::HashSet;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotionBlockRow {
    pub id: String,
    pub parent_id: Option<String>,
    pub block_type: String,
    pub properties_json: Option<String>,
    pub alive: bool,
}

/// Opens a scratch-copied Notion SQLite database read-only and reads live blocks via schema introspection.
pub fn read_notion_blocks_readonly(snapshot_db_path: &Path) -> Result<Vec<NotionBlockRow>, StorageError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(snapshot_db_path, flags)
        .map_err(|e| StorageError::Database(format!("Failed to open Notion snapshot: {e}")))?;

    let cols = read_table_columns(&conn, "block")?;
    if !cols.contains("id") {
        return Err(StorageError::Database("Notion snapshot missing block.id column".into()));
    }
    let parent_expr = if cols.contains("parent_id") { "parent_id" } else { "NULL" };
    let type_expr = if cols.contains("type") { "COALESCE(type, '')" } else { "''" };
    let props_expr = if cols.contains("properties") { "properties" } else { "NULL" };
    let alive_expr = if cols.contains("alive") { "COALESCE(alive, 1)" } else { "1" };

    let sql = format!(
        "SELECT id, {parent_expr}, {type_expr}, {props_expr}, {alive_expr} FROM block WHERE {alive_expr} != 0"
    );
    let mut stmt = conn.prepare(&sql).map_err(|e| StorageError::Database(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(NotionBlockRow {
                id: r.get::<_, String>(0)?,
                parent_id: r.get::<_, Option<String>>(1)?,
                block_type: r.get::<_, String>(2)?,
                properties_json: r.get::<_, Option<String>>(3)?,
                alive: r.get::<_, i64>(4).unwrap_or(1) != 0,
            })
        })
        .map_err(|e| StorageError::Database(e.to_string()))?;
    Ok(rows.filter_map(Result::ok).collect())
}

fn read_table_columns(conn: &Connection, table: &str) -> Result<HashSet<String>, StorageError> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| StorageError::Database(e.to_string()))?;
    let cols = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| StorageError::Database(e.to_string()))?
        .filter_map(Result::ok)
        .map(|s| s.to_ascii_lowercase())
        .collect();
    Ok(cols)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_notion_blocks_readonly_with_schema_introspection() {
        let dir = std::env::temp_dir().join(format!("fos_notion_ro_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("notion.db");
        {
            let conn = Connection::open(&db).unwrap();
            conn.execute_batch(
                "CREATE TABLE block (id TEXT PRIMARY KEY, parent_id TEXT, type TEXT, properties TEXT, alive INTEGER);
                 INSERT INTO block VALUES ('p1', NULL, 'page', '{\"title\":[[\"Seed Deck\"]]}', 1);
                 INSERT INTO block VALUES ('b1', 'p1', 'text', '{\"title\":[[\"Gross margin 78%\"]]}', 1);
                 INSERT INTO block VALUES ('b2', 'p1', 'text', '{\"title\":[[\"Deleted\"]]}', 0);",
            ).unwrap();
        }
        let rows = read_notion_blocks_readonly(&db).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "p1");
        assert_eq!(rows[1].parent_id.as_deref(), Some("p1"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
