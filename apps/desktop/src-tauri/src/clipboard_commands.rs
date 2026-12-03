use crate::clipboard_service::{now_epoch_secs, ClipboardService, ClipboardStatusPayload};
use nodra_domain::Modality;
use nodra_runtime::{HybridInferenceProvider, InferenceProvider, TaskType};
use nodra_storage::{MemoryItem, MmapVectorStore, SqliteStorage};
use serde::Serialize;
use std::collections::HashSet;
use std::sync::Arc;
use tauri::ipc::Channel;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardItemDto {
    pub id: String,
    pub kind: String,
    pub content: String,
    pub source_app: Option<String>,
    pub source_domain: Option<String>,
    pub embed_status: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ClipboardSearchEvent {
    Phase1 { request_id: u64, items: Vec<ClipboardItemDto> },
    Phase2 { request_id: u64, items: Vec<ClipboardItemDto> },
    Done { request_id: u64 },
}

fn to_dto(m: MemoryItem) -> ClipboardItemDto {
    ClipboardItemDto {
        id: m.id.to_string(),
        kind: m.kind,
        content: m.content,
        source_app: m.source_app,
        source_domain: m.source_domain,
        embed_status: m.embed_status,
        created_at: m.created_at,
        updated_at: m.updated_at,
        expires_at: m.expires_at,
    }
}

#[tauri::command]
pub fn get_clipboard_status(svc: tauri::State<'_, Arc<ClipboardService>>) -> ClipboardStatusPayload {
    svc.status_snapshot()
}

#[tauri::command]
pub fn set_clipboard_paused(svc: tauri::State<'_, Arc<ClipboardService>>, paused: bool) -> Result<ClipboardStatusPayload, String> {
    svc.set_paused(paused)
}

#[tauri::command]
pub fn set_clipboard_retention(svc: tauri::State<'_, Arc<ClipboardService>>, days: u32) -> Result<ClipboardStatusPayload, String> {
    svc.set_retention_days(days)
}

#[tauri::command]
pub async fn list_clipboard_items(
    storage: tauri::State<'_, SqliteStorage>,
    query: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<ClipboardItemDto>, String> {
    let s = storage.inner().clone();
    let lim = limit.unwrap_or(50).clamp(1, 200);
    let q = query.unwrap_or_default();
    tokio::task::spawn_blocking(move || {
        let now = now_epoch_secs();
        let trimmed = q.trim();
        if trimmed.is_empty() {
            s.list_memory_items(now, lim).map(|v| v.into_iter().map(to_dto).collect())
        } else {
            s.search_memory_fts(trimmed, now, lim).map(|v| v.into_iter().map(|(m, _)| to_dto(m)).collect())
        }
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_clipboard_item(svc: tauri::State<'_, Arc<ClipboardService>>, id: String) -> Result<bool, String> {
    let parsed = id.trim().parse::<u64>().map_err(|_| "Invalid clipboard item id.".to_string())?;
    svc.delete_item(parsed)
}

#[tauri::command]
pub async fn clear_clipboard_history(svc: tauri::State<'_, Arc<ClipboardService>>) -> Result<usize, String> {
    svc.clear_history()
}

#[tauri::command]
pub async fn search_clipboard_stream(
    query: String,
    request_id: u64,
    on_event: Channel<ClipboardSearchEvent>,
    storage: tauri::State<'_, SqliteStorage>,
    vector_repo: tauri::State<'_, Arc<MmapVectorStore>>,
    provider: tauri::State<'_, Arc<HybridInferenceProvider>>,
) -> Result<(), String> {
    let s = storage.inner().clone();
    let q_trim = query.trim().to_string();
    let now = now_epoch_secs();
    let phase1_items = tokio::task::spawn_blocking(move || {
        if q_trim.is_empty() {
            s.list_memory_items(now, 50)
        } else {
            s.search_memory_fts(&q_trim, now, 30).map(|v| v.into_iter().map(|(m, _)| m).collect())
        }
    }).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;

    let mut seen: HashSet<u64> = phase1_items.iter().map(|m| m.id).collect();
    let p1_dtos: Vec<ClipboardItemDto> = phase1_items.into_iter().map(to_dto).collect();
    let _ = on_event.send(ClipboardSearchEvent::Phase1 { request_id, items: p1_dtos });

    let q_sem = query.trim().to_string();
    if !q_sem.is_empty() {
        let s2 = storage.inner().clone();
        let vr = vector_repo.inner().clone();
        let prov = provider.inner().clone();
        if let Ok(q_vec) = prov.embed_strict(q_sem.as_bytes(), Modality::Text, TaskType::SearchQuery).await {
            if let Ok(hits) = vr.search_raw_ids(&q_vec, 25) {
                let mem_ids: Vec<u64> = hits.into_iter().filter(|h| h.score >= 0.25 && seen.insert(h.id)).map(|h| h.id).collect();
                if let Ok(Ok(sem_items)) = tokio::task::spawn_blocking(move || s2.get_memory_items_by_ids(&mem_ids, now_epoch_secs())).await {
                    let _ = on_event.send(ClipboardSearchEvent::Phase2 { request_id, items: sem_items.into_iter().map(to_dto).collect() });
                }
            }
        }
    }
    let _ = on_event.send(ClipboardSearchEvent::Done { request_id });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::ClipboardSearchEvent;

    #[test]
    fn clipboard_events_serialize_request_id_as_camel_case() {
        let json = serde_json::to_value(ClipboardSearchEvent::Phase1 { request_id: 42, items: vec![] }).unwrap();
        assert_eq!(json["type"], "phase1");
        assert_eq!(json["requestId"], 42);
    }
}
