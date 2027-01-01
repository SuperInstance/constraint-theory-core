//! A rotation in few bits.

use super::tables::TURNS;
use super::Golden;
use std::sync::OnceLock;

/// The fewest bits a [`TurnCode`] can have.
pub const MIN_BITS: u32 = 12;
/// The most.
pub const MAX_BITS: u32 = 32;

const PHI: f64 = 1.618_033_988_749_895;

/// Twice the sixty turns of the icosahedron, as quaternions (w, x, y, z)
/// without rounding. The first is the turn that does nothing.
///
/// ```
/// use constraint_theory_core::golden::{turns, Golden};
///
/// // Their length is exactly 2, each and every one.
/// for t in turns() {
///     let n = t.iter().fold(Golden::default(), |n, &c| n + c * c);
///     assert_eq!(n, Golden::new(4, 0));
/// }
/// ```
pub fn turns() -> [[Golden; 4]; 60] {
    TURNS.map(|t| t.map(Golden::from))
}

/// Writes a rotation as one number of 12 to 32 bits.
///
/// Rotations are points on a sphere in four dimensions. The sixty turns of
/// the icosahedron cut it into sixty equal rooms, and each room is a slightly
/// curved *dodecahedron*. So a rotation is the number of its room, and a place
/// in a dodecahedron that is small and nearly flat. The places are the points
/// of a body-centred lattice, which among lattices leaves the smallest gaps in
/// three dimensions.
///
/// The worst error, as a turn, in degrees:
///
/// | bits | smallest three | max-norm, warped | this |
/// |---|---|---|---|
/// | 16 | 11.0 | 6.87 | 4.96 |
/// | 24 | 1.73 | 1.07 | 0.700 |
/// | 32 | 0.271 | 0.168 | 0.1085 |
///
/// The price is a table made when the code is set up (1.7 MB for 32 bits,
/// 1.3 kB for 16), and more work for each rotation than with the others.
///
/// ```
/// use constraint_theory_core::golden::TurnCode;
///
/// let code = TurnCode::new(32).unwrap();
/// let turn = [0.8, 0.1, -0.5, 0.316_227_766]; // w, x, y, z
/// let written: u32 = code.encode(turn).unwrap();
/// let read = code.decode(written).unwrap();
/// let dot: f64 = turn.iter().zip(read).map(|(a, b)| a * b).sum();
/// assert!(2.0 * dot.min(1.0).acos() <= code.max_error() * 1.001);
/// ```
#[derive(Clone, Debug)]
pub struct TurnCode {
    bits: u32,
    /// Half the edge of the lattice's cube, in radians on the sphere of
    /// quaternions.
    step: f64,
    /// Rows go from -reach to reach in z and in y.
    reach: i32,
    /// How many places come before each row; one more at the end.
    before: Vec<u32>,
}

fn rooms() -> &'static [[f64; 4]; 60] {
    static ROOMS: OnceLock<[[f64; 4]; 60]> = OnceLock::new();
    ROOMS.get_or_init(|| turns().map(|t| t.map(|c| c.to_f64() / 2.0)))
}

/// The sixty turns in five groups of twelve. Each group is `t * h` for the
/// twelve turns `t` of a tetrahedron: (1, 0, 0, 0) and its shifts, and
/// (1/2, 1/2, 1/2, 1/2) with any signs. The nearest `t` to a quaternion can be
/// seen at a glance, so the nearest of sixty takes five glances.
struct Groups {
    /// The conjugate of each `h`.
    back: [[f64; 4]; 5],
    /// Which room `t * h` is. For `t` first the four shifts, then the eight
    /// patterns of signs, counted from the sign of w.
    room: [[u8; 12]; 5],
}

fn groups() -> &'static Groups {
    static GROUPS: OnceLock<Groups> = OnceLock::new();
    GROUPS.get_or_init(|| {
        let find = |q: [f64; 4]| {
            let same = |g: &[f64; 4]| (0..4).map(|i| g[i] * q[i]).sum::<f64>().abs() > 0.999;
            rooms()
                .iter()
                .position(same)
                .expect("the turns are a group")
        };
        let mut out = Groups {
            back: [[0.0; 4]; 5],
            room: [[0; 12]; 5],
        };
        let mut seen = [false; 60];
        for k in 0..5 {
            let h = rooms()[seen.iter().position(|s| !s).expect("five groups")];
            out.back[k] = [h[0], -h[1], -h[2], -h[3]];
            for (t, slot) in out.room[k].iter_mut().enumerate() {
                let q = if t < 4 {
                    [0, 1, 2, 3].map(|i| if i == t { 1.0 } else { 0.0 })
                } else {
                    let minus = |i: usize| if (t - 4) >> i & 1 == 1 { -0.5 } else { 0.5 };
                    [0.5, minus(0), minus(1), minus(2)]
                };
                let room = find(mul(q, h));
                *slot = room as u8;
                seen[room] = true;
            }
        }
        out
    })
}

