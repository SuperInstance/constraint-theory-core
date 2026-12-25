/// Whether a chain of exact rotations comes back to where it began.
///
/// An exact rotation of the plane is a Pythagorean triple: the turn that takes
/// (1, 0) to (a/c, b/c). Multiplying many of them makes the numbers longer with
/// every step, and floats lose the last digits. But there is a third way.
/// **Every such rotation is a product of a few that cannot be split**, one for
/// each prime 5, 13, 17, 29 ... that leaves 1 when divided by 4, and quarter
/// turns, and there is only one way to write it so. So keep a ledger: for each
/// prime, how often its rotation was used forwards less how often backwards.
/// The chain is closed when all of them are zero.
///
/// The numbers in it only count. A chain of a billion turns needs no more room
/// than a short one. `N` is how many primes may be open at once.
///
/// ```
/// use constraint_theory_core::fixed::Ledger;
///
/// let mut ledger = Ledger::<4>::new();
/// ledger.turn(3, 4, 5).unwrap();
/// ledger.turn(5, 12, 13).unwrap();
/// assert!(!ledger.closed());
/// // (-33, 56, 65) is those two in one, and (-33, -56, 65) the way back.
/// ledger.turn(-33, -56, 65).unwrap();
/// assert!(ledger.closed());
/// ```
#[derive(Clone, Debug)]
pub struct Ledger<const N: usize> {
    quarters: u8,
    open: [Entry; N],
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    /// p = x^2 + y^2 with x > y > 0. The rotation is by the square of x + iy.
    p: u32,
    x: u32,
    y: u32,
    /// Zero for an entry that is not in use.
    count: i64,
}

/// Why a turn could not be entered. The ledger is as it was before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    /// a^2 + b^2 is not c^2, or c is not between 1 and 2^31.
    NotATriple,
    /// More than `N` primes are open at once.
    Full,
}

impl core::fmt::Display for Open {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Open::NotATriple => "not a Pythagorean triple",
            Open::Full => "more primes are open at once than the ledger has room for",
        })
    }
}

impl<const N: usize> Default for Ledger<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Ledger<N> {
    /// An empty one. It is closed.
    pub const fn new() -> Self {
        const NONE: Entry = Entry {
            p: 0,
            x: 0,
            y: 0,
            count: 0,
        };
        Self {
            quarters: 0,
            open: [NONE; N],
        }
    }

    /// Enters the rotation that takes (1, 0) to (a/c, b/c).
    pub fn turn(&mut self, a: i64, b: i64, c: i64) -> Result<(), Open> {
        self.enter(a, b, c, 1)
    }

    /// Enters the same rotation the other way round.
    pub fn back(&mut self, a: i64, b: i64, c: i64) -> Result<(), Open> {
        self.enter(a, b, c, -1)
    }

    /// Whether everything has been undone: the rotations entered so far, in
    /// whatever order, leave every point exactly where it was.
    pub fn closed(&self) -> bool {
        self.quarters == 0 && self.open.iter().all(|e| e.count == 0)
    }

    /// How many primes are open now.
    pub fn open(&self) -> usize {
        self.open.iter().filter(|e| e.count != 0).count()
    }

    fn enter(&mut self, a: i64, b: i64, c: i64, sign: i64) -> Result<(), Open> {
        let square = |x: i64| i128::from(x) * i128::from(x);
        if !(1..=1 << 31).contains(&c) || square(a) + square(b) != square(c) {
            return Err(Open::NotATriple);
        }
        let mut after = self.clone();
        let g = common(common(a.unsigned_abs(), b.unsigned_abs()), c.unsigned_abs()) as i64;
        // z = a + ib is now a unit times the squares of the x + iy or x - iy.
        let (mut re, mut im, mut c) = (a / g, b / g, c / g);
        let mut p = 5;
        while c > 1 {
            if p * p > c {
                p = c;
            }
            if c % p != 0 {
                p += 4;
                continue;
            }
            let entry = after.entry(p as u32)?;
            let (x, y) = (i64::from(entry.x), i64::from(entry.y));
            // Is it x + iy or x - iy that divides z? Never both.
            let divides = (re * x + im * y) % p == 0 && (im * x - re * y) % p == 0;
            let (y, way) = if divides { (y, sign) } else { (-y, -sign) };
            while c % p == 0 {
                for _ in 0..2 {
                    (re, im) = ((re * x + im * y) / p, (im * x - re * y) / p);
                }
                c /= p;
                entry.count += way;
            }
        }
        let quarters = match (re, im) {
            (1, 0) => 0,
            (0, 1) => 1,
            (-1, 0) => 2,
            _ => 3,
        };
        after.quarters = (after.quarters + if sign > 0 { quarters } else { 4 - quarters }) % 4;
        *self = after;
        Ok(())
    }

    fn entry(&mut self, p: u32) -> Result<&mut Entry, Open> {
        let known = |e: &Entry| e.count != 0 && e.p == p;
        let i = self.open.iter().position(known);
        let i = i.or_else(|| self.open.iter().position(|e| e.count == 0));
        let entry = &mut self.open[i.ok_or(Open::Full)?];
        if entry.count == 0 {
            // p leaves 1 when divided by 4, so it is a sum of two squares.
            let y = (1..)
                .find(|y| square_root(p - y * y).is_some())
                .expect("Fermat");
            let x = square_root(p - y * y).expect("found just now");
            *entry = Entry { p, x, y, count: 0 };
        }
        Ok(entry)
    }
}

fn common(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn square_root(n: u32) -> Option<u32> {
    let mut root = 0u32;
    for bit in (0..16).rev() {
        let next = root | 1 << bit;
        if next * next <= n {
            root = next;
        }
    }
    (root * root == n).then_some(root)
}
