use crate::batch_prep::{
    filter_work_items, wait_paused_or_cancelled, BatchProgressState, PreparedItem,
};
use crate::batch_workers::{handle_media_item, produce_prepared};
use crate::error::PipelineError;
use crate::file_discovery::DiscoveredFile;
use crate::ingestion::IngestionPipeline;
use crate::progress::{FileRef, ProgressPublisher, RunState};
use founderos_domain::{Asset, AssetStatus, Chunk, Modality, VectorRecord};
use founderos_runtime::TaskType;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc;
use uuid::Uuid;

const EMBED_BATCH_MAX_CHUNKS: usize = 32;
const EMBED_BATCH_MAX_CHARS: usize = 40_000;

struct WriteBatch {
    bundles: Vec<(Asset, Vec<Chunk>, Vec<VectorRecord>)>,
    delete_ids: Vec<Uuid>,
}

type PendingItem = (Asset, Vec<Chunk>, Option<Uuid>, DiscoveredFile);

struct BatchAccumulator {
    items: Vec<PendingItem>,
    chunks: usize,
    chars: usize,
}

impl BatchAccumulator {
    fn new() -> Self {
        Self { items: Vec::new(), chunks: 0, chars: 0 }
    }
}

struct EmbedCtx<'a> {
    pipeline: &'a Arc<IngestionPipeline>,
    write_tx: &'a mpsc::Sender<WriteBatch>,
    publisher: &'a mut Option<ProgressPublisher>,
    state: &'a mut BatchProgressState,
    cancelled: &'a Arc<AtomicBool>,
}

pub(crate) async fn run_pipelined_batch(
    pipeline: Arc<IngestionPipeline>,
    files: Vec<DiscoveredFile>,
    mut publisher: Option<ProgressPublisher>,
    run_id: String,
    paused: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
) -> Result<usize, PipelineError> {
    let mut state = BatchProgressState::new(run_id, &files);
    if cancelled.load(Ordering::SeqCst) {
        state.emit(&mut publisher, RunState::Cancelled, None, None);
        return Ok(0);
    }
    let existing = pipeline.storage().list_asset_index_state().unwrap_or_default();
    let work_items = filter_work_items(files, &existing, &mut state);
    if work_items.is_empty() || cancelled.load(Ordering::SeqCst) {
        let s = if cancelled.load(Ordering::SeqCst) { RunState::Cancelled } else { RunState::Completed };
        state.emit(&mut publisher, s, None, None);
        return Ok(state.completed as usize);
    }

    let (prep_tx, mut prep_rx) = mpsc::channel::<PreparedItem>(8);
    let (prod_p, prod_c) = (paused.clone(), cancelled.clone());
    tokio::spawn(async move { produce_prepared(work_items, prep_tx, prod_p, prod_c).await; });

    let (write_tx, writer_handle) = spawn_writer(pipeline.clone(), cancelled.clone());
    let mut ctx = EmbedCtx {
        pipeline: &pipeline,
        write_tx: &write_tx,
        publisher: &mut publisher,
        state: &mut state,
        cancelled: &cancelled,
    };
    consume_and_embed(&mut ctx, &mut prep_rx, &paused).await?;
    drop(write_tx);
    let _ = writer_handle.await;

    let s = if cancelled.load(Ordering::SeqCst) { RunState::Cancelled } else { RunState::Completed };
    state.emit(&mut publisher, s, None, None);
    Ok(state.completed as usize)
}

fn spawn_writer(
    pipeline: Arc<IngestionPipeline>,
    cancelled: Arc<AtomicBool>,
) -> (mpsc::Sender<WriteBatch>, tokio::task::JoinHandle<()>) {
    let (write_tx, mut write_rx) = mpsc::channel::<WriteBatch>(4);
    let handle = tokio::spawn(async move {
        while let Some(wb) = write_rx.recv().await {
            if cancelled.load(Ordering::SeqCst) {
                break;
            }
            let _ = pipeline.replace_asset_bundles(&wb.delete_ids, wb.bundles).await;
        }
    });
    (write_tx, handle)
}

async fn consume_and_embed(
    ctx: &mut EmbedCtx<'_>,
    prep_rx: &mut mpsc::Receiver<PreparedItem>,
    paused: &Arc<AtomicBool>,
) -> Result<(), PipelineError> {
    let mut acc = BatchAccumulator::new();
    while let Some(item) = prep_rx.recv().await {
        if wait_paused_or_cancelled(paused, ctx.cancelled).await {
            return Ok(());
        }
        dispatch_item(ctx, &mut acc, item).await;
    }
    if !ctx.cancelled.load(Ordering::SeqCst) {
        flush_pending_texts(ctx, &mut acc).await;
    }
    Ok(())
}

