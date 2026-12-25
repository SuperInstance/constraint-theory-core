//! Three dimensions, by way of the golden ratio.
//!
//! The rest of this crate works on the circle, where Pythagorean triples give
//! exact directions. This module is about directions and turns in space, and
//! the shapes behind it are the icosahedron and the dodecahedron: their
//! corners and all sixty of their turns can be written with whole numbers and
//! phi = (1 + sqrt 5) / 2, and nothing else.
//!
//! - [`Golden`]: numbers `a + b phi`, added, multiplied and *compared* exactly.
//! - [`Cell`]: an address for every direction, found with whole numbers only,
//!   so that every machine and every language gives the same one.
//! - [`TurnCode`]: a rotation in 12 to 32 bits, with a smaller worst error
//!   than the usual ways.
//! - [`turns`]: the sixty turns themselves. They can be combined for ever and the
//!   numbers never grow. No larger set of turns does that, unless they all keep
//!   one axis in place.
//!
//! `docs/GOLDEN.md` has the measurements, and what did not work.

mod cell;
mod number;
mod tables;
mod turn;

pub use cell::Cell;
pub use number::Golden;
pub use turn::{turns, TurnCode, MAX_BITS, MIN_BITS};
