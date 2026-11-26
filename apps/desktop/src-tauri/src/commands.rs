use crate::dto::*;
use founderos_domain::{Modality, SearchQuery};
use founderos_pipeline::HybridRetriever;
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

    let list = retriever.search(&query).await.map_err(|e| e.to_string())?;
    Ok(list
        .into_iter()
        .map(|r| SearchResultDto {
            id: r.chunk_id.to_string(),
            asset_id: r.asset_id.to_string(),
            file_name: r.file_name,
            file_path: r.file_path,
            modality: r.modality,
            snippet: r.snippet,
            timestamp_or_page: r.timestamp_or_page,
            score: r.score,
            match_type: r.match_type,
        })
        .collect())
}

#[tauri::command]
pub async fn ask(
    retriever: tauri::State<'_, Arc<HybridRetriever>>,
    question: String,
) -> Result<AskResponsePayload, String> {
    let adapter = std::sync::Arc::new(founderos_runtime::OllamaChatAdapter::new(
        crate::OLLAMA_BASE_URL.to_string(),
    ));
    let rag = founderos_pipeline::RAGService::with_chat_adapter(retriever.inner().clone(), adapter);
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

fn map_asset_dto(a: founderos_domain::Asset) -> AssetItemDto {
    let status = match a.status {
        founderos_domain::AssetStatus::Indexed => "indexed",
        founderos_domain::AssetStatus::Processing => "processing",
        founderos_domain::AssetStatus::Failed => "failed",
        founderos_domain::AssetStatus::Pending => "pending",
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
    storage: tauri::State<'_, founderos_storage::SqliteStorage>,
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
    storage: tauri::State<'_, founderos_storage::SqliteStorage>,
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
    storage: tauri::State<'_, founderos_storage::SqliteStorage>,
) -> Result<founderos_storage::LibrarySummary, String> {
    let s = storage.inner().clone();
    tokio::task::spawn_blocking(move || s.query_library_summary())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_attention_assets(
    storage: tauri::State<'_, founderos_storage::SqliteStorage>,
) -> Result<Vec<AssetItemDto>, String> {
    let s = storage.inner().clone();
    let list = tokio::task::spawn_blocking(move || s.list_attention_assets(100))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(list.into_iter().map(map_asset_dto).collect())
}

#[tauri::command]
pub async fn clean_index_bloat(
    storage: tauri::State<'_, founderos_storage::SqliteStorage>,
    vector_repo: tauri::State<'_, Arc<founderos_storage::InMemoryVectorStore>>,
    sig: tauri::State<'_, founderos_domain::VectorSignature>,
    startup_status: tauri::State<'_, SharedStartupStatus>,
) -> Result<founderos_storage::CleanupReport, String> {
    let s = storage.inner().clone();
    let vr = vector_repo.inner().clone();
    let target_sig = sig.inner().clone();
    let ss = startup_status.inner().clone();
    tokio::task::spawn_blocking(move || {
        let report = s.clean_index_bloat().map_err(|e| e.to_string())?;
        if let Ok(vecs) = s.load_vectors_by_signature(&target_sig) {
            if let Ok(count) = vr.replace_records(vecs) {
                if let Ok(mut guard) = ss.0.write() {
                    guard.vector_count = count;
                    guard.vectors_loaded = true;
                }
            }
        }
        Ok(report)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn get_startup_status(
    startup_status: tauri::State<'_, SharedStartupStatus>,
) -> StartupStatusPayload {
    startup_status
        .0
        .read()
        .map(|g| g.clone())
        .unwrap_or_default()
}

#[tauri::command]
pub async fn open_source_file(file_path: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let status = Command::new("open").arg(&file_path).status();

    #[cfg(target_os = "linux")]
    let status = Command::new("xdg-open").arg(&file_path).status();

    #[cfg(target_os = "windows")]
    let status = {
        let sanitized: String = file_path
            .chars()
            .filter(|c| !matches!(c, '&' | '|' | '<' | '>' | '^' | '%' | '`'))
            .collect();
        Command::new("cmd")
            .args(["/C", "start", "", &sanitized])
            .status()
    };

    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("Open exited with code: {s}")),
        Err(e) => Err(format!("Failed to open file: {e}")),
    }
}
