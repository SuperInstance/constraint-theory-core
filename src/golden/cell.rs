//! An exact address for a direction.

use super::tables::{CORNERS, PEAKS, TRIANGLES};
use super::Golden;
use std::sync::OnceLock;

/// A triangular patch of the sphere.
///
/// Start with a dodecahedron and raise a pyramid on each of its twelve faces
/// until the peaks are as far out as the corners. That gives sixty equal
/// triangles. Cut each into four, and each of those into four, as often as
/// you like. The largest cell is then never more than about 1.27 times the
/// smallest. Without the pyramids, on the icosahedron's twenty faces, it is
/// 1.99 times.
///
/// Which cell a direction falls in is decided with whole numbers, so there is
/// nothing to round and nothing for two machines to disagree about. A
/// direction on an edge belongs to the first triangle in the table that
/// touches it, and then to the first child.
///
/// ```
/// use constraint_theory_core::golden::Cell;
///
/// let cell = Cell::of([3, -4, 12], 10).unwrap();
/// assert_eq!(cell, Cell::of([300, -400, 1200], 10).unwrap()); // only the direction counts
/// assert_eq!(cell.parent().unwrap(), Cell::of([3, -4, 12], 9).unwrap());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cell(u64);

/// For each triangle, three rows to multiply a direction with. What comes out
/// says how much of each corner is in it.
type Rows = [[Golden; 3]; 3];

fn table() -> &'static [Rows; 60] {
    static TABLE: OnceLock<[Rows; 60]> = OnceLock::new();
    TABLE.get_or_init(|| {
        TRIANGLES.map(|t| {
            let [p, q, r] = corners(t);
            [cross(q, r), cross(r, p), cross(p, q)]
        })
    })
}

/// The corners as they are used. Corners of the dodecahedron have length
/// sqrt 3 and peaks sqrt(phi + 2). Their ratio is not of the form a + b phi,
/// so the peaks take 10/11 of theirs, which is right to within 0.2 percent.
fn corners((p, q, r): (u8, u8, u8)) -> [[Golden; 3]; 3] {
    [
        PEAKS[usize::from(p)].map(|c| Golden::from(c) * 10),
        CORNERS[usize::from(q)].map(|c| Golden::from(c) * 11),
        CORNERS[usize::from(r)].map(|c| Golden::from(c) * 11),
    ]
}

