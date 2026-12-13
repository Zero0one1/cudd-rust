//! Adapters and checks for `spec::bdd`.

use std::os::raw::{c_int, c_uint, c_void};

use spec::bdd::{self as s, Clause};
use spec::{Cube, Tt};

use crate::cimpl::{CImpl, CNode};
use crate::ffi::*;
use crate::gen::{self, Rng};
use crate::harness::{for_cases, Cfg, Check, Stats};
use crate::imp::DdImpl;

// Declarations not present in `ffi.rs`.
extern "C" {
    fn Cudd_ShuffleHeap(table: *mut DdManager, permutation: *mut c_int) -> c_int;
    fn Cudd_PrioritySelect(
        dd: *mut DdManager,
        R: *mut DdNode,
        x: *mut *mut DdNode,
        y: *mut *mut DdNode,
        z: *mut *mut DdNode,
        Pi: *mut DdNode,
        n: c_int,
        Pifunc: Option<DdPrfp>,
    ) -> *mut DdNode;
    fn malloc(size: usize) -> *mut c_void;
}

/// `DD_NON_CONSTANT` of `cuddInt.h`.
const DD_NON_CONSTANT: *mut DdNode = 1 as *mut DdNode;

/// Operations of `spec::bdd` that an implementation under test provides.
///
/// Arguments that are "cubes" in C are passed as BDD handles; arrays of variables as
/// slices of variable indices. `None` results are C's `NULL`.
pub trait BddOps: DdImpl {
    /// `Cudd_bddNewVar` (returns the projection function of the new variable).
    fn bdd_new_var(&mut self) -> Option<Self::Bdd>;
    /// `Cudd_NodeReadIndex` of a (regular) BDD node: index of its top variable.
    fn bdd_top_index(&self, f: Self::Bdd) -> usize;
    /// `Cudd_bddIsVar`.
    fn bdd_is_var(&mut self, f: Self::Bdd) -> bool;
    /// `Cudd_bddTransfer` into a fresh manager with the same number of variables whose
    /// order is `dest_order` (`order[level] = index`); the result is read back there.
    fn bdd_transfer(&mut self, f: Self::Bdd, dest_order: &[usize]) -> Option<Tt>;

