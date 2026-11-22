use crate::dto::*;
use founderos_domain::{Modality, SearchQuery};
use founderos_pipeline::{FileScanner, HybridRetriever, IngestionPipeline, IndexingQueue};
use std::path::Path;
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
    let rag = founderos_pipeline::RAGService::new(retriever.inner().clone());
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

#[tauri::command]
pub async fn list_assets(
    storage: tauri::State<'_, founderos_storage::SqliteStorage>,
) -> Result<Vec<AssetItemDto>, String> {
    let assets = storage.list_all_assets().map_err(|e| e.to_string())?;
    Ok(assets
        .into_iter()
        .map(|a| {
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
                indexed_at: a.modified_at.format("%Y-%m-%d %H:%M").to_string(),
            }
        })
        .collect())
}


#[tauri::command]
pub async fn open_source_file(file_path: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let status = Command::new("open").arg(&file_path).status();

    #[cfg(target_os = "linux")]
    let status = Command::new("xdg-open").arg(&file_path).status();

    #[cfg(target_os = "windows")]
    let status = Command::new("cmd").args(["/C", "start", "", &file_path]).status();

    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("Open exited with code: {s}")),
        Err(e) => Err(format!("Failed to open file: {e}")),
    }
}

#[tauri::command]
pub async fn index_directory(
    window: tauri::Window,
    pipeline: tauri::State<'_, Arc<IngestionPipeline>>,
    dir_path: String,
) -> Result<usize, String> {
    use tauri::Emitter;
    let scanner = FileScanner::default();
    let files = scanner
        .scan_directory(Path::new(&dir_path))
        .map_err(|e| e.to_string())?;

    let run_id = uuid::Uuid::new_v4().to_string();
    let initial = founderos_pipeline::IndexingProgress::new_initial(run_id.clone());
    let (publisher, mut rx) = founderos_pipeline::ProgressPublisher::new(initial, 100);

    let win = window.clone();
    tokio::spawn(async move {
        while rx.changed().await.is_ok() {
            let prog = rx.borrow().clone();
            let _ = win.emit("indexing-progress", &prog);
            if matches!(
                prog.state,
                founderos_pipeline::RunState::Completed
                    | founderos_pipeline::RunState::Cancelled
                    | founderos_pipeline::RunState::Failed
            ) {
                break;
            }
        }
    });

    let queue = IndexingQueue::new(pipeline.inner().clone());
    queue
        .process_batch(files, Some(publisher), run_id)
        .await
        .map_err(|e| e.to_string())
}

