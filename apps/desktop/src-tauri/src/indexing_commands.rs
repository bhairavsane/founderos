use crate::dto::ActiveIndexingRuns;
use founderos_pipeline::{
    FileScanner, IndexingProgress, IndexingQueue, IngestionPipeline, ProgressPublisher, RunState,
};
use std::path::Path;
use std::sync::Arc;

#[tauri::command]
pub async fn index_directory(
    window: tauri::Window,
    pipeline: tauri::State<'_, Arc<IngestionPipeline>>,
    runs: tauri::State<'_, ActiveIndexingRuns>,
    dir_path: String,
) -> Result<String, String> {
    use tauri::Emitter;
    let scanner = FileScanner::default();
    let files = scanner
        .scan_directory(Path::new(&dir_path))
        .map_err(|e| e.to_string())?;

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
