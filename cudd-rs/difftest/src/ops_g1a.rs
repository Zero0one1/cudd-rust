//! Differential operations of work package G1a (cuddBddAbs.c, cuddAndAbs.c,
//! cuddCof.c, cuddCompose.c, cuddGenCof.c).
//!
//! [`run_g1a`](crate::ops_g1a::run_g1a) runs a lockstep sequence that interleaves the core operations
//! of [`crate::gen_op`] with the G1a operations of [`G1aOp`](crate::ops_g1a::G1aOp), and compares
//! after every step exactly what [`crate::run`] compares: truth tables and
//! `Cudd_DagSize` of every new result, scalar results, the manager counters
//! (`keys`, `dead`, slots, `minDead`, GCs, peak nodes, order) and periodic
//! `Cudd_DebugCheck`. Vector results (`Cudd_bddConstrainDecomp`,
//! `Cudd_bddCharToVect`) are compared component by component.

#![allow(non_snake_case)]

use std::os::raw::{c_char, c_int, c_uint, c_void};

use cudd::{DdManager, DdNode};

use crate::ffi::{fclose, DdManager as CDdManager, DdNode as CDdNode, FILE};
use crate::{assignments, gen_op, CSide, Mismatch, Op, OpResult, RSide, Rng, RunConfig, RunStats};

