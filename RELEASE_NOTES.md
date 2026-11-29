# FounderOS v0.1.0 Release Notes

## Overview
FounderOS v0.1.0 is a local-first, privacy-grounded intelligence layer and search assistant for founders, developers, and engineering teams. Powered by Rust, Tauri v2, and React, it unifies lightning-fast desktop search (`Alt+Space` HUD) with private, zero-hallucination conversational RAG over local documents, resumes, and codebases.

---

## Key Highlights & Performance Optimizations

### 1. Multi-Signal RAG Intelligence & Guardrails
- **Topic-Shift Guard**: Prevents query pollution across chat turns by selectively carrying conversation context only when explicit pronouns or continuation terms (`it`, `that`, `these`, `those`, etc.) are detected.
- **Full-Asset Multi-Chunk Context Hydration**: Hydrates multiple chunks (up to 820 characters) per matched document to ensure full technical context (headers, roles, projects, skills) is available to the model.
- **Candidate Content Fingerprinting & Deduplication**: Eliminates duplicate resumes uploaded with different random hash filenames by deduplicating on normalized content fingerprints and email addresses.
- **Deterministic Zero-Hallucination Prompts**: Sets model temperature to `0.0` with strict inline citation enforcement `[1]..[N]` and exact corpus counts derived directly from indexed storage metadata.
- **Noise & ICC Profile Stripping**: Removes raw PDF `/Info` dictionary timestamps, ReportLab artifacts, and ICC color profile metadata (`sRGB IEC61966-2.1`) to prevent hallucinated attribute extraction.

### 2. High-Performance Hybrid Search Engine
- **Sub-Millisecond Lexical & FTS5 Retrieval**: Bounded memory indexing and fast BM25 / RRF scoring.
- **Covering SQLite Indexes**: Added `idx_vectors_sig_meta` covering index allowing instantaneous loading and vector verification on startup without disk I/O bottlenecks.
- **Concurrent WAL Reader Pool**: Upgraded database access to a 4-connection pooled reader architecture to keep the UI smooth and responsive during background indexing.
- **Pure-Rust Document & PDF Extraction**: Fast native extraction for `.pdf` (`/FlateDecode`), `.docx`, and `.pptx` documents without heavyweight python or external runtime dependencies.

### 3. Apple & Raycast-Grade HUD (`Alt+Space`)
- **Seamless DWM Windows 11/10 Window Geometry**: Adjusted border radius to align precisely with OS window frames, eliminating corner artifacts.
- **Edge Fading Borders**: Linear 1px gradient borders fading to 0% opacity at corners.
- **Subtle Focus States**: Replaced high-contrast yellow borders on search fields with refined 1px translucent borders (`rgba(255, 255, 255, 0.22)`).
- **Clean Action Pills**: Removed redundant icons and keyboard indicators from `Search`, `Ask`, and `Clipboard` modes.
- **Context-Aware Location Badges**: Restricted page number indicators to paginated files (`.pdf`, `.docx`, `.pptx`), keeping code and configuration files clean.

### 4. Conversational Chat & Streaming UX
- **Fast Token Delivery**: Removed artificial token streaming delays and reduced DOM layout thrashing during generation.
- **Collapsible Verified Sources**: Verified source citations are neatly tucked into collapsible accordions beneath answers.
- **Grok-Style Thinking State**: Clean thinking animations indicating background retrieval and reasoning phases.
- **Founder Context Memory**: Ability to pin key answers and notes into persistent context memory for cross-turn grounding.

### 5. Production Reliability & Desktop Integration
- **System Tray & Windows Autostart**: Seamless background running with minimize-to-tray and working-set memory trimming.
- **Strict Verification Gates**: All 257 source files strictly adhere to the `<= 250` lines-of-code boundary, with zero bypasses and full test suite passing.
