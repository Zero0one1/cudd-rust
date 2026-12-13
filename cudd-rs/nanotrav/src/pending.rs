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

use std::io::Write;

use cudd::mtr::{MtrArena, MtrNode};
use cudd::{DdGen, DdManager, DdNode};

/// Stand-ins for `Cudd_*` (and `Dddmp_*`) functions that the Rust port does
/// not have yet. Each method is named and shaped as DESIGN §4 prescribes for
/// the real one; it reports [`unimplemented_feature`] and returns C's
/// failure value.
pub trait Pending {
    /// `Cudd_bddExistAbstract` (G1, cuddBddAbs.c).
    fn bdd_exist_abstract(&mut self, _f: DdNode, _cube: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddExistAbstract");
        None
    }
    /// `Cudd_bddAndAbstract` (G1, cuddAndAbs.c).
    fn bdd_and_abstract(&mut self, _f: DdNode, _g: DdNode, _cube: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddAndAbstract");
        None
    }
    /// `Cudd_bddClippingAndAbstract` (G1, cuddClip.c).
    fn bdd_clipping_and_abstract(
        &mut self,
        _f: DdNode,
        _g: DdNode,
        _cube: DdNode,
        _max_depth: i32,
        _direction: i32,
    ) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddClippingAndAbstract");
        None
    }
    /// `Cudd_bddVarMap` (G1, cuddCompose.c).
    fn bdd_var_map(&mut self, _f: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddVarMap");
        None
    }
    /// `Cudd_SetVarMap` (G1, cuddCompose.c).
    fn set_var_map(&mut self, _x: &[DdNode], _y: &[DdNode]) -> i32 {
        unimplemented_feature("Cudd_SetVarMap");
        0
    }
    /// `Cudd_bddSwapVariables` (G1, cuddCompose.c).
    fn bdd_swap_variables(&mut self, _f: DdNode, _x: &[DdNode], _y: &[DdNode]) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddSwapVariables");
        None
    }
    /// `Cudd_bddCompose` (G1, cuddCompose.c).
    fn bdd_compose(&mut self, _f: DdNode, _g: DdNode, _v: i32) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddCompose");
        None
    }
    /// `Cudd_bddVarIsDependent` (G1, cuddBddAbs.c).
    fn bdd_var_is_dependent(&mut self, _f: DdNode, _var: DdNode) -> i32 {
        unimplemented_fatal("Cudd_bddVarIsDependent")
    }
    /// `Cudd_Cofactor` (G1, cuddCof.c).
    fn cofactor(&mut self, _f: DdNode, _g: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_Cofactor");
        None
    }
    /// `Cudd_bddRestrict` (G1, cuddGenCof.c).
    fn bdd_restrict(&mut self, _f: DdNode, _c: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddRestrict");
        None
    }
    /// `Cudd_bddLICompaction` (G1, cuddGenCof.c).
    fn bdd_li_compaction(&mut self, _f: DdNode, _c: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddLICompaction");
        None
    }
    /// `Cudd_bddSqueeze` (G1, cuddGenCof.c).
    fn bdd_squeeze(&mut self, _l: DdNode, _u: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddSqueeze");
        None
    }
    /// `Cudd_bddPickOneMinterm` (G1, cuddUtil.c).
    fn bdd_pick_one_minterm(&mut self, _f: DdNode, _vars: &[DdNode]) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddPickOneMinterm");
        None
    }
    /// `Cudd_CofMinterm` (G1, cuddSign.c).
    fn cof_minterm(&mut self, _node: DdNode) -> Option<Vec<f64>> {
        unimplemented_feature("Cudd_CofMinterm");
        None
    }
    /// `Cudd_EstimateCofactor` (G1, cuddUtil.c).
    fn estimate_cofactor(&mut self, _f: DdNode, _i: i32, _phase: i32) -> i32 {
        unimplemented_fatal("Cudd_EstimateCofactor")
    }
    /// `Cudd_PrintSummary` (G1, cuddUtil.c).
    fn print_summary(&mut self, _f: DdNode, _n: i32, _mode: i32) -> i32 {
        unimplemented_feature("Cudd_PrintSummary");
        0
    }
    /// `Cudd_ApaPrintMinterm` (needs `impl ApaDdView for DdManager`, P0-core).
    fn apa_print_minterm(&mut self, _fp: &mut dyn Write, _node: DdNode, _nvars: i32) -> i32 {
        unimplemented_feature("Cudd_ApaPrintMinterm");
        0
    }
    /// `Cudd_ApaPrintMintermExp` (needs `impl ApaDdView for DdManager`).
    fn apa_print_minterm_exp(&mut self, _fp: &mut dyn Write, _node: DdNode, _nvars: i32, _precision: i32) -> i32 {
        unimplemented_feature("Cudd_ApaPrintMintermExp");
        0
    }
    /// `Cudd_RemapUnderApprox` (G5, cuddApprox.c).
    fn remap_under_approx(&mut self, _f: DdNode, _num_vars: i32, _threshold: i32, _quality: f64) -> Option<DdNode> {
        unimplemented_feature("Cudd_RemapUnderApprox");
        None
    }
    /// `Cudd_RemapOverApprox` (G5, cuddApprox.c).
    fn remap_over_approx(&mut self, _f: DdNode, _num_vars: i32, _threshold: i32, _quality: f64) -> Option<DdNode> {
        unimplemented_feature("Cudd_RemapOverApprox");
        None
    }
    /// `Cudd_bddConstrainDecomp` (G1, cuddGenCof.c).
    fn bdd_constrain_decomp(&mut self, _f: DdNode) -> Option<Vec<DdNode>> {
        unimplemented_feature("Cudd_bddConstrainDecomp");
        None
    }
    /// `Cudd_DumpBlif` (G5, cuddExport.c).
    fn dump_blif(
        &mut self,
        _f: &[DdNode],
        _inames: Option<&[&str]>,
        _onames: Option<&[&str]>,
        _mname: Option<&str>,
        _fp: &mut dyn Write,
        _mv: i32,
    ) -> i32 {
        unimplemented_feature("Cudd_DumpBlif");
        0
    }
    /// `Cudd_DumpDot` (G5, cuddExport.c).
    fn dump_dot(&mut self, _f: &[DdNode], _inames: Option<&[&str]>, _onames: Option<&[&str]>, _fp: &mut dyn Write) -> i32 {
        unimplemented_feature("Cudd_DumpDot");
        0
    }
    /// `Cudd_DumpDaVinci` (G5, cuddExport.c).
    fn dump_da_vinci(
        &mut self,
        _f: &[DdNode],
        _inames: Option<&[&str]>,
        _onames: Option<&[&str]>,
        _fp: &mut dyn Write,
    ) -> i32 {
        unimplemented_feature("Cudd_DumpDaVinci");
        0
    }
    /// `Cudd_DumpDDcal` (G5, cuddExport.c).
    fn dump_ddcal(&mut self, _f: &[DdNode], _inames: Option<&[&str]>, _onames: Option<&[&str]>, _fp: &mut dyn Write) -> i32 {
        unimplemented_feature("Cudd_DumpDDcal");
        0
    }
    /// `Cudd_DumpFactoredForm` (G5, cuddExport.c).
    fn dump_factored_form(
        &mut self,
        _f: &[DdNode],
        _inames: Option<&[&str]>,
        _onames: Option<&[&str]>,
        _fp: &mut dyn Write,
    ) -> i32 {
        unimplemented_feature("Cudd_DumpFactoredForm");
        0
    }
    /// `Cudd_ReadLinear` (G2, cuddLinear.c).
    fn read_linear(&mut self, _x: i32, _y: i32) -> i32 {
        unimplemented_fatal("Cudd_ReadLinear")
    }
    /// `Cudd_PrintLinear` (G2, cuddLinear.c).
    fn print_linear(&mut self) -> i32 {
        unimplemented_feature("Cudd_PrintLinear");
        0
    }
    /// `Cudd_SymmProfile` (G2, cuddSymmetry.c).
    fn symm_profile(&mut self, _lower: i32, _upper: i32) {
        unimplemented_fatal("Cudd_SymmProfile")
    }
    /// `Cudd_ReadTree` (mtr trees in the manager, P0-core). Without
    /// `Cudd_SetTree` no tree can exist, so `NULL` is the correct answer.
    fn read_tree(&mut self) -> Option<MtrNode> {
        None
    }
    /// `Cudd_SetTree` (mtr trees in the manager, P0-core).
    fn set_tree(&mut self, _arena: MtrArena, _tree: MtrNode) {
        unimplemented_fatal("Cudd_SetTree")
    }
    /// `Cudd_MakeTreeNode` (mtr trees in the manager, P0-core).
    fn make_tree_node(&mut self, _low: u32, _size: u32, _type: u32) -> Option<MtrNode> {
        unimplemented_feature("Cudd_MakeTreeNode");
        None
    }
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