/// The room whose middle is nearest to `q`.
fn nearest(q: [f64; 4]) -> usize {
    let groups = groups();
    let mut best = (-1.0, 0, 0, [0.0; 4]);
    for (k, &back) in groups.back.iter().enumerate() {
        let p = mul(q, back);
        let a = p.map(f64::abs);
        let half = 0.5 * (a[0] + a[1] + a[2] + a[3]);
        let (i, j) = (usize::from(a[1] > a[0]), 2 + usize::from(a[3] > a[2]));
        let long = if a[j] > a[i] { j } else { i };
        let (near, t) = if half > a[long] {
            (half, 4)
        } else {
            (a[long], long)
        };
        if near > best.0 {
            best = (near, k, t, p);
        }
    }
    let (_, k, mut t, p) = best;
    if t == 4 {
        let minus = |i: usize| usize::from((p[i] < 0.0) != (p[0] < 0.0));
        t += minus(1) | minus(2) << 1 | minus(3) << 2;
    }
    usize::from(groups.room[k][t])
}

// The functions that take a room to flat space and back, as polynomials in the
// square of the length. A room is small, so they are short. They use only
// sums and products, which every machine rounds alike. The sines of two system
// libraries differ in the last digit now and then, and then so would the codes.

/// arctan(t) / t from t^2, for t up to 0.424. Off by less than 1e-16.
fn arctan_over(tt: f64) -> f64 {
    #[rustfmt::skip]
    const C: [f64; 13] = [
        1.0, -0.3333333333333332, 0.19999999999995163, -0.14285714285120382,
        0.11111111073137155, -0.0909090764194084, 0.0769227207617262,
        -0.06666077084139005, 0.05875622340919228, -0.05209763181851657,
        0.04469728244916598, -0.03271448708753939, 0.014448559120252398,
    ];
    C.iter().rev().fold(0.0, |sum, c| sum * tt + c)
}

/// cos(n) and sin(n) / n from n^2, for n up to 0.53. Off by less than 1e-16.
fn cos_and_sin_over(nn: f64) -> (f64, f64) {
    #[rustfmt::skip]
    const COS: [f64; 8] = [
        1.0, -0.5, 0.041666666666666664, -0.0013888888888888844, 2.48015873014846e-5,
        -2.755731909509036e-7, 2.0876667362552376e-9, -1.1438287999083292e-11,
    ];
    #[rustfmt::skip]
    const SIN: [f64; 8] = [
        1.0, -0.16666666666666666, 0.008333333333333333, -0.00019841269841269814,
        2.7557319223925465e-6, -2.5052108309605156e-8, 1.6058991106323296e-10,
        -7.628068375424947e-13,
    ];
    let sum = |c: &[f64; 8]| c.iter().rev().fold(0.0, |sum, c| sum * nn + c);
    (sum(&COS), sum(&SIN))
}

impl TurnCode {
    /// Sets the code up. `None` unless `bits` is between [`MIN_BITS`] and
    /// [`MAX_BITS`].
    pub fn new(bits: u32) -> Option<Self> {
        let step = *STEPS.get(bits.checked_sub(MIN_BITS)? as usize)?;
        Some(Self::with_step(bits, step))
    }

    fn with_step(bits: u32, step: f64) -> Self {
        // The corners of the room are 0.3885 from its middle.
        let reach = (0.39 / step) as i32 + 2;
        let mut before = Vec::with_capacity(((2 * reach + 1) * (reach + 1)) as usize + 1);
        let mut n = 0u32;
        for z in -reach..=reach {
            for y in Self::lane(reach, z) {
                before.push(n);
                if let Some((from, to)) = Self::row(step, y, z) {
                    n += ((to - from) / 2 + 1) as u32;
                }
            }
        }
        before.push(n);
        Self {
            bits,
            step,
            reach,
            before,
        }
    }

    /// The rows y at a height z. The lattice has the points whose three
    /// numbers are all even or all odd. Every height gets reach + 1 rows.
    fn lane(reach: i32, z: i32) -> impl Iterator<Item = i32> {
        let first = -reach + ((reach + z) & 1);
        (0..=reach).map(move |k| first + 2 * k)
    }

