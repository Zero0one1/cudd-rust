//! Faithful, 100% safe Rust port of CUDD 3.0 (see `DESIGN.md`).
//!
//! This minimal crate root only declares the support libraries (work package
//! P0-support); the integrator reconciles it with the core skeleton.
#![forbid(unsafe_code)]

pub mod epd;
pub mod mtr;
pub mod st;
pub mod util;

/// Modules ported from `cudd/*.c`.
pub mod cudd {
    pub mod apa;
}
