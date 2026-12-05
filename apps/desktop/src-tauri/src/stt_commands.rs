use crate::dto::{ActiveDownloads, InstalledModelInfo};
use crate::paths::{get_models_dir, get_nodra_root};
use nodra_runtime::stt_manifest::{MOONSHINE_BASE_DIR, MOONSHINE_TINY_DIR, PARAKEET_MODEL_DIR};
use nodra_runtime::{discover_stt_binary, sherpa_onnx_runtime_artifact, LocalSttAdapter, ModelDownloader, PinnedSttManifest, SttStatusPayload};
use tauri::Emitter;

#[tauri::command]
pub fn get_stt_status(language_hint: Option<String>) -> SttStatusPayload {
    LocalSttAdapter::new(get_models_dir()).status(language_hint.as_deref())
}

#[tauri::command]
pub fn list_stt_models() -> Vec<InstalledModelInfo> {
    let (dir, m) = (get_models_dir(), PinnedSttManifest::default());
    vec![
        InstalledModelInfo { name: "moonshine-tiny-en".into(), filename: MOONSHINE_TINY_DIR.into(), installed: m.is_moonshine_tiny_installed(&dir), size_bytes: m.moonshine_tiny_total_bytes(), engine_version: "sherpa-onnx-2.0".into() },
        InstalledModelInfo { name: "moonshine-base-en".into(), filename: MOONSHINE_BASE_DIR.into(), installed: m.is_moonshine_base_installed(&dir), size_bytes: m.moonshine_base_total_bytes(), engine_version: "sherpa-onnx-2.0".into() },
        InstalledModelInfo { name: m.whisper_medium.name.clone(), filename: m.whisper_medium.filename.clone(), installed: m.is_whisper_medium_installed(&dir), size_bytes: m.whisper_medium.size_bytes, engine_version: m.whisper_medium.engine_version.clone() },
        InstalledModelInfo { name: m.whisper_turbo.name.clone(), filename: m.whisper_turbo.filename.clone(), installed: dir.join(&m.whisper_turbo.filename).is_file(), size_bytes: m.whisper_turbo.size_bytes, engine_version: m.whisper_turbo.engine_version.clone() },
        InstalledModelInfo { name: "parakeet-tdt-0.6b-v3".into(), filename: PARAKEET_MODEL_DIR.into(), installed: m.is_parakeet_installed(&dir), size_bytes: m.parakeet_total_bytes(), engine_version: m.parakeet_encoder.engine_version.clone() },
    ]
}

