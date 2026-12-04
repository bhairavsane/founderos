use crate::dto::*;
use nodra_domain::{Modality, SearchQuery};
use nodra_pipeline::HybridRetriever;
use std::process::Command;
use std::sync::Arc;

#[tauri::command]
pub async fn search(
    retriever: tauri::State<'_, Arc<HybridRetriever>>,
    query_text: String,
    modality: String,
) -> Result<Vec<SearchResultDto>, String> {
    let target_modalities = match modality.to_ascii_lowercase().as_str() {
        "text" => vec![Modality::Text],
        "image" => vec![Modality::Image],
        "audio" => vec![Modality::Audio],
        "video" => vec![Modality::Video],
        _ => vec![
            Modality::Text,
            Modality::Image,
            Modality::Audio,
            Modality::Video,
        ],
    };

    let query = SearchQuery {
        text: Some(query_text),
        media_bytes: None,
        target_modalities,
        limit: 20,
    };

    let started = std::time::Instant::now();
    let list = retriever.search(&query).await.map_err(|e| {
        crate::app_logger::log_event("ERROR", "search", &format!("Search failed: {e}"));
        e.to_string()
    })?;
    crate::app_logger::log_event(
        "INFO",
        "search",
        &format!("Query returned {} hits in {:.0}ms", list.len(), started.elapsed().as_millis()),
    );
    Ok(list.into_iter().map(crate::search_commands::map_hit_dto).collect())
}

#[tauri::command]
pub async fn ask(
    retriever: tauri::State<'_, Arc<HybridRetriever>>,
    shared_cfg: tauri::State<'_, nodra_runtime::SharedInferenceConfig>,
    question: String,
) -> Result<AskResponsePayload, String> {
    let adapter = std::sync::Arc::new(nodra_runtime::UnifiedChatAdapter::new(
        shared_cfg.inner().clone(),
        crate::OLLAMA_BASE_URL.to_string(),
    ));
    let rag = nodra_pipeline::RAGService::with_chat_adapter(retriever.inner().clone(), adapter);
    let grounded = rag.ask(&question).await.map_err(|e| e.to_string())?;
    let citations = grounded
        .citations
        .into_iter()
        .map(|c| {
            let loc = match (c.page_number, c.timestamp_start, c.timestamp_end) {
                (Some(p), _, _) => Some(format!("Page {p}")),
                (_, Some(s), Some(e)) => {
                    let s_min = (s / 60.0).floor() as u32;
                    let s_sec = (s % 60.0).floor() as u32;
                    let e_min = (e / 60.0).floor() as u32;
                    let e_sec = (e % 60.0).floor() as u32;
                    Some(format!("{s_min:02}:{s_sec:02} - {e_min:02}:{e_sec:02}"))
                }
                _ => None,
            };
            CitationDto {
                file_name: c.file_name,
                file_path: c.file_path,
                citation_type: c.citation_type,
                evidence: c.evidence_detail,
                timestamp_or_page: loc,
            }
        })
        .collect();
    Ok(AskResponsePayload {
        answer: grounded.answer,
        citations,
    })
}

fn map_asset_dto(a: nodra_domain::Asset) -> AssetItemDto {
    let status = match a.status {
        nodra_domain::AssetStatus::Indexed => "indexed",
        nodra_domain::AssetStatus::Processing => "processing",
        nodra_domain::AssetStatus::Failed => "failed",
        nodra_domain::AssetStatus::Pending => "pending",
    };
    AssetItemDto {
        id: a.id.to_string(),
        file_name: a.file_name,
        file_path: a.file_path,
        mime_type: a.mime_type,
        file_size: a.file_size,
        status: status.to_string(),
        indexed_at: a
            .indexed_at
            .unwrap_or(a.modified_at)
            .format("%Y-%m-%d %H:%M")
            .to_string(),
    }
}

#[tauri::command]
pub async fn list_assets(
    storage: tauri::State<'_, nodra_storage::SqliteStorage>,
) -> Result<Vec<AssetItemDto>, String> {
    let s = storage.inner().clone();
    let assets = tokio::task::spawn_blocking(move || s.list_all_assets())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(assets.into_iter().map(map_asset_dto).collect())
}

#[tauri::command]
pub async fn list_assets_page(
    storage: tauri::State<'_, nodra_storage::SqliteStorage>,
    offset: usize,
    limit: usize,
    search: Option<String>,
    category: Option<String>,
    folder_prefix: Option<String>,
) -> Result<AssetPageDto, String> {
    let s = storage.inner().clone();
    let page = tokio::task::spawn_blocking(move || {
        s.query_assets_page(
            offset,
            limit.clamp(1, 200),
            search.as_deref(),
            category.as_deref(),
            folder_prefix.as_deref(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    Ok(AssetPageDto {
        items: page.items.into_iter().map(map_asset_dto).collect(),
        total: page.total,
    })
}

#[tauri::command]
pub async fn get_library_summary(
    storage: tauri::State<'_, nodra_storage::SqliteStorage>,
) -> Result<nodra_storage::LibrarySummary, String> {
    let s = storage.inner().clone();
    tokio::task::spawn_blocking(move || s.query_library_summary())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_attention_assets(
    storage: tauri::State<'_, nodra_storage::SqliteStorage>,
) -> Result<Vec<AssetItemDto>, String> {
    let s = storage.inner().clone();
    let list = tokio::task::spawn_blocking(move || s.list_attention_assets(100))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(list.into_iter().map(map_asset_dto).collect())
}

pub fn resolve_launch_target(raw_path: &str) -> String {
    let trimmed = raw_path.trim();
    if let Some(rest) = trimmed.strip_prefix("notion://page/") {
        return format!("notion://www.notion.so/{}", rest.trim_start_matches('/'));
    }
    if let Some(rest) = trimmed.strip_prefix("tap://") {
        let host = rest.split('/').next().unwrap_or("notion.so");
        return format!("https://{host}/");
    }
    trimmed.to_string()
}

#[tauri::command]
pub async fn open_source_file(file_path: String) -> Result<(), String> {
    let target = resolve_launch_target(&file_path);
    #[cfg(target_os = "macos")]
    let status = Command::new("open").arg(&target).status();

    #[cfg(target_os = "linux")]
    let status = Command::new("xdg-open").arg(&target).status();

    #[cfg(target_os = "windows")]
    let status = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let sanitized: String = target
            .chars()
            .filter(|c| !matches!(c, '&' | '|' | '<' | '>' | '^' | '%' | '`'))
            .collect();
        Command::new("cmd")
            .args(["/C", "start", "", &sanitized])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
    };

    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("Open exited with code: {s}")),
        Err(e) => Err(format!("Failed to open file: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::resolve_launch_target;

    #[test]
    fn resolves_virtual_uris_to_launchable_deep_links() {
        assert_eq!(resolve_launch_target("notion://page/abc123"), "notion://www.notion.so/abc123");
        assert_eq!(resolve_launch_target("tap://app.slack.com/1700"), "https://app.slack.com/");
        assert_eq!(resolve_launch_target("slack://channel?id=C01"), "slack://channel?id=C01");
    }
}
