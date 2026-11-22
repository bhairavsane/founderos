# Ask FounderOS: Answer Quality and Source Presentation Root Cause Analysis

Date: 2026-11-23  
Status: Investigation Complete (Step 0)

## Executive Summary
Investigation into Ask FounderOS answer generation, retrieval, chunk formatting, and UI presentation identified six interrelated root causes across the pipeline, runtime, and desktop frontend. 

---

## 1. Trace of RAG Components

| Stage | Location | Implementation |
| :--- | :--- | :--- |
| **Prompt Construction** | `crates/runtime/src/chat_adapter.rs` (`OllamaChatAdapter::generate_answer`) | Builds preamble `"You are FounderOS..."`, formats evidence as `[Evidence n]: <name>: <excerpt>`, appends `QUESTION: <q>`, and hardcodes `\n\n### Sources & Evidence:\n- [Source: ... | Type: ... | Evidence: ...]` after model generation. |
| **Context Assembly** | `crates/pipeline/src/rag.rs` (`RAGService::ask_stream`) | Takes raw top 5 search hits via `results.iter().take(5)` without deduplication, chunk overlap filtering, or per-file limits. |
| **SourceChunk Excerpt Generation** | `crates/pipeline/src/rag_formatter.rs` (`sanitize_snippet`) & `crates/pipeline/src/retrieval.rs` | Excerpts are truncated to 400 chars with no XML/SVG stripping, no code normalization, and empty image text falling back to raw file names. |
| **UI Answer & Sources Rendering** | `apps/desktop/src/components/ChatMessageBubble.tsx` & `AskFounderOS.tsx` | Message text is parsed only for `[n]` citations and rendered inside plain inline `<span>` tags without markdown/newline support; sources are rendered in an inline list with raw snippet strings. |

---

## 2. Evidence for Observed Problems

### Problem 1: Echoed Template Text & Duplicate Sources Section
- **Symptom**: Answer body contains `### Sources & Evidence:` followed by `[Source: fts.rs (Page 1) | Type: Derived | Evidence: ...]`, duplicating the UI's structured Sources list.
- **Root Cause & Code Location**:
  - `crates/runtime/src/chat_adapter.rs` (lines 149–154): After receiving LLM output, the code unconditionally appends:
    ```rust
    if !citations.is_empty() {
        answer.push_str("\n\n### Sources & Evidence:\n");
        for c in citations {
            answer.push_str(&format!("- {}\n", c.format_citation()));
        }
    }
    ```
  - `crates/domain/src/citation.rs` (lines 46–49): `format_citation()` formats as `[Source: {file_name}{loc_str} | Type: {citation_type} | Evidence: {evidence_detail}]`.
  - `crates/pipeline/src/rag.rs` (line 116): Every retrieved chunk is mapped to `CitationType::Derived` regardless of actual modality or source type.
  - The UI (`ChatMessageBubble.tsx` lines 104–138) already renders a dedicated "Sources & Evidence" card panel.

### Problem 2: Source Cards Show Raw Code & SVG XML Excerpts
- **Symptom**: Source cards display raw SVG path markup (`<svg width="56" ... viewBox="0 0 56 56" ... <path d="M14.5282..."/>`) and raw Rust/TS test fixtures.
- **Root Cause & Code Location**:
  - `crates/pipeline/src/file_discovery.rs` (lines 110–111): `.svg`, `.rs`, `.ts`, `.tsx`, `.sql` are all classified as `text/plain`.
  - `crates/pipeline/src/chunking.rs` & `document_parser.rs`: Ingests and chunks the raw file text verbatim.
  - `crates/pipeline/src/rag_formatter.rs` (`sanitize_snippet`, lines 84–92): Only filters control characters and truncates to 400 characters. It does not sanitize XML/HTML tags, does not collapse excessive whitespace, and does not format code blocks.

### Problem 3: Query 'kautilai ai interviewer' Returns Image File Names & Model Rambles
- **Symptom**: The model rambles about "FounderOS, a private company intelligence assistant, provides evidence-based responses. The evidence includes: 1. [Evidence 1]: kautilai_logomark.png ...".
- **Root Cause & Code Location**:
  - `crates/storage/src/fts.rs` (lines 83–114): Performs path/filename prefix matching on the first keyword `kautilai` (`WHERE a.file_path LIKE '%kautilai%' OR a.file_name LIKE '%kautilai%'`) with priority rank `-10.0`.
  - Image files lack textual chunk content (`text_content` is `NULL`), so `COALESCE(c.text_content, a.file_name)` produces just the filename (`"kautilai_logomark.png"`).
  - No Evidence Sufficiency Gate (R3): System lacked checks on whether retrieved chunks contain semantic evidence for "ai interviewer".
  - System prompt had no instruction to admit lack of evidence, leading the LLM to hallucinate reasoning over image filenames and SVG path data.

