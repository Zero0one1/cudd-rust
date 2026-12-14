//! G3-add differential tests: ADD operations and the BDD/ADD bridge run in
//! lockstep on the C library and on the Rust port.
//!
//! The run keeps three pools of referenced functions with identical
//! positions on both sides: general ADDs, 0-1 ADDs (usable where C requires
//! a 0-1 ADD, e.g. the first operand of `Cudd_addIte`) and BDDs. After
//! every step it compares the value vector of each new ADD (`Cudd_Eval` +
//! `Cudd_V` on all 2^n assignments), the truth table of each new BDD,
//! `Cudd_DagSize`, scalar results, and the manager counters of
//! [`crate::Counters`] (keys, dead, slots, minDead, garbage collections,
//! peak node count, order). `Cudd_DebugCheck` (plus `Cudd_CheckKeys` on the
//! Rust side) runs periodically.
//!
//! `Cudd_bddTransfer` uses a second manager on each side; its counters are
//! compared too.

#![allow(non_snake_case)]

use std::os::raw::{c_double, c_int};

use cudd::{DdAop, DdMaop, DdManager, DdNode};

use crate::ffi;
use crate::{Counters, CSide, Mismatch, RSide, Rng};

type CMgr = *mut ffi::DdManager;
type CNode = *mut ffi::DdNode;
/// `DD_AOP`.
type CAop = unsafe extern "C" fn(CMgr, *mut CNode, *mut CNode) -> CNode;
/// `DD_MAOP`.
type CMaop = unsafe extern "C" fn(CMgr, CNode) -> CNode;

