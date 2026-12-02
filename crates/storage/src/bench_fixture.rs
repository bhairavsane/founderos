use crate::vector_ann::companion_paths;
use crate::vector_index::{hash_model_id, IndexError, IndexHeader};
use crate::vector_quant::{encode_f16, normalize_unit_safe, quantize_int8, truncate_and_normalize};
use std::fs::{create_dir_all, File};
use std::io::{BufWriter, Write};
use std::path::Path;

pub struct SplitMix64(u64);

impl SplitMix64 {
    pub fn new(seed: u64) -> Self { Self(seed) }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_signed(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32 / ((1u32 << 24) as f32)) * 2.0 - 1.0
    }
}

pub fn generate_mrl_vector(seed: u64, dim: usize, mrl_dim: usize) -> Vec<f32> {
    let mut rng = SplitMix64::new(seed ^ 0xA5A5_5A5A_1234_9876);
    let cluster_a = (seed as usize) % (mrl_dim / 2);
    let cluster_b = (mrl_dim / 2) + ((seed as usize / 7) % (mrl_dim / 2));
    let mut v = Vec::with_capacity(dim);
    for j in 0..dim {
        let mrl_scale = if j < mrl_dim { 1.0f32 } else { 0.10f32 };
        let topic = if j == cluster_a { 3.5 } else if j == cluster_b { 2.2 } else { 0.0 };
        v.push((topic + rng.next_signed() * 0.28) * mrl_scale);
    }
    normalize_unit_safe(&v)
}

pub fn generate_query_vector(query_idx: u64, dim: usize, mrl_dim: usize) -> Vec<f32> {
    let target_seed = (query_idx.wrapping_mul(499) + 17) % 100_000;
    let mut base = generate_mrl_vector(target_seed, dim, mrl_dim);
    let mut jitter_rng = SplitMix64::new(query_idx.wrapping_add(999_983));
    for (j, x) in base.iter_mut().enumerate() {
        let amp = if j < mrl_dim { 0.04 } else { 0.01 };
        *x += jitter_rng.next_signed() * amp;
    }
    normalize_unit_safe(&base)
}

pub fn build_seeded_slab_pair(
    slab_path: &Path,
    model_id: &str,
    mrl_dim: u16,
    full_dim: u16,
    count: usize,
) -> Result<(), IndexError> {
    if let Some(parent) = slab_path.parent() {
        let _ = create_dir_all(parent);
    }
    let (rescore_path, tomb_path) = companion_paths(slab_path);
    let model_hash = hash_model_id(model_id);
    let hdr = IndexHeader::new(model_hash, mrl_dim, full_dim, count as u64).encode();

    let mut slab_w = BufWriter::with_capacity(1 << 20, File::create(slab_path)?);
    let mut rescore_w = BufWriter::with_capacity(1 << 20, File::create(&rescore_path)?);
    slab_w.write_all(&hdr)?;
    rescore_w.write_all(&hdr)?;

    for idx in 0..count {
        let id = idx as u64;
        let full = generate_mrl_vector(id, full_dim as usize, mrl_dim as usize);
        let mrl = truncate_and_normalize(&full, mrl_dim as usize);
        let (q_vec, scale) = quantize_int8(&mrl);
        slab_w.write_all(&id.to_le_bytes())?;
        slab_w.write_all(&scale.to_le_bytes())?;
        slab_w.write_all(&0u32.to_le_bytes())?;
        for &b in &q_vec {
            slab_w.write_all(&[b as u8])?;
        }
        rescore_w.write_all(&encode_f16(&full))?;
    }
    slab_w.flush()?;
    rescore_w.flush()?;
    slab_w.get_ref().sync_data()?;
    rescore_w.get_ref().sync_data()?;
    std::fs::write(tomb_path, [])?;
    Ok(())
}
