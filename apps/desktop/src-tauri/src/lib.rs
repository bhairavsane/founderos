pub mod ask_commands;
pub mod commands;
pub mod dto;
pub mod hud_commands;
pub mod indexing_commands;
pub mod model_commands;
pub mod paths;

use ask_commands::*;
use commands::*;
use founderos_domain::VectorSignature;
use founderos_pipeline::HybridRetriever;
use founderos_storage::{InMemoryVectorStore, SqliteStorage};
use hud_commands::*;
use indexing_commands::*;
use model_commands::*;
use std::sync::Arc;
use tauri::Manager;

pub const OLLAMA_BASE_URL: &str = "http://127.0.0.1:11434";

pub fn run() {
    let backend = if cfg!(target_os = "macos") {
        "metal"
    } else {
        "cpu"
    };
    let sig = VectorSignature::canonical(backend, "canonical_v1");
    let db_path = paths::get_data_dir().join("founderos.db");
    let storage = SqliteStorage::open(&db_path.to_string_lossy())
        .or_else(|_| SqliteStorage::open_in_memory())
        .expect("Failed to initialize SQLite");
    let initial_vectors = storage.load_vectors_by_signature(&sig).unwrap_or_default();
    let vector_repo = Arc::new(InMemoryVectorStore::with_records(sig, initial_vectors));
    let provider = Arc::new(founderos_runtime::HybridInferenceProvider::new(
        backend,
        OLLAMA_BASE_URL,
        "founderos-embed",
    ));
    let engine_manager = tokio::runtime::Runtime::new()
        .ok()
        .map(|rt| rt.block_on(founderos_runtime::InferenceEngineManager::init_or_attach()));

    let pipeline = Arc::new(founderos_pipeline::IngestionPipeline::new(
        storage.clone(),
        vector_repo.clone(),
        provider.clone(),
    ));
    let retriever = Arc::new(HybridRetriever::new(storage.clone(), vector_repo, provider));

    tauri::Builder::default()
        .setup(|app| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.set_focus();
            }
            if let Some(hud) = app.get_webview_window("hud") {
                let hud_clone = hud.clone();
                hud.on_window_event(move |event| {
                    if let tauri::WindowEvent::Focused(false) = event {
                        let _ = hud_clone.hide();
                    }
                });
            }
            Ok(())
        })
        .manage(retriever)
        .manage(pipeline)
        .manage(storage)
        .manage(std::sync::Mutex::new(engine_manager))
        .manage(dto::ActiveDownloads::default())
        .manage(dto::ActiveIndexingRuns::default())
        .manage(dto::ActiveAskStreams::default())
        .invoke_handler(tauri::generate_handler![
            search,
            ask,
            ask_stream,
            cancel_ask,
            toggle_hud,
            hide_hud,
            get_hud_shortcut_config,
            list_assets,
            get_model_status,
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
            get_projector_status,
            get_folder_sources
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
