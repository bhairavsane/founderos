use crate::error::PipelineError;
use crate::retrieval_lexical::{hydrate_candidates, search_lexical_fast_with, RankedCandidate};
use crate::retrieval_semantic::search_semantic_with;
use founderos_domain::{calculate_rrf_score, MatchType, Modality, SearchQuery, SearchResult};
use founderos_runtime::{InferenceProvider, TaskType};
use founderos_storage::{SqliteStorage, VectorRepository};
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

pub use crate::retrieval_lexical::SearchHit;
pub use crate::retrieval_semantic::SemanticOutcome;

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
        Self { storage, vector_repo, provider }
    }

    pub fn storage(&self) -> &SqliteStorage {
        &self.storage
    }

    pub async fn search_lexical_fast(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>, PipelineError> {
        search_lexical_fast_with(&self.storage, query, &[], limit).await
    }

    pub async fn search_lexical_fast_for(
        &self,
        query: &str,
        modalities: &[Modality],
        limit: usize,
    ) -> Result<Vec<SearchHit>, PipelineError> {
        search_lexical_fast_with(&self.storage, query, modalities, limit).await
    }

    pub async fn search_semantic(&self, query: &str, limit: usize) -> Result<SemanticOutcome, PipelineError> {
        search_semantic_with(&self.storage, &self.vector_repo, &self.provider, query, &[], limit).await
    }

    pub async fn search_semantic_for(
        &self,
        query: &str,
        modalities: &[Modality],
        limit: usize,
    ) -> Result<SemanticOutcome, PipelineError> {
        search_semantic_with(&self.storage, &self.vector_repo, &self.provider, query, modalities, limit).await
    }

    pub async fn search(&self, query: &SearchQuery) -> Result<Vec<SearchResult>, PipelineError> {
        let text_query = match query.text {
            Some(ref t) if !t.trim().is_empty() => t.trim(),
            _ => return Ok(Vec::new()),
        };

        let mut fts_results = Vec::new();
        let query_vec_opt = if let Some(ref media) = query.media_bytes {
            let mod_type = query.target_modalities.first().copied().unwrap_or(Modality::Image);
            self.provider.embed_media(media, mod_type, TaskType::SearchQuery).await.ok()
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

        let mut rrf_ranks: HashMap<Uuid, Vec<(f32, usize)>> = HashMap::new();
        let mut chunk_assets: HashMap<Uuid, Uuid> = HashMap::new();
        let mut chunk_snippets: HashMap<Uuid, String> = HashMap::new();
        let mut chunk_types: HashMap<Uuid, MatchType> = HashMap::new();
        let mut chunk_semantic: HashMap<Uuid, f32> = HashMap::new();

        if let Some(ref query_vec) = query_vec_opt {
            let filters: Vec<Option<Modality>> = if query.target_modalities.len() >= 4 {
                vec![None]
            } else {
                query.target_modalities.iter().copied().map(Some).collect()
            };
            for mod_filter in filters {
                if let Ok(vec_results) = self.vector_repo.search_vectors(query_vec, mod_filter, query.limit).await {
                    for (rank, res) in vec_results.into_iter().enumerate() {
                        if res.score < 0.25 { continue; }
                        rrf_ranks.entry(res.chunk_id).or_default().push((1.0, rank + 1));
                        chunk_assets.insert(res.chunk_id, res.asset_id);
                        chunk_semantic
                            .entry(res.chunk_id)
                            .and_modify(|s| *s = s.max(res.score))
                            .or_insert(res.score);
                        chunk_types.insert(res.chunk_id, MatchType::VectorSemantic);
                    }
                }
            }
        }

        if query.media_bytes.is_some() {
            fts_results = self.storage.search_fts(text_query, query.limit).unwrap_or_default();
        }
        for (rank, (chunk_id, asset_id, _score, snippet)) in fts_results.into_iter().enumerate() {
            rrf_ranks.entry(chunk_id).or_default().push((3.0, rank + 1));
            chunk_assets.insert(chunk_id, asset_id);
            chunk_snippets.insert(chunk_id, snippet);
            chunk_types.entry(chunk_id).and_modify(|t| *t = MatchType::HybridFused).or_insert(MatchType::LexicalFts);
        }

        let candidates: Vec<RankedCandidate> = rrf_ranks
            .into_iter()
            .filter_map(|(chunk_id, ranks)| {
                let asset_id = *chunk_assets.get(&chunk_id)?;
                Some(RankedCandidate {
                    chunk_id,
                    asset_id,
                    score: calculate_rrf_score(&ranks, 60.0),
                    semantic_score: chunk_semantic.get(&chunk_id).copied(),
                    match_type: chunk_types.get(&chunk_id).copied().unwrap_or(MatchType::VectorSemantic),
                    raw_snippet: chunk_snippets.remove(&chunk_id),
                })
            })
            .collect();

        let storage_clone = self.storage.clone();
        let q_owned = text_query.to_string();
        let limit = query.limit;
        tokio::task::spawn_blocking(move || hydrate_candidates(&storage_clone, candidates, &q_owned, &[], limit))
            .await
            .map_err(|e| PipelineError::Search(e.to_string()))?
    }
}
