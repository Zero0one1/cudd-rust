//! Faithful, 100% safe Rust port of CUDD 3.0.
//!
//! See `DESIGN.md` in the workspace root for the contract this port follows.
#![forbid(unsafe_code)]

pub mod cudd;

pub use crate::cudd::cudd_h::*;
pub use crate::cudd::cudd_int::{DdManager, DdNode, CUDD_CONST_INDEX, CUDD_MAXINDEX, DD_NON_CONSTANT};
pub use crate::cudd::util::DdGen;
pub use crate::cudd::add_apply::{DdAop, DdMaop}; // G3-add
