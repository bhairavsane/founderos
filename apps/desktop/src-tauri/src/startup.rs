use crate::dto::SharedStartupStatus;
use crate::{app_logger, paths, sidecar_manager, OLLAMA_BASE_URL};
use nodra_storage::{MmapVectorStore, SqliteStorage};
use std::sync::{Arc, Mutex};
use tauri::Emitter;

pub struct BackgroundInitArgs {
    pub app_handle: tauri::AppHandle,
    pub storage: SqliteStorage,
    pub vector_repo: Arc<MmapVectorStore>,
    pub pipeline: Arc<nodra_pipeline::IngestionPipeline>,
    pub engine_state: Arc<Mutex<Option<nodra_runtime::InferenceEngineManager>>>,
    pub sidecar_state: sidecar_manager::SharedSidecarState,
    pub shared_cfg: nodra_runtime::SharedInferenceConfig,
    pub startup_status: SharedStartupStatus,
}

pub fn spawn_background_init(args: BackgroundInitArgs) {
    let BackgroundInitArgs {
        app_handle,
        storage,
        vector_repo,
        pipeline,
        engine_state,
        sidecar_state,
        shared_cfg,
        startup_status,
    } = args;
    let (ss_vec, app_vec) = (startup_status.clone(), app_handle.clone());
    let (st_scope, app_scope) = (storage.clone(), app_vec.clone());
    tauri::async_runtime::spawn(async move {
        let t0 = std::time::Instant::now();
        let loaded = tokio::task::spawn_blocking(move || {
            if let Err(e) = storage.ensure_indexes() {
                app_logger::log_event("ERROR", "startup", &format!("ensure_indexes failed: {e}"));
            }
            vector_repo.init_from_storage(&storage).unwrap_or(0)
        })
        .await
        .unwrap_or(0);
        app_logger::log_event("INFO", "startup", &format!("Loaded {loaded} vectors in {:.2}s", t0.elapsed().as_secs_f32()));
        if let Ok(mut g) = ss_vec.0.write() {
            g.vectors_loaded = true;
            g.vector_count = loaded;
        }
        if let Ok(snap) = ss_vec.0.read() {
            let _ = app_vec.emit("app-startup-status", &*snap);
        }
        let _ = tokio::task::spawn_blocking(move || {
            let _ = crate::asset_scope::sync_scope_from_storage(&app_scope, &st_scope);
        })
        .await;
    });

    tauri::async_runtime::spawn(async move {
        let t0 = std::time::Instant::now();
        let sidecar_res = sidecar_manager::sync_sidecar_with_models(
            Some(&app_handle),
            &sidecar_state,
            &shared_cfg,
            true,
            None,
        )
        .await;
        if let Err(ref e) = sidecar_res {
            app_logger::log_event("WARN", "sidecar", &format!("Sidecar startup skipped/failed: {e}"));
        }

        let mgr = nodra_runtime::InferenceEngineManager::init_or_attach().await;
        let ollama_mgr_ready = mgr.is_ready();
        if let Ok(mut slot) = engine_state.lock() {
            *slot = Some(mgr);
        }
        let online = paths::check_ollama_online().await;
        shared_cfg.set_ollama_online(online);

        let snap_cfg = shared_cfg.snapshot();
        let sidecar_ready = snap_cfg.sidecar.is_some();
        let ready = sidecar_ready || ollama_mgr_ready;

        if shared_cfg.is_any_online() {
            let p_backfill = pipeline.clone();
            tauri::async_runtime::spawn(async move {
                match nodra_pipeline::backfill_with_backoff(&p_backfill, 32).await {
                    Ok(n) if n > 0 => app_logger::log_event("INFO", "backfill", &format!("Embedded {n} pending chunks")),
                    Err(e) => app_logger::log_event("WARN", "backfill", &format!("Pending embed backfill paused: {e}")),
                    _ => {}
                }
            });
        }

        let active_chat = if let Some(first_sc) = snap_cfg.sidecar.as_ref().and_then(|s| {
            let mut c = s.chat_models.clone();
            c.sort_by_key(|m| nodra_runtime::chat_model_priority(m));
            c.into_iter().next()
        }) {
            Some(first_sc)
        } else if online {
            Some(nodra_runtime::OllamaChatAdapter::new(OLLAMA_BASE_URL.to_string()).select_best_chat_model().await)
        } else {
            None
        };
        let active_embed = snap_cfg.sidecar.as_ref().and_then(|s| s.embed_model.clone());

        app_logger::log_event(
            "INFO",
            "startup",
            &format!("Engine ready={ready} sidecar={sidecar_ready} ollama={online} chat={active_chat:?} in {:.2}s", t0.elapsed().as_secs_f32()),
        );
        if let Ok(mut g) = startup_status.0.write() {
            g.engine_ready = ready;
            g.engine_checked = true;
            g.ollama_online = online;
            g.active_chat_model = active_chat;
            if active_embed.is_some() {
                g.active_embed_model = active_embed;
            }
        }
        if let Ok(snap) = startup_status.0.read() {
            let _ = app_handle.emit("app-startup-status", &*snap);
        }
    });
}
