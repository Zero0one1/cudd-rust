//! V-audit2: lockstep tests of the algorithm files (cuddClip, cuddLiteral,
//! cuddCof, cuddCompose var map, cuddEssent, cuddSat, cuddBddCorr, the
//! Limit variants of cuddBddIte, cuddAddFind, cuddBridge, cuddAddNeg,
//! cuddMatMult outer sum, cuddAddIte constant functions, every `DdAop`)
//! against the C library, for the operations `fault_injection.rs` does not
//! cover.
//!
//! * `audit2_shared_cache_sequence`: every operation runs repeatedly on one
//!   manager with overlapping operands, so a computed-table tag mixed up
//!   between two functions (or between two directions / parameters of one
//!   function) would return a wrong cached result. Results (DAG size and the
//!   value on every assignment), scalars, error codes and the counters are
//!   compared after each step (counters under the shared soft rule: they
//!   may drift only once the cache statistics differ).
//! * `audit2_out_of_nodes_at_every_allocation`: fault injection as in
//!   `fault_injection.rs` (free list cut after `keep` nodes and
//!   `Cudd_SetMaxLive(dd, 0)`, `difftest/csrc/fault_shim.c`): each
//!   node-producing operation fails at every allocation until it succeeds;
//!   outcome, error code, keys/dead, and after the release CheckZeroRef,
//!   DebugCheck and CheckKeys must agree with C.
//!
//! `CUDD_DIFFTEST_SALT` / `CUDD_DIFFTEST_SCALE` change and multiply the
//! seeds.

#![allow(non_snake_case)]

use cudd::{CuddErrorType, DdAop, DdManager, DdMaop, DdNode};
use difftest::ffi::{self, DdManager as CMgr, DdNode as CNode};
use difftest::Rng;
use std::os::raw::{c_double, c_int, c_uint, c_void};

type CAop = unsafe extern "C" fn(*mut CMgr, *mut *mut CNode, *mut *mut CNode) -> *mut CNode;
type CMaop = unsafe extern "C" fn(*mut CMgr, *mut CNode) -> *mut CNode;

