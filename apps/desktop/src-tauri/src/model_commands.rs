use crate::dto::*;
use crate::paths::*;
use std::path::Path;
use std::sync::{OnceLock, RwLock};
use std::time::{Duration, Instant};

const DISK_USAGE_CACHE_TTL: Duration = Duration::from_secs(30);
static ROOT_BYTES_CACHE: OnceLock<RwLock<Option<(Instant, u64)>>> = OnceLock::new();

fn bytes_cache() -> &'static RwLock<Option<(Instant, u64)>> {
    ROOT_BYTES_CACHE.get_or_init(|| RwLock::new(None))
}

async fn get_cached_root_bytes() -> u64 {
    if let Ok(g) = bytes_cache().read() {
        if let Some((ts, cached)) = *g {
            if ts.elapsed() < DISK_USAGE_CACHE_TTL {
                return cached;
            }
        }
    }
    let root = get_nodra_root();
    let bytes = tokio::task::spawn_blocking(move || {
        nodra_storage::StorageBudgetManager::default_for_dir(root)
            .check_usage()
            .map(|u| u.total_used_bytes)
            .unwrap_or(0)
    })
    .await
    .unwrap_or(0);
    if let Ok(mut g) = bytes_cache().write() {
        *g = Some((Instant::now(), bytes));
    }
    bytes
}

fn invalidate_root_bytes_cache() {
    if let Ok(mut g) = bytes_cache().write() {
        *g = None;
    }
}

#[tauri::command]
pub async fn get_model_status(
    selected: tauri::State<'_, SelectedChatModel>,
    shared_cfg: tauri::State<'_, nodra_runtime::SharedInferenceConfig>,
) -> Result<ModelStatusPayload, String> {
    let (bytes, is_ollama) = tokio::join!(get_cached_root_bytes(), check_ollama_online());
    let used_gb = ((bytes as f64) / (1024.0 * 1024.0 * 1024.0) * 100.0).round() / 100.0;
    let snap = shared_cfg.snapshot();

    let downloader = nodra_runtime::ModelDownloader::new(get_models_dir());
    let manifest = downloader.manifest();

    let mut available_chat_models: Vec<String> = snap
        .sidecar
        .as_ref()
        .map(|s| s.chat_models.clone())
        .unwrap_or_default();
    if is_ollama {
        for m in nodra_runtime::OllamaChatAdapter::new(crate::OLLAMA_BASE_URL.to_string())
            .list_chat_models()
            .await
        {
            if !available_chat_models.contains(&m) {
                available_chat_models.push(m);
            }
        }
    }
    available_chat_models.sort_by_key(|m| nodra_runtime::chat_model_priority(m));

    let sidecar_embed = snap
        .sidecar
        .as_ref()
        .and_then(|s| s.embed_model.as_ref())
        .cloned();
    let embed_name = if let Some(m) = sidecar_embed {
        format!("{m} (ready)")
    } else if downloader.is_model_installed(&manifest.embedding_text.filename) {
        format!("{} (installed)", manifest.embedding_text.name)
    } else if is_ollama {
        let adapter = nodra_runtime::OllamaEmbeddingAdapter::new(
            crate::OLLAMA_BASE_URL.to_string(),
            "nodra-embed".to_string(),
        );
        format!("{} (Ollama)", adapter.select_best_embed_model().await)
    } else {
        format!("{} (not installed)", manifest.embedding_text.name)
    };

    let preferred = selected.0.read().ok().and_then(|g| g.clone());
    let chat_name = if let Some(pref) = preferred.filter(|p| available_chat_models.iter().any(|m| m == p)) {
        pref
    } else if let Some(best) = available_chat_models.first() {
        best.clone()
    } else if is_ollama {
        "qwen2.5-coder:3b".to_string()
    } else if downloader.is_model_installed(&manifest.chat_standard.filename) {
        manifest.chat_standard.name.clone()
    } else if downloader.is_model_installed(&manifest.chat_lite.filename) {
        manifest.chat_lite.name.clone()
    } else {
        "No chat model installed".to_string()
    };
    let is_chat_multimodal =
        nodra_runtime::OllamaChatAdapter::check_multimodal_heuristic(&chat_name);
    let engine_connected = snap.sidecar.is_some() || is_ollama;

    Ok(ModelStatusPayload {
        ollama_connected: engine_connected,
        embedding_model: embed_name,
        dimension: 768,
        chat_model: chat_name,
        available_chat_models,
        is_chat_multimodal,
        storage_budget_gb: 10.0,
        storage_used_gb: used_gb,
    })
}

