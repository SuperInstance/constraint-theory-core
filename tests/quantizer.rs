//! One test for each thing `quantizer` promises.

use constraint_theory_core::quantizer::{
    PythagoreanQuantizer, QuantizationMode, QuantizationResult, Rational,
};
use QuantizationMode::{Hybrid, Polar, Ternary, Turbo};

/// What a caller gets back.
fn back(r: &QuantizationResult) -> Vec<f64> {
    r.reconstruct()
}

fn quantize(mode: QuantizationMode, bits: u8, x: &[f64]) -> QuantizationResult {
    PythagoreanQuantizer::new(mode, bits).quantize(x)
}

/// Dense data of both signs, with no structure the modes could use.
fn wave(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| (i as f64 * 1.7).sin() + 0.5 * (i as f64 * 0.31).cos())
        .collect()
}

fn relative_error(x: &[f64], y: &[f64]) -> f64 {
    assert_eq!(x.len(), y.len());
    let e: f64 = x.iter().zip(y).map(|(a, b)| (a - b) * (a - b)).sum();
    e / x.iter().map(|a| a * a).sum::<f64>()
}

#[test]
fn small_ternary_weights_come_back_small() {
    let x = [0.02, -0.02, 0.02, -0.02];
    let r = quantize(Ternary, 1, &x);
    for (a, b) in x.iter().zip(back(&r)) {
        assert!((a - b).abs() < 1e-15, "{a} came back as {b}");
    }
}

#[test]
fn ternary_rounds_by_the_mean_magnitude() {
    // The mean magnitude is 1, so BitNet's rule rounds anything under 0.5 to zero.
    let r = quantize(Ternary, 1, &[0.4, -0.6, 2.6, -0.4]);
    assert_eq!(r.data, [0.0, -1.0, 1.0, 0.0]);
    // Three values need two bits, whatever was asked for.
    assert_eq!(quantize(Ternary, 8, &[1.0, -1.0]).bits, 2);
}

#[test]
fn mse_is_of_what_comes_back() {
    let x = wave(101);
    for mode in [Ternary, Polar, Turbo, Hybrid] {
        let r = quantize(mode, 4, &x);
        let y = back(&r);
        let mse = x
            .iter()
            .zip(&y)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f64>()
            / 101.0;
        assert!(
            (r.mse - mse).abs() <= 1e-12 * mse,
            "{mode:?}: {} {mse}",
            r.mse
        );
    }
}

#[test]
fn the_error_does_not_change_when_the_input_is_multiplied() {
    // Hybrid picks Polar for vectors of length 1 on purpose, so none of these are.
    let x = wave(256);
    let sparse: Vec<f64> = (0..256)
        .map(|i| if i % 9 == 0 { x[i] } else { 0.0 })
        .collect();
    for data in [&x, &sparse] {
        for mode in [Ternary, Polar, Turbo, Hybrid] {
            for bits in 1..=8 {
                let e = relative_error(data, &back(&quantize(mode, bits, data)));
                for k in [1e-200, 1e-12, 0.02, 1e12, 1e150] {
                    let big: Vec<f64> = data.iter().map(|v| v * k).collect();
                    let r = quantize(mode, bits, &big);
                    // Compare at the original size, so that the squares do not overflow.
                    let y: Vec<f64> = back(&r).iter().map(|v| v / k).collect();
                    let f = relative_error(data, &y);
                    assert!((e - f).abs() < 1e-9, "{mode:?} {bits} bits x{k}: {e} {f}");
                }
            }
        }
    }
}

