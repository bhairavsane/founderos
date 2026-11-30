use crate::error::PipelineError;
use crate::snippet_extract::{extract_readable_snippet, is_corrupt_or_binary_text};
use founderos_domain::{calculate_rrf_score, Asset, MatchType, Modality, SearchResult};
use founderos_storage::SqliteStorage;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub type SearchHit = SearchResult;

pub(crate) struct RankedCandidate {
    pub chunk_id: Uuid,
    pub asset_id: Uuid,
    pub score: f32,
    pub semantic_score: Option<f32>,
    pub match_type: MatchType,
    pub raw_snippet: Option<String>,
}

pub(crate) async fn search_lexical_fast_with(
    storage: &SqliteStorage,
    query: &str,
    target_modalities: &[Modality],
    limit: usize,
) -> Result<Vec<SearchHit>, PipelineError> {
    let text_query = query.trim().to_string();
    if text_query.is_empty() || limit == 0 {
        return Ok(Vec::new());
    }
    let storage_clone = storage.clone();
    let mods = target_modalities.to_vec();
    tokio::task::spawn_blocking(move || {
        let fts_hits = storage_clone
            .search_fts(&text_query, limit.saturating_mul(2))
            .map_err(|e| PipelineError::Search(e.to_string()))?;
        let candidates = fts_hits
            .into_iter()
            .enumerate()
            .map(|(rank, (chunk_id, asset_id, _bm25, snippet))| RankedCandidate {
                chunk_id,
                asset_id,
                score: calculate_rrf_score(&[(3.0, rank + 1)], 60.0),
                semantic_score: None,
                match_type: MatchType::LexicalFts,
                raw_snippet: Some(snippet),
            })
            .collect();
        hydrate_candidates(&storage_clone, candidates, &text_query, &mods, limit)
    })
    .await
    .map_err(|e| PipelineError::Search(e.to_string()))?
}

pub(crate) fn hydrate_candidates(
    storage: &SqliteStorage,
    candidates: Vec<RankedCandidate>,
    query_text: &str,
    target_modalities: &[Modality],
    limit: usize,
) -> Result<Vec<SearchResult>, PipelineError> {
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let chunk_ids: Vec<Uuid> = candidates.iter().map(|c| c.chunk_id).collect();
    let asset_ids: Vec<Uuid> = candidates.iter().map(|c| c.asset_id).collect();
    let (assets_map, chunks_map) = storage
        .get_hydration_batch(&chunk_ids, &asset_ids)
        .map_err(|e| PipelineError::Search(e.to_string()))?;

    let mut hydrated = Vec::with_capacity(candidates.len());
    for cand in candidates {
        let Some(asset) = assets_map.get(&cand.asset_id) else {
            continue;
        };
        if is_bloat_asset_name(&asset.file_name, &asset.file_path) {
            continue;
        }
        let modality = Modality::from_mime_type(&asset.mime_type);
        if !target_modalities.is_empty() && !target_modalities.contains(&modality) {
            continue;
        }
        let chunk_entry = chunks_map.get(&cand.chunk_id);
        let raw_snippet = match cand.raw_snippet {
            Some(s) => s,
            None => chunk_entry.and_then(|(t, _)| t.clone()).unwrap_or_else(|| format!("{}: matching segment", asset.file_name)),
        };
        if is_corrupt_or_binary_text(&raw_snippet) {
            continue;
        }
        let cleaned = extract_readable_snippet(&raw_snippet, query_text, 240);
        let cleaned = if asset.file_name.to_ascii_lowercase().ends_with(".pdf") { crate::pdf_text_clean::clean_pdf_metadata_noise(&cleaned) } else { cleaned };
        let snippet = if cleaned.is_empty() { asset.file_name.clone() } else { cleaned };
        let clone_key = build_clone_key(asset, &snippet);
        let is_paginated = matches!(asset.file_name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).as_deref(), Some("pdf" | "docx" | "pptx"));
        let loc_label = chunk_entry.and_then(|(_, loc)| format_location_tuple((if is_paginated { loc.0 } else { None }, loc.1, loc.2)));
        let boost = crate::ranking::compute_authority_boost(query_text, &asset.file_name, &asset.file_path, &snippet);
        let boosted_score = (cand.score + boost).max(0.001);
        hydrated.push((clone_key, SearchResult {
            asset_id: cand.asset_id, chunk_id: cand.chunk_id, file_path: asset.file_path.clone(), file_name: asset.file_name.clone(),
            modality, snippet, timestamp_or_page: loc_label,
            score: boosted_score, semantic_score: cand.semantic_score, match_type: cand.match_type, duplicate_count: 1,
        }));
    }
    Ok(collapse_duplicate_hits(hydrated, limit))
}

