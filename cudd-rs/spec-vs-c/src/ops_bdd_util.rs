//! Adapters and checks for `spec::bdd_util`.
//!
//! `Cudd_DagSize` on BDDs is the base primitive `DdImpl::bdd_dag_size`, checked against
//! `spec::bdd_util::dag_size` by the `dag_size` check in `ops_bdd`.

use std::os::raw::{c_char, c_int, c_void};

use spec::bdd_util::{self as s, NodeDesc};
use spec::{Cube, Tt};

use crate::cimpl::{CImpl, CNode};
use crate::ffi::*;
use crate::gen::{self, Rng};
use crate::harness::{for_cases, Cfg, Check, Stats};
use crate::imp::DdImpl;

/// Operations of `spec::bdd_util` that an implementation under test provides.
///
/// Array-valued C results are returned as `Vec`s; `None` stands for C's `NULL` (or a 0
/// "failure" return code).
pub trait BddUtilOps: DdImpl {
    /// `Cudd_SharingSize`.
    fn sharing_size(&mut self, fs: &[Self::Bdd]) -> usize;
    /// `Cudd_CountMinterm`.
    fn count_minterm(&mut self, f: Self::Bdd, nvars: i32) -> f64;
    /// `Cudd_ApaCountMinterm` (value of the arbitrary-precision result).
    fn apa_count_minterm(&mut self, f: Self::Bdd, nvars: i32) -> Option<u128>;
    /// `Cudd_EpdCountMinterm` (value of the extended-precision result).
    fn epd_count_minterm(&mut self, f: Self::Bdd, nvars: i32) -> Option<f64>;
    /// `Cudd_CountPath`.
    fn count_path(&mut self, f: Self::Bdd) -> f64;
    /// `Cudd_CountPathsToNonZero`.
    fn count_paths_to_non_zero(&mut self, f: Self::Bdd) -> f64;
    /// `Cudd_CountLeaves`.
    fn count_leaves(&mut self, f: Self::Bdd) -> i32;
    /// `Cudd_Density`.
    fn density(&mut self, f: Self::Bdd, nvars: i32) -> f64;
    /// `Cudd_CofMinterm`.
    fn cof_minterm(&mut self, f: Self::Bdd) -> Option<Vec<f64>>;
    /// `Cudd_Support`.
    fn support(&mut self, f: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_SupportIndex`.
    fn support_index(&mut self, f: Self::Bdd) -> Option<Vec<i32>>;
    /// `Cudd_SupportIndices`.
    fn support_indices(&mut self, f: Self::Bdd) -> Option<Vec<usize>>;
    /// `Cudd_SupportSize`.
    fn support_size(&mut self, f: Self::Bdd) -> usize;
    /// `Cudd_VectorSupport`.
    fn vector_support(&mut self, fs: &[Self::Bdd]) -> Option<Self::Bdd>;
    /// `Cudd_VectorSupportIndex`.
    fn vector_support_index(&mut self, fs: &[Self::Bdd]) -> Option<Vec<i32>>;
    /// `Cudd_VectorSupportIndices`.
    fn vector_support_indices(&mut self, fs: &[Self::Bdd]) -> Option<Vec<usize>>;
    /// `Cudd_VectorSupportSize`.
    fn vector_support_size(&mut self, fs: &[Self::Bdd]) -> usize;
    /// `Cudd_ClassifySupport`: `(common, onlyF, onlyG)`.
    fn classify_support(&mut self, f: Self::Bdd, g: Self::Bdd) -> Option<(Self::Bdd, Self::Bdd, Self::Bdd)>;
    /// `Cudd_bddComputeCube`.
    fn bdd_compute_cube(&mut self, vars: &[usize], phase: Option<&[i32]>) -> Option<Self::Bdd>;
    /// `Cudd_CubeArrayToBdd`.
    fn cube_array_to_bdd(&mut self, array: &[i32]) -> Option<Self::Bdd>;
    /// `Cudd_BddToCubeArray` (`None` when C returns 0).
    fn bdd_to_cube_array(&mut self, f: Self::Bdd) -> Option<Vec<i32>>;
    /// `Cudd_IndicesToCube`.
    fn indices_to_cube(&mut self, indices: &[usize]) -> Option<Self::Bdd>;
    /// `Cudd_Eval`.
    fn eval(&mut self, f: Self::Bdd, inputs: &[i32]) -> Self::Bdd;
    /// `Cudd_bddPickOneCube` (`None` when C returns 0).
    fn bdd_pick_one_cube(&mut self, f: Self::Bdd) -> Option<Vec<i32>>;
    /// `Cudd_bddPickOneMinterm`.
    fn bdd_pick_one_minterm(&mut self, f: Self::Bdd, vars: &[usize]) -> Option<Self::Bdd>;
    /// `Cudd_bddPickArbitraryMinterms`.
    fn bdd_pick_arbitrary_minterms(&mut self, f: Self::Bdd, vars: &[usize], k: usize) -> Option<Vec<Self::Bdd>>;
    /// `Cudd_SubsetWithMaskVars`.
    fn subset_with_mask_vars(&mut self, f: Self::Bdd, vars: &[usize], mask: &[usize]) -> Option<Self::Bdd>;
    /// `Cudd_SplitSet`.
    fn split_set(&mut self, s: Self::Bdd, xvars: &[usize], m: f64) -> Option<Self::Bdd>;
    /// `Cudd_ForeachCube` on a BDD: the list of (cube array, value).
    fn foreach_cube(&mut self, f: Self::Bdd) -> Option<Vec<(Vec<i32>, f64)>>;
    /// `Cudd_ForeachPrime`: the list of cube arrays.
    fn foreach_prime(&mut self, l: Self::Bdd, u: Self::Bdd) -> Option<Vec<Vec<i32>>>;
    /// `Cudd_ForeachNode`: root reference and enumerated nodes.
    fn foreach_node(&mut self, f: Self::Bdd) -> Option<((u64, bool), Vec<NodeDesc>)>;
    /// `Cudd_ShortestPath` with a non-NULL support array: (path, support, length).
    fn shortest_path(&mut self, f: Self::Bdd, weight: Option<&[i32]>) -> Option<(Self::Bdd, Vec<i32>, i64)>;
    /// `Cudd_LargestCube` with a non-NULL length: (cube, length).
    fn largest_cube(&mut self, f: Self::Bdd) -> Option<(Self::Bdd, i64)>;
    /// `Cudd_ShortestLength`.
    fn shortest_length(&mut self, f: Self::Bdd, weight: Option<&[i32]>) -> i64;
    /// `Cudd_Decreasing`.
    fn decreasing(&mut self, f: Self::Bdd, i: usize) -> Option<Self::Bdd>;
    /// `Cudd_Increasing`.
    fn increasing(&mut self, f: Self::Bdd, i: usize) -> Option<Self::Bdd>;
    /// `Cudd_EquivDC`.
    fn equiv_dc(&mut self, f: Self::Bdd, g: Self::Bdd, d: Self::Bdd) -> bool;
    /// `Cudd_bddLeqUnless`.
    fn bdd_leq_unless(&mut self, f: Self::Bdd, g: Self::Bdd, d: Self::Bdd) -> bool;
    /// `Cudd_bddMakePrime`.
    fn bdd_make_prime(&mut self, cube: Self::Bdd, f: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddMaximallyExpand`.
    fn bdd_maximally_expand(&mut self, lb: Self::Bdd, ub: Self::Bdd, f: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddLargestPrimeUnate`.
    fn bdd_largest_prime_unate(&mut self, f: Self::Bdd, phase: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddConstrain`.
    fn bdd_constrain(&mut self, f: Self::Bdd, c: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddRestrict`.
    fn bdd_restrict(&mut self, f: Self::Bdd, c: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddNPAnd`.
    fn bdd_np_and(&mut self, f: Self::Bdd, g: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddConstrainDecomp`.
    fn bdd_constrain_decomp(&mut self, f: Self::Bdd) -> Option<Vec<Self::Bdd>>;
    /// `Cudd_bddCharToVect`.
    fn bdd_char_to_vect(&mut self, f: Self::Bdd) -> Option<Vec<Self::Bdd>>;
    /// `Cudd_bddLICompaction`.
    fn bdd_li_compaction(&mut self, f: Self::Bdd, c: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddSqueeze`.
    fn bdd_squeeze(&mut self, l: Self::Bdd, u: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddInterpolate`.
    fn bdd_interpolate(&mut self, l: Self::Bdd, u: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_bddMinimize`.
    fn bdd_minimize(&mut self, f: Self::Bdd, c: Self::Bdd) -> Option<Self::Bdd>;
}

// ---------------------------------------------------------------------------
// C adapter
// ---------------------------------------------------------------------------

/// `EpDouble` (epd/epdInt.h): a double mantissa and an extra binary exponent.
#[repr(C)]
#[derive(Default)]
struct EpDouble {
    value: f64,
    exponent: c_int,
}

extern "C" {
    fn Cudd_SupportIndices(dd: *mut DdManager, f: *mut DdNode, indices: *mut *mut c_int) -> c_int;
    fn Cudd_VectorSupportIndices(dd: *mut DdManager, f: *mut *mut DdNode, n: c_int, indices: *mut *mut c_int) -> c_int;
    fn Cudd_Increasing(dd: *mut DdManager, f: *mut DdNode, i: c_int) -> *mut DdNode;
}

impl CImpl {
    fn ptrs(fs: &[CNode]) -> Vec<*mut DdNode> {
        fs.iter().map(|f| f.0).collect()
    }
    fn var_ptrs(&mut self, vars: &[usize]) -> Vec<*mut DdNode> {
        vars.iter().map(|&v| self.bdd_ith_var(v).0).collect()
    }
    /// Copies and frees a malloc'ed int array of length `len`.
    fn take_ints(p: *mut c_int, len: usize) -> Vec<i32> {
        if p.is_null() {
            return vec![];
        }
        // SAFETY: p points to `len` ints allocated by CUDD with malloc.
        let v = unsafe { std::slice::from_raw_parts(p, len).to_vec() };
        // SAFETY: allocated by CUDD's ALLOC (malloc).
        unsafe { free(p as *mut c_void) };
        v
    }
    /// Takes ownership of a malloc'ed array of `len` already-referenced nodes.
    fn take_ref_nodes(&mut self, p: *mut *mut DdNode, len: usize) -> Option<Vec<CNode>> {
        if p.is_null() {
            return None;
        }
        // SAFETY: p points to `len` node pointers.
        let v: Vec<*mut DdNode> = unsafe { std::slice::from_raw_parts(p, len).to_vec() };
        // SAFETY: allocated by CUDD's ALLOC (malloc).
        unsafe { free(p as *mut c_void) };
        v.into_iter().map(|x| self.adopt(x)).collect()
    }
}

impl BddUtilOps for CImpl {
    fn sharing_size(&mut self, fs: &[CNode]) -> usize {
        let mut a = Self::ptrs(fs);
        // SAFETY: array of live nodes.
        unsafe { Cudd_SharingSize(a.as_mut_ptr(), a.len() as c_int) as usize }
    }
    fn count_minterm(&mut self, f: CNode, nvars: i32) -> f64 {
        // SAFETY: live node.
        unsafe { Cudd_CountMinterm(self.dd, f.0, nvars) }
    }
    fn apa_count_minterm(&mut self, f: CNode, nvars: i32) -> Option<u128> {
        let mut digits: c_int = 0;
        // SAFETY: live node; digits is an out parameter.
        let p = unsafe { Cudd_ApaCountMinterm(self.dd, f.0, nvars, &mut digits) };
        if p.is_null() {
            return None;
        }
        // SAFETY: p has `digits` digits, most significant first.
        let ds = unsafe { std::slice::from_raw_parts(p, digits as usize).to_vec() };
        // SAFETY: allocated by Cudd_NewApaNumber.
        unsafe { Cudd_FreeApaNumber(p) };
        let mut v: u128 = 0;
        for d in ds {
            v = v.checked_mul(1u128 << 32)?.checked_add(d as u128)?;
        }
        Some(v)
    }
    fn epd_count_minterm(&mut self, f: CNode, nvars: i32) -> Option<f64> {
        let mut e = EpDouble::default();
        // SAFETY: live node; `e` matches struct EpDoubleStruct.
        let r = unsafe { Cudd_EpdCountMinterm(self.dd, f.0, nvars, &mut e as *mut EpDouble as *mut c_void) };
        if r != 0 {
            return None;
        }
        Some(e.value * 2f64.powi(e.exponent))
    }
    fn count_path(&mut self, f: CNode) -> f64 {
        // SAFETY: live node.
        unsafe { Cudd_CountPath(f.0) }
    }
    fn count_paths_to_non_zero(&mut self, f: CNode) -> f64 {
        // SAFETY: live node.
        unsafe { Cudd_CountPathsToNonZero(f.0) }
    }
    fn count_leaves(&mut self, f: CNode) -> i32 {
        // SAFETY: live node.
        unsafe { Cudd_CountLeaves(f.0) }
    }
    fn density(&mut self, f: CNode, nvars: i32) -> f64 {
        // SAFETY: live node.
        unsafe { Cudd_Density(self.dd, f.0, nvars) }
    }
    fn cof_minterm(&mut self, f: CNode) -> Option<Vec<f64>> {
        // SAFETY: live node.
        let p = unsafe { Cudd_CofMinterm(self.dd, f.0) };
        if p.is_null() {
            return None;
        }
        let n = self.nvars();
        // SAFETY: array of size + 1 doubles allocated with malloc.
        let v = unsafe { std::slice::from_raw_parts(p, n + 1).to_vec() };
        // SAFETY: malloc'ed by CUDD.
        unsafe { free(p as *mut c_void) };
        Some(v)
    }
    fn support(&mut self, f: CNode) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_Support(self.dd, f.0) };
        self.keep(r)
    }
    fn support_index(&mut self, f: CNode) -> Option<Vec<i32>> {
        // SAFETY: live node.
        let p = unsafe { Cudd_SupportIndex(self.dd, f.0) };
        if p.is_null() {
            None
        } else {
            Some(Self::take_ints(p, self.nvars()))
        }
    }
    fn support_indices(&mut self, f: CNode) -> Option<Vec<usize>> {
        let mut p: *mut c_int = std::ptr::null_mut();
        // SAFETY: live node; out parameter.
        let k = unsafe { Cudd_SupportIndices(self.dd, f.0, &mut p) };
        if k < 0 {
            return None;
        }
        Some(Self::take_ints(p, k as usize).into_iter().map(|x| x as usize).collect())
    }
    fn support_size(&mut self, f: CNode) -> usize {
        // SAFETY: live node.
        unsafe { Cudd_SupportSize(self.dd, f.0) as usize }
    }
    fn vector_support(&mut self, fs: &[CNode]) -> Option<CNode> {
        let mut a = Self::ptrs(fs);
        // SAFETY: array of live nodes.
        let r = unsafe { Cudd_VectorSupport(self.dd, a.as_mut_ptr(), a.len() as c_int) };
        self.keep(r)
    }
    fn vector_support_index(&mut self, fs: &[CNode]) -> Option<Vec<i32>> {
        let mut a = Self::ptrs(fs);
        // SAFETY: array of live nodes.
        let p = unsafe { Cudd_VectorSupportIndex(self.dd, a.as_mut_ptr(), a.len() as c_int) };
        if p.is_null() {
            None
        } else {
            Some(Self::take_ints(p, self.nvars()))
        }
    }
    fn vector_support_indices(&mut self, fs: &[CNode]) -> Option<Vec<usize>> {
        let mut a = Self::ptrs(fs);
        let mut p: *mut c_int = std::ptr::null_mut();
        // SAFETY: array of live nodes; out parameter.
        let k = unsafe { Cudd_VectorSupportIndices(self.dd, a.as_mut_ptr(), a.len() as c_int, &mut p) };
        if k < 0 {
            return None;
        }
        Some(Self::take_ints(p, k as usize).into_iter().map(|x| x as usize).collect())
    }
    fn vector_support_size(&mut self, fs: &[CNode]) -> usize {
        let mut a = Self::ptrs(fs);
        // SAFETY: array of live nodes.
        unsafe { Cudd_VectorSupportSize(self.dd, a.as_mut_ptr(), a.len() as c_int) as usize }
    }
    fn classify_support(&mut self, f: CNode, g: CNode) -> Option<(CNode, CNode, CNode)> {
        let (mut c, mut of, mut og) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: live nodes; out parameters.
        let r = unsafe { Cudd_ClassifySupport(self.dd, f.0, g.0, &mut c, &mut of, &mut og) };
        if r == 0 {
            return None;
        }
        Some((self.keep(c)?, self.keep(of)?, self.keep(og)?))
    }
    fn bdd_compute_cube(&mut self, vars: &[usize], phase: Option<&[i32]>) -> Option<CNode> {
        let mut v = self.var_ptrs(vars);
        let mut ph: Vec<c_int> = phase.map(|p| p.to_vec()).unwrap_or_default();
        let php = if phase.is_some() { ph.as_mut_ptr() } else { std::ptr::null_mut() };
        // SAFETY: arrays of length vars.len().
        let r = unsafe { Cudd_bddComputeCube(self.dd, v.as_mut_ptr(), php, v.len() as c_int) };
        self.keep(r)
    }
    fn cube_array_to_bdd(&mut self, array: &[i32]) -> Option<CNode> {
        let mut a = array.to_vec();
        a.push(2); // never read; keeps the pointer valid for n = 0
        // SAFETY: one entry per variable.
        let r = unsafe { Cudd_CubeArrayToBdd(self.dd, a.as_mut_ptr()) };
        self.keep(r)
    }
    fn bdd_to_cube_array(&mut self, f: CNode) -> Option<Vec<i32>> {
        let n = self.nvars();
        let mut a = vec![-1 as c_int; n + 1];
        // SAFETY: one entry per variable.
        let r = unsafe { Cudd_BddToCubeArray(self.dd, f.0, a.as_mut_ptr()) };
        a.truncate(n);
        (r != 0).then_some(a)
    }
    fn indices_to_cube(&mut self, indices: &[usize]) -> Option<CNode> {
        let mut a: Vec<c_int> = indices.iter().map(|&i| i as c_int).collect();
        a.push(0);
        // SAFETY: `indices.len()` entries.
        let r = unsafe { Cudd_IndicesToCube(self.dd, a.as_mut_ptr(), indices.len() as c_int) };
        self.keep(r)
    }
    fn eval(&mut self, f: CNode, inputs: &[i32]) -> CNode {
        let mut a = inputs.to_vec();
        a.push(0);
        // SAFETY: one entry per variable.
        CNode(unsafe { Cudd_Eval(self.dd, f.0, a.as_mut_ptr()) })
    }
    fn bdd_pick_one_cube(&mut self, f: CNode) -> Option<Vec<i32>> {
        let n = self.nvars();
        let mut s = vec![7 as c_char; n + 1];
        // SAFETY: at least as many entries as variables.
        let r = unsafe { Cudd_bddPickOneCube(self.dd, f.0, s.as_mut_ptr()) };
        self.clear_error();
        (r != 0).then(|| s[..n].iter().map(|&c| c as i32).collect())
    }
    fn bdd_pick_one_minterm(&mut self, f: CNode, vars: &[usize]) -> Option<CNode> {
        let mut v = self.var_ptrs(vars);
        v.push(std::ptr::null_mut());
        // SAFETY: `vars.len()` live projection functions.
        let r = unsafe { Cudd_bddPickOneMinterm(self.dd, f.0, v.as_mut_ptr(), vars.len() as c_int) };
        self.clear_error();
        self.keep(r)
    }
    fn bdd_pick_arbitrary_minterms(&mut self, f: CNode, vars: &[usize], k: usize) -> Option<Vec<CNode>> {
        let mut v = self.var_ptrs(vars);
        v.push(std::ptr::null_mut());
        // SAFETY: `vars.len()` live projection functions.
        let p = unsafe { Cudd_bddPickArbitraryMinterms(self.dd, f.0, v.as_mut_ptr(), vars.len() as c_int, k as c_int) };
        if p.is_null() {
            return None;
        }
        // SAFETY: k node pointers (not referenced), malloc'ed array.
        let ns: Vec<*mut DdNode> = unsafe { std::slice::from_raw_parts(p, k).to_vec() };
        // SAFETY: malloc'ed by CUDD.
        unsafe { free(p as *mut c_void) };
        ns.into_iter().map(|x| self.keep(x)).collect()
    }
    fn subset_with_mask_vars(&mut self, f: CNode, vars: &[usize], mask: &[usize]) -> Option<CNode> {
        let mut v = self.var_ptrs(vars);
        let mut m = self.var_ptrs(mask);
        v.push(std::ptr::null_mut());
        m.push(std::ptr::null_mut());
        // SAFETY: arrays of live projection functions.
        let r = unsafe {
            Cudd_SubsetWithMaskVars(self.dd, f.0, v.as_mut_ptr(), vars.len() as c_int, m.as_mut_ptr(), mask.len() as c_int)
        };
        self.keep(r)
    }
    fn split_set(&mut self, sb: CNode, xvars: &[usize], m: f64) -> Option<CNode> {
        let mut v = self.var_ptrs(xvars);
        v.push(std::ptr::null_mut());
        // SAFETY: array of live projection functions.
        let r = unsafe { Cudd_SplitSet(self.dd, sb.0, v.as_mut_ptr(), xvars.len() as c_int, m) };
        self.keep(r)
    }
    fn foreach_cube(&mut self, f: CNode) -> Option<Vec<(Vec<i32>, f64)>> {
        let n = self.nvars();
        let mut cube: *mut c_int = std::ptr::null_mut();
        let mut value: f64 = 0.0;
        let mut out = Vec::new();
        // SAFETY: Cudd_ForeachCube expanded; the cube array belongs to the generator and is
        // copied before the next call; no nodes are created meanwhile.
        unsafe {
            let g = Cudd_FirstCube(self.dd, f.0, &mut cube, &mut value);
            if g.is_null() {
                return None;
            }
            while Cudd_IsGenEmpty(g) == 0 {
                out.push((std::slice::from_raw_parts(cube, n).to_vec(), value));
                Cudd_NextCube(g, &mut cube, &mut value);
            }
            Cudd_GenFree(g);
        }
        Some(out)
    }
    fn foreach_prime(&mut self, l: CNode, u: CNode) -> Option<Vec<Vec<i32>>> {
        let n = self.nvars();
        let mut cube: *mut c_int = std::ptr::null_mut();
        let mut out = Vec::new();
        // SAFETY: Cudd_ForeachPrime expanded; cube array copied before the next call.
        unsafe {
            let g = Cudd_FirstPrime(self.dd, l.0, u.0, &mut cube);
            if g.is_null() {
                return None;
            }
            while Cudd_IsGenEmpty(g) == 0 {
                out.push(std::slice::from_raw_parts(cube, n).to_vec());
                Cudd_NextPrime(g, &mut cube);
            }
            Cudd_GenFree(g);
        }
        Some(out)
    }
    fn foreach_node(&mut self, f: CNode) -> Option<((u64, bool), Vec<NodeDesc>)> {
        let mut node: *mut DdNode = std::ptr::null_mut();
        let mut out = Vec::new();
        // SAFETY: Cudd_ForeachNode expanded; nodes are live (reachable from f).
        unsafe {
            let g = Cudd_FirstNode(self.dd, f.0, &mut node);
            if g.is_null() {
                return None;
            }
            while Cudd_IsGenEmpty(g) == 0 {
                let id = node as u64;
                if Cudd_IsConstant(node) != 0 {
                    out.push(NodeDesc::Const { id, value: Cudd_V(node) != 0.0 });
                } else {
                    let (t, e) = (Cudd_T(node), Cudd_E(node));
                    out.push(NodeDesc::Inner {
                        id,
                        var: Cudd_NodeReadIndex(node) as usize,
                        then_: (Cudd_Regular(t) as u64, Cudd_IsComplement(t)),
                        else_: (Cudd_Regular(e) as u64, Cudd_IsComplement(e)),
                    });
                }
                Cudd_NextNode(g, &mut node);
            }
            Cudd_GenFree(g);
        }
        Some(((Cudd_Regular(f.0) as u64, Cudd_IsComplement(f.0)), out))
    }
    fn shortest_path(&mut self, f: CNode, weight: Option<&[i32]>) -> Option<(CNode, Vec<i32>, i64)> {
        let n = self.nvars();
        let mut w: Vec<c_int> = weight.map(|w| w.to_vec()).unwrap_or_default();
        w.push(0);
        let wp = if weight.is_some() { w.as_mut_ptr() } else { std::ptr::null_mut() };
        let mut sup = vec![-1 as c_int; n + 1];
        let mut len: c_int = -1;
        // SAFETY: arrays with one entry per variable.
        let r = unsafe { Cudd_ShortestPath(self.dd, f.0, wp, sup.as_mut_ptr(), &mut len) };
        sup.truncate(n);
        Some((self.keep(r)?, sup, len as i64))
    }
    fn largest_cube(&mut self, f: CNode) -> Option<(CNode, i64)> {
        let mut len: c_int = -1;
        // SAFETY: live node; out parameter.
        let r = unsafe { Cudd_LargestCube(self.dd, f.0, &mut len) };
        Some((self.keep(r)?, len as i64))
    }
    fn shortest_length(&mut self, f: CNode, weight: Option<&[i32]>) -> i64 {
        let mut w: Vec<c_int> = weight.map(|w| w.to_vec()).unwrap_or_default();
        w.push(0);
        let wp = if weight.is_some() { w.as_mut_ptr() } else { std::ptr::null_mut() };
        // SAFETY: one weight per variable or NULL.
        unsafe { Cudd_ShortestLength(self.dd, f.0, wp) as i64 }
    }
    fn decreasing(&mut self, f: CNode, i: usize) -> Option<CNode> {
        // SAFETY: live node, valid index.
        let r = unsafe { Cudd_Decreasing(self.dd, f.0, i as c_int) };
        self.keep(r)
    }
    fn increasing(&mut self, f: CNode, i: usize) -> Option<CNode> {
        // SAFETY: live node, valid index.
        let r = unsafe { Cudd_Increasing(self.dd, f.0, i as c_int) };
        self.keep(r)
    }
    fn equiv_dc(&mut self, f: CNode, g: CNode, d: CNode) -> bool {
        // SAFETY: live nodes.
        unsafe { Cudd_EquivDC(self.dd, f.0, g.0, d.0) != 0 }
    }
    fn bdd_leq_unless(&mut self, f: CNode, g: CNode, d: CNode) -> bool {
        // SAFETY: live nodes.
        unsafe { Cudd_bddLeqUnless(self.dd, f.0, g.0, d.0) != 0 }
    }
    fn bdd_make_prime(&mut self, cube: CNode, f: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddMakePrime(self.dd, cube.0, f.0) };
        self.keep(r)
    }
    fn bdd_maximally_expand(&mut self, lb: CNode, ub: CNode, f: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddMaximallyExpand(self.dd, lb.0, ub.0, f.0) };
        self.keep(r)
    }
    fn bdd_largest_prime_unate(&mut self, f: CNode, phase: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddLargestPrimeUnate(self.dd, f.0, phase.0) };
        self.keep(r)
    }
    fn bdd_constrain(&mut self, f: CNode, c: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddConstrain(self.dd, f.0, c.0) };
        self.keep(r)
    }
    fn bdd_restrict(&mut self, f: CNode, c: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddRestrict(self.dd, f.0, c.0) };
        self.keep(r)
    }
    fn bdd_np_and(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddNPAnd(self.dd, f.0, g.0) };
        self.keep(r)
    }
    fn bdd_constrain_decomp(&mut self, f: CNode) -> Option<Vec<CNode>> {
        // SAFETY: live node; result array of dd->size referenced nodes.
        let p = unsafe { Cudd_bddConstrainDecomp(self.dd, f.0) };
        let n = self.nvars();
        self.take_ref_nodes(p, n)
    }
    fn bdd_char_to_vect(&mut self, f: CNode) -> Option<Vec<CNode>> {
        // SAFETY: live node; result array of dd->size referenced nodes.
        let p = unsafe { Cudd_bddCharToVect(self.dd, f.0) };
        let n = self.nvars();
        self.take_ref_nodes(p, n)
    }
    fn bdd_li_compaction(&mut self, f: CNode, c: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddLICompaction(self.dd, f.0, c.0) };
        self.keep(r)
    }
    fn bdd_squeeze(&mut self, l: CNode, u: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddSqueeze(self.dd, l.0, u.0) };
        self.keep(r)
    }
    fn bdd_interpolate(&mut self, l: CNode, u: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddInterpolate(self.dd, l.0, u.0) };
        self.keep(r)
    }
    fn bdd_minimize(&mut self, f: CNode, c: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_bddMinimize(self.dd, f.0, c.0) };
        self.keep(r)
    }
}

