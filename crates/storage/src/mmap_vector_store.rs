use crate::error::StorageError;
use crate::repository::{VectorRepository, VectorSearchResult};
use crate::sqlite::SqliteStorage;
use crate::vector_ann::MmapFlatIndex;
use crate::vector_index::VectorIndex;
use crate::vector_rebuild::chunk_uuid_to_u64;
use async_trait::async_trait;
use founderos_domain::{Modality, VectorRecord, VectorSignature};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::RwLock;
use uuid::Uuid;

#[derive(Clone)]
struct ChunkMeta {
    chunk_id: Uuid,
    asset_id: Uuid,
    modality: Modality,
}

/// `VectorRepository` backed by the T1.3 `MmapFlatIndex` (`int8` SIMD scan + `f16` rescore).
pub struct MmapVectorStore {
    slab_path: PathBuf,
    signature: VectorSignature,
    index: RwLock<Option<MmapFlatIndex>>,
    meta: RwLock<HashMap<u64, ChunkMeta>>,
}

impl MmapVectorStore {
    pub fn new(slab_path: PathBuf, signature: VectorSignature) -> Self {
        Self {
            slab_path,
            signature,
            index: RwLock::new(None),
            meta: RwLock::new(HashMap::new()),
        }
    }

    pub fn init_from_storage(&self, storage: &SqliteStorage) -> Result<usize, StorageError> {
        let idx = storage.open_or_rebuild_vector_index(&self.slab_path, &self.signature)?;
        self.refresh_metadata(storage, idx)
    }

    pub fn rebuild_from_storage(&self, storage: &SqliteStorage) -> Result<usize, StorageError> {
        // Release active mmap handle before replacing slab files on Windows.
        *self.index.write().map_err(|e| StorageError::Vector(e.to_string()))? = None;
        let mrl_dim = VectorRecord::MRL_TRUNCATED_DIM as u16;
        let full_dim = self.signature.dimension as u16;
        let idx = storage.rebuild_vector_index_atomic(&self.slab_path, &self.signature, mrl_dim, full_dim)?;
        self.refresh_metadata(storage, idx)
    }

    fn refresh_metadata(&self, storage: &SqliteStorage, idx: MmapFlatIndex) -> Result<usize, StorageError> {
        let rows = storage.load_vector_metadata_by_signature(&self.signature)?;
        let mut map = HashMap::with_capacity(rows.len());
        for (chunk_id, asset_id, modality) in rows {
            map.insert(chunk_uuid_to_u64(&chunk_id), ChunkMeta { chunk_id, asset_id, modality });
        }
        let count = idx.len();
        let mut idx_guard = self.index.write().map_err(|e| StorageError::Vector(e.to_string()))?;
        *idx_guard = Some(idx);
        *self.meta.write().map_err(|e| StorageError::Vector(e.to_string()))? = map;
        Ok(count)
    }

    pub fn upsert_raw_vectors(&self, entries: &[(u64, &[f32])]) -> Result<(), StorageError> {
        if entries.is_empty() { return Ok(()); }
        let mut idx_guard = self.index.write().map_err(|e| StorageError::Vector(e.to_string()))?;
        let idx = self.ensure_index_mut(&mut idx_guard)?;
        idx.upsert_batch(entries).map_err(|e| StorageError::Vector(e.to_string()))?;
        idx.flush().map_err(|e| StorageError::Vector(e.to_string()))
    }

    pub fn remove_vector_ids(&self, ids: &[u64]) -> Result<(), StorageError> {
        if ids.is_empty() { return Ok(()); }
        let mut idx_guard = self.index.write().map_err(|e| StorageError::Vector(e.to_string()))?;
        let mut meta_guard = self.meta.write().map_err(|e| StorageError::Vector(e.to_string()))?;
        if let Some(ref mut idx) = *idx_guard {
            for id in ids { let _ = idx.remove(*id); meta_guard.remove(id); }
            idx.flush().map_err(|e| StorageError::Vector(e.to_string()))?;
        }
        Ok(())
    }

    pub fn search_raw_ids(&self, query: &[f32], top_k: usize) -> Result<Vec<crate::vector_index::SearchHit>, StorageError> {
        let idx_guard = self.index.read().map_err(|e| StorageError::Vector(e.to_string()))?;
        let Some(ref idx) = *idx_guard else { return Ok(Vec::new()); };
        idx.search(query, top_k).map_err(|e| StorageError::Vector(e.to_string()))
    }

