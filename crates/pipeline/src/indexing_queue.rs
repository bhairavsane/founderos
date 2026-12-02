use crate::batch_ingest::run_pipelined_batch;
use crate::error::PipelineError;
use crate::file_discovery::DiscoveredFile;
use crate::ingestion::IngestionPipeline;
use crate::progress::ProgressPublisher;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub struct IndexingQueue {
    pipeline: Arc<IngestionPipeline>,
    cancelled: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
}

impl IndexingQueue {
    pub fn new(pipeline: Arc<IngestionPipeline>) -> Self {
        Self {
            pipeline,
            cancelled: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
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
        publisher: Option<ProgressPublisher>,
        run_id: String,
    ) -> Result<usize, PipelineError> {
        run_pipelined_batch(
            self.pipeline.clone(),
            files,
            publisher,
            run_id,
            self.paused.clone(),
            self.cancelled.clone(),
        )
        .await
    }
}
