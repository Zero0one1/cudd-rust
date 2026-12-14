//! Executable, implementation-independent specification of CUDD 3.0's
//! BDD / ADD / ZDD operations.
//!
//! # Models
//!
//! * A Boolean function (what a CUDD BDD denotes) over `n <= MAX_VARS`
//!   variables is a truth table [`Tt`]. Minterm `m` assigns variable *index*
//!   `i` the value `(m >> i) & 1`. Variables are identified by their CUDD
//!   *index*, never by their level; operations whose documented result depends
//!   on the variable order take an explicit `order` (`order[level] = index`).
//! * An ADD denotes a function `{0,1}^n -> f64`: [`AddFn`].
//! * A ZDD denotes a family of subsets of `{0..nz-1}`: [`Family`]
//!   (a set of bitmasks; bit `i` set = element / ZDD variable `i` present).
//!
//! # Spec items
//!
//! Every public CUDD operation with a mathematical meaning has a spec item,
//! named after the C function per `DESIGN.md` §4 (`Cudd_bddAnd` -> [`bdd::bdd_and`]):
//!
//! * a **function** when the documentation fully determines the result;
//! * a **relation** `..._ok(inputs.., result) -> bool` when the documentation
//!   only constrains the result (approximations, picking, covers, ...).
//!
//! Each item quotes the C documentation it formalises (`file:line` relative to the
//! repository root, e.g. `src_c/cudd/cuddBddIte.c:302`). Where the documentation is
//! silent or ambiguous, the choice made is
//! listed in `AMBIGUITIES.md` and referenced from the item by ID: `B-n` (module
//! [`bdd`]), `U-n` ([`bdd_util`]), `A-n` ([`add`]), `Z-n` ([`zdd`]), `P-n` ([`approx`]),
//! `G-n` (general conventions), `O-n` ([`order`]), `D-n` ([`dddmp`]), `I-n` ([`io`]),
//! `M-n` ([`mgr`]).
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod addfn;
pub mod family;
pub mod tt;

pub mod add;
pub mod approx;
pub mod bdd;
pub mod bdd_util;
pub mod dddmp;
pub mod extra;
pub mod io;
pub mod mgr;
pub mod order;
pub mod zdd;

pub use addfn::AddFn;
pub use family::Family;
pub use tt::{Cube, Tt, MAX_VARS};

/// Identity variable order on `n` variables (`order[level] = index`).
pub fn identity_order(n: usize) -> Vec<usize> {
    (0..n).collect()
}
