use crate::error::PipelineError;
use crate::ingestion::IngestionPipeline;
use crate::watcher_filter::{
    discover_watch_tree, is_cloud_stub_path, is_founderos_internal_path,
    is_hardcoded_ignored_path, is_ignored_by_ancestors, is_supported_watch_file,
    normalize_watch_path,
};
use crate::watcher_ingest::{spawn_writer_task, WriteCmd};
use crate::watcher_queue::{
    classify_folder_priority, DebouncedWatchQueue, WatchOpKind, WatchPriority,
};
use notify::{
    event::{ModifyKind, RenameMode},
    Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

pub struct WatcherService {
    watcher: Arc<Mutex<Option<RecommendedWatcher>>>,
    roots: Arc<Mutex<Vec<(PathBuf, WatchPriority)>>>,
    watched_dirs: Arc<Mutex<HashSet<PathBuf>>>,
    queue: Arc<DebouncedWatchQueue>,
    meta_tx: mpsc::UnboundedSender<PathBuf>,
    write_tx: mpsc::Sender<WriteCmd>,
    shutdown: Arc<AtomicBool>,
    max_files_watch_warned: Arc<AtomicBool>,
}

impl WatcherService {
    pub fn start(pipeline: Arc<IngestionPipeline>, queue: Arc<DebouncedWatchQueue>) -> Result<Arc<Self>, PipelineError> {
        if tokio::runtime::Handle::try_current().is_err() {
            return Err(PipelineError::Search("WatcherService requires an active Tokio runtime".into()));
        }
        let watcher_slot = Arc::new(Mutex::new(None));
        let (meta_tx, meta_rx) = mpsc::unbounded_channel();
        let (write_tx, write_rx) = mpsc::channel(256);
        let svc = Arc::new(Self {
            watcher: watcher_slot.clone(), roots: Arc::new(Mutex::new(Vec::new())), watched_dirs: Arc::new(Mutex::new(HashSet::new())),
            queue, meta_tx, write_tx, shutdown: Arc::new(AtomicBool::new(false)), max_files_watch_warned: Arc::new(AtomicBool::new(false)),
        });
        let cb_svc = Arc::downgrade(&svc);
        let raw_watcher = RecommendedWatcher::new(
            move |res: Result<Event, notify::Error>| {
                if let Some(s) = cb_svc.upgrade() {
                    match res { Ok(ev) => s.submit_raw_event(ev.kind, ev.paths), Err(e) => s.handle_notify_error(&e) }
                }
            },
            Config::default(),
        ).map_err(|e| PipelineError::Extraction(e.to_string()))?;
        *watcher_slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(raw_watcher);
        spawn_meta_task(Arc::downgrade(&svc), meta_rx);
        spawn_writer_task(pipeline, write_rx);
        spawn_dispatch_task(Arc::downgrade(&svc));
        Ok(svc)
    }

    pub fn handle_notify_error(&self, err: &notify::Error) {
        if matches!(err.kind, notify::ErrorKind::MaxFilesWatch) {
            self.max_files_watch_warned.store(true, Ordering::Relaxed);
            tracing::warn!("Watcher hit MaxFilesWatch OS limit (ENOSPC): {err}");
        } else {
            tracing::warn!("Watcher OS error: {err}");
        }
    }

    pub fn max_files_watch_warned(&self) -> bool { self.max_files_watch_warned.load(Ordering::Relaxed) }
    pub fn watched_dir_count(&self) -> usize { self.watched_dirs.lock().unwrap_or_else(|e| e.into_inner()).len() }
    pub fn queue(&self) -> &Arc<DebouncedWatchQueue> { &self.queue }
    pub fn shutdown(&self) { self.shutdown.store(true, Ordering::SeqCst); }

    pub fn is_dir_watched(&self, dir: &Path) -> bool {
        let norm = normalize_watch_path(&dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf()));
        self.watched_dirs.lock().unwrap_or_else(|e| e.into_inner()).contains(&norm)
    }

    pub fn watch_root(&self, root: &Path, explicit_priority: Option<WatchPriority>) -> Result<usize, PipelineError> {
        let canon = normalize_watch_path(&root.canonicalize().map_err(|e| PipelineError::Extraction(e.to_string()))?);
        if is_founderos_internal_path(&canon) {
            return Err(PipelineError::Extraction("Refusing to watch ~/.founderos directory".into()));
        }
        let prio = explicit_priority.unwrap_or_else(|| classify_folder_priority(&canon, &[]));
        {
            let mut g = self.roots.lock().unwrap_or_else(|e| e.into_inner());
            if !g.iter().any(|(p, _)| p == &canon) { g.push((canon.clone(), prio)); }
        }
        Ok(self.attach_tree(&canon))
    }

    fn attach_tree(&self, base_dir: &Path) -> usize {
        let tree = discover_watch_tree(base_dir);
        let mut attached = 0usize;
        let mut w_guard = self.watcher.lock().unwrap_or_else(|e| e.into_inner());
        let mut dirs = self.watched_dirs.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref mut w) = *w_guard {
            for dir in tree.watch_dirs {
                if dirs.contains(&dir) { continue; }
                match w.watch(&dir, RecursiveMode::NonRecursive) {
                    Ok(()) => { dirs.insert(dir); attached += 1; }
                    Err(e) => {
                        self.handle_notify_error(&e);
                        if matches!(e.kind, notify::ErrorKind::MaxFilesWatch) { break; }
                    }
                }
            }
        }
        attached
    }

    fn priority_for(&self, path: &Path) -> WatchPriority {
        let norm = normalize_watch_path(path);
        let g = self.roots.lock().unwrap_or_else(|e| e.into_inner());
        g.iter().find(|(r, _)| norm.starts_with(r)).map(|(_, p)| *p).unwrap_or(WatchPriority::Cold)
    }

    pub fn submit_raw_event(&self, kind: EventKind, paths: Vec<PathBuf>) {
        let roots: Vec<PathBuf> = self.roots.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(p, _)| p.clone()).collect();
        let now = Instant::now();
        match kind {
            EventKind::Modify(ModifyKind::Name(RenameMode::Both)) if paths.len() >= 2 => {
                self.enqueue_delete(&paths[0], now);
                self.enqueue_create_or_modify(&paths[1], &roots, now);
            }
            EventKind::Modify(ModifyKind::Name(RenameMode::From)) | EventKind::Remove(_) => {
                for p in &paths { self.enqueue_delete(p, now); }
            }
            EventKind::Modify(ModifyKind::Name(_)) => {
                for p in &paths { if p.exists() { self.enqueue_create_or_modify(p, &roots, now); } else { self.enqueue_delete(p, now); } }
            }
            EventKind::Create(_) | EventKind::Modify(_) => {
                for p in &paths { self.enqueue_create_or_modify(p, &roots, now); }
            }
            _ => {}
        }
    }

    fn enqueue_delete(&self, path: &Path, now: Instant) {
        let norm = normalize_watch_path(path);
        let mut dirs = self.watched_dirs.lock().unwrap_or_else(|e| e.into_inner());
        if dirs.remove(&norm) {
            if let Some(ref mut w) = *self.watcher.lock().unwrap_or_else(|e| e.into_inner()) { let _ = w.unwatch(&norm); }
        }
        drop(dirs);
        if is_hardcoded_ignored_path(&norm) { return; }
        self.queue.record(norm.clone(), WatchOpKind::Delete, self.priority_for(&norm), now);
    }

    fn enqueue_create_or_modify(&self, path: &Path, roots: &[PathBuf], now: Instant) {
        let norm = normalize_watch_path(path);
        let is_dir = std::fs::symlink_metadata(&norm).map(|m| m.is_dir()).unwrap_or(false);
        if is_ignored_by_ancestors(roots, &norm, is_dir) { return; }
        if is_dir { let _ = self.meta_tx.send(norm); return; }
        if is_supported_watch_file(&norm) && !is_cloud_stub_path(&norm) {
            self.queue.record(norm.clone(), WatchOpKind::Upsert, self.priority_for(&norm), now);
        }
    }
}

