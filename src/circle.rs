//! Finding the nearest lattice point by the angle, not by the plane.
//!
//! Every Pythagorean point sits on the unit circle, so a search for the
//! nearest one is a search along a line. [`CircleIndex`] keeps the points of a
//! lattice in angle order with a table of where each small arc begins, so a
//! lookup goes straight to the right place. [`snap_exact`] needs no lattice at
//! all: a point is a fraction `n / m`, and the fractions around a number can
//! be found by a short walk.

/// How far round the circle a point is: 0 to 4, increasing with the angle.
///
/// Only `+ - * /` on numbers converted from `f32`, so every machine agrees.
fn turn([x, y]: [f32; 2]) -> f64 {
    let (x, y) = (f64::from(x), f64::from(y));
    let r = y / (x.abs() + y.abs());
    match (x >= 0.0, y >= 0.0) {
        (true, true) => r,
        (true, false) => 4.0 + r,
        _ => 2.0 - r,
    }
}

fn dist_sq(a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
    dx * dx + dy * dy
}

/// The points of a lattice in order round the circle.
#[derive(Clone)]
pub(crate) struct CircleIndex {
    /// Each point with its place in the original list.
    points: Vec<([f32; 2], u32)>,
    /// `points[starts[k]]` is the first point of arc `k` or later.
    starts: Vec<u32>,
}

impl CircleIndex {
    /// Index points of (nearly) unit length.
    pub(crate) fn build(states: &[[f32; 2]]) -> Self {
        assert!(
            u32::try_from(states.len()).is_ok(),
            "too many lattice points"
        );
        // One arc per point on average. Count, then place, then tidy each arc.
        let arcs = states.len().max(1);
        let mut starts = vec![0u32; arcs + 1];
        for &state in states {
            starts[arc(state, arcs) + 1] += 1;
        }
        for k in 0..arcs {
            starts[k + 1] += starts[k];
        }
        let mut next = starts.clone();
        let mut points = vec![([0.0; 2], 0); states.len()];
        for (i, &state) in states.iter().enumerate() {
            let slot = &mut next[arc(state, arcs)];
            points[*slot as usize] = (state, i as u32);
            *slot += 1;
        }
        for k in 0..arcs {
            points[starts[k] as usize..starts[k + 1] as usize]
                .sort_unstable_by(|a, b| turn(a.0).total_cmp(&turn(b.0)).then(a.1.cmp(&b.1)));
        }
        Self { points, starts }
    }

    /// The nearest point to a unit vector, by `f32` squared distance. Equally
    /// near points are settled in favour of the lowest original index, as a
    /// scan of the whole list would.
    pub(crate) fn nearest(&self, query: [f32; 2]) -> Option<[f32; 2]> {
        let count = self.points.len();
        if count == 0 {
            return None;
        }
        let start = self.starts[arc(query, count)] as usize;
        let mut best = ([0.0; 2], u32::MAX);
        let mut best_dist = f32::MAX;
        // Look at one point. False when it, and so everything beyond it, is
        // out of reach. Rounding to `f32` moves a point by less than 1e-7,
        // which can reverse two that are almost as near as each other; the
        // margin keeps going past those.
        let mut look = |i: usize| {
            let (point, index) = self.points[i % count];
            let dist = dist_sq(point, query);
            if dist < best_dist || (dist == best_dist && index < best.1) {
                best_dist = dist;
                best = (point, index);
            }
            dist <= best_dist * 1.00001 + 1e-12
        };
        for step in 0..count {
            if !look(start + step) {
                break;
            }
        }
        for step in 1..=count {
            if !look(start + count - step) {
                break;
            }
        }
        Some(best.0)
    }
}

/// Which of `arcs` equal shares of [`turn`] a point falls in.
fn arc(point: [f32; 2], arcs: usize) -> usize {
    ((turn(point) * 0.25 * arcs as f64) as usize).min(arcs - 1)
}

/// A whole-number point on a circle: `a² + b² = c²`, exactly.
///
/// `a` and `b` carry the signs of the direction, and `c` is positive. The
/// unit vector is `(a / c, b / c)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ExactTriple {
    /// Horizontal leg.
    pub a: i64,
    /// Vertical leg.
    pub b: i64,
    /// Hypotenuse.
    pub c: i64,
}

impl ExactTriple {
    /// The nearest `f64` vector.
    pub fn to_vector(self) -> [f64; 2] {
        [self.a as f64 / self.c as f64, self.b as f64 / self.c as f64]
    }
}

