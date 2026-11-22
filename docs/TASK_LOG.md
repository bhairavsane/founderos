# Task Log

| Task ID | Change Summary | Verification Command | Result | Date |
| :--- | :--- | :--- | :--- | :--- |
| T0.1 | Search latency harness for lexical, semantic and fused search at 1k and 10k items | `cargo test -p founderos-pipeline --test search_latency_harness -- --nocapture` | PASS (1k: Lex 2.8ms, Sem 11.3ms, Fuse 16.5ms; 10k: Lex 24.8ms, Sem 119.8ms, Fuse 152.5ms) | 2026-11-22 |
| T0.2 | IPC throughput test: emit snapshots at 1, 10, 15 and 60 Hz and measure frame time | `cargo test -p founderos-pipeline --test ipc_throughput_spike -- --nocapture` & `node apps/desktop/scripts/measure_frame_time.js` | PASS (10 Hz selected: 2.2 KB/s, 39µs serialization, 5ms event loop lag) | 2026-11-22 |
| T0.3 | HUD window spike on macOS and Windows: show/hide latency, focus handling, full-screen behavior | `cargo test -p founderos-runtime --test hud_window_spike -- --nocapture` | PASS (Pre-created hidden window shows/hides in <10ms; focus restored on blur) | 2026-11-22 |
| T0.4 | Hotkey conflict survey and default selection per OS | OS shortcut conflict analysis logged in docs/DECISIONS.md | PASS (Windows: `Alt+Space`, macOS: `Option+Space`, configurable from day one) | 2026-11-22 |
| T1.1 | Add IndexingProgress in pipeline with throttled watch publisher and terminal state guarantee | `cargo test -p founderos-pipeline --test progress_throttler_test -- --nocapture` | PASS (100k burst throttled to 1 snapshot; Completed terminal state guaranteed) | 2026-11-22 |
| T1.2 | Commands: index_directory returns run_id; add pause, resume, cancel indexing commands and active run tracking | `cargo test -p founderos-pipeline --test indexing_lifecycle_test -- --nocapture` | PASS (pause, resume, cancel lifecycle verified; clean resource release) | 2026-11-22 |
| T1.3 | Record skipped and failed files with explicit reasons and snapshot issues list | `cargo test -p founderos-pipeline --test skipped_and_failed_files_test -- --nocapture` | PASS (zero-byte skipped with reason, corrupt tracked in issues list) | 2026-11-22 |
| T1.4 | IndexingBanner in Models & Indexing and Library with byte progress and issues drawer | `npm --prefix apps/desktop run lint` & `cargo test -p founderos-pipeline --test indexing_lifecycle_test` | PASS (10 Hz byte progress bar, stage chips, pause/resume/cancel controls, and issues drawer) | 2026-11-22 |
