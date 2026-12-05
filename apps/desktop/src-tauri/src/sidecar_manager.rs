use crate::app_logger;
use crate::dto::{SharedStartupStatus, StartupStatusPayload};
use crate::paths::{get_models_dir, get_nodra_root};
use nodra_runtime::{
    chat_model_priority, discover_sidecar_binary, ensure_sidecar_runtime_installed,
    write_models_preset_ini, DownloadProgress, SharedInferenceConfig, SidecarEndpoint,
    SidecarPresetSummary, SidecarServer,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{Emitter, Manager};
use tokio::sync::mpsc;

const SIDECAR_HEALTH_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Default)]
pub struct SharedSidecarState(pub Arc<Mutex<Option<SidecarServer>>>);

pub fn stop_sidecar(state: &SharedSidecarState) {
    if let Ok(mut guard) = state.0.lock() {
        if let Some(mut srv) = guard.take() {
            srv.stop();
        }
    }
}

fn emit_startup_update(
    app: &tauri::AppHandle,
    shared_cfg: &SharedInferenceConfig,
    summary: &SidecarPresetSummary,
    sidecar_ready: bool,
) {
    let snap = shared_cfg.snapshot();
    let best_chat = {
        let mut chats = summary.chat_models.clone();
        chats.sort_by_key(|m| chat_model_priority(m));
        chats.into_iter().next()
    };
    if let Some(ss) = app.try_state::<SharedStartupStatus>() {
        if let Ok(mut g) = ss.0.write() {
            g.engine_ready = sidecar_ready || snap.ollama_online;
            if sidecar_ready {
                g.active_embed_model = summary.embed_model.clone();
                if best_chat.is_some() {
                    g.active_chat_model = best_chat;
                }
            }
        }
        if let Ok(read_g) = ss.0.read() {
            let payload: StartupStatusPayload = read_g.clone();
            let _ = app.emit("app-startup-status", &payload);
        }
    }
}

/// Ensures `nodra-models.ini` matches `~/.nodra/models/` and starts or restarts the
/// managed `llama-server` sidecar when at least one local GGUF model is installed.
pub async fn sync_sidecar_with_models(
    app: Option<&tauri::AppHandle>,
    sidecar_state: &SharedSidecarState,
    shared_cfg: &SharedInferenceConfig,
    auto_install_runtime: bool,
    progress_tx: Option<mpsc::UnboundedSender<DownloadProgress>>,
) -> Result<SidecarPresetSummary, String> {
    let models_dir = get_models_dir();
    let nodra_root = get_nodra_root();
    let preset_path = nodra_root.join("nodra-models.ini");

    let summary = write_models_preset_ini(&models_dir, &preset_path).map_err(|e| e.to_string())?;
    stop_sidecar(sidecar_state);

    if !summary.has_any_model() {
        shared_cfg.set_sidecar(None);
        if let Some(app_h) = app {
            emit_startup_update(app_h, shared_cfg, &summary, false);
        }
        return Ok(summary);
    }

    let bin = if auto_install_runtime {
        ensure_sidecar_runtime_installed(&nodra_root, progress_tx)
            .await
            .map_err(|e| e.to_string())?
    } else {
        match discover_sidecar_binary() {
            Some(p) => p,
            None => {
                shared_cfg.set_sidecar(None);
                return Ok(summary);
            }
        }
    };

    let mut server = SidecarServer::new_router(bin, preset_path, 2).map_err(|e| e.to_string())?;
    server.start().map_err(|e| e.to_string())?;

    let healthy = server.wait_until_healthy(SIDECAR_HEALTH_TIMEOUT).await;
    if !healthy {
        server.stop();
        shared_cfg.set_sidecar(None);
        return Err("Local AI sidecar started but failed health check.".into());
    }

    let endpoint = SidecarEndpoint {
        base_url: server.base_url(),
        api_key: server.api_key().to_string(),
        embed_model: summary.embed_model.clone(),
        has_mmproj: summary.has_mmproj,
        chat_models: summary.chat_models.clone(),
    };
    app_logger::log_event(
        "INFO",
        "sidecar",
        &format!(
            "Sidecar router online at {} (embed={:?}, mmproj={}, chat={:?})",
            endpoint.base_url, endpoint.embed_model, endpoint.has_mmproj, endpoint.chat_models
        ),
    );

    if let Ok(mut guard) = sidecar_state.0.lock() {
        *guard = Some(server);
    }
    shared_cfg.set_sidecar(Some(endpoint));

    if let Some(app_h) = app {
        emit_startup_update(app_h, shared_cfg, &summary, true);
    }

    Ok(summary)
}

pub async fn reload_sidecar_from_app(app: &tauri::AppHandle, auto_install_runtime: bool) -> Result<SidecarPresetSummary, String> {
    let sidecar_state = app.state::<SharedSidecarState>();
    let shared_cfg = app.state::<SharedInferenceConfig>();
    let summary = sync_sidecar_with_models(
        Some(app),
        sidecar_state.inner(),
        shared_cfg.inner(),
        auto_install_runtime,
        None,
    )
    .await?;

    if summary.embed_model.is_some() {
        if let Some(pipeline) = app.try_state::<Arc<nodra_pipeline::IngestionPipeline>>() {
            let p = pipeline.inner().clone();
            tauri::async_runtime::spawn(async move {
                let _ = nodra_pipeline::backfill_with_backoff(&p, 32).await;
            });
        }
    }
    Ok(summary)
}
