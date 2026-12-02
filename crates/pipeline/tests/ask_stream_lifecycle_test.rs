use founderos_domain::{AskStreamEvent, VectorSignature};
use founderos_pipeline::{HybridRetriever, IngestionPipeline, RAGService};
use founderos_runtime::DeterministicSidecarProvider;
use founderos_storage::{InMemoryVectorStore, SqliteStorage};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[tokio::test]
async fn test_ask_stream_event_order_and_cancellation() {
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let storage = SqliteStorage::open_in_memory().unwrap();
    let vector_repo = Arc::new(InMemoryVectorStore::new(sig));
    let provider = Arc::new(DeterministicSidecarProvider::new("cpu"));

    let pipeline = IngestionPipeline::new(storage.clone(), vector_repo.clone(), provider.clone());

    pipeline
        .ingest_text_document(
            "/workspace/tacitly/arch.md".to_string(),
            "arch.md".to_string(),
            "Tacitly local memory architecture uses SQLite FTS5 and vector index.",
        )
        .await
        .unwrap();

    let retriever = Arc::new(HybridRetriever::new(storage, vector_repo, provider));
    let rag = RAGService::new(retriever);

    // 1. Test full stream event ordering: Sources -> Tokens -> Done
    let mut events = Vec::new();
    let cancel_flag = Arc::new(AtomicBool::new(false));

    rag.ask_stream("tell me about tacitly", cancel_flag, |event| {
        events.push(event);
        Ok(())
    })
    .await
    .unwrap();

    assert!(!events.is_empty(), "Should receive stream events");

    // Event 0 must be Sources
    match &events[0] {
        AskStreamEvent::Sources { chunks } => {
            assert!(
                !chunks.is_empty(),
                "Should have retrieved at least 1 source chunk"
            );
            assert_eq!(chunks[0].display_name, "arch.md");
        }
        other => panic!("Expected first event to be Sources, got {:?}", other),
    }

    // Event 1 must report explicit fallback/model status instead of silent hiding
    match &events[1] {
        AskStreamEvent::Status { model, used_fallback, warning } => {
            assert!(!model.is_empty());
            assert!(*used_fallback);
            assert!(warning.is_some());
        }
        other => panic!("Expected second event to be Status, got {:?}", other),
    }

    // Intermediate events must be Tokens
    let token_count = events[1..events.len() - 1]
        .iter()
        .filter(|e| matches!(e, AskStreamEvent::Token { .. }))
        .count();
    assert!(token_count > 0, "Should receive token events");

    // Last event must be Done { cancelled: false }
    match events.last().unwrap() {
        AskStreamEvent::Done { cancelled } => assert!(!cancelled),
        other => panic!("Expected final event to be Done, got {:?}", other),
    }

    // 2. Test cancellation stops tokens and emits Done { cancelled: true }
    let cancel_flag_2 = Arc::new(AtomicBool::new(false));
    let flag_clone = cancel_flag_2.clone();
    let mut cancel_events = Vec::new();
    let mut seen_first_token = false;

    rag.ask_stream("tell me about tacitly", cancel_flag_2, |event| {
        if matches!(event, AskStreamEvent::Token { .. }) && !seen_first_token {
            seen_first_token = true;
            flag_clone.store(true, Ordering::SeqCst);
        }
        cancel_events.push(event);
        Ok(())
    })
    .await
    .unwrap();

    assert!(
        seen_first_token,
        "Should have received at least one token before cancellation"
    );
    match cancel_events.last().unwrap() {
        AskStreamEvent::Done { cancelled } => {
            assert!(cancelled, "Final event must report cancelled: true")
        }
        other => panic!("Expected Done {{ cancelled: true }}, got {:?}", other),
    }
}
