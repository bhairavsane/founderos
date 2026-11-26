use crate::error::StorageError;
use async_trait::async_trait;
use founderos_domain::{Modality, VectorRecord, VectorSignature};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct VectorSearchResult {
    pub chunk_id: Uuid,
    pub asset_id: Uuid,
    pub modality: Modality,
    pub score: f32,
    pub dimension: usize,
}

#[async_trait]
pub trait VectorRepository: Send + Sync {
    async fn insert_vectors(&self, records: &[VectorRecord]) -> Result<(), StorageError>;
    async fn search_vectors(
        &self,
        query: &[f32],
        modality: Option<Modality>,
        top_k: usize,
    ) -> Result<Vec<VectorSearchResult>, StorageError>;
    async fn delete_by_asset(&self, asset_id: &Uuid) -> Result<(), StorageError>;
    async fn delete_by_assets(&self, asset_ids: &[Uuid]) -> Result<(), StorageError> {
        for id in asset_ids {
            self.delete_by_asset(id).await?;
        }
        Ok(())
    }
    async fn count(&self) -> Result<usize, StorageError>;
    fn active_signature(&self) -> &VectorSignature;
    async fn upsert_raw_vectors(&self, _entries: &[(u64, &[f32])]) -> Result<(), StorageError> { Ok(()) }
    async fn remove_raw_vectors(&self, _ids: &[u64]) -> Result<(), StorageError> { Ok(()) }
}