fn spawn_meta_task(svc_weak: Weak<WatcherService>, mut rx: mpsc::UnboundedReceiver<PathBuf>) {
    tokio::spawn(async move {
        while let Some(dir) = rx.recv().await {
            let Some(svc) = svc_weak.upgrade() else { break };
            if svc.shutdown.load(Ordering::Relaxed) { break; }
            svc.attach_tree(&dir);
            let now = Instant::now();
            for file in discover_watch_tree(&dir).files {
                svc.queue.record(file.clone(), WatchOpKind::Upsert, svc.priority_for(&file), now);
            }
        }
    });
}

fn spawn_dispatch_task(svc_weak: Weak<WatcherService>) {
    tokio::spawn(async move {
        let mut cold_cooldown = Instant::now();
        loop {
            tokio::time::sleep(Duration::from_millis(40)).await;
            let Some(svc) = svc_weak.upgrade() else { break };
            if svc.shutdown.load(Ordering::Relaxed) { break; }
            let on_batt = svc.queue.is_on_battery();
            let (hot, cold) = svc.queue.take_ready_at(Instant::now(), on_batt);
            for ev in hot {
                let cmd = match ev.op { WatchOpKind::Upsert => WriteCmd::Upsert(ev.path), WatchOpKind::Delete => WriteCmd::Delete(ev.path) };
                if svc.write_tx.send(cmd).await.is_err() { return; }
            }
            if !cold.is_empty() && (!on_batt || cold_cooldown.elapsed() >= Duration::from_millis(400)) {
                cold_cooldown = Instant::now();
                for ev in cold {
                    let cmd = match ev.op { WatchOpKind::Upsert => WriteCmd::Upsert(ev.path), WatchOpKind::Delete => WriteCmd::Delete(ev.path) };
                    if svc.write_tx.send(cmd).await.is_err() { return; }
                }
            }
        }
    });
}