    /// `Cudd_bddIteLimit`.
    fn bdd_ite_limit(&mut self, f: Self::Bdd, g: Self::Bdd, h: Self::Bdd, limit: u32) -> Option<Self::Bdd>;
    /// `Cudd_bddIteConstant`; `None` = `DD_NON_CONSTANT`.
    fn bdd_ite_constant(&mut self, f: Self::Bdd, g: Self::Bdd, h: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddIntersect`.
    fn bdd_intersect(&mut self, f: Self::Bdd, g: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddAnd`.
    fn bdd_and(&mut self, f: Self::Bdd, g: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddAndLimit`.
    fn bdd_and_limit(&mut self, f: Self::Bdd, g: Self::Bdd, limit: u32) -> Option<Self::Bdd>;
    /// `Cudd_bddOr`.
    fn bdd_or(&mut self, f: Self::Bdd, g: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddOrLimit`.
    fn bdd_or_limit(&mut self, f: Self::Bdd, g: Self::Bdd, limit: u32) -> Option<Self::Bdd>;
    /// `Cudd_bddNand`.
    fn bdd_nand(&mut self, f: Self::Bdd, g: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddNor`.
    fn bdd_nor(&mut self, f: Self::Bdd, g: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddXor`.
    fn bdd_xor(&mut self, f: Self::Bdd, g: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddXnor`.
    fn bdd_xnor(&mut self, f: Self::Bdd, g: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddXnorLimit`.
    fn bdd_xnor_limit(&mut self, f: Self::Bdd, g: Self::Bdd, limit: u32) -> Option<Self::Bdd>;
    /// `Cudd_bddLeq`.
    fn bdd_leq(&mut self, f: Self::Bdd, g: Self::Bdd) -> bool;

    /// `Cudd_bddExistAbstract`.
    fn bdd_exist_abstract(&mut self, f: Self::Bdd, cube: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddExistAbstractLimit`.
    fn bdd_exist_abstract_limit(&mut self, f: Self::Bdd, cube: Self::Bdd, limit: u32) -> Option<Self::Bdd>;
    /// `Cudd_bddXorExistAbstract`.
    fn bdd_xor_exist_abstract(&mut self, f: Self::Bdd, g: Self::Bdd, cube: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddUnivAbstract`.
    fn bdd_univ_abstract(&mut self, f: Self::Bdd, cube: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddBooleanDiff`.
    fn bdd_boolean_diff(&mut self, f: Self::Bdd, x: usize) -> Option<Self::Bdd>;
    /// `Cudd_bddVarIsDependent` (`var` = projection function of the variable).
    fn bdd_var_is_dependent(&mut self, f: Self::Bdd, var: Self::Bdd) -> bool;
    /// `Cudd_bddAndAbstract`.
    fn bdd_and_abstract(&mut self, f: Self::Bdd, g: Self::Bdd, cube: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddAndAbstractLimit`.
    fn bdd_and_abstract_limit(&mut self, f: Self::Bdd, g: Self::Bdd, cube: Self::Bdd, limit: u32) -> Option<Self::Bdd>;

    /// `Cudd_Cofactor`.
    fn cofactor(&mut self, f: Self::Bdd, g: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_CheckCube`.
    fn check_cube(&mut self, g: Self::Bdd) -> bool;
    /// `Cudd_VarsAreSymmetric`.
    fn vars_are_symmetric(&mut self, f: Self::Bdd, i: usize, j: usize) -> bool;

    /// `Cudd_bddCompose`.
    fn bdd_compose(&mut self, f: Self::Bdd, g: Self::Bdd, v: usize) -> Option<Self::Bdd>;
    /// `Cudd_bddPermute`.
    fn bdd_permute(&mut self, f: Self::Bdd, permut: &[usize]) -> Option<Self::Bdd>;
    /// `Cudd_SetVarMap` (x, y given as variable indices).
    fn set_var_map(&mut self, x: &[usize], y: &[usize]) -> bool;
    /// `Cudd_bddVarMap`.
    fn bdd_var_map(&mut self, f: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddSwapVariables`.
    fn bdd_swap_variables(&mut self, f: Self::Bdd, x: &[usize], y: &[usize]) -> Option<Self::Bdd>;
    /// `Cudd_bddAdjPermuteX`.
    fn bdd_adj_permute_x(&mut self, f: Self::Bdd, x: &[usize]) -> Option<Self::Bdd>;
    /// `Cudd_bddVectorCompose`.
    fn bdd_vector_compose(&mut self, f: Self::Bdd, vector: &[Self::Bdd]) -> Option<Self::Bdd>;

    /// `Cudd_bddLiteralSetIntersection`.
    fn bdd_literal_set_intersection(&mut self, f: Self::Bdd, g: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_FindEssential`.
    fn find_essential(&mut self, f: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddIsVarEssential`.
    fn bdd_is_var_essential(&mut self, f: Self::Bdd, id: usize, phase: bool) -> bool;
    /// `Cudd_FindTwoLiteralClauses`, enumerated with `Cudd_ReadIthClause`.
    fn find_two_literal_clauses(&mut self, f: Self::Bdd) -> Option<Vec<Clause>>;

    /// `Cudd_bddCorrelation`.
    fn bdd_correlation(&mut self, f: Self::Bdd, g: Self::Bdd) -> f64;
    /// `Cudd_bddCorrelationWeights`.
    fn bdd_correlation_weights(&mut self, f: Self::Bdd, g: Self::Bdd, prob: &[f64]) -> f64;

    /// `Cudd_Xgty` (z unused, passed as y).
    fn xgty(&mut self, x: &[usize], y: &[usize]) -> Option<Self::Bdd>;
    /// `Cudd_Xeqy`.
    fn xeqy(&mut self, x: &[usize], y: &[usize]) -> Option<Self::Bdd>;
    /// `Cudd_Dxygtdxz`.
    fn dxygtdxz(&mut self, x: &[usize], y: &[usize], z: &[usize]) -> Option<Self::Bdd>;
    /// `Cudd_Dxygtdyz`.
    fn dxygtdyz(&mut self, x: &[usize], y: &[usize], z: &[usize]) -> Option<Self::Bdd>;
    /// `Cudd_Inequality`.
    fn inequality(&mut self, c: i32, x: &[usize], y: &[usize]) -> Option<Self::Bdd>;
    /// `Cudd_Disequality`.
    fn disequality(&mut self, c: i32, x: &[usize], y: &[usize]) -> Option<Self::Bdd>;
    /// `Cudd_bddInterval`.
    fn bdd_interval(&mut self, x: &[usize], lower: u32, upper: u32) -> Option<Self::Bdd>;
    /// `Cudd_CProjection`.
    fn c_projection(&mut self, r: Self::Bdd, y: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_PrioritySelect` with `Pi = NULL`, `Pifunc = Cudd_Xgty` and explicit `z`.
    fn priority_select_xgty(&mut self, r: Self::Bdd, x: &[usize], y: &[usize], z: &[usize]) -> Option<Self::Bdd>;
    /// `Cudd_MinHammingDist` (`minterm[i]` in {0,1} for each variable).
    fn min_hamming_dist(&mut self, f: Self::Bdd, minterm: &[i32], upper: i32) -> i32;
    /// `Cudd_bddClosestCube`: the cube and the distance.
    fn bdd_closest_cube(&mut self, f: Self::Bdd, g: Self::Bdd) -> Option<(Self::Bdd, i32)>;

    /// `Cudd_SolveEqn` with `n` = number of variables of the cube `y`:
    /// (consistency condition, G, yIndex).
    fn solve_eqn(&mut self, f: Self::Bdd, y: Self::Bdd, n: usize) -> Option<(Self::Bdd, Vec<Self::Bdd>, Vec<usize>)>;
    /// `Cudd_VerifySol`.
    fn verify_sol(&mut self, f: Self::Bdd, g: &[Self::Bdd], y_index: &[usize]) -> Option<Self::Bdd>;
}

fn int_array(xs: &[usize]) -> Vec<c_int> {
    xs.iter().map(|&x| x as c_int).collect()
}

impl CImpl {
    fn vars_of(&mut self, xs: &[usize]) -> Vec<*mut DdNode> {
        xs.iter().map(|&i| self.bdd_ith_var(i).0).collect()
    }
    fn bin(&mut self, f: unsafe extern "C" fn(*mut DdManager, *mut DdNode, *mut DdNode) -> *mut DdNode, a: CNode, b: CNode) -> Option<CNode> {
        // SAFETY: live nodes of this manager.
        let r = unsafe { f(self.dd, a.0, b.0) };
        self.keep(r)
    }
    fn bin_limit(
        &mut self,
        f: unsafe extern "C" fn(*mut DdManager, *mut DdNode, *mut DdNode, c_uint) -> *mut DdNode,
        a: CNode,
        b: CNode,
        limit: u32,
    ) -> Option<CNode> {
        // SAFETY: live nodes of this manager.
        let r = unsafe { f(self.dd, a.0, b.0, limit) };
        self.keep(r)
    }
}

impl BddOps for CImpl {
    fn bdd_new_var(&mut self) -> Option<CNode> {
        // SAFETY: valid manager.
        let r = unsafe { Cudd_bddNewVar(self.dd) };
        self.keep(r)
    }
    fn bdd_top_index(&self, f: CNode) -> usize {
        // SAFETY: live node.
        unsafe { Cudd_NodeReadIndex(Cudd_Regular(f.0)) as usize }
    }
    fn bdd_is_var(&mut self, f: CNode) -> bool {
        // SAFETY: live node. (Cudd_bddIsVar does not regularize its argument; for a
        // complemented pointer it reads the node at an odd address, see AMBIGUITIES B-21.)
        unsafe { Cudd_bddIsVar(self.dd, f.0) != 0 }
    }
    fn bdd_transfer(&mut self, f: CNode, dest_order: &[usize]) -> Option<Tt> {
        let mut dest = CImpl::new(self.nvars(), 0);
        let mut perm = int_array(dest_order);
        // SAFETY: valid manager, permutation of all its variables.
        let ok = unsafe { Cudd_ShuffleHeap(dest.dd, perm.as_mut_ptr()) };
        assert_eq!(ok, 1, "Cudd_ShuffleHeap failed");
        assert_eq!(dest.order(), dest_order);
        // SAFETY: f is live in self.dd; dest.dd is a distinct live manager.
        let r = unsafe { Cudd_bddTransfer(self.dd, dest.dd, f.0) };
        let r = dest.keep(r)?;
        let t = dest.bdd_to_tt(r);
        if let Err(e) = dest.check_invariants() {
            panic!("destination manager invariants after Cudd_bddTransfer: {e}");
        }
        Some(t)
    }

    fn bdd_ite_limit(&mut self, f: CNode, g: CNode, h: CNode, limit: u32) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddIteLimit(self.dd, f.0, g.0, h.0, limit) };
        self.keep(r)
    }
    fn bdd_ite_constant(&mut self, f: CNode, g: CNode, h: CNode) -> Option<CNode> {
        // SAFETY: live nodes; no new nodes are created.
        let r = unsafe { Cudd_bddIteConstant(self.dd, f.0, g.0, h.0) };
        assert!(!r.is_null(), "Cudd_bddIteConstant returned NULL");
        if r == DD_NON_CONSTANT {
            None
        } else {
            self.keep(r)
        }
    }
    fn bdd_intersect(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.bin(Cudd_bddIntersect, f, g)
    }
    fn bdd_and(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.bin(Cudd_bddAnd, f, g)
    }
    fn bdd_and_limit(&mut self, f: CNode, g: CNode, limit: u32) -> Option<CNode> {
        self.bin_limit(Cudd_bddAndLimit, f, g, limit)
    }
    fn bdd_or(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.bin(Cudd_bddOr, f, g)
    }
    fn bdd_or_limit(&mut self, f: CNode, g: CNode, limit: u32) -> Option<CNode> {
        self.bin_limit(Cudd_bddOrLimit, f, g, limit)
    }
    fn bdd_nand(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.bin(Cudd_bddNand, f, g)
    }
    fn bdd_nor(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.bin(Cudd_bddNor, f, g)
    }
    fn bdd_xor(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.bin(Cudd_bddXor, f, g)
    }
    fn bdd_xnor(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.bin(Cudd_bddXnor, f, g)
    }
    fn bdd_xnor_limit(&mut self, f: CNode, g: CNode, limit: u32) -> Option<CNode> {
        self.bin_limit(Cudd_bddXnorLimit, f, g, limit)
    }
    fn bdd_leq(&mut self, f: CNode, g: CNode) -> bool {
        // SAFETY: live nodes.
        unsafe { Cudd_bddLeq(self.dd, f.0, g.0) != 0 }
    }

    fn bdd_exist_abstract(&mut self, f: CNode, cube: CNode) -> Option<CNode> {
        self.bin(Cudd_bddExistAbstract, f, cube)
    }
    fn bdd_exist_abstract_limit(&mut self, f: CNode, cube: CNode, limit: u32) -> Option<CNode> {
        self.bin_limit(Cudd_bddExistAbstractLimit, f, cube, limit)
    }
    fn bdd_xor_exist_abstract(&mut self, f: CNode, g: CNode, cube: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddXorExistAbstract(self.dd, f.0, g.0, cube.0) };
        self.keep(r)
    }
    fn bdd_univ_abstract(&mut self, f: CNode, cube: CNode) -> Option<CNode> {
        self.bin(Cudd_bddUnivAbstract, f, cube)
    }
    fn bdd_boolean_diff(&mut self, f: CNode, x: usize) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_bddBooleanDiff(self.dd, f.0, x as c_int) };
        self.keep(r)
    }
    fn bdd_var_is_dependent(&mut self, f: CNode, var: CNode) -> bool {
        // SAFETY: live nodes; var is a projection function.
        unsafe { Cudd_bddVarIsDependent(self.dd, f.0, var.0) != 0 }
    }
    fn bdd_and_abstract(&mut self, f: CNode, g: CNode, cube: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddAndAbstract(self.dd, f.0, g.0, cube.0) };
        self.keep(r)
    }
    fn bdd_and_abstract_limit(&mut self, f: CNode, g: CNode, cube: CNode, limit: u32) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddAndAbstractLimit(self.dd, f.0, g.0, cube.0, limit) };
        self.keep(r)
    }

    fn cofactor(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.bin(Cudd_Cofactor, f, g)
    }
    fn check_cube(&mut self, g: CNode) -> bool {
        // SAFETY: live node.
        unsafe { Cudd_CheckCube(self.dd, g.0) != 0 }
    }
    fn vars_are_symmetric(&mut self, f: CNode, i: usize, j: usize) -> bool {
        // SAFETY: live node.
        unsafe { Cudd_VarsAreSymmetric(self.dd, f.0, i as c_int, j as c_int) != 0 }
    }

    fn bdd_compose(&mut self, f: CNode, g: CNode, v: usize) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddCompose(self.dd, f.0, g.0, v as c_int) };
        self.keep(r)
    }
    fn bdd_permute(&mut self, f: CNode, permut: &[usize]) -> Option<CNode> {
        let mut p = int_array(permut);
        // SAFETY: one entry per variable in the manager.
        let r = unsafe { Cudd_bddPermute(self.dd, f.0, p.as_mut_ptr()) };
        self.keep(r)
    }
    fn set_var_map(&mut self, x: &[usize], y: &[usize]) -> bool {
        let (mut xv, mut yv) = (self.vars_of(x), self.vars_of(y));
        // SAFETY: arrays of x.len() projection functions.
        unsafe { Cudd_SetVarMap(self.dd, xv.as_mut_ptr(), yv.as_mut_ptr(), x.len() as c_int) != 0 }
    }
    fn bdd_var_map(&mut self, f: CNode) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_bddVarMap(self.dd, f.0) };
        self.keep(r)
    }
    fn bdd_swap_variables(&mut self, f: CNode, x: &[usize], y: &[usize]) -> Option<CNode> {
        let (mut xv, mut yv) = (self.vars_of(x), self.vars_of(y));
        // SAFETY: arrays of x.len() projection functions.
        let r = unsafe { Cudd_bddSwapVariables(self.dd, f.0, xv.as_mut_ptr(), yv.as_mut_ptr(), x.len() as c_int) };
        self.keep(r)
    }
    fn bdd_adj_permute_x(&mut self, f: CNode, x: &[usize]) -> Option<CNode> {
        let mut xv = self.vars_of(x);
        // SAFETY: array of x.len() projection functions.
        let r = unsafe { Cudd_bddAdjPermuteX(self.dd, f.0, xv.as_mut_ptr(), x.len() as c_int) };
        self.keep(r)
    }
    fn bdd_vector_compose(&mut self, f: CNode, vector: &[CNode]) -> Option<CNode> {
        let mut v: Vec<*mut DdNode> = vector.iter().map(|c| c.0).collect();
        // SAFETY: one live BDD per variable.
        let r = unsafe { Cudd_bddVectorCompose(self.dd, f.0, v.as_mut_ptr()) };
        self.keep(r)
    }

    fn bdd_literal_set_intersection(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.bin(Cudd_bddLiteralSetIntersection, f, g)
    }
    fn find_essential(&mut self, f: CNode) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_FindEssential(self.dd, f.0) };
        self.keep(r)
    }
    fn bdd_is_var_essential(&mut self, f: CNode, id: usize, phase: bool) -> bool {
        // SAFETY: live node.
        unsafe { Cudd_bddIsVarEssential(self.dd, f.0, id as c_int, phase as c_int) != 0 }
    }
    fn find_two_literal_clauses(&mut self, f: CNode) -> Option<Vec<Clause>> {
        // SAFETY: live node; the result is freed with Cudd_tlcInfoFree.
        let t = unsafe { Cudd_FindTwoLiteralClauses(self.dd, f.0) };
        if t.is_null() {
            return None;
        }
        let mut out = Vec::new();
        let n = self.nvars();
        for i in 0.. {
            let (mut v1, mut v2, mut p1, mut p2) = (0u32, 0u32, 0, 0);
            // SAFETY: valid clause set and out-pointers.
            if unsafe { Cudd_ReadIthClause(t, i, &mut v1, &mut v2, &mut p1, &mut p2) } == 0 {
                break;
            }
            // phase 1 = complemented literal; var2 = CUDD_MAXINDEX for one-literal clauses.
            let a = (v1 as usize, p1 == 0);
            let b = if (v2 as usize) < n { Some((v2 as usize, p2 == 0)) } else { None };
            out.push(Clause { a, b });
        }
        // SAFETY: allocated by Cudd_FindTwoLiteralClauses.
        unsafe { Cudd_tlcInfoFree(t) };
        Some(out)
    }

    fn bdd_correlation(&mut self, f: CNode, g: CNode) -> f64 {
        // SAFETY: live nodes.
        unsafe { Cudd_bddCorrelation(self.dd, f.0, g.0) }
    }
    fn bdd_correlation_weights(&mut self, f: CNode, g: CNode, prob: &[f64]) -> f64 {
        let mut p = prob.to_vec();
        // SAFETY: one probability per variable.
        unsafe { Cudd_bddCorrelationWeights(self.dd, f.0, g.0, p.as_mut_ptr()) }
    }

    fn xgty(&mut self, x: &[usize], y: &[usize]) -> Option<CNode> {
        let (mut xv, mut yv) = (self.vars_of(x), self.vars_of(y));
        let mut zv = yv.clone();
        // SAFETY: arrays of N projection functions.
        let r = unsafe { Cudd_Xgty(self.dd, x.len() as c_int, zv.as_mut_ptr(), xv.as_mut_ptr(), yv.as_mut_ptr()) };
        self.keep(r)
    }
    fn xeqy(&mut self, x: &[usize], y: &[usize]) -> Option<CNode> {
        let (mut xv, mut yv) = (self.vars_of(x), self.vars_of(y));
        // SAFETY: arrays of N projection functions.
        let r = unsafe { Cudd_Xeqy(self.dd, x.len() as c_int, xv.as_mut_ptr(), yv.as_mut_ptr()) };
        self.keep(r)
    }
    fn dxygtdxz(&mut self, x: &[usize], y: &[usize], z: &[usize]) -> Option<CNode> {
        let (mut xv, mut yv, mut zv) = (self.vars_of(x), self.vars_of(y), self.vars_of(z));
        // SAFETY: arrays of N projection functions.
        let r = unsafe { Cudd_Dxygtdxz(self.dd, x.len() as c_int, xv.as_mut_ptr(), yv.as_mut_ptr(), zv.as_mut_ptr()) };
        self.keep(r)
    }
    fn dxygtdyz(&mut self, x: &[usize], y: &[usize], z: &[usize]) -> Option<CNode> {
        let (mut xv, mut yv, mut zv) = (self.vars_of(x), self.vars_of(y), self.vars_of(z));
        // SAFETY: arrays of N projection functions.
        let r = unsafe { Cudd_Dxygtdyz(self.dd, x.len() as c_int, xv.as_mut_ptr(), yv.as_mut_ptr(), zv.as_mut_ptr()) };
        self.keep(r)
    }
    fn inequality(&mut self, c: i32, x: &[usize], y: &[usize]) -> Option<CNode> {
        let (mut xv, mut yv) = (self.vars_of(x), self.vars_of(y));
        // SAFETY: arrays of N projection functions.
        let r = unsafe { Cudd_Inequality(self.dd, x.len() as c_int, c, xv.as_mut_ptr(), yv.as_mut_ptr()) };
        self.keep(r)
    }
    fn disequality(&mut self, c: i32, x: &[usize], y: &[usize]) -> Option<CNode> {
        let (mut xv, mut yv) = (self.vars_of(x), self.vars_of(y));
        // SAFETY: arrays of N projection functions.
        let r = unsafe { Cudd_Disequality(self.dd, x.len() as c_int, c, xv.as_mut_ptr(), yv.as_mut_ptr()) };
        self.keep(r)
    }
    fn bdd_interval(&mut self, x: &[usize], lower: u32, upper: u32) -> Option<CNode> {
        let mut xv = self.vars_of(x);
        // SAFETY: array of N projection functions.
        let r = unsafe { Cudd_bddInterval(self.dd, x.len() as c_int, xv.as_mut_ptr(), lower, upper) };
        self.keep(r)
    }
    fn c_projection(&mut self, r: CNode, y: CNode) -> Option<CNode> {
        self.bin(Cudd_CProjection, r, y)
    }
    fn priority_select_xgty(&mut self, r: CNode, x: &[usize], y: &[usize], z: &[usize]) -> Option<CNode> {
        let (mut xv, mut yv, mut zv) = (self.vars_of(x), self.vars_of(y), self.vars_of(z));
        // SAFETY: arrays of n projection functions; Cudd_Xgty has the DD_PRFP interface.
        let res = unsafe {
            Cudd_PrioritySelect(
                self.dd,
                r.0,
                xv.as_mut_ptr(),
                yv.as_mut_ptr(),
                zv.as_mut_ptr(),
                std::ptr::null_mut(),
                x.len() as c_int,
                Some(Cudd_Xgty),
            )
        };
        self.keep(res)
    }
    fn min_hamming_dist(&mut self, f: CNode, minterm: &[i32], upper: i32) -> i32 {
        let mut m = minterm.to_vec();
        // SAFETY: one entry per variable.
        unsafe { Cudd_MinHammingDist(self.dd, f.0, m.as_mut_ptr(), upper) }
    }
    fn bdd_closest_cube(&mut self, f: CNode, g: CNode) -> Option<(CNode, i32)> {
        let mut d: c_int = -1;
        // SAFETY: live nodes, valid out-pointer.
        let r = unsafe { Cudd_bddClosestCube(self.dd, f.0, g.0, &mut d) };
        self.keep(r).map(|c| (c, d))
    }

    fn solve_eqn(&mut self, f: CNode, y: CNode, n: usize) -> Option<(CNode, Vec<CNode>, Vec<usize>)> {
        let mut g: Vec<*mut DdNode> = vec![std::ptr::null_mut(); n.max(1)];
        let mut yidx: *mut c_int = std::ptr::null_mut();
        // SAFETY: G has room for n entries; yIndex is allocated by C (freed below).
        let r = unsafe { Cudd_SolveEqn(self.dd, f.0, y.0, g.as_mut_ptr(), &mut yidx, n as c_int) };
        let idx: Vec<usize> = if yidx.is_null() {
            vec![]
        } else {
            // SAFETY: yIndex has n entries, allocated with malloc.
            let v = (0..n).map(|i| unsafe { *yidx.add(i) } as usize).collect();
            unsafe { free(yidx as *mut c_void) };
            v
        };
        let r = self.keep(r)?;
        // The components of G are returned already referenced.
        let gs: Option<Vec<CNode>> = g[..n].iter().map(|&p| self.adopt(p)).collect();
        Some((r, gs?, idx))
    }
    fn verify_sol(&mut self, f: CNode, g: &[CNode], y_index: &[usize]) -> Option<CNode> {
        let n = g.len();
        let mut gv: Vec<*mut DdNode> = g.iter().map(|c| c.0).collect();
        // Cudd_VerifySol frees yIndex: it must come from malloc.
        // SAFETY: malloc of n.max(1) ints, filled before the call.
        let yidx = unsafe { malloc(std::mem::size_of::<c_int>() * n.max(1)) } as *mut c_int;
        assert!(!yidx.is_null());
        for (i, &v) in y_index.iter().enumerate() {
            // SAFETY: in bounds.
            unsafe { *yidx.add(i) = v as c_int };
        }
        // SAFETY: live nodes, arrays of n entries.
        let r = unsafe { Cudd_VerifySol(self.dd, f.0, gv.as_mut_ptr(), yidx, n as c_int) };
        self.keep(r)
    }
}

// ---------------------------------------------------------------------------
// Checks
// ---------------------------------------------------------------------------

/// All checks of this category, instantiated for implementation `I`.
pub fn checks<I: BddOps>() -> Vec<Check> {
    vec![
        ("dag_size", check_dag_sizes::<I>),
        ("constants_vars", check_constants_vars::<I>),
        ("bdd_new_var", check_new_var::<I>),
        ("bdd_is_var", check_is_var::<I>),
        ("bdd_transfer", check_transfer::<I>),
        ("bdd_ite", check_bdd_ite::<I>),
        ("bdd_ite_limit", check_ite_limit::<I>),
        ("bdd_ite_constant", check_ite_constant::<I>),
        ("bdd_intersect", check_intersect::<I>),
        ("bdd_and", check_bdd_and::<I>),
        ("bdd_or", check_bdd_or::<I>),
        ("bdd_nand", check_bdd_nand::<I>),
        ("bdd_nor", check_bdd_nor::<I>),
        ("bdd_xor", check_bdd_xor::<I>),
        ("bdd_xnor", check_bdd_xnor::<I>),
        ("bdd_and_limit", check_and_limit::<I>),
        ("bdd_or_limit", check_or_limit::<I>),
        ("bdd_xnor_limit", check_xnor_limit::<I>),
        ("limit/uint_max", check_limit_uint_max::<I>),
        ("bdd_leq", check_leq::<I>),
        ("bdd_exist_abstract", check_exist_abstract::<I>),
        ("bdd_exist_abstract_limit", check_exist_abstract_limit::<I>),
        ("bdd_xor_exist_abstract", check_xor_exist_abstract::<I>),
        ("bdd_univ_abstract", check_univ_abstract::<I>),
        ("bdd_abstract/noncube", check_abstract_noncube::<I>),
        ("bdd_boolean_diff", check_boolean_diff::<I>),
        ("bdd_var_is_dependent", check_var_is_dependent::<I>),
        ("bdd_and_abstract", check_and_abstract::<I>),
        ("bdd_and_abstract_limit", check_and_abstract_limit::<I>),
        ("cofactor", check_cofactor::<I>),
        ("check_cube", check_check_cube::<I>),
        ("vars_are_symmetric", check_vars_are_symmetric::<I>),
        ("bdd_compose", check_compose::<I>),
        ("bdd_permute", check_permute::<I>),
        ("bdd_var_map", check_var_map::<I>),
        ("bdd_swap_variables", check_swap_variables::<I>),
        ("bdd_adj_permute_x", check_adj_permute_x::<I>),
        ("bdd_vector_compose", check_vector_compose::<I>),
        ("bdd_literal_set_intersection", check_literal_set_intersection::<I>),
        ("find_essential", check_find_essential::<I>),
        ("bdd_is_var_essential", check_is_var_essential::<I>),
        ("find_two_literal_clauses", check_two_literal_clauses::<I>),
        ("bdd_correlation", check_correlation::<I>),
        ("bdd_correlation_weights", check_correlation_weights::<I>),
        ("xgty", check_xgty_xeqy::<I>),
        ("dxygtdxz", check_dxy::<I>),
        ("inequality", check_inequality::<I>),
        ("bdd_interval", check_interval::<I>),
        ("c_projection", check_c_projection::<I>),
        ("priority_select", check_priority_select::<I>),
        ("min_hamming_dist", check_min_hamming_dist::<I>),
        ("bdd_closest_cube", check_closest_cube::<I>),
        ("solve_eqn", check_solve_eqn::<I>),
    ]
}

fn rd<I: DdImpl>(d: &I, r: Option<I::Bdd>) -> Option<Tt> {
    r.map(|x| d.bdd_to_tt(x))
}

/// Two random functions; with some probability correlated (`g = f`, `g = f'`,
/// `g <= f`) to hit the terminal cases of the algorithms.
fn pair(r: &mut Rng, n: usize) -> (Tt, Tt) {
    let f = gen::tt(r, n);
    let g = match r.below(8) {
        0 => f.clone(),
        1 => f.not(),
        2 => f.and(&gen::tt(r, n)),
        _ => gen::tt(r, n),
    };
    (f, g)
}

/// A limit for the `*Limit` variants; `BIG` must always succeed.
const BIG: u32 = 1 << 20;
fn limit(r: &mut Rng) -> u32 {
    *r.pick(&[0, 1, 3, 10, BIG])
}

/// `k` distinct random variable indices out of `0..n`.
fn distinct(r: &mut Rng, n: usize, k: usize) -> Vec<usize> {
    let p = r.perm(n);
    p[..k.min(n)].to_vec()
}

fn bits(m: u32, n: usize) -> Vec<i32> {
    (0..n).map(|i| (m >> i & 1) as i32).collect()
}

fn check_constants_vars<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "constants_vars", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let one = d.bdd_one();
        let zero = d.bdd_zero();
        let (t1, t0) = (d.bdd_to_tt(one), d.bdd_to_tt(zero));
        st.record("read_one", t1 == s::read_one(n), || format!("{tag} got {t1:?}"));
        st.record("read_logic_zero", t0 == s::read_logic_zero(n) && d.bdd_not(one) == zero, || format!("{tag} got {t0:?}"));
        if n > 0 {
            let i = r.below(n as u64) as usize;
            let v = d.bdd_ith_var(i);
            let t = d.bdd_to_tt(v);
            st.record("bdd_ith_var", t == s::bdd_ith_var(n, i), || format!("{tag} i={i} got {t:?}"));
        }
    });
}

fn check_new_var<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for n in 0..=cfg.nmax {
        let mut d = I::new(n, 0);
        let v = d.bdd_new_var();
        let ok = v.is_some_and(|v| d.bdd_top_index(v) == s::bdd_new_var(n) && d.bdd_is_var(v));
        st.record("bdd_new_var", ok, || format!("[bdd_new_var n={n}] got index {:?}", v.map(|v| d.bdd_top_index(v))));
        // a second call gets the next index
        let w = d.bdd_new_var();
        let ok = w.is_some_and(|w| d.bdd_top_index(w) == s::bdd_new_var(n + 1));
        st.record("bdd_new_var", ok, || format!("[bdd_new_var n={n}] second call index {:?}", w.map(|w| d.bdd_top_index(w))));
        let inv = d.check_invariants();
        st.record("bdd_new_var", inv.is_ok(), || format!("[bdd_new_var n={n}] invariants {inv:?}"));
    }
}

fn check_is_var<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_is_var", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = match r.below(3) {
            0 if n > 0 => Tt::var(n, r.below(n as u64) as usize),
            _ => gen::tt(r, n),
        };
        let bf = d.bdd_from_tt(&f);
        let got = d.bdd_is_var(bf);
        let want = s::bdd_is_var(&f);
        st.record("bdd_is_var", got == want, || format!("{tag} f={f:?} got={got} want={want}"));
    });
}

fn check_transfer<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_transfer", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let order = r.perm(n);
        let bf = d.bdd_from_tt(&f);
        let res = d.bdd_transfer(bf, &order);
        let want = s::bdd_transfer(&f);
        st.record("bdd_transfer", res.as_ref() == Some(&want), || format!("{tag} f={f:?} order={order:?} got={res:?}"));
    });
}

