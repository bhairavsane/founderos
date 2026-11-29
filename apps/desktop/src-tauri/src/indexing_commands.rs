use crate::dto::{ActiveIndexingRuns, SharedIndexingProgress};
use founderos_pipeline::{
    FileRef, FileScanner, IndexingProgress, IndexingQueue, IngestionPipeline, ProgressPublisher,
    RunState,
};
use std::path::Path;
use std::sync::Arc;
use tauri::{Emitter, Manager};

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct ProjectorInfo {
    pub file_name: String,
    pub is_installed: bool,
    pub file_size_bytes: Option<u64>,
    pub expected_path: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct FolderSourceInfo {
    pub path: String,
    pub name: String,
    pub file_count: usize,
    pub total_size_bytes: u64,
    pub last_indexed: String,
}

#[tauri::command]
pub async fn index_directory(
    window: tauri::Window,
    pipeline: tauri::State<'_, Arc<IngestionPipeline>>,
    watcher: tauri::State<'_, Option<Arc<founderos_pipeline::WatcherService>>>,
    runs: tauri::State<'_, ActiveIndexingRuns>,
    progress_state: tauri::State<'_, SharedIndexingProgress>,
    dir_path: String,
) -> Result<String, String> {
    let _ = crate::asset_scope::allow_indexed_root(window.app_handle(), Path::new(&dir_path));
    if let Some(ref w) = *watcher {
        let _ = w.watch_root(Path::new(&dir_path), None);
    }
    let run_id = uuid::Uuid::new_v4().to_string();
    let mut initial = IndexingProgress::new_initial(run_id.clone());
    let folder_name = Path::new(&dir_path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| dir_path.clone());
    initial.current_file = Some(FileRef {
        name: folder_name,
        path: dir_path.clone(),
    });

    if let Ok(mut snap) = progress_state.0.write() {
        *snap = Some(initial.clone());
    }
    let _ = window.emit("indexing-progress", &initial);

    let (publisher, mut rx) = ProgressPublisher::new(initial, 100);
    let queue = Arc::new(IndexingQueue::new(pipeline.inner().clone()));
    if let Ok(mut map) = runs.0.lock() {
        map.insert(run_id.clone(), queue.clone());
    } else {
        return Err("Internal state corrupted — please restart".to_string());
    }

    let win = window.clone();
    let snap_arc = progress_state.0.clone();
    tokio::spawn(async move {
        while rx.changed().await.is_ok() {
            let prog = rx.borrow().clone();
            if let Ok(mut snap) = snap_arc.write() {
                *snap = Some(prog.clone());
            }
            let _ = win.emit("indexing-progress", &prog);
            if matches!(
                prog.state,
                RunState::Completed | RunState::Cancelled | RunState::Failed
            ) {
                break;
            }
        }
    });

    let q = queue.clone();
    let r_id = run_id.clone();
    let runs_handle = runs.0.clone();
    tokio::spawn(async move {
        let started = std::time::Instant::now();
        crate::app_logger::log_event("INFO", "indexing", &format!("Scanning folder {}", dir_path));
        let p_buf = Path::new(&dir_path).to_path_buf();
        let files = tokio::task::spawn_blocking(move || FileScanner::default().scan_directory(&p_buf))
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or_default();
        let file_cnt = files.len();
        crate::app_logger::log_event("INFO", "indexing", &format!("Discovered {file_cnt} files; indexing..."));
        match q.process_batch(files, Some(publisher), r_id.clone()).await {
            Ok(done_cnt) => crate::app_logger::log_event("INFO", "indexing", &format!("Completed {done_cnt}/{file_cnt} files in {:.1}s", started.elapsed().as_secs_f32())),
            Err(e) => crate::app_logger::log_event("ERROR", "indexing", &format!("Indexing batch error: {e}")),
        }
        if let Ok(mut map) = runs_handle.lock() {
            map.remove(&r_id);
        }
    });

    Ok(run_id)
}

#[tauri::command]
pub fn get_indexing_progress(
    progress_state: tauri::State<'_, SharedIndexingProgress>,
) -> Option<IndexingProgress> {
    progress_state.0.read().ok().and_then(|g| g.clone())
}

#[tauri::command]
pub async fn pause_indexing(
    runs: tauri::State<'_, ActiveIndexingRuns>,
    run_id: String,
) -> Result<(), String> {
    let map = runs.0.lock().map_err(|e| e.to_string())?;
    if let Some(queue) = map.get(&run_id) {
        queue.set_paused(true);
    }
    Ok(())
}

#[tauri::command]
pub async fn resume_indexing(
    runs: tauri::State<'_, ActiveIndexingRuns>,
    run_id: String,
) -> Result<(), String> {
    let map = runs.0.lock().map_err(|e| e.to_string())?;
    if let Some(queue) = map.get(&run_id) {
        queue.set_paused(false);
    }
    Ok(())
}

#[tauri::command]
pub async fn cancel_indexing(
    runs: tauri::State<'_, ActiveIndexingRuns>,
    run_id: String,
) -> Result<(), String> {
    let map = runs.0.lock().map_err(|e| e.to_string())?;
    if let Some(queue) = map.get(&run_id) {
        queue.cancel();
    }
    Ok(())
}

#[tauri::command]
pub async fn pick_folder(window: tauri::Window) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    window
        .dialog()
        .file()
        .set_title("Select Folder to Index")
        .set_parent(&window)
        .pick_folder(move |path| {
            let _ = tx.send(path.and_then(|p| p.into_path().ok()));
        });
    Ok(rx.await.ok().flatten().map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn pick_model_file(window: tauri::Window) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    window
        .dialog()
        .file()
        .set_title("Select Offline GGUF Model File")
        .add_filter("GGUF Models", &["gguf", "bin"])
        .set_parent(&window)
        .pick_file(move |path| {
            let _ = tx.send(path.and_then(|p| p.into_path().ok()));
        });
    Ok(rx.await.ok().flatten().map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn get_projector_status() -> Result<ProjectorInfo, String> {
    let data_dir = crate::paths::get_data_dir();
    let projector_path = data_dir
        .join("models")
        .join("mmproj-embeddinggemma-2-q8_0.gguf");
    let is_installed = projector_path.exists();
    let file_size_bytes = if is_installed {
        std::fs::metadata(&projector_path).ok().map(|m| m.len())
    } else {
        None
    };
    Ok(ProjectorInfo {
        file_name: "mmproj-embeddinggemma-2-q8_0.gguf".to_string(),
        is_installed,
        file_size_bytes,
        expected_path: projector_path.to_string_lossy().to_string(),
    })
}

#[tauri::command]
pub async fn get_folder_sources(
    storage: tauri::State<'_, founderos_storage::SqliteStorage>,
) -> Result<Vec<FolderSourceInfo>, String> {
    let s = storage.inner().clone();
    let summary = tokio::task::spawn_blocking(move || s.query_library_summary())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(summary
        .folders
        .into_iter()
        .map(|f| FolderSourceInfo {
            path: f.path,
            name: f.name,
            file_count: f.file_count,
            total_size_bytes: f.total_size_bytes,
            last_indexed: f.last_indexed,
        })
        .collect())
}
