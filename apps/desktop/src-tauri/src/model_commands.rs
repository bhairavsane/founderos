use crate::dto::*;
use crate::paths::*;
use std::path::Path;

#[tauri::command]
pub async fn get_model_status() -> Result<ModelStatusPayload, String> {
    let root = get_founderos_root();
    let bytes = get_directory_size(&root);
    let used_gb = ((bytes as f64) / (1024.0 * 1024.0 * 1024.0) * 100.0).round() / 100.0;
    let is_ollama = check_ollama_online().await;
    Ok(ModelStatusPayload {
        ollama_connected: is_ollama,
        embedding_model: "embeddinggemma-2:740m (Q8_0)".to_string(),
        dimension: 768,
        chat_model: "llama-3.2-3b-instruct (Q4_K_M)".to_string(),
        is_chat_multimodal: true,
        storage_budget_gb: 10.0,
        storage_used_gb: used_gb,
    })
}

#[tauri::command]
pub async fn list_installed_models() -> Result<Vec<InstalledModelInfo>, String> {
    let downloader = founderos_runtime::ModelDownloader::new(get_models_dir());
    let manifest = downloader.manifest();
    let artifacts = [
        &manifest.embedding_text,
        &manifest.embedding_projector,
        &manifest.chat_standard,
        &manifest.chat_lite,
    ];
    let list = artifacts
        .iter()
        .map(|a| InstalledModelInfo {
            name: a.name.clone(),
            filename: a.filename.clone(),
            installed: downloader.is_model_installed(&a.filename),
            size_bytes: a.size_bytes,
            engine_version: a.engine_version.clone(),
        })
        .collect();
    Ok(list)
}

#[tauri::command]
pub async fn download_model(
    window: tauri::Window,
    downloads: tauri::State<'_, ActiveDownloads>,
    model_name: String,
) -> Result<String, String> {
    use tauri::Emitter;
    let downloader = founderos_runtime::ModelDownloader::new(get_models_dir());
    let artifact = downloader
        .manifest()
        .find_artifact(&model_name)
        .ok_or_else(|| format!("Unknown model: {model_name}"))?;

    let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
    if let Ok(mut map) = downloads.0.lock() {
        map.insert(model_name.clone(), cancel_tx);
    }

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let win = window.clone();
    tokio::spawn(async move {
        while let Some(prog) = rx.recv().await {
            let _ = win.emit("model-download-progress", &prog);
        }
    });

    let res = downloader
        .download_file(artifact, Some(tx), cancel_rx)
        .await;

    if let Ok(mut map) = downloads.0.lock() {
        map.remove(&model_name);
    }

    let path = res.map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn cancel_download(
    downloads: tauri::State<'_, ActiveDownloads>,
    model_name: String,
) -> Result<(), String> {
    if let Ok(map) = downloads.0.lock() {
        if let Some(tx) = map.get(&model_name) {
            let _ = tx.send(true);
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn import_model(source_path: String, model_name: String) -> Result<String, String> {
    let downloader = founderos_runtime::ModelDownloader::new(get_models_dir());
    let artifact = downloader
        .manifest()
        .find_artifact(&model_name)
        .ok_or_else(|| format!("Unknown model: {model_name}"))?;
    let path = downloader
        .import_offline_model(Path::new(&source_path), artifact)
        .map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}
