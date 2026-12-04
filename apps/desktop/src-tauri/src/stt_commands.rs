use crate::dto::{ActiveDownloads, InstalledModelInfo};
use crate::paths::{get_models_dir, get_nodra_root};
use nodra_runtime::{
    discover_stt_binary, sherpa_onnx_runtime_artifact, LocalSttAdapter, ModelDownloader,
    PinnedSttManifest, SttStatusPayload,
};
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
            filename: nodra_runtime::stt_manifest::PARAKEET_MODEL_DIR.to_string(),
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

async fn ensure_sherpa_runtime_installed(window: &tauri::Window) -> Result<(), String> {
    if discover_stt_binary(&["sherpa-onnx-offline", "sherpa-onnx"]).is_some() {
        return Ok(());
    }
    let artifact = sherpa_onnx_runtime_artifact()
        .ok_or_else(|| "Automatic speech runtime installer is unavailable on this OS architecture.".to_string())?;
    let bin_root = get_nodra_root().join("bin");
    let extract_dir = bin_root.join("sherpa-onnx");
    std::fs::create_dir_all(&extract_dir).map_err(|e| e.to_string())?;

    let downloader = ModelDownloader::new(bin_root.clone());
    let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
    let _keep = cancel_tx;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<nodra_runtime::DownloadProgress>();
    let win = window.clone();
    tokio::spawn(async move {
        while let Some(mut prog) = rx.recv().await {
            prog.model_name = "sherpa-onnx-runtime".to_string();
            let _ = win.emit("model-download-progress", &prog);
        }
    });
    let archive_path = downloader.download_file(&artifact, Some(tx), cancel_rx).await.map_err(|e| e.to_string())?;
    let ok = ModelDownloader::verify_file_sha256(&archive_path, &artifact.expected_sha256).map_err(|e| e.to_string())?;
    if !ok {
        let _ = std::fs::remove_file(&archive_path);
        return Err("SHA-256 verification failed for speech runtime archive.".to_string());
    }
    let arc_clone = archive_path.clone();
    let dst_clone = extract_dir.clone();
    let unpack = tokio::task::spawn_blocking(move || {
        let mut cmd = std::process::Command::new("tar");
        cmd.args(["-xjf", &arc_clone.to_string_lossy(), "--strip-components=1", "-C", &dst_clone.to_string_lossy()]);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.status()
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| format!("Failed to extract speech runtime archive (tar): {e}"))?;
    let _ = std::fs::remove_file(&archive_path);
    if !unpack.success() {
        return Err(format!("Speech runtime extraction exited with status {unpack}"));
    }
    if discover_stt_binary(&["sherpa-onnx-offline", "sherpa-onnx"]).is_none() {
        return Err("Speech runtime extracted but sherpa-onnx-offline executable was not found.".to_string());
    }
    Ok(())
}

#[tauri::command]
pub async fn install_stt_runtime(window: tauri::Window) -> Result<SttStatusPayload, String> {
    ensure_sherpa_runtime_installed(&window).await?;
    Ok(LocalSttAdapter::new(get_models_dir()).status(None))
}

#[tauri::command]
pub async fn download_stt_model(
    window: tauri::Window,
    downloads: tauri::State<'_, ActiveDownloads>,
    model_name: String,
) -> Result<String, String> {
    let models_dir = get_models_dir();
    let stt = PinnedSttManifest::default();
    let artifacts: Vec<nodra_runtime::ModelArtifact> = if model_name.eq_ignore_ascii_case("parakeet-tdt-0.6b-v3") {
        let dir = models_dir.join(nodra_runtime::stt_manifest::PARAKEET_MODEL_DIR);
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
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<nodra_runtime::DownloadProgress>();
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

    if model_name.eq_ignore_ascii_case("parakeet-tdt-0.6b-v3") {
        ensure_sherpa_runtime_installed(&window).await?;
    }
    if let Ok(mut map) = downloads.0.lock() { map.remove(&model_name); }
    Ok(last_path)
}
