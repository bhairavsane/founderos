use async_trait::async_trait;
use founderos_domain::{MatchType, Modality, VectorSignature};
use founderos_pipeline::{FileScanner, HybridRetriever, IndexingQueue, IngestionPipeline, SemanticOutcome};
use founderos_runtime::{
    DeterministicSidecarProvider, HealthStatus, HybridInferenceProvider, InferenceProvider,
    RuntimeError, TaskType,
};
use founderos_storage::{InMemoryVectorStore, MmapVectorStore, SqliteStorage};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc;

struct DelayedProvider {
    inner: DeterministicSidecarProvider,
    delay_ms: AtomicU64,
    online: AtomicBool,
}

impl DelayedProvider {
    fn new(delay_ms: u64, online: bool) -> Self {
        Self {
            inner: DeterministicSidecarProvider::new("cpu"),
            delay_ms: AtomicU64::new(delay_ms),
            online: AtomicBool::new(online),
        }
    }
}

#[async_trait]
impl InferenceProvider for DelayedProvider {
    async fn embed(&self, input: &[u8], _modality: Modality, _task: TaskType) -> Result<Vec<f32>, RuntimeError> {
        let d = self.delay_ms.load(Ordering::Relaxed);
        if d > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(d)).await;
        }
        if !self.online.load(Ordering::SeqCst) {
            return Err(RuntimeError::OllamaConnection("Simulated offline Ollama".into()));
        }
        let text = String::from_utf8_lossy(input).to_ascii_lowercase();
        let mut vec = vec![0.0f32; 768];
        if text.contains("reserve") || text.contains("quarterly") || text.contains("buffer") {
            vec[0] = 1.0;
        } else {
            vec[1] = 1.0;
        }
        Ok(vec)
    }

    fn capabilities(&self) -> Vec<Modality> {
        self.inner.capabilities()
    }
    async fn health(&self) -> Result<HealthStatus, RuntimeError> {
        self.inner.health().await
    }
    fn identity(&self) -> VectorSignature {
        self.inner.identity()
    }
}