fn cross(u: [Golden; 3], v: [Golden; 3]) -> [Golden; 3] {
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

impl Cell {
    /// The finest level. On a globe the size of the Earth its cells are about
    /// 7 cm across.
    pub const MAX_LEVEL: u32 = 26;

    /// The cell a direction falls in, at a level from 0 (sixty cells) to
    /// [`Cell::MAX_LEVEL`]. `None` for the zero vector, or a level or numbers
    /// too large (over 2^62).
    pub fn of(direction: [i64; 3], level: u32) -> Option<Self> {
        const FAR: u64 = 1 << 62;
        if level > Self::MAX_LEVEL
            || direction == [0; 3]
            || direction.iter().any(|c| c.unsigned_abs() > FAR)
        {
            return None;
        }
        Some(
            Self::quick(direction.map(|c| c as f64), level)
                .unwrap_or_else(|| Self::exact(direction, level)),
        )
    }

    /// One cut after another, in whole numbers. The definition of an address;
    /// [`Cell::quick`] may only give the same or nothing.
    #[cold]
    fn exact(direction: [i64; 3], level: u32) -> Self {
        let d = direction.map(i128::from);
        let zero = Golden::default();
        let share = |row: &[Golden; 3]| row[0] * d[0] + row[1] * d[1] + row[2] * d[2];
        let found = table().iter().enumerate().find_map(|(i, rows)| {
            let w = [share(&rows[0]), share(&rows[1]), share(&rows[2])];
            w.iter().all(|&x| x >= zero).then_some((i, w))
        });
        let (face, mut w) = found.expect("the triangles cover the sphere");
        let whole = w[0] + w[1] + w[2];
        let mut path = face as u64;
        for _ in 0..level {
            // Corner cells 0, 1 and 2, and 3 in the middle.
            let child = (0..3).find(|&i| w[i] * 2 >= whole);
            w = match child {
                Some(i) => {
                    let mut n = w.map(|x| x * 2);
                    n[i] = n[i] - whole;
                    n
                }
                None => w.map(|x| whole - x * 2),
            };
            path = path << 2 | child.unwrap_or(3) as u64;
        }
        Self(u64::from(level) << 59 | path)
    }

    /// The same without a loop, in floating point, for all directions that are
    /// not too close to an edge to be sure. That is all but about one in
    /// 100,000 at the finest level.
    ///
    /// Let x0 + x1 + x2 = 1 be the shares of the three corners, in binary. The
    /// first bits after the point say which quarter: one of them is 1, and
    /// that is the corner, or none is, and it is the middle. The middle is
    /// upside down, which turns x into 1 - x and every later bit into its
    /// opposite. So at any depth three equal bits mean the middle, and
    /// otherwise the bit that differs from the other two names the corner. No
    /// step needs to know the one before, and all of them can be taken at once.
    fn quick(d: [f64; 3], level: u32) -> Option<Self> {
        // Everything below is off by at most 2^-49 of the whole (see the test
        // `the_quick_way_is_as_sure_as_it_says`). Trust it to eight times that.
        const DOUBT: f64 = 1.0 / (1u64 << 46) as f64;
        let size = d[0].abs().max(d[1].abs()).max(d[2].abs());
        if !(1e-270..1e270).contains(&size) {
            return None;
        }
        // The nearest peak: (0, 1, phi) and its shifts, with the signs of d.
        let a = d.map(f64::abs);
        let near = [a[1] + PHI * a[2], a[0] + PHI * a[1], a[2] + PHI * a[0]];
        let k = if near[0] >= near[1] {
            2 * usize::from(near[2] > near[0])
        } else {
            1 + usize::from(near[2] > near[1])
        };
        let (one, long) = [(1, 2), (0, 1), (2, 0)][k];
        let peak = k + 6 * usize::from(d[one] < 0.0) + 3 * usize::from(d[long] < 0.0);
        let rows = &shares()[5 * peak..5 * peak + 5];
        let scale = f64::from(1u32 << level);
        for (i, [p, q, r]) in rows.iter().enumerate() {
            let share = |row: &[f64; 3]| row[0] * d[0] + row[1] * d[1] + row[2] * d[2];
            let w = [share(p), share(q), share(r)];
            let whole = w[0] + w[1] + w[2];
            let least = whole * DOUBT;
            if !(w[0] > least && w[1] > least && w[2] > least) {
                continue;
            }
            let part = scale / whole;
            let x = w.map(|w| w * part);
            let a = x.map(|x| x as u32);
            let doubt = scale * DOUBT;
            let sure = (0..3).all(|i| {
                let rest = x[i] - f64::from(a[i]);
                rest > doubt && rest < 1.0 - doubt
            });
            return sure.then(|| Self::from_shares(5 * peak + i, a, level));
        }
        None
    }

    /// The cell whose shares of the three corners, times 2^level, begin with
    /// these whole numbers. They add up to 2^level - 1 for a cell that stands
    /// like its triangle, and to 2^level - 2 for one upside down.
    fn from_shares(triangle: usize, a: [u32; 3], level: u32) -> Self {
        let mask = (1u32 << level) - 1;
        let low = !(a[0] ^ a[2]) & mask;
        let high = !(a[0] ^ a[1]) & mask;
        let path = spread(high) << 1 | spread(low);
        Self(u64::from(level) << 59 | (triangle as u64) << (2 * level) | path)
    }

    /// And back: the shares, and whether the cell is upside down.
    fn shares(self) -> ([u32; 3], bool) {
        let level = self.level();
        let mask = (1u32 << level) - 1;
        let (low, high) = (gather(self.0) & mask, gather(self.0 >> 1) & mask);
        let middle = low & high;
        // Upside down after an odd number of middles further up.
        let mut turned = middle >> 1;
        for shift in [1, 2, 4, 8, 16] {
            turned ^= turned >> shift;
        }
        let a = [!(low | high), low & !high, high & !low].map(|b| (b ^ turned) & mask);
        (a, middle.count_ones() % 2 == 1)
    }

    /// The cell of a direction in floating point.
    ///
    /// The three numbers are first rounded to whole multiples of 2^-61 of the
    /// largest, by a rule that uses no floating-point arithmetic. After that
    /// everything is exact. `None` if one is not finite or all are zero.
    pub fn of_f64(direction: [f64; 3], level: u32) -> Option<Self> {
        if direction.iter().any(|c| !c.is_finite()) {
            return None;
        }
        if level > Self::MAX_LEVEL {
            return None;
        }
        if let Some(cell) = Self::quick(direction, level) {
            return Some(cell);
        }
        // value = m * 2^e with m below 2^53
        let parts = direction.map(|c| {
            let bits = c.to_bits();
            let e = (bits >> 52 & 0x7ff) as i32;
            let m = bits & ((1 << 52) - 1);
            let (m, e) = if e == 0 { (m, 1) } else { (m | 1 << 52, e) };
            (c.is_sign_negative(), m, e)
        });
        let top = parts
            .iter()
            .filter(|p| p.1 != 0)
            .map(|p| p.2 + 64 - p.1.leading_zeros() as i32)
            .max()?;
        let whole = parts.map(|(negative, m, e)| {
            let shift = e + 61 - top;
            let m = if shift >= 0 {
                m << shift.min(63)
            } else if shift > -64 {
                // To the nearest, and halves away from zero.
                ((m >> (-shift - 1)) + 1) >> 1
            } else {
                0
            };
            if negative {
                -(m as i64)
            } else {
                m as i64
            }
        });
        Self::of(whole, level)
    }

    /// The address as a number: the level in the top 5 bits, then the triangle
    /// and the path down. Numbers of one level sort by place.
    pub fn key(self) -> u64 {
        self.0
    }

    /// The cell with this address, if there is one.
    pub fn from_key(key: u64) -> Option<Self> {
        let cell = Self(key);
        let level = cell.level();
        (level <= Self::MAX_LEVEL && (key & ((1 << 59) - 1)) >> (2 * level) < 60).then_some(cell)
    }

    /// How often the triangle was cut.
    pub fn level(self) -> u32 {
        (self.0 >> 59) as u32
    }

    /// Which of the sixty triangles it is part of.
    pub fn triangle(self) -> usize {
        ((self.0 & ((1 << 59) - 1)) >> (2 * self.level())) as usize
    }

    /// The cell this one is a quarter of.
    pub fn parent(self) -> Option<Self> {
        let level = self.level().checked_sub(1)?;
        Some(Self(
            u64::from(level) << 59 | (self.0 & ((1 << 59) - 1)) >> 2,
        ))
    }

    /// The four parts of this cell, unless it is at the finest level.
    pub fn children(self) -> Option<[Self; 4]> {
        let level = self.level() + 1;
        let path = (self.0 & ((1 << 59) - 1)) << 2;
        (level <= Self::MAX_LEVEL)
            .then(|| [0, 1, 2, 3].map(|c| Self(u64::from(level) << 59 | path | c)))
    }

    /// The corners of the cell, as directions of length 1, counter-clockwise
    /// from outside. In floating point: for drawing, not for deciding.
    pub fn corners(self) -> [[f64; 3]; 3] {
        self.flat().map(unit)
    }

    /// The middle of the cell, as a direction of length 1.
    pub fn center(self) -> [f64; 3] {
        let (a, turned) = self.shares();
        let rest = if turned { 2.0 / 3.0 } else { 1.0 / 3.0 };
        let [p, q, r] = &flat_corners()[self.triangle()];
        let x = a.map(|a| f64::from(a) + rest);
        unit([0, 1, 2].map(|k| x[0] * p[k] + x[1] * q[k] + x[2] * r[k]))
    }

    fn flat(self) -> [[f64; 3]; 3] {
        let mut t = corners(TRIANGLES[self.triangle()]).map(|c| c.map(Golden::to_f64));
        for step in (0..self.level()).rev() {
            let mid = |i: usize, j: usize| [0, 1, 2].map(|k| (t[i][k] + t[j][k]) / 2.0);
            let (ab, bc, ca) = (mid(0, 1), mid(1, 2), mid(2, 0));
            t = match self.0 >> (2 * step) & 3 {
                0 => [t[0], ab, ca],
                1 => [ab, t[1], bc],
                2 => [ca, bc, t[2]],
                // The middle one is upside down: each corner faces the old one.
                _ => [bc, ca, ab],
            };
        }
        t
    }

    /// The three cells that share an edge with this one. The first is across
    /// from corner 0, and so on.
    pub fn neighbors(self) -> [Self; 3] {
        let (a, turned) = self.shares();
        let (level, triangle) = (self.level(), self.triangle());
        [0, 1, 2].map(|i| {
            let mut a = a;
            if turned {
                a[i] += 1;
            } else if a[i] > 0 {
                a[i] -= 1;
            } else {
                // Over the edge into the next triangle, which has the same two
                // corners in other places.
                let (next, place) = across()[triangle][i];
                let mut b = [0; 3];
                b[usize::from(place[0])] = a[(i + 1) % 3];
                b[usize::from(place[1])] = a[(i + 2) % 3];
                return Self::from_shares(usize::from(next), b, level);
            }
            Self::from_shares(triangle, a, level)
        })
    }
}

/// Puts a zero in front of every bit.
fn spread(x: u32) -> u64 {
    let mut x = u64::from(x);
    x = (x | x << 16) & 0x0000_ffff_0000_ffff;
    x = (x | x << 8) & 0x00ff_00ff_00ff_00ff;
    x = (x | x << 4) & 0x0f0f_0f0f_0f0f_0f0f;
    x = (x | x << 2) & 0x3333_3333_3333_3333;
    (x | x << 1) & 0x5555_5555_5555_5555
}

/// Every second bit, close together again.
fn gather(x: u64) -> u32 {
    let mut x = x & 0x5555_5555_5555_5555;
    x = (x | x >> 1) & 0x3333_3333_3333_3333;
    x = (x | x >> 2) & 0x0f0f_0f0f_0f0f_0f0f;
    x = (x | x >> 4) & 0x00ff_00ff_00ff_00ff;
    x = (x | x >> 8) & 0x0000_ffff_0000_ffff;
    (x | x >> 16) as u32
}

const PHI: f64 = 1.618_033_988_749_895;

/// The rows of [`table`] in floating point.
fn shares() -> &'static [[[f64; 3]; 3]; 60] {
    static SHARES: OnceLock<[[[f64; 3]; 3]; 60]> = OnceLock::new();
    SHARES.get_or_init(|| table().map(|t| t.map(|r| r.map(Golden::to_f64))))
}

