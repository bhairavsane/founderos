use crate::chunking::TextChunker;
use crate::document_parser::DocumentParser;
use crate::error::PipelineError;
use crate::file_discovery::DiscoveredFile;
use crate::ingestion::IngestionPipeline;
use crate::progress::{FileIssue, FileRef, IndexingProgress, IndexingStage, ProgressPublisher, RunState};
use founderos_domain::{Asset, AssetStatus, Chunk, Modality};
use founderos_storage::IndexedAssetState;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use uuid::Uuid;

pub(crate) struct WorkFile {
    pub file: DiscoveredFile,
    pub replace_old_id: Option<Uuid>,
}

pub(crate) enum PreparedItem {
    TextAsset {
        file: DiscoveredFile,
        asset: Box<Asset>,
        chunks: Vec<Chunk>,
        replace_old_id: Option<Uuid>,
    },
    EmptyAsset {
        file: DiscoveredFile,
        replace_old_id: Option<Uuid>,
    },
    MediaFile {
        file: DiscoveredFile,
        replace_old_id: Option<Uuid>,
    },
    Failed {
        file: DiscoveredFile,
        error: String,
    },
}

pub(crate) struct BatchProgressState {
    pub run_id: String,
    pub total: u32,
    pub completed: u32,
    pub skipped: u32,
    pub failed: u32,
    pub bytes_done: u64,
    pub total_bytes: u64,
    pub issues: Vec<FileIssue>,
}

impl BatchProgressState {
    pub(crate) fn new(run_id: String, files: &[DiscoveredFile]) -> Self {
        Self {
            run_id,
            total: files.len() as u32,
            completed: 0,
            skipped: 0,
            failed: 0,
            bytes_done: 0,
            total_bytes: files.iter().map(|f| f.size_bytes).sum(),
            issues: Vec::new(),
        }
    }

    pub(crate) fn record_failure(&mut self, file: &DiscoveredFile, reason: String) {
        self.failed += 1;
        self.bytes_done += file.size_bytes;
        self.issues.push(FileIssue {
            file_name: file.name.clone(),
            file_path: file.path.to_string_lossy().to_string(),
            reason,
        });
    }

    pub(crate) fn emit(&self, publ: &mut Option<ProgressPublisher>, state: RunState, current: Option<FileRef>, modality: Option<Modality>) {
        let Some(ref mut p) = publ else { return };
        if !p.should_emit(state) {
            return;
        }
        p.publish(IndexingProgress {
            run_id: self.run_id.clone(),
            state,
            stage: if state == RunState::Completed { IndexingStage::Storing } else { IndexingStage::Embedding },
            current_file: current,
            modality,
            files_done: self.completed,
            files_total: Some(self.total),
            bytes_done: self.bytes_done,
            bytes_total: Some(self.total_bytes),
            skipped: self.skipped,
            failed: self.failed,
            issues: self.issues.clone(),
            eta_seconds: None,
            rss_mb: 0.0,
        });
    }
}

pub(crate) fn filter_work_items(
    files: Vec<DiscoveredFile>,
    existing: &HashMap<String, IndexedAssetState>,
    state: &mut BatchProgressState,
) -> Vec<WorkFile> {
    let mut work = Vec::with_capacity(files.len());
    for file in files {
        if file.size_bytes == 0 {
            state.skipped += 1;
            state.issues.push(FileIssue {
                file_name: file.name,
                file_path: file.path.to_string_lossy().to_string(),
                reason: "Zero bytes (empty file)".to_string(),
            });
            continue;
        }
        if file.modality == Modality::Text && file.mime_type == "application/octet-stream" {
            state.completed += 1;
            state.bytes_done += file.size_bytes;
            continue;
        }
        let path_str = file.path.to_string_lossy().to_string();
        if let Some(prev) = existing.get(&path_str) {
            if prev.status == AssetStatus::Indexed && prev.file_size == file.size_bytes {
                state.completed += 1;
                state.bytes_done += file.size_bytes;
                continue;
            }
            work.push(WorkFile { file, replace_old_id: Some(prev.id) });
        } else {
            work.push(WorkFile { file, replace_old_id: None });
        }
    }
    work
}

