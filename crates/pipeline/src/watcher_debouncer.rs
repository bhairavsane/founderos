use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub fn is_ignored_path(path: &Path) -> bool {
    crate::watcher_filter::is_hardcoded_ignored_path(path)
}

pub struct PathDebouncer {
    debounce_duration: Duration,
    pending: Arc<Mutex<HashMap<PathBuf, Instant>>>,
}

impl PathDebouncer {
    pub fn new(debounce_duration: Duration) -> Self {
        Self {
            debounce_duration,
            pending: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn record_event(&self, path: PathBuf) -> bool {
        if is_ignored_path(&path) {
            return false;
        }
        let mut map = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        map.insert(path, Instant::now());
        true
    }

    pub fn take_ready_paths(&self) -> Vec<PathBuf> {
        let mut map = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        let mut ready = Vec::new();
        let mut remaining = HashMap::new();

        for (path, time) in map.drain() {
            if now.duration_since(time) >= self.debounce_duration {
                ready.push(path);
            } else {
                remaining.insert(path, time);
            }
        }

        *map = remaining;
        ready
    }

    pub fn pending_count(&self) -> usize {
        let map = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        map.len()
    }
}

pub async fn check_file_stability(path: &Path, interval: Duration) -> bool {
    let size_1 = match std::fs::metadata(path) {
        Ok(m) => m.len(),
        Err(_) => return false,
    };

    tokio::time::sleep(interval).await;

    let size_2 = match std::fs::metadata(path) {
        Ok(m) => m.len(),
        Err(_) => return false,
    };

    size_1 == size_2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_ignored_path() {
        assert!(is_ignored_path(Path::new(".env")));
        assert!(is_ignored_path(Path::new(".env.production")));
        assert!(is_ignored_path(Path::new("server.key")));
        assert!(is_ignored_path(Path::new("id_rsa")));
        assert!(is_ignored_path(Path::new("/project/.git/HEAD")));
        assert!(is_ignored_path(Path::new(
            "project/node_modules/react/index.js"
        )));
        assert!(is_ignored_path(Path::new("Cargo.lock")));
        assert!(is_ignored_path(Path::new("file.crdownload")));
        assert!(is_ignored_path(Path::new("file.tmp")));
        assert!(is_ignored_path(Path::new(".DS_Store")));

        assert!(!is_ignored_path(Path::new("document.pdf")));
        assert!(!is_ignored_path(Path::new("tacitly/notes.txt")));
    }
}
