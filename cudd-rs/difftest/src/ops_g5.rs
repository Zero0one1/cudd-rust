//! Differential operations of work package G5 (cuddApprox.c, cuddSubsetHB.c,
//! cuddSubsetSP.c, cuddLevelQ.c, cuddDecomp.c, cuddSplit.c, cuddExport.c and
//! the G5-dependent functions of cuddGenCof.c).
//!
//! [`run_g5`] runs a lockstep sequence that interleaves the core operations
//! of [`crate::gen_op`] with the G5 operations of [`G5Op`] and compares after
//! every step: truth tables and `Cudd_DagSize` of every new result (and of
//! both parts of a decomposition), the text the operation wrote to the
//! manager's error stream (e.g. CUDD's "Wrong prediction" warnings), the
//! printed output of the export functions (after an address filter), the
//! manager counters (`keys`, `dead`, slots, `minDead`, GCs, peak, order) and
//! periodic `Cudd_DebugCheck`.
//!
//! Parameters (number of variables, thresholds, qualities, flags) are derived
//! from a per-operation seed identically on both sides.

#![allow(non_snake_case)]

use std::os::raw::{c_char, c_double, c_int, c_void};

use cudd::{DdManager, DdNode};

use crate::ffi::{fclose, DdManager as CDdManager, DdNode as CDdNode, FILE};
use crate::{assignments, gen_op, CSide, Mismatch, Op, OpResult, RSide, Rng, RunConfig, RunStats, SharedBuf};

