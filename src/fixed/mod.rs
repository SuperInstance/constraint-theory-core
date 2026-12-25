//! Whole numbers for control loops: the same bits on every machine.
//!
//! - [`Fix`]: a number with a fixed count of binary places in 32 bits. Every
//!   result is the true one, rounded once, or `None`.
//! - [`Angle`]: a full turn in 32 bits. It wraps round as an angle should, and
//!   [`Angle::cos_sin`] needs no maths library.
//! - [`Leap`]: a motion, step by step, that can be run backwards to the exact
//!   start.
//! - [`Ledger`]: whether a chain of exact rotations comes back to where it
//!   began. Yes or no, without a tolerance, for a chain of any length.
//!
//! `docs/NUMBER-FORMAT.md` is the rule in two pages, for any language, and
//! `tests/data/fixed.csv` checks a version of your own. `c/fixed.h` is one in C.
//!
//! ```
//! use constraint_theory_core::fixed::{Angle, Fix};
//!
//! let course = Angle::turns(10, 360).unwrap();
//! let heading = Angle::turns(350, 360).unwrap();
//! let off = heading.to(course);                        // the short way, over north: 20 degrees
//! let gain = Fix::<30>::ratio(3, 2).unwrap();
//! let rudder = off.to::<30>().unwrap().mul(gain);      // Some(..), rounded once, or None if it does not fit
//! assert!((rudder.unwrap().to_f64() * 180.0 - 30.0).abs() < 1e-6);
//! ```
//!
//! Only `core` is used here: no floats (except in the converters whose names
//! say so), no allocation, no unsafe code.
//!
//! **What it is for.** Not for less drift: a 64-bit float drifts less than 16
//! places do. It is for getting the same answer everywhere, for replaying a log
//! to the bit, and for hardware without floats. `docs/FIXED.md` has the
//! measurements.

mod angle;
mod leap;
mod ledger;
mod number;

pub use angle::Angle;
pub use leap::Leap;
pub use ledger::{Ledger, Open};
pub use number::Fix;