// ---------------------------------------------------------------------------
// Checks
// ---------------------------------------------------------------------------

/// All checks of this category, instantiated for implementation `I`.
pub fn checks<I: BddUtilOps>() -> Vec<Check> {
    vec![
        ("sharing_size", check_sharing_size::<I>),
        ("count_minterm", check_counts::<I>),
        ("count_path", check_paths::<I>),
        ("density", check_density::<I>),
        ("cof_minterm", check_cof_minterm::<I>),
        ("support", check_support::<I>),
        ("vector_support", check_vector_support::<I>),
        ("classify_support", check_classify_support::<I>),
        ("bdd_compute_cube", check_cubes::<I>),
        ("eval", check_eval::<I>),
        ("bdd_pick_one_cube", check_pick_one_cube::<I>),
        ("bdd_pick_one_minterm", check_pick_one_minterm::<I>),
        ("bdd_pick_arbitrary_minterms", check_pick_arbitrary_minterms::<I>),
        ("subset_with_mask_vars", check_subset_with_mask_vars::<I>),
        ("split_set", check_split_set::<I>),
        ("foreach_cube", check_foreach_cube::<I>),
        ("foreach_prime", check_foreach_prime::<I>),
        ("foreach_node", check_foreach_node::<I>),
        ("shortest_path", check_shortest_path::<I>),
        ("largest_cube", check_largest_cube::<I>),
        ("decreasing", check_unate::<I>),
        ("equiv_dc", check_equiv_dc::<I>),
        ("bdd_make_prime", check_make_prime::<I>),
        ("bdd_maximally_expand", check_maximally_expand::<I>),
        ("bdd_largest_prime_unate", check_largest_prime_unate::<I>),
        ("bdd_constrain", check_constrain::<I>),
        ("bdd_restrict", check_restrict_family::<I>),
        ("bdd_constrain_decomp", check_constrain_decomp::<I>),
        ("bdd_char_to_vect", check_char_to_vect::<I>),
        ("bdd_squeeze", check_squeeze::<I>),
    ]
}

