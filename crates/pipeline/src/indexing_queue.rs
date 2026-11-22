use crate::document_parser::DocumentParser;
use crate::error::PipelineError;
use crate::file_discovery::DiscoveredFile;
use crate::ingestion::IngestionPipeline;
use crate::progress::{FileIssue, FileRef, IndexingProgress, IndexingStage, ProgressPublisher, RunState};
use founderos_domain::Modality;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub struct IndexingQueue {
    pipeline: Arc<IngestionPipeline>,
    cancelled: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    parser: DocumentParser,
}

impl IndexingQueue {
    pub fn new(pipeline: Arc<IngestionPipeline>) -> Self {
        Self {
            pipeline,
            cancelled: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
            parser: DocumentParser,
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::SeqCst);
    }

    pub async fn process_batch(
        &self,
        files: Vec<DiscoveredFile>,
        mut publisher: Option<ProgressPublisher>,
        run_id: String,
    ) -> Result<usize, PipelineError> {
        let total = files.len() as u32;
        let total_bytes: u64 = files.iter().map(|f| f.size_bytes).sum();
        let mut completed = 0;
        let mut skipped = 0;
        let mut failed = 0;
        let mut bytes_done = 0u64;
        let mut issues = Vec::new();

        for (idx, file) in files.into_iter().enumerate() {
            if self.cancelled.load(Ordering::SeqCst) {
                self.emit_progress(&mut publisher, &run_id, RunState::Cancelled, completed, total, bytes_done, total_bytes, skipped, failed, &issues, None, None);
                break;
            }

            while self.paused.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(50)).await;
                if self.cancelled.load(Ordering::SeqCst) {
                    self.emit_progress(&mut publisher, &run_id, RunState::Cancelled, completed, total, bytes_done, total_bytes, skipped, failed, &issues, None, None);
                    return Ok(completed as usize);
                }
            }

            // Zero-byte check
            if file.size_bytes == 0 {
                skipped += 1;
                issues.push(FileIssue {
                    file_name: file.name.clone(),
                    file_path: file.path.to_string_lossy().to_string(),
                    reason: "Zero bytes (empty file)".to_string(),
                });
                continue;
            }

            let file_ref = FileRef {
                name: file.name.clone(),
                path: file.path.to_string_lossy().to_string(),
            };
            self.emit_progress(&mut publisher, &run_id, RunState::Running, idx as u32, total, bytes_done, total_bytes, skipped, failed, &issues, Some(file_ref), Some(file.modality));

            if let Err(e) = self.ingest_discovered_file(&file).await {
                failed += 1;
                issues.push(FileIssue {
                    file_name: file.name.clone(),
                    file_path: file.path.to_string_lossy().to_string(),
                    reason: format!("Corrupt or unsupported: {e}"),
                });
            } else {
                completed += 1;
            }

            bytes_done += file.size_bytes;
        }

        let final_state = if self.cancelled.load(Ordering::SeqCst) { RunState::Cancelled } else { RunState::Completed };
        self.emit_progress(&mut publisher, &run_id, final_state, completed, total, bytes_done, total_bytes, skipped, failed, &issues, None, None);
        Ok(completed as usize)
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_progress(
        &self,
        publisher: &mut Option<ProgressPublisher>,
        run_id: &str,
        state: RunState,
        files_done: u32,
        files_total: u32,
        bytes_done: u64,
        bytes_total: u64,
        skipped: u32,
        failed: u32,
        issues: &[FileIssue],
        current_file: Option<FileRef>,
        modality: Option<Modality>,
    ) {
        if let Some(ref mut publ) = publisher {
            publ.publish(IndexingProgress {
                run_id: run_id.to_string(),
                state,
                stage: if state == RunState::Completed { IndexingStage::Storing } else { IndexingStage::Embedding },
                current_file,
                modality,
                files_done,
                files_total: Some(files_total),
                bytes_done,
                bytes_total: Some(bytes_total),
                skipped,
                failed,
                issues: issues.to_vec(),
                eta_seconds: None,
                rss_mb: 0.0,
            });
        }
    }

    async fn ingest_discovered_file(&self, file: &DiscoveredFile) -> Result<(), PipelineError> {
        let path_str = file.path.to_string_lossy().to_string();
        match file.modality {
            Modality::Text => {
                if file.mime_type == "application/octet-stream" {
                    return Ok(());
                }
                if let Ok(doc) = self.parser.parse_file(&file.path) {
                    if doc.pages.is_empty() {
                        return Ok(());
                    }
                    self.pipeline.ingest_document_asset(path_str, file.mime_type.clone(), &doc).await?;
                } else {
                    let bytes = std::fs::read(&file.path)
                        .map_err(|e| PipelineError::Extraction(e.to_string()))?;
                    if bytes.iter().take(1024).any(|&b| b == 0) {
                        return Ok(());
                    }
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    self.pipeline.ingest_text_document(path_str, file.name.clone(), &text).await?;
                }
            }
            Modality::Image => {
                let bytes = std::fs::read(&file.path)
                    .map_err(|e| PipelineError::Extraction(e.to_string()))?;
                self.pipeline.ingest_image_asset(path_str, file.name.clone(), &bytes, Some(file.name.clone())).await?;
            }
            Modality::Audio => {
                let bytes = std::fs::read(&file.path)
                    .map_err(|e| PipelineError::Extraction(e.to_string()))?;
                self.pipeline.ingest_audio_recording(path_str, file.name.clone(), 30.0, &bytes, &[]).await?;
            }
            Modality::Video => {
                let keyframes = vec![(0.0, vec![0u8; 128])];
                self.pipeline.ingest_video_asset(path_str, file.name.clone(), &keyframes, None).await?;
            }
        }
        Ok(())
    }
}
