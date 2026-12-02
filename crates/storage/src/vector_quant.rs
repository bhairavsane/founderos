use half::f16;

/// Slices a vector to `mrl_dim` and L2-normalizes afterward. Zero-norm/non-finite vectors yield zeros.
pub fn truncate_and_normalize(vec: &[f32], mrl_dim: usize) -> Vec<f32> {
    let slice = if vec.len() > mrl_dim { &vec[..mrl_dim] } else { vec };
    if slice.is_empty() || slice.iter().any(|v| !v.is_finite()) {
        return vec![0.0; slice.len()];
    }
    let norm_sq: f32 = slice.iter().map(|v| v * v).sum();
    if norm_sq <= 1e-24 || !norm_sq.is_finite() {
        return vec![0.0; slice.len()];
    }
    let inv = norm_sq.sqrt().recip();
    slice.iter().map(|v| v * inv).collect()
}

/// Normalizes a full-dimension query/document vector, returning zeros on degenerate input.
pub fn normalize_unit_safe(vec: &[f32]) -> Vec<f32> {
    truncate_and_normalize(vec, vec.len())
}

/// Symmetrically quantizes a unit vector using per-vector `max_abs` scaling (never naive `[-1, 1]`).
pub fn quantize_int8(unit_vec: &[f32]) -> (Vec<i8>, f32) {
    let max_abs = unit_vec
        .iter()
        .filter(|v| v.is_finite())
        .fold(0.0f32, |m, &v| m.max(v.abs()))
        .max(1e-8);
    let scale = max_abs / 127.0;
    let inv_scale = 1.0 / scale;
    let q = unit_vec
        .iter()
        .map(|&v| {
            let clean = if v.is_finite() { v } else { 0.0 };
            (clean * inv_scale).round().clamp(-127.0, 127.0) as i8
        })
        .collect();
    (q, scale)
}

/// Fixed 16-lane unrolled integer dot product structured for LLVM NEON/AVX2 auto-vectorization.
pub fn dot_i8_simd(a: &[i8], b: &[i8]) -> i32 {
    let n = a.len().min(b.len());
    let mut sum = 0i32;
    let (ca, ra) = a[..n].as_chunks::<16>();
    let (cb, rb) = b[..n].as_chunks::<16>();
    for (xa, xb) in ca.iter().zip(cb.iter()) {
        let mut lane_acc = 0i32;
        for k in 0..16 {
            lane_acc += (xa[k] as i32) * (xb[k] as i32);
        }
        sum += lane_acc;
    }
    for (&x, &y) in ra.iter().zip(rb.iter()) {
        sum += (x as i32) * (y as i32);
    }
    sum
}

/// Zero-copy safe equivalent of `dot_i8_simd` over raw little-endian byte slices in mmap slabs.
pub fn dot_i8_bytes_simd(q: &[i8], raw_i8_bytes: &[u8]) -> i32 {
    let n = q.len().min(raw_i8_bytes.len());
    let mut sum = 0i32;
    let (cq, rq) = q[..n].as_chunks::<16>();
    let (cb, rb) = raw_i8_bytes[..n].as_chunks::<16>();
    for (xq, xb) in cq.iter().zip(cb.iter()) {
        let mut lane_acc = 0i32;
        for k in 0..16 {
            lane_acc += (xq[k] as i32) * ((xb[k] as i8) as i32);
        }
        sum += lane_acc;
    }
    for (&x, &y) in rq.iter().zip(rb.iter()) {
        sum += (x as i32) * ((y as i8) as i32);
    }
    sum
}

pub fn encode_f16(vec: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vec.len() * 2);
    for &v in vec {
        out.extend_from_slice(&f16::from_f32(v).to_le_bytes());
    }
    out
}

pub fn dot_f16_f32(f16_bytes: &[u8], query: &[f32]) -> f32 {
    let mut sum = 0.0f32;
    for (chunk, &q) in f16_bytes.as_chunks::<2>().0.iter().zip(query.iter()) {
        let val = f16::from_le_bytes(*chunk).to_f32();
        sum += val * q;
    }
    sum
}
