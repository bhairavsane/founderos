use crate::error::StorageError;
use rusqlite::{params, Connection};
use uuid::Uuid;

pub fn is_stop_word(w: &str) -> bool {
    matches!(
        w.to_ascii_lowercase().as_str(),
        "a" | "an"
            | "the"
            | "on"
            | "in"
            | "at"
            | "any"
            | "is"
            | "it"
            | "of"
            | "for"
            | "with"
            | "app"
            | "about"
            | "from"
            | "to"
            | "and"
            | "or"
            | "what"
            | "which"
            | "who"
            | "this"
            | "that"
            | "how"
            | "why"
            | "when"
            | "where"
            | "can"
            | "me"
            | "tell"
            | "give"
            | "find"
            | "show"
            | "information"
            | "info"
            | "some"
    )
}

pub fn extract_active_keywords(query: &str) -> Vec<String> {
    let words: Vec<String> = query
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string())
        .filter(|w| !w.is_empty())
        .collect();
    let filtered: Vec<String> = words.iter().filter(|w| !is_stop_word(w)).cloned().collect();
    if filtered.is_empty() {
        words
    } else {
        filtered
    }
}

pub fn build_fts_query(active: &[String], conjunction: &str) -> String {
    if active.is_empty() {
        return String::new();
    }
    active
        .iter()
        .map(|w| format!("\"{w}\""))
        .collect::<Vec<_>>()
        .join(conjunction)
}

pub fn search_fts_internal(
    conn: &Connection,
    query: &str,
    limit: usize,
) -> Result<Vec<(Uuid, Uuid, f32, String)>, StorageError> {
    let active = extract_active_keywords(query);
    let match_expr = build_fts_query(&active, " AND ");
    let match_expr = if match_expr.is_empty() {
        query.to_string()
    } else {
        match_expr
    };

    let mut stmt = conn
        .prepare(
            "SELECT chunk_id, asset_id, bm25(chunks_fts) as rank, content FROM chunks_fts
             WHERE chunks_fts MATCH ?1 ORDER BY rank ASC LIMIT ?2",
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;

    let rows = stmt
        .query_map(params![match_expr, limit as i64], |row| {
            let chunk_id_str: String = row.get(0)?;
            let asset_id_str: String = row.get(1)?;
            let rank: f64 = row.get(2)?;
            let snippet: String = row.get(3)?;
            Ok((
                Uuid::parse_str(&chunk_id_str).unwrap_or_default(),
                Uuid::parse_str(&asset_id_str).unwrap_or_default(),
                rank as f32,
                snippet,
            ))
        })
        .map_err(|e| StorageError::Database(e.to_string()))?;

    let mut results = Vec::new();
    for r in rows {
        results.push(r.map_err(|e| StorageError::Database(e.to_string()))?);
    }

    let mut combined = Vec::new();
    let mut seen = std::collections::HashSet::new();

    if !active.is_empty() {
        let pattern = format!("%{}%", active[0]);
        let mut path_stmt = conn
            .prepare(
                "SELECT c.id, a.id, -10.0, COALESCE(c.text_content, a.file_name)
                 FROM assets a
                 LEFT JOIN chunks c ON c.asset_id = a.id AND c.chunk_index = 0
                 WHERE a.file_path LIKE ?1 OR a.file_name LIKE ?1
                 LIMIT ?2",
            )
            .map_err(|e| StorageError::Database(e.to_string()))?;

        let path_rows = path_stmt
            .query_map(params![pattern, limit as i64], |row| {
                let chunk_id_str: Option<String> = row.get(0)?;
                let asset_id_str: String = row.get(1)?;
                let rank: f64 = row.get(2)?;
                let snippet: String = row.get(3)?;
                let chunk_id = chunk_id_str
                    .and_then(|s| Uuid::parse_str(&s).ok())
                    .unwrap_or_else(Uuid::new_v4);
                let asset_id = Uuid::parse_str(&asset_id_str).unwrap_or_default();
                Ok((chunk_id, asset_id, rank as f32, snippet))
            })
            .map_err(|e| StorageError::Database(e.to_string()))?;

        for r in path_rows {
            let item = r.map_err(|e| StorageError::Database(e.to_string()))?;
            seen.insert(item.1);
            combined.push(item);
        }
    }

    for item in results {
        if !seen.contains(&item.1) {
            seen.insert(item.1);
            combined.push(item);
        }
    }

    Ok(combined.into_iter().take(limit).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_active_keywords() {
        let kw = extract_active_keywords("any information on tacitly app?");
        assert_eq!(kw, vec!["tacitly"]);
    }

    #[test]
    fn test_build_fts_query_and() {
        let kw = extract_active_keywords("tacitly architecture design");
        let query = build_fts_query(&kw, " AND ");
        assert_eq!(query, "\"tacitly\" AND \"architecture\" AND \"design\"");
    }
}
