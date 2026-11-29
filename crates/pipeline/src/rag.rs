use crate::error::PipelineError;
use crate::rag_ask::emit_fallback_tokens;
use crate::rag_formatter::*;
use crate::rag_grounding::{evaluate_ask_grounding, looks_like_refusal};
use crate::retrieval::HybridRetriever;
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
        on_event: F,
    ) -> Result<(), PipelineError>
    where
        F: FnMut(AskStreamEvent) -> Result<(), PipelineError> + Send,
    {
        self.ask_stream_with_context(question, model, &[], is_cancelled, on_event)
            .await
    }

    pub async fn ask_stream_with_context<F>(
        &self,
        question: &str,
        model: &str,
        history: &[(String, String)],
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

        let active_history: &[(String, String)] = if crate::ranking::should_carry_history(trimmed, history) {
            history
        } else {
            &[]
        };
        let retrieval_query = crate::rag_context::contextualize_query(trimmed, active_history);
        let fast_lex = self.retriever.search_lexical_fast(&retrieval_query, 60).await.unwrap_or_default();
        let results = if fast_lex.len() >= 3 {
            fast_lex
        } else {
            let mut query = SearchQuery::new_text(&retrieval_query);
            query.limit = 40;
            self.retriever.search(&query).await?
        };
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

        let raw_chunks = crate::rag_context::build_source_chunks(self.retriever.storage(), trimmed, &results);
        let chunks = deduplicate_chunks(raw_chunks, 2, 6);
        if chunks.is_empty() && crate::ranking::is_resume_query(trimmed) {
            let tot = crate::ranking::scan_resume_corpus(self.retriever.storage(), trimmed).map(|(t, _)| t).unwrap_or(0);
            on_event(AskStreamEvent::Sources { chunks: Vec::new() })?;
            on_event(AskStreamEvent::Status { model: "Corpus Index".to_string(), used_fallback: false, warning: None })?;
            let msg = format!("No matching resumes found for \"{}\" across the {tot} indexed resumes in your library.", escape_injection(trimmed));
            on_event(AskStreamEvent::Token { text: msg })?;
            on_event(AskStreamEvent::Done { cancelled: false })?;
            return Ok(());
        }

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

        self.stream_answer_tokens(trimmed, model, active_history, &chunks, &is_cancelled, &mut on_event)
            .await?;

        let cancelled = is_cancelled.load(Ordering::Relaxed);
        on_event(AskStreamEvent::Done { cancelled })?;
        Ok(())
    }

    async fn stream_answer_tokens<F>(
        &self,
        question: &str,
        model: &str,
        history: &[(String, String)],
        chunks: &[SourceChunk],
        is_cancelled: &Arc<AtomicBool>,
        on_event: &mut F,
    ) -> Result<(), PipelineError>
    where
        F: FnMut(AskStreamEvent) -> Result<(), PipelineError> + Send,
    {
        let context_chunks = crate::rag_context::hydrate_rag_context(
            self.retriever.storage(),
            question,
            chunks,
        );
        on_event(AskStreamEvent::Sources { chunks: chunks.to_vec() })?;
        if let Some(ref adapter) = self.chat_adapter {
            let chosen_model = adapter.resolve_model(model).await;
            on_event(AskStreamEvent::Status {
                model: chosen_model.clone(),
                used_fallback: false,
                warning: None,
            })?;
            if let Some((summary, facts)) = crate::rag_context::extract_instant_flash(question, chunks, &context_chunks) {
                on_event(AskStreamEvent::Flash { summary, facts })?;
            }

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
                .generate_answer_stream_with_history(
                    &chosen_model,
                    question,
                    &context_chunks,
                    history,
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
                on_event(AskStreamEvent::Status {
                    model: chosen_model,
                    used_fallback: true,
                    warning: Some(format!("Chat model failed ({err}); showing grounded excerpts.")),
                })?;
                emit_fallback_tokens(on_event, is_cancelled, question, chunks).await?;
            } else if looks_like_refusal(&generated) {
                on_event(AskStreamEvent::Sources { chunks: Vec::new() })?;
            }
        } else {
            on_event(AskStreamEvent::Status {
                model: "Direct Citation".to_string(),
                used_fallback: true,
                warning: Some("Local chat engine offline; showing direct citation excerpts.".to_string()),
            })?;
            if let Some((summary, facts)) = crate::rag_context::extract_instant_flash(question, chunks, &context_chunks) {
                on_event(AskStreamEvent::Flash { summary, facts })?;
            }
            emit_fallback_tokens(on_event, is_cancelled, question, chunks).await?;
        }
        Ok(())
    }
}
