use crate::rag_grounding::extract_meaningful_keywords;
use crate::retrieval::HybridRetriever;
use founderos_domain::{CurveballRecallCard, QuestionStatus, SearchQuery, TrackedQuestion};
use uuid::Uuid;

const WRAP_UP_CUES: &[&str] = &[
    "hard stop", "wrap up", "few minutes left", "before we drop",
    "anything else", "top of the hour", "gotta run",
];

pub fn is_interrogative(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.ends_with('?') {
        return true;
    }
    let low = trimmed.to_ascii_lowercase();
    ["what ", "when ", "where ", "how ", "who ", "why ", "did we ", "do we ", "can you ", "could you "]
        .iter()
        .any(|p| low.starts_with(p))
}

pub fn extract_recall_query(question: &str) -> String {
    extract_meaningful_keywords(question).into_iter().take(8).collect::<Vec<_>>().join(" ")
}

/// Automatically recalls vault answers when the remote channel asks a domain question.
pub async fn silent_ear_recall(
    retriever: &HybridRetriever,
    question: &str,
) -> Option<CurveballRecallCard> {
    if !is_interrogative(question) {
        return None;
    }
    let clean_query = extract_recall_query(question);
    if clean_query.len() < 4 {
        return None;
    }
    let results = retriever.search(&SearchQuery::new_text(clean_query)).await.ok()?;
    let top = results.into_iter().find(|r| r.score >= 0.015 && !r.snippet.trim().is_empty())?;
    Some(CurveballRecallCard {
        question_text: question.trim().to_string(),
        answer_excerpt: top.snippet,
        source_file: top.file_name,
        asset_id: top.asset_id,
        timestamp_or_page: top.timestamp_or_page,
        score: top.score,
    })
}

#[derive(Default)]
pub struct QuestionTracker {
    items: Vec<TrackedQuestion>,
}

impl QuestionTracker {
    pub fn track_local_question(&mut self, asked_at_sec: f64, text: &str) -> Option<&TrackedQuestion> {
        if !is_interrogative(text) || extract_meaningful_keywords(text).is_empty() {
            return None;
        }
        self.items.push(TrackedQuestion {
            id: Uuid::new_v4(),
            asked_at_sec,
            question_text: text.trim().to_string(),
            status: QuestionStatus::Open,
        });
        self.items.last()
    }

    pub fn observe_remote_response(&mut self, response: &str) {
        let resp_kw = extract_meaningful_keywords(response);
        if resp_kw.is_empty() {
            return;
        }
        for q in &mut self.items {
            if q.status == QuestionStatus::Addressed {
                continue;
            }
            let q_kw = extract_meaningful_keywords(&q.question_text);
            if q_kw.is_empty() {
                continue;
            }
            let hits = q_kw.iter().filter(|k| resp_kw.contains(k)).count();
            if hits * 5 >= q_kw.len() * 2 {
                q.status = QuestionStatus::Addressed;
            } else if response.split_whitespace().count() >= 12 {
                q.status = QuestionStatus::UnresolvedCheck;
            }
        }
    }

    pub fn check_wrapup_rescue(&self, transcript: &str, minute_in_hour: u32) -> Vec<TrackedQuestion> {
        let low = transcript.to_ascii_lowercase();
        let cue = WRAP_UP_CUES.iter().any(|c| low.contains(c));
        let near_boundary = minute_in_hour % 30 >= 25;
        if !cue && !near_boundary {
            return Vec::new();
        }
        self.unresolved_items()
    }

    pub fn unresolved_items(&self) -> Vec<TrackedQuestion> {
        self.items
            .iter()
            .filter(|q| q.status != QuestionStatus::Addressed)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_unaddressed_questions_until_wrapup_rescue() {
        let mut tracker = QuestionTracker::default();
        tracker.track_local_question(30.0, "What is the security audit timeline and Q4 budget?");
        tracker.observe_remote_response("We love the product roadmap and look forward to collaborating across teams very soon.");
        let rescue = tracker.check_wrapup_rescue("I have a hard stop in two minutes.", 15);
        assert_eq!(rescue.len(), 1);
        assert_eq!(rescue[0].status, QuestionStatus::UnresolvedCheck);

        tracker.observe_remote_response("The security audit timeline is November and Q4 budget is $40k.");
        assert!(tracker.unresolved_items().is_empty());
    }
}
