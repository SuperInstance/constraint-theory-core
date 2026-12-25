//! Pythagorean Quantizer - three simple quantizers and a mode that picks one
//!
//! | Mode | What it does | What `data` holds | `scale` |
//! |------|--------------|-------------------|---------|
//! | `Ternary` | rounds each value over the mean magnitude to -1, 0 or 1 | the codes | the mean magnitude |
//! | `Polar` | rounds the angles of a tree of pairs to `bits` bits each | a vector of length 1 | the length of the input |
//! | `Turbo` | rounds to `2^bits` evenly spaced values from the least to the greatest | the values | 1 |
//! | `Hybrid` | picks one of the three from the input | | |
//!
//! The approximation of the input is `scale * data`, which
//! [`QuantizationResult::reconstruct`] returns.
//!
//! The modes are named after published methods, but none of them is that method:
//!
//! - `Ternary` uses the weight rounding rule of BitNet b1.58
//!   (<https://arxiv.org/abs/2402.17764>), but BitNet trains a network through that rule
//!   and this only rounds the numbers it is given.
//! - `Polar` is not PolarQuant (<https://arxiv.org/abs/2502.02617>): it has no random
//!   rotation and no codebook fitted to the angles.
//! - `Turbo` is not TurboQuant (<https://arxiv.org/abs/2504.19874>): it has no random
//!   rotation and no optimal scalar codebook, and has none of its error bound.
//!
//! `data` is a `Vec<f64>`, so nothing here saves memory until you pack the codes
//! yourself. `docs/QUANTIZER.md` has measured errors, the bad ones included.
//!
//! # Example
//!
//! ```
//! use constraint_theory_core::quantizer::{PythagoreanQuantizer, QuantizationMode};
//!
//! let quantizer = PythagoreanQuantizer::new(QuantizationMode::Ternary, 1);
//! let result = quantizer.quantize(&[0.02, -0.02, 0.02, -0.02]);
//!
//! assert_eq!(result.data, [1.0, -1.0, 1.0, -1.0]);
//! assert!((result.reconstruct()[0] - 0.02).abs() < 1e-12);
//! ```

/// Quantization modes supported by PythagoreanQuantizer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantizationMode {
    /// The codes -1, 0 and 1 with one scale, by the weight rounding rule of BitNet b1.58
    /// (<https://arxiv.org/abs/2402.17764>) applied after the fact, which is not BitNet.
    /// Takes no notice of `bits`.
    Ternary,

    /// Evenly rounded angles, which is not PolarQuant (<https://arxiv.org/abs/2502.02617>).
    /// The length of the input goes to `scale` and `data` has length 1.
    Polar,

    /// Evenly spaced levels from the least value to the greatest, which is not
    /// TurboQuant (<https://arxiv.org/abs/2504.19874>).
    Turbo,

    /// `Polar` for an input whose length is within 0.01 of 1, else `Ternary` if more
    /// than half of the values are under a tenth of the largest magnitude, else `Turbo`.
    Hybrid,
}

/// Result of quantization operation.
#[derive(Clone, Debug)]
pub struct QuantizationResult {
    /// Quantized data. Multiply by `scale` to get the approximation of the input.
    pub data: Vec<f64>,
    /// Quantization mode used
    pub mode: QuantizationMode,
    /// Bits per code: as asked for, except that `Ternary` always reports 2
    pub bits: u8,
    /// Mean squared error of `scale * data` from the input
    pub mse: f64,
    /// False for an input with a NaN or an infinity, and in `Polar` mode when `data`
    /// could not be given length 1 (an empty or all-zero input)
    pub constraints_satisfied: bool,
    /// Whether the length of `data` is within 0.01 of 1
    pub unit_norm_preserved: bool,
    /// What `data` has to be multiplied by
    pub scale: f64,
}

impl QuantizationResult {
    /// Create a new quantization result, with a scale of 1.
    pub fn new(data: Vec<f64>, mode: QuantizationMode, bits: u8) -> Self {
        Self {
            data,
            mode,
            bits,
            mse: 0.0,
            constraints_satisfied: true,
            unit_norm_preserved: true,
            scale: 1.0,
        }
    }

    /// The approximation of the input: `scale * data`.
    pub fn reconstruct(&self) -> Vec<f64> {
        self.data.iter().map(|x| self.scale * x).collect()
    }

    /// Compute the norm of the quantized vector.
    pub fn norm(&self) -> f64 {
        self.data.iter().map(|x| x * x).sum::<f64>().sqrt()
    }

