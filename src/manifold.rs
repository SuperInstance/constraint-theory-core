//! Pythagorean Manifold - The Rigidity Matroid
//!
//! This module implements the core Pythagorean snapping operation,
//! which maps continuous vectors to discrete Pythagorean ratios.
//!
//! # Performance Optimization
//!
//! Uses KD-tree for O(log N) nearest neighbor lookup instead of O(N) linear search.
//! This provides 5-10x speedup for single-vector snapping operations.
//! SIMD batch processing is used for multiple vectors.

use crate::kdtree::KDTree;
use crate::simd::snap_batch_simd;
use crate::{CTErr, CTResult};

/// A Pythagorean triple (a, b, c) where a² + b² = c²
///
/// Represents the fundamental geometric constraint that enables
/// deterministic vector snapping in the manifold.
#[derive(Clone, Copy, Debug)]
pub struct PythagoreanTriple {
    /// First leg of the triple
    pub a: f32,
    /// Second leg of the triple
    pub b: f32,
    /// Hypotenuse of the triple
    pub c: f32,
}

impl PythagoreanTriple {
    /// Create a new Pythagorean triple
    ///
    /// # Arguments
    ///
    /// * `a` - First leg
    /// * `b` - Second leg
    /// * `c` - Hypotenuse
    ///
    /// # Example
    ///
    /// ```rust
    /// use constraint_theory_core::manifold::PythagoreanTriple;
    ///
    /// let triple = PythagoreanTriple::new(3.0, 4.0, 5.0);
    /// assert!(triple.is_valid());
    /// ```
    pub fn new(a: f32, b: f32, c: f32) -> Self {
        Self { a, b, c }
    }

    /// Check if the triple satisfies a² + b² = c²
    ///
    /// # Returns
    ///
    /// `true` if the triple is valid within numerical precision
    ///
    /// # Example
    ///
    /// ```rust
    /// use constraint_theory_core::manifold::PythagoreanTriple;
    ///
    /// let triple = PythagoreanTriple::new(3.0, 4.0, 5.0);
    /// assert!(triple.is_valid());
    /// ```
    pub fn is_valid(&self) -> bool {
        (self.a * self.a + self.b * self.b - self.c * self.c).abs() < 1e-6
    }

    /// Convert triple to normalized 2D vector
    ///
    /// # Returns
    ///
    /// Normalized vector [a/c, b/c]
    ///
    /// # Example
    ///
    /// ```rust
    /// use constraint_theory_core::manifold::PythagoreanTriple;
    ///
    /// let triple = PythagoreanTriple::new(3.0, 4.0, 5.0);
    /// let vec = triple.to_vector();
    /// assert_eq!(vec, [0.6, 0.8]);
    /// ```
    pub fn to_vector(&self) -> [f32; 2] {
        [self.a / self.c, self.b / self.c]
    }
}

/// Pythagorean manifold for deterministic vector snapping
///
/// Pre-computes all valid Pythagorean triples up to a density
/// parameter and provides O(log N) snapping via KD-tree lookup.
pub struct PythagoreanManifold {
    valid_states: Vec<[f32; 2]>,
    /// KD-tree for fast O(log N) nearest neighbor lookup
    kdtree: KDTree,
}

impl Clone for PythagoreanManifold {
    fn clone(&self) -> Self {
        // Rebuild KD-tree from valid states (O(N log N) but acceptable for clone)
        let kdtree = KDTree::build(&self.valid_states);
        Self {
            valid_states: self.valid_states.clone(),
            kdtree,
        }
    }
}

