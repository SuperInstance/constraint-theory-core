//! `src/fixed` against the table that Python made, against the truth, and
//! against itself run backwards.

use constraint_theory_core::fixed::{Angle, Fix, Leap, Ledger, Open};
use constraint_theory_core::snap_exact;

fn dice(mut x: u64) -> impl FnMut() -> u64 {
    move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x.wrapping_mul(2_685_821_657_736_338_717)
    }
}

/// Calls `$body` with `F` (and `G`) as the constants that a row asks for.
macro_rules! places {
    ($f:expr, $F:ident, $body:expr) => {
        match $f {
            0 => {
                const $F: u32 = 0;
                $body
            }
            8 => {
                const $F: u32 = 8;
                $body
            }
            16 => {
                const $F: u32 = 16;
                $body
            }
            24 => {
                const $F: u32 = 24;
                $body
            }
            30 => {
                const $F: u32 = 30;
                $body
            }
            31 => {
                const $F: u32 = 31;
                $body
            }
            other => panic!("{other} places"),
        }
    };
}

#[test]
fn every_row_of_the_table() {
    let mut rows = 0;
    for line in include_str!("data/fixed.csv").lines().skip(1) {
        let part: Vec<&str> = line.split(',').collect();
        let n = |i: usize| part[i].parse::<i32>().unwrap();
        let (a, b) = (n(3), n(4));
        let got: Option<i32> = places!(
            n(1),
            F,
            places!(n(2), G, {
                let (x, same, y) = (
                    Fix::<F>::from_raw(a),
                    Fix::<F>::from_raw(b),
                    Fix::<G>::from_raw(b),
                );
                let angle = Angle::from_raw(a as u32).cos_sin();
                match part[0] {
                    "ratio" => Fix::<F>::ratio(a, b).map(Fix::raw),
                    "add" => x.add(same).map(Fix::raw),
                    "sub" => x.sub(same).map(Fix::raw),
                    "mul" => x.mul(y).map(Fix::raw),
                    "div" => x.div(y).map(Fix::raw),
                    "clamp_add" => Some(x.clamp_add(same).raw()),
                    "clamp_sub" => Some(x.clamp_sub(same).raw()),
                    "clamp_mul" => Some(x.clamp_mul(y).raw()),
                    "sqrt" => x.sqrt().map(Fix::raw),
                    "to" => x.to::<G>().map(Fix::raw),
                    "cos" => Some(angle.0.raw()),
                    "sin" => Some(angle.1.raw()),
                    other => panic!("no such rule: {other}"),
                }
            })
        );
        assert_eq!(got, part[5].parse().ok(), "{line}");
        rows += 1;
    }
    assert_eq!(rows, 4800);
}

#[test]
fn rounding_has_no_lean() {
    let mut next = dice(1);
    for _ in 0..200_000 {
        let (a, b) = (
            next() as i32 >> (next() % 31),
            next() as i32 >> (next() % 31),
        );
        let (x, y) = (Fix::<16>::from_raw(a), Fix::<20>::from_raw(b));
        let Some(minus) = x.neg() else { continue };
        let turned = |v: Option<Fix<16>>| v.and_then(Fix::neg);
        // At the very end of the range there is one number more below than above.
        for (one, other) in [(x.mul(y), minus.mul(y)), (x.div(y), minus.div(y))] {
            if one.is_some() && other.is_some() {
                assert_eq!(turned(one), other, "{a} {b}");
            }
        }
    }
}

#[test]
fn a_dot_product_is_rounded_once() {
    let third = Fix::<16>::ratio(1, 3).unwrap();
    let small = Fix::<16>::from_raw(1);
    let half = Fix::<16>::ratio(1, 2).unwrap();
    // Four halves of the last place: one by one they vanish, together they do not.
    assert_eq!(small.mul(half).unwrap(), Fix::ZERO);
    assert_eq!(Fix::dot(&[small; 4], &[half; 4]).unwrap().raw(), 2);
    // Too large on the way, and all right in the end.
    let big = Fix::<16>::from_raw(i32::MAX);
    let one = Fix::<16>::ratio(1, 1).unwrap();
    let minus = one.neg().unwrap();
    assert_eq!(
        Fix::dot(&[big, big, big, third], &[one, one, minus, one]),
        None
    );
    assert_eq!(
        Fix::dot(
            &[big, big, big, big],
            &[big, big, big.neg().unwrap(), big.neg().unwrap()]
        ),
        Some(Fix::ZERO)
    );
    assert_eq!(
        Fix::dot(&[big, big, third], &[one, minus, one]),
        Some(third)
    );
}

