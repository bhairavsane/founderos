use crate::error::PipelineError;
use crate::ingestion::IngestionPipeline;
use founderos_domain::{Modality, VectorRecord};
use founderos_runtime::{RuntimeError, TaskType};
use founderos_storage::PendingEmbedChunk;
use std::time::Duration;
use uuid::Uuid;

fn is_transient_error(err: &RuntimeError) -> bool {
    matches!(err, RuntimeError::OllamaConnection(_))
}

async fn commit_recs(pipeline: &IngestionPipeline, recs: Vec<VectorRecord>) -> Result<usize, PipelineError> {
    let count = pipeline
        .storage()
        .mark_chunks_embedded(&recs)
        .map_err(|e| PipelineError::Extraction(e.to_string()))?;
    pipeline
        .vector_repo()
        .insert_vectors(&recs)
        .await
        .map_err(|e| PipelineError::Extraction(e.to_string()))?;
    Ok(count)
}

async fn isolate_poisoned_batch(
    pipeline: &IngestionPipeline,
    pending: Vec<PendingEmbedChunk>,
) -> Result<usize, PipelineError> {
    let sig = pipeline.vector_repo().active_signature();
    let mut recs = Vec::new();
    let mut bad_ids: Vec<Uuid> = Vec::new();
    for item in pending {
        match pipeline.provider().embed_text(&item.text_content, TaskType::DocumentChunk).await {
            Ok(vec) => match VectorRecord::new(item.chunk_id, item.asset_id, Modality::Text, sig, vec) {
                Ok(rec) => recs.push(rec),
                Err(_) => bad_ids.push(item.chunk_id),
            },
            Err(e) if is_transient_error(&e) => return Err(PipelineError::Extraction(e.to_string())),
            Err(_) => bad_ids.push(item.chunk_id),
        }
    }
    let _ = pipeline.storage().mark_chunks_embed_failed(&bad_ids);
    if recs.is_empty() { Ok(0) } else { commit_recs(pipeline, recs).await }
}

/// Drains pending text chunks in bounded WAL batches without infinite poison-pill retries.
pub(crate) async fn backfill_pending_batch(
    pipeline: &IngestionPipeline,
    batch_limit: usize,
) -> Result<usize, PipelineError> {
    let limit = batch_limit.max(1);
    let mut total_done = 0usize;
    loop {
        let pending = pipeline
            .storage()
            .list_pending_embed_chunks(limit)
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;
        if pending.is_empty() {
            break;
        }
        let batch_len = pending.len();
        let texts: Vec<String> = pending.iter().map(|p| p.text_content.clone()).collect();
        let batch_done = match crate::embed_batch::embed_texts_cached_bucketed(pipeline, &texts, TaskType::DocumentChunk, limit).await {
            Ok(vecs) if vecs.len() == pending.len() => {
                let sig = pipeline.vector_repo().active_signature();
                let mut recs = Vec::with_capacity(pending.len());
                let mut bad_ids = Vec::new();
                for (item, vec) in pending.into_iter().zip(vecs) {
                    match VectorRecord::new(item.chunk_id, item.asset_id, Modality::Text, sig, vec) {
                        Ok(rec) => recs.push(rec),
                        Err(_) => bad_ids.push(item.chunk_id),
                    }
                }
                let _ = pipeline.storage().mark_chunks_embed_failed(&bad_ids);
                if recs.is_empty() { 0 } else { commit_recs(pipeline, recs).await? }
            }
            Ok(_) => isolate_poisoned_batch(pipeline, pending).await?,
            Err(e) if is_transient_error(&e) => return Err(PipelineError::Extraction(e.to_string())),
            Err(_) => isolate_poisoned_batch(pipeline, pending).await?,
        };
        total_done += batch_done;
        if batch_len < limit {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    total_done += backfill_pending_memory_items(pipeline, limit).await.unwrap_or(0);
    Ok(total_done)
}

async fn backfill_pending_memory_items(pipeline: &IngestionPipeline, limit: usize) -> Result<usize, PipelineError> {
    let now = chrono::Utc::now().timestamp();
    let pending = pipeline.storage().list_pending_embed_memory_items(now, limit).map_err(|e| PipelineError::Extraction(e.to_string()))?;
    if pending.is_empty() { return Ok(0); }
    let texts: Vec<String> = pending.iter().map(|(_, c)| c.clone()).collect();
    let vecs = pipeline.provider().embed_text_batch(&texts, TaskType::DocumentChunk).await.map_err(|e| PipelineError::Extraction(e.to_string()))?;
    if vecs.len() != pending.len() { return Ok(0); }
    let sig = pipeline.vector_repo().active_signature();
    let stored: Vec<(u64, &founderos_domain::VectorSignature, &[f32])> = pending.iter().zip(vecs.iter()).map(|((id, _), v)| (*id, sig, v.as_slice())).collect();
    let raw_entries: Vec<(u64, &[f32])> = pending.iter().zip(vecs.iter()).map(|((id, _), v)| (*id, v.as_slice())).collect();
    let n = pipeline.storage().mark_memory_items_embedded(&stored).map_err(|e| PipelineError::Extraction(e.to_string()))?;
    let _ = pipeline.vector_repo().upsert_raw_vectors(&raw_entries).await;
    Ok(n)
}

/// Runs bounded exponential-backoff backfill passes (`2s`, `8s`, `30s`) to avoid hot-looping.
pub async fn backfill_with_backoff(pipeline: &IngestionPipeline, batch_limit: usize) -> Result<usize, PipelineError> {
    const COOLDOWNS_SECS: [u64; 3] = [2, 8, 30];
    let mut total = 0usize;
    for (attempt, delay) in COOLDOWNS_SECS.iter().enumerate() {
        match backfill_pending_batch(pipeline, batch_limit).await {
            Ok(n) => {
                total += n;
                if pipeline.storage().count_pending_embed_chunks().unwrap_or(0) == 0 {
                    return Ok(total);
                }
            }
            Err(e) if attempt + 1 >= COOLDOWNS_SECS.len() => return Err(e),
            Err(_) => {}
        }
        tokio::time::sleep(Duration::from_secs(*delay)).await;
    }
    Ok(total)
}
