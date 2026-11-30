use founderos_domain::SearchResult;
use std::collections::HashMap;

pub fn normalize_doc_stem(name: &str) -> String {
    let base = name.rsplit_once('.').map(|(a, _)| a).unwrap_or(name).to_ascii_lowercase();
    base.split(['_', '-', ' '])
        .filter(|seg| {
            !is_version_token(seg)
                && !seg.chars().all(|c| c.is_ascii_digit())
                && !matches!(*seg, "final" | "draft" | "copy" | "old" | "new")
        })
        .collect::<Vec<_>>()
        .join("_")
}

fn is_version_token(seg: &str) -> bool {
    seg.strip_prefix('v').is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
}

pub fn extract_version_number(name: &str) -> Option<u32> {
    let base = name.rsplit_once('.').map(|(a, _)| a).unwrap_or(name).to_ascii_lowercase();
    base.split(['_', '-', ' '])
        .rev()
        .find_map(|seg| seg.strip_prefix('v').and_then(|r| r.parse::<u32>().ok()))
}

/// Down-ranks superseded versioned siblings (e.g. `Deck_v1` vs `Deck_v3`) so the latest ranks first.
pub fn apply_version_lineage_rerank(results: &mut [SearchResult]) {
    let mut max_ver: HashMap<String, u32> = HashMap::new();
    for r in results.iter() {
        let stem = normalize_doc_stem(&r.file_name);
        if stem.len() < 4 { continue; }
        if let Some(v) = extract_version_number(&r.file_name) {
            max_ver.entry(stem).and_modify(|m| *m = (*m).max(v)).or_insert(v);
        }
    }
    for r in results.iter_mut() {
        let stem = normalize_doc_stem(&r.file_name);
        if let (Some(&latest), Some(cur)) = (max_ver.get(&stem), extract_version_number(&r.file_name)) {
            if cur < latest {
                r.score *= 0.65;
            }
        }
    }
    results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
}

#[cfg(test)]
mod tests {
    use super::*;
    use founderos_domain::{MatchType, Modality};
    use uuid::Uuid;

    #[test]
    fn downranks_older_version_siblings_keeping_latest_first() {
        let make = |name: &str, score: f32| SearchResult {
            asset_id: Uuid::new_v4(), chunk_id: Uuid::new_v4(),
            file_path: format!("/decks/{name}"), file_name: name.into(),
            modality: Modality::Text, snippet: "Pricing $50k".into(), timestamp_or_page: Some("Page 1".into()),
            score, semantic_score: None, match_type: MatchType::LexicalFts, duplicate_count: 1,
        };
        let mut hits = vec![make("Pitch_Deck_v1.pptx", 0.08), make("Pitch_Deck_v3.pptx", 0.07)];
        apply_version_lineage_rerank(&mut hits);
        assert_eq!(hits[0].file_name, "Pitch_Deck_v3.pptx");
        assert_eq!(hits[1].file_name, "Pitch_Deck_v1.pptx");
        assert!(hits[0].score > hits[1].score);
    }
}
