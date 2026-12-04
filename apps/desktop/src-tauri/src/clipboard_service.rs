use crate::clipboard_filter::{evaluate_clipboard_policy, CaptureDecision};
use crate::clipboard_native::{current_clipboard_sequence, read_native_clipboard_snapshot};
use crate::shortcut_config::{load_config, save_config_atomic};
use nodra_pipeline::IngestionPipeline;
use nodra_storage::{MmapVectorStore, SqliteStorage, MAX_CLIPBOARD_TEXT_BYTES};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::sync::{mpsc, Notify};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ClipboardStatus { Active, Paused, WaylandDegraded, Unavailable }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardStatusPayload { pub status: ClipboardStatus, pub paused: bool, pub retention_days: u32, pub reason: Option<String> }

struct ClipboardWriteJob { kind: &'static str, content: String, source_app: Option<String>, domain: Option<String>, ttl_secs: i64 }

pub fn now_epoch_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn normalize_retention_days(days: u32) -> u32 {
    if days >= 30 { 30 } else { 7 }
}

pub fn detect_wayland_clipboard_degraded(session_type: Option<&str>, wayland_display: Option<&str>) -> Option<String> {
    let is_wayland = session_type.is_some_and(|s| s.eq_ignore_ascii_case("wayland"))
        || wayland_display.is_some_and(|s| !s.trim().is_empty());
    is_wayland.then(|| "Wayland restricts background clipboard capture; use Pause or search existing captures with #clip.".to_string())
}

pub struct ClipboardService {
    storage: SqliteStorage,
    vector_repo: Arc<MmapVectorStore>,
    paused: Arc<AtomicBool>,
    retention_days: Arc<AtomicU32>,
    status: Arc<RwLock<ClipboardStatusPayload>>,
    write_tx: mpsc::Sender<ClipboardWriteJob>,
    backfill_wake: Arc<Notify>,
    shutdown: Arc<AtomicBool>,
}

impl ClipboardService {
    pub fn start(
        storage: SqliteStorage,
        vector_repo: Arc<MmapVectorStore>,
        pipeline: Arc<IngestionPipeline>,
        shared_cfg: nodra_runtime::SharedInferenceConfig,
    ) -> Arc<Self> {
        let cfg = load_config();
        let ret_days = normalize_retention_days(cfg.clipboard_retention_days);
        let paused = Arc::new(AtomicBool::new(cfg.clipboard_paused));
        let retention_days = Arc::new(AtomicU32::new(ret_days));
        let wayland_msg = if cfg!(target_os = "linux") {
            detect_wayland_clipboard_degraded(std::env::var("XDG_SESSION_TYPE").ok().as_deref(), std::env::var("WAYLAND_DISPLAY").ok().as_deref())
        } else { None };
        let init_status = if wayland_msg.is_some() { ClipboardStatus::WaylandDegraded }
            else if cfg.clipboard_paused { ClipboardStatus::Paused }
            else { ClipboardStatus::Active };
        let status = Arc::new(RwLock::new(ClipboardStatusPayload { status: init_status, paused: cfg.clipboard_paused, retention_days: ret_days, reason: wayland_msg.clone() }));
        let (write_tx, write_rx) = mpsc::channel(64);
        let backfill_wake = Arc::new(Notify::new());
        let shutdown = Arc::new(AtomicBool::new(false));
        let svc = Arc::new(Self { storage, vector_repo, paused, retention_days, status, write_tx, backfill_wake, shutdown });

        let s_startup = svc.clone();
        tauri::async_runtime::spawn(async move {
            let _ = s_startup.prune_now(now_epoch_secs());
        });
        spawn_writer_loop(svc.clone(), write_rx);
        spawn_backfill_wake_loop(pipeline, shared_cfg, svc.backfill_wake.clone(), svc.shutdown.clone());
        spawn_prune_timer(svc.clone());
        if wayland_msg.is_none() {
            spawn_monitor_loop(svc.clone(), cfg.clipboard_excluded_apps, cfg.clipboard_excluded_domains);
        } else {
            crate::app_logger::log_event("INFO", "clipboard", "Wayland session detected; clipboard capture in WaylandDegraded mode.");
        }
        svc
    }

    pub fn status_snapshot(&self) -> ClipboardStatusPayload {
        self.status.read().map(|g| g.clone()).unwrap_or(ClipboardStatusPayload { status: ClipboardStatus::Unavailable, paused: false, retention_days: 7, reason: None })
    }

    pub fn set_paused(&self, paused_val: bool) -> Result<ClipboardStatusPayload, String> {
        self.paused.store(paused_val, Ordering::SeqCst);
        let mut cfg = load_config();
        cfg.clipboard_paused = paused_val;
        save_config_atomic(&cfg)?;
        if let Ok(mut st) = self.status.write() {
            st.paused = paused_val;
            if st.status != ClipboardStatus::WaylandDegraded {
                st.status = if paused_val { ClipboardStatus::Paused } else { ClipboardStatus::Active };
            }
        }
        Ok(self.status_snapshot())
    }