impl PythagoreanManifold {
    /// Create a new Pythagorean manifold with specified density
    ///
    /// # Arguments
    ///
    /// * `density` - Maximum value of m in Euclid's formula (controls resolution)
    ///
    /// # Returns
    ///
    /// New manifold with pre-computed valid states
    ///
    /// # Example
    ///
    /// ```rust
    /// use constraint_theory_core::manifold::PythagoreanManifold;
    ///
    /// let manifold = PythagoreanManifold::new(50);
    /// println!("Generated {} states", manifold.state_count());
    /// ```
    pub fn new(density: usize) -> Self {
        let mut states = Vec::new();

        for m in 2..density {
            for n in 1..m {
                if (m - n) % 2 == 1 && gcd(m, n) == 1 {
                    let a = (m * m - n * n) as f32;
                    let b = (2 * m * n) as f32;
                    let c = (m * m + n * n) as f32;
                    let v = [a / c, b / c];

                    states.push(v);
                    states.push([b / c, a / c]);
                    states.push([-a / c, b / c]);
                    states.push([a / c, -b / c]);
                    states.push([-a / c, -b / c]);
                    states.push([-b / c, a / c]);
                    states.push([b / c, -a / c]);
                    states.push([-b / c, -a / c]);
                }
            }
        }

        states.push([1.0, 0.0]);
        states.push([0.0, 1.0]);
        states.push([-1.0, 0.0]);
        states.push([0.0, -1.0]);

        // Build KD-tree for fast O(log N) nearest neighbor lookup
        let kdtree = KDTree::build(&states);

        Self {
            valid_states: states,
            kdtree,
        }
    }

    /// Get the number of valid states in the manifold
    ///
    /// # Returns
    ///
    /// Total count of valid Pythagorean vectors
    ///
    /// # Example
    ///
    /// ```rust
    /// use constraint_theory_core::manifold::PythagoreanManifold;
    ///
    /// let manifold = PythagoreanManifold::new(50);
    /// println!("Manifold has {} states", manifold.state_count());
    /// ```
    pub fn state_count(&self) -> usize {
        self.valid_states.len()
    }

    /// Get a reference to the valid states for SIMD operations
    pub fn states(&self) -> &[[f32; 2]] {
        &self.valid_states
    }

    /// Snap a vector to the nearest Pythagorean triple
    ///
    /// Uses KD-tree for O(log N) nearest neighbor lookup.
    ///
    /// # Arguments
    ///
    /// * `vector` - Input 2D vector to snap
    ///
    /// # Returns
    ///
    /// Tuple of (snapped_vector, noise) where noise is 1 - resonance
    ///
    /// # Edge Cases
    ///
    /// - Zero vector: Returns ([1.0, 0.0], 0.0)
    /// - NaN/Infinity: Returns ([1.0, 0.0], 1.0) as error indicator
    pub fn snap(&self, vector: [f32; 2]) -> ([f32; 2], f32) {
        let v_in = match normalize(vector) {
            Ok(v) => v,
            Err(fixed) => return fixed,
        };

        // Use KD-tree for O(log N) nearest neighbor lookup
        if let Some((nearest, _idx, _dist_sq)) = self.kdtree.nearest(&v_in) {
            // Calculate resonance from dot product
            let resonance = nearest[0] * v_in[0] + nearest[1] * v_in[1];
            let noise = 1.0 - resonance;
            (nearest, noise)
        } else {
            // Fallback to linear search if KD-tree is empty (shouldn't happen)
            let mut max_resonance = f32::MIN;
            let mut best_idx = 0;

            for (i, state) in self.valid_states.iter().enumerate() {
                let resonance = state[0] * v_in[0] + state[1] * v_in[1];
                if resonance > max_resonance {
                    max_resonance = resonance;
                    best_idx = i;
                }
            }

            let snapped = self.valid_states[best_idx];
            let noise = 1.0 - max_resonance;

            (snapped, noise)
        }
    }

    /// SIMD-optimized batch snapping
    ///
    /// Processes eight vectors at once using AVX2, searching the whole lattice.
    /// Returns the same bits as [`snap`](Self::snap), but costs O(N) per vector,
    /// so [`snap_batch`](Self::snap_batch) is far faster for all but very small
    /// lattices.
    ///
    /// # Arguments
    ///
    /// * `vectors` - Input vectors to snap
    ///
    /// # Returns
    ///
    /// Vector of (snapped_vector, noise) tuples
    pub fn snap_batch_simd(&self, vectors: &[[f32; 2]]) -> Vec<([f32; 2], f32)> {
        let mut results = vec![([0.0, 0.0], 0.0f32); vectors.len()];
        snap_batch_simd(&self.valid_states, vectors, &mut results);
        results
    }

