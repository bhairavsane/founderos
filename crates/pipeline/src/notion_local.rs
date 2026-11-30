use crate::archive_export::VirtualBundle;
use crate::error::PipelineError;
use crate::watcher_filter::founderos_home_dir;
use founderos_storage::{read_notion_blocks_readonly, NotionBlockRow};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// Resolves the platform-default local Notion Desktop SQLite cache path if present.
pub fn default_notion_db_path() -> Option<PathBuf> {
    let candidates: Vec<PathBuf> = {
        #[cfg(target_os = "windows")]
        {
            std::env::var_os("APPDATA")
                .map(|d| vec![PathBuf::from(d).join("Notion").join("notion.db")])
                .unwrap_or_default()
        }
        #[cfg(target_os = "macos")]
        {
            std::env::var_os("HOME")
                .map(|h| vec![PathBuf::from(h).join("Library/Application Support/Notion/notion.db")])
                .unwrap_or_default()
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            std::env::var_os("HOME")
                .map(|h| vec![PathBuf::from(h).join(".config/Notion/notion.db")])
                .unwrap_or_default()
        }
    };
    candidates.into_iter().find(|p| p.is_file())
}

/// Copies `notion.db` plus `-wal`/`-shm` sidecars atomically into a scratch folder before reading.
pub fn read_notion_cache_bundles(source_db: &Path) -> Result<Vec<VirtualBundle>, PipelineError> {
    if !source_db.is_file() {
        return Err(PipelineError::Extraction(format!("Notion DB not found: {}", source_db.display())));
    }
    let scratch = founderos_home_dir().join("scratch").join(format!("notion_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&scratch).map_err(|e| PipelineError::Extraction(e.to_string()))?;
    let snap_db = copy_db_with_wal(source_db, &scratch)?;
    let rows_res = read_notion_blocks_readonly(&snap_db);
    let _ = std::fs::remove_dir_all(&scratch);
    let rows = rows_res.map_err(|e| PipelineError::Extraction(e.to_string()))?;
    Ok(reconstruct_notion_pages(&rows))
}

fn copy_db_with_wal(source_db: &Path, scratch_dir: &Path) -> Result<PathBuf, PipelineError> {
    let fname = source_db.file_name().and_then(|n| n.to_str()).unwrap_or("notion.db");
    let dst_db = scratch_dir.join(fname);
    std::fs::copy(source_db, &dst_db)
        .map_err(|e| PipelineError::Extraction(format!("Shadow copy failed: {e}")))?;
    for suffix in ["-wal", "-shm"] {
        let src_side = PathBuf::from(format!("{}{suffix}", source_db.display()));
        if src_side.is_file() {
            let dst_side = PathBuf::from(format!("{}{suffix}", dst_db.display()));
            let _ = std::fs::copy(&src_side, &dst_side);
        }
    }
    Ok(dst_db)
}

pub(crate) fn reconstruct_notion_pages(rows: &[NotionBlockRow]) -> Vec<VirtualBundle> {
    let by_id: HashMap<&str, &NotionBlockRow> = rows.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut page_bodies: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();

    for row in rows {
        let text = extract_block_title_text(row.properties_json.as_deref());
        if row.block_type == "page" {
            let entry = page_bodies.entry(row.id.clone()).or_insert_with(|| (String::new(), Vec::new()));
            if !text.is_empty() {
                entry.0 = text;
            }
            continue;
        }
        if text.is_empty() { continue; }
        if let Some(root_id) = find_root_page_id(row, &by_id) {
            let entry = page_bodies.entry(root_id).or_insert_with(|| (String::new(), Vec::new()));
            let line = format_block_line(&row.block_type, &text);
            entry.1.push(line);
        }
    }

    let mut bundles = Vec::new();
    for (page_id, (title, lines)) in page_bodies {
        if title.is_empty() && lines.is_empty() { continue; }
        let clean_title = if title.is_empty() { page_id.clone() } else { title };
        let compact_id = page_id.replace('-', "");
        let mut full = format!("# {clean_title}");
        if !lines.is_empty() {
            full.push_str("\n\n");
            full.push_str(&lines.join("\n"));
        }
        bundles.push(VirtualBundle {
            virtual_uri: format!("notion://page/{compact_id}"),
            display_name: format!("Notion: {clean_title}"),
            deep_link: format!("notion://www.notion.so/{compact_id}"),
            trust_tier: "internal_workspace",
            text: full,
        });
    }
    bundles
}

fn find_root_page_id(row: &NotionBlockRow, by_id: &HashMap<&str, &NotionBlockRow>) -> Option<String> {
    let mut cur = row.parent_id.as_deref()?;
    for _ in 0..16 {
        let parent = by_id.get(cur)?;
        if parent.block_type == "page" {
            return Some(parent.id.clone());
        }
        cur = parent.parent_id.as_deref()?;
    }
    None
}

fn format_block_line(block_type: &str, text: &str) -> String {
    match block_type {
        "header" | "sub_header" | "sub_sub_header" => format!("## {text}"),
        "bulleted_list" | "numbered_list" | "to_do" => format!("- {text}"),
        _ => text.to_string(),
    }
}

fn extract_block_title_text(props_json: Option<&str>) -> String {
    let Some(raw) = props_json else { return String::new(); };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else { return String::new(); };
    let Some(arr) = val.get("title").and_then(|t| t.as_array()) else { return String::new(); };
    arr.iter()
        .filter_map(|seg| seg.as_array().and_then(|a| a.first()).and_then(|s| s.as_str()))
        .collect::<Vec<_>>()
        .join("")
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_copies_wal_sidecars_and_reconstructs_nested_notion_pages() {
        let dir = std::env::temp_dir().join(format!("fos_notion_loc_{}", uuid::Uuid::new_v4()));
        let dst = dir.join("scratch");
        std::fs::create_dir_all(&dst).unwrap();
        let db = dir.join("notion.db");
        std::fs::write(&db, b"sqlite-bytes").unwrap();
        std::fs::write(dir.join("notion.db-wal"), b"wal-bytes").unwrap();
        let copied = copy_db_with_wal(&db, &dst).unwrap();
        assert!(copied.is_file());
        assert!(dst.join("notion.db-wal").is_file());

        let rows = vec![
            NotionBlockRow { id: "aaa-111".into(), parent_id: None, block_type: "page".into(), properties_json: Some(r#"{"title":[["Product Roadmap"]]}"#.into()), alive: true },
            NotionBlockRow { id: "bbb-222".into(), parent_id: Some("aaa-111".into()), block_type: "sub_header".into(), properties_json: Some(r#"{"title":[["Q4 Milestones"]]}"#.into()), alive: true },
            NotionBlockRow { id: "ccc-333".into(), parent_id: Some("bbb-222".into()), block_type: "bulleted_list".into(), properties_json: Some(r#"{"title":[["Launch GhostMount"]]}"#.into()), alive: true },
        ];
        let bundles = reconstruct_notion_pages(&rows);
        assert_eq!(bundles.len(), 1);
        assert_eq!(bundles[0].deep_link, "notion://www.notion.so/aaa111");
        assert!(bundles[0].text.contains("# Product Roadmap"));
        assert!(bundles[0].text.contains("## Q4 Milestones"));
        assert!(bundles[0].text.contains("- Launch GhostMount"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