fn check_bdd_ite<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_ite", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g) = pair(r, n);
        let h = if r.chance(0.2) { g.not() } else { gen::tt(r, n) };
        let (bf, bg, bh) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g), d.bdd_from_tt(&h));
        let res = d.bdd_ite(bf, bg, bh).map(|x| d.bdd_to_tt(x));
        let want = s::bdd_ite(&f, &g, &h);
        st.record("bdd_ite", res.as_ref() == Some(&want), || format!("{tag} f={f:?} g={g:?} h={h:?} got={res:?} want={want:?}"));
    });
}

fn check_ite_limit<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_ite_limit", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g, h) = (gen::tt(r, n), gen::tt(r, n), gen::tt(r, n));
        let lim = limit(r);
        let (bf, bg, bh) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g), d.bdd_from_tt(&h));
        let res = d.bdd_ite_limit(bf, bg, bh, lim);
        let res = rd(d, res);
        let ok = s::bdd_ite_limit_ok(&f, &g, &h, res.as_ref()) && (lim != BIG || res.is_some());
        st.record("bdd_ite_limit", ok, || format!("{tag} f={f:?} g={g:?} h={h:?} limit={lim} got={res:?}"));
    });
}

fn check_ite_constant<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_ite_constant", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g) = pair(r, n);
        let h = match r.below(4) {
            0 => g.not(),
            1 => f.clone(),
            2 => Tt::constant(n, r.chance(0.5)),
            _ => gen::tt(r, n),
        };
        let (bf, bg, bh) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g), d.bdd_from_tt(&h));
        let res = d.bdd_ite_constant(bf, bg, bh);
        let res = rd(d, res);
        st.record("bdd_ite_constant", s::bdd_ite_constant_ok(&f, &g, &h, res.as_ref()), || {
            format!("{tag} f={f:?} g={g:?} h={h:?} got={res:?} (None = DD_NON_CONSTANT)")
        });
    });
}

