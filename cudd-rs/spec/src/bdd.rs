//! Core BDD operations: ITE and Boolean connectives, abstraction, cofactor, composition and substitution, literals, essential variables, correlation, clipping, priority / arithmetic relations, equation solving.
//!
//! Conventions shared by this module (see `AMBIGUITIES.md`):
//! * all functions are over the same `n` variables (`Tt::n()`), indices are CUDD indices;
//! * a "cube" of variables to abstract is passed as a bitmask `vars` (the set of variables
//!   of the positive cube CUDD expects).

use crate::tt::Tt;

/// `Cudd_bddIte`.
///
/// > "Implements ITE(f,g,h)." (src_c/cudd/cuddBddIte.c:93)
///
/// > "This function takes three BDDs, f, g, and h, as arguments and computes
/// > f·g + f'·h." (src_c/doc/cudd.tex.in:489-490)
pub fn bdd_ite(f: &Tt, g: &Tt, h: &Tt) -> Tt {
    f.ite(g, h)
}

/// `Cudd_bddAnd`.
///
/// > "Computes the conjunction of two BDDs f and g." (src_c/cudd/cuddBddIte.c:302)
pub fn bdd_and(f: &Tt, g: &Tt) -> Tt {
    f.and(g)
}