extern "C" {
    fn Cudd_UnderApprox(
        dd: *mut CDdManager,
        f: *mut CDdNode,
        numVars: c_int,
        threshold: c_int,
        safe: c_int,
        quality: c_double,
    ) -> *mut CDdNode;
    fn Cudd_OverApprox(
        dd: *mut CDdManager,
        f: *mut CDdNode,
        numVars: c_int,
        threshold: c_int,
        safe: c_int,
        quality: c_double,
    ) -> *mut CDdNode;
    fn Cudd_RemapUnderApprox(
        dd: *mut CDdManager,
        f: *mut CDdNode,
        numVars: c_int,
        threshold: c_int,
        quality: c_double,
    ) -> *mut CDdNode;
    fn Cudd_RemapOverApprox(
        dd: *mut CDdManager,
        f: *mut CDdNode,
        numVars: c_int,
        threshold: c_int,
        quality: c_double,
    ) -> *mut CDdNode;
    fn Cudd_BiasedUnderApprox(
        dd: *mut CDdManager,
        f: *mut CDdNode,
        b: *mut CDdNode,
        numVars: c_int,
        threshold: c_int,
        quality1: c_double,
        quality0: c_double,
    ) -> *mut CDdNode;
    fn Cudd_BiasedOverApprox(
        dd: *mut CDdManager,
        f: *mut CDdNode,
        b: *mut CDdNode,
        numVars: c_int,
        threshold: c_int,
        quality1: c_double,
        quality0: c_double,
    ) -> *mut CDdNode;
    fn Cudd_SubsetHeavyBranch(dd: *mut CDdManager, f: *mut CDdNode, numVars: c_int, threshold: c_int)
        -> *mut CDdNode;
    fn Cudd_SupersetHeavyBranch(dd: *mut CDdManager, f: *mut CDdNode, numVars: c_int, threshold: c_int)
        -> *mut CDdNode;
    fn Cudd_SubsetShortPaths(
        dd: *mut CDdManager,
        f: *mut CDdNode,
        numVars: c_int,
        threshold: c_int,
        hardlimit: c_int,
    ) -> *mut CDdNode;
    fn Cudd_SupersetShortPaths(
        dd: *mut CDdManager,
        f: *mut CDdNode,
        numVars: c_int,
        threshold: c_int,
        hardlimit: c_int,
    ) -> *mut CDdNode;
    fn Cudd_bddMinimize(dd: *mut CDdManager, f: *mut CDdNode, c: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_SubsetCompress(dd: *mut CDdManager, f: *mut CDdNode, nvars: c_int, threshold: c_int) -> *mut CDdNode;
    fn Cudd_SupersetCompress(dd: *mut CDdManager, f: *mut CDdNode, nvars: c_int, threshold: c_int)
        -> *mut CDdNode;
    fn Cudd_bddApproxConjDecomp(dd: *mut CDdManager, f: *mut CDdNode, c: *mut *mut *mut CDdNode) -> c_int;
    fn Cudd_bddApproxDisjDecomp(dd: *mut CDdManager, f: *mut CDdNode, c: *mut *mut *mut CDdNode) -> c_int;
    fn Cudd_bddIterConjDecomp(dd: *mut CDdManager, f: *mut CDdNode, c: *mut *mut *mut CDdNode) -> c_int;
    fn Cudd_bddIterDisjDecomp(dd: *mut CDdManager, f: *mut CDdNode, c: *mut *mut *mut CDdNode) -> c_int;
    fn Cudd_bddGenConjDecomp(dd: *mut CDdManager, f: *mut CDdNode, c: *mut *mut *mut CDdNode) -> c_int;
    fn Cudd_bddGenDisjDecomp(dd: *mut CDdManager, f: *mut CDdNode, c: *mut *mut *mut CDdNode) -> c_int;
    fn Cudd_bddVarConjDecomp(dd: *mut CDdManager, f: *mut CDdNode, c: *mut *mut *mut CDdNode) -> c_int;
    fn Cudd_bddVarDisjDecomp(dd: *mut CDdManager, f: *mut CDdNode, c: *mut *mut *mut CDdNode) -> c_int;
    fn Cudd_SplitSet(dd: *mut CDdManager, s: *mut CDdNode, xVars: *mut *mut CDdNode, n: c_int, m: c_double)
        -> *mut CDdNode;
    fn Cudd_SupportIndices(dd: *mut CDdManager, f: *mut CDdNode, indices: *mut *mut c_int) -> c_int;
    fn Cudd_Deref(n: *mut CDdNode);
    fn Cudd_ReadStderr(dd: *mut CDdManager) -> *mut FILE;
    fn Cudd_SetStderr(dd: *mut CDdManager, fp: *mut FILE);
    fn Cudd_ReadErrorCode(m: *mut CDdManager) -> c_int;
    fn Cudd_ClearErrorCode(m: *mut CDdManager);
    fn open_memstream(ptr: *mut *mut c_char, size: *mut usize) -> *mut FILE;
    fn free(p: *mut c_void);
}

/// One G5 operation. Operand fields are pool positions (modulo the pool
/// length); `s` is the seed of the derived parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum G5Op {
    /// `Cudd_UnderApprox(f, numVars, threshold, safe, quality)`.
    UnderApprox(usize, u64),
    /// `Cudd_OverApprox(f, numVars, threshold, safe, quality)`.
    OverApprox(usize, u64),
    /// `Cudd_RemapUnderApprox(f, numVars, threshold, quality)`.
    RemapUnderApprox(usize, u64),
    /// `Cudd_RemapOverApprox(f, numVars, threshold, quality)`.
    RemapOverApprox(usize, u64),
    /// `Cudd_BiasedUnderApprox(f, b, numVars, threshold, quality1, quality0)`.
    BiasedUnderApprox(usize, usize, u64),
    /// `Cudd_BiasedOverApprox(f, b, numVars, threshold, quality1, quality0)`.
    BiasedOverApprox(usize, usize, u64),
    /// `Cudd_SubsetHeavyBranch(f, numVars, threshold)`.
    SubsetHeavyBranch(usize, u64),
    /// `Cudd_SupersetHeavyBranch(f, numVars, threshold)`.
    SupersetHeavyBranch(usize, u64),
    /// `Cudd_SubsetShortPaths(f, numVars, threshold, hardlimit)`.
    SubsetShortPaths(usize, u64),
    /// `Cudd_SupersetShortPaths(f, numVars, threshold, hardlimit)`.
    SupersetShortPaths(usize, u64),
    /// `Cudd_bddIte(f, g ^ h, k)`: grows the pool with larger operands
    /// (core operations only).
    Mix(usize, usize, usize, usize),
    /// A random sum of cubes over the current variables (core operations
    /// only), to get operands with tens of nodes.
    RandomFn(u64),
    /// `Cudd_bddMinimize(f, c)`.
    Minimize(usize, usize),
    /// `Cudd_SubsetCompress(f, nvars, threshold)`.
    SubsetCompress(usize, u64),
    /// `Cudd_SupersetCompress(f, nvars, threshold)`.
    SupersetCompress(usize, u64),
    /// One of the eight `Cudd_bdd{Approx,Iter,Gen,Var}{Conj,Disj}Decomp`
    /// (kind 0..8 in that order, conjunctive first).
    Decomp(usize, u8),
    /// `Cudd_SplitSet(f, xVars, n, m)`; xVars and m derived from the seed.
    SplitSet(usize, u64),
}

/// Names of the decomposition functions, indexed by `G5Op::Decomp` kind.
pub const DECOMP_NAMES: [&str; 8] = [
    "ApproxConjDecomp",
    "ApproxDisjDecomp",
    "IterConjDecomp",
    "IterDisjDecomp",
    "GenConjDecomp",
    "GenDisjDecomp",
    "VarConjDecomp",
    "VarDisjDecomp",
];