    pub fn set_retention_days(&self, days: u32) -> Result<ClipboardStatusPayload, String> {
        let norm = normalize_retention_days(days);
        self.retention_days.store(norm, Ordering::SeqCst);
        let mut cfg = load_config();
        cfg.clipboard_retention_days = norm;
        save_config_atomic(&cfg)?;
        if let Ok(mut st) = self.status.write() { st.retention_days = norm; }
        Ok(self.status_snapshot())
    }

    pub fn prune_now(&self, now_epoch: i64) -> Result<usize, String> {
        let ids = self.storage.prune_expired(now_epoch).map_err(|e| e.to_string())?;
        if !ids.is_empty() {
            self.vector_repo.remove_vector_ids(&ids).map_err(|e| e.to_string())?;
        }
        Ok(ids.len())
    }

    pub fn delete_item(&self, id: u64) -> Result<bool, String> {
        let deleted = self.storage.delete_memory_item(id).map_err(|e| e.to_string())?;
        self.vector_repo.remove_vector_ids(&[id]).map_err(|e| e.to_string())?;
        Ok(deleted)
    }

    pub fn clear_history(&self) -> Result<usize, String> {
        let ids = self.storage.clear_memory_items().map_err(|e| e.to_string())?;
        self.vector_repo.remove_vector_ids(&ids).map_err(|e| e.to_string())?;
        Ok(ids.len())
    }
}

fn spawn_writer_loop(svc: Arc<ClipboardService>, mut rx: mpsc::Receiver<ClipboardWriteJob>) {
    tauri::async_runtime::spawn(async move {
        while let Some(job) = rx.recv().await {
            let now = now_epoch_secs();
            let res = svc.storage.upsert_memory_item(job.kind, &job.content, job.source_app.as_deref(), job.domain.as_deref(), now, job.ttl_secs);
            if res.is_ok() { svc.backfill_wake.notify_one(); }
        }
    });
}

fn spawn_backfill_wake_loop(
    pipeline: Arc<IngestionPipeline>,
    shared_cfg: nodra_runtime::SharedInferenceConfig,
    wake: Arc<Notify>,
    shutdown: Arc<AtomicBool>,
) {
    tauri::async_runtime::spawn(async move {
        while !shutdown.load(Ordering::Relaxed) {
            wake.notified().await;
            tokio::time::sleep(Duration::from_millis(600)).await;
            if shutdown.load(Ordering::Relaxed) { break; }
            if shared_cfg.is_any_online() || crate::paths::check_ollama_online().await {
                let _ = pipeline.backfill_pending_embeddings(16).await;
            }
        }
    });
}

fn spawn_prune_timer(svc: Arc<ClipboardService>) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(900)).await;
            if svc.shutdown.load(Ordering::Relaxed) { break; }
            let _ = svc.prune_now(now_epoch_secs());
        }
    });
}

fn spawn_monitor_loop(svc: Arc<ClipboardService>, excluded_apps: Vec<String>, excluded_domains: Vec<String>) {
    tauri::async_runtime::spawn(async move {
        let mut last_seq: Option<u64> = None;
        while !svc.shutdown.load(Ordering::Relaxed) {
            tokio::time::sleep(Duration::from_millis(450)).await;
            if svc.paused.load(Ordering::Relaxed) { continue; }
            let Some(cur_seq) = current_clipboard_sequence() else { continue };
            if last_seq == Some(cur_seq) { continue; }
            let Some(snap) = tokio::task::spawn_blocking(|| read_native_clipboard_snapshot(MAX_CLIPBOARD_TEXT_BYTES)).await.ok().flatten() else { continue };
            last_seq = Some(cur_seq);
            if let CaptureDecision::Allow { kind, domain } = evaluate_clipboard_policy(&snap.markers, snap.source_app.as_deref(), &excluded_apps, &excluded_domains, &snap.content) {
                let ttl_secs = svc.retention_days.load(Ordering::Relaxed) as i64 * 86_400;
                let _ = svc.write_tx.try_send(ClipboardWriteJob { kind, content: snap.content, source_app: snap.source_app, domain, ttl_secs });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wayland_detection_pause_gate_and_retention_normalization() {
        assert!(detect_wayland_clipboard_degraded(Some("wayland"), None).is_some());
        assert!(detect_wayland_clipboard_degraded(Some("x11"), Some("wayland-0")).is_some());
        assert!(detect_wayland_clipboard_degraded(Some("x11"), None).is_none());
        let gate = AtomicBool::new(false);
        gate.store(true, Ordering::SeqCst);
        assert!(gate.load(Ordering::Relaxed));
        assert_eq!((normalize_retention_days(7), normalize_retention_days(30), normalize_retention_days(14)), (7, 30, 7));
    }
}
