use crate::vector_index::{
    bit_get, bit_set, hash_model_id, HeapCandidate, IndexError, IndexHeader, SearchHit,
    VectorIndex, INDEX_HEADER_SIZE,
};
use crate::vector_quant::{
    dot_i8_bytes_simd, normalize_unit_safe, quantize_int8, truncate_and_normalize,
};
use crate::vector_rescore::VectorRescoreSlab;
use memmap2::Mmap;
use std::collections::{BinaryHeap, HashMap};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

const REC_META_SIZE: usize = 16;
const RESCORE_TOP_CANDIDATES: usize = 50;

pub(crate) fn companion_paths(slab_path: &Path) -> (PathBuf, PathBuf) {
    (slab_path.with_extension("f16"), slab_path.with_extension("tomb"))
}

fn map_nonempty_readonly(file: &File, len: u64) -> Result<Option<Mmap>, IndexError> {
    if len <= INDEX_HEADER_SIZE as u64 {
        return Ok(None);
    }
    // SAFETY: Caller validates `len == header + count * stride > 32` and clears `mmap` before mutating file.
    Ok(Some(unsafe { Mmap::map(file)? }))
}

pub struct MmapFlatIndex {
    slab_path: PathBuf,
    tomb_path: PathBuf,
    file: File,
    mmap: RwLock<Option<Mmap>>,
    rescore: VectorRescoreSlab,
    model_id_hash: u64,
    mrl_dim: u16,
    full_dim: u16,
    stride: usize,
    record_count: u64,
    active_count: usize,
    tombstones: Vec<u64>,
    id_to_slot: HashMap<u64, u64>,
}

impl MmapFlatIndex {
    pub fn open(slab_path: &Path, model_id: &str, mrl_dim: u16, full_dim: u16) -> Result<Self, IndexError> {
        let meta = std::fs::metadata(slab_path).map_err(|_| IndexError::RebuildRequired("Vector slab missing".into()))?;
        if meta.len() < INDEX_HEADER_SIZE as u64 {
            return Err(IndexError::RebuildRequired("Empty or truncated vector slab".into()));
        }
        let mut file = OpenOptions::new().read(true).write(true).open(slab_path)?;
        let mut hdr_buf = [0u8; INDEX_HEADER_SIZE];
        file.read_exact(&mut hdr_buf)?;
        let model_hash = hash_model_id(model_id);
        let hdr = IndexHeader::decode_and_validate(&hdr_buf, model_hash, mrl_dim, full_dim)?;
        let stride = REC_META_SIZE + mrl_dim as usize;
        if meta.len() != INDEX_HEADER_SIZE as u64 + hdr.record_count.saturating_mul(stride as u64) {
            return Err(IndexError::RebuildRequired("Vector slab byte length mismatch".into()));
        }
        let (rescore_path, tomb_path) = companion_paths(slab_path);
        let rescore = VectorRescoreSlab::open_existing(&rescore_path, model_hash, mrl_dim, full_dim, hdr.record_count)?;
        let mmap = map_nonempty_readonly(&file, meta.len())?;
        let (tombstones, id_to_slot, active_count) = Self::scan_slots(&mmap, &tomb_path, hdr.record_count, stride);
        Ok(Self {
            slab_path: slab_path.to_path_buf(), tomb_path, file, mmap: RwLock::new(mmap), rescore,
            model_id_hash: model_hash, mrl_dim, full_dim, stride, record_count: hdr.record_count,
            active_count, tombstones, id_to_slot,
        })
    }

