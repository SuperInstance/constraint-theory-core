/// A number in 32 bits, of which `F` stand after the point: the whole number
/// [`Fix::raw`] over 2^F. `F` is from 0 to 31.
///
/// `Fix<16>` reaches from -32,768 to 32,768 in steps of 1/65,536. `Fix<30>`
/// reaches from -2 to 2 in steps of about a billionth, for sines and shares.
///
/// There are no operators, on purpose. `a + b` would have to panic or be
/// silently wrong when the sum does not fit. Here each operation says which it
/// does: the plain ones give `None`, and those that begin with `clamp_` stop at
/// the end of the range.
///
/// **Rounding** is to the nearest, and from half way to the even one. So it has
/// no lean: round(-x) is -round(x).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fix<const F: u32>(i32);

/// x / 2^shift, to the nearest, from half way to the even one.
pub(super) const fn shift_round(x: i64, shift: u32) -> i64 {
    if shift == 0 {
        return x;
    }
    let floor = x >> shift;
    let rest = x - (floor << shift);
    let half = 1i64 << (shift - 1);
    if rest > half || (rest == half && floor & 1 == 1) {
        floor + 1
    } else {
        floor
    }
}

/// n / d in the same way. `d` is not zero.
const fn divide_round(n: i64, d: i64) -> i64 {
    let (a, b) = (n.unsigned_abs(), d.unsigned_abs());
    let (whole, rest) = (a / b, a % b);
    // rest * 2 > b, without overflow
    let up = rest > b - rest || (rest == b - rest && whole & 1 == 1);
    let size = (whole + up as u64) as i64;
    if (n < 0) == (d < 0) {
        size
    } else {
        -size
    }
}

const fn fits(x: i64) -> Option<i32> {
    if x < i32::MIN as i64 || x > i32::MAX as i64 {
        None
    } else {
        Some(x as i32)
    }
}

const fn clamp(x: i64) -> i32 {
    if x < i32::MIN as i64 {
        i32::MIN
    } else if x > i32::MAX as i64 {
        i32::MAX
    } else {
        x as i32
    }
}

impl<const F: u32> Fix<F> {
    const GOOD: () = assert!(F <= 31, "at most 31 places");

    /// The smallest number there is.
    pub const MIN: Self = Self(i32::MIN);
    /// The largest.
    pub const MAX: Self = Self(i32::MAX);
    /// Nothing.
    pub const ZERO: Self = Self(0);

    /// The number `raw` / 2^F.
    pub const fn from_raw(raw: i32) -> Self {
        let () = Self::GOOD;
        Self(raw)
    }

    /// The whole number behind it.
    pub const fn raw(self) -> i32 {
        self.0
    }

    /// The number n / d, rounded. `None` if it does not fit or `d` is zero.
    pub const fn ratio(n: i32, d: i32) -> Option<Self> {
        let () = Self::GOOD;
        if d == 0 {
            return None;
        }
        match fits(divide_round((n as i64) << F, d as i64)) {
            Some(raw) => Some(Self(raw)),
            None => None,
        }
    }

    /// The sum. It is exact.
    pub const fn add(self, other: Self) -> Option<Self> {
        match self.0.checked_add(other.0) {
            Some(raw) => Some(Self(raw)),
            None => None,
        }
    }

    /// The difference. It is exact.
    pub const fn sub(self, other: Self) -> Option<Self> {
        match self.0.checked_sub(other.0) {
            Some(raw) => Some(Self(raw)),
            None => None,
        }
    }

    /// The number with the other sign. The smallest has none.
    pub const fn neg(self) -> Option<Self> {
        match self.0.checked_neg() {
            Some(raw) => Some(Self(raw)),
            None => None,
        }
    }

    /// The product, rounded once. The other number may have another count of
    /// places: a `Fix<30>` is a good gain for a `Fix<16>`.
    pub const fn mul<const G: u32>(self, other: Fix<G>) -> Option<Self> {
        match fits(shift_round(self.0 as i64 * other.0 as i64, G)) {
            Some(raw) => Some(Self(raw)),
            None => None,
        }
    }

    /// The quotient, rounded once. `None` too if the other is zero.
    pub const fn div<const G: u32>(self, other: Fix<G>) -> Option<Self> {
        if other.0 == 0 {
            return None;
        }
        match fits(divide_round((self.0 as i64) << G, other.0 as i64)) {
            Some(raw) => Some(Self(raw)),
            None => None,
        }
    }

    /// The sum of the products, **rounded once at the end**, however many
    /// there are.
    pub fn dot<const G: u32, const N: usize>(a: &[Self; N], b: &[Fix<G>; N]) -> Option<Self> {
        let mut sum = 0i128;
        for (x, y) in a.iter().zip(b) {
            sum += i128::from(x.0) * i128::from(y.0);
        }
        // A sum that does not fit 64 bits does not fit after the shift either.
        let sum = i64::try_from(sum).ok()?;
        fits(shift_round(sum, G)).map(Self)
    }

    /// The square root, rounded to the nearest. `None` below zero.
    pub const fn sqrt(self) -> Option<Self> {
        if self.0 < 0 {
            return None;
        }
        let mut rest = (self.0 as u64) << F;
        let mut root = 0u64;
        let mut bit = 1u64 << 62;
        while bit != 0 {
            if rest >= root + bit {
                rest -= root + bit;
                root = (root >> 1) + bit;
            } else {
                root >>= 1;
            }
            bit >>= 2;
        }
        // Half way does not occur: (r + 1/2)^2 is no whole number.
        Some(Self((root + (rest > root) as u64) as i32))
    }

    /// The sum, or the end of the range.
    pub const fn clamp_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }

    /// The difference, or the end of the range.
    pub const fn clamp_sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }

    /// The product, or the end of the range.
    pub const fn clamp_mul<const G: u32>(self, other: Fix<G>) -> Self {
        Self(clamp(shift_round(self.0 as i64 * other.0 as i64, G)))
    }

    /// No less than `low` and no more than `high`. If `low` is the larger of the
    /// two, the answer is one of them, but do not count on which.
    pub const fn between(self, low: Self, high: Self) -> Self {
        if self.0 < low.0 {
            low
        } else if self.0 > high.0 {
            high
        } else {
            self
        }
    }

    /// The same number with another count of places, rounded if there are
    /// fewer.
    pub const fn to<const G: u32>(self) -> Option<Fix<G>> {
        let () = Fix::<G>::GOOD;
        let raw = if G >= F {
            (self.0 as i64) << (G - F)
        } else {
            shift_round(self.0 as i64, F - G)
        };
        match fits(raw) {
            Some(raw) => Some(Fix(raw)),
            None => None,
        }
    }

    /// From a float, rounded in the same way. `None` if it does not fit.
    ///
    /// The door for measurements. After it, everything is exact or rounded by
    /// the rule. Two machines that hand in different floats get different
    /// numbers.
    pub fn from_f64(x: f64) -> Option<Self> {
        let () = Self::GOOD;
        // Multiplying by a power of two is exact here.
        let y = x * (1u64 << F) as f64;
        if !(y > -2_147_483_650.0 && y < 2_147_483_650.0) {
            return None;
        }
        let floor = y as i64 - i64::from((y as i64) as f64 > y);
        let rest = y - floor as f64;
        fits(floor + i64::from(rest > 0.5 || (rest == 0.5 && floor & 1 == 1))).map(Self)
    }

    /// As a float. This is exact.
    pub fn to_f64(self) -> f64 {
        f64::from(self.0) / (1u64 << F) as f64
    }
}
