//! Addresses, centres, corners and neighbours, one line each. `c/golden_table.c`
//! prints the same lines from `c/golden.h`, and CI compares the two. Change
//! both together. `cargo run --release --example golden_table > rust.txt`
use constraint_theory_core::golden::Cell;
use std::io::Write;

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(2_685_821_657_736_338_717)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

const PHI: f64 = 1.618_033_988_749_895;

/// The 12 peaks and 20 corners, each part `a + b phi`.
fn points() -> Vec<[(i64, i64); 3]> {
    let mut out = Vec::new();
    for s in 0..8 {
        let sign = |bit: u32| if s >> bit & 1 == 1 { -1 } else { 1 };
        out.push([(sign(0), 0), (sign(1), 0), (sign(2), 0)]);
    }
    for turn in 0..3 {
        for s in 0..4 {
            let (u, v) = (1 - 2 * (s & 1), 1 - (s & 2));
            // (0, phi, phi - 1) and (0, 1, phi), with the places moved round.
            for [second, third] in [[(0, u), (-v, v)], [(u, 0), (0, v)]] {
                let mut p = [(0, 0); 3];
                p[(turn + 1) % 3] = second;
                p[(turn + 2) % 3] = third;
                out.push(p);
            }
        }
    }
    out
}

struct Out<W: Write>(W);
impl<W: Write> Out<W> {
    fn whole(&mut self, d: [i64; 3], level: u32) {
        write!(self.0, "d {} {} {} {level} ", d[0], d[1], d[2]).unwrap();
        self.key(Cell::of(d, level));
    }

    fn real(&mut self, d: [f64; 3], level: u32) {
        let b = d.map(f64::to_bits);
        write!(
            self.0,
            "f {:016x} {:016x} {:016x} {level} ",
            b[0], b[1], b[2]
        )
        .unwrap();
        self.key(Cell::of_f64(d, level));
    }

    fn key(&mut self, cell: Option<Cell>) {
        match cell {
            Some(c) => writeln!(self.0, "{}", c.key()).unwrap(),
            None => writeln!(self.0, "none").unwrap(),
        }
    }

    fn cell(&mut self, key: u64) {
        let Some(c) = Cell::from_key(key) else {
            writeln!(self.0, "c {key} none").unwrap();
            return;
        };
        write!(self.0, "c {key} {} {} p ", c.triangle(), c.level()).unwrap();
        match c.parent() {
            Some(p) => write!(self.0, "{}", p.key()).unwrap(),
            None => write!(self.0, "none").unwrap(),
        }
        write!(self.0, " k").unwrap();
        match c.children() {
            Some(four) => four
                .iter()
                .for_each(|c| write!(self.0, " {}", c.key()).unwrap()),
            None => write!(self.0, " none").unwrap(),
        }
        write!(self.0, " n").unwrap();
        for n in c.neighbors() {
            write!(self.0, " {}", n.key()).unwrap();
        }
        let center = c.center();
        write!(self.0, " m").unwrap();
        for x in center {
            write!(self.0, " {:016x}", x.to_bits()).unwrap();
        }
        write!(self.0, " v").unwrap();
        for x in c.corners().concat() {
            write!(self.0, " {:016x}", x.to_bits()).unwrap();
        }
        write!(self.0, " b ").unwrap();
        self.key(Cell::of_f64(center, c.level()));
    }
}

