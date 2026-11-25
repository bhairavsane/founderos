# FounderOS: Benchmark and Verification Plan

## 1. Overview and Core Philosophy
This document establishes the empirical evaluation harness for FounderOS. FounderOS is a local, multimodal desktop search and grounded answer engine.

### Core Tenets
1. **Zero Measurement Fabrication**: Every metric must originate from real program execution. No mock latency numbers or fabricated quality metrics.
2. **Deterministic & Reproducible**: Tests are repeatable, version-pinned, and reproducible on standard developer hardware.
3. **Synthetic-Only Test Data**: All corpora and queries use synthetic fixtures. Real personal documents or proprietary strings are never committed or logged.
4. **Context & Log Hygiene**: Indexed document contents, raw tokens, and secret canary strings must never appear in application logs or traces.

---

## 2. Test Suite Specifications

### Suite A: Offline Operation and Privacy Assurance
- **A1: Offline Run**: Full indexing, hybrid retrieval, and grounded Q&A with network disconnected.
- **A2: Packet Capture**: Continuous network capture with per-process attribution (`founderos-tauri`, `msedgewebview2`, sidecars). Confirms 0 outbound packets during local operations.
- **A3: Firewall Block**: Host firewall rule blocking all egress for FounderOS processes. App functions 100% locally.
- **A4: Local Sidecar Safety**: Validates sidecars bind strictly to `127.0.0.1`, use ephemeral ports, require bearer tokens, and terminate cleanly on parent drop.
- **A5: Static Bundle & Dependency Scan**: Asserts zero analytics/telemetry SDKs (PostHog, Google Analytics, Segment, Sentry) and zero unauthorized external URLs.
- **A6: Canary-String Leak Test**: Ingests high-entropy synthetic tokens; runs queries; verifies zero leakage across logs, stderr, and temp files.
- **A7: Deterministic Deletion**: Deletes assets and verifies instant zero-ghost retrieval from SQLite FTS5 and vector indices.
- **A8: Download Integrity**: Validates SHA-256 verification and fail-closed behavior for model downloads over HTTPS.

### Suite B: Retrieval Quality (Held-Out Evaluation)
Evaluated across a 50-item multimodal corpus (20 text, 20 images, 5 audio recordings, 5 video recordings) with 10 held-out multimodal queries:
- **Metrics**: MRR, Recall@1, Recall@5, nDCG@5, mAP.
- **Uncertainty**: 95% bootstrap confidence intervals (1,000 resamples).

### Suite C: Latency and Scalability
- **Metrics**: Engine latency and end-to-end keystroke-to-paint latency.
- **Percentiles**: p50, p90, p95, p99 across 1k items and held-out multimodal corpus.

### Suite D: Ask / Grounded RAG Quality
- **Metrics**: Citation accuracy (100% valid indices), grounding rate, insufficient-evidence refusal rate, TTFT (time-to-first-token), streaming throughput (tok/s).

### Suite F: Resource Footprint
- **Metrics**: RAM RSS (idle vs indexing vs search vs RAG), peak CPU load, disk storage footprint ratio (index size vs raw corpus).

---

## 3. Human Operator & Competitor Protocol
Competitor comparisons (macOS Spotlight, Raycast, Windows Search, Copilot) are conducted exclusively by human operators using standardized instructions in `docs/OPERATOR_GUIDES.md`. Results are formatted using `docs/benchmarks/competitor_data_template.json` before inclusion in reports.
