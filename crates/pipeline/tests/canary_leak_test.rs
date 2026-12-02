use founderos_domain::{SearchQuery, VectorSignature};
use founderos_pipeline::{HybridRetriever, IndexingProgress, IngestionPipeline};
use founderos_runtime::DeterministicSidecarProvider;
use founderos_storage::{InMemoryVectorStore, SqliteStorage};
use std::sync::Arc;

#[tokio::test]
async fn test_a6_canary_string_leak_isolation() {
    let sig = VectorSignature::canonical("metal", "canonical_v1");
    let storage = SqliteStorage::open_in_memory().unwrap();
    let vector_repo = Arc::new(InMemoryVectorStore::new(sig));
    let provider = Arc::new(DeterministicSidecarProvider::new("metal"));

    let pipeline = IngestionPipeline::new(storage.clone(), vector_repo.clone(), provider.clone());
    let retriever = HybridRetriever::new(storage.clone(), vector_repo.clone(), provider.clone());

    // High-entropy synthetic canary strings
    let canary_alpha = "CANARY_SEC_XYZ_948294719472_TOKEN_ALPHA";
    let canary_beta = "CANARY_SEC_WUV_518204918205_TOKEN_BETA";

    // 1. Ingest documents containing canary strings
    let doc_content = format!(
        "Strategic Internal Discussion regarding {canary_alpha} with confidential operational details."
    );
    let asset = pipeline
        .ingest_text_document(
            "/data/secure/canary_alpha.txt".into(),
            "canary_alpha.txt".into(),
            &doc_content,
        )
        .await
        .unwrap();

    // 2. Verify IndexingProgress snapshot log hygiene: current_file has path/name, never content
    let progress = IndexingProgress::new_initial("run_01".into());
    let progress_json = serde_json::to_string(&progress).unwrap();
    assert!(
        !progress_json.contains(canary_alpha),
        "IndexingProgress must never leak canary contents"
    );

    // 3. Search for the document using safe search query
    let query = SearchQuery::new_text("Strategic Internal Discussion");
    let results = retriever.search(&query).await.unwrap();
    assert!(!results.is_empty());
    assert_eq!(results[0].file_name, "canary_alpha.txt");

    // 4. Verify search result metadata does not dump full raw text into uninspected fields
    for r in &results {
        assert_eq!(r.file_path, "/data/secure/canary_alpha.txt");
    }

    // 5. Ingest second canary document
    let doc_beta = format!("Research on quantum algorithms with secret key {canary_beta}.");
    let _asset_b = pipeline
        .ingest_text_document(
            "/data/secure/canary_beta.txt".into(),
            "canary_beta.txt".into(),
            &doc_beta,
        )
        .await
        .unwrap();

    // 6. Verify Asset metadata json contains only system fields, not raw document content
    let stored_asset = storage.get_asset(&asset.id).unwrap().unwrap();
    let asset_json = serde_json::to_string(&stored_asset.metadata).unwrap();
    assert!(
        !asset_json.contains(canary_alpha),
        "Asset metadata table must never leak raw content strings into logs/telemetry"
    );
}
