//! What the golden module does, and how long it takes.
//! `cargo run --release --example golden`

use constraint_theory_core::golden::{Cell, TurnCode};
use std::hint::black_box;
use std::time::Instant;

fn time<T>(what: &str, n: u32, mut f: impl FnMut(u32) -> T) {
    let start = Instant::now();
    for i in 0..n {
        black_box(f(i));
    }
    println!(
        "{what:34} {:6.0} ns",
        start.elapsed().as_nanos() as f64 / f64::from(n)
    );
}

fn main() {
    let cell = Cell::of([3, -4, 12], 26).unwrap();
    println!(
        "(3, -4, 12) lies in cell {:#x}, around {:.6?}",
        cell.key(),
        cell.center()
    );

    let dice = |i: u32, k: u32| {
        f64::from(i.wrapping_mul(2_654_435_769).rotate_left(k * 8)) / 2f64.powi(31) - 1.0
    };
    let turn = |i: u32| [dice(i, 0), dice(i + 1, 1), dice(i + 2, 2), dice(i + 3, 3)];
    for level in [8, 26] {
        time(&format!("cell at level {level}"), 200_000, |i| {
            Cell::of_f64([dice(i, 0), dice(i, 1), dice(i, 2)], level)
        });
    }
    for bits in [16, 32] {
        let start = Instant::now();
        let code = TurnCode::new(bits).unwrap();
        println!(
            "{bits} bits: worst error {:.4} degrees, set up in {:.1} ms",
            code.max_error().to_degrees(),
            start.elapsed().as_secs_f64() * 1e3
        );
        time("  write", 300_000, |i| code.encode(turn(i)));
        time("  read", 300_000, |i| {
            code.decode(i.wrapping_mul(2_654_435_769) >> (32 - bits))
        });
    }
}
