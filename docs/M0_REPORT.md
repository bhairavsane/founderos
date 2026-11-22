# Milestone 0 Report: Baseline Measurements & Spikes

> **Status**: In Progress  
> **Environment**: Windows 11 x86_64, Rust 1.83+ (x86_64-pc-windows-gnu), Node v24.16.0, Tauri v2  
> **Source of Truth**: `docs/PLAN_V2.md`

---

## 1. T0.1 Search Latency Harness (Engine Timings)

### Benchmark Methodology
- **Test file**: `crates/pipeline/tests/search_latency_harness.rs`
- **Re-run command**: `cargo test -p founderos-pipeline --test search_latency_harness -- --nocapture`
- **Iterations**: 50 query iterations across 5 representative query patterns on synthetic corpus with realistic text and 768-dimensional unit vectors.
- **Corpus sizes**: 1,000 items and 10,000 items.

### Measured Latency Table (Engine Latency)

| Corpus Size | Search Mode | p50 Latency (ms) | p95 Latency (ms) | Notes |
| :--- | :--- | :--- | :--- | :--- |
| **1,000 items** | Lexical (SQLite FTS5) | 2.77 ms | 3.57 ms | Sub-5ms lexical matching |
| **1,000 items** | Semantic (768-d Vector Cosine) | 11.32 ms | 12.43 ms | Linear in-memory scan (CPU) |
| **1,000 items** | Fused (Hybrid RRF) | 16.46 ms | 20.45 ms | Combined FTS5 + Vector + RRF ranking |
| **10,000 items** | Lexical (SQLite FTS5) | 24.78 ms | 27.65 ms | Scales logarithmically with BM25 |
| **10,000 items** | Semantic (768-d Vector Cosine) | 119.75 ms | 135.91 ms | In-memory CPU cosine distance across 10k records |
| **10,000 items** | Fused (Hybrid RRF) | 152.46 ms | 168.24 ms | Meets initial <200ms target for 10k vectors |

### Key Observations & Gate Calibration
1. Lexical search is consistently fast ($\le 30$ms even at 10k items).
2. The search rendering decision in Plan v2 Section 5 (*"If both lexical and semantic results are ready within 80-100ms, show the fused list; otherwise show lexical first"*) is strongly supported by these numbers:
   - At 1k items, fused search takes $\sim 16$ms (well within the 80ms first-paint budget).
   - At 10k items, lexical finishes in $\sim 25$ms (giving immediate instant feedback), while semantic arrives at $\sim 120-150$ms to fuse without stalling the UI.
3. **Proposed Engine Latency Gate**:
   - 1k items: Lexical p95 $\le 10$ms, Fused p95 $\le 30$ms.
   - 10k items: Lexical p95 $\le 50$ms, Fused p95 $\le 200$ms.
