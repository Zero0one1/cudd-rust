//! V-gaps: fault injection into the out-of-memory and abort clean-up paths,
//! in lockstep with the C library.
//!
//! `cuddAllocNode` checks its limits only when the free list is empty. Both
//! sides cut their free list after `keep` nodes (`fault_truncate_free_list`,
//! `difftest/csrc/fault_shim.c`) and set `Cudd_SetMaxLive(dd, 0)`, so
//! allocation `keep + 1` fails with `CUDD_TOO_MANY_NODES` and the operation
//! unwinds through its `if (r == NULL) { Cudd_RecursiveDeref(t); ... }`
//! clean-up code. `keep` is swept from 0 until the operation succeeds; every
//! failure point in that range is a state C reaches when its free list runs
//! out there. For every (operation, keep):
//!
//! * the free lists of C and Rust have the same length before the cut (same
//!   chunk accounting);
//! * C and Rust agree on success/failure, the error code, keys/dead (BDD and
//!   ZDD), and on the DAG size of a result;
//! * after the caller releases its references, `Cudd_CheckZeroRef` gives
//!   the same count on both sides, and 0 except for the operations with a
//!   known C reference leak (listed in `C_LEAKS`, reproduced faithfully);
//! * `Cudd_DebugCheck` and `Cudd_CheckKeys` are clean on both sides;
//! * with the limit lifted, the same operation then succeeds and agrees.
//!
//! A second test does the same with `Cudd_SetMaxMemory` (CUDD_MAX_MEM_EXCEEDED
//! after a garbage collection that frees nothing), a third one runs the
//! reordering algorithms out of memory (Rust only: C's `cuddDynamicAllocNode`
//! fails only when `malloc` does; the port's arena limit takes that path).

#![allow(non_snake_case)]

use cudd::{CuddReorderingType as R, DdAop, DdManager, DdMaop, DdNode};
use difftest::ffi::{self, DdManager as CMgr, DdNode as CNode};
use std::os::raw::{c_double, c_int, c_uint};

type CAop = unsafe extern "C" fn(*mut CMgr, *mut *mut CNode, *mut *mut CNode) -> *mut CNode;
type CMaop = unsafe extern "C" fn(*mut CMgr, *mut CNode) -> *mut CNode;