/// Checks that crash the C library (see `tests/bdd_util.rs`); not part of [`checks`].
pub fn crashing_checks<I: BddUtilOps>() -> Vec<Check> {
    vec![("split_set_infeasible", check_split_set_infeasible::<I>)]
}

/// Indices of the variables in a bitmask.
fn mask_vars(mask: u32, n: usize) -> Vec<usize> {
    (0..n).filter(|i| mask >> i & 1 == 1).collect()
}

/// Reads back an optional BDD.
fn tt_of<I: DdImpl>(d: &I, b: Option<I::Bdd>) -> Option<Tt> {
    b.map(|x| d.bdd_to_tt(x))
}

/// Calls an operation returning `Option<Bdd>` and reads the result back.
macro_rules! rd {
    ($d:ident, $e:expr) => {{
        let b = $e;
        tt_of($d, b)
    }};
}

/// Edge-case functions for `n` variables (constants, literals, full cube, parity).
fn edge_tts(n: usize) -> Vec<Tt> {
    let mut v = vec![Tt::zero(n), Tt::one(n)];
    if n > 0 {
        v.push(Tt::var(n, 0));
        v.push(Tt::literal(n, n - 1, false));
        v.push(Cube::positive((1u32 << n) - 1).to_tt(n));
        v.push(Tt::from_fn(n, |m| m.count_ones() % 2 == 1));
    }
    v
}

