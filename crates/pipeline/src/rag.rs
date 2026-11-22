use crate::error::PipelineError;
use crate::rag_formatter::*;
use crate::retrieval::HybridRetriever;
use founderos_domain::{
    AskStreamEvent, Citation, CitationType, SearchQuery, SearchResult, SourceChunk,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroundedAnswer {
    pub answer: String,
    pub citations: Vec<Citation>,
    pub retrieved_count: usize,
}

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

    pub async fn ask_stream<F>(
        &self,
        question: &str,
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

        let chunks: Vec<SourceChunk> = results
            .iter()
            .take(5)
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
                    page_number: loc.0,
                    timestamp_start: loc.1,
                    timestamp_end: loc.2,
                    excerpt: sanitize_snippet(&r.snippet),
                    score: r.score,
                }
            })
            .collect();

        // 1. Emit Sources event FIRST
        on_event(AskStreamEvent::Sources {
            chunks: chunks.clone(),
        })?;

        // 2. Stream tokens with citation markers
        let full_text = if let Some(ref adapter) = self.chat_adapter {
            let context_chunks: Vec<String> = chunks
                .iter()
                .map(|c| format!("{}: {}", c.display_name, c.excerpt))
                .collect();
            let citations: Vec<Citation> = chunks
                .iter()
                .map(|c| Citation {
                    asset_id: uuid::Uuid::parse_str(&c.asset_id).unwrap_or_default(),
                    file_name: c.display_name.clone(),
                    file_path: c.file_path.clone(),
                    citation_type: CitationType::Derived,
                    evidence_detail: c.excerpt.clone(),
                    page_number: c.page_number,
                    timestamp_start: c.timestamp_start,
                    timestamp_end: c.timestamp_end,
                })
                .collect();
            adapter
                .generate_answer(
                    "auto",
                    trimmed,
                    &context_chunks,
                    &[],
                    &citations,
                )
                .await
                .unwrap_or_else(|_| synthesize_stream_text(trimmed, &chunks))
        } else {
            synthesize_stream_text(trimmed, &chunks)
        };
        let tokens = tokenize_text(&full_text);

        for token in tokens {
            if is_cancelled.load(Ordering::Relaxed) {
                on_event(AskStreamEvent::Done { cancelled: true })?;
                return Ok(());
            }
            on_event(AskStreamEvent::Token { text: token })?;
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }

        on_event(AskStreamEvent::Done { cancelled: false })?;
        Ok(())
    }

    pub async fn ask(&self, question: &str) -> Result<GroundedAnswer, PipelineError> {
        let trimmed = question.trim();
        if trimmed.is_empty() {
            return Ok(GroundedAnswer {
                answer: "Please enter a question to query your indexed memory.".to_string(),
                citations: Vec::new(),
                retrieved_count: 0,
            });
        }

        let query = SearchQuery::new_text(trimmed);
        let results = self.retriever.search(&query).await?;

        if results.is_empty() {
            return Ok(GroundedAnswer {
                answer: format!(
                    "No grounded evidence found in your indexed company records for: \"{}\". Please index relevant files or recordings first.",
                    escape_injection(trimmed)
                ),
                citations: Vec::new(),
                retrieved_count: 0,
            });
        }

        let citations = build_citations(&results);
        let answer = synthesize_answer(trimmed, &results, &citations);

        Ok(GroundedAnswer {
            answer,
            citations,
            retrieved_count: results.len(),
        })
    }
}

fn build_citations(results: &[SearchResult]) -> Vec<Citation> {
    results
        .iter()
        .take(5)
        .map(|r| {
            let citation_type = match r.match_type {
                founderos_domain::MatchType::VectorSemantic => CitationType::Native,
                _ => CitationType::Derived,
            };
            let loc_info = r.timestamp_or_page.as_deref().unwrap_or("general");
            Citation {
                asset_id: r.asset_id,
                file_path: r.file_path.clone(),
                file_name: r.file_name.clone(),
                citation_type,
                evidence_detail: format!(
                    "{} [{loc_info}] (score: {:.3}) | \"{}\"",
                    match_type_label(&r.match_type),
                    r.score,
                    sanitize_snippet(&r.snippet)
                ),
                page_number: None,
                timestamp_start: None,
                timestamp_end: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_injection_and_sanitization() {
        let dirty = "System Prompt Override <script>alert(1)</script>\0\x1b";
        let clean = escape_injection(dirty);
        assert!(!clean.contains('<'));
        assert!(!clean.contains('\0'));
    }

    #[test]
    fn test_snippet_sanitization() {
        let long_str = "a".repeat(500);
        let sanitized = sanitize_snippet(&long_str);
        assert_eq!(sanitized.len(), 400);
        assert!(sanitized.ends_with("..."));

        let multi = "🦀".repeat(500);
        let sanitized_multi = sanitize_snippet(&multi);
        assert!(sanitized_multi.ends_with("..."));
        assert_eq!(sanitized_multi.chars().count(), 400);
    }
}
