use crate::app_logger;
use crate::dto::{CleanupStatusPayload, SharedCleanupStatus, SharedStartupStatus, StartupStatusPayload};
use std::sync::Arc;
use tauri::Emitter;

#[tauri::command]
pub async fn clean_index_bloat(
    window: tauri::Window,
    storage: tauri::State<'_, founderos_storage::SqliteStorage>,
    vector_repo: tauri::State<'_, Arc<founderos_storage::InMemoryVectorStore>>,
    sig: tauri::State<'_, founderos_domain::VectorSignature>,
    startup_status: tauri::State<'_, SharedStartupStatus>,
    cleanup_status: tauri::State<'_, SharedCleanupStatus>,
) -> Result<founderos_storage::CleanupReport, String> {
    {
        if let Ok(mut guard) = cleanup_status.0.write() {
            if guard.is_cleaning {
                return Err("Index cleanup is already running in the background.".to_string());
            }
            guard.is_cleaning = true;
            guard.message = Some("Cleaning duplicates and stale bloat...".to_string());
        }
        let _ = window.emit(
            "library-cleanup-status",
            cleanup_status.0.read().map(|g| g.clone()).unwrap_or_default(),
        );
    }

    let s = storage.inner().clone();
    let vr = vector_repo.inner().clone();
    let target_sig = sig.inner().clone();
    let ss = startup_status.inner().clone();
    let cs = cleanup_status.inner().clone();
    let win = window;
    let started = std::time::Instant::now();
    app_logger::log_event("INFO", "cleanup", "Starting clean_index_bloat");

    let res = tokio::task::spawn_blocking(move || {
        let report = s.clean_index_bloat().map_err(|e| e.to_string())?;
        if let Ok(vecs) = s.load_vectors_by_signature(&target_sig) {
            if let Ok(count) = vr.replace_records(vecs) {
                if let Ok(mut guard) = ss.0.write() {
                    guard.vector_count = count;
                    guard.vectors_loaded = true;
                }
            }
        }
        Ok(report)
    })
    .await
    .map_err(|e| e.to_string())?;

    let payload = match &res {
        Ok(r) => {
            let msg = format!(
                "Cleaned {} duplicates, {} bloat files, {} corrupt chunks in {:.2}s",
                r.removed_duplicates,
                r.removed_bloat,
                r.removed_corrupt_chunks,
                started.elapsed().as_secs_f32()
            );
            app_logger::log_event("INFO", "cleanup", &msg);
            CleanupStatusPayload {
                is_cleaning: false,
                message: Some(msg),
            }
        }
        Err(err) => {
            app_logger::log_event("ERROR", "cleanup", &format!("clean_index_bloat failed: {err}"));
            CleanupStatusPayload {
                is_cleaning: false,
                message: Some(format!("Cleanup failed: {err}")),
            }
        }
    };

    if let Ok(mut guard) = cs.0.write() {
        *guard = payload.clone();
    }
    let _ = win.emit("library-cleanup-status", &payload);
    res
}

#[tauri::command]
pub fn get_cleanup_status(
    cleanup_status: tauri::State<'_, SharedCleanupStatus>,
) -> CleanupStatusPayload {
    cleanup_status
        .0
        .read()
        .map(|g| g.clone())
        .unwrap_or_default()
}

#[tauri::command]
pub fn get_startup_status(
    startup_status: tauri::State<'_, SharedStartupStatus>,
) -> StartupStatusPayload {
    startup_status
        .0
        .read()
        .map(|g| g.clone())
        .unwrap_or_default()
}

#[tauri::command]
pub fn log_frontend_event(level: String, component: String, message: String) {
    app_logger::log_event(&level, &component, &message);
}

#[tauri::command]
pub fn get_recent_logs(max_lines: Option<usize>) -> Vec<String> {
    app_logger::read_recent_log_lines(&crate::paths::get_logs_dir(), max_lines.unwrap_or(60).min(200))
}

#[tauri::command]
pub async fn open_logs_folder() -> Result<(), String> {
    let dir = crate::paths::get_logs_dir();
    crate::commands::open_source_file(dir.to_string_lossy().to_string()).await
}