    /// The first and last x in a row whose cell reaches into the room.
    fn row(step: f64, y: i32, z: i32) -> Option<(i32, i32)> {
        // How far the lattice's own cell sticks out towards a face: its
        // corners are (0, 1/2, 1) in any order. The room's faces look along
        // (phi, 1, 0) and its shifts, with any signs, and are a tenth of pi
        // away. So with s and l for 1 and phi over the length of that,
        //   l|x| + s|y|, s|x| + l|z| and l|y| + s|z| are at most the limit.
        let n = (PHI + 2.0).sqrt();
        let (s, l) = (1.0 / n, PHI / n);
        let limit = std::f64::consts::PI / 10.0 / step + (PHI + 0.5) / n + 1e-9;
        let (ay, az) = (f64::from(y.abs()), f64::from(z.abs()));
        if l * ay + s * az > limit {
            return None;
        }
        let far = ((limit - s * ay) / l).min((limit - l * az) / s);
        if far < 0.0 {
            return None;
        }
        // To the nearest x of the right parity, inwards.
        let to = far as i32;
        let to = to - ((to ^ z) & 1);
        (to >= 0).then_some((-to, to))
    }

    /// The number of a place, if the code has it.
    fn place(&self, [x, y, z]: [i32; 3]) -> Option<u32> {
        if z.abs() > self.reach || y.abs() > self.reach {
            return None;
        }
        let first = -self.reach + ((self.reach + z) & 1);
        let line =
            (z + self.reach) as usize * (self.reach as usize + 1) + ((y - first) / 2) as usize;
        let (from, to) = Self::row(self.step, y, z)?;
        (from..=to)
            .contains(&x)
            .then(|| self.before[line] + ((x - from) / 2) as u32)
    }

    fn places(&self) -> u32 {
        self.before[self.before.len() - 1]
    }

    /// How many bits a written rotation has.
    pub fn bits(&self) -> u32 {
        self.bits
    }

    /// The most a rotation can be off after writing and reading, as the angle
    /// of the turn between the two, in radians.
    pub fn max_error(&self) -> f64 {
        // From the lattice's deepest hole; doubled, because a turn by an
        // angle is half that angle on the sphere of quaternions.
        self.step * 5f64.sqrt()
    }

    /// Writes a rotation, given as a quaternion (w, x, y, z) of any length.
    /// `q` and `-q` are the same rotation. `None` if it is zero or not finite.
    pub fn encode(&self, q: [f64; 4]) -> Option<u32> {
        let big = q.iter().fold(0.0f64, |m, c| m.max(c.abs()));
        if !(big > 0.0 && q.iter().all(|c| c.is_finite())) {
            return None;
        }
        let q = q.map(|c| c / big);
        let room = nearest(q);
        let g = rooms()[room];
        let r = mul([g[0], -g[1], -g[2], -g[3]], q);
        // Seen from the middle of the sphere, on the plane that touches it at
        // the middle of the room; then along the sphere. The sign of q cancels.
        let part = 1.0 / r[0];
        let v = [r[1] * part, r[2] * part, r[3] * part];
        let k = arctan_over(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) / self.step;
        let t = v.map(|c| c * k);

        // The lattice is two sets of cubes; take the nearer point.
        let even = t.map(|c| 2.0 * (c / 2.0).round());
        let odd = t.map(|c| 2.0 * ((c - 1.0) / 2.0).round() + 1.0);
        let far = |p: [f64; 3]| (0..3).map(|i| (t[i] - p[i]) * (t[i] - p[i])).sum::<f64>();
        let p = if far(even) <= far(odd) { even } else { odd };
        let p = p.map(|c| c as i32);
        let place = self.place(p).or_else(|| {
            // Rounding at the very edge of a room: one of the points around.
            NEAR.iter()
                .map(|d| [p[0] + d[0], p[1] + d[1], p[2] + d[2]])
                .filter_map(|p| Some((far(p.map(f64::from)), self.place(p)?)))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|x| x.1)
        })?;
        Some(room as u32 * self.places() + place)
    }

    /// Reads a rotation: a quaternion (w, x, y, z) of length 1. `None` for a
    /// number that [`TurnCode::encode`] never writes.
    pub fn decode(&self, written: u32) -> Option<[f64; 4]> {
        let (room, place) = (written / self.places(), written % self.places());
        let g = rooms().get(room as usize)?;
        // The last row that starts at or before the place. Empty rows start
        // where the next one does, so the last of them has it.
        let line = self.before.partition_point(|&n| n <= place) - 1;
        let lanes = self.reach as usize + 1;
        let z = (line / lanes) as i32 - self.reach;
        let y = -self.reach + ((self.reach + z) & 1) + 2 * (line % lanes) as i32;
        let (from, _) = Self::row(self.step, y, z)?;
        let x = from + 2 * (place - self.before[line]) as i32;
        let v = [x, y, z].map(|c| f64::from(c) * self.step);
        let (cos, k) = cos_and_sin_over(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
        Some(mul(*g, [cos, v[0] * k, v[1] * k, v[2] * k]))
    }
}