#[test]
fn turbo_uses_all_of_its_bits() {
    let x = wave(4096);
    let (min, max) = x
        .iter()
        .fold((0.0f64, 0.0f64), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    for bits in 1..=8u8 {
        let r = quantize(Turbo, bits, &x);
        let mut values: Vec<u64> = r.data.iter().map(|v| v.to_bits()).collect();
        values.sort_unstable();
        values.dedup();
        assert_eq!(values.len(), 1 << bits, "{bits} bits");
        // Evenly spaced from the least value to the greatest: never more than half
        // a step away.
        let half = (max - min) / f64::from((1u32 << bits) - 1) / 2.0;
        assert!(x
            .iter()
            .zip(&r.data)
            .all(|(a, b)| (a - b).abs() <= half * 1.000_001));
    }
}

#[test]
fn polar_gets_better_with_each_bit() {
    let x = wave(1024);
    let mut last = f64::INFINITY;
    for bits in 1..=8 {
        let e = relative_error(&x, &back(&quantize(Polar, bits, &x)));
        assert!(e < last, "{bits} bits: {e} after {last}");
        last = e;
    }
    assert!(last < 1e-3, "{last}");
}

#[test]
fn polar_keeps_zeros_signs_and_sizes() {
    for x in [
        vec![0.6, 0.8, 0.0, 0.0],
        vec![0.6, -0.8],
        vec![-3.0, -4.0, 5.0],
        vec![0.1, 0.0, -7.0, 0.0, 2.0],
        vec![-5.0],
    ] {
        let r = quantize(Polar, 8, &x);
        let e = relative_error(&x, &back(&r));
        assert!(e < 1e-3, "{x:?}: {e}");
        assert!((r.norm() - 1.0).abs() < 1e-12, "{x:?}: {}", r.norm());
        assert!(r.unit_norm_preserved && r.constraints_satisfied);
    }
}

#[test]
fn polar_of_zeros_is_zeros_and_says_so() {
    let r = quantize(Polar, 8, &[0.0; 6]);
    assert_eq!(back(&r), [0.0; 6]);
    assert!(!r.unit_norm_preserved && !r.constraints_satisfied);
    assert_eq!(quantize(Polar, 8, &[3e-200, 4e-200]).data.len(), 2);
}

#[test]
fn empty_and_zero_inputs() {
    for mode in [Ternary, Polar, Turbo, Hybrid] {
        let r = quantize(mode, 4, &[]);
        assert!(r.data.is_empty() && r.mse == 0.0, "{mode:?}");
        let r = quantize(mode, 4, &[0.0; 5]);
        assert_eq!(back(&r), [0.0; 5], "{mode:?}");
        assert_eq!(r.mse, 0.0, "{mode:?}");
    }
}

#[test]
fn nan_and_infinity_are_not_quantized_in_silence() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for mode in [Ternary, Polar, Turbo, Hybrid] {
            let r = quantize(mode, 4, &[1.0, bad, -1.0]);
            assert_eq!(r.data.len(), 3);
            assert!(
                r.data.iter().all(|v| v.is_nan()),
                "{mode:?} {bad}: {:?}",
                r.data
            );
            assert!(r.mse.is_nan());
            assert!(!r.constraints_satisfied && !r.unit_norm_preserved);
        }
    }
}

#[test]
fn huge_bit_counts_do_not_overflow() {
    let x = wave(50);
    for bits in [31, 32, 64, 255] {
        for mode in [Polar, Turbo] {
            let e = relative_error(&x, &back(&quantize(mode, bits, &x)));
            assert!(e < 1e-15, "{mode:?} {bits}: {e}");
        }
    }
}

#[test]
fn snap_to_pythagorean_keeps_the_sign_and_returns_only_pythagorean_ratios() {
    let q = PythagoreanQuantizer::default();
    assert_eq!(q.snap_to_pythagorean(-0.6), -0.6);
    for i in -120..=120 {
        let v = f64::from(i) / 100.0;
        let s = q.snap_to_pythagorean(v);
        assert_eq!(s, -q.snap_to_pythagorean(-v), "{v}");
        // Each answer is a / c with a triple behind it.
        let ok = [1u64, 5, 13, 17, 25, 29, 41].iter().any(|&c| {
            let a = (s * c as f64).round();
            (a / c as f64 - s).abs() < 1e-15 && Rational::new(a as i64, c).is_pythagorean()
        });
        assert!(ok, "{v} snapped to {s}");
    }
    assert!(q.snap_to_pythagorean(f64::NAN).is_nan());
}

#[test]
fn snap_to_lattice_covers_both_signs_and_the_ends() {
    let q = PythagoreanQuantizer::default();
    assert_eq!(q.snap_to_lattice(-0.6, 50), (-0.6, -3, 5));
    assert_eq!(q.snap_to_lattice(0.01, 50).1, 0);
    assert_eq!(q.snap_to_lattice(-7.0, 50), (-1.0, -1, 1));
    assert_eq!(q.snap_to_lattice(0.9999, 4), (1.0, 1, 1));
    assert!(q.snap_to_lattice(f64::NAN, 50).0.is_nan());
}

#[test]
fn is_pythagorean_is_exact_for_large_numbers() {
    let k = 1_000_000_000u64;
    assert!(Rational::new(3 * k as i64, 5 * k).is_pythagorean());
    assert!(Rational::new(-3 * k as i64, 5 * k).is_pythagorean());
    assert!(!Rational::new(3 * k as i64 + 1, 5 * k).is_pythagorean());
    assert!(!Rational::new(1, u64::MAX).is_pythagorean());
    assert!(!Rational::new(1, 0).is_pythagorean());
}

#[test]
fn hybrid_counts_sparsity_against_the_largest_value() {
    for k in [1e-9, 1.0, 1e9] {
        let dense: Vec<f64> = [5.0, -6.0, 7.0, 8.0].iter().map(|v| v * k).collect();
        assert_eq!(quantize(Hybrid, 4, &dense).mode, Turbo);
        let sparse: Vec<f64> = [5.0, -6.0, 0.0, 0.0, 0.0].iter().map(|v| v * k).collect();
        assert_eq!(quantize(Hybrid, 4, &sparse).mode, Ternary);
    }
}

#[test]
fn the_largest_numbers_do_not_overflow() {
    let x = [1.5e308, -1.5e308];
    for mode in [Ternary, Turbo] {
        assert_eq!(back(&quantize(mode, 4, &x)), x, "{mode:?}");
    }
}
