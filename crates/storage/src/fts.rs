use crate::error::StorageError;
use rusqlite::{params, Connection};
use uuid::Uuid;

pub fn is_stop_word(w: &str) -> bool {
    matches!(
        w.to_ascii_lowercase().as_str(),
        "a" | "an" | "the" | "on" | "in" | "at" | "any" | "is" | "it" | "of" | "for" | "with"
            | "app" | "about" | "from" | "to" | "and" | "or" | "what" | "which" | "who"
            | "this" | "that" | "how" | "why" | "when" | "where" | "can" | "me" | "tell"
            | "give" | "find" | "show" | "information" | "info" | "some" | "many" | "much"
            | "we" | "have" | "has" | "had" | "our" | "us" | "do" | "does" | "did" | "are"
            | "was" | "were" | "be" | "been" | "there" | "their" | "they" | "them" | "you"
            | "your" | "my" | "count" | "number" | "total" | "list" | "all" | "please"
            | "could" | "would" | "should" | "will" | "available" | "got"
    )
}

pub fn extract_active_keywords(query: &str) -> Vec<String> {
    let words: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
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
        .map(|w| format!("\"{}\"", w.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(conjunction)
}

fn run_fts_query(
    conn: &Connection,
    match_expr: &str,
    limit: usize,
) -> Result<Vec<(Uuid, Uuid, f32, String)>, StorageError> {
    let mut stmt = conn
        .prepare(
            "SELECT f.chunk_id, f.asset_id, bm25(chunks_fts) as rank, f.content
             FROM chunks_fts f
             JOIN assets a ON a.id = f.asset_id
             WHERE chunks_fts MATCH ?1
               AND a.file_name NOT LIKE '%.pyc'
               AND a.file_name NOT LIKE '%.pyo'
               AND a.file_path NOT LIKE '%\\venv\\%'
               AND a.file_path NOT LIKE '%\\site-packages\\%'
             ORDER BY rank ASC LIMIT ?2",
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

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| StorageError::Database(e.to_string()))?);
    }
    Ok(out)
}

pub fn search_fts_internal(
    conn: &Connection,
    query: &str,
    limit: usize,
) -> Result<Vec<(Uuid, Uuid, f32, String)>, StorageError> {
    let active = extract_active_keywords(query);
    if active.is_empty() {
        return Ok(Vec::new());
    }
    let primary_expr = build_fts_query(&active, " AND ");
    let mut combined = run_fts_query(conn, &primary_expr, limit)?;
    let mut seen: std::collections::HashSet<Uuid> = combined.iter().map(|i| i.1).collect();

    let subject_kws: Vec<String> = active
        .iter()
        .filter(|w| !matches!(w.to_ascii_lowercase().as_str(), "resume" | "resumes" | "cv" | "file" | "files" | "doc" | "docs" | "document" | "documents" | "pdf" | "candidate" | "candidates"))
        .cloned()
        .collect();
    if combined.len() < limit && !subject_kws.is_empty() && subject_kws.len() < active.len() {
        let subj_and = build_fts_query(&subject_kws, " AND ");
        for item in run_fts_query(conn, &subj_and, limit).unwrap_or_default() {
            if seen.insert(item.1) {
                combined.push(item);
            }
        }
    }

    if combined.len() < limit && active.len() > 1 {
        let or_expr = build_fts_query(if !subject_kws.is_empty() { &subject_kws } else { &active }, " OR ");
        for item in run_fts_query(conn, &or_expr, limit).unwrap_or_default() {
            if seen.insert(item.1) {
                combined.push(item);
            }
        }
    }

    if combined.len() < limit && !active.is_empty() {
        let pattern = format!("%{}%", active[0]);
        let mut path_stmt = conn
            .prepare(
                "SELECT c.id, a.id, -5.0, COALESCE(c.text_content, a.file_name)
                 FROM assets a
                 LEFT JOIN chunks c ON c.asset_id = a.id AND c.chunk_index = 0
                 WHERE a.file_name LIKE ?1
                   AND a.file_name NOT LIKE '%.pyc'
                   AND a.file_name NOT LIKE '%.pyo'
                 LIMIT ?2",
            )
            .map_err(|e| StorageError::Database(e.to_string()))?;

        let path_rows = path_stmt
            .query_map(params![pattern, limit as i64], |row| {
                let chunk_id_str: Option<String> = row.get(0)?;
                let asset_id_str: String = row.get(1)?;
                let rank: f64 = row.get(2)?;
                let snippet: String = row.get(3)?;
                let asset_id = Uuid::parse_str(&asset_id_str).unwrap_or_default();
                let chunk_id = chunk_id_str
                    .and_then(|s| Uuid::parse_str(&s).ok())
                    .unwrap_or(asset_id);
                Ok((chunk_id, asset_id, rank as f32, snippet))
            })
            .map_err(|e| StorageError::Database(e.to_string()))?;

        for r in path_rows {
            let item = r.map_err(|e| StorageError::Database(e.to_string()))?;
            if seen.insert(item.1) {
                combined.push(item);
            }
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

    #[test]
    fn test_fts5_sanitizes_special_chars_without_syntax_errors() {
        let storage = crate::SqliteStorage::open_in_memory().unwrap();
        let asset = founderos_domain::Asset::new("/c.txt".into(), "c.txt".into(), "text/plain".into(), 10, "h".into());
        let chunk = founderos_domain::Chunk::new_text(asset.id, 0, "C++ foo:bar guide".into(), Some(1));
        storage.save_asset_bundles(&[(&asset, std::slice::from_ref(&chunk), &[])]).unwrap();

        for raw in ["\"", "(", ")", "*", "-", "C++", "foo:bar", "((foo*bar))", "a\"b"] {
            let res = storage.search_fts(raw, 5);
            assert!(res.is_ok(), "FTS5 query failed on raw input {raw:?}: {:?}", res.err());
        }
        assert_eq!(storage.search_fts("foo:bar", 5).unwrap().len(), 1);
    }
}
