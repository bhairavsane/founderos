use crate::batch_prep::{wait_paused_or_cancelled, BatchProgressState, PreparedItem, WorkFile};
use crate::chunking::TextChunker;
use crate::document_parser::DocumentParser;
use crate::error::PipelineError;
use crate::file_discovery::DiscoveredFile;
use crate::ingestion::IngestionPipeline;
use crate::media_processor::MediaProcessor;
use crate::ocria_hook::try_extract_with_ocria;
use founderos_domain::{Asset, Modality};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::{mpsc, Semaphore};
use uuid::Uuid;

pub(crate) async fn produce_prepared(
    work_items: Vec<WorkFile>,
    tx: mpsc::Sender<PreparedItem>,
    paused: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
) {
    let workers = std::thread::available_parallelism().map(|n| n.get().clamp(2, 8)).unwrap_or(4);
    let sem = Arc::new(Semaphore::new(workers));
    let mut set = tokio::task::JoinSet::new();
    for item in work_items {
        if wait_paused_or_cancelled(&paused, &cancelled).await {
            break;
        }
        let Ok(permit) = sem.clone().acquire_owned().await else { break };
        set.spawn(async move {
            let _permit = permit;
            tokio::task::spawn_blocking(move || prepare_single(item)).await
        });
        while let Some(res) = set.try_join_next() {
            if send_prepared(&tx, res).await.is_err() {
                set.abort_all();
                return;
            }
        }
    }
    while let Some(res) = set.join_next().await {
        if cancelled.load(Ordering::SeqCst) || send_prepared(&tx, res).await.is_err() {
            set.abort_all();
            break;
        }
    }
}

async fn send_prepared(
    tx: &mpsc::Sender<PreparedItem>,
    res: Result<Result<PreparedItem, tokio::task::JoinError>, tokio::task::JoinError>,
) -> Result<(), ()> {
    let msg = res.ok().and_then(|r| r.ok()).unwrap_or_else(|| PreparedItem::Failed {
        file: DiscoveredFile {
            path: std::path::PathBuf::new(), name: "task".into(), mime_type: "text/plain".into(), modality: Modality::Text, size_bytes: 0,
        },
        error: "Worker task aborted".into(),
    });
    tx.send(msg).await.map_err(|_| ())
}

fn sha256_file_hex(path: &Path) -> String {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else { return String::new() };
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    while let Ok(n) = f.read(&mut buf) {
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    format!("{:x}", hasher.finalize())
}

fn prepare_single(work: WorkFile) -> PreparedItem {
    let file = work.file;
    if crate::watcher_filter::is_cloud_stub_path(&file.path) {
        let (mut asset, chunks) = crate::watcher_ingest::build_cloud_stub_bundle(&file.path, file.size_bytes, file.mime_type.clone());
        asset.mark_indexed();
        return PreparedItem::TextAsset { file, asset: Box::new(asset), chunks, replace_old_id: work.replace_old_id };
    }
    if file.modality != Modality::Text {
        return PreparedItem::MediaFile { file, replace_old_id: work.replace_old_id };
    }
    let path_str = file.path.to_string_lossy().to_string();
    let mut pages = match DocumentParser.parse_file(&file.path) {
        Ok(doc) => doc.pages,
        Err(e) => return PreparedItem::Failed { file, error: e.to_string() },
    };
    let text_chars: usize = pages.iter().map(|p| p.text.trim().len()).sum();
    if text_chars < 30 && file.mime_type == "application/pdf" {
        if let Some(ocr_text) = try_extract_with_ocria(&file.path) {
            pages = vec![crate::document_parser::ParsedPage { page_number: Some(1), text: ocr_text }];
        }
    }
    if pages.is_empty() {
        return PreparedItem::EmptyAsset { file, replace_old_id: work.replace_old_id };
    }
    let sha = sha256_file_hex(&file.path);
    let mut asset = Asset::new(path_str, file.name.clone(), file.mime_type.clone(), file.size_bytes, sha);
    asset.mark_indexed();
    let chunker = TextChunker::default();
    let mut chunks = Vec::new();
    for page in &pages {
        chunks.extend(chunker.chunk_text(asset.id, &page.text, page.page_number));
    }
    if chunks.is_empty() {
        return PreparedItem::EmptyAsset { file, replace_old_id: work.replace_old_id };
    }
    PreparedItem::TextAsset { file, asset: Box::new(asset), chunks, replace_old_id: work.replace_old_id }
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
    let proc = MediaProcessor::default();
    let res = match file.modality {
        Modality::Image => match tokio::fs::read(&file.path).await {
            Ok(b) => {
                let p_clone = file.path.clone();
                let ocr = tokio::task::spawn_blocking(move || try_extract_with_ocria(&p_clone)).await.ok().flatten();
                let desc = ocr.unwrap_or_else(|| file.name.clone());
                pipeline.ingest_image_asset(path_str, file.name.clone(), &b, Some(desc)).await
            }
            Err(e) => Err(PipelineError::Extraction(e.to_string())),
        },
        Modality::Audio => match tokio::fs::read(&file.path).await {
            Ok(b) => {
                let dur = proc.probe_audio_duration_secs(&b);
                pipeline.ingest_audio_recording(path_str, file.name.clone(), dur, &b, &[]).await
            }
            Err(e) => Err(PipelineError::Extraction(e.to_string())),
        },
        Modality::Video => {
            let p_clone = file.path.clone();
            let kf = tokio::task::spawn_blocking(move || proc.extract_video_keyframes_bytes(&p_clone))
                .await
                .unwrap_or_default();
            if kf.is_empty() {
                Err(PipelineError::Media("FFmpeg unavailable or no keyframes extracted".into()))
            } else {
                pipeline.ingest_video_asset(path_str, file.name.clone(), &kf, None).await
            }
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
