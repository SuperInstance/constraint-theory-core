//! AVX2 batch snapping
//!
//! A linear search over the whole lattice, eight inputs at a time. It returns
//! the same bits as [`PythagoreanManifold::snap`](crate::PythagoreanManifold::snap):
//! the same normalisation, the same squared distance, and ties go to the lowest
//! index. It costs O(N) per input, where `snap`'s KD-tree costs O(log N).
//!
//! Other targets, and x86_64 without AVX2, take a scalar linear search.
//!
//! # Safety
//!
//! The intrinsics are wrapped in the safe [`snap_batch_simd`].

use crate::manifold::normalize;

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

/// Check if AVX2 is available on the current CPU
#[cfg(target_arch = "x86_64")]
pub fn is_avx2_available() -> bool {
    is_x86_feature_detected!("avx2")
}

/// Scalar linear search for one input: the reference for the AVX2 path.
fn snap_linear(valid_states: &[[f32; 2]], vector: [f32; 2]) -> ([f32; 2], f32) {
    let v = match normalize(vector) {
        Ok(v) => v,
        Err(fixed) => return fixed,
    };
    let mut best = [1.0, 0.0];
    let mut best_dist = f32::MAX;
    for &state in valid_states {
        let (dx, dy) = (state[0] - v[0], state[1] - v[1]);
        let dist = dx * dx + dy * dy;
        if dist < best_dist {
            best_dist = dist;
            best = state;
        }
    }
    (best, 1.0 - (best[0] * v[0] + best[1] * v[1]))
}

/// Batch snapping using AVX2, eight inputs at a time
///
/// # Safety
///
/// The CPU must support AVX2. [`snap_batch_simd`] checks that before calling.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
pub unsafe fn snap_batch_avx2(
    valid_states: &[[f32; 2]],
    vectors: &[[f32; 2]],
    results: &mut [([f32; 2], f32)],
) {
    let chunks = vectors.len() / 8;

    for chunk_idx in 0..chunks {
        let base = chunk_idx * 8;
        let mut vx_arr = [0.0f32; 8];
        let mut vy_arr = [0.0f32; 8];
        let mut fixed = [None; 8];

        for i in 0..8 {
            match normalize(vectors[base + i]) {
                Ok(v) => {
                    vx_arr[i] = v[0];
                    vy_arr[i] = v[1];
                }
                Err(answer) => fixed[i] = Some(answer),
            }
        }

        let vx = _mm256_loadu_ps(vx_arr.as_ptr());
        let vy = _mm256_loadu_ps(vy_arr.as_ptr());
        let mut best_dist = _mm256_set1_ps(f32::MAX);
        let mut best_idx = _mm256_setzero_si256();

        for (state_idx, state) in valid_states.iter().enumerate() {
            let dx = _mm256_sub_ps(_mm256_set1_ps(state[0]), vx);
            let dy = _mm256_sub_ps(_mm256_set1_ps(state[1]), vy);
            let dist = _mm256_add_ps(_mm256_mul_ps(dx, dx), _mm256_mul_ps(dy, dy));
            // Strictly nearer only, so the lowest index keeps a tie.
            let nearer = _mm256_cmp_ps(dist, best_dist, _CMP_LT_OQ);
            best_dist = _mm256_blendv_ps(best_dist, dist, nearer);
            best_idx = _mm256_blendv_epi8(
                best_idx,
                _mm256_set1_epi32(state_idx as i32),
                _mm256_castps_si256(nearer),
            );
        }

        let mut idx_arr = [0i32; 8];
        _mm256_storeu_si256(idx_arr.as_mut_ptr().cast(), best_idx);

        for i in 0..8 {
            results[base + i] = fixed[i].unwrap_or_else(|| {
                let s = valid_states
                    .get(idx_arr[i] as usize)
                    .copied()
                    .unwrap_or([1.0, 0.0]);
                (s, 1.0 - (s[0] * vx_arr[i] + s[1] * vy_arr[i]))
            });
        }
    }

    for i in chunks * 8..vectors.len() {
        results[i] = snap_linear(valid_states, vectors[i]);
    }
}

/// Safe wrapper for batch snapping
///
/// Uses AVX2 when the CPU has it, and a scalar linear search otherwise.
pub fn snap_batch_simd(
    valid_states: &[[f32; 2]],
    vectors: &[[f32; 2]],
    results: &mut [([f32; 2], f32)],
) {
    assert_eq!(
        vectors.len(),
        results.len(),
        "Input and output buffers must have same length"
    );
    #[cfg(target_arch = "x86_64")]
    {
        if is_avx2_available() {
            unsafe {
                snap_batch_avx2(valid_states, vectors, results);
            }
            return;
        }
    }
    for (result, &vector) in results.iter_mut().zip(vectors) {
        *result = snap_linear(valid_states, vector);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simd_vs_scalar() {
        let states: Vec<[f32; 2]> = vec![[1.0, 0.0], [0.0, 1.0], [0.6, 0.8], [0.8, 0.6]];

        let vectors: Vec<[f32; 2]> = vec![
            [0.59, 0.81],
            [0.01, 0.99],
            [0.99, 0.01],
            [0.61, 0.79],
            [0.7, 0.7],
            [0.5, 0.9],
            [0.9, 0.5],
            [0.3, 0.95],
        ];

        let mut results_simd = vec![([0.0, 0.0], 0.0f32); vectors.len()];
        let mut results_scalar = vec![([0.0, 0.0], 0.0f32); vectors.len()];

        // SIMD version
        snap_batch_simd(&states, &vectors, &mut results_simd);

        // Scalar version
        for (i, &vec) in vectors.iter().enumerate() {
            let norm = (vec[0] * vec[0] + vec[1] * vec[1]).sqrt().max(1e-10);
            let v_in = [vec[0] / norm, vec[1] / norm];
            let mut max_r = f32::MIN;
            let mut best = [1.0, 0.0];
            for &state in &states {
                let r = state[0] * v_in[0] + state[1] * v_in[1];
                if r > max_r {
                    max_r = r;
                    best = state;
                }
            }
            results_scalar[i] = (best, 1.0 - max_r);
        }

        // Compare results
        for i in 0..vectors.len() {
            assert!(
                (results_simd[i].0[0] - results_scalar[i].0[0]).abs() < 0.01,
                "X mismatch at {}: simd={:?} scalar={:?}",
                i,
                results_simd[i].0,
                results_scalar[i].0
            );
            assert!(
                (results_simd[i].0[1] - results_scalar[i].0[1]).abs() < 0.01,
                "Y mismatch at {}: simd={:?} scalar={:?}",
                i,
                results_simd[i].0,
                results_scalar[i].0
            );
            assert!(
                (results_simd[i].1 - results_scalar[i].1).abs() < 0.01,
                "Noise mismatch at {}: simd={:?} scalar={:?}",
                i,
                results_simd[i].1,
                results_scalar[i].1
            );
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn test_avx2_available() {
        let has_avx2 = is_avx2_available();
        println!("AVX2 available: {}", has_avx2);
    }
}