/// The nearest Pythagorean point to a direction, as whole numbers, without
/// building a lattice.
///
/// It searches the same points as
/// [`PythagoreanManifold::new(density)`](crate::manifold::PythagoreanManifold::new),
/// in time that grows with the logarithm of `density` and no memory, so a
/// density of a million is as easy as a hundred. Answers can differ from
/// [`PythagoreanManifold::snap`](crate::manifold::PythagoreanManifold::snap)
/// where two points are nearly as close as each other, because this works in
/// `f64`. All machines agree on them: only `+ - * /`, `sqrt` and whole
/// numbers are used. Past a density of about ten million, points are closer
/// together than an `f64` angle can tell apart, and the answer is then as near
/// as `f64` can judge. Densities above 2^31 count as 2^31.
///
/// Returns `None` for zero, NaN and infinite input.
///
/// # How it works
///
/// Euclid's formula turns a fraction `n / m` into the point at twice the angle
/// whose tangent is `n / m`. So the nearest point comes from the nearest
/// fraction with a denominator below `density`, among those where one of `n`
/// and `m` is even. A walk down the Stern-Brocot tree finds the two fractions
/// around a number. Neighbours there never both have two odd parts, so if one
/// does, the next one along will do. The points with their legs exchanged are
/// the same search for the complement of the angle.
///
/// ```
/// use constraint_theory_core::snap_exact;
///
/// let p = snap_exact([0.59, 0.81], 5).unwrap();
/// assert_eq!((p.a, p.b, p.c), (3, 4, 5));
/// let fine = snap_exact([0.59, 0.81], 1_000_000).unwrap();
/// assert_eq!(
///     i128::from(fine.a).pow(2) + i128::from(fine.b).pow(2),
///     i128::from(fine.c).pow(2),
/// );
/// ```
pub fn snap_exact(vector: [f64; 2], density: u32) -> Option<ExactTriple> {
    let [vx, vy] = vector;
    let largest = vx.abs().max(vy.abs());
    if !vx.is_finite() || !vy.is_finite() || largest == 0.0 {
        return None;
    }
    let (x, y) = (vx.abs() / largest, vy.abs() / largest);
    let norm = (x * x + y * y).sqrt();
    let (x, y) = (x / norm, y / norm);

    let mut best = (1, 0, 1);
    let mut best_sine = y;
    // Tangents of half the angle, from the x axis and from the y axis.
    for (tangent, swap) in [(y / (1.0 + x), false), (x / (1.0 + y), true)] {
        for (n, m) in around(tangent, density).into_iter().flatten() {
            let (across, up, c) = (m * m - n * n, 2 * m * n, m * m + n * n);
            let (a, b) = if swap { (up, across) } else { (across, up) };
            // The sine of the angle between them. A cosine is too flat here.
            let sine = (a as f64 / c as f64 * y - b as f64 / c as f64 * x).abs();
            if sine < best_sine {
                best_sine = sine;
                best = (a, b, c);
            }
        }
    }
    let (a, b, c) = best;
    let sign = |v: f64, leg: i64| if v < 0.0 { -leg } else { leg };
    Some(ExactTriple {
        a: sign(vx, a),
        b: sign(vy, b),
        c,
    })
}

