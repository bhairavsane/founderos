use crate::error::PipelineError;
use crate::file_discovery::FileScanner;
use crate::watcher_filter::normalize_watch_path;
use chrono::{DateTime, Utc};
use founderos_storage::SqliteStorage;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexActivityRecord { pub timestamp: DateTime<Utc>, pub file_path: String, pub action: String, pub reason: String }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchOpKind { Upsert, Delete }

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WatchPriority { Hot = 0, Cold = 1 }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadyWatchEvent { pub path: PathBuf, pub op: WatchOpKind, pub priority: WatchPriority }

#[derive(Debug, Clone)]
struct PendingEntry { op: WatchOpKind, priority: WatchPriority, last_event_at: Instant, seq: u64 }

pub fn classify_folder_priority(path: &Path, hot_roots: &[PathBuf]) -> WatchPriority {
    let norm = normalize_watch_path(path);
    if hot_roots.iter().any(|r| norm.starts_with(r)) { return WatchPriority::Hot; }
    for comp in norm.components() {
        if comp.as_os_str().to_str().is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "desktop" | "documents" | "downloads")) {
            return WatchPriority::Hot;
        }
    }
    WatchPriority::Cold
}

pub fn detect_on_battery_power() -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") {
            let (mut saw_mains, mut any_online, mut saw_battery) = (false, false, false);
            for entry in entries.flatten() {
                let p = entry.path();
                let kind = std::fs::read_to_string(p.join("type")).unwrap_or_default();
                match kind.trim() {
                    "Mains" => {
                        saw_mains = true;
                        if std::fs::read_to_string(p.join("online")).unwrap_or_default().trim() == "1" {
                            any_online = true;
                        }
                    }
                    "Battery" => saw_battery = true,
                    _ => {}
                }
            }
            if saw_mains && saw_battery && !any_online {
                return true;
            }
        }
    }
    false
}

pub struct DebouncedWatchQueue {
    max_pending: usize,
    debounce: Duration,
    cold_batch_on_battery: usize,
    pending: Mutex<HashMap<PathBuf, PendingEntry>>,
    seq: AtomicU64,
    battery_probe: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl DebouncedWatchQueue {
    pub fn new(debounce: Duration, max_pending: usize, cold_batch_on_battery: usize) -> Self {
        Self {
            max_pending: max_pending.max(1),
            debounce,
            cold_batch_on_battery: cold_batch_on_battery.max(1),
            pending: Mutex::new(HashMap::new()),
            seq: AtomicU64::new(1),
            battery_probe: Arc::new(detect_on_battery_power),
        }
    }

    pub fn with_battery_probe(mut self, probe: Arc<dyn Fn() -> bool + Send + Sync>) -> Self {
        self.battery_probe = probe;
        self
    }

    pub fn is_on_battery(&self) -> bool {
        (self.battery_probe)()
    }

    pub fn record(&self, path: PathBuf, op: WatchOpKind, priority: WatchPriority, now: Instant) -> bool {
        let norm = normalize_watch_path(&path);
        let mut map = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        let seq = self.seq.fetch_add(1, Ordering::Relaxed);
        if let Some(existing) = map.get_mut(&norm) {
            existing.op = op;
            existing.last_event_at = now;
            existing.seq = seq;
            if priority == WatchPriority::Hot {
                existing.priority = WatchPriority::Hot;
            }
            return true;
        }
        if map.len() >= self.max_pending {
            if priority == WatchPriority::Cold {
                return false;
            }
            let oldest_cold = map
                .iter()
                .filter(|(_, e)| e.priority == WatchPriority::Cold)
                .min_by_key(|(_, e)| e.seq)
                .map(|(k, _)| k.clone());
            if let Some(evict_key) = oldest_cold {
                map.remove(&evict_key);
            } else {
                return false;
            }
        }
        map.insert(norm, PendingEntry { op, priority, last_event_at: now, seq });
        true
    }

    pub fn take_ready_at(&self, now: Instant, on_battery: bool) -> (Vec<ReadyWatchEvent>, Vec<ReadyWatchEvent>) {
        let mut map = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        let mut ready_hot: Vec<(u64, ReadyWatchEvent)> = Vec::new();
        let mut ready_cold: Vec<(u64, ReadyWatchEvent)> = Vec::new();
        for (path, entry) in map.iter() {
            if now.duration_since(entry.last_event_at) >= self.debounce {
                let ev = ReadyWatchEvent { path: path.clone(), op: entry.op, priority: entry.priority };
                if entry.priority == WatchPriority::Hot { ready_hot.push((entry.seq, ev)); }
                else { ready_cold.push((entry.seq, ev)); }
            }
        }
        ready_hot.sort_by_key(|(seq, _)| *seq);
        ready_cold.sort_by_key(|(seq, _)| *seq);
        if on_battery && ready_cold.len() > self.cold_batch_on_battery {
            ready_cold.truncate(self.cold_batch_on_battery);
        }
        let hot: Vec<ReadyWatchEvent> = ready_hot.into_iter().map(|(_, e)| { map.remove(&e.path); e }).collect();
        let cold: Vec<ReadyWatchEvent> = ready_cold.into_iter().map(|(_, e)| { map.remove(&e.path); e }).collect();
        (hot, cold)
    }

    pub fn drain_ready(&self) -> (Vec<ReadyWatchEvent>, Vec<ReadyWatchEvent>) {
        self.take_ready_at(Instant::now(), self.is_on_battery())
    }

    pub fn pending_len(&self) -> usize {
        self.pending.lock().unwrap_or_else(|e| e.into_inner()).len()
    }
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
        Self { capacity, queue: Arc::new(Mutex::new(VecDeque::new())), activity_log: Arc::new(Mutex::new(VecDeque::with_capacity(100))), run_when_idle: true, run_on_battery: false }
    }
    pub fn push(&self, path: PathBuf, reason: &str) -> bool {
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        if q.len() >= self.capacity { return false; }
        if !q.contains(&path) { q.push_back(path.clone()); self.log_activity(path.to_string_lossy().to_string(), "queued", reason); }
        true
    }
    pub fn pop(&self) -> Option<PathBuf> { self.queue.lock().unwrap_or_else(|e| e.into_inner()).pop_front() }
    pub fn len(&self) -> usize { self.queue.lock().unwrap_or_else(|e| e.into_inner()).len() }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    pub fn log_activity(&self, file_path: String, action: &str, reason: &str) {
        let mut log = self.activity_log.lock().unwrap_or_else(|e| e.into_inner());
        if log.len() >= 100 { log.pop_front(); }
        log.push_back(IndexActivityRecord { timestamp: Utc::now(), file_path, action: action.to_string(), reason: reason.to_string() });
    }
    pub fn get_recent_activity(&self) -> Vec<IndexActivityRecord> { self.activity_log.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect() }
    pub fn reconcile_folder(&self, folder_path: &Path, storage: &SqliteStorage) -> Result<Vec<PathBuf>, PipelineError> {
        let discovered = FileScanner::default().scan_directory(folder_path).map_err(|e| PipelineError::Extraction(e.to_string()))?;
        let known: HashSet<String> = storage.list_all_assets().map_err(|e| PipelineError::Extraction(e.to_string()))?.into_iter().map(|a| a.file_path).collect();
        let mut missed = Vec::new();
        for file in discovered {
            let p_str = file.path.to_string_lossy().to_string();
            if !known.contains(&p_str) { missed.push(file.path.clone()); self.push(file.path, "reconciliation repair"); }
        }
        Ok(missed)
    }
}
