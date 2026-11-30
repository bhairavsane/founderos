use crate::archive_export::VirtualBundle;
use crate::chunking::{AudioChunker, TextChunker};
use crate::document_parser::{ParsedDocument, ParsedPage};
use crate::error::PipelineError;
use founderos_domain::{Asset, AssetStatus, Chunk, Modality, VectorRecord};
use founderos_runtime::{InferenceProvider, TaskType};
use founderos_storage::{SqliteStorage, VectorRepository};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use uuid::Uuid;

pub type VideoAudioTrack<'a> = (&'a [u8], &'a [(f64, f64, String)], f64);

pub struct IngestionPipeline {
    storage: SqliteStorage,
    vector_repo: Arc<dyn VectorRepository>,
    provider: Arc<dyn InferenceProvider>,
    text_chunker: TextChunker,
    audio_chunker: AudioChunker,
}

impl IngestionPipeline {
    pub fn new(
        storage: SqliteStorage,
        vector_repo: Arc<dyn VectorRepository>,
        provider: Arc<dyn InferenceProvider>,
    ) -> Self {
        Self {
            storage,
            vector_repo,
            provider,
            text_chunker: TextChunker::default(),
            audio_chunker: AudioChunker::default(),
        }
    }

    pub(crate) fn storage(&self) -> &SqliteStorage {
        &self.storage
    }

    pub(crate) fn vector_repo(&self) -> &Arc<dyn VectorRepository> {
        &self.vector_repo
    }

    pub(crate) fn provider(&self) -> &Arc<dyn InferenceProvider> {
        &self.provider
    }

    pub(crate) fn audio_chunker(&self) -> &AudioChunker {
        &self.audio_chunker
    }

    pub(crate) async fn replace_asset_bundles(
        &self,
        delete_ids: &[Uuid],
        bundles: Vec<(Asset, Vec<Chunk>, Vec<VectorRecord>)>,
    ) -> Result<(), PipelineError> {
        if delete_ids.is_empty() && bundles.is_empty() {
            return Ok(());
        }
        let all_vecs: Vec<VectorRecord> = bundles.iter().flat_map(|(_, _, v)| v.iter().cloned()).collect();
        let refs: Vec<(&Asset, &[Chunk], &[VectorRecord])> =
            bundles.iter().map(|(a, c, v)| (a, c.as_slice(), v.as_slice())).collect();
        self.storage
            .replace_asset_bundles(delete_ids, &refs)
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;
        self.vector_repo
            .delete_by_assets(delete_ids)
            .await
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;
        self.vector_repo
            .insert_vectors(&all_vecs)
            .await
            .map_err(|e| PipelineError::Extraction(e.to_string()))
    }

    pub(crate) async fn commit_asset_bundles(
        &self,
        bundles: Vec<(Asset, Vec<Chunk>, Vec<VectorRecord>)>,
    ) -> Result<(), PipelineError> {
        self.replace_asset_bundles(&[], bundles).await
    }

    pub(crate) fn persist_bundle_sync_prep(
        &self,
        asset: &mut Asset,
        chunks: &[Chunk],
        vecs: Vec<Vec<f32>>,
        modality: Modality,
    ) -> Result<Vec<VectorRecord>, PipelineError> {
        asset.mark_indexed();
        let sig = self.vector_repo.active_signature();
        chunks
            .iter()
            .zip(vecs)
            .map(|(c, v)| {
                VectorRecord::new(c.id, c.asset_id, modality, sig, v)
                    .map_err(|e| PipelineError::Extraction(e.to_string()))
            })
            .collect()
    }

    pub async fn ingest_text_document(
        &self,
        path: String,
        name: String,
        text: &str,
    ) -> Result<Asset, PipelineError> {
        let doc = ParsedDocument {
            file_name: name,
            pages: vec![ParsedPage {
                page_number: None,
                text: text.to_string(),
            }],
        };
        self.ingest_document_asset(path, "text/plain".into(), &doc).await
    }

    pub async fn ingest_document_asset(
        &self,
        path: String,
        mime: String,
        doc: &ParsedDocument,
    ) -> Result<Asset, PipelineError> {
        let total: usize = doc.pages.iter().map(|p| p.text.len()).sum();
        let mut h = Sha256::new();
        for p in &doc.pages { h.update(p.text.as_bytes()); }
        let sha = format!("{:x}", h.finalize());
        let mut asset = Asset::new(path, doc.file_name.clone(), mime, total as u64, sha);
        let mut all_chunks = Vec::new();
        for page in &doc.pages {
            all_chunks.extend(self.text_chunker.chunk_text(asset.id, &page.text, page.page_number));
        }
        let mut all_vecs = Vec::with_capacity(all_chunks.len());
        for batch in all_chunks.chunks(32) {
            let texts: Vec<String> = batch
                .iter()
                .map(|c| c.text_content.as_deref().unwrap_or_default().to_string())
                .collect();
            let vectors = self
                .provider
                .embed_text_batch(&texts, TaskType::DocumentChunk)
                .await
                .map_err(|e| PipelineError::Extraction(e.to_string()))?;
            all_vecs.extend(vectors);
        }
        let recs = self.persist_bundle_sync_prep(&mut asset, &all_chunks, all_vecs, Modality::Text)?;
        self.commit_asset_bundles(vec![(asset.clone(), all_chunks, recs)]).await?;
        Ok(asset)
    }

    pub async fn delete_asset(&self, asset_id: &Uuid) -> Result<(), PipelineError> {
        self.vector_repo
            .delete_by_asset(asset_id)
            .await
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;
        self.storage
            .delete_asset(asset_id)
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;
        Ok(())
    }

    pub async fn backfill_pending_embeddings(&self, batch_limit: usize) -> Result<usize, PipelineError> {
        crate::pending_backfill::backfill_pending_batch(self, batch_limit).await
    }

    /// Ingests virtual work-app bundles (Slack, Notion, Loopback Tap) with deep-link metadata; offline-safe.
    pub async fn ingest_virtual_bundles(&self, bundles: &[VirtualBundle]) -> Result<usize, PipelineError> {
        let existing = self.storage.list_asset_index_state().unwrap_or_default();
        let mut to_commit = Vec::new();
        let mut delete_ids = Vec::new();
        for b in bundles {
            if b.text.trim().is_empty() { continue; }
            let sha = format!("{:x}", Sha256::digest(b.text.as_bytes()));
            let mut asset = Asset::new(b.virtual_uri.clone(), b.display_name.clone(), "text/plain".into(), b.text.len() as u64, sha);
            asset.metadata["deep_link"] = serde_json::json!(b.deep_link);
            asset.metadata["trust_tier"] = serde_json::json!(b.trust_tier);
            let chunks = self.text_chunker.chunk_text(asset.id, &b.text, Some(1));
            if chunks.is_empty() { continue; }
            if let Some(prev) = existing.get(&b.virtual_uri) { delete_ids.push(prev.id); }
            let texts: Vec<String> = chunks.iter().map(|c| c.text_content.clone().unwrap_or_default()).collect();
            let recs = match self.provider.embed_text_batch(&texts, TaskType::DocumentChunk).await {
                Ok(vecs) => self.persist_bundle_sync_prep(&mut asset, &chunks, vecs, Modality::Text)?,
                Err(_) => { asset.status = AssetStatus::Pending; asset.indexed_at = None; Vec::new() }
            };
            to_commit.push((asset, chunks, recs));
        }
        let count = to_commit.len();
        self.replace_asset_bundles(&delete_ids, to_commit).await?;
        Ok(count)
    }
}
