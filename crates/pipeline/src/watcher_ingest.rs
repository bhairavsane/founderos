use crate::chunking::TextChunker;
use crate::document_parser::DocumentParser;
use crate::file_discovery::detect_mime_type;
use crate::ingestion::IngestionPipeline;
use crate::watcher_filter::{is_cloud_stub_path, normalize_watch_path};
use founderos_domain::{Asset, AssetStatus, Chunk};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::mpsc;
use uuid::Uuid;

pub(crate) enum WriteCmd {
    Upsert(PathBuf),
    Delete(PathBuf),
}

pub(crate) fn spawn_writer_task(
    pipeline: Arc<IngestionPipeline>,
    mut rx: mpsc::Receiver<WriteCmd>,
) {
    tokio::spawn(async move {
        while let Some(cmd) = rx.recv().await {
            match cmd {
                WriteCmd::Upsert(path) => upsert_pending_fts(&pipeline, path).await,
                WriteCmd::Delete(path) => delete_matching_assets(&pipeline, &path).await,
            }
        }
    });
}

pub(crate) fn build_cloud_stub_bundle(path: &Path, size: u64, mime: String) -> (Asset, Vec<Chunk>) {
    let norm = normalize_watch_path(path);
    let path_str = norm.to_string_lossy().to_string();
    let name = norm.file_name().and_then(|n| n.to_str()).unwrap_or("cloud-file").to_string();
    let mut asset = Asset::new(path_str.clone(), name.clone(), mime, size, format!("stub:{size:x}"));
    asset.status = AssetStatus::Pending;
    asset.indexed_at = None;
    asset.metadata["cloud_stub"] = serde_json::json!(true);
    let summary = format!("Cloud file (evicted — click to hydrate): {name} | {path_str}");
    let chunk = Chunk::new_text(asset.id, 0, summary, None);
    (asset, vec![chunk])
}

async fn upsert_pending_fts(pipeline: &Arc<IngestionPipeline>, path: PathBuf) {
    if !path.is_file() {
        return;
    }
    let norm = normalize_watch_path(&path);
    let path_str = norm.to_string_lossy().to_string();
    let parsed = tokio::task::spawn_blocking(move || {
        let size = std::fs::symlink_metadata(&norm).map(|m| m.len()).unwrap_or(0);
        let mime = detect_mime_type(&norm);
        if is_cloud_stub_path(&norm) {
            return Some(build_cloud_stub_bundle(&norm, size, mime));
        }
        let doc = DocumentParser.parse_file(&norm).ok()?;
        let mut asset = Asset::new(path_str, doc.file_name, mime, size, format!("{size:x}"));
        asset.status = AssetStatus::Pending;
        asset.indexed_at = None;
        let chunker = TextChunker::default();
        let mut chunks: Vec<Chunk> = Vec::new();
        for p in &doc.pages {
            chunks.extend(chunker.chunk_text(asset.id, &p.text, p.page_number));
        }
        (!chunks.is_empty()).then_some((asset, chunks))
    })
    .await
    .ok()
    .flatten();

    let Some((asset, chunks)) = parsed else { return };
    let old_ids = find_matching_ids(pipeline, Path::new(&asset.file_path), false);
    let _ = pipeline
        .replace_asset_bundles(&old_ids, vec![(asset, chunks, Vec::new())])
        .await;
}

async fn delete_matching_assets(pipeline: &Arc<IngestionPipeline>, path: &Path) {
    let delete_ids = find_matching_ids(pipeline, path, true);
    if !delete_ids.is_empty() {
        let _ = pipeline.replace_asset_bundles(&delete_ids, Vec::new()).await;
    }
}

fn find_matching_ids(
    pipeline: &IngestionPipeline,
    path: &Path,
    include_children: bool,
) -> Vec<Uuid> {
    let target = normalize_watch_path(path);
    let Ok(map) = pipeline.storage().list_asset_index_state() else {
        return Vec::new();
    };
    map.into_iter()
        .filter_map(|(k, v)| {
            let p = normalize_watch_path(Path::new(&k));
            let matched = p == target || (include_children && p.starts_with(&target));
            matched.then_some(v.id)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_stub_bundle_records_metadata_without_reading_bytes() {
        let missing = Path::new("/nonexistent/OneDrive/2024_Seed_Term_Sheet.pdf");
        let (asset, chunks) = build_cloud_stub_bundle(missing, 4096, "application/pdf".into());
        assert_eq!(asset.metadata["cloud_stub"], serde_json::json!(true));
        assert_eq!(chunks.len(), 1);
        assert!(chunks[0].text_content.as_deref().unwrap().contains("2024_Seed_Term_Sheet.pdf"));
    }
}