    /// Check if unit norm is preserved within tolerance.
    pub fn check_unit_norm(&self, tolerance: f64) -> bool {
        (self.norm() - 1.0).abs() < tolerance
    }
}

/// The largest magnitude, by which the modes divide first so that their results do not
/// depend on the size of the input and no square overflows or vanishes.
fn largest(data: &[f64]) -> f64 {
    data.iter().fold(0.0, |m, x| m.max(x.abs()))
}

/// The whole part of the square root.
fn isqrt(x: u128) -> u128 {
    let mut r = (x as f64).sqrt() as u128;
    while !matches!(r.checked_mul(r), Some(s) if s <= x) {
        r -= 1;
    }
    while matches!((r + 1).checked_mul(r + 1), Some(s) if s <= x) {
        r += 1;
    }
    r
}

/// The quantizer: a mode and a number of bits.
#[derive(Clone, Debug)]
pub struct PythagoreanQuantizer {
    /// Quantization mode
    pub mode: QuantizationMode,
    /// Bits per code for `Polar` and `Turbo`; `Ternary` takes no notice of it
    pub bits: u8,
    /// Maximum denominator for Pythagorean ratios
    #[allow(dead_code)]
    max_denominator: usize,
}

impl PythagoreanQuantizer {
    /// Create a new Pythagorean quantizer.
    ///
    /// # Arguments
    ///
    /// * `mode` - Quantization mode to use
    /// * `bits` - Bits per code, at least 1; `Ternary` takes no notice of it
    ///
    /// # Example
    ///
    /// ```
    /// use constraint_theory_core::quantizer::{PythagoreanQuantizer, QuantizationMode};
    ///
    /// let quantizer = PythagoreanQuantizer::new(QuantizationMode::Ternary, 1);
    /// ```
    pub fn new(mode: QuantizationMode, bits: u8) -> Self {
        Self {
            mode,
            bits: bits.max(1),
            max_denominator: 100,
        }
    }

    /// A `Ternary` quantizer.
    pub fn for_llm() -> Self {
        Self::new(QuantizationMode::Ternary, 1)
    }

    /// A `Polar` quantizer with 8 bits.
    pub fn for_embeddings() -> Self {
        Self::new(QuantizationMode::Polar, 8)
    }

    /// A `Turbo` quantizer with 4 bits.
    pub fn for_vector_db() -> Self {
        Self::new(QuantizationMode::Turbo, 4)
    }

    /// Create a hybrid quantizer that auto-selects mode.
    pub fn hybrid() -> Self {
        Self::new(QuantizationMode::Hybrid, 4)
    }

    /// Quantize data.
    ///
    /// The approximation of the input is [`QuantizationResult::reconstruct`], which is
    /// `scale * data`. An input with a NaN or an infinity comes back as all NaN.
    ///
    /// # Example
    ///
    /// ```
    /// use constraint_theory_core::quantizer::{PythagoreanQuantizer, QuantizationMode};
    ///
    /// let quantizer = PythagoreanQuantizer::new(QuantizationMode::Polar, 8);
    /// let result = quantizer.quantize(&[3.0, 4.0]);
    ///
    /// assert!((result.scale - 5.0).abs() < 1e-12);
    /// assert!((result.reconstruct()[0] - 3.0).abs() < 0.1);
    /// ```
    pub fn quantize(&self, data: &[f64]) -> QuantizationResult {
        let mode = self.select_mode(data);
        // Not `all`, which stops early and so is slower on the finite inputs.
        let finite = data.iter().fold(true, |ok, x| ok & x.is_finite());

        let (quantized, scale) = if !finite {
            (vec![f64::NAN; data.len()], f64::NAN)
        } else {
            match mode {
                QuantizationMode::Ternary => self.quantize_ternary(data),
                QuantizationMode::Polar => self.quantize_polar(data),
                // `select_mode` never answers `Hybrid`.
                QuantizationMode::Turbo | QuantizationMode::Hybrid => self.quantize_turbo(data),
            }
        };

        let bits = match mode {
            QuantizationMode::Ternary => 2,
            _ => self.bits,
        };
        let mut result = QuantizationResult::new(quantized, mode, bits);
        result.scale = scale;
        result.mse = data
            .iter()
            .zip(&result.data)
            .map(|(x, q)| (x - scale * q).powi(2))
            .sum::<f64>()
            / data.len().max(1) as f64;
        result.unit_norm_preserved = self.check_unit_norm(&result.data);
        result.constraints_satisfied =
            finite && (result.unit_norm_preserved || mode != QuantizationMode::Polar);

        result
    }

