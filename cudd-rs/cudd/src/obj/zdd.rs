//! Port of class `ZDD`.
//!
//! The ZDD algebra (`Cudd_zddUnion`, `Cudd_zddIntersect`, ...) belongs to work
//! package G4a and is not merged yet; the operators and methods that need it are
//! listed as pending in `DESIGN_OBJ.md`.

use super::{Cudd, DdHandle, Result};
use crate::cudd::cudd_int::DdNode;

/// Port of class `ZDD`: a zero-suppressed decision diagram that owns one
/// reference to its node (`Cudd_RecursiveDerefZdd` on drop).
pub struct Zdd {
    pub(crate) mgr: Cudd,
    pub(crate) node: DdNode,
}

impl_dd!(Zdd, "Zdd", true);