extern "C" {
    fn fault_free_list_len(dd: *const CMgr) -> usize;
    fn fault_truncate_free_list(dd: *mut CMgr, keep: usize) -> usize;

    fn Cudd_SetMaxLive(dd: *mut CMgr, m: c_uint);
    fn Cudd_ReadMaxLive(dd: *mut CMgr) -> c_uint;
    fn Cudd_SetMaxMemory(dd: *mut CMgr, m: usize) -> usize;
    fn Cudd_ReadMaxMemory(dd: *mut CMgr) -> usize;
    fn Cudd_ClearErrorCode(dd: *mut CMgr);
    fn Cudd_Deref(n: *mut CNode);
    fn Cudd_CheckZeroRef(dd: *mut CMgr) -> c_int;
    fn Cudd_CheckKeys(dd: *mut CMgr) -> c_int;
    fn Cudd_zddReadNodeCount(dd: *mut CMgr) -> std::os::raw::c_long;
    fn Cudd_ReadZddOne(dd: *mut CMgr, i: c_int) -> *mut CNode;
    fn Cudd_RecursiveDerefZdd(dd: *mut CMgr, n: *mut CNode);
    fn Cudd_zddDagSize(n: *mut CNode) -> c_int;
    fn Cudd_addConst(dd: *mut CMgr, c: c_double) -> *mut CNode;
    fn Cudd_BddToAdd(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_bddComputeCube(dd: *mut CMgr, v: *mut *mut CNode, ph: *mut c_int, n: c_int) -> *mut CNode;

    fn Cudd_bddExistAbstract(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddUnivAbstract(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddXorExistAbstract(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddAndAbstract(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddBooleanDiff(dd: *mut CMgr, f: *mut CNode, x: c_int) -> *mut CNode;
    fn Cudd_bddCompose(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, v: c_int) -> *mut CNode;
    fn Cudd_bddVectorCompose(dd: *mut CMgr, f: *mut CNode, v: *mut *mut CNode) -> *mut CNode;
    fn Cudd_bddPermute(dd: *mut CMgr, f: *mut CNode, p: *mut c_int) -> *mut CNode;
    fn Cudd_bddSwapVariables(dd: *mut CMgr, f: *mut CNode, x: *mut *mut CNode, y: *mut *mut CNode, n: c_int) -> *mut CNode;
    fn Cudd_bddConstrain(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddRestrict(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddLICompaction(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddMinimize(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddNPAnd(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddSqueeze(dd: *mut CMgr, l: *mut CNode, u: *mut CNode) -> *mut CNode;
    fn Cudd_bddInterpolate(dd: *mut CMgr, l: *mut CNode, u: *mut CNode) -> *mut CNode;
    fn Cudd_bddIsop(dd: *mut CMgr, l: *mut CNode, u: *mut CNode) -> *mut CNode;
    fn Cudd_bddMaximallyExpand(dd: *mut CMgr, l: *mut CNode, u: *mut CNode, f: *mut CNode) -> *mut CNode;
    fn Cudd_bddNewVarAtLevel(dd: *mut CMgr, level: c_int) -> *mut CNode;
    fn Cudd_bddCharToVect(dd: *mut CMgr, f: *mut CNode) -> *mut *mut CNode;

    fn Cudd_addApply(dd: *mut CMgr, op: CAop, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_addPlus(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addTimes(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addMinus(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addMaximum(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addAgreement(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addMonadicApply(dd: *mut CMgr, op: CMaop, f: *mut CNode) -> *mut CNode;
    fn Cudd_addLog(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_addNegate(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_addCmpl(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_addIte(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, h: *mut CNode) -> *mut CNode;
    fn Cudd_addConstrain(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_addRestrict(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_addExistAbstract(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_addUnivAbstract(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_addOrAbstract(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_addCompose(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, v: c_int) -> *mut CNode;
    fn Cudd_addVectorCompose(dd: *mut CMgr, f: *mut CNode, v: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addGeneralVectorCompose(dd: *mut CMgr, f: *mut CNode, on: *mut *mut CNode, off: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addPermute(dd: *mut CMgr, f: *mut CNode, p: *mut c_int) -> *mut CNode;
    fn Cudd_addMatrixMultiply(dd: *mut CMgr, a: *mut CNode, b: *mut CNode, z: *mut *mut CNode, nz: c_int) -> *mut CNode;
    fn Cudd_addTimesPlus(dd: *mut CMgr, a: *mut CNode, b: *mut CNode, z: *mut *mut CNode, nz: c_int) -> *mut CNode;
    fn Cudd_addTriangle(dd: *mut CMgr, a: *mut CNode, b: *mut CNode, z: *mut *mut CNode, nz: c_int) -> *mut CNode;
    fn Cudd_addBddPattern(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_addBddThreshold(dd: *mut CMgr, f: *mut CNode, v: c_double) -> *mut CNode;
    fn Cudd_addIthVar(dd: *mut CMgr, i: c_int) -> *mut CNode;

    fn Cudd_zddUnion(dd: *mut CMgr, p: *mut CNode, q: *mut CNode) -> *mut CNode;
    fn Cudd_zddIntersect(dd: *mut CMgr, p: *mut CNode, q: *mut CNode) -> *mut CNode;
    fn Cudd_zddDiff(dd: *mut CMgr, p: *mut CNode, q: *mut CNode) -> *mut CNode;
    fn Cudd_zddProduct(dd: *mut CMgr, p: *mut CNode, q: *mut CNode) -> *mut CNode;
    fn Cudd_zddUnateProduct(dd: *mut CMgr, p: *mut CNode, q: *mut CNode) -> *mut CNode;
    fn Cudd_zddWeakDiv(dd: *mut CMgr, p: *mut CNode, q: *mut CNode) -> *mut CNode;
    fn Cudd_zddDivide(dd: *mut CMgr, p: *mut CNode, q: *mut CNode) -> *mut CNode;
    fn Cudd_zddIte(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, h: *mut CNode) -> *mut CNode;
    fn Cudd_zddChange(dd: *mut CMgr, p: *mut CNode, v: c_int) -> *mut CNode;
    fn Cudd_zddSubset0(dd: *mut CMgr, p: *mut CNode, v: c_int) -> *mut CNode;
    fn Cudd_zddSubset1(dd: *mut CMgr, p: *mut CNode, v: c_int) -> *mut CNode;
    fn Cudd_zddIsop(dd: *mut CMgr, l: *mut CNode, u: *mut CNode, zi: *mut *mut CNode) -> *mut CNode;
    fn Cudd_zddComplement(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_zddPortToBdd(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_zddVarsFromBddVars(dd: *mut CMgr, m: c_int) -> c_int;
}

/// BDD variables; the ZDD variables are 2N (two per BDD variable, as
/// `Cudd_zddVarsFromBddVars(dd, 2)` makes them, so that `Cudd_zddIsop` works).
const N: usize = 6;

/// Operations whose clean-up code releases too little in C (reproduced by
/// the port). Their leak is accepted if C and Rust leak the same count.
/// * `AddPermute`: `cuddAddPermuteRecur` returns NULL without releasing `T`
///   and `E` when `cuddUniqueInter` fails (mutation study, C defect 3).
/// * `TimesPlus`: `Cudd_addTimesPlus` releases `tmp` but not the partial
///   `cube` when `Cudd_addIte` fails (V-gaps).
/// * `ZDivide`: `cuddZddDivide` does not release `r` when the recursive
///   call for `q` or `cuddZddIntersect(r, q)` fails (V-gaps).
const C_LEAKS: &[&str] = &["AddPermute", "TimesPlus", "ZDivide"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Bdd,
    Zdd,
    /// Two results: a BDD and a ZDD (`Cudd_zddIsop`).
    BddZdd,
    /// A vector of N BDDs (`Cudd_bddCharToVect`).
    Vec,
}

#[derive(Clone, Copy, Debug)]
enum Op {
    And,
    Or,
    Xor,
    Ite,
    Exist,
    Univ,
    XorExist,
    AndAbs,
    BoolDiff,
    Compose,
    VectorCompose,
    Permute,
    Swap,
    Constrain,
    Restrict,
    LiCompaction,
    Minimize,
    NpAnd,
    Squeeze,
    Interpolate,
    Isop,
    CharToVect,
    BddToAdd,
    Apply(DdAop),
    Log,
    Negate,
    Cmpl,
    AddIte,
    AddConstrain,
    AddRestrict,
    AddExist,
    AddUniv,
    AddOrAbs,
    AddCompose,
    AddVectorCompose,
    AddGeneralVectorCompose,
    AddPermute,
    MatrixMultiply,
    TimesPlus,
    Triangle,
    BddPattern,
    BddThreshold,
    ZUnion,
    ZIntersect,
    ZDiff,
    ZProduct,
    ZUnateProduct,
    ZWeakDiv,
    ZDivide,
    ZIte,
    ZChange,
    ZSubset0,
    ZSubset1,
    ZIsop,
    ZPortToBdd,
    /// `Cudd_bddIthVar(N + 2)`: three new variables (`cuddResizeTableIndex`
    /// and its restore path when a projection function cannot be made).
    NewVars,
    /// `Cudd_bddNewVarAtLevel(2)`: `cuddInsertSubtables` and its restore path
    /// (mutation study round 2, N020).
    NewVarAtLevel,
    /// `Cudd_bddMaximallyExpand` of a minterm of `a | c` (round 2, N144).
    MaximallyExpand,
    /// `Cudd_zddComplement` of the cover `P` (round 2).
    ZComplement,
}

fn kind(op: Op) -> Kind {
    use Op::*;
    match op {
        ZUnion | ZIntersect | ZDiff | ZProduct | ZUnateProduct | ZWeakDiv | ZDivide | ZIte | ZChange | ZSubset0
        | ZSubset1 | ZComplement => Kind::Zdd,
        ZIsop => Kind::BddZdd,
        CharToVect => Kind::Vec,
        _ => Kind::Bdd,
    }
}

fn name(op: Op) -> String {
    format!("{:?}", op)
}

const ALL_OPS: &[Op] = &[
    Op::And,
    Op::Or,
    Op::Xor,
    Op::Ite,
    Op::Exist,
    Op::Univ,
    Op::XorExist,
    Op::AndAbs,
    Op::BoolDiff,
    Op::Compose,
    Op::VectorCompose,
    Op::Permute,
    Op::Swap,
    Op::Constrain,
    Op::Restrict,
    Op::LiCompaction,
    Op::Minimize,
    Op::NpAnd,
    Op::Squeeze,
    Op::Interpolate,
    Op::Isop,
    Op::CharToVect,
    Op::BddToAdd,
    Op::Apply(DdAop::Plus),
    Op::Apply(DdAop::Times),
    Op::Apply(DdAop::Minus),
    Op::Apply(DdAop::Maximum),
    Op::Apply(DdAop::Agreement),
    Op::Log,
    Op::Negate,
    Op::Cmpl,
    Op::AddIte,
    Op::AddConstrain,
    Op::AddRestrict,
    Op::AddExist,
    Op::AddUniv,
    Op::AddOrAbs,
    Op::AddCompose,
    Op::AddVectorCompose,
    Op::AddGeneralVectorCompose,
    Op::AddPermute,
    Op::MatrixMultiply,
    Op::TimesPlus,
    Op::Triangle,
    Op::BddPattern,
    Op::BddThreshold,
    Op::ZUnion,
    Op::ZIntersect,
    Op::ZDiff,
    Op::ZProduct,
    Op::ZUnateProduct,
    Op::ZWeakDiv,
    Op::ZDivide,
    Op::ZIte,
    Op::ZChange,
    Op::ZSubset0,
    Op::ZSubset1,
    Op::ZIsop,
    Op::ZPortToBdd,
    Op::NewVars,
    Op::NewVarAtLevel,
    Op::MaximallyExpand,
    Op::ZComplement,
];

/// Operand pool indices (same layout on both sides).
mod ix {
    // 0..N: the N BDD variables
    pub const A: usize = super::N;
    pub const B: usize = A + 1;
    pub const C: usize = A + 2;
    pub const CUBE: usize = A + 3;
    pub const L: usize = A + 4; // a & b
    pub const U: usize = A + 5; // a | c
    pub const FA: usize = A + 6; // ADD of a
    pub const FB: usize = A + 7; // ADD of b
    pub const FV: usize = A + 8; // fa + 2 fb + 3: several leaf values
    pub const ACUBE: usize = A + 9; // ADD of cube
    pub const AX: usize = A + 10; // N ADD variables
    pub const FW: usize = AX + super::N; // x0 + x1 (ADD)
    pub const ZP: usize = FW + 1; // ZDD families
    pub const ZQ: usize = ZP + 1;
    pub const ZR: usize = ZP + 2;
    // ZP + 3: the ZDD base (the set {{}}) over all ZDD variables
    pub const END: usize = ZP + 4;
    pub fn is_zdd(i: usize) -> bool {
        (ZP..END).contains(&i)
    }
}

/// Deterministic generator (independent of Cudd_Random).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// The recipe for the operands, shared by both sides.
#[derive(Clone)]
struct Recipe {
    tables: [Vec<bool>; 3],
    cube: Vec<usize>,
    /// ZDD families: lists of sets of ZDD variables.
    fams: [Vec<Vec<usize>>; 3],
    x: i32,
    perm: Vec<i32>,
}

fn recipe(seed: u64) -> Recipe {
    let mut rng = Rng(seed | 1);
    let mut t = || (0..1usize << N).map(|_| rng.below(3) == 0).collect::<Vec<bool>>();
    let tables = [t(), t(), t()];
    let mut rng = Rng(seed.wrapping_mul(31) | 1);
    let cube = (0..N).filter(|_| rng.below(2) == 0).collect();
    let set = |rng: &mut Rng| -> Vec<usize> { (0..2 * N).filter(|_| rng.below(3) == 0).collect() };
    // P: random sets; Q shares three of P's sets (added last, so that P & Q
    // is not an intermediate family); R: a one-literal set that
    // divides a set of P (for the divisions).
    let p: Vec<Vec<usize>> = (0..6).map(|_| set(&mut rng)).collect();
    let q: Vec<Vec<usize>> = (0..3).map(|_| set(&mut rng)).chain(p[1..4].iter().cloned()).collect();
    let rr: Vec<Vec<usize>> = vec![p[0].iter().copied().rev().take(1).collect()];
    let fams = [p, q, rr];
    let x = rng.below(N) as i32;
    let mut perm: Vec<i32> = (0..N as i32).collect();
    for i in (1..N).rev() {
        perm.swap(i, rng.below(i + 1));
    }
    Recipe { tables, cube, fams, x, perm }
}

/// The minterm of `a | c` closest to "x0..x2 = 0, x3..x5 = 1", as phases for
/// `Cudd_bddComputeCube`: negative literals above positive ones, so that the
/// expansion joins a negative literal with a function that is not
/// complemented.
fn minterm_of_u(r: &Recipe) -> Vec<i32> {
    let u = |m: usize| r.tables[0][m] || r.tables[2][m];
    let m = (0..1usize << N).filter(|&m| u(m)).min_by_key(|m| (m ^ 0b111000).count_ones()).unwrap();
    (0..N).map(|i| ((m >> i) & 1) as i32).collect()
}

/// Outcome of one operation, compared between the two sides.
#[derive(Debug, PartialEq, Eq, Clone)]
struct Outcome {
    ok: bool,
    error: i32,
    keys: u32,
    dead: u32,
    zdd_nodes: i64,
    /// Number of BDD variables and unique-table slots (restored when new
    /// variables cannot be created).
    size: i32,
    slots: u32,
    /// DAG sizes of the results (if ok).
    sizes: Vec<i32>,
}

/// After the operands and results are released.
#[derive(Debug, PartialEq, Eq, Clone)]
struct Final {
    zero_ref: i32,
    debug_check: i32,
    check_keys: i32,
}

/*---------------------------------------------------------------------------*/
/* C side                                                                    */
/*---------------------------------------------------------------------------*/

struct CS {
    dd: *mut CMgr,
    p: Vec<*mut CNode>,
}

impl Drop for CS {
    fn drop(&mut self) {
        // SAFETY: the manager was created by Cudd_Init and is freed once.
        unsafe { ffi::Cudd_Quit(self.dd) }
    }
}

fn c_aop(op: DdAop) -> CAop {
    match op {
        DdAop::Plus => Cudd_addPlus,
        DdAop::Times => Cudd_addTimes,
        DdAop::Minus => Cudd_addMinus,
        DdAop::Maximum => Cudd_addMaximum,
        DdAop::Agreement => Cudd_addAgreement,
        _ => unreachable!(),
    }
}

impl CS {
    /// SAFETY of all calls below: `dd` is a live manager and every pool
    /// entry is a referenced node of it.
    fn new(r: &Recipe) -> CS {
        unsafe {
            let dd = ffi::Cudd_Init(N as c_uint, 0, 256, 4096, 0);
            assert!(!dd.is_null());
            let mut s = CS { dd, p: Vec::new() };
            for i in 0..N {
                let v = ffi::Cudd_bddIthVar(dd, i as c_int);
                ffi::Cudd_Ref(v);
                s.p.push(v);
            }
            assert_eq!(Cudd_zddVarsFromBddVars(dd, 2), 1);
            for t in &r.tables {
                let f = s.build(t, 0);
                s.p.push(f);
            }
            let mut cv: Vec<*mut CNode> = r.cube.iter().map(|&i| s.p[i]).collect();
            let cube = Cudd_bddComputeCube(dd, cv.as_mut_ptr(), std::ptr::null_mut(), cv.len() as c_int);
            ffi::Cudd_Ref(cube);
            s.p.push(cube);
            let l = ffi::Cudd_bddAnd(dd, s.p[ix::A], s.p[ix::B]);
            ffi::Cudd_Ref(l);
            s.p.push(l);
            let u = ffi::Cudd_bddOr(dd, s.p[ix::A], s.p[ix::C]);
            ffi::Cudd_Ref(u);
            s.p.push(u);
            let fa = Cudd_BddToAdd(dd, s.p[ix::A]);
            ffi::Cudd_Ref(fa);
            s.p.push(fa);
            let fb = Cudd_BddToAdd(dd, s.p[ix::B]);
            ffi::Cudd_Ref(fb);
            s.p.push(fb);
            let two = Cudd_addConst(dd, 2.0);
            ffi::Cudd_Ref(two);
            let t1 = Cudd_addApply(dd, Cudd_addTimes, fb, two);
            ffi::Cudd_Ref(t1);
            let three = Cudd_addConst(dd, 3.0);
            ffi::Cudd_Ref(three);
            let t2 = Cudd_addApply(dd, Cudd_addPlus, fa, three);
            ffi::Cudd_Ref(t2);
            let fv = Cudd_addApply(dd, Cudd_addPlus, t1, t2);
            ffi::Cudd_Ref(fv);
            for n in [two, t1, three, t2] {
                ffi::Cudd_RecursiveDeref(dd, n);
            }
            s.p.push(fv);
            let acube = Cudd_BddToAdd(dd, s.p[ix::CUBE]);
            ffi::Cudd_Ref(acube);
            s.p.push(acube);
            for i in 0..N {
                let v = Cudd_addIthVar(dd, i as c_int);
                ffi::Cudd_Ref(v);
                s.p.push(v);
            }
            let fw = Cudd_addApply(dd, Cudd_addPlus, s.p[ix::AX], s.p[ix::AX + 1]);
            ffi::Cudd_Ref(fw);
            s.p.push(fw);
            for fam in &r.fams {
                let z = s.family(fam);
                s.p.push(z);
            }
            let one = Cudd_ReadZddOne(dd, 0);
            ffi::Cudd_Ref(one);
            s.p.push(one);
            assert_eq!(s.p.len(), ix::END);
            s
        }
    }

    unsafe fn build(&mut self, t: &[bool], k: usize) -> *mut CNode {
        let dd = self.dd;
        if t.len() == 1 {
            let r = if t[0] { ffi::Cudd_ReadOne(dd) } else { ffi::Cudd_ReadLogicZero(dd) };
            ffi::Cudd_Ref(r);
            return r;
        }
        let lo: Vec<bool> = t.iter().step_by(2).copied().collect();
        let hi: Vec<bool> = t.iter().skip(1).step_by(2).copied().collect();
        let e = self.build(&lo, k + 1);
        let th = self.build(&hi, k + 1);
        let r = ffi::Cudd_bddIte(dd, self.p[k], th, e);
        ffi::Cudd_Ref(r);
        ffi::Cudd_RecursiveDeref(dd, th);
        ffi::Cudd_RecursiveDeref(dd, e);
        r
    }

    unsafe fn family(&mut self, fam: &[Vec<usize>]) -> *mut CNode {
        let dd = self.dd;
        let mut acc = ffi::Cudd_ReadZero(dd);
        ffi::Cudd_Ref(acc);
        for set in fam {
            let mut s = ffi::Cudd_ReadOne(dd); // the family {{}}
            ffi::Cudd_Ref(s);
            for &v in set {
                let t = Cudd_zddChange(dd, s, v as c_int);
                ffi::Cudd_Ref(t);
                Cudd_RecursiveDerefZdd(dd, s);
                s = t;
            }
            let u = Cudd_zddUnion(dd, acc, s);
            ffi::Cudd_Ref(u);
            Cudd_RecursiveDerefZdd(dd, acc);
            Cudd_RecursiveDerefZdd(dd, s);
            acc = u;
        }
        acc
    }

    /// Runs the operation; returns the referenced results.
    unsafe fn run(&mut self, op: Op, r: &Recipe) -> Option<Vec<*mut CNode>> {
        use Op::*;
        let dd = self.dd;
        let p = &self.p;
        let g = |i: usize| p[i];
        let mut bvec: Vec<*mut CNode> = (0..N).map(|i| p[(i + 1) % N]).collect();
        bvec[0] = p[ix::B];
        let mut avec: Vec<*mut CNode> = (0..N).map(|i| p[ix::AX + (i + 1) % N]).collect();
        avec[0] = p[ix::FB];
        let mut perm = r.perm.clone();
        let one = |n: *mut CNode| if n.is_null() { None } else { Some(vec![n]) };
        let res = match op {
            And => one(ffi::Cudd_bddAnd(dd, g(ix::B), g(ix::C))),
            Or => one(ffi::Cudd_bddOr(dd, g(ix::B), g(ix::C))),
            Xor => one(ffi::Cudd_bddXor(dd, g(ix::A), g(ix::B))),
            Ite => one(ffi::Cudd_bddIte(dd, g(ix::A), g(ix::B), g(ix::C))),
            Exist => one(Cudd_bddExistAbstract(dd, g(ix::A), g(ix::CUBE))),
            Univ => one(Cudd_bddUnivAbstract(dd, g(ix::A), g(ix::CUBE))),
            XorExist => one(Cudd_bddXorExistAbstract(dd, g(ix::A), g(ix::B), g(ix::CUBE))),
            AndAbs => one(Cudd_bddAndAbstract(dd, g(ix::A), g(ix::B), g(ix::CUBE))),
            BoolDiff => one(Cudd_bddBooleanDiff(dd, g(ix::A), r.x)),
            Compose => one(Cudd_bddCompose(dd, g(ix::A), g(ix::B), r.x)),
            VectorCompose => one(Cudd_bddVectorCompose(dd, g(ix::A), bvec.as_mut_ptr())),
            Permute => one(Cudd_bddPermute(dd, g(ix::A), perm.as_mut_ptr())),
            Swap => {
                let mut x: Vec<*mut CNode> = (0..N / 2).map(|i| p[i]).collect();
                let mut y: Vec<*mut CNode> = (N / 2..N).map(|i| p[i]).collect();
                one(Cudd_bddSwapVariables(dd, g(ix::A), x.as_mut_ptr(), y.as_mut_ptr(), (N / 2) as c_int))
            }
            Constrain => one(Cudd_bddConstrain(dd, g(ix::A), g(ix::U))),
            Restrict => one(Cudd_bddRestrict(dd, g(ix::A), g(ix::U))),
            LiCompaction => one(Cudd_bddLICompaction(dd, g(ix::A), g(ix::U))),
            Minimize => one(Cudd_bddMinimize(dd, g(ix::A), g(ix::U))),
            NpAnd => one(Cudd_bddNPAnd(dd, g(ix::A), g(ix::C))),
            Squeeze => one(Cudd_bddSqueeze(dd, g(ix::L), g(ix::U))),
            Interpolate => one(Cudd_bddInterpolate(dd, g(ix::L), g(ix::U))),
            NewVars => one(ffi::Cudd_bddIthVar(dd, N as c_int + 2)),
            ZComplement => one(Cudd_zddComplement(dd, g(ix::ZP))),
            NewVarAtLevel => one(Cudd_bddNewVarAtLevel(dd, 2)),
            MaximallyExpand => {
                let mut ph = minterm_of_u(r);
                let mut v: Vec<*mut CNode> = p[..N].to_vec();
                let lb = Cudd_bddComputeCube(dd, v.as_mut_ptr(), ph.as_mut_ptr(), N as c_int);
                if lb.is_null() {
                    return None;
                }
                ffi::Cudd_Ref(lb);
                let e = Cudd_bddMaximallyExpand(dd, lb, ffi::Cudd_ReadOne(dd), g(ix::U));
                if !e.is_null() {
                    ffi::Cudd_Ref(e);
                }
                ffi::Cudd_RecursiveDeref(dd, lb);
                if !e.is_null() {
                    Cudd_Deref(e);
                }
                one(e)
            }
            Isop => one(Cudd_bddIsop(dd, g(ix::L), g(ix::U))),
            CharToVect => {
                let v = Cudd_bddCharToVect(dd, g(ix::A));
                if v.is_null() {
                    None
                } else {
                    let out: Vec<*mut CNode> = (0..N).map(|i| *v.add(i)).collect();
                    libc_free(v as *mut std::ffi::c_void);
                    // Cudd_bddCharToVect returns referenced nodes.
                    for &n in &out {
                        Cudd_Deref(n);
                    }
                    Some(out)
                }
            }
            BddToAdd => one(Cudd_BddToAdd(dd, g(ix::C))),
            Apply(a) => one(Cudd_addApply(dd, c_aop(a), g(apply_lhs(a)), g(ix::FB))),
            Log => one(Cudd_addMonadicApply(dd, Cudd_addLog as CMaop, g(ix::FV))),
            Negate => one(Cudd_addNegate(dd, g(ix::FV))),
            Cmpl => one(Cudd_addCmpl(dd, g(ix::FW))),
            AddIte => one(Cudd_addIte(dd, g(ix::FA), g(ix::FV), g(ix::FB))),
            AddConstrain => one(Cudd_addConstrain(dd, g(ix::FV), g(ix::FA))),
            AddRestrict => one(Cudd_addRestrict(dd, g(ix::FV), g(ix::FA))),
            AddExist => one(Cudd_addExistAbstract(dd, g(ix::FV), g(ix::ACUBE))),
            AddUniv => one(Cudd_addUnivAbstract(dd, g(ix::FV), g(ix::ACUBE))),
            AddOrAbs => one(Cudd_addOrAbstract(dd, g(ix::FA), g(ix::ACUBE))),
            AddCompose => one(Cudd_addCompose(dd, g(ix::FV), g(ix::FB), r.x)),
            AddVectorCompose => one(Cudd_addVectorCompose(dd, g(ix::FV), avec.as_mut_ptr())),
            AddGeneralVectorCompose => {
                let mut off: Vec<*mut CNode> = (0..N).map(|i| p[ix::AX + (i + 2) % N]).collect();
                off[1] = p[ix::FA];
                one(Cudd_addGeneralVectorCompose(dd, g(ix::FV), avec.as_mut_ptr(), off.as_mut_ptr()))
            }
            AddPermute => one(Cudd_addPermute(dd, g(ix::FV), perm.as_mut_ptr())),
            MatrixMultiply | TimesPlus | Triangle => {
                let mut z: Vec<*mut CNode> = (0..2).map(|i| p[ix::AX + i]).collect();
                let f = match op {
                    MatrixMultiply => Cudd_addMatrixMultiply,
                    TimesPlus => Cudd_addTimesPlus,
                    _ => Cudd_addTriangle,
                };
                one(f(dd, g(ix::FV), g(ix::FB), z.as_mut_ptr(), 2))
            }
            BddPattern => one(Cudd_addBddPattern(dd, g(ix::FW))),
            BddThreshold => one(Cudd_addBddThreshold(dd, g(ix::FV), 4.0)),
            ZUnion => one(Cudd_zddUnion(dd, g(ix::ZP), g(ix::ZQ))),
            ZIntersect => one(Cudd_zddIntersect(dd, g(ix::ZP), g(ix::ZQ))),
            ZDiff => one(Cudd_zddDiff(dd, g(ix::ZP), g(ix::ZQ))),
            ZProduct => one(Cudd_zddProduct(dd, g(ix::ZP), g(ix::ZQ))),
            ZUnateProduct => one(Cudd_zddUnateProduct(dd, g(ix::ZP), g(ix::ZQ))),
            ZWeakDiv => one(Cudd_zddWeakDiv(dd, g(ix::ZP), g(ix::ZR))),
            ZDivide => one(Cudd_zddDivide(dd, g(ix::ZP), g(ix::ZR))),
            ZIte => one(Cudd_zddIte(dd, g(ix::ZP), g(ix::ZQ), g(ix::ZR))),
            ZChange => one(Cudd_zddChange(dd, g(ix::ZP), 2 * r.x)),
            ZSubset0 => one(Cudd_zddSubset0(dd, g(ix::ZP), 2 * r.x)),
            ZSubset1 => one(Cudd_zddSubset1(dd, g(ix::ZQ), 2 * r.x + 1)),
            ZIsop => {
                let mut zi: *mut CNode = std::ptr::null_mut();
                let b = Cudd_zddIsop(dd, g(ix::L), g(ix::U), &mut zi);
                if b.is_null() {
                    None
                } else {
                    Some(vec![b, zi])
                }
            }
            ZPortToBdd => one(Cudd_zddPortToBdd(dd, g(ix::ZP))),
        };
        if let Some(v) = &res {
            for &n in v {
                ffi::Cudd_Ref(n);
            }
        }
        res
    }

    unsafe fn outcome(&mut self, op: Op, res: &Option<Vec<*mut CNode>>) -> Outcome {
        let dd = self.dd;
        let sizes = match res {
            None => vec![],
            Some(v) => v
                .iter()
                .enumerate()
                .map(|(i, &n)| if is_zdd_result(op, i) { Cudd_zddDagSize(n) } else { ffi::Cudd_DagSize(n) })
                .collect(),
        };
        Outcome {
            ok: res.is_some(),
            error: ffi::Cudd_ReadErrorCode(dd),
            keys: ffi::Cudd_ReadKeys(dd),
            dead: ffi::Cudd_ReadDead(dd),
            zdd_nodes: Cudd_zddReadNodeCount(dd) as i64,
            size: ffi::Cudd_ReadSize(dd),
            slots: ffi::Cudd_ReadSlots(dd),
            sizes,
        }
    }

    unsafe fn release(&mut self, op: Op, res: Option<Vec<*mut CNode>>) {
        if let Some(v) = res {
            for (i, n) in v.into_iter().enumerate() {
                if is_zdd_result(op, i) {
                    Cudd_RecursiveDerefZdd(self.dd, n);
                } else {
                    ffi::Cudd_RecursiveDeref(self.dd, n);
                }
            }
        }
    }

    unsafe fn finish(&mut self) -> Final {
        let dd = self.dd;
        for (i, n) in std::mem::take(&mut self.p).into_iter().enumerate() {
            if ix::is_zdd(i) {
                Cudd_RecursiveDerefZdd(dd, n);
            } else {
                ffi::Cudd_RecursiveDeref(dd, n);
            }
        }
        Final {
            zero_ref: Cudd_CheckZeroRef(dd),
            debug_check: c_quiet(dd, || ffi::Cudd_DebugCheck(dd)),
            check_keys: c_check_keys(dd),
        }
    }
}

extern "C" {
    #[link_name = "free"]
    fn libc_free(p: *mut std::ffi::c_void);
    fn fopen(path: *const std::os::raw::c_char, mode: *const std::os::raw::c_char) -> *mut ffi::FILE;
    fn fclose(f: *mut ffi::FILE) -> c_int;
    fn Cudd_ReadStderr(dd: *mut CMgr) -> *mut ffi::FILE;
    fn Cudd_SetStderr(dd: *mut CMgr, f: *mut ffi::FILE);
}

/// `Cudd_CheckKeys` prints statistics on the manager's stdout: send them to
/// /dev/null.
unsafe fn c_check_keys(dd: *mut CMgr) -> c_int {
    c_quiet(dd, || Cudd_CheckKeys(dd))
}

/// Runs `f` with the manager's stdout and stderr sent to /dev/null.
unsafe fn c_quiet<T>(dd: *mut CMgr, f: impl FnOnce() -> T) -> T {
    let null = fopen(c"/dev/null".as_ptr(), c"w".as_ptr());
    assert!(!null.is_null());
    let (out, err) = (ffi::Cudd_ReadStdout(dd), Cudd_ReadStderr(dd));
    ffi::Cudd_SetStdout(dd, null);
    Cudd_SetStderr(dd, null);
    let r = f();
    ffi::Cudd_SetStdout(dd, out);
    Cudd_SetStderr(dd, err);
    fclose(null);
    r
}

/// First operand of `Cudd_addApply` (FV dominates FB, so the maximum would
/// create no node, and they never agree).
fn apply_lhs(a: DdAop) -> usize {
    if matches!(a, DdAop::Maximum | DdAop::Agreement) {
        ix::FA
    } else {
        ix::FV
    }
}

fn is_zdd_result(op: Op, i: usize) -> bool {
    match kind(op) {
        Kind::Zdd => true,
        Kind::BddZdd => i == 1,
        _ => false,
    }
}

/*---------------------------------------------------------------------------*/
/* Rust side                                                                 */
/*---------------------------------------------------------------------------*/

struct RS {
    dd: DdManager,
    p: Vec<DdNode>,
}

impl RS {
    fn new(r: &Recipe) -> RS {
        let dd = DdManager::init(N as u32, 0, 256, 4096, 0).unwrap();
        let mut s = RS { dd, p: Vec::new() };
        for i in 0..N {
            let v = s.dd.bdd_ith_var(i as i32).unwrap();
            s.dd.ref_(v);
            s.p.push(v);
        }
        assert_eq!(s.dd.zdd_vars_from_bdd_vars(2), 1);
        for t in &r.tables {
            let f = s.build(t, 0);
            s.p.push(f);
        }
        let cv: Vec<DdNode> = r.cube.iter().map(|&i| s.p[i]).collect();
        let cube = s.dd.bdd_compute_cube(&cv, None, cv.len() as i32).unwrap();
        s.push(cube);
        let l = s.dd.bdd_and(s.p[ix::A], s.p[ix::B]).unwrap();
        s.push(l);
        let u = s.dd.bdd_or(s.p[ix::A], s.p[ix::C]).unwrap();
        s.push(u);
        let fa = s.dd.bdd_to_add(s.p[ix::A]).unwrap();
        s.push(fa);
        let fb = s.dd.bdd_to_add(s.p[ix::B]).unwrap();
        s.push(fb);
        let dd = &mut s.dd;
        let two = dd.add_const(2.0).unwrap();
        dd.ref_(two);
        let t1 = dd.add_apply(DdAop::Times, fb, two).unwrap();
        dd.ref_(t1);
        let three = dd.add_const(3.0).unwrap();
        dd.ref_(three);
        let t2 = dd.add_apply(DdAop::Plus, fa, three).unwrap();
        dd.ref_(t2);
        let fv = dd.add_apply(DdAop::Plus, t1, t2).unwrap();
        dd.ref_(fv);
        for n in [two, t1, three, t2] {
            dd.recursive_deref(n);
        }
        s.p.push(fv);
        let acube = s.dd.bdd_to_add(s.p[ix::CUBE]).unwrap();
        s.push(acube);
        for i in 0..N {
            let v = s.dd.add_ith_var(i as i32).unwrap();
            s.push(v);
        }
        let fw = s.dd.add_apply(DdAop::Plus, s.p[ix::AX], s.p[ix::AX + 1]).unwrap();
        s.push(fw);
        for fam in &r.fams {
            let z = s.family(fam);
            s.p.push(z);
        }
        let one = s.dd.read_zdd_one(0).unwrap();
        s.push(one);
        assert_eq!(s.p.len(), ix::END);
        s
    }

    fn push(&mut self, n: DdNode) {
        self.dd.ref_(n);
        self.p.push(n);
    }

    fn build(&mut self, t: &[bool], k: usize) -> DdNode {
        if t.len() == 1 {
            let r = if t[0] { self.dd.read_one() } else { self.dd.read_logic_zero() };
            self.dd.ref_(r);
            return r;
        }
        let lo: Vec<bool> = t.iter().step_by(2).copied().collect();
        let hi: Vec<bool> = t.iter().skip(1).step_by(2).copied().collect();
        let e = self.build(&lo, k + 1);
        let th = self.build(&hi, k + 1);
        let r = self.dd.bdd_ite(self.p[k], th, e).unwrap();
        self.dd.ref_(r);
        self.dd.recursive_deref(th);
        self.dd.recursive_deref(e);
        r
    }

    fn family(&mut self, fam: &[Vec<usize>]) -> DdNode {
        let dd = &mut self.dd;
        let mut acc = dd.read_zero();
        dd.ref_(acc);
        for set in fam {
            let mut s = dd.read_one(); // the family {{}}
            dd.ref_(s);
            for &v in set {
                let t = dd.zdd_change(s, v as i32).unwrap();
                dd.ref_(t);
                dd.recursive_deref_zdd(s);
                s = t;
            }
            let u = dd.zdd_union(acc, s).unwrap();
            dd.ref_(u);
            dd.recursive_deref_zdd(acc);
            dd.recursive_deref_zdd(s);
            acc = u;
        }
        acc
    }

    fn run(&mut self, op: Op, r: &Recipe) -> Option<Vec<DdNode>> {
        use Op::*;
        let dd = &mut self.dd;
        let p = &self.p;
        let g = |i: usize| p[i];
        let mut bvec: Vec<DdNode> = (0..N).map(|i| p[(i + 1) % N]).collect();
        bvec[0] = p[ix::B];
        let mut avec: Vec<DdNode> = (0..N).map(|i| p[ix::AX + (i + 1) % N]).collect();
        avec[0] = p[ix::FB];
        let one = |n: Option<DdNode>| n.map(|n| vec![n]);
        let res = match op {
            And => one(dd.bdd_and(g(ix::B), g(ix::C))),
            Or => one(dd.bdd_or(g(ix::B), g(ix::C))),
            Xor => one(dd.bdd_xor(g(ix::A), g(ix::B))),
            Ite => one(dd.bdd_ite(g(ix::A), g(ix::B), g(ix::C))),
            Exist => one(dd.bdd_exist_abstract(g(ix::A), g(ix::CUBE))),
            Univ => one(dd.bdd_univ_abstract(g(ix::A), g(ix::CUBE))),
            XorExist => one(dd.bdd_xor_exist_abstract(g(ix::A), g(ix::B), g(ix::CUBE))),
            AndAbs => one(dd.bdd_and_abstract(g(ix::A), g(ix::B), g(ix::CUBE))),
            BoolDiff => one(dd.bdd_boolean_diff(g(ix::A), r.x)),
            Compose => one(dd.bdd_compose(g(ix::A), g(ix::B), r.x)),
            VectorCompose => one(dd.bdd_vector_compose(g(ix::A), &bvec)),
            Permute => one(dd.bdd_permute(g(ix::A), &r.perm)),
            Swap => {
                let x: Vec<DdNode> = (0..N / 2).map(|i| p[i]).collect();
                let y: Vec<DdNode> = (N / 2..N).map(|i| p[i]).collect();
                one(dd.bdd_swap_variables(g(ix::A), &x, &y, (N / 2) as i32))
            }
            Constrain => one(dd.bdd_constrain(g(ix::A), g(ix::U))),
            Restrict => one(dd.bdd_restrict(g(ix::A), g(ix::U))),
            LiCompaction => one(dd.bdd_li_compaction(g(ix::A), g(ix::U))),
            Minimize => one(dd.bdd_minimize(g(ix::A), g(ix::U))),
            NpAnd => one(dd.bdd_np_and(g(ix::A), g(ix::C))),
            Squeeze => one(dd.bdd_squeeze(g(ix::L), g(ix::U))),
            Interpolate => one(dd.bdd_interpolate(g(ix::L), g(ix::U))),
            NewVars => one(dd.bdd_ith_var(N as i32 + 2)),
            ZComplement => one(dd.zdd_complement(g(ix::ZP))),
            NewVarAtLevel => one(dd.bdd_new_var_at_level(2)),
            MaximallyExpand => {
                let lb = dd.bdd_compute_cube(&p[..N], Some(&minterm_of_u(r)), N as i32)?;
                dd.ref_(lb);
                let one_ = dd.read_one();
                let e = dd.bdd_maximally_expand(lb, one_, p[ix::U]);
                if let Some(e) = e {
                    dd.ref_(e);
                }
                dd.recursive_deref(lb);
                if let Some(e) = e {
                    dd.deref(e);
                }
                one(e)
            }
            Isop => one(dd.bdd_isop(g(ix::L), g(ix::U))),
            CharToVect => dd.bdd_char_to_vect(g(ix::A)).map(|v| {
                for &n in &v {
                    dd.deref(n);
                }
                v
            }),
            BddToAdd => one(dd.bdd_to_add(g(ix::C))),
            Apply(a) => one(dd.add_apply(a, g(apply_lhs(a)), g(ix::FB))),
            Log => one(dd.add_monadic_apply(DdMaop::Log, g(ix::FV))),
            Negate => one(dd.add_negate(g(ix::FV))),
            Cmpl => one(dd.add_cmpl(g(ix::FW))),
            AddIte => one(dd.add_ite(g(ix::FA), g(ix::FV), g(ix::FB))),
            AddConstrain => one(dd.add_constrain(g(ix::FV), g(ix::FA))),
            AddRestrict => one(dd.add_restrict(g(ix::FV), g(ix::FA))),
            AddExist => one(dd.add_exist_abstract(g(ix::FV), g(ix::ACUBE))),
            AddUniv => one(dd.add_univ_abstract(g(ix::FV), g(ix::ACUBE))),
            AddOrAbs => one(dd.add_or_abstract(g(ix::FA), g(ix::ACUBE))),
            AddCompose => one(dd.add_compose(g(ix::FV), g(ix::FB), r.x)),
            AddVectorCompose => one(dd.add_vector_compose(g(ix::FV), &avec)),
            AddGeneralVectorCompose => {
                let mut off: Vec<DdNode> = (0..N).map(|i| p[ix::AX + (i + 2) % N]).collect();
                off[1] = p[ix::FA];
                one(dd.add_general_vector_compose(g(ix::FV), &avec, &off))
            }
            AddPermute => one(dd.add_permute(g(ix::FV), &r.perm)),
            MatrixMultiply => one(dd.add_matrix_multiply(g(ix::FV), g(ix::FB), &p[ix::AX..ix::AX + 2], 2)),
            TimesPlus => one(dd.add_times_plus(g(ix::FV), g(ix::FB), &p[ix::AX..ix::AX + 2], 2)),
            Triangle => one(dd.add_triangle(g(ix::FV), g(ix::FB), &p[ix::AX..ix::AX + 2], 2)),
            BddPattern => one(dd.add_bdd_pattern(g(ix::FW))),
            BddThreshold => one(dd.add_bdd_threshold(g(ix::FV), 4.0)),
            ZUnion => one(dd.zdd_union(g(ix::ZP), g(ix::ZQ))),
            ZIntersect => one(dd.zdd_intersect(g(ix::ZP), g(ix::ZQ))),
            ZDiff => one(dd.zdd_diff(g(ix::ZP), g(ix::ZQ))),
            ZProduct => one(dd.zdd_product(g(ix::ZP), g(ix::ZQ))),
            ZUnateProduct => one(dd.zdd_unate_product(g(ix::ZP), g(ix::ZQ))),
            ZWeakDiv => one(dd.zdd_weak_div(g(ix::ZP), g(ix::ZR))),
            ZDivide => one(dd.zdd_divide(g(ix::ZP), g(ix::ZR))),
            ZIte => one(dd.zdd_ite(g(ix::ZP), g(ix::ZQ), g(ix::ZR))),
            ZChange => one(dd.zdd_change(g(ix::ZP), 2 * r.x)),
            ZSubset0 => one(dd.zdd_subset0(g(ix::ZP), 2 * r.x)),
            ZSubset1 => one(dd.zdd_subset1(g(ix::ZQ), 2 * r.x + 1)),
            ZIsop => dd.zdd_isop(g(ix::L), g(ix::U)).map(|(b, z)| vec![b, z]),
            ZPortToBdd => one(dd.zdd_port_to_bdd(g(ix::ZP))),
        };
        if let Some(v) = &res {
            for &n in v {
                dd.ref_(n);
            }
        }
        res
    }

    fn outcome(&mut self, op: Op, res: &Option<Vec<DdNode>>) -> Outcome {
        let sizes = match res {
            None => vec![],
            Some(v) => v
                .iter()
                .enumerate()
                .map(|(i, &n)| if is_zdd_result(op, i) { self.dd.zdd_dag_size(n) } else { self.dd.dag_size(n) })
                .collect(),
        };
        Outcome {
            ok: res.is_some(),
            error: self.dd.read_error_code() as i32,
            keys: self.dd.read_keys(),
            dead: self.dd.read_dead(),
            zdd_nodes: self.dd.zdd_read_node_count(),
            size: self.dd.read_size(),
            slots: self.dd.read_slots(),
            sizes,
        }
    }

    fn release(&mut self, op: Op, res: Option<Vec<DdNode>>) {
        if let Some(v) = res {
            for (i, n) in v.into_iter().enumerate() {
                if is_zdd_result(op, i) {
                    self.dd.recursive_deref_zdd(n);
                } else {
                    self.dd.recursive_deref(n);
                }
            }
        }
    }

    fn finish(&mut self) -> Final {
        for (i, n) in std::mem::take(&mut self.p).into_iter().enumerate() {
            if ix::is_zdd(i) {
                self.dd.recursive_deref_zdd(n);
            } else {
                self.dd.recursive_deref(n);
            }
        }
        let old = self.dd.set_stdout(Box::new(std::io::sink()));
        let buf = Buf::default();
        let old_err = self.dd.set_stderr(Box::new(buf.clone()));
        let check_keys = self.dd.check_keys();
        let f = Final { zero_ref: self.dd.check_zero_ref(), debug_check: self.dd.debug_check(), check_keys };
        self.dd.set_stdout(old);
        self.dd.set_stderr(old_err);
        if (f.debug_check != 0 || f.check_keys != 0) && std::env::var("FI_TRACE").is_ok() {
            eprintln!("Rust DebugCheck/CheckKeys report:\n{}", String::from_utf8_lossy(&buf.0.borrow()));
        }
        f
    }
}

/*---------------------------------------------------------------------------*/
/* Driver                                                                    */
/*---------------------------------------------------------------------------*/

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Limit {
    /// Cut the free list after `keep` nodes and `Cudd_SetMaxLive(dd, 0)`.
    MaxLive(usize),
    /// `Cudd_SetMaxMemory(dd, memused - 1)`, after cutting the free list.
    MaxMemory(usize),
}

/// The constants (ADD leaves) that `op` creates, found by a probe run on the
/// Rust side. They are created before the fault is armed, so that no
/// allocation of a constant fails. Reason (C defect, reproduced by the
/// port): when `cuddUniqueConst` returns NULL inside the terminal case of
/// an `addApply`/`addMonadicApply` operator (e.g. `Cudd_addPlus` of two
/// constants), `cuddAddApplyRecur` reads the NULL as "no terminal case" and
/// recurses into the constants' children: C crashes (SIGSEGV,
/// `verif/apply_const_oom.c`), the port overflows its stack.
fn new_constants(op: Op, r: &Recipe) -> Vec<f64> {
    let mut rs = RS::new(r);
    let before: std::collections::HashSet<u64> = rs.dd.fault_constant_values().iter().map(|v| v.to_bits()).collect();
    let res = rs.run(op, r);
    assert!(res.is_some(), "{:?}: probe run failed", op);
    let mut out = Vec::new();
    for v in rs.dd.fault_constant_values() {
        if !before.contains(&v.to_bits()) {
            out.push(v);
        }
    }
    rs.release(op, res);
    out
}

type CHook = unsafe extern "C" fn(*mut CMgr, *const std::os::raw::c_char, *mut std::ffi::c_void) -> c_int;
const CUDD_POST_GC_HOOK: c_int = 1;
extern "C" {
    fn Cudd_AddHook(dd: *mut CMgr, f: CHook, w: c_int) -> c_int;
    fn Cudd_RemoveHook(dd: *mut CMgr, f: CHook, w: c_int) -> c_int;
}

/// Post-GC hooks of the max-memory cases: a garbage collection puts every
/// unreferenced node back on the free list; the hooks empty it again, so the
/// allocation that triggered the collection fails with
/// CUDD_MAX_MEM_EXCEEDED (memory in use > limit, free list empty).
unsafe extern "C" fn c_cut_all(dd: *mut CMgr, _: *const std::os::raw::c_char, _: *mut std::ffi::c_void) -> c_int {
    fault_truncate_free_list(dd, 0);
    1
}
fn r_cut_all(dd: &mut DdManager, _: &str, _: usize) -> i32 {
    dd.fault_truncate_free_list(0);
    1
}

/// One (operation, limit) case on both sides. Returns whether the operation
/// failed (on both sides) under the limit.
fn case(op: Op, r: &Recipe, lim: Limit, ctx: &str) -> bool {
    if std::env::var("FI_TRACE").is_ok() {
        eprintln!("case {}", ctx);
    }
    let consts = new_constants(op, r);
    let mut c = CS::new(r);
    let mut rs = RS::new(r);
    // The constants the operation creates exist beforehand (see
    // `new_constants`).
    for &v in &consts {
        // SAFETY: c.dd is live.
        unsafe {
            let n = Cudd_addConst(c.dd, v);
            ffi::Cudd_Ref(n);
            c.p.push(n);
        }
        let n = rs.dd.add_const(v).unwrap();
        rs.push(n);
    }
    // SAFETY: c.dd is live.
    let cfree = unsafe { fault_free_list_len(c.dd) };
    let rfree = rs.dd.fault_free_list_len();
    assert_eq!(cfree, rfree, "{}: free-list length after building the operands", ctx);
    let (cmax_live, cmax_mem) = unsafe { (Cudd_ReadMaxLive(c.dd), Cudd_ReadMaxMemory(c.dd)) };
    let (rmax_live, rmax_mem) = (rs.dd.read_max_live(), rs.dd.read_max_memory());
    // SAFETY: as above.
    unsafe {
        match lim {
            Limit::MaxLive(keep) => {
                fault_truncate_free_list(c.dd, keep);
                Cudd_SetMaxLive(c.dd, 0);
            }
            Limit::MaxMemory(keep) => {
                fault_truncate_free_list(c.dd, keep);
                Cudd_SetMaxMemory(c.dd, ffi::Cudd_ReadMemoryInUse(c.dd) - 1);
                assert_eq!(Cudd_AddHook(c.dd, c_cut_all, CUDD_POST_GC_HOOK), 1);
            }
        }
    }
    match lim {
        Limit::MaxLive(keep) => {
            rs.dd.fault_truncate_free_list(keep);
            rs.dd.set_max_live(0);
        }
        Limit::MaxMemory(keep) => {
            rs.dd.fault_truncate_free_list(keep);
            let m = rs.dd.read_memory_in_use() - 1;
            rs.dd.set_max_memory(m);
            assert_eq!(rs.dd.add_hook(r_cut_all, cudd::CuddHookType::PostGcHook), 1);
        }
    }
    // SAFETY: as above.
    let cres = unsafe { c.run(op, r) };
    let rres = rs.run(op, r);
    let co = unsafe { c.outcome(op, &cres) };
    let ro = rs.outcome(op, &rres);
    let failed = !ro.ok;
    // Deviation (port bug fix, zdd_funcs.rs `cudd_zdd_get_cofactors2`): on
    // its error path C's cuddZddGetCofactors2 calls Cudd_RecursiveDerefZdd on
    // the unreferenced `*f1`, dropping a reference it does not own (and
    // possibly freeing live nodes); the port references `f1` first. After a
    // failure of an operation that uses it, node and reference counts differ.
    let cof2 = failed && matches!(op, Op::ZDivide);
    // Deviation (CD-171, table.rs `dd_resize_table`): when the creation of the three variables fails, C removes the
    // `drift` variables it has made, but still counts them, as dead nodes.
    let drift = if failed && matches!(op, Op::NewVars) { co.keys - ro.keys } else { 0 };
    assert!(drift < 3, "{}: outcome C vs Rust", ctx);
    let as_in_c = |mut o: Outcome| {
        o.keys += drift;
        o.dead += drift;
        o
    };
    if cof2 {
        assert_eq!((co.ok, co.error), (ro.ok, ro.error), "{}: outcome C vs Rust", ctx);
    } else {
        assert_eq!(co, as_in_c(ro.clone()), "{}: outcome C vs Rust", ctx);
    }
    if failed {
        let want = match lim {
            Limit::MaxLive(_) => cudd::CuddErrorType::TooManyNodes as i32,
            Limit::MaxMemory(_) => cudd::CuddErrorType::MaxMemExceeded as i32,
        };
        assert_eq!(ro.error, want, "{}: error code", ctx);
    }
    if let Limit::MaxMemory(_) = lim {
        // SAFETY: c.dd is live.
        unsafe { Cudd_RemoveHook(c.dd, c_cut_all, CUDD_POST_GC_HOOK) };
        rs.dd.remove_hook(r_cut_all, cudd::CuddHookType::PostGcHook);
    }
    unsafe {
        c.release(op, cres);
        Cudd_SetMaxLive(c.dd, cmax_live);
        Cudd_SetMaxMemory(c.dd, cmax_mem);
        Cudd_ClearErrorCode(c.dd);
    }
    rs.release(op, rres);
    rs.dd.set_max_live(rmax_live);
    rs.dd.set_max_memory(rmax_mem);
    rs.dd.clear_error_code();
    // With the limits lifted, the same operation must succeed and agree.
    let cres = unsafe { c.run(op, r) };
    let rres = rs.run(op, r);
    let co = unsafe { c.outcome(op, &cres) };
    let ro = rs.outcome(op, &rres);
    if cof2 {
        assert_eq!((co.ok, &co.sizes), (ro.ok, &ro.sizes), "{}: outcome after lifting the limit", ctx);
    } else {
        assert_eq!(co, as_in_c(ro.clone()), "{}: outcome after lifting the limit", ctx);
    }
    assert!(ro.ok, "{}: the operation fails without a limit", ctx);
    unsafe { c.release(op, cres) };
    rs.release(op, rres);
    let cf = unsafe { c.finish() };
    let rf = rs.finish();
    if cof2 {
        // See above: C's reference counts are off after the failure.
    } else {
        assert_eq!(cf, rf, "{}: zero-ref / DebugCheck / CheckKeys C vs Rust", ctx);
    }
    // C defect (reproduced): cuddUniqueInterZdd and cuddUniqueConst count the
    // new node in `keys` before calling cuddAllocNode and do not undo it when
    // the allocation fails, so after a failed ZDD operation DebugCheck and
    // CheckKeys report "wrong number of keys" on both sides.
    if !(failed && matches!(kind(op), Kind::Zdd | Kind::BddZdd)) {
        assert_eq!((rf.debug_check, rf.check_keys), (0, 0), "{}: DebugCheck / CheckKeys", ctx);
    }
    if !C_LEAKS.contains(&name(op).as_str()) {
        assert_eq!(rf.zero_ref, 0, "{}: references leaked", ctx);
    }
    failed
}

/// Fault points: every allocation for the first 40, then a stride.
fn next_keep(k: usize) -> usize {
    if k < 40 {
        k + 1
    } else {
        k + 1 + k / 8
    }
}

/// Every operation fails at every (sampled) allocation until it succeeds.
#[test]
fn out_of_nodes_at_every_allocation_matches_c() {
    let mut total = 0;
    let mut leaks = Vec::new();
    let mut failing = std::collections::BTreeSet::new();
    for seed in [11u64, 2024] {
        let r = recipe(seed);
        for &op in ALL_OPS {
            let mut keep = 0;
            let mut failures = 0;
            loop {
                let ctx = format!("seed {} {:?} keep {}", seed, op, keep);
                total += 1;
                if !case(op, &r, Limit::MaxLive(keep), &ctx) {
                    break;
                }
                failures += 1;
                keep = next_keep(keep);
                assert!(keep < 900, "{}: still failing", ctx);
            }
            if C_LEAKS.contains(&name(op).as_str()) {
                leaks.push(name(op));
            }
            // Each operation allocates (otherwise the test proves nothing).
            if failures > 0 {
                failing.insert(name(op));
            }
        }
    }
    eprintln!("{} fault cases; ops with accepted C leaks: {:?}", total, leaks);
    // Each operation allocates for some seed (otherwise it proves nothing).
    for &op in ALL_OPS {
        assert!(failing.contains(&name(op)), "{:?}: never failed", op);
    }
}

/// `Cudd_SetMaxMemory` below the memory in use: the allocation that finds
/// the (cut) free list empty collects garbage and then fails with
/// CUDD_MAX_MEM_EXCEEDED if nothing was freed.
#[test]
fn max_memory_exceeded_matches_c() {
    let r = recipe(77);
    let mut failed = 0;
    for &op in ALL_OPS {
        if matches!(op, Op::ZDivide) {
            // C aborts in the garbage collection after a failed
            // cuddZddGetCofactors2 ("dead count != deleted"): the C defect
            // that the port fixes (see `case`).
            continue;
        }
        for keep in [0usize, 3, 17] {
            let ctx = format!("max memory {:?} keep {}", op, keep);
            failed += case(op, &r, Limit::MaxMemory(keep), &ctx) as usize;
        }
    }
    eprintln!("max memory: {} of {} cases failed", failed, 3 * (ALL_OPS.len() - 1));
    assert!(failed > 2 * (ALL_OPS.len() - 1), "too few max-memory failures: {}", failed);
}

/// Shared byte buffer used as the manager's `err` stream.
#[derive(Clone, Default)]
struct Buf(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);
impl std::io::Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

thread_local! {
    static REORDER_KEEP: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// One-shot post-GC hook: cuts the free list after `REORDER_KEEP` nodes and
/// closes the node arena.
fn cut_after_gc(dd: &mut DdManager, _: &str, _: usize) -> i32 {
    if let Some(keep) = REORDER_KEEP.with(|k| k.take()) {
        dd.fault_truncate_free_list(keep);
        dd.fault_limit_arena(Some(0));
    }
    1
}

/// Reordering out of memory (Rust only: C's `cuddDynamicAllocNode` fails
/// only when `malloc` does; the port's arena limit takes that path). For
/// every method, allocation `keep + 1` of the reordering fails, for growing
/// `keep` until the reordering succeeds:
///
/// * the method must return 0 exactly when the error code is
///   CUDD_MEMORY_OUT (the out-of-memory exits of sifting, group sifting,
///   window, linear, symmetric sifting, annealing, genetic, exact);
/// * out of memory inside `cuddSwapInPlace`/`cuddLinearInPlace` ("Error:
///   cuddSwapInPlace out of memory"): C returns 0 with the subtables half
///   swapped, no roll-back (C defect, see PROGRESS.md "V-gaps"), and the
///   faithful port does the same, so functions may have changed; nothing
///   else is checked then;
/// * any other failure must leave every function intact, no references
///   behind and DebugCheck/CheckKeys clean.
#[test]
fn reordering_out_of_memory() {
    fn oom(_: usize) {}
    let old = cudd::cudd::api::install_out_of_memory_handler(oom);
    let methods = [
        R::Sift,
        R::SiftConverge,
        R::SymmSift,
        R::SymmSiftConv,
        R::GroupSift,
        R::GroupSiftConv,
        R::Window2,
        R::Window3Conv,
        R::Window4,
        R::LinearConverge,
        R::Linear,
        R::Annealing,
        R::Genetic,
        R::Exact,
        R::Random,
    ];
    let r = recipe(5);
    let mut stats = Vec::new();
    for &m in &methods {
        let (mut in_swap, mut clean) = (0, 0);
        let mut keep = 0usize;
        loop {
            let mut rs = RS::new(&r);
            rs.dd.register_out_of_memory_callback(oom);
            let buf = Buf::default();
            let old_err = rs.dd.set_stderr(Box::new(buf.clone()));
            let wide = rs.dd.bdd_xor(rs.p[ix::A], rs.p[ix::U]).unwrap();
            rs.dd.ref_(wide);
            let fs = [ix::A, ix::B, ix::C, ix::L, ix::U];
            let want: Vec<Vec<bool>> = fs.iter().map(|&i| table(&rs.dd, rs.p[i])).collect();
            let wt = table(&rs.dd, wide);
            // Reverse the order first so that every method wants to move.
            let rev: Vec<i32> = (0..N as i32).rev().collect();
            assert_eq!(rs.dd.shuffle_heap(&rev), 1);
            // The garbage collection at the start of the reordering rebuilds
            // the free list; the post-GC hook then cuts it and closes the
            // arena, so allocation `keep + 1` of the reordering fails.
            REORDER_KEEP.with(|k| k.set(Some(keep)));
            rs.dd.add_hook(cut_after_gc, cudd::CuddHookType::PostGcHook);
            let ok = rs.dd.reduce_heap(m, 0);
            rs.dd.remove_hook(cut_after_gc, cudd::CuddHookType::PostGcHook);
            REORDER_KEEP.with(|k| k.set(None));
            rs.dd.fault_limit_arena(None);
            let err = rs.dd.read_error_code();
            let ctx = format!("{:?} keep {}", m, keep);
            let text = String::from_utf8_lossy(&buf.0.borrow()).to_string();
            if err == cudd::CuddErrorType::NoError {
                assert_eq!(ok, 1, "{}: failed without an error", ctx);
            } else {
                assert_eq!(err, cudd::CuddErrorType::MemoryOut, "{}", ctx);
                assert_eq!(ok, 0, "{}: out of memory but reported success", ctx);
            }
            let linear = matches!(m, R::Linear | R::LinearConverge);
            if text.contains("InPlace out of memory") {
                in_swap += 1;
            } else if linear {
                // Linear sifting keeps the linear transformations it applied
                // (x_i <- x_i XOR x_j, see Cudd_ReadLinear), so the diagrams
                // represent functions of the transformed variables, whether
                // it succeeds or runs out of memory. Only consistency is
                // checked.
                if ok == 0 {
                    clean += 1;
                }
                rs.dd.clear_error_code();
                rs.dd.recursive_deref(wide);
                let f = rs.finish();
                assert_eq!((f.debug_check, f.check_keys), (0, 0), "{}", ctx);
            } else {
                assert!(text.is_empty(), "{}: unexpected diagnostics {:?}", ctx, text);
                if ok == 0 {
                    clean += 1;
                }
                rs.dd.clear_error_code();
                for (k, &i) in fs.iter().enumerate() {
                    assert_eq!(table(&rs.dd, rs.p[i]), want[k], "{}: function changed", ctx);
                }
                assert_eq!(table(&rs.dd, wide), wt, "{}: function changed", ctx);
                rs.dd.recursive_deref(wide);
                let f = rs.finish();
                assert_eq!(f, Final { zero_ref: 0, debug_check: 0, check_keys: 0 }, "{}", ctx);
            }
            rs.dd.set_stderr(old_err);
            if ok == 1 {
                break;
            }
            keep += 1 + keep / 4;
            assert!(keep < 5000, "{}: never succeeds", ctx);
        }
        assert!(in_swap + clean > 0, "{:?}: never ran out of memory", m);
        stats.push((m, in_swap, clean, keep));
    }
    cudd::cudd::api::install_out_of_memory_handler(old);
    eprintln!("reordering out of memory (method, in swap, other, first keep that succeeds): {:?}", stats);
}

fn table(dd: &DdManager, f: DdNode) -> Vec<bool> {
    let one = dd.read_one();
    let mut inputs = vec![0i32; dd.read_size() as usize];
    (0..1usize << N)
        .map(|a| {
            for (i, x) in inputs.iter_mut().enumerate().take(N) {
                *x = ((a >> i) & 1) as i32;
            }
            dd.eval(f, &inputs) == one
        })
        .collect()
}
