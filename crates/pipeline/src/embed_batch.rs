use crate::ingestion::IngestionPipeline;
use founderos_runtime::{RuntimeError, TaskType};
use founderos_storage::hash_chunk_text;
use std::collections::HashMap;

/// Resolves text embeddings using SHA-256 chunk deduplication + length-bucketed batching.
pub(crate) async fn embed_texts_cached_bucketed(
    pipeline: &IngestionPipeline,
    texts: &[String],
    task: TaskType,
    max_batch: usize,
) -> Result<Vec<Vec<f32>>, RuntimeError> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let sig = pipeline.vector_repo().active_signature();
    let hashes: Vec<String> = texts.iter().map(|t| hash_chunk_text(t)).collect();
    let cached = pipeline.storage().lookup_embed_cache(&hashes, sig).unwrap_or_default();

    let mut out: Vec<Option<Vec<f32>>> = vec![None; texts.len()];
    let mut miss_indices: Vec<usize> = Vec::new();
    let mut seen_miss: HashMap<&str, usize> = HashMap::new();
    let mut dup_links: Vec<(usize, usize)> = Vec::new();

    for (i, h) in hashes.iter().enumerate() {
        if let Some(vec) = cached.get(h) {
            out[i] = Some(vec.clone());
        } else if let Some(&first_idx) = seen_miss.get(h.as_str()) {
            dup_links.push((i, first_idx));
        } else {
            seen_miss.insert(h.as_str(), i);
            miss_indices.push(i);
        }
    }

    if !miss_indices.is_empty() {
        // Length-bucketing eliminates padding waste inside transformer batches on CPU & GPU.
        miss_indices.sort_by_key(|&idx| texts[idx].len());
        let batch_cap = max_batch.max(1);
        let mut to_cache: Vec<(String, Vec<f32>)> = Vec::with_capacity(miss_indices.len());
        for group in miss_indices.chunks(batch_cap) {
            let batch_texts: Vec<String> = group.iter().map(|&idx| texts[idx].clone()).collect();
            let vecs = pipeline.provider().embed_text_batch(&batch_texts, task).await?;
            if vecs.len() != group.len() {
                return Err(RuntimeError::Embedding(format!(
                    "Batch size mismatch: expected {}, got {}",
                    group.len(),
                    vecs.len()
                )));
            }
            for (&orig_idx, vec) in group.iter().zip(vecs) {
                to_cache.push((hashes[orig_idx].clone(), vec.clone()));
                out[orig_idx] = Some(vec);
            }
        }
        let cache_refs: Vec<(String, &[f32])> = to_cache.iter().map(|(h, v)| (h.clone(), v.as_slice())).collect();
        let _ = pipeline.storage().store_embed_cache(&cache_refs, sig);
    }

    for (dup_idx, src_idx) in dup_links {
        out[dup_idx] = out[src_idx].clone();
    }
    out.into_iter()
        .map(|opt| opt.ok_or_else(|| RuntimeError::Embedding("Missing embedded vector".into())))
        .collect()
}
