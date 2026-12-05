pub mod app_logger;
pub mod ask_commands;
pub mod asset_scope;
pub mod clipboard_commands;
pub mod clipboard_filter;
pub mod clipboard_native;
pub mod clipboard_service;
pub mod commands;
pub mod connector_commands;
pub mod dto;
pub mod hud_commands;
pub mod hud_effects;
pub mod hud_macos;
pub mod indexing_commands;
pub mod maintenance_commands;
pub mod meeting_audio;
pub mod meeting_capture;
pub mod meeting_commands;
pub mod meeting_detector;
pub mod meeting_native;
pub mod meeting_popup;
pub mod meeting_probe_os;
pub mod meeting_session;
pub mod meeting_stt_worker;
pub mod meeting_wasapi_win;
pub mod memory_commands;
pub mod model_commands;
pub mod paths;
pub mod preview_commands;
pub mod preview_reader;
pub mod search_commands;
pub mod shortcut_config;
pub mod shortcut_manager;
pub mod sidecar_manager;
pub mod spotlight_check;
pub mod stt_commands;
pub mod tap_policy;
pub mod tap_server;
pub mod tray;

use ask_commands::*; use asset_scope::*; use clipboard_commands::*; use commands::*;
use connector_commands::*; use hud_commands::*; use hud_effects::*; use indexing_commands::*;
use maintenance_commands::*; use meeting_commands::*; use memory_commands::*; use model_commands::*;
use preview_commands::*; use search_commands::*; use stt_commands::*;
use dto::{ActiveAskStreams, ActiveDownloads, ActiveIndexingRuns, ActiveSearchStream, SelectedChatModel, SharedCleanupStatus, SharedIndexingProgress, SharedStartupStatus, StartupStatusPayload};
use nodra_domain::VectorSignature; use nodra_pipeline::HybridRetriever;
use nodra_storage::{MmapVectorStore, SqliteStorage};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};

pub const OLLAMA_BASE_URL: &str = "http://127.0.0.1:11434";

struct BackgroundInitArgs {
    app_handle: tauri::AppHandle,
    storage: SqliteStorage,
    vector_repo: Arc<MmapVectorStore>,
    pipeline: Arc<nodra_pipeline::IngestionPipeline>,
    engine_state: Arc<Mutex<Option<nodra_runtime::InferenceEngineManager>>>,
    sidecar_state: sidecar_manager::SharedSidecarState,
    shared_cfg: nodra_runtime::SharedInferenceConfig,
    startup_status: SharedStartupStatus,
}

fn spawn_background_init(args: BackgroundInitArgs) {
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
        }).await.unwrap_or(0);
        app_logger::log_event("INFO", "startup", &format!("Loaded {loaded} vectors in {:.2}s", t0.elapsed().as_secs_f32()));
        if let Ok(mut g) = ss_vec.0.write() { g.vectors_loaded = true; g.vector_count = loaded; }
        if let Ok(snap) = ss_vec.0.read() { let _ = app_vec.emit("app-startup-status", &*snap); }
        let _ = tokio::task::spawn_blocking(move || {
            let _ = crate::asset_scope::sync_scope_from_storage(&app_scope, &st_scope);
        }).await;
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
        if let Ok(mut slot) = engine_state.lock() { *slot = Some(mgr); }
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
            g.ollama_online = online;
            g.active_chat_model = active_chat;
            if active_embed.is_some() {
                g.active_embed_model = active_embed;
            }
        }
        if let Ok(snap) = startup_status.0.read() { let _ = app_handle.emit("app-startup-status", &*snap); }
    });
}

