use founderos_storage::{
    build_seeded_slab_pair, current_rss_bytes, generate_mrl_vector, generate_query_vector,
    MmapFlatIndex, VectorIndex,
};
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::time::Instant;

const TOTAL_VECS: usize = 100_000;
const MRL_DIM: u16 = 256;
const FULL_DIM: u16 = 768;
const MODEL_ID: &str = "embeddinggemma-2:740m";
const N_QUERIES: usize = 200;
const RECALL_QUERIES: usize = 50;

#[derive(Copy, Clone, PartialEq)]
struct ExactCand {
    score: f32,
    id: u64,
}
impl Eq for ExactCand {}
impl Ord for ExactCand {
    fn cmp(&self, other: &Self) -> Ordering {
        other.score.total_cmp(&self.score).then_with(|| self.id.cmp(&other.id))
    }
}
impl PartialOrd for ExactCand {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn dot_f32(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

#[test]
#[ignore]
fn perf_regression_100k_vectors() {
    let dir = std::env::temp_dir().join(format!("founderos_100k_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let slab_path = dir.join("bench100k.slab");

    // 1. Build 100k int8 + f16 slab pair and drop build buffers before baseline RSS.
    build_seeded_slab_pair(&slab_path, MODEL_ID, MRL_DIM, FULL_DIM, TOTAL_VECS).unwrap();
    let queries: Vec<Vec<f32>> = (0..N_QUERIES as u64)
        .map(|i| generate_query_vector(i, FULL_DIM as usize, MRL_DIM as usize))
        .collect();
    let baseline_rss = current_rss_bytes().expect("RSS probe unavailable");

    // 2. Cold Open (<200ms).
    let t_open = Instant::now();
    let index = MmapFlatIndex::open(&slab_path, MODEL_ID, MRL_DIM, FULL_DIM).unwrap();
    let cold_open_ms = t_open.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(index.len(), TOTAL_VECS);

    // 3. 200 queries (<15ms P95).
    let mut latencies_ms = Vec::with_capacity(N_QUERIES);
    let mut recall_hits_ann: Vec<Vec<u64>> = Vec::with_capacity(RECALL_QUERIES);
    for (qi, q) in queries.iter().enumerate() {
        let tq = Instant::now();
        let hits = index.search(q, 10).unwrap();
        latencies_ms.push(tq.elapsed().as_secs_f64() * 1000.0);
        if qi < RECALL_QUERIES {
            recall_hits_ann.push(hits.iter().take(5).map(|h| h.id).collect());
        }
    }
    latencies_ms.sort_by(f64::total_cmp);
    let p50_ms = percentile(&latencies_ms, 0.50);
    let p95_ms = percentile(&latencies_ms, 0.95);
    let p99_ms = percentile(&latencies_ms, 0.99);

    // 4. RSS Ceiling (<64 MB delta proves ~154 MB f16 slab stays on disk).
    let post_rss = current_rss_bytes().expect("RSS probe unavailable");
    let rss_delta_mb = post_rss.saturating_sub(baseline_rss) as f64 / (1024.0 * 1024.0);
    let f16_bytes = std::fs::metadata(slab_path.with_extension("f16")).unwrap().len();
    assert!(f16_bytes > 150_000_000, "Expected >150MB f16 slab, got {f16_bytes}");

    // 5. Streaming brute-force top-5 recall over all 100k vectors (no 307 MB alloc).
    let mut heaps: Vec<BinaryHeap<ExactCand>> = vec![BinaryHeap::with_capacity(6); RECALL_QUERIES];
    for id in 0..TOTAL_VECS as u64 {
        let doc = generate_mrl_vector(id, FULL_DIM as usize, MRL_DIM as usize);
        for (qi, heap) in heaps.iter_mut().enumerate() {
            let s = dot_f32(&doc, &queries[qi]);
            heap.push(ExactCand { score: s, id });
            if heap.len() > 5 {
                heap.pop();
            }
        }
    }
    let mut matched = 0usize;
    for (qi, heap) in heaps.into_iter().enumerate() {
        let ann_top5 = &recall_hits_ann[qi];
        matched += heap.into_iter().filter(|c| ann_top5.contains(&c.id)).count();
    }
    let top5_recall = matched as f64 / (RECALL_QUERIES * 5) as f64;

    println!(
        "{{\"vectors\":{},\"cold_open_ms\":{:.2},\"p50_ms\":{:.2},\"p95_ms\":{:.2},\"p99_ms\":{:.2},\"rss_delta_mb\":{:.2},\"top5_recall\":{:.4}}}",
        TOTAL_VECS, cold_open_ms, p50_ms, p95_ms, p99_ms, rss_delta_mb, top5_recall
    );

    assert!(cold_open_ms < 200.0, "Cold open too slow: {cold_open_ms:.2}ms");
    assert!(p95_ms < 15.0, "P95 latency regressed: {p95_ms:.2}ms");
    assert!(rss_delta_mb < 64.0, "RSS delta exceeded 64 MB ceiling: {rss_delta_mb:.2} MB");
    assert!(top5_recall >= 0.95, "Top-5 recall below 0.95: {top5_recall:.4}");

    drop(index);
    let _ = std::fs::remove_dir_all(&dir);
}