fn build_clone_key(asset: &Asset, snippet: &str) -> String {
    let hash = asset.sha256.trim();
    if hash.len() >= 32 {
        return format!("sha:{}:{hash}", asset.file_size);
    }
    let fp: String = snippet.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase();
    let short_fp: String = fp.chars().take(120).collect();
    if !hash.is_empty() {
        format!("clone:{hash}:{}:{short_fp}", asset.file_size)
    } else {
        format!("path:{}", asset.file_path.replace('\\', "/").to_ascii_lowercase())
    }
}

fn path_cleanliness_key(file_path: &str) -> (u8, usize, String) {
    let low = file_path.replace('\\', "/").to_ascii_lowercase();
    let noisy = u8::from(low.contains("backup") || low.contains("_temp") || low.contains("copy"));
    (noisy, low.len(), low)
}

fn collapse_duplicate_hits(hydrated: Vec<(String, SearchResult)>, limit: usize) -> Vec<SearchResult> {
    let mut by_key: HashMap<String, Vec<SearchResult>> = HashMap::new();
    let mut seen_paths = HashSet::new();
    for (key, hit) in hydrated {
        let p_norm = hit.file_path.replace('\\', "/").to_ascii_lowercase();
        if !seen_paths.insert(p_norm) {
            continue;
        }
        by_key.entry(key).or_default().push(hit);
    }
    let mut results: Vec<SearchResult> = by_key
        .into_values()
        .filter_map(|mut group| {
            let count = group.len();
            group.sort_by(|a, b| {
                b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| path_cleanliness_key(&a.file_path).cmp(&path_cleanliness_key(&b.file_path)))
            });
            let mut best = group.into_iter().next()?;
            best.duplicate_count = count;
            Some(best)
        })
        .collect();
    results.sort_by(|a, b| {
        b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| path_cleanliness_key(&a.file_path).cmp(&path_cleanliness_key(&b.file_path)))
    });
    crate::version_lineage::apply_version_lineage_rerank(&mut results);
    results.truncate(limit);
    results
}

fn format_location_tuple(loc: founderos_storage::ChunkLocation) -> Option<String> {
    match loc {
        (Some(page), _, _) => Some(format!("Page {page}")),
        (_, Some(start), Some(end)) => Some(format!(
            "{:02}:{:02} - {:02}:{:02}",
            (start / 60.0).floor() as u32, (start % 60.0).floor() as u32,
            (end / 60.0).floor() as u32, (end % 60.0).floor() as u32
        )),
        (_, Some(start), None) => Some(format!("{:02}:{:02}", (start / 60.0).floor() as u32, (start % 60.0).floor() as u32)),
        _ => None,
    }
}

fn is_bloat_asset_name(file_name: &str, file_path: &str) -> bool {
    let (lower_name, lower_path) = (file_name.to_ascii_lowercase(), file_path.to_ascii_lowercase());
    lower_name.ends_with(".pyc") || lower_name.ends_with(".pyo")
        || crate::file_discovery::is_sql_dump_filename(&lower_name)
        || matches!(lower_name.as_str(), "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml" | "cargo.lock")
        || lower_path.contains("\\venv\\") || lower_path.contains("/venv/")
        || lower_path.contains("\\site-packages\\") || lower_path.contains("/site-packages/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapses_backup_clones_keeping_cleanest_shortest_path() {
        let h1 = ("sha:4096:abcd1234abcd1234abcd1234abcd1234".into(), SearchResult {
            asset_id: Uuid::new_v4(), chunk_id: Uuid::new_v4(),
            file_path: "D:/Backups/2840_temp/resume.pdf".into(), file_name: "resume.pdf".into(),
            modality: Modality::Text, snippet: "DevOps Engineer".into(), timestamp_or_page: Some("Page 1".into()),
            score: 0.05, semantic_score: None, match_type: MatchType::LexicalFts, duplicate_count: 1,
        });
        let h2 = ("sha:4096:abcd1234abcd1234abcd1234abcd1234".into(), SearchResult {
            asset_id: Uuid::new_v4(), chunk_id: Uuid::new_v4(),
            file_path: "D:/Resumes/resume.pdf".into(), file_name: "resume.pdf".into(),
            modality: Modality::Text, snippet: "DevOps Engineer".into(), timestamp_or_page: Some("Page 1".into()),
            score: 0.05, semantic_score: None, match_type: MatchType::LexicalFts, duplicate_count: 1,
        });
        let out = collapse_duplicate_hits(vec![h1, h2], 10);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].file_path, "D:/Resumes/resume.pdf");
        assert_eq!(out[0].duplicate_count, 2);
    }
}