fn check_intersect<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_intersect", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g) = pair(r, n);
        let (bf, bg) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g));
        let res = d.bdd_intersect(bf, bg);
        let res = rd(d, res);
        let ok = res.as_ref().is_some_and(|t| s::bdd_intersect_ok(&f, &g, t));
        st.record("bdd_intersect", ok, || format!("{tag} f={f:?} g={g:?} got={res:?}"));
    });
}

macro_rules! binop_check {
    ($fname:ident, $op:literal, $method:ident, $spec:path) => {
        fn $fname<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
            for_cases::<I>(cfg, st, $op, 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
                let n = d.nvars();
                let (f, g) = pair(r, n);
                let (bf, bg) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g));
                let res = d.$method(bf, bg);
        let res = rd(d, res);
                let want = $spec(&f, &g);
                st.record($op, res.as_ref() == Some(&want), || format!("{tag} f={f:?} g={g:?} got={res:?} want={want:?}"));
            });
        }
    };
}
binop_check!(check_bdd_and, "bdd_and", bdd_and, s::bdd_and);
binop_check!(check_bdd_or, "bdd_or", bdd_or, s::bdd_or);
binop_check!(check_bdd_nand, "bdd_nand", bdd_nand, s::bdd_nand);
binop_check!(check_bdd_nor, "bdd_nor", bdd_nor, s::bdd_nor);
binop_check!(check_bdd_xor, "bdd_xor", bdd_xor, s::bdd_xor);
binop_check!(check_bdd_xnor, "bdd_xnor", bdd_xnor, s::bdd_xnor);

