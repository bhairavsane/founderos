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
                if let Err(err) = &res {
                    if matches!(err.kind, notify::ErrorKind::MaxFilesWatch) {
                        tracing::warn!("OS inotify watch limit reached (MaxFilesWatch): {err}");
                    }
                    return;
                }
                if let Ok(event) = res {
                    let folder_map = folders_clone.lock().unwrap_or_else(|e| e.into_inner());
                    for path in event.paths {
                        let norm = crate::watcher_filter::normalize_watch_path(&path);
                        let is_paused = folder_map
                            .iter()
                            .any(|(watched, paused)| *paused && norm.starts_with(watched));
                        if is_paused || crate::watcher_filter::is_hardcoded_ignored_path(&norm) {
                            continue;
                        }

                        let change = match event.kind {
                            notify::EventKind::Create(_) => Some(FsChangeEvent::Created(norm)),
                            notify::EventKind::Modify(_) => Some(FsChangeEvent::Modified(norm)),
                            notify::EventKind::Remove(_) => Some(FsChangeEvent::Deleted(norm)),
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
        let canonical = crate::watcher_filter::normalize_watch_path(
            &path.canonicalize().map_err(|e| PipelineError::Extraction(e.to_string()))?,
        );
        if crate::watcher_filter::is_founderos_internal_path(&canonical) {
            return Err(PipelineError::Extraction("Cannot watch internal ~/.founderos directory".into()));
        }
        let tree = crate::watcher_filter::discover_watch_tree(&canonical);
        let mut watcher_guard = self.watcher.lock().map_err(|e| PipelineError::Extraction(e.to_string()))?;
        if let Some(ref mut w) = *watcher_guard {
            for dir in tree.watch_dirs {
                if let Err(err) = w.watch(&dir, RecursiveMode::NonRecursive) {
                    if matches!(err.kind, notify::ErrorKind::MaxFilesWatch) {
                        tracing::warn!("Watch limit reached attaching {}: {err}", dir.display());
                        break;
                    }
                    return Err(PipelineError::Extraction(err.to_string()));
                }
            }
        }
        let mut map = self.folders.lock().map_err(|e| PipelineError::Extraction(e.to_string()))?;
        map.insert(canonical, false);
        Ok(())
    }

    pub fn unwatch_folder(&self, path: &Path) -> Result<(), PipelineError> {
        let canonical = crate::watcher_filter::normalize_watch_path(
            &path.canonicalize().unwrap_or_else(|_| path.to_path_buf()),
        );
        let tree = crate::watcher_filter::discover_watch_tree(&canonical);
        let mut watcher_guard = self.watcher.lock().map_err(|e| PipelineError::Extraction(e.to_string()))?;
        if let Some(ref mut w) = *watcher_guard {
            let _ = w.unwatch(&canonical);
            for dir in tree.watch_dirs {
                let _ = w.unwatch(&dir);
            }
        }
        let mut map = self.folders.lock().map_err(|e| PipelineError::Extraction(e.to_string()))?;
        map.remove(&canonical);
        Ok(())
    }

    pub fn pause_folder(&self, path: &Path) -> Result<(), PipelineError> {
        let canonical = crate::watcher_filter::normalize_watch_path(&path.canonicalize().unwrap_or_else(|_| path.to_path_buf()));
        let mut map = self.folders.lock().map_err(|e| PipelineError::Extraction(e.to_string()))?;
        if let Some(paused) = map.get_mut(&canonical) { *paused = true; }
        Ok(())
    }

    pub fn resume_folder(&self, path: &Path) -> Result<(), PipelineError> {
        let canonical = crate::watcher_filter::normalize_watch_path(&path.canonicalize().unwrap_or_else(|_| path.to_path_buf()));
        let mut map = self.folders.lock().map_err(|e| PipelineError::Extraction(e.to_string()))?;
        if let Some(paused) = map.get_mut(&canonical) { *paused = false; }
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
