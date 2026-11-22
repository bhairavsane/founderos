use crate::error::PipelineError;
use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FsChangeEvent {
    Created(PathBuf),
    Modified(PathBuf),
    Deleted(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchedFolderInfo {
    pub path: PathBuf,
    pub is_paused: bool,
}

pub struct WatcherManager {
    watcher: Arc<Mutex<Option<RecommendedWatcher>>>,
    folders: Arc<Mutex<HashMap<PathBuf, bool>>>, // path -> is_paused
    tx: mpsc::UnboundedSender<FsChangeEvent>,
}

impl WatcherManager {
    pub fn new(tx: mpsc::UnboundedSender<FsChangeEvent>) -> Result<Self, PipelineError> {
        let folders: Arc<Mutex<HashMap<PathBuf, bool>>> = Arc::new(Mutex::new(HashMap::new()));
        let folders_clone = folders.clone();
        let tx_clone = tx.clone();

        let watcher = RecommendedWatcher::new(
            move |res: Result<Event, notify::Error>| {
                if let Ok(event) = res {
                    let folder_map = folders_clone.lock().unwrap_or_else(|e| e.into_inner());
                    for path in event.paths {
                        // Check if parent watched folder is paused
                        let is_paused = folder_map
                            .iter()
                            .any(|(watched, paused)| *paused && path.starts_with(watched));
                        if is_paused {
                            continue;
                        }

                        let change = match event.kind {
                            notify::EventKind::Create(_) => Some(FsChangeEvent::Created(path)),
                            notify::EventKind::Modify(_) => Some(FsChangeEvent::Modified(path)),
                            notify::EventKind::Remove(_) => Some(FsChangeEvent::Deleted(path)),
                            _ => None,
                        };
                        if let Some(c) = change {
                            let _ = tx_clone.send(c);
                        }
                    }
                }
            },
            Config::default(),
        )
        .map_err(|e| PipelineError::Extraction(e.to_string()))?;

        Ok(Self {
            watcher: Arc::new(Mutex::new(Some(watcher))),
            folders,
            tx,
        })
    }

    pub fn sender(&self) -> mpsc::UnboundedSender<FsChangeEvent> {
        self.tx.clone()
    }

    pub fn watch_folder(&self, path: &Path) -> Result<(), PipelineError> {
        let canonical = path
            .canonicalize()
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;
        let mut watcher_guard = self
            .watcher
            .lock()
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;
        if let Some(ref mut w) = *watcher_guard {
            w.watch(&canonical, RecursiveMode::Recursive)
                .map_err(|e| PipelineError::Extraction(e.to_string()))?;
        }
        let mut map = self
            .folders
            .lock()
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;
        map.insert(canonical, false);
        Ok(())
    }

    pub fn unwatch_folder(&self, path: &Path) -> Result<(), PipelineError> {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let mut watcher_guard = self
            .watcher
            .lock()
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;
        if let Some(ref mut w) = *watcher_guard {
            let _ = w.unwatch(&canonical);
        }
        let mut map = self
            .folders
            .lock()
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;
        map.remove(&canonical);
        Ok(())
    }

    pub fn pause_folder(&self, path: &Path) -> Result<(), PipelineError> {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let mut map = self
            .folders
            .lock()
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;
        if let Some(paused) = map.get_mut(&canonical) {
            *paused = true;
        }
        Ok(())
    }

    pub fn resume_folder(&self, path: &Path) -> Result<(), PipelineError> {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let mut map = self
            .folders
            .lock()
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;
        if let Some(paused) = map.get_mut(&canonical) {
            *paused = false;
        }
        Ok(())
    }

    pub fn active_watch_count(&self) -> usize {
        let map = self.folders.lock().unwrap_or_else(|e| e.into_inner());
        map.len()
    }

    pub fn list_watched_folders(&self) -> Vec<WatchedFolderInfo> {
        let map = self.folders.lock().unwrap_or_else(|e| e.into_inner());
        map.iter()
            .map(|(path, is_paused)| WatchedFolderInfo {
                path: path.clone(),
                is_paused: *is_paused,
            })
            .collect()
    }
}