macro_rules! limit_check {
    ($fname:ident, $op:literal, $method:ident, $spec:path) => {
        fn $fname<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
            for_cases::<I>(cfg, st, $op, 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
                let n = d.nvars();
                let (f, g) = pair(r, n);
                let lim = limit(r);
                let (bf, bg) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g));
                let res = d.$method(bf, bg, lim);
        let res = rd(d, res);
                let ok = $spec(&f, &g, res.as_ref()) && (lim != BIG || res.is_some());
                st.record($op, ok, || format!("{tag} f={f:?} g={g:?} limit={lim} got={res:?}"));
            });
        }
    };
}
limit_check!(check_and_limit, "bdd_and_limit", bdd_and_limit, s::bdd_and_limit_ok);
limit_check!(check_or_limit, "bdd_or_limit", bdd_or_limit, s::bdd_or_limit_ok);
limit_check!(check_xnor_limit, "bdd_xnor_limit", bdd_xnor_limit, s::bdd_xnor_limit_ok);

/// The `*Limit` functions with `limit = UINT_MAX` on 12-variable random functions (large
/// enough to exhaust CUDD's node free list): no computation here needs anywhere near
/// 2^32 new nodes, so the doc allows `NULL` only on memory blow-up (B-3).
/// Recorded as `<op>/uint_max`.
fn check_limit_uint_max<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    let n = 12;
    let mut d = I::new(n, 0);
    let mut r = Rng::derive(cfg.seed, "limit/uint_max", n as u64, 0);
    let lim = u32::MAX;
    for case in 0..8 {
        let tag = format!("[limit/uint_max n={n} case={case}]");
        let f = Tt::from_fn(n, |_| r.chance(0.5));
        let g = Tt::from_fn(n, |_| r.chance(0.5));
        let h = Tt::from_fn(n, |_| r.chance(0.5));
        let vars = r.mask(n, 0.3);
        let (bf, bg, bh, bc) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g), d.bdd_from_tt(&h), d.bdd_vars_cube(vars));
        let res = d.bdd_and_limit(bf, bg, lim);
        let res = rd(&d, res);
        st.record("bdd_and_limit/uint_max", res.as_ref() == Some(&s::bdd_and(&f, &g)), || format!("{tag} got NULL={}", res.is_none()));
        let res = d.bdd_or_limit(bf, bg, lim);
        let res = rd(&d, res);
        st.record("bdd_or_limit/uint_max", res.as_ref() == Some(&s::bdd_or(&f, &g)), || format!("{tag} got NULL={}", res.is_none()));
        let res = d.bdd_xnor_limit(bf, bg, lim);
        let res = rd(&d, res);
        st.record("bdd_xnor_limit/uint_max", res.as_ref() == Some(&s::bdd_xnor(&f, &g)), || format!("{tag} got NULL={}", res.is_none()));
        let res = d.bdd_ite_limit(bf, bg, bh, lim);
        let res = rd(&d, res);
        st.record("bdd_ite_limit/uint_max", res.as_ref() == Some(&s::bdd_ite(&f, &g, &h)), || format!("{tag} got NULL={}", res.is_none()));
        let res = d.bdd_exist_abstract_limit(bf, bc, lim);
        let res = rd(&d, res);
        st.record("bdd_exist_abstract_limit/uint_max", res.as_ref() == Some(&s::bdd_exist_abstract(&f, vars)), || {
            format!("{tag} got NULL={}", res.is_none())
        });
        let res = d.bdd_and_abstract_limit(bf, bg, bc, lim);
        let res = rd(&d, res);
        st.record("bdd_and_abstract_limit/uint_max", res.as_ref() == Some(&s::bdd_and_abstract(&f, &g, vars)), || {
            format!("{tag} got NULL={}", res.is_none())
        });
    }
    let inv = d.check_invariants();
    st.record("limit/uint_max", inv.is_ok(), || format!("[limit/uint_max] invariants {inv:?}"));
}

fn check_leq<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_leq", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g) = pair(r, n);
        let (f, g) = if r.chance(0.3) { (g, f) } else { (f, g) };
        let (bf, bg) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g));
        let got = d.bdd_leq(bf, bg);
        let want = s::bdd_leq(&f, &g);
        st.record("bdd_leq", got == want, || format!("{tag} f={f:?} g={g:?} got={got} want={want}"));
    });
}