/// A function: an edge case for the first cases, random afterwards.
fn pick_tt(r: &mut Rng, n: usize, case_tag: &str) -> Tt {
    let case: usize = case_tag.rsplit("case=").next().and_then(|s| s.trim_end_matches(']').parse().ok()).unwrap_or(99);
    let e = edge_tts(n);
    if case < e.len() {
        e[case].clone()
    } else {
        gen::tt(r, n)
    }
}

fn check_sharing_size<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "sharing_size", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let k = r.range(0, 4) as usize;
        let fs: Vec<Tt> = (0..k).map(|_| gen::tt(r, n)).collect();
        let bs: Vec<I::Bdd> = fs.iter().map(|f| d.bdd_from_tt(f)).collect();
        let got = d.sharing_size(&bs);
        let want = s::sharing_size(&fs, &d.order());
        st.record("sharing_size", got == want, || format!("{tag} fs={fs:?} got={got} want={want}"));
    });
}

fn check_counts<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "count_minterm", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        // nvars: the manager size, the support size or something larger
        let extra = r.below(5) as u32;
        let nv = *r.pick(&[n as u32, f.support().count_ones().max(n as u32), n as u32 + extra]);
        let got = d.count_minterm(b, nv as i32);
        let want = s::count_minterm(&f, nv);
        st.record("count_minterm", got == want, || format!("{tag} f={f:?} nvars={nv} got={got} want={want}"));
        let got = d.apa_count_minterm(b, nv as i32);
        let want = s::apa_count_minterm(&f, nv);
        st.record("apa_count_minterm", got == Some(want), || format!("{tag} f={f:?} nvars={nv} got={got:?} want={want}"));
        let got = d.epd_count_minterm(b, nv as i32);
        let want = s::epd_count_minterm(&f, nv);
        st.record("epd_count_minterm", got == Some(want), || format!("{tag} f={f:?} nvars={nv} got={got:?} want={want}"));
        let got = d.count_leaves(b);
        let want = s::count_leaves(&f);
        st.record("count_leaves", got == want as i32, || format!("{tag} f={f:?} got={got} want={want}"));
    });
}

