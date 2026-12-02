use crate::vector_index::{IndexError, IndexHeader, INDEX_HEADER_SIZE};
use crate::vector_quant::{dot_f16_f32, encode_f16, normalize_unit_safe};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Mutex;

/// Companion disk-backed `f16` full-dimension slab for positioned top-50 exact rescoring.
pub struct VectorRescoreSlab {
    file: Mutex<File>,
    stride: usize,
    model_id_hash: u64,
    mrl_dim: u16,
    full_dim: u16,
}

impl VectorRescoreSlab {
    pub fn open_existing(
        path: &Path,
        model_id_hash: u64,
        mrl_dim: u16,
        full_dim: u16,
        expected_records: u64,
    ) -> Result<Self, IndexError> {
        let meta = std::fs::metadata(path)
            .map_err(|_| IndexError::RebuildRequired("Rescore slab missing".into()))?;
        let stride = (full_dim as usize) * 2;
        if meta.len() < INDEX_HEADER_SIZE as u64 {
            return Err(IndexError::RebuildRequired("Empty or truncated rescore slab".into()));
        }
        let mut file = OpenOptions::new().read(true).write(true).open(path)?;
        let mut hdr_buf = [0u8; INDEX_HEADER_SIZE];
        file.read_exact(&mut hdr_buf)?;
        let hdr = IndexHeader::decode_and_validate(&hdr_buf, model_id_hash, mrl_dim, full_dim)?;
        let expected_len = INDEX_HEADER_SIZE as u64 + expected_records.saturating_mul(stride as u64);
        if hdr.record_count != expected_records || meta.len() != expected_len {
            return Err(IndexError::RebuildRequired("Rescore slab length mismatch".into()));
        }
        Ok(Self {
            file: Mutex::new(file),
            stride,
            model_id_hash,
            mrl_dim,
            full_dim,
        })
    }

    pub fn create_fresh(
        path: &Path,
        model_id_hash: u64,
        mrl_dim: u16,
        full_dim: u16,
    ) -> Result<Self, IndexError> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)?;
        let hdr = IndexHeader::new(model_id_hash, mrl_dim, full_dim, 0).encode();
        file.write_all(&hdr)?;
        file.flush()?;
        Ok(Self {
            file: Mutex::new(file),
            stride: (full_dim as usize) * 2,
            model_id_hash,
            mrl_dim,
            full_dim,
        })
    }

    pub fn write_slot(&self, slot_idx: u64, full_vec: &[f32]) -> Result<(), IndexError> {
        self.write_slots_batch(&[(slot_idx, full_vec)])
    }

    pub fn write_slots_batch(&self, entries: &[(u64, &[f32])]) -> Result<(), IndexError> {
        if entries.is_empty() {
            return Ok(());
        }
        let mut encoded = Vec::with_capacity(entries.len());
        for &(slot_idx, full_vec) in entries {
            if full_vec.len() != self.full_dim as usize {
                return Err(IndexError::DimensionMismatch {
                    expected: self.full_dim as usize,
                    actual: full_vec.len(),
                });
            }
            let unit = normalize_unit_safe(full_vec);
            encoded.push((slot_idx, encode_f16(&unit)));
        }
        let mut f = self.file.lock().map_err(|_| IndexError::Io("Rescore lock poisoned".into()))?;
        for (slot_idx, bytes) in encoded {
            let offset = INDEX_HEADER_SIZE as u64 + slot_idx * (self.stride as u64);
            f.seek(SeekFrom::Start(offset))?;
            f.write_all(&bytes)?;
        }
        Ok(())
    }

    /// Reads one full-dimension `f16` vector from disk without loading the slab into RAM.
    pub fn read_and_score(&self, slot_idx: u64, query_unit: &[f32]) -> Result<f32, IndexError> {
        let offset = INDEX_HEADER_SIZE as u64 + slot_idx * (self.stride as u64);
        let mut buf = vec![0u8; self.stride];
        let f = self.file.lock().map_err(|_| IndexError::Io("Rescore lock poisoned".into()))?;
        read_exact_at_cross_platform(&f, &mut buf, offset)?;
        Ok(dot_f16_f32(&buf, query_unit))
    }

    pub fn flush_header(&self, record_count: u64) -> Result<(), IndexError> {
        let hdr = IndexHeader::new(self.model_id_hash, self.mrl_dim, self.full_dim, record_count).encode();
        let mut f = self.file.lock().map_err(|_| IndexError::Io("Rescore lock poisoned".into()))?;
        f.seek(SeekFrom::Start(0))?;
        f.write_all(&hdr)?;
        f.sync_data()?;
        Ok(())
    }
}

fn read_exact_at_cross_platform(file: &File, buf: &mut [u8], offset: u64) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileExt;
        file.read_exact_at(buf, offset)
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileExt;
        let (mut buf, mut offset) = (buf, offset);
        while !buf.is_empty() {
            let n = file.seek_read(buf, offset)?;
            if n == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "Unexpected EOF reading rescore slot",
                ));
            }
            buf = &mut buf[n..];
            offset += n as u64;
        }
        Ok(())
    }
}
