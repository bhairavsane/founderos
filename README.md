<p align="center">
  <img src="assets/svg/nodra-mark.svg" width="84" alt="Nodra Logo" />
</p>

<h1 align="center">Nodra</h1>

<p align="center">
  <strong>Nodra is a private, local intelligence layer for your work.</strong><br>
  Instant search, cited answers, and live meeting intelligence across files, PDFs, audio, video recordings, and clipboard — on macOS, Windows, and Linux with zero cloud uploads.
</p>

<p align="center">
  <a href="https://github.com/bhairavsane/nodra/actions/workflows/ci.yml"><img src="https://github.com/bhairavsane/nodra/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache_2.0_OR_MIT-blue.svg" alt="License: Apache-2.0 OR MIT" /></a>
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/rust-1.80%2B-orange.svg" alt="Rust" /></a>
  <a href="https://tauri.app"><img src="https://img.shields.io/badge/tauri-v2-24c8db.svg" alt="Tauri v2" /></a>
</p>

---

## Why Nodra?

Teams and builders keep critical knowledge scattered across pitch decks, spreadsheets, PDFs, email archives, design files, screen recordings, and live calls. Sending all of that to third-party clouds — or relying on cloud-backed OS scrapers — creates unnecessary privacy exposure and network lag.

Nodra runs the entire search, transcription, and Q&A engine **directly on your computer**:

- **Works offline after setup:** Once local AI models are downloaded over verified HTTPS (or imported offline from disk), indexing, search, Q&A, and live meeting transcription need zero internet access, zero cloud accounts, and include zero analytics telemetry.
- **Instant answers you can verify:** Every claim cites the exact file, page, or audio/video timestamp on your machine — or honestly refuses when local evidence isn't there.
- **Built-in privacy guardrails:** Only folders you explicitly add are watched. Password managers, OS concealed clipboard markers, and personal messaging apps (WhatsApp, Instagram, Facebook, Messenger, Telegram, Signal, iMessage) are automatically excluded.
- **Cross-platform native app:** Built in Rust and Tauri v2 for macOS (Apple Silicon & Intel), Windows, and Linux.

---

## Key Features

### 1. Unified Search & Quick-Summon HUD (`Alt+Space` / `Option+Space`)
Summon Nodra from anywhere with a global shortcut (`Alt+Space` on Windows/Linux, `Option+Space` on macOS, configurable in Settings):
- **Two-phase hybrid search:** Combines exact keyword matching (SQLite FTS5) with 768-dimensional semantic retrieval (memory-mapped `int8` + `f16` rescore) fused via Reciprocal Rank Fusion (RRF), without shifting cursor selection as late hits arrive.
- **Inline grounded previews:** View text excerpts, PDF pages with a page stepper, images, and timestamped audio/video playback (`07:20 - 07:50`), plus a keyboard Action Drawer (`Tab`).

### 2. Grounded Ask AI
Ask natural-language questions across your indexed memory (or auto-route between Search and Ask from the unified home bar):
- **Verified citations:** Clickable `[n]` citations link straight to **Native** (direct semantic/acoustic/visual) or **Derived** (transcript/OCR/FTS5) sources.
- **Prompt-injection protection:** Indexed files and transcripts are wrapped as untrusted data and can never trigger shell or tool actions.
- **Insufficient-evidence refusal:** Refuses cleanly instead of guessing when local sources do not support an answer.

### 3. Live Meeting Co-Pilot & Private Dossiers
Turn calls into structured, private memory without inviting a bot into your meeting:
- **Passive call detection & 30s pre-roll:** Detects Zoom, Google Meet, and Microsoft Teams activity and keeps a rolling 30-second memory buffer so you never miss the start of a call — plus a one-click **60s Incinerate** wipe to discard the recent audio tail immediately.
- **Local speech-to-text:** Transcribes locally with **Parakeet-TDT-0.6B-v3** (via `sherpa-onnx`, default) or **Whisper Large-v3-Turbo** fallback.
- **In-call co-pilot cues:** Surfaces live memory recall from past files/calls, contradiction alerts, soft alignment advisories (pauses, vocal energy shifts, tentative phrasing), monologue nudges, and wrap-up rescue prompts.
- **Dual post-call output:** Generates a **Private Dossier** (with tracked action commitments and drift detection across meetings) alongside a clean **External Recap** ready to share.