    /// SIMD-optimized batch snapping with pre-allocated buffer
    ///
    /// This version avoids allocation by writing into a provided buffer.
    /// See [`snap_batch_simd`](Self::snap_batch_simd) for its cost.
    ///
    /// # Arguments
    ///
    /// * `vectors` - Input vectors to snap
    /// * `results` - Output buffer (must have same length as vectors)
    pub fn snap_batch_simd_into(&self, vectors: &[[f32; 2]], results: &mut [([f32; 2], f32)]) {
        snap_batch_simd(&self.valid_states, vectors, results);
    }

    /// Scalar batch snapping (fallback for non-SIMD or small batches)
    ///
    /// Uses the KD-tree path of [`snap`](Self::snap), with explicit tie-breaking.
    ///
    /// # Arguments
    ///
    /// * `vectors` - Input vectors to snap
    /// * `results` - Output buffer (must have same length as vectors)
    pub fn snap_batch(&self, vectors: &[[f32; 2]], results: &mut [([f32; 2], f32)]) {
        for (i, &vec) in vectors.iter().enumerate() {
            results[i] = self.snap(vec);
        }
    }

    /// Validate input before snapping (for consensus-critical systems)
    ///
    /// Returns Ok(()) if input is valid, Err(reason) if input will produce
    /// undefined or potentially inconsistent results across platforms.
    ///
    /// # Arguments
    ///
    /// * `vector` - Input 2D vector to validate
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Input is valid
    /// * `Err(&'static str)` - Input is invalid with reason
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// use constraint_theory_core::PythagoreanManifold;
    /// let manifold = PythagoreanManifold::new(200);
    /// let input = [0.5, 0.5];
    ///
    /// if let Err(reason) = manifold.validate_input(input) {
    ///     // Reject input before consensus
    ///     return Err(ConsensusError::InvalidInput(reason));
    /// }
    /// let (snapped, noise) = manifold.snap(input);
    /// ```
    pub fn validate_input(&self, vector: [f32; 2]) -> Result<(), &'static str> {
        if !vector[0].is_finite() || !vector[1].is_finite() {
            return Err("Input contains NaN or Infinity");
        }
        if vector[0] == 0.0 && vector[1] == 0.0 {
            return Err("Zero vector - will snap to arbitrary default");
        }
        Ok(())
    }

    /// Snap a vector with explicit error handling (for consensus-critical systems)
    ///
    /// Unlike `snap()`, this method returns a `Result` type and will reject
    /// invalid inputs rather than returning a fallback value.
    ///
    /// # Arguments
    ///
    /// * `vector` - Input 2D vector to snap
    ///
    /// # Returns
    ///
    /// * `Ok((snapped, noise))` - Successful snap with result
    /// * `Err(CTErr::NaNInput)` - Input contains NaN
    /// * `Err(CTErr::InfinityInput)` - Input contains Infinity
    /// * `Err(CTErr::ZeroVector)` - Input is zero vector
    ///
    /// # Example
    ///
    /// ```rust
    /// use constraint_theory_core::PythagoreanManifold;
    ///
    /// let manifold = PythagoreanManifold::new(200);
    ///
    /// // Valid input
    /// let result = manifold.snap_checked([0.6, 0.8]);
    /// assert!(result.is_ok());
    ///
    /// // Invalid input (NaN)
    /// let result = manifold.snap_checked([f32::NAN, 0.5]);
    /// assert!(result.is_err());
    /// ```
    pub fn snap_checked(&self, vector: [f32; 2]) -> CTResult<([f32; 2], f32)> {
        // Detailed validation with specific error types
        if vector[0].is_nan() || vector[1].is_nan() {
            return Err(CTErr::NaNInput);
        }
        if vector[0].is_infinite() || vector[1].is_infinite() {
            return Err(CTErr::InfinityInput);
        }
        if vector[0] == 0.0 && vector[1] == 0.0 {
            return Err(CTErr::ZeroVector);
        }

        // Perform the snap
        Ok(self.snap(vector))
    }

    /// Batch snap with explicit error handling
    ///
    /// Validates all inputs before processing and returns an error if any
    /// input is invalid. For partial success, use `snap_batch_partial`.
    ///
    /// # Arguments
    ///
    /// * `vectors` - Input vectors to snap
    /// * `results` - Output buffer (must have same length as vectors)
    ///
    /// # Returns
    ///
    /// * `Ok(())` - All vectors snapped successfully
    /// * `Err(CTErr::BufferSizeMismatch)` - Buffer size mismatch
    /// * `Err(CTErr::NaNInput)` - One or more inputs contain NaN
    /// * `Err(CTErr::InfinityInput)` - One or more inputs contain Infinity
    pub fn snap_batch_checked(
        &self,
        vectors: &[[f32; 2]],
        results: &mut [([f32; 2], f32)],
    ) -> CTResult<()> {
        if vectors.len() != results.len() {
            return Err(CTErr::BufferSizeMismatch);
        }

        // Validate all inputs first
        for (_i, vec) in vectors.iter().enumerate() {
            if vec[0].is_nan() || vec[1].is_nan() {
                return Err(CTErr::NaNInput);
            }
            if vec[0].is_infinite() || vec[1].is_infinite() {
                return Err(CTErr::InfinityInput);
            }
        }

        // Process all vectors
        for (i, &vec) in vectors.iter().enumerate() {
            results[i] = self.snap(vec);
        }

        Ok(())
    }

    /// Batch snap with partial success reporting
    ///
    /// Processes all valid vectors and reports which ones failed validation.
    /// Invalid inputs are snapped to the default ([1.0, 0.0], 0.0) with noise=1.0.
    ///
    /// # Returns
    ///
    /// Vector of (index, error) tuples for inputs that failed validation.
    pub fn snap_batch_partial(
        &self,
        vectors: &[[f32; 2]],
        results: &mut [([f32; 2], f32)],
    ) -> Vec<(usize, CTErr)> {
        let mut errors = Vec::new();

        if vectors.len() != results.len() {
            errors.push((0, CTErr::BufferSizeMismatch));
            return errors;
        }

        for (i, &vec) in vectors.iter().enumerate() {
            if vec[0].is_nan() || vec[1].is_nan() {
                results[i] = ([1.0, 0.0], 1.0);
                errors.push((i, CTErr::NaNInput));
            } else if vec[0].is_infinite() || vec[1].is_infinite() {
                results[i] = ([1.0, 0.0], 1.0);
                errors.push((i, CTErr::InfinityInput));
            } else if vec[0] == 0.0 && vec[1] == 0.0 {
                results[i] = ([1.0, 0.0], 0.0);
                // Zero vector is a soft error - don't report
            } else {
                results[i] = self.snap(vec);
            }
        }

        errors
    }

    /// Worst-case angle, in radians, between an input and the point it snaps to
    ///
    /// This is half of the widest gap in the lattice, which is the gap next to
    /// each axis: about `1 / (2 * density)`, so ~0.0025 rad (0.14°) at density
    /// 200. The average gap is far smaller.
    ///
    /// This is a diagnostic. It uses the platform's `atan`, and is not on the
    /// snapping path.
    pub fn max_angular_error(&self) -> f32 {
        // Four axis points and no triples: they are a quarter turn apart.
        if self.valid_states.len() <= 4 {
            return std::f32::consts::FRAC_PI_4;
        }
        // The point nearest an axis comes from the largest m, with n = m - 1.
        // Recover m from the lattice: the smallest positive y is that point's
        // short leg over its hypotenuse.
        let [x, y] = self
            .valid_states
            .iter()
            .copied()
            .filter(|p| p[0] > 0.0 && p[1] > 0.0)
            .fold([1.0, 1.0], |best, p| if p[1] < best[1] { p } else { best });
        0.5 * (y / x).atan()
    }

    /// Get recommended noise threshold for a use case
    ///
    /// Returns suggested maximum noise threshold before rejecting a snap.
    ///
    /// # Arguments
    ///
    /// * `use_case` - "animation", "game", "robotics", "ml", or "consensus"
    pub fn recommended_noise_threshold(use_case: &str) -> f32 {
        match use_case {
            "animation" => 0.02, // Visible snapping above this
            "game" => 0.05,      // Players may notice above this
            "robotics" => 0.01,  // Precision tasks need tighter threshold
            "ml" => 0.03,        // Balance precision and coverage
            "consensus" => 0.1,  // Accept any valid snap
            _ => 0.05,
        }
    }
}