/// From a lattice point to the fourteen around it.
#[rustfmt::skip]
const NEAR: [[i32; 3]; 14] = [
    [1, 1, 1], [1, 1, -1], [1, -1, 1], [1, -1, -1], [-1, 1, 1], [-1, 1, -1], [-1, -1, 1],
    [-1, -1, -1], [2, 0, 0], [-2, 0, 0], [0, 2, 0], [0, -2, 0], [0, 0, 2], [0, 0, -2],
];

fn mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
        a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
        a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
        a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
    ]
}

/// The finest lattice whose places fit, for 12 to 32 bits. Found by the test
/// `the_steps_are_the_finest_that_fit`.
#[rustfmt::skip]
const STEPS: [f64; 21] = [
    0.1167570272, 0.0940441996, 0.0666024720, 0.0515580390, 0.0386917841, 0.0297855310, 0.0230574560,
    0.0181044651, 0.0141950737, 0.0111435107, 0.0087708205, 0.0069144387, 0.0054621312, 0.0043182877,
    0.0034168719, 0.0027048822, 0.0021426831, 0.0016979475, 0.0013460136, 0.0010673043, 0.0008464463,
];

#[cfg(test)]
mod tests {
    use super::*;

    struct Dice(u64);
    impl Dice {
        fn roll(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0.wrapping_mul(2_685_821_657_736_338_717) >> 11) as f64 / (1u64 << 52) as f64
                - 1.0
        }
        fn turn(&mut self) -> [f64; 4] {
            loop {
                let q = [self.roll(), self.roll(), self.roll(), self.roll()];
                let n: f64 = q.iter().map(|c| c * c).sum();
                if n < 1.0 && n > 1e-3 {
                    return q.map(|c| c / n.sqrt());
                }
            }
        }
    }

    /// The angle of the turn from one to the other.
    fn between(a: [f64; 4], b: [f64; 4]) -> f64 {
        let d = |s: f64| {
            (0..4)
                .map(|i| (a[i] - s * b[i]).powi(2))
                .sum::<f64>()
                .sqrt()
        };
        4.0 * (d(1.0).min(d(-1.0)) / 2.0).asin()
    }

    /// The same dice every time, between -1 and 1.
    fn dice(mut x: u64) -> impl FnMut() -> f64 {
        move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) as f64 / (1u64 << 52) as f64 - 1.0
        }
    }

    #[test]
    fn five_glances_find_the_nearest_of_sixty() {
        let mut next = dice(3);
        for _ in 0..100_000 {
            let q = [0; 4].map(|_| next());
            let near = |g: &[f64; 4]| (0..4).map(|i| g[i] * q[i]).sum::<f64>().abs();
            let best = rooms().iter().map(near).fold(0.0, f64::max);
            assert!(near(&rooms()[nearest(q)]) > best - 1e-14, "{q:?}");
        }
    }

    #[test]
    fn the_polynomials_are_the_functions() {
        for i in 1..=100_000 {
            let t = f64::from(i) * 0.424 / 100_000.0;
            assert!((arctan_over(t * t) - t.atan() / t).abs() < 4e-16, "{t}");
            let n = f64::from(i) * 0.53 / 100_000.0;
            let (cos, sin) = cos_and_sin_over(n * n);
            assert!((cos - n.cos()).abs() < 4e-16, "{n}");
            assert!((sin - n.sin() / n).abs() < 4e-16, "{n}");
        }
        // No point is further from the middle of its own room than that. The
        // coarsest code has the ones that stick out most.
        for bits in MIN_BITS..=16 {
            let code = TurnCode::new(bits).unwrap();
            let widest = (0..1u32 << bits)
                .filter_map(|n| Some((n / code.places(), code.decode(n)?)))
                .map(|(room, q)| {
                    let g = rooms()[room as usize];
                    (0..4).map(|i| g[i] * q[i]).sum::<f64>().min(1.0).acos()
                })
                .fold(0.0, f64::max);
            assert!(widest < 0.53, "{bits} bits: {widest}");
        }
    }

    #[test]
    #[ignore = "prints the table of steps; run it in release mode"]
    fn the_steps_are_the_finest_that_fit() {
        for bits in MIN_BITS..=MAX_BITS {
            let room = (1u64 << bits) / 60;
            let guess = (0.172 / 4.0 / room as f64).cbrt();
            let (mut lo, mut hi) = (guess * 0.9, guess * 2.0);
            while (hi - lo) / hi > 1e-9 {
                let mid = (lo + hi) / 2.0;
                if u64::from(TurnCode::with_step(bits, mid).places()) <= room {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            println!("STEP {:.10}", (hi * 1e10).ceil() / 1e10);
        }
    }

    #[test]
    fn no_rotation_is_off_by_more_than_promised() {
        for bits in [12, 13, 16, 19, 24, 28] {
            let code = TurnCode::new(bits).unwrap();
            let mut dice = Dice(0x9E37_79B9 + u64::from(bits));
            let mut worst = 0.0f64;
            for _ in 0..200_000 {
                let q = dice.turn();
                let written = code.encode(q).unwrap();
                assert!(u64::from(written) < 1 << bits);
                worst = worst.max(between(q, code.decode(written).unwrap()));
            }
            assert!(
                worst <= code.max_error() * (1.0 + 1e-9),
                "{bits} bits: {worst}"
            );
            assert!(worst > code.max_error() * 0.9);
        }
    }

    #[test]
    fn every_number_is_read_and_written_back_the_same() {
        let code = TurnCode::new(14).unwrap();
        let mut back = 0u32;
        for n in 0..1 << 14 {
            let Some(q) = code.decode(n) else {
                assert!(n >= 60 * code.places());
                continue;
            };
            assert!((q.iter().map(|c| c * c).sum::<f64>() - 1.0).abs() < 1e-12);
            // Places that stick out of a room belong to the room next door.
            let again = code.encode(q).unwrap();
            assert!(between(q, code.decode(again).unwrap()) <= code.max_error() * (1.0 + 1e-9));
            back += u32::from(again == n);
        }
        assert!(back > 60 * code.places() / 2, "{back}");
    }

    #[test]
    fn corners_and_edges_of_rooms() {
        // Halfway between turns, where rounding could leave the room.
        let code = TurnCode::new(20).unwrap();
        for a in rooms() {
            for b in rooms() {
                for s in [1.0, -1.0] {
                    let q = [0, 1, 2, 3].map(|i| a[i] + s * b[i]);
                    if let Some(w) = code.encode(q) {
                        let n = q.iter().map(|c| c * c).sum::<f64>().sqrt();
                        let q = q.map(|c| c / n);
                        assert!(
                            between(q, code.decode(w).unwrap()) <= code.max_error() * (1.0 + 1e-9)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn what_is_not_a_rotation() {
        let code = TurnCode::new(16).unwrap();
        for bad in [
            [0.0; 4],
            [f64::NAN, 0.0, 0.0, 1.0],
            [f64::INFINITY, 0.0, 0.0, 0.0],
        ] {
            assert_eq!(code.encode(bad), None);
        }
        let one = code.encode([1.0, 0.0, 0.0, 0.0]).unwrap();
        assert_eq!(code.decode(one).unwrap(), [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(code.encode([-1e300, 0.0, 0.0, 0.0]), Some(one));
        assert_eq!(code.encode([1e-300, 0.0, 0.0, 0.0]), Some(one));
        assert_eq!(code.decode(u32::MAX), None);
        assert!(TurnCode::new(11).is_none() && TurnCode::new(33).is_none());
    }

    #[test]
    fn the_sixty_turns_combine_for_ever_without_growing() {
        let all = turns();
        let times = |p: [Golden; 4], q: [Golden; 4]| -> [Golden; 4] {
            let m = |i: usize, j: usize| p[i] * q[j];
            [
                m(0, 0) - m(1, 1) - m(2, 2) - m(3, 3),
                m(0, 1) + m(1, 0) + m(2, 3) - m(3, 2),
                m(0, 2) - m(1, 3) + m(2, 0) + m(3, 1),
                m(0, 3) + m(1, 2) - m(2, 1) + m(3, 0),
            ]
            .map(|c| {
                // Twice a turn times twice a turn is four times one.
                assert!(c.a % 2 == 0 && c.b % 2 == 0);
                Golden::new(c.a / 2, c.b / 2)
            })
        };
        let mut q = all[0];
        let mut dice = Dice(7);
        for _ in 0..100_000 {
            q = times(q, all[((dice.roll() + 1.0) * 30.0) as usize % 60]);
        }
        assert!(all.iter().any(|t| *t == q || t.map(|c| -c) == q));
    }
}
