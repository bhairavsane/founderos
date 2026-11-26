use crate::chunking::{AudioChunker, TextChunker};
use crate::document_parser::{ParsedDocument, ParsedPage};
use crate::error::PipelineError;
use founderos_domain::{Asset, Chunk, Modality, VectorRecord};
use founderos_runtime::{InferenceProvider, TaskType};
use founderos_storage::{SqliteStorage, VectorRepository};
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

    fn persist_bundle_sync_prep(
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
                page_number: 1,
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
        let mut asset = Asset::new(path, doc.file_name.clone(), mime, total as u64, format!("{total:x}"));
        let mut all_chunks = Vec::new();
        for page in &doc.pages {
            all_chunks.extend(self.text_chunker.chunk_text(asset.id, &page.text, Some(page.page_number as u32)));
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

    pub async fn ingest_image_asset(
        &self,
        path: String,
        name: String,
        bytes: &[u8],
        desc: Option<String>,
    ) -> Result<Asset, PipelineError> {
        let mut asset = Asset::new(path, name, "image/png".into(), bytes.len() as u64, format!("{:x}", bytes.len()));
        let chunk = Chunk {
            id: Uuid::new_v4(),
            asset_id: asset.id,
            chunk_index: 0,
            modality: Modality::Image,
            text_content: desc,
            page_number: None,
            timestamp_start: None,
            timestamp_end: None,
            metadata: serde_json::json!({}),
        };
        let vec = self.provider.embed_media(bytes, Modality::Image, TaskType::DocumentChunk).await
            .map_err(|e| PipelineError::Extraction(e.to_string()))?;
        let chunks = vec![chunk];
        let recs = self.persist_bundle_sync_prep(&mut asset, &chunks, vec![vec], Modality::Image)?;
        self.commit_asset_bundles(vec![(asset.clone(), chunks, recs)]).await?;
        Ok(asset)
    }

    pub async fn ingest_audio_recording(
        &self,
        path: String,
        name: String,
        dur: f64,
        bytes: &[u8],
        transcripts: &[(f64, f64, String)],
    ) -> Result<Asset, PipelineError> {
        let mut asset = Asset::new(path, name, "audio/wav".into(), bytes.len() as u64, format!("{:x}", bytes.len()));
        let chunks = self.audio_chunker.chunk_audio(asset.id, dur, transcripts);
        let mut vecs = Vec::with_capacity(chunks.len());
        for _ in &chunks {
            vecs.push(self.provider.embed_media(bytes, Modality::Audio, TaskType::DocumentChunk).await
                .map_err(|e| PipelineError::Media(e.to_string()))?);
        }
        let recs = self.persist_bundle_sync_prep(&mut asset, &chunks, vecs, Modality::Audio)?;
        self.commit_asset_bundles(vec![(asset.clone(), chunks, recs)]).await?;
        Ok(asset)
    }

    pub async fn ingest_video_asset(
        &self,
        path: String,
        name: String,
        keyframes: &[(f64, Vec<u8>)],
        audio_track: Option<VideoAudioTrack<'_>>,
    ) -> Result<Asset, PipelineError> {
        let mut asset = Asset::new(path, name, "video/mp4".into(), keyframes.len() as u64 * 1024, format!("{:x}", keyframes.len()));
        let mut chunks = Vec::new();
        let mut recs = Vec::new();
        let sig = self.vector_repo.active_signature();
        for (idx, (ts, img)) in keyframes.iter().enumerate() {
            let chunk = Chunk {
                id: Uuid::new_v4(),
                asset_id: asset.id,
                chunk_index: idx as u32,
                modality: Modality::Video,
                text_content: Some(format!("Keyframe at {:.1}s", ts)),
                page_number: None,
                timestamp_start: Some(*ts),
                timestamp_end: Some(*ts + 2.0),
                metadata: serde_json::json!({ "timestamp": ts }),
            };
            let vec = self.provider.embed_media(img, Modality::Video, TaskType::DocumentChunk).await
                .map_err(|e| PipelineError::Media(e.to_string()))?;
            recs.push(VectorRecord::new(chunk.id, asset.id, Modality::Video, sig, vec)
                .map_err(|e| PipelineError::Extraction(e.to_string()))?);
            chunks.push(chunk);
        }
        if let Some((audio_bytes, transcripts, dur)) = audio_track {
            let a_chunks = self.audio_chunker.chunk_audio(asset.id, dur, transcripts);
            for chunk in a_chunks {
                let vec = self.provider.embed_media(audio_bytes, Modality::Audio, TaskType::DocumentChunk).await
                    .map_err(|e| PipelineError::Media(e.to_string()))?;
                recs.push(VectorRecord::new(chunk.id, asset.id, Modality::Audio, sig, vec)
                    .map_err(|e| PipelineError::Extraction(e.to_string()))?);
                chunks.push(chunk);
            }
        }
        asset.mark_indexed();
        self.commit_asset_bundles(vec![(asset.clone(), chunks, recs)]).await?;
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
}