    /// Auto-select quantization mode based on input characteristics.
    fn select_mode(&self, data: &[f64]) -> QuantizationMode {
        if self.mode != QuantizationMode::Hybrid {
            return self.mode;
        }

        // Check if input is already unit normalized
        let norm: f64 = data.iter().map(|x| x * x).sum::<f64>().sqrt();
        let is_unit_norm = (norm - 1.0).abs() < 0.01;

        // Check sparsity (for ternary mode), against the largest value
        let threshold = 0.1 * largest(data);
        let sparse_count = data.iter().filter(|&&x| x.abs() < threshold).count();
        let sparsity = sparse_count as f64 / data.len() as f64;

        if is_unit_norm {
            QuantizationMode::Polar
        } else if sparsity > 0.5 {
            QuantizationMode::Ternary
        } else {
            QuantizationMode::Turbo
        }
    }

    /// The weight rounding rule of BitNet b1.58: with g the mean magnitude, the code is
    /// x / g rounded and held to -1..=1, and the scale is g.
    fn quantize_ternary(&self, data: &[f64]) -> (Vec<f64>, f64) {
        let n = data.len().max(1) as f64;
        let mut g = data.iter().map(|x| x.abs()).sum::<f64>() / n;
        if !g.is_finite() {
            // The sum overflowed: add up shares of the largest instead.
            let m = largest(data);
            g = data.iter().map(|x| (x / m).abs()).sum::<f64>() / n * m;
        }
        if g == 0.0 {
            return (vec![0.0; data.len()], 0.0);
        }
        // x / g rounds to zero below g / 2 and is held to 1 from there on, so one
        // comparison does both.
        let half = 0.5 * g;
        let codes = data
            .iter()
            .map(|&x| {
                if x.abs() < half {
                    0.0
                } else {
                    1f64.copysign(x)
                }
            })
            .collect();
        (codes, g)
    }

    /// Angle coding. Pairs of values become a radius and an angle, pairs of radii do the
    /// same, and so on until one radius is left: the length, returned as the scale. Each
    /// angle is rounded to `bits` bits and `data` is rebuilt from a radius of 1.
    fn quantize_polar(&self, data: &[f64]) -> (Vec<f64>, f64) {
        let m = largest(data);
        if m == 0.0 {
            return (vec![0.0; data.len()], 0.0);
        }
        let count = 2f64.powi(i32::from(self.bits));

        let mut radii: Vec<f64> = data.iter().map(|x| x / m).collect();
        if radii.len() % 2 == 1 {
            radii.push(0.0);
        }
        // For each level: how many radii went in, and the rounded angles of the pairs.
        let mut levels: Vec<(usize, Vec<f64>)> = Vec::new();
        while radii.len() > 1 {
            let first = levels.is_empty();
            let angles = radii
                .chunks_exact(2)
                .map(|p| {
                    let angle = p[1].atan2(p[0]);
                    if first {
                        // All the way round, with 0 and pi among the values.
                        let step = std::f64::consts::TAU / count;
                        (angle / step).round() * step
                    } else {
                        // Both radii are positive: a quarter turn, at the middle of
                        // each of `count` equal parts.
                        let step = std::f64::consts::FRAC_PI_2 / count;
                        ((angle / step).floor().min(count - 1.0) + 0.5) * step
                    }
                })
                .collect();
            levels.push((radii.len(), angles));
            // A radius without a partner goes up a level as it is.
            radii = radii
                .chunks(2)
                .map(|p| if p.len() == 2 { p[0].hypot(p[1]) } else { p[0] })
                .collect();
        }
        let length = radii[0];

        let mut unit = vec![1.0];
        for (children, angles) in levels.iter().rev() {
            let mut next = Vec::with_capacity(*children);
            for (&r, &angle) in unit.iter().zip(angles) {
                next.push(r * angle.cos());
                next.push(r * angle.sin());
            }
            next.extend_from_slice(&unit[angles.len()..]);
            debug_assert_eq!(next.len(), *children);
            unit = next;
        }
        unit.truncate(data.len());

        (unit, length * m)
    }

    /// Evenly spaced levels, `2^bits` of them, from the least value to the greatest.
    fn quantize_turbo(&self, data: &[f64]) -> (Vec<f64>, f64) {
        let m = largest(data);
        let min = data.iter().fold(f64::INFINITY, |a, x| a.min(x / m));
        let max = data.iter().fold(f64::NEG_INFINITY, |a, x| a.max(x / m));
        let range = max - min;
        // One value only (or none, or all zero): nothing to round.
        if m == 0.0 || range <= 0.0 {
            return (data.to_vec(), 1.0);
        }
        let steps = 2f64.powi(i32::from(self.bits)) - 1.0;

        let quantized = data
            .iter()
            .map(|x| {
                let k = ((x / m - min) / range * steps).round();
                (min + k / steps * range) * m
            })
            .collect();

        (quantized, 1.0)
    }

