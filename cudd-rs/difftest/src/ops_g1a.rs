//! Differential operations of work package G1a (cuddBddAbs.c, cuddAndAbs.c,
//! cuddCof.c, cuddCompose.c, cuddGenCof.c).
//!
//! [`run_g1a`] runs a lockstep sequence that interleaves the core operations
//! of [`crate::gen_op`] with the G1a operations of [`G1aOp`], and compares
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
                let co = c.apply(&op);
                let ro = r.apply(&op);
                let what = |m: String| fail(step, format!("{:?}: {}", op, m));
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
