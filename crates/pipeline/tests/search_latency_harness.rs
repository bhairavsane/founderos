use founderos_domain::{
    Asset, AssetStatus, Chunk, Modality, SearchQuery, VectorRecord, VectorSignature,
};
use founderos_pipeline::HybridRetriever;
use founderos_runtime::DeterministicSidecarProvider;
use founderos_storage::{InMemoryVectorStore, SqliteStorage, VectorRepository};
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

struct BenchmarkResults {
    lexical_p50_ms: f64,
    lexical_p95_ms: f64,
    semantic_p50_ms: f64,
    semantic_p95_ms: f64,
    fused_p50_ms: f64,
    fused_p95_ms: f64,
}

fn percentile(mut latencies: Vec<f64>, pct: f64) -> f64 {
    latencies.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if latencies.is_empty() {
        return 0.0;
    }
    let idx = ((latencies.len() as f64) * pct).floor() as usize;
    latencies[idx.min(latencies.len() - 1)]
}

fn populate_corpus(
    storage: &SqliteStorage,
    vector_records: &mut Vec<VectorRecord>,
    sig: &VectorSignature,
    count: usize,
) {
    let now = chrono::Utc::now();
    let mut rng: u64 = 42;
    for i in 0..count {
        let asset_id = Uuid::new_v4();
        let chunk_id = Uuid::new_v4();
        let name = format!("document_{i}.txt");
        let path = format!("/corpus/docs/{name}");
        let text = format!("Financial and strategic quarterly update {i} detailing operations and revenue targets.");

        let asset = Asset {
            id: asset_id,
            file_path: path.clone(),
            file_name: name,
            mime_type: "text/plain".to_string(),
            file_size: text.len() as u64,
            sha256: format!("sha256_{i}"),
            created_at: now,
            modified_at: now,
            indexed_at: Some(now),
            status: AssetStatus::Indexed,
            metadata: serde_json::json!({ "index": i }),
        };
        storage.insert_asset(&asset).unwrap();

        let chunk = Chunk {
            id: chunk_id,
            asset_id,
            chunk_index: 0,
            modality: Modality::Text,
            text_content: Some(text),
            page_number: Some(1),
            timestamp_start: None,
            timestamp_end: None,
            metadata: serde_json::json!({}),
        };
        storage.insert_chunk(&chunk).unwrap();

        // 768-d unit vector
        let mut emb = vec![0.0f32; 768];
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
        let dim_idx = (rng as usize) % 768;
        emb[dim_idx] = 1.0;

        vector_records
            .push(VectorRecord::new(chunk_id, asset_id, Modality::Text, sig, emb).unwrap());
    }
}

async fn run_benchmark(count: usize) -> BenchmarkResults {
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let storage = SqliteStorage::open_in_memory().unwrap();
    let mut records = Vec::with_capacity(count);
    populate_corpus(&storage, &mut records, &sig, count);

    let vector_repo = Arc::new(InMemoryVectorStore::with_records(sig, records));
    let provider = Arc::new(DeterministicSidecarProvider::new("cpu"));

    let retriever = HybridRetriever::new(storage.clone(), vector_repo.clone(), provider.clone());

    let queries = [
        "quarterly revenue targets",
        "operations update strategic",
        "financial revenue document",
        "budget allocation detail",
        "strategic quarterly operations",
    ];

    let mut lex_lats = Vec::new();
    let mut sem_lats = Vec::new();
    let mut fused_lats = Vec::new();

    // 50 iterations per mode
    for _ in 0..10 {
        for q in &queries {
            // Lexical benchmark
            let t0 = Instant::now();
            let _ = storage.search_fts(q, 20).unwrap();
            lex_lats.push(t0.elapsed().as_secs_f64() * 1000.0);

            // Semantic benchmark
            let dummy_vec = vec![1.0f32; 768];
            let t1 = Instant::now();
            let _ = vector_repo
                .search_vectors(&dummy_vec, Some(Modality::Text), 20)
                .await
                .unwrap();
            sem_lats.push(t1.elapsed().as_secs_f64() * 1000.0);

            // Fused benchmark
            let sq = SearchQuery::new_text(*q);
            let t2 = Instant::now();
            let _ = retriever.search(&sq).await.unwrap();
            fused_lats.push(t2.elapsed().as_secs_f64() * 1000.0);
        }
    }

    BenchmarkResults {
        lexical_p50_ms: percentile(lex_lats.clone(), 0.50),
        lexical_p95_ms: percentile(lex_lats, 0.95),
        semantic_p50_ms: percentile(sem_lats.clone(), 0.50),
        semantic_p95_ms: percentile(sem_lats, 0.95),
        fused_p50_ms: percentile(fused_lats.clone(), 0.50),
        fused_p95_ms: percentile(fused_lats, 0.95),
    }
}

#[tokio::test]
async fn test_search_latency_harness() {
    println!("\n=== RUNNING T0.1 SEARCH LATENCY HARNESS ===");
    let r_1k = run_benchmark(1_000).await;
    println!("--- 1k items ---");
    println!(
        "Lexical:  p50 = {:.2} ms | p95 = {:.2} ms",
        r_1k.lexical_p50_ms, r_1k.lexical_p95_ms
    );
    println!(
        "Semantic: p50 = {:.2} ms | p95 = {:.2} ms",
        r_1k.semantic_p50_ms, r_1k.semantic_p95_ms
    );
    println!(
        "Fused:    p50 = {:.2} ms | p95 = {:.2} ms",
        r_1k.fused_p50_ms, r_1k.fused_p95_ms
    );

    let r_10k = run_benchmark(10_000).await;
    println!("--- 10k items ---");
    println!(
        "Lexical:  p50 = {:.2} ms | p95 = {:.2} ms",
        r_10k.lexical_p50_ms, r_10k.lexical_p95_ms
    );
    println!(
        "Semantic: p50 = {:.2} ms | p95 = {:.2} ms",
        r_10k.semantic_p50_ms, r_10k.semantic_p95_ms
    );
    println!(
        "Fused:    p50 = {:.2} ms | p95 = {:.2} ms",
        r_10k.fused_p50_ms, r_10k.fused_p95_ms
    );

    assert!(r_1k.lexical_p50_ms < 50.0);
    assert!(r_1k.fused_p50_ms < 150.0);
    assert!(r_10k.fused_p50_ms < 250.0);
}