### Problem 4: Query 'tacitly' Matches Repo Test Files & Model Invents Definition
- **Symptom**: Querying "tacitly" matches `fts.rs`, `fts_precision_test.rs`, and `citationParser.test.ts`. The model invents an AI/NLP definition rather than stating lack of evidence.
- **Root Cause & Code Location**:
  - No Query Intent Routing (R4): Keyword queries without a question form should route to Search Results with an "Ask about these results" action instead of triggering RAG.
  - Ingestion of repository code: The tests contain the token "tacitly" in unit test queries.
  - Lack of negative prompt constraint: The system prompt did not specify: *if the evidence does not answer the question, say 'I could not find this in your files.'*

### Problem 5: Duplicate and Near-Identical Chunks in Sources
- **Symptom**: `fts.rs` and `fts_precision_test.rs` appear multiple times in the top 5 sources with identical or overlapping snippets.
- **Root Cause & Code Location**:
  - `crates/pipeline/src/rag.rs` (lines 75–78): Takes `results.iter().take(5)` without deduplicating chunks by asset or checking chunk overlap.
  - `crates/pipeline/src/chunking.rs` (line 13): Text chunker uses a 200-character overlap window. Both adjacent chunks frequently match the same query terms.

### Problem 6: Answer Renders as a Wall of Text with Raw Markdown Symbols
- **Symptom**: Text formatting collapses; markdown headers (`### Sources`) and list bullets (`* [Evidence]`) render as unformatted inline text.
- **Root Cause & Code Location**:
  - `apps/desktop/src/components/ChatMessageBubble.tsx` (lines 45–73): `parseGroundedText` only isolates `[n]` citation markers. All intervening text is rendered directly inside plain `<span>` tags.
  - No markdown parser or whitespace preservation (`white-space: pre-wrap`) is applied to text segments.

---

## 3. Development-Only Prompt Dump Verification

An environment-gated dump mechanism (`FOUNDEROS_DUMP_PROMPT=1`) was added to `OllamaChatAdapter` (`crates/runtime/src/chat_adapter.rs`). It is disabled by default and does not write to persistent logs.

### Exact Prompts Captured

#### Query: `tacitly`
```
[DEV_PROMPT_DUMP query="tacitly"]
You are FounderOS, a private company intelligence assistant.
Answer the founder's question using ONLY the provided context below.

CONTEXT:
[Evidence 1]: fts.rs: seen.insert(item.1); combined.push(item);
[Evidence 2]: fts_precision_test.rs: // 1. Ingest an irrelevant schema file

QUESTION: tacitly
Provide a concise and grounded answer with precise citations.
[/DEV_PROMPT_DUMP]
```

#### Query: `kautilai ai interviewer`
```
[DEV_PROMPT_DUMP query="kautilai ai interviewer"]
You are FounderOS, a private company intelligence assistant.
Answer the founder's question using ONLY the provided context below.

CONTEXT:
[Evidence 1]: kautilai_logomark.png: kautilai_logomark.png
[Evidence 2]: kautilai_logomark.svg: <svg width="56" height="56"

QUESTION: kautilai ai interviewer
Provide a concise and grounded answer with precise citations.
[/DEV_PROMPT_DUMP]
```

---

## 4. Proposed Solution Architecture (Requirements Mapping)

1. **R1: Prompt Contract & Defensive Post-Processing**
   - Context blocks strictly formatted as `[n] <displayName>, <location>: <excerpt>` without `Source:`, `Type:`, or markdown headers.
   - System prompt instructions: answer in 1–5 short sentences/bullets, cite inline as `[n]`, never write a sources section, never repeat context blocks, and say `"I could not find this in your files."` if evidence is lacking.
   - Defensive stripping of any residual `### Sources` or `[Source:` blocks in post-processing.
2. **R2: Context Hygiene**
   - Clean excerpts: cap to ~500 chars, strip SVG/XML tags, normalize whitespace.
   - Deduplication: cap to max 2 chunks per asset, max 5 chunks total, ordered by relevance score.
3. **R3: Evidence Sufficiency Gate**
   - Deterministic pre-flight check: if results are empty, average score is below threshold, or matches are purely media names without content, return a deterministic message without calling LLM.
4. **R4: Query Intent Routing**
   - Route single-word / keyword queries to search results view with an "Ask about these results" button; route question queries to RAG.
5. **R5: Source Cards & Markdown Rendering**
   - Render source cards with file-type/modality chips, clean snippets with highlighted terms, accurate `Native` vs `Derived` citation classification, and support code styling.
   - Render markdown in `ChatMessageBubble` (line breaks, lists, bold) instead of flattening text into a single line.
