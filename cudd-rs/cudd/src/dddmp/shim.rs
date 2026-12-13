//! Thin forwarding calls to the two CUDD functions dddmp uses from other
//! work packages:
//!
//! * `Cudd_addIte` (`cuddAddIte.c`, G3), used by the ADD loader;
//! * `Cudd_bddExistAbstract` (`cuddBddAbs.c`, G1), used by the CNF loader.
//!
//! Earlier these were temporary private ports. Now that G1 and G3 have landed
//! they forward to the real ports ([`DdManager::add_ite`],
//! [`DdManager::bdd_exist_abstract`]).

use crate::cudd::cudd_int::{DdManager, DdNode};

/// Calls `Cudd_addIte` ([`DdManager::add_ite`]).
#[doc(alias = "Cudd_addIte")]
pub(crate) fn add_ite(dd: &mut DdManager, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
    dd.add_ite(f, g, h)
}

/// Calls `Cudd_bddExistAbstract` ([`DdManager::bdd_exist_abstract`]).
#[doc(alias = "Cudd_bddExistAbstract")]
pub(crate) fn bdd_exist_abstract(
    manager: &mut DdManager,
    f: DdNode,
    cube: DdNode,
) -> Option<DdNode> {
    manager.bdd_exist_abstract(f, cube)
}
