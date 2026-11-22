use crate::document_parser::DocumentParser;
use crate::error::PipelineError;
use crate::file_discovery::DiscoveredFile;
use crate::ingestion::IngestionPipeline;
use founderos_domain::Modality;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::watch;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunState {
    Running,
    Paused,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IndexingStage {
    Scanning,
    Parsing,
    Embedding,
    Storing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileRef {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexingProgress {
    pub run_id: String,
    pub state: RunState,
    pub stage: IndexingStage,
    pub current_file: Option<FileRef>,
    pub modality: Option<Modality>,
    pub files_done: u32,
    pub files_total: Option<u32>,
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    pub skipped: u32,
    pub failed: u32,
    pub eta_seconds: Option<u32>,
    pub rss_mb: f32,
}

impl IndexingProgress {
    pub fn new_initial(run_id: String) -> Self {
        Self {
            run_id,
            state: RunState::Running,
            stage: IndexingStage::Scanning,
            current_file: None,
            modality: None,
            files_done: 0,
            files_total: None,
            bytes_done: 0,
            bytes_total: None,
            skipped: 0,
            failed: 0,
            eta_seconds: None,
            rss_mb: 0.0,
        }
    }
}

pub struct ProgressPublisher {
    tx: watch::Sender<IndexingProgress>,
    last_emit: Instant,
    throttle_interval: Duration,
}

impl ProgressPublisher {
    pub fn new(initial: IndexingProgress, throttle_ms: u64) -> (Self, watch::Receiver<IndexingProgress>) {
        let (tx, rx) = watch::channel(initial);
        (
            Self {
                tx,
                last_emit: Instant::now() - Duration::from_secs(1),
                throttle_interval: Duration::from_millis(throttle_ms),
            },
            rx,
        )
    }

    pub fn publish(&mut self, progress: IndexingProgress) {
        let is_terminal = matches!(
            progress.state,
            RunState::Completed | RunState::Cancelled | RunState::Failed
        );
        if is_terminal || self.last_emit.elapsed() >= self.throttle_interval {
            let _ = self.tx.send(progress);
            self.last_emit = Instant::now();
        }
    }
}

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
        let mut bytes_done = 0u64;

        for (idx, file) in files.into_iter().enumerate() {
            if self.cancelled.load(Ordering::SeqCst) {
                if let Some(ref mut publ) = publisher {
                    let mut p = IndexingProgress::new_initial(run_id.clone());
                    p.state = RunState::Cancelled;
                    p.files_done = completed;
                    p.files_total = Some(total);
                    publ.publish(p);
                }
                break;
            }

            while self.paused.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(50)).await;
                if self.cancelled.load(Ordering::SeqCst) {
                    if let Some(ref mut publ) = publisher {
                        let mut p = IndexingProgress::new_initial(run_id);
                        p.state = RunState::Cancelled;
                        p.files_done = completed;
                        p.files_total = Some(total);
                        publ.publish(p);
                    }
                    return Ok(completed as usize);
                }
            }

            if let Some(ref mut publ) = publisher {
                publ.publish(IndexingProgress {
                    run_id: run_id.clone(),
                    state: RunState::Running,
                    stage: IndexingStage::Embedding,
                    current_file: Some(FileRef {
                        name: file.name.clone(),
                        path: file.path.to_string_lossy().to_string(),
                    }),
                    modality: Some(file.modality),
                    files_done: idx as u32,
                    files_total: Some(total),
                    bytes_done,
                    bytes_total: Some(total_bytes),
                    skipped: 0,
                    failed: 0,
                    eta_seconds: None,
                    rss_mb: 0.0,
                });
            }

            self.ingest_discovered_file(&file).await;
            bytes_done += file.size_bytes;
            completed += 1;
        }

        if let Some(ref mut publ) = publisher {
            let state = if self.cancelled.load(Ordering::SeqCst) {
                RunState::Cancelled
            } else {
                RunState::Completed
            };
            publ.publish(IndexingProgress {
                run_id,
                state,
                stage: IndexingStage::Storing,
                current_file: None,
                modality: None,
                files_done: completed,
                files_total: Some(total),
                bytes_done,
                bytes_total: Some(total_bytes),
                skipped: 0,
                failed: 0,
                eta_seconds: Some(0),
                rss_mb: 0.0,
            });
        }

        Ok(completed as usize)
    }

    async fn ingest_discovered_file(&self, file: &DiscoveredFile) {
        let path_str = file.path.to_string_lossy().to_string();
        match file.modality {
            Modality::Text => {
                if let Ok(doc) = self.parser.parse_file(&file.path) {
                    let _ = self.pipeline.ingest_document_asset(path_str, file.mime_type.clone(), &doc).await;
                } else {
                    let text = std::fs::read_to_string(&file.path).unwrap_or_default();
                    let _ = self.pipeline.ingest_text_document(path_str, file.name.clone(), &text).await;
                }
            }
            Modality::Image => {
                let bytes = std::fs::read(&file.path).unwrap_or_default();
                let _ = self.pipeline.ingest_image_asset(path_str, file.name.clone(), &bytes, Some(file.name.clone())).await;
            }
            Modality::Audio => {
                let bytes = std::fs::read(&file.path).unwrap_or_default();
                let _ = self.pipeline.ingest_audio_recording(path_str, file.name.clone(), 30.0, &bytes, &[]).await;
            }
            Modality::Video => {
                let keyframes = vec![(0.0, vec![0u8; 128])];
                let _ = self.pipeline.ingest_video_asset(path_str, file.name.clone(), &keyframes, None).await;
            }
        }
    }
}