    pub fn create_fresh(slab_path: &Path, model_id: &str, mrl_dim: u16, full_dim: u16) -> Result<Self, IndexError> {
        if let Some(parent) = slab_path.parent() { let _ = std::fs::create_dir_all(parent); }
        let mut file = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(slab_path)?;
        let model_hash = hash_model_id(model_id);
        file.write_all(&IndexHeader::new(model_hash, mrl_dim, full_dim, 0).encode())?;
        file.flush()?;
        let (rescore_path, tomb_path) = companion_paths(slab_path);
        let rescore = VectorRescoreSlab::create_fresh(&rescore_path, model_hash, mrl_dim, full_dim)?;
        let _ = std::fs::write(&tomb_path, []);
        Ok(Self {
            slab_path: slab_path.to_path_buf(), tomb_path, file, mmap: RwLock::new(None), rescore,
            model_id_hash: model_hash, mrl_dim, full_dim, stride: REC_META_SIZE + mrl_dim as usize,
            record_count: 0, active_count: 0, tombstones: Vec::new(), id_to_slot: HashMap::new(),
        })
    }

    fn scan_slots(mmap: &Option<Mmap>, tomb_path: &Path, count: u64, stride: usize) -> (Vec<u64>, HashMap<u64, u64>, usize) {
        let mut bits: Vec<u64> = std::fs::read(tomb_path)
            .map(|r| r.as_chunks::<8>().0.iter().map(|c| u64::from_le_bytes(*c)).collect())
            .unwrap_or_default();
        let mut map = HashMap::with_capacity(count as usize);
        let mut active = 0usize;
        if let Some(ref m) = mmap {
            let data = &m[INDEX_HEADER_SIZE..];
            for slot in 0..count {
                let off = slot as usize * stride;
                let id = u64::from_le_bytes(data[off..off + 8].try_into().unwrap_or([0; 8]));
                let flags = u32::from_le_bytes(data[off + 12..off + 16].try_into().unwrap_or([0; 4]));
                if flags != 0 || bit_get(&bits, slot) { bit_set(&mut bits, slot, true); } else { map.insert(id, slot); active += 1; }
            }
        }
        (bits, map, active)
    }

    pub fn slab_path(&self) -> &Path { &self.slab_path }

    fn stage1_candidates(&self, mmap: &Mmap, q_i8: &[i8], q_scale: f32, cap: usize) -> BinaryHeap<HeapCandidate> {
        let mut heap: BinaryHeap<HeapCandidate> = BinaryHeap::with_capacity(cap + 1);
        let data = &mmap[INDEX_HEADER_SIZE..];
        for slot in 0..self.record_count {
            if bit_get(&self.tombstones, slot) { continue; }
            let off = slot as usize * self.stride;
            if u32::from_le_bytes(data[off + 12..off + 16].try_into().unwrap_or([0; 4])) != 0 { continue; }
            let id = u64::from_le_bytes(data[off..off + 8].try_into().unwrap_or([0; 8]));
            let v_scale = f32::from_le_bytes(data[off + 8..off + 12].try_into().unwrap_or([0; 4]));
            let score = dot_i8_bytes_simd(q_i8, &data[off + 16..off + self.stride]) as f32 * q_scale * v_scale;
            heap.push(HeapCandidate { score, slot, id });
            if heap.len() > cap { heap.pop(); }
        }
        heap
    }
}

impl VectorIndex for MmapFlatIndex {
    fn upsert(&mut self, id: u64, full_vec: &[f32]) -> Result<(), IndexError> {
        self.upsert_batch(&[(id, full_vec)])?;
        self.rescore.flush_header(self.record_count)
    }