extern "C" {
    fn fault_free_list_len(dd: *const CMgr) -> usize;
    fn fault_truncate_free_list(dd: *mut CMgr, keep: usize) -> usize;
    fn free(p: *mut c_void);

    fn Cudd_SetMaxLive(dd: *mut CMgr, m: c_uint);
    fn Cudd_ReadMaxLive(dd: *mut CMgr) -> c_uint;
    fn Cudd_ClearErrorCode(dd: *mut CMgr);
    fn Cudd_CheckKeys(dd: *mut CMgr) -> c_int;
    fn Cudd_V(n: *mut CNode) -> c_double;
    fn Cudd_addConst(dd: *mut CMgr, c: c_double) -> *mut CNode;
    fn Cudd_addIthVar(dd: *mut CMgr, i: c_int) -> *mut CNode;
    fn Cudd_addIte(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, h: *mut CNode) -> *mut CNode;
    fn Cudd_BddToAdd(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;

    fn Cudd_bddClippingAnd(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, d: c_int, dir: c_int) -> *mut CNode;
    fn Cudd_bddClippingAndAbstract(
        dd: *mut CMgr,
        f: *mut CNode,
        g: *mut CNode,
        c: *mut CNode,
        d: c_int,
        dir: c_int,
    ) -> *mut CNode;
    fn Cudd_bddLiteralSetIntersection(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_Cofactor(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_SetVarMap(dd: *mut CMgr, x: *mut *mut CNode, y: *mut *mut CNode, n: c_int) -> c_int;
    fn Cudd_bddVarMap(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_FindEssential(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_Decreasing(dd: *mut CMgr, f: *mut CNode, i: c_int) -> *mut CNode;
    fn Cudd_Increasing(dd: *mut CMgr, f: *mut CNode, i: c_int) -> *mut CNode;
    fn Cudd_EquivDC(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, d: *mut CNode) -> c_int;
    fn Cudd_bddLeqUnless(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, d: *mut CNode) -> c_int;
    fn Cudd_bddExistAbstract(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddAndAbstract(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddMakePrime(dd: *mut CMgr, cube: *mut CNode, f: *mut CNode) -> *mut CNode;
    fn Cudd_bddMaximallyExpand(dd: *mut CMgr, lb: *mut CNode, ub: *mut CNode, f: *mut CNode) -> *mut CNode;
    fn Cudd_bddLargestPrimeUnate(dd: *mut CMgr, f: *mut CNode, phase: *mut CNode) -> *mut CNode;
    fn Cudd_ShortestPath(
        dd: *mut CMgr,
        f: *mut CNode,
        w: *mut c_int,
        s: *mut c_int,
        l: *mut c_int,
    ) -> *mut CNode;
    fn Cudd_LargestCube(dd: *mut CMgr, f: *mut CNode, l: *mut c_int) -> *mut CNode;
    fn Cudd_ShortestLength(dd: *mut CMgr, f: *mut CNode, w: *mut c_int) -> c_int;
    fn Cudd_bddIteLimit(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, h: *mut CNode, l: c_uint) -> *mut CNode;
    fn Cudd_bddAndLimit(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, l: c_uint) -> *mut CNode;
    fn Cudd_bddOrLimit(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, l: c_uint) -> *mut CNode;
    fn Cudd_bddXnorLimit(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, l: c_uint) -> *mut CNode;
    fn Cudd_bddIntersect(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_bddVarIsDependent(dd: *mut CMgr, f: *mut CNode, v: *mut CNode) -> c_int;
    fn Cudd_bddCorrelation(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> c_double;
    fn Cudd_bddCorrelationWeights(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, p: *mut c_double) -> c_double;
    fn Cudd_bddIsVarEssential(dd: *mut CMgr, f: *mut CNode, id: c_int, ph: c_int) -> c_int;
    fn Cudd_VarsAreSymmetric(dd: *mut CMgr, f: *mut CNode, i: c_int, j: c_int) -> c_int;
    fn Cudd_CofMinterm(dd: *mut CMgr, f: *mut CNode) -> *mut c_double;
    fn Cudd_bddIteConstant(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, h: *mut CNode) -> *mut CNode;

    fn Cudd_addIthBit(dd: *mut CMgr, f: *mut CNode, b: c_int) -> *mut CNode;
    fn Cudd_addBddInterval(dd: *mut CMgr, f: *mut CNode, l: c_double, u: c_double) -> *mut CNode;
    fn Cudd_addBddIthBit(dd: *mut CMgr, f: *mut CNode, b: c_int) -> *mut CNode;
    fn Cudd_addBddThreshold(dd: *mut CMgr, f: *mut CNode, v: c_double) -> *mut CNode;
    fn Cudd_addBddStrictThreshold(dd: *mut CMgr, f: *mut CNode, v: c_double) -> *mut CNode;
    fn Cudd_addRoundOff(dd: *mut CMgr, f: *mut CNode, n: c_int) -> *mut CNode;
    fn Cudd_addOuterSum(dd: *mut CMgr, m: *mut CNode, r: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_addLeq(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> c_int;
    fn Cudd_addIteConstant(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, h: *mut CNode) -> *mut CNode;
    fn Cudd_addEvalConst(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_addFindMax(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_addFindMin(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_addApply(dd: *mut CMgr, op: CAop, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_addMonadicApply(dd: *mut CMgr, op: CMaop, f: *mut CNode) -> *mut CNode;
    fn Cudd_addLog(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_addScalarInverse(dd: *mut CMgr, f: *mut CNode, e: *mut CNode) -> *mut CNode;
    fn Cudd_EqualSupNorm(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, t: c_double, pr: c_int) -> c_int;

    fn Cudd_addPlus(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addTimes(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addThreshold(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addSetNZ(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addDivide(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addMinus(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addMinimum(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addMaximum(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addOneZeroMaximum(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addDiff(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addAgreement(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addOr(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addNand(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addNor(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addXor(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addXnor(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;

    fn Cudd_SubsetCompress(dd: *mut CMgr, f: *mut CNode, nvars: c_int, t: c_int) -> *mut CNode;
    fn Cudd_SupersetCompress(dd: *mut CMgr, f: *mut CNode, nvars: c_int, t: c_int) -> *mut CNode;
    fn Cudd_addNonSimCompose(dd: *mut CMgr, f: *mut CNode, v: *mut *mut CNode) -> *mut CNode;
    fn Cudd_bddAdjPermuteX(dd: *mut CMgr, f: *mut CNode, x: *mut *mut CNode, n: c_int) -> *mut CNode;
    fn Cudd_bddConstrainDecomp(dd: *mut CMgr, f: *mut CNode) -> *mut *mut CNode;
}

/// Number of variables.
const N: usize = 7;

const AOPS: [DdAop; 16] = [
    DdAop::Plus,
    DdAop::Times,
    DdAop::Threshold,
    DdAop::SetNZ,
    DdAop::Divide,
    DdAop::Minus,
    DdAop::Minimum,
    DdAop::Maximum,
    DdAop::OneZeroMaximum,
    DdAop::Diff,
    DdAop::Agreement,
    DdAop::Or,
    DdAop::Nand,
    DdAop::Nor,
    DdAop::Xor,
    DdAop::Xnor,
];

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

/* ------------------------------------------------------------------------ */
/* Operands                                                                 */
/* ------------------------------------------------------------------------ */

/// Pool layout (same on both sides).
mod ix {
    // Positions 0..N: the N BDD variables.
    pub const B: usize = super::N; // 4 random BDDs
    pub const CUBE1: usize = B + 4;
    pub const CUBE2: usize = B + 5;
    /// A positive unate function (OR of products of positive literals).
    pub const MONO: usize = B + 6;
    /// The cube of all positive literals (phase BDD for LargestPrimeUnate).
    pub const POS: usize = B + 7;
    pub const A: usize = B + 8; // 4 random ADDs
    /// 0-1 ADDs of B[0], B[1].
    pub const AB: usize = A + 4;
    /// Constant ADD 0.25 (epsilon of ScalarInverse).
    pub const EPS: usize = AB + 2;
    /// Positive cube of the variables of CUBE1 (quantified variables).
    pub const QCUBE: usize = EPS + 1;
    /// A[1] + 1: an ADD without zero leaves (ScalarInverse succeeds).
    pub const ANZ: usize = QCUBE + 1;
    /// The N ADD projection functions.
    pub const AV: usize = ANZ + 1;
    pub const LEN: usize = AV + super::N;
}

/// Random operands, as truth/value tables over N variables.
struct Recipe {
    bdds: Vec<Vec<bool>>,
    cube1: Vec<(usize, bool)>,
    cube2: Vec<(usize, bool)>,
    mono: Vec<Vec<usize>>,
    adds: Vec<Vec<f64>>,
}

const VALUES: [f64; 8] = [0.0, 1.0, 2.0, 3.0, -1.0, 0.5, 1.25, 7.0];

fn recipe(seed: u64) -> Recipe {
    let mut rng = Rng::new(seed);
    let bdds = (0..4)
        .map(|k| {
            let density = [2, 3, 4, 6][k];
            (0..1usize << N).map(|_| rng.below(density) == 0).collect()
        })
        .collect();
    let cube = |rng: &mut Rng| -> Vec<(usize, bool)> {
        let mut c = Vec::new();
        for i in 0..N {
            if rng.below(2) == 0 {
                c.push((i, rng.below(2) == 0));
            }
        }
        c
    };
    let cube1 = cube(&mut rng);
    let cube2 = cube(&mut rng);
    let mono = (0..3)
        .map(|_| (0..N).filter(|_| rng.below(3) == 0).collect::<Vec<usize>>())
        .filter(|t| !t.is_empty())
        .collect();
    let adds = (0..4)
        .map(|k| {
            let spread = [2, 3, 5, 8][k];
            (0..1usize << N).map(|_| VALUES[rng.below(spread)]).collect()
        })
        .collect();
    Recipe { bdds, cube1, cube2, mono, adds }
}

/* ------------------------------------------------------------------------ */
/* Operations                                                               */
/* ------------------------------------------------------------------------ */

/// Operations; fields are pool indices or parameters.
#[derive(Clone, Copy, Debug)]
enum Op {
    ClipAnd(usize, usize, i32, i32),
    ClipAndAbs(usize, usize, i32, i32),
    LitSet(usize, usize),
    Cofactor(usize, usize),
    VarMap(usize),
    Essential(usize),
    Decreasing(usize, i32),
    Increasing(usize, i32),
    EquivDC(usize, usize, usize),
    LeqUnless(usize, usize, usize),
    /// Cudd_bddMakePrime(LargestCube(f), f).
    MakePrime(usize),
    /// Cudd_bddMaximallyExpand(lb, ub, f) with lb = LargestCube(f & g) and
    /// the cube ub = lb with the variables of QCUBE abstracted.
    MaxExpand(usize, usize),
    PrimeUnate,
    ShortestPath(usize),
    LargestCube(usize),
    ShortestLength(usize),
    IteLimit(usize, usize, usize, u32),
    AndLimit(usize, usize, u32),
    OrLimit(usize, usize, u32),
    XnorLimit(usize, usize, u32),
    Intersect(usize, usize),
    VarIsDep(usize, usize),
    Correlation(usize, usize),
    CorrWeights(usize, usize),
    IsVarEssential(usize, i32, i32),
    VarsSymm(usize, i32, i32),
    CofMinterm(usize),
    BddIteConst(usize, usize, usize),
    AIthBit(usize, i32),
    AInterval(usize, f64, f64),
    ABddIthBit(usize, i32),
    AThreshold(usize, f64),
    AStrict(usize, f64),
    ARound(usize, i32),
    AOuterSum(usize, usize, usize),
    ALeq(usize, usize),
    AIteConst(usize, usize, usize),
    AEvalConst(usize, usize),
    AFindMax(usize),
    AFindMin(usize),
    AApply(DdAop, usize, usize),
    ALog(usize),
    AScalarInv(usize),
    AEqualSupNorm(usize, usize, f64),
    SubsetCompress(usize, i32),
    SupersetCompress(usize, i32),
    /// Cudd_addNonSimCompose(f, vector) with vector[i] = ADD variable nonsim_image(i).
    NonSimCompose(usize),
    /// Cudd_bddAdjPermuteX(f, vars[0..6], 6).
    AdjPermuteX(usize),
    /// Cudd_addSwapVariables(f, vars[0..3], vars[3..6], 3).
    AddSwap(usize),
    /// Cudd_bddConstrainDecomp(f): N BDDs, described and released inside.
    ConstrainDecomp(usize),
}

/// Whether the node result of `op` is an ADD (compared by leaf values).
/// Clipping results depend on the computed-table contents (entries computed
/// at any depth are reused; documented under Deviations/G1b), hence on node
/// addresses, in C even from run to run. These ops are compared through
/// `clip_check` (NULL status and the approximation bound), not strictly.
fn is_clip(op: &Op) -> bool {
    matches!(op, Op::ClipAnd(..) | Op::ClipAndAbs(..))
}

fn add_result(op: &Op) -> bool {
    use Op::*;
    matches!(
        op,
        AIthBit(..)
            | ARound(..)
            | AOuterSum(..)
            | AFindMax(_)
            | AFindMin(_)
            | AApply(..)
            | ALog(_)
            | AScalarInv(_)
            | NonSimCompose(_)
            | AddSwap(_)
    )
}

/// Result of one operation on one side.
enum Res<N> {
    /// A referenced node (or NULL).
    Node(Option<N>, String),
    Scalar(String),
}

fn cnot(p: *mut CNode) -> *mut CNode {
    (p as usize ^ 1) as *mut CNode
}

fn fmt_f(x: f64) -> String {
    format!("{:?}/{:x}", x, x.to_bits())
}

/* ---- C side ---- */

struct CS {
    dd: *mut CMgr,
    p: Vec<*mut CNode>,
}

impl Drop for CS {
    fn drop(&mut self) {
        // SAFETY: created by Cudd_Init, freed once.
        unsafe { ffi::Cudd_Quit(self.dd) }
    }
}

impl CS {
    fn new(r: &Recipe) -> CS {
        // SAFETY: plain C calls on a fresh manager; every kept node is
        // referenced.
        unsafe {
            let dd = ffi::Cudd_Init(N as c_uint, 0, 256, 1 << 17, 0);
            let mut s = CS { dd, p: Vec::new() };
            for i in 0..N {
                let v = ffi::Cudd_bddIthVar(dd, i as c_int);
                ffi::Cudd_Ref(v);
                s.p.push(v);
            }
            for t in &r.bdds {
                let f = s.build(t, 0);
                s.p.push(f);
            }
            for c in [&r.cube1, &r.cube2] {
                let f = s.cube(c);
                s.p.push(f);
            }
            let mut m = cnot(ffi::Cudd_ReadOne(dd));
            ffi::Cudd_Ref(m);
            for t in &r.mono {
                let c = s.cube(&t.iter().map(|&i| (i, true)).collect::<Vec<_>>());
                let o = ffi::Cudd_bddOr(dd, m, c);
                ffi::Cudd_Ref(o);
                ffi::Cudd_RecursiveDeref(dd, m);
                ffi::Cudd_RecursiveDeref(dd, c);
                m = o;
            }
            s.p.push(m);
            let pos = s.cube(&(0..N).map(|i| (i, true)).collect::<Vec<_>>());
            s.p.push(pos);
            for t in &r.adds {
                let f = s.build_add(t, 0);
                s.p.push(f);
            }
            for k in 0..2 {
                let f = Cudd_BddToAdd(dd, s.p[ix::B + k]);
                ffi::Cudd_Ref(f);
                s.p.push(f);
            }
            let e = Cudd_addConst(dd, 0.25);
            ffi::Cudd_Ref(e);
            s.p.push(e);
            let q = s.cube(&r.cube1.iter().map(|&(i, _)| (i, true)).collect::<Vec<_>>());
            s.p.push(q);
            let nz = Cudd_addApply(dd, Cudd_addPlus, s.p[ix::A + 1], ffi::Cudd_ReadOne(dd));
            ffi::Cudd_Ref(nz);
            s.p.push(nz);
            for i in 0..N {
                let v = Cudd_addIthVar(dd, i as c_int);
                ffi::Cudd_Ref(v);
                s.p.push(v);
            }
            assert_eq!(s.p.len(), ix::LEN);
            let mut x: Vec<*mut CNode> = (0..3).map(|i| s.p[i]).collect();
            let mut y: Vec<*mut CNode> = (3..6).map(|i| s.p[i]).collect();
            assert_eq!(Cudd_SetVarMap(dd, x.as_mut_ptr(), y.as_mut_ptr(), 3), 1);
            s
        }
    }

    /// BDD of a truth table (bit i of the row index = variable i), built
    /// with ITE from the last variable up.
    unsafe fn build(&mut self, t: &[bool], i: usize) -> *mut CNode {
        let dd = self.dd;
        if i == N {
            let one = ffi::Cudd_ReadOne(dd);
            let f = if t[0] { one } else { cnot(one) };
            ffi::Cudd_Ref(f);
            return f;
        }
        let lo: Vec<bool> = (0..t.len() / 2).map(|k| t[2 * k]).collect();
        let hi: Vec<bool> = (0..t.len() / 2).map(|k| t[2 * k + 1]).collect();
        let h = self.build(&hi, i + 1);
        let l = self.build(&lo, i + 1);
        let f = ffi::Cudd_bddIte(dd, self.p[i], h, l);
        ffi::Cudd_Ref(f);
        ffi::Cudd_RecursiveDeref(dd, h);
        ffi::Cudd_RecursiveDeref(dd, l);
        f
    }

    unsafe fn build_add(&mut self, t: &[f64], i: usize) -> *mut CNode {
        let dd = self.dd;
        if i == N {
            let f = Cudd_addConst(dd, t[0]);
            ffi::Cudd_Ref(f);
            return f;
        }
        let lo: Vec<f64> = (0..t.len() / 2).map(|k| t[2 * k]).collect();
        let hi: Vec<f64> = (0..t.len() / 2).map(|k| t[2 * k + 1]).collect();
        let h = self.build_add(&hi, i + 1);
        let l = self.build_add(&lo, i + 1);
        let v = Cudd_addIthVar(dd, i as c_int);
        ffi::Cudd_Ref(v);
        let f = Cudd_addIte(dd, v, h, l);
        ffi::Cudd_Ref(f);
        for n in [h, l, v] {
            ffi::Cudd_RecursiveDeref(dd, n);
        }
        f
    }

    unsafe fn cube(&mut self, lits: &[(usize, bool)]) -> *mut CNode {
        let dd = self.dd;
        let mut c = ffi::Cudd_ReadOne(dd);
        ffi::Cudd_Ref(c);
        for &(i, ph) in lits.iter().rev() {
            let l = if ph { self.p[i] } else { cnot(self.p[i]) };
            let n = ffi::Cudd_bddAnd(dd, l, c);
            ffi::Cudd_Ref(n);
            ffi::Cudd_RecursiveDeref(dd, c);
            c = n;
        }
        c
    }

    /// Node result: references it and describes it.
    unsafe fn node(&mut self, n: *mut CNode, extra: String) -> Res<*mut CNode> {
        if n.is_null() {
            return Res::Node(None, extra);
        }
        ffi::Cudd_Ref(n);
        Res::Node(Some(n), extra)
    }

    unsafe fn run(&mut self, op: &Op) -> Res<*mut CNode> {
        use Op::*;
        let dd = self.dd;
        let p = self.p.clone();
        let n = |x: *mut CNode| x;
        match *op {
            ClipAnd(f, g, d, dir) => self.node(Cudd_bddClippingAnd(dd, p[f], p[g], d, dir), String::new()),
            ClipAndAbs(f, g, d, dir) => {
                self.node(Cudd_bddClippingAndAbstract(dd, p[f], p[g], p[ix::QCUBE], d, dir), String::new())
            }
            LitSet(f, g) => self.node(Cudd_bddLiteralSetIntersection(dd, p[f], p[g]), String::new()),
            Cofactor(f, c) => self.node(Cudd_Cofactor(dd, p[f], p[c]), String::new()),
            VarMap(f) => self.node(Cudd_bddVarMap(dd, p[f]), String::new()),
            Essential(f) => self.node(Cudd_FindEssential(dd, p[f]), String::new()),
            Decreasing(f, i) => self.node(n(Cudd_Decreasing(dd, p[f], i)), String::new()),
            Increasing(f, i) => self.node(n(Cudd_Increasing(dd, p[f], i)), String::new()),
            EquivDC(f, g, d) => Res::Scalar(Cudd_EquivDC(dd, p[f], p[g], p[d]).to_string()),
            LeqUnless(f, g, d) => Res::Scalar(Cudd_bddLeqUnless(dd, p[f], p[g], p[d]).to_string()),
            MakePrime(f) => {
                let mut len = 0;
                let c = Cudd_LargestCube(dd, p[f], &mut len);
                if c.is_null() {
                    return Res::Node(None, "cube NULL".into());
                }
                ffi::Cudd_Ref(c);
                let r = Cudd_bddMakePrime(dd, c, p[f]);
                if !r.is_null() {
                    ffi::Cudd_Ref(r);
                }
                ffi::Cudd_RecursiveDeref(dd, c);
                Res::Node(if r.is_null() { None } else { Some(r) }, len.to_string())
            }
            MaxExpand(f, g) => {
                let lb0 = ffi::Cudd_bddAnd(dd, p[f], p[g]);
                if lb0.is_null() {
                    return Res::Node(None, "and NULL".into());
                }
                ffi::Cudd_Ref(lb0);
                let mut len = 0;
                let lb = Cudd_LargestCube(dd, lb0, &mut len);
                if lb.is_null() {
                    ffi::Cudd_RecursiveDeref(dd, lb0);
                    return Res::Node(None, "cube NULL".into());
                }
                ffi::Cudd_Ref(lb);
                ffi::Cudd_RecursiveDeref(dd, lb0);
                let ub = Cudd_bddExistAbstract(dd, lb, p[ix::QCUBE]);
                if ub.is_null() {
                    ffi::Cudd_RecursiveDeref(dd, lb);
                    return Res::Node(None, "or NULL".into());
                }
                ffi::Cudd_Ref(ub);
                let r = Cudd_bddMaximallyExpand(dd, lb, ub, p[f]);
                if !r.is_null() {
                    ffi::Cudd_Ref(r);
                }
                ffi::Cudd_RecursiveDeref(dd, lb);
                ffi::Cudd_RecursiveDeref(dd, ub);
                Res::Node(if r.is_null() { None } else { Some(r) }, len.to_string())
            }
            PrimeUnate => self.node(Cudd_bddLargestPrimeUnate(dd, p[ix::MONO], p[ix::POS]), String::new()),
            ShortestPath(f) => {
                let mut len = 0;
                let mut sup = vec![0 as c_int; N];
                let mut w: Vec<c_int> = (0..N as c_int).map(|i| 1 + i % 3).collect();
                let r = Cudd_ShortestPath(dd, p[f], w.as_mut_ptr(), sup.as_mut_ptr(), &mut len);
                self.node(r, format!("{} {:?}", len, sup))
            }
            LargestCube(f) => {
                let mut len = 0;
                let r = Cudd_LargestCube(dd, p[f], &mut len);
                self.node(r, len.to_string())
            }
            ShortestLength(f) => {
                let mut w: Vec<c_int> = (0..N as c_int).map(|i| 2 - i % 2).collect();
                Res::Scalar(Cudd_ShortestLength(dd, p[f], w.as_mut_ptr()).to_string())
            }
            IteLimit(f, g, h, l) => self.node(Cudd_bddIteLimit(dd, p[f], p[g], p[h], l), String::new()),
            AndLimit(f, g, l) => self.node(Cudd_bddAndLimit(dd, p[f], p[g], l), String::new()),
            OrLimit(f, g, l) => self.node(Cudd_bddOrLimit(dd, p[f], p[g], l), String::new()),
            XnorLimit(f, g, l) => self.node(Cudd_bddXnorLimit(dd, p[f], p[g], l), String::new()),
            Intersect(f, g) => self.node(Cudd_bddIntersect(dd, p[f], p[g]), String::new()),
            VarIsDep(f, v) => Res::Scalar(Cudd_bddVarIsDependent(dd, p[f], p[v]).to_string()),
            Correlation(f, g) => Res::Scalar(fmt_f(Cudd_bddCorrelation(dd, p[f], p[g]))),
            CorrWeights(f, g) => {
                let mut prob: Vec<f64> = (0..N).map(|i| 0.1 + 0.11 * i as f64).collect();
                Res::Scalar(fmt_f(Cudd_bddCorrelationWeights(dd, p[f], p[g], prob.as_mut_ptr())))
            }
            IsVarEssential(f, i, ph) => Res::Scalar(Cudd_bddIsVarEssential(dd, p[f], i, ph).to_string()),
            VarsSymm(f, i, j) => Res::Scalar(Cudd_VarsAreSymmetric(dd, p[f], i, j).to_string()),
            CofMinterm(f) => {
                let v = Cudd_CofMinterm(dd, p[f]);
                if v.is_null() {
                    return Res::Scalar("NULL".into());
                }
                let s: Vec<String> = (0..=N).map(|i| fmt_f(*v.add(i))).collect();
                free(v as *mut c_void);
                Res::Scalar(s.join(","))
            }
            BddIteConst(f, g, h) => Res::Scalar(self.konst(Cudd_bddIteConstant(dd, p[f], p[g], p[h]), false)),
            AIthBit(f, b) => self.node(Cudd_addIthBit(dd, p[f], b), String::new()),
            AInterval(f, l, u) => self.node(Cudd_addBddInterval(dd, p[f], l, u), String::new()),
            ABddIthBit(f, b) => self.node(Cudd_addBddIthBit(dd, p[f], b), String::new()),
            AThreshold(f, v) => self.node(Cudd_addBddThreshold(dd, p[f], v), String::new()),
            AStrict(f, v) => self.node(Cudd_addBddStrictThreshold(dd, p[f], v), String::new()),
            ARound(f, k) => self.node(Cudd_addRoundOff(dd, p[f], k), String::new()),
            AOuterSum(m, r, c) => self.node(Cudd_addOuterSum(dd, p[m], p[r], p[c]), String::new()),
            ALeq(f, g) => Res::Scalar(Cudd_addLeq(dd, p[f], p[g]).to_string()),
            AIteConst(f, g, h) => Res::Scalar(self.konst(Cudd_addIteConstant(dd, p[f], p[g], p[h]), true)),
            AEvalConst(f, g) => Res::Scalar(self.konst(Cudd_addEvalConst(dd, p[f], p[g]), true)),
            AFindMax(f) => self.node(Cudd_addFindMax(dd, p[f]), String::new()),
            AFindMin(f) => self.node(Cudd_addFindMin(dd, p[f]), String::new()),
            AApply(o, f, g) => self.node(Cudd_addApply(dd, c_aop(o), p[f], p[g]), String::new()),
            ALog(f) => self.node(Cudd_addMonadicApply(dd, Cudd_addLog, p[f]), String::new()),
            AScalarInv(f) => self.node(Cudd_addScalarInverse(dd, p[f], p[ix::EPS]), String::new()),
            AEqualSupNorm(f, g, t) => Res::Scalar(Cudd_EqualSupNorm(dd, p[f], p[g], t, 0).to_string()),
            SubsetCompress(f, t) => self.node(Cudd_SubsetCompress(dd, p[f], N as c_int, t), String::new()),
            SupersetCompress(f, t) => self.node(Cudd_SupersetCompress(dd, p[f], N as c_int, t), String::new()),
            NonSimCompose(f) => {
                let mut v: Vec<*mut CNode> = (0..N).map(|i| p[ix::AV + nonsim_image(i)]).collect();
                self.node(Cudd_addNonSimCompose(dd, p[f], v.as_mut_ptr()), String::new())
            }
            AdjPermuteX(f) => {
                let mut x: Vec<*mut CNode> = p[..6].to_vec();
                self.node(Cudd_bddAdjPermuteX(dd, p[f], x.as_mut_ptr(), 6), String::new())
            }
            AddSwap(f) => {
                let mut x: Vec<*mut CNode> = p[..3].to_vec();
                let mut y: Vec<*mut CNode> = p[3..6].to_vec();
                self.node(Cudd_addSwapVariables(dd, p[f], x.as_mut_ptr(), y.as_mut_ptr(), 3), String::new())
            }
            ConstrainDecomp(f) => {
                let v = Cudd_bddConstrainDecomp(dd, p[f]);
                if v.is_null() {
                    return Res::Node(None, "decomp".into());
                }
                let mut out = Vec::new();
                for i in 0..N {
                    let n = *v.add(i);
                    out.push(self.describe(n, false));
                    ffi::Cudd_RecursiveDeref(dd, n);
                }
                free(v as *mut c_void);
                Res::Scalar(out.join(" | "))
            }
        }
    }

    /// Text of an ITE-constant result: NULL, non-constant, or the constant.
    unsafe fn konst(&self, r: *mut CNode, add: bool) -> String {
        let dd = self.dd;
        if r.is_null() {
            "NULL".into()
        } else if r as usize == 1 {
            "non-constant".into()
        } else if ffi::Cudd_IsConstant(r) == 0 {
            // g == h (or a non-constant result of a terminal case).
            format!("node {}", self.describe(r, add))
        } else if add {
            fmt_f(Cudd_V(r))
        } else if r == ffi::Cudd_ReadOne(dd) {
            "1".into()
        } else if r == cnot(ffi::Cudd_ReadOne(dd)) {
            "0".into()
        } else {
            "other".into()
        }
    }

    /// DAG size and values on all assignments.
    unsafe fn describe(&self, n: *mut CNode, add: bool) -> String {
        let dd = self.dd;
        let one = ffi::Cudd_ReadOne(dd);
        let mut vals = Vec::new();
        let mut row = vec![0 as c_int; N];
        for a in 0..1usize << N {
            for (i, x) in row.iter_mut().enumerate() {
                *x = ((a >> i) & 1) as c_int;
            }
            let leaf = ffi::Cudd_Eval(dd, n, row.as_mut_ptr());
            vals.push(if add { fmt_f(Cudd_V(leaf)) } else { ((leaf == one) as u8).to_string() });
        }
        format!("dag {} [{}]", ffi::Cudd_DagSize(n), vals.join(" "))
    }

    unsafe fn release(&mut self, r: Res<*mut CNode>) {
        if let Res::Node(Some(n), _) = r {
            ffi::Cudd_RecursiveDeref(self.dd, n);
        }
    }

    /// NULL status of a clipping result and whether it respects its bound
    /// (under-approximation for direction 0, over-approximation otherwise).
    unsafe fn clip_check(&mut self, op: &Op, r: &Res<*mut CNode>) -> String {
        let Res::Node(Some(res), _) = r else {
            return "clip NULL".into();
        };
        let dd = self.dd;
        let p = &self.p;
        let (exact, dir) = match *op {
            Op::ClipAnd(f, g, _, dir) => (ffi::Cudd_bddAnd(dd, p[f], p[g]), dir),
            Op::ClipAndAbs(f, g, _, dir) => (Cudd_bddAndAbstract(dd, p[f], p[g], p[ix::QCUBE]), dir),
            _ => unreachable!(),
        };
        assert!(!exact.is_null(), "exact counterpart of {op:?} failed");
        ffi::Cudd_Ref(exact);
        let ok = if dir == 0 { ffi::Cudd_bddLeq(dd, *res, exact) } else { ffi::Cudd_bddLeq(dd, exact, *res) };
        ffi::Cudd_RecursiveDeref(dd, exact);
        format!("clip bound {}", if ok != 0 { "ok" } else { "VIOLATED" })
    }

    unsafe fn text(&self, r: &Res<*mut CNode>, add: bool) -> String {
        match r {
            Res::Node(None, e) => format!("NULL {}", e),
            Res::Node(Some(n), e) => format!("{} {}", self.describe(*n, add), e),
            Res::Scalar(s) => s.clone(),
        }
    }

    unsafe fn state(&self) -> State {
        let dd = self.dd;
        State {
            error: ffi::Cudd_ReadErrorCode(dd),
            keys: ffi::Cudd_ReadKeys(dd),
            dead: ffi::Cudd_ReadDead(dd),
            gcs: ffi::Cudd_ReadGarbageCollections(dd),
        }
    }

    unsafe fn cache_stats(&self) -> (u32, u64, u64) {
        let dd = self.dd;
        (
            ffi::Cudd_ReadCacheSlots(dd),
            ffi::Cudd_ReadCacheLookUps(dd) as u64,
            ffi::Cudd_ReadCacheHits(dd) as u64,
        )
    }

    unsafe fn checks(&self) -> (i32, i32, i32) {
        (ffi::Cudd_CheckZeroRef(self.dd), ffi::Cudd_DebugCheck(self.dd), Cudd_CheckKeys(self.dd))
    }
}

/* ---- Rust side ---- */

struct RS {
    dd: DdManager,
    p: Vec<DdNode>,
}

impl RS {
    fn new(r: &Recipe) -> RS {
        let dd = DdManager::init(N as u32, 0, 256, 1 << 17, 0).unwrap();
        let mut s = RS { dd, p: Vec::new() };
        for i in 0..N {
            let v = s.dd.bdd_ith_var(i as i32).unwrap();
            s.dd.ref_(v);
            s.p.push(v);
        }
        for t in &r.bdds {
            let f = s.build(t, 0);
            s.p.push(f);
        }
        for c in [&r.cube1, &r.cube2] {
            let f = s.cube(c);
            s.p.push(f);
        }
        let mut m = s.dd.read_one().not();
        s.dd.ref_(m);
        for t in &r.mono {
            let c = s.cube(&t.iter().map(|&i| (i, true)).collect::<Vec<_>>());
            let o = s.dd.bdd_or(m, c).unwrap();
            s.dd.ref_(o);
            s.dd.recursive_deref(m);
            s.dd.recursive_deref(c);
            m = o;
        }
        s.p.push(m);
        let pos = s.cube(&(0..N).map(|i| (i, true)).collect::<Vec<_>>());
        s.p.push(pos);
        for t in &r.adds {
            let f = s.build_add(t, 0);
            s.p.push(f);
        }
        for k in 0..2 {
            let f = s.dd.bdd_to_add(s.p[ix::B + k]).unwrap();
            s.dd.ref_(f);
            s.p.push(f);
        }
        let e = s.dd.add_const(0.25).unwrap();
        s.dd.ref_(e);
        s.p.push(e);
        let q = s.cube(&r.cube1.iter().map(|&(i, _)| (i, true)).collect::<Vec<_>>());
        s.p.push(q);
        let one = s.dd.read_one();
        let nz = s.dd.add_apply(DdAop::Plus, s.p[ix::A + 1], one).unwrap();
        s.dd.ref_(nz);
        s.p.push(nz);
        for i in 0..N {
            let v = s.dd.add_ith_var(i as i32).unwrap();
            s.dd.ref_(v);
            s.p.push(v);
        }
        assert_eq!(s.p.len(), ix::LEN);
        let x: Vec<DdNode> = (0..3).map(|i| s.p[i]).collect();
        let y: Vec<DdNode> = (3..6).map(|i| s.p[i]).collect();
        assert_eq!(s.dd.set_var_map(&x, &y, 3), 1);
        s
    }

    fn build(&mut self, t: &[bool], i: usize) -> DdNode {
        if i == N {
            let one = self.dd.read_one();
            let f = if t[0] { one } else { one.not() };
            self.dd.ref_(f);
            return f;
        }
        let lo: Vec<bool> = (0..t.len() / 2).map(|k| t[2 * k]).collect();
        let hi: Vec<bool> = (0..t.len() / 2).map(|k| t[2 * k + 1]).collect();
        let h = self.build(&hi, i + 1);
        let l = self.build(&lo, i + 1);
        let f = self.dd.bdd_ite(self.p[i], h, l).unwrap();
        self.dd.ref_(f);
        self.dd.recursive_deref(h);
        self.dd.recursive_deref(l);
        f
    }

    fn build_add(&mut self, t: &[f64], i: usize) -> DdNode {
        if i == N {
            let f = self.dd.add_const(t[0]).unwrap();
            self.dd.ref_(f);
            return f;
        }
        let lo: Vec<f64> = (0..t.len() / 2).map(|k| t[2 * k]).collect();
        let hi: Vec<f64> = (0..t.len() / 2).map(|k| t[2 * k + 1]).collect();
        let h = self.build_add(&hi, i + 1);
        let l = self.build_add(&lo, i + 1);
        let v = self.dd.add_ith_var(i as i32).unwrap();
        self.dd.ref_(v);
        let f = self.dd.add_ite(v, h, l).unwrap();
        self.dd.ref_(f);
        for n in [h, l, v] {
            self.dd.recursive_deref(n);
        }
        f
    }

    fn cube(&mut self, lits: &[(usize, bool)]) -> DdNode {
        let mut c = self.dd.read_one();
        self.dd.ref_(c);
        for &(i, ph) in lits.iter().rev() {
            let l = if ph { self.p[i] } else { self.p[i].not() };
            let n = self.dd.bdd_and(l, c).unwrap();
            self.dd.ref_(n);
            self.dd.recursive_deref(c);
            c = n;
        }
        c
    }

    fn node(&mut self, n: Option<DdNode>, extra: String) -> Res<DdNode> {
        if let Some(n) = n {
            self.dd.ref_(n);
        }
        Res::Node(n, extra)
    }

    fn run(&mut self, op: &Op) -> Res<DdNode> {
        use Op::*;
        let p = self.p.clone();
        let e = String::new;
        match *op {
            ClipAnd(f, g, d, dir) => {
                let r = self.dd.bdd_clipping_and(p[f], p[g], d, dir);
                self.node(r, e())
            }
            ClipAndAbs(f, g, d, dir) => {
                let r = self.dd.bdd_clipping_and_abstract(p[f], p[g], p[ix::QCUBE], d, dir);
                self.node(r, e())
            }
            LitSet(f, g) => {
                let r = self.dd.bdd_literal_set_intersection(p[f], p[g]);
                self.node(r, e())
            }
            Cofactor(f, c) => {
                let r = self.dd.cofactor(p[f], p[c]);
                self.node(r, e())
            }
            VarMap(f) => {
                let r = self.dd.bdd_var_map(p[f]);
                self.node(r, e())
            }
            Essential(f) => {
                let r = self.dd.find_essential(p[f]);
                self.node(r, e())
            }
            Decreasing(f, i) => {
                let r = self.dd.decreasing(p[f], i);
                self.node(r, e())
            }
            Increasing(f, i) => {
                let r = self.dd.increasing(p[f], i);
                self.node(r, e())
            }
            EquivDC(f, g, d) => Res::Scalar(self.dd.equiv_dc(p[f], p[g], p[d]).to_string()),
            LeqUnless(f, g, d) => Res::Scalar(self.dd.bdd_leq_unless(p[f], p[g], p[d]).to_string()),
            MakePrime(f) => {
                let (c, len) = self.dd.largest_cube(p[f]);
                let Some(c) = c else {
                    return Res::Node(None, "cube NULL".into());
                };
                self.dd.ref_(c);
                let r = self.dd.bdd_make_prime(c, p[f]);
                if let Some(r) = r {
                    self.dd.ref_(r);
                }
                self.dd.recursive_deref(c);
                Res::Node(r, len.to_string())
            }
            MaxExpand(f, g) => {
                let Some(lb0) = self.dd.bdd_and(p[f], p[g]) else {
                    return Res::Node(None, "and NULL".into());
                };
                self.dd.ref_(lb0);
                let (lb, len) = self.dd.largest_cube(lb0);
                let Some(lb) = lb else {
                    self.dd.recursive_deref(lb0);
                    return Res::Node(None, "cube NULL".into());
                };
                self.dd.ref_(lb);
                self.dd.recursive_deref(lb0);
                let Some(ub) = self.dd.bdd_exist_abstract(lb, p[ix::QCUBE]) else {
                    self.dd.recursive_deref(lb);
                    return Res::Node(None, "or NULL".into());
                };
                self.dd.ref_(ub);
                let r = self.dd.bdd_maximally_expand(lb, ub, p[f]);
                if let Some(r) = r {
                    self.dd.ref_(r);
                }
                self.dd.recursive_deref(lb);
                self.dd.recursive_deref(ub);
                Res::Node(r, len.to_string())
            }
            PrimeUnate => {
                let r = self.dd.bdd_largest_prime_unate(p[ix::MONO], p[ix::POS]);
                self.node(r, e())
            }
            ShortestPath(f) => {
                let mut sup = vec![0i32; N];
                let w: Vec<i32> = (0..N as i32).map(|i| 1 + i % 3).collect();
                let (r, len) = self.dd.shortest_path(p[f], Some(&w), Some(&mut sup));
                self.node(r, format!("{} {:?}", len, sup))
            }
            LargestCube(f) => {
                let (r, len) = self.dd.largest_cube(p[f]);
                self.node(r, len.to_string())
            }
            ShortestLength(f) => {
                let w: Vec<i32> = (0..N as i32).map(|i| 2 - i % 2).collect();
                Res::Scalar(self.dd.shortest_length(p[f], Some(&w)).to_string())
            }
            IteLimit(f, g, h, l) => {
                let r = self.dd.bdd_ite_limit(p[f], p[g], p[h], l);
                self.node(r, e())
            }
            AndLimit(f, g, l) => {
                let r = self.dd.bdd_and_limit(p[f], p[g], l);
                self.node(r, e())
            }
            OrLimit(f, g, l) => {
                let r = self.dd.bdd_or_limit(p[f], p[g], l);
                self.node(r, e())
            }
            XnorLimit(f, g, l) => {
                let r = self.dd.bdd_xnor_limit(p[f], p[g], l);
                self.node(r, e())
            }
            Intersect(f, g) => {
                let r = self.dd.bdd_intersect(p[f], p[g]);
                self.node(r, e())
            }
            VarIsDep(f, v) => Res::Scalar(self.dd.bdd_var_is_dependent(p[f], p[v]).to_string()),
            Correlation(f, g) => Res::Scalar(fmt_f(self.dd.bdd_correlation(p[f], p[g]))),
            CorrWeights(f, g) => {
                let prob: Vec<f64> = (0..N).map(|i| 0.1 + 0.11 * i as f64).collect();
                Res::Scalar(fmt_f(self.dd.bdd_correlation_weights(p[f], p[g], &prob)))
            }
            IsVarEssential(f, i, ph) => Res::Scalar(self.dd.bdd_is_var_essential(p[f], i, ph).to_string()),
            VarsSymm(f, i, j) => Res::Scalar(self.dd.vars_are_symmetric(p[f], i, j).to_string()),
            CofMinterm(f) => match self.dd.cof_minterm(p[f]) {
                None => Res::Scalar("NULL".into()),
                Some(v) => Res::Scalar((0..=N).map(|i| fmt_f(v[i])).collect::<Vec<_>>().join(",")),
            },
            BddIteConst(f, g, h) => {
                let r = self.dd.bdd_ite_constant(p[f], p[g], p[h]);
                Res::Scalar(self.konst(r, false))
            }
            AIthBit(f, b) => {
                let r = self.dd.add_ith_bit(p[f], b);
                self.node(r, e())
            }
            AInterval(f, l, u) => {
                let r = self.dd.add_bdd_interval(p[f], l, u);
                self.node(r, e())
            }
            ABddIthBit(f, b) => {
                let r = self.dd.add_bdd_ith_bit(p[f], b);
                self.node(r, e())
            }
            AThreshold(f, v) => {
                let r = self.dd.add_bdd_threshold(p[f], v);
                self.node(r, e())
            }
            AStrict(f, v) => {
                let r = self.dd.add_bdd_strict_threshold(p[f], v);
                self.node(r, e())
            }
            ARound(f, k) => {
                let r = self.dd.add_round_off(p[f], k);
                self.node(r, e())
            }
            AOuterSum(m, r, c) => {
                let x = self.dd.add_outer_sum(p[m], p[r], p[c]);
                self.node(x, e())
            }
            ALeq(f, g) => Res::Scalar(self.dd.add_leq(p[f], p[g]).to_string()),
            AIteConst(f, g, h) => {
                let r = self.dd.add_ite_constant(p[f], p[g], p[h]);
                Res::Scalar(self.konst(r, true))
            }
            AEvalConst(f, g) => {
                let r = self.dd.add_eval_const(p[f], p[g]);
                Res::Scalar(self.konst(r, true))
            }
            AFindMax(f) => {
                let r = self.dd.add_find_max(p[f]);
                self.node(r, e())
            }
            AFindMin(f) => {
                let r = self.dd.add_find_min(p[f]);
                self.node(r, e())
            }
            AApply(o, f, g) => {
                let r = self.dd.add_apply(o, p[f], p[g]);
                self.node(r, e())
            }
            ALog(f) => {
                let r = self.dd.add_monadic_apply(DdMaop::Log, p[f]);
                self.node(r, e())
            }
            AScalarInv(f) => {
                let r = self.dd.add_scalar_inverse(p[f], p[ix::EPS]);
                self.node(r, e())
            }
            AEqualSupNorm(f, g, t) => Res::Scalar(self.dd.equal_sup_norm(p[f], p[g], t, 0).to_string()),
            SubsetCompress(f, t) => {
                let r = self.dd.subset_compress(p[f], N as i32, t);
                self.node(r, e())
            }
            SupersetCompress(f, t) => {
                let r = self.dd.superset_compress(p[f], N as i32, t);
                self.node(r, e())
            }
            NonSimCompose(f) => {
                let v: Vec<DdNode> = (0..N).map(|i| p[ix::AV + nonsim_image(i)]).collect();
                let r = self.dd.add_non_sim_compose(p[f], &v);
                self.node(r, e())
            }
            AdjPermuteX(f) => {
                let r = self.dd.bdd_adj_permute_x(p[f], &p[..6], 6);
                self.node(r, e())
            }
            AddSwap(f) => {
                let r = self.dd.add_swap_variables(p[f], &p[..3], &p[3..6], 3);
                self.node(r, e())
            }
            ConstrainDecomp(f) => match self.dd.bdd_constrain_decomp(p[f]) {
                None => Res::Node(None, "decomp".into()),
                Some(v) => {
                    let mut out = Vec::new();
                    for n in v {
                        out.push(self.describe(n, false));
                        self.dd.recursive_deref(n);
                    }
                    Res::Scalar(out.join(" | "))
                }
            },
        }
    }

    fn konst(&mut self, r: DdNode, add: bool) -> String {
        if r.raw() == 0 {
            "NULL".into()
        } else if r == cudd::DD_NON_CONSTANT {
            "non-constant".into()
        } else if self.dd.is_constant(r) == 0 {
            format!("node {}", self.describe(r, add))
        } else if add {
            fmt_f(self.dd.v(r))
        } else if r == self.dd.read_one() {
            "1".into()
        } else if r == self.dd.read_one().not() {
            "0".into()
        } else {
            "other".into()
        }
    }

    fn describe(&mut self, n: DdNode, add: bool) -> String {
        let one = self.dd.read_one();
        let mut vals = Vec::new();
        let mut row = vec![0i32; N];
        for a in 0..1usize << N {
            for (i, x) in row.iter_mut().enumerate() {
                *x = ((a >> i) & 1) as i32;
            }
            let leaf = self.dd.eval(n, &row);
            vals.push(if add { fmt_f(self.dd.v(leaf)) } else { ((leaf == one) as u8).to_string() });
        }
        format!("dag {} [{}]", self.dd.dag_size(n), vals.join(" "))
    }

    fn release(&mut self, r: Res<DdNode>) {
        if let Res::Node(Some(n), _) = r {
            self.dd.recursive_deref(n);
        }
    }

    /// See `CS::clip_check`.
    fn clip_check(&mut self, op: &Op, r: &Res<DdNode>) -> String {
        let Res::Node(Some(res), _) = r else {
            return "clip NULL".into();
        };
        let p = &self.p;
        let (exact, dir) = match *op {
            Op::ClipAnd(f, g, _, dir) => (self.dd.bdd_and(p[f], p[g]), dir),
            Op::ClipAndAbs(f, g, _, dir) => (self.dd.bdd_and_abstract(p[f], p[g], p[ix::QCUBE]), dir),
            _ => unreachable!(),
        };
        let exact = exact.unwrap_or_else(|| panic!("exact counterpart of {op:?} failed"));
        self.dd.ref_(exact);
        let ok = if dir == 0 { self.dd.bdd_leq(*res, exact) } else { self.dd.bdd_leq(exact, *res) };
        self.dd.recursive_deref(exact);
        format!("clip bound {}", if ok != 0 { "ok" } else { "VIOLATED" })
    }

    fn text(&mut self, r: &Res<DdNode>, add: bool) -> String {
        match r {
            Res::Node(None, e) => format!("NULL {}", e),
            Res::Node(Some(n), e) => format!("{} {}", self.describe(*n, add), e),
            Res::Scalar(s) => s.clone(),
        }
    }

    fn state(&self) -> State {
        State {
            error: self.dd.read_error_code() as i32,
            keys: self.dd.read_keys(),
            dead: self.dd.read_dead(),
            gcs: self.dd.read_garbage_collections(),
        }
    }

    fn cache_stats(&self) -> (u32, u64, u64) {
        (self.dd.read_cache_slots(), self.dd.read_cache_look_ups() as u64, self.dd.read_cache_hits() as u64)
    }

    fn checks(&mut self) -> (i32, i32, i32) {
        (self.dd.check_zero_ref(), self.dd.debug_check(), self.dd.check_keys())
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
struct State {
    error: i32,
    keys: u32,
    dead: u32,
    gcs: i32,
}

/* ------------------------------------------------------------------------ */
/* Operation lists                                                          */
/* ------------------------------------------------------------------------ */

/// The operations of one round, with parameters drawn from `rng`.
fn ops(rng: &mut Rng) -> Vec<Op> {
    use Op::*;
    let b = |rng: &mut Rng| ix::B + rng.below(4);
    let a = |rng: &mut Rng| ix::A + rng.below(4);
    let bit = |rng: &mut Rng| rng.below(4) as i32;
    let val = |rng: &mut Rng| VALUES[rng.below(VALUES.len())];
    let var = |rng: &mut Rng| rng.below(N) as i32;
    let mut v = Vec::new();
    for dir in [0, 1] {
        let (f, g, d) = (b(rng), b(rng), 1 + rng.below(6) as i32);
        // Same operands and depth in both directions: their cache tags differ.
        v.push(ClipAnd(f, g, d, dir));
        v.push(ClipAnd(f, g, d, 1 - dir));
        v.push(ClipAndAbs(f, g, d, dir));
        v.push(ClipAndAbs(f, g, d, 1 - dir));
    }
    v.push(LitSet(ix::CUBE1, ix::CUBE2));
    v.push(LitSet(ix::CUBE2, ix::POS));
    let f = b(rng);
    v.push(Cofactor(f, ix::CUBE1));
    v.push(Intersect(f, ix::CUBE1));
    v.push(LitSet(ix::CUBE1, ix::CUBE1));
    v.push(VarMap(b(rng)));
    v.push(Essential(b(rng)));
    v.push(Essential(ix::MONO));
    let (f, i) = (b(rng), var(rng));
    v.push(Decreasing(f, i));
    v.push(Increasing(f, i));
    v.push(Decreasing(ix::MONO, i));
    v.push(Increasing(ix::MONO, i));
    v.push(EquivDC(b(rng), b(rng), b(rng)));
    v.push(LeqUnless(b(rng), b(rng), b(rng)));
    v.push(MakePrime(b(rng)));
    v.push(MaxExpand(b(rng), b(rng)));
    v.push(PrimeUnate);
    let f = b(rng);
    v.push(ShortestPath(f));
    v.push(LargestCube(f));
    v.push(ShortestLength(f));
    let lim = rng.below(60) as u32;
    let (f, g, h) = (b(rng), b(rng), b(rng));
    v.push(IteLimit(f, g, h, lim));
    v.push(AndLimit(f, g, lim));
    v.push(OrLimit(f, g, lim));
    v.push(XnorLimit(f, g, lim));
    v.push(Intersect(f, g));
    v.push(VarIsDep(b(rng), var(rng) as usize));
    let (f, g) = (b(rng), b(rng));
    v.push(Correlation(f, g));
    v.push(CorrWeights(f, g));
    v.push(IsVarEssential(b(rng), var(rng), rng.below(2) as i32));
    v.push(IsVarEssential(ix::CUBE1, var(rng), rng.below(2) as i32));
    v.push(VarsSymm(b(rng), var(rng), var(rng)));
    v.push(VarsSymm(ix::MONO, var(rng), var(rng)));
    v.push(CofMinterm(b(rng)));
    v.push(BddIteConst(b(rng), b(rng), b(rng)));
    v.push(BddIteConst(ix::CUBE1, ix::CUBE1, b(rng)));
    let (f, k) = (a(rng), bit(rng));
    v.push(AIthBit(f, k));
    v.push(ABddIthBit(f, k));
    let (f, x, y) = (a(rng), val(rng), val(rng));
    v.push(AInterval(f, x.min(y), x.max(y)));
    v.push(AThreshold(f, x));
    v.push(AStrict(f, x));
    v.push(ARound(a(rng), rng.below(3) as i32));
    v.push(AOuterSum(a(rng), a(rng), a(rng)));
    let (f, g) = (a(rng), a(rng));
    v.push(ALeq(f, g));
    v.push(ALeq(g, f));
    v.push(AEqualSupNorm(f, g, [0.0, 0.5, 1.0][rng.below(3)]));
    v.push(AIteConst(ix::AB + rng.below(2), a(rng), a(rng)));
    v.push(AIteConst(ix::AB, ix::AB + 1, ix::AB + 1));
    v.push(AEvalConst(ix::AB + rng.below(2), a(rng)));
    let f = a(rng);
    v.push(AFindMax(f));
    v.push(AFindMin(f));
    let (f, g) = (a(rng), a(rng));
    for &o in AOPS.iter() {
        v.push(AApply(o, f, g));
    }
    for &o in AOPS.iter() {
        v.push(AApply(o, ix::AB, f));
    }
    // Log of a negative leaf is NaN, and every NaN is a new constant
    // (NaN != NaN in cuddUniqueConst), so whether two NaN leaves are shared
    // depends on cache hits, i.e. on addresses: DagSize then differs (seen:
    // 121 vs 119 with equal values). ANZ has no negative leaves.
    v.push(ALog(ix::ANZ));
    let f = b(rng);
    v.push(SubsetCompress(f, 2 + rng.below(20) as i32));
    v.push(SupersetCompress(f, 2 + rng.below(20) as i32));
    v.push(NonSimCompose(a(rng)));
    v.push(NonSimCompose(ix::AB));
    v.push(AdjPermuteX(b(rng)));
    v.push(AddSwap(a(rng)));
    v.push(ConstrainDecomp(b(rng)));
    v.push(AScalarInv(a(rng)));
    v.push(AScalarInv(ix::ANZ));
    v
}

/// Variable substituted for variable `i` in `NonSimCompose`: x1 := x2,
/// x3 := x4, x5 := x0, x6 := x2, others unchanged. No image is itself
/// substituted. With chained substitutions (an image that is substituted
/// too) `cuddAddNonSimComposeRecur` shares one cache key between the two
/// branches, so its result depends on the cache contents, in C as in the
/// port (C defect documented in PROGRESS, g1b/g1a-flake): C's own result
/// changed after a cache flush in 95 of 480 calls with vector[i] = x(i+1).
fn nonsim_image(i: usize) -> usize {
    match i {
        1 => 2,
        3 => 4,
        5 => 0,
        6 => 2,
        _ => i,
    }
}

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

/// Every operation in sequence on one manager (shared computed table), a
/// few rounds per seed, compared step by step.
#[test]
fn audit2_shared_cache_sequence() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1).max(1);
    let (mut steps, mut strict) = (0usize, 0usize);
    for case in 0..(8 * scale) {
        let seed = 0xa2d1_0000 + case + salt * 1_000_003;
        let r = recipe(seed);
        let mut c = CS::new(&r);
        let mut rs = RS::new(&r);
        let mut rng = Rng::new(seed ^ 0x55);
        let mut diverged = false;
        for round in 0..3 {
            let list = ops(&mut rng);
            for (k, op) in list.iter().enumerate() {
                let ctx = format!("seed {seed:#x} round {round} step {k} {op:?}");
                let add = add_result(op);
                // SAFETY: c.dd is live; pool nodes are referenced.
                let cr = unsafe { c.run(op) };
                let rr = rs.run(op);
                let (ct, rt) = if is_clip(op) {
                    (unsafe { c.clip_check(op, &cr) }, rs.clip_check(op, &rr))
                } else {
                    (unsafe { c.text(&cr, add) }, rs.text(&rr, add))
                };
                assert_eq!(ct, rt, "{ctx}: result");
                assert!(!rt.contains("VIOLATED"), "{ctx}: clipping bound");
                let (cst, rst) = (unsafe { c.state() }, rs.state());
                assert_eq!(cst.error, rst.error, "{ctx}: error code");
                steps += 1;
                if !diverged {
                    if cst == rst {
                        strict += 1;
                    } else {
                        let cache_differs = unsafe { c.cache_stats() } != rs.cache_stats();
                        assert!(cache_differs, "{ctx}: counters differ with equal cache statistics: C {cst:?} R {rst:?}");
                        diverged = true;
                    }
                }
                unsafe {
                    c.release(cr);
                    Cudd_ClearErrorCode(c.dd);
                }
                rs.release(rr);
                rs.dd.clear_error_code();
            }
        }
        let cc = unsafe { c.checks() };
        let rc = rs.checks();
        assert_eq!(cc, rc, "seed {seed:#x}: CheckZeroRef / DebugCheck / CheckKeys");
        assert_eq!((rc.1, rc.2), (0, 0), "seed {seed:#x}: DebugCheck / CheckKeys");
        // The pool itself is referenced: ix::LEN nodes minus duplicates.
        let _ = cc.0;
    }
    println!("shared cache sequence: {steps} steps, {strict} with strict counters");
}

/* ------------------------------------------------------------------------ */
/* Fault injection                                                          */
/* ------------------------------------------------------------------------ */

/// Node-producing operations for the fault sweep (fixed operands).
fn fault_ops() -> Vec<Op> {
    use Op::*;
    let (b0, b1, b2) = (ix::B, ix::B + 1, ix::B + 2);
    let (a1, a2) = (ix::A + 1, ix::A + 2);
    let mut v = vec![
        ClipAnd(b0, b1, 5, 0),
        ClipAnd(b0, b1, 5, 1),
        ClipAnd(b0, b2, 20, 1),
        ClipAndAbs(b0, b1, 5, 0),
        ClipAndAbs(b1, b2, 20, 1),
        ClipAndAbs(b0, b2, 20, 0),
        LitSet(ix::CUBE1, ix::CUBE2),
        Cofactor(b0, ix::CUBE1),
        VarMap(b1),
        Essential(b2),
        MakePrime(b0),
        MaxExpand(b0, b1),
        PrimeUnate,
        ShortestPath(b1),
        LargestCube(b2),
        // Not the Limit variants: they set maxLive = live + limit themselves,
        // so the cut free list only makes them allocate a new block
        // (`lockstep_g1a_limits_hit` drives their limits).
        Intersect(b0, b1),
        AIthBit(a2, 1),
        AInterval(a2, 0.5, 2.0),
        ABddIthBit(a2, 0),
        AThreshold(a1, 1.0),
        AStrict(a1, 1.0),
        ARound(a2, 0),
        // Not AOuterSum: cuddAddOuterSumRecur does not check its
        // cuddUniqueConst / Cudd_addApply results, so C dereferences NULL
        // when an allocation fails (segfault seen); the port returns None.
        AFindMax(a2),
        ALog(ix::ANZ), // no NaN leaves, see ops()
        AScalarInv(ix::ANZ),
        SubsetCompress(b0, 5),
        SupersetCompress(b1, 5),
        NonSimCompose(a2),
        AdjPermuteX(b2),
        AddSwap(a2),
        ConstrainDecomp(b0),
    ];
    for &o in AOPS.iter() {
        v.push(AApply(o, a1, a2));
    }
    v
}

/// One (operation, keep) case. Returns whether the operation failed.
fn fault_case(op: &Op, r: &Recipe, keep: usize, ctx: &str) -> bool {
    let consts = new_constants(op, r);
    let mut c = CS::new(r);
    let mut rs = RS::new(r);
    let add = add_result(op);
    // The constants the operation creates exist beforehand: when
    // cuddUniqueConst fails inside an ADD operator's terminal case, C reads
    // the NULL as "not terminal" and recurses into the constant's children
    // (undefined behaviour, segfault seen; the port reports a failure, see
    // PROGRESS.md G3-add). The existing constants keep the failures in the
    // recursion proper, where C is well defined.
    for &v in &consts {
        // SAFETY: c.dd is live.
        unsafe {
            let n = Cudd_addConst(c.dd, v);
            ffi::Cudd_Ref(n);
            c.p.push(n);
        }
        let n = rs.dd.add_const(v).unwrap();
        rs.dd.ref_(n);
        rs.p.push(n);
    }
    // SAFETY: c.dd is live.
    let cfree = unsafe { fault_free_list_len(c.dd) };
    assert_eq!(cfree, rs.dd.fault_free_list_len(), "{ctx}: free-list length");
    let cmax = unsafe { Cudd_ReadMaxLive(c.dd) };
    let rmax = rs.dd.read_max_live();
    unsafe {
        fault_truncate_free_list(c.dd, keep);
        Cudd_SetMaxLive(c.dd, 0);
    }
    rs.dd.fault_truncate_free_list(keep);
    rs.dd.set_max_live(0);
    let cr = unsafe { c.run(op) };
    let rr = rs.run(op);
    let clip = is_clip(op);
    if clip {
        // Cache-dependent result (see `is_clip`): NULL status here, the
        // bound below once the limit is lifted.
        let null = |b: bool| if b { "NULL" } else { "node" };
        let cn = null(matches!(cr, Res::Node(None, _)));
        let rn = null(matches!(rr, Res::Node(None, _)));
        assert_eq!(cn, rn, "{ctx}: result under the limit");
    } else {
        let ct = unsafe { c.text(&cr, add) };
        let rt = rs.text(&rr, add);
        assert_eq!(ct, rt, "{ctx}: result under the limit");
    }
    let (cst, rst) = (unsafe { c.state() }, rs.state());
    if clip {
        assert_eq!(cst.error, rst.error, "{ctx}: error code");
        if cst != rst {
            let cache_differs = unsafe { c.cache_stats() } != rs.cache_stats();
            assert!(cache_differs, "{ctx}: counters differ with equal cache statistics: C {cst:?} R {rst:?}");
        }
    } else {
        assert_eq!(cst, rst, "{ctx}: error / keys / dead / GCs");
    }
    let failed = matches!(rr, Res::Node(None, _));
    if failed {
        assert_eq!(rst.error, CuddErrorType::TooManyNodes as i32, "{ctx}: error code");
    }
    unsafe {
        Cudd_SetMaxLive(c.dd, cmax);
        Cudd_ClearErrorCode(c.dd);
    }
    rs.dd.set_max_live(rmax);
    rs.dd.clear_error_code();
    if clip {
        let ct = unsafe { c.clip_check(op, &cr) };
        let rt = rs.clip_check(op, &rr);
        assert_eq!(ct, rt, "{ctx}: clipping result under the limit");
        assert!(!rt.contains("VIOLATED"), "{ctx}: clipping bound under the limit");
    }
    unsafe { c.release(cr) };
    rs.release(rr);
    // Lifted limit: the operation succeeds and agrees.
    let cr = unsafe { c.run(op) };
    let rr = rs.run(op);
    let (ct, rt) = if clip {
        (unsafe { c.clip_check(op, &cr) }, rs.clip_check(op, &rr))
    } else {
        (unsafe { c.text(&cr, add) }, rs.text(&rr, add))
    };
    assert_eq!(ct, rt, "{ctx}: result without the limit");
    assert!(!rt.contains("VIOLATED"), "{ctx}: clipping bound");
    assert!(!matches!(rr, Res::Node(None, _)), "{ctx}: fails without a limit");
    unsafe { c.release(cr) };
    rs.release(rr);
    // Release the pool and compare the reference and table checks.
    unsafe {
        for &n in &c.p {
            ffi::Cudd_RecursiveDeref(c.dd, n);
        }
    }
    c.p.clear();
    for n in std::mem::take(&mut rs.p) {
        rs.dd.recursive_deref(n);
    }
    let cc = unsafe { c.checks() };
    let rc = rs.checks();
    assert_eq!(cc, rc, "{ctx}: CheckZeroRef / DebugCheck / CheckKeys C vs Rust");
    if cc != (0, 0, 0) {
        println!("{ctx}: C and Rust both report {cc:?} (zero-ref, DebugCheck, CheckKeys)");
    }
    failed
}

/// Values of the constants that `op` adds to the constant table.
fn new_constants(op: &Op, r: &Recipe) -> Vec<f64> {
    let mut rs = RS::new(r);
    let before: std::collections::HashSet<u64> = rs.dd.fault_constant_values().iter().map(|v| v.to_bits()).collect();
    let res = rs.run(op);
    let out = rs.dd.fault_constant_values().into_iter().filter(|v| !before.contains(&v.to_bits())).collect();
    rs.release(res);
    out
}

#[test]
fn audit2_out_of_nodes_at_every_allocation() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1).max(1);
    let mut total = 0;
    let mut never = Vec::new();
    for case in 0..(2 * scale) {
        let seed = 0xa2fa_0000 + case + salt * 1_000_003;
        let r = recipe(seed);
        for op in fault_ops() {
            let mut keep = 0;
            let mut failures = 0;
            loop {
                let ctx = format!("seed {seed:#x} {op:?} keep {keep}");
                total += 1;
                if !fault_case(&op, &r, keep, &ctx) {
                    break;
                }
                failures += 1;
                keep = if keep < 40 { keep + 1 } else { keep + 1 + keep / 8 };
                assert!(keep < 2000, "{ctx}: still failing");
            }
            if failures == 0 {
                never.push(format!("{op:?}"));
            }
        }
    }
    println!("fault sweep: {total} cases; operations that never failed (no allocation): {never:?}");
}

/* ------------------------------------------------------------------------ */
/* Interrupted Cudd_Decreasing                                              */
/* ------------------------------------------------------------------------ */

extern "C" {
    fn Cudd_RegisterTerminationCallback(
        dd: *mut CMgr,
        cb: Option<unsafe extern "C" fn(*const c_void) -> c_int>,
        arg: *mut c_void,
    );
    fn Cudd_PrintInfo(dd: *mut CMgr, fp: *mut ffi::FILE) -> c_int;
    fn open_memstream(ptr: *mut *mut std::os::raw::c_char, sizeloc: *mut usize) -> *mut ffi::FILE;
    fn fclose(f: *mut ffi::FILE) -> c_int;
}

unsafe extern "C" fn c_always_terminate(_arg: *const c_void) -> c_int {
    1
}

/// Value of a `Cudd_PrintInfo` line.
fn info_value(text: &str, label: &str) -> String {
    text.lines()
        .find(|l| l.starts_with(label))
        .map(|l| l[label.len()..].trim_start_matches(':').trim().to_string())
        .unwrap_or_default()
}

fn c_info(dd: *mut CMgr) -> String {
    // SAFETY: open_memstream buffer is freed after reading.
    unsafe {
        let mut buf: *mut std::os::raw::c_char = std::ptr::null_mut();
        let mut len = 0usize;
        let fp = open_memstream(&mut buf, &mut len);
        Cudd_PrintInfo(dd, fp);
        fclose(fp);
        let s = std::slice::from_raw_parts(buf as *const u8, len);
        let t = String::from_utf8_lossy(s).into_owned();
        free(buf as *mut c_void);
        t
    }
}

fn r_info(dd: &mut DdManager) -> String {
    let mut out = Vec::new();
    dd.print_info(&mut out);
    String::from_utf8_lossy(&out).into_owned()
}

/// `Cudd_Decreasing` caches the result of an interrupted recursion: when a
/// recursive call returns NULL (termination or time-out found by
/// `checkWhetherToGiveUp`), C still runs `cuddCacheInsert2(dd, cacheOp, f,
/// vars[i], res)` with `res == NULL` in every caller on the way up, which
/// overwrites (evicts) the slot and counts an insertion (and a collision if
/// the slot was in use); a NULL entry is then simply a miss. The termination
/// callback answers yes at every check, so the first check inside a
/// recursion interrupts it; the cache statistics must still agree.
#[test]
fn audit2_decreasing_interrupted_caches_null() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1).max(1);
    let mut interrupted_deep = 0;
    let mut skipped = 0;
    for case in 0..(8 * scale) {
        let seed = 0xa2de_0000 + case + salt * 1_000_003;
        let r = recipe(seed);
        let mut c = CS::new(&r);
        let mut rs = RS::new(&r);
        // Fresh functions (new misses on each call), built before the
        // callback is installed; checked in the variable of the last level
        // so that the recursion covers each function.
        let mut rng = Rng::new(seed ^ 0xdec);
        let mut fs = Vec::new();
        for _ in 0..400 {
            let t: Vec<bool> = (0..1usize << N).map(|_| rng.below(2) == 0).collect();
            fs.push((unsafe { c.build(&t, 0) }, rs.build(&t, 0)));
        }
        // SAFETY: c.dd is live.
        unsafe { Cudd_RegisterTerminationCallback(c.dd, Some(c_always_terminate), std::ptr::null_mut()) };
        rs.dd.register_termination_callback(Box::new(|| true));
        let mut done = false;
        for (call, &(cf, rf)) in fs.iter().enumerate() {
            let i = (N - 1) as i32;
            if unsafe { c.cache_stats() } != rs.cache_stats() {
                // C's computed table hashes addresses: once a lookup hits
                // on one side only, the miss counts (and so the check
                // points of checkWhetherToGiveUp) differ.
                println!("seed {seed:#x}: cache statistics differ before call {call}; case skipped");
                skipped += 1;
                done = true;
                break;
            }
            let cr = unsafe { Cudd_Decreasing(c.dd, cf, i) };
            let rr = rs.dd.decreasing(rf, i);
            let ctext = unsafe { c.konst(cr, false) };
            let rtext = match rr {
                None => "NULL".to_string(),
                Some(n) => rs.konst(n, false),
            };
            assert_eq!(ctext, rtext, "seed {seed:#x} call {call}: Decreasing result");
            let cs = unsafe { c.state() };
            let rst = rs.state();
            assert_eq!(cs.error, rst.error, "seed {seed:#x} call {call}: error code");
            if ctext == "NULL" {
                let ci = c_info(c.dd);
                let ri = r_info(&mut rs.dd);
                let stats_same = unsafe { c.cache_stats() } == rs.cache_stats();
                let ins = "Number of cache insertions";
                let col = "Number of cache collisions";
                println!(
                    "seed {seed:#x}: interrupted at call {call}; insertions C {} Rust {}; collisions C {} Rust {}; cache stats equal: {stats_same}",
                    info_value(&ci, ins),
                    info_value(&ri, ins),
                    info_value(&ci, col),
                    info_value(&ri, col)
                );
                if stats_same {
                    assert_eq!(info_value(&ci, ins), info_value(&ri, ins), "seed {seed:#x}: cache insertions");
                    interrupted_deep += 1;
                } else {
                    skipped += 1;
                }
                done = true;
                break;
            }
            unsafe { Cudd_ClearErrorCode(c.dd) };
            rs.dd.clear_error_code();
        }
        assert!(done, "seed {seed:#x}: never interrupted");
    }
    println!("interrupted Decreasing: {interrupted_deep} cases compared, {skipped} skipped (cache statistics differ)");
    assert!(interrupted_deep > 0, "no case could be compared");
}

/* ------------------------------------------------------------------------ */
/* Negative set sizes                                                       */
/* ------------------------------------------------------------------------ */

extern "C" {
    fn Cudd_bddSwapVariables(dd: *mut CMgr, f: *mut CNode, x: *mut *mut CNode, y: *mut *mut CNode, n: c_int)
        -> *mut CNode;
    fn Cudd_addSwapVariables(dd: *mut CMgr, f: *mut CNode, x: *mut *mut CNode, y: *mut *mut CNode, n: c_int)
        -> *mut CNode;
}

/// `Cudd_bddSwapVariables`, `Cudd_addSwapVariables` and `Cudd_SetVarMap`
/// loop `for (i = 0; i < n; i++)`: a negative `n` swaps nothing (the result
/// is `f`, the map the identity). The port converted `n` with `as usize`
/// and indexed out of bounds.
#[test]
fn audit2_negative_set_size() {
    let r = recipe(0xa2ee);
    let c = CS::new(&r);
    let mut rs = RS::new(&r);
    for n in [-1, 0, -7] {
        // SAFETY: c.dd is live; with n <= 0 the arrays are not read.
        unsafe {
            let mut x: Vec<*mut CNode> = vec![c.p[0]];
            let mut y: Vec<*mut CNode> = vec![c.p[1]];
            let f = c.p[ix::B];
            let a = c.p[ix::A];
            let rb = Cudd_bddSwapVariables(c.dd, f, x.as_mut_ptr(), y.as_mut_ptr(), n);
            let ra = Cudd_addSwapVariables(c.dd, a, x.as_mut_ptr(), y.as_mut_ptr(), n);
            assert_eq!((rb, ra), (f, a), "C: n = {n}");
            assert_eq!(Cudd_SetVarMap(c.dd, x.as_mut_ptr(), y.as_mut_ptr(), n), 1);
            assert_eq!(Cudd_bddVarMap(c.dd, f), f, "C: identity map, n = {n}");
        }
        let (x, y) = (vec![rs.p[0]], vec![rs.p[1]]);
        let (f, a) = (rs.p[ix::B], rs.p[ix::A]);
        assert_eq!(rs.dd.bdd_swap_variables(f, &x, &y, n), Some(f), "Rust: n = {n}");
        assert_eq!(rs.dd.add_swap_variables(a, &x, &y, n), Some(a), "Rust: n = {n}");
        assert_eq!(rs.dd.set_var_map(&x, &y, n), 1);
        assert_eq!(rs.dd.bdd_var_map(f), Some(f), "Rust: identity map, n = {n}");
    }
}
