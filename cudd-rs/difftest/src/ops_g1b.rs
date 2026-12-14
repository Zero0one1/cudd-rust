//! Differential operations of work package G1b (cuddSat.c rest,
//! cuddLiteral.c, cuddEssent.c, cuddClip.c, cuddPriority.c, cuddSign.c,
//! cuddSolve.c, cuddBddCorr.c and the G1-bdd part of cuddUtil.c).
//!
//! [`run_g1b`] runs a lockstep sequence that interleaves the core operations
//! of [`crate::gen_op`] with the G1b operations of [`G1bOp`], and compares
//! after every step what [`crate::run`] compares: truth tables and
//! `Cudd_DagSize` of every node result, scalar results (rendered as text:
//! path lengths, cube arrays, clause lists, printed output, exact bit
//! patterns of floating-point results), the manager counters (`keys`,
//! `dead`, slots, `minDead`, GCs, peak nodes, order) and periodic
//! `Cudd_DebugCheck`.
//!
//! Non-unique results (shortest paths, largest cubes, picked minterms,
//! prime covers) must be identical, not just equivalent, because the
//! algorithms are deterministic (`Cudd_Random` is bit-exact).
//!
//! The clipping functions (cuddClip.c) and `Cudd_bddClosestCube` depend on
//! the contents of the computed table, which depends on node addresses (in
//! C even from run to run, through ASLR): clipping caches results computed
//! at any depth, `cuddBddClosestCube` caches results computed under any
//! distance bound. They are checked semantically by [`clipping_semantic`]
//! and [`closest_cube_semantic`] on separate managers.

#![allow(non_snake_case)]

use std::collections::{BTreeSet, HashMap};
use std::os::raw::{c_char, c_double, c_int, c_uint, c_void};

use cudd::cudd::util_g1::LongDouble;
use cudd::{DdManager, DdNode};

use crate::ffi::{self, DdManager as CDdManager, DdNode as CDdNode, FILE};
use crate::{assignments, gen_op, CSide, Mismatch, Op, OpResult, RSide, Rng, RunConfig, RunStats, SharedBuf};

/// Opaque C `DdTlcInfo`.
#[repr(C)]
pub struct DdTlcInfo {
    _private: [u8; 0],
}

/// Opaque C `DdGen`.
#[repr(C)]
pub struct DdGen {
    _private: [u8; 0],
}

/// C `EpDouble` (`union { double value; ... } type; int exponent;`).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CEpDouble {
    pub value: c_double,
    pub exponent: c_int,
}

type CPrfp = unsafe extern "C" fn(
    *mut CDdManager,
    c_int,
    *mut *mut CDdNode,
    *mut *mut CDdNode,
    *mut *mut CDdNode,
) -> *mut CDdNode;

