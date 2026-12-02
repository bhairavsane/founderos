use founderos_domain::Modality;
use serde::{Deserialize, Serialize};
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileIssue {
    pub file_name: String,
    pub file_path: String,
    pub reason: String,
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
    pub issues: Vec<FileIssue>,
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
            issues: Vec::new(),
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
    pub fn new(
        initial: IndexingProgress,
        throttle_ms: u64,
    ) -> (Self, watch::Receiver<IndexingProgress>) {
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

    pub fn should_emit(&self, state: RunState) -> bool {
        let is_terminal = matches!(
            state,
            RunState::Completed | RunState::Cancelled | RunState::Failed
        );
        is_terminal || self.last_emit.elapsed() >= self.throttle_interval
    }

    pub fn publish(&mut self, progress: IndexingProgress) {
        if self.should_emit(progress.state) {
            let _ = self.tx.send(progress);
            self.last_emit = Instant::now();
        }
    }
}