fn check_paths<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "count_path", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        let order = d.order();
        let got = d.count_path(b);
        let want = s::count_path(&f, &order);
        st.record("count_path", got == want, || format!("{tag} f={f:?} got={got} want={want}"));
        let got = d.count_paths_to_non_zero(b);
        let want = s::count_paths_to_non_zero(&f, &order);
        st.record("count_paths_to_non_zero", got == want, || format!("{tag} f={f:?} got={got} want={want}"));
    });
}

fn check_density<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "density", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        let nv = if r.chance(0.4) { 0 } else { n as u32 + r.below(3) as u32 };
        let got = d.density(b, nv as i32);
        let want = s::density(&f, nv, &d.order());
        st.record("density", got == want, || format!("{tag} f={f:?} nvars={nv} got={got} want={want}"));
    });
}

fn check_cof_minterm<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "cof_minterm", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        let got = d.cof_minterm(b);
        let want = s::cof_minterm(&f);
        st.record("cof_minterm", got.as_ref() == Some(&want), || format!("{tag} f={f:?} got={got:?} want={want:?}"));
    });
}

fn check_support<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "support", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        let got = d.support(b).map(|x| d.bdd_to_tt(x));
        let want = s::support(&f);
        st.record("support", got.as_ref() == Some(&want), || format!("{tag} f={f:?} got={got:?} want={want:?}"));
        let got = d.support_index(b);
        let want = s::support_index(&f);
        st.record("support_index", got.as_ref() == Some(&want), || format!("{tag} f={f:?} got={got:?} want={want:?}"));
        let got = d.support_indices(b);
        let want = s::support_indices(&f);
        st.record("support_indices", got.as_ref() == Some(&want), || format!("{tag} f={f:?} got={got:?} want={want:?}"));
        let got = d.support_size(b);
        let want = s::support_size(&f);
        st.record("support_size", got == want, || format!("{tag} f={f:?} got={got} want={want}"));
    });
}

