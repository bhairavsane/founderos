use crate::rag_formatter::{check_evidence_sufficiency, EvidenceSufficiency};
use founderos_domain::{MatchType, SearchResult, SourceChunk};
use std::collections::HashSet;

const MIN_SEMANTIC_COSINE_FOR_ASK: f32 = 0.35;

const STOPWORDS: &[&str] = &[
    "about", "all", "and", "any", "are", "can", "could", "did", "do", "does",
    "for", "from", "had", "has", "have", "here", "how", "in", "into", "is",
    "it", "its", "list", "me", "my", "of", "on", "or", "our", "please",
    "show", "some", "tell", "that", "the", "their", "there", "these", "they",
    "this", "to", "us", "was", "we", "were", "what", "when", "where", "which",
    "who", "why", "will", "with", "would", "you", "your",
];

pub fn extract_meaningful_keywords(question: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in question.split(|c: char| !c.is_alphanumeric()) {
        let low = raw.to_ascii_lowercase();
        if low.len() < 2 || STOPWORDS.contains(&low.as_str()) {
            continue;
        }
        if seen.insert(low.clone()) {
            out.push(low);
        }
    }
    out
}

pub fn evaluate_ask_grounding(
    question: &str,
    results: &[SearchResult],
    chunks: &[SourceChunk],
) -> EvidenceSufficiency {
    match check_evidence_sufficiency(chunks) {
        EvidenceSufficiency::Sufficient => {}
        other => return other,
    }

    let max_semantic = results
        .iter()
        .filter_map(|r| r.semantic_score)
        .fold(0.0f32, f32::max);
    let has_lexical = results
        .iter()
        .any(|r| matches!(r.match_type, MatchType::LexicalFts | MatchType::HybridFused));

    let keywords = extract_meaningful_keywords(question);
    if keywords.is_empty() {
        return EvidenceSufficiency::Sufficient;
    }

    let mut max_kw_in_chunk = 0usize;
    let mut all_covered: HashSet<&str> = HashSet::new();
    for chunk in chunks {
        let hay = format!("{} {}", chunk.display_name, chunk.excerpt).to_ascii_lowercase();
        let mut hits = 0usize;
        for kw in &keywords {
            let needle = if kw.len() >= 5 { &kw[..kw.len() - 1] } else { kw.as_str() };
            if hay.contains(needle) {
                hits += 1;
                all_covered.insert(kw.as_str());
            }
        }
        max_kw_in_chunk = max_kw_in_chunk.max(hits);
    }

    if !has_lexical && max_semantic < MIN_SEMANTIC_COSINE_FOR_ASK {
        return EvidenceSufficiency::WeakEvidence { top_score: max_semantic };
    }
    if max_semantic >= MIN_SEMANTIC_COSINE_FOR_ASK {
        return EvidenceSufficiency::Sufficient;
    }
    let min_required = if keywords.len() >= 2 { 2 } else { 1 };
    if max_kw_in_chunk < min_required && all_covered.len() < keywords.len() {
        return EvidenceSufficiency::WeakEvidence { top_score: chunks[0].score };
    }
    EvidenceSufficiency::Sufficient
}

pub fn looks_like_refusal(answer: &str) -> bool {
    let low = answer.trim().to_ascii_lowercase();
    if low.is_empty() {
        return true;
    }
    const REFUSAL_PREFIXES: &[&str] = &[
        "i could not find",
        "could not find enough detail",
        "do not contain enough detail",
        "no grounded evidence found",
        "no relevant records found",
        "do not mention any",
        "cannot answer from the provided",
        "i found ",
    ];
    if low.starts_with("i found ") && low.contains("no text to answer from") {
        return true;
    }
    REFUSAL_PREFIXES[..REFUSAL_PREFIXES.len() - 1]
        .iter()
        .any(|p| low.contains(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use founderos_domain::Modality;
    use uuid::Uuid;

    fn mk_res(score: f32, sem: Option<f32>, mt: MatchType, name: &str, snip: &str) -> (SearchResult, SourceChunk) {
        let sr = SearchResult {
            asset_id: Uuid::nil(),
            chunk_id: Uuid::nil(),
            file_path: format!("/tmp/{name}"),
            file_name: name.into(),
            modality: Modality::Text,
            snippet: snip.into(),
            timestamp_or_page: None,
            score,
            semantic_score: sem,
            match_type: mt,
            duplicate_count: 1,
        };
        let sc = SourceChunk {
            chunk_id: "c1".into(),
            asset_id: "a1".into(),
            file_path: format!("/tmp/{name}"),
            display_name: name.into(),
            modality: Modality::Text,
            page_number: None,
            timestamp_start: None,
            timestamp_end: None,
            excerpt: snip.into(),
            score,
        };
        (sr, sc)
    }

    #[test]
    fn rejects_weak_rrf_rank1_and_single_word_incidental_match() {
        let (sr1, sc1) = mk_res(0.0164, Some(0.24), MatchType::VectorSemantic, "useWebcamRecording.ts", "requestWebcamAccess()");
        assert!(matches!(
            evaluate_ask_grounding("any backend engineer resume we have?", &[sr1], &[sc1]),
            EvidenceSufficiency::WeakEvidence { .. }
        ));

        let (sr2, sc2) = mk_res(0.049, None, MatchType::LexicalFts, "COPY_SNAPSHOT.json", "\"Submit your resume today\"");
        assert!(matches!(
            evaluate_ask_grounding("any backend engineer resume we have?", &[sr2], &[sc2]),
            EvidenceSufficiency::WeakEvidence { .. }
        ));
    }

    #[test]
    fn passes_when_multi_keyword_or_strong_semantic_match_present() {
        let (sr, sc) = mk_res(0.049, None, MatchType::LexicalFts, "candidate_cv.pdf", "Senior Backend Engineer resume: Rust and PostgreSQL.");
        assert!(matches!(
            evaluate_ask_grounding("any backend engineer resume we have?", &[sr], &[sc]),
            EvidenceSufficiency::Sufficient
        ));
    }

    #[test]
    fn detects_refusal_responses_cleanly() {
        assert!(looks_like_refusal("I could not find enough detail in these files to answer completely."));
        assert!(!looks_like_refusal("Yes, Alice is a Senior Backend Engineer [1]."));
    }
}
