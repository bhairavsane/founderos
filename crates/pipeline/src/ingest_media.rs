use crate::error::PipelineError;
use crate::ingestion::{IngestionPipeline, VideoAudioTrack};
use founderos_domain::{Asset, Chunk, Modality, VectorRecord};
use founderos_runtime::TaskType;
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub(crate) fn sha256_bytes_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

impl IngestionPipeline {
    pub async fn ingest_image_asset(
        &self,
        path: String,
        name: String,
        bytes: &[u8],
        desc: Option<String>,
    ) -> Result<Asset, PipelineError> {
        let mut asset = Asset::new(path, name, "image/png".into(), bytes.len() as u64, sha256_bytes_hex(bytes));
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
        let vec = self.provider().embed_media(bytes, Modality::Image, TaskType::DocumentChunk).await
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
        let mut asset = Asset::new(path, name, "audio/wav".into(), bytes.len() as u64, sha256_bytes_hex(bytes));
        let chunks = self.audio_chunker().chunk_audio(asset.id, dur, transcripts);
        let base_vec = if chunks.is_empty() {
            Vec::new()
        } else {
            self.provider().embed_media(bytes, Modality::Audio, TaskType::DocumentChunk).await
                .map_err(|e| PipelineError::Media(e.to_string()))?
        };
        let vecs = vec![base_vec; chunks.len()];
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
        let sig = self.vector_repo().active_signature();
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
            let vec = self.provider().embed_media(img, Modality::Video, TaskType::DocumentChunk).await
                .map_err(|e| PipelineError::Media(e.to_string()))?;
            recs.push(VectorRecord::new(chunk.id, asset.id, Modality::Video, sig, vec)
                .map_err(|e| PipelineError::Extraction(e.to_string()))?);
            chunks.push(chunk);
        }
        if let Some((audio_bytes, transcripts, dur)) = audio_track {
            let a_chunks = self.audio_chunker().chunk_audio(asset.id, dur, transcripts);
            let base_audio_vec = if a_chunks.is_empty() {
                Vec::new()
            } else {
                self.provider().embed_media(audio_bytes, Modality::Audio, TaskType::DocumentChunk).await
                    .map_err(|e| PipelineError::Media(e.to_string()))?
            };
            for chunk in a_chunks {
                recs.push(VectorRecord::new(chunk.id, asset.id, Modality::Audio, sig, base_audio_vec.clone())
                    .map_err(|e| PipelineError::Extraction(e.to_string()))?);
                chunks.push(chunk);
            }
        }
        asset.mark_indexed();
        self.commit_asset_bundles(vec![(asset.clone(), chunks, recs)]).await?;
        Ok(asset)
    }
}
