//! The core: the only modules that can write the tables of a manager.
//!
//! The field `DdManager::tables` is private to this module. The rest of the crate reads it through `Deref` and
//! changes it by calling the functions of these files. See `CORE_PLAN.md` and `CORE_SPEC.md`.

// The names that the files below use as `super::...`.
#[allow(unused_imports)]
use super::*;

#[path = "../cache.rs"]
pub mod cache;
#[path = "../cudd_int.rs"]
pub mod cudd_int;
#[path = "../init.rs"]
pub mod init;
#[path = "../interact.rs"]
pub mod interact;
#[path = "../linear.rs"]
pub mod linear;
#[path = "../refs.rs"]
pub mod refs;
#[path = "../reorder.rs"]
pub mod reorder;
#[path = "../table.rs"]
pub mod table;
#[path = "../zdd_lin.rs"]
pub mod zdd_lin;
#[path = "../zdd_reord.rs"]
pub mod zdd_reord;
pub(crate) mod gates;
#[cfg(any(test, feature = "fault-injection"))]
#[path = "../fault.rs"]
pub mod fault;
#[cfg(any(test, feature = "fault-injection"))]
#[path = "../core_spec.rs"]
mod core_spec; // the executable form of CORE_SPEC.md
