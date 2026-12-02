use crate::dto::{ActiveDownloads, InstalledModelInfo};
use crate::paths::get_models_dir;
use founderos_runtime::{LocalSttAdapter, ModelDownloader, PinnedSttManifest, SttStatusPayload};
use tauri::Emitter;

#[tauri::command]
pub fn get_stt_status(language_hint: Option<String>) -> SttStatusPayload {
    LocalSttAdapter::new(get_models_dir()).status(language_hint.as_deref())
}

#[tauri::command]
pub fn list_stt_models() -> Vec<InstalledModelInfo> {
    let models_dir = get_models_dir();
    let manifest = PinnedSttManifest::default();
    vec![
        InstalledModelInfo {
            name: "parakeet-tdt-0.6b-v3".to_string(),
            filename: founderos_runtime::stt_manifest::PARAKEET_MODEL_DIR.to_string(),
            installed: manifest.is_parakeet_installed(&models_dir),
            size_bytes: manifest.parakeet_total_bytes(),
            engine_version: manifest.parakeet_encoder.engine_version.clone(),
        },
        InstalledModelInfo {
            name: manifest.whisper_turbo.name.clone(),
            filename: manifest.whisper_turbo.filename.clone(),
            installed: manifest.is_whisper_installed(&models_dir),
            size_bytes: manifest.whisper_turbo.size_bytes,
            engine_version: manifest.whisper_turbo.engine_version.clone(),
        },
    ]
}

#[tauri::command]
pub async fn download_stt_model(
    window: tauri::Window,
    downloads: tauri::State<'_, ActiveDownloads>,
    model_name: String,
) -> Result<String, String> {
    let models_dir = get_models_dir();
    let stt = PinnedSttManifest::default();
    let artifacts: Vec<founderos_runtime::ModelArtifact> = if model_name.eq_ignore_ascii_case("parakeet-tdt-0.6b-v3") {
        let dir = models_dir.join(founderos_runtime::stt_manifest::PARAKEET_MODEL_DIR);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        stt.parakeet_bundle().into_iter().cloned().collect()
    } else if let Some(a) = stt.find_artifact(&model_name) {
        vec![a.clone()]
    } else {
        return Err(format!("Unknown STT model: {model_name}"));
    };

    let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
    {
        let mut map = downloads.0.lock().map_err(|e| e.to_string())?;
        map.insert(model_name.clone(), cancel_tx);
    }
    let downloader = ModelDownloader::new(models_dir);
    let mut last_path = String::new();

    for artifact in artifacts {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<founderos_runtime::DownloadProgress>();
        let win = window.clone();
        let display_name = model_name.clone();
        tokio::spawn(async move {
            while let Some(mut prog) = rx.recv().await {
                prog.model_name = display_name.clone();
                let _ = win.emit("model-download-progress", &prog);
            }
        });
        let path = downloader.download_file(&artifact, Some(tx), cancel_rx.clone()).await.map_err(|e| e.to_string())?;
        let ok = ModelDownloader::verify_file_sha256(&path, &artifact.expected_sha256).map_err(|e| e.to_string())?;
        if !ok {
            let _ = std::fs::remove_file(&path);
            if let Ok(mut map) = downloads.0.lock() { map.remove(&model_name); }
            return Err(format!("SHA-256 verification failed for {}", artifact.filename));
        }
        last_path = path.to_string_lossy().to_string();
    }

    if let Ok(mut map) = downloads.0.lock() { map.remove(&model_name); }
    Ok(last_path)
}
