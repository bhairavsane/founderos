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

---

## 2. T0.2 IPC Telemetry Throughput Spike

### Benchmark Methodology
- **Rust test**: `crates/pipeline/tests/ipc_throughput_spike.rs` (`cargo test -p founderos-pipeline --test ipc_throughput_spike -- --nocapture`)
- **Node / Webview test**: `apps/desktop/scripts/measure_frame_time.js` (`node apps/desktop/scripts/measure_frame_time.js`)
- Tested emission rates: 1 Hz, 10 Hz, 15 Hz, 60 Hz emitting full `IndexingProgress` JSON snapshots over Tokio watch channel and JS event loop dispatch.

### Measured Throughput Table

| Rate (Hz) | Wire Data (KB/s) | Rust Avg Serialization (µs) | JS Event Loop Lag (ms) | JS Parse/Update (µs) | Verdict |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **1 Hz** | 0.22 KB/s | 88.80 µs | 13.32 ms | 17.9 µs | Too sluggish; progress bar feels jerky / frozen |
| **10 Hz** | 2.21 KB/s | 39.56 µs | 5.01 ms | 19.2 µs | **Recommended**: Smooth 100ms updates, negligible CPU overhead |
| **15 Hz** | 3.33 KB/s | 27.79 µs | 2.71 ms | 19.5 µs | Excellent responsiveness; acceptable upper ceiling |
| **60 Hz** | 13.39 KB/s | 31.31 µs | 3.42 ms | 24.2 µs | Floods IPC bridge, introduces timer jitter, unnecessary |

### Decision for Milestone 1
- **Adopt 10 Hz (interval 100ms) with burst throttling**:
  - The producer emits at most once every 100ms (10 Hz) using `tokio::sync::watch`.
  - Terminal states (`Completed`, `Failed`, `Cancelled`) bypass the throttle and emit immediately.
  - Paired with CSS `transition: width 100ms ease-out` on the frontend, this provides a completely smooth 60fps visual experience while using less than 2.5 KB/s of IPC bandwidth.
