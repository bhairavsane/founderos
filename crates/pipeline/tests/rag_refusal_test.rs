use async_trait::async_trait;
use founderos_domain::{AskStreamEvent, Citation, VectorSignature};
use founderos_pipeline::{DocumentParser, HybridRetriever, IngestionPipeline, RAGService};
use founderos_runtime::{ChatAdapter, DeterministicSidecarProvider, RuntimeError};
use founderos_storage::{InMemoryVectorStore, SqliteStorage};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

struct RefusalMockChatAdapter;

#[async_trait]
impl ChatAdapter for RefusalMockChatAdapter {
    async fn generate_answer(
        &self, _model: &str, _query: &str, _context: &[String], _imgs: &[Vec<u8>], _cites: &[Citation],
    ) -> Result<String, RuntimeError> {
        Ok("I could not find enough detail in these files to answer completely [1].".into())
    }
    fn is_model_multimodal(&self, _model: &str) -> bool { false }
}

#[tokio::test]
async fn llm_refusal_emits_zero_sources_and_non_paginated_files_omit_page_number() {
    let dir = std::env::temp_dir().join(format!("founderos_w2_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let ts_path = dir.join("worker.ts");
    std::fs::write(&ts_path, "export function runWorker() {\n  return 42;\n}\n").unwrap();
    let parsed_ts = DocumentParser.parse_file(&ts_path).unwrap();
    assert_eq!(parsed_ts.pages[0].page_number, None);

    let dump_path = dir.join("kautilai_db_backup_20261101.sql");
    std::fs::write(&dump_path, "-- PostgreSQL database dump\nINSERT INTO users VALUES (1);\n").unwrap();
    assert!(founderos_pipeline::is_sql_dump_or_backup(&dump_path));

    let mig_path = dir.join("001_schema.sql");
    std::fs::write(&mig_path, "CREATE TABLE users (id INTEGER PRIMARY KEY);").unwrap();
    assert!(!founderos_pipeline::is_sql_dump_or_backup(&mig_path));

    let storage = SqliteStorage::open_in_memory().unwrap();
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let vecs = Arc::new(InMemoryVectorStore::new(sig));
    let provider = Arc::new(DeterministicSidecarProvider::new("cpu"));
    let pipe = IngestionPipeline::new(storage.clone(), vecs.clone(), provider.clone());
    pipe.ingest_document_asset(ts_path.to_string_lossy().into(), "text/plain".into(), &parsed_ts).await.unwrap();

    let retriever = Arc::new(HybridRetriever::new(storage, vecs, provider));
    let rag = RAGService::with_chat_adapter(retriever, Arc::new(RefusalMockChatAdapter));
    let mut events = Vec::new();
    rag.ask_stream("runWorker export worker", Arc::new(AtomicBool::new(false)), |ev| {
        events.push(ev);
        Ok(())
    }).await.unwrap();

    let final_sources_empty = events
        .iter()
        .rev()
        .find_map(|e| match e {
            AskStreamEvent::Sources { chunks } => Some(chunks.is_empty()),
            _ => None,
        })
        .unwrap_or(true);
    assert!(final_sources_empty, "Refusal must never leave rendered sources");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn purge_sql_dump_assets_cleans_indexed_backups() {
    let storage = SqliteStorage::open_in_memory().unwrap();
    let mut a = founderos_domain::Asset::new("/tmp/prod_backup.sql".into(), "prod_backup.sql".into(), "text/plain".into(), 100, "h".into());
    a.mark_indexed();
    let c = founderos_domain::Chunk::new_text(a.id, 0, "INSERT INTO users VALUES (1);".into(), None);
    let chunk_id = c.id;
    storage.save_asset_bundle(&a, &[c], &[]).unwrap();
    let purged = storage.purge_sql_dump_assets().unwrap();
    assert_eq!(purged, vec![chunk_id]);
    assert!(storage.get_asset(&a.id).unwrap().is_none());
}