fn setup_app(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    app_logger::init_and_prune(paths::get_logs_dir());
    app_logger::install_panic_hook(paths::get_nodra_root().join("crash.log"));

    let backend = if cfg!(target_os = "macos") { "metal" } else { "cpu" };
    let sig = VectorSignature::canonical(backend, "canonical_v1");
    let data_dir = paths::get_data_dir();
    let db_path = data_dir.join("nodra.db");
    let slab_path = data_dir.join("nodra.slab");
    let storage = SqliteStorage::open(&db_path.to_string_lossy())
        .or_else(|_| SqliteStorage::open_in_memory())
        .expect("Failed to initialize SQLite");
    let vector_repo = Arc::new(MmapVectorStore::new(slab_path, sig.clone()));
    let shared_cfg = nodra_runtime::SharedInferenceConfig::default();
    let sidecar_state = sidecar_manager::SharedSidecarState::default();
    let provider = Arc::new(nodra_runtime::HybridInferenceProvider::with_shared_config(
        backend,
        shared_cfg.clone(),
        OLLAMA_BASE_URL,
        "nodra-embed",
    ));
    let pipeline = Arc::new(nodra_pipeline::IngestionPipeline::new(storage.clone(), vector_repo.clone(), provider.clone()));
    let retriever = Arc::new(HybridRetriever::new(storage.clone(), vector_repo.clone(), provider.clone()));
    let clipboard_svc = clipboard_service::ClipboardService::start(
        storage.clone(),
        vector_repo.clone(),
        pipeline.clone(),
        shared_cfg.clone(),
    );
    app.manage(tap_server::start_tap_server(pipeline.clone()));
    app.manage(shared_cfg.clone());
    app.manage(sidecar_state.clone());
    app.manage(provider);
    app.manage(clipboard_svc);
    let engine_state: Arc<Mutex<Option<nodra_runtime::InferenceEngineManager>>> = Arc::new(Mutex::new(None));
    let startup_status = SharedStartupStatus(Arc::new(std::sync::RwLock::new(StartupStatusPayload::default())));
    let cfg = shortcut_config::load_config();
    let hw_profile = memory_commands::parse_hardware_profile(&cfg.hardware_profile);
    let watcher = start_watcher_in_runtime(pipeline.clone());

    app.manage(retriever);
    app.manage(pipeline.clone());
    app.manage(watcher.clone());
    app.manage(storage.clone());
    app.manage(vector_repo.clone());
    app.manage(sig.clone());
    app.manage(engine_state.clone());
    app.manage(startup_status.clone());
    app.manage(memory_commands::SharedHardwareProfile(Arc::new(std::sync::RwLock::new(hw_profile))));
    app.manage(shortcut_manager::ShortcutManagerState::default());
    app.manage(spotlight_check::SpotlightVerificationStore::from_config(cfg.cmd_space_confirmed));
    app.manage(SharedCleanupStatus::default());
    app.manage(SharedIndexingProgress::default());
    app.manage(SelectedChatModel::default());
    app.manage(ActiveDownloads::default());
    app.manage(ActiveIndexingRuns::default());
    app.manage(ActiveAskStreams::default());
    app.manage(ActiveSearchStream::default());
    app.manage(asset_scope::AssetScopeRegistry::default());
    app.manage(hud_effects::HudEffectsState::default());
    app.manage(Arc::new(meeting_session::MeetingServiceState::default()));
    meeting_detector::spawn_meeting_detector_loop(app.handle().clone());

    let args: Vec<String> = std::env::args().collect();
    let summon_on_boot = hud_commands::has_summon_flag(&args);
    let minimized_on_boot = hud_commands::has_minimized_flag(&args);
    hud_macos::setup_hud_window(app)?;
    meeting_popup::setup_meeting_popup(app);
    tray::init_tray_and_lifecycle(app, !summon_on_boot && !minimized_on_boot)?;
    tray::ensure_autostart_registered();
    let _ = shortcut_manager::init_shortcuts(app.handle());
    if summon_on_boot { let _ = hud_commands::toggle_hud_window(app.handle()); }
    let _ = watcher;
    spawn_background_init(BackgroundInitArgs {
        app_handle: app.handle().clone(),
        storage,
        vector_repo,
        pipeline,
        engine_state,
        sidecar_state,
        shared_cfg,
        startup_status,
    });
    Ok(())
}

pub fn start_watcher_in_runtime(
    pipeline: Arc<nodra_pipeline::IngestionPipeline>,
) -> Option<Arc<nodra_pipeline::WatcherService>> {
    tauri::async_runtime::block_on(async move {
        nodra_pipeline::WatcherService::start(
            pipeline,
            Arc::new(nodra_pipeline::DebouncedWatchQueue::new(
                std::time::Duration::from_millis(900),
                1024,
                16,
            )),
        )
        .ok()
    })
}

pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if hud_commands::has_summon_flag(&argv) {
                let _ = hud_commands::toggle_hud_window(app);
            } else {
                tray::show_main_window(app);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build());

    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_nspanel::init());

    builder
        .setup(setup_app)
        .invoke_handler(tauri::generate_handler![
            search, search_stream, ask, ask_stream, cancel_ask,
            toggle_hud, hide_hud, set_hud_compact, get_hud_platform_capabilities, set_hud_reduce_transparency,
            remove_watched_folder_scope, get_hud_shortcut_config, register_hud_shortcut,
            get_resident_mode, set_resident_mode, check_spotlight_conflict,
            open_keyboard_shortcuts_settings, begin_cmd_space_verification,
            confirm_cmd_space_trigger, get_cmd_space_verification_state,
            list_assets, list_assets_page, get_library_summary, get_attention_assets,
            clean_index_bloat, get_cleanup_status, get_startup_status, get_indexing_progress,
            log_frontend_event, get_recent_logs, open_logs_folder,
            get_model_status, set_preferred_chat_model, list_installed_models,
            download_model, cancel_download, import_model, delete_model, install_inference_runtime,
            open_source_file, reveal_in_folder, read_bounded_preview, read_binary_preview_file, authorize_preview_asset,
            get_clipboard_status, set_clipboard_paused, set_clipboard_retention,
            list_clipboard_items, delete_clipboard_item, clear_clipboard_history, search_clipboard_stream,
            index_directory, pause_indexing, resume_indexing, cancel_indexing,
            pick_folder, pick_model_file, get_projector_status, get_folder_sources,
            pin_memory_item, list_pinned_memories, unpin_memory_item,
            get_hardware_profile, set_hardware_profile, get_watcher_status,
            get_meeting_detector_status, start_meeting_recording, dismiss_meeting_prompt,
            submit_meeting_turn, incinerate_last_minute, stop_meeting_recording,
            list_meetings, get_meeting_dossier, list_open_commitments,
            resolve_commitment, set_meeting_stealth, open_meeting_copilot,
            get_stt_status, list_stt_models, download_stt_model, install_stt_runtime,
            get_tap_status, ingest_local_notion_cache, ingest_export_archive, pick_archive_file
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| tray::handle_run_event(app, &event));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn watcher_starts_cleanly_inside_tauri_async_runtime_from_sync_thread() {
        let dir = std::env::temp_dir().join(format!("nodra_tauri_w_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let sig = VectorSignature::canonical("cpu", "canonical_v1");
        let storage = SqliteStorage::open_in_memory().unwrap();
        let vec_repo = Arc::new(MmapVectorStore::new(dir.join("s.slab"), sig));
        let provider = Arc::new(nodra_runtime::HybridInferenceProvider::new("cpu", OLLAMA_BASE_URL, "nodra-embed"));
        let pipeline = Arc::new(nodra_pipeline::IngestionPipeline::new(storage, vec_repo, provider));
        assert!(start_watcher_in_runtime(pipeline).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
