use crate::error::PipelineError;
use crate::retrieval_lexical::{hydrate_candidates, RankedCandidate};
use founderos_domain::{calculate_rrf_score, MatchType, Modality, SearchResult};
use founderos_runtime::{InferenceProvider, TaskType};
use founderos_storage::{SqliteStorage, VectorRepository};
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub enum SemanticOutcome {
    Hits(Vec<SearchResult>),
    Offline { reason: String },
}

pub(crate) async fn search_semantic_with(
    storage: &SqliteStorage,
    vector_repo: &Arc<dyn VectorRepository>,
    provider: &Arc<dyn InferenceProvider>,
    query: &str,
    target_modalities: &[Modality],
    limit: usize,
) -> Result<SemanticOutcome, PipelineError> {
    let text_query = query.trim();
    if text_query.is_empty() || limit == 0 {
        return Ok(SemanticOutcome::Hits(Vec::new()));
    }
    let query_vec = match provider
        .embed_strict(text_query.as_bytes(), Modality::Text, TaskType::SearchQuery)
        .await
    {
        Ok(vec) => vec,
        Err(err) => return Ok(SemanticOutcome::Offline { reason: err.to_string() }),
    };

    let filters: Vec<Option<Modality>> = if target_modalities.is_empty() || target_modalities.len() >= 4 {
        vec![None]
    } else {
        target_modalities.iter().copied().map(Some).collect()
    };

    let mut ranked: HashMap<Uuid, (Uuid, f32, f32)> = HashMap::new();
    for mod_filter in filters {
        if let Ok(vec_results) = vector_repo.search_vectors(&query_vec, mod_filter, limit).await {
            for (rank, res) in vec_results.into_iter().enumerate() {
                if res.score < 0.25 {
                    continue;
                }
                let rrf = calculate_rrf_score(&[(1.0, rank + 1)], 60.0);
                ranked
                    .entry(res.chunk_id)
                    .and_modify(|existing| {
                        existing.1 = existing.1.max(rrf);
                        existing.2 = existing.2.max(res.score);
                    })
                    .or_insert((res.asset_id, rrf, res.score));
            }
        }
    }

    let candidates: Vec<RankedCandidate> = ranked
        .into_iter()
        .map(|(chunk_id, (asset_id, score, sem))| RankedCandidate {
            chunk_id,
            asset_id,
            score,
            semantic_score: Some(sem),
            match_type: MatchType::VectorSemantic,
            raw_snippet: None,
        })
        .collect();

    let storage_clone = storage.clone();
    let q_owned = text_query.to_string();
    let mods = target_modalities.to_vec();
    let hydrated = tokio::task::spawn_blocking(move || {
        hydrate_candidates(&storage_clone, candidates, &q_owned, &mods, limit)
    })
    .await
    .map_err(|e| PipelineError::Search(e.to_string()))??;
    Ok(SemanticOutcome::Hits(hydrated))
}