    fn ensure_index_mut<'a>(&self, guard: &'a mut Option<MmapFlatIndex>) -> Result<&'a mut MmapFlatIndex, StorageError> {
        if guard.is_none() {
            let idx = MmapFlatIndex::create_fresh(&self.slab_path, &self.signature.model_tag, VectorRecord::MRL_TRUNCATED_DIM as u16, self.signature.dimension as u16)
                .map_err(|e| StorageError::Vector(e.to_string()))?;
            *guard = Some(idx);
        }
        guard.as_mut().ok_or_else(|| StorageError::Vector("Vector index unavailable".into()))
    }
}

#[async_trait]
impl VectorRepository for MmapVectorStore {
    fn active_signature(&self) -> &VectorSignature { &self.signature }

    async fn insert_vectors(&self, records: &[VectorRecord]) -> Result<(), StorageError> {
        if records.is_empty() { return Ok(()); }
        for rec in records {
            if !rec.is_compatible_with(&self.signature) {
                return Err(StorageError::IncompatibleSignature(format!("Cannot insert vector {:?} into {:?}", rec.signature(), self.signature)));
            }
        }
        let mut idx_guard = self.index.write().map_err(|e| StorageError::Vector(e.to_string()))?;
        let idx = self.ensure_index_mut(&mut idx_guard)?;
        let mut meta_guard = self.meta.write().map_err(|e| StorageError::Vector(e.to_string()))?;
        let mut batch = Vec::with_capacity(records.len());
        for rec in records {
            let key = chunk_uuid_to_u64(&rec.chunk_id);
            batch.push((key, rec.embedding.as_slice()));
            meta_guard.insert(key, ChunkMeta { chunk_id: rec.chunk_id, asset_id: rec.asset_id, modality: rec.modality });
        }
        idx.upsert_batch(&batch).map_err(|e| StorageError::Vector(e.to_string()))?;
        idx.flush().map_err(|e| StorageError::Vector(e.to_string()))
    }

    async fn search_vectors(&self, query: &[f32], modality: Option<Modality>, top_k: usize) -> Result<Vec<VectorSearchResult>, StorageError> {
        if query.len() != self.signature.dimension {
            return Err(StorageError::Vector(format!("Query dim {} != store dim {}", query.len(), self.signature.dimension)));
        }
        let idx_guard = self.index.read().map_err(|e| StorageError::Vector(e.to_string()))?;
        let Some(ref idx) = *idx_guard else { return Ok(Vec::new()); };
        let fetch_k = if modality.is_some() { top_k.saturating_mul(4).max(50) } else { top_k };
        let hits = idx.search(query, fetch_k).map_err(|e| StorageError::Vector(e.to_string()))?;
        let meta_guard = self.meta.read().map_err(|e| StorageError::Vector(e.to_string()))?;
        let mut results = Vec::new();
        for hit in hits {
            let Some(m) = meta_guard.get(&hit.id) else { continue; };
            if modality.is_some_and(|want| m.modality != want) { continue; }
            results.push(VectorSearchResult { chunk_id: m.chunk_id, asset_id: m.asset_id, modality: m.modality, score: hit.score, dimension: self.signature.dimension });
            if results.len() >= top_k { break; }
        }
        Ok(results)
    }

    async fn delete_by_asset(&self, asset_id: &Uuid) -> Result<(), StorageError> { self.delete_by_assets(&[*asset_id]).await }
    async fn upsert_raw_vectors(&self, entries: &[(u64, &[f32])]) -> Result<(), StorageError> { Self::upsert_raw_vectors(self, entries) }
    async fn remove_raw_vectors(&self, ids: &[u64]) -> Result<(), StorageError> { Self::remove_vector_ids(self, ids) }

    async fn delete_by_assets(&self, asset_ids: &[Uuid]) -> Result<(), StorageError> {
        if asset_ids.is_empty() { return Ok(()); }
        let drop_set: HashSet<Uuid> = asset_ids.iter().copied().collect();
        let doomed: Vec<u64> = self.meta.read().map_err(|e| StorageError::Vector(e.to_string()))?
            .iter().filter_map(|(&k, v)| drop_set.contains(&v.asset_id).then_some(k)).collect();
        self.remove_vector_ids(&doomed)
    }

    async fn count(&self) -> Result<usize, StorageError> {
        Ok(self.index.read().map_err(|e| StorageError::Vector(e.to_string()))?.as_ref().map_or(0, |idx| idx.len()))
    }
}
