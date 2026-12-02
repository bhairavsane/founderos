use founderos_domain::{SearchQuery, VectorSignature};
use founderos_pipeline::{HybridRetriever, IngestionPipeline};
use founderos_runtime::DeterministicSidecarProvider;
use founderos_storage::{InMemoryVectorStore, SqliteStorage};
use std::sync::Arc;

#[tokio::test]
async fn test_fts_precision_rejects_irrelevant_schema_files() {
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let storage = SqliteStorage::open_in_memory().unwrap();
    let vector_repo = Arc::new(InMemoryVectorStore::new(sig));
    let provider = Arc::new(DeterministicSidecarProvider::new("cpu"));

    let pipeline = IngestionPipeline::new(storage.clone(), vector_repo.clone(), provider.clone());

    // 1. Ingest an irrelevant schema file that happens to contain "information"
    pipeline
        .ingest_text_document(
            "/workspace/desktop-schema.json".to_string(),
            "desktop-schema.json".to_string(),
            "Enables the remove_data_store command. JOIN information_schema.key_column_usage.",
        )
        .await
        .unwrap();

    // 2. Ingest the actual tacitly file
    pipeline
        .ingest_text_document(
            "/workspace/tacitly/notes.txt".to_string(),
            "notes.txt".to_string(),
            "Tacitly project documentation and local design architecture overview.",
        )
        .await
        .unwrap();

    let retriever = HybridRetriever::new(storage, vector_repo, provider);

    // Query with question words and "information"
    let query = SearchQuery::new_text("any information on tacitly app?");
    let results = retriever.search(&query).await.unwrap();

    assert!(!results.is_empty(), "Should find tacitly notes");
    assert_eq!(results[0].file_name, "notes.txt");
    assert!(
        !results.iter().any(|r| r.file_name == "desktop-schema.json"),
        "Irrelevant schema file containing only 'information' must not match"
    );
}

#[tokio::test]
async fn test_retriever_deduplicates_duplicate_file_paths() {
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let storage = SqliteStorage::open_in_memory().unwrap();
    let vector_repo = Arc::new(InMemoryVectorStore::new(sig));
    let provider = Arc::new(DeterministicSidecarProvider::new("cpu"));
    let pipeline = IngestionPipeline::new(storage.clone(), vector_repo.clone(), provider.clone());

    for _ in 0..3 {
        pipeline
            .ingest_text_document(
                "/workspace/docs/billing.md".to_string(),
                "billing.md".to_string(),
                "Billing retry webhooks and invoice ledger design.",
            )
            .await
            .unwrap();
    }

    let retriever = HybridRetriever::new(storage, vector_repo, provider);
    let results = retriever.search(&SearchQuery::new_text("billing webhooks")).await.unwrap();
    assert_eq!(results.len(), 1, "Duplicate file_path rows must deduplicate to 1 result");
}
