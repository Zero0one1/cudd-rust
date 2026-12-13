//! Faithful, 100% safe Rust port of CUDD 3.0.
//!
//! See `DESIGN.md` in the workspace root for the contract this port follows.
//! The support libraries (`st`, `mtr`, `epd`, `util`) are top-level modules;
//! everything ported from `cudd/*.c` lives in [`cudd`].
#![forbid(unsafe_code)]

pub mod epd;
pub mod mtr;
pub mod st;
pub mod util;

pub mod cudd;
pub mod dddmp;
pub mod obj; // X-cpp: RAII layer (port of cplusplus/cuddObj)

#[cfg(kani)]
#[doc(hidden)]
pub mod verif_kani; // VERIF-1: Kani proof harnesses (cargo kani only)

pub use crate::cudd::cudd_h::*;
pub use crate::cudd::cudd_int::{DdManager, DdNode, CUDD_CONST_INDEX, CUDD_MAXINDEX, DD_NON_CONSTANT};
pub use crate::cudd::util::DdGen;
pub use crate::cudd::add_apply::{DdAop, DdMaop}; // G3-add
