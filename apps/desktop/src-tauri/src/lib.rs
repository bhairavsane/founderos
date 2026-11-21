pub mod commands;
pub mod dto;

use commands::*;
use founderos_domain::VectorSignature;
use founderos_pipeline::HybridRetriever;
use founderos_runtime::DeterministicSidecarProvider;
use founderos_storage::{InMemoryVectorStore, SqliteStorage};
use std::sync::Arc;

fn get_db_path() -> std::path::PathBuf {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".to_string());
    let dir = std::path::PathBuf::from(home).join(".founderos").join("data");
    std::fs::create_dir_all(&dir).unwrap_or_default();
    dir.join("founderos.db")
}

pub fn run() {
    let backend = if cfg!(target_os = "macos") { "metal" } else { "cpu" };
    let sig = VectorSignature::canonical(backend, "canonical_v1");
    let db_path = get_db_path();
    let storage = SqliteStorage::open(&db_path.to_string_lossy())
        .or_else(|_| SqliteStorage::open_in_memory())
        .expect("Failed to initialize SQLite");
    let vector_repo = Arc::new(InMemoryVectorStore::new(sig));
    let provider = Arc::new(DeterministicSidecarProvider::new(backend));
    let pipeline = Arc::new(founderos_pipeline::IngestionPipeline::new(
        storage.clone(),
        vector_repo.clone(),
        provider.clone(),
    ));
    let retriever = Arc::new(HybridRetriever::new(storage.clone(), vector_repo, provider));

    tauri::Builder::default()
        .manage(retriever)
        .manage(pipeline)
        .manage(storage)
        .invoke_handler(tauri::generate_handler![
            search,
            ask,
            list_assets,
            get_model_status,
            list_installed_models,
            download_model,
            import_model,
            open_source_file,
            index_directory
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