extern "C" {
    fn Cudd_bddExistAbstract(m: *mut CDdManager, f: *mut CDdNode, cube: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_bddExistAbstractLimit(m: *mut CDdManager, f: *mut CDdNode, cube: *mut CDdNode, limit: c_uint)
        -> *mut CDdNode;
    fn Cudd_bddXorExistAbstract(m: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode, cube: *mut CDdNode)
        -> *mut CDdNode;
    fn Cudd_bddUnivAbstract(m: *mut CDdManager, f: *mut CDdNode, cube: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_bddBooleanDiff(m: *mut CDdManager, f: *mut CDdNode, x: c_int) -> *mut CDdNode;
    fn Cudd_bddVarIsDependent(m: *mut CDdManager, f: *mut CDdNode, var: *mut CDdNode) -> c_int;
    fn Cudd_bddAndAbstract(m: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode, cube: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_bddAndAbstractLimit(
        m: *mut CDdManager,
        f: *mut CDdNode,
        g: *mut CDdNode,
        cube: *mut CDdNode,
        limit: c_uint,
    ) -> *mut CDdNode;
    fn Cudd_Cofactor(m: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_CheckCube(m: *mut CDdManager, g: *mut CDdNode) -> c_int;
    fn Cudd_VarsAreSymmetric(m: *mut CDdManager, f: *mut CDdNode, i1: c_int, i2: c_int) -> c_int;
    fn Cudd_bddCompose(m: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode, v: c_int) -> *mut CDdNode;
    fn Cudd_bddPermute(m: *mut CDdManager, f: *mut CDdNode, permut: *mut c_int) -> *mut CDdNode;
    fn Cudd_bddVarMap(m: *mut CDdManager, f: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_SetVarMap(m: *mut CDdManager, x: *mut *mut CDdNode, y: *mut *mut CDdNode, n: c_int) -> c_int;
    fn Cudd_bddSwapVariables(
        m: *mut CDdManager,
        f: *mut CDdNode,
        x: *mut *mut CDdNode,
        y: *mut *mut CDdNode,
        n: c_int,
    ) -> *mut CDdNode;
    fn Cudd_bddAdjPermuteX(m: *mut CDdManager, f: *mut CDdNode, x: *mut *mut CDdNode, n: c_int) -> *mut CDdNode;
    fn Cudd_bddVectorCompose(m: *mut CDdManager, f: *mut CDdNode, vector: *mut *mut CDdNode) -> *mut CDdNode;
    fn Cudd_bddConstrain(m: *mut CDdManager, f: *mut CDdNode, c: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_bddRestrict(m: *mut CDdManager, f: *mut CDdNode, c: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_bddNPAnd(m: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_bddConstrainDecomp(m: *mut CDdManager, f: *mut CDdNode) -> *mut *mut CDdNode;
    fn Cudd_bddCharToVect(m: *mut CDdManager, f: *mut CDdNode) -> *mut *mut CDdNode;
    fn Cudd_bddLICompaction(m: *mut CDdManager, f: *mut CDdNode, c: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_bddSqueeze(m: *mut CDdManager, l: *mut CDdNode, u: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_bddInterpolate(m: *mut CDdManager, l: *mut CDdNode, u: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_bddComputeCube(m: *mut CDdManager, vars: *mut *mut CDdNode, phase: *mut c_int, n: c_int) -> *mut CDdNode;
    fn Cudd_Deref(n: *mut CDdNode);
    fn Cudd_ReadErrorCode(m: *mut CDdManager) -> c_int;
    fn Cudd_ClearErrorCode(m: *mut CDdManager);
    fn Cudd_SetStderr(m: *mut CDdManager, fp: *mut FILE);
    fn fopen(path: *const c_char, mode: *const c_char) -> *mut FILE;
    fn free(p: *mut c_void);
}

/// One G1a operation. Operand fields are pool positions (modulo the pool
/// length); `s` fields are seeds for derived arguments (variable subsets,
/// permutations, phases).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum G1aOp {
    /// `Cudd_bddExistAbstract(f, Cudd_Support(g))`.
    Exist(usize, usize),
    /// `Cudd_bddExistAbstractLimit(f, Cudd_Support(g), limit)`.
    ExistLimit(usize, usize, u32),
    /// `Cudd_bddExistAbstract(f, !x_v)` (error: not a positive cube).
    ExistBadCube(usize, usize),
    /// `Cudd_bddUnivAbstract(f, Cudd_Support(g))`.
    Univ(usize, usize),
    /// `Cudd_bddXorExistAbstract(f, g, Cudd_Support(h))`.
    XorExist(usize, usize, usize),
    /// `Cudd_bddAndAbstract(f, g, Cudd_Support(h))`.
    AndAbs(usize, usize, usize),
    /// `Cudd_bddAndAbstractLimit(f, g, Cudd_Support(h), limit)`.
    AndAbsLimit(usize, usize, usize, u32),
    /// `Cudd_bddBooleanDiff(f, x)` (x may be outside the manager).
    BooleanDiff(usize, usize),
    /// `Cudd_bddVarIsDependent(f, var_x)` (scalar).
    VarIsDependent(usize, usize),
    /// `Cudd_Cofactor(f, cube)` with a literal cube derived from `s`.
    Cofactor(usize, u64),
    /// `Cudd_Cofactor(f, g)` with an arbitrary g (may be rejected).
    CofactorAny(usize, usize),
    /// `Cudd_CheckCube(f)` (scalar).
    CheckCube(usize),
    /// `Cudd_VarsAreSymmetric(f, i, j)` (scalar; indices may be outside).
    VarsAreSymmetric(usize, usize, usize),
    /// `Cudd_bddCompose(f, g, v)`.
    Compose(usize, usize, usize),
    /// `Cudd_bddPermute(f, permutation derived from s)`.
    Permute(usize, u64),
    /// `Cudd_bddSwapVariables(f, x, y, k)` with disjoint sets from s.
    SwapVariables(usize, u64),
    /// `Cudd_bddAdjPermuteX(f, shuffled variables, size)`.
    AdjPermuteX(usize, u64),
    /// `Cudd_SetVarMap(x, y, k)` with disjoint sets from s (scalar).
    SetVarMap(u64),
    /// `Cudd_bddVarMap(f)` (NULL if no map is registered).
    VarMap(usize),
    /// `Cudd_bddVectorCompose(f, vector)`; vector entries from s.
    VectorCompose(usize, u64),
    /// `Cudd_bddConstrain(f, c)`.
    Constrain(usize, usize),
    /// `Cudd_bddRestrict(f, c)`.
    Restrict(usize, usize),
    /// `Cudd_bddNPAnd(f, g)`.
    NPAnd(usize, usize),
    /// `Cudd_bddLICompaction(f, c)`.
    LICompaction(usize, usize),
    /// `Cudd_bddSqueeze(f & g, f | g)`.
    Squeeze(usize, usize),
    /// `Cudd_bddInterpolate(f & g, f | g)`.
    Interpolate(usize, usize),
    /// `Cudd_bddConstrainDecomp(f)` (vector result).
    ConstrainDecomp(usize),
    /// `Cudd_bddCharToVect(f)` (vector result, NULL for f = 0).
    CharToVect(usize),
}

/// Generates a G1a operation.
pub fn gen_g1a(rng: &mut Rng) -> G1aOp {
    let a = rng.below(1 << 16);
    let b = rng.below(1 << 16);
    let c = rng.below(1 << 16);
    let s = rng.next_u64();
    let lim = rng.below(24) as u32;
    match rng.below(31) {
        0 | 1 => G1aOp::Exist(a, b),
        2 => G1aOp::ExistLimit(a, b, lim),
        3 => G1aOp::ExistBadCube(a, b),
        4 => G1aOp::Univ(a, b),
        5 | 6 => G1aOp::XorExist(a, b, c),
        7 | 8 => G1aOp::AndAbs(a, b, c),
        9 => G1aOp::AndAbsLimit(a, b, c, lim),
        10 => G1aOp::BooleanDiff(a, b),
        11 => G1aOp::VarIsDependent(a, b),
        12 => G1aOp::Cofactor(a, s),
        13 => G1aOp::CofactorAny(a, b),
        14 => G1aOp::CheckCube(a),
        15 => G1aOp::VarsAreSymmetric(a, b, c),
        16 => G1aOp::Compose(a, b, c),
        17 => G1aOp::Permute(a, s),
        18 => G1aOp::SwapVariables(a, s),
        19 => G1aOp::AdjPermuteX(a, s),
        20 => G1aOp::SetVarMap(s),
        21 => G1aOp::VarMap(a),
        22 => G1aOp::VectorCompose(a, s),
        23 | 24 => G1aOp::Constrain(a, b),
        25 | 26 => G1aOp::Restrict(a, b),
        27 => G1aOp::NPAnd(a, b),
        28 => G1aOp::LICompaction(a, b),
        29 => {
            if rng.below(2) == 0 {
                G1aOp::Squeeze(a, b)
            } else {
                G1aOp::Interpolate(a, b)
            }
        }
        _ => {
            if rng.below(2) == 0 {
                G1aOp::ConstrainDecomp(a)
            } else {
                G1aOp::CharToVect(a)
            }
        }
    }
}

/// Result of a G1a operation on one side.
#[derive(Debug)]
pub enum G1aResult<N> {
    /// A new function (referenced and pushed on the pool) or NULL.
    Node(Option<N>),
    /// A vector of referenced functions (not on the pool) or NULL.
    Nodes(Option<Vec<N>>),
    /// A scalar rendered as text.
    Scalar(String),
}

/* Derived arguments, computed identically on both sides from the seeds. */

fn shuffled(size: usize, s: u64) -> Vec<usize> {
    let mut rng = Rng::new(s);
    let mut idx: Vec<usize> = (0..size).collect();
    for i in (1..size).rev() {
        let j = rng.below(i + 1);
        idx.swap(i, j);
    }
    idx
}

/// Two disjoint index sets of equal length k.
fn disjoint_sets(size: usize, s: u64) -> (Vec<usize>, Vec<usize>) {
    let idx = shuffled(size, s);
    let k = (s >> 40) as usize % (size / 2 + 1);
    (idx[..k].to_vec(), idx[k..2 * k].to_vec())
}

/// Literal cube description: (indices, phases).
fn literal_cube(size: usize, s: u64) -> (Vec<usize>, Vec<i32>) {
    let mut idx = Vec::new();
    let mut ph = Vec::new();
    for i in 0..size {
        if (s >> (2 * i % 64)) & 1 == 1 {
            idx.push(i);
            ph.push(((s >> ((2 * i + 1) % 64)) & 1) as i32);
        }
    }
    (idx, ph)
}

fn err_code_c(dd: *mut CDdManager) -> String {
    // SAFETY: plain C calls on a valid manager.
    unsafe {
        let e = Cudd_ReadErrorCode(dd);
        Cudd_ClearErrorCode(dd);
        e.to_string()
    }
}

fn err_code_r(dd: &mut DdManager) -> String {
    let e = dd.read_error_code() as i32;
    dd.clear_error_code();
    e.to_string()
}

impl CSide {
    fn g(&self, i: usize) -> *mut CDdNode {
        self.pool[i % self.pool.len()]
    }

    /// Applies a G1a operation; node results are referenced and pushed.
    pub fn apply_g1a(&mut self, op: &G1aOp) -> G1aResult<*mut CDdNode> {
        if crate::stress::cfg::skip_named(crate::stress::cfg::variant_name(&format!("{:?}", op))) {
            return G1aResult::Scalar("skipped (stress config)".to_string());
        }
        let dd = self.dd;
        // SAFETY: all pointers come from this manager and are referenced;
        // arrays passed to C have the sizes C expects.
        unsafe {
            let size = crate::ffi::Cudd_ReadSize(dd) as usize;
            let support = |f: *mut CDdNode| {
                let s = crate::ffi::Cudd_Support(dd, f);
                crate::ffi::Cudd_Ref(s);
                s
            };
            let node = match *op {
                G1aOp::Exist(a, b) => {
                    let cube = support(self.g(b));
                    let r = Cudd_bddExistAbstract(dd, self.g(a), cube);
                    crate::ffi::Cudd_Ref(r);
                    crate::ffi::Cudd_RecursiveDeref(dd, cube);
                    Cudd_Deref(r);
                    r
                }
                G1aOp::ExistLimit(a, b, lim) => {
                    let cube = support(self.g(b));
                    let r = Cudd_bddExistAbstractLimit(dd, self.g(a), cube, lim);
                    if !r.is_null() {
                        crate::ffi::Cudd_Ref(r);
                    }
                    crate::ffi::Cudd_RecursiveDeref(dd, cube);
                    if !r.is_null() {
                        Cudd_Deref(r);
                    }
                    let e = err_code_c(dd);
                    if r.is_null() {
                        return G1aResult::Scalar(format!("NULL err {}", e));
                    }
                    r
                }
                G1aOp::ExistBadCube(a, b) => {
                    let v = crate::ffi::Cudd_bddIthVar(dd, (b % size) as c_int);
                    let r = Cudd_bddExistAbstract(dd, self.g(a), (v as usize ^ 1) as *mut CDdNode);
                    return G1aResult::Scalar(format!("{} err {}", r.is_null(), err_code_c(dd)));
                }
                G1aOp::Univ(a, b) => {
                    let cube = support(self.g(b));
                    let r = Cudd_bddUnivAbstract(dd, self.g(a), cube);
                    crate::ffi::Cudd_Ref(r);
                    crate::ffi::Cudd_RecursiveDeref(dd, cube);
                    Cudd_Deref(r);
                    r
                }
                G1aOp::XorExist(a, b, c) => {
                    let cube = support(self.g(c));
                    let r = Cudd_bddXorExistAbstract(dd, self.g(a), self.g(b), cube);
                    crate::ffi::Cudd_Ref(r);
                    crate::ffi::Cudd_RecursiveDeref(dd, cube);
                    Cudd_Deref(r);
                    r
                }
                G1aOp::AndAbs(a, b, c) => {
                    let cube = support(self.g(c));
                    let r = Cudd_bddAndAbstract(dd, self.g(a), self.g(b), cube);
                    crate::ffi::Cudd_Ref(r);
                    crate::ffi::Cudd_RecursiveDeref(dd, cube);
                    Cudd_Deref(r);
                    r
                }
                G1aOp::AndAbsLimit(a, b, c, lim) => {
                    let cube = support(self.g(c));
                    let r = Cudd_bddAndAbstractLimit(dd, self.g(a), self.g(b), cube, lim);
                    if !r.is_null() {
                        crate::ffi::Cudd_Ref(r);
                    }
                    crate::ffi::Cudd_RecursiveDeref(dd, cube);
                    if !r.is_null() {
                        Cudd_Deref(r);
                    }
                    let e = err_code_c(dd);
                    if r.is_null() {
                        return G1aResult::Scalar(format!("NULL err {}", e));
                    }
                    r
                }
                G1aOp::BooleanDiff(a, x) => Cudd_bddBooleanDiff(dd, self.g(a), (x % (size + 2)) as c_int),
                G1aOp::VarIsDependent(a, x) => {
                    let v = crate::ffi::Cudd_bddIthVar(dd, (x % size) as c_int);
                    return G1aResult::Scalar(Cudd_bddVarIsDependent(dd, self.g(a), v).to_string());
                }
                G1aOp::Cofactor(a, s) => {
                    let (idx, mut ph) = literal_cube(size, s);
                    let mut vars: Vec<*mut CDdNode> =
                        idx.iter().map(|&i| crate::ffi::Cudd_bddIthVar(dd, i as c_int)).collect();
                    let cube = Cudd_bddComputeCube(dd, vars.as_mut_ptr(), ph.as_mut_ptr(), vars.len() as c_int);
                    crate::ffi::Cudd_Ref(cube);
                    let r = Cudd_Cofactor(dd, self.g(a), cube);
                    crate::ffi::Cudd_Ref(r);
                    crate::ffi::Cudd_RecursiveDeref(dd, cube);
                    Cudd_Deref(r);
                    r
                }
                G1aOp::CofactorAny(a, b) => {
                    let r = Cudd_Cofactor(dd, self.g(a), self.g(b));
                    let e = err_code_c(dd);
                    if r.is_null() {
                        return G1aResult::Scalar(format!("NULL err {}", e));
                    }
                    r
                }
                G1aOp::CheckCube(a) => return G1aResult::Scalar(Cudd_CheckCube(dd, self.g(a)).to_string()),
                G1aOp::VarsAreSymmetric(a, i, j) => {
                    let r = Cudd_VarsAreSymmetric(dd, self.g(a), (i % (size + 2)) as c_int, (j % (size + 2)) as c_int);
                    return G1aResult::Scalar(r.to_string());
                }
                G1aOp::Compose(a, b, v) => Cudd_bddCompose(dd, self.g(a), self.g(b), (v % size) as c_int),
                G1aOp::Permute(a, s) => {
                    let mut permut: Vec<c_int> = shuffled(size, s).iter().map(|&i| i as c_int).collect();
                    Cudd_bddPermute(dd, self.g(a), permut.as_mut_ptr())
                }
                G1aOp::SwapVariables(a, s) => {
                    let (x, y) = disjoint_sets(size, s);
                    let mut xv: Vec<*mut CDdNode> =
                        x.iter().map(|&i| crate::ffi::Cudd_bddIthVar(dd, i as c_int)).collect();
                    let mut yv: Vec<*mut CDdNode> =
                        y.iter().map(|&i| crate::ffi::Cudd_bddIthVar(dd, i as c_int)).collect();
                    Cudd_bddSwapVariables(dd, self.g(a), xv.as_mut_ptr(), yv.as_mut_ptr(), x.len() as c_int)
                }
                G1aOp::AdjPermuteX(a, s) => {
                    let mut xv: Vec<*mut CDdNode> =
                        shuffled(size, s).iter().map(|&i| crate::ffi::Cudd_bddIthVar(dd, i as c_int)).collect();
                    Cudd_bddAdjPermuteX(dd, self.g(a), xv.as_mut_ptr(), size as c_int)
                }
                G1aOp::SetVarMap(s) => {
                    let (x, y) = disjoint_sets(size, s);
                    let mut xv: Vec<*mut CDdNode> =
                        x.iter().map(|&i| crate::ffi::Cudd_bddIthVar(dd, i as c_int)).collect();
                    let mut yv: Vec<*mut CDdNode> =
                        y.iter().map(|&i| crate::ffi::Cudd_bddIthVar(dd, i as c_int)).collect();
                    let r = Cudd_SetVarMap(dd, xv.as_mut_ptr(), yv.as_mut_ptr(), x.len() as c_int);
                    return G1aResult::Scalar(r.to_string());
                }
                G1aOp::VarMap(a) => Cudd_bddVarMap(dd, self.g(a)),
                G1aOp::VectorCompose(a, s) => {
                    let mut vect: Vec<*mut CDdNode> = (0..size)
                        .map(|i| {
                            if (s >> (i % 64)) & 3 == 3 {
                                self.g((s >> 20) as usize + 7 * i)
                            } else {
                                crate::ffi::Cudd_bddIthVar(dd, i as c_int)
                            }
                        })
                        .collect();
                    Cudd_bddVectorCompose(dd, self.g(a), vect.as_mut_ptr())
                }
                G1aOp::Constrain(a, b) => Cudd_bddConstrain(dd, self.g(a), self.g(b)),
                G1aOp::Restrict(a, b) => Cudd_bddRestrict(dd, self.g(a), self.g(b)),
                G1aOp::NPAnd(a, b) => Cudd_bddNPAnd(dd, self.g(a), self.g(b)),
                G1aOp::LICompaction(a, b) => Cudd_bddLICompaction(dd, self.g(a), self.g(b)),
                G1aOp::Squeeze(a, b) | G1aOp::Interpolate(a, b) => {
                    let l = crate::ffi::Cudd_bddAnd(dd, self.g(a), self.g(b));
                    crate::ffi::Cudd_Ref(l);
                    let u = crate::ffi::Cudd_bddOr(dd, self.g(a), self.g(b));
                    crate::ffi::Cudd_Ref(u);
                    let r = if matches!(op, G1aOp::Squeeze(..)) {
                        Cudd_bddSqueeze(dd, l, u)
                    } else {
                        Cudd_bddInterpolate(dd, l, u)
                    };
                    crate::ffi::Cudd_Ref(r);
                    crate::ffi::Cudd_RecursiveDeref(dd, l);
                    crate::ffi::Cudd_RecursiveDeref(dd, u);
                    Cudd_Deref(r);
                    r
                }
                G1aOp::ConstrainDecomp(a) | G1aOp::CharToVect(a) => {
                    let arr = if matches!(op, G1aOp::ConstrainDecomp(..)) {
                        Cudd_bddConstrainDecomp(dd, self.g(a))
                    } else {
                        Cudd_bddCharToVect(dd, self.g(a))
                    };
                    if arr.is_null() {
                        return G1aResult::Nodes(None);
                    }
                    let v: Vec<*mut CDdNode> = (0..size).map(|i| *arr.add(i)).collect();
                    free(arr as *mut c_void);
                    return G1aResult::Nodes(Some(v));
                }
            };
            if node.is_null() {
                return G1aResult::Node(None);
            }
            crate::ffi::Cudd_Ref(node);
            self.pool.push(node);
            G1aResult::Node(Some(node))
        }
    }

    /// Sends the manager's error output to /dev/null.
    pub fn silence_stderr(&mut self) -> *mut FILE {
        // SAFETY: plain C calls; the FILE is closed by `restore_stderr`.
        unsafe {
            let fp = fopen(c"/dev/null".as_ptr(), c"w".as_ptr());
            if !fp.is_null() {
                Cudd_SetStderr(self.dd, fp);
            }
            fp
        }
    }
}

impl RSide {
    fn g(&self, i: usize) -> DdNode {
        self.pool[i % self.pool.len()]
    }

    /// Applies a G1a operation; node results are referenced and pushed.
    pub fn apply_g1a(&mut self, op: &G1aOp) -> G1aResult<DdNode> {
        if crate::stress::cfg::skip_named(crate::stress::cfg::variant_name(&format!("{:?}", op))) {
            return G1aResult::Scalar("skipped (stress config)".to_string());
        }
        let size = self.dd.read_size() as usize;
        let node = match *op {
            G1aOp::Exist(a, b) => {
                let cube = self.dd.support(self.g(b)).unwrap();
                self.dd.ref_(cube);
                let r = self.dd.bdd_exist_abstract(self.g(a), cube).unwrap();
                self.dd.ref_(r);
                self.dd.recursive_deref(cube);
                self.dd.deref(r);
                Some(r)
            }
            G1aOp::ExistLimit(a, b, lim) => {
                let cube = self.dd.support(self.g(b)).unwrap();
                self.dd.ref_(cube);
                let r = self.dd.bdd_exist_abstract_limit(self.g(a), cube, lim);
                if let Some(r) = r {
                    self.dd.ref_(r);
                }
                self.dd.recursive_deref(cube);
                if let Some(r) = r {
                    self.dd.deref(r);
                }
                let e = err_code_r(&mut self.dd);
                if r.is_none() {
                    return G1aResult::Scalar(format!("NULL err {}", e));
                }
                r
            }
            G1aOp::ExistBadCube(a, b) => {
                let v = self.dd.bdd_ith_var((b % size) as i32).unwrap();
                let r = self.dd.bdd_exist_abstract(self.g(a), v.not());
                return G1aResult::Scalar(format!("{} err {}", r.is_none(), err_code_r(&mut self.dd)));
            }
            G1aOp::Univ(a, b) => {
                let cube = self.dd.support(self.g(b)).unwrap();
                self.dd.ref_(cube);
                let r = self.dd.bdd_univ_abstract(self.g(a), cube).unwrap();
                self.dd.ref_(r);
                self.dd.recursive_deref(cube);
                self.dd.deref(r);
                Some(r)
            }
            G1aOp::XorExist(a, b, c) => {
                let cube = self.dd.support(self.g(c)).unwrap();
                self.dd.ref_(cube);
                let r = self.dd.bdd_xor_exist_abstract(self.g(a), self.g(b), cube).unwrap();
                self.dd.ref_(r);
                self.dd.recursive_deref(cube);
                self.dd.deref(r);
                Some(r)
            }
            G1aOp::AndAbs(a, b, c) => {
                let cube = self.dd.support(self.g(c)).unwrap();
                self.dd.ref_(cube);
                let r = self.dd.bdd_and_abstract(self.g(a), self.g(b), cube).unwrap();
                self.dd.ref_(r);
                self.dd.recursive_deref(cube);
                self.dd.deref(r);
                Some(r)
            }
            G1aOp::AndAbsLimit(a, b, c, lim) => {
                let cube = self.dd.support(self.g(c)).unwrap();
                self.dd.ref_(cube);
                let r = self.dd.bdd_and_abstract_limit(self.g(a), self.g(b), cube, lim);
                if let Some(r) = r {
                    self.dd.ref_(r);
                }
                self.dd.recursive_deref(cube);
                if let Some(r) = r {
                    self.dd.deref(r);
                }
                let e = err_code_r(&mut self.dd);
                if r.is_none() {
                    return G1aResult::Scalar(format!("NULL err {}", e));
                }
                r
            }
            G1aOp::BooleanDiff(a, x) => self.dd.bdd_boolean_diff(self.g(a), (x % (size + 2)) as i32),
            G1aOp::VarIsDependent(a, x) => {
                let v = self.dd.bdd_ith_var((x % size) as i32).unwrap();
                return G1aResult::Scalar(self.dd.bdd_var_is_dependent(self.g(a), v).to_string());
            }
            G1aOp::Cofactor(a, s) => {
                let (idx, ph) = literal_cube(size, s);
                let vars: Vec<DdNode> = idx.iter().map(|&i| self.dd.bdd_ith_var(i as i32).unwrap()).collect();
                let cube = self.dd.bdd_compute_cube(&vars, Some(&ph), vars.len() as i32).unwrap();
                self.dd.ref_(cube);
                let r = self.dd.cofactor(self.g(a), cube).unwrap();
                self.dd.ref_(r);
                self.dd.recursive_deref(cube);
                self.dd.deref(r);
                Some(r)
            }
            G1aOp::CofactorAny(a, b) => {
                let r = self.dd.cofactor(self.g(a), self.g(b));
                let e = err_code_r(&mut self.dd);
                if r.is_none() {
                    return G1aResult::Scalar(format!("NULL err {}", e));
                }
                r
            }
            G1aOp::CheckCube(a) => return G1aResult::Scalar(self.dd.check_cube(self.g(a)).to_string()),
            G1aOp::VarsAreSymmetric(a, i, j) => {
                let r = self.dd.vars_are_symmetric(self.g(a), (i % (size + 2)) as i32, (j % (size + 2)) as i32);
                return G1aResult::Scalar(r.to_string());
            }
            G1aOp::Compose(a, b, v) => self.dd.bdd_compose(self.g(a), self.g(b), (v % size) as i32),
            G1aOp::Permute(a, s) => {
                let permut: Vec<i32> = shuffled(size, s).iter().map(|&i| i as i32).collect();
                self.dd.bdd_permute(self.g(a), &permut)
            }
            G1aOp::SwapVariables(a, s) => {
                let (x, y) = disjoint_sets(size, s);
                let xv: Vec<DdNode> = x.iter().map(|&i| self.dd.bdd_ith_var(i as i32).unwrap()).collect();
                let yv: Vec<DdNode> = y.iter().map(|&i| self.dd.bdd_ith_var(i as i32).unwrap()).collect();
                self.dd.bdd_swap_variables(self.g(a), &xv, &yv, x.len() as i32)
            }
            G1aOp::AdjPermuteX(a, s) => {
                let xv: Vec<DdNode> =
                    shuffled(size, s).iter().map(|&i| self.dd.bdd_ith_var(i as i32).unwrap()).collect();
                self.dd.bdd_adj_permute_x(self.g(a), &xv, size as i32)
            }
            G1aOp::SetVarMap(s) => {
                let (x, y) = disjoint_sets(size, s);
                let xv: Vec<DdNode> = x.iter().map(|&i| self.dd.bdd_ith_var(i as i32).unwrap()).collect();
                let yv: Vec<DdNode> = y.iter().map(|&i| self.dd.bdd_ith_var(i as i32).unwrap()).collect();
                return G1aResult::Scalar(self.dd.set_var_map(&xv, &yv, x.len() as i32).to_string());
            }
            G1aOp::VarMap(a) => self.dd.bdd_var_map(self.g(a)),
            G1aOp::VectorCompose(a, s) => {
                let vect: Vec<DdNode> = (0..size)
                    .map(|i| {
                        if (s >> (i % 64)) & 3 == 3 {
                            self.g((s >> 20) as usize + 7 * i)
                        } else {
                            self.dd.bdd_ith_var(i as i32).unwrap()
                        }
                    })
                    .collect();
                self.dd.bdd_vector_compose(self.g(a), &vect)
            }
            G1aOp::Constrain(a, b) => self.dd.bdd_constrain(self.g(a), self.g(b)),
            G1aOp::Restrict(a, b) => self.dd.bdd_restrict(self.g(a), self.g(b)),
            G1aOp::NPAnd(a, b) => self.dd.bdd_np_and(self.g(a), self.g(b)),
            G1aOp::LICompaction(a, b) => self.dd.bdd_li_compaction(self.g(a), self.g(b)),
            G1aOp::Squeeze(a, b) | G1aOp::Interpolate(a, b) => {
                let l = self.dd.bdd_and(self.g(a), self.g(b)).unwrap();
                self.dd.ref_(l);
                let u = self.dd.bdd_or(self.g(a), self.g(b)).unwrap();
                self.dd.ref_(u);
                let r = if matches!(op, G1aOp::Squeeze(..)) {
                    self.dd.bdd_squeeze(l, u).unwrap()
                } else {
                    self.dd.bdd_interpolate(l, u).unwrap()
                };
                self.dd.ref_(r);
                self.dd.recursive_deref(l);
                self.dd.recursive_deref(u);
                self.dd.deref(r);
                Some(r)
            }
            G1aOp::ConstrainDecomp(a) => return G1aResult::Nodes(self.dd.bdd_constrain_decomp(self.g(a))),
            G1aOp::CharToVect(a) => return G1aResult::Nodes(self.dd.bdd_char_to_vect(self.g(a))),
        };
        match node {
            None => G1aResult::Node(None),
            Some(n) => {
                self.dd.ref_(n);
                self.pool.push(n);
                G1aResult::Node(Some(n))
            }
        }
    }
}

/// Compares two node results (truth table on `rows` and `Cudd_DagSize`).
fn compare_node(c: &CSide, r: &mut RSide, cn: *mut CDdNode, rn: DdNode, rows: &[Vec<i32>]) -> Result<(), String> {
    if c.eval_rows(cn, rows) != r.eval_rows(rn, rows) {
        return Err("truth tables differ".to_string());
    }
    let cs = c.dag_size(cn);
    let rs = r.dd.dag_size(rn);
    if cs != rs {
        return Err(format!("DagSize C {} Rust {}", cs, rs));
    }
    Ok(())
}

/// Coverage counters of a G1a run.
#[derive(Debug, Default, Clone)]
pub struct G1aStats {
    /// Per operation name: (executions, non-NULL node results, NULL
    /// results, scalar results, vector components compared).
    pub per_op: std::collections::BTreeMap<String, [usize; 5]>,
}

impl G1aStats {
    fn bump(&mut self, op: &G1aOp, k: usize, by: usize) {
        let name = format!("{:?}", op);
        let name = name.split('(').next().unwrap().to_string();
        let e = self.per_op.entry(name).or_insert([0; 5]);
        e[0] += (k == 0) as usize;
        if k > 0 {
            e[k] += by;
        }
    }

    /// Adds the counters of another run.
    pub fn merge(&mut self, other: &G1aStats) {
        for (k, v) in &other.per_op {
            let e = self.per_op.entry(k.clone()).or_insert([0; 5]);
            for i in 0..5 {
                e[i] += v[i];
            }
        }
    }
}

/// Lockstep run interleaving core operations and G1a operations. About
/// `g1a_percent`% of the steps are G1a operations.
pub fn run_g1a(cfg: &RunConfig, g1a_percent: usize) -> Result<RunStats, Mismatch> {
    run_g1a_stats(cfg, g1a_percent).map(|(s, _)| s)
}

/// Like [`run_g1a`], also returning coverage counters.
pub fn run_g1a_stats(cfg: &RunConfig, g1a_percent: usize) -> Result<(RunStats, G1aStats), Mismatch> {
    let mut g1a = G1aStats::default();
    let mut rng = Rng::new(cfg.seed ^ 0x6A1A_6A1A);
    let mut c = CSide::with_sizes(cfg.init_vars, cfg.unique_slots, cfg.cache_size);
    let mut r = RSide::with_sizes(cfg.init_vars, cfg.unique_slots, cfg.cache_size);
    let devnull = c.silence_stderr();
    r.dd.set_stderr(Box::new(std::io::sink()));
    let seed32 = (cfg.seed % 1000) as i32 + 1;
    c.srandom(seed32);
    r.dd.srandom(seed32);
    let mut stats = RunStats::default();
    let fail = |step: usize, what: String| Mismatch { seed: cfg.seed, step, op: Op::NewVar, what };

    let result = (|| {
        for step in 1..=cfg.steps {
            let nvars = r.dd.read_size() as usize;
            let use_g1a = nvars > 0 && r.pool.len() >= 2 && rng.below(100) < g1a_percent;
            let rows = assignments(nvars, cfg.seed ^ (step as u64).wrapping_mul(0x9E37_79B9));
            if use_g1a {
                let op = gen_g1a(&mut rng);
                if cfg.verbose {
                    eprintln!("step {} {:?}", step, op);
                }
                let co = c.apply_g1a(&op);
                let ro = r.apply_g1a(&op);
                let what = |m: String| fail(step, format!("{:?}: {}", op, m));
                g1a.bump(&op, 0, 1);
                match (co, ro) {
                    (G1aResult::Node(None), G1aResult::Node(None)) => g1a.bump(&op, 2, 1),
                    (G1aResult::Node(Some(cn)), G1aResult::Node(Some(rn))) => {
                        compare_node(&c, &mut r, cn, rn, &rows).map_err(what)?;
                        g1a.bump(&op, 1, 1);
                    }
                    (G1aResult::Nodes(None), G1aResult::Nodes(None)) => g1a.bump(&op, 2, 1),
                    (G1aResult::Nodes(Some(cv)), G1aResult::Nodes(Some(rv))) => {
                        g1a.bump(&op, 4, cv.len());
                        if cv.len() != rv.len() {
                            return Err(what(format!("vector lengths C {} Rust {}", cv.len(), rv.len())));
                        }
                        for (k, (&cn, &rn)) in cv.iter().zip(&rv).enumerate() {
                            compare_node(&c, &mut r, cn, rn, &rows).map_err(|m| what(format!("component {}: {}", k, m)))?;
                        }
                        for &cn in &cv {
                            // SAFETY: components are referenced results of this manager.
                            unsafe { crate::ffi::Cudd_IterDerefBdd(c.dd, cn) };
                        }
                        for &rn in &rv {
                            r.dd.iter_deref_bdd(rn);
                        }
                    }
                    (G1aResult::Scalar(cs), G1aResult::Scalar(rs)) => {
                        if cs != rs {
                            return Err(what(format!("result C {} Rust {}", cs, rs)));
                        }
                        g1a.bump(&op, 3, 1);
                    }
                    (co, ro) => return Err(what(format!("result kinds differ: {:?} / {:?}", co, ro))),
                }
            } else {
                let op = gen_op(&mut rng, r.pool.len(), nvars, cfg.max_vars, cfg.pool_max);
                if cfg.verbose {
                    eprintln!("step {} {:?}", step, op);
                }
                let what = |m: String| fail(step, format!("{:?}: {}", op, m));
                /* Tree(1): C would abort at mtrGroup.c:648 on an inconsistent tree. */
                let (co, ro) = if crate::skip_tree_print(&c, &r, &op).map_err(&what)? {
                    stats.tree_print_skipped += 1;
                    (OpResult::Unit, OpResult::Unit)
                } else {
                    (c.apply(&op), r.apply(&op))
                };
                match (co, ro) {
                    (OpResult::Node(None), OpResult::Node(None)) | (OpResult::Unit, OpResult::Unit) => {}
                    (OpResult::Node(Some(cn)), OpResult::Node(Some(rn))) => {
                        let rows = assignments(r.dd.read_size() as usize, cfg.seed ^ step as u64);
                        compare_node(&c, &mut r, cn, rn, &rows).map_err(what)?;
                    }
                    (OpResult::Scalar(cs), OpResult::Scalar(rs)) => {
                        if cs != rs {
                            return Err(what(format!("result C {} Rust {}", cs, rs)));
                        }
                    }
                    (co, ro) => return Err(what(format!("result kinds differ: {:?} / {:?}", co, ro))),
                }
            }
            let cc = c.counters();
            let rc = r.counters();
            if cc != rc {
                return Err(fail(step, format!("counters differ:\n  C    {:?}\n  Rust {:?}", cc, rc)));
            }
            let cs = c.soft_counters();
            let rs = r.soft_counters();
            if cs != rs {
                stats.soft_mismatches += 1;
                if stats.first_soft_mismatch.is_none() {
                    stats.first_soft_mismatch = Some((step, cs, rs));
                }
            }
            if (cfg.check_every != 0 && step % cfg.check_every == 0) || step == cfg.steps {
                let cd = c.debug_check();
                let rd = r.debug_check();
                if cd != 0 || rd != 0 {
                    return Err(fail(step, format!("DebugCheck C {} Rust {}", cd, rd)));
                }
            }
            stats.steps = step;
        }
        Ok(())
    })();
    stats.final_counters = Some(r.counters());
    stats.final_soft = Some(r.soft_counters());
    drop(c);
    if !devnull.is_null() {
        // SAFETY: the C manager that used this FILE has been freed.
        unsafe { fclose(devnull) };
    }
    result.map(|_| (stats, g1a))
}

/* ------------------------------------------------------------------------ */
/* ADD part (cuddCompose.c ADD functions, Cudd_addConstrain/addRestrict).   */
/* ------------------------------------------------------------------------ */

mod add {
    //! Lockstep runs of the G1a ADD operations on top of the G3 ADD state
    //! ([`crate::ops_g3::G3C`] / [`crate::ops_g3::G3R`]): G3 operations
    //! (exact mode, see [`crate::ops_g3::gen_op`]) build the pools of general
    //! ADDs, 0-1 ADDs and BDDs, and [`G1aAddOp`] steps compose them. Variables
    //! are created at random levels, so the order is not the identity.

    #![allow(non_snake_case)]

    use std::os::raw::c_int;

    use cudd::{DdManager, DdNode};

    use crate::ffi::{self, DdManager as CDdManager, DdNode as CDdNode};
    use crate::ops_g3::{gen_op, AOp, G3Result, G3C, G3R, Kind};
    use crate::{Counters, Mismatch, Op, Rng};

    extern "C" {
        fn Cudd_addIthVar(dd: *mut CDdManager, i: c_int) -> *mut CDdNode;
        fn Cudd_addCmpl(dd: *mut CDdManager, f: *mut CDdNode) -> *mut CDdNode;
        fn Cudd_addCompose(dd: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode, v: c_int) -> *mut CDdNode;
        fn Cudd_addPermute(dd: *mut CDdManager, f: *mut CDdNode, permut: *mut c_int) -> *mut CDdNode;
        fn Cudd_addSwapVariables(
            dd: *mut CDdManager,
            f: *mut CDdNode,
            x: *mut *mut CDdNode,
            y: *mut *mut CDdNode,
            n: c_int,
        ) -> *mut CDdNode;
        fn Cudd_addVectorCompose(dd: *mut CDdManager, f: *mut CDdNode, vector: *mut *mut CDdNode) -> *mut CDdNode;
        fn Cudd_addGeneralVectorCompose(
            dd: *mut CDdManager,
            f: *mut CDdNode,
            on: *mut *mut CDdNode,
            off: *mut *mut CDdNode,
        ) -> *mut CDdNode;
        fn Cudd_addNonSimCompose(dd: *mut CDdManager, f: *mut CDdNode, vector: *mut *mut CDdNode) -> *mut CDdNode;
        fn Cudd_addConstrain(dd: *mut CDdManager, f: *mut CDdNode, c: *mut CDdNode) -> *mut CDdNode;
        fn Cudd_addRestrict(dd: *mut CDdManager, f: *mut CDdNode, c: *mut CDdNode) -> *mut CDdNode;
        fn Cudd_addConst(dd: *mut CDdManager, c: f64) -> *mut CDdNode;
        fn Cudd_addIte(dd: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode, h: *mut CDdNode) -> *mut CDdNode;
    }

    /// One G1a ADD step. `F`/`G` operands index the general ADDs followed by
    /// the 0-1 ADDs, `Z` operands the 0-1 ADDs. Vector entries are `None`
    /// for "no substitution" (projection function, or for
    /// `GeneralVectorCompose` the pair x_i, `Cudd_addCmpl(x_i)`).
    #[derive(Clone, Debug, PartialEq)]
    pub enum G1aAddOp {
        /// `Cudd_addCompose(F, Z, v)`.
        Compose(usize, usize, usize),
        /// `Cudd_addPermute(F, permut)`.
        Permute(usize, Vec<i32>),
        /// `Cudd_addSwapVariables(F, x, y)` with ADD projection functions.
        Swap(usize, Vec<usize>, Vec<usize>),
        /// `Cudd_addVectorCompose(F, [Z or projection])`.
        VectorCompose(usize, Vec<Option<usize>>),
        /// `Cudd_addGeneralVectorCompose(F, on, off)` with G entries.
        GeneralVectorCompose(usize, Vec<Option<(usize, usize)>>),
        /// `Cudd_addNonSimCompose(F, [Z or projection])`.
        NonSimCompose(usize, Vec<Option<usize>>),
        /// `Cudd_addConstrain(F, Z)`.
        Constrain(usize, usize),
        /// `Cudd_addRestrict(F, Z)`.
        Restrict(usize, usize),
    }

    impl G1aAddOp {
        fn name(&self) -> &'static str {
            match self {
                G1aAddOp::Compose(..) => "Compose",
                G1aAddOp::Permute(..) => "Permute",
                G1aAddOp::Swap(..) => "Swap",
                G1aAddOp::VectorCompose(..) => "VectorCompose",
                G1aAddOp::GeneralVectorCompose(..) => "GeneralVectorCompose",
                G1aAddOp::NonSimCompose(..) => "NonSimCompose",
                G1aAddOp::Constrain(..) => "Constrain",
                G1aAddOp::Restrict(..) => "Restrict",
            }
        }
    }

    /// Names of all ADD operations (for coverage checks).
    pub const ADD_OP_NAMES: [&str; 8] = [
        "Compose",
        "Permute",
        "Swap",
        "VectorCompose",
        "GeneralVectorCompose",
        "NonSimCompose",
        "Constrain",
        "Restrict",
    ];

    fn shuffled(rng: &mut Rng, n: usize) -> Vec<usize> {
        let mut v: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            let j = rng.below(i + 1);
            v.swap(i, j);
        }
        v
    }

    /// Restricts a `Cudd_addNonSimCompose` vector to inputs on which C is
    /// defined and deterministic:
    ///
    /// 1. entries that are the projection function of their variable (not
    ///    substitutions for C) become `None`;
    /// 2. no substituted function may depend on a substituted variable:
    ///    otherwise the result of C depends on the computed-table contents
    ///    (the key of both cofactors w.r.t. a substituted variable is the
    ///    abstracted replacement relation, which does not distinguish the
    ///    two cofactored vectors; see `oracle_g1a_add.rs`), and the
    ///    contents legitimately differ between C and Rust (node hashes are
    ///    addresses in C). Such substitutions are dropped (lowest index
    ///    first); `lockstep_g1a_add_non_sim_interacting` covers them on
    ///    fresh managers instead;
    /// 3. C indexes arrays of `lastsub` entries with the index of the top
    ///    variable, so every variable with index `>= lastsub` must lie
    ///    below all substituted variables; substitutions are dropped
    ///    (deepest level first) until this holds.
    fn non_sim_filter(r: &G3R, mut v: Vec<Option<usize>>, drop_interacting: bool) -> Vec<Option<usize>> {
        let dd = &r.side.dd;
        let n = v.len();
        let perm: Vec<i32> = (0..n as i32).map(|i| dd.read_perm(i)).collect();
        let add01 = &r.pools.add01;
        for (i, e) in v.iter_mut().enumerate() {
            if let Some(k) = *e {
                let g = add01[k % add01.len()];
                if dd.is_constant(g) == 0
                    && dd.node_read_index(g) == i as u32
                    && dd.t(g) == dd.read_one()
                    && dd.e(g) == dd.read_zero()
                {
                    *e = None;
                }
            }
        }
        let vals: Vec<Option<Vec<String>>> = v.iter().map(|e| e.map(|k| r.values(add01[k % add01.len()]))).collect();
        let depends = |t: &[String], j: usize| (0..t.len()).any(|a| t[a] != t[a ^ (1 << j)]);
        while let Some(i) = (0..n).find(|&i| {
            drop_interacting &&
            v[i].is_some() && (0..n).any(|j| v[j].is_some() && depends(vals[i].as_ref().unwrap(), j))
        }) {
            v[i] = None;
        }
        loop {
            let lastsub = match v.iter().rposition(|e| e.is_some()) {
                None => return v,
                Some(l) => l + 1,
            };
            let deepest = (0..lastsub).filter(|&i| v[i].is_some()).max_by_key(|&i| perm[i]).unwrap();
            if (lastsub..v.len()).all(|j| perm[j] > perm[deepest]) {
                return v;
            }
            v[deepest] = None;
        }
    }

    /// Generates a G1a ADD step. `NonSimCompose` vectors must still go
    /// through `non_sim_filter`.
    pub fn gen_add_op(rng: &mut Rng, nvars: usize) -> G1aAddOp {
        let a = rng.below(1 << 16);
        let b = rng.below(1 << 16);
        let p_sub = [10, 40, 80, 100][rng.below(4)];
        let entries = |rng: &mut Rng| -> Vec<Option<usize>> {
            (0..nvars).map(|_| if rng.below(100) < p_sub { Some(rng.below(1 << 16)) } else { None }).collect()
        };
        match rng.below(16) {
            0..=1 => G1aAddOp::Compose(a, b, rng.below(nvars)),
            2..=3 => G1aAddOp::Permute(a, shuffled(rng, nvars).into_iter().map(|x| x as i32).collect()),
            4 => {
                let idx = shuffled(rng, nvars);
                let k = rng.below(nvars / 2 + 1);
                G1aAddOp::Swap(a, idx[..k].to_vec(), idx[k..2 * k].to_vec())
            }
            5..=6 => G1aAddOp::VectorCompose(a, entries(rng)),
            7..=8 => {
                let e = entries(rng).into_iter().map(|e| e.map(|x| (x, rng.below(1 << 16)))).collect();
                G1aAddOp::GeneralVectorCompose(a, e)
            }
            9..=11 => {
                let e = entries(rng);
                G1aAddOp::NonSimCompose(a, e)
            }
            12..=13 => G1aAddOp::Constrain(a, b),
            _ => G1aAddOp::Restrict(a, b),
        }
    }

    fn g_of<N: Copy>(add: &[N], add01: &[N], i: usize) -> N {
        let k = i % (add.len() + add01.len());
        if k < add.len() {
            add[k]
        } else {
            add01[k - add.len()]
        }
    }

    /// Applies a G1a ADD step on the C side (result unreferenced).
    pub fn apply_c(c: &G3C, op: &G1aAddOp) -> Option<*mut CDdNode> {
        if crate::stress::cfg::skip_named(op.name()) {
            return None;
        }
        let dd = c.side.dd;
        let p = &c.pools;
        let g = |i: usize| g_of(&p.add, &p.add01, i);
        let z = |i: usize| p.add01[i % p.add01.len()];
        // SAFETY: all nodes come from this manager and are referenced (pool
        // entries) or referenced here (projection functions and their
        // complements, released after the call with the result protected).
        unsafe {
            let mut temps: Vec<*mut CDdNode> = Vec::new();
            let proj = |i: usize, temps: &mut Vec<*mut CDdNode>| {
                let v = Cudd_addIthVar(dd, i as c_int);
                ffi::Cudd_Ref(v);
                temps.push(v);
                v
            };
            let r = match op {
                G1aAddOp::Compose(f, gg, v) => Cudd_addCompose(dd, g(*f), z(*gg), *v as c_int),
                G1aAddOp::Permute(f, perm) => {
                    let mut perm = perm.clone();
                    Cudd_addPermute(dd, g(*f), perm.as_mut_ptr())
                }
                G1aAddOp::Swap(f, xs, ys) => {
                    let mut x: Vec<_> = xs.iter().map(|&i| proj(i, &mut temps)).collect();
                    let mut y: Vec<_> = ys.iter().map(|&i| proj(i, &mut temps)).collect();
                    Cudd_addSwapVariables(dd, g(*f), x.as_mut_ptr(), y.as_mut_ptr(), x.len() as c_int)
                }
                G1aAddOp::VectorCompose(f, e) | G1aAddOp::NonSimCompose(f, e) => {
                    let mut v: Vec<_> = e
                        .iter()
                        .enumerate()
                        .map(|(i, e)| match e {
                            Some(k) => z(*k),
                            None => proj(i, &mut temps),
                        })
                        .collect();
                    if let G1aAddOp::VectorCompose(..) = op {
                        Cudd_addVectorCompose(dd, g(*f), v.as_mut_ptr())
                    } else {
                        Cudd_addNonSimCompose(dd, g(*f), v.as_mut_ptr())
                    }
                }
                G1aAddOp::GeneralVectorCompose(f, e) => {
                    let mut on = Vec::new();
                    let mut off = Vec::new();
                    for (i, e) in e.iter().enumerate() {
                        match e {
                            Some((k1, k0)) => {
                                on.push(g(*k1));
                                off.push(g(*k0));
                            }
                            None => {
                                let x = proj(i, &mut temps);
                                let nx = Cudd_addCmpl(dd, x);
                                assert!(!nx.is_null());
                                ffi::Cudd_Ref(nx);
                                temps.push(nx);
                                on.push(x);
                                off.push(nx);
                            }
                        }
                    }
                    Cudd_addGeneralVectorCompose(dd, g(*f), on.as_mut_ptr(), off.as_mut_ptr())
                }
                G1aAddOp::Constrain(f, cc) => Cudd_addConstrain(dd, g(*f), z(*cc)),
                G1aAddOp::Restrict(f, cc) => Cudd_addRestrict(dd, g(*f), z(*cc)),
            };
            if !r.is_null() {
                ffi::Cudd_Ref(r);
            }
            for t in temps {
                ffi::Cudd_RecursiveDeref(dd, t);
            }
            if r.is_null() {
                None
            } else {
                Some(r)
            }
        }
    }

    /// Applies a G1a ADD step on the Rust side (result referenced).
    pub fn apply_r(r: &mut G3R, op: &G1aAddOp) -> Option<DdNode> {
        if crate::stress::cfg::skip_named(op.name()) {
            return None;
        }
        let (add, add01) = (r.pools.add.clone(), r.pools.add01.clone());
        let g = |i: usize| g_of(&add, &add01, i);
        let z = |i: usize| add01[i % add01.len()];
        let dd: &mut DdManager = &mut r.side.dd;
        let mut temps: Vec<DdNode> = Vec::new();
        let proj = |dd: &mut DdManager, i: usize, temps: &mut Vec<DdNode>| {
            let v = dd.add_ith_var(i as i32).unwrap();
            dd.ref_(v);
            temps.push(v);
            v
        };
        let res = match op {
            G1aAddOp::Compose(f, gg, v) => dd.add_compose(g(*f), z(*gg), *v as i32),
            G1aAddOp::Permute(f, perm) => dd.add_permute(g(*f), perm),
            G1aAddOp::Swap(f, xs, ys) => {
                let x: Vec<_> = xs.iter().map(|&i| proj(dd, i, &mut temps)).collect();
                let y: Vec<_> = ys.iter().map(|&i| proj(dd, i, &mut temps)).collect();
                dd.add_swap_variables(g(*f), &x, &y, x.len() as i32)
            }
            G1aAddOp::VectorCompose(f, e) | G1aAddOp::NonSimCompose(f, e) => {
                let v: Vec<_> = e
                    .iter()
                    .enumerate()
                    .map(|(i, e)| match e {
                        Some(k) => z(*k),
                        None => proj(dd, i, &mut temps),
                    })
                    .collect();
                if let G1aAddOp::VectorCompose(..) = op {
                    dd.add_vector_compose(g(*f), &v)
                } else {
                    dd.add_non_sim_compose(g(*f), &v)
                }
            }
            G1aAddOp::GeneralVectorCompose(f, e) => {
                let mut on = Vec::new();
                let mut off = Vec::new();
                for (i, e) in e.iter().enumerate() {
                    match e {
                        Some((k1, k0)) => {
                            on.push(g(*k1));
                            off.push(g(*k0));
                        }
                        None => {
                            let x = proj(dd, i, &mut temps);
                            let nx = dd.add_cmpl(x).unwrap();
                            dd.ref_(nx);
                            temps.push(nx);
                            on.push(x);
                            off.push(nx);
                        }
                    }
                }
                dd.add_general_vector_compose(g(*f), &on, &off)
            }
            G1aAddOp::Constrain(f, cc) => dd.add_constrain(g(*f), z(*cc)),
            G1aAddOp::Restrict(f, cc) => dd.add_restrict(g(*f), z(*cc)),
        };
        if let Some(n) = res {
            dd.ref_(n);
        }
        for t in temps {
            dd.recursive_deref(t);
        }
        res
    }

    /// Parameters of a G1a ADD run.
    #[derive(Clone, Debug)]
    pub struct AddConfig {
        pub seed: u64,
        pub steps: usize,
        pub nvars: usize,
        /// Percentage of G1a ADD steps (the others are G3 steps).
        pub percent: usize,
        pub check_every: usize,
        pub verbose: bool,
        /// `Cudd_addRestrict` is cache-sensitive like the G3 abstractions
        /// (see [`crate::ops_g3::is_cache_sensitive`]): on a computed-table
        /// miss it builds the OR of the cofactors of c and possibly a result
        /// larger than f, which then die; on a hit it does not. Hits
        /// legitimately differ between C and Rust (slot collisions depend
        /// on node addresses), and then keys/dead differ by the number of
        /// such nodes. With `exact` the computed table is cleared on both
        /// sides before each `Cudd_addRestrict` (through `Cudd_SetVarMap`)
        /// and all counters are compared; without it the table is left
        /// alone and only the live node count (keys - dead), the number of
        /// variables and the order are compared once keys/dead diverged
        /// (values and `Cudd_DagSize` are always compared exactly).
        pub exact: bool,
    }

    impl AddConfig {
        pub fn new(seed: u64, steps: usize) -> AddConfig {
            AddConfig { seed, steps, nvars: 7, percent: 40, check_every: 100, verbose: false, exact: true }
        }
    }

    /// Summary of a G1a ADD run.
    #[derive(Clone, Debug, Default)]
    pub struct AddStats {
        pub steps: usize,
        /// Per operation name: (calls, node results, NULL results).
        pub per_op: std::collections::BTreeMap<&'static str, (usize, usize, usize)>,
        /// Number of substituted entries passed to `Cudd_addNonSimCompose`.
        pub non_sim_substitutions: usize,
        /// `Cudd_addRestrict` calls whose result differs from f.
        pub restrict_proper: usize,
        /// Steps (non-exact runs) after which keys/dead differed.
        pub counter_divergences: usize,
        pub final_counters: Option<Counters>,
    }

    /// Runs one lockstep sequence; returns the first mismatch, if any.
    ///
    /// Compared after every step: value vectors (truth tables for BDDs) and
    /// `Cudd_DagSize` of new results, scalar results, NULL results, and all
    /// manager counters (keys, dead, slots, minDead, GCs, peak, order).
    pub fn run_g1a_add(cfg: &AddConfig) -> Result<AddStats, Mismatch> {
        let n = cfg.nvars;
        let mut rng = Rng::new(cfg.seed ^ 0x6A1A_ADD0);
        let mut c = G3C::new(0);
        let mut r = G3R::new(0);
        let fail = |step: usize, what: String| Mismatch { seed: cfg.seed, step, op: Op::NewVar, what };
        let mut stats = AddStats::default();
        let mut diverged_at: Option<usize> = None;
        let mut last_op: String;

        /* Variables at random levels. */
        for i in 0..n {
            let level = rng.below(i + 1) as c_int;
            // SAFETY: plain C call.
            unsafe { ffi::Cudd_bddNewVarAtLevel(c.side.dd, level) };
            r.side.dd.bdd_new_var_at_level(level).unwrap();
        }
        c.nvars = n;
        r.nvars = n;
        if cfg.exact {
            /* Allocates the variable map, so later calls clear the cache. */
            flush_caches(&c, &mut r);
        }

        /* Initial pools: ADD projection functions, constants, BDD vars. */
        let mut init: Vec<AOp> = (0..n).map(AOp::IthVar).collect();
        init.extend((0..3).map(AOp::Const));
        for op in init {
            if let (G3Result::Node(k, Some(cn)), G3Result::Node(_, Some(rn))) = (c.apply(&op), r.apply(&op)) {
                push(&mut c.pools, k, cn);
                push(&mut r.pools, k, rn);
            }
        }
        for i in 0..n {
            // SAFETY: plain C calls on the C manager.
            let cv = unsafe {
                let v = ffi::Cudd_bddIthVar(c.side.dd, i as c_int);
                ffi::Cudd_Ref(v);
                v
            };
            c.pools.bdd.push(cv);
            let rv = r.side.dd.bdd_ith_var(i as i32).unwrap();
            r.side.dd.ref_(rv);
            r.pools.bdd.push(rv);
        }

        for step in 1..=cfg.steps {
            if rng.below(100) < cfg.percent {
                let mut op = gen_add_op(&mut rng, n);
                if let G1aAddOp::NonSimCompose(f, e) = op {
                    op = G1aAddOp::NonSimCompose(f, non_sim_filter(&r, e, true));
                }
                last_op = format!("{:?}", op);
                if cfg.verbose {
                    eprintln!("step {} {:?}", step, op);
                }
                if let G1aAddOp::NonSimCompose(_, e) = &op {
                    stats.non_sim_substitutions += e.iter().filter(|e| e.is_some()).count();
                }
                let what = |m: String| fail(step, format!("{:?}: {}", op, m));
                let restrict_f = match op {
                    G1aAddOp::Restrict(f, _) => Some(g_of(&r.pools.add, &r.pools.add01, f)),
                    _ => None,
                };
                if cfg.exact && restrict_f.is_some() {
                    flush_caches(&c, &mut r);
                }
                let cn = apply_c(&c, &op);
                let rn = apply_r(&mut r, &op);
                let entry = stats.per_op.entry(op.name()).or_default();
                entry.0 += 1;
                match (cn, rn) {
                    (None, None) => entry.2 += 1,
                    (Some(cn), Some(rn)) => {
                        entry.1 += 1;
                        if restrict_f.is_some_and(|f| f != rn) {
                            stats.restrict_proper += 1;
                        }
                        let (cv, rv) = (c.values(cn), r.values(rn));
                        if cv != rv {
                            return Err(what(format!("ADD values differ:\n  C    {:?}\n  Rust {:?}", cv, rv)));
                        }
                        let cs = c.side.dag_size(cn);
                        let rs = r.side.dd.dag_size(rn);
                        if cs != rs {
                            return Err(what(format!("DagSize C {} Rust {}", cs, rs)));
                        }
                        /* Same pool policy as run_g3: no infinite values in
                        ** operand pools. */
                        if rv.iter().any(|v| v.contains("inf") || v == "nan") {
                            c.pools.sink.push(cn);
                            r.pools.sink.push(rn);
                        } else {
                            c.pools.add.push(cn);
                            r.pools.add.push(rn);
                        }
                    }
                    (cn, rn) => return Err(what(format!("NULL mismatch: C {:?} Rust {:?}", cn.is_some(), rn.is_some()))),
                }
            } else {
                let mut op = gen_op(&mut rng, &r.pools, n, 0, true);
                if let AOp::Transfer(a) = op {
                    op = AOp::Cmpl(a);
                }
                last_op = format!("{:?}", op);
                if cfg.verbose {
                    eprintln!("step {} {:?}", step, op);
                }
                let what = |m: String| fail(step, format!("{:?}: {}", op, m));
                match (c.apply(&op), r.apply(&op)) {
                    (G3Result::Node(k, cn), G3Result::Node(_, rn)) => match (cn, rn) {
                        (None, None) => {}
                        (Some(cn), Some(rn)) => {
                            let mut kind = k;
                            if k == Kind::Bdd {
                                if c.side.truth_table(cn, n) != r.side.truth_table(rn, n) {
                                    return Err(what("BDD truth tables differ".into()));
                                }
                            } else {
                                let (cv, rv) = (c.values(cn), r.values(rn));
                                if cv != rv {
                                    return Err(what(format!("ADD values differ:\n  C    {:?}\n  Rust {:?}", cv, rv)));
                                }
                                if rv.iter().any(|v| v.contains("inf") || v == "nan") {
                                    kind = Kind::Sink;
                                }
                            }
                            let cs = c.side.dag_size(cn);
                            let rs = r.side.dd.dag_size(rn);
                            if cs != rs {
                                return Err(what(format!("DagSize C {} Rust {}", cs, rs)));
                            }
                            push(&mut c.pools, kind, cn);
                            push(&mut r.pools, kind, rn);
                        }
                        (cn, rn) => {
                            return Err(what(format!("NULL mismatch: C {:?} Rust {:?}", cn.is_some(), rn.is_some())))
                        }
                    },
                    (G3Result::Scalar(cs), G3Result::Scalar(rs)) => {
                        /* A GC frees the dead nodes, whose number may differ
                        ** after a divergence (non-exact runs). */
                        let gc_after_divergence = op == AOp::GarbageCollect && stats.counter_divergences > 0;
                        if cs != rs && !gc_after_divergence {
                            return Err(what(format!("result C {} Rust {}", cs, rs)));
                        }
                    }
                    (G3Result::Unit, G3Result::Unit) => {}
                    (co, ro) => return Err(what(format!("result kinds differ: {:?} / {:?}", co, ro))),
                }
            }
            let cc = c.side.counters();
            let rc = r.side.counters();
            if cfg.exact {
                if cc != rc {
                    return Err(fail(step, format!("{}: counters differ:\n  C    {:?}\n  Rust {:?}", last_op, cc, rc)));
                }
            } else {
                /* The shared soft rule (crate::check_counters_soft), as in the
                 * other harnesses. */
                if cc != rc {
                    if let Err(e) = crate::check_counters_soft(&c.side, &mut r.side, step, &mut diverged_at) {
                        return Err(fail(step, format!("{}: {}", last_op, e)));
                    }
                    stats.counter_divergences += 1;
                }
            }
            if (cfg.check_every != 0 && step % cfg.check_every == 0) || step == cfg.steps {
                let cd = c.side.debug_check();
                let rd = r.side.debug_check();
                if cd != 0 || rd != 0 {
                    return Err(fail(step, format!("DebugCheck C {} Rust {}", cd, rd)));
                }
            }
            stats.steps = step;
        }
        stats.final_counters = Some(r.side.counters());
        Ok(stats)
    }

    /// Builds (referenced) the ADD of a value vector on the C side.
    fn build_c(c: &G3C, t: &[f64]) -> *mut CDdNode {
        let dd = c.side.dd;
        // SAFETY: plain C calls on this manager; operands are referenced.
        unsafe {
            let k = t.len().trailing_zeros() as usize;
            if k == 0 {
                let r = Cudd_addConst(dd, t[0]);
                ffi::Cudd_Ref(r);
                return r;
            }
            let lo = build_c(c, &t[..t.len() / 2]);
            let hi = build_c(c, &t[t.len() / 2..]);
            let x = Cudd_addIthVar(dd, (k - 1) as c_int);
            ffi::Cudd_Ref(x);
            let r = Cudd_addIte(dd, x, hi, lo);
            assert!(!r.is_null());
            ffi::Cudd_Ref(r);
            for t in [x, lo, hi] {
                ffi::Cudd_RecursiveDeref(dd, t);
            }
            r
        }
    }

    /// Builds (referenced) the ADD of a value vector on the Rust side.
    fn build_r(r: &mut G3R, t: &[f64]) -> DdNode {
        let k = t.len().trailing_zeros() as usize;
        if k == 0 {
            let n = r.side.dd.add_const(t[0]).unwrap();
            r.side.dd.ref_(n);
            return n;
        }
        let lo = build_r(r, &t[..t.len() / 2]);
        let hi = build_r(r, &t[t.len() / 2..]);
        let dd = &mut r.side.dd;
        let x = dd.add_ith_var((k - 1) as i32).unwrap();
        dd.ref_(x);
        let n = dd.add_ite(x, hi, lo).unwrap();
        dd.ref_(n);
        for t in [x, lo, hi] {
            dd.recursive_deref(t);
        }
        n
    }

    /// `Cudd_SetVarMap(dd, NULL, NULL, 0)` on both sides: once the map
    /// exists, this clears the computed table (public API on both sides).
    fn flush_caches(c: &G3C, r: &mut G3R) {
        // SAFETY: n = 0, the arrays are not read.
        let ok = unsafe { super::Cudd_SetVarMap(c.side.dd, std::ptr::null_mut(), std::ptr::null_mut(), 0) };
        assert_eq!(ok, 1);
        assert_eq!(r.side.dd.set_var_map(&[], &[], 0), 1);
    }

    /// Value-vector model of `cuddAddNonSimComposeRecur` without a computed
    /// table, used to decide whether C's result is cache-independent.
    ///
    /// C caches each recursive call under (f, key, cube), where key is the
    /// replacement relation with the already processed substituted
    /// variables summed out. When two calls with the same triple have
    /// different results (their cofactored vectors differ), a computed-table
    /// hit returns the wrong one, and whether it hits depends on slot
    /// collisions. The model records the result of every call per triple;
    /// if no triple has two different results, every possible hit returns
    /// the recomputed value, so C's result is the model's whatever the
    /// cache contents (`conflict == false`).
    struct NonSimModel {
        n: usize,
        perm: Vec<i32>,
        seen: std::collections::HashMap<(Vec<u64>, Vec<u64>, u32), Vec<f64>>,
        conflict: bool,
    }

    impl NonSimModel {
        fn depends(t: &[f64], j: usize) -> bool {
            (0..t.len()).any(|a| t[a] != t[a ^ (1 << j)])
        }

        fn cof(t: &[f64], j: usize, v: bool) -> Vec<f64> {
            (0..t.len()).map(|a| t[if v { a | 1 << j } else { a & !(1 << j) }]).collect()
        }

        fn proj(&self, j: usize) -> Vec<f64> {
            (0..1usize << self.n).map(|a| (a >> j & 1) as f64).collect()
        }

        /// Top variable (lowest level) of the support, if any.
        fn top(&self, t: &[f64]) -> Option<usize> {
            (0..self.n).filter(|&j| Self::depends(t, j)).min_by_key(|&j| self.perm[j])
        }

        fn level(&self, t: &[f64]) -> i64 {
            self.top(t).map_or(i64::MAX, |j| self.perm[j] as i64)
        }

        fn bits(t: &[f64]) -> Vec<u64> {
            t.iter().map(|x| x.to_bits()).collect()
        }

        /// Top-level call: `vector[i]` is `None` for unsubstituted variables.
        fn compose(&mut self, f: &[f64], vector: &[Option<Vec<f64>>]) -> Vec<f64> {
            let rows = 1usize << self.n;
            let mut key = vec![1.0; rows];
            let mut cube = 0u32;
            for (i, g) in vector.iter().enumerate() {
                if let Some(g) = g {
                    cube |= 1 << i;
                    for (a, k) in key.iter_mut().enumerate() {
                        *k *= if (a >> i & 1) as f64 == g[a] { 1.0 } else { 0.0 };
                    }
                }
            }
            let vect: Vec<Option<Vec<f64>>> =
                vector.iter().enumerate().map(|(i, g)| Some(g.clone().unwrap_or_else(|| self.proj(i)))).collect();
            self.rec(f, &vect, &key, cube)
        }

        fn rec(&mut self, f: &[f64], vect: &[Option<Vec<f64>>], key: &[f64], cube: u32) -> Vec<f64> {
            if cube == 0 || f.iter().all(|&v| v == f[0]) {
                return f.to_vec();
            }
            let topf = self.level(f);
            let topk = self.level(key);
            let topc = (0..self.n).filter(|&j| cube >> j & 1 == 1).map(|j| self.perm[j] as i64).min().unwrap();
            let top = topf.min(topk).min(topc);
            let index = (0..self.n).find(|&j| self.perm[j] as i64 == top).unwrap();
            let (f1, f0) =
                if topf == top { (Self::cof(f, index, true), Self::cof(f, index, false)) } else { (f.to_vec(), f.to_vec()) };
            let (cube1, key1, key0);
            if topc == top {
                cube1 = cube & !(1 << index);
                let (k1, k0) = (Self::cof(key, index, true), Self::cof(key, index, false));
                let k: Vec<f64> = k1.iter().zip(&k0).map(|(x, y)| x + y).collect();
                key1 = k.clone();
                key0 = k;
            } else {
                cube1 = cube;
                if topk == top {
                    key1 = Self::cof(key, index, true);
                    key0 = Self::cof(key, index, false);
                } else {
                    key1 = key.to_vec();
                    key0 = key.to_vec();
                }
            }
            let mut vect1 = Vec::new();
            let mut vect0 = Vec::new();
            for g in vect {
                match g {
                    Some(g) if self.top(g) == Some(index) => {
                        vect1.push(Some(Self::cof(g, index, true)));
                        vect0.push(Some(Self::cof(g, index, false)));
                    }
                    g => {
                        vect1.push(g.clone());
                        vect0.push(g.clone());
                    }
                }
            }
            vect1[index] = None;
            vect0[index] = None;
            let t = self.rec(&f1, &vect1, &key1, cube1);
            let e = self.rec(&f0, &vect0, &key0, cube1);
            let g = vect[index].clone().unwrap_or_else(|| self.proj(index));
            let r: Vec<f64> = (0..f.len()).map(|a| if g[a] != 0.0 { t[a] } else { e[a] }).collect();
            let k = (Self::bits(f), Self::bits(key), cube);
            match self.seen.get(&k) {
                Some(old) if *old != r => self.conflict = true,
                Some(_) => {}
                None => {
                    self.seen.insert(k, r.clone());
                }
            }
            r
        }
    }

    /// Counts of [`run_non_sim_interacting`].
    #[derive(Clone, Debug, Default)]
    pub struct NonSimStats {
        /// Calls whose substituted functions depend on substituted variables.
        pub interacting: usize,
        /// Calls whose result is cache-independent (`NonSimModel`); C,
        /// Rust and the model must agree exactly, and so must all counters.
        pub deterministic: usize,
        /// Calls whose result depends on the computed-table contents.
        pub conflicts: usize,
        /// Among those, calls where C and Rust differ (not an error).
        pub conflict_mismatches: usize,
    }

    /// `Cudd_addNonSimCompose` with substituted functions that may depend
    /// on substituted variables (`calls` calls on one manager with `nvars`
    /// variables at random levels; the computed table is cleared on both
    /// sides before each call through `Cudd_SetVarMap`).
    ///
    /// C's result then can depend on the computed-table contents (see
    /// `non_sim_filter` and `NonSimModel`): which stale entry is still
    /// there when it is looked up depends on slot collisions, i.e. on node
    /// addresses in C and arena indices in Rust. `ddCHash2` adds two of the
    /// operands, so some collisions occur at every cache size (salt 1, seed
    /// 100734: C 109 cache hits, Rust 110 at every size from 4096 to 2^22;
    /// Rust equals the model with a perfect cache, C does not). The model
    /// decides per call whether the result is cache-independent: then C,
    /// Rust and the model must agree exactly (values, `Cudd_DagSize`,
    /// counters); otherwise only the NULL status is compared and the call
    /// is counted. Returns the counts, or the first mismatch.
    pub fn run_non_sim_interacting(seed: u64, nvars: usize, calls: usize, cache_size: u32) -> Result<NonSimStats, Mismatch> {
        let n = nvars;
        let mut rng = Rng::new(seed ^ 0x6A1A_5157);
        let mut c = G3C::new(0);
        let mut r = G3R::new(0);
        if cache_size != 0 {
            c.side = crate::CSide::with_sizes(0, ffi::CUDD_UNIQUE_SLOTS, cache_size);
            r.side = crate::RSide::with_sizes(0, cudd::CUDD_UNIQUE_SLOTS, cache_size);
        }
        let fail = |step: usize, what: String| Mismatch { seed, step, op: Op::NewVar, what };
        for i in 0..n {
            let level = rng.below(i + 1) as c_int;
            // SAFETY: plain C call.
            unsafe { ffi::Cudd_bddNewVarAtLevel(c.side.dd, level) };
            r.side.dd.bdd_new_var_at_level(level).unwrap();
        }
        c.nvars = n;
        r.nvars = n;
        flush_caches(&c, &mut r);
        let rows = 1usize << n;
        let mut stats = NonSimStats::default();
        let mut gvals: Vec<Vec<f64>> = Vec::new();
        for step in 1..=calls {
            let dom = [0.0, 1.0, 2.0, 3.0, -1.0];
            let fv: Vec<f64> = (0..rows).map(|_| dom[rng.below(dom.len())]).collect();
            let (cf, rf) = (build_c(&c, &fv), build_r(&mut r, &fv));
            c.pools.add.push(cf);
            r.pools.add.push(rf);
            let fpos = r.pools.add.len() - 1;
            let mut entries = Vec::new();
            for _ in 0..n {
                if rng.below(100) < 70 {
                    let mask = rng.below(rows);
                    let base: Vec<f64> = (0..rows).map(|_| rng.below(2) as f64).collect();
                    let gv: Vec<f64> = (0..rows).map(|a| base[a & mask]).collect();
                    let (cg, rg) = (build_c(&c, &gv), build_r(&mut r, &gv));
                    c.pools.add01.push(cg);
                    r.pools.add01.push(rg);
                    gvals.push(gv);
                    entries.push(Some(r.pools.add01.len() - 1));
                } else {
                    entries.push(None);
                }
            }
            let entries = non_sim_filter(&r, entries, false);
            if non_sim_filter(&r, entries.clone(), true) != entries {
                stats.interacting += 1;
            }
            let perm: Vec<i32> = (0..n as i32).map(|i| r.side.dd.read_perm(i)).collect();
            let mut model = NonSimModel { n, perm, seen: Default::default(), conflict: false };
            let gv: Vec<Option<Vec<f64>>> = entries.iter().map(|e| e.map(|k| gvals[k].clone())).collect();
            let mv = model.compose(&fv, &gv);
            let op = G1aAddOp::NonSimCompose(fpos, entries);
            let what = |m: String| fail(step, format!("{:?}: {}", op, m));
            flush_caches(&c, &mut r);
            match (apply_c(&c, &op), apply_r(&mut r, &op)) {
                (Some(cn), Some(rn)) => {
                    let (cv, rv) = (c.values(cn), r.values(rn));
                    c.pools.add.push(cn);
                    r.pools.add.push(rn);
                    if model.conflict {
                        /* Cache-dependent in C: nothing to compare but the
                        ** NULL status (and DebugCheck below). */
                        stats.conflicts += 1;
                        if cv != rv {
                            stats.conflict_mismatches += 1;
                        }
                        continue;
                    }
                    let ms: Vec<String> = mv.iter().map(|x| format!("{:?}", x)).collect();
                    if cv != rv || cv != ms {
                        return Err(what(format!(
                            "ADD values differ:\n  C     {:?}\n  Rust  {:?}\n  model {:?}",
                            cv, rv, ms
                        )));
                    }
                    if c.side.dag_size(cn) != r.side.dd.dag_size(rn) {
                        return Err(what("DagSize differs".into()));
                    }
                }
                (None, None) => {}
                (cn, rn) => return Err(what(format!("NULL mismatch: C {:?} Rust {:?}", cn.is_some(), rn.is_some()))),
            }
            stats.deterministic += 1;
            let (cc, rc) = (c.side.counters(), r.side.counters());
            if cc != rc {
                return Err(what(format!("counters differ:\n  C    {:?}\n  Rust {:?}", cc, rc)));
            }
        }
        if c.side.debug_check() != 0 || r.side.debug_check() != 0 {
            return Err(fail(calls, "DebugCheck failed".into()));
        }
        Ok(stats)
    }

    fn push<N>(p: &mut crate::ops_g3::Pools<N>, k: Kind, n: N) {
        match k {
            Kind::Add => p.add.push(n),
            Kind::Add01 => p.add01.push(n),
            Kind::Bdd => p.bdd.push(n),
            Kind::Sink => p.sink.push(n),
        }
    }
}

pub use add::{
    gen_add_op, run_g1a_add, run_non_sim_interacting, AddConfig, AddStats, G1aAddOp, NonSimStats, ADD_OP_NAMES,
};
