pub mod app_logger;
pub mod ask_commands;
pub mod commands;
pub mod dto;
pub mod hud_commands;
pub mod indexing_commands;
pub mod maintenance_commands;
pub mod model_commands;
pub mod paths;
pub mod single_instance;
pub mod win_dialog;

use ask_commands::*;
use commands::*;
use dto::{
    ActiveAskStreams, ActiveDownloads, ActiveIndexingRuns, SelectedChatModel, SharedCleanupStatus,
    SharedIndexingProgress, SharedStartupStatus, StartupStatusPayload,
};
use founderos_domain::VectorSignature;
use founderos_pipeline::HybridRetriever;
use founderos_storage::{InMemoryVectorStore, SqliteStorage};
use hud_commands::*;
use indexing_commands::*;
use maintenance_commands::*;
use model_commands::*;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};

pub const OLLAMA_BASE_URL: &str = "http://127.0.0.1:11434";

fn spawn_background_init(
    app_handle: tauri::AppHandle,
    storage: SqliteStorage,
    vector_repo: Arc<InMemoryVectorStore>,
    sig: VectorSignature,
    engine_state: Arc<Mutex<Option<founderos_runtime::InferenceEngineManager>>>,
    startup_status: SharedStartupStatus,
) {
    let ss_vec = startup_status.clone();
    let app_vec = app_handle.clone();
    tauri::async_runtime::spawn(async move {
        let t0 = std::time::Instant::now();
        let loaded = tokio::task::spawn_blocking(move || {
            if let Err(e) = storage.ensure_indexes() {
                app_logger::log_event("ERROR", "startup", &format!("ensure_indexes failed: {e}"));
            }
            let recs = storage.load_vectors_by_signature(&sig).unwrap_or_default();
            vector_repo.replace_records(recs).unwrap_or(0)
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
    });

    tauri::async_runtime::spawn(async move {
        let t0 = std::time::Instant::now();
        let mgr = founderos_runtime::InferenceEngineManager::init_or_attach().await;
        let ready = mgr.is_ready();
        if let Ok(mut slot) = engine_state.lock() {
            *slot = Some(mgr);
        }
        let online = paths::check_ollama_online().await;
        let active_chat = if online {
            let adapter = founderos_runtime::OllamaChatAdapter::new(OLLAMA_BASE_URL.to_string());
            Some(adapter.select_best_chat_model().await)
        } else {
            None
        };
        app_logger::log_event(
            "INFO",
            "startup",
            &format!("Engine ready={ready} ollama={online} chat={active_chat:?} in {:.2}s", t0.elapsed().as_secs_f32()),
        );
        if let Ok(mut g) = startup_status.0.write() {
            g.engine_ready = ready;
            g.ollama_online = online;
            g.active_chat_model = active_chat;
        }
        if let Ok(snap) = startup_status.0.read() {
            let _ = app_handle.emit("app-startup-status", &*snap);
        }
    });
}

pub fn run() {
    let Some(_instance_lock) = single_instance::acquire_or_focus_existing() else {
        return;
    };
    app_logger::init_and_prune(paths::get_logs_dir());
    app_logger::install_panic_hook(paths::get_founderos_root().join("crash.log"));

    let backend = if cfg!(target_os = "macos") { "metal" } else { "cpu" };
    let sig = VectorSignature::canonical(backend, "canonical_v1");
    let db_path = paths::get_data_dir().join("founderos.db");
    let storage = SqliteStorage::open(&db_path.to_string_lossy())
        .or_else(|_| SqliteStorage::open_in_memory())
        .expect("Failed to initialize SQLite");

    let vector_repo = Arc::new(InMemoryVectorStore::new(sig.clone()));
    let provider = Arc::new(founderos_runtime::HybridInferenceProvider::new(
        backend,
        OLLAMA_BASE_URL,
        "founderos-embed",
    ));
    let pipeline = Arc::new(founderos_pipeline::IngestionPipeline::new(
        storage.clone(),
        vector_repo.clone(),
        provider.clone(),
    ));
    let retriever = Arc::new(HybridRetriever::new(storage.clone(), vector_repo.clone(), provider));
    let engine_state: Arc<Mutex<Option<founderos_runtime::InferenceEngineManager>>> =
        Arc::new(Mutex::new(None));
    let startup_status = SharedStartupStatus(Arc::new(std::sync::RwLock::new(
        StartupStatusPayload::default(),
    )));

    let init_storage = storage.clone();
    let init_vec_repo = vector_repo.clone();
    let init_sig = sig.clone();
    let init_engine = engine_state.clone();
    let exit_engine = engine_state.clone();
    let init_status = startup_status.clone();

    tauri::Builder::default()
        .setup(move |app| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.set_focus();
                w.on_window_event(move |event| {
                    if matches!(
                        event,
                        tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed
                    ) {
                        app_logger::log_event("INFO", "app", "Main window closed; exiting cleanly");
                        if let Ok(mut guard) = exit_engine.lock() {
                            if let Some(mut mgr) = guard.take() {
                                mgr.stop();
                            }
                        }
                        std::process::exit(0);
                    }
                });
            }
            if let Some(hud) = app.get_webview_window("hud") {
                let hud_clone = hud.clone();
                hud.on_window_event(move |event| {
                    if let tauri::WindowEvent::Focused(false) = event {
                        let _ = hud_clone.hide();
                    }
                });
            }
            spawn_background_init(
                app.handle().clone(),
                init_storage,
                init_vec_repo,
                init_sig,
                init_engine,
                init_status,
            );
            Ok(())
        })
        .manage(retriever)
        .manage(pipeline)
        .manage(storage)
        .manage(vector_repo)
        .manage(sig)
        .manage(engine_state)
        .manage(startup_status)
        .manage(SharedCleanupStatus::default())
        .manage(SharedIndexingProgress::default())
        .manage(SelectedChatModel::default())
        .manage(ActiveDownloads::default())
        .manage(ActiveIndexingRuns::default())
        .manage(ActiveAskStreams::default())
        .invoke_handler(tauri::generate_handler![
            search,
            ask,
            ask_stream,
            cancel_ask,
            toggle_hud,
            hide_hud,
            get_hud_shortcut_config,
            list_assets,
            list_assets_page,
            get_library_summary,
            get_attention_assets,
            clean_index_bloat,
            get_cleanup_status,
            get_startup_status,
            get_indexing_progress,
            log_frontend_event,
            get_recent_logs,
            open_logs_folder,
            get_model_status,
            set_preferred_chat_model,
            list_installed_models,
            download_model,
            cancel_download,
            import_model,
            open_source_file,
            index_directory,
            pause_indexing,
            resume_indexing,
            cancel_indexing,
            pick_folder,
            pick_model_file,
            get_projector_status,
            get_folder_sources
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
