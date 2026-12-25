//! `cargo run --release --example fixed_drift`: floats against whole numbers,
//! the losing rows too. The tables of docs/FIXED.md.

use constraint_theory_core::fixed::{Angle, Fix, Leap};
use constraint_theory_core::PythagoreanManifold;

const STEPS: u32 = 100_000_000;

/// A weight on a spring, by leapfrog, 0.01 a step. The largest error of the
/// energy, and what is left of the start after running all of it backwards.
fn spring<T: Copy>(
    start: [T; 2],
    on: impl Fn(&mut [T; 2]),
    back: impl Fn(&mut [T; 2]),
    see: impl Fn(T) -> f64,
) -> (f64, f64) {
    let energy = |s: &[T; 2]| see(s[0]).powi(2) + see(s[1]).powi(2);
    let (mut s, mut worst) = (start, 0.0f64);
    for i in 0..STEPS {
        on(&mut s);
        if i % 997 == 0 {
            worst = worst.max((energy(&s) - 1.0).abs());
        }
    }
    for _ in 0..STEPS {
        back(&mut s);
    }
    (worst, (see(s[0]) - 1.0).hypot(see(s[1])))
}

macro_rules! float_spring {
    ($t:ty) => {{
        let h: $t = 0.005;
        let go = move |s: &mut [$t; 2], h: $t| {
            s[1] -= h * s[0];
            s[0] += 2.0 * h * s[1];
            s[1] -= h * s[0];
        };
        spring(
            [1.0, 0.0],
            move |s| go(s, h),
            move |s| go(s, -h),
            |x| x as f64,
        )
    }};
}

fn fixed_spring<const P: u32>() -> (f64, f64) {
    let one = Fix::<P>::ratio(1, 1).unwrap();
    let half = Fix::<30>::ratio(1, 200).unwrap();
    let push = |x: &[Fix<P>; 1]| Some([x[0].neg()?]);
    let leap = |s: &[Fix<P>; 2]| Leap::new([s[0]], [s[1]], half).unwrap();
    spring(
        [one, Fix::ZERO],
        |s| {
            let mut l = leap(s);
            l.on(push).unwrap();
            *s = [l.place[0], l.speed[0]];
        },
        |s| {
            let mut l = leap(s);
            l.back(push).unwrap();
            *s = [l.place[0], l.speed[0]];
        },
        Fix::to_f64,
    )
}

/// A direction turned by the same angle 100,000 times. How far the heading is
/// off at the end, in degrees.
fn turning(degrees: f64) -> [f64; 4] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let n = 100_000;
    let manifold = PythagoreanManifold::new(200);
    let step = Angle::turns((degrees * 10.0) as i32, 3600).unwrap();
    let (mut a, mut b, mut c, mut d) = (
        [1.0f64, 0.0],
        [1.0f32, 0.0],
        [1.0f32, 0.0],
        Angle::default(),
    );
    for _ in 0..n {
        a = [a[0] * cos - a[1] * sin, a[0] * sin + a[1] * cos];
        let (s, k) = (sin as f32, cos as f32);
        b = [b[0] * k - b[1] * s, b[0] * s + b[1] * k];
        c = manifold.snap([c[0] * k - c[1] * s, c[0] * s + c[1] * k]).0;
        d = d.turned(Angle::default().to(step));
    }
    let truth = (degrees * f64::from(n)).rem_euclid(360.0);
    let off = |x: f64| {
        let e = (x - truth).rem_euclid(360.0);
        e.min(360.0 - e)
    };
    let heading = |x: f64, y: f64| off(y.atan2(x).to_degrees());
    [
        heading(a[0], a[1]),
        heading(b[0].into(), b[1].into()),
        heading(c[0].into(), c[1].into()),
        off(f64::from(d.raw()) / 4294967296.0 * 360.0),
    ]
}

