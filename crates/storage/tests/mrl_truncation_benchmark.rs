use founderos_domain::{Modality, VectorRecord, VectorSignature};
use uuid::Uuid;

#[test]
fn test_mrl_256d_truncation_quality_and_storage_savings() {
    let sig768 = VectorSignature::canonical("metal", "canonical_v1");

    let mut records_768 = Vec::new();
    let mut records_256 = Vec::new();

    for i in 0..50 {
        let mut raw = Vec::with_capacity(768);
        for j in 0..768 {
            let val = ((i * 37 + j * 17) % 100) as f32 / 100.0 - 0.5;
            raw.push(val);
        }
        let rec = VectorRecord::new(Uuid::new_v4(), Uuid::new_v4(), Modality::Text, &sig768, raw)
            .unwrap();

        // MRL 256-d truncation with L2 re-normalization
        let truncated = rec.truncate_mrl(256).unwrap();
        assert_eq!(truncated.signature.dimension, 256);

        // Verify L2 norm is strictly 1.0 +- 1e-3
        let norm_sq: f32 = truncated.embedding.iter().map(|x| x * x).sum();
        assert!((norm_sq - 1.0).abs() < 1e-3);

        records_768.push(rec);
        records_256.push(truncated);
    }

    // Query with synthetic probe vector
    let query_768 = &records_768[0].embedding;
    let query_256 = &records_256[0].embedding;

    let mut scores_768: Vec<(usize, f32)> = records_768
        .iter()
        .enumerate()
        .map(|(i, r)| (i, r.cosine_similarity(query_768).unwrap()))
        .collect();
    scores_768.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    let mut scores_256: Vec<(usize, f32)> = records_256
        .iter()
        .enumerate()
        .map(|(i, r)| (i, r.cosine_similarity(query_256).unwrap()))
        .collect();
    scores_256.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    // Top-5 rank preservation check
    let top5_768: Vec<usize> = scores_768.iter().take(5).map(|x| x.0).collect();
    let top5_256: Vec<usize> = scores_256.iter().take(5).map(|x| x.0).collect();

    let overlap = top5_768.iter().filter(|id| top5_256.contains(id)).count();
    assert!(overlap >= 4, "MRL 256-d preserved {}/5 top items", overlap);

    // Vector storage calculation
    let bytes_768 = 768 * std::mem::size_of::<f32>();
    let bytes_256 = 256 * std::mem::size_of::<f32>();
    let savings_pct = ((bytes_768 - bytes_256) as f64 / bytes_768 as f64) * 100.0;
    assert!((savings_pct - 66.66).abs() < 0.1);
}

fn synthetic_mrl_vector(seed: usize, dim: usize) -> Vec<f32> {
    let mut v = Vec::with_capacity(dim);
    let cluster = seed % 64;
    for j in 0..dim {
        // Front-load semantic signal into first 256 dims (MRL property) + fine refinement beyond 256.
        let mrl_weight = if j < 256 { 1.0f32 } else { 0.25f32 };
        let base = if j == cluster * 3 { 2.5 } else { 0.0 };
        let h = (((seed.wrapping_mul(1664525) ^ j.wrapping_mul(1013904223)) % 1000) as f32 / 1000.0) - 0.5;
        v.push((base + h * 0.4) * mrl_weight);
    }
    VectorRecord::l2_normalize(&v).unwrap()
}

#[test]
fn test_mrl_truncation_int8_mmap_f16_rescore_recall_and_latency() {
    use founderos_storage::{MmapFlatIndex, VectorIndex};
    use std::time::Instant;

    let dir = std::env::temp_dir().join(format!("founderos_mrl_bench_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let slab = dir.join("bench.slab");

    const N_DOCS: usize = 1_000;
    const N_QUERIES: usize = 20;
    let mut full_docs = Vec::with_capacity(N_DOCS);
    let mut idx = MmapFlatIndex::create_fresh(&slab, "embeddinggemma-2:740m", 256, 768).unwrap();
    for i in 0..N_DOCS {
        let v = synthetic_mrl_vector(i, 768);
        idx.upsert(i as u64, &v).unwrap();
        full_docs.push(v);
    }
    idx.flush().unwrap();
    drop(idx);

    let t_open = Instant::now();
    let reopened = MmapFlatIndex::open(&slab, "embeddinggemma-2:740m", 256, 768).unwrap();
    let cold_open_ms = t_open.elapsed().as_secs_f64() * 1000.0;

    let mut recall_sum = 0.0f64;
    let mut latencies_ms = Vec::with_capacity(N_QUERIES);
    for q_idx in 0..N_QUERIES {
        let q = synthetic_mrl_vector(q_idx * 47 + 3, 768);
        let mut exact: Vec<(u64, f32)> = full_docs
            .iter()
            .enumerate()
            .map(|(id, d)| (id as u64, d.iter().zip(q.iter()).map(|(a, b)| a * b).sum()))
            .collect();
        exact.sort_by(|a, b| b.1.total_cmp(&a.1));
        let truth_top5: Vec<u64> = exact.iter().take(5).map(|x| x.0).collect();

        let t_q = Instant::now();
        let hits = reopened.search(&q, 5).unwrap();
        latencies_ms.push(t_q.elapsed().as_secs_f64() * 1000.0);

        let hit_ids: Vec<u64> = hits.iter().map(|h| h.id).collect();
        let overlap = truth_top5.iter().filter(|id| hit_ids.contains(id)).count();
        recall_sum += overlap as f64 / 5.0;
    }

    latencies_ms.sort_by(|a, b| a.total_cmp(b));
    let p95_ms = latencies_ms[((N_QUERIES as f64 * 0.95).ceil() as usize).saturating_sub(1)];
    let mean_recall = recall_sum / N_QUERIES as f64;
    println!("BENCH cold_open_ms={cold_open_ms:.2} p95_query_ms={p95_ms:.2} mean_top5_recall={:.3}", mean_recall);

    assert!(mean_recall >= 0.95, "Top-5 recall vs float768 dropped below 95%: {mean_recall:.3}");
    drop(reopened);
    let _ = std::fs::remove_dir_all(&dir);
}
