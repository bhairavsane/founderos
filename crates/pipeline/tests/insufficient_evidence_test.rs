use founderos_domain::{AskStreamEvent, VectorSignature};
use founderos_pipeline::{HybridRetriever, RAGService};
use founderos_runtime::DeterministicSidecarProvider;
use founderos_storage::{InMemoryVectorStore, SqliteStorage};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

#[tokio::test]
async fn test_insufficient_evidence_returns_clear_message_and_zero_sources() {
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    // Empty storage: nothing indexed
    let storage = SqliteStorage::open_in_memory().unwrap();
    let vector_repo = Arc::new(InMemoryVectorStore::new(sig));
    let provider = Arc::new(DeterministicSidecarProvider::new("cpu"));

    let retriever = Arc::new(HybridRetriever::new(storage, vector_repo, provider));
    let rag = RAGService::new(retriever);

    let mut events = Vec::new();
    let cancel_flag = Arc::new(AtomicBool::new(false));

    rag.ask_stream(
        "what is the secret roadmap for 2030?",
        cancel_flag,
        |event| {
            events.push(event);
            Ok(())
        },
    )
    .await
    .unwrap();

    assert_eq!(events.len(), 3, "Expected Sources, Token, Done");

    // 1. Sources event must be empty
    match &events[0] {
        AskStreamEvent::Sources { chunks } => {
            assert!(
                chunks.is_empty(),
                "Chunks must be empty for unindexed query"
            );
        }
        other => panic!("Expected Sources, got {:?}", other),
    }

    // 2. Token must clearly communicate insufficient evidence
    match &events[1] {
        AskStreamEvent::Token { text } => {
            assert!(text.contains("No grounded evidence found in your indexed company records"));
            assert!(text.contains("what is the secret roadmap for 2030?"));
        }
        other => panic!("Expected Token, got {:?}", other),
    }

    // 3. Done must not be cancelled
    match &events[2] {
        AskStreamEvent::Done { cancelled } => assert!(!cancelled),
        other => panic!("Expected Done, got {:?}", other),
    }
}