fn flat_corners() -> &'static [[[f64; 3]; 3]; 60] {
    static FLAT: OnceLock<[[[f64; 3]; 3]; 60]> = OnceLock::new();
    FLAT.get_or_init(|| TRIANGLES.map(|t| corners(t).map(|c| c.map(Golden::to_f64))))
}

/// For each triangle and corner: the triangle on the other side, and where the
/// two corners they share stand in it.
type Across = [[(u8, [u8; 2]); 3]; 60];

fn across() -> &'static Across {
    static ACROSS: OnceLock<Across> = OnceLock::new();
    ACROSS.get_or_init(|| {
        // Peaks and corners in one list.
        let names = TRIANGLES.map(|(p, q, r)| [p, 20 + q, 20 + r]);
        let mut out = [[(0, [0; 2]); 3]; 60];
        for (t, own) in names.iter().enumerate() {
            for i in 0..3 {
                let shared = [own[(i + 1) % 3], own[(i + 2) % 3]];
                let find = |n: &[u8; 3], c: u8| n.iter().position(|&x| x == c);
                for (o, n) in names.iter().enumerate() {
                    if let (true, Some(a), Some(b)) =
                        (o != t, find(n, shared[0]), find(n, shared[1]))
                    {
                        out[t][i] = (o as u8, [a as u8, b as u8]);
                    }
                }
            }
        }
        out
    })
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|c| c / n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    fn all(level: u32) -> Vec<Cell> {
        let n = 60u64 << (2 * level);
        (0..n)
            .map(|i| Cell::from_key(u64::from(level) << 59 | i).unwrap())
            .collect()
    }

    fn area([a, b, c]: [[f64; 3]; 3]) -> f64 {
        let dot = |u: [f64; 3], v: [f64; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
        let det = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
        2.0 * det.atan2(1.0 + dot(a, b) + dot(b, c) + dot(c, a))
    }

    #[test]
    fn cells_cover_the_sphere_once_and_are_nearly_equal() {
        for level in [0, 3, 5] {
            let areas: Vec<f64> = all(level).iter().map(|c| area(c.corners())).collect();
            let sum: f64 = areas.iter().sum();
            assert!((sum - 4.0 * std::f64::consts::PI).abs() < 1e-9);
            let (min, max) = areas
                .iter()
                .fold((9.0f64, 0.0f64), |(l, h), &a| (l.min(a), h.max(a)));
            assert!(min > 0.0 && max / min < 1.28, "{}", max / min);
        }
    }

    #[test]
    fn the_middle_of_a_cell_is_in_it_and_so_are_its_parents() {
        for level in [0, 1, 4, 6] {
            for cell in all(level) {
                assert_eq!(Cell::of_f64(cell.center(), level), Some(cell));
            }
        }
        let mut x = 1u64;
        for _ in 0..20_000 {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let y = x.rotate_left(21);
            let d = [
                (x >> 34) as i64 - (1 << 29),
                (y >> 34) as i64 - (1 << 29),
                (x as u32 >> 2) as i64 - (1 << 29),
            ];
            let mut cell = Cell::of(d, Cell::MAX_LEVEL).unwrap();
            while let Some(parent) = cell.parent() {
                assert!(parent.children().unwrap().contains(&cell));
                assert_eq!(Cell::of(d, parent.level()), Some(parent));
                cell = parent;
            }
        }
    }

    #[test]
    fn neighbours_know_each_other() {
        for level in [0, 1, 3] {
            let cells = all(level);
            let of: HashMap<Cell, [Cell; 3]> = cells.iter().map(|&c| (c, c.neighbors())).collect();
            for (c, near) in &of {
                assert_eq!(near.iter().collect::<HashSet<_>>().len(), 3);
                assert!(!near.contains(c));
                assert!(near.iter().all(|n| of[n].contains(c)), "{c:?}");
            }
        }
        let deep = Cell::of([1, 2, 3], Cell::MAX_LEVEL).unwrap();
        assert!(deep
            .neighbors()
            .iter()
            .all(|n| n.neighbors().contains(&deep)));
    }

    #[test]
    fn edges_have_an_owner() {
        // Axes and diagonals lie on edges and corners, where floating point
        // would answer by chance.
        for d in [
            [1, 0, 0],
            [0, 1, 0],
            [0, 0, 1],
            [1, 1, 1],
            [-1, 1, -1],
            [1, 1, 0],
        ] {
            let cell = Cell::of(d, 20).unwrap();
            for scale in [7, 12_345, 1 << 60] {
                assert_eq!(Cell::of(d.map(|c| c * scale), 20), Some(cell));
            }
        }
    }

    #[test]
    fn floating_point_of_any_size() {
        let cell = Cell::of([3, -4, 12], 26);
        for scale in [
            1.0,
            2f64.powi(900),
            2f64.powi(-1000) * 2f64.powi(-60),
            0.375,
        ] {
            assert_eq!(
                Cell::of_f64([3.0 * scale, -4.0 * scale, 12.0 * scale], 26),
                cell
            );
        }
        assert_eq!(Cell::of_f64([1e-300, 0.0, 1.0], 9), Cell::of([0, 0, 1], 9));
        for bad in [
            [0.0, -0.0, 0.0],
            [f64::NAN, 1.0, 0.0],
            [f64::INFINITY, 0.0, 0.0],
        ] {
            assert_eq!(Cell::of_f64(bad, 3), None);
        }
        assert_eq!(Cell::of([i64::MIN, 0, 0], 3), None);
        assert_eq!(Cell::of([1, 0, 0], 27), None);
        assert!(Cell::of([1 << 62, -(1 << 62), 1 << 62], 26).is_some());
    }

    /// Directions that do their best to be on an edge: whole numbers near
    /// points on the edges of random cells.
    fn near_edges() -> impl Iterator<Item = [i64; 3]> {
        let mut x = 7u64;
        (0..60_000).map(move |i| {
            let mut next = || {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x.wrapping_mul(2_685_821_657_736_338_717)
            };
            let level = (next() % 27) as u32;
            let key = (u64::from(level) << 59) | (next() % (60 << (2 * level)));
            let [p, q, _] = Cell(key).corners();
            let t = (next() >> 11) as f64 / (1u64 << 53) as f64;
            let size = 2f64.powi(10 + i % 51);
            [0, 1, 2].map(|k| ((p[k] * t + q[k] * (1.0 - t)) * size).round() as i64)
        })
    }

    #[test]
    fn the_quick_way_is_the_exact_way() {
        let (mut unsure, mut all) = (0, 0);
        for d in near_edges() {
            for level in [0, 5, 13, 26] {
                all += 1;
                match Cell::quick(d.map(|c| c as f64), level) {
                    Some(cell) => assert_eq!(cell, Cell::exact(d, level), "{d:?} {level}"),
                    None => unsure += 1,
                }
            }
        }
        // It must give up on some of these, or they were not near enough.
        assert!(unsure > all / 100, "{unsure} of {all}");
        // And hardly ever on ordinary ones.
        let mut x = 99u64;
        let unsure = (0..200_000)
            .filter(|_| {
                let d = [0; 3].map(|_| {
                    x = x
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    (x as i64 >> 20) as f64
                });
                Cell::quick(d, 26).is_none()
            })
            .count();
        assert!(unsure < 20, "{unsure}");
    }

    #[test]
    fn the_quick_way_is_as_sure_as_it_says() {
        // The shares in floating point against the true ones.
        let mut worst = 0.0f64;
        for d in near_edges().filter(|d| d.iter().all(|c| c.abs() < 1 << 40)) {
            if d == [0; 3] {
                continue;
            }
            for (exact, quick) in table().iter().zip(shares()) {
                let w = exact.map(|r| {
                    r[0] * i128::from(d[0]) + r[1] * i128::from(d[1]) + r[2] * i128::from(d[2])
                });
                let whole = w[0] + w[1] + w[2];
                if w.iter().any(|&x| x < Golden::default()) {
                    continue;
                }
                let f = d.map(|c| c as f64);
                let v = quick.map(|r| r[0] * f[0] + r[1] * f[1] + r[2] * f[2]);
                let part = 1.0 / (v[0] + v[1] + v[2]);
                for i in 0..3 {
                    let x = (v[i] * part * (1u64 << 60) as f64) as i128;
                    let off = (w[i] * (1 << 60) - whole * x).to_f64() / whole.to_f64();
                    worst = worst.max(off.abs() / (1u64 << 60) as f64);
                }
            }
        }
        assert!(worst < 2f64.powi(-49), "2^{}", worst.log2());
        assert!(worst > 2f64.powi(-54), "2^{}", worst.log2());
    }

    #[test]
    fn shares_and_back() {
        for level in [0, 1, 2, 5] {
            for cell in all(level) {
                let (a, turned) = cell.shares();
                assert_eq!(a.iter().sum::<u32>(), (1 << level) - 1 - u32::from(turned));
                assert_eq!(Cell::from_shares(cell.triangle(), a, level), cell);
            }
        }
    }

    #[test]
    fn numbers_too_small_or_large_for_the_quick_way() {
        for scale in [f64::MIN_POSITIVE / 4.0, 1e-290, 1e280] {
            assert_eq!(
                Cell::of_f64([3.0 * scale, -4.0 * scale, 12.0 * scale], 9),
                Cell::of([3, -4, 12], 9)
            );
        }
        assert_eq!(Cell::of_f64([1.0, 2.0, 3.0], 27), None);
    }

    #[test]
    fn keys() {
        assert_eq!(Cell::from_key(60), None);
        assert_eq!(Cell::from_key(27 << 59), None);
        assert_eq!(Cell::from_key(u64::MAX), None);
        let cell = Cell::of([1, 2, 3], 26).unwrap();
        assert_eq!(Cell::from_key(cell.key()), Some(cell));
    }
}
