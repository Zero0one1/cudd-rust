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
    /// `Cudd_bddMinimize` (G1, cuddGenCof.c).
    fn bdd_minimize(&mut self, _f: DdNode, _c: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddMinimize");
        None
    }
    /// `Cudd_bddConstrain` (G1, cuddGenCof.c).
    fn bdd_constrain(&mut self, _f: DdNode, _c: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddConstrain");
        None
    }
    /// `Cudd_bddNPAnd` (G1, cuddGenCof.c).
    fn bdd_np_and(&mut self, _f: DdNode, _g: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddNPAnd");
        None
    }
    /// `Cudd_SubsetCompress` (G1, cuddGenCof.c).
    fn subset_compress(&mut self, _f: DdNode, _nvars: i32, _threshold: i32) -> Option<DdNode> {
        unimplemented_feature("Cudd_SubsetCompress");
        None
    }
    /// `Cudd_bddCharToVect` (G1, cuddGenCof.c).
    fn bdd_char_to_vect(&mut self, _f: DdNode) -> Option<Vec<DdNode>> {
        unimplemented_feature("Cudd_bddCharToVect");
        None
    }
    /// `Cudd_bddVectorCompose` (G1, cuddCompose.c).
    fn bdd_vector_compose(&mut self, _f: DdNode, _vector: &[DdNode]) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddVectorCompose");
        None
    }
    /// `Cudd_bddPrintCover` (G1, cuddUtil.c).
    fn bdd_print_cover(&mut self, _l: DdNode, _u: DdNode) -> i32 {
        unimplemented_feature("Cudd_bddPrintCover");
        0
    }
    /// `Cudd_EstimateCofactorSimple` (G1, cuddUtil.c). C takes no manager;
    /// the port needs one to read the node store.
    fn estimate_cofactor_simple(&mut self, _node: DdNode, _i: i32) -> i32 {
        unimplemented_fatal("Cudd_EstimateCofactorSimple")
    }
    /// `Cudd_bddClippingAnd` (G1, cuddClip.c).
    fn bdd_clipping_and(&mut self, _f: DdNode, _g: DdNode, _max_depth: i32, _direction: i32) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddClippingAnd");
        None
    }
    /// `Cudd_EquivDC` (G1, cuddSat.c). Has no failure value.
    fn equiv_dc(&mut self, _f: DdNode, _g: DdNode, _d: DdNode) -> i32 {
        unimplemented_fatal("Cudd_EquivDC")
    }
    /// `Cudd_bddLeqUnless` (G1, cuddSat.c). Has no failure value.
    fn bdd_leq_unless(&mut self, _f: DdNode, _g: DdNode, _d: DdNode) -> i32 {
        unimplemented_fatal("Cudd_bddLeqUnless")
    }
    /// `Cudd_bddClosestCube` (G1, cuddPriority.c): the cube and C's
    /// `distance` out-parameter.
    fn bdd_closest_cube(&mut self, _f: DdNode, _g: DdNode) -> Option<(DdNode, i32)> {
        unimplemented_feature("Cudd_bddClosestCube");
        None
    }
    /// `Cudd_MinHammingDist` (G1, cuddPriority.c).
    fn min_hamming_dist(&mut self, _f: DdNode, _minterm: &[i32], _upper_bound: i32) -> i32 {
        unimplemented_fatal("Cudd_MinHammingDist")
    }
    /// `Cudd_PrintTwoLiteralClauses` (G1, cuddEssent.c); `fp == None` is
    /// C's `NULL` (the manager's output stream).
    fn print_two_literal_clauses(&mut self, _f: DdNode, _names: Option<&[&str]>, _fp: Option<&mut dyn Write>) -> i32 {
        unimplemented_feature("Cudd_PrintTwoLiteralClauses");
        0
    }
    /// `Cudd_UnderApprox` (G5, cuddApprox.c).
    fn under_approx(&mut self, _f: DdNode, _num_vars: i32, _threshold: i32, _safe: i32, _quality: f64) -> Option<DdNode> {
        unimplemented_feature("Cudd_UnderApprox");
        None
    }
    /// `Cudd_BiasedUnderApprox` (G5, cuddApprox.c).
    #[allow(clippy::too_many_arguments)]
    fn biased_under_approx(
        &mut self,
        _f: DdNode,
        _b: DdNode,
        _num_vars: i32,
        _threshold: i32,
        _quality1: f64,
        _quality0: f64,
    ) -> Option<DdNode> {
        unimplemented_feature("Cudd_BiasedUnderApprox");
        None
    }
    /// `Cudd_SubsetHeavyBranch` (G5, cuddSubsetHB.c).
    fn subset_heavy_branch(&mut self, _f: DdNode, _num_vars: i32, _threshold: i32) -> Option<DdNode> {
        unimplemented_feature("Cudd_SubsetHeavyBranch");
        None
    }
    /// `Cudd_SubsetShortPaths` (G5, cuddSubsetSP.c).
    fn subset_short_paths(&mut self, _f: DdNode, _num_vars: i32, _threshold: i32, _hardlimit: i32) -> Option<DdNode> {
        unimplemented_feature("Cudd_SubsetShortPaths");
        None
    }
    /// `Cudd_bddApproxConjDecomp` (G5, cuddDecomp.c): the conjuncts (C's
    /// return value is their number, 0 on failure).
    fn bdd_approx_conj_decomp(&mut self, _f: DdNode) -> Option<Vec<DdNode>> {
        unimplemented_feature("Cudd_bddApproxConjDecomp");
        None
    }
    /// `Cudd_bddIterConjDecomp` (G5, cuddDecomp.c).
    fn bdd_iter_conj_decomp(&mut self, _f: DdNode) -> Option<Vec<DdNode>> {
        unimplemented_feature("Cudd_bddIterConjDecomp");
        None
    }
    /// `Cudd_bddGenConjDecomp` (G5, cuddDecomp.c).
    fn bdd_gen_conj_decomp(&mut self, _f: DdNode) -> Option<Vec<DdNode>> {
        unimplemented_feature("Cudd_bddGenConjDecomp");
        None
    }
    /// `Cudd_bddVarConjDecomp` (G5, cuddDecomp.c).
    fn bdd_var_conj_decomp(&mut self, _f: DdNode) -> Option<Vec<DdNode>> {
        unimplemented_feature("Cudd_bddVarConjDecomp");
        None
    }
    /// `Cudd_BddToAdd` (G3, cuddBridge.c).
    fn bdd_to_add(&mut self, _b: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_BddToAdd");
        None
    }
    /// `Cudd_addIte` (G3, cuddAddIte.c).
    fn add_ite(&mut self, _f: DdNode, _g: DdNode, _h: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_addIte");
        None
    }
    /// `Cudd_addXeqy` (G1, cuddPriority.c); `N` is the slice length.
    fn add_xeqy(&mut self, _x: &[DdNode], _y: &[DdNode]) -> Option<DdNode> {
        unimplemented_feature("Cudd_addXeqy");
        None
    }
    /// `Cudd_addTriangle` (G3, cuddAddMatMult.c); `nz` is the slice length.
    fn add_triangle(&mut self, _f: DdNode, _g: DdNode, _z: &[DdNode]) -> Option<DdNode> {
        unimplemented_feature("Cudd_addTriangle");
        None
    }
    /// `Cudd_addOuterSum` (G3, cuddAddMatMult.c).
    fn add_outer_sum(&mut self, _m: DdNode, _r: DdNode, _c: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_addOuterSum");
        None
    }
    /// `Cudd_addSwapVariables` (G1, cuddCompose.c); `n` is the slice length.
    fn add_swap_variables(&mut self, _f: DdNode, _x: &[DdNode], _y: &[DdNode]) -> Option<DdNode> {
        unimplemented_feature("Cudd_addSwapVariables");
        None
    }
    /// `Cudd_addApply` (G3, cuddAddApply.c).
    fn add_apply(&mut self, _op: DdAop, _f: DdNode, _g: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_addApply");
        None
    }
    /// `Cudd_addMinimum` (G3, cuddAddApply.c), an `addApply` operator.
    fn add_minimum(&mut self, _f: &mut DdNode, _g: &mut DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_addMinimum");
        None
    }
    /// `Cudd_addDiff` (G3, cuddAddApply.c), an `addApply` operator.
    fn add_diff(&mut self, _f: &mut DdNode, _g: &mut DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_addDiff");
        None
    }
    /// `Cudd_Xeqy` (G1, cuddPriority.c); `N` is the slice length.
    fn xeqy(&mut self, _x: &[DdNode], _y: &[DdNode]) -> Option<DdNode> {
        unimplemented_feature("Cudd_Xeqy");
        None
    }
    /// `Cudd_Dxygtdxz` (G1, cuddPriority.c); `N` is the slice length.
    fn dxygtdxz(&mut self, _x: &[DdNode], _y: &[DdNode], _z: &[DdNode]) -> Option<DdNode> {
        unimplemented_feature("Cudd_Dxygtdxz");
        None
    }
    /// `Cudd_Dxygtdyz` (G1, cuddPriority.c); `N` is the slice length.
    fn dxygtdyz(&mut self, _x: &[DdNode], _y: &[DdNode], _z: &[DdNode]) -> Option<DdNode> {
        unimplemented_feature("Cudd_Dxygtdyz");
        None
    }
    /// `Cudd_bddAdjPermuteX` (G1, cuddPriority.c); `n` is the slice length.
    fn bdd_adj_permute_x(&mut self, _b: DdNode, _x: &[DdNode]) -> Option<DdNode> {
        unimplemented_feature("Cudd_bddAdjPermuteX");
        None
    }
    /// `Cudd_addFindMin` (G3, cuddAddFind.c).
    fn add_find_min(&mut self, _f: DdNode) -> Option<DdNode> {
        unimplemented_feature("Cudd_addFindMin");
        None
    }
}

/// C's `DD_AOP`, `DdNode *(*)(DdManager *, DdNode **, DdNode **)`: the
/// operator argument of `Cudd_addApply` (shape expected from G3).
pub type DdAop = fn(&mut DdManager, &mut DdNode, &mut DdNode) -> Option<DdNode>;

impl Pending for DdManager {}
