use thiserror::Error;

pub const INDEX_MAGIC: [u8; 4] = *b"FOSI";
pub const INDEX_VERSION: u32 = 1;
pub const INDEX_HEADER_SIZE: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub id: u64,
    pub score: f32,
}

#[derive(Error, Debug)]
pub enum IndexError {
    #[error("Index rebuild required: {0}")]
    RebuildRequired(String),

    #[error("Dimension mismatch: expected {expected}, actual {actual}")]
    DimensionMismatch { expected: usize, actual: usize },

    #[error("Index I/O error: {0}")]
    Io(String),
}

impl From<std::io::Error> for IndexError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err.to_string())
    }
}

pub trait VectorIndex: Send + Sync {
    fn upsert(&mut self, id: u64, full_vec: &[f32]) -> Result<(), IndexError>;
    fn upsert_batch(&mut self, entries: &[(u64, &[f32])]) -> Result<(), IndexError> {
        for &(id, vec) in entries {
            self.upsert(id, vec)?;
        }
        Ok(())
    }
    fn remove(&mut self, id: u64) -> Result<bool, IndexError>;
    fn search(&self, query_full_vec: &[f32], top_k: usize) -> Result<Vec<SearchHit>, IndexError>;
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn tombstone_ratio(&self) -> f32;
    fn flush(&mut self) -> Result<(), IndexError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexHeader {
    pub magic: [u8; 4],
    pub version: u32,
    pub model_id_hash: u64,
    pub mrl_dim: u16,
    pub full_dim: u16,
    pub record_count: u64,
}

impl IndexHeader {
    pub fn new(model_id_hash: u64, mrl_dim: u16, full_dim: u16, record_count: u64) -> Self {
        Self {
            magic: INDEX_MAGIC,
            version: INDEX_VERSION,
            model_id_hash,
            mrl_dim,
            full_dim,
            record_count,
        }
    }

    pub fn encode(&self) -> [u8; INDEX_HEADER_SIZE] {
        let mut buf = [0u8; INDEX_HEADER_SIZE];
        buf[0..4].copy_from_slice(&self.magic);
        buf[4..8].copy_from_slice(&self.version.to_le_bytes());
        buf[8..16].copy_from_slice(&self.model_id_hash.to_le_bytes());
        buf[16..18].copy_from_slice(&self.mrl_dim.to_le_bytes());
        buf[18..20].copy_from_slice(&self.full_dim.to_le_bytes());
        buf[24..32].copy_from_slice(&self.record_count.to_le_bytes());
        buf
    }

    pub fn decode_and_validate(
        bytes: &[u8],
        expected_model_hash: u64,
        expected_mrl: u16,
        expected_full: u16,
    ) -> Result<Self, IndexError> {
        if bytes.len() < INDEX_HEADER_SIZE {
            return Err(IndexError::RebuildRequired("Truncated or empty index header".into()));
        }
        let magic: [u8; 4] = bytes[0..4].try_into().unwrap_or([0; 4]);
        let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap_or([0; 4]));
        let model_id_hash = u64::from_le_bytes(bytes[8..16].try_into().unwrap_or([0; 8]));
        let mrl_dim = u16::from_le_bytes(bytes[16..18].try_into().unwrap_or([0; 2]));
        let full_dim = u16::from_le_bytes(bytes[18..20].try_into().unwrap_or([0; 2]));
        let record_count = u64::from_le_bytes(bytes[24..32].try_into().unwrap_or([0; 8]));

        if magic != INDEX_MAGIC || version != INDEX_VERSION {
            return Err(IndexError::RebuildRequired("Invalid index magic or version".into()));
        }
        if model_id_hash != expected_model_hash {
            return Err(IndexError::RebuildRequired("Model ID hash mismatch".into()));
        }
        if mrl_dim != expected_mrl || full_dim != expected_full {
            return Err(IndexError::RebuildRequired("Vector dimension mismatch in header".into()));
        }
        Ok(Self {
            magic,
            version,
            model_id_hash,
            mrl_dim,
            full_dim,
            record_count,
        })
    }
}

/// Deterministic FNV-1a 64-bit hash so header `model_id_hash` is stable across restarts.
pub fn hash_model_id(model_id: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in model_id.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

#[derive(Clone, Copy)]
pub(crate) struct HeapCandidate {
    pub score: f32,
    pub slot: u64,
    pub id: u64,
}
impl PartialEq for HeapCandidate {
    fn eq(&self, other: &Self) -> bool {
        self.slot == other.slot && self.score.to_bits() == other.score.to_bits()
    }
}
impl Eq for HeapCandidate {}
impl PartialOrd for HeapCandidate {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(other)) }
}
impl Ord for HeapCandidate {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.score.total_cmp(&self.score).then_with(|| other.slot.cmp(&self.slot))
    }
}

pub(crate) fn bit_get(bits: &[u64], slot: u64) -> bool {
    let w = (slot / 64) as usize;
    w < bits.len() && ((bits[w] >> (slot % 64)) & 1) != 0
}

pub(crate) fn bit_set(bits: &mut Vec<u64>, slot: u64, val: bool) {
    let w = (slot / 64) as usize;
    if w >= bits.len() { bits.resize(w + 1, 0); }
    if val { bits[w] |= 1u64 << (slot % 64); } else { bits[w] &= !(1u64 << (slot % 64)); }
}
