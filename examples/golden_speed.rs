//! How long the golden module takes. `cargo run --release --example golden_speed`
use constraint_theory_core::golden::{Cell, TurnCode};
use std::hint::black_box;
use std::time::Instant;

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(2_685_821_657_736_338_717)
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }
}

/// The best of nine rounds, in nanoseconds for one.
fn time<T, R>(name: &str, items: &[T], mut f: impl FnMut(&T) -> R) {
    let mut best = f64::MAX;
    for _ in 0..9 {
        let start = Instant::now();
        for x in items {
            black_box(f(black_box(x)));
        }
        best = best.min(start.elapsed().as_nanos() as f64 / items.len() as f64);
    }
    println!("{name:<44}{best:>9.1} ns");
}

fn main() {
    let mut dice = Dice(88_172_645_463_325_252);
    let whole: Vec<[i64; 3]> = (0..100_000)
        .map(|_| [0; 3].map(|_| (dice.next() as i64) >> 34))
        .collect();
    let real: Vec<[f64; 3]> = (0..100_000).map(|_| [0; 3].map(|_| dice.unit())).collect();
    for level in [0, 8, 16, 26] {
        time(&format!("Cell::of, level {level}"), &whole, |&d| {
            Cell::of(d, level)
        });
    }
    time("Cell::of_f64, level 26", &real, |&d| Cell::of_f64(d, 26));
    let edge: Vec<[i64; 3]> = whole
        .iter()
        .map(|d| [d[0], 0, 0])
        .filter(|d| d[0] != 0)
        .collect();
    time("Cell::of, level 26, on an edge every time", &edge, |&d| {
        Cell::of(d, 26)
    });
    let cells: Vec<Cell> = whole.iter().filter_map(|&d| Cell::of(d, 26)).collect();
    time("Cell::center, level 26", &cells, |c| c.center());
    time("Cell::neighbors, level 26", &cells, |c| c.neighbors());
    let turns: Vec<[f64; 4]> = (0..100_000).map(|_| [0; 4].map(|_| dice.unit())).collect();
    for bits in [16, 24, 32] {
        let code = TurnCode::new(bits).unwrap();
        time(&format!("TurnCode::encode, {bits} bits"), &turns, |&q| {
            code.encode(q)
        });
        let written: Vec<u32> = turns.iter().filter_map(|&q| code.encode(q)).collect();
        time(&format!("TurnCode::decode, {bits} bits"), &written, |&n| {
            code.decode(n)
        });
    }
}
