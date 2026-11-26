use crate::error::PipelineError;
use crate::snippet_extract::{extract_readable_snippet, is_corrupt_or_binary_text};
use founderos_domain::{calculate_rrf_score, MatchType, SearchQuery, SearchResult};
use founderos_runtime::{InferenceProvider, TaskType};
use founderos_storage::{SqliteStorage, VectorRepository};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use uuid::Uuid;

pub struct HybridRetriever {
    storage: SqliteStorage,
    vector_repo: Arc<dyn VectorRepository>,
    provider: Arc<dyn InferenceProvider>,
}

impl HybridRetriever {
    pub fn new(
        storage: SqliteStorage,
        vector_repo: Arc<dyn VectorRepository>,
        provider: Arc<dyn InferenceProvider>,
    ) -> Self {
        Self {
            storage,
            vector_repo,
            provider,
        }
    }

    pub fn storage(&self) -> &SqliteStorage {
        &self.storage
    }

    pub async fn search(&self, query: &SearchQuery) -> Result<Vec<SearchResult>, PipelineError> {
        let text_query = match query.text {
            Some(ref t) if !t.trim().is_empty() => t.trim(),
            _ => return Ok(Vec::new()),
        };

        let mut rrf_ranks: HashMap<Uuid, Vec<(f32, usize)>> = HashMap::new();
        let mut chunk_assets: HashMap<Uuid, Uuid> = HashMap::new();
        let mut chunk_snippets: HashMap<Uuid, String> = HashMap::new();
        let mut chunk_types: HashMap<Uuid, MatchType> = HashMap::new();

        // 1. Run Embedding + FTS5 concurrently so Search never blocks serially on cold embed calls.
        let mut fts_results = Vec::new();
        let query_vec_opt = if let Some(ref media) = query.media_bytes {
            let mod_type = query
                .target_modalities
                .first()
                .copied()
                .unwrap_or(founderos_domain::Modality::Image);
            self.provider
                .embed_media(media, mod_type, TaskType::SearchQuery)
                .await
                .ok()
        } else {
            let st_clone = self.storage.clone();
            let q_owned = text_query.to_string();
            let fts_limit = query.limit;
            let fts_fut = tokio::task::spawn_blocking(move || st_clone.search_fts(&q_owned, fts_limit));
            let embed_fut = self.provider.embed_text(text_query, TaskType::SearchQuery);
            let (emb_res, fts_join) = tokio::join!(embed_fut, fts_fut);
            if let Ok(Ok(hits)) = fts_join {
                fts_results = hits;
            }
            emb_res.ok()
        };

        // 2. Single-pass vector scan when all modalities are targeted (instead of 4x full scans).
        if let Some(ref query_vec) = query_vec_opt {
            let filters: Vec<Option<founderos_domain::Modality>> =
                if query.target_modalities.len() >= 4 {
                    vec![None]
                } else {
                    query.target_modalities.iter().copied().map(Some).collect()
                };
            for mod_filter in filters {
                if let Ok(vec_results) = self
                    .vector_repo
                    .search_vectors(query_vec, mod_filter, query.limit)
                    .await
                {
                    for (rank, res) in vec_results.into_iter().enumerate() {
                        if res.score < 0.25 {
                            continue;
                        }
                        rrf_ranks
                            .entry(res.chunk_id)
                            .or_default()
                            .push((1.0, rank + 1));
                        chunk_assets.insert(res.chunk_id, res.asset_id);
                        chunk_types.insert(res.chunk_id, MatchType::VectorSemantic);
                    }
                }
            }
        }

        if query.media_bytes.is_some() {
            fts_results = self
                .storage
                .search_fts(text_query, query.limit)
                .unwrap_or_default();
        }

        for (rank, (chunk_id, asset_id, _score, snippet)) in fts_results.into_iter().enumerate() {
            rrf_ranks.entry(chunk_id).or_default().push((3.0, rank + 1));
            chunk_assets.insert(chunk_id, asset_id);
            chunk_snippets.insert(chunk_id, snippet);
            chunk_types
                .entry(chunk_id)
                .and_modify(|t| *t = MatchType::HybridFused)
                .or_insert(MatchType::LexicalFts);
        }

        // 3. Compute RRF Scores & Fetch Asset Details
        let mut final_results = Vec::new();
        for (chunk_id, ranks) in rrf_ranks {
            let score = calculate_rrf_score(&ranks, 60.0);
            let asset_id = match chunk_assets.get(&chunk_id) {
                Some(id) => *id,
                None => continue,
            };
            let asset = self
                .storage
                .get_asset(&asset_id)
                .map_err(|e| PipelineError::Search(e.to_string()))?
                .ok_or_else(|| PipelineError::Search("Asset not found".to_string()))?;

            if is_bloat_asset_name(&asset.file_name, &asset.file_path) {
                continue;
            }

            let raw_snippet = match chunk_snippets.remove(&chunk_id) {
                Some(s) => s,
                None => self
                    .storage
                    .get_chunk_text(&chunk_id)
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| format!("{}: matching segment", asset.file_name)),
            };
            if is_corrupt_or_binary_text(&raw_snippet) {
                continue;
            }
            let cleaned = extract_readable_snippet(&raw_snippet, text_query, 240);
            let snippet = if cleaned.is_empty() {
                asset.file_name.clone()
            } else {
                cleaned
            };

            let match_type = chunk_types
                .get(&chunk_id)
                .copied()
                .unwrap_or(MatchType::VectorSemantic);

            let timestamp_or_page = match self.storage.get_chunk_location(&chunk_id) {
                Ok((Some(page), _, _)) => Some(format!("Page {page}")),
                Ok((_, Some(start), Some(end))) => {
                    let s_min = (start / 60.0).floor() as u32;
                    let s_sec = (start % 60.0).floor() as u32;
                    let e_min = (end / 60.0).floor() as u32;
                    let e_sec = (end % 60.0).floor() as u32;
                    Some(format!("{s_min:02}:{s_sec:02} - {e_min:02}:{e_sec:02}"))
                }
                Ok((_, Some(start), None)) => {
                    let s_min = (start / 60.0).floor() as u32;
                    let s_sec = (start % 60.0).floor() as u32;
                    Some(format!("{s_min:02}:{s_sec:02}"))
                }
                _ => None,
            };

            final_results.push(SearchResult {
                asset_id,
                chunk_id,
                file_path: asset.file_path,
                file_name: asset.file_name,
                modality: founderos_domain::Modality::from_mime_type(&asset.mime_type),
                snippet,
                timestamp_or_page,
                score,
                match_type,
            });
        }

        final_results.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut seen_paths = HashSet::new();
        final_results.retain(|r| seen_paths.insert(r.file_path.to_ascii_lowercase()));
        final_results.truncate(query.limit);
        Ok(final_results)
    }
}

fn is_bloat_asset_name(file_name: &str, file_path: &str) -> bool {
    let lower_name = file_name.to_ascii_lowercase();
    let lower_path = file_path.to_ascii_lowercase();
    lower_name.ends_with(".pyc")
        || lower_name.ends_with(".pyo")
        || matches!(
            lower_name.as_str(),
            "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml" | "cargo.lock"
        )
        || lower_path.contains("\\venv\\")
        || lower_path.contains("/venv/")
        || lower_path.contains("\\site-packages\\")
        || lower_path.contains("/site-packages/")
}