impl G5Op {
    /// Pool position of the first operand.
    pub fn first_operand(&self) -> usize {
        match *self {
            G5Op::UnderApprox(a, _)
            | G5Op::OverApprox(a, _)
            | G5Op::RemapUnderApprox(a, _)
            | G5Op::RemapOverApprox(a, _)
            | G5Op::BiasedUnderApprox(a, _, _)
            | G5Op::BiasedOverApprox(a, _, _)
            | G5Op::SubsetHeavyBranch(a, _)
            | G5Op::SupersetHeavyBranch(a, _)
            | G5Op::SubsetShortPaths(a, _)
            | G5Op::SupersetShortPaths(a, _)
            | G5Op::Mix(a, _, _, _)
            | G5Op::Minimize(a, _)
            | G5Op::SubsetCompress(a, _)
            | G5Op::SupersetCompress(a, _)
            | G5Op::Decomp(a, _)
            | G5Op::SplitSet(a, _) => a,
            G5Op::RandomFn(_) => 0,
        }
    }

    /// Name of the operation (variant name; decompositions by function).
    pub fn name(&self) -> String {
        if let G5Op::Decomp(_, k) = self {
            return DECOMP_NAMES[*k as usize].to_string();
        }
        let n = format!("{:?}", self);
        n.split('(').next().unwrap().to_string()
    }
}

/// Number of distinct G5 operations (for the coverage test).
pub const G5_OP_COUNT: usize = 24;

/// Generates a G5 operation. `big` is the pool position of a large
/// function; three quarters of the time it is the first operand.
pub fn gen_g5(rng: &mut Rng, big: usize) -> G5Op {
    let a = if rng.below(4) != 0 { big } else { rng.below(1 << 16) };
    let b = rng.below(1 << 16);
    let s = rng.next_u64();
    match rng.below(8) {
        0 => return G5Op::Mix(a, b, rng.below(1 << 16), rng.below(1 << 16)),
        1 => return G5Op::RandomFn(s),
        _ => {}
    }
    match rng.below(16) {
        10 => return G5Op::Minimize(a, b),
        11 => return G5Op::SubsetCompress(a, s),
        12 => return G5Op::SupersetCompress(a, s),
        13 | 14 => return G5Op::Decomp(a, (s % 8) as u8),
        15 => return G5Op::SplitSet(a, s),
        _ => {}
    }
    match rng.below(10) {
        0 => G5Op::UnderApprox(a, s),
        1 => G5Op::OverApprox(a, s),
        2 => G5Op::RemapUnderApprox(a, s),
        3 => G5Op::RemapOverApprox(a, s),
        4 => G5Op::BiasedUnderApprox(a, b, s),
        5 => G5Op::BiasedOverApprox(a, b, s),
        6 => G5Op::SubsetHeavyBranch(a, s),
        7 => G5Op::SupersetHeavyBranch(a, s),
        8 => G5Op::SubsetShortPaths(a, s),
        _ => G5Op::SupersetShortPaths(a, s),
    }
}

/// Parameters derived from an operation seed.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    /// `numVars` for the approximation and heavy-branch procedures (may be
    /// smaller than the support).
    pub num_vars: i32,
    /// `numVars` for the short-path procedures (0, size, or more: C indexes
    /// an array of numVars+1 path lengths, so smaller values overflow).
    pub num_vars_sp: i32,
    pub threshold: i32,
    pub safe: i32,
    pub quality: f64,
    pub quality0: f64,
    pub hardlimit: i32,
}

const QUALITIES: [f64; 6] = [0.5, 1.0, 1.5, 2.0, 0.0, 0.9];

/// Derives the parameters of a G5 operation from its seed, the number of
/// variables and the DAG size of the first operand.
pub fn params(size: usize, dag: i32, s: u64) -> Params {
    let size = size as i32;
    let num_vars = match s & 3 {
        0 => 0,
        1 => size,
        2 => size + 3,
        _ => 1 + ((s >> 2) % (size as u64 + 1)) as i32,
    };
    let num_vars_sp = match (s >> 4) % 3 {
        0 => 0,
        1 => size,
        _ => size + 2,
    };
    Params {
        num_vars,
        num_vars_sp,
        threshold: ((s >> 8) % (dag as u64 + 2)) as i32,
        safe: ((s >> 24) & 1) as i32,
        quality: QUALITIES[((s >> 16) % 6) as usize],
        quality0: QUALITIES[((s >> 20) % 6) as usize],
        hardlimit: ((s >> 25) & 1) as i32,
    }
}

/// Random cubes (variable indices and phases) for [`G5Op::RandomFn`].
pub fn random_cubes(size: usize, s: u64) -> Vec<(Vec<usize>, Vec<bool>)> {
    let mut rng = Rng::new(s);
    let n = 1 + rng.below(12);
    (0..n)
        .map(|_| {
            let mut vars = Vec::new();
            let mut ph = Vec::new();
            for v in 0..size {
                if rng.below(100) < 45 {
                    vars.push(v);
                    ph.push(rng.below(2) == 1);
                }
            }
            (vars, ph)
        })
        .collect()
}