#[tokio::test]
async fn two_phase_search_phase1_emits_before_phase2_and_includes_pending_embed() {
    let dir = std::env::temp_dir().join(format!("founderos_tp1_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let db_path = dir.join("test.db");
    let slab_path = dir.join("vectors.slab");
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let storage = SqliteStorage::open(db_path.to_str().unwrap()).unwrap();

    let mmap_repo = Arc::new(MmapVectorStore::new(slab_path.clone(), sig.clone()));
    let offline_p = Arc::new(HybridInferenceProvider::new("cpu", "http://127.0.0.1:9", "founderos-embed"));
    let pipe_off = IngestionPipeline::new(storage.clone(), mmap_repo.clone(), offline_p);

    std::fs::write(dir.join("pending_note.txt"), "Runbook treasury quorum approval rule.").unwrap();
    let scanned = FileScanner::default().scan_directory(&dir).unwrap();
    let q_off = IndexingQueue::new(Arc::new(pipe_off));
    let _ = q_off.process_batch(scanned, None, "p1-offline".into()).await.unwrap();
    assert_eq!(storage.count_pending_embed_chunks().unwrap(), 1);

    let slow_provider = Arc::new(DelayedProvider::new(150, true));
    let pipe_on = IngestionPipeline::new(storage.clone(), mmap_repo.clone(), slow_provider.clone());
    pipe_on
        .ingest_text_document(
            dir.join("budget.txt").to_string_lossy().into(),
            "budget.txt".into(),
            "Monthly liquidity runway and cash buffer target.",
        )
        .await
        .unwrap();

    mmap_repo.init_from_storage(&storage).unwrap();
    let retriever = Arc::new(HybridRetriever::new(storage, mmap_repo, slow_provider));

    let (tx, mut rx) = mpsc::unbounded_channel();
    let p1 = retriever.search_lexical_fast("quorum", 10).await.unwrap();
    assert_eq!(p1.len(), 1, "pending_embed row must appear in Phase 1");
    assert_eq!(p1[0].match_type, MatchType::LexicalFts);
    tx.send(("phase1", p1.len())).unwrap();

    // Query with zero lexical overlap against budget.txt to prove semantic MmapFlatIndex lookup.
    let sem = retriever.search_semantic("quarterly reserve", 10).await.unwrap();
    match sem {
        SemanticOutcome::Hits(hits) => {
            assert!(!hits.is_empty(), "MmapFlatIndex VectorIndex::search must return semantic hit");
            assert_eq!(hits[0].file_name, "budget.txt");
            assert_eq!(hits[0].match_type, MatchType::VectorSemantic);
            tx.send(("phase2", hits.len())).unwrap();
        }
        SemanticOutcome::Offline { reason } => panic!("expected online hits, got offline: {reason}"),
    }

    assert_eq!(rx.recv().await.unwrap().0, "phase1");
    assert_eq!(rx.recv().await.unwrap().0, "phase2");
    drop(retriever);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn two_phase_search_newer_request_cancels_stale_phase2_task() {
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let storage = SqliteStorage::open_in_memory().unwrap();
    let vector_repo = Arc::new(InMemoryVectorStore::new(sig));
    let fast_in = Arc::new(DelayedProvider::new(0, true));
    let pipe = IngestionPipeline::new(storage.clone(), vector_repo.clone(), fast_in);
    pipe.ingest_text_document("/doc.txt".into(), "doc.txt".into(), "Founders equity vesting cliff schedule.")
        .await
        .unwrap();

    let slow_provider = Arc::new(DelayedProvider::new(250, true));
    let retriever = Arc::new(HybridRetriever::new(storage, vector_repo, slow_provider));

    let latest_id = Arc::new(AtomicU64::new(1));
    let (tx, mut rx) = mpsc::unbounded_channel::<(u64, &'static str)>();

    let r1 = retriever.clone();
    let l1 = latest_id.clone();
    let tx1 = tx.clone();
    let h1 = tokio::spawn(async move {
        if l1.load(Ordering::SeqCst) == 1 {
            let _ = r1.search_lexical_fast("vesting", 10).await;
            let _ = tx1.send((1, "phase1"));
        }
        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
        if l1.load(Ordering::SeqCst) != 1 { return; }
        let _ = r1.search_semantic("vesting", 10).await;
        if l1.load(Ordering::SeqCst) == 1 {
            let _ = tx1.send((1, "phase2"));
        }
    });

    tokio::time::sleep(std::time::Duration::from_millis(30)).await;
    latest_id.store(2, Ordering::SeqCst);
    h1.abort();

    let r2 = retriever.clone();
    let l2 = latest_id.clone();
    let tx2 = tx.clone();
    let h2 = tokio::spawn(async move {
        let _ = r2.search_lexical_fast("schedule", 10).await;
        let _ = tx2.send((2, "phase1"));
        let _ = r2.search_semantic("schedule", 10).await;
        if l2.load(Ordering::SeqCst) == 2 {
            let _ = tx2.send((2, "phase2"));
        }
    });
    let _ = h2.await;
    drop(tx);

    let mut events = Vec::new();
    while let Some(ev) = rx.recv().await {
        events.push(ev);
    }
    assert!(!events.contains(&(1, "phase2")), "stale request 1 phase2 must never emit");
    assert!(events.contains(&(2, "phase2")), "latest request 2 phase2 must emit");
}

#[tokio::test]
async fn two_phase_search_offline_ollama_returns_phase1_and_semantic_offline() {
    let storage = SqliteStorage::open_in_memory().unwrap();
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let vector_repo = Arc::new(InMemoryVectorStore::new(sig));
    let provider = Arc::new(HybridInferenceProvider::new("cpu", "http://127.0.0.1:9", "founderos-embed"));

    let pipe = IngestionPipeline::new(storage.clone(), vector_repo.clone(), provider.clone());
    let tmp = std::env::temp_dir().join(format!("founderos_tp_off_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(tmp.join("investor_update.md"), "Monthly burn rate and runway milestone update.").unwrap();
    let scanned = FileScanner::default().scan_directory(&tmp).unwrap();
    let queue = IndexingQueue::new(Arc::new(pipe));
    let _ = queue.process_batch(scanned, None, "p1-off2".into()).await.unwrap();

    let retriever = HybridRetriever::new(storage, vector_repo, provider);
    let p1 = retriever.search_lexical_fast("runway", 10).await.unwrap();
    assert_eq!(p1.len(), 1);
    assert_eq!(p1[0].file_name, "investor_update.md");

    let sem = retriever.search_semantic("runway", 10).await.unwrap();
    assert!(matches!(sem, SemanticOutcome::Offline { .. }), "expected SemanticOutcome::Offline");
    let _ = std::fs::remove_dir_all(&tmp);
}
