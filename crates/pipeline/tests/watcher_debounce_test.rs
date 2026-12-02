use async_trait::async_trait;
use founderos_domain::{Asset, AssetStatus, Chunk, Modality, VectorRecord, VectorSignature};
use founderos_pipeline::watcher_filter::founderos_home_dir;
use founderos_pipeline::{
    is_cloud_stub_path, is_macos_dataless_flags, is_windows_cloud_stub_attrs, DebouncedWatchQueue,
    IngestionPipeline, WatchOpKind, WatchPriority, WatcherService, MACOS_SF_DATALESS,
    WIN_FILE_ATTRIBUTE_OFFLINE, WIN_FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
    WIN_FILE_ATTRIBUTE_RECALL_ON_OPEN,
};
use founderos_runtime::{HealthStatus, InferenceProvider, RuntimeError, TaskType};
use founderos_storage::{MmapVectorStore, SqliteStorage, VectorRepository};
use notify::{event::{CreateKind, ModifyKind, RemoveKind, RenameMode}, EventKind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct OfflineCountingProvider { sig: VectorSignature, embed_calls: AtomicUsize }

impl OfflineCountingProvider {
    fn new(sig: VectorSignature) -> Self { Self { sig, embed_calls: AtomicUsize::new(0) } }
}

#[async_trait]
impl InferenceProvider for OfflineCountingProvider {
    async fn embed(&self, _: &[u8], _: Modality, _: TaskType) -> Result<Vec<f32>, RuntimeError> {
        self.embed_calls.fetch_add(1, Ordering::SeqCst);
        Err(RuntimeError::OllamaConnection("Offline in watcher test".into()))
    }
    async fn embed_text_batch(&self, _: &[String], _: TaskType) -> Result<Vec<Vec<f32>>, RuntimeError> {
        self.embed_calls.fetch_add(1, Ordering::SeqCst);
        Err(RuntimeError::OllamaConnection("Offline in watcher test".into()))
    }
    fn capabilities(&self) -> Vec<Modality> { vec![Modality::Text] }
    async fn health(&self) -> Result<HealthStatus, RuntimeError> { Ok(HealthStatus::Down { error: "offline".into() }) }
    fn identity(&self) -> VectorSignature { self.sig.clone() }
}

fn make_test_env(name: &str) -> (PathBuf, SqliteStorage, Arc<MmapVectorStore>, Arc<OfflineCountingProvider>, Arc<IngestionPipeline>) {
    let base = founderos_pipeline::watcher_filter::normalize_watch_path(&std::env::temp_dir());
    let dir = base.join(format!("founderos_w_{name}_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let sig = VectorSignature::canonical("cpu", "canonical_v1");
    let storage = SqliteStorage::open(dir.join("idx.db").to_str().unwrap()).unwrap();
    let vec_repo = Arc::new(MmapVectorStore::new(dir.join("idx.slab"), sig.clone()));
    vec_repo.init_from_storage(&storage).unwrap();
    let provider = Arc::new(OfflineCountingProvider::new(sig));
    let pipeline = Arc::new(IngestionPipeline::new(storage.clone(), vec_repo.clone(), provider.clone()));
    (dir, storage, vec_repo, provider, pipeline)
}

#[tokio::test]
async fn watcher_debounce_coalesces_atomic_save_and_commits_fts_under_500ms() {
    let (dir, storage, _vec, provider, pipeline) = make_test_env("burst");
    let root = dir.join("Documents");
    std::fs::create_dir_all(&root).unwrap();
    let (doc, tmp) = (root.join("memo.md"), root.join("memo.md.tmp"));
    std::fs::write(&doc, "Series B liquidation preference clause").unwrap();

    let queue = Arc::new(DebouncedWatchQueue::new(Duration::from_millis(120), 256, 4));
    let svc = WatcherService::start(pipeline, queue.clone()).unwrap();
    svc.watch_root(&root, Some(WatchPriority::Hot)).unwrap();

    let t0 = Instant::now();
    svc.submit_raw_event(EventKind::Create(CreateKind::File), vec![tmp.clone()]);
    svc.submit_raw_event(EventKind::Modify(ModifyKind::Name(RenameMode::Both)), vec![tmp, doc.clone()]);
    for _ in 0..5 { svc.submit_raw_event(EventKind::Modify(ModifyKind::Any), vec![doc.clone()]); }
    assert_eq!(queue.pending_len(), 1);

    while storage.search_fts("liquidation", 5).unwrap().is_empty() && t0.elapsed() < Duration::from_millis(480) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(t0.elapsed() < Duration::from_millis(500));
    assert_eq!(storage.search_fts("liquidation", 5).unwrap().len(), 1);
    assert!(storage.count_pending_embed_chunks().unwrap() >= 1);
    assert_eq!(provider.embed_calls.load(Ordering::SeqCst), 0);
    svc.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn watcher_debounce_respects_gitignore_bloat_and_attaches_new_subdir() {
    let (dir, storage, _vec, _provider, pipeline) = make_test_env("ignore");
    let root = dir.join("workspace");
    for d in ["node_modules/pkg", ".git", "secret_notes", "kept"] { std::fs::create_dir_all(root.join(d)).unwrap(); }
    std::fs::write(root.join(".gitignore"), "secret_notes/\n*.log\n").unwrap();
    std::fs::write(root.join("node_modules/pkg/a.js"), "console.log(1);").unwrap();
    std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main").unwrap();
    std::fs::write(root.join("secret_notes/priv.txt"), "top secret").unwrap();
    std::fs::write(root.join("kept/hello.md"), "public note").unwrap();

    let svc = WatcherService::start(pipeline, Arc::new(DebouncedWatchQueue::new(Duration::from_millis(80), 256, 4))).unwrap();
    assert!(svc.watch_root(&founderos_home_dir().join("data"), None).is_err());
    svc.watch_root(&root, Some(WatchPriority::Hot)).unwrap();

    assert!(svc.is_dir_watched(&root.join("kept")));
    assert!(!svc.is_dir_watched(&root.join("node_modules")) && !svc.is_dir_watched(&root.join(".git")));
    assert!(!svc.is_dir_watched(&root.join("secret_notes")));

    let sub = root.join("kept/dynamic_sub");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("fresh.txt"), "dynamically discovered quarter note").unwrap();
    svc.submit_raw_event(EventKind::Create(CreateKind::Folder), vec![sub.clone()]);
    svc.handle_notify_error(&notify::Error::new(notify::ErrorKind::MaxFilesWatch));
    assert!(svc.max_files_watch_warned());

    let deadline = Instant::now() + Duration::from_millis(2500);
    while (!svc.is_dir_watched(&sub) || storage.search_fts("dynamically", 5).unwrap().is_empty()) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(svc.is_dir_watched(&sub) && storage.search_fts("dynamically", 5).unwrap().len() == 1);
    svc.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn watcher_debounce_cloud_stub_flags_cross_platform() {
    assert!(is_macos_dataless_flags(MACOS_SF_DATALESS) && !is_macos_dataless_flags(0));
    assert!(is_windows_cloud_stub_attrs(WIN_FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS));
    assert!(is_windows_cloud_stub_attrs(WIN_FILE_ATTRIBUTE_RECALL_ON_OPEN));
    assert!(is_windows_cloud_stub_attrs(WIN_FILE_ATTRIBUTE_OFFLINE) && !is_windows_cloud_stub_attrs(0x20));
    assert!(!is_cloud_stub_path(&std::env::temp_dir()));
}

#[tokio::test]
async fn watcher_debounce_delete_and_rename_purges_fts_and_tombstones_vectors() {
    let (dir, storage, vec_repo, _provider, pipeline) = make_test_env("delete");
    let root = dir.join("Documents");
    std::fs::create_dir_all(&root).unwrap();
    let (old_path, new_path) = (root.join("alpha.md"), root.join("beta.md"));
    let mut asset = Asset::new(old_path.to_string_lossy().into(), "alpha.md".into(), "text/plain".into(), 24, "h".into());
    asset.status = AssetStatus::Indexed;
    let chunk = Chunk::new_text(asset.id, 0, "obsolete alpha token".into(), Some(1));
    let mut unit = vec![0.0f32; 768];
    unit[0] = 1.0;
    let rec = VectorRecord::new(chunk.id, asset.id, Modality::Text, vec_repo.active_signature(), unit).unwrap();
    storage.save_asset_bundles(&[(&asset, &[chunk], std::slice::from_ref(&rec))]).unwrap();
    vec_repo.insert_vectors(&[rec]).await.unwrap();

    let svc = WatcherService::start(pipeline, Arc::new(DebouncedWatchQueue::new(Duration::from_millis(80), 256, 4))).unwrap();
    svc.watch_root(&root, Some(WatchPriority::Hot)).unwrap();
    std::fs::write(&new_path, "renamed beta clause").unwrap();
    svc.submit_raw_event(EventKind::Modify(ModifyKind::Name(RenameMode::Both)), vec![old_path, new_path.clone()]);

    let deadline = Instant::now() + Duration::from_millis(2500);
    while (!storage.search_fts("obsolete", 5).unwrap().is_empty() || storage.search_fts("renamed", 5).unwrap().is_empty()) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(storage.search_fts("obsolete", 5).unwrap().is_empty() && storage.search_fts("renamed", 5).unwrap().len() == 1);
    assert_eq!(vec_repo.count().await.unwrap(), 0);

    let _ = std::fs::remove_file(&new_path);
    svc.submit_raw_event(EventKind::Remove(RemoveKind::File), vec![new_path.clone()]);
    svc.submit_raw_event(EventKind::Create(CreateKind::File), vec![new_path]);
    let deadline2 = Instant::now() + Duration::from_millis(2500);
    while !storage.search_fts("renamed", 5).unwrap().is_empty() && Instant::now() < deadline2 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(storage.search_fts("renamed", 5).unwrap().is_empty());
    svc.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn watcher_debounce_hot_preempts_cold_and_battery_throttles_cold_burst() {
    let batt = Arc::new(AtomicBool::new(true));
    let b_ref = batt.clone();
    let queue = DebouncedWatchQueue::new(Duration::from_millis(40), 128, 4)
        .with_battery_probe(Arc::new(move || b_ref.load(Ordering::Relaxed)));
    let now = Instant::now();
    for i in 0..1_200 {
        queue.record(PathBuf::from(format!("/archive/cold_{i}.txt")), WatchOpKind::Upsert, WatchPriority::Cold, now);
    }
    assert_eq!(queue.pending_len(), 128);
    for h in 0..3 {
        assert!(queue.record(PathBuf::from(format!("/Users/x/Documents/hot_{h}.md")), WatchOpKind::Upsert, WatchPriority::Hot, now));
    }
    assert_eq!(queue.pending_len(), 128);
    let (hot, cold) = queue.take_ready_at(now + Duration::from_millis(50), queue.is_on_battery());
    assert_eq!((hot.len(), cold.len(), queue.pending_len()), (3, 4, 121));
}