    fn upsert_batch(&mut self, entries: &[(u64, &[f32])]) -> Result<(), IndexError> {
        if entries.is_empty() { return Ok(()); }
        for &(_, v) in entries {
            if v.len() != self.full_dim as usize {
                return Err(IndexError::DimensionMismatch { expected: self.full_dim as usize, actual: v.len() });
            }
        }
        if let Ok(mut g) = self.mmap.write() { *g = None; }
        let mut rescore_batch = Vec::with_capacity(entries.len());
        let mut rec = Vec::with_capacity(self.stride);
        for &(id, full_vec) in entries {
            let (q_vec, scale) = quantize_int8(&truncate_and_normalize(full_vec, self.mrl_dim as usize));
            let slot = match self.id_to_slot.get(&id).copied() {
                Some(s) => s,
                None => { let s = self.record_count; self.record_count += 1; self.active_count += 1; self.id_to_slot.insert(id, s); s }
            };
            bit_set(&mut self.tombstones, slot, false);
            rec.clear();
            rec.extend_from_slice(&id.to_le_bytes());
            rec.extend_from_slice(&scale.to_le_bytes());
            rec.extend_from_slice(&0u32.to_le_bytes());
            rec.extend(q_vec.iter().map(|&b| b as u8));
            self.file.seek(SeekFrom::Start(INDEX_HEADER_SIZE as u64 + slot * self.stride as u64))?;
            self.file.write_all(&rec)?;
            rescore_batch.push((slot, full_vec));
        }
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&IndexHeader::new(self.model_id_hash, self.mrl_dim, self.full_dim, self.record_count).encode())?;
        self.rescore.write_slots_batch(&rescore_batch)
    }

    fn remove(&mut self, id: u64) -> Result<bool, IndexError> {
        let Some(slot) = self.id_to_slot.remove(&id) else { return Ok(false); };
        bit_set(&mut self.tombstones, slot, true);
        self.active_count = self.active_count.saturating_sub(1);
        if let Ok(mut g) = self.mmap.write() { *g = None; }
        self.file.seek(SeekFrom::Start(INDEX_HEADER_SIZE as u64 + slot * self.stride as u64 + 12))?;
        self.file.write_all(&1u32.to_le_bytes())?;
        Ok(true)
    }

    fn search(&self, query_full_vec: &[f32], top_k: usize) -> Result<Vec<SearchHit>, IndexError> {
        if query_full_vec.len() != self.full_dim as usize {
            return Err(IndexError::DimensionMismatch { expected: self.full_dim as usize, actual: query_full_vec.len() });
        }
        if top_k == 0 || self.active_count == 0 { return Ok(Vec::new()); }
        let mut mmap_guard = self.mmap.write().map_err(|_| IndexError::Io("Mmap lock poisoned".into()))?;
        if mmap_guard.is_none() {
            *mmap_guard = map_nonempty_readonly(&self.file, INDEX_HEADER_SIZE as u64 + self.record_count * self.stride as u64)?;
        }
        let Some(ref mmap) = *mmap_guard else { return Ok(Vec::new()); };
        let (q_i8, q_scale) = quantize_int8(&truncate_and_normalize(query_full_vec, self.mrl_dim as usize));
        let heap = self.stage1_candidates(mmap, &q_i8, q_scale, top_k.max(RESCORE_TOP_CANDIDATES));
        drop(mmap_guard);
        let q_unit = normalize_unit_safe(query_full_vec);
        let mut hits = Vec::with_capacity(heap.len());
        for cand in heap {
            hits.push(SearchHit { id: cand.id, score: self.rescore.read_and_score(cand.slot, &q_unit)? });
        }
        hits.sort_by(|a, b| b.score.total_cmp(&a.score));
        hits.truncate(top_k);
        Ok(hits)
    }

    fn len(&self) -> usize { self.active_count }
    fn tombstone_ratio(&self) -> f32 {
        if self.record_count == 0 { 0.0 } else { (self.record_count as usize - self.active_count) as f32 / self.record_count as f32 }
    }
    fn flush(&mut self) -> Result<(), IndexError> {
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&IndexHeader::new(self.model_id_hash, self.mrl_dim, self.full_dim, self.record_count).encode())?;
        self.file.sync_data()?;
        self.rescore.flush_header(self.record_count)?;
        let tomb_bytes: Vec<u8> = self.tombstones.iter().flat_map(|w| w.to_le_bytes()).collect();
        std::fs::write(&self.tomb_path, tomb_bytes)?;
        Ok(())
    }
}