fn check_exist_abstract<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_exist_abstract", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let vars = gen::var_set(r, n);
        let (bf, bc) = (d.bdd_from_tt(&f), d.bdd_vars_cube(vars));
        let res = d.bdd_exist_abstract(bf, bc);
        let res = rd(d, res);
        let want = s::bdd_exist_abstract(&f, vars);
        st.record("bdd_exist_abstract", res.as_ref() == Some(&want), || format!("{tag} f={f:?} vars={vars:#b} got={res:?}"));
    });
}

fn check_exist_abstract_limit<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_exist_abstract_limit", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let vars = gen::var_set(r, n);
        let lim = limit(r);
        let (bf, bc) = (d.bdd_from_tt(&f), d.bdd_vars_cube(vars));
        let res = d.bdd_exist_abstract_limit(bf, bc, lim);
        let res = rd(d, res);
        let ok = s::bdd_exist_abstract_limit_ok(&f, vars, res.as_ref()) && (lim != BIG || res.is_some());
        st.record("bdd_exist_abstract_limit", ok, || format!("{tag} f={f:?} vars={vars:#b} limit={lim} got={res:?}"));
    });
}

fn check_xor_exist_abstract<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_xor_exist_abstract", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g) = pair(r, n);
        let vars = gen::var_set(r, n);
        let (bf, bg, bc) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g), d.bdd_vars_cube(vars));
        let res = d.bdd_xor_exist_abstract(bf, bg, bc);
        let res = rd(d, res);
        let want = s::bdd_xor_exist_abstract(&f, &g, vars);
        st.record("bdd_xor_exist_abstract", res.as_ref() == Some(&want), || {
            format!("{tag} f={f:?} g={g:?} vars={vars:#b} got={res:?}")
        });
    });
}

fn check_univ_abstract<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_univ_abstract", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let vars = gen::var_set(r, n);
        let (bf, bc) = (d.bdd_from_tt(&f), d.bdd_vars_cube(vars));
        let res = d.bdd_univ_abstract(bf, bc);
        let res = rd(d, res);
        let want = s::bdd_univ_abstract(&f, vars);
        st.record("bdd_univ_abstract", res.as_ref() == Some(&want), || format!("{tag} f={f:?} vars={vars:#b} got={res:?}"));
    });
}

/// Non-positive-cube arguments to the abstraction functions that validate them must give
/// `NULL` (B-1). Recorded per operation as `<op>/noncube`.
fn check_abstract_noncube<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_abstract/noncube", 1, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let c = loop {
            let c = match r.below(3) {
                0 => Tt::zero(n),
                1 => {
                    let mut c = gen::cube(r, n);
                    let i = r.below(n as u64) as u32;
                    c.pos &= !(1 << i);
                    c.neg |= 1 << i;
                    c.to_tt(n)
                }
                _ => gen::tt(r, n),
            };
            if !s::bdd_abstract_cube_valid(&c) {
                break c;
            }
        };
        let (bf, bc) = (d.bdd_from_tt(&f), d.bdd_from_tt(&c));
        let a = d.bdd_exist_abstract(bf, bc).is_none();
        st.record("bdd_exist_abstract/noncube", a, || format!("{tag} cube={c:?} returned non-NULL"));
        let a = d.bdd_exist_abstract_limit(bf, bc, BIG).is_none();
        st.record("bdd_exist_abstract_limit/noncube", a, || format!("{tag} cube={c:?} returned non-NULL"));
        let a = d.bdd_univ_abstract(bf, bc).is_none();
        st.record("bdd_univ_abstract/noncube", a, || format!("{tag} cube={c:?} returned non-NULL"));
        let a = d.bdd_xor_exist_abstract(bf, bf, bc).is_none();
        st.record("bdd_xor_exist_abstract/noncube", a, || format!("{tag} cube={c:?} returned non-NULL"));
    });
}

fn check_boolean_diff<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_boolean_diff", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let x = r.below(n as u64 + 2) as usize; // includes indices outside the manager
        let bf = d.bdd_from_tt(&f);
        let res = d.bdd_boolean_diff(bf, x);
        let res = rd(d, res);
        let want = s::bdd_boolean_diff(&f, x);
        st.record("bdd_boolean_diff", res.as_ref() == Some(&want), || format!("{tag} f={f:?} x={x} got={res:?}"));
    });
}

fn check_var_is_dependent<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_var_is_dependent", 1, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let i = r.below(n as u64) as usize;
        let f = if r.chance(0.3) {
            // make x_i dependent: f = g · (x_i ≡ h) with g, h independent of x_i
            let g = gen::tt(r, n).exists(1 << i);
            let h = gen::tt(r, n).exists(1 << i);
            g.and(&Tt::var(n, i).xnor(&h))
        } else {
            gen::tt(r, n)
        };
        let bf = d.bdd_from_tt(&f);
        let v = d.bdd_ith_var(i);
        let got = d.bdd_var_is_dependent(bf, v);
        let want = s::bdd_var_is_dependent(&f, i);
        st.record("bdd_var_is_dependent", got == want, || format!("{tag} f={f:?} i={i} got={got} want={want}"));
    });
}

fn check_and_abstract<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_and_abstract", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g) = pair(r, n);
        let vars = gen::var_set(r, n);
        let (bf, bg, bc) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g), d.bdd_vars_cube(vars));
        let res = d.bdd_and_abstract(bf, bg, bc);
        let res = rd(d, res);
        let want = s::bdd_and_abstract(&f, &g, vars);
        st.record("bdd_and_abstract", res.as_ref() == Some(&want), || format!("{tag} f={f:?} g={g:?} vars={vars:#b} got={res:?}"));
    });
}

fn check_and_abstract_limit<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_and_abstract_limit", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g) = pair(r, n);
        let vars = gen::var_set(r, n);
        let lim = limit(r);
        let (bf, bg, bc) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g), d.bdd_vars_cube(vars));
        let res = d.bdd_and_abstract_limit(bf, bg, bc, lim);
        let res = rd(d, res);
        let ok = s::bdd_and_abstract_limit_ok(&f, &g, vars, res.as_ref()) && (lim != BIG || res.is_some());
        st.record("bdd_and_abstract_limit", ok, || format!("{tag} f={f:?} g={g:?} vars={vars:#b} limit={lim} got={res:?}"));
    });
}

fn check_cofactor<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "cofactor", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let c = gen::cube(r, n);
        let (bf, bc) = (d.bdd_from_tt(&f), d.bdd_cube(&c));
        let res = d.cofactor(bf, bc);
        let res = rd(d, res);
        let want = s::cofactor(&f, &c);
        st.record("cofactor", res.as_ref() == Some(&want), || format!("{tag} f={f:?} cube={c:?} got={res:?}"));
        // g = 0 is rejected with NULL (B-7)
        let z = d.bdd_zero();
        let res0 = d.cofactor(bf, z).is_none();
        st.record("cofactor/zero", res0, || format!("{tag} f={f:?} g=0 returned non-NULL"));
    });
}

fn check_check_cube<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "check_cube", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let g = if r.chance(0.5) { gen::cube(r, n).to_tt(n) } else { gen::tt(r, n) };
        let bg = d.bdd_from_tt(&g);
        let got = d.check_cube(bg);
        let want = s::check_cube(&g);
        st.record("check_cube", got == want, || format!("{tag} g={g:?} got={got} want={want}"));
    });
}

fn check_vars_are_symmetric<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "vars_are_symmetric", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let i = r.below(n as u64 + 1) as usize;
        let j = r.below(n as u64 + 1) as usize;
        let f = if r.chance(0.4) && n > 0 {
            // symmetrize a random function in (i, j) where possible
            let g = gen::tt(r, n);
            if i < n && j < n {
                g.or(&s::bdd_swap_variables(&g, &[i], &[j]))
            } else {
                g
            }
        } else {
            gen::tt(r, n)
        };
        let bf = d.bdd_from_tt(&f);
        let got = d.vars_are_symmetric(bf, i, j);
        let want = s::vars_are_symmetric(&f, i, j);
        st.record("vars_are_symmetric", got == want, || format!("{tag} f={f:?} i={i} j={j} got={got} want={want}"));
    });
}

fn check_compose<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_compose", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g) = pair(r, n);
        let (bf, bg) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g));
        if n > 0 {
            let v = r.below(n as u64) as usize;
            let res = d.bdd_compose(bf, bg, v);
        let res = rd(d, res);
            let want = s::bdd_compose(&f, &g, v);
            st.record("bdd_compose", res.as_ref() == Some(&want), || format!("{tag} f={f:?} g={g:?} v={v} got={res:?}"));
        }
        let res = d.bdd_compose(bf, bg, n);
        st.record("bdd_compose/out_of_range", res.is_none(), || format!("{tag} v={n} returned non-NULL"));
    });
}

