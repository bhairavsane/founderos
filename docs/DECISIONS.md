# Architectural & Engineering Decisions

| Decision ID | Decision | Options Considered | Reason | Approver / Source | Date |
| :--- | :--- | :--- | :--- | :--- | :--- |
| D-001 | Plan v2 Adoption | Original Enterprise Evolution Plan vs Plan v2 | Reconciled feedback, removed unmeasured claims, defined deterministic gates, established claims policy. | User / Plan v2 | 2026-11-22 |
| D-002 | Global Hotkey Defaults | `Alt+Space`, `Win+Space`, `Ctrl+Space`, `Ctrl+Shift+Space` | Windows reserves `Win+Space`; `Ctrl+Space` breaks IDE autocomplete. `Alt+Space` is standard launcher convention on Windows, `Option+Space` on macOS, with configurable fallback. | M0 T0.4 Survey | 2026-11-22 |
| D-003 | HUD Window Architecture | Pre-created hidden window vs dynamic on-demand window | Dynamic creation takes 200-500ms; pre-created hidden window shows in <10ms via native OS `ShowWindow(SW_SHOW)`. | M0 T0.3 Spike | 2026-11-22 |
| D-004 | IPC Telemetry Rate | 1 Hz, 10 Hz, 15 Hz, 60 Hz | 10 Hz provides 100ms smooth updates with <3 KB/s wire data and <40µs serialization, avoiding IPC flooding. | M0 T0.2 Spike | 2026-11-22 |
