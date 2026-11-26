use crate::preview_reader::{extract_bounded_file_preview, is_pdf_path, BoundedPreviewResult};
use founderos_storage::SqliteStorage;
use std::path::Path;
use std::process::Command;

pub fn reveal_program_and_args(path: &Path) -> Result<(String, Vec<String>), String> {
    if !path.exists() {
        return Err(format!("File not found on disk: {}", path.display()));
    }
    let full = path.to_string_lossy().into_owned();
    #[cfg(target_os = "macos")]
    return Ok(("open".to_string(), vec!["-R".to_string(), full]));

    #[cfg(target_os = "windows")]
    {
        let clean = full.replace('/', "\\").replace('"', "");
        Ok(("explorer.exe".to_string(), vec![format!("/select,\"{clean}\"")]))
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let parent = path
            .parent()
            .filter(|p| p.exists())
            .unwrap_or_else(|| Path::new("/"));
        Ok((
            "xdg-open".to_string(),
            vec![parent.to_string_lossy().into_owned()],
        ))
    }
}

#[tauri::command]
pub async fn reveal_in_folder(file_path: String) -> Result<(), String> {
    let trimmed = file_path.trim().to_string();
    if trimmed.is_empty() {
        return Err("Missing file path.".to_string());
    }
    let (program, args) = reveal_program_and_args(Path::new(&trimmed))?;
    let mut cmd = Command::new(&program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        if let Some(raw) = args.first() {
            cmd.raw_arg(raw);
        }
    }
    #[cfg(not(target_os = "windows"))]
    cmd.args(&args);

    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to reveal file in folder: {e}"))
}

#[tauri::command]
pub async fn read_bounded_preview(
    file_path: String,
    asset_id: Option<String>,
    snippet: Option<String>,
    page: Option<u32>,
    query: Option<String>,
    storage: tauri::State<'_, SqliteStorage>,
) -> Result<BoundedPreviewResult, String> {
    let storage = storage.inner().clone();
    tokio::task::spawn_blocking(move || {
        let path = Path::new(&file_path);
        if is_pdf_path(path) {
            let exists = path.exists();
            let target_page = page.unwrap_or(1).max(1);
            let page_data = asset_id
                .as_deref()
                .filter(|id| !id.trim().is_empty())
                .and_then(|id| storage.get_asset_page_preview(id, target_page).ok().flatten());
            let (excerpt_text, total_pages) = match page_data {
                Some((text, max_p)) if !text.trim().is_empty() => (Some(text), Some(max_p)),
                Some((_, max_p)) => (snippet.clone(), Some(max_p)),
                None => (snippet.clone(), None),
            };
            return BoundedPreviewResult {
                exists,
                is_pdf: true,
                page: Some(target_page),
                total_pages,
                excerpt_text,
                error: (!exists).then(|| "File not found on disk".to_string()),
                ..Default::default()
            };
        }
        extract_bounded_file_preview(path, query.as_deref(), snippet.as_deref())
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveal_program_rejects_missing_and_avoids_shell() {
        assert!(reveal_program_and_args(Path::new("no_such_target_999.txt")).is_err());
        let dir = std::env::temp_dir().join(format!("founderos rev $()_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("my doc.md");
        std::fs::write(&f, "hello").unwrap();
        let (prog, args) = reveal_program_and_args(&f).unwrap();
        assert!(prog != "sh" && prog != "cmd" && !args.is_empty());
        #[cfg(target_os = "windows")]
        assert!(args[0].starts_with("/select,\"") && args[0].contains("my doc.md\""));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