fn check_vector_support<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "vector_support", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let k = r.range(1, 4) as usize;
        let fs: Vec<Tt> = (0..k).map(|_| pick_tt(r, n, tag)).collect();
        let bs: Vec<I::Bdd> = fs.iter().map(|f| d.bdd_from_tt(f)).collect();
        let got = d.vector_support(&bs).map(|x| d.bdd_to_tt(x));
        let want = s::vector_support(&fs, n);
        st.record("vector_support", got.as_ref() == Some(&want), || format!("{tag} fs={fs:?} got={got:?} want={want:?}"));
        let got = d.vector_support_index(&bs);
        let want = s::vector_support_index(&fs, n);
        st.record("vector_support_index", got.as_ref() == Some(&want), || format!("{tag} fs={fs:?} got={got:?} want={want:?}"));
        let got = d.vector_support_indices(&bs);
        let want = s::vector_support_indices(&fs, n);
        st.record("vector_support_indices", got.as_ref() == Some(&want), || format!("{tag} fs={fs:?} got={got:?} want={want:?}"));
        let got = d.vector_support_size(&bs);
        let want = s::vector_support_size(&fs);
        st.record("vector_support_size", got == want, || format!("{tag} fs={fs:?} got={got} want={want}"));
    });
}

fn check_classify_support<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "classify_support", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let (f, g) = (pick_tt(r, n, tag), gen::tt(r, n));
        let (bf, bg) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g));
        let got = d.classify_support(bf, bg).map(|(a, b, c)| (d.bdd_to_tt(a), d.bdd_to_tt(b), d.bdd_to_tt(c)));
        let want = s::classify_support(&f, &g);
        st.record("classify_support", got.as_ref() == Some(&want), || format!("{tag} f={f:?} g={g:?} got={got:?} want={want:?}"));
    });
}

fn check_cubes<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_compute_cube", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        // bdd_compute_cube: random distinct variables (in random order), optional phase
        let mut vars = mask_vars(gen::var_set(r, n), n);
        let p = r.perm(vars.len());
        vars = p.iter().map(|&i| vars[i]).collect();
        let phase: Option<Vec<i32>> = r.chance(0.6).then(|| vars.iter().map(|_| r.range(0, 2) as i32).collect());
        let got = rd!(d, d.bdd_compute_cube(&vars, phase.as_deref()));
        let want = s::bdd_compute_cube(n, &vars, phase.as_deref());
        st.record("bdd_compute_cube", got.as_ref() == Some(&want), || format!("{tag} vars={vars:?} phase={phase:?} got={got:?} want={want:?}"));
        // indices_to_cube
        let got = rd!(d, d.indices_to_cube(&vars));
        let want = s::indices_to_cube(n, &vars);
        st.record("indices_to_cube", got.as_ref() == Some(&want), || format!("{tag} vars={vars:?} got={got:?} want={want:?}"));
        // cube_array_to_bdd: entries 0, 1, 2 and other "absent" values
        let arr: Vec<i32> = (0..n).map(|_| *r.pick(&[0, 1, 2, 2, 5, -1])).collect();
        let got = rd!(d, d.cube_array_to_bdd(&arr));
        let want = s::cube_array_to_bdd(&arr);
        st.record("cube_array_to_bdd", got.as_ref() == Some(&want), || format!("{tag} array={arr:?} got={got:?} want={want:?}"));
        // bdd_to_cube_array on cubes, constants and non-cubes
        let f = if r.chance(0.5) { gen::cube(r, n).to_tt(n) } else { pick_tt(r, n, tag) };
        let b = d.bdd_from_tt(&f);
        let got = d.bdd_to_cube_array(b);
        let want = s::bdd_to_cube_array(&f);
        st.record("bdd_to_cube_array", got == want, || format!("{tag} f={f:?} got={got:?} want={want:?}"));
    });
}

fn check_eval<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "eval", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        let inputs: Vec<i32> = (0..n).map(|_| r.range(0, 1) as i32).collect();
        let res = d.eval(b, &inputs);
        let got = d.bdd_to_tt(res);
        let want = s::eval(&f, &inputs);
        st.record("eval", got.as_const() == Some(want), || format!("{tag} f={f:?} inputs={inputs:?} got={got:?} want={want}"));
    });
}

fn check_pick_one_cube<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_pick_one_cube", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        let got = d.bdd_pick_one_cube(b);
        st.record("bdd_pick_one_cube", s::bdd_pick_one_cube_ok(&f, got.as_deref()), || format!("{tag} f={f:?} got={got:?}"));
    });
}

fn check_pick_one_minterm<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_pick_one_minterm", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        // mostly a superset of the support, sometimes an arbitrary set
        let vmask = if r.chance(0.8) { f.support() | gen::var_set(r, n) } else { gen::var_set(r, n) };
        let mut vars = mask_vars(vmask, n);
        let p = r.perm(vars.len());
        vars = p.iter().map(|&i| vars[i]).collect();
        let got = rd!(d, d.bdd_pick_one_minterm(b, &vars));
        st.record("bdd_pick_one_minterm", s::bdd_pick_one_minterm_ok(&f, vmask, got.as_ref()), || {
            format!("{tag} f={f:?} vars={vars:?} got={got:?}")
        });
    });
}

fn check_pick_arbitrary_minterms<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_pick_arbitrary_minterms", 0, cfg.nmax_slow, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        let vmask = f.support() | gen::var_set(r, n);
        let vars = mask_vars(vmask, n);
        let avail = f.count() >> (n as u32 - vmask.count_ones());
        let k = if r.chance(0.15) { avail as usize + 1 } else { r.range(1, (avail.clamp(1, 8)) as i64) as usize };
        let got: Option<Vec<Tt>> = d.bdd_pick_arbitrary_minterms(b, &vars, k).map(|v| v.into_iter().map(|x| d.bdd_to_tt(x)).collect());
        st.record("bdd_pick_arbitrary_minterms", s::bdd_pick_arbitrary_minterms_ok(&f, vmask, k, got.as_deref()), || {
            format!("{tag} f={f:?} vars={vars:?} k={k} got={got:?}")
        });
    });
}

