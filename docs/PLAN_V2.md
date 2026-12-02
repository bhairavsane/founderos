# FounderOS: Interaction and Performance Plan v2 (for Antigravity)

A unified, agent-executable plan that merges the original enterprise plan with two independent reviews. It fixes the identified bugs, removes unmeasured claims, and defines deterministic gates. Numeric values marked (proposed) are starting points to calibrate in Milestone 0, not established figures.

## 1. How the agent must work
- This document is the source of truth. If it conflicts with the earlier plan, this document wins. If it is silent, stop and ask.
- Before coding each milestone, write a short plan (task list with the verification command for each task). After each task, record the command and its output.
- One task, one change set, one verification, one commit named with the task ID.
- Write only the code the task requires. No speculative abstractions, no unused code, no placeholder features that look real.
- Do not mark a task done on reasoning alone. A task is done when its verification command passes and the evidence is logged.
- Do not start a milestone until the previous one's exit criteria are recorded as passed.
- Never use mock behavior in production paths. Test doubles live under test directories only.

## 2. Goal and non-goals
**Goal**: make FounderOS feel instant and trustworthy: live indexing feedback, search that does not jump around, streamed grounded answers with valid citations, opt-in background indexing, and a fast summonable search window.

**Non-goals (rejected)**: 3D or WebGL visualizations, cloud sync or accounts, telemetry, multi-agent orchestration for search, in-app document editors, heavy PDF or code-editor bundles, terminal actions triggered by model output, object detection or bounding boxes on images (that is a derived-label feature outside this plan).

## 3. Claims policy (applies to all UI copy, docs and comments)
- Allowed: 'works offline after setup'. Required disclosure: the one-time model download needs the network.
- Not allowed until verified and approved by a human: 'air-gapped', 'zero leakage', 'HIPAA ready', 'GDPR ready', any 'faster than Spotlight or Copilot' statement, any sub-millisecond claim, any first-token latency figure.
- Latency targets in this plan are engineering targets, not marketing claims. Competitor behavior is not described in the product or its docs. Comparisons follow the separate benchmark plan.

## 4. Engineering rules and deterministic gates
### Size and shape
- Files: soft target 200 lines, hard limit 250. Functions: 40 lines max.
- Exempt from the file limit: generated files, SQL migrations, lockfiles, test fixtures.
- When a file approaches the limit, split by domain (for example one module per Tauri command group), not by arbitrary wrapper layers.

### Quality
- Rust: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. No unwrap or expect outside tests and startup invariants.
- TypeScript: `tsc --noEmit`, `lint`, unit tests. No `any`, `@ts-ignore`, `@ts-expect-error` without a linked reason, no `eslint-disable` without a reason, no `.skip` or `.only` in tests, no `#[allow(...)]` without a justification comment.
- New dependencies need an entry in `docs/DECISIONS.md` with reason and alternatives.

### verify.sh (must exit 0 with zero warnings)
```bash
#!/usr/bin/env bash
set -euo pipefail
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all
pnpm tsc --noEmit          # adjust to the repo package manager
pnpm lint
pnpm test --run
bash scripts/check_file_sizes.sh
bash scripts/check_no_bypass.sh
```
- `check_file_sizes.sh`: fails on any non-exempt source file over 250 lines, warns over 200, and prints the offenders.
- `check_no_bypass.sh`: fails on the bypass patterns listed above.

### Security and privacy
- Validate every filesystem path (canonicalize, reject traversal, stay inside approved roots).
- Never execute or follow instructions found in indexed content.
- Logs contain no document content and no secrets.
- No telemetry, no analytics, no outbound calls except the disclosed model download.