    /// Snap a value to the nearest of a short list of Pythagorean ratios: 0, 1 and the
    /// two legs over the hypotenuse of the triples with hypotenuse 5, 13, 17, 25, 29 and
    /// 41, with the sign of `value`.
    ///
    /// Beyond -1 and 1 the answer is -1 or 1. NaN and infinities come back unchanged.
    pub fn snap_to_pythagorean(&self, value: f64) -> f64 {
        let pythagorean_ratios: &[f64] = &[
            0.0,
            1.0,
            3.0 / 5.0,
            4.0 / 5.0,
            5.0 / 13.0,
            12.0 / 13.0,
            8.0 / 17.0,
            15.0 / 17.0,
            7.0 / 25.0,
            24.0 / 25.0,
            20.0 / 29.0,
            21.0 / 29.0,
            9.0 / 41.0,
            40.0 / 41.0,
        ];

        let size = value.abs();
        let mut best = size;
        let mut min_dist = f64::MAX;

        for &ratio in pythagorean_ratios {
            let dist = (size - ratio).abs();
            if dist < min_dist {
                min_dist = dist;
                best = ratio;
            }
        }

        best.copysign(value)
    }

    /// Snap to the nearest Pythagorean ratio with a denominator up to `max_denominator`.
    ///
    /// The ratios are 0, 1 and a / c where a*a + b*b = c*c, with either sign. The search
    /// takes time in the square of `max_denominator`.
    ///
    /// # Returns
    ///
    /// Tuple of (snapped_value, numerator, denominator). A NaN or infinite `value`
    /// comes back unchanged, with a denominator of 1.
    pub fn snap_to_lattice(&self, value: f64, max_denominator: usize) -> (f64, i64, u64) {
        if !value.is_finite() {
            return (value, value.round() as i64, 1);
        }
        let size = value.abs();
        // 0/1 and 1/1 first; after them only a strictly nearer ratio wins, so the
        // smallest denominator is kept.
        let mut best = (0.0, 0u64, 1u64);
        if (size - 1.0).abs() < size {
            best = (1.0, 1, 1);
        }

        for c in 2..=max_denominator as u64 {
            for a in 1..c {
                let b_sq = u128::from(c) * u128::from(c) - u128::from(a) * u128::from(a);
                let b = isqrt(b_sq);
                if b * b == b_sq {
                    for leg in [a, b as u64] {
                        let ratio = leg as f64 / c as f64;
                        if (size - ratio).abs() < (size - best.0).abs() {
                            best = (ratio, leg, c);
                        }
                    }
                }
            }
        }

        let (ratio, num, den) = best;
        if value < 0.0 && num > 0 {
            (-ratio, -(num as i64), den)
        } else {
            (ratio, num as i64, den)
        }
    }

    /// Check if unit norm is preserved within tolerance.
    fn check_unit_norm(&self, data: &[f64]) -> bool {
        let norm: f64 = data.iter().map(|x| x * x).sum::<f64>().sqrt();
        (norm - 1.0).abs() < 0.01
    }

    /// Batch quantization for multiple vectors.
    ///
    /// # Arguments
    ///
    /// * `vectors` - Slice of vectors to quantize
    ///
    /// # Returns
    ///
    /// Vector of quantization results
    pub fn quantize_batch(&self, vectors: &[Vec<f64>]) -> Vec<QuantizationResult> {
        vectors.iter().map(|v| self.quantize(v)).collect()
    }
}

impl Default for PythagoreanQuantizer {
    fn default() -> Self {
        Self::hybrid()
    }
}

/// A rational number for exact representation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rational {
    /// Numerator
    pub num: i64,
    /// Denominator (always positive)
    pub den: u64,
}

impl Rational {
    /// Create a new rational number.
    pub fn new(num: i64, den: u64) -> Self {
        Self { num, den }
    }

    /// Convert to floating point.
    pub fn to_f64(&self) -> f64 {
        self.num as f64 / self.den as f64
    }

