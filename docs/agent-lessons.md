# Agent lessons (read at the start of every task; keep < 60 lines)
<!-- One imperative line per lesson. Merge duplicates. Delete obsolete lines. -->
- Always run `verify.sh` before saying work is done.
- Audio chunk transcript matching must use interval overlap (*s < end && *e > start) rather than strict containment.
- In SQLite never use INSERT OR REPLACE with ON DELETE CASCADE foreign keys; use INSERT ... ON CONFLICT(id) DO UPDATE to prevent cascading child deletion.
- Cache resolved model tags in memory and batch chunk embeddings to avoid per-chunk 404 fallback loops and serial inference bottlenecks.
- Verify batch vector dimensions and handle RwLock poisoning gracefully to avoid indexing corruption and panic cascades.
- In RAG pipelines, sanitize snippets (strip SVG XML/control chars) and gate media matches to prevent LLM hallucinations from bare file names.
- Consume `PRAGMA journal_mode = WAL` via `query_row` in rusqlite, use batched WAL transactions instead of per-chunk autocommits, and exclude `-wal`/`-shm` sidecar files in `FileScanner`.
- Acoustic/prosodic subtext signals must be surfaced strictly as soft advisory recommendations ("check alignment?"), never decisive psychological verdicts.
- Never ingest consumer personal chat apps (WhatsApp, Instagram, Facebook, iMessage) or raw OS notification databases even locally; always audit existing crates before proposing features already built.