extern "C" {
    fn Cudd_addConst(m: *mut CDdManager, c: c_double) -> *mut CDdNode;
    fn Cudd_ShortestPath(
        m: *mut CDdManager,
        f: *mut CDdNode,
        weight: *mut c_int,
        support: *mut c_int,
        length: *mut c_int,
    ) -> *mut CDdNode;
    fn Cudd_LargestCube(m: *mut CDdManager, f: *mut CDdNode, length: *mut c_int) -> *mut CDdNode;
    fn Cudd_ShortestLength(m: *mut CDdManager, f: *mut CDdNode, weight: *mut c_int) -> c_int;
    fn Cudd_Decreasing(m: *mut CDdManager, f: *mut CDdNode, i: c_int) -> *mut CDdNode;
    fn Cudd_Increasing(m: *mut CDdManager, f: *mut CDdNode, i: c_int) -> *mut CDdNode;
    fn Cudd_EquivDC(m: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode, d: *mut CDdNode) -> c_int;
    fn Cudd_bddLeqUnless(m: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode, d: *mut CDdNode) -> c_int;
    fn Cudd_bddMakePrime(m: *mut CDdManager, cube: *mut CDdNode, f: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_bddMaximallyExpand(m: *mut CDdManager, lb: *mut CDdNode, ub: *mut CDdNode, f: *mut CDdNode)
        -> *mut CDdNode;
    fn Cudd_bddLargestPrimeUnate(m: *mut CDdManager, f: *mut CDdNode, phase: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_bddLiteralSetIntersection(m: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_FindEssential(m: *mut CDdManager, f: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_bddIsVarEssential(m: *mut CDdManager, f: *mut CDdNode, id: c_int, phase: c_int) -> c_int;
    fn Cudd_FindTwoLiteralClauses(m: *mut CDdManager, f: *mut CDdNode) -> *mut DdTlcInfo;
    fn Cudd_ReadIthClause(
        tlc: *mut DdTlcInfo,
        i: c_int,
        var1: *mut c_uint,
        var2: *mut c_uint,
        phase1: *mut c_int,
        phase2: *mut c_int,
    ) -> c_int;
    fn Cudd_tlcInfoFree(t: *mut DdTlcInfo);
    fn Cudd_PrintTwoLiteralClauses(m: *mut CDdManager, f: *mut CDdNode, names: *mut *mut c_char, fp: *mut FILE)
        -> c_int;
    fn Cudd_bddClippingAnd(
        m: *mut CDdManager,
        f: *mut CDdNode,
        g: *mut CDdNode,
        max_depth: c_int,
        direction: c_int,
    ) -> *mut CDdNode;
    fn Cudd_bddClippingAndAbstract(
        m: *mut CDdManager,
        f: *mut CDdNode,
        g: *mut CDdNode,
        cube: *mut CDdNode,
        max_depth: c_int,
        direction: c_int,
    ) -> *mut CDdNode;
    fn Cudd_CofMinterm(m: *mut CDdManager, f: *mut CDdNode) -> *mut c_double;
    fn Cudd_bddCorrelation(m: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode) -> c_double;
    fn Cudd_bddCorrelationWeights(m: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode, prob: *mut c_double)
        -> c_double;
    fn Cudd_SolveEqn(
        m: *mut CDdManager,
        f: *mut CDdNode,
        y: *mut CDdNode,
        g: *mut *mut CDdNode,
        y_index: *mut *mut c_int,
        n: c_int,
    ) -> *mut CDdNode;
    fn Cudd_VerifySol(m: *mut CDdManager, f: *mut CDdNode, g: *mut *mut CDdNode, y_index: *mut c_int, n: c_int)
        -> *mut CDdNode;
    fn Cudd_PrioritySelect(
        m: *mut CDdManager,
        r: *mut CDdNode,
        x: *mut *mut CDdNode,
        y: *mut *mut CDdNode,
        z: *mut *mut CDdNode,
        pi: *mut CDdNode,
        n: c_int,
        pifunc: Option<CPrfp>,
    ) -> *mut CDdNode;
    fn Cudd_Xgty(
        m: *mut CDdManager,
        n: c_int,
        z: *mut *mut CDdNode,
        x: *mut *mut CDdNode,
        y: *mut *mut CDdNode,
    ) -> *mut CDdNode;
    fn Cudd_Xeqy(m: *mut CDdManager, n: c_int, x: *mut *mut CDdNode, y: *mut *mut CDdNode) -> *mut CDdNode;
    fn Cudd_Dxygtdxz(
        m: *mut CDdManager,
        n: c_int,
        x: *mut *mut CDdNode,
        y: *mut *mut CDdNode,
        z: *mut *mut CDdNode,
    ) -> *mut CDdNode;
    fn Cudd_Dxygtdyz(
        m: *mut CDdManager,
        n: c_int,
        x: *mut *mut CDdNode,
        y: *mut *mut CDdNode,
        z: *mut *mut CDdNode,
    ) -> *mut CDdNode;
    fn Cudd_Inequality(m: *mut CDdManager, n: c_int, c: c_int, x: *mut *mut CDdNode, y: *mut *mut CDdNode)
        -> *mut CDdNode;
    fn Cudd_Disequality(m: *mut CDdManager, n: c_int, c: c_int, x: *mut *mut CDdNode, y: *mut *mut CDdNode)
        -> *mut CDdNode;
    fn Cudd_bddInterval(m: *mut CDdManager, n: c_int, x: *mut *mut CDdNode, lo: c_uint, hi: c_uint)
        -> *mut CDdNode;
    fn Cudd_CProjection(m: *mut CDdManager, r: *mut CDdNode, y: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_MinHammingDist(m: *mut CDdManager, f: *mut CDdNode, minterm: *mut c_int, ub: c_int) -> c_int;
    fn Cudd_bddPrintCover(m: *mut CDdManager, l: *mut CDdNode, u: *mut CDdNode) -> c_int;
    fn Cudd_EstimateCofactor(m: *mut CDdManager, f: *mut CDdNode, i: c_int, phase: c_int) -> c_int;
    fn Cudd_EstimateCofactorSimple(f: *mut CDdNode, i: c_int) -> c_int;
    fn Cudd_EpdCountMinterm(m: *mut CDdManager, f: *mut CDdNode, nvars: c_int, epd: *mut CEpDouble) -> c_int;
    fn Cudd_EpdPrintMinterm(m: *mut CDdManager, f: *mut CDdNode, nvars: c_int) -> c_int;
    fn Cudd_bddPickOneMinterm(m: *mut CDdManager, f: *mut CDdNode, vars: *mut *mut CDdNode, n: c_int)
        -> *mut CDdNode;
    fn Cudd_bddPickArbitraryMinterms(
        m: *mut CDdManager,
        f: *mut CDdNode,
        vars: *mut *mut CDdNode,
        n: c_int,
        k: c_int,
    ) -> *mut *mut CDdNode;
    fn Cudd_SubsetWithMaskVars(
        m: *mut CDdManager,
        f: *mut CDdNode,
        vars: *mut *mut CDdNode,
        nvars: c_int,
        mask: *mut *mut CDdNode,
        mvars: c_int,
    ) -> *mut CDdNode;
    fn Cudd_FirstPrime(m: *mut CDdManager, l: *mut CDdNode, u: *mut CDdNode, cube: *mut *mut c_int) -> *mut DdGen;
    fn Cudd_NextPrime(gen: *mut DdGen, cube: *mut *mut c_int) -> c_int;
    fn Cudd_GenFree(gen: *mut DdGen) -> c_int;
    fn Cudd_IsGenEmpty(gen: *mut DdGen) -> c_int;
    fn Cudd_bddComputeCube(m: *mut CDdManager, vars: *mut *mut CDdNode, phase: *mut c_int, n: c_int)
        -> *mut CDdNode;
    fn Cudd_CubeArrayToBdd(m: *mut CDdManager, array: *mut c_int) -> *mut CDdNode;
    fn Cudd_BddToCubeArray(m: *mut CDdManager, cube: *mut CDdNode, array: *mut c_int) -> c_int;
    fn Cudd_ReadErrorCode(m: *mut CDdManager) -> c_int;
    fn Cudd_SupportIndex(m: *mut CDdManager, f: *mut CDdNode) -> *mut c_int;
    fn Cudd_NodeReadIndex(n: *mut CDdNode) -> c_uint;
    fn Cudd_ClearErrorCode(m: *mut CDdManager);
    fn Cudd_addXeqy(m: *mut CDdManager, n: c_int, x: *mut *mut CDdNode, y: *mut *mut CDdNode) -> *mut CDdNode;
    fn Cudd_addHamming(m: *mut CDdManager, x: *mut *mut CDdNode, y: *mut *mut CDdNode, n: c_int) -> *mut CDdNode;
    fn Cudd_bddClosestCube(m: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode, distance: *mut c_int)
        -> *mut CDdNode;
    fn Cudd_addIthVar(m: *mut CDdManager, i: c_int) -> *mut CDdNode;
    fn Cudd_PrintSummary(m: *mut CDdManager, f: *mut CDdNode, n: c_int, mode: c_int) -> c_int;
    fn Cudd_V(n: *mut CDdNode) -> c_double;
    fn g1b_ldbl_count_minterm(m: *mut CDdManager, f: *mut CDdNode, nvars: c_int, out: *mut u8);
    fn free(p: *mut c_void);
}

/// Which priority function `Cudd_PrioritySelect` uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PiFunc {
    Dxygtdxz,
    Dxygtdyz,
    Xgty,
}

/// Arithmetic relation generators of cuddPriority.c.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arith {
    Xgty,
    Xeqy,
    Dxygtdxz,
    Dxygtdyz,
    Inequality(i32),
    Disequality(i32),
    Interval(u32, u32),
}

/// One G1b operation. `usize` operands are pool positions (modulo the pool
/// length); variable lists are indices of existing variables, generated
/// from the size of the manager at generation time.
#[derive(Clone, Debug, PartialEq)]
pub enum G1bOp {
    /// `Cudd_ShortestPath(f, weight, support, &length)`.
    ShortestPath(usize, Option<Vec<i32>>),
    /// `Cudd_LargestCube(f, &length)`.
    LargestCube(usize),
    /// `Cudd_ShortestLength(f, weight)` (scalar).
    ShortestLength(usize, Option<Vec<i32>>),
    /// `Cudd_Decreasing(f, i)`.
    Decreasing(usize, i32),
    /// `Cudd_Increasing(f, i)`.
    Increasing(usize, i32),
    /// `Cudd_EquivDC(f, g, d)` (scalar).
    EquivDC(usize, usize, usize),
    /// `Cudd_bddLeqUnless(f, g, d)` (scalar).
    LeqUnless(usize, usize, usize),
    /// `Cudd_bddMakePrime(Cudd_LargestCube(f), f | g)`.
    MakePrime(usize, usize),
    /// `Cudd_bddMaximallyExpand(lb, ub, f | g)` with `lb =
    /// Cudd_LargestCube(f)` and `ub` the literals of lb selected by the mask.
    MaximallyExpand(usize, usize, u64),
    /// `Cudd_bddLargestPrimeUnate(f, phase)` for a unate DNF f built from
    /// the given terms and polarity (one entry per variable).
    LargestPrimeUnate(Vec<Vec<usize>>, Vec<i32>),
    /// `Cudd_bddLiteralSetIntersection` of the largest cubes of f and g.
    LiteralSetIntersection(usize, usize),
    /// `Cudd_FindEssential(f)`.
    FindEssential(usize),
    /// `Cudd_bddIsVarEssential(f, id, phase)` (scalar).
    IsVarEssential(usize, i32, i32),
    /// `Cudd_FindTwoLiteralClauses(f)` read with `Cudd_ReadIthClause`, and
    /// `Cudd_PrintTwoLiteralClauses(f, NULL, NULL)` (scalar). Skipped when
    /// variable 0 occurs in f below its top node (undefined behavior in C).
    TwoLiteralClauses(usize),
    /// `Cudd_CofMinterm(f)` (scalar: exact bit patterns; skipped for
    /// constants, on which C has undefined behavior).
    CofMinterm(usize),
    /// `Cudd_bddCorrelation(f, g)` (scalar).
    Correlation(usize, usize),
    /// `Cudd_bddCorrelationWeights(f, g, prob)` (scalar).
    CorrelationWeights(usize, usize, Vec<f64>),
    /// `Cudd_SolveEqn(f, Y, G, &yIndex, n)` and `Cudd_VerifySol` with Y the
    /// positive cube of the given variables.
    SolveEqn(usize, Vec<usize>),
    /// A relation of cuddPriority.c on the variable vectors x, y, z.
    Arith(Arith, Vec<usize>, Vec<usize>, Vec<usize>),
    /// `Cudd_PrioritySelect(R, x, y, z or NULL, NULL, n, pifunc)`.
    PrioritySelect(usize, Vec<usize>, Vec<usize>, Option<Vec<usize>>, PiFunc),
    /// `Cudd_CProjection(R, Y)` with Y the cube of the given literals.
    CProjection(usize, Vec<(usize, i32)>),
    /// `Cudd_MinHammingDist(f, minterm, upperBound)` (scalar; checked
    /// against `MhdModel`: exactly when the result is cache-independent,
    /// else against the set of values the C algorithm can produce).
    MinHammingDist(usize, Vec<i32>, i32),
    /// `Cudd_bddPrintCover(f & g, f | g)` (scalar: the printed cover).
    PrintCover(usize, usize),
    /// `Cudd_EstimateCofactor(f, i, phase)` (scalar).
    EstimateCofactor(usize, i32, i32),
    /// `Cudd_EstimateCofactorSimple(f, i)` (scalar).
    EstimateCofactorSimple(usize, i32),
    /// `Cudd_EpdCountMinterm(f, nvars)` and `Cudd_EpdPrintMinterm` (scalar).
    EpdCountMinterm(usize, i32),
    /// `Cudd_LdblCountMinterm(f, nvars)` (scalar: the 80-bit encoding).
    LdblCountMinterm(usize, i32),
    /// `Cudd_bddPickOneMinterm(f, vars, n)` (uses `Cudd_Random`).
    PickOneMinterm(usize, Vec<usize>),
    /// `Cudd_bddPickArbitraryMinterms(f, vars, n, k)` (uses `Cudd_Random`).
    PickArbitraryMinterms(usize, Vec<usize>, i32),
    /// `Cudd_SubsetWithMaskVars(f, vars, n, mask, m)`.
    SubsetWithMaskVars(usize, Vec<usize>, Vec<usize>),
    /// `Cudd_ForeachPrime(f & g, f | g)` (scalar: the primes).
    Primes(usize, usize),
    /// `Cudd_addXeqy(n, x, y)` on ADD variables (scalar: DagSize and the
    /// values on all rows; the ADD is not kept in the BDD pool).
    AddXeqy(Vec<usize>, Vec<usize>),
    /// `Cudd_PrintSummary(f or NULL, n, mode)` (scalar: printed text).
    PrintSummary(Option<usize>, i32, i32),
    /// `Cudd_addHamming(x, y, n)` (scalar, like `AddXeqy`).
    AddHamming(Vec<usize>, Vec<usize>),
    /// `Cudd_bddClosestCube(f, g, &distance)`. Not generated by
    /// [`gen_g1b`]: the result depends on the computed table (see
    /// [`closest_cube_semantic`]).
    ClosestCube(usize, usize),
}

/// Result of a G1b operation on one side: referenced node results (the
/// first one, if any, goes to the pool; the others are dereferenced after
/// the comparison) and a scalar rendered as text.
#[derive(Debug)]
pub struct G1bResult<N> {
    pub nodes: Vec<Option<N>>,
    pub scalar: String,
}

impl<N> G1bResult<N> {
    fn scalar(s: String) -> G1bResult<N> {
        G1bResult { nodes: Vec::new(), scalar: s }
    }
}

fn subset(rng: &mut Rng, n: usize, k: usize) -> Vec<usize> {
    let mut v: Vec<usize> = (0..n).collect();
    for i in 0..n {
        let j = i + rng.below(n - i);
        v.swap(i, j);
    }
    v.truncate(k);
    v
}

/// Generates a G1b operation for a manager with `nvars` variables.
pub fn gen_g1b(rng: &mut Rng, nvars: usize) -> G1bOp {
    let a = rng.below(1 << 16);
    let b = rng.below(1 << 16);
    let c = rng.below(1 << 16);
    let iv = rng.below(nvars) as i32;
    let weight = |rng: &mut Rng| -> Option<Vec<i32>> {
        if rng.below(2) == 0 {
            None
        } else {
            Some((0..nvars).map(|_| 1 + rng.below(5) as i32).collect())
        }
    };
    match rng.below(40) {
        0 | 1 => G1bOp::ShortestPath(a, weight(rng)),
        2 => G1bOp::LargestCube(a),
        3 => G1bOp::ShortestLength(a, weight(rng)),
        4 => G1bOp::Decreasing(a, iv),
        5 => G1bOp::Increasing(a, iv),
        6 => G1bOp::EquivDC(a, b, c),
        7 => G1bOp::LeqUnless(a, b, c),
        8 => G1bOp::MakePrime(a, b),
        9 | 10 => G1bOp::MaximallyExpand(a, b, rng.next_u64()),
        11 => {
            let nt = 1 + rng.below(4);
            let terms = (0..nt)
                .map(|_| {
                    let k = 1 + rng.below(nvars.min(4));
                    subset(rng, nvars, k)
                })
                .collect();
            let pol = (0..nvars).map(|_| rng.below(2) as i32).collect();
            G1bOp::LargestPrimeUnate(terms, pol)
        }
        12 => G1bOp::LiteralSetIntersection(a, b),
        13 => G1bOp::FindEssential(a),
        14 => G1bOp::IsVarEssential(a, iv, rng.below(2) as i32),
        15 | 16 => G1bOp::TwoLiteralClauses(a),
        17 => G1bOp::CofMinterm(a),
        18 => G1bOp::Correlation(a, b),
        19 => G1bOp::CorrelationWeights(a, b, (0..nvars).map(|_| rng.below(17) as f64 / 16.0).collect()),
        20 => {
            let k = 1 + rng.below(nvars.min(4));
            G1bOp::SolveEqn(a, subset(rng, nvars, k))
        }
        21 | 22 => {
            let n = (1 + rng.below(3)).min(nvars / 3).max(1);
            if nvars < 3 {
                return G1bOp::LargestCube(a);
            }
            let v = subset(rng, nvars, 3 * n);
            let (x, y, z) = (v[..n].to_vec(), v[n..2 * n].to_vec(), v[2 * n..].to_vec());
            let range = 1i64 << n;
            let kind = match rng.below(7) {
                0 => Arith::Xgty,
                1 => Arith::Xeqy,
                2 => Arith::Dxygtdxz,
                3 => Arith::Dxygtdyz,
                4 => Arith::Inequality(rng.below(2 * range as usize + 3) as i32 - range as i32 - 1),
                5 => Arith::Disequality(rng.below(2 * range as usize + 3) as i32 - range as i32 - 1),
                _ => Arith::Interval(rng.below(range as usize) as u32, rng.below(range as usize) as u32),
            };
            G1bOp::Arith(kind, x, y, z)
        }
        23 | 24 => {
            if nvars < 3 {
                return G1bOp::FindEssential(a);
            }
            let n = (1 + rng.below(3)).min(nvars / 3).max(1);
            let v = subset(rng, nvars, 3 * n);
            let (x, y, z) = (v[..n].to_vec(), v[n..2 * n].to_vec(), v[2 * n..].to_vec());
            let pf = match rng.below(3) {
                0 => PiFunc::Dxygtdxz,
                1 => PiFunc::Dxygtdyz,
                _ => PiFunc::Xgty,
            };
            /* z == NULL makes Cudd_PrioritySelect create new variables. */
            let z = if nvars + n <= 12 && rng.below(8) == 0 { None } else { Some(z) };
            G1bOp::PrioritySelect(a, x, y, z, pf)
        }
        25 => {
            let k = 1 + rng.below(nvars.min(5));
            let lits = subset(rng, nvars, k).into_iter().map(|v| (v, rng.below(2) as i32)).collect();
            G1bOp::CProjection(a, lits)
        }
        26 => {
            let m = (0..nvars).map(|_| rng.below(2) as i32).collect();
            G1bOp::MinHammingDist(a, m, rng.below(nvars + 2) as i32)
        }
        27 => G1bOp::PrintCover(a, b),
        28 => G1bOp::EstimateCofactor(a, iv, rng.below(2) as i32),
        29 => G1bOp::EstimateCofactorSimple(a, iv),
        30 => {
            let nv = [nvars as i32, nvars as i32 + 7, 1100, 20000][rng.below(4)];
            G1bOp::EpdCountMinterm(a, nv)
        }
        31 => {
            let nv = [nvars as i32, nvars as i32 + 7, 1100, 20000, 32765][rng.below(5)];
            G1bOp::LdblCountMinterm(a, nv)
        }
        32 => G1bOp::PickOneMinterm(a, subset(rng, nvars, nvars)),
        33 => G1bOp::PickArbitraryMinterms(a, subset(rng, nvars, nvars), 1 + rng.below(9) as i32),
        34 => {
            let k = rng.below(nvars + 1);
            G1bOp::SubsetWithMaskVars(a, subset(rng, nvars, nvars), subset(rng, nvars, k))
        }
        35 => G1bOp::Primes(a, b),
        36 | 37 => {
            let n = (1 + rng.below(4)).min(nvars / 2).max(1);
            if nvars < 2 {
                return G1bOp::Primes(a, b);
            }
            let v = subset(rng, nvars, 2 * n);
            let (x, y) = (v[..n].to_vec(), v[n..].to_vec());
            if rng.below(2) == 0 {
                G1bOp::AddXeqy(x, y)
            } else {
                G1bOp::AddHamming(x, y)
            }
        }
        38 => {
            let f = if rng.below(10) == 0 { None } else { Some(a) };
            let n = [nvars as i32, nvars as i32 + 3, 64, 200][rng.below(4)];
            G1bOp::PrintSummary(f, n, rng.below(2) as i32)
        }
        _ => G1bOp::Primes(a, b),
    }
}

fn fmt_cube(a: &[i32]) -> String {
    a.iter().map(|&x| char::from(b'0' + x as u8)).collect()
}

/// Truth tables (on `rows`) and `Cudd_DagSize` of a C and a Rust node.
fn compare_node(c: &CSide, r: &mut RSide, cn: *mut CDdNode, rn: DdNode, rows: &[Vec<i32>]) -> Result<(), String> {
    if c.eval_rows(cn, rows) != r.eval_rows(rn, rows) {
        return Err("truth tables differ".to_string());
    }
    let (cs, rs) = (c.dag_size(cn), r.dd.dag_size(rn));
    if cs != rs {
        return Err(format!("DagSize C {} Rust {}", cs, rs));
    }
    Ok(())
}

impl CSide {
    fn ith(&self, i: usize) -> *mut CDdNode {
        // SAFETY: i is the index of an existing variable.
        unsafe { ffi::Cudd_bddIthVar(self.dd, i as c_int) }
    }

    fn vars_of(&self, idx: &[usize]) -> Vec<*mut CDdNode> {
        idx.iter().map(|&i| self.ith(i)).collect()
    }

    fn pos(&self, i: usize) -> *mut CDdNode {
        self.pool[i % self.pool.len()]
    }

    /// References a (possibly NULL) result.
    fn keep(&self, n: *mut CDdNode) -> Option<*mut CDdNode> {
        if n.is_null() {
            None
        } else {
            // SAFETY: n is a live result of this manager.
            unsafe { ffi::Cudd_Ref(n) };
            Some(n)
        }
    }

    fn one(&self, n: *mut CDdNode) -> G1bResult<*mut CDdNode> {
        G1bResult { nodes: vec![self.keep(n)], scalar: String::new() }
    }

    fn deref_opt(&self, n: Option<*mut CDdNode>) {
        if let Some(n) = n {
            // SAFETY: n was referenced by `keep`.
            unsafe { ffi::Cudd_RecursiveDeref(self.dd, n) };
        }
    }

    /// Applies a G1b operation; node results are referenced.
    pub fn apply_g1b(&mut self, op: &G1bOp) -> G1bResult<*mut CDdNode> {
        let dd = self.dd;
        let size = unsafe { ffi::Cudd_ReadSize(dd) } as usize;
        // SAFETY: all nodes come from this manager and are referenced; the
        // arrays passed to C have the sizes the C functions expect.
        unsafe {
            match op {
                G1bOp::ShortestPath(a, w) => {
                    let mut w = w.clone();
                    let wp = w.as_mut().map_or(std::ptr::null_mut(), |w| w.as_mut_ptr());
                    let mut support = vec![7 as c_int; size];
                    let mut len: c_int = -1;
                    let r = Cudd_ShortestPath(dd, self.pos(*a), wp, support.as_mut_ptr(), &mut len);
                    let mut out = self.one(r);
                    out.scalar = format!("len {} supp {}", len, fmt_cube(&support));
                    out
                }
                G1bOp::LargestCube(a) => {
                    let mut len: c_int = -1;
                    let r = Cudd_LargestCube(dd, self.pos(*a), &mut len);
                    let mut out = self.one(r);
                    out.scalar = format!("len {}", len);
                    out
                }
                G1bOp::ShortestLength(a, w) => {
                    let mut w = w.clone();
                    let wp = w.as_mut().map_or(std::ptr::null_mut(), |w| w.as_mut_ptr());
                    G1bResult::scalar(Cudd_ShortestLength(dd, self.pos(*a), wp).to_string())
                }
                G1bOp::Decreasing(a, i) => self.one(Cudd_Decreasing(dd, self.pos(*a), *i)),
                G1bOp::Increasing(a, i) => self.one(Cudd_Increasing(dd, self.pos(*a), *i)),
                G1bOp::EquivDC(a, b, c) => {
                    G1bResult::scalar(Cudd_EquivDC(dd, self.pos(*a), self.pos(*b), self.pos(*c)).to_string())
                }
                G1bOp::LeqUnless(a, b, c) => {
                    G1bResult::scalar(Cudd_bddLeqUnless(dd, self.pos(*a), self.pos(*b), self.pos(*c)).to_string())
                }
                G1bOp::MakePrime(a, b) => {
                    let mut len = 0;
                    let cube = self.keep(Cudd_LargestCube(dd, self.pos(*a), &mut len)).unwrap();
                    let u = self.keep(ffi::Cudd_bddOr(dd, self.pos(*a), self.pos(*b))).unwrap();
                    let p = self.keep(Cudd_bddMakePrime(dd, cube, u));
                    self.deref_opt(Some(u));
                    G1bResult { nodes: vec![p, Some(cube)], scalar: String::new() }
                }
                G1bOp::MaximallyExpand(a, b, mask) => {
                    let mut len = 0;
                    let lb = self.keep(Cudd_LargestCube(dd, self.pos(*a), &mut len)).unwrap();
                    if lb == ffi::Cudd_ReadLogicZero(dd) {
                        self.deref_opt(Some(lb));
                        return G1bResult::scalar("skip".to_string());
                    }
                    let mut arr = vec![2 as c_int; size];
                    assert_eq!(Cudd_BddToCubeArray(dd, lb, arr.as_mut_ptr()), 1);
                    for (i, x) in arr.iter_mut().enumerate() {
                        if (mask >> (i % 64)) & 1 == 0 {
                            *x = 2;
                        }
                    }
                    let ub = self.keep(Cudd_CubeArrayToBdd(dd, arr.as_mut_ptr())).unwrap();
                    let f = self.keep(ffi::Cudd_bddOr(dd, self.pos(*a), self.pos(*b))).unwrap();
                    let r = self.keep(Cudd_bddMaximallyExpand(dd, lb, ub, f));
                    self.deref_opt(Some(f));
                    G1bResult { nodes: vec![r, Some(lb), Some(ub)], scalar: String::new() }
                }
                G1bOp::LargestPrimeUnate(terms, pol) => {
                    let mut f = self.keep(ffi::Cudd_ReadLogicZero(dd)).unwrap();
                    for t in terms {
                        let mut cube = self.keep(ffi::Cudd_ReadOne(dd)).unwrap();
                        for &v in t {
                            let lit = not_cond(self.ith(v), pol[v] == 0);
                            let n = self.keep(ffi::Cudd_bddAnd(dd, cube, lit)).unwrap();
                            self.deref_opt(Some(cube));
                            cube = n;
                        }
                        let n = self.keep(ffi::Cudd_bddOr(dd, f, cube)).unwrap();
                        self.deref_opt(Some(cube));
                        self.deref_opt(Some(f));
                        f = n;
                    }
                    let mut vars = self.vars_of(&(0..size).collect::<Vec<_>>());
                    let mut ph = pol.clone();
                    let phase = self.keep(Cudd_bddComputeCube(dd, vars.as_mut_ptr(), ph.as_mut_ptr(), size as c_int)).unwrap();
                    let r = self.keep(Cudd_bddLargestPrimeUnate(dd, f, phase));
                    self.deref_opt(Some(phase));
                    G1bResult { nodes: vec![r, Some(f)], scalar: String::new() }
                }
                G1bOp::LiteralSetIntersection(a, b) => {
                    let mut len = 0;
                    let zero = ffi::Cudd_ReadLogicZero(dd);
                    let cf = self.keep(Cudd_LargestCube(dd, self.pos(*a), &mut len)).unwrap();
                    let cg = self.keep(Cudd_LargestCube(dd, self.pos(*b), &mut len)).unwrap();
                    if cf == zero || cg == zero {
                        self.deref_opt(Some(cf));
                        self.deref_opt(Some(cg));
                        return G1bResult::scalar("skip".to_string());
                    }
                    let r = self.keep(Cudd_bddLiteralSetIntersection(dd, cf, cg));
                    G1bResult { nodes: vec![r, Some(cf), Some(cg)], scalar: String::new() }
                }
                G1bOp::FindEssential(a) => self.one(Cudd_FindEssential(dd, self.pos(*a))),
                G1bOp::IsVarEssential(a, id, ph) => {
                    G1bResult::scalar(Cudd_bddIsVarEssential(dd, self.pos(*a), *id, *ph).to_string())
                }
                G1bOp::TwoLiteralClauses(a) => {
                    let f = self.pos(*a);
                    /* C's computeClauses reads past the end of a clause list
                    ** when a child has a clause whose first literal is ~x0
                    ** (possible only if variable 0 occurs below the top of
                    ** f); the port fixes this, C has undefined behavior. */
                    let supp = Cudd_SupportIndex(dd, f);
                    let dep0 = size > 0 && *supp != 0;
                    free(supp as *mut c_void);
                    if dep0 && Cudd_NodeReadIndex(f) != 0 {
                        return G1bResult::scalar("skip".to_string());
                    }
                    let t = Cudd_FindTwoLiteralClauses(dd, f);
                    let mut s = String::new();
                    if t.is_null() {
                        s.push_str("NULL");
                    } else {
                        let mut i = 0;
                        loop {
                            let (mut v1, mut v2, mut p1, mut p2) = (0, 0, 0, 0);
                            if Cudd_ReadIthClause(t, i, &mut v1, &mut v2, &mut p1, &mut p2) == 0 {
                                break;
                            }
                            s.push_str(&format!("({} {} {} {})", v1, v2, p1, p2));
                            i += 1;
                        }
                        Cudd_tlcInfoFree(t);
                    }
                    let mut ret = 0;
                    let text = self.capture(|dd| {
                        ret = Cudd_PrintTwoLiteralClauses(dd, f, std::ptr::null_mut(), std::ptr::null_mut());
                    });
                    G1bResult::scalar(format!("{}\nret {}\n{}", s, ret, text))
                }
                G1bOp::CofMinterm(a) => {
                    /* For a constant, C reads perm[CUDD_CONST_INDEX] and
                    ** values[] out of bounds (undefined behavior). */
                    if ffi::Cudd_DagSize(self.pos(*a)) == 1 {
                        return G1bResult::scalar("skip".to_string());
                    }
                    let p = Cudd_CofMinterm(dd, self.pos(*a));
                    if p.is_null() {
                        return G1bResult::scalar("NULL".to_string());
                    }
                    let v: Vec<u64> = (0..=size).map(|i| (*p.add(i)).to_bits()).collect();
                    free(p as *mut c_void);
                    G1bResult::scalar(format!("{:x?}", v))
                }
                G1bOp::Correlation(a, b) => {
                    G1bResult::scalar(format!("{:x}", Cudd_bddCorrelation(dd, self.pos(*a), self.pos(*b)).to_bits()))
                }
                G1bOp::CorrelationWeights(a, b, prob) => {
                    let mut prob = prob.clone();
                    prob.resize(size, 0.5);
                    let r = Cudd_bddCorrelationWeights(dd, self.pos(*a), self.pos(*b), prob.as_mut_ptr());
                    G1bResult::scalar(format!("{:x}", r.to_bits()))
                }
                G1bOp::SolveEqn(a, yv) => {
                    let n = yv.len();
                    let mut vars = self.vars_of(yv);
                    let y = self.keep(Cudd_bddComputeCube(dd, vars.as_mut_ptr(), std::ptr::null_mut(), n as c_int)).unwrap();
                    let f = self.pos(*a);
                    let mut g = vec![std::ptr::null_mut::<CDdNode>(); n];
                    let mut yi: *mut c_int = std::ptr::null_mut();
                    let cons = Cudd_SolveEqn(dd, f, y, g.as_mut_ptr(), &mut yi, n as c_int);
                    let cons = self.keep(cons);
                    let mut nodes = vec![cons, Some(y)];
                    let mut scalar = String::new();
                    if cons.is_some() {
                        let idx: Vec<c_int> = (0..n).map(|i| *yi.add(i)).collect();
                        scalar = format!("yIndex {:?}", idx);
                        /* G[i] are referenced by Cudd_SolveEqn. */
                        let v = self.keep(Cudd_VerifySol(dd, f, g.as_mut_ptr(), yi, n as c_int));
                        nodes.push(v);
                        nodes.extend(g.iter().map(|&x| Some(x)));
                    } else if !yi.is_null() {
                        free(yi as *mut c_void);
                    }
                    G1bResult { nodes, scalar }
                }
                G1bOp::Arith(kind, x, y, z) => {
                    let n = x.len() as c_int;
                    let (mut xv, mut yv, mut zv) = (self.vars_of(x), self.vars_of(y), self.vars_of(z));
                    let (xp, yp, zp) = (xv.as_mut_ptr(), yv.as_mut_ptr(), zv.as_mut_ptr());
                    let r = match *kind {
                        Arith::Xgty => Cudd_Xgty(dd, n, zp, xp, yp),
                        Arith::Xeqy => Cudd_Xeqy(dd, n, xp, yp),
                        Arith::Dxygtdxz => Cudd_Dxygtdxz(dd, n, xp, yp, zp),
                        Arith::Dxygtdyz => Cudd_Dxygtdyz(dd, n, xp, yp, zp),
                        Arith::Inequality(c) => Cudd_Inequality(dd, n, c, xp, yp),
                        Arith::Disequality(c) => Cudd_Disequality(dd, n, c, xp, yp),
                        Arith::Interval(lo, hi) => Cudd_bddInterval(dd, n, xp, lo, hi),
                    };
                    self.one(r)
                }
                G1bOp::PrioritySelect(a, x, y, z, pf) => {
                    let n = x.len() as c_int;
                    let (mut xv, mut yv) = (self.vars_of(x), self.vars_of(y));
                    let mut zv = z.as_ref().map(|z| self.vars_of(z));
                    let zp = zv.as_mut().map_or(std::ptr::null_mut(), |z| z.as_mut_ptr());
                    let func: CPrfp = match pf {
                        PiFunc::Dxygtdxz => Cudd_Dxygtdxz,
                        PiFunc::Dxygtdyz => Cudd_Dxygtdyz,
                        PiFunc::Xgty => Cudd_Xgty,
                    };
                    let r = Cudd_PrioritySelect(
                        dd,
                        self.pos(*a),
                        xv.as_mut_ptr(),
                        yv.as_mut_ptr(),
                        zp,
                        std::ptr::null_mut(),
                        n,
                        Some(func),
                    );
                    self.one(r)
                }
                G1bOp::CProjection(a, lits) => {
                    let mut arr = vec![2 as c_int; size];
                    for &(v, p) in lits {
                        arr[v] = p;
                    }
                    let y = self.keep(Cudd_CubeArrayToBdd(dd, arr.as_mut_ptr())).unwrap();
                    let r = self.keep(Cudd_CProjection(dd, self.pos(*a), y));
                    G1bResult { nodes: vec![r, Some(y)], scalar: String::new() }
                }
                G1bOp::MinHammingDist(a, m, ub) => {
                    let mut m = m.clone();
                    m.resize(size, 0);
                    G1bResult::scalar(Cudd_MinHammingDist(dd, self.pos(*a), m.as_mut_ptr(), *ub).to_string())
                }
                G1bOp::PrintCover(a, b) => {
                    let l = self.keep(ffi::Cudd_bddAnd(dd, self.pos(*a), self.pos(*b))).unwrap();
                    let u = self.keep(ffi::Cudd_bddOr(dd, self.pos(*a), self.pos(*b))).unwrap();
                    let mut ret = 0;
                    let text = self.capture(|dd| ret = Cudd_bddPrintCover(dd, l, u));
                    self.deref_opt(Some(l));
                    self.deref_opt(Some(u));
                    G1bResult::scalar(format!("ret {}\n{}", ret, text))
                }
                G1bOp::EstimateCofactor(a, i, ph) => {
                    G1bResult::scalar(Cudd_EstimateCofactor(dd, self.pos(*a), *i, *ph).to_string())
                }
                G1bOp::EstimateCofactorSimple(a, i) => {
                    G1bResult::scalar(Cudd_EstimateCofactorSimple(self.pos(*a), *i).to_string())
                }
                G1bOp::EpdCountMinterm(a, nv) => {
                    let f = self.pos(*a);
                    let mut e = CEpDouble::default();
                    let ret = Cudd_EpdCountMinterm(dd, f, *nv, &mut e);
                    let mut pret = 0;
                    let text = self.capture(|dd| pret = Cudd_EpdPrintMinterm(dd, f, *nv));
                    G1bResult::scalar(format!("{} {:x} {} | {} {}", ret, e.value.to_bits(), e.exponent, pret, text))
                }
                G1bOp::LdblCountMinterm(a, nv) => {
                    let mut buf = [0u8; 16];
                    g1b_ldbl_count_minterm(dd, self.pos(*a), *nv, buf.as_mut_ptr());
                    let mant = u64::from_le_bytes(buf[..8].try_into().unwrap());
                    let se = u16::from_le_bytes([buf[8], buf[9]]);
                    G1bResult::scalar(format!("{:x} {:x}", mant, se))
                }
                G1bOp::PickOneMinterm(a, vars) => {
                    let mut v = self.vars_of(vars);
                    self.one(Cudd_bddPickOneMinterm(dd, self.pos(*a), v.as_mut_ptr(), v.len() as c_int))
                }
                G1bOp::PickArbitraryMinterms(a, vars, k) => {
                    let mut v = self.vars_of(vars);
                    let p = Cudd_bddPickArbitraryMinterms(dd, self.pos(*a), v.as_mut_ptr(), v.len() as c_int, *k);
                    if p.is_null() {
                        return G1bResult::scalar("NULL".to_string());
                    }
                    let nodes = (0..*k as usize).map(|i| self.keep(*p.add(i))).collect();
                    free(p as *mut c_void);
                    G1bResult { nodes, scalar: "array".to_string() }
                }
                G1bOp::SubsetWithMaskVars(a, vars, mask) => {
                    let mut v = self.vars_of(vars);
                    let mut m = self.vars_of(mask);
                    self.one(Cudd_SubsetWithMaskVars(
                        dd,
                        self.pos(*a),
                        v.as_mut_ptr(),
                        v.len() as c_int,
                        m.as_mut_ptr(),
                        m.len() as c_int,
                    ))
                }
                G1bOp::AddXeqy(x, y) | G1bOp::AddHamming(x, y) => {
                    let n = x.len() as c_int;
                    let r = if let G1bOp::AddXeqy(..) = op {
                        let mut xv: Vec<*mut CDdNode> = x.iter().map(|&i| Cudd_addIthVar(dd, i as c_int)).collect();
                        for &v in &xv {
                            ffi::Cudd_Ref(v);
                        }
                        let mut yv: Vec<*mut CDdNode> = y.iter().map(|&i| Cudd_addIthVar(dd, i as c_int)).collect();
                        for &v in &yv {
                            ffi::Cudd_Ref(v);
                        }
                        let r = self.keep(Cudd_addXeqy(dd, n, xv.as_mut_ptr(), yv.as_mut_ptr()));
                        for &v in xv.iter().chain(&yv) {
                            ffi::Cudd_RecursiveDeref(dd, v);
                        }
                        r
                    } else {
                        let (mut xv, mut yv) = (self.vars_of(x), self.vars_of(y));
                        self.keep(Cudd_addHamming(dd, xv.as_mut_ptr(), yv.as_mut_ptr(), n))
                    };
                    match r {
                        None => G1bResult::scalar("NULL".to_string()),
                        Some(r) => {
                            let rows = assignments(size, 0xadd);
                            let vals: Vec<u64> = rows
                                .iter()
                                .map(|row| {
                                    let mut inputs: Vec<c_int> = row.clone();
                                    Cudd_V(ffi::Cudd_Eval(dd, r, inputs.as_mut_ptr())).to_bits()
                                })
                                .collect();
                            let ds = ffi::Cudd_DagSize(r);
                            self.deref_opt(Some(r));
                            G1bResult::scalar(format!("dag {} {:x?}", ds, vals))
                        }
                    }
                }
                G1bOp::PrintSummary(a, n, mode) => {
                    let f = a.map_or(std::ptr::null_mut(), |a| self.pos(a));
                    let mut ret = 0;
                    let text = self.capture(|dd| ret = Cudd_PrintSummary(dd, f, *n, *mode));
                    G1bResult::scalar(format!("ret {}\n{}", ret, text))
                }
                G1bOp::ClosestCube(a, b) => {
                    let mut d: c_int = -1;
                    let r = Cudd_bddClosestCube(dd, self.pos(*a), self.pos(*b), &mut d);
                    let mut out = self.one(r);
                    out.scalar = format!("dist {}", d);
                    out
                }
                G1bOp::Primes(a, b) => {
                    let l = self.keep(ffi::Cudd_bddAnd(dd, self.pos(*a), self.pos(*b))).unwrap();
                    let u = self.keep(ffi::Cudd_bddOr(dd, self.pos(*a), self.pos(*b))).unwrap();
                    let mut s = String::new();
                    let mut cube: *mut c_int = std::ptr::null_mut();
                    let gen = Cudd_FirstPrime(dd, l, u, &mut cube);
                    if gen.is_null() {
                        s.push_str("NULL");
                    } else {
                        let mut k = 0;
                        while Cudd_IsGenEmpty(gen) == 0 && k < 200 {
                            let c: Vec<i32> = (0..size).map(|i| *cube.add(i)).collect();
                            s.push_str(&fmt_cube(&c));
                            s.push(' ');
                            Cudd_NextPrime(gen, &mut cube);
                            k += 1;
                        }
                        Cudd_GenFree(gen);
                    }
                    self.deref_opt(Some(l));
                    self.deref_opt(Some(u));
                    G1bResult::scalar(s)
                }
            }
        }
    }

    fn error_code(&self) -> i32 {
        // SAFETY: plain accessor.
        unsafe { Cudd_ReadErrorCode(self.dd) }
    }

    fn clear_error_code(&self) {
        // SAFETY: plain accessor.
        unsafe { Cudd_ClearErrorCode(self.dd) }
    }
}

fn not_cond(n: *mut CDdNode, c: bool) -> *mut CDdNode {
    ((n as usize) ^ (c as usize)) as *mut CDdNode
}

impl RSide {
    fn vars_of(&mut self, idx: &[usize]) -> Vec<DdNode> {
        idx.iter().map(|&i| self.dd.bdd_ith_var(i as i32).unwrap()).collect()
    }

    fn pos(&self, i: usize) -> DdNode {
        self.pool[i % self.pool.len()]
    }

    fn keep(&mut self, n: Option<DdNode>) -> Option<DdNode> {
        if let Some(n) = n {
            self.dd.ref_(n);
        }
        n
    }

    fn deref_opt(&mut self, n: Option<DdNode>) {
        if let Some(n) = n {
            self.dd.recursive_deref(n);
        }
    }

    fn capture(&mut self, f: impl FnOnce(&mut DdManager)) -> String {
        let buf = SharedBuf::default();
        let old = self.dd.set_stdout(Box::new(buf.clone()));
        f(&mut self.dd);
        self.dd.set_stdout(old);
        buf.text()
    }

    /// Applies a G1b operation; node results are referenced.
    pub fn apply_g1b(&mut self, op: &G1bOp) -> G1bResult<DdNode> {
        let size = self.dd.read_size() as usize;
        macro_rules! node {
            ($e:expr) => {{
                let r = $e;
                let k = self.keep(r);
                G1bResult { nodes: vec![k], scalar: String::new() }
            }};
        }
        match op {
            G1bOp::ShortestPath(a, w) => {
                let f = self.pos(*a);
                let mut support = vec![7i32; size];
                let (r, len) = self.dd.shortest_path(f, w.as_deref(), Some(&mut support));
                let mut out = node!(r);
                out.scalar = format!("len {} supp {}", len, fmt_cube(&support));
                out
            }
            G1bOp::LargestCube(a) => {
                let f = self.pos(*a);
                let (r, len) = self.dd.largest_cube(f);
                let mut out = node!(r);
                out.scalar = format!("len {}", len);
                out
            }
            G1bOp::ShortestLength(a, w) => {
                let f = self.pos(*a);
                G1bResult::scalar(self.dd.shortest_length(f, w.as_deref()).to_string())
            }
            G1bOp::Decreasing(a, i) => {
                let f = self.pos(*a);
                node!(self.dd.decreasing(f, *i))
            }
            G1bOp::Increasing(a, i) => {
                let f = self.pos(*a);
                node!(self.dd.increasing(f, *i))
            }
            G1bOp::EquivDC(a, b, c) => {
                let (f, g, d) = (self.pos(*a), self.pos(*b), self.pos(*c));
                G1bResult::scalar(self.dd.equiv_dc(f, g, d).to_string())
            }
            G1bOp::LeqUnless(a, b, c) => {
                let (f, g, d) = (self.pos(*a), self.pos(*b), self.pos(*c));
                G1bResult::scalar(self.dd.bdd_leq_unless(f, g, d).to_string())
            }
            G1bOp::MakePrime(a, b) => {
                let (f, g) = (self.pos(*a), self.pos(*b));
                let cube = self.dd.largest_cube(f).0;
                let cube = self.keep(cube).unwrap();
                let u = self.dd.bdd_or(f, g);
                let u = self.keep(u).unwrap();
                let p = self.dd.bdd_make_prime(cube, u);
                let p = self.keep(p);
                self.deref_opt(Some(u));
                G1bResult { nodes: vec![p, Some(cube)], scalar: String::new() }
            }
            G1bOp::MaximallyExpand(a, b, mask) => {
                let (f0, g0) = (self.pos(*a), self.pos(*b));
                let lb = self.dd.largest_cube(f0).0;
                let lb = self.keep(lb).unwrap();
                if lb == self.dd.read_logic_zero() {
                    self.deref_opt(Some(lb));
                    return G1bResult::scalar("skip".to_string());
                }
                let mut arr = vec![2i32; size];
                assert_eq!(self.dd.bdd_to_cube_array(lb, &mut arr), 1);
                for (i, x) in arr.iter_mut().enumerate() {
                    if (mask >> (i % 64)) & 1 == 0 {
                        *x = 2;
                    }
                }
                let ub = self.dd.cube_array_to_bdd(&arr);
                let ub = self.keep(ub).unwrap();
                let f = self.dd.bdd_or(f0, g0);
                let f = self.keep(f).unwrap();
                let r = self.dd.bdd_maximally_expand(lb, ub, f);
                let r = self.keep(r);
                self.deref_opt(Some(f));
                G1bResult { nodes: vec![r, Some(lb), Some(ub)], scalar: String::new() }
            }
            G1bOp::LargestPrimeUnate(terms, pol) => {
                let z = self.dd.read_logic_zero();
                let mut f = self.keep(Some(z)).unwrap();
                for t in terms {
                    let one = self.dd.read_one();
                    let mut cube = self.keep(Some(one)).unwrap();
                    for &v in t {
                        let lit = self.dd.bdd_ith_var(v as i32).unwrap().not_cond(pol[v] == 0);
                        let n = self.dd.bdd_and(cube, lit);
                        let n = self.keep(n).unwrap();
                        self.deref_opt(Some(cube));
                        cube = n;
                    }
                    let n = self.dd.bdd_or(f, cube);
                    let n = self.keep(n).unwrap();
                    self.deref_opt(Some(cube));
                    self.deref_opt(Some(f));
                    f = n;
                }
                let vars = self.vars_of(&(0..size).collect::<Vec<_>>());
                let phase = self.dd.bdd_compute_cube(&vars, Some(pol), size as i32);
                let phase = self.keep(phase).unwrap();
                let r = self.dd.bdd_largest_prime_unate(f, phase);
                let r = self.keep(r);
                self.deref_opt(Some(phase));
                G1bResult { nodes: vec![r, Some(f)], scalar: String::new() }
            }
            G1bOp::LiteralSetIntersection(a, b) => {
                let (f, g) = (self.pos(*a), self.pos(*b));
                let zero = self.dd.read_logic_zero();
                let cf = self.dd.largest_cube(f).0;
                let cf = self.keep(cf).unwrap();
                let cg = self.dd.largest_cube(g).0;
                let cg = self.keep(cg).unwrap();
                if cf == zero || cg == zero {
                    self.deref_opt(Some(cf));
                    self.deref_opt(Some(cg));
                    return G1bResult::scalar("skip".to_string());
                }
                let r = self.dd.bdd_literal_set_intersection(cf, cg);
                let r = self.keep(r);
                G1bResult { nodes: vec![r, Some(cf), Some(cg)], scalar: String::new() }
            }
            G1bOp::FindEssential(a) => {
                let f = self.pos(*a);
                node!(self.dd.find_essential(f))
            }
            G1bOp::IsVarEssential(a, id, ph) => {
                let f = self.pos(*a);
                G1bResult::scalar(self.dd.bdd_is_var_essential(f, *id, *ph).to_string())
            }
            G1bOp::TwoLiteralClauses(a) => {
                let f = self.pos(*a);
                let dep0 = size > 0 && self.dd.support_index(f)[0] != 0;
                if dep0 && self.dd.node_read_index(f) != 0 {
                    return G1bResult::scalar("skip".to_string());
                }
                let mut s = String::new();
                match self.dd.find_two_literal_clauses(f) {
                    None => s.push_str("NULL"),
                    Some(t) => {
                        let mut i = 0;
                        while let Some((v1, v2, p1, p2)) = t.read_ith_clause(i) {
                            s.push_str(&format!("({} {} {} {})", v1, v2, p1, p2));
                            i += 1;
                        }
                        t.tlc_info_free();
                    }
                }
                let mut ret = 0;
                let text = self.capture(|dd| ret = dd.print_two_literal_clauses(f, None, None));
                G1bResult::scalar(format!("{}\nret {}\n{}", s, ret, text))
            }
            G1bOp::CofMinterm(a) => {
                let f = self.pos(*a);
                if self.dd.dag_size(f) == 1 {
                    return G1bResult::scalar("skip".to_string());
                }
                match self.dd.cof_minterm(f) {
                    None => G1bResult::scalar("NULL".to_string()),
                    Some(v) => {
                        let v: Vec<u64> = v.iter().map(|x| x.to_bits()).collect();
                        G1bResult::scalar(format!("{:x?}", v))
                    }
                }
            }
            G1bOp::Correlation(a, b) => {
                let (f, g) = (self.pos(*a), self.pos(*b));
                G1bResult::scalar(format!("{:x}", self.dd.bdd_correlation(f, g).to_bits()))
            }
            G1bOp::CorrelationWeights(a, b, prob) => {
                let (f, g) = (self.pos(*a), self.pos(*b));
                let mut prob = prob.clone();
                prob.resize(size, 0.5);
                G1bResult::scalar(format!("{:x}", self.dd.bdd_correlation_weights(f, g, &prob).to_bits()))
            }
            G1bOp::SolveEqn(a, yv) => {
                let n = yv.len();
                let vars = self.vars_of(yv);
                let y = self.dd.bdd_compute_cube(&vars, None, n as i32);
                let y = self.keep(y).unwrap();
                let f = self.pos(*a);
                let mut g = vec![f; n];
                let (cons, yi) = self.dd.solve_eqn(f, y, &mut g, n as i32);
                let cons = self.keep(cons);
                let mut nodes = vec![cons, Some(y)];
                let mut scalar = String::new();
                if cons.is_some() {
                    scalar = format!("yIndex {:?}", yi);
                    let v = self.dd.verify_sol(f, &g, yi, n as i32);
                    let v = self.keep(v);
                    nodes.push(v);
                    nodes.extend(g.iter().map(|&x| Some(x)));
                }
                G1bResult { nodes, scalar }
            }
            G1bOp::Arith(kind, x, y, z) => {
                let n = x.len() as i32;
                let (xv, yv, zv) = (self.vars_of(x), self.vars_of(y), self.vars_of(z));
                let r = match *kind {
                    Arith::Xgty => self.dd.xgty(n, &zv, &xv, &yv),
                    Arith::Xeqy => self.dd.xeqy(n, &xv, &yv),
                    Arith::Dxygtdxz => self.dd.dxygtdxz(n, &xv, &yv, &zv),
                    Arith::Dxygtdyz => self.dd.dxygtdyz(n, &xv, &yv, &zv),
                    Arith::Inequality(c) => self.dd.inequality(n, c, &xv, &yv),
                    Arith::Disequality(c) => self.dd.disequality(n, c, &xv, &yv),
                    Arith::Interval(lo, hi) => self.dd.bdd_interval(n, &xv, lo, hi),
                };
                node!(r)
            }
            G1bOp::PrioritySelect(a, x, y, z, pf) => {
                let n = x.len() as i32;
                let (xv, yv) = (self.vars_of(x), self.vars_of(y));
                let zv = z.as_ref().map(|z| self.vars_of(z));
                let func: cudd::cudd::priority::DdPrfp = match pf {
                    PiFunc::Dxygtdxz => DdManager::dxygtdxz,
                    PiFunc::Dxygtdyz => DdManager::dxygtdyz,
                    PiFunc::Xgty => DdManager::xgty,
                };
                let r = self.pos(*a);
                node!(self.dd.priority_select(r, &xv, &yv, zv.as_deref(), None, n, Some(func)))
            }
            G1bOp::CProjection(a, lits) => {
                let mut arr = vec![2i32; size];
                for &(v, p) in lits {
                    arr[v] = p;
                }
                let y = self.dd.cube_array_to_bdd(&arr);
                let y = self.keep(y).unwrap();
                let r = self.pos(*a);
                let r = self.dd.c_projection(r, y);
                let r = self.keep(r);
                G1bResult { nodes: vec![r, Some(y)], scalar: String::new() }
            }
            G1bOp::MinHammingDist(a, m, ub) => {
                let mut m = m.clone();
                m.resize(size, 0);
                let f = self.pos(*a);
                G1bResult::scalar(self.dd.min_hamming_dist(f, &m, *ub).to_string())
            }
            G1bOp::PrintCover(a, b) => {
                let (f, g) = (self.pos(*a), self.pos(*b));
                let l = self.dd.bdd_and(f, g);
                let l = self.keep(l).unwrap();
                let u = self.dd.bdd_or(f, g);
                let u = self.keep(u).unwrap();
                let mut ret = 0;
                let text = self.capture(|dd| ret = dd.bdd_print_cover(l, u));
                self.deref_opt(Some(l));
                self.deref_opt(Some(u));
                G1bResult::scalar(format!("ret {}\n{}", ret, text))
            }
            G1bOp::EstimateCofactor(a, i, ph) => {
                let f = self.pos(*a);
                G1bResult::scalar(self.dd.estimate_cofactor(f, *i, *ph).to_string())
            }
            G1bOp::EstimateCofactorSimple(a, i) => {
                let f = self.pos(*a);
                G1bResult::scalar(self.dd.estimate_cofactor_simple(f, *i).to_string())
            }
            G1bOp::EpdCountMinterm(a, nv) => {
                let f = self.pos(*a);
                let (ret, e) = self.dd.epd_count_minterm(f, *nv);
                let mut pret = 0;
                let text = self.capture(|dd| pret = dd.epd_print_minterm(f, *nv));
                G1bResult::scalar(format!("{} {:x} {} | {} {}", ret, e.value.to_bits(), e.exponent, pret, text))
            }
            G1bOp::LdblCountMinterm(a, nv) => {
                let f = self.pos(*a);
                let l: LongDouble = self.dd.ldbl_count_minterm(f, *nv);
                let (mant, se) = l.to_x87_bits();
                G1bResult::scalar(format!("{:x} {:x}", mant, se))
            }
            G1bOp::PickOneMinterm(a, vars) => {
                let v = self.vars_of(vars);
                let f = self.pos(*a);
                node!(self.dd.bdd_pick_one_minterm(f, &v, v.len() as i32))
            }
            G1bOp::PickArbitraryMinterms(a, vars, k) => {
                let v = self.vars_of(vars);
                let f = self.pos(*a);
                match self.dd.bdd_pick_arbitrary_minterms(f, &v, v.len() as i32, *k) {
                    None => G1bResult::scalar("NULL".to_string()),
                    Some(ms) => {
                        let nodes = ms.into_iter().map(|m| self.keep(Some(m))).collect();
                        G1bResult { nodes, scalar: "array".to_string() }
                    }
                }
            }
            G1bOp::SubsetWithMaskVars(a, vars, mask) => {
                let v = self.vars_of(vars);
                let m = self.vars_of(mask);
                let f = self.pos(*a);
                node!(self.dd.subset_with_mask_vars(f, &v, v.len() as i32, &m, m.len() as i32))
            }
            G1bOp::AddXeqy(x, y) | G1bOp::AddHamming(x, y) => {
                let n = x.len() as i32;
                let r = if let G1bOp::AddXeqy(..) = op {
                    let xv: Vec<DdNode> = x.iter().map(|&i| self.dd.add_ith_var(i as i32).unwrap()).collect();
                    for &v in &xv {
                        self.dd.ref_(v);
                    }
                    let yv: Vec<DdNode> = y.iter().map(|&i| self.dd.add_ith_var(i as i32).unwrap()).collect();
                    for &v in &yv {
                        self.dd.ref_(v);
                    }
                    let r = self.dd.add_xeqy(n, &xv, &yv);
                    let r = self.keep(r);
                    for &v in xv.iter().chain(&yv) {
                        self.dd.recursive_deref(v);
                    }
                    r
                } else {
                    let (xv, yv) = (self.vars_of(x), self.vars_of(y));
                    let r = self.dd.add_hamming(&xv, &yv, n);
                    self.keep(r)
                };
                match r {
                    None => G1bResult::scalar("NULL".to_string()),
                    Some(r) => {
                        let rows = assignments(size, 0xadd);
                        let vals: Vec<u64> = rows
                            .iter()
                            .map(|row| {
                                let c = self.dd.eval(r, row);
                                self.dd.v(c).to_bits()
                            })
                            .collect();
                        let ds = self.dd.dag_size(r);
                        self.deref_opt(Some(r));
                        G1bResult::scalar(format!("dag {} {:x?}", ds, vals))
                    }
                }
            }
            G1bOp::PrintSummary(a, n, mode) => {
                let f = a.map(|a| self.pos(a));
                let mut ret = 0;
                let text = self.capture(|dd| ret = dd.print_summary(f, *n, *mode));
                G1bResult::scalar(format!("ret {}\n{}", ret, text))
            }
            G1bOp::ClosestCube(a, b) => {
                let (f, g) = (self.pos(*a), self.pos(*b));
                match self.dd.bdd_closest_cube(f, g) {
                    None => G1bResult { nodes: vec![None], scalar: "dist -1".to_string() },
                    Some((c, d)) => {
                        let mut out = node!(Some(c));
                        out.scalar = format!("dist {}", d);
                        out
                    }
                }
            }
            G1bOp::Primes(a, b) => {
                let (f, g) = (self.pos(*a), self.pos(*b));
                let l = self.dd.bdd_and(f, g);
                let l = self.keep(l).unwrap();
                let u = self.dd.bdd_or(f, g);
                let u = self.keep(u).unwrap();
                let mut s = String::new();
                match self.dd.first_prime(l, u) {
                    None => s.push_str("NULL"),
                    Some(mut gen) => {
                        let mut k = 0;
                        while gen.is_gen_empty() == 0 && k < 200 {
                            s.push_str(&fmt_cube(&gen.cube()[..size]));
                            s.push(' ');
                            self.dd.next_prime(&mut gen);
                            k += 1;
                        }
                        self.dd.gen_free(gen);
                    }
                }
                self.deref_opt(Some(l));
                self.deref_opt(Some(u));
                G1bResult::scalar(s)
            }
        }
    }
}

/// Per-operation coverage counters of a G1b run.
#[derive(Debug, Default, Clone)]
pub struct G1bStats {
    /// operation name -> (applications, non-NULL node results, non-empty
    /// scalar results, skipped applications)
    pub ops: std::collections::BTreeMap<String, (usize, usize, usize, usize)>,
    /// `Cudd_MinHammingDist` calls whose result the model proves
    /// cache-independent (compared exactly: C = Rust = model).
    pub mhd_exact: usize,
    /// `Cudd_MinHammingDist` calls whose result may depend on the local
    /// hash table's hits (C and Rust checked against the model's value set).
    pub mhd_set: usize,
    /// Of `mhd_set`, the calls where C and Rust actually differed.
    pub mhd_differ: usize,
    /// Core `Op::Tree(1, ..)` (print) steps skipped on both sides because
    /// the group tree fails the assertions of `Mtr_PrintGroupedOrder`
    /// (see [`group_tree_printable`]).
    pub tree_print_skipped: usize,
}

impl G1bStats {
    fn bump(&mut self, op: &G1bOp, nodes: usize, scalar: &str) {
        let name = format!("{:?}", op);
        let name = name.split(['(', ' ']).next().unwrap_or("").to_string();
        let e = self.ops.entry(name).or_default();
        e.0 += 1;
        e.1 += nodes;
        e.2 += (!scalar.is_empty() && scalar != "skip") as usize;
        e.3 += (scalar == "skip") as usize;
    }

    pub fn merge(&mut self, other: &G1bStats) {
        for (k, v) in &other.ops {
            let e = self.ops.entry(k.clone()).or_default();
            e.0 += v.0;
            e.1 += v.1;
            e.2 += v.2;
            e.3 += v.3;
        }
        self.mhd_exact += other.mhd_exact;
        self.mhd_set += other.mhd_set;
        self.mhd_differ += other.mhd_differ;
        self.tree_print_skipped += other.tree_print_skipped;
    }
}

/// Model of `cuddMinHammingDistRecur` (cuddPriority.c) used to judge
/// `Cudd_MinHammingDist` results.
///
/// C memoizes `h` per node handle in a local `DdHashTable` (only for nodes
/// with `ref != 1`), keyed by the node only, although `h` depends on the
/// residual bound; and the table's resize rehashes 1-key items with
/// `ddLCHash2(k,k)` while lookups use `ddLCHash1(k)`, so after a resize
/// whether a lookup hits depends on the hashed (address) values. Hence a
/// result can depend on node addresses: C differs from run to run (ASLR) and
/// from Rust (pseudo-addresses).
///
/// Facts used (by induction over the recursion): every value returned for a
/// handle g is <= d(g) (true distance) and is 0 iff d(g) = 0, so the
/// `hT == 0` short-cut and thus the set of (node, bound) visits do not depend
/// on the hits. The model computes, for each visit, the set of values the C
/// algorithm can return: fresh values (combining the children's sets) plus,
/// for `ref != 1` nodes, any value computed at another visit of the same
/// handle. A singleton set means the result is cache-independent.
struct MhdModel<'a> {
    dd: &'a DdManager,
    minterm: &'a [i32],
    dist: HashMap<DdNode, i64>,
    bounds: HashMap<DdNode, BTreeSet<i32>>,
    fresh: HashMap<(DdNode, i32), BTreeSet<i32>>,
}

const MHD_INF: i64 = i64::MAX / 4;

impl<'a> MhdModel<'a> {
    fn new(dd: &'a DdManager, minterm: &'a [i32]) -> Self {
        MhdModel { dd, minterm, dist: HashMap::new(), bounds: HashMap::new(), fresh: HashMap::new() }
    }

    fn is_const(&self, g: DdNode) -> bool {
        self.dd.is_constant(g) != 0
    }

    /// Children in the order the recursion visits them (T' first).
    fn kids(&self, g: DdNode) -> (DdNode, DdNode) {
        let c = g.is_complement();
        let (mut t, mut e) = (self.dd.t(g).not_cond(c), self.dd.e(g).not_cond(c));
        if self.minterm[self.dd.node_read_index(g) as usize] == 0 {
            std::mem::swap(&mut t, &mut e);
        }
        (t, e)
    }

    /// True minimum distance from the minterm to the on-set of g.
    fn d(&mut self, g: DdNode) -> i64 {
        if self.is_const(g) {
            return if g == self.dd.read_one() { 0 } else { MHD_INF };
        }
        if let Some(&v) = self.dist.get(&g) {
            return v;
        }
        let (t, e) = self.kids(g);
        let v = self.d(t).min(self.d(e) + 1);
        self.dist.insert(g, v);
        v
    }

    /// Records the visits of the cache-free recursion.
    fn visit(&mut self, g: DdNode, b: i32) {
        if b == 0 || self.is_const(g) {
            return;
        }
        if !self.bounds.entry(g).or_default().insert(b) {
            return;
        }
        let (t, e) = self.kids(g);
        self.visit(t, b);
        if self.d(t) != 0 {
            self.visit(e, b - 1);
        }
    }

    /// Values a call (g, b) can return.
    fn values(&mut self, g: DdNode, b: i32) -> BTreeSet<i32> {
        if b == 0 {
            return [0].into();
        }
        if self.is_const(g) {
            return [if g == self.dd.read_one() { 0 } else { b }].into();
        }
        let mut v = self.fresh_values(g, b);
        if self.dd.node_ref_count(g) != 1 {
            let bs: Vec<i32> = self.bounds.get(&g).map(|s| s.iter().copied().collect()).unwrap_or_default();
            for b2 in bs {
                v.extend(self.fresh_values(g, b2));
            }
        }
        v
    }

    fn fresh_values(&mut self, g: DdNode, b: i32) -> BTreeSet<i32> {
        if let Some(v) = self.fresh.get(&(g, b)) {
            return v.clone();
        }
        let (t, e) = self.kids(g);
        let vt = self.values(t, b);
        let v: BTreeSet<i32> = if self.d(t) == 0 {
            [0].into()
        } else {
            let ve = self.values(e, b - 1);
            vt.iter().flat_map(|&x| ve.iter().map(move |&y| x.min(y + 1))).collect()
        };
        self.fresh.insert((g, b), v.clone());
        v
    }

    /// `(min(d(f), ub), possible results)`.
    fn run(dd: &DdManager, f: DdNode, minterm: &[i32], ub: i32) -> (i32, BTreeSet<i32>) {
        let mut m = MhdModel::new(dd, minterm);
        let exact = m.d(f).min(ub as i64) as i32;
        m.visit(f, ub);
        let set = m.values(f, ub);
        (exact, set)
    }
}

/// Checks a `Cudd_MinHammingDist` result pair against `MhdModel`: if the
/// model proves the result cache-independent, C = Rust = `min(d, ub)`;
/// otherwise both must lie in the model's set of possible results. The
/// model's `min(d, ub)` is itself checked against the truth table `rows`
/// (equality if `rows` is the full table, else an upper bound).
fn check_min_hamming(
    r: &RSide,
    f: DdNode,
    minterm: &[i32],
    ub: i32,
    rows: &[Vec<i32>],
    (cs, rs): (&str, &str),
    st: &mut G1bStats,
) -> Result<(), String> {
    let (exact, set) = mhd_model(r, f, minterm, ub);
    check_min_hamming_with(r, f, minterm, ub, rows, (exact, set), (cs, rs), st)
}

/// [`MhdModel::run`] with the minterm padded to the manager's size.
fn mhd_model(r: &RSide, f: DdNode, minterm: &[i32], ub: i32) -> (i32, BTreeSet<i32>) {
    let mut m = minterm.to_vec();
    m.resize(r.dd.read_size() as usize, 0);
    MhdModel::run(&r.dd, f, &m, ub)
}

/// Pins the constants `0..=ub` on both sides. The recursion creates a
/// constant (`cuddUniqueConst`) for each value it stores in its table, and
/// releases it at the end; in a cache-dependent call the two sides can
/// compute different sets of fresh values, so without the pins `keys` and
/// `dead` could differ afterwards. Release with [`unpin_constants`].
fn pin_constants(c: &mut CSide, r: &mut RSide, ub: i32) -> (Vec<*mut CDdNode>, Vec<DdNode>) {
    let mut cp = Vec::new();
    let mut rp = Vec::new();
    for v in 0..=ub {
        // SAFETY: c.dd is a live manager; the constant is referenced at once.
        unsafe {
            let n = Cudd_addConst(c.dd, v as c_double);
            assert!(!n.is_null(), "C Cudd_addConst failed");
            ffi::Cudd_Ref(n);
            cp.push(n);
        }
        let n = r.dd.add_const(v as f64).expect("Rust add_const failed");
        r.dd.ref_(n);
        rp.push(n);
    }
    (cp, rp)
}

fn unpin_constants(c: &mut CSide, r: &mut RSide, (cp, rp): (Vec<*mut CDdNode>, Vec<DdNode>)) {
    for n in cp {
        // SAFETY: n was referenced by pin_constants.
        unsafe { ffi::Cudd_RecursiveDeref(c.dd, n) };
    }
    for n in rp {
        r.dd.recursive_deref(n);
    }
}

#[allow(clippy::too_many_arguments)]
fn check_min_hamming_with(
    r: &RSide,
    f: DdNode,
    minterm: &[i32],
    ub: i32,
    rows: &[Vec<i32>],
    (exact, set): (i32, BTreeSet<i32>),
    (cs, rs): (&str, &str),
    st: &mut G1bStats,
) -> Result<(), String> {
    let nvars = r.dd.read_size() as usize;
    let mut m = minterm.to_vec();
    m.resize(nvars, 0);
    if !set.contains(&exact) {
        return Err(format!("model error: exact {} not in {:?}", exact, set));
    }
    let table = r
        .eval_rows(f, rows)
        .iter()
        .zip(rows)
        .filter(|(&on, _)| on)
        .map(|(_, row)| (0..nvars).filter(|&i| (row[i] != 0) != (m[i] != 0)).count() as i64)
        .min()
        .unwrap_or(MHD_INF)
        .min(ub as i64) as i32;
    if (nvars <= crate::FULL_TABLE_VARS && exact != table) || exact > table {
        return Err(format!("model distance {} disagrees with the truth table ({})", exact, table));
    }
    let cv: i32 = cs.parse().map_err(|_| format!("C result {:?}", cs))?;
    let rv: i32 = rs.parse().map_err(|_| format!("Rust result {:?}", rs))?;
    if set.len() == 1 {
        st.mhd_exact += 1;
        if cv != exact || rv != exact {
            return Err(format!("cache-independent call: C {} Rust {} expected {}", cv, rv, exact));
        }
    } else {
        st.mhd_set += 1;
        st.mhd_differ += (cv != rv) as usize;
        if !set.contains(&cv) || !set.contains(&rv) {
            return Err(format!("C {} Rust {} not in the possible results {:?} (exact {})", cv, rv, set, exact));
        }
    }
    Ok(())
}

/// `Cudd_MinHammingDist` on random functions of fresh managers, built by
/// lockstep core operations so that many nodes are shared (`ref != 1`) and
/// the C local hash table can return values computed under other bounds.
/// Each call is checked by `check_min_hamming` against the full truth
/// table. Returns the counts of both kinds of check.
pub fn min_hamming_semantic(seed: u64, cases: usize, nvars: usize) -> Result<G1bStats, String> {
    fn push(c: &mut CSide, r: &mut RSide, op: Op) -> usize {
        c.apply(&op);
        r.apply(&op);
        r.pool.len() - 1
    }
    let mut rng = Rng::new(seed);
    let mut st = G1bStats::default();
    let rows = assignments(nvars, seed);
    for case in 0..cases {
        let mut c = CSide::new(nvars as u32);
        let mut r = RSide::new(nvars as u32);
        for k in 0..nvars {
            push(&mut c, &mut r, Op::IthVar(k));
        }
        /* Random functions, mostly conjunctions (small on-sets). */
        for _ in 0..40 {
            let op = match rng.below(7) {
                0..=3 => Op::And(rng.below(1 << 16), rng.below(1 << 16)),
                4 => Op::Or(rng.below(1 << 16), rng.below(1 << 16)),
                5 => Op::Xor(rng.below(1 << 16), rng.below(1 << 16)),
                _ => Op::Ite(rng.below(1 << 16), rng.below(1 << 16), rng.below(1 << 16)),
            };
            push(&mut c, &mut r, op);
        }
        /* Threshold functions "at least j of the literals" over a random
         * subset of variables with random phases: every node is shared by
         * many paths reaching it with different residual bounds, the case in
         * which the C table reuses truncated values. */
        let zero = push(&mut c, &mut r, Op::Xor(0, 0));
        let one = push(&mut c, &mut r, Op::Xnor(0, 0));
        let mut lits: Vec<(usize, bool)> = Vec::new();
        for v in 0..nvars {
            if rng.below(5) != 0 {
                lits.push((v, rng.below(2) == 0));
            }
        }
        let kmax = lits.len().min(6);
        let mut next: Vec<usize> = (0..=kmax).map(|j| if j == 0 { one } else { zero }).collect();
        for &(v, pos) in lits.iter().rev() {
            let mut cur = vec![one];
            for j in 1..=kmax {
                let (hit, miss) = (next[j - 1], next[j]);
                let (t, e) = if pos { (hit, miss) } else { (miss, hit) };
                cur.push(push(&mut c, &mut r, Op::Ite(v, t, e)));
            }
            next = cur;
        }
        let thresholds = next;
        /* Combinations of thresholds with the random functions. */
        for _ in 0..10 {
            let t = thresholds[rng.below(thresholds.len())];
            let op = if rng.below(2) == 0 { Op::And(t, rng.below(1 << 16)) } else { Op::Or(t, rng.below(1 << 16)) };
            push(&mut c, &mut r, op);
        }
        if c.pool.len() != r.pool.len() {
            return Err(format!("case {}: pool sizes differ", case));
        }
        for _ in 0..30 {
            let len = r.pool.len();
            let a = match rng.below(3) {
                0 => thresholds[rng.below(thresholds.len())],
                1 => len - 1 - rng.below(len.min(20)),
                _ => rng.below(1 << 16),
            };
            let mut m: Vec<i32> = (0..nvars).map(|_| rng.below(2) as i32).collect();
            let ub = rng.below(nvars + 2) as i32;
            let mut m2 = m.clone();
            // SAFETY: pool nodes are referenced nodes of the C manager; the
            // minterm covers all variables.
            let cv = unsafe { Cudd_MinHammingDist(c.dd, c.pos(a), m2.as_mut_ptr(), ub) };
            let f = r.pos(a);
            let rv = r.dd.min_hamming_dist(f, &m, ub);
            m.truncate(nvars);
            check_min_hamming(&r, f, &m, ub, &rows, (&cv.to_string(), &rv.to_string()), &mut st)
                .map_err(|e| format!("case {} MinHammingDist(pool {}, {:?}, {}): {}", case, a, m, ub, e))?;
        }
    }
    Ok(st)
}

/// Whether a group tree passes the assertions of `Mtr_PrintGroupedOrder`
/// (mtrGroup.c:640-649, in particular mtrGroup.c:648: every child lies
/// within its parent's level range). The core `Op::Tree(0, ..)` makes
/// groups with `Mtr_MakeGroup` directly on the manager's tree, which leaves
/// the group's `index` at 0 (only `Cudd_MakeTreeNode` sets it). A later
/// variable insertion (`cuddInsertSubtables`) runs `ddPatchTree`, which
/// moves every such group to `low = perm[index]` = `perm[0]`; the group can
/// then stick out of its parent, and printing the tree aborts C on the
/// assertion at mtrGroup.c:648 (seen at salt 82003, seed 82003901:
/// Tree(0) at step 305, NewVarAtLevel at step 385, Tree(1) at step 461).
/// The state is invalid for the C library, so such prints are skipped on
/// both sides.
///
/// Returns the pre-order listing `(depth, flags, low, size, index)` of the
/// Rust tree and whether it is printable.
pub fn group_tree_printable(dd: &DdManager) -> (Vec<[u32; 5]>, bool) {
    fn walk(mtr: &cudd::mtr::MtrArena, root: cudd::mtr::MtrNode, depth: u32, out: &mut Vec<[u32; 5]>) -> bool {
        let rd = &mtr[root];
        out.push([depth, rd.flags as u32, rd.low as u32, rd.size as u32, rd.index as u32]);
        let mut ok = rd.younger.is_none_or(|y| mtr[y].elder == Some(root))
            && rd.elder.is_none_or(|e| mtr[e].younger == Some(root));
        let (low, end) = (rd.low as u64, rd.low as u64 + rd.size as u64);
        let mut child = rd.child;
        while let Some(ch) = child {
            let cd = &mtr[ch];
            ok &= cd.low as u64 >= low && cd.low as u64 + cd.size as u64 <= end && cd.parent == Some(root);
            ok &= walk(mtr, ch, depth + 1, out);
            child = cd.younger;
        }
        ok
    }
    let mut out = Vec::new();
    let ok = match dd.read_tree() {
        Some(t) => walk(dd.mtr(), t, 0, &mut out),
        None => true,
    };
    (out, ok)
}

/// [`group_tree_printable`] on the C manager's tree (`struct MtrNode_`
/// read field by field: four `MtrHalfWord`s, then parent, child, elder,
/// younger).
fn c_group_tree_printable(c: &CSide) -> (Vec<[u32; 5]>, bool) {
    #[repr(C)]
    struct CMtr {
        flags: u32,
        low: u32,
        size: u32,
        index: u32,
        parent: *const CMtr,
        child: *const CMtr,
        elder: *const CMtr,
        younger: *const CMtr,
    }
    /// # Safety
    /// `root` points to a live node of a well-linked C group tree.
    unsafe fn walk(root: *const CMtr, depth: u32, out: &mut Vec<[u32; 5]>) -> bool {
        let rd = &*root;
        out.push([depth, rd.flags, rd.low, rd.size, rd.index]);
        let mut ok = (rd.younger.is_null() || (*rd.younger).elder == root)
            && (rd.elder.is_null() || (*rd.elder).younger == root);
        let (low, end) = (rd.low as u64, rd.low as u64 + rd.size as u64);
        let mut child = rd.child;
        while !child.is_null() {
            let cd = &*child;
            ok &= cd.low as u64 >= low && cd.low as u64 + cd.size as u64 <= end && cd.parent == root;
            ok &= walk(child, depth + 1, out);
            child = cd.younger;
        }
        ok
    }
    let mut out = Vec::new();
    // SAFETY: the tree belongs to the live C manager; MtrHalfWord is
    // uint32_t in this build (see ffi::mtr_size).
    let ok = unsafe {
        let t = ffi::Cudd_ReadTree(c.dd) as *const CMtr;
        t.is_null() || walk(t, 0, &mut out)
    };
    (out, ok)
}

/// Runs one lockstep sequence in which about `g1b_percent` percent of the
/// steps are G1b operations. Returns the first mismatch, if any.
pub fn run_g1b(cfg: &RunConfig, g1b_percent: usize) -> Result<(RunStats, G1bStats), Mismatch> {
    let mut st = G1bStats::default();
    let mut rng = Rng::new(cfg.seed ^ 0x61B6_1B61);
    let mut c = CSide::with_sizes(cfg.init_vars, cfg.unique_slots, cfg.cache_size);
    let mut r = RSide::with_sizes(cfg.init_vars, cfg.unique_slots, cfg.cache_size);
    let seed32 = (cfg.seed % 1000) as i32 + 1;
    c.srandom(seed32);
    r.dd.srandom(seed32);
    let mut stats = RunStats::default();
    let fail = |step: usize, what: String| Mismatch { seed: cfg.seed, step, op: Op::NewVar, what };
    let verbose = cfg.verbose || std::env::var_os("CUDD_DIFFTEST_VERBOSE").is_some();

    for step in 1..=cfg.steps {
        let last: String;
        let nvars = r.dd.read_size() as usize;
        let use_g1b = nvars > 0 && r.pool.len() >= 2 && rng.below(100) < g1b_percent;
        if use_g1b {
            let op = gen_g1b(&mut rng, nvars);
            last = format!("{:?}", op);
            if verbose {
                eprintln!("seed {} step {} {:?}", cfg.seed, step, op);
            }
            /* MinHammingDist: model first; pin constants if the result may
             * depend on the local hash table (see pin_constants). */
            let mhd = match &op {
                G1bOp::MinHammingDist(a, m, ub) => Some(mhd_model(&r, r.pos(*a), m, *ub)),
                _ => None,
            };
            let pins = match (&op, &mhd) {
                (G1bOp::MinHammingDist(_, _, ub), Some((_, set))) if set.len() > 1 => {
                    Some(pin_constants(&mut c, &mut r, *ub))
                }
                _ => None,
            };
            let co = c.apply_g1b(&op);
            let ro = r.apply_g1b(&op);
            if let Some(p) = pins {
                unpin_constants(&mut c, &mut r, p);
            }
            let rows = assignments(r.dd.read_size() as usize, cfg.seed ^ (step as u64).wrapping_mul(0x9E37_79B9));
            let what = |m: String| fail(step, format!("{:?}: {}", op, m));
            if let (G1bOp::MinHammingDist(a, m, ub), Some(model)) = (&op, mhd) {
                /* Result may depend on the local hash table (addresses). */
                check_min_hamming_with(&r, r.pos(*a), m, *ub, &rows, model, (&co.scalar, &ro.scalar), &mut st)
                    .map_err(&what)?;
            } else if co.scalar != ro.scalar {
                return Err(what(format!("result C {:?} Rust {:?}", co.scalar, ro.scalar)));
            }
            if co.nodes.len() != ro.nodes.len() {
                return Err(what(format!("node counts C {} Rust {}", co.nodes.len(), ro.nodes.len())));
            }
            let mut nonnull = 0;
            for (k, (cn, rn)) in co.nodes.iter().zip(&ro.nodes).enumerate() {
                match (cn, rn) {
                    (None, None) => {}
                    (Some(cn), Some(rn)) => {
                        compare_node(&c, &mut r, *cn, *rn, &rows).map_err(|m| what(format!("node {}: {}", k, m)))?;
                        nonnull += 1;
                    }
                    _ => {
                        return Err(what(format!("node {}: NULL C {} Rust {}", k, cn.is_none(), rn.is_none())));
                    }
                }
            }
            if c.error_code() != r.dd.read_error_code() as i32 {
                return Err(what(format!("error code C {} Rust {}", c.error_code(), r.dd.read_error_code() as i32)));
            }
            c.clear_error_code();
            r.dd.clear_error_code();
            st.bump(&op, nonnull, &co.scalar);
            /* The first node result joins the pool, the others are freed. */
            for (k, (cn, rn)) in co.nodes.into_iter().zip(ro.nodes).enumerate() {
                if k == 0 && cn.is_some() {
                    c.pool.push(cn.unwrap());
                    r.pool.push(rn.unwrap());
                } else {
                    c.deref_opt(cn);
                    r.deref_opt(rn);
                }
            }
        } else {
            let op = gen_op(&mut rng, r.pool.len(), nvars, cfg.max_vars, cfg.pool_max);
            last = format!("{:?}", op);
            if verbose {
                eprintln!("seed {} step {} {:?}", cfg.seed, step, op);
            }
            if matches!(op, Op::Tree(1, ..)) {
                /* C would abort at mtrGroup.c:648 on an inconsistent tree
                 * (see group_tree_printable); both trees must agree. */
                let (rt, rok) = group_tree_printable(&r.dd);
                let (ct, cok) = c_group_tree_printable(&c);
                if (&ct, cok) != (&rt, rok) {
                    return Err(fail(step, format!("{}: group trees differ:\n  C    {:?}\n  Rust {:?}", last, ct, rt)));
                }
                if !rok {
                    st.tree_print_skipped += 1;
                    continue;
                }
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
                    if cs != rs && !crate::soft_gc_result(&c, &mut r, &op, step, &mut stats.diverged_at) {
                        return Err(what(format!("result C {} Rust {}", cs, rs)));
                    }
                }
                (co, ro) => return Err(what(format!("result kinds differ: {:?} / {:?}", co, ro))),
            }
        }
        crate::check_counters_soft(&c, &mut r, step, &mut stats.diverged_at)
            .map_err(|m| fail(step, format!("{}: {}", last, m)))?;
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
    stats.final_counters = Some(r.counters());
    stats.final_soft = Some(r.soft_counters());
    Ok((stats, st))
}

/// Semantic check of `Cudd_bddClippingAnd` / `Cudd_bddClippingAndAbstract`
/// on both sides: random functions over `nvars` variables are built in
/// fresh managers, and the over- (direction 1) and under-approximations
/// (direction 0) are checked against the exact conjunction (and existential
/// abstraction) on each side. Returns `(cases, identical results)`.
///
/// V-gaps: reference counts are checked after every call too. Once the
/// result, the exact function and the cube are released, `Cudd_CheckZeroRef`
/// must be back to its value before the call on each side (a missing deref
/// inside the clipping recursion leaves a referenced node behind), and the
/// two managers are compared with [`crate::check_counters_soft`] (exact
/// until the clipping caches make them diverge, then the live state).
pub fn clipping_semantic(seed: u64, cases: usize, nvars: usize) -> Result<(usize, usize), String> {
    let mut rng = Rng::new(seed);
    let mut same = 0;
    let mut total = 0;
    for case in 0..cases {
        let mut c = CSide::new(nvars as u32);
        let mut r = RSide::new(nvars as u32);
        /* Build random functions by lockstep core operations. */
        for k in 0..nvars {
            c.apply(&Op::IthVar(k));
            r.apply(&Op::IthVar(k));
        }
        for _ in 0..40 {
            let op = match rng.below(4) {
                0 => Op::And(rng.below(1 << 16), rng.below(1 << 16)),
                1 => Op::Or(rng.below(1 << 16), rng.below(1 << 16)),
                2 => Op::Xor(rng.below(1 << 16), rng.below(1 << 16)),
                _ => Op::Ite(rng.below(1 << 16), rng.below(1 << 16), rng.below(1 << 16)),
            };
            c.apply(&op);
            r.apply(&op);
        }
        let rows = assignments(nvars, seed ^ case as u64);
        let mut diverged_at = None;
        for step in 0..20 {
            let (a, b, h) = (rng.below(1 << 16), rng.below(1 << 16), rng.below(1 << 16));
            let (czr, rzr) = (c.check_zero_ref(), r.check_zero_ref());
            let depth = rng.below(8) as i32;
            let dir = rng.below(2) as i32;
            let abs = rng.below(2) == 1;
            // SAFETY: pool nodes are referenced nodes of the C manager.
            let (ct, cx) = unsafe {
                let (f, g, hh) = (c.pos(a), c.pos(b), c.pos(h));
                let cube = c.keep(ffi::Cudd_Support(c.dd, hh)).unwrap();
                let exact = if abs {
                    let fg = c.keep(ffi::Cudd_bddAnd(c.dd, f, g)).unwrap();
                    let e = c.keep(exist(c.dd, fg, cube)).unwrap();
                    c.deref_opt(Some(fg));
                    e
                } else {
                    c.keep(ffi::Cudd_bddAnd(c.dd, f, g)).unwrap()
                };
                let res = if abs {
                    Cudd_bddClippingAndAbstract(c.dd, f, g, cube, depth, dir)
                } else {
                    Cudd_bddClippingAnd(c.dd, f, g, depth, dir)
                };
                let res = c.keep(res).ok_or("C clipping returned NULL")?;
                let t = (c.eval_rows(res, &rows), c.eval_rows(exact, &rows));
                c.deref_opt(Some(res));
                c.deref_opt(Some(exact));
                c.deref_opt(Some(cube));
                t
            };
            let (rt, rx) = {
                let (f, g, hh) = (r.pos(a), r.pos(b), r.pos(h));
                let cube = r.dd.support(hh);
                let cube = r.keep(cube).unwrap();
                let fg = r.dd.bdd_and(f, g);
                let fg = r.keep(fg).unwrap();
                let exact = if abs {
                    let e = r.dd.bdd_exist_abstract(fg, cube);
                    let e = r.keep(e).unwrap();
                    r.deref_opt(Some(fg));
                    e
                } else {
                    fg
                };
                let res = if abs {
                    r.dd.bdd_clipping_and_abstract(f, g, cube, depth, dir)
                } else {
                    r.dd.bdd_clipping_and(f, g, depth, dir)
                };
                let res = r.keep(res).ok_or("Rust clipping returned NULL")?;
                let t = (r.eval_rows(res, &rows), r.eval_rows(exact, &rows));
                r.deref_opt(Some(res));
                r.deref_opt(Some(exact));
                r.deref_opt(Some(cube));
                t
            };
            if cx != rx {
                return Err(format!("case {}: exact results differ", case));
            }
            let (czr2, rzr2) = (c.check_zero_ref(), r.check_zero_ref());
            if (czr2, rzr2) != (czr, rzr) {
                return Err(format!(
                    "case {} step {}: clipping{} (depth {}, dir {}) leaks references: CheckZeroRef C {} -> {}, Rust {} -> {}",
                    case,
                    step,
                    if abs { "AndAbstract" } else { "And" },
                    depth,
                    dir,
                    czr,
                    czr2,
                    rzr,
                    rzr2
                ));
            }
            crate::check_counters_soft(&c, &mut r, step, &mut diverged_at)
                .map_err(|m| format!("case {} step {}: {}", case, step, m))?;
            for (side, t) in [("C", &ct), ("Rust", &rt)] {
                let ok = t.iter().zip(&cx).all(|(&res, &ex)| if dir == 1 { !ex || res } else { !res || ex });
                if !ok {
                    return Err(format!(
                        "case {}: {} clipping{} (depth {}, dir {}) violates its bound",
                        case,
                        side,
                        if abs { "AndAbstract" } else { "And" },
                        depth,
                        dir
                    ));
                }
            }
            total += 1;
            same += (ct == rt) as usize;
        }
        if c.debug_check() != 0 || r.debug_check() != 0 {
            return Err(format!("case {}: DebugCheck failed", case));
        }
    }
    Ok((total, same))
}

extern "C" {
    fn Cudd_bddExistAbstract(m: *mut CDdManager, f: *mut CDdNode, cube: *mut CDdNode) -> *mut CDdNode;
}

/// `Cudd_bddExistAbstract` (declared here to keep the shared ffi.rs as is).
unsafe fn exist(dd: *mut CDdManager, f: *mut CDdNode, cube: *mut CDdNode) -> *mut CDdNode {
    Cudd_bddExistAbstract(dd, f, cube)
}

/// Semantic check of `Cudd_bddClosestCube` on both sides: random functions
/// over `nvars` (<= 10) variables are built in fresh managers; the distance
/// must be the minimum Hamming distance between f and g on both sides (so C
/// and Rust agree on it), and every minterm of the returned cube must be in
/// f and at that distance from g. Returns `(cases, identical cubes)`.
pub fn closest_cube_semantic(seed: u64, cases: usize, nvars: usize) -> Result<(usize, usize), String> {
    assert!(nvars <= 10);
    let mut rng = Rng::new(seed);
    let mut same = 0;
    let mut total = 0;
    let rows = assignments(nvars, 0);
    for case in 0..cases {
        let mut c = CSide::new(nvars as u32);
        let mut r = RSide::new(nvars as u32);
        for k in 0..nvars {
            c.apply(&Op::IthVar(k));
            r.apply(&Op::IthVar(k));
        }
        for _ in 0..40 {
            let op = match rng.below(4) {
                0 => Op::And(rng.below(1 << 16), rng.below(1 << 16)),
                1 => Op::Or(rng.below(1 << 16), rng.below(1 << 16)),
                2 => Op::Nand(rng.below(1 << 16), rng.below(1 << 16)),
                _ => Op::Ite(rng.below(1 << 16), rng.below(1 << 16), rng.below(1 << 16)),
            };
            c.apply(&op);
            r.apply(&op);
        }
        for _ in 0..20 {
            let op = G1bOp::ClosestCube(rng.below(1 << 16), rng.below(1 << 16));
            let (a, b) = match op {
                G1bOp::ClosestCube(a, b) => (a, b),
                _ => unreachable!(),
            };
            let tf = r.eval_rows(r.pos(a), &rows);
            let tg = r.eval_rows(r.pos(b), &rows);
            if tf != c.eval_rows(c.pos(a), &rows) || tg != c.eval_rows(c.pos(b), &rows) {
                return Err(format!("case {}: operands differ", case));
            }
            let co = c.apply_g1b(&op);
            let ro = r.apply_g1b(&op);
            if co.scalar != ro.scalar {
                return Err(format!("case {}: distances differ: C {} Rust {}", case, co.scalar, ro.scalar));
            }
            let gmins: Vec<usize> = (0..rows.len()).filter(|&k| tg[k]).collect();
            let fmins: Vec<usize> = (0..rows.len()).filter(|&k| tf[k]).collect();
            let best = fmins
                .iter()
                .flat_map(|&x| gmins.iter().map(move |&y| (x ^ y).count_ones() as i32))
                .min();
            let expect = format!("dist {}", best.unwrap_or(i32::MIN));
            if co.scalar != expect {
                return Err(format!("case {}: distance {} expected {}", case, co.scalar, expect));
            }
            let ct = co.nodes[0].map(|n| c.eval_rows(n, &rows));
            let rt = ro.nodes[0].map(|n| r.eval_rows(n, &rows));
            for (side, t) in [("C", &ct), ("Rust", &rt)] {
                let t = t.as_ref().ok_or(format!("case {}: {} returned NULL", case, side))?;
                if let Some(best) = best {
                    for k in (0..rows.len()).filter(|&k| t[k]) {
                        let d = gmins.iter().map(|&y| (k ^ y).count_ones() as i32).min().unwrap();
                        if !tf[k] || d != best {
                            return Err(format!("case {}: {} cube has a minterm outside f or not closest", case, side));
                        }
                    }
                    if !t.iter().any(|&x| x) {
                        return Err(format!("case {}: {} cube is empty", case, side));
                    }
                }
            }
            total += 1;
            same += (ct == rt) as usize;
            c.deref_opt(co.nodes[0]);
            r.deref_opt(ro.nodes[0]);
        }
        if c.debug_check() != 0 || r.debug_check() != 0 {
            return Err(format!("case {}: DebugCheck failed", case));
        }
    }
    Ok((total, same))
}
