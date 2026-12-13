//! Calls into CUDD packages that the Rust port does not provide yet.
//!
//! nanotrav calls these through the method names the port will use
//! (`Cudd_xxx` -> `DdManager::xxx`, see `DESIGN.md` §4). Until the owning work
//! package lands, the extension trait [`Pending`] supplies a stand-in that
//! reports [`unimplemented_feature`] on standard error and returns C's failure
//! value (`NULL`, `0`, ...), so nanotrav fails exactly where C would fail on a
//! `NULL` result instead of panicking. Inherent methods take precedence over
//! trait methods, so once the core gains a method of the same name the real
//! implementation is used; the stand-in is then removed from this file.

use std::cell::RefCell;

thread_local! {
    static MISSING: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// Reports that a C function nanotrav needs is not ported yet.
///
/// Prints `nanotrav: unimplemented feature: Cudd_xxx (not ported yet)` on
/// standard error the first time each function is hit.
pub fn unimplemented_feature(name: &'static str) {
    MISSING.with(|m| {
        let mut m = m.borrow_mut();
        if !m.contains(&name) {
            m.push(name);
            let _ = crate::eprintf!("nanotrav: unimplemented feature: {} (not ported yet)\n", name);
        }
    });
}

/// [`unimplemented_feature`] for a C function that returns `void` (or whose
/// result nanotrav cannot do without): nanotrav cannot continue faithfully,
/// so it stops with exit status 2.
fn unimplemented_fatal(name: &'static str) -> ! {
    unimplemented_feature(name);
    crate::c_exit(2)
}

use cudd::{DdGen, DdManager, DdNode};

/// Stand-ins for `Cudd_*` (and `Dddmp_*`) functions that the Rust port does
/// not have yet. Each method is named and shaped as DESIGN §4 prescribes for
/// the real one; it reports [`unimplemented_feature`] and returns C's
/// failure value.
pub trait Pending {
    /// `Dddmp_cuddBddStore(dd, NULL, f, NULL, NULL, DDDMP_MODE_TEXT,
    /// DDDMP_VARIDS, fname, NULL)` (G6, dddmp).
    fn dddmp_cudd_bdd_store_text_varids(&mut self, _f: DdNode, _fname: Option<&str>) -> i32 {
        unimplemented_feature("Dddmp_cuddBddStore");
        0
    }
    /// `Dddmp_cuddBddLoad(dd, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL,
    /// DDDMP_MODE_DEFAULT, fname, NULL)` (G6, dddmp).
    fn dddmp_cudd_bdd_load_matchids(&mut self, _fname: Option<&str>) -> Option<DdNode> {
        unimplemented_feature("Dddmp_cuddBddLoad");
        None
    }
    /// `Cudd_zddVarsFromBddVars` (G4 / mtr, cuddAPI.c).
    fn zdd_vars_from_bdd_vars(&mut self, _multiplicity: i32) -> i32 {
        unimplemented_feature("Cudd_zddVarsFromBddVars");
        0
    }
    /// `Cudd_zddPortFromBdd` (G4, cuddZddPort.c).
    fn zdd_port_from_bdd(&mut self, _b: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_zddPortFromBdd");
        None
    }
    /// `Cudd_zddPortToBdd` (G4, cuddZddPort.c).
    fn zdd_port_to_bdd(&mut self, _f: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_zddPortToBdd");
        None
    }
    /// `Cudd_zddPrintDebug` (G4, cuddZddUtil.c).
    fn zdd_print_debug(&mut self, _f: DdNode, _n: i32, _pr: i32) -> i32 {
        unimplemented_feature("Cudd_zddPrintDebug");
        0
    }
    /// `Cudd_zddIte` (G4, cuddZddSetop.c).
    fn zdd_ite(&mut self, _f: DdNode, _g: DdNode, _h: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_zddIte");
        None
    }
    /// `Cudd_zddIntersect` (G4, cuddZddSetop.c).
    fn zdd_intersect(&mut self, _p: DdNode, _q: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_zddIntersect");
        None
    }
    /// `Cudd_zddDiff` (G4, cuddZddSetop.c).
    fn zdd_diff(&mut self, _p: DdNode, _q: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_zddDiff");
        None
    }
    /// `Cudd_zddUnion` (G4, cuddZddSetop.c).
    fn zdd_union(&mut self, _p: DdNode, _q: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_zddUnion");
        None
    }
    /// `Cudd_zddIsop` (G4, cuddZddIsop.c): returns the BDD and the ZDD cover
    /// (C's `zdd_I` out-parameter).
    fn zdd_isop(&mut self, _l: DdNode, _u: DdNode) -> Option<(DdNode, DdNode)> {
        unimplemented_feature("Cudd_zddIsop");
        None
    }
    /// `Cudd_zddFirstPath` (G4, cuddZddUtil.c / cuddUtil.c generators).
    fn zdd_first_path(&mut self, _f: DdNode) -> Option<DdGen> {
        unimplemented_feature("Cudd_zddFirstPath");
        None
    }
    /// `Cudd_zddNextPath` (G4).
    fn zdd_next_path(&mut self, _gen: &mut DdGen) -> i32 {
        unimplemented_fatal("Cudd_zddNextPath")
    }
    /// `Cudd_zddCoverPathToString` (G4, cuddZddUtil.c).
    fn zdd_cover_path_to_string(&mut self, _path: &[i32]) -> String {
        unimplemented_fatal("Cudd_zddCoverPathToString")
    }
    /// `Cudd_zddPrintCover` (G4, cuddZddUtil.c).
    fn zdd_print_cover(&mut self, _f: DdNode) -> i32 {
        unimplemented_feature("Cudd_zddPrintCover");
        0
    }
    /// `Cudd_zddSymmProfile` (G4, cuddZddSymm.c).
    fn zdd_symm_profile(&mut self, _lower: i32, _upper: i32) {
        unimplemented_fatal("Cudd_zddSymmProfile")
    }
}

impl Pending for DdManager {}