fn check_permute<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_permute", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let p = r.perm(n);
        let bf = d.bdd_from_tt(&f);
        let res = d.bdd_permute(bf, &p);
        let res = rd(d, res);
        let want = s::bdd_permute(&f, &p);
        st.record("bdd_permute", res.as_ref() == Some(&want), || format!("{tag} f={f:?} permut={p:?} got={res:?} want={want:?}"));
    });
}

fn check_var_map<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_var_map", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let (x, y) = if r.chance(0.7) {
            let k = r.below(n as u64 / 2 + 1) as usize;
            let p = r.perm(n);
            (p[..k].to_vec(), p[k..2 * k].to_vec())
        } else {
            // overlapping sets ("not imposed by the function")
            let k = r.below(n as u64 + 1) as usize;
            let x: Vec<usize> = (0..k).map(|_| r.below(n as u64) as usize).collect();
            let y: Vec<usize> = (0..k).map(|_| r.below(n as u64) as usize).collect();
            (x, y)
        };
        let ok = d.set_var_map(&x, &y);
        st.record("set_var_map", ok, || format!("{tag} x={x:?} y={y:?} returned 0"));
        let bf = d.bdd_from_tt(&f);
        let res = d.bdd_var_map(bf);
        let res = rd(d, res);
        let want = s::bdd_var_map(&f, &s::set_var_map(n, &x, &y));
        st.record("bdd_var_map", res.as_ref() == Some(&want), || format!("{tag} f={f:?} x={x:?} y={y:?} got={res:?} want={want:?}"));
    });
}

fn check_swap_variables<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_swap_variables", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let k = r.below(n as u64 / 2 + 1) as usize;
        let p = r.perm(n);
        let (x, y) = (p[..k].to_vec(), p[k..2 * k].to_vec());
        let bf = d.bdd_from_tt(&f);
        let res = d.bdd_swap_variables(bf, &x, &y);
        let res = rd(d, res);
        let want = s::bdd_swap_variables(&f, &x, &y);
        st.record("bdd_swap_variables", res.as_ref() == Some(&want), || format!("{tag} f={f:?} x={x:?} y={y:?} got={res:?}"));
    });
}

fn check_adj_permute_x<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_adj_permute_x", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let k = r.below(n as u64 + 1) as usize;
        let x = distinct(r, n, k);
        let bf = d.bdd_from_tt(&f);
        let res = d.bdd_adj_permute_x(bf, &x);
        let res = rd(d, res);
        let want = s::bdd_adj_permute_x(&f, &x);
        st.record("bdd_adj_permute_x", res.as_ref() == Some(&want), || format!("{tag} f={f:?} x={x:?} got={res:?}"));
    });
}

fn check_vector_compose<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_vector_compose", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let vec: Vec<Tt> = (0..n).map(|i| if r.chance(0.4) { Tt::var(n, i) } else { gen::tt(r, n) }).collect();
        let bf = d.bdd_from_tt(&f);
        let bv: Vec<I::Bdd> = vec.iter().map(|t| d.bdd_from_tt(t)).collect();
        let res = d.bdd_vector_compose(bf, &bv);
        let res = rd(d, res);
        let want = s::bdd_vector_compose(&f, &vec);
        st.record("bdd_vector_compose", res.as_ref() == Some(&want), || format!("{tag} f={f:?} vector={vec:?} got={res:?}"));
    });
}

fn check_literal_set_intersection<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_literal_set_intersection", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let a = gen::cube(r, n);
        let b = if r.chance(0.3) { a } else { gen::cube(r, n) };
        let (ba, bb) = (d.bdd_cube(&a), d.bdd_cube(&b));
        let res = d.bdd_literal_set_intersection(ba, bb);
        let res = rd(d, res);
        let want = s::bdd_literal_set_intersection(&a, &b).to_tt(n);
        st.record("bdd_literal_set_intersection", res.as_ref() == Some(&want), || format!("{tag} a={a:?} b={b:?} got={res:?}"));
    });
}

fn check_find_essential<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "find_essential", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = if r.chance(0.4) { gen::tt(r, n).and(&gen::cube(r, n).to_tt(n)) } else { gen::tt(r, n) };
        let bf = d.bdd_from_tt(&f);
        let res = d.find_essential(bf);
        let res = rd(d, res);
        let want = s::find_essential(&f).to_tt(n);
        st.record("find_essential", res.as_ref() == Some(&want), || format!("{tag} f={f:?} got={res:?} want={want:?}"));
    });
}

fn check_is_var_essential<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_is_var_essential", 1, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = if r.chance(0.4) { gen::tt(r, n).and(&gen::cube(r, n).to_tt(n)) } else { gen::tt(r, n) };
        let id = r.below(n as u64) as usize;
        let phase = r.chance(0.5);
        let bf = d.bdd_from_tt(&f);
        let got = d.bdd_is_var_essential(bf, id, phase);
        let want = s::bdd_is_var_essential(&f, id, phase);
        st.record("bdd_is_var_essential", got == want, || format!("{tag} f={f:?} id={id} phase={phase} got={got}"));
    });
}

fn check_two_literal_clauses<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "find_two_literal_clauses", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        // conjunctions of random 1- and 2-literal clauses (plus random functions)
        let f = if r.chance(0.6) && n > 0 {
            let k = r.range(1, 4);
            let mut f = if r.chance(0.5) { Tt::one(n) } else { gen::tt(r, n) };
            for _ in 0..k {
                let i = r.below(n as u64) as usize;
                let j = r.below(n as u64) as usize;
                let c = Tt::literal(n, i, r.chance(0.5)).or(&Tt::literal(n, j, r.chance(0.5)));
                f = f.and(&c);
            }
            f
        } else {
            gen::tt(r, n)
        };
        let bf = d.bdd_from_tt(&f);
        let res = d.find_two_literal_clauses(bf);
        let ok = res.as_ref().is_some_and(|c| s::find_two_literal_clauses_ok(&f, c));
        st.record("find_two_literal_clauses", ok, || format!("{tag} f={f:?} got={res:?}"));
    });
}

fn check_correlation<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_correlation", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g) = pair(r, n);
        let (bf, bg) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g));
        let got = d.bdd_correlation(bf, bg);
        let want = s::bdd_correlation(&f, &g);
        st.record("bdd_correlation", (got - want).abs() <= 1e-12, || format!("{tag} f={f:?} g={g:?} got={got} want={want}"));
    });
}

fn check_correlation_weights<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_correlation_weights", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g) = if r.chance(0.2) { (gen::tt(r, n), Tt::one(n)) } else { pair(r, n) };
        let prob: Vec<f64> = (0..n).map(|_| r.below(9) as f64 / 8.0).collect();
        let (bf, bg) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g));
        let got = d.bdd_correlation_weights(bf, bg, &prob);
        let want = s::bdd_correlation_weights(&f, &g, &prob);
        st.record("bdd_correlation_weights", (got - want).abs() <= 1e-9, || {
            format!("{tag} f={f:?} g={g:?} prob={prob:?} got={got} want={want}")
        });
    });
}

fn check_xgty_xeqy<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "xgty", 2, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let nb = r.range(1, (n / 2) as i64) as usize;
        let p = r.perm(n);
        let (x, y) = (p[..nb].to_vec(), p[nb..2 * nb].to_vec());
        let res = d.xgty(&x, &y);
        let res = rd(d, res);
        let want = s::xgty(n, &x, &y);
        st.record("xgty", res.as_ref() == Some(&want), || format!("{tag} x={x:?} y={y:?} got={res:?} want={want:?}"));
        let res = d.xeqy(&x, &y);
        let res = rd(d, res);
        let want = s::xeqy(n, &x, &y);
        st.record("xeqy", res.as_ref() == Some(&want), || format!("{tag} x={x:?} y={y:?} got={res:?} want={want:?}"));
    });
}

fn check_dxy<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "dxygtdxz", 3, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let nb = r.range(1, (n / 3) as i64) as usize;
        let p = r.perm(n);
        let (x, y, z) = (p[..nb].to_vec(), p[nb..2 * nb].to_vec(), p[2 * nb..3 * nb].to_vec());
        let res = d.dxygtdxz(&x, &y, &z);
        let res = rd(d, res);
        let want = s::dxygtdxz(n, &x, &y, &z);
        st.record("dxygtdxz", res.as_ref() == Some(&want), || format!("{tag} x={x:?} y={y:?} z={z:?} got={res:?} want={want:?}"));
        let res = d.dxygtdyz(&x, &y, &z);
        let res = rd(d, res);
        let want = s::dxygtdyz(n, &x, &y, &z);
        st.record("dxygtdyz", res.as_ref() == Some(&want), || format!("{tag} x={x:?} y={y:?} z={z:?} got={res:?} want={want:?}"));
    });
}

