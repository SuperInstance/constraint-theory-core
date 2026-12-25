//! Not a test of its own: `src/fixed` alone, to show that it needs only `core`.
//! `rustc --edition 2021 --crate-type lib tests/bare/lib.rs --target thumbv7em-none-eabihf`
#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/fixed/mod.rs"]
pub mod fixed;