pub(crate) async fn produce_prepared(
    work_items: Vec<WorkFile>,
    tx: mpsc::Sender<PreparedItem>,
    paused: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
) {
    for item in work_items {
        if wait_paused_or_cancelled(&paused, &cancelled).await {
            break;
        }
        let prepared = tokio::task::spawn_blocking(move || prepare_single(item)).await;
        let msg = prepared.unwrap_or_else(|e| PreparedItem::Failed {
            file: DiscoveredFile {
                path: std::path::PathBuf::new(),
                name: "task".into(),
                mime_type: "text/plain".into(),
                modality: Modality::Text,
                size_bytes: 0,
            },
            error: e.to_string(),
        });
        if tx.send(msg).await.is_err() {
            break;
        }
    }
}

fn prepare_single(work: WorkFile) -> PreparedItem {
    let file = work.file;
    if file.modality != Modality::Text {
        return PreparedItem::MediaFile { file, replace_old_id: work.replace_old_id };
    }
    let path_str = file.path.to_string_lossy().to_string();
    let pages = match DocumentParser.parse_file(&file.path) {
        Ok(doc) => doc.pages,
        Err(e) => return PreparedItem::Failed { file, error: e.to_string() },
    };
    if pages.is_empty() {
        return PreparedItem::EmptyAsset { file, replace_old_id: work.replace_old_id };
    }
    let total_len: usize = pages.iter().map(|p| p.text.len()).sum();
    let mut asset = Asset::new(path_str, file.name.clone(), file.mime_type.clone(), file.size_bytes, format!("{total_len:x}"));
    asset.mark_indexed();
    let chunker = TextChunker::default();
    let mut chunks = Vec::new();
    for page in &pages {
        chunks.extend(chunker.chunk_text(asset.id, &page.text, Some(page.page_number as u32)));
    }
    if chunks.is_empty() {
        return PreparedItem::EmptyAsset { file, replace_old_id: work.replace_old_id };
    }
    PreparedItem::TextAsset { file, asset: Box::new(asset), chunks, replace_old_id: work.replace_old_id }
}

pub(crate) async fn wait_paused_or_cancelled(paused: &AtomicBool, cancelled: &AtomicBool) -> bool {
    if cancelled.load(Ordering::SeqCst) {
        return true;
    }
    while paused.load(Ordering::SeqCst) {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if cancelled.load(Ordering::SeqCst) {
            return true;
        }
    }
    false
}

pub(crate) async fn handle_media_item(
    pipeline: &Arc<IngestionPipeline>,
    file: DiscoveredFile,
    replace_old_id: Option<Uuid>,
    state: &mut BatchProgressState,
) {
    if let Some(old_id) = replace_old_id {
        let _ = pipeline.delete_asset(&old_id).await;
    }
    let path_str = file.path.to_string_lossy().to_string();
    let res = match file.modality {
        Modality::Image => match tokio::fs::read(&file.path).await {
            Ok(b) => pipeline.ingest_image_asset(path_str, file.name.clone(), &b, Some(file.name.clone())).await,
            Err(e) => Err(PipelineError::Extraction(e.to_string())),
        },
        Modality::Audio => match tokio::fs::read(&file.path).await {
            Ok(b) => pipeline.ingest_audio_recording(path_str, file.name.clone(), 30.0, &b, &[]).await,
            Err(e) => Err(PipelineError::Extraction(e.to_string())),
        },
        Modality::Video => {
            let kf = vec![(0.0, vec![0u8; 128])];
            pipeline.ingest_video_asset(path_str, file.name.clone(), &kf, None).await
        }
        Modality::Text => unreachable!(),
    };
    if let Err(e) = res {
        state.record_failure(&file, format!("Corrupt or unsupported: {e}"));
    } else {
        state.completed += 1;
        state.bytes_done += file.size_bytes;
    }
}