#[tauri::command]
pub fn set_preferred_chat_model(
    selected: tauri::State<'_, SelectedChatModel>,
    model_name: Option<String>,
) -> Result<(), String> {
    let mut g = selected.0.write().map_err(|e| e.to_string())?;
    *g = model_name.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    Ok(())
}

#[tauri::command]
pub async fn list_installed_models() -> Result<Vec<InstalledModelInfo>, String> {
    let downloader = nodra_runtime::ModelDownloader::new(get_models_dir());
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
    app: tauri::AppHandle,
    window: tauri::Window,
    downloads: tauri::State<'_, ActiveDownloads>,
    model_name: String,
) -> Result<String, String> {
    use tauri::Emitter;
    let downloader = nodra_runtime::ModelDownloader::new(get_models_dir());
    let artifact = downloader
        .manifest()
        .find_artifact(&model_name)
        .ok_or_else(|| format!("Unknown model: {model_name}"))?;

    let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
    {
        let mut map = downloads.0.lock().map_err(|e| e.to_string())?;
        map.insert(model_name.clone(), cancel_tx);
    }

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let win = window.clone();
    tokio::spawn(async move {
        while let Some(prog) = rx.recv().await {
            let _ = win.emit("model-download-progress", &prog);
        }
    });

    if nodra_runtime::discover_sidecar_binary().is_none() {
        let _ = window.emit(
            "model-download-progress",
            &nodra_runtime::DownloadProgress {
                model_name: model_name.clone(),
                downloaded_bytes: 0,
                total_bytes: 0,
                percentage: 0.0,
                speed_mbps: 0.0,
                status: "Setting up built-in local AI engine...".into(),
            },
        );
        if let Err(e) = nodra_runtime::ensure_sidecar_runtime_installed(&get_nodra_root(), None).await {
            if let Ok(mut map) = downloads.0.lock() {
                map.remove(&model_name);
            }
            return Err(e.to_string());
        }
    }

    let res = downloader
        .download_file(artifact, Some(tx), cancel_rx)
        .await;

    if let Ok(mut map) = downloads.0.lock() {
        map.remove(&model_name);
    }

    let path = res.map_err(|e| e.to_string())?;
    let valid = nodra_runtime::ModelDownloader::verify_file_sha256(&path, &artifact.expected_sha256)
        .map_err(|e| e.to_string())?;
    if !valid {
        let _ = std::fs::remove_file(&path);
        return Err(format!("Checksum mismatch while verifying {}", artifact.filename));
    }

    invalidate_root_bytes_cache();
    nodra_runtime::invalidate_ollama_tags_cache(crate::OLLAMA_BASE_URL);
    if let Err(e) = crate::sidecar_manager::reload_sidecar_from_app(&app, true).await {
        crate::app_logger::log_event("WARN", "sidecar", &format!("Sidecar start after download failed: {e}"));
        return Err(e);
    }
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn cancel_download(
    downloads: tauri::State<'_, ActiveDownloads>,
    model_name: String,
) -> Result<(), String> {
    let map = downloads.0.lock().map_err(|e| e.to_string())?;
    if let Some(tx) = map.get(&model_name) {
        let _ = tx.send(true);
    }
    Ok(())
}

#[tauri::command]
pub async fn import_model(
    app: tauri::AppHandle,
    source_path: String,
    model_name: String,
) -> Result<String, String> {
    let downloader = nodra_runtime::ModelDownloader::new(get_models_dir());
    let artifact = downloader
        .manifest()
        .find_artifact(&model_name)
        .ok_or_else(|| format!("Unknown model: {model_name}"))?;
    let path = downloader
        .import_offline_model(Path::new(&source_path), artifact)
        .map_err(|e| e.to_string())?;
    invalidate_root_bytes_cache();
    nodra_runtime::invalidate_ollama_tags_cache(crate::OLLAMA_BASE_URL);
    let _ = crate::sidecar_manager::reload_sidecar_from_app(&app, true).await;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn install_inference_runtime(app: tauri::AppHandle) -> Result<bool, String> {
    let summary = crate::sidecar_manager::reload_sidecar_from_app(&app, true).await?;
    Ok(summary.has_any_model())
}