fn check_inequality<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "inequality", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        // N = 0 (no bits: both operands are 0) is recorded separately (B-19).
        let nb = r.range(0, (n / 2) as i64) as usize;
        let suffix = if nb == 0 { "/N=0" } else { "" };
        let p = r.perm(n);
        let (x, y) = (p[..nb].to_vec(), p[nb..2 * nb].to_vec());
        let b = 1i64 << nb;
        let c = r.range(-b - 1, b + 1) as i32;
        let res = d.inequality(c, &x, &y);
        let res = rd(d, res);
        let want = s::inequality(n, c as i64, &x, &y);
        st.record(&format!("inequality{suffix}"), res.as_ref() == Some(&want), || {
            format!("{tag} c={c} x={x:?} y={y:?} got={res:?} want={want:?}")
        });
        let res = d.disequality(c, &x, &y);
        let res = rd(d, res);
        let want = s::disequality(n, c as i64, &x, &y);
        st.record(&format!("disequality{suffix}"), res.as_ref() == Some(&want), || {
            format!("{tag} c={c} x={x:?} y={y:?} got={res:?} want={want:?}")
        });
    });
}

fn check_interval<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_interval", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let nb = r.below(n as u64 + 1) as usize;
        let x = distinct(r, n, nb);
        let top = 1u64 << (nb + 1);
        let lo = r.below(top) as u32;
        let hi = r.below(top) as u32;
        let res = d.bdd_interval(&x, lo, hi);
        let res = rd(d, res);
        let want = s::bdd_interval(n, &x, lo, hi);
        st.record("bdd_interval", res.as_ref() == Some(&want), || format!("{tag} x={x:?} lo={lo} hi={hi} got={res:?} want={want:?}"));
    });
}

fn check_c_projection<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "c_projection", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let order = d.order();
        let rel = gen::tt(r, n);
        let y = gen::cube(r, n);
        let (br, by) = (d.bdd_from_tt(&rel), d.bdd_cube(&y));
        let res = d.c_projection(br, by);
        let res = rd(d, res);
        let want = s::c_projection(&rel, &y, &order);
        st.record("c_projection", res.as_ref() == Some(&want), || format!("{tag} R={rel:?} Y={y:?} got={res:?} want={want:?}"));
        // a non-cube Y is rejected with NULL
        let nc = gen::tt(r, n);
        if !s::check_cube(&nc) {
            let bnc = d.bdd_from_tt(&nc);
            let res = d.c_projection(br, bnc);
            st.record("c_projection/noncube", res.is_none(), || format!("{tag} Y={nc:?} returned non-NULL"));
        }
    });
}

fn check_priority_select<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "priority_select", 3, cfg.nmax_slow.max(3), |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let nb = r.range(1, (n / 3) as i64) as usize;
        let p = r.perm(n);
        let mut x = p[..nb].to_vec();
        let mut y = p[nb..2 * nb].to_vec();
        let mut z = p[2 * nb..3 * nb].to_vec();
        if r.chance(0.5) {
            // y[0] highest in the order: the setting of the documented CProjection claim
            x.sort();
            y.sort();
            z.sort();
        }
        let zmask = z.iter().fold(0u32, |a, &v| a | 1 << v);
        let rel = gen::tt(r, n).exists(zmask); // R(x, y)
        let br = d.bdd_from_tt(&rel);
        let res = d.priority_select_xgty(br, &x, &y, &z);
        let res = rd(d, res);
        let pi = s::xgty(n, &y, &z);
        let want = s::priority_select(&rel, &y, &z, &pi);
        st.record("priority_select", res.as_ref() == Some(&want), || {
            format!("{tag} R={rel:?} x={x:?} y={y:?} z={z:?} got={res:?} want={want:?}")
        });
        if y.windows(2).all(|w| w[0] < w[1]) {
            let ymask = y.iter().fold(0u32, |a, &v| a | 1 << v);
            let cp = s::c_projection(&rel, &Cube { pos: 0, neg: ymask }, &d.order());
            st.record("priority_select/cprojection_claim", res.as_ref() == Some(&cp), || {
                format!("{tag} R={rel:?} x={x:?} y={y:?} z={z:?} got={res:?} c_projection={cp:?}")
            });
        }
    });
}

fn check_min_hamming_dist<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "min_hamming_dist", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let m = r.mask(n, 0.5);
        let upper = r.range(0, n as i64 + 1) as i32;
        let bf = d.bdd_from_tt(&f);
        let got = d.min_hamming_dist(bf, &bits(m, n), upper);
        let want = s::min_hamming_dist(&f, m, upper);
        st.record("min_hamming_dist", got == want, || format!("{tag} f={f:?} minterm={m:#b} upper={upper} got={got} want={want}"));
    });
}

fn check_closest_cube<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_closest_cube", 0, cfg.nmax_slow, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let f = gen::tt_nonzero(r, n);
        let g = gen::tt_nonzero(r, n);
        let (bf, bg) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g));
        let res = d.bdd_closest_cube(bf, bg).map(|(c, k)| (d.bdd_to_tt(c), k));
        let ok = res.as_ref().is_some_and(|(c, k)| s::bdd_closest_cube_ok(&f, &g, c, *k));
        st.record("bdd_closest_cube", ok, || {
            format!("{tag} f={f:?} g={g:?} got={res:?} min distance={:?}", s::hamming_distance_between(&f, &g))
        });
    });
}

fn check_solve_eqn<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "solve_eqn", 0, cfg.nmax_slow, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let order = d.order();
        let f = gen::tt(r, n);
        let yvars = gen::var_set(r, n);
        let k = yvars.count_ones() as usize;
        let (bf, by) = (d.bdd_from_tt(&f), d.bdd_vars_cube(yvars));
        let res = d.solve_eqn(bf, by, k);
        let Some((c, g, idx)) = res else {
            st.record("solve_eqn", false, || format!("{tag} F={f:?} Y={yvars:#b} returned NULL"));
            return;
        };
        let ct = d.bdd_to_tt(c);
        let gt: Vec<Tt> = g.iter().map(|&x| d.bdd_to_tt(x)).collect();
        st.record("solve_eqn", s::solve_eqn_ok(&f, yvars, &order, &ct, &gt, &idx), || {
            format!("{tag} F={f:?} Y={yvars:#b} consistency={ct:?} G={gt:?} yIndex={idx:?} want consistency={:?}", f.forall(yvars))
        });
        let v = d.verify_sol(bf, &g, &idx);
        let v = rd(d, v);
        let want = s::verify_sol(&f, &gt, &idx);
        st.record("verify_sol", v.as_ref() == Some(&want), || format!("{tag} F={f:?} G={gt:?} yIndex={idx:?} got={v:?} want={want:?}"));
    });
}

/// Validates the spec's size models (`Tt::dag_size`, `AddFn::dag_size`,
/// `Family::dag_size`) and the harness round trip (build, read back) against the
/// implementation's `Cudd_DagSize`. Recorded as `dag_size`, `add_dag_size`, `zdd_dag_size`.
fn check_dag_sizes<I: DdImpl>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "dag_size", 0, cfg.nmax, |n| n, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let order = d.order();
        let f = gen::tt(r, n);
        let b = d.bdd_from_tt(&f);
        let back = d.bdd_to_tt(b);
        let (got, want) = (d.bdd_dag_size(b), f.dag_size(&order));
        st.record("dag_size", back == f && got == want, || format!("{tag} f={f:?} back={back:?} size got={got} want={want}"));
        let a = gen::add(r, n);
        let ba = d.add_from_fn(&a);
        let aback = d.add_to_fn(ba);
        let (got, want) = (d.add_dag_size(ba), a.dag_size(&order));
        st.record("add_dag_size", aback == a && got == want, || format!("{tag} a={a:?} back={aback:?} size got={got} want={want}"));
        if !I::HAS_ZDD {
            return;
        }
        let z = gen::family(r, d.nzvars());
        let bz = d.zdd_from_family(&z);
        let zback = d.zdd_to_family(bz);
        let (got, want) = (d.zdd_dag_size(bz), z.dag_size(&d.zdd_order()));
        st.record("zdd_dag_size", zback == z && got == want, || format!("{tag} z={z:?} back={zback:?} size got={got} want={want}"));
    });
}
