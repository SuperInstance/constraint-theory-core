use super::number::shift_round;
use super::Fix;

/// A direction, as a share of a full turn: [`Angle::raw`] over 2^32.
///
/// It wraps round by itself, so there is no jump at 180 degrees and nothing to
/// correct there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Angle(u32);

// sin(pi/2 x) / x and cos(pi/2 x) as polynomials in x^2, for x up to a half,
// times 2^32. They are off by less than 2^-44.
const SIN: [i64; 6] = [
    6_746_518_852,
    -2_774_394_673,
    342_277_223,
    -20_107_974,
    689_038,
    -15_275,
];
const COS: [i64; 6] = [
    4_294_967_296,
    -5_298_703_516,
    1_089_502_237,
    -89_607_913,
    3_947_770,
    -106_734,
];

impl Angle {
    /// The angle `raw` / 2^32 of a full turn.
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    /// The whole number behind it.
    pub const fn raw(self) -> u32 {
        self.0
    }

    /// The angle n / d of a full turn, rounded to the nearest and from half
    /// way to the even one: `turns(1, 360)` is one degree. `None` if `d` is
    /// zero.
    pub const fn turns(n: i32, d: u32) -> Option<Self> {
        if d == 0 {
            return None;
        }
        let part = (n as i64).rem_euclid(d as i64) as u64;
        let (whole, rest) = ((part << 32) / d as u64, (part << 32) % d as u64);
        let up = 2 * rest > d as u64 || (2 * rest == d as u64 && whole & 1 == 1);
        Some(Self((whole + up as u64) as u32))
    }

    /// The way from here to there, the shorter way round, in half turns: from
    /// -1 to just under 1. It is exact. This is the error of a heading.
    pub const fn to(self, there: Self) -> Fix<31> {
        Fix::from_raw(there.0.wrapping_sub(self.0) as i32)
    }

    /// Turned by a share of a half turn. It is exact.
    pub const fn turned<const G: u32>(self, by: Fix<G>) -> Self {
        // Places beyond a full turn fall off, as they should.
        let raw = (by.raw() as i64) << (31 - G);
        Self(self.0.wrapping_add(raw as u32))
    }

    /// Cosine and sine, each off by less than 0.82 of the last place. They need
    /// only whole numbers of 64 bits, so they are the same everywhere.
    pub const fn cos_sin(self) -> (Fix<30>, Fix<30>) {
        // The nearest quarter turn, and what is left, in quarter turns * 2^30.
        let quarter = self.0.wrapping_add(1 << 29) >> 30;
        let x = self.0.wrapping_sub(quarter << 30) as i32 as i64;
        let z = shift_round(x * x, 28);
        let (mut s, mut c) = (SIN[5], COS[5]);
        let mut i = 5;
        while i > 0 {
            i -= 1;
            s = SIN[i] + shift_round(s * z, 32);
            c = COS[i] + shift_round(c * z, 32);
        }
        let s = shift_round(x * s, 32) as i32;
        let c = shift_round(c, 2) as i32;
        let (c, s) = match quarter {
            0 => (c, s),
            1 => (-s, c),
            2 => (-c, -s),
            _ => (s, -c),
        };
        (Fix::from_raw(c), Fix::from_raw(s))
    }
}
