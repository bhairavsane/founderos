use crate::tap_server::TapServerState;
use founderos_pipeline::{
    archive_export::parse_export_zip,
    notion_local::{default_notion_db_path, read_notion_cache_bundles},
    IngestionPipeline,
};
use std::path::PathBuf;
use std::sync::Arc;

#[tauri::command]
pub fn get_tap_status(state: tauri::State<'_, TapServerState>) -> TapServerState {
    state.inner().clone()
}

#[tauri::command]
pub async fn ingest_local_notion_cache(
    pipeline: tauri::State<'_, Arc<IngestionPipeline>>,
    db_path: Option<String>,
) -> Result<usize, String> {
    let path = db_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(default_notion_db_path)
        .ok_or_else(|| "Local Notion cache (notion.db) not found on this machine".to_string())?;
    let bundles = tokio::task::spawn_blocking(move || read_notion_cache_bundles(&path))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    pipeline
        .ingest_virtual_bundles(&bundles)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn pick_archive_file(window: tauri::Window) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    window
        .dialog()
        .file()
        .set_title("Select Slack or Notion Export (.zip)")
        .add_filter("Export Archives", &["zip"])
        .set_parent(&window)
        .pick_file(move |path| {
            let _ = tx.send(path.and_then(|p| p.into_path().ok()));
        });
    Ok(rx.await.ok().flatten().map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn ingest_export_archive(
    pipeline: tauri::State<'_, Arc<IngestionPipeline>>,
    zip_path: String,
) -> Result<usize, String> {
    let bytes = tokio::task::spawn_blocking(move || std::fs::read(&zip_path))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let bundles = parse_export_zip(&bytes).map_err(|e| e.to_string())?;
    pipeline
        .ingest_virtual_bundles(&bundles)
        .await
        .map_err(|e| e.to_string())
}
