use crate::error::PipelineError;
use crate::rag_ask::emit_fallback_tokens;
use crate::rag_formatter::*;
use crate::rag_grounding::{evaluate_ask_grounding, looks_like_refusal};
use crate::retrieval::HybridRetriever;
use crate::snippet_extract::is_corrupt_or_binary_text;
use founderos_domain::{AskStreamEvent, SearchQuery, SourceChunk};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub struct RAGService {
    retriever: Arc<HybridRetriever>,
    chat_adapter: Option<Arc<dyn founderos_runtime::ChatAdapter>>,
}

impl RAGService {
    pub fn new(retriever: Arc<HybridRetriever>) -> Self {
        Self {
            retriever,
            chat_adapter: None,
        }
    }

    pub fn with_chat_adapter(
        retriever: Arc<HybridRetriever>,
        chat_adapter: Arc<dyn founderos_runtime::ChatAdapter>,
    ) -> Self {
        Self {
            retriever,
            chat_adapter: Some(chat_adapter),
        }
    }

    pub(crate) fn retriever(&self) -> &Arc<HybridRetriever> {
        &self.retriever
    }

    pub(crate) fn chat_adapter(&self) -> Option<&Arc<dyn founderos_runtime::ChatAdapter>> {
        self.chat_adapter.as_ref()
    }

    pub async fn ask_stream<F>(
        &self,
        question: &str,
        is_cancelled: Arc<AtomicBool>,
        on_event: F,
    ) -> Result<(), PipelineError>
    where
        F: FnMut(AskStreamEvent) -> Result<(), PipelineError> + Send,
    {
        self.ask_stream_with_model(question, "auto", is_cancelled, on_event)
            .await
    }

    pub async fn ask_stream_with_model<F>(
        &self,
        question: &str,
        model: &str,
        is_cancelled: Arc<AtomicBool>,
        mut on_event: F,
    ) -> Result<(), PipelineError>
    where
        F: FnMut(AskStreamEvent) -> Result<(), PipelineError> + Send,
    {
        if is_cancelled.load(Ordering::Relaxed) {
            on_event(AskStreamEvent::Done { cancelled: true })?;
            return Ok(());
        }

        let trimmed = question.trim();
        if trimmed.is_empty() {
            on_event(AskStreamEvent::Done { cancelled: false })?;
            return Ok(());
        }

        let query = SearchQuery::new_text(trimmed);
        let results = self.retriever.search(&query).await?;
        if results.is_empty() {
            on_event(AskStreamEvent::Sources { chunks: Vec::new() })?;
            let msg = format!(
                "No grounded evidence found in your indexed company records for: \"{}\". Please index relevant files or recordings first.",
                escape_injection(trimmed)
            );
            on_event(AskStreamEvent::Token { text: msg })?;
            on_event(AskStreamEvent::Done { cancelled: false })?;
            return Ok(());
        }

        let raw_chunks: Vec<SourceChunk> = results
            .iter()
            .filter(|r| !is_corrupt_or_binary_text(&r.snippet))
            .map(|r| {
                let loc = self
                    .retriever
                    .storage()
                    .get_chunk_location(&r.chunk_id)
                    .unwrap_or((None, None, None));
                SourceChunk {
                    chunk_id: r.chunk_id.to_string(),
                    asset_id: r.asset_id.to_string(),
                    file_path: r.file_path.clone(),
                    display_name: r.file_name.clone(),
                    modality: r.modality,
                    page_number: if is_paginated_file(&r.file_name) { loc.0 } else { None },
                    timestamp_start: loc.1,
                    timestamp_end: loc.2,
                    excerpt: sanitize_snippet(&r.snippet),
                    score: r.score,
                }
            })
            .collect();
        let chunks = deduplicate_chunks(raw_chunks, 1, 6);

        match evaluate_ask_grounding(trimmed, &results, &chunks) {
            EvidenceSufficiency::MediaOnlyNoText { count, names } => {
                on_event(AskStreamEvent::Sources { chunks: Vec::new() })?;
                on_event(AskStreamEvent::Status {
                    model: "Index Metadata".to_string(),
                    used_fallback: false,
                    warning: None,
                })?;
                let msg = format!(
                    "I found {count} image/media file(s) with matching names ({}), but they have no text to answer from.",
                    names.join(", ")
                );
                on_event(AskStreamEvent::Token { text: msg })?;
                on_event(AskStreamEvent::Done { cancelled: false })?;
                return Ok(());
            }
            EvidenceSufficiency::WeakEvidence { .. } => {
                on_event(AskStreamEvent::Sources { chunks: Vec::new() })?;
                on_event(AskStreamEvent::Status {
                    model: "Relevance Filter".to_string(),
                    used_fallback: false,
                    warning: None,
                })?;
                on_event(AskStreamEvent::Token {
                    text: "I could not find this in your files.".to_string(),
                })?;
                on_event(AskStreamEvent::Done { cancelled: false })?;
                return Ok(());
            }
            EvidenceSufficiency::Sufficient => {}
        }

        self.stream_answer_tokens(trimmed, model, &chunks, &is_cancelled, &mut on_event)
            .await?;

        let cancelled = is_cancelled.load(Ordering::Relaxed);
        on_event(AskStreamEvent::Done { cancelled })?;
        Ok(())
    }