async fn ensure_sherpa_runtime_installed(window: &tauri::Window) -> Result<(), String> {
    if discover_stt_binary(&["sherpa-onnx-offline", "sherpa-onnx"]).is_some() { return Ok(()); }
    let artifact = sherpa_onnx_runtime_artifact().ok_or_else(|| "Automatic speech runtime installer unavailable on this OS.".to_string())?;
    let bin_root = get_nodra_root().join("bin");
    let extract_dir = bin_root.join("sherpa-onnx");
    std::fs::create_dir_all(&extract_dir).map_err(|e| e.to_string())?;
    ModelDownloader::ensure_disk_space(&bin_root, artifact.size_bytes * 2).map_err(|e| e.to_string())?;

    let downloader = ModelDownloader::new(bin_root);
    let (_keep, cancel_rx) = tokio::sync::watch::channel(false);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<nodra_runtime::DownloadProgress>();
    let win = window.clone();
    tokio::spawn(async move {
        while let Some(mut prog) = rx.recv().await {
            prog.model_name = "sherpa-onnx-runtime".into();
            let _ = win.emit("model-download-progress", &prog);
        }
    });
    let archive_path = downloader.download_file(&artifact, Some(tx), cancel_rx).await.map_err(|e| e.to_string())?;
    if !ModelDownloader::verify_file_sha256(&archive_path, &artifact.expected_sha256).map_err(|e| e.to_string())? {
        let _ = std::fs::remove_file(&archive_path);
        return Err("SHA-256 verification failed for speech runtime archive.".into());
    }
    let (arc_c, dst_c) = (archive_path.clone(), extract_dir.clone());
    let status = tokio::task::spawn_blocking(move || {
        let mut cmd = std::process::Command::new("tar");
        cmd.args(["-xjf", &arc_c.to_string_lossy(), "--strip-components=1", "-C", &dst_c.to_string_lossy()]);
        #[cfg(target_os = "windows")]
        { use std::os::windows::process::CommandExt; cmd.creation_flags(0x08000000); }
        cmd.status()
    }).await.map_err(|e| e.to_string())?.map_err(|e| format!("Failed extracting runtime: {e}"))?;
    let _ = std::fs::remove_file(&archive_path);
    if !status.success() || discover_stt_binary(&["sherpa-onnx-offline", "sherpa-onnx"]).is_none() {
        return Err("Speech runtime extraction failed.".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn install_stt_runtime(window: tauri::Window) -> Result<SttStatusPayload, String> {
    ensure_sherpa_runtime_installed(&window).await?;
    Ok(LocalSttAdapter::new(get_models_dir()).status(None))
}

#[tauri::command]
pub async fn download_stt_model(window: tauri::Window, downloads: tauri::State<'_, ActiveDownloads>, model_name: String) -> Result<String, String> {
    let (models_dir, stt) = (get_models_dir(), PinnedSttManifest::default());
    let artifacts: Vec<nodra_runtime::ModelArtifact> = stt.bundle_for(&model_name).ok_or_else(|| format!("Unknown transcription model: {model_name}"))?.into_iter().cloned().collect();
    let total_bytes: u64 = artifacts.iter().map(|a| a.size_bytes).sum();
    std::fs::create_dir_all(&models_dir).map_err(|e| format!("Cannot create models folder: {e}"))?;
    ModelDownloader::ensure_disk_space(&models_dir, total_bytes).map_err(|e| e.to_string())?;
    let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
    downloads.0.lock().map_err(|e| e.to_string())?.insert(model_name.clone(), cancel_tx);

    let downloader = ModelDownloader::new(models_dir.clone());
    let (mut completed, mut last_path) = (0u64, String::new());
    for artifact in artifacts {
        if let Some(p) = models_dir.join(&artifact.filename).parent() { let _ = std::fs::create_dir_all(p); }
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<nodra_runtime::DownloadProgress>();
        let (win, name) = (window.clone(), model_name.clone());
        tokio::spawn(async move {
            while let Some(mut prog) = rx.recv().await {
                let agg = completed.saturating_add(prog.downloaded_bytes).min(total_bytes);
                prog.model_name = name.clone(); prog.downloaded_bytes = agg; prog.total_bytes = total_bytes;
                prog.percentage = if total_bytes > 0 { ((agg as f64 / total_bytes as f64) * 100.0).min(100.0) } else { 0.0 };
                let _ = win.emit("model-download-progress", &prog);
            }
        });
        let path = downloader.download_file(&artifact, Some(tx), cancel_rx.clone()).await.map_err(|e| {
            if let Ok(mut m) = downloads.0.lock() { m.remove(&model_name); }
            e.to_string()
        })?;
        if !ModelDownloader::verify_file_sha256(&path, &artifact.expected_sha256).map_err(|e| e.to_string())? {
            let _ = std::fs::remove_file(&path);
            if let Ok(mut m) = downloads.0.lock() { m.remove(&model_name); }
            return Err(format!("Checksum mismatch while verifying {}", artifact.filename));
        }
        completed = completed.saturating_add(artifact.size_bytes);
        last_path = path.to_string_lossy().to_string();
    }
    if !model_name.to_ascii_lowercase().starts_with("whisper") {
        ensure_sherpa_runtime_installed(&window).await?;
    }
    if let Ok(mut map) = downloads.0.lock() { map.remove(&model_name); }
    Ok(last_path)
}

#[tauri::command]
pub async fn delete_model(app: tauri::AppHandle, model_name: String) -> Result<(), String> {
    let (dir, stt, low) = (get_models_dir(), PinnedSttManifest::default(), model_name.to_ascii_lowercase());
    if low == "parakeet-tdt-0.6b-v3" { let _ = std::fs::remove_dir_all(dir.join(PARAKEET_MODEL_DIR)); return Ok(()); }
    if low == "moonshine-tiny-en" { let _ = std::fs::remove_dir_all(dir.join(MOONSHINE_TINY_DIR)); return Ok(()); }
    if low == "moonshine-base-en" { let _ = std::fs::remove_dir_all(dir.join(MOONSHINE_BASE_DIR)); return Ok(()); }
    if let Some(a) = stt.bundle_for(&model_name).and_then(|v| v.into_iter().next()) {
        let p = dir.join(&a.filename); if p.exists() { std::fs::remove_file(&p).map_err(|e| e.to_string())?; }
        return Ok(());
    }
    let dl = ModelDownloader::new(dir.clone());
    if let Some(a) = dl.manifest().find_artifact(&model_name) {
        let p = dir.join(&a.filename); if p.exists() { std::fs::remove_file(&p).map_err(|e| e.to_string())?; }
        for i in 0..4 { let _ = std::fs::remove_file(p.with_extension(format!("part{i}"))); }
        let _ = crate::sidecar_manager::reload_sidecar_from_app(&app, false).await;
        return Ok(());
    }
    Err(format!("Unknown model: {model_name}"))
}
