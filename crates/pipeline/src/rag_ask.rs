use crate::error::PipelineError;
use crate::rag::RAGService;
use crate::rag_formatter::{
    build_citations, escape_injection, synthesize_answer, synthesize_stream_text, tokenize_text,
};
use founderos_domain::{AskStreamEvent, Citation, SearchQuery, SourceChunk};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroundedAnswer {
    pub answer: String,
    pub citations: Vec<Citation>,
    pub retrieved_count: usize,
}

impl RAGService {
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
        let results = self.retriever().search(&query).await?;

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
        let answer = if let Some(adapter) = self.chat_adapter() {
            let context_chunks: Vec<String> = results
                .iter()
                .take(5)
                .map(|r| format!("{}: {}", r.file_name, r.snippet))
                .collect();
            adapter
                .generate_answer("auto", trimmed, &context_chunks, &[], &citations)
                .await
                .unwrap_or_else(|_| synthesize_answer(trimmed, &results, &citations))
        } else {
            synthesize_answer(trimmed, &results, &citations)
        };

        Ok(GroundedAnswer {
            answer,
            citations,
            retrieved_count: results.len(),
        })
    }
}

pub(crate) async fn emit_fallback_tokens<F>(
    on_event: &mut F,
    is_cancelled: &Arc<AtomicBool>,
    question: &str,
    chunks: &[SourceChunk],
) -> Result<(), PipelineError>
where
    F: FnMut(AskStreamEvent) -> Result<(), PipelineError> + Send,
{
    let text = synthesize_stream_text(question, chunks);
    for token in tokenize_text(&text) {
        if is_cancelled.load(Ordering::Relaxed) {
            on_event(AskStreamEvent::Done { cancelled: true })?;
            return Ok(());
        }
        on_event(AskStreamEvent::Token { text: token })?;
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    Ok(())
}