#[test]
fn floats_through_the_door() {
    let mut next = dice(4);
    for _ in 0..200_000 {
        let raw = next() as i32;
        let x = Fix::<16>::from_raw(raw);
        assert_eq!(Fix::<16>::from_f64(x.to_f64()), Some(x));
        // Something between two numbers goes to the nearest, half way to the even one.
        for part in [0.25, 0.5, 0.75, -0.25, -0.5, -0.75] {
            let y = (f64::from(raw >> 1) + part) / 65536.0;
            let want = (f64::from(raw >> 1) + part).round_ties_even() as i32;
            assert_eq!(
                Fix::<16>::from_f64(y).map(Fix::raw),
                Some(want),
                "{raw} {part}"
            );
        }
    }
    for bad in [
        f64::NAN,
        f64::INFINITY,
        -f64::INFINITY,
        32768.0,
        -32769.0,
        1e300,
    ] {
        assert_eq!(Fix::<16>::from_f64(bad), None, "{bad}");
    }
    assert_eq!(Fix::<16>::from_f64(-32768.0), Some(Fix::MIN));
    assert_eq!(Fix::<0>::from_f64(2147483647.5), None);
    assert_eq!(Fix::<0>::from_f64(2147483647.49), Some(Fix::MAX));
}

#[test]
fn angles() {
    let degree = |n| Angle::turns(n, 360).unwrap();
    // The shorter way round, over north too.
    let way = degree(350).to(degree(10));
    assert!((way.to_f64() * 180.0 - 20.0).abs() < 1e-6);
    assert_eq!(degree(350).turned(way), degree(10));
    assert_eq!(degree(-90), degree(270));
    assert_eq!(Angle::turns(1, 0), None);
    assert_eq!(degree(0).to(degree(180)), Fix::MIN);
    // Quarter turns are exact.
    let one = Fix::<30>::ratio(1, 1).unwrap();
    let minus = one.neg().unwrap();
    let (x, y): (Vec<_>, Vec<_>) = [0, 90, 180, 270]
        .map(|d| degree(d).cos_sin())
        .into_iter()
        .unzip();
    assert_eq!(x, [one, Fix::ZERO, minus, Fix::ZERO]);
    assert_eq!(y, [Fix::ZERO, one, Fix::ZERO, minus]);
    let mut next = dice(9);
    for _ in 0..300_000 {
        let raw = next() as u32;
        let (c, s) = Angle::from_raw(raw).cos_sin();
        let (sin, cos) = (f64::from(raw) / 4294967296.0 * std::f64::consts::TAU).sin_cos();
        // All 2^32 angles have been tried once: the worst is off by 0.8104.
        let off = 0.82 / (1u64 << 30) as f64;
        assert!(
            (c.to_f64() - cos).abs() < off && (s.to_f64() - sin).abs() < off,
            "{raw}"
        );
    }
}

#[test]
fn backwards_to_the_exact_start() {
    // Two weights on springs, with a spring between them that is not linear.
    let stiff = Fix::<30>::ratio(3, 4).unwrap();
    let push = |x: &[Fix<16>; 2]| {
        let d = x[1].sub(x[0])?;
        let pull = d.mul(d)?.mul(d)?.mul(stiff)?;
        Some([pull.sub(x[0])?, Fix::ZERO.sub(pull)?.sub(x[1])?])
    };
    let place = [Fix::ratio(3, 2).unwrap(), Fix::ratio(-1, 3).unwrap()];
    let start = Leap::new(place, [Fix::ZERO; 2], Fix::<30>::ratio(1, 200).unwrap()).unwrap();
    let mut s = start;
    for _ in 0..200_000 {
        s.on(push).unwrap();
    }
    assert_ne!(s, start);
    for _ in 0..200_000 {
        s.back(push).unwrap();
    }
    assert_eq!(s, start);
    // What does not fit changes nothing.
    let mut far = Leap::new(
        [Fix::<16>::MAX; 1],
        [Fix::MAX; 1],
        Fix::<30>::ratio(1, 2).unwrap(),
    )
    .unwrap();
    let before = far;
    assert_eq!(far.on(|_| Some([Fix::MAX])), None);
    assert_eq!(far, before);
}

/// The rotation of a triple times another, in whole numbers.
fn times(a: (i128, i128, i128), b: (i128, i128, i128)) -> (i128, i128, i128) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0, a.2 * b.2)
}

#[test]
fn the_ledger_against_long_arithmetic() {
    let mut next = dice(12);
    let (mut shut, mut ajar) = (0, 0);
    for _ in 0..40_000 {
        // A few small triples, so that chains close by themselves now and then.
        let mut ledger = Ledger::<8>::new();
        let mut z = (1i128, 0, 1);
        for _ in 0..1 + next() % 7 {
            let (a, b, c) = [
                (3, 4, 5),
                (5, 12, 13),
                (4, 3, 5),
                (0, 1, 1),
                (15, 8, 17),
                (6, 8, 10),
            ][next() as usize % 6];
            let sign = |n: i64, bit: u64| if bit == 0 { n } else { -n };
            let (a, b) = (sign(a, next() >> 9 & 1), sign(b, next() >> 9 & 1));
            ledger.turn(a, b, c).unwrap();
            z = times(z, (a.into(), b.into(), c.into()));
        }
        let closed = z.1 == 0 && z.0 == z.2;
        assert_eq!(ledger.closed(), closed);
        if closed {
            shut += 1
        } else {
            ajar += 1
        }
    }
    assert!(shut > 500 && ajar > 500, "{shut} {ajar}");
}

