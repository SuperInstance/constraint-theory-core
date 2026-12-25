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
        let d = direction.map(i128::from);
        let zero = Golden::default();
        let share = |row: &[Golden; 3]| row[0] * d[0] + row[1] * d[1] + row[2] * d[2];
        let (face, mut w) = table().iter().enumerate().find_map(|(i, rows)| {
            let w = [share(&rows[0]), share(&rows[1]), share(&rows[2])];
            w.iter().all(|&x| x >= zero).then_some((i, w))
        })?;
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
        Some(Self(u64::from(level) << 59 | path))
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
        let [p, q, r] = self.flat();
        unit([p[0] + q[0] + r[0], p[1] + q[1] + r[1], p[2] + q[2] + r[2]])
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

    /// The three cells that share an edge with this one.
    pub fn neighbors(self) -> [Self; 3] {
        let t = self.flat();
        [0, 1, 2].map(|i| {
            // From the middle of an edge a little way out: far from any other
            // edge, so floating point is good enough to look, and the lookup
            // itself is exact.
            let (a, b, c) = (t[(i + 1) % 3], t[(i + 2) % 3], t[i]);
            let p = [0, 1, 2].map(|k| {
                let mid = (a[k] + b[k]) / 2.0;
                mid + (mid - c[k]) / 8.0
            });
            Self::of_f64(p, self.level()).expect("a direction")
        })
    }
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

    #[test]
    fn keys() {
        assert_eq!(Cell::from_key(60), None);
        assert_eq!(Cell::from_key(27 << 59), None);
        assert_eq!(Cell::from_key(u64::MAX), None);
        let cell = Cell::of([1, 2, 3], 26).unwrap();
        assert_eq!(Cell::from_key(cell.key()), Some(cell));
    }
}
