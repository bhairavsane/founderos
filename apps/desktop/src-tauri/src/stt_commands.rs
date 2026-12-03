use crate::dto::{ActiveDownloads, InstalledModelInfo};
use crate::paths::get_models_dir;
use nodra_runtime::stt_manifest::{MOONSHINE_BASE_DIR, MOONSHINE_TINY_DIR, PARAKEET_MODEL_DIR};
use nodra_runtime::{LocalSttAdapter, ModelDownloader, PinnedSttManifest, SttStatusPayload};
use tauri::Emitter;

#[tauri::command]
pub fn get_stt_status(language_hint: Option<String>) -> SttStatusPayload {
    LocalSttAdapter::new(get_models_dir()).status(language_hint.as_deref())
}

#[tauri::command]
pub fn list_stt_models() -> Vec<InstalledModelInfo> {
    let dir = get_models_dir();
    let m = PinnedSttManifest::default();
    vec![
        InstalledModelInfo {
            name: "moonshine-tiny-en".to_string(),
            filename: MOONSHINE_TINY_DIR.to_string(),
            installed: m.is_moonshine_tiny_installed(&dir),
            size_bytes: m.moonshine_tiny_total_bytes(),
            engine_version: "sherpa-onnx-1.11".to_string(),
        },
        InstalledModelInfo {
            name: "moonshine-base-en".to_string(),
            filename: MOONSHINE_BASE_DIR.to_string(),
            installed: m.is_moonshine_base_installed(&dir),
            size_bytes: m.moonshine_base_total_bytes(),
            engine_version: "sherpa-onnx-1.11".to_string(),
        },
        InstalledModelInfo {
            name: m.whisper_medium.name.clone(),
            filename: m.whisper_medium.filename.clone(),
            installed: m.is_whisper_medium_installed(&dir),
            size_bytes: m.whisper_medium.size_bytes,
            engine_version: m.whisper_medium.engine_version.clone(),
        },
        InstalledModelInfo {
            name: m.whisper_turbo.name.clone(),
            filename: m.whisper_turbo.filename.clone(),
            installed: m.is_whisper_installed(&dir) && !m.is_whisper_medium_installed(&dir)
                || dir.join(&m.whisper_turbo.filename).is_file(),
            size_bytes: m.whisper_turbo.size_bytes,
            engine_version: m.whisper_turbo.engine_version.clone(),
        },
        InstalledModelInfo {
            name: "parakeet-tdt-0.6b-v3".to_string(),
            filename: PARAKEET_MODEL_DIR.to_string(),
            installed: m.is_parakeet_installed(&dir),
            size_bytes: m.parakeet_total_bytes(),
            engine_version: m.parakeet_encoder.engine_version.clone(),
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
    let artifacts: Vec<nodra_runtime::ModelArtifact> = stt
        .bundle_for(&model_name)
        .ok_or_else(|| format!("Unknown transcription model: {model_name}"))?
        .into_iter()
        .cloned()
        .collect();

    let total_bytes: u64 = artifacts.iter().map(|a| a.size_bytes).sum();
    std::fs::create_dir_all(&models_dir).map_err(|e| format!("Cannot create models folder: {e}"))?;
    ModelDownloader::ensure_disk_space(&models_dir, total_bytes).map_err(|e| e.to_string())?;

    let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
    {
        let mut map = downloads.0.lock().map_err(|e| e.to_string())?;
        map.insert(model_name.clone(), cancel_tx);
    }

    let downloader = ModelDownloader::new(models_dir.clone());
    let mut completed_bytes: u64 = 0;
    let mut last_path = String::new();

    for artifact in artifacts {
        if let Some(parent) = models_dir.join(&artifact.filename).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<nodra_runtime::DownloadProgress>();
        let win = window.clone();
        let display_name = model_name.clone();
        let offset = completed_bytes;
        tokio::spawn(async move {
            while let Some(mut prog) = rx.recv().await {
                let agg = offset.saturating_add(prog.downloaded_bytes).min(total_bytes);
                prog.model_name = display_name.clone();
                prog.downloaded_bytes = agg;
                prog.total_bytes = total_bytes;
                prog.percentage = if total_bytes > 0 { ((agg as f64 / total_bytes as f64) * 100.0).min(100.0) } else { 0.0 };
                let _ = win.emit("model-download-progress", &prog);
            }
        });

        let dl_res = downloader.download_file(&artifact, Some(tx), cancel_rx.clone()).await;
        let path = match dl_res {
            Ok(p) => p,
            Err(e) => {
                if let Ok(mut map) = downloads.0.lock() { map.remove(&model_name); }
                return Err(e.to_string());
            }
        };
        let ok = ModelDownloader::verify_file_sha256(&path, &artifact.expected_sha256).map_err(|e| e.to_string())?;
        if !ok {
            let _ = std::fs::remove_file(&path);
            if let Ok(mut map) = downloads.0.lock() { map.remove(&model_name); }
            return Err(format!("Checksum mismatch while verifying {}", artifact.filename));
        }
        completed_bytes = completed_bytes.saturating_add(artifact.size_bytes);
        last_path = path.to_string_lossy().to_string();
    }

    if let Ok(mut map) = downloads.0.lock() { map.remove(&model_name); }
    Ok(last_path)
}

#[tauri::command]
pub async fn delete_model(model_name: String) -> Result<(), String> {
    let dir = get_models_dir();
    let stt = PinnedSttManifest::default();
    let low = model_name.to_ascii_lowercase();

    if low == "parakeet-tdt-0.6b-v3" {
        let _ = std::fs::remove_dir_all(dir.join(PARAKEET_MODEL_DIR));
        return Ok(());
    }
    if low == "moonshine-tiny-en" {
        let _ = std::fs::remove_dir_all(dir.join(MOONSHINE_TINY_DIR));
        return Ok(());
    }
    if low == "moonshine-base-en" {
        let _ = std::fs::remove_dir_all(dir.join(MOONSHINE_BASE_DIR));
        return Ok(());
    }
    if let Some(a) = stt.bundle_for(&model_name).and_then(|v| v.into_iter().next()) {
        let p = dir.join(&a.filename);
        if p.exists() { std::fs::remove_file(&p).map_err(|e| e.to_string())?; }
        return Ok(());
    }
    let downloader = ModelDownloader::new(dir.clone());
    if let Some(a) = downloader.manifest().find_artifact(&model_name) {
        let p = dir.join(&a.filename);
        if p.exists() { std::fs::remove_file(&p).map_err(|e| e.to_string())?; }
        for i in 0..4 {
            let _ = std::fs::remove_file(p.with_extension(format!("part{i}")));
        }
        return Ok(());
    }
    Err(format!("Unknown model: {model_name}"))
}