#[test]
fn a_long_chain_out_and_back_in_another_order() {
    let mut next = dice(77);
    let mut turns = vec![];
    for _ in 0..2000 {
        let angle = next() as f64;
        let t = snap_exact([angle.cos(), angle.sin()], 12).unwrap();
        turns.push((t.a, t.b, t.c));
    }
    let mut ledger = Ledger::<64>::new();
    for &(a, b, c) in &turns {
        ledger.turn(a, b, c).unwrap();
    }
    // Shuffled.
    for i in (1..turns.len()).rev() {
        turns.swap(i, next() as usize % (i + 1));
    }
    let last = turns.pop().unwrap();
    for &(a, b, c) in &turns {
        assert!(!ledger.closed());
        ledger.back(a, b, c).unwrap();
    }
    assert!(!ledger.closed());
    ledger.back(last.0, last.1, last.2).unwrap();
    assert!(ledger.closed());
}

#[test]
fn what_the_ledger_refuses() {
    let mut l = Ledger::<1>::new();
    assert_eq!(l.turn(3, 4, 6), Err(Open::NotATriple));
    assert_eq!(l.turn(0, 0, 0), Err(Open::NotATriple));
    assert_eq!(l.turn(-3, 4, -5), Err(Open::NotATriple));
    assert_eq!(l.turn(i64::MIN, i64::MAX, 5), Err(Open::NotATriple));
    l.turn(3, 4, 5).unwrap();
    // 65 is 5 times 13. One of the two ways round undoes the 5, so that there is
    // room for the 13. The other does not fit, and leaves everything as it was.
    assert_eq!(l.clone().turn(63, 16, 65), Ok(()));
    assert_eq!(l.turn(63, -16, 65), Err(Open::Full));
    assert_eq!(l.open(), 1);
    l.back(3, 4, 5).unwrap();
    assert!(l.closed());
    // The largest prime that is allowed and leaves 1 when divided by 4.
    let p = 2_147_483_629i64;
    let y = (1..)
        .find(|y| ((p - y * y) as f64).sqrt().fract() == 0.0)
        .unwrap();
    let x = ((p - y * y) as f64).sqrt() as i64;
    assert_eq!(x * x + y * y, p);
    l.turn(x * x - y * y, 2 * x * y, p).unwrap();
    assert!(!l.closed());
    l.turn(x * x - y * y, -2 * x * y, p).unwrap();
    assert!(l.closed());
}

/// A million steps of a boat that holds its heading in a noisy sea, in whole
/// numbers from end to end. `c/heading.c` does the same.
#[test]
fn a_million_steps_have_one_checksum() {
    assert_eq!(heading(1_000_000), 0xb48e_99d0_70ff_c723);
}

fn heading(steps: u32) -> u64 {
    let q = |n, d| Fix::<30>::ratio(n, d).unwrap();
    let mut angle = Angle::turns(1, 8).unwrap();
    let (mut rate, mut sum) = (Fix::<30>::ZERO, Fix::<30>::ZERO);
    let limit = q(1, 5);
    let low = limit.neg().unwrap();
    let (mut noise, mut hash) = (1u32, 0u64);
    for _ in 0..steps {
        noise ^= noise << 13;
        noise ^= noise >> 17;
        noise ^= noise << 5;
        // Heading and rate in half turns; 50 steps a second.
        let off = angle.to(Angle::from_raw(0)).to::<30>().unwrap();
        sum = sum.clamp_add(off.clamp_mul(q(1, 2000))).between(low, limit);
        let wish = off
            .clamp_mul(q(3, 2))
            .clamp_add(sum)
            .clamp_sub(rate.clamp_mul(q(3, 2)));
        let rudder = wish.between(low, limit);
        let sea = Fix::<30>::from_raw(noise as i32 >> 12);
        let pull = rudder.clamp_mul(q(1, 5)).clamp_sub(rate.clamp_mul(q(1, 8)));
        rate = rate.clamp_add(pull.clamp_mul(q(1, 50))).clamp_add(sea);
        angle = angle.turned(rate.clamp_mul(q(1, 50)));
        let (c, s) = angle.cos_sin();
        for x in [
            angle.raw(),
            rudder.raw() as u32,
            c.raw() as u32,
            s.raw() as u32,
        ] {
            hash = (hash ^ u64::from(x)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            hash ^= hash >> 29;
        }
    }
    hash
}