extern "C" {
    fn Cudd_addIthVar(dd: CMgr, i: c_int) -> CNode;
    fn Cudd_addConst(dd: CMgr, c: c_double) -> CNode;
    fn Cudd_Deref(node: CNode);
    fn Cudd_V(node: CNode) -> c_double;
    fn Cudd_IsConstant(node: CNode) -> c_int;

    fn Cudd_addApply(dd: CMgr, op: CAop, f: CNode, g: CNode) -> CNode;
    fn Cudd_addPlus(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addTimes(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addThreshold(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addSetNZ(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addDivide(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addMinus(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addMinimum(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addMaximum(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addOneZeroMaximum(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addDiff(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addAgreement(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addOr(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addNand(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addNor(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addXor(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addXnor(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addMonadicApply(dd: CMgr, op: CMaop, f: CNode) -> CNode;
    fn Cudd_addLog(dd: CMgr, f: CNode) -> CNode;

    fn Cudd_addNegate(dd: CMgr, f: CNode) -> CNode;
    fn Cudd_addRoundOff(dd: CMgr, f: CNode, n: c_int) -> CNode;
    fn Cudd_addScalarInverse(dd: CMgr, f: CNode, epsilon: CNode) -> CNode;
    fn Cudd_addFindMax(dd: CMgr, f: CNode) -> CNode;
    fn Cudd_addFindMin(dd: CMgr, f: CNode) -> CNode;
    fn Cudd_addIthBit(dd: CMgr, f: CNode, bit: c_int) -> CNode;
    fn Cudd_addCmpl(dd: CMgr, f: CNode) -> CNode;
    fn Cudd_addIte(dd: CMgr, f: CNode, g: CNode, h: CNode) -> CNode;
    fn Cudd_addIteConstant(dd: CMgr, f: CNode, g: CNode, h: CNode) -> CNode;
    fn Cudd_addEvalConst(dd: CMgr, f: CNode, g: CNode) -> CNode;
    fn Cudd_addLeq(dd: CMgr, f: CNode, g: CNode) -> c_int;
    fn Cudd_addExistAbstract(dd: CMgr, f: CNode, cube: CNode) -> CNode;
    fn Cudd_addUnivAbstract(dd: CMgr, f: CNode, cube: CNode) -> CNode;
    fn Cudd_addOrAbstract(dd: CMgr, f: CNode, cube: CNode) -> CNode;
    fn Cudd_addComputeCube(dd: CMgr, vars: *mut CNode, phase: *mut c_int, n: c_int) -> CNode;
    fn Cudd_addWalsh(dd: CMgr, x: *mut CNode, y: *mut CNode, n: c_int) -> CNode;
    fn Cudd_addResidue(dd: CMgr, n: c_int, m: c_int, options: c_int, top: c_int) -> CNode;
    fn Cudd_addMatrixMultiply(dd: CMgr, a: CNode, b: CNode, z: *mut CNode, nz: c_int) -> CNode;
    fn Cudd_addTimesPlus(dd: CMgr, a: CNode, b: CNode, z: *mut CNode, nz: c_int) -> CNode;
    fn Cudd_addTriangle(dd: CMgr, f: CNode, g: CNode, z: *mut CNode, nz: c_int) -> CNode;
    fn Cudd_addOuterSum(dd: CMgr, m: CNode, r: CNode, c: CNode) -> CNode;
    fn Cudd_addBddThreshold(dd: CMgr, f: CNode, value: c_double) -> CNode;
    fn Cudd_addBddStrictThreshold(dd: CMgr, f: CNode, value: c_double) -> CNode;
    fn Cudd_addBddInterval(dd: CMgr, f: CNode, lower: c_double, upper: c_double) -> CNode;
    fn Cudd_addBddIthBit(dd: CMgr, f: CNode, bit: c_int) -> CNode;
    fn Cudd_addBddPattern(dd: CMgr, f: CNode) -> CNode;
    fn Cudd_BddToAdd(dd: CMgr, b: CNode) -> CNode;
    fn Cudd_bddTransfer(dd_source: CMgr, dd_destination: CMgr, f: CNode) -> CNode;
}

fn c_aop(op: DdAop) -> CAop {
    match op {
        DdAop::Plus => Cudd_addPlus,
        DdAop::Times => Cudd_addTimes,
        DdAop::Threshold => Cudd_addThreshold,
        DdAop::SetNZ => Cudd_addSetNZ,
        DdAop::Divide => Cudd_addDivide,
        DdAop::Minus => Cudd_addMinus,
        DdAop::Minimum => Cudd_addMinimum,
        DdAop::Maximum => Cudd_addMaximum,
        DdAop::OneZeroMaximum => Cudd_addOneZeroMaximum,
        DdAop::Diff => Cudd_addDiff,
        DdAop::Agreement => Cudd_addAgreement,
        DdAop::Or => Cudd_addOr,
        DdAop::Nand => Cudd_addNand,
        DdAop::Nor => Cudd_addNor,
        DdAop::Xor => Cudd_addXor,
        DdAop::Xnor => Cudd_addXnor,
    }
}

/// Constants used by the generator.
pub const DOM: [f64; 9] = [0.0, 1.0, 2.0, 3.0, -1.0, 0.5, 4.0, -2.5, 7.0];

/// Which pool an operand or result belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// General ADD.
    Add,
    /// 0-1 ADD.
    Add01,
    /// BDD.
    Bdd,
    /// ADD results with infinite values: kept (and released) but never used
    /// as operands, so that no NaN can arise (see [`run_g3`]).
    Sink,
}

/// One step of a G3 differential run. Operand fields are pool positions
/// (modulo the pool length); `G` operands index the general ADDs followed
/// by the 0-1 ADDs, `Z` operands the 0-1 ADDs, `B` operands the BDDs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AOp {
    IthVar(usize),
    Const(usize),
    /// Boolean operators take 0-1 operands, the others general ones.
    Apply(DdAop, usize, usize),
    Log(usize),
    Negate(usize),
    RoundOff(usize),
    ScalarInverse(usize),
    FindMax(usize),
    FindMin(usize),
    IthBit(usize, i32),
    Cmpl(usize),
    /// `Cudd_addIte(Z, G, G)`.
    Ite(usize, usize, usize),
    IteConstant(usize, usize, usize),
    EvalConst(usize, usize),
    Leq(usize, usize),
    Exist(usize, u32),
    Univ(usize, u32),
    /// On a 0-1 ADD.
    OrAbstract(usize, u32),
    ComputeCube(u32, u32),
    Walsh(i32),
    Residue(i32, i32, i32, i32),
    MatrixMultiply(usize, usize, u32),
    TimesPlus(usize, usize, u32),
    Triangle(usize, usize, u32),
    OuterSum(usize, usize, usize),
    BddThreshold(usize, usize),
    BddStrictThreshold(usize, usize),
    BddInterval(usize, usize, usize),
    BddIthBit(usize, i32),
    BddPattern(usize),
    BddToAdd(usize),
    BddAnd(usize, usize),
    BddNot(usize),
    Transfer(usize),
    Deref(Kind, usize),
    GarbageCollect,
    ReadNodeCount,
}

impl AOp {
    /// Pool of the result for node-valued operations.
    fn result_kind(&self) -> Kind {
        match self {
            AOp::IthVar(_) | AOp::Cmpl(_) | AOp::IthBit(..) | AOp::ComputeCube(..) | AOp::BddToAdd(_) => Kind::Add01,
            AOp::OrAbstract(..) => Kind::Add01,
            AOp::Apply(op, ..) if is_bool_op(*op) => Kind::Add01,
            AOp::BddThreshold(..)
            | AOp::BddStrictThreshold(..)
            | AOp::BddInterval(..)
            | AOp::BddIthBit(..)
            | AOp::BddPattern(_)
            | AOp::BddAnd(..)
            | AOp::BddNot(_) => Kind::Bdd,
            _ => Kind::Add,
        }
    }
}

fn is_bool_op(op: DdAop) -> bool {
    matches!(op, DdAop::Or | DdAop::Nand | DdAop::Nor | DdAop::Xor | DdAop::Xnor)
}

/// Pools of referenced functions (same positions on both sides).
pub struct Pools<N> {
    pub add: Vec<N>,
    pub add01: Vec<N>,
    pub bdd: Vec<N>,
    pub sink: Vec<N>,
}

impl<N: Copy> Pools<N> {
    fn new() -> Self {
        Pools { add: Vec::new(), add01: Vec::new(), bdd: Vec::new(), sink: Vec::new() }
    }
    /// General operand: general ADDs followed by 0-1 ADDs.
    fn g(&self, i: usize) -> N {
        let k = i % (self.add.len() + self.add01.len());
        if k < self.add.len() {
            self.add[k]
        } else {
            self.add01[k - self.add.len()]
        }
    }
    fn z(&self, i: usize) -> N {
        self.add01[i % self.add01.len()]
    }
    fn b(&self, i: usize) -> N {
        self.bdd[i % self.bdd.len()]
    }
    fn pool_mut(&mut self, k: Kind) -> &mut Vec<N> {
        match k {
            Kind::Add => &mut self.add,
            Kind::Add01 => &mut self.add01,
            Kind::Bdd => &mut self.bdd,
            Kind::Sink => &mut self.sink,
        }
    }
    fn push(&mut self, k: Kind, n: N) {
        self.pool_mut(k).push(n);
    }
    fn remove(&mut self, k: Kind, i: usize) -> N {
        let p = self.pool_mut(k);
        let j = i % p.len();
        p.swap_remove(j)
    }
}

/// Variable indices selected by a mask (over `nvars` variables).
fn mask_vars(mask: u32, nvars: usize) -> Vec<i32> {
    (0..nvars as i32).filter(|&i| mask & (1 << i) != 0).collect()
}

/// Result of one step on one side.
#[derive(Debug)]
pub enum G3Result<N> {
    Node(Kind, Option<N>),
    Scalar(String),
    /// A node in the transfer destination manager.
    Transferred(Option<N>),
    Unit,
}

/// Formats an `f64` for scalar comparisons (all NaNs alike).
fn fmt_val(v: f64) -> String {
    if v.is_nan() {
        "nan".to_string()
    } else {
        format!("{:?}", v)
    }
}

/// C side state.
pub struct G3C {
    pub side: CSide,
    pub dd2: CMgr,
    pub pools: Pools<CNode>,
    pub nvars: usize,
}

/// Rust side state.
pub struct G3R {
    pub side: RSide,
    pub dd2: DdManager,
    pub pools: Pools<DdNode>,
    pub nvars: usize,
}

impl G3C {
    pub fn new(nvars: usize) -> G3C {
        let side = CSide::new(nvars as u32);
        // SAFETY: plain C call; freed in Drop.
        let dd2 = unsafe { ffi::Cudd_Init(0, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0) };
        assert!(!dd2.is_null());
        G3C { side, dd2, pools: Pools::new(), nvars }
    }

    fn dd(&self) -> CMgr {
        self.side.dd
    }

    /// Referenced ADD projection functions of the given indices.
    unsafe fn add_vars(&self, idx: &[i32]) -> Vec<CNode> {
        idx.iter()
            .map(|&i| {
                let v = Cudd_addIthVar(self.dd(), i);
                ffi::Cudd_Ref(v);
                v
            })
            .collect()
    }

    unsafe fn release(&self, nodes: &[CNode]) {
        for &n in nodes {
            ffi::Cudd_RecursiveDeref(self.dd(), n);
        }
    }

    unsafe fn with_vars(&self, mask: u32, f: impl FnOnce(&mut Vec<CNode>) -> CNode) -> CNode {
        let mut vs = self.add_vars(&mask_vars(mask, self.nvars));
        let r = f(&mut vs);
        if !r.is_null() {
            ffi::Cudd_Ref(r);
        }
        self.release(&vs);
        if !r.is_null() {
            Cudd_Deref(r);
        }
        r
    }

    unsafe fn with_cube(&self, mask: u32, f: impl FnOnce(CNode) -> CNode) -> CNode {
        self.with_vars(mask, |vs| {
            let cube = Cudd_addComputeCube(self.dd(), vs.as_mut_ptr(), std::ptr::null_mut(), vs.len() as c_int);
            assert!(!cube.is_null());
            ffi::Cudd_Ref(cube);
            let r = f(cube);
            if !r.is_null() {
                ffi::Cudd_Ref(r);
            }
            ffi::Cudd_RecursiveDeref(self.dd(), cube);
            if !r.is_null() {
                Cudd_Deref(r);
            }
            r
        })
    }

    fn scalar_node(&self, r: CNode) -> String {
        // SAFETY: r is a result of this manager (or DD_NON_CONSTANT).
        unsafe {
            if r as usize == 1 {
                "non-constant".to_string()
            } else if Cudd_IsConstant(r) != 0 {
                format!("const {}", fmt_val(Cudd_V(r)))
            } else {
                format!("node {:?}", self.values(r))
            }
        }
    }

    pub fn apply(&mut self, op: &AOp) -> G3Result<CNode> {
        if crate::stress::cfg::skip_debug(&format!("{:?}", op)) {
            return G3Result::Scalar("skipped (stress config)".to_string());
        }
        let dd = self.dd();
        let p = &self.pools;
        // SAFETY: all pointers come from this manager and are referenced.
        let node = unsafe {
            match *op {
                AOp::IthVar(i) => Cudd_addIthVar(dd, (i % self.nvars) as c_int),
                AOp::Const(k) => Cudd_addConst(dd, DOM[k % DOM.len()]),
                AOp::Apply(o, a, b) => {
                    if is_bool_op(o) {
                        Cudd_addApply(dd, c_aop(o), p.z(a), p.z(b))
                    } else {
                        Cudd_addApply(dd, c_aop(o), p.g(a), p.g(b))
                    }
                }
                AOp::Log(a) => {
                    /* log(f + 1) of a 0-1 ADD f: no NaN, no infinity. */
                    let t = Cudd_addApply(dd, Cudd_addPlus, p.z(a), ffi::Cudd_ReadOne(dd));
                    ffi::Cudd_Ref(t);
                    let r = Cudd_addMonadicApply(dd, Cudd_addLog, t);
                    if !r.is_null() {
                        ffi::Cudd_Ref(r);
                    }
                    ffi::Cudd_RecursiveDeref(dd, t);
                    if !r.is_null() {
                        Cudd_Deref(r);
                    }
                    r
                }
                AOp::Negate(a) => Cudd_addNegate(dd, p.g(a)),
                AOp::RoundOff(a) => Cudd_addRoundOff(dd, p.g(a), 1),
                AOp::ScalarInverse(a) => {
                    let eps = Cudd_addConst(dd, 0.25);
                    ffi::Cudd_Ref(eps);
                    let r = Cudd_addScalarInverse(dd, p.g(a), eps);
                    if !r.is_null() {
                        ffi::Cudd_Ref(r);
                    }
                    ffi::Cudd_RecursiveDeref(dd, eps);
                    if !r.is_null() {
                        Cudd_Deref(r);
                    }
                    r
                }
                AOp::FindMax(a) => return G3Result::Scalar(self.scalar_node(Cudd_addFindMax(dd, p.g(a)))),
                AOp::FindMin(a) => return G3Result::Scalar(self.scalar_node(Cudd_addFindMin(dd, p.g(a)))),
                AOp::IthBit(a, bit) => Cudd_addIthBit(dd, p.g(a), bit),
                AOp::Cmpl(a) => Cudd_addCmpl(dd, p.g(a)),
                AOp::Ite(a, b, c) => Cudd_addIte(dd, p.z(a), p.g(b), p.g(c)),
                AOp::IteConstant(a, b, c) => {
                    return G3Result::Scalar(self.scalar_node(Cudd_addIteConstant(dd, p.z(a), p.g(b), p.g(c))))
                }
                AOp::EvalConst(a, b) => return G3Result::Scalar(self.scalar_node(Cudd_addEvalConst(dd, p.z(a), p.g(b)))),
                AOp::Leq(a, b) => return G3Result::Scalar(Cudd_addLeq(dd, p.g(a), p.g(b)).to_string()),
                AOp::Exist(a, m) => {
                    let f = p.g(a);
                    self.with_cube(m, |cube| Cudd_addExistAbstract(dd, f, cube))
                }
                AOp::Univ(a, m) => {
                    let f = p.g(a);
                    self.with_cube(m, |cube| Cudd_addUnivAbstract(dd, f, cube))
                }
                AOp::OrAbstract(a, m) => {
                    let f = p.z(a);
                    self.with_cube(m, |cube| Cudd_addOrAbstract(dd, f, cube))
                }
                AOp::ComputeCube(m, phase) => {
                    let mut ph: Vec<c_int> =
                        mask_vars(m, self.nvars).iter().map(|&i| ((phase >> i) & 1) as c_int).collect();
                    self.with_vars(m, |vs| Cudd_addComputeCube(dd, vs.as_mut_ptr(), ph.as_mut_ptr(), vs.len() as c_int))
                }
                AOp::Walsh(n) => {
                    let n = n as usize;
                    let mut x = self.add_vars(&(0..n).map(|i| 2 * i as i32).collect::<Vec<_>>());
                    let mut y = self.add_vars(&(0..n).map(|i| 2 * i as i32 + 1).collect::<Vec<_>>());
                    let r = Cudd_addWalsh(dd, x.as_mut_ptr(), y.as_mut_ptr(), n as c_int);
                    if !r.is_null() {
                        ffi::Cudd_Ref(r);
                    }
                    self.release(&x);
                    self.release(&y);
                    if !r.is_null() {
                        Cudd_Deref(r);
                    }
                    r
                }
                AOp::Residue(n, m, o, t) => Cudd_addResidue(dd, n, m, o, t),
                AOp::MatrixMultiply(a, b, m) => {
                    let (fa, fb) = (p.g(a), p.g(b));
                    self.with_vars(m, |z| Cudd_addMatrixMultiply(dd, fa, fb, z.as_mut_ptr(), z.len() as c_int))
                }
                AOp::TimesPlus(a, b, m) => {
                    let (fa, fb) = (p.g(a), p.g(b));
                    self.with_vars(m, |z| Cudd_addTimesPlus(dd, fa, fb, z.as_mut_ptr(), z.len() as c_int))
                }
                AOp::Triangle(a, b, m) => {
                    let (fa, fb) = (p.g(a), p.g(b));
                    self.with_vars(m, |z| Cudd_addTriangle(dd, fa, fb, z.as_mut_ptr(), z.len() as c_int))
                }
                AOp::OuterSum(a, b, c) => Cudd_addOuterSum(dd, p.g(a), p.g(b), p.g(c)),
                AOp::BddThreshold(a, k) => Cudd_addBddThreshold(dd, p.g(a), DOM[k % DOM.len()]),
                AOp::BddStrictThreshold(a, k) => Cudd_addBddStrictThreshold(dd, p.g(a), DOM[k % DOM.len()]),
                AOp::BddInterval(a, l, u) => Cudd_addBddInterval(dd, p.g(a), DOM[l % DOM.len()], DOM[u % DOM.len()]),
                AOp::BddIthBit(a, bit) => Cudd_addBddIthBit(dd, p.g(a), bit),
                AOp::BddPattern(a) => Cudd_addBddPattern(dd, p.g(a)),
                AOp::BddToAdd(a) => Cudd_BddToAdd(dd, p.b(a)),
                AOp::BddAnd(a, b) => ffi::Cudd_bddAnd(dd, p.b(a), p.b(b)),
                AOp::BddNot(a) => (p.b(a) as usize ^ 1) as CNode,
                AOp::Transfer(a) => {
                    let r = Cudd_bddTransfer(dd, self.dd2, p.b(a));
                    if !r.is_null() {
                        ffi::Cudd_Ref(r);
                    }
                    return G3Result::Transferred(if r.is_null() { None } else { Some(r) });
                }
                AOp::Deref(k, i) => {
                    let n = self.pools.remove(k, i);
                    ffi::Cudd_RecursiveDeref(dd, n);
                    return G3Result::Unit;
                }
                AOp::GarbageCollect => return G3Result::Scalar(ffi::cuddGarbageCollect(dd, 1).to_string()),
                AOp::ReadNodeCount => return G3Result::Scalar(ffi::Cudd_ReadNodeCount(dd).to_string()),
            }
        };
        let k = op.result_kind();
        if node.is_null() {
            return G3Result::Node(k, None);
        }
        // SAFETY: node is a valid result of this manager.
        unsafe { ffi::Cudd_Ref(node) };
        G3Result::Node(k, Some(node))
    }

    /// Value vector of an ADD over the first `nvars` variables.
    pub fn values(&self, f: CNode) -> Vec<String> {
        let dd = self.dd();
        // SAFETY: f belongs to this manager; inputs cover all variables.
        unsafe {
            let size = (ffi::Cudd_ReadSize(dd) as usize).max(self.nvars);
            let mut inputs = vec![0 as c_int; size];
            (0..1usize << self.nvars)
                .map(|a| {
                    for (i, x) in inputs.iter_mut().enumerate().take(self.nvars) {
                        *x = ((a >> i) & 1) as c_int;
                    }
                    fmt_val(Cudd_V(ffi::Cudd_Eval(dd, f, inputs.as_mut_ptr())))
                })
                .collect()
        }
    }

    /// Truth table of a BDD in manager `dd`.
    fn truth(&self, dd: CMgr, f: CNode) -> Vec<bool> {
        // SAFETY: f belongs to dd.
        unsafe {
            let size = (ffi::Cudd_ReadSize(dd) as usize).max(self.nvars);
            let one = ffi::Cudd_ReadOne(dd);
            let mut inputs = vec![0 as c_int; size];
            (0..1usize << self.nvars)
                .map(|a| {
                    for (i, x) in inputs.iter_mut().enumerate().take(self.nvars) {
                        *x = ((a >> i) & 1) as c_int;
                    }
                    ffi::Cudd_Eval(dd, f, inputs.as_mut_ptr()) == one
                })
                .collect()
        }
    }

    fn dd2_counts(&self) -> (u32, u32) {
        // SAFETY: read-only accessors.
        unsafe { (ffi::Cudd_ReadKeys(self.dd2), ffi::Cudd_ReadDead(self.dd2)) }
    }
}

impl Drop for G3C {
    fn drop(&mut self) {
        // SAFETY: the pool nodes belong to the main manager.
        unsafe {
            let dd = self.dd();
            for n in self.pools.add.drain(..).chain(self.pools.add01.drain(..)).chain(self.pools.bdd.drain(..)).chain(self.pools.sink.drain(..)) {
                ffi::Cudd_RecursiveDeref(dd, n);
            }
            ffi::Cudd_Quit(self.dd2);
        }
    }
}

impl G3R {
    pub fn new(nvars: usize) -> G3R {
        let side = RSide::new(nvars as u32);
        let dd2 = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).expect("init");
        G3R { side, dd2, pools: Pools::new(), nvars }
    }

    fn add_vars(&mut self, idx: &[i32]) -> Vec<DdNode> {
        idx.iter()
            .map(|&i| {
                let v = self.side.dd.add_ith_var(i).unwrap();
                self.side.dd.ref_(v);
                v
            })
            .collect()
    }

    fn release(&mut self, nodes: &[DdNode]) {
        for &n in nodes {
            self.side.dd.recursive_deref(n);
        }
    }

    fn with_vars(&mut self, mask: u32, f: impl FnOnce(&mut DdManager, &[DdNode]) -> Option<DdNode>) -> Option<DdNode> {
        let vs = self.add_vars(&mask_vars(mask, self.nvars));
        let r = f(&mut self.side.dd, &vs);
        if let Some(r) = r {
            self.side.dd.ref_(r);
        }
        self.release(&vs);
        if let Some(r) = r {
            self.side.dd.deref(r);
        }
        r
    }

    fn with_cube(&mut self, mask: u32, f: impl FnOnce(&mut DdManager, DdNode) -> Option<DdNode>) -> Option<DdNode> {
        self.with_vars(mask, |dd, vs| {
            let cube = dd.add_compute_cube(vs, None, vs.len() as i32).unwrap();
            dd.ref_(cube);
            let r = f(dd, cube);
            if let Some(r) = r {
                dd.ref_(r);
            }
            dd.recursive_deref(cube);
            if let Some(r) = r {
                dd.deref(r);
            }
            r
        })
    }

    fn scalar_node(&self, r: DdNode) -> String {
        let dd = &self.side.dd;
        if r == cudd::DD_NON_CONSTANT {
            "non-constant".to_string()
        } else if dd.is_constant(r) != 0 {
            format!("const {}", fmt_val(dd.v(r)))
        } else {
            format!("node {:?}", self.values(r))
        }
    }

    pub fn apply(&mut self, op: &AOp) -> G3Result<DdNode> {
        if crate::stress::cfg::skip_debug(&format!("{:?}", op)) {
            return G3Result::Scalar("skipped (stress config)".to_string());
        }
        let nvars = self.nvars;
        let (g, z, b) = {
            let p = &self.pools;
            let g = |i: usize| p.g(i);
            let z = |i: usize| p.z(i);
            let b = |i: usize| p.b(i);
            // Resolve all operand fields up front (pool positions only).
            match *op {
                AOp::Apply(o, x, y) if is_bool_op(o) => ([z(x), z(y), DdNode::default()], [DdNode::default(); 1], [DdNode::default(); 2]),
                AOp::Apply(_, x, y) | AOp::Leq(x, y) | AOp::MatrixMultiply(x, y, _) | AOp::TimesPlus(x, y, _) | AOp::Triangle(x, y, _) => {
                    ([g(x), g(y), DdNode::default()], [DdNode::default(); 1], [DdNode::default(); 2])
                }
                AOp::OuterSum(x, y, w) => ([g(x), g(y), g(w)], [DdNode::default(); 1], [DdNode::default(); 2]),
                AOp::Negate(x)
                | AOp::RoundOff(x)
                | AOp::ScalarInverse(x)
                | AOp::FindMax(x)
                | AOp::FindMin(x)
                | AOp::IthBit(x, _)
                | AOp::Cmpl(x)
                | AOp::Exist(x, _)
                | AOp::Univ(x, _)
                | AOp::BddThreshold(x, _)
                | AOp::BddStrictThreshold(x, _)
                | AOp::BddInterval(x, _, _)
                | AOp::BddIthBit(x, _)
                | AOp::BddPattern(x) => ([g(x), DdNode::default(), DdNode::default()], [DdNode::default(); 1], [DdNode::default(); 2]),
                AOp::Ite(x, y, w) | AOp::IteConstant(x, y, w) => ([g(y), g(w), DdNode::default()], [z(x)], [DdNode::default(); 2]),
                AOp::EvalConst(x, y) => ([g(y), DdNode::default(), DdNode::default()], [z(x)], [DdNode::default(); 2]),
                AOp::OrAbstract(x, _) | AOp::Log(x) => ([DdNode::default(); 3], [z(x)], [DdNode::default(); 2]),
                AOp::BddToAdd(x) | AOp::BddNot(x) | AOp::Transfer(x) => ([DdNode::default(); 3], [DdNode::default(); 1], [b(x), DdNode::default()]),
                AOp::BddAnd(x, y) => ([DdNode::default(); 3], [DdNode::default(); 1], [b(x), b(y)]),
                _ => ([DdNode::default(); 3], [DdNode::default(); 1], [DdNode::default(); 2]),
            }
        };
        let node = match *op {
            AOp::IthVar(i) => self.side.dd.add_ith_var((i % nvars) as i32),
            AOp::Const(k) => self.side.dd.add_const(DOM[k % DOM.len()]),
            AOp::Apply(o, _, _) => self.side.dd.add_apply(o, g[0], g[1]),
            AOp::Log(_) => {
                let dd = &mut self.side.dd;
                let one = dd.read_one();
                let t = dd.add_apply(DdAop::Plus, z[0], one).unwrap();
                dd.ref_(t);
                let r = dd.add_monadic_apply(DdMaop::Log, t);
                if let Some(r) = r {
                    dd.ref_(r);
                }
                dd.recursive_deref(t);
                if let Some(r) = r {
                    dd.deref(r);
                }
                r
            }
            AOp::Negate(_) => self.side.dd.add_negate(g[0]),
            AOp::RoundOff(_) => self.side.dd.add_round_off(g[0], 1),
            AOp::ScalarInverse(_) => {
                let dd = &mut self.side.dd;
                let eps = dd.add_const(0.25).unwrap();
                dd.ref_(eps);
                let r = dd.add_scalar_inverse(g[0], eps);
                if let Some(r) = r {
                    dd.ref_(r);
                }
                dd.recursive_deref(eps);
                if let Some(r) = r {
                    dd.deref(r);
                }
                r
            }
            AOp::FindMax(_) => {
                let r = self.side.dd.add_find_max(g[0]).unwrap();
                return G3Result::Scalar(self.scalar_node(r));
            }
            AOp::FindMin(_) => {
                let r = self.side.dd.add_find_min(g[0]).unwrap();
                return G3Result::Scalar(self.scalar_node(r));
            }
            AOp::IthBit(_, bit) => self.side.dd.add_ith_bit(g[0], bit),
            AOp::Cmpl(_) => self.side.dd.add_cmpl(g[0]),
            AOp::Ite(..) => self.side.dd.add_ite(z[0], g[0], g[1]),
            AOp::IteConstant(..) => {
                let r = self.side.dd.add_ite_constant(z[0], g[0], g[1]);
                return G3Result::Scalar(self.scalar_node(r));
            }
            AOp::EvalConst(..) => {
                let r = self.side.dd.add_eval_const(z[0], g[0]);
                return G3Result::Scalar(self.scalar_node(r));
            }
            AOp::Leq(..) => return G3Result::Scalar(self.side.dd.add_leq(g[0], g[1]).to_string()),
            AOp::Exist(_, m) => self.with_cube(m, |dd, cube| dd.add_exist_abstract(g[0], cube)),
            AOp::Univ(_, m) => self.with_cube(m, |dd, cube| dd.add_univ_abstract(g[0], cube)),
            AOp::OrAbstract(_, m) => self.with_cube(m, |dd, cube| dd.add_or_abstract(z[0], cube)),
            AOp::ComputeCube(m, phase) => {
                let ph: Vec<i32> = mask_vars(m, nvars).iter().map(|&i| ((phase >> i) & 1) as i32).collect();
                self.with_vars(m, |dd, vs| dd.add_compute_cube(vs, Some(&ph), vs.len() as i32))
            }
            AOp::Walsh(n) => {
                let n = n as usize;
                let x = self.add_vars(&(0..n).map(|i| 2 * i as i32).collect::<Vec<_>>());
                let y = self.add_vars(&(0..n).map(|i| 2 * i as i32 + 1).collect::<Vec<_>>());
                let r = self.side.dd.add_walsh(&x, &y, n as i32);
                if let Some(r) = r {
                    self.side.dd.ref_(r);
                }
                self.release(&x);
                self.release(&y);
                if let Some(r) = r {
                    self.side.dd.deref(r);
                }
                r
            }
            AOp::Residue(n, m, o, t) => self.side.dd.add_residue(n, m, o, t),
            AOp::MatrixMultiply(_, _, m) => self.with_vars(m, |dd, zs| dd.add_matrix_multiply(g[0], g[1], zs, zs.len() as i32)),
            AOp::TimesPlus(_, _, m) => self.with_vars(m, |dd, zs| dd.add_times_plus(g[0], g[1], zs, zs.len() as i32)),
            AOp::Triangle(_, _, m) => self.with_vars(m, |dd, zs| dd.add_triangle(g[0], g[1], zs, zs.len() as i32)),
            AOp::OuterSum(..) => self.side.dd.add_outer_sum(g[0], g[1], g[2]),
            AOp::BddThreshold(_, k) => self.side.dd.add_bdd_threshold(g[0], DOM[k % DOM.len()]),
            AOp::BddStrictThreshold(_, k) => self.side.dd.add_bdd_strict_threshold(g[0], DOM[k % DOM.len()]),
            AOp::BddInterval(_, l, u) => self.side.dd.add_bdd_interval(g[0], DOM[l % DOM.len()], DOM[u % DOM.len()]),
            AOp::BddIthBit(_, bit) => self.side.dd.add_bdd_ith_bit(g[0], bit),
            AOp::BddPattern(_) => self.side.dd.add_bdd_pattern(g[0]),
            AOp::BddToAdd(_) => self.side.dd.bdd_to_add(b[0]),
            AOp::BddAnd(..) => self.side.dd.bdd_and(b[0], b[1]),
            AOp::BddNot(_) => Some(b[0].not()),
            AOp::Transfer(_) => {
                let r = self.side.dd.bdd_transfer(&mut self.dd2, b[0]);
                if let Some(r) = r {
                    self.dd2.ref_(r);
                }
                return G3Result::Transferred(r);
            }
            AOp::Deref(k, i) => {
                let n = self.pools.remove(k, i);
                self.side.dd.recursive_deref(n);
                return G3Result::Unit;
            }
            AOp::GarbageCollect => return G3Result::Scalar(self.side.dd.garbage_collect().to_string()),
            AOp::ReadNodeCount => return G3Result::Scalar(self.side.dd.read_node_count().to_string()),
        };
        let k = op.result_kind();
        match node {
            None => G3Result::Node(k, None),
            Some(n) => {
                self.side.dd.ref_(n);
                G3Result::Node(k, Some(n))
            }
        }
    }

    pub fn values(&self, f: DdNode) -> Vec<String> {
        let dd = &self.side.dd;
        let size = (dd.read_size() as usize).max(self.nvars);
        let mut inputs = vec![0i32; size];
        (0..1usize << self.nvars)
            .map(|a| {
                for (i, x) in inputs.iter_mut().enumerate().take(self.nvars) {
                    *x = ((a >> i) & 1) as i32;
                }
                fmt_val(dd.v(dd.eval(f, &inputs)))
            })
            .collect()
    }

    fn truth(&self, dd: &DdManager, f: DdNode) -> Vec<bool> {
        let size = (dd.read_size() as usize).max(self.nvars);
        let one = dd.read_one();
        let mut inputs = vec![0i32; size];
        (0..1usize << self.nvars)
            .map(|a| {
                for (i, x) in inputs.iter_mut().enumerate().take(self.nvars) {
                    *x = ((a >> i) & 1) as i32;
                }
                dd.eval(f, &inputs) == one
            })
            .collect()
    }

    fn dd2_counts(&self) -> (u32, u32) {
        (self.dd2.read_keys(), self.dd2.read_dead())
    }
}

impl Drop for G3R {
    fn drop(&mut self) {
        let nodes: Vec<DdNode> =
            self.pools.add.drain(..).chain(self.pools.add01.drain(..)).chain(self.pools.bdd.drain(..)).chain(self.pools.sink.drain(..)).collect();
        for n in nodes {
            self.side.dd.recursive_deref(n);
        }
    }
}

/// Generates the next operation.
///
/// `mm_mask` is the set of summation variables used by every
/// `Cudd_addMatrixMultiply` of the run: the computed-table key of
/// `addMMRecur` is (A, B) only, without the summation variables, so in C
/// (and faithfully in Rust) calls with different variable sets can be served
/// results computed for another set, depending on the cache contents (which
/// legitimately differ between C and Rust, as node addresses differ).
///
/// With `exact`, the cache-sensitive operations (see [`is_cache_sensitive`])
/// are replaced by `Cudd_addApply`.
pub fn gen_op(rng: &mut Rng, pools: &Pools<DdNode>, nvars: usize, mm_mask: u32, exact: bool) -> AOp {
    let op = gen_op_any(rng, pools, nvars, mm_mask);
    if exact && is_cache_sensitive(&op) {
        let (a, b) = (rng.below(1 << 16), rng.below(1 << 16));
        return AOp::Apply(DdAop::ALL[rng.below(DdAop::ALL.len())], a, b);
    }
    op
}

/// Operations whose effect on the unique table (not their result) depends on
/// the computed-table contents: on a cache miss they recompute a result and
/// create intermediate nodes that die (e.g. `res1` in
/// `cuddAddExistAbstractRecur`, the scaling products of `addMMRecur`, the
/// uncomplemented node of `ddBddToAddRecur`), on a hit they do not. Cache
/// hits legitimately differ between C and Rust (the hash of a node is its
/// address in C and its arena index in Rust), so after such an operation the
/// numbers of keys and dead nodes, and from then on the garbage-collection
/// schedule, may differ; the number of live nodes (keys - dead) may not.
pub fn is_cache_sensitive(op: &AOp) -> bool {
    matches!(
        op,
        AOp::Exist(..)
            | AOp::Univ(..)
            | AOp::OrAbstract(..)
            | AOp::MatrixMultiply(..)
            | AOp::TimesPlus(..)
            | AOp::Triangle(..)
            | AOp::OuterSum(..)
            | AOp::BddToAdd(..)
    )
}

fn gen_op_any(rng: &mut Rng, pools: &Pools<DdNode>, nvars: usize, mm_mask: u32) -> AOp {
    let a = rng.below(1 << 16);
    let b = rng.below(1 << 16);
    let c = rng.below(1 << 16);
    let mask = (rng.next_u64() as u32) & ((1u32 << nvars) - 1);
    let total = pools.add.len() + pools.add01.len() + pools.bdd.len() + pools.sink.len();
    let deref_bias = if total > 60 { 25 } else { 0 };
    let roll = rng.below(100 + deref_bias);
    match roll {
        0..=2 => AOp::IthVar(a),
        3..=5 => AOp::Const(a),
        6..=29 => AOp::Apply(DdAop::ALL[rng.below(DdAop::ALL.len())], a, b),
        30 => AOp::Log(a),
        31..=32 => AOp::Negate(a),
        33 => AOp::RoundOff(a),
        34 => AOp::ScalarInverse(a),
        35 => AOp::FindMax(a),
        36 => AOp::FindMin(a),
        37..=38 => AOp::IthBit(a, rng.below(4) as i32),
        39..=40 => AOp::Cmpl(a),
        41..=44 => AOp::Ite(a, b, c),
        45 => AOp::IteConstant(a, b, c),
        46 => AOp::EvalConst(a, b),
        47 => AOp::Leq(a, b),
        48..=49 => AOp::Exist(a, mask),
        50 => AOp::Univ(a, mask),
        51 => AOp::OrAbstract(a, mask),
        52 => AOp::ComputeCube(mask, rng.next_u64() as u32),
        53 => AOp::Walsh(1 + rng.below(nvars / 2) as i32),
        54 => {
            let n = 1 + rng.below(nvars - 1) as i32;
            let top = rng.below(nvars - n as usize + 1) as i32;
            AOp::Residue(n, 2 + rng.below(4) as i32, rng.below(4) as i32, top)
        }
        55..=56 => AOp::MatrixMultiply(a, b, mm_mask),
        57 => AOp::TimesPlus(a, b, mask),
        58 => AOp::Triangle(a, b, mask),
        59 => AOp::OuterSum(a, b, c),
        60..=61 => AOp::BddThreshold(a, b),
        62 => AOp::BddStrictThreshold(a, b),
        63 => AOp::BddInterval(a, b, c),
        64 => AOp::BddIthBit(a, rng.below(4) as i32),
        65..=66 => AOp::BddPattern(a),
        67..=68 => AOp::BddToAdd(a),
        69..=71 => AOp::BddAnd(a, b),
        72 => AOp::BddNot(a),
        73 => AOp::Transfer(a),
        74..=75 => AOp::GarbageCollect,
        76 => AOp::ReadNodeCount,
        _ => {
            /* Dereference from a pool that keeps at least 2 entries. */
            let kinds = [Kind::Add, Kind::Add01, Kind::Bdd, Kind::Sink];
            let k = kinds[rng.below(4)];
            let len = match k {
                Kind::Add => pools.add.len(),
                Kind::Add01 => pools.add01.len(),
                Kind::Bdd => pools.bdd.len(),
                Kind::Sink => if pools.sink.is_empty() { 0 } else { 3 },
            };
            if len > 2 {
                AOp::Deref(k, a)
            } else {
                AOp::Const(a)
            }
        }
    }
}

/// Parameters of a G3 run.
#[derive(Clone, Debug)]
pub struct G3Config {
    pub seed: u64,
    pub steps: usize,
    pub nvars: usize,
    pub check_every: usize,
    pub verbose: bool,
    /// Exclude the cache-sensitive operations and compare all counters
    /// exactly (`true`), or include them and compare the counters that do
    /// not depend on the cache: live nodes (keys - dead), number of
    /// variables and order (`false`).
    pub exact: bool,
}

/// Summary of a G3 run.
#[derive(Clone, Debug, Default)]
pub struct G3Stats {
    pub steps: usize,
    pub node_results: usize,
    pub null_results: usize,
    /// Steps (non-exact runs) after which keys/dead differed.
    pub counter_divergences: usize,
    pub final_counters: Option<Counters>,
}

/// Runs one G3 lockstep sequence; returns the first mismatch, if any.
pub fn run_g3(cfg: &G3Config) -> Result<G3Stats, Mismatch> {
    let mut rng = Rng::new(cfg.seed ^ 0x6733_6733);
    let mut c = G3C::new(cfg.nvars);
    let mut r = G3R::new(cfg.nvars);
    let mut stats = G3Stats::default();
    let mut diverged_at: Option<usize> = None;
    let mm_mask = (rng.next_u64() as u32) & ((1u32 << cfg.nvars) - 1);
    let fail = |step: usize, what: String| Mismatch { seed: cfg.seed, step, op: crate::Op::GarbageCollect, what };

    /* Initial pools: ADD projection functions, BDD variables, constants. */
    let mut init: Vec<AOp> = (0..cfg.nvars).map(AOp::IthVar).collect();
    init.extend((0..3).map(AOp::Const));
    for op in init {
        if let (G3Result::Node(k, Some(cn)), G3Result::Node(_, Some(rn))) = (c.apply(&op), r.apply(&op)) {
            c.pools.push(k, cn);
            r.pools.push(k, rn);
        }
    }
    for i in 0..cfg.nvars {
        // SAFETY: plain C calls on the C manager.
        let cv = unsafe {
            let v = ffi::Cudd_bddIthVar(c.dd(), i as c_int);
            ffi::Cudd_Ref(v);
            v
        };
        c.pools.bdd.push(cv);
        let rv = r.side.dd.bdd_ith_var(i as i32).unwrap();
        r.side.dd.ref_(rv);
        r.pools.bdd.push(rv);
    }

    for step in 1..=cfg.steps {
        let op = gen_op(&mut rng, &r.pools, cfg.nvars, mm_mask, cfg.exact);
        if cfg.verbose {
            eprintln!("step {} {:?}", step, op);
        }
        let what = |s: String| format!("{:?}: {}", op, s);
        let co = c.apply(&op);
        let ro = r.apply(&op);
        match (co, ro) {
            (G3Result::Node(k, cn), G3Result::Node(_, rn)) => match (cn, rn) {
                (None, None) => stats.null_results += 1,
                (Some(cn), Some(rn)) => {
                    stats.node_results += 1;
                    let mut kind = k;
                    if k == Kind::Bdd {
                        if c.truth(c.dd(), cn) != r.truth(&r.side.dd, rn) {
                            return Err(fail(step, what("BDD truth tables differ".into())));
                        }
                    } else {
                        let (cv, rv) = (c.values(cn), r.values(rn));
                        if cv != rv {
                            return Err(fail(step, what(format!("ADD values differ:\n  C    {:?}\n  Rust {:?}", cv, rv))));
                        }
                        /* Pool policy (same on both sides, decided from the
                        ** equal value vectors): ADDs with infinite values
                        ** are never reused as operands. With finite operands
                        ** no operation creates a NaN leaf, whose creation
                        ** count would depend on the cache contents (a NaN
                        ** never matches an existing constant in
                        ** cuddUniqueConst, and cache hits differ between C
                        ** and Rust because node addresses differ). */
                        if rv.iter().any(|v| v.contains("inf") || v == "nan") {
                            kind = Kind::Sink;
                        }
                    }
                    c.pools.push(kind, cn);
                    r.pools.push(kind, rn);
                    let cs = c.side.dag_size(cn);
                    let rs = r.side.dd.dag_size(rn);
                    if cs != rs {
                        return Err(fail(step, what(format!("DagSize C {} Rust {}", cs, rs))));
                    }
                }
                (cn, rn) => {
                    return Err(fail(step, what(format!("NULL mismatch: C {:?} Rust {:?}", cn.is_some(), rn.is_some()))))
                }
            },
            (G3Result::Scalar(cs), G3Result::Scalar(rs)) => {
                /* The number of nodes freed by a garbage collection is the
                ** number of dead nodes, which may legitimately differ once
                ** a cache-sensitive operation made it diverge (live runs). */
                let gc_after_divergence = op == AOp::GarbageCollect && stats.counter_divergences > 0;
                if cs != rs && !gc_after_divergence {
                    return Err(fail(step, what(format!("result C {} Rust {}", cs, rs))));
                }
            }
            (G3Result::Transferred(cn), G3Result::Transferred(rn)) => match (cn, rn) {
                (Some(cn), Some(rn)) => {
                    if c.truth(c.dd2, cn) != r.truth(&r.dd2, rn) {
                        return Err(fail(step, what("transferred truth tables differ".into())));
                    }
                    // SAFETY: cn belongs to dd2.
                    let cs = unsafe { ffi::Cudd_DagSize(cn) };
                    let rs = r.dd2.dag_size(rn);
                    if cs != rs {
                        return Err(fail(step, what(format!("transfer DagSize C {} Rust {}", cs, rs))));
                    }
                    // SAFETY: cn is referenced in dd2.
                    unsafe { ffi::Cudd_RecursiveDeref(c.dd2, cn) };
                    r.dd2.recursive_deref(rn);
                    if c.dd2_counts() != r.dd2_counts() {
                        return Err(fail(
                            step,
                            what(format!("dd2 counters C {:?} Rust {:?}", c.dd2_counts(), r.dd2_counts())),
                        ));
                    }
                }
                (None, None) => {}
                _ => return Err(fail(step, what("transfer NULL mismatch".into()))),
            },
            (G3Result::Unit, G3Result::Unit) => {}
            (co, ro) => return Err(fail(step, what(format!("result kinds differ: {:?} / {:?}", co, ro)))),
        }
        let cc = c.side.counters();
        let rc = r.side.counters();
        if cfg.exact {
            if cc != rc {
                return Err(fail(step, what(format!("counters differ:\n  C    {:?}\n  Rust {:?}", cc, rc))));
            }
        } else {
            /* The shared soft rule (crate::check_counters_soft): keys/dead may
             * differ only after the cache statistics differ, with equal
             * Cudd_CheckZeroRef, size and order and clean DebugChecks. */
            if cc != rc {
                if let Err(e) = crate::check_counters_soft(&c.side, &mut r.side, step, &mut diverged_at) {
                    return Err(fail(step, what(e)));
                }
                stats.counter_divergences += 1;
            }
        }
        if (cfg.check_every != 0 && step % cfg.check_every == 0) || step == cfg.steps {
            let cd = c.side.debug_check();
            let rd = r.side.debug_check();
            if cd != 0 || rd != 0 {
                return Err(fail(step, what(format!("DebugCheck C {} Rust {}", cd, rd))));
            }
        }
        stats.steps = step;
    }
    stats.final_counters = Some(r.side.counters());
    Ok(stats)
}
