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

const MAX_BINARY_PREVIEW_BYTES: u64 = 25 * 1024 * 1024;

#[tauri::command]
pub async fn authorize_preview_asset(
    app: tauri::AppHandle,
    file_path: String,
    storage: tauri::State<'_, SqliteStorage>,
) -> Result<bool, String> {
    let allowed_in_db = storage.has_indexed_asset_path(&file_path).map_err(|e| e.to_string())?;
    if !allowed_in_db {
        return Ok(false);
    }
    crate::asset_scope::allow_indexed_file(&app, Path::new(&file_path))
}

#[tauri::command]
pub async fn read_binary_preview_file(
    file_path: String,
    storage: tauri::State<'_, SqliteStorage>,
) -> Result<tauri::ipc::Response, String> {
    let allowed_in_db = storage.has_indexed_asset_path(&file_path).map_err(|e| e.to_string())?;
    if !allowed_in_db {
        return Err("File is not an indexed asset".to_string());
    }
    let path = Path::new(&file_path).to_path_buf();
    if !path.is_file() || crate::asset_scope::is_forbidden_scope_root(&path) {
        return Err("Preview file unavailable".to_string());
    }
    let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if len == 0 || len > MAX_BINARY_PREVIEW_BYTES {
        return Err("PDF exceeds inline preview size limit".to_string());
    }
    let bytes = tokio::task::spawn_blocking(move || std::fs::read(&path))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
pub async fn read_bounded_preview(
    app: tauri::AppHandle,
    file_path: String,
    asset_id: Option<String>,
    snippet: Option<String>,
    page: Option<u32>,
    query: Option<String>,
    storage: tauri::State<'_, SqliteStorage>,
) -> Result<BoundedPreviewResult, String> {
    if storage.has_indexed_asset_path(&file_path).unwrap_or(false) {
        let _ = crate::asset_scope::allow_indexed_file(&app, Path::new(&file_path));
    }
    let storage = storage.inner().clone();
    tokio::task::spawn_blocking(move || {
        let path = Path::new(&file_path);
        if is_pdf_path(path) {
            let exists = path.exists();
            let disk_pages = exists
                .then(|| founderos_pipeline::count_pdf_pages_from_file(path))
                .flatten();
            let mut target_page = page.unwrap_or(1).max(1);
            if let Some(real_max) = disk_pages {
                target_page = target_page.min(real_max).max(1);
            }
            let page_data = asset_id
                .as_deref()
                .filter(|id| !id.trim().is_empty())
                .and_then(|id| storage.get_asset_page_preview(id, target_page).ok().flatten());
            let clean_snip = snippet.as_deref().and_then(founderos_pipeline::sanitize_pdf_excerpt);
            let (excerpt_text, mut total_pages) = match page_data {
                Some((text, max_p)) => (
                    founderos_pipeline::sanitize_pdf_excerpt(&text).or(clean_snip),
                    Some(max_p),
                ),
                None => (clean_snip, None),
            };
            if let Some(real_max) = disk_pages {
                total_pages = Some(real_max);
            }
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
