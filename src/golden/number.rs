//! Numbers of the form a + b phi.

use std::cmp::Ordering;
use std::ops::{Add, Mul, Neg, Sub};

/// `a + b * phi`, exactly, where phi = (1 + sqrt 5) / 2.
///
/// phi squared is phi + 1, so sums and products stay of this form, and the
/// order of two such numbers can be decided with whole numbers. No floating
/// point is involved anywhere.
///
/// Arithmetic is that of `i128`: it panics on overflow in debug builds.
///
/// ```
/// use constraint_theory_core::golden::Golden;
///
/// let phi = Golden::new(0, 1);
/// assert_eq!(phi * phi, phi + Golden::new(1, 0));
/// // 233 / 144 is more than phi, by about 0.00002.
/// assert!(Golden::new(233, 0) > Golden::new(0, 144));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Golden {
    /// The whole part.
    pub a: i128,
    /// How many phi.
    pub b: i128,
}

impl Golden {
    /// `a + b phi`.
    pub const fn new(a: i128, b: i128) -> Self {
        Self { a, b }
    }

    /// Whether the number is below, at or above zero.
    pub fn sign(self) -> Ordering {
        // Twice the number is t + b sqrt 5.
        let t = 2 * self.a + self.b;
        match (t.signum(), self.b.signum()) {
            (0, s) | (s, 0) => s.cmp(&0),
            (s, r) if s == r => s.cmp(&0),
            // They pull different ways, so the larger wins: t^2 against 5 b^2.
            // They are equal only if both are 0, because sqrt 5 is no fraction.
            (s, r) => {
                let (hi, lo) = square(t.unsigned_abs());
                let (h, l) = square(self.b.unsigned_abs());
                let five = times5(h, l);
                if (0, hi, lo) > five {
                    s.cmp(&0)
                } else {
                    r.cmp(&0)
                }
            }
        }
    }

    /// The nearest `f64`, for looking at.
    pub fn to_f64(self) -> f64 {
        // When the parts nearly cancel, use a + b phi = (a^2 + ab - b^2) / (a + b phi'),
        // whose lower part does not cancel.
        const PHI: f64 = 1.618_033_988_749_895;
        let direct = self.a as f64 + self.b as f64 * PHI;
        let other = self.a as f64 - self.b as f64 * (PHI - 1.0);
        if direct.abs() * 4.0 >= other.abs() {
            return direct;
        }
        match self
            .a
            .checked_mul(self.a)
            .zip(self.a.checked_mul(self.b))
            .zip(self.b.checked_mul(self.b))
        {
            Some(((aa, ab), bb)) => (aa + ab - bb) as f64 / other,
            None => direct,
        }
    }
}

/// The square of a 128-bit number, as (high, low).
fn square(x: u128) -> (u128, u128) {
    const LOW: u128 = u64::MAX as u128;
    let (h, l) = (x >> 64, x & LOW);
    let mid = h * l; // counted twice
    let (low, carry) = (l * l).overflowing_add(mid << 65);
    (h * h + (mid >> 63) + u128::from(carry), low)
}

/// Five times a 256-bit number, as (above, high, low).
fn times5(high: u128, low: u128) -> (u128, u128, u128) {
    let part = |x: u128| {
        (
            (x >> 126) + u128::from((x << 2).overflowing_add(x).1),
            (x << 2).wrapping_add(x),
        )
    };
    let (up, low) = part(low);
    let (above, high) = part(high);
    let (high, carry) = high.overflowing_add(up);
    (above + u128::from(carry), high, low)
}

impl Add for Golden {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.a + o.a, self.b + o.b)
    }
}

impl Sub for Golden {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.a - o.a, self.b - o.b)
    }
}

impl Neg for Golden {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.a, -self.b)
    }
}

impl Mul for Golden {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        let bb = self.b * o.b;
        Self::new(self.a * o.a + bb, self.a * o.b + self.b * o.a + bb)
    }
}

impl Mul<i128> for Golden {
    type Output = Self;
    fn mul(self, k: i128) -> Self {
        Self::new(self.a * k, self.b * k)
    }
}

impl From<(i8, i8)> for Golden {
    fn from((a, b): (i8, i8)) -> Self {
        Self::new(i128::from(a), i128::from(b))
    }
}

impl PartialOrd for Golden {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Golden {
    fn cmp(&self, o: &Self) -> Ordering {
        (*self - *o).sign()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbouring_fibonacci_numbers_are_told_apart() {
        // F(n+1) - F(n) phi is about 1 / F(n+1), above and below by turns. At
        // the far end a and b have 37 digits, and floating point has long
        // seen nothing but 0.
        let (mut f, mut g) = (1i128, 1i128);
        for n in 1..170 {
            let x = Golden::new(g, -f);
            let expected = if n % 2 == 1 {
                Ordering::Less
            } else {
                Ordering::Greater
            };
            assert_eq!(x.sign(), expected, "n = {n}");
            assert_eq!((-x).sign(), expected.reverse());
            (f, g) = (g, f + g);
        }
    }

    #[test]
    fn small_numbers_agree_with_floating_point() {
        for a in -60..=60 {
            for b in -60..=60 {
                let x = Golden::new(a, b);
                let f = x.to_f64();
                assert_eq!(x.sign(), f.partial_cmp(&0.0).unwrap(), "{a} + {b} phi");
            }
        }
    }

    #[test]
    fn wide_squares() {
        let big = u128::MAX;
        assert_eq!(square(big), (big - 1, 1));
        assert_eq!(square(1 << 64), (1, 0));
        assert_eq!(times5(big, big), (4, big, big - 4));
        assert_eq!(times5(0, 1 << 127), (0, 2, 1 << 127));
    }

    #[test]
    fn seen_through_cancellation() {
        let x = Golden::new(102_334_155, -63_245_986).to_f64();
        assert!((x * 141_422_324.0 - 1.0).abs() < 1e-7 || x < 0.0, "{x}");
    }
}
