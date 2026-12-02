use crate::dto::{ActiveSearchStream, SearchResultDto, SearchStreamEvent};
use founderos_domain::Modality;
use founderos_pipeline::{HybridRetriever, SemanticOutcome};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::ipc::Channel;

const PHASE2_DEBOUNCE_MS: u64 = 120;
const SEARCH_LIMIT: usize = 20;

pub(crate) fn parse_modalities(modality: Option<&str>) -> Vec<Modality> {
    match modality.map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("text") => vec![Modality::Text],
        Some("image") => vec![Modality::Image],
        Some("audio") => vec![Modality::Audio],
        Some("video") => vec![Modality::Video],
        _ => vec![Modality::Text, Modality::Image, Modality::Audio, Modality::Video],
    }
}

pub(crate) fn map_hit_dto(r: founderos_domain::SearchResult) -> SearchResultDto {
    SearchResultDto {
        id: r.chunk_id.to_string(),
        asset_id: r.asset_id.to_string(),
        file_name: r.file_name,
        file_path: r.file_path,
        modality: r.modality,
        snippet: r.snippet,
        timestamp_or_page: r.timestamp_or_page,
        score: r.score,
        match_type: r.match_type,
        duplicate_count: r.duplicate_count.max(1),
    }
}

fn begin_request(state: &ActiveSearchStream, request_id: u64) {
    state.latest_request_id.store(request_id, Ordering::SeqCst);
    if let Ok(mut guard) = state.phase2_abort.lock() {
        if let Some(handle) = guard.take() {
            handle.abort();
        }
    }
}

#[tauri::command]
pub async fn search_stream(
    query: String,
    request_id: u64,
    modality: Option<String>,
    on_event: Channel<SearchStreamEvent>,
    retriever: tauri::State<'_, Arc<HybridRetriever>>,
    search_state: tauri::State<'_, ActiveSearchStream>,
) -> Result<(), String> {
    begin_request(&search_state, request_id);
    if query.trim().is_empty() {
        let _ = on_event.send(SearchStreamEvent::Phase1 { request_id, hits: Vec::new(), elapsed_ms: 0 });
        let _ = on_event.send(SearchStreamEvent::Done { request_id });
        return Ok(());
    }

    let modalities = parse_modalities(modality.as_deref());
    let t1 = std::time::Instant::now();
    let lexical = retriever
        .search_lexical_fast_for(&query, &modalities, SEARCH_LIMIT)
        .await
        .map_err(|e| e.to_string())?;
    let p1_elapsed = t1.elapsed().as_millis() as u64;

    if search_state.latest_request_id.load(Ordering::SeqCst) != request_id {
        return Ok(());
    }
    let _ = on_event.send(SearchStreamEvent::Phase1 {
        request_id,
        hits: lexical.into_iter().map(map_hit_dto).collect(),
        elapsed_ms: p1_elapsed,
    });

    let ret = retriever.inner().clone();
    let latest = search_state.latest_request_id.clone();
    let handle = tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(PHASE2_DEBOUNCE_MS)).await;
        if latest.load(Ordering::SeqCst) != request_id {
            return;
        }
        let t2 = std::time::Instant::now();
        match ret.search_semantic_for(&query, &modalities, SEARCH_LIMIT).await {
            Ok(SemanticOutcome::Hits(hits)) if latest.load(Ordering::SeqCst) == request_id => {
                let _ = on_event.send(SearchStreamEvent::Phase2 {
                    request_id,
                    hits: hits.into_iter().map(map_hit_dto).collect(),
                    elapsed_ms: t2.elapsed().as_millis() as u64,
                });
            }
            Ok(SemanticOutcome::Offline { reason }) if latest.load(Ordering::SeqCst) == request_id => {
                let _ = on_event.send(SearchStreamEvent::SemanticUnavailable { request_id, reason });
            }
            Err(err) if latest.load(Ordering::SeqCst) == request_id => {
                let _ = on_event.send(SearchStreamEvent::SemanticUnavailable {
                    request_id,
                    reason: err.to_string(),
                });
            }
            _ => {}
        }
        if latest.load(Ordering::SeqCst) == request_id {
            let _ = on_event.send(SearchStreamEvent::Done { request_id });
        }
    });

    if let Ok(mut guard) = search_state.phase2_abort.lock() {
        if search_state.latest_request_id.load(Ordering::SeqCst) == request_id {
            *guard = Some(handle.abort_handle());
        } else {
            handle.abort();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn active_search_stream_aborts_previous_phase2_handle() {
        let state = ActiveSearchStream::default();
        let h1 = tokio::spawn(async { tokio::time::sleep(std::time::Duration::from_secs(10)).await });
        let abort_check = h1.abort_handle();
        *state.phase2_abort.lock().unwrap() = Some(h1.abort_handle());
        begin_request(&state, 2);
        assert_eq!(state.latest_request_id.load(Ordering::SeqCst), 2);
        tokio::task::yield_now().await;
        assert!(abort_check.is_finished());
    }
}