fn check_subset_with_mask_vars<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "subset_with_mask_vars", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        let vmask = f.support() | gen::var_set(r, n);
        let mut vars = mask_vars(vmask, n);
        let p = r.perm(vars.len());
        vars = p.iter().map(|&i| vars[i]).collect();
        let mut mask = mask_vars(gen::var_set(r, n) & vmask, n);
        let p = r.perm(mask.len());
        mask = p.iter().map(|&i| mask[i]).collect();
        let got = rd!(d, d.subset_with_mask_vars(b, &vars, &mask));
        st.record("subset_with_mask_vars", s::subset_with_mask_vars_ok(&f, &d.order(), &mask, got.as_ref()), || {
            format!("{tag} f={f:?} vars={vars:?} mask={mask:?} got={got:?}")
        });
    });
}

fn check_split_set<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    if I::UNPORTED.contains(&"split_set") {
        return;
    }
    split_set_cases::<I>(cfg, st, "split_set", false);
}

/// `Cudd_SplitSet` with `m` larger than the number of minterms of `S` (but at most
/// `2^|xVars|`). The C library recurses without bound and overflows the stack here, so this
/// check is only run in a child process by the ignored deviation test.
fn check_split_set_infeasible<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    split_set_cases::<I>(cfg, st, "split_set_infeasible", true);
}

fn split_set_cases<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats, op: &'static str, infeasible: bool) {
    for_cases::<I>(cfg, st, op, 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let sf = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&sf);
        let xmask = sf.support() | gen::var_set(r, n);
        let xvars = mask_vars(xmask, n);
        let avail = sf.count() >> (n as u32 - xmask.count_ones());
        let max = 1u64 << xmask.count_ones();
        let m = if infeasible {
            if avail >= max {
                return;
            }
            r.range(avail as i64 + 1, max as i64) as f64
        } else {
            r.range(0, avail as i64) as f64
        };
        let got = rd!(d, d.split_set(b, &xvars, m));
        st.record(op, s::split_set_ok(&sf, xmask, m, got.as_ref()), || format!("{tag} S={sf:?} xvars={xvars:?} m={m} got={got:?}"));
    });
}

fn check_foreach_cube<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "foreach_cube", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        let got = d.foreach_cube(b);
        let ok = got.as_ref().is_some_and(|c| s::foreach_cube_ok(&f, c));
        st.record("foreach_cube", ok, || format!("{tag} f={f:?} got={got:?}"));
    });
}

fn check_foreach_prime<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "foreach_prime", 0, cfg.nmax_slow, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let a = pick_tt(r, n, tag);
        let (l, u) = if r.chance(0.5) { (a.clone(), a) } else { let x = gen::tt(r, n); (a.and(&x), a.or(&gen::tt(r, n))) };
        let (bl, bu) = (d.bdd_from_tt(&l), d.bdd_from_tt(&u));
        let got = d.foreach_prime(bl, bu);
        let ok = got.as_ref().is_some_and(|c| s::foreach_prime_ok(&l, &u, c));
        st.record("foreach_prime", ok, || format!("{tag} l={l:?} u={u:?} got={got:?}"));
        if let Some(c) = &got {
            st.record("foreach_prime_irredundant", s::is_irredundant_cover(&l, c), || format!("{tag} l={l:?} u={u:?} got={got:?}"));
        }
    });
}

fn check_foreach_node<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "foreach_node", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        let got = d.foreach_node(b);
        let ok = got.as_ref().is_some_and(|(root, nodes)| s::foreach_node_ok(&f, &d.order(), *root, nodes));
        st.record("foreach_node", ok, || format!("{tag} f={f:?} got={got:?}"));
    });
}

fn check_shortest_path<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "shortest_path", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        let order = d.order();
        let weight: Option<Vec<i32>> = r.chance(0.6).then(|| (0..n).map(|_| r.range(0, 5) as i32).collect());
        let got = d.shortest_path(b, weight.as_deref()).map(|(p, sup, len)| (d.bdd_to_tt(p), sup, len));
        let ok = got.as_ref().is_some_and(|(p, sup, len)| s::shortest_path_ok(&f, &order, weight.as_deref(), p, sup, *len));
        st.record("shortest_path", ok, || format!("{tag} f={f:?} weight={weight:?} got={got:?}"));
        let got = d.shortest_length(b, weight.as_deref());
        let want = s::shortest_length(&f, &order, weight.as_deref());
        let ok = match want {
            Some(w) => got == w,
            None => got > (n as i64) * 5,
        };
        st.record("shortest_length", ok, || format!("{tag} f={f:?} weight={weight:?} got={got} want={want:?}"));
    });
}

fn check_largest_cube<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "largest_cube", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        let got = d.largest_cube(b).map(|(c, l)| (d.bdd_to_tt(c), l));
        let ok = got.as_ref().is_some_and(|(c, l)| s::largest_cube_ok(&f, &d.order(), c, Some(*l)));
        st.record("largest_cube", ok, || format!("{tag} f={f:?} got={got:?}"));
    });
}

fn check_unate<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "decreasing", 1, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = if r.chance(0.4) { unate_tt(r, n).0 } else { pick_tt(r, n, tag) };
        let b = d.bdd_from_tt(&f);
        let i = r.below(n as u64) as usize;
        let got = rd!(d, d.decreasing(b, i)).and_then(|t| t.as_const());
        let want = s::decreasing(&f, i);
        st.record("decreasing", got == Some(want), || format!("{tag} f={f:?} i={i} got={got:?} want={want}"));
        let got = rd!(d, d.increasing(b, i)).and_then(|t| t.as_const());
        let want = s::increasing(&f, i);
        st.record("increasing", got == Some(want), || format!("{tag} f={f:?} i={i} got={got:?} want={want}"));
    });
}

fn check_equiv_dc<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "equiv_dc", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        // make the property hold reasonably often
        let dc = gen::tt(r, n);
        let g = if r.chance(0.5) { f.xor(&dc.and(&gen::tt(r, n))) } else { gen::tt(r, n) };
        let (bf, bg, bd) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g), d.bdd_from_tt(&dc));
        let got = d.equiv_dc(bf, bg, bd);
        let want = s::equiv_dc(&f, &g, &dc);
        st.record("equiv_dc", got == want, || format!("{tag} f={f:?} g={g:?} d={dc:?} got={got} want={want}"));
        let g2 = if r.chance(0.5) { f.and_not(&dc).or(&gen::tt(r, n)) } else { g.clone() };
        let bg2 = d.bdd_from_tt(&g2);
        let got = d.bdd_leq_unless(bf, bg2, bd);
        let want = s::bdd_leq_unless(&f, &g2, &dc);
        st.record("bdd_leq_unless", got == want, || format!("{tag} f={f:?} g={g2:?} d={dc:?} got={got} want={want}"));
    });
}