async fn dispatch_item(ctx: &mut EmbedCtx<'_>, acc: &mut BatchAccumulator, item: PreparedItem) {
    match item {
        PreparedItem::Failed { file, error } => {
            ctx.state.record_failure(&file, format!("Corrupt or unsupported: {error}"));
        }
        PreparedItem::EmptyAsset { file, replace_old_id } => {
            if let Some(old_id) = replace_old_id {
                let _ = ctx.write_tx.send(WriteBatch { bundles: Vec::new(), delete_ids: vec![old_id] }).await;
            }
            ctx.state.completed += 1;
            ctx.state.bytes_done += file.size_bytes;
        }
        PreparedItem::MediaFile { file, replace_old_id } => {
            flush_pending_texts(ctx, acc).await;
            handle_media_item(ctx.pipeline, file, replace_old_id, ctx.state).await;
        }
        PreparedItem::TextAsset { file, asset, chunks, replace_old_id } => {
            let f_ref = FileRef { name: file.name.clone(), path: file.path.to_string_lossy().to_string() };
            ctx.state.emit(ctx.publisher, RunState::Running, Some(f_ref), Some(file.modality));
            let c_chars: usize = chunks.iter().map(|c| c.text_content.as_deref().map_or(0, str::len)).sum();
            if !acc.items.is_empty() && (acc.chunks + chunks.len() > EMBED_BATCH_MAX_CHUNKS || acc.chars + c_chars > EMBED_BATCH_MAX_CHARS) {
                flush_pending_texts(ctx, acc).await;
            }
            if chunks.len() >= EMBED_BATCH_MAX_CHUNKS || c_chars >= EMBED_BATCH_MAX_CHARS {
                embed_large_asset(ctx, *asset, chunks, replace_old_id, file).await;
            } else {
                acc.chunks += chunks.len();
                acc.chars += c_chars;
                acc.items.push((*asset, chunks, replace_old_id, file));
            }
        }
    }
}

async fn flush_pending_texts(ctx: &mut EmbedCtx<'_>, acc: &mut BatchAccumulator) {
    if acc.items.is_empty() || ctx.cancelled.load(Ordering::SeqCst) {
        return;
    }
    let items = std::mem::take(&mut acc.items);
    (acc.chunks, acc.chars) = (0, 0);
    let all_texts: Vec<String> = items
        .iter()
        .flat_map(|(_, chunks, _, _)| chunks.iter().map(|c| c.text_content.as_deref().unwrap_or_default().to_string()))
        .collect();
    match crate::embed_batch::embed_texts_cached_bucketed(ctx.pipeline, &all_texts, TaskType::DocumentChunk, EMBED_BATCH_MAX_CHUNKS).await {
        Ok(vecs) if !ctx.cancelled.load(Ordering::SeqCst) => {
            commit_embedded_items(ctx, items, vecs).await;
            ctx.state.emit(ctx.publisher, RunState::Running, None, Some(Modality::Text));
        }
        Ok(_) => {}
        Err(e) => commit_pending_items(ctx, items, &e.to_string()).await,
    }
}

async fn commit_pending_items(ctx: &mut EmbedCtx<'_>, items: Vec<PendingItem>, reason: &str) {
    let mut bundles = Vec::with_capacity(items.len());
    let mut delete_ids = Vec::new();
    for (mut asset, chunks, old_id, file) in items {
        asset.status = AssetStatus::Pending;
        asset.indexed_at = None;
        asset.metadata["embed_pending_reason"] = serde_json::json!(reason);
        if let Some(id) = old_id { delete_ids.push(id); }
        bundles.push((asset, chunks, Vec::new()));
        ctx.state.completed += 1;
        ctx.state.bytes_done += file.size_bytes;
    }
    let _ = ctx.write_tx.send(WriteBatch { bundles, delete_ids }).await;
    ctx.state.emit(ctx.publisher, RunState::Running, None, Some(Modality::Text));
}

async fn commit_embedded_items(ctx: &mut EmbedCtx<'_>, items: Vec<PendingItem>, vecs: Vec<Vec<f32>>) {
    let mut offset = 0;
    let mut bundles = Vec::with_capacity(items.len());
    let mut delete_ids = Vec::new();
    let sig = ctx.pipeline.vector_repo().active_signature();
    for (mut asset, chunks, old_id, file) in items {
        let end = offset + chunks.len();
        let recs: Result<Vec<VectorRecord>, _> = chunks
            .iter()
            .zip(vecs[offset..end].iter().cloned())
            .map(|(c, v)| VectorRecord::new(c.id, asset.id, Modality::Text, sig, v))
            .collect();
        offset = end;
        match recs {
            Ok(v) => {
                crate::meeting_claims::annotate_doc_contradictions(ctx.pipeline, &mut asset, &chunks).await;
                if let Some(id) = old_id { delete_ids.push(id); }
                bundles.push((asset, chunks, v));
                ctx.state.completed += 1;
                ctx.state.bytes_done += file.size_bytes;
            }
            Err(e) => ctx.state.record_failure(&file, format!("Vector error: {e}")),
        }
    }
    let _ = ctx.write_tx.send(WriteBatch { bundles, delete_ids }).await;
}

async fn embed_large_asset(
    ctx: &mut EmbedCtx<'_>,
    asset: Asset,
    chunks: Vec<Chunk>,
    replace_old_id: Option<Uuid>,
    file: DiscoveredFile,
) {
    let mut vecs = Vec::with_capacity(chunks.len());
    for batch in chunks.chunks(EMBED_BATCH_MAX_CHUNKS) {
        if ctx.cancelled.load(Ordering::SeqCst) { return; }
        let texts: Vec<String> = batch.iter().map(|c| c.text_content.as_deref().unwrap_or_default().to_string()).collect();
        match crate::embed_batch::embed_texts_cached_bucketed(ctx.pipeline, &texts, TaskType::DocumentChunk, EMBED_BATCH_MAX_CHUNKS).await {
            Ok(v) => vecs.extend(v),
            Err(e) => {
                commit_pending_items(ctx, vec![(asset, chunks, replace_old_id, file)], &e.to_string()).await;
                return;
            }
        }
    }
    if !ctx.cancelled.load(Ordering::SeqCst) {
        commit_embedded_items(ctx, vec![(asset, chunks, replace_old_id, file)], vecs).await;
    }
}