/// `Cudd_SplitSet` arguments: whether xVars is the support (else all
/// variables), and m (from the minterm count of f over n variables; one
/// case in 16 asks for more than 2^n minterms).
pub fn split_params(count: f64, n: i32, s: u64) -> f64 {
    if s % 16 == 0 {
        return 2.0f64.powi(n) + 1.0;
    }
    if count <= 0.0 {
        return (s % 3) as f64;
    }
    ((s >> 8) % (count as u64 + 1)) as f64
}

/// Result of a G5 operation on one side.
#[derive(Debug)]
pub enum G5Result<N> {
    /// A new function (referenced and pushed on the pool) or NULL, plus the
    /// error code and what was written to the error stream.
    Node(Option<N>, String),
    /// Referenced functions not on the pool (decompositions) or NULL, plus
    /// the error code and the error-stream text.
    Nodes(Option<Vec<N>>, String),
    /// A scalar or printed text.
    Scalar(String),
}

/// `Cudd_Not` on a C handle.
fn c_not(n: *mut CDdNode) -> *mut CDdNode {
    (n as usize ^ 1) as *mut CDdNode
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

/// An in-memory C `FILE` (`open_memstream`).
pub struct MemFile {
    buf: *mut c_char,
    len: usize,
    pub fp: *mut FILE,
}

impl MemFile {
    pub fn new() -> Box<MemFile> {
        let mut m = Box::new(MemFile { buf: std::ptr::null_mut(), len: 0, fp: std::ptr::null_mut() });
        // SAFETY: the buffer and size locations live in the box, which is not
        // moved until `finish`.
        m.fp = unsafe { open_memstream(&mut m.buf, &mut m.len) };
        assert!(!m.fp.is_null(), "open_memstream failed");
        m
    }

    /// Closes the stream and returns its contents.
    pub fn finish(mut self: Box<MemFile>) -> String {
        // SAFETY: fp is the open stream; buf/len are valid after fclose.
        unsafe {
            fclose(self.fp);
            let s = std::slice::from_raw_parts(self.buf as *const u8, self.len);
            let text = String::from_utf8_lossy(s).into_owned();
            free(self.buf as *mut c_void);
            self.buf = std::ptr::null_mut();
            text
        }
    }
}

impl CSide {
    fn g5(&self, i: usize) -> *mut CDdNode {
        self.pool[i % self.pool.len()]
    }

    /// Runs `f` with the manager's error stream redirected to memory.
    fn with_stderr<T>(&mut self, f: impl FnOnce(&mut CSide) -> T) -> (T, String) {
        let m = MemFile::new();
        // SAFETY: plain C calls on a valid manager; the old stream is restored.
        let old = unsafe { Cudd_ReadStderr(self.dd) };
        unsafe { Cudd_SetStderr(self.dd, m.fp) };
        let r = f(self);
        unsafe { Cudd_SetStderr(self.dd, old) };
        (r, m.finish())
    }

    /// Decompositions and SplitSet (results not of the plain node kind).
    fn apply_g5_ext(&mut self, op: &G5Op, size: usize, dag: i32) -> Option<G5Result<*mut CDdNode>> {
        let _ = dag;
        match *op {
            G5Op::Decomp(a, k) => {
                let (res, text) = self.with_stderr(|c| {
                    let mut arr: *mut *mut CDdNode = std::ptr::null_mut();
                    let f = c.g5(a);
                    // SAFETY: f is referenced; C allocates arr on success.
                    unsafe {
                        let n = match k {
                            0 => Cudd_bddApproxConjDecomp(c.dd, f, &mut arr),
                            1 => Cudd_bddApproxDisjDecomp(c.dd, f, &mut arr),
                            2 => Cudd_bddIterConjDecomp(c.dd, f, &mut arr),
                            3 => Cudd_bddIterDisjDecomp(c.dd, f, &mut arr),
                            4 => Cudd_bddGenConjDecomp(c.dd, f, &mut arr),
                            5 => Cudd_bddGenDisjDecomp(c.dd, f, &mut arr),
                            6 => Cudd_bddVarConjDecomp(c.dd, f, &mut arr),
                            _ => Cudd_bddVarDisjDecomp(c.dd, f, &mut arr),
                        };
                        let v: Vec<*mut CDdNode> = (0..n.max(0) as usize).map(|i| *arr.add(i)).collect();
                        if n > 0 {
                            free(arr as *mut c_void);
                        }
                        (n, v)
                    }
                });
                let text = format!("err {} {}#meta n {}", err_code_c(self.dd), text, res.0);
                Some(if res.0 == 0 { G5Result::Nodes(None, text) } else { G5Result::Nodes(Some(res.1), text) })
            }
            G5Op::SplitSet(a, s) => {
                let f = self.g5(a);
                let dd = self.dd;
                // SAFETY: plain C calls; arrays have the sizes C expects.
                let (mut xvars, n) = unsafe {
                    if (s >> 4) & 1 == 1 {
                        let mut idx: *mut c_int = std::ptr::null_mut();
                        let k = Cudd_SupportIndices(dd, f, &mut idx);
                        let v: Vec<*mut CDdNode> =
                            (0..k as usize).map(|i| crate::ffi::Cudd_bddIthVar(dd, *idx.add(i))).collect();
                        if !idx.is_null() {
                            free(idx as *mut c_void);
                        }
                        (v, k)
                    } else {
                        ((0..size).map(|i| crate::ffi::Cudd_bddIthVar(dd, i as c_int)).collect::<Vec<_>>(), size as c_int)
                    }
                };
                let count = unsafe { crate::ffi::Cudd_CountMinterm(dd, f, n) };
                let m = split_params(count, n, s);
                let (node, text) =
                    self.with_stderr(|c| unsafe { Cudd_SplitSet(c.dd, f, xvars.as_mut_ptr(), n, m) });
                let text = format!("err {} {}#meta m {}", err_code_c(self.dd), text, m);
                if node.is_null() {
                    return Some(G5Result::Node(None, text));
                }
                // SAFETY: node is a valid result of this manager.
                unsafe { crate::ffi::Cudd_Ref(node) };
                self.pool.push(node);
                Some(G5Result::Node(Some(node), text))
            }
            _ => None,
        }
    }

    /// Applies a G5 operation; node results are referenced and pushed.
    pub fn apply_g5(&mut self, op: &G5Op) -> G5Result<*mut CDdNode> {
        let size = unsafe { crate::ffi::Cudd_ReadSize(self.dd) } as usize;
        let dag = self.dag_size(self.g5(op.first_operand()));
        if let Some(r) = self.apply_g5_ext(op, size, dag) {
            return r;
        }
        let (node, text) = self.with_stderr(|c| {
            let dd = c.dd;
            // SAFETY: all pointers come from this manager and are referenced.
            unsafe {
                match *op {
                    G5Op::UnderApprox(a, s) => {
                        let p = params(size, dag, s);
                        Cudd_UnderApprox(dd, c.g5(a), p.num_vars, p.threshold, p.safe, p.quality)
                    }
                    G5Op::OverApprox(a, s) => {
                        let p = params(size, dag, s);
                        Cudd_OverApprox(dd, c.g5(a), p.num_vars, p.threshold, p.safe, p.quality)
                    }
                    G5Op::RemapUnderApprox(a, s) => {
                        let p = params(size, dag, s);
                        Cudd_RemapUnderApprox(dd, c.g5(a), p.num_vars, p.threshold, p.quality)
                    }
                    G5Op::RemapOverApprox(a, s) => {
                        let p = params(size, dag, s);
                        Cudd_RemapOverApprox(dd, c.g5(a), p.num_vars, p.threshold, p.quality)
                    }
                    G5Op::BiasedUnderApprox(a, b, s) => {
                        let p = params(size, dag, s);
                        Cudd_BiasedUnderApprox(dd, c.g5(a), c.g5(b), p.num_vars, p.threshold, p.quality, p.quality0)
                    }
                    G5Op::BiasedOverApprox(a, b, s) => {
                        let p = params(size, dag, s);
                        Cudd_BiasedOverApprox(dd, c.g5(a), c.g5(b), p.num_vars, p.threshold, p.quality, p.quality0)
                    }
                    G5Op::SubsetHeavyBranch(a, s) => {
                        let p = params(size, dag, s);
                        Cudd_SubsetHeavyBranch(dd, c.g5(a), p.num_vars, p.threshold)
                    }
                    G5Op::SupersetHeavyBranch(a, s) => {
                        let p = params(size, dag, s);
                        Cudd_SupersetHeavyBranch(dd, c.g5(a), p.num_vars, p.threshold)
                    }
                    G5Op::SubsetShortPaths(a, s) => {
                        let p = params(size, dag, s);
                        Cudd_SubsetShortPaths(dd, c.g5(a), p.num_vars_sp, p.threshold, p.hardlimit)
                    }
                    G5Op::SupersetShortPaths(a, s) => {
                        let p = params(size, dag, s);
                        Cudd_SupersetShortPaths(dd, c.g5(a), p.num_vars_sp, p.threshold, p.hardlimit)
                    }
                    G5Op::RandomFn(s) => {
                        let one = crate::ffi::Cudd_ReadOne(dd);
                        let mut f = c_not(one);
                        crate::ffi::Cudd_Ref(f);
                        for (vars, phases) in random_cubes(size, s) {
                            let mut cube = one;
                            crate::ffi::Cudd_Ref(cube);
                            for (&v, &ph) in vars.iter().zip(&phases) {
                                let x = crate::ffi::Cudd_bddIthVar(dd, v as c_int);
                                let lit = if ph { x } else { c_not(x) };
                                let t = crate::ffi::Cudd_bddAnd(dd, cube, lit);
                                crate::ffi::Cudd_Ref(t);
                                crate::ffi::Cudd_RecursiveDeref(dd, cube);
                                cube = t;
                            }
                            let t = crate::ffi::Cudd_bddOr(dd, f, cube);
                            crate::ffi::Cudd_Ref(t);
                            crate::ffi::Cudd_RecursiveDeref(dd, cube);
                            crate::ffi::Cudd_RecursiveDeref(dd, f);
                            f = t;
                        }
                        Cudd_Deref(f);
                        f
                    }
                    G5Op::Minimize(a, b) => Cudd_bddMinimize(dd, c.g5(a), c.g5(b)),
                    G5Op::SubsetCompress(a, s) => {
                        let p = params(size, dag, s);
                        Cudd_SubsetCompress(dd, c.g5(a), p.num_vars_sp, p.threshold)
                    }
                    G5Op::SupersetCompress(a, s) => {
                        let p = params(size, dag, s);
                        Cudd_SupersetCompress(dd, c.g5(a), p.num_vars_sp, p.threshold)
                    }
                    G5Op::Decomp(..) | G5Op::SplitSet(..) => unreachable!(),
                    G5Op::Mix(a, b, x, y) => {
                        let t = crate::ffi::Cudd_bddXor(dd, c.g5(b), c.g5(x));
                        crate::ffi::Cudd_Ref(t);
                        let r = crate::ffi::Cudd_bddIte(dd, c.g5(a), t, c.g5(y));
                        crate::ffi::Cudd_Ref(r);
                        crate::ffi::Cudd_RecursiveDeref(dd, t);
                        Cudd_Deref(r);
                        r
                    }
                }
            }
        });
        let text = format!("err {} {}", err_code_c(self.dd), text);
        if node.is_null() {
            return G5Result::Node(None, text);
        }
        // SAFETY: node is a valid result of this manager.
        unsafe { crate::ffi::Cudd_Ref(node) };
        self.pool.push(node);
        G5Result::Node(Some(node), text)
    }
}

impl RSide {
    /// Runs `f` with the manager's error stream redirected to memory.
    fn with_stderr<T>(&mut self, f: impl FnOnce(&mut RSide) -> T) -> (T, String) {
        let buf = SharedBuf::default();
        let old = self.dd.set_stderr(Box::new(buf.clone()));
        let r = f(self);
        self.dd.set_stderr(old);
        (r, buf.text())
    }

    /// Decompositions and SplitSet (results not of the plain node kind).
    fn apply_g5_ext(&mut self, op: &G5Op, size: usize) -> Option<G5Result<DdNode>> {
        match *op {
            G5Op::Decomp(a, k) => {
                let f = self.pool[a % self.pool.len()];
                let ((n, v), text) = self.with_stderr(|r| match k {
                    0 => r.dd.bdd_approx_conj_decomp(f),
                    1 => r.dd.bdd_approx_disj_decomp(f),
                    2 => r.dd.bdd_iter_conj_decomp(f),
                    3 => r.dd.bdd_iter_disj_decomp(f),
                    4 => r.dd.bdd_gen_conj_decomp(f),
                    5 => r.dd.bdd_gen_disj_decomp(f),
                    6 => r.dd.bdd_var_conj_decomp(f),
                    _ => r.dd.bdd_var_disj_decomp(f),
                });
                let text = format!("err {} {}#meta n {}", err_code_r(&mut self.dd), text, n);
                Some(if n == 0 { G5Result::Nodes(None, text) } else { G5Result::Nodes(Some(v), text) })
            }
            G5Op::SplitSet(a, s) => {
                let f = self.pool[a % self.pool.len()];
                let (xvars, n): (Vec<DdNode>, i32) = if (s >> 4) & 1 == 1 {
                    let idx = self.dd.support_indices(f);
                    let k = idx.len() as i32;
                    (idx.iter().map(|&i| self.dd.bdd_ith_var(i).unwrap()).collect(), k)
                } else {
                    ((0..size).map(|i| self.dd.bdd_ith_var(i as i32).unwrap()).collect(), size as i32)
                };
                let count = self.dd.count_minterm(f, n);
                let m = split_params(count, n, s);
                let (node, text) = self.with_stderr(|r| r.dd.split_set(f, &xvars, n, m));
                let text = format!("err {} {}#meta m {}", err_code_r(&mut self.dd), text, m);
                Some(match node {
                    None => G5Result::Node(None, text),
                    Some(nd) => {
                        self.dd.ref_(nd);
                        self.pool.push(nd);
                        G5Result::Node(Some(nd), text)
                    }
                })
            }
            _ => None,
        }
    }

    /// Applies a G5 operation; node results are referenced and pushed.
    pub fn apply_g5(&mut self, op: &G5Op) -> G5Result<DdNode> {
        let size = self.dd.read_size() as usize;
        let operand = self.pool[op.first_operand() % self.pool.len()];
        let dag = self.dd.dag_size(operand);
        if let Some(r) = self.apply_g5_ext(op, size) {
            return r;
        }
        let (node, text) = self.with_stderr(|r| {
            let dd = &mut r.dd;
            match *op {
                G5Op::UnderApprox(a, s) => {
                    let p = params(size, dag, s);
                    let f = r.pool[a % r.pool.len()];
                    dd.under_approx(f, p.num_vars, p.threshold, p.safe, p.quality)
                }
                G5Op::OverApprox(a, s) => {
                    let p = params(size, dag, s);
                    let f = r.pool[a % r.pool.len()];
                    dd.over_approx(f, p.num_vars, p.threshold, p.safe, p.quality)
                }
                G5Op::RemapUnderApprox(a, s) => {
                    let p = params(size, dag, s);
                    let f = r.pool[a % r.pool.len()];
                    dd.remap_under_approx(f, p.num_vars, p.threshold, p.quality)
                }
                G5Op::RemapOverApprox(a, s) => {
                    let p = params(size, dag, s);
                    let f = r.pool[a % r.pool.len()];
                    dd.remap_over_approx(f, p.num_vars, p.threshold, p.quality)
                }
                G5Op::BiasedUnderApprox(a, b, s) => {
                    let p = params(size, dag, s);
                    let (f, g) = (r.pool[a % r.pool.len()], r.pool[b % r.pool.len()]);
                    dd.biased_under_approx(f, g, p.num_vars, p.threshold, p.quality, p.quality0)
                }
                G5Op::BiasedOverApprox(a, b, s) => {
                    let p = params(size, dag, s);
                    let (f, g) = (r.pool[a % r.pool.len()], r.pool[b % r.pool.len()]);
                    dd.biased_over_approx(f, g, p.num_vars, p.threshold, p.quality, p.quality0)
                }
                G5Op::SubsetHeavyBranch(a, s) => {
                    let p = params(size, dag, s);
                    let f = r.pool[a % r.pool.len()];
                    dd.subset_heavy_branch(f, p.num_vars, p.threshold)
                }
                G5Op::SupersetHeavyBranch(a, s) => {
                    let p = params(size, dag, s);
                    let f = r.pool[a % r.pool.len()];
                    dd.superset_heavy_branch(f, p.num_vars, p.threshold)
                }
                G5Op::SubsetShortPaths(a, s) => {
                    let p = params(size, dag, s);
                    let f = r.pool[a % r.pool.len()];
                    dd.subset_short_paths(f, p.num_vars_sp, p.threshold, p.hardlimit)
                }
                G5Op::SupersetShortPaths(a, s) => {
                    let p = params(size, dag, s);
                    let f = r.pool[a % r.pool.len()];
                    dd.superset_short_paths(f, p.num_vars_sp, p.threshold, p.hardlimit)
                }
                G5Op::RandomFn(s) => {
                    let one = dd.read_one();
                    let mut f = one.not();
                    dd.ref_(f);
                    for (vars, phases) in random_cubes(size, s) {
                        let mut cube = one;
                        dd.ref_(cube);
                        for (&v, &ph) in vars.iter().zip(&phases) {
                            let x = dd.bdd_ith_var(v as i32).unwrap();
                            let lit = if ph { x } else { x.not() };
                            let t = dd.bdd_and(cube, lit).unwrap();
                            dd.ref_(t);
                            dd.recursive_deref(cube);
                            cube = t;
                        }
                        let t = dd.bdd_or(f, cube).unwrap();
                        dd.ref_(t);
                        dd.recursive_deref(cube);
                        dd.recursive_deref(f);
                        f = t;
                    }
                    dd.deref(f);
                    Some(f)
                }
                G5Op::Minimize(a, b) => {
                    let n = r.pool.len();
                    dd.bdd_minimize(r.pool[a % n], r.pool[b % n])
                }
                G5Op::SubsetCompress(a, s) => {
                    let p = params(size, dag, s);
                    let f = r.pool[a % r.pool.len()];
                    dd.subset_compress(f, p.num_vars_sp, p.threshold)
                }
                G5Op::SupersetCompress(a, s) => {
                    let p = params(size, dag, s);
                    let f = r.pool[a % r.pool.len()];
                    dd.superset_compress(f, p.num_vars_sp, p.threshold)
                }
                G5Op::Decomp(..) | G5Op::SplitSet(..) => unreachable!(),
                G5Op::Mix(a, b, x, y) => {
                    let n = r.pool.len();
                    let t = dd.bdd_xor(r.pool[b % n], r.pool[x % n]).unwrap();
                    dd.ref_(t);
                    let res = dd.bdd_ite(r.pool[a % n], t, r.pool[y % n]).unwrap();
                    dd.ref_(res);
                    dd.recursive_deref(t);
                    dd.deref(res);
                    Some(res)
                }
            }
        });
        let text = format!("err {} {}", err_code_r(&mut self.dd), text);
        match node {
            None => G5Result::Node(None, text),
            Some(n) => {
                self.dd.ref_(n);
                self.pool.push(n);
                G5Result::Node(Some(n), text)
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

/// Coverage counters of a G5 run.
#[derive(Debug, Default, Clone)]
pub struct G5Stats {
    /// Per operation name: (executions, non-NULL node results, NULL
    /// results, scalar results, vector components compared, non-empty
    /// error-stream texts, node results different from the first operand).
    pub per_op: std::collections::BTreeMap<String, [usize; 7]>,
}

impl G5Stats {
    fn bump(&mut self, op: &G5Op, k: usize, by: usize) {
        let e = self.per_op.entry(op.name()).or_insert([0; 7]);
        e[k] += by;
    }

    /// Adds the counters of another run.
    pub fn merge(&mut self, other: &G5Stats) {
        for (k, v) in &other.per_op {
            let e = self.per_op.entry(k.clone()).or_insert([0; 7]);
            for i in 0..7 {
                e[i] += v[i];
            }
        }
    }
}

/// Lockstep run interleaving core operations and G5 operations. About
/// `g5_percent`% of the steps are G5 operations.
pub fn run_g5(cfg: &RunConfig, g5_percent: usize) -> Result<(RunStats, G5Stats), Mismatch> {
    let mut g5 = G5Stats::default();
    let mut rng = Rng::new(cfg.seed ^ 0x6565_0505);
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
            let use_g5 = nvars > 0 && r.pool.len() >= 2 && rng.below(100) < g5_percent;
            let rows = assignments(nvars, cfg.seed ^ (step as u64).wrapping_mul(0x9E37_79B9));
            if use_g5 {
                // The largest of six random pool entries (DagSize is the same
                // on both sides).
                let mut big = 0;
                let mut big_size = -1;
                for _ in 0..6 {
                    let k = rng.below(r.pool.len());
                    let sz = r.dd.dag_size(r.pool[k]);
                    if sz > big_size {
                        big = k;
                        big_size = sz;
                    }
                }
                let op = gen_g5(&mut rng, big);
                if cfg.verbose {
                    eprintln!("step {} {:?}", step, op);
                }
                let operand = r.pool[op.first_operand() % r.pool.len()];
                if std::env::var("G5_DAGHIST").is_ok() {
                    eprintln!("DAG {}", r.dd.dag_size(operand));
                }
                let co = c.apply_g5(&op);
                let ro = r.apply_g5(&op);
                let what = |m: String| fail(step, format!("{:?}: {}", op, m));
                g5.bump(&op, 0, 1);
                let check_text = |ct: &String, rt: &String, g5: &mut G5Stats| {
                    if ct != rt {
                        return Err(what(format!("error stream / code differ:\n  C    {:?}\n  Rust {:?}", ct, rt)));
                    }
                    let ct_err = ct.rsplit_once("#meta").map_or(ct.as_str(), |p| p.0);
                    if ct_err.len() > "err 0 ".len() {
                        g5.bump(&op, 5, 1);
                    }
                    Ok(())
                };
                match (co, ro) {
                    (G5Result::Node(None, ct), G5Result::Node(None, rt)) => {
                        check_text(&ct, &rt, &mut g5)?;
                        g5.bump(&op, 2, 1)
                    }
                    (G5Result::Node(Some(cn), ct), G5Result::Node(Some(rn), rt)) => {
                        check_text(&ct, &rt, &mut g5)?;
                        compare_node(&c, &mut r, cn, rn, &rows).map_err(what)?;
                        g5.bump(&op, 1, 1);
                        if rn != operand {
                            g5.bump(&op, 6, 1);
                        }
                    }
                    (G5Result::Nodes(None, ct), G5Result::Nodes(None, rt)) => {
                        check_text(&ct, &rt, &mut g5)?;
                        g5.bump(&op, 2, 1)
                    }
                    (G5Result::Nodes(Some(cv), ct), G5Result::Nodes(Some(rv), rt)) => {
                        check_text(&ct, &rt, &mut g5)?;
                        g5.bump(&op, 4, cv.len());
                        if cv.len() > 1 {
                            g5.bump(&op, 6, 1);
                        }
                        if cv.len() != rv.len() {
                            return Err(what(format!("vector lengths C {} Rust {}", cv.len(), rv.len())));
                        }
                        for (k, (&cn, &rn)) in cv.iter().zip(&rv).enumerate() {
                            compare_node(&c, &mut r, cn, rn, &rows)
                                .map_err(|m| what(format!("component {}: {}", k, m)))?;
                        }
                        for &cn in &cv {
                            // SAFETY: components are referenced results of this manager.
                            unsafe { crate::ffi::Cudd_RecursiveDeref(c.dd, cn) };
                        }
                        for &rn in &rv {
                            r.dd.recursive_deref(rn);
                        }
                    }
                    (G5Result::Scalar(cs), G5Result::Scalar(rs)) => {
                        if cs != rs {
                            return Err(what(format!("result C {:?}\n  Rust {:?}", cs, rs)));
                        }
                        g5.bump(&op, 3, 1);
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
    result.map(|_| (stats, g5))
}
