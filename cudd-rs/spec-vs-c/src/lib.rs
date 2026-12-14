//! Checks an implementation of CUDD against the executable spec (`spec` crate).
//!
//! * [`imp::DdImpl`] + the per-category `*Ops` traits: the interface an implementation
//!   provides (handles, construction/read-back primitives, operations under test).
//! * [`cimpl::CImpl`]: that interface for the C library, through hand-written FFI
//!   ([`ffi`]); `unsafe` code is confined to this crate.
//! * [`rimpl::RustImpl`]: the same interface for the safe-Rust port (`cudd` crate),
//!   `rimpl_*.rs`.
//! * `ops_*::checks::<I>()`: generic checks, one or more per operation, on seeded random
//!   inputs plus edge cases; [`harness`] runs them and collects per-operation counts.
//!
//! To check another implementation, implement `DdImpl` and the `*Ops` traits for it and
//! run the same check lists (see `src/bin/conformance.rs`).

pub mod cfile;
pub mod cimpl;
pub mod ffi;
pub mod gen;
pub mod harness;
pub mod hooks;
pub mod imp;

pub mod ops_add;
pub mod ops_approx;
pub mod ops_bdd;
pub mod ops_bdd_util;
pub mod ops_dddmp;
pub mod ops_extra;
pub mod ops_io;
pub mod ops_mgr;
pub mod ops_order;
pub mod ops_zdd;

pub mod rimpl;
pub mod rimpl_bdd;
pub mod rimpl_bdd_util;
pub mod rimpl_add;
pub mod rimpl_approx;
pub mod rimpl_dddmp;
pub mod rimpl_extra;
pub mod rimpl_io;
pub mod rimpl_mgr;
pub mod rimpl_order;
pub mod rimpl_zdd;

pub use cimpl::CImpl;
pub use harness::{Cfg, Stats};
pub use imp::DdImpl;
pub use rimpl::RustImpl;