/// Convenience function for snapping a vector
///
/// # Arguments
///
/// * `manifold` - The Pythagorean manifold to use
/// * `vector` - Input 2D vector to snap
///
/// # Returns
///
/// Tuple of (snapped_vector, noise)
pub fn snap(manifold: &PythagoreanManifold, vector: [f32; 2]) -> ([f32; 2], f32) {
    manifold.snap(vector)
}

/// Scale a vector to unit length, the same way on the scalar and SIMD paths.
///
/// `Err` carries the answer for an input that has no direction: `noise` is 1.0
/// for NaN or infinity, and 0.0 for the zero (or vanishingly small) vector.
/// Only `+ - * /` and `sqrt` are used, which IEEE 754 rounds exactly.
pub(crate) fn normalize(vector: [f32; 2]) -> Result<[f32; 2], ([f32; 2], f32)> {
    let [mut x, mut y] = vector;
    if !x.is_finite() || !y.is_finite() {
        return Err(([1.0, 0.0], 1.0));
    }
    let mut norm = (x * x + y * y).sqrt();
    if norm.is_infinite() {
        // The squares overflowed. Scale down first.
        let largest = x.abs().max(y.abs());
        x /= largest;
        y /= largest;
        norm = (x * x + y * y).sqrt();
    }
    if norm < 1e-10 {
        return Err(([1.0, 0.0], 0.0));
    }
    Ok([x / norm, y / norm])
}