/// The heading controller of a boat, 50 times a second for ten hours, with
/// wind that pushes one way, waves, and a compass that reads to 0.1 degrees.
/// The boat itself is in f64 in every row. Gives the mean heading error and
/// the root of the mean square around it, in degrees, after the first hour.
fn boat(mut rudder: impl FnMut(f64, f64) -> f64) -> (f64, f64) {
    let mut noise = 0x2545_f491_4f6c_dd1du64;
    let mut dice = || {
        noise ^= noise << 13;
        noise ^= noise >> 7;
        noise ^= noise << 17;
        (noise >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    };
    let (mut heading, mut rate, mut wave) = (0.0f64, 0.0f64, 0.0f64);
    let (mut sum, mut square, mut n) = (0.0, 0.0, 0.0);
    for i in 0..50 * 3600 * 10 {
        let compass = ((heading + 0.2 * dice()) * 10.0).round() / 10.0;
        let gyro = rate + 0.05 * dice();
        let r = rudder(compass, gyro).clamp(-35.0, 35.0);
        wave += (3.0 * dice() - wave) * 0.02;
        rate += (0.2 * r - rate + 0.4 + wave) / 8.0 * 0.02;
        heading += rate * 0.02;
        if i > 50 * 3600 {
            sum += heading;
            square += heading * heading;
            n += 1.0;
        }
    }
    let mean = sum / n;
    (mean, (square / n - mean * mean).sqrt())
}

// Degrees of rudder for each degree off, for each degree a second, and for
// each degree second.
const GAINS: [f64; 3] = [1.5, 6.0, 0.02];

macro_rules! float_pilot {
    ($t:ty) => {{
        let mut sum: $t = 0.0;
        let [p, d, i] = GAINS.map(|g| g as $t);
        move |off: f64, rate: f64| {
            sum = (sum + off as $t * i * 0.02).clamp(-10.0, 10.0);
            f64::from(-(p * off as $t + d * rate as $t + sum))
        }
    }};
}

/// `S` places for the sum of the errors, `P` for everything else.
fn fixed_pilot<const P: u32, const S: u32>() -> impl FnMut(f64, f64) -> f64 {
    let q = |x| Fix::<P>::from_f64(x).unwrap();
    let (p, d, i) = (
        q(GAINS[0]),
        q(GAINS[1]),
        Fix::<30>::from_f64(GAINS[2] * 0.02).unwrap(),
    );
    let end = Fix::<S>::ratio(10, 1).unwrap();
    let mut sum = Fix::<S>::ZERO;
    move |off, rate| {
        let (off, rate) = (q(off), q(rate));
        // Same places for the sum first, then the small gain.
        let more = off.to::<S>().unwrap().clamp_mul(i);
        sum = sum.clamp_add(more).between(end.neg().unwrap(), end);
        let pull = off
            .clamp_mul(p)
            .clamp_add(rate.clamp_mul(d))
            .clamp_add(sum.to().unwrap());
        -pull.to_f64()
    }
}

fn main() {
    println!("A spring, {STEPS} steps of 0.01, then all of them backwards\n");
    println!("{:28} energy off by   from the start at the end", "");
    for (name, (worst, left)) in [
        ("f64", float_spring!(f64)),
        ("f32", float_spring!(f32)),
        ("Fix<30>", fixed_spring::<30>()),
        ("Fix<24>", fixed_spring::<24>()),
        ("Fix<16>", fixed_spring::<16>()),
    ] {
        println!("{name:28} {:9.5}%     {left:e}", worst * 100.0);
    }

    println!("\nA direction turned 100,000 times: degrees off at the end\n");
    println!(
        "{:8} {:>12} {:>12} {:>18} {:>12}",
        "each", "f64", "f32", "f32 and snapping", "Angle"
    );
    for degrees in [0.5, 1.0, 5.0, 7.3] {
        let [a, b, c, d] = turning(degrees);
        println!("{degrees:8} {a:12.1e} {b:12.1e} {c:18.1e} {d:12.1e}");
    }

    println!("\nA boat that holds its heading for ten hours: degrees\n");
    println!("{:44} mean off    around it", "");
    let [f64s, f32s] = [boat(float_pilot!(f64)), boat(float_pilot!(f32))];
    for (name, (mean, around)) in [
        ("f64", f64s),
        ("f32", f32s),
        ("Fix<16>, the sum too", boat(fixed_pilot::<16, 16>())),
        ("Fix<8>, the sum too", boat(fixed_pilot::<8, 8>())),
        ("Fix<8>, the sum in Fix<24>", boat(fixed_pilot::<8, 24>())),
        ("Fix<16>, the sum in Fix<24>", boat(fixed_pilot::<16, 24>())),
    ] {
        println!("{name:44} {mean:8.4}     {around:.4}");
    }
}
