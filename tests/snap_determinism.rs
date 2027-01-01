//! What the snap promises: the nearest lattice point, the same bits from every
//! path, and no dependence on the platform's maths library.

use constraint_theory_core::PythagoreanManifold;

/// xorshift: deterministic, so a failure names inputs that reproduce it.
fn inputs(n: usize) -> Vec<[f32; 2]> {
    let mut x = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % 2_000_001) as f32 / 1_000_000.0 - 1.0
    };
    (0..n).map(|_| [next(), next()]).collect()
}

/// Inputs that take the special branches.
fn awkward() -> Vec<[f32; 2]> {
    [
        [0.0, 0.0],
        [-0.0, 0.0],
        [1e-30, 1e-30],
        [1e30, 1e30],
        [f32::MAX, -f32::MAX],
        [f32::NAN, 1.0],
        [1.0, f32::INFINITY],
        [-1.0, -0.0],
    ]
    .iter()
    // repeat_n() is Rust 1.82; this crate declares a lower MSRV, so the
    // repetition is written with a range map instead
    .flat_map(|&v| (0..9).map(move |_| v))
    .collect()
}

fn bits(r: ([f32; 2], f32)) -> [u32; 3] {
    [r.0[0].to_bits(), r.0[1].to_bits(), r.1.to_bits()]
}

#[test]
fn every_lattice_point_snaps_to_itself() {
    for density in [3, 50, 200] {
        let m = PythagoreanManifold::new(density);
        let missed = m.states().iter().filter(|&&p| m.snap(p).0 != p).count();
        assert_eq!(missed, 0, "density {density}: {missed} points unreachable");
    }
}

#[test]
fn lattice_has_all_eight_reflections() {
    let m = PythagoreanManifold::new(50);
    let has = |x: f32, y: f32| m.states().iter().any(|p| p[0] == x && p[1] == y);
    for &[x, y] in m.states() {
        for (a, b) in [(x, y), (y, x)] {
            for (p, q) in [(a, b), (-a, b), (a, -b), (-a, -b)] {
                assert!(has(p, q), "({x}, {y}) is there but ({p}, {q}) is not");
            }
        }
    }
}

#[test]
fn snap_matches_a_linear_search() {
    let m = PythagoreanManifold::new(100);
    for v in inputs(3000) {
        let norm = (v[0] * v[0] + v[1] * v[1]).sqrt();
        let n = [v[0] / norm, v[1] / norm];
        // `min_by` keeps the first of equal minima: the lowest index.
        let dist = |p: &[f32; 2]| (p[0] - n[0]) * (p[0] - n[0]) + (p[1] - n[1]) * (p[1] - n[1]);
        let want = m
            .states()
            .iter()
            .min_by(|a, b| dist(a).total_cmp(&dist(b)))
            .unwrap();
        assert_eq!(m.snap(v).0, *want, "input {v:?}");
    }
}

#[test]
fn simd_batch_is_bit_identical_to_scalar() {
    let m = PythagoreanManifold::new(100);
    let mut all = inputs(4003);
    all.extend(awkward());
    for (v, got) in all.iter().zip(m.snap_batch_simd(&all)) {
        assert_eq!(bits(got), bits(m.snap(*v)), "input {v:?}");
    }
}

#[test]
fn huge_inputs_keep_their_direction() {
    let m = PythagoreanManifold::new(100);
    assert_eq!(m.snap([3e30, 4e30]).0, [0.6, 0.8]);
    assert_eq!(m.snap([-f32::MAX, 0.0]).0, [-1.0, 0.0]);
}

#[test]
fn max_angular_error_is_a_real_bound() {
    for density in [1, 2, 3, 4, 7, 50, 200] {
        let m = PythagoreanManifold::new(density);
        // Measured with the test machine's libm, which is fine for a bound.
        let mut angles: Vec<f64> = m
            .states()
            .iter()
            .map(|p| (p[1] as f64).atan2(p[0] as f64))
            .collect();
        angles.sort_by(f64::total_cmp);
        let wrap = angles[0] + std::f64::consts::TAU - angles[angles.len() - 1];
        let gap = angles.windows(2).map(|w| w[1] - w[0]).fold(wrap, f64::max);
        let bound = m.max_angular_error() as f64;
        assert!(
            bound >= gap / 2.0 - 1e-6 && bound <= gap / 2.0 * 1.01 + 1e-6,
            "density {density}: bound {bound}, half the widest gap {}",
            gap / 2.0
        );
    }
}

/// The same bits on every machine that runs this test, or it fails there.
#[test]
fn snapped_bits_match_the_recorded_fingerprint() {
    let m = PythagoreanManifold::new(200);
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for v in inputs(2000) {
        for word in bits(m.snap(v)) {
            hash = (hash ^ u64::from(word)).wrapping_mul(0x100_0000_01b3);
        }
    }
    assert_eq!(hash, 0x255b_cfcb_684c_b688, "fingerprint is {hash:#x}");
}