    /// Whether `num*num + b*b = den*den` for a whole number b. The sign of `num` does
    /// not matter, and 0 and 1 count.
    pub fn is_pythagorean(&self) -> bool {
        let a = u128::from(self.num.unsigned_abs());
        let c = u128::from(self.den);

        if c == 0 || a > c {
            return false;
        }

        let b_sq = c * c - a * a;
        let b = isqrt(b_sq);
        b * b == b_sq
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quantization_modes() {
        let data = vec![0.6, 0.8, 0.0, 0.0];

        // Test Ternary mode
        let q = PythagoreanQuantizer::new(QuantizationMode::Ternary, 1);
        let result = q.quantize(&data);
        assert_eq!(result.mode, QuantizationMode::Ternary);

        // Test Polar mode
        let q = PythagoreanQuantizer::new(QuantizationMode::Polar, 8);
        let result = q.quantize(&data);
        assert!(result.check_unit_norm(0.1));

        // Test Turbo mode
        let q = PythagoreanQuantizer::new(QuantizationMode::Turbo, 4);
        let result = q.quantize(&data);
        assert_eq!(result.mode, QuantizationMode::Turbo);
    }

    #[test]
    fn test_polar_unit_norm() {
        let q = PythagoreanQuantizer::for_embeddings();

        // Test with various unit vectors
        let vectors = vec![
            vec![1.0, 0.0, 0.0, 0.0],
            vec![0.707, 0.707, 0.0, 0.0],
            vec![0.6, 0.8, 0.0, 0.0],
            vec![0.5, 0.5, 0.5, 0.5],
        ];

        for v in vectors {
            let result = q.quantize(&v);
            assert!(result.check_unit_norm(0.1), "Failed for vector {:?}", v);
        }
    }

    #[test]
    fn test_ternary_quantization() {
        let q = PythagoreanQuantizer::for_llm();
        let data = vec![-0.8, -0.1, 0.1, 0.9];
        let result = q.quantize(&data);

        // All values should be -1, 0, or 1
        for &val in &result.data {
            assert!(val == -1.0 || val == 0.0 || val == 1.0);
        }
    }

    #[test]
    fn test_snap_to_pythagorean() {
        let q = PythagoreanQuantizer::new(QuantizationMode::Polar, 8);

        // 0.6 should snap to 3/5
        let snapped = q.snap_to_pythagorean(0.6);
        assert!((snapped - 0.6).abs() < 0.01);

        // 0.8 should snap to 4/5
        let snapped = q.snap_to_pythagorean(0.8);
        assert!((snapped - 0.8).abs() < 0.01);
    }

    #[test]
    fn test_snap_to_lattice() {
        let q = PythagoreanQuantizer::new(QuantizationMode::Polar, 8);

        let (val, num, den) = q.snap_to_lattice(0.6, 20);
        assert_eq!(num, 3);
        assert_eq!(den, 5);
        assert!((val - 0.6).abs() < 0.01);
    }

    #[test]
    fn test_hybrid_mode_selection() {
        let q = PythagoreanQuantizer::hybrid();

        // Unit norm vector -> should select Polar
        let unit = vec![0.6, 0.8];
        assert_eq!(q.select_mode(&unit), QuantizationMode::Polar);

        // Sparse vector -> should select Ternary
        let sparse = vec![0.01, 0.02, 0.0, 0.0, 0.0, 0.0];
        assert_eq!(q.select_mode(&sparse), QuantizationMode::Ternary);

        // Dense vector -> should select Turbo
        let dense = vec![0.5, 0.6, 0.7, 0.8];
        assert_eq!(q.select_mode(&dense), QuantizationMode::Turbo);
    }

    #[test]
    fn test_rational() {
        let r = Rational::new(3, 5);
        assert!((r.to_f64() - 0.6).abs() < 1e-10);
        assert!(r.is_pythagorean());

        let r = Rational::new(4, 5);
        assert!((r.to_f64() - 0.8).abs() < 1e-10);
        assert!(r.is_pythagorean());

        let r = Rational::new(1, 3);
        assert!(!r.is_pythagorean());
    }

    #[test]
    fn test_batch_quantization() {
        let q = PythagoreanQuantizer::for_embeddings();
        let vectors = vec![vec![0.6, 0.8], vec![1.0, 0.0], vec![0.707, 0.707]];

        let results = q.quantize_batch(&vectors);
        assert_eq!(results.len(), 3);

        for result in results {
            assert!(result.check_unit_norm(0.1));
        }
    }

    #[test]
    fn test_empty_input() {
        let q = PythagoreanQuantizer::hybrid();
        let result = q.quantize(&[]);
        assert!(result.data.is_empty());
    }

    #[test]
    fn test_single_element() {
        let q = PythagoreanQuantizer::new(QuantizationMode::Polar, 8);
        let result = q.quantize(&[1.0]);
        assert_eq!(result.data.len(), 1);
    }
}