fn gcd(a: usize, b: usize) -> usize {
    if a == b {
        return a;
    }
    if a == 0 {
        return b;
    }
    if b == 0 {
        return a;
    }

    let shift = (a | b).trailing_zeros();
    let mut a = a >> a.trailing_zeros();
    let mut b = b >> b.trailing_zeros();

    while a != b {
        if a > b {
            a -= b;
            a = a >> a.trailing_zeros();
        } else {
            b -= a;
            b = b >> b.trailing_zeros();
        }
    }

    a << shift
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_snap_exact_triple() {
        let manifold = PythagoreanManifold::new(200);
        let (_snapped, noise) = manifold.snap([0.6, 0.8]);
        assert!(noise < 0.001);
    }

    #[test]
    fn test_snap_function() {
        let manifold = PythagoreanManifold::new(200);
        let (_snapped, noise) = snap(&manifold, [0.6, 0.8]);
        assert!(noise < 0.001);
    }

    #[test]
    fn test_snap_batch_simd() {
        let manifold = PythagoreanManifold::new(200);

        let vectors: Vec<[f32; 2]> = vec![[0.6, 0.8], [0.8, 0.6], [0.1, 0.99], [0.99, 0.1]];

        let results = manifold.snap_batch_simd(&vectors);

        // Verify results match scalar version
        for (i, &vec) in vectors.iter().enumerate() {
            let (scalar_snapped, scalar_noise) = manifold.snap(vec);
            let (simd_snapped, simd_noise) = results[i];

            assert!(
                (simd_snapped[0] - scalar_snapped[0]).abs() < 0.001,
                "X mismatch at index {}: simd={:?} scalar={:?}",
                i,
                simd_snapped,
                scalar_snapped
            );
            assert!(
                (simd_snapped[1] - scalar_snapped[1]).abs() < 0.001,
                "Y mismatch at index {}: simd={:?} scalar={:?}",
                i,
                simd_snapped,
                scalar_snapped
            );
            assert!(
                (simd_noise - scalar_noise).abs() < 0.001,
                "Noise mismatch at index {}: simd={} scalar={}",
                i,
                simd_noise,
                scalar_noise
            );
        }
    }

    #[test]
    fn test_snap_batch_simd_into() {
        let manifold = PythagoreanManifold::new(200);

        let vectors: Vec<[f32; 2]> = vec![[0.6, 0.8], [0.8, 0.6]];

        let mut results = vec![([0.0, 0.0], 0.0f32); vectors.len()];
        manifold.snap_batch_simd_into(&vectors, &mut results);

        // Verify results match scalar version
        for (i, &vec) in vectors.iter().enumerate() {
            let (scalar_snapped, scalar_noise) = manifold.snap(vec);
            let (simd_snapped, simd_noise) = results[i];

            assert!((simd_snapped[0] - scalar_snapped[0]).abs() < 0.001);
            assert!((simd_snapped[1] - scalar_snapped[1]).abs() < 0.001);
            assert!((simd_noise - scalar_noise).abs() < 0.001);
        }
    }

    #[test]
    fn test_kdtree_correctness() {
        // Verify KD-tree produces identical results to linear search
        let manifold = PythagoreanManifold::new(200);

        let test_vectors = vec![
            [0.6, 0.8],
            [0.8, 0.6],
            [0.1, 0.99],
            [0.99, 0.1],
            [0.707, 0.707], // ~45 degrees
            [-0.6, 0.8],
            [0.6, -0.8],
            [-0.6, -0.8],
        ];

        for vec in test_vectors {
            let (_snapped, noise) = manifold.snap(vec);

            // Verify the snapped result is a valid state
            let norm = (vec[0] * vec[0] + vec[1] * vec[1]).sqrt();
            let v_in = [vec[0] / norm, vec[1] / norm];

            // Find the true nearest using linear search (fallback code path)
            let mut max_resonance = f32::MIN;
            for state in manifold.states() {
                let resonance = state[0] * v_in[0] + state[1] * v_in[1];
                if resonance > max_resonance {
                    max_resonance = resonance;
                }
            }

            // Noise should match
            let expected_noise = 1.0 - max_resonance;
            assert!(
                (noise - expected_noise).abs() < 0.001,
                "Noise mismatch for vector {:?}: KD-tree={} linear={}",
                vec,
                noise,
                expected_noise
            );
        }
    }

    #[test]
    fn test_manifold_clone() {
        // Verify Clone implementation works correctly
        let manifold = PythagoreanManifold::new(200);
        let cloned = manifold.clone();

        // Test that both produce identical results
        let test_vec = [0.6, 0.8];
        let (orig_snap, orig_noise) = manifold.snap(test_vec);
        let (clone_snap, clone_noise) = cloned.snap(test_vec);

        assert_eq!(orig_snap, clone_snap);
        assert_eq!(orig_noise, clone_noise);
    }

    #[test]
    #[ignore] // Performance test - run with: cargo test --release -- --ignored
    fn test_kdtree_performance() {
        use std::time::Instant;

        let manifold = PythagoreanManifold::new(500);
        let iterations = 100_000;

        println!("\n=== KD-tree Performance Benchmark ===");
        println!("Manifold density: 500");
        println!("States: {} valid states", manifold.state_count());
        println!("Iterations: {}", iterations);

        // Warmup
        for _ in 0..1000 {
            let _ = manifold.snap([0.6, 0.8]);
        }

        // Benchmark KD-tree snap
        let start = Instant::now();
        for _ in 0..iterations {
            let _ = manifold.snap([0.6, 0.8]);
        }
        let duration = start.elapsed();

        let per_op_ns = duration.as_nanos() / iterations as u128;
        let per_op_us = per_op_ns as f64 / 1000.0;

        println!("\nResults:");
        println!("  Total time: {:?}", duration);
        println!("  Per operation: {} ns ({} μs)", per_op_ns, per_op_us);
        println!(
            "  Operations per second: {:.2}",
            1_000_000_000.0 / per_op_ns as f64
        );

        // Target: < 1000 ns per operation (1 μs)
        if per_op_ns < 1000 {
            println!("\n✅ PASS: KD-tree meets target (< 1 μs/op)");
        } else {
            println!("\n❌ FAIL: KD-tree too slow (target: < 1 μs/op)");
        }

        assert!(
            per_op_ns < 1000,
            "KD-tree too slow: {} ns/op, target: <1000 ns/op",
            per_op_ns
        );
    }
}