    async fn stream_answer_tokens<F>(
        &self,
        question: &str,
        model: &str,
        chunks: &[SourceChunk],
        is_cancelled: &Arc<AtomicBool>,
        on_event: &mut F,
    ) -> Result<(), PipelineError>
    where
        F: FnMut(AskStreamEvent) -> Result<(), PipelineError> + Send,
    {
        if let Some(ref adapter) = self.chat_adapter {
            let chosen_model = adapter.resolve_model(model).await;
            let context_chunks: Vec<String> = chunks.iter().map(format_chunk_context).collect();
            on_event(AskStreamEvent::Status {
                model: chosen_model.clone(),
                used_fallback: false,
                warning: None,
            })?;

            let mut forward_err: Option<PipelineError> = None;
            let mut generated = String::new();
            let mut emit_tok = |tok: String| {
                generated.push_str(&tok);
                if forward_err.is_none() {
                    if let Err(e) = on_event(AskStreamEvent::Token { text: tok }) {
                        forward_err = Some(e);
                    }
                }
            };
            let stream_res = adapter
                .generate_answer_stream(
                    &chosen_model,
                    question,
                    &context_chunks,
                    &[],
                    is_cancelled,
                    &mut emit_tok,
                )
                .await;
            if let Some(err) = forward_err {
                return Err(err);
            }
            if is_cancelled.load(Ordering::Relaxed) {
                return Ok(());
            }
            if let Err(err) = stream_res {
                on_event(AskStreamEvent::Sources { chunks: chunks.to_vec() })?;
                on_event(AskStreamEvent::Status {
                    model: chosen_model,
                    used_fallback: true,
                    warning: Some(format!("Chat model failed ({err}); showing grounded excerpts.")),
                })?;
                emit_fallback_tokens(on_event, is_cancelled, question, chunks).await?;
            } else if looks_like_refusal(&generated) {
                on_event(AskStreamEvent::Sources { chunks: Vec::new() })?;
            } else {
                on_event(AskStreamEvent::Sources { chunks: chunks.to_vec() })?;
            }
        } else {
            on_event(AskStreamEvent::Sources { chunks: chunks.to_vec() })?;
            on_event(AskStreamEvent::Status {
                model: "Direct Citation".to_string(),
                used_fallback: true,
                warning: Some("Local chat engine offline; showing direct citation excerpts.".to_string()),
            })?;
            emit_fallback_tokens(on_event, is_cancelled, question, chunks).await?;
        }
        Ok(())
    }
}

fn is_paginated_file(file_name: &str) -> bool {
    let ext = std::path::Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    matches!(ext.to_ascii_lowercase().as_str(), "pdf" | "docx" | "pptx")
}
