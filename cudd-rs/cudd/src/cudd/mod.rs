//! Port of `cudd/` (one Rust module per C file): the C-style API.
//!
//! Almost every public function is a method of [`DdManager`](cudd_int::DdManager); the modules
//! only say which C file a method comes from (`cuddBddAbs.c` -> `bdd_abs`,
//! `cuddZddSetop.c` -> `zdd_setop`, ...). Start at [`DdManager`](cudd_int::DdManager) (or search
//! for the C name, e.g. `Cudd_bddAnd`). The C types and constants of `cudd.h`
//! are in [`cudd_h`] and are re-exported at the crate root. Reference counting
//! and error rules are described in the [crate documentation](crate).

// The core exposes crate-internal functions (`cudd*` internals, cache
// variants, operator tags) that the later work packages call; until those
// packages land, some of them have no caller yet.
#![allow(dead_code)]

pub mod cudd_h;
pub mod cudd_int;
pub(crate) mod port_util;

pub mod apa;
pub mod apa_dd;
pub mod api;
pub mod bdd_ite;
pub mod cache;
pub mod check;
pub mod init;
pub mod lcache;
pub mod refs;
pub mod reorder;
pub mod interact;
pub mod group;
pub mod window;
pub mod symmetry;
pub mod linear;
pub mod anneal;
pub mod genetic;
pub mod exact;
pub mod sat;
pub mod table;
pub mod util;
pub mod zdd_reord;
pub mod zdd_group;
pub mod zdd_lin;
pub mod zdd_symm;
pub mod api_zdd;
pub mod zdd_count;
pub mod zdd_funcs;
pub mod zdd_isop;
pub mod zdd_misc;
pub mod zdd_port;
pub mod zdd_setop;
pub mod zdd_util;
// G1a: cuddBddAbs.c, cuddAndAbs.c, cuddCof.c, cuddCompose.c, cuddGenCof.c
pub mod and_abs;
pub mod bdd_abs;
pub mod cof;
pub mod compose;
pub mod gen_cof;
// G5: cuddApprox.c, cuddSubsetHB.c, cuddSubsetSP.c, cuddLevelQ.c, cuddDecomp.c, cuddSplit.c, cuddExport.c
pub mod approx;
pub(crate) mod level_q;
pub mod subset_hb;
pub mod subset_sp;
pub mod decomp;
pub mod split;
pub mod export;
pub mod add_abs; // G3-add
pub mod add_apply; // G3-add
pub mod add_find; // G3-add
pub mod add_inv; // G3-add
pub mod add_ite; // G3-add
pub mod add_neg; // G3-add
pub mod add_walsh; // G3-add
pub mod bridge; // G3-add
pub mod mat_mult; // G3-add
pub mod util_add; // G3-add
pub mod read; // G3-add (Cudd_addRead, Cudd_bddRead of cuddRead.c)
pub mod harwell; // G3-add
// G1-bdd (G1b): analysis and utility functions.
pub mod sat_g1;
pub mod literal;
pub mod essent;
pub mod clip;
pub mod sign;
pub mod bdd_corr;
pub mod solve;
pub mod priority;
pub mod util_g1;
pub mod raw_handle; // X-capi core-fix: DdNode::from_raw
#[cfg(any(test, feature = "fault-injection"))]
pub mod fault; // V-gaps: test-only fault injection
#[cfg(test)]
mod core_spec; // the executable form of CORE_SPEC.md