### 4. Knowledge Library & Local Work Connectors
Opt-in folder indexing with live 10 Hz byte progress, pause/resume/cancel controls, and automatic exclusion of build folders, lockfiles, SQL dumps, and cloud stubs:
- **Supported formats:** PDF, Word (`.docx`), PowerPoint (`.pptx`), Excel (`.xlsx`), OpenDocument (`.odt`, `.ods`), Apple iWork (`.pages`, `.key`, `.numbers`), Figma local files (`.fig`), diagrams (`.excalidraw`, `.drawio`, diagram `.svg`), email archives (`.eml`, `.mbox`), calendar invites (`.ics`), transcripts (`.vtt`, `.srt`), notebooks (`.ipynb`), Markdown/code, plus images (`png`, `jpg`, `webp`, `gif`), audio (`wav`, `mp3`, `m4a`, `flac`), and video (`mp4`, `mov`, `mkv`, `webm`).
- **Local-Only Work Connectors:**
  - **Local Notion snapshot reader:** Read-only ingestion from your local Notion desktop cache (`notion.db`).
  - **Slack & Notion `.zip` importer:** Index exported workspaces directly from `.zip` archives.
  - **Browser Work Tap:** Authenticated loopback HTTP endpoint (`127.0.0.1` + Bearer token, restricted to work domains).

### 5. Privacy-First Clipboard Recall (`#clip`)
Type `#clip` in the HUD to search recent copied snippets and work links:
- Configurable `7` or `30`-day automatic expiry, instant Pause/Resume toggle, and explicit Wayland notice on Linux.
- Automatically blocks password managers (`1Password`, `Bitwarden`, `KeePass`, etc.), OS concealed/transient clipboard items, and personal chat apps/domains.

### 6. Self-Contained Local AI Models
No terminal or external Ollama setup required:
- Resumable, byte-range HTTPS downloads with strict **SHA-256** tamper verification and offline local weight import for `EmbeddingGemma 2` (text + multimodal projector), `Llama 3.2 3B` / `SmolLM2 1.7B`, `Parakeet-TDT-0.6B-v3`, and `Whisper Large-v3-Turbo`.
- Local inference sidecars bind strictly to `127.0.0.1` on ephemeral ports with per-launch Bearer tokens and stdin-EOF watchdogs.

---

## Architecture

Nodra is built as a modular Rust workspace paired with a Tauri v2 + React desktop app:

```text
nodra/
├── assets/         # App icons, SVG marks, and design tokens
├── crates/
│   ├── domain/     # Shared types, vector signatures, L2 normalization, SIMD-friendly dot products
│   ├── storage/    # SQLite (FTS5 + WAL + meetings/clipboard) and mmap MRL vector store (int8 + f16 rescore)
│   ├── runtime/    # Local inference sidecars, SHA-256 model manifests/downloader, STT engines
│   └── pipeline/   # File discovery, 14+ format parsers, chunking, hybrid retrieval, RAG, meeting compiler
├── apps/
│   └── desktop/    # Native Tauri v2 desktop app & React UI (Main Workspace + Quick-Summon HUD)
└── docs/           # Engineering plans, decisions, benchmarks, and reports
```

See [`docs/reports/phase0-feasibility-gate.md`](docs/reports/phase0-feasibility-gate.md) and [`docs/BENCH_REPORT.md`](docs/BENCH_REPORT.md) for measured baseline evaluations and allowed claims boundaries.

---

## Install

Download the latest installer from [Releases](https://github.com/bhairavsane/nodra/releases):
- **macOS (Apple Silicon & Intel):** Open the `.dmg` and drag **Nodra.app** to **Applications**. Because Nodra is a free open-source release without a paid Apple Developer ID certificate yet, macOS Gatekeeper may show *"Nodra.app is damaged and can't be opened"* for browser downloads. Clear the quarantine flag once in **Terminal** and open normally:
  ```bash
  xattr -cr /Applications/Nodra.app
  ```
- **Windows / Linux:** Run the Windows setup `.exe` / `.msi` or the Linux `.deb` / `.AppImage`.

---

## Quickstart

### Prerequisites
- [Rust](https://www.rust-lang.org/tools/install) (1.80+)
- [Node.js](https://nodejs.org/) (20+) and `npm`
- **Linux only:** WebKitGTK / GTK system libraries (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libxdo-dev`, `libssl-dev`, `patchelf`)

### Development
```bash
# Clone the repository
git clone https://github.com/bhairavsane/nodra.git
cd nodra

# Install frontend dependencies
npm --prefix apps/desktop ci

# Run Rust + frontend checks
cargo test --workspace
npm --prefix apps/desktop test

# Launch the desktop app in development
npm --prefix apps/desktop run tauri dev
```

### Verification Gate
```bash
# On Windows, run inside Git Bash
bash .agents/skills/verify-deterministic/scripts/verify.sh
```

---

## License

Dual-licensed under either the [Apache 2.0 License](LICENSE-APACHE) or [MIT License](LICENSE-MIT) at your option. See [LICENSE](LICENSE) for details.