/// The fractions `n / m` next to `t` below and above, with `0 <= n < m`,
/// `m < density`, and not both odd.
fn around(t: f64, density: u32) -> [Option<(i64, i64)>; 2] {
    // `t` as a whole number of 2^60ths, so every comparison is exact.
    const ONE: i128 = 1 << 60;
    let t = ((t * ONE as f64) as i128).clamp(0, ONE - 1);
    // Past 2^31 the hypotenuse would not fit an `i64`.
    let limit = i128::from(density.clamp(2, 1 << 31)) - 1;

    // low <= t < high, always neighbours: low.1 * high.0 - low.0 * high.1 == 1.
    let (mut low, mut high) = ((0i128, 1i128), (1i128, 1i128));
    while low.1 + high.1 <= limit {
        let below = t * low.1 - low.0 * ONE;
        let above = high.0 * ONE - t * high.1;
        let k = (below / above).min((limit - low.1) / high.1);
        low = (low.0 + k * high.0, low.1 + k * high.1);
        if low.1 + high.1 > limit {
            break;
        }
        let below = t * low.1 - low.0 * ONE;
        let most = (limit - high.1) / low.1;
        let k = if below == 0 {
            most
        } else {
            ((above - 1) / below).min(most)
        };
        high = (high.0 + k * low.0, high.1 + k * low.1);
    }

    let odd = |(n, m): (i128, i128)| n % 2 != 0 && m % 2 != 0;
    let beyond = |near: (i128, i128), other: (i128, i128)| {
        let k = (limit + other.1) / near.1;
        (k * near.0 - other.0, k * near.1 - other.1)
    };
    let below = if odd(low) { beyond(low, high) } else { low };
    let above = if odd(high) { beyond(high, low) } else { high };
    [below, above].map(|(n, m)| (0 <= n && n < m).then_some((n as i64, m as i64)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifold::PythagoreanManifold;
    use rand::{rngs::StdRng, Rng, SeedableRng};

    /// The definition: look at every point, keep the first of the nearest.
    fn scan(states: &[[f32; 2]], query: [f32; 2]) -> [f32; 2] {
        let mut best = (f32::MAX, [0.0; 2]);
        for &state in states {
            let dist = dist_sq(state, query);
            if dist < best.0 {
                best = (dist, state);
            }
        }
        best.1
    }

    fn unit(angle: f64) -> [f32; 2] {
        crate::manifold::normalize([angle.cos() as f32, angle.sin() as f32]).unwrap()
    }

    #[test]
    fn the_index_finds_what_a_full_scan_finds() {
        let mut rng = StdRng::seed_from_u64(7);
        for density in [1, 2, 3, 5, 20, 60, 150, 400] {
            let manifold = PythagoreanManifold::new(density);
            let states = manifold.states();
            let index = CircleIndex::build(states);
            let mut queries: Vec<[f32; 2]> = (0..300)
                .map(|_| unit(rng.gen_range(0.0..std::f64::consts::TAU)))
                .collect();
            // The hard ones: on a point, and halfway between two.
            for _ in 0..300 {
                let i = rng.gen_range(0..index.points.len());
                let (p, q) = (
                    index.points[i].0,
                    index.points[(i + 1) % index.points.len()].0,
                );
                queries.push(p);
                if let Ok(half) = crate::manifold::normalize([p[0] + q[0], p[1] + q[1]]) {
                    queries.push(half);
                }
            }
            for query in queries {
                assert_eq!(
                    index.nearest(query),
                    Some(scan(states, query)),
                    "density {density}, {query:?}"
                );
            }
        }
        assert_eq!(CircleIndex::build(&[]).nearest([1.0, 0.0]), None);
    }

    #[test]
    fn snap_returns_the_bits_of_the_full_simd_search() {
        let mut rng = StdRng::seed_from_u64(3);
        let mut vectors: Vec<[f32; 2]> = (0..3000)
            .map(|_| [rng.gen_range(-9.0f32..9.0), rng.gen_range(-9.0f32..9.0)])
            .collect();
        vectors.extend([[0.0, 0.0], [f32::NAN, 1.0], [f32::MAX, 1.0], [-0.0, -1.0]]);
        let manifold = PythagoreanManifold::new(120);
        let mut full = vec![([0.0; 2], 0.0f32); vectors.len()];
        crate::simd::snap_batch_simd(manifold.states(), &vectors, &mut full);
        let bits = |(p, noise): ([f32; 2], f32)| [p[0], p[1], noise].map(f32::to_bits);
        for (vector, want) in vectors.iter().zip(full) {
            assert_eq!(bits(manifold.snap(*vector)), bits(want), "{vector:?}");
        }
    }

    #[test]
    fn exact_snapping_finds_the_nearest_of_all_the_triples() {
        let mut rng = StdRng::seed_from_u64(11);
        for density in [0u32, 1, 2, 3, 4, 5, 6, 7, 12, 31, 90] {
            // Every triple the manifold has, in whole numbers.
            let mut all = vec![(1i64, 0i64, 1i64), (0, 1, 1)];
            for m in 2..i64::from(density) {
                for n in (1..m).filter(|n| (m - n) % 2 == 1) {
                    let (a, b, c) = (m * m - n * n, 2 * m * n, m * m + n * n);
                    all.extend([(a, b, c), (b, a, c)]);
                }
            }
            for _ in 0..2000 {
                let angle = rng.gen_range(0.0..std::f64::consts::TAU);
                let (y, x) = angle.sin_cos();
                let sine = |a: i64, b: i64, c: i64| {
                    (a as f64 / c as f64 * y.abs() - b as f64 / c as f64 * x.abs()).abs()
                };
                let nearest = all
                    .iter()
                    .map(|&(a, b, c)| sine(a, b, c))
                    .fold(f64::MAX, f64::min);
                let p = snap_exact([x * 3.7, y * 3.7], density).unwrap();
                assert_eq!(p.a * p.a + p.b * p.b, p.c * p.c);
                assert!(p.a as f64 * x >= 0.0 && p.b as f64 * y >= 0.0);
                let got = sine(p.a.abs(), p.b.abs(), p.c);
                assert!(
                    got <= nearest + 1e-15,
                    "density {density}, angle {angle}: {got} > {nearest}"
                );
                assert!(
                    all.iter()
                        .any(|t| t.0 * p.c == p.a.abs() * t.2 && t.1 * p.c == p.b.abs() * t.2),
                    "density {density}: {p:?} is not in the lattice"
                );
            }
        }
    }

    #[test]
    fn exact_snapping_at_the_edges() {
        for bad in [[0.0, 0.0], [f64::NAN, 1.0], [1.0, f64::INFINITY]] {
            assert_eq!(snap_exact(bad, 100), None);
        }
        let triple = |v, d| snap_exact(v, d).map(|p| (p.a, p.b, p.c)).unwrap();
        assert_eq!(triple([-3.0, 0.0], 100), (-1, 0, 1));
        assert_eq!(triple([0.0, 1e300], 100), (0, 1, 1));
        assert_eq!(triple([-3e-300, -4e-300], 100), (-3, -4, 5));
        // As fine as it goes: still a true triangle, and very near.
        let (a, b, c) = triple([1.0, 2.0f64.sqrt()], u32::MAX);
        let wide = |v: i64| i128::from(v) * i128::from(v);
        assert_eq!(wide(a) + wide(b), wide(c));
        assert!((b as f64 / a as f64 - 2.0f64.sqrt()).abs() < 1e-15);
    }
}
