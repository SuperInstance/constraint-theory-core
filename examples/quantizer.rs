//! What each mode of `PythagoreanQuantizer` actually does, losing rows included.
//!
//! `cargo run --release --example quantizer`
//!
//! The error is relative mean square error: the sum of (x - y)^2 over the sum of x^2,
//! where y is `QuantizationResult::reconstruct()`. 0 is exact; 1 is no better than
//! answering all zeros.

use constraint_theory_core::quantizer::{PythagoreanQuantizer, QuantizationMode};
use std::collections::BTreeSet;

const N: usize = 4096;

/// A fixed stream of standard normal numbers (xorshift and Box-Muller).
fn gaussian(seed: u64) -> Vec<f64> {
    let mut s = seed;
    let mut uniform = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        ((s >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    };
    (0..N)
        .map(|_| {
            let (a, b) = (uniform(), uniform());
            (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
        })
        .collect()
}

fn datasets() -> Vec<(&'static str, Vec<f64>)> {
    let g = gaussian(0x9E37_79B9_7F4A_7C15);
    let sparse = g
        .iter()
        .enumerate()
        .map(|(i, &x)| if i % 10 == 0 { x } else { 0.0 })
        .collect();
    let norm = g.iter().map(|x| x * x).sum::<f64>().sqrt();
    let unit = g.iter().map(|x| x / norm).collect();
    let tiny = g.iter().map(|x| x * 1e-12).collect();
    vec![
        ("gaussian", g),
        ("sparse 90%", sparse),
        ("unit norm", unit),
        ("x 1e-12", tiny),
    ]
}

fn relative_error(x: &[f64], y: &[f64]) -> f64 {
    if x.len() != y.len() {
        return f64::NAN;
    }
    let e: f64 = x.iter().zip(y).map(|(a, b)| (a - b) * (a - b)).sum();
    e / x.iter().map(|a| a * a).sum::<f64>()
}

fn cosine(x: &[f64], y: &[f64]) -> f64 {
    let dot: f64 = x.iter().zip(y).map(|(a, b)| a * b).sum();
    let nx: f64 = x.iter().map(|a| a * a).sum::<f64>().sqrt();
    let ny: f64 = y.iter().map(|a| a * a).sum::<f64>().sqrt();
    dot / (nx * ny)
}

/// The best evenly spaced, symmetric quantizer with `levels` levels for this very
/// data: a search over the step. A yardstick, not one of the modes.
fn best_uniform(x: &[f64], levels: u32) -> f64 {
    let rms = (x.iter().map(|a| a * a).sum::<f64>() / x.len() as f64).sqrt();
    let top = f64::from(levels - 1) / 2.0;
    (1..=4000)
        .map(|k| {
            let step = rms * f64::from(k) / 1000.0;
            let y: Vec<f64> = x
                .iter()
                .map(|&a| ((a / step + top).round().clamp(0.0, 2.0 * top) - top) * step)
                .collect();
            relative_error(x, &y)
        })
        .fold(f64::INFINITY, f64::min)
}

fn main() {
    let data = datasets();
    let modes = [
        (QuantizationMode::Ternary, 1..=1),
        (QuantizationMode::Polar, 1..=8),
        (QuantizationMode::Turbo, 1..=8),
        (QuantizationMode::Hybrid, 1..=8),
    ];

    println!("Relative mean square error, {N} values. `same x1000` says whether the error");
    println!("stays the same when the input is multiplied by 1000. `values` counts the");
    println!("different numbers in `data` for the gaussian input: at most 2^bits for Turbo,\nand for Polar many, since each value is a product of several angles.\n");
    print!("{:8} {:>4} {:>6}", "mode", "bits", "values");
    for (name, _) in &data {
        print!(" {name:>10}");
    }
    println!(" {:>7} {:>7} {:>9}", "cosine", "|data|", "same x1000");

    for (mode, bits) in modes {
        for b in bits {
            let q = PythagoreanQuantizer::new(mode, b);
            let gauss = q.quantize(&data[0].1);
            let distinct: BTreeSet<u64> = gauss.data.iter().map(|v| v.to_bits()).collect();
            print!("{:8} {b:4} {:6}", format!("{mode:?}"), distinct.len());
            let mut invariant = true;
            for (_, x) in &data {
                let e = relative_error(x, &q.quantize(x).reconstruct());
                let big: Vec<f64> = x.iter().map(|v| v * 1000.0).collect();
                let e_big = relative_error(&big, &q.quantize(&big).reconstruct());
                invariant &= (e - e_big).abs() <= 1e-9 * (1.0 + e.abs());
                print!(" {e:10.6}");
            }
            println!(
                " {:7.4} {:7.2} {:>9}",
                cosine(&data[0].1, &gauss.reconstruct()),
                gauss.norm(),
                if invariant { "yes" } else { "NO" }
            );
        }
    }

    println!("\nHybrid says NO because it takes an input of length 1 to Polar, and the same");
    println!("input times 1000 to Turbo.");
    println!("\nYardsticks on the same gaussian input.");
    println!("`2^(-2R)` is the least error any code of R bits per value can reach for");
    println!("gaussian data. `uniform` is the best evenly spaced quantizer with 2^R levels.");
    println!("{:>4} {:>10} {:>10}", "R", "2^(-2R)", "uniform");
    for r in 1..=8u32 {
        println!(
            "{r:4} {:10.6} {:10.6}",
            0.25f64.powi(r as i32),
            best_uniform(&data[0].1, 1 << r)
        );
    }
    println!(
        "Best evenly spaced 3 levels (what a ternary code could do): {:.4}",
        best_uniform(&data[0].1, 3)
    );
}
