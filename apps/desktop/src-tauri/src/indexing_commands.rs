use crate::dto::ActiveIndexingRuns;
use founderos_pipeline::{
    FileScanner, IndexingProgress, IndexingQueue, IngestionPipeline, ProgressPublisher, RunState,
};
use std::path::Path;
use std::sync::Arc;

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
    runs: tauri::State<'_, ActiveIndexingRuns>,
    dir_path: String,
) -> Result<String, String> {
    use tauri::Emitter;
    let run_id = uuid::Uuid::new_v4().to_string();
    let initial = IndexingProgress::new_initial(run_id.clone());
    let (publisher, mut rx) = ProgressPublisher::new(initial, 100);

    let queue = Arc::new(IndexingQueue::new(pipeline.inner().clone()));
    if let Ok(mut map) = runs.0.lock() {
        map.insert(run_id.clone(), queue.clone());
    } else {
        return Err("Internal state corrupted — please restart".to_string());
    }

    let win = window.clone();
    tokio::spawn(async move {
        let _ = win.emit("indexing-progress", &rx.borrow().clone());
        while rx.changed().await.is_ok() {
            let prog = rx.borrow().clone();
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
        let p_buf = Path::new(&dir_path).to_path_buf();
        let files = tokio::task::spawn_blocking(move || FileScanner::default().scan_directory(&p_buf))
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or_default();
        let _ = q.process_batch(files, Some(publisher), r_id.clone()).await;
        if let Ok(mut map) = runs_handle.lock() {
            map.remove(&r_id);
        }
    });

    Ok(run_id)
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
pub fn pick_folder() -> Result<Option<String>, String> {
    #[cfg(target_os = "windows")]
    {
        let output = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "(New-Object -ComObject Shell.Application).BrowseForFolder(0, 'Select Folder', 0).Self.Path",
            ])
            .output()
            .map_err(|e| e.to_string())?;
        let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if s.is_empty() {
            Ok(None)
        } else {
            Ok(Some(s))
        }
    }
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("osascript")
            .args(["-e", "POSIX path of (choose folder with prompt \"Select Folder\")"])
            .output()
            .map_err(|e| e.to_string())?;
        let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if s.is_empty() {
            Ok(None)
        } else {
            Ok(Some(s))
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok(None)
    }
}

#[tauri::command]
pub fn get_projector_status() -> Result<ProjectorInfo, String> {
    let data_dir = crate::paths::get_data_dir();
    let projector_path = data_dir.join("models").join("mmproj-embeddinggemma-2-q8_0.gguf");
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
pub fn get_folder_sources(
    storage: tauri::State<'_, founderos_storage::SqliteStorage>,
) -> Result<Vec<FolderSourceInfo>, String> {
    let assets = storage.list_all_assets().map_err(|e| e.to_string())?;
    let mut map: std::collections::HashMap<String, (usize, u64, String)> = std::collections::HashMap::new();
    for a in &assets {
        let p = std::path::Path::new(&a.file_path);
        let parent = p.parent().unwrap_or(p).to_string_lossy().to_string();
        let idx_str = a.indexed_at.map(|dt| dt.to_rfc3339()).unwrap_or_default();
        let entry = map.entry(parent).or_insert((0, 0, idx_str.clone()));
        entry.0 += 1;
        entry.1 += a.file_size;
        if idx_str > entry.2 {
            entry.2 = idx_str;
        }
    }
    let result = map
        .into_iter()
        .map(|(path, (file_count, total_size_bytes, last_indexed))| {
            let name = std::path::Path::new(&path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path.clone());
            FolderSourceInfo {
                path,
                name,
                file_count,
                total_size_bytes,
                last_indexed,
            }
        })
        .collect();
    Ok(result)
}
