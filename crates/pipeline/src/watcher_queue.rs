use crate::error::PipelineError;
use crate::file_discovery::FileScanner;
use chrono::{DateTime, Utc};
use founderos_storage::SqliteStorage;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexActivityRecord {
    pub timestamp: DateTime<Utc>,
    pub file_path: String,
    pub action: String, // "indexed", "reconciled", "skipped"
    pub reason: String,
}

pub struct WatcherQueue {
    capacity: usize,
    queue: Arc<Mutex<VecDeque<PathBuf>>>,
    activity_log: Arc<Mutex<VecDeque<IndexActivityRecord>>>,
    pub run_when_idle: bool,
    pub run_on_battery: bool,
}

impl WatcherQueue {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            queue: Arc::new(Mutex::new(VecDeque::new())),
            activity_log: Arc::new(Mutex::new(VecDeque::with_capacity(100))),
            run_when_idle: true,
            run_on_battery: false,
        }
    }

    pub fn push(&self, path: PathBuf, reason: &str) -> bool {
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        if q.len() >= self.capacity {
            return false;
        }
        if !q.contains(&path) {
            q.push_back(path.clone());
            self.log_activity(path.to_string_lossy().to_string(), "queued", reason);
        }
        true
    }

    pub fn pop(&self) -> Option<PathBuf> {
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.pop_front()
    }

    pub fn len(&self) -> usize {
        let q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn log_activity(&self, file_path: String, action: &str, reason: &str) {
        let mut log = self.activity_log.lock().unwrap_or_else(|e| e.into_inner());
        if log.len() >= 100 {
            log.pop_front();
        }
        log.push_back(IndexActivityRecord {
            timestamp: Utc::now(),
            file_path,
            action: action.to_string(),
            reason: reason.to_string(),
        });
    }

    pub fn get_recent_activity(&self) -> Vec<IndexActivityRecord> {
        let log = self.activity_log.lock().unwrap_or_else(|e| e.into_inner());
        log.iter().cloned().collect()
    }

    pub fn reconcile_folder(
        &self,
        folder_path: &Path,
        storage: &SqliteStorage,
    ) -> Result<Vec<PathBuf>, PipelineError> {
        let scanner = FileScanner::default();
        let discovered = scanner
            .scan_directory(folder_path)
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;

        let existing_assets = storage
            .list_all_assets()
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;

        let known_paths: HashSet<String> = existing_assets
            .into_iter()
            .map(|a| a.file_path)
            .collect();

        let mut missed_files = Vec::new();
        for file in discovered {
            let path_str = file.path.to_string_lossy().to_string();
            if !known_paths.contains(&path_str) {
                missed_files.push(file.path.clone());
                self.push(file.path, "reconciliation repair");
            }
        }

        Ok(missed_files)
    }
}