fn main() {
    let mut out = Out(std::io::BufWriter::new(std::io::stdout().lock()));
    let mut dice = Dice(88_172_645_463_325_252);

    // The axes, the planes between them and the diagonals.
    for scale in [1, 1 << 30, 1 << 61] {
        for i in 0..125 {
            let d = [i / 25 - 2, i / 5 % 5 - 2, i % 5 - 2].map(|c: i64| c * scale);
            for level in [0, 1, 13, 26] {
                out.whole(d, level);
            }
        }
    }

    // The corners of the icosahedron and the dodecahedron, with a fraction of
    // Fibonacci numbers for phi: whole numbers that close in on them.
    for point in points() {
        let (mut f, mut g) = (1i64, 1i64);
        for n in 0..86 {
            let d = point.map(|(a, b)| a * f + b * g);
            out.whole(d, 26);
            let mut e = d;
            e[n % 3] += 1 - 2 * (n as i64 / 3 % 2);
            out.whole(e, 26);
            (f, g) = (g, f + g);
        }
        let d = point.map(|(a, b)| a as f64 + b as f64 * PHI);
        for level in [0, 1, 13, 26] {
            out.real(d, level);
            for k in 0..3 {
                for step in [1, u64::MAX] {
                    let mut e = d;
                    e[k] = f64::from_bits(e[k].to_bits().wrapping_add(step));
                    out.real(e, level);
                }
            }
        }
    }

    // On and next to the edges of cells.
    for i in 0..6000u64 {
        let level = dice.below(27) as u32;
        let key = u64::from(level) << 59 | dice.below(60 << (2 * level));
        let corners = Cell::from_key(key).unwrap().corners();
        let side = dice.below(3) as usize;
        let (p, q) = (corners[side], corners[(side + 1) % 3]);
        let mut t = (dice.next() >> 11) as f64 / (1u64 << 53) as f64;
        if i % 8 == 0 {
            t = 0.5;
        }
        let on = [0, 1, 2].map(|k| p[k] * t + q[k] * (1.0 - t));
        let size = (1u64 << (10 + i % 52)) as f64;
        let mut d = on.map(|c| (c * size).round() as i64);
        out.whole(d, level);
        out.whole(d, 26);
        let k = dice.below(3) as usize;
        d[k] += dice.below(3) as i64 - 1;
        out.whole(d, 26);
        out.real(on, level);
        out.real(on, 26);
        let mut e = on;
        let k = dice.below(3) as usize;
        e[k] = f64::from_bits(e[k].to_bits().wrapping_add(dice.below(9)).wrapping_sub(4));
        out.real(e, 26);
    }

    // Random directions of every size.
    for _ in 0..6000 {
        let shift = 1 + dice.below(63) as u32;
        let d = [0; 3].map(|_| (dice.next() as i64) >> shift);
        let level = dice.below(27) as u32;
        out.whole(d, level);
        out.whole(d, 26);
    }
    for _ in 0..3000 {
        // Any bits at all.
        let d = [0; 3].map(|_| f64::from_bits(dice.next()));
        out.real(d, 26);
        // Exponents near each other, anywhere in the range.
        let top = dice.below(2040);
        let d = [0; 3].map(|_| {
            let bits = dice.next();
            let e = top + dice.below(7);
            f64::from_bits(bits & 0x800f_ffff_ffff_ffff | e << 52)
        });
        out.real(d, dice.below(27) as u32);
    }

    // The ends of the range.
    let far = 1i64 << 62;
    let ends = [0, 1, -1, far, -far, far - 1, far + 1, i64::MIN, i64::MAX];
    for i in 0..729 {
        let d = [ends[i / 81], ends[i / 9 % 9], ends[i % 9]];
        for level in [0, 26, 27] {
            out.whole(d, level);
        }
    }
    let ends: [u64; 16] = [
        0,
        1 << 63,
        1.0f64.to_bits(),
        (-1.0f64).to_bits(),
        1,
        0x000f_ffff_ffff_ffff,
        0x0010_0000_0000_0000,
        1e-300f64.to_bits(),
        1e-270f64.to_bits(),
        1e269f64.to_bits(),
        (-1e270f64).to_bits(),
        1e300f64.to_bits(),
        f64::MAX.to_bits(),
        f64::INFINITY.to_bits(),
        0xfff0_0000_0000_0000,
        0x7ff8_0000_0000_0000,
    ];
    for i in 0..4096 {
        let d = [ends[i / 256], ends[i / 16 % 16], ends[i % 16]].map(f64::from_bits);
        out.real(d, 9);
        out.real(d, 26);
    }
    out.real([1.0, 2.0, 3.0], 27);

    // Every cell of the coarsest levels.
    for level in 0..=4u64 {
        for i in 0..60 << (2 * level) {
            out.cell(level << 59 | i);
        }
    }
    // Deep cells, anywhere and along the edges of the sixty triangles, where
    // the neighbours are in the next one.
    for i in 0..6000u64 {
        let level = 5 + dice.below(22);
        let mut path = dice.below(60 << (2 * level));
        if i % 2 == 0 {
            // No child of one corner and no middle: the cell touches an edge.
            let (a, b) = [(0, 1), (0, 2), (1, 2)][dice.below(3) as usize];
            path >>= 2 * level;
            for _ in 0..level {
                path = path << 2 | [a, b][dice.below(2) as usize];
            }
        }
        out.cell(level << 59 | path);
    }
    // Keys that are none.
    for key in [60, 27 << 59, 31 << 59, u64::MAX, 26 << 59 | 60 << 52] {
        out.cell(key);
    }
}