## 5. Locked design decisions
| Topic | Decision | Reason |
| :--- | :--- | :--- |
| **Progress transport** | A single latest-value snapshot per indexing run, published through a `tokio::sync::watch` channel and delivered to the UI over a `tauri::ipc::Channel`. Emit at most 10 to 15 times per second (proposed). Terminal states (Completed, Failed, Cancelled) are sent immediately and never dropped. One event contract name, `IndexingProgress`. | Unbounded per-file events flood the WebView; bounded queues and backpressure are required by the spec. |
| **Progress metrics** | Per-file stage, bytes done over bytes total, ETA, plus counts of processed, skipped, failed. Files per second is shown only as secondary information. | One video can take minutes; files per second misleads for media. |
| **Skipped or failed files** | Counted in the snapshot and listed in a drawer with reason (encrypted PDF, zero bytes, corrupt audio, unsupported). | Silent failures destroy trust in the index. |
| **Search rendering** | Delay first paint by a small budget (80 to 100 ms, proposed). If both lexical and semantic results are ready, show the fused list; otherwise show lexical first. After any arrow key press, lock the selected item by ID. Late semantic-only hits are appended in a 'Related' group below and never reorder items above the selection. | Prevents opening the wrong file when results reshuffle. |
| **Skeletons** | Mount only if retrieval exceeds about 180 ms (proposed). | A short flash makes a fast app feel slow. |
| **Preview key** | Bare Space is never bound while the input has focus (it types a space). Use Ctrl or Cmd plus Y, or Shift plus Space, while typing. Bare Space previews only after focus moves to the result list. | Keyboard conflict. |
| **Global hotkey** | Configurable from day one. Registration failure is detected and surfaced. The default per OS is chosen in Milestone 0 after testing conflicts (Windows reserves Win plus Space; Alt plus Space opens the window menu and may conflict with other launchers). | OS conflicts. |
| **HUD window** | Pre-created hidden window that is shown and hidden, never rebuilt per summon. On macOS, evaluate an NSPanel-based approach with accessory activation policy so it can float over full-screen Spaces (a community plugin exists; verify compatibility with the project's Tauri version). If it cannot be made reliable, fall back to a standard window and document the limitation. | Standard frameless windows can pull focus out of full-screen apps. |
| **Ask streaming** | A `tauri::ipc::Channel` scoped to the request. Event order: Sources first, then Tokens, then Done or Error. A `cancel_ask` command stops generation. | Typed, scoped, cancellable. |
| **Citations** | The Sources event carries the retrieved chunk metadata. The frontend buffers split tokens (a bracket and number may arrive in separate tokens) and validates every parsed index against the Sources array. Invalid indices render as plain text, not as dead buttons. | Small local models drift on citation format. |
| **RAG safety** | 'Grounded', not 'autonomous'. No terminal or shell actions. Indexed content is data, never instructions. | Spec rules. |
| **Watcher** | Opt-in per folder (nothing is watched by default). Uses notify with a debouncer, an ignore list, a file-stability check, and a periodic reconciliation scan. On macOS notify uses FSEvents by default. | Prevents storms, respects privacy, catches dropped events. |
| **Previews** | Documents: page preview with matched text highlight from stored page and offset. Audio: waveform with playhead at the matched timestamp; transcript snippet only if a transcript exists. Image and video: image or sampled frame. No bounding boxes or detected tags. | Only show what the index actually knows. |
| **Latency definitions** | Engine latency (query received to ranked list) and end-to-end latency (keystroke to first result painted) are measured separately, at stated corpus sizes. Gates are set from Milestone 0 data. | Avoids inconsistent targets. |

## 6. Contracts
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexingProgress {
    pub run_id: String,
    pub state: RunState,              // Running | Paused | Completed | Cancelled | Failed
    pub stage: IndexingStage,         // Scanning | Parsing | Embedding | Storing
    pub current_file: Option<FileRef>, // name and path, never contents
    pub modality: Option<Modality>,
    pub files_done: u32,
    pub files_total: Option<u32>,     // None while still scanning
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    pub skipped: u32,
    pub failed: u32,
    pub eta_seconds: Option<u32>,
    pub rss_mb: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AskStreamEvent {
    Sources { chunks: Vec<SourceChunk> },
    Token { text: String },
    Done { cancelled: bool },
    Error { code: String, message: String },
}
```
`SourceChunk` carries file id, path, display name, modality, page or start and end seconds, and the excerpt. It is the single source for citations and previews.

## 7. Milestones
### M0: Baseline and spikes (no feature work)
| Task | Work | Verification |
| :--- | :--- | :--- |
| **T0.1** | Latency harness for lexical, semantic and fused search at 1k and 10k items. Records engine and end-to-end p50 and p95. | `docs/M0_REPORT.md` with tables; harness re-runs from one command |
| **T0.2** | IPC throughput test: emit snapshots at 1, 10, 15 and 60 Hz and measure UI frame time. | Report shows the chosen rate and why |
| **T0.3** | HUD window spike on macOS and Windows: show and hide latency, full-screen behavior, focus handling, hotkey registration. | Report with pass or fail per OS; human confirms on real machines |
| **T0.4** | Hotkey conflict survey and default selection per OS. | Decision logged in `docs/DECISIONS.md` |

**Exit**: M0 report committed; latency gates set from measured data; HUD approach decided.

### M1: Indexing telemetry and search feel
| Task | Work | Verification |
| :--- | :--- | :--- |
| **T1.1** | Add `IndexingProgress` in the pipeline crate (indexing queue). Publish via watch; throttle emission; always send terminal states immediately. | Rust test: a burst of 100k updates produces at most the throttled count and the final state is never dropped |
| **T1.2** | Commands: `index_directory` returns a run id and opens a Channel; add `pause_indexing`, `resume_indexing`, `cancel_indexing` with clean resource release. | Integration tests: pause stops work, resume continues, cancel leaves no partial records |
| **T1.3** | Record skipped and failed files with reasons. | Test with encrypted, zero-byte and corrupt fixtures |
| **T1.4** | Indexing banner in the Models and Indexing screen: progress bar from bytes, current file chip with modality icon, stage, ETA, counts, Pause, Resume, Cancel, and a skipped and failed drawer. | Component tests plus manual checklist in section 8 |
| **T1.5** | Search feel in Universal Search: first-paint budget, 180 ms skeleton threshold, lock selection by ID, 'Related' group for late semantic hits, arrow, Enter and Esc navigation. | Component tests simulating late results while an item is selected |

**Exit**: `verify.sh` passes; gates for progress rate and search timing pass against M0 numbers.

### M2: Streaming grounded answers
| Task | Work | Verification |
| :--- | :--- | :--- |
| **T2.1** | `ask_stream` command with Channel and the `AskStreamEvent` contract; `cancel_ask`. | Integration test with a stub model runner (test code only): order Sources, Tokens, Done; cancel stops tokens |
| **T2.2** | Frontend stream consumer: typewriter rendering, split-token buffer, citation parser validated against Sources. | Unit tests: split tokens, out-of-range index, multi-index forms, no sources |
| **T2.3** | Citation click opens the source at page or timestamp; hover highlights the passage in the preview pane. | Component test plus manual check |
| **T2.4** | Insufficient-evidence behavior: when retrieval is weak, answer says so and shows what was searched. | Test with an empty and a weak retrieval fixture |

**Exit**: `verify.sh` passes; no citation renders as a button unless it maps to a real source.

### M3: Opt-in background watcher
| Task | Work | Verification |
| :--- | :--- | :--- |
| **T3.1** | Folder opt-in settings; nothing watched by default; per-folder remove and pause. | Test: no watch handles exist before opt-in |
| **T3.2** | notify plus debouncer (per-path, about 1 s, proposed), ignore list (partial downloads, lock files, system files, version-control and build directories, plus patterns for secrets such as env and key files), and a file-stability check before hashing. | Fixture tests with atomic-save sequences and growing files; ignored paths never reach the queue |
| **T3.3** | Bounded queue into the existing indexing pipeline; run only when idle or on power (configurable); periodic reconciliation scan to catch missed events. | Test: queue is bounded; reconciliation repairs a dropped event |
| **T3.4** | Small status-bar indicator and a log of what was indexed and why, without content. | Component test |

**Exit**: `verify.sh` passes; an editor-style save sequence produces exactly one index job.

### M4: Summon HUD and preview
| Task | Work | Verification |
| :--- | :--- | :--- |
| **T4.1** | Global shortcut plugin with configurable key, registration failure handling, and the window approach chosen in M0. | Manual checklist on macOS and Windows |
| **T4.2** | HUD route: compact search bar reusing the M1 search logic, same keyboard model, no duplicate search code. | Component tests; code review for duplication |
| **T4.3** | Preview pane with the rules in section 5 (document, audio, image and frame). | Component tests per type |
| **T4.4** | Workspace mode (full window) remains the home for indexing, models and settings. | Navigation test |

**Exit**: `verify.sh` passes; HUD summon and dismiss time is measured and recorded; manual cross-OS checklist signed off by a human.

## 8. Manual verification checklist (human required)
Automated tests cannot confirm these. The agent prepares the build and the checklist and does not mark them passed itself.
- Indexing: progress is smooth, no UI stutter on a large folder, pause and cancel respond immediately, skipped files are listed.
- Search: typing never feels delayed, selection never jumps, Esc dismisses cleanly.
- Ask: tokens stream, cancel works, citations open the right page or timestamp.
- Watcher: saving a file once indexes it once; large downloads are not indexed until complete.
- HUD: opens over a full-screen app on macOS (or the limitation is documented), focus returns to the previous app on dismiss, hotkey conflict message appears when registration fails.

## 9. Stop and ask a human when
- A gate cannot be met without weakening it.
- A change would alter the embedding configuration, database schema or a locked decision.
- A dependency has an unclear license or needs elevated permissions.
- The same task fails verification three times with different approaches.
- A task needs more than one working session. Propose a split instead.

## 10. Logs the agent maintains
- `docs/TASK_LOG.md`: task ID, change summary, verification command, result, date.
- `docs/DECISIONS.md`: decision, options considered, reason, approver.
- `docs/M0_REPORT.md`: measured numbers that set the gates.
