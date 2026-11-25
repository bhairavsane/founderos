use founderos_domain::{SearchQuery, VectorSignature};
use founderos_pipeline::{HybridRetriever, IngestionPipeline};
use founderos_runtime::DeterministicSidecarProvider;
use founderos_storage::{InMemoryVectorStore, SqliteStorage, VectorRepository};
use std::sync::Arc;

#[tokio::test]
async fn test_a7_deletion_integrity_and_anti_ghost_retrieval() {
    let sig = VectorSignature::canonical("metal", "canonical_v1");
    let storage = SqliteStorage::open_in_memory().unwrap();
    let vector_repo = Arc::new(InMemoryVectorStore::new(sig));
    let provider = Arc::new(DeterministicSidecarProvider::new("metal"));

    let pipeline = IngestionPipeline::new(storage.clone(), vector_repo.clone(), provider.clone());
    let retriever = HybridRetriever::new(storage.clone(), vector_repo.clone(), provider.clone());

    // 1. Ingest Asset A (Target to be deleted) and Asset B (Keeper)
    let asset_a = pipeline
        .ingest_text_document(
            "/data/contracts/merger_agreement_alpha.txt".into(),
            "merger_agreement_alpha.txt".into(),
            "Confidential Merger Term Sheet 94819 Alpha Acquisition Details.",
        )
        .await
        .unwrap();

    let _asset_b = pipeline
        .ingest_text_document(
            "/data/contracts/operating_agreement_beta.txt".into(),
            "operating_agreement_beta.txt".into(),
            "Standard Operating Agreement Beta Guidelines for Governance.",
        )
        .await
        .unwrap();

    assert_eq!(vector_repo.count().await.unwrap(), 2);

    // 2. Query Asset A prior to deletion
    let query_a = SearchQuery::new_text("Merger Term Sheet Alpha Acquisition");
    let results_before = retriever.search(&query_a).await.unwrap();
    assert!(!results_before.is_empty());
    assert_eq!(results_before[0].file_name, "merger_agreement_alpha.txt");

    // 3. Perform Hard Deletion on Asset A
    pipeline.delete_asset(&asset_a.id).await.unwrap();

    // 4. Verify Zero Ghost Retrieval for Asset A
    let results_after = retriever.search(&query_a).await.unwrap();
    let contains_deleted = results_after
        .iter()
        .any(|r| r.file_name == "merger_agreement_alpha.txt");
    assert!(
        !contains_deleted,
        "Deleted asset must never appear in search results"
    );

    // 5. Verify Database and Vector Index Erasure
    assert_eq!(
        vector_repo.count().await.unwrap(),
        1,
        "Vector repository must decrement"
    );
    assert!(storage.get_asset(&asset_a.id).unwrap().is_none());
    assert!(storage
        .list_chunks_for_asset(asset_a.id)
        .unwrap()
        .is_empty());

    // 6. Verify Asset B is completely unaffected
    let query_b = SearchQuery::new_text("Operating Agreement Beta Governance");
    let results_b = retriever.search(&query_b).await.unwrap();
    assert!(!results_b.is_empty());
    assert_eq!(results_b[0].file_name, "operating_agreement_beta.txt");
}