fn check_make_prime<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_make_prime", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let cube = match r.below(6) {
            0 => gen::tt(r, n), // usually not a cube
            1 => Tt::zero(n),
            2 => gen::cube(r, n).to_tt(n),
            _ => {
                // an implicant: the cube of a minterm of f with some literals dropped
                match f.minterms().nth(r.below(f.count().max(1)) as usize) {
                    Some(m) => {
                        let keep = r.mask(n, 0.7) | 1;
                        let all = (1u32 << n) - 1;
                        let c = Cube { pos: m & keep & all, neg: !m & keep & all };
                        if c.to_tt(n).leq(&f) {
                            c.to_tt(n)
                        } else {
                            Cube { pos: m, neg: !m & all }.to_tt(n)
                        }
                    }
                    None => gen::cube(r, n).to_tt(n),
                }
            }
        };
        let (bc, bf) = (d.bdd_from_tt(&cube), d.bdd_from_tt(&f));
        let got = rd!(d, d.bdd_make_prime(bc, bf));
        st.record("bdd_make_prime", s::bdd_make_prime_ok(&cube, &f, got.as_ref()), || format!("{tag} cube={cube:?} f={f:?} got={got:?}"));
    });
}

fn check_maximally_expand<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_maximally_expand", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        // lb: a non-zero cube (zero lb violates an assertion in C, see U-21)
        let lbc = match f.minterms().nth(r.below(f.count().max(1)) as usize) {
            Some(m) if r.chance(0.7) => {
                let all = (1u32 << n) - 1;
                Cube { pos: m & all, neg: !m & all }
            }
            _ => gen::cube(r, n),
        };
        // ub: lb with some literals removed (so lb <= ub), sometimes an unrelated cube
        let ubc = if r.chance(0.85) {
            let keep = r.mask(n, 0.5);
            Cube { pos: lbc.pos & keep, neg: lbc.neg & keep }
        } else {
            gen::cube(r, n)
        };
        let (lb, ub) = (lbc.to_tt(n), ubc.to_tt(n));
        let (bl, bu, bf) = (d.bdd_from_tt(&lb), d.bdd_from_tt(&ub), d.bdd_from_tt(&f));
        let got = rd!(d, d.bdd_maximally_expand(bl, bu, bf));
        let want = s::bdd_maximally_expand(&lb, &ub, &f);
        st.record("bdd_maximally_expand", got == want, || format!("{tag} lb={lb:?} ub={ub:?} f={f:?} got={got:?} want={want:?}"));
    });
}

/// A random unate function together with a phase cube: positive literal for variables
/// where it is increasing, negative where decreasing (full minterm cube).
fn unate_tt(r: &mut Rng, n: usize) -> (Tt, Cube) {
    let k = r.range(0, 4);
    let mut f = if r.chance(0.1) { Tt::one(n) } else { Tt::zero(n) };
    for _ in 0..k {
        f = f.or(&Cube::positive(r.mask(n, 0.4)).to_tt(n));
    }
    let flip = r.mask(n, 0.5);
    let g = Tt::from_fn(n, |m| f.get(m ^ flip));
    let all = (1u32 << n) - 1;
    (g, Cube { pos: !flip & all, neg: flip & all })
}

fn check_largest_prime_unate<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_largest_prime_unate", 0, cfg.nmax_slow, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let (f, phase) = unate_tt(r, n);
        let (bf, bp) = (d.bdd_from_tt(&f), d.bdd_cube(&phase));
        let got = rd!(d, d.bdd_largest_prime_unate(bf, bp));
        st.record("bdd_largest_prime_unate", s::bdd_largest_prime_unate_ok(&f, got.as_ref()), || {
            format!("{tag} f={f:?} phase={phase:?} got={got:?}")
        });
    });
}

fn check_constrain<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_constrain", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let c = pick_tt(r, n, tag);
        let (bf, bc) = (d.bdd_from_tt(&f), d.bdd_from_tt(&c));
        let got = rd!(d, d.bdd_constrain(bf, bc));
        let want = s::bdd_constrain(&f, &c, &d.order());
        st.record("bdd_constrain", got.as_ref() == Some(&want), || format!("{tag} f={f:?} c={c:?} got={got:?} want={want:?}"));
    });
}

/// Restrict, NPAnd, LICompaction, Minimize, Interpolate: the relations on `(f, c)`.
fn check_restrict_family<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_restrict", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let order = d.order();
        let f = gen::tt(r, n);
        let c = pick_tt(r, n, tag);
        let (bf, bc) = (d.bdd_from_tt(&f), d.bdd_from_tt(&c));
        let got = rd!(d, d.bdd_restrict(bf, bc));
        let ok = got.as_ref().is_some_and(|g| s::bdd_restrict_ok(&f, &c, &order, g));
        st.record("bdd_restrict", ok, || format!("{tag} f={f:?} c={c:?} got={got:?}"));
        let got = rd!(d, d.bdd_np_and(bf, bc));
        let ok = got.as_ref().is_some_and(|g| s::bdd_np_and_ok(&f, &c, g));
        st.record("bdd_np_and", ok, || format!("{tag} f={f:?} g={c:?} got={got:?}"));
        let got = rd!(d, d.bdd_li_compaction(bf, bc));
        let ok = got.as_ref().is_some_and(|g| s::bdd_li_compaction_ok(&f, &c, &order, g));
        st.record("bdd_li_compaction", ok, || format!("{tag} f={f:?} c={c:?} got={got:?}"));
        if I::UNPORTED.contains(&"bdd_minimize") {
            return;
        }
        let got = rd!(d, d.bdd_minimize(bf, bc));
        let ok = got.as_ref().is_some_and(|g| s::bdd_minimize_ok(&f, &c, g));
        st.record("bdd_minimize", ok, || format!("{tag} f={f:?} c={c:?} got={got:?}"));
    });
}

fn check_constrain_decomp<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_constrain_decomp", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        let got: Option<Vec<Tt>> = d.bdd_constrain_decomp(b).map(|v| v.into_iter().map(|x| d.bdd_to_tt(x)).collect());
        let ok = got.as_ref().is_some_and(|c| s::bdd_constrain_decomp_ok(&f, &d.order(), c));
        st.record("bdd_constrain_decomp", ok, || format!("{tag} f={f:?} got={got:?}"));
    });
}

fn check_char_to_vect<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_char_to_vect", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = pick_tt(r, n, tag);
        let b = d.bdd_from_tt(&f);
        let got: Option<Vec<Tt>> = d.bdd_char_to_vect(b).map(|v| v.into_iter().map(|x| d.bdd_to_tt(x)).collect());
        st.record("bdd_char_to_vect", s::bdd_char_to_vect_ok(&f, &d.order(), got.as_deref()), || format!("{tag} f={f:?} got={got:?}"));
    });
}

/// Squeeze and Interpolate on intervals `l <= u`.
fn check_squeeze<I: BddUtilOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_squeeze", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let a = pick_tt(r, n, tag);
        let l = a.and(&gen::tt(r, n));
        let u = a.or(&gen::tt(r, n));
        let (bl, bu) = (d.bdd_from_tt(&l), d.bdd_from_tt(&u));
        let got = rd!(d, d.bdd_squeeze(bl, bu));
        let ok = got.as_ref().is_some_and(|g| s::bdd_squeeze_ok(&l, &u, g));
        st.record("bdd_squeeze", ok, || format!("{tag} l={l:?} u={u:?} got={got:?}"));
        let got = rd!(d, d.bdd_interpolate(bl, bu));
        let ok = got.as_ref().is_some_and(|g| s::bdd_interpolate_ok(&l, &u, g));
        st.record("bdd_interpolate", ok, || format!("{tag} l={l:?} u={u:?} got={got:?}"));
    });
}
