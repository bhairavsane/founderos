use crate::error::StorageError;
use crate::sqlite::SqliteStorage;
use crate::vector_ann::{companion_paths, MmapFlatIndex};
use crate::vector_index::{IndexError, VectorIndex};
use founderos_domain::{VectorRecord, VectorSignature};
use std::path::Path;
use uuid::Uuid;

const REBUILD_TOMBSTONE_THRESHOLD: f32 = 0.25;

/// Deterministic 64-bit ID fold from a `Uuid` for `MmapFlatIndex` keys.
pub fn chunk_uuid_to_u64(id: &Uuid) -> u64 {
    let bytes = id.as_bytes();
    let hi = u64::from_le_bytes(bytes[0..8].try_into().unwrap_or([0; 8]));
    let lo = u64::from_le_bytes(bytes[8..16].try_into().unwrap_or([0; 8]));
    hi ^ lo
}

impl SqliteStorage {
    /// Opens an existing `MmapFlatIndex` or atomically rebuilds it from SQLite vectors cleanly.
    pub fn open_or_rebuild_vector_index(
        &self,
        slab_path: &Path,
        target_sig: &VectorSignature,
    ) -> Result<MmapFlatIndex, StorageError> {
        let mrl_dim = VectorRecord::MRL_TRUNCATED_DIM as u16;
        let full_dim = target_sig.dimension as u16;

        match MmapFlatIndex::open(slab_path, &target_sig.model_tag, mrl_dim, full_dim) {
            Ok(idx) if idx.tombstone_ratio() <= REBUILD_TOMBSTONE_THRESHOLD => return Ok(idx),
            Ok(idx) => {
                // Close all OS file/mmap handles before replacing files atomically on Windows.
                drop(idx);
            }
            Err(IndexError::RebuildRequired(_)) => {}
            Err(e) => return Err(StorageError::Vector(e.to_string())),
        }

        self.rebuild_vector_index_atomic(slab_path, target_sig, mrl_dim, full_dim)
    }

    pub(crate) fn rebuild_vector_index_atomic(
        &self,
        slab_path: &Path,
        target_sig: &VectorSignature,
        mrl_dim: u16,
        full_dim: u16,
    ) -> Result<MmapFlatIndex, StorageError> {
        let vectors = self.load_vectors_by_signature(target_sig)?;
        let tmp_slab = slab_path.with_extension("tmp.slab");
        let (tmp_f16, tmp_tomb) = companion_paths(&tmp_slab);
        let (dst_f16, dst_tomb) = companion_paths(slab_path);

        let mut builder = MmapFlatIndex::create_fresh(&tmp_slab, &target_sig.model_tag, mrl_dim, full_dim)
            .map_err(|e| StorageError::Vector(e.to_string()))?;
        let vec_entries: Vec<(u64, &[f32])> = vectors
            .iter()
            .filter(|rec| rec.embedding.len() == full_dim as usize)
            .map(|rec| (chunk_uuid_to_u64(&rec.chunk_id), rec.embedding.as_slice()))
            .collect();
        for batch in vec_entries.chunks(256) {
            builder.upsert_batch(batch).map_err(|e| StorageError::Vector(e.to_string()))?;
        }
        let now_epoch = chrono::Utc::now().timestamp();
        let mem_vecs = self.load_active_memory_vectors(target_sig, now_epoch)?;
        let mem_entries: Vec<(u64, &[f32])> = mem_vecs
            .iter()
            .filter(|(_, vec)| vec.len() == full_dim as usize)
            .map(|(mem_id, vec)| (*mem_id, vec.as_slice()))
            .collect();
        for batch in mem_entries.chunks(256) {
            builder.upsert_batch(batch).map_err(|e| StorageError::Vector(e.to_string()))?;
        }
        builder.flush().map_err(|e| StorageError::Vector(e.to_string()))?;
        drop(builder);

        atomic_replace_file(&tmp_slab, slab_path)?;
        atomic_replace_file(&tmp_f16, &dst_f16)?;
        atomic_replace_file(&tmp_tomb, &dst_tomb)?;

        MmapFlatIndex::open(slab_path, &target_sig.model_tag, mrl_dim, full_dim)
            .map_err(|e| StorageError::Vector(e.to_string()))
    }
}

fn atomic_replace_file(src: &Path, dst: &Path) -> Result<(), StorageError> {
    if dst.exists() {
        let _ = std::fs::remove_file(dst);
    }
    std::fs::rename(src, dst).map_err(|e| StorageError::Vector(e.to_string()))
}
