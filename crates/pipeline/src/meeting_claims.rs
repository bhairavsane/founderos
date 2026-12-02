use crate::ingestion::IngestionPipeline;
use crate::rag_grounding::extract_meaningful_keywords;
use crate::retrieval::HybridRetriever;
use founderos_domain::{Asset, Chunk, ContradictionAlert, MeetingSegment, SearchQuery};
use uuid::Uuid;

const DEICTIC_PHRASES: &[&str] = &[
    "look at this", "this slide", "this row", "right here",
    "on screen", "this chart", "this number", "this diagram", "this code",
];

const CLAIM_KEYWORDS: &[&str] = &[
    "$", "%", "sla", "msa", "contract", "cap", "minimum", "annual",
    "deadline", "agreed", "last time", "q1", "q2", "q3", "q4",
];

pub fn has_deictic_cue(transcript: &str) -> bool {
    let low = transcript.to_ascii_lowercase();
    DEICTIC_PHRASES.iter().any(|p| low.contains(p))
}

pub fn extract_numeric_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.split_whitespace() {
        let cleaned: String = raw
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '%')
            .collect();
        let has_digit = cleaned.chars().any(|c| c.is_ascii_digit());
        if has_digit && cleaned.len() >= 2 {
            let norm = cleaned.trim_end_matches('.').to_string();
            if !norm.is_empty() && !out.contains(&norm) {
                out.push(norm);
            }
        }
    }
    out
}

pub fn is_verifiable_claim(transcript: &str) -> bool {
    let low = transcript.to_ascii_lowercase();
    let has_num = !extract_numeric_tokens(transcript).is_empty();
    let has_kw = CLAIM_KEYWORDS.iter().any(|k| low.contains(k));
    has_num || has_kw
}

/// Checks spoken claims against indexed local records and flags numeric discrepancies.
pub async fn verify_claim_against_vault(
    retriever: &HybridRetriever,
    transcript: &str,
    exclude_asset_id: Option<Uuid>,
) -> Option<ContradictionAlert> {
    if !is_verifiable_claim(transcript) {
        return None;
    }
    let query_terms = extract_meaningful_keywords(transcript).into_iter().take(6).collect::<Vec<_>>().join(" ");
    if query_terms.len() < 4 {
        return None;
    }
    let hits = retriever.search(&SearchQuery::new_text(query_terms)).await.ok()?;
    let spoken_nums = extract_numeric_tokens(transcript);
    for hit in hits {
        if exclude_asset_id.is_some_and(|ex| ex == hit.asset_id) {
            continue;
        }
        let vault_nums = extract_numeric_tokens(&hit.snippet);
        if !spoken_nums.is_empty() && !vault_nums.is_empty() {
            let mismatch = spoken_nums.iter().any(|sn| !vault_nums.contains(sn));
            if mismatch {
                return Some(ContradictionAlert {
                    spoken_claim: transcript.trim().to_string(),
                    evidence_file: hit.file_name,
                    evidence_excerpt: hit.snippet,
                    asset_id: hit.asset_id,
                    chunk_id: hit.chunk_id,
                    timestamp_or_page: hit.timestamp_or_page,
                    note: format!(
                        "Spoken figure ({}) differs from indexed record ({}).",
                        spoken_nums.join(", "),
                        vault_nums.join(", ")
                    ),
                });
            }
        }
    }
    None
}

/// Binds captured conferencing-window keyframes to transcript segments via interval overlap.
pub fn bind_deictic_keyframes(segments: &mut [MeetingSegment], keyframes: &[(f64, String)]) {
    for seg in segments.iter_mut() {
        if !has_deictic_cue(&seg.transcript) && seg.keyframe_path.is_some() {
            continue;
        }
        if let Some((_, path)) = keyframes.iter().find(|(ts, _)| *ts < seg.end_sec && (*ts + 2.5) > seg.start_sec) {
            if has_deictic_cue(&seg.transcript) || seg.keyframe_path.is_none() {
                seg.keyframe_path = Some(path.clone());
            }
        }
    }
}

/// Checks numeric claims in decks/docs against existing vault records (e.g. .xlsx models).
pub async fn verify_document_claims(
    retriever: &HybridRetriever,
    asset_id: Uuid,
    file_name: &str,
    text: &str,
) -> Vec<ContradictionAlert> {
    let low = file_name.to_ascii_lowercase();
    if !["pptx", "pdf", "docx", "key", "md"].iter().any(|e| low.ends_with(e)) {
        return Vec::new();
    }
    let mut alerts = Vec::new();
    for line in text.split(['.', '\n']).map(str::trim).filter(|l| l.len() >= 12 && is_verifiable_claim(l)).take(4) {
        if let Some(alert) = verify_claim_against_vault(retriever, line, Some(asset_id)).await {
            alerts.push(alert);
            if alerts.len() >= 3 { break; }
        }
    }
    alerts
}

pub(crate) async fn annotate_doc_contradictions(pipeline: &IngestionPipeline, asset: &mut Asset, chunks: &[Chunk]) {
    let retriever = HybridRetriever::new(pipeline.storage().clone(), pipeline.vector_repo().clone(), pipeline.provider().clone());
    let joined: String = chunks.iter().take(6).filter_map(|c| c.text_content.as_deref()).collect::<Vec<_>>().join("\n");
    let alerts = verify_document_claims(&retriever, asset.id, &asset.file_name, &joined).await;
    if !alerts.is_empty() {
        asset.metadata["contradictions"] = serde_json::json!(alerts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use founderos_domain::SpeakerChannel;

    #[test]
    fn detects_deictic_cues_numeric_tokens_and_binds_keyframes() {
        assert!(has_deictic_cue("Please look at this row on screen."));
        assert_eq!(extract_numeric_tokens("Quoted $43,820 with 99.9% SLA"), vec!["43820", "99.9%"]);
        let mut segs = vec![MeetingSegment {
            id: Uuid::new_v4(), meeting_id: Uuid::new_v4(), chunk_id: Uuid::new_v4(),
            speaker_channel: SpeakerChannel::Them, speaker_label: "Alex".into(),
            start_sec: 12.0, end_sec: 18.0,
            transcript: "Look at this latency spike right here.".into(),
            turn_latency_ms: None, rms_energy_ratio: None, advisory: None, keyframe_path: None,
        }];
        bind_deictic_keyframes(&mut segs, &[(14.2, "/tmp/kf_14.png".into())]);
        assert_eq!(segs[0].keyframe_path.as_deref(), Some("/tmp/kf_14.png"));
    }
}
