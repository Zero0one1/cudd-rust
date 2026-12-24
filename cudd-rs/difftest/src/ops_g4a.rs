//! Differential tests for the ZDD algebra (package G4a): cuddZddSetop.c,
//! cuddZddFuncs.c, cuddZddCount.c, cuddZddIsop.c, cuddZddPort.c,
//! cuddZddMisc.c, cuddZddUtil.c.
//!
//! Two kinds of runs:
//!
//! * [`run_lockstep`]: a random sequence of [`ZOp`]s applied to a C and a
//!   Rust manager with `nb` BDD variables (created at random levels) and the
//!   ZDD variables of `Cudd_zddVarsFromBddVars(dd, mult)`. Two pools (ZDDs
//!   and BDDs) are kept with identical positions. After every step: ZDD
//!   results are compared as families of sets and by `Cudd_zddDagSize`; BDD
//!   results by truth table and `Cudd_DagSize`; printed output (minterms,
//!   covers, debug prints with node lists, paths, dot dumps) as text, with
//!   addresses renamed; and the counters `keys`, `dead`, `keysZ`, `deadZ`
//!   (parsed from `Cudd_PrintInfo`), `Cudd_zddReadNodeCount`, `slots`,
//!   `minDead`, the number of GCs and the ZDD variable order.
//! * [`run_oneshot`]: fresh managers per trial for the operations that C
//!   cannot run in a long sequence: `Cudd_zddDiffConst` (C crashes when a
//!   cached `DD_NON_CONSTANT` is looked up again) and `Cudd_zddDivide`,
//!   `Cudd_zddDivideF`, `Cudd_zddUnateProduct` (C corrupts the ZDD dead count
//!   in `cuddZddGetCofactors2`, so its next GC aborts; the port fixes it).
//!   Results and `keysZ` are compared; Rust must pass `Cudd_DebugCheck`.
//!
//! Seeds are perturbed by env `CUDD_DIFFTEST_SALT` and run lengths scaled
//! by env `CUDD_DIFFTEST_SCALE` (see [`salt`], [`scale`]).

#![allow(non_snake_case)]

use std::collections::{BTreeSet, HashMap};
use std::ffi::CStr;
use std::io::Write;
use std::os::raw::{c_char, c_double, c_int, c_long};
use std::ptr;

use cudd::{DdManager, DdNode};

use crate::ffi::{self, DdManager as CMgr, DdNode as CNode};
use crate::Rng;

/// Opaque C `FILE`.
#[repr(C)]
pub struct File {
    _private: [u8; 0],
}

/// Opaque C `DdGen`.
#[repr(C)]
pub struct CGen {
    _private: [u8; 0],
}

extern "C" {
    /* libc */
    fn open_memstream(ptr: *mut *mut c_char, sizeloc: *mut usize) -> *mut File;
    fn fclose(fp: *mut File) -> c_int;
    fn fflush(fp: *mut File) -> c_int;
    fn free(p: *mut std::ffi::c_void);

    /* cuddAPI.c */
    fn Cudd_zddIthVar(dd: *mut CMgr, i: c_int) -> *mut CNode;
    fn Cudd_zddVarsFromBddVars(dd: *mut CMgr, multiplicity: c_int) -> c_int;
    fn Cudd_ReadZddOne(dd: *mut CMgr, i: c_int) -> *mut CNode;
    fn Cudd_ReadZero(dd: *mut CMgr) -> *mut CNode;
    fn Cudd_ReadZddSize(dd: *mut CMgr) -> c_int;
    fn Cudd_ReadPermZdd(dd: *mut CMgr, i: c_int) -> c_int;
    fn Cudd_zddReadNodeCount(dd: *mut CMgr) -> c_long;
    fn Cudd_PrintInfo(dd: *mut CMgr, fp: *mut File) -> c_int;
    fn Cudd_SetStdout(dd: *mut CMgr, fp: *mut File);
    fn Cudd_ReadStdout(dd: *mut CMgr) -> *mut File;
    fn Cudd_T(node: *mut CNode) -> *mut CNode;
    fn Cudd_E(node: *mut CNode) -> *mut CNode;
    fn Cudd_NodeReadIndex(node: *mut CNode) -> u32;
    fn Cudd_RecursiveDerefZdd(dd: *mut CMgr, n: *mut CNode);
    fn Cudd_IsGenEmpty(gen: *mut CGen) -> c_int;
    fn Cudd_GenFree(gen: *mut CGen) -> c_int;

    /* cuddZddSetop.c */
    fn Cudd_zddIte(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, h: *mut CNode) -> *mut CNode;
    fn Cudd_zddUnion(dd: *mut CMgr, p: *mut CNode, q: *mut CNode) -> *mut CNode;
    fn Cudd_zddIntersect(dd: *mut CMgr, p: *mut CNode, q: *mut CNode) -> *mut CNode;
    fn Cudd_zddDiff(dd: *mut CMgr, p: *mut CNode, q: *mut CNode) -> *mut CNode;
    fn Cudd_zddDiffConst(dd: *mut CMgr, p: *mut CNode, q: *mut CNode) -> *mut CNode;
    fn Cudd_zddSubset1(dd: *mut CMgr, p: *mut CNode, var: c_int) -> *mut CNode;
    fn Cudd_zddSubset0(dd: *mut CMgr, p: *mut CNode, var: c_int) -> *mut CNode;
    fn Cudd_zddChange(dd: *mut CMgr, p: *mut CNode, var: c_int) -> *mut CNode;

    /* cuddZddFuncs.c */
    fn Cudd_zddProduct(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_zddUnateProduct(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_zddWeakDiv(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_zddDivide(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_zddWeakDivF(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_zddDivideF(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_zddComplement(dd: *mut CMgr, node: *mut CNode) -> *mut CNode;

    /* cuddZddIsop.c */
    fn Cudd_zddIsop(dd: *mut CMgr, L: *mut CNode, U: *mut CNode, zdd_I: *mut *mut CNode) -> *mut CNode;
    fn Cudd_bddIsop(dd: *mut CMgr, L: *mut CNode, U: *mut CNode) -> *mut CNode;
    fn Cudd_MakeBddFromZddCover(dd: *mut CMgr, node: *mut CNode) -> *mut CNode;

    /* cuddZddPort.c */
    fn Cudd_zddPortFromBdd(dd: *mut CMgr, B: *mut CNode) -> *mut CNode;
    fn Cudd_zddPortToBdd(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;

    /* cuddZddCount.c, cuddZddMisc.c */
    fn Cudd_zddCount(zdd: *mut CMgr, P: *mut CNode) -> c_int;
    fn Cudd_zddCountDouble(zdd: *mut CMgr, P: *mut CNode) -> c_double;
    fn Cudd_zddDagSize(p_node: *mut CNode) -> c_int;
    fn Cudd_zddCountMinterm(zdd: *mut CMgr, node: *mut CNode, path: c_int) -> c_double;

    /* cuddZddUtil.c */
    fn Cudd_zddPrintMinterm(zdd: *mut CMgr, node: *mut CNode) -> c_int;
    fn Cudd_zddPrintCover(zdd: *mut CMgr, node: *mut CNode) -> c_int;
    fn Cudd_zddPrintDebug(zdd: *mut CMgr, f: *mut CNode, n: c_int, pr: c_int) -> c_int;
    fn Cudd_zddFirstPath(zdd: *mut CMgr, f: *mut CNode, path: *mut *mut c_int) -> *mut CGen;
    fn Cudd_zddNextPath(gen: *mut CGen, path: *mut *mut c_int) -> c_int;
    fn Cudd_zddCoverPathToString(zdd: *mut CMgr, path: *mut c_int, str_: *mut c_char) -> *mut c_char;
    fn Cudd_zddSupport(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_ReadZddTree(dd: *mut CMgr) -> *mut ffi::MtrNode;
    fn Cudd_SetZddTree(dd: *mut CMgr, tree: *mut ffi::MtrNode);
    fn Cudd_FreeZddTree(dd: *mut CMgr);
    fn Cudd_ReadInvPerm(dd: *mut CMgr, i: c_int) -> c_int;
    fn Cudd_zddDumpDot(
        dd: *mut CMgr,
        n: c_int,
        f: *mut *mut CNode,
        inames: *const *const c_char,
        onames: *const *const c_char,
        fp: *mut File,
    ) -> c_int;
}

/// Initial computed-table size of lockstep managers: `CUDD_CACHE_SLOTS`,
/// or env `G4A_CACHE` (used to show that some counter differences come
/// from cache-slot collisions, which depend on node addresses).
pub fn cache_slots() -> u32 {
    crate::env_parse("G4A_CACHE", cudd::CUDD_CACHE_SLOTS)
}

/// `CUDD_DIFFTEST_SALT` (default 0): added to every seed.
pub fn salt() -> u64 {
    crate::env_parse("CUDD_DIFFTEST_SALT", 0)
}

/// `CUDD_DIFFTEST_SCALE` (default 1): multiplies steps and trial counts.
pub fn scale() -> usize {
    crate::env_parse("CUDD_DIFFTEST_SCALE", 1).max(1)
}

/// A family of sets (bit i = ZDD variable i).
pub type FamSet = BTreeSet<u32>;

/// Families are enumerated only up to this many ZDD variables (the ZDD
/// variable count can grow: `Cudd_zddSupport` creates BDD variables and the
/// ISOP functions then create ZDD variables `2 * index + 1`).
pub const FAM_MAX_VARS: i32 = 12;

/// Printing operations and path enumeration run only on ZDDs with at most
/// this many sets (their output is linear in the number of paths); larger
/// ones compare `Cudd_zddCountDouble` instead.
pub const PRINT_MAX_PATHS: f64 = 4096.0;

/// A ZDD result as compared between C and Rust: its family of sets (when
/// the manager has at most [`FAM_MAX_VARS`] ZDD variables) and its DAG in
/// canonical form: nodes numbered in depth-first post-order (then before
/// else), each `(index, then, else)` with `-1` = empty, `-2` = base. ZDDs
/// are canonical for a variable order, so with equal `permZ` (also
/// compared) equal DAGs mean equal families of any size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fam {
    pub sets: Option<FamSet>,
    pub dag: Vec<(u32, i32, i32)>,
}

/// Canonical DAG serialisation shared by both sides; `node(f)` returns
/// `Err(false)` for the empty family, `Err(true)` for the base, else
/// `Ok((index, then, else))`.
fn ser_dag<K: Copy + Eq + std::hash::Hash>(
    f: K,
    node: &dyn Fn(K) -> Result<(u32, K, K), bool>,
) -> Vec<(u32, i32, i32)> {
    fn rec<K: Copy + Eq + std::hash::Hash>(
        f: K,
        node: &dyn Fn(K) -> Result<(u32, K, K), bool>,
        ids: &mut HashMap<K, i32>,
        out: &mut Vec<(u32, i32, i32)>,
    ) -> i32 {
        match node(f) {
            Err(false) => -1,
            Err(true) => -2,
            Ok((v, t, e)) => {
                if let Some(&id) = ids.get(&f) {
                    return id;
                }
                let ti = rec(t, node, ids, out);
                let ei = rec(e, node, ids, out);
                out.push((v, ti, ei));
                let id = out.len() as i32 - 1;
                ids.insert(f, id);
                id
            }
        }
    }
    let mut out = Vec::new();
    rec(f, node, &mut HashMap::new(), &mut out);
    out
}

/// One step of a ZDD lockstep run. Operand fields are pool positions (ZDD
/// pool for `a`, `b`, `c` unless noted; `x`, `y` index the BDD pool).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ZOp {
    /// `Cudd_zddIthVar(i % sizeZ)`.
    IthVar(usize),
    /// `Cudd_ReadZddOne(i % (sizeZ + 1))`.
    ReadZddOne(usize),
    /// `Cudd_zddChange(DD_ONE, v)`: a singleton family.
    Singleton(usize),
    Union(usize, usize),
    Intersect(usize, usize),
    Diff(usize, usize),
    Ite(usize, usize, usize),
    Subset1(usize, usize),
    Subset0(usize, usize),
    Change(usize, usize),
    /// Covers (multiplicity 2 only).
    Product(usize, usize),
    WeakDiv(usize, usize),
    WeakDivF(usize, usize),
    Complement(usize),
    /// `Cudd_MakeBddFromZddCover` (result in the BDD pool).
    MakeBdd(usize),
    /// `Cudd_zddIsop(L = x & y, U = x | y)`: BDD and ZDD results.
    Isop(usize, usize),
    /// `Cudd_bddIsop(x & y, x | y)`.
    BddIsop(usize, usize),
    /// `Cudd_zddPortFromBdd(x)` (multiplicity 1 only).
    PortFromBdd(usize),
    /// `Cudd_zddPortToBdd(a)` (multiplicity 1 only).
    PortToBdd(usize),
    /// `Cudd_zddSupport(a)` (BDD result).
    Support(usize),
    /// BDD operands.
    BIthVar(usize),
    BAnd(usize, usize),
    BOr(usize, usize),
    BXor(usize, usize),
    BNot(usize),
    /// Scalars.
    Count(usize),
    CountDouble(usize),
    CountMinterm(usize, usize),
    PrintMinterm(usize),
    PrintCover(usize),
    PrintDebug(usize, usize),
    Paths(usize),
    DumpDot(usize, usize),
    ReadNodeCount,
    /// Dereference / GC.
    ZDeref(usize),
    BDeref(usize),
    GarbageCollect,
}

/// Result of a step on one side.
#[derive(Debug, PartialEq)]
pub enum ZRes {
    /// New ZDD (family, zddDagSize) or NULL.
    Zdd(Option<(Fam, i32)>),
    /// New BDD (truth table, DagSize) or NULL.
    Bdd(Option<(Vec<bool>, i32)>),
    /// ISOP: BDD and ZDD.
    Pair(Option<((Vec<bool>, i32), (Fam, i32))>),
    Scalar(String),
    /// Return value of `cuddGarbageCollect` (number of dead nodes freed):
    /// a dead-node count, compared like `keys`/`dead` (see
    /// [`ZStats::diverged_at`]).
    Freed(i32),
    Unit,
}

/// Cache statistics (look-ups, hits, slots) of the C side.
fn c_cache_stats(c: &ZCSide) -> (f64, f64, u32) {
    // SAFETY: read-only accessors.
    unsafe { (ffi::Cudd_ReadCacheLookUps(c.dd), ffi::Cudd_ReadCacheHits(c.dd), ffi::Cudd_ReadCacheSlots(c.dd)) }
}

/// Cache statistics (look-ups, hits, slots) of the Rust side.
fn r_cache_stats(r: &ZRSide) -> (f64, f64, u32) {
    (r.dd.read_cache_look_ups(), r.dd.read_cache_hits(), r.dd.read_cache_slots())
}

/// Counters that must agree exactly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZCounters {
    pub keys: u32,
    pub dead: u32,
    pub keys_z: u64,
    pub dead_z: u64,
    pub zdd_node_count: i64,
    pub slots: u32,
    pub min_dead: u32,
    pub gcs: i32,
    pub size: i32,
    pub size_z: i32,
    pub perm_z: Vec<i32>,
}

/// True when C's `Cudd_zddIthVar(i)` has undefined behaviour: it tests the
/// index (`i < sizeZ - 1`) and reads `univ[permZ[i] + 1]`, past the end of
/// `univ` when `i`'s level is the last one. (The defined but wrong case,
/// index `sizeZ - 1` at a higher level, is compared: the port keeps it.)
fn ithvar_c_bug(i: usize, level: usize, sz: usize) -> bool {
    i + 1 < sz && level + 1 >= sz
}

/// True when a cover operation is undefined in C because the manager has an
/// odd number of ZDD variables. The cover code pairs ZDD variables `2i` and
/// `2i + 1`: `cuddZddGetCofactors3` (cuddZddFuncs.c:1341) and so
/// `cuddZddProduct`, `cuddZddWeakDiv(F)` and `cuddMakeBddFromZddCover`
/// (cuddZddIsop.c:797) read `permZ[cuddZddGetNegVarIndex(v)]` =
/// `permZ[v | 1]` (cuddZddFuncs.c:1543-1549), which for `v = sizeZ - 1` is
/// `permZ[sizeZ]`: an entry C never set (`cuddResizeTableZdd` initialises
/// only `permZ[0..=index]`, cuddTable.c:2331), so C's result depends on heap
/// garbage, and the port's `perm_z` has no such entry (it panics). The
/// harness reaches an odd `sizeZ` with multiplicity 2: `Cudd_zddSupport`
/// makes BDD variables for every ZDD index, and `Cudd_zddIsop` on such a BDD
/// variable `v` creates only ZDD variable `2v` when the cover has only the
/// positive literal (cuddZddIsop.c:493-508), giving `sizeZ = 2v + 1` (seen
/// at salt 471236, seed 471245: Isop at step 1237 makes sizeZ 21,
/// Complement at step 1699 reads permZ[21]). Such steps are skipped on
/// both sides. (`Cudd_zddIsop` itself is kept: its products multiply a
/// single literal, so they never reach the `2v` cofactor of both operands.)
fn cover_op_c_ub(op: &ZOp, sz: usize) -> bool {
    sz % 2 == 1
        && matches!(op, ZOp::Product(..) | ZOp::WeakDiv(..) | ZOp::WeakDivF(..) | ZOp::Complement(_) | ZOp::MakeBdd(_))
}

/// Renames hexadecimal tokens (`0x...`) by order of first appearance.
pub fn rename_hex(s: &str) -> String {
    let mut map: HashMap<String, usize> = HashMap::new();
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'0' && i + 1 < b.len() && b[i + 1] == b'x' {
            let mut j = i + 2;
            while j < b.len() && b[j].is_ascii_hexdigit() {
                j += 1;
            }
            let tok = &s[i..j];
            let n = map.len();
            let id = *map.entry(tok.to_string()).or_insert(n);
            out.push_str(&format!("N{}", id));
            i = j;
        } else {
            out.push(b[i] as char);
            i += 1;
        }
    }
    out
}

/// Replaces hexadecimal tokens by `X` and sorts the lines (for output whose
/// order depends on hash values of addresses). Dot node names are printed
/// with `%#lx`, which gives a bare `0` (no `0x`) when the masked address is
/// zero; a quoted `"0"` that is not a `label` value is masked as well.
pub fn mask_hex_sorted(s: &str) -> String {
    let mut lines: Vec<String> = s
        .lines()
        .map(|l| {
            let mut l = l.to_string();
            let mut from = 0;
            while let Some(k) = l[from..].find("\"0\"").map(|k| k + from) {
                if l[..k].ends_with("label = ") {
                    from = k + 3;
                } else {
                    l.replace_range(k..k + 3, "\"0x0\"");
                    from = k + 5;
                }
            }
            let l = l.as_str();
            let mut out = String::new();
            let b = l.as_bytes();
            let mut i = 0;
            while i < b.len() {
                if b[i] == b'0' && i + 1 < b.len() && b[i + 1] == b'x' {
                    let mut j = i + 2;
                    while j < b.len() && b[j].is_ascii_hexdigit() {
                        j += 1;
                    }
                    out.push('X');
                    i = j;
                } else {
                    out.push(b[i] as char);
                    i += 1;
                }
            }
            out
        })
        .collect();
    lines.sort();
    lines.join("\n")
}

fn parse_info(s: &str, key: &str) -> u64 {
    s.lines()
        .find_map(|l| l.strip_prefix(key).map(|r| r.trim().parse().unwrap()))
        .unwrap_or_else(|| panic!("PrintInfo line {:?} missing", key))
}

/* ---------------------------------------------------------------------- */
/* C side                                                                  */
/* ---------------------------------------------------------------------- */

/// The C side of a ZDD lockstep run.
pub struct ZCSide {
    pub dd: *mut CMgr,
    pub zpool: Vec<*mut CNode>,
    pub bpool: Vec<*mut CNode>,
    pub nb: usize,
}

/// Runs `f` with the manager's `out` redirected to a memory stream and
/// returns what was written.
fn c_capture(dd: *mut CMgr, f: impl FnOnce(*mut File)) -> String {
    // SAFETY: open_memstream/fclose/free are used as documented; the buffer
    // is valid after fclose until freed.
    unsafe {
        let mut buf: *mut c_char = ptr::null_mut();
        let mut size: usize = 0;
        let fp = open_memstream(&mut buf, &mut size);
        assert!(!fp.is_null());
        let old = Cudd_ReadStdout(dd);
        Cudd_SetStdout(dd, fp);
        f(fp);
        fflush(fp);
        Cudd_SetStdout(dd, old);
        fclose(fp);
        let bytes = std::slice::from_raw_parts(buf as *const u8, size).to_vec();
        free(buf as *mut std::ffi::c_void);
        String::from_utf8(bytes).unwrap()
    }
}

/// Family of a C ZDD.
fn c_family(dd: *mut CMgr, f: *mut CNode) -> Fam {
    // SAFETY: f is a node of dd; read-only accessors.
    unsafe {
        let (zero, one) = (Cudd_ReadZero(dd), ffi::Cudd_ReadOne(dd));
        let node = |n: *mut CNode| {
            if n == zero {
                Err(false)
            } else if n == one {
                Err(true)
            } else {
                Ok((Cudd_NodeReadIndex(n), Cudd_T(n), Cudd_E(n)))
            }
        };
        let sets = if Cudd_ReadZddSize(dd) <= FAM_MAX_VARS { Some(c_family_set(dd, f)) } else { None };
        Fam { sets, dag: ser_dag(f, &node) }
    }
}

fn c_family_set(dd: *mut CMgr, f: *mut CNode) -> FamSet {
    fn rec(dd: *mut CMgr, f: *mut CNode, memo: &mut HashMap<usize, FamSet>) -> FamSet {
        // SAFETY: f is a node of dd.
        unsafe {
            if f == Cudd_ReadZero(dd) {
                return FamSet::new();
            }
            if f == ffi::Cudd_ReadOne(dd) {
                return [0u32].into_iter().collect();
            }
            if let Some(r) = memo.get(&(f as usize)) {
                return r.clone();
            }
            let v = Cudd_NodeReadIndex(f);
            let mut r = rec(dd, Cudd_E(f), memo);
            for s in rec(dd, Cudd_T(f), memo) {
                r.insert(s | (1 << v));
            }
            memo.insert(f as usize, r.clone());
            r
        }
    }
    rec(dd, f, &mut HashMap::new())
}

impl ZCounters {
    /// The address-independent part read from the counters: variable counts
    /// and ZDD order. The live node measure is `Cudd_CheckZeroRef` (see
    /// `run_lockstep`), as in `crate::check_counters_soft`; `keys - dead`
    /// and `Cudd_zddReadNodeCount` (keysZ - deadZ) are not used, because the
    /// dead counts themselves depend on the cache.
    pub fn live(&self) -> (i32, i32, &[i32]) {
        (self.size, self.size_z, &self.perm_z)
    }
}

impl ZCSide {
    /// `Cudd_Init(0, 0, ..)`, `nb` BDD variables at the given levels, then
    /// `Cudd_zddVarsFromBddVars(dd, mult)`.
    pub fn new(levels: &[i32], mult: i32) -> ZCSide {
        // SAFETY: plain C calls; the manager is freed in Drop.
        unsafe {
            let dd = ffi::Cudd_Init(0, 0, ffi::CUDD_UNIQUE_SLOTS, cache_slots(), 0);
            assert!(!dd.is_null());
            for &l in levels {
                assert!(!ffi::Cudd_bddNewVarAtLevel(dd, l).is_null());
            }
            assert_eq!(Cudd_zddVarsFromBddVars(dd, mult), 1);
            crate::stress::cfg::init_c(dd);
            ZCSide { dd, zpool: Vec::new(), bpool: Vec::new(), nb: levels.len() }
        }
    }

    fn z(&self, i: usize) -> *mut CNode {
        self.zpool[i % self.zpool.len()]
    }

    fn b(&self, i: usize) -> *mut CNode {
        self.bpool[i % self.bpool.len()]
    }

    fn zres(&mut self, n: *mut CNode) -> ZRes {
        if n.is_null() {
            return ZRes::Zdd(None);
        }
        // SAFETY: n is a result of this manager.
        unsafe {
            ffi::Cudd_Ref(n);
            self.zpool.push(n);
            ZRes::Zdd(Some((c_family(self.dd, n), Cudd_zddDagSize(n))))
        }
    }

    fn bdata(&self, n: *mut CNode) -> (Vec<bool>, i32) {
        /* Cudd_zddSupport may create BDD variables (ZDD indices >= size). */
        // SAFETY: plain accessor.
        let size = unsafe { ffi::Cudd_ReadSize(self.dd) } as usize;
        let rows = crate::assignments(size, 0);
        // SAFETY: n is a node of this manager; each row covers all variables.
        unsafe {
            let one = ffi::Cudd_ReadOne(self.dd);
            let t = rows
                .iter()
                .map(|row| {
                    let mut inputs: Vec<c_int> = row.clone();
                    ffi::Cudd_Eval(self.dd, n, inputs.as_mut_ptr()) == one
                })
                .collect();
            (t, ffi::Cudd_DagSize(n))
        }
    }

    fn bres(&mut self, n: *mut CNode) -> ZRes {
        if n.is_null() {
            return ZRes::Bdd(None);
        }
        // SAFETY: n is a result of this manager.
        unsafe { ffi::Cudd_Ref(n) };
        self.bpool.push(n);
        ZRes::Bdd(Some(self.bdata(n)))
    }

    /// Applies `op`; node results are referenced and pushed on the pools.
    pub fn apply(&mut self, op: &ZOp) -> ZRes {
        if crate::stress::cfg::skip_named(crate::stress::cfg::variant_name(&format!("{:?}", op))) {
            return ZRes::Scalar("skipped (stress config)".to_string());
        }
        let dd = self.dd;
        // SAFETY: all pointers come from this manager and are referenced.
        unsafe {
            let sz = Cudd_ReadZddSize(dd) as usize;
            match *op {
                ZOp::IthVar(i) if ithvar_c_bug(i % sz, Cudd_ReadPermZdd(dd, (i % sz) as c_int) as usize, sz) => {
                    ZRes::Scalar("zddIthVar C UB case skipped".to_string())
                }
                _ if cover_op_c_ub(op, sz) => ZRes::Scalar("cover op with odd sizeZ skipped".to_string()),
                ZOp::PrintMinterm(a) | ZOp::PrintCover(a) | ZOp::PrintDebug(a, _) | ZOp::Paths(a)
                    if Cudd_zddCountDouble(dd, self.z(a)) > PRINT_MAX_PATHS =>
                {
                    ZRes::Scalar(format!("print skipped: {} paths", Cudd_zddCountDouble(dd, self.z(a))))
                }
                ZOp::IthVar(i) => self.zres(Cudd_zddIthVar(dd, (i % sz) as c_int)),
                ZOp::ReadZddOne(i) => self.zres(Cudd_ReadZddOne(dd, (i % (sz + 1)) as c_int)),
                ZOp::Singleton(v) => self.zres(Cudd_zddChange(dd, ffi::Cudd_ReadOne(dd), (v % sz) as c_int)),
                ZOp::Union(a, b) => self.zres(Cudd_zddUnion(dd, self.z(a), self.z(b))),
                ZOp::Intersect(a, b) => self.zres(Cudd_zddIntersect(dd, self.z(a), self.z(b))),
                ZOp::Diff(a, b) => self.zres(Cudd_zddDiff(dd, self.z(a), self.z(b))),
                ZOp::Ite(a, b, c) => self.zres(Cudd_zddIte(dd, self.z(a), self.z(b), self.z(c))),
                ZOp::Subset1(a, v) => self.zres(Cudd_zddSubset1(dd, self.z(a), (v % sz) as c_int)),
                ZOp::Subset0(a, v) => self.zres(Cudd_zddSubset0(dd, self.z(a), (v % sz) as c_int)),
                ZOp::Change(a, v) => self.zres(Cudd_zddChange(dd, self.z(a), (v % sz) as c_int)),
                ZOp::Product(a, b) => self.zres(Cudd_zddProduct(dd, self.z(a), self.z(b))),
                /* Dividing by the empty family is invalid input: C uses the
                ** index of the constant node as a variable (out-of-bounds
                ** permZ access or a huge table resize). */
                ZOp::WeakDiv(_, b) | ZOp::WeakDivF(_, b) if self.z(b) == Cudd_ReadZero(dd) => {
                    ZRes::Scalar("division by empty skipped".to_string())
                }
                ZOp::WeakDiv(a, b) => self.zres(Cudd_zddWeakDiv(dd, self.z(a), self.z(b))),
                ZOp::WeakDivF(a, b) => self.zres(Cudd_zddWeakDivF(dd, self.z(a), self.z(b))),
                ZOp::Complement(a) => self.zres(Cudd_zddComplement(dd, self.z(a))),
                ZOp::MakeBdd(a) => self.bres(Cudd_MakeBddFromZddCover(dd, self.z(a))),
                ZOp::Isop(x, y) | ZOp::BddIsop(x, y) => {
                    let l = ffi::Cudd_bddAnd(dd, self.b(x), self.b(y));
                    ffi::Cudd_Ref(l);
                    let u = ffi::Cudd_bddOr(dd, self.b(x), self.b(y));
                    ffi::Cudd_Ref(u);
                    let res = if let ZOp::Isop(..) = *op {
                        let mut zi: *mut CNode = ptr::null_mut();
                        let r = Cudd_zddIsop(dd, l, u, &mut zi);
                        if r.is_null() {
                            ZRes::Pair(None)
                        } else {
                            ffi::Cudd_Ref(r);
                            ffi::Cudd_Ref(zi);
                            self.bpool.push(r);
                            self.zpool.push(zi);
                            ZRes::Pair(Some((self.bdata(r), (c_family(dd, zi), Cudd_zddDagSize(zi)))))
                        }
                    } else {
                        let r = Cudd_bddIsop(dd, l, u);
                        self.bres(r)
                    };
                    ffi::Cudd_RecursiveDeref(dd, l);
                    ffi::Cudd_RecursiveDeref(dd, u);
                    res
                }
                ZOp::PortFromBdd(x) => self.zres(Cudd_zddPortFromBdd(dd, self.b(x))),
                ZOp::PortToBdd(a) => self.bres(Cudd_zddPortToBdd(dd, self.z(a))),
                ZOp::Support(a) => self.bres(Cudd_zddSupport(dd, self.z(a))),
                ZOp::BIthVar(i) => self.bres(ffi::Cudd_bddIthVar(dd, (i % self.nb) as c_int)),
                ZOp::BAnd(x, y) => self.bres(ffi::Cudd_bddAnd(dd, self.b(x), self.b(y))),
                ZOp::BOr(x, y) => self.bres(ffi::Cudd_bddOr(dd, self.b(x), self.b(y))),
                ZOp::BXor(x, y) => self.bres(ffi::Cudd_bddXor(dd, self.b(x), self.b(y))),
                ZOp::BNot(x) => self.bres((self.b(x) as usize ^ 1) as *mut CNode),
                ZOp::Count(a) => ZRes::Scalar(Cudd_zddCount(dd, self.z(a)).to_string()),
                ZOp::CountDouble(a) => ZRes::Scalar(format!("{:e}", Cudd_zddCountDouble(dd, self.z(a)))),
                ZOp::CountMinterm(a, p) => {
                    ZRes::Scalar(format!("{:e}", Cudd_zddCountMinterm(dd, self.z(a), (p % (sz + 1)) as c_int)))
                }
                ZOp::PrintMinterm(a) => {
                    let f = self.z(a);
                    let mut r = 0;
                    let s = c_capture(dd, |_| r = Cudd_zddPrintMinterm(dd, f));
                    ZRes::Scalar(format!("{} {}", r, s))
                }
                ZOp::PrintCover(a) => {
                    let f = self.z(a);
                    let mut r = 0;
                    let s = c_capture(dd, |_| r = Cudd_zddPrintCover(dd, f));
                    ZRes::Scalar(format!("{} {}", r, s))
                }
                ZOp::PrintDebug(a, pr) => {
                    let f = self.z(a);
                    let mut r = 0;
                    let s = c_capture(dd, |_| r = Cudd_zddPrintDebug(dd, f, sz as c_int, (pr % 5) as c_int));
                    ZRes::Scalar(format!("{} {}", r, rename_hex(&s)))
                }
                ZOp::Paths(a) => {
                    let f = self.z(a);
                    let mut out = String::new();
                    let mut path: *mut c_int = ptr::null_mut();
                    let gen = Cudd_zddFirstPath(dd, f, &mut path);
                    let mut buf = vec![0 as c_char; sz / 2 + 2];
                    while Cudd_IsGenEmpty(gen) == 0 {
                        let p = std::slice::from_raw_parts(path, sz);
                        out.push_str(&format!("{:?}", p));
                        if sz % 2 == 0 {
                            let s = Cudd_zddCoverPathToString(dd, path, buf.as_mut_ptr());
                            out.push_str(&format!(" {}", CStr::from_ptr(s).to_str().unwrap()));
                        }
                        out.push('\n');
                        Cudd_zddNextPath(gen, &mut path);
                    }
                    Cudd_GenFree(gen);
                    ZRes::Scalar(out)
                }
                ZOp::DumpDot(a, b) => {
                    let mut fs = [self.z(a), self.z(b)];
                    let mut r = 0;
                    let s = c_capture(dd, |fp| r = Cudd_zddDumpDot(dd, 2, fs.as_mut_ptr(), ptr::null(), ptr::null(), fp));
                    ZRes::Scalar(format!("{} {}", r, mask_hex_sorted(&s)))
                }
                ZOp::ReadNodeCount => ZRes::Scalar(Cudd_zddReadNodeCount(dd).to_string()),
                ZOp::ZDeref(a) => {
                    let k = a % self.zpool.len();
                    let n = self.zpool.swap_remove(k);
                    Cudd_RecursiveDerefZdd(dd, n);
                    ZRes::Unit
                }
                ZOp::BDeref(x) => {
                    let k = x % self.bpool.len();
                    let n = self.bpool.swap_remove(k);
                    ffi::Cudd_RecursiveDeref(dd, n);
                    ZRes::Unit
                }
                ZOp::GarbageCollect => ZRes::Freed(ffi::cuddGarbageCollect(dd, 1)),
            }
        }
    }

    /// Counters; `keysZ`/`deadZ` (parsed from `Cudd_PrintInfo`, which scans
    /// the cache and is slow) only if `full`, else 0.
    pub fn counters(&self, full: bool) -> ZCounters {
        let dd = self.dd;
        // SAFETY: read-only accessors and PrintInfo on a memory stream.
        unsafe {
            let info = if full {
                c_capture(dd, |fp| {
                    Cudd_PrintInfo(dd, fp);
                })
            } else {
                "Number of ZDD nodes: 0\nNumber of dead ZDD nodes: 0\n".to_string()
            };
            let size_z = Cudd_ReadZddSize(dd);
            ZCounters {
                keys: ffi::Cudd_ReadKeys(dd),
                dead: ffi::Cudd_ReadDead(dd),
                keys_z: parse_info(&info, "Number of ZDD nodes:"),
                dead_z: parse_info(&info, "Number of dead ZDD nodes:"),
                zdd_node_count: Cudd_zddReadNodeCount(dd) as i64,
                slots: ffi::Cudd_ReadSlots(dd),
                min_dead: ffi::Cudd_ReadMinDead(dd),
                gcs: ffi::Cudd_ReadGarbageCollections(dd),
                size: ffi::Cudd_ReadSize(dd),
                size_z,
                perm_z: (0..size_z).map(|i| Cudd_ReadPermZdd(dd, i)).collect(),
            }
        }
    }

    pub fn debug_check(&self) -> i32 {
        // SAFETY: plain C call (its error messages go to the manager's err).
        unsafe { ffi::Cudd_DebugCheck(self.dd) }
    }

    /// `Cudd_CheckZeroRef`: nodes (BDD, ZDD and constants) with references
    /// other than the projection functions; clears the death row.
    pub fn check_zero_ref(&self) -> i32 {
        // SAFETY: plain C call on this manager.
        unsafe { ffi::Cudd_CheckZeroRef(self.dd) }
    }
}

impl Drop for ZCSide {
    fn drop(&mut self) {
        if self.dd.is_null() {
            return;
        }
        // SAFETY: pool nodes belong to this manager; it is freed once.
        unsafe {
            for &n in &self.zpool {
                Cudd_RecursiveDerefZdd(self.dd, n);
            }
            for &n in &self.bpool {
                ffi::Cudd_RecursiveDeref(self.dd, n);
            }
            crate::stress::cfg::before_quit_c(self.dd);
            ffi::Cudd_Quit(self.dd);
        }
    }
}

/* ---------------------------------------------------------------------- */
/* Rust side                                                               */
/* ---------------------------------------------------------------------- */

/// Shared in-memory writer used as the Rust manager's `out`.
#[derive(Clone, Default)]
struct Buf(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);

impl Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn r_capture(dd: &mut DdManager, f: impl FnOnce(&mut DdManager)) -> String {
    let buf = Buf::default();
    let old = dd.set_stdout(Box::new(buf.clone()));
    f(dd);
    dd.set_stdout(old);
    let v = std::mem::take(&mut *buf.0.borrow_mut());
    String::from_utf8(v).unwrap()
}

/// Family of a Rust ZDD.
pub fn r_family(dd: &DdManager, f: DdNode) -> Fam {
    let (zero, one) = (dd.read_zero(), dd.read_one());
    let node = |n: DdNode| {
        if n == zero {
            Err(false)
        } else if n == one {
            Err(true)
        } else {
            Ok((dd.node_read_index(n), dd.t(n), dd.e(n)))
        }
    };
    let sets = if dd.read_zdd_size() <= FAM_MAX_VARS { Some(r_family_set(dd, f)) } else { None };
    Fam { sets, dag: ser_dag(f, &node) }
}

fn r_family_set(dd: &DdManager, f: DdNode) -> FamSet {
    fn rec(dd: &DdManager, f: DdNode, memo: &mut HashMap<DdNode, FamSet>) -> FamSet {
        if f == dd.read_zero() {
            return FamSet::new();
        }
        if f == dd.read_one() {
            return [0u32].into_iter().collect();
        }
        if let Some(r) = memo.get(&f) {
            return r.clone();
        }
        let v = dd.node_read_index(f);
        let mut r = rec(dd, dd.e(f), memo);
        for s in rec(dd, dd.t(f), memo) {
            r.insert(s | (1 << v));
        }
        memo.insert(f, r.clone());
        r
    }
    rec(dd, f, &mut HashMap::new())
}

/// The Rust side of a ZDD lockstep run.
pub struct ZRSide {
    pub dd: DdManager,
    pub zpool: Vec<DdNode>,
    pub bpool: Vec<DdNode>,
    pub nb: usize,
}

impl ZRSide {
    pub fn new(levels: &[i32], mult: i32) -> ZRSide {
        let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cache_slots(), 0).expect("init");
        for &l in levels {
            dd.bdd_new_var_at_level(l).expect("new var");
        }
        assert_eq!(dd.zdd_vars_from_bdd_vars(mult), 1);
        let dd = crate::stress::cfg::init_r(dd);
        ZRSide { dd, zpool: Vec::new(), bpool: Vec::new(), nb: levels.len() }
    }

    fn z(&self, i: usize) -> DdNode {
        self.zpool[i % self.zpool.len()]
    }

    fn b(&self, i: usize) -> DdNode {
        self.bpool[i % self.bpool.len()]
    }

    fn zres(&mut self, n: Option<DdNode>) -> ZRes {
        match n {
            None => ZRes::Zdd(None),
            Some(n) => {
                self.dd.ref_(n);
                self.zpool.push(n);
                ZRes::Zdd(Some((r_family(&self.dd, n), self.dd.zdd_dag_size(n))))
            }
        }
    }

    fn bdata(&mut self, n: DdNode) -> (Vec<bool>, i32) {
        /* Cudd_zddSupport may create BDD variables (ZDD indices >= size). */
        let rows = crate::assignments(self.dd.read_size() as usize, 0);
        let one = self.dd.read_one();
        let t = rows.iter().map(|row| self.dd.eval(n, row) == one).collect();
        (t, self.dd.dag_size(n))
    }

    fn bres(&mut self, n: Option<DdNode>) -> ZRes {
        match n {
            None => ZRes::Bdd(None),
            Some(n) => {
                self.dd.ref_(n);
                self.bpool.push(n);
                ZRes::Bdd(Some(self.bdata(n)))
            }
        }
    }

    /// Applies `op`; node results are referenced and pushed on the pools.
    pub fn apply(&mut self, op: &ZOp) -> ZRes {
        if crate::stress::cfg::skip_named(crate::stress::cfg::variant_name(&format!("{:?}", op))) {
            return ZRes::Scalar("skipped (stress config)".to_string());
        }
        let sz = self.dd.read_zdd_size() as usize;
        match *op {
            ZOp::IthVar(i) if ithvar_c_bug(i % sz, self.dd.read_perm_zdd((i % sz) as i32) as usize, sz) => {
                ZRes::Scalar("zddIthVar C UB case skipped".to_string())
            }
            _ if cover_op_c_ub(op, sz) => ZRes::Scalar("cover op with odd sizeZ skipped".to_string()),
            ZOp::PrintMinterm(a) | ZOp::PrintCover(a) | ZOp::PrintDebug(a, _) | ZOp::Paths(a)
                if self.dd.zdd_count_double(self.z(a)) > PRINT_MAX_PATHS =>
            {
                ZRes::Scalar(format!("print skipped: {} paths", self.dd.zdd_count_double(self.z(a))))
            }
            ZOp::IthVar(i) => {
                let r = self.dd.zdd_ith_var((i % sz) as i32);
                self.zres(r)
            }
            ZOp::ReadZddOne(i) => {
                let r = self.dd.read_zdd_one((i % (sz + 1)) as i32);
                self.zres(r)
            }
            ZOp::Singleton(v) => {
                let one = self.dd.read_one();
                let r = self.dd.zdd_change(one, (v % sz) as i32);
                self.zres(r)
            }
            ZOp::Union(a, b) => {
                let (a, b) = (self.z(a), self.z(b));
                let r = self.dd.zdd_union(a, b);
                self.zres(r)
            }
            ZOp::Intersect(a, b) => {
                let (a, b) = (self.z(a), self.z(b));
                let r = self.dd.zdd_intersect(a, b);
                self.zres(r)
            }
            ZOp::Diff(a, b) => {
                let (a, b) = (self.z(a), self.z(b));
                let r = self.dd.zdd_diff(a, b);
                self.zres(r)
            }
            ZOp::Ite(a, b, c) => {
                let (a, b, c) = (self.z(a), self.z(b), self.z(c));
                let r = self.dd.zdd_ite(a, b, c);
                self.zres(r)
            }
            ZOp::Subset1(a, v) => {
                let a = self.z(a);
                let r = self.dd.zdd_subset1(a, (v % sz) as i32);
                self.zres(r)
            }
            ZOp::Subset0(a, v) => {
                let a = self.z(a);
                let r = self.dd.zdd_subset0(a, (v % sz) as i32);
                self.zres(r)
            }
            ZOp::Change(a, v) => {
                let a = self.z(a);
                let r = self.dd.zdd_change(a, (v % sz) as i32);
                self.zres(r)
            }
            ZOp::Product(a, b) => {
                let (a, b) = (self.z(a), self.z(b));
                let r = self.dd.zdd_product(a, b);
                self.zres(r)
            }
            ZOp::WeakDiv(_, b) | ZOp::WeakDivF(_, b) if self.z(b) == self.dd.read_zero() => {
                ZRes::Scalar("division by empty skipped".to_string())
            }
            ZOp::WeakDiv(a, b) => {
                let (a, b) = (self.z(a), self.z(b));
                let r = self.dd.zdd_weak_div(a, b);
                self.zres(r)
            }
            ZOp::WeakDivF(a, b) => {
                let (a, b) = (self.z(a), self.z(b));
                let r = self.dd.zdd_weak_div_f(a, b);
                self.zres(r)
            }
            ZOp::Complement(a) => {
                let a = self.z(a);
                let r = self.dd.zdd_complement(a);
                self.zres(r)
            }
            ZOp::MakeBdd(a) => {
                let a = self.z(a);
                let r = self.dd.make_bdd_from_zdd_cover(a);
                self.bres(r)
            }
            ZOp::Isop(x, y) | ZOp::BddIsop(x, y) => {
                let (x, y) = (self.b(x), self.b(y));
                let l = self.dd.bdd_and(x, y).unwrap();
                self.dd.ref_(l);
                let u = self.dd.bdd_or(x, y).unwrap();
                self.dd.ref_(u);
                let res = if let ZOp::Isop(..) = *op {
                    match self.dd.zdd_isop(l, u) {
                        None => ZRes::Pair(None),
                        Some((r, zi)) => {
                            self.dd.ref_(r);
                            self.dd.ref_(zi);
                            self.bpool.push(r);
                            self.zpool.push(zi);
                            let bd = self.bdata(r);
                            ZRes::Pair(Some((bd, (r_family(&self.dd, zi), self.dd.zdd_dag_size(zi)))))
                        }
                    }
                } else {
                    let r = self.dd.bdd_isop(l, u);
                    self.bres(r)
                };
                self.dd.recursive_deref(l);
                self.dd.recursive_deref(u);
                res
            }
            ZOp::PortFromBdd(x) => {
                let x = self.b(x);
                let r = self.dd.zdd_port_from_bdd(x);
                self.zres(r)
            }
            ZOp::PortToBdd(a) => {
                let a = self.z(a);
                let r = self.dd.zdd_port_to_bdd(a);
                self.bres(r)
            }
            ZOp::Support(a) => {
                let a = self.z(a);
                let r = self.dd.zdd_support(a);
                self.bres(r)
            }
            ZOp::BIthVar(i) => {
                let r = self.dd.bdd_ith_var((i % self.nb) as i32);
                self.bres(r)
            }
            ZOp::BAnd(x, y) => {
                let (x, y) = (self.b(x), self.b(y));
                let r = self.dd.bdd_and(x, y);
                self.bres(r)
            }
            ZOp::BOr(x, y) => {
                let (x, y) = (self.b(x), self.b(y));
                let r = self.dd.bdd_or(x, y);
                self.bres(r)
            }
            ZOp::BXor(x, y) => {
                let (x, y) = (self.b(x), self.b(y));
                let r = self.dd.bdd_xor(x, y);
                self.bres(r)
            }
            ZOp::BNot(x) => {
                let x = self.b(x);
                self.bres(Some(x.not()))
            }
            ZOp::Count(a) => {
                let a = self.z(a);
                ZRes::Scalar(self.dd.zdd_count(a).to_string())
            }
            ZOp::CountDouble(a) => {
                let a = self.z(a);
                ZRes::Scalar(format!("{:e}", self.dd.zdd_count_double(a)))
            }
            ZOp::CountMinterm(a, p) => {
                let a = self.z(a);
                ZRes::Scalar(format!("{:e}", self.dd.zdd_count_minterm(a, (p % (sz + 1)) as i32)))
            }
            ZOp::PrintMinterm(a) => {
                let f = self.z(a);
                let mut r = 0;
                let s = r_capture(&mut self.dd, |dd| r = dd.zdd_print_minterm(f));
                ZRes::Scalar(format!("{} {}", r, s))
            }
            ZOp::PrintCover(a) => {
                let f = self.z(a);
                let mut r = 0;
                let s = r_capture(&mut self.dd, |dd| r = dd.zdd_print_cover(f));
                ZRes::Scalar(format!("{} {}", r, s))
            }
            ZOp::PrintDebug(a, pr) => {
                let f = self.z(a);
                let mut r = 0;
                let s = r_capture(&mut self.dd, |dd| r = dd.zdd_print_debug(f, sz as i32, (pr % 5) as i32));
                ZRes::Scalar(format!("{} {}", r, rename_hex(&s)))
            }
            ZOp::Paths(a) => {
                let f = self.z(a);
                let mut out = String::new();
                let mut gen = self.dd.zdd_first_path(f).unwrap();
                while gen.is_gen_empty() == 0 {
                    out.push_str(&format!("{:?}", gen.cube()));
                    if sz % 2 == 0 {
                        out.push_str(&format!(" {}", self.dd.zdd_cover_path_to_string(gen.cube()).unwrap()));
                    }
                    out.push('\n');
                    self.dd.zdd_next_path(&mut gen);
                }
                self.dd.gen_free(gen);
                ZRes::Scalar(out)
            }
            ZOp::DumpDot(a, b) => {
                let fs = [self.z(a), self.z(b)];
                let mut v = Vec::new();
                let r = self.dd.zdd_dump_dot(2, &fs, None, None, &mut v);
                ZRes::Scalar(format!("{} {}", r, mask_hex_sorted(&String::from_utf8(v).unwrap())))
            }
            ZOp::ReadNodeCount => ZRes::Scalar(self.dd.zdd_read_node_count().to_string()),
            ZOp::ZDeref(a) => {
                let k = a % self.zpool.len();
                let n = self.zpool.swap_remove(k);
                self.dd.recursive_deref_zdd(n);
                ZRes::Unit
            }
            ZOp::BDeref(x) => {
                let k = x % self.bpool.len();
                let n = self.bpool.swap_remove(k);
                self.dd.recursive_deref(n);
                ZRes::Unit
            }
            ZOp::GarbageCollect => ZRes::Freed(self.dd.garbage_collect()),
        }
    }

    /// See [`ZCSide::counters`].
    pub fn counters(&mut self, full: bool) -> ZCounters {
        let info = if full {
            let mut v = Vec::new();
            self.dd.print_info(&mut v);
            String::from_utf8(v).unwrap()
        } else {
            "Number of ZDD nodes: 0\nNumber of dead ZDD nodes: 0\n".to_string()
        };
        let dd = &self.dd;
        dd.fault_spec_point();
        let size_z = dd.read_zdd_size();
        ZCounters {
            keys: dd.read_keys(),
            dead: dd.read_dead(),
            keys_z: parse_info(&info, "Number of ZDD nodes:"),
            dead_z: parse_info(&info, "Number of dead ZDD nodes:"),
            zdd_node_count: dd.zdd_read_node_count(),
            slots: dd.read_slots(),
            min_dead: dd.read_min_dead(),
            gcs: dd.read_garbage_collections(),
            size: dd.read_size(),
            size_z,
            perm_z: (0..size_z).map(|i| dd.read_perm_zdd(i)).collect(),
        }
    }

    /// `Cudd_DebugCheck` plus `Cudd_CheckKeys`; 0 if both are clean.
    pub fn debug_check(&mut self) -> i32 {
        let old = self.dd.set_stdout(Box::new(std::io::sink()));
        let ck = self.dd.check_keys();
        self.dd.set_stdout(old);
        self.dd.debug_check() | ck
    }

    /// `Cudd_CheckZeroRef` (see [`ZCSide::check_zero_ref`]).
    pub fn check_zero_ref(&mut self) -> i32 {
        self.dd.check_zero_ref()
    }
}

impl Drop for ZRSide {
    fn drop(&mut self) {
        for &n in &self.zpool {
            self.dd.recursive_deref_zdd(n);
        }
        for &n in &self.bpool {
            self.dd.recursive_deref(n);
        }
        crate::stress::cfg::before_quit_r(&mut self.dd);
    }
}

/* ---------------------------------------------------------------------- */
/* Generator and runners                                                   */
/* ---------------------------------------------------------------------- */

/// Parameters of a ZDD lockstep run.
#[derive(Clone, Debug)]
pub struct ZConfig {
    pub seed: u64,
    pub steps: usize,
    pub verbose: bool,
    /// Run DebugCheck every this many steps.
    pub check_every: usize,
}

/// Summary of a successful run.
#[derive(Clone, Debug, Default)]
pub struct ZStats {
    pub steps: usize,
    pub mult: i32,
    pub nb: usize,
    pub final_counters: Option<ZCounters>,
    /// First step at which `keys`/`dead` (BDD or ZDD) differed from C
    /// because the computed tables diverged. Cache slots are chosen by
    /// hashing node addresses; C's heap addresses alias in other slots than
    /// Rust's pseudo-addresses (and vary with the process heap layout), so a
    /// result may be a cache hit on one side and recomputed on the other.
    /// A recomputation after a GC re-creates intermediate nodes that die
    /// again, so the dead counts (and then GC timing, `slots`, `minDead`,
    /// and the number of nodes a `cuddGarbageCollect` call frees) may
    /// differ. From that step on the run still compares every result,
    /// DAG size, printed text, live node counts (BDD and ZDD), variable
    /// counts and the ZDD order, and both sides must pass `Cudd_DebugCheck`.
    pub diverged_at: Option<usize>,
    pub zdd_results: usize,
    pub bdd_results: usize,
    pub scalars: usize,
}

/// A mismatch between C and Rust.
#[derive(Debug)]
pub struct ZMismatch {
    pub seed: u64,
    pub step: usize,
    pub op: Option<ZOp>,
    pub what: String,
}

impl std::fmt::Display for ZMismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "zdd seed {} step {} op {:?}: {}", self.seed, self.step, self.op, self.what)
    }
}

/// Manager shape of a seed: (BDD variable levels, multiplicity).
pub fn shape(rng: &mut Rng) -> (Vec<i32>, i32) {
    let mult = if rng.below(2) == 0 { 2 } else { 1 };
    let nb = if mult == 2 { 2 + rng.below(3) } else { 3 + rng.below(5) };
    /* V-stress: larger managers when configured (stress::cfg). */
    let nb = nb + crate::stress::cfg::zdd_extra_vars();
    let shuffle = rng.below(3) != 0;
    let levels = (0..nb).map(|k| if shuffle { rng.below(k + 1) as i32 } else { k as i32 }).collect();
    (levels, mult)
}

/// Generates the next operation.
pub fn gen_zop(rng: &mut Rng, zlen: usize, blen: usize, mult: i32) -> ZOp {
    let a = rng.below(1 << 16);
    let b = rng.below(1 << 16);
    let c = rng.below(1 << 16);
    if zlen < 3 {
        return if rng.below(2) == 0 { ZOp::IthVar(a) } else { ZOp::Singleton(a) };
    }
    if blen < 2 {
        return ZOp::BIthVar(a);
    }
    let bias = if zlen + blen > 60 { 25 } else { 0 };
    loop {
        let op = match rng.below(100 + bias) {
            0..=2 => ZOp::IthVar(a),
            3 => ZOp::ReadZddOne(a),
            4..=7 => ZOp::Singleton(a),
            8..=15 => ZOp::Union(a, b),
            16..=19 => ZOp::Intersect(a, b),
            20..=23 => ZOp::Diff(a, b),
            24..=27 => ZOp::Ite(a, b, c),
            28..=29 => ZOp::Subset1(a, b),
            30..=31 => ZOp::Subset0(a, b),
            32..=34 => ZOp::Change(a, b),
            35..=38 if mult == 2 => ZOp::Product(a, b),
            39..=40 if mult == 2 => ZOp::WeakDiv(a, b),
            41..=42 if mult == 2 => ZOp::WeakDivF(a, b),
            43 if mult == 2 => ZOp::Complement(a),
            44 if mult == 2 => ZOp::MakeBdd(a),
            45..=47 if mult == 2 => ZOp::Isop(a, b),
            48 => ZOp::BddIsop(a, b),
            49..=50 if mult == 1 => ZOp::PortFromBdd(a),
            51..=52 if mult == 1 => ZOp::PortToBdd(a),
            53 => ZOp::Support(a),
            54..=55 => ZOp::BIthVar(a),
            56..=57 => ZOp::BAnd(a, b),
            58..=59 => ZOp::BOr(a, b),
            60 => ZOp::BXor(a, b),
            61 => ZOp::BNot(a),
            62 => ZOp::Count(a),
            63 => ZOp::CountDouble(a),
            64 => ZOp::CountMinterm(a, b),
            65 => ZOp::PrintMinterm(a),
            66 if mult == 2 => ZOp::PrintCover(a),
            67 => ZOp::PrintDebug(a, b),
            68 => ZOp::Paths(a),
            69 => ZOp::DumpDot(a, b),
            70 => ZOp::ReadNodeCount,
            71..=84 if zlen > 3 => ZOp::ZDeref(a),
            85..=90 if blen > 2 => ZOp::BDeref(a),
            91..=92 => ZOp::GarbageCollect,
            93..=99 => continue,
            _ if zlen > 3 => ZOp::ZDeref(a),
            _ if blen > 2 => ZOp::BDeref(a),
            _ => continue,
        };
        return op;
    }
}

/// Runs one ZDD lockstep sequence.
pub fn run_lockstep(cfg: &ZConfig) -> Result<ZStats, ZMismatch> {
    let mut rng = Rng::new(cfg.seed ^ 0x6734_a5f1);
    let (levels, mult) = shape(&mut rng);
    let mut c = ZCSide::new(&levels, mult);
    let mut r = ZRSide::new(&levels, mult);
    let mut st = ZStats { mult, nb: levels.len(), ..Default::default() };
    let fail = |step: usize, op: Option<ZOp>, what: String| ZMismatch { seed: cfg.seed, step, op, what };

    let cc = c.counters(true);
    let rc = r.counters(true);
    if cc != rc {
        return Err(fail(0, None, format!("initial counters differ:\n  C    {:?}\n  Rust {:?}", cc, rc)));
    }

    /* G4A_FULL: compare the PrintInfo counters after every step. */
    let every = if std::env::var_os("G4A_FULL").is_some() { 1 } else { 8 };
    /* G4A_CACHETRACE: print the (soft) cache statistics of both sides. */
    let trace = std::env::var_os("G4A_CACHETRACE").is_some();
    for step in 1..=cfg.steps {
        let op = gen_zop(&mut rng, r.zpool.len(), r.bpool.len(), mult);
        if cfg.verbose {
            eprintln!("step {} {:?}", step, op);
        }
        let co = c.apply(&op);
        let ro = r.apply(&op);
        if co != ro {
            /* A GC's freed-node count depends on the dead counts, so after an
             * address-dependent cache divergence it may differ (soft). */
            let freed = matches!((&co, &ro), (ZRes::Freed(_), ZRes::Freed(_)));
            if freed && st.diverged_at.is_none() && c_cache_stats(&c) != r_cache_stats(&r) {
                let (cd, rd) = (c.debug_check(), r.debug_check());
                if cd == 0 && rd == 0 {
                    st.diverged_at = Some(step);
                }
            }
            if !(freed && st.diverged_at.is_some()) {
                return Err(fail(step, Some(op), format!("results differ:\n  C    {:?}\n  Rust {:?}", co, ro)));
            }
        }
        match ro {
            ZRes::Zdd(_) => st.zdd_results += 1,
            ZRes::Bdd(_) => st.bdd_results += 1,
            ZRes::Pair(_) => {
                st.zdd_results += 1;
                st.bdd_results += 1
            }
            ZRes::Scalar(_) => st.scalars += 1,
            ZRes::Freed(_) => st.scalars += 1,
            ZRes::Unit => {}
        }
        if trace {
            let (cs, rs) = (c_cache_stats(&c), r_cache_stats(&r));
            eprintln!("cache step {} {:?} C {:?} Rust {:?}{}", step, op, cs, rs, if cs != rs { " DIFF" } else { "" });
        }
        let full = step % every == 0 || step == cfg.steps;
        let cc = c.counters(full);
        let rc = r.counters(full);
        if cc != rc {
            /* Address-dependent divergence (see ZStats::diverged_at), with
             * the rule of crate::check_counters_soft: allowed only once the
             * cache statistics differ, with equal Cudd_CheckZeroRef (the live
             * measure; it clears the death row, on both sides alike), equal
             * variable counts and ZDD order, and clean DebugChecks; afterwards
             * only that live state is compared. */
            let (cd, rd) = (c.debug_check(), r.debug_check());
            let cache_differs = c_cache_stats(&c) != r_cache_stats(&r);
            let (czr, rzr) = (c.check_zero_ref(), r.check_zero_ref());
            let same_live = czr == rzr && cc.live() == rc.live();
            if st.diverged_at.is_none() && cache_differs && same_live && cd == 0 && rd == 0 {
                st.diverged_at = Some(step);
            }
            if st.diverged_at.is_none() || !same_live {
                return Err(fail(
                    step,
                    Some(op),
                    format!(
                        "counters differ (DebugCheck C {} Rust {}, cache stats differ: {}, CheckZeroRef C {} Rust {}):\n  C    {:?}\n  Rust {:?}",
                        cd, rd, cache_differs, czr, rzr, cc, rc
                    ),
                ));
            }
        }
        if (cfg.check_every != 0 && step % cfg.check_every == 0) || step == cfg.steps {
            let cd = c.debug_check();
            let rd = r.debug_check();
            if cd != 0 || rd != 0 {
                return Err(fail(step, Some(op), format!("DebugCheck C {} Rust {}", cd, rd)));
            }
        }
        st.steps = step;
    }
    st.final_counters = Some(r.counters(true));
    Ok(st)
}

/// Operations run on fresh managers (see the module documentation).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OneShot {
    DiffConst,
    Divide,
    DivideF,
    UnateProduct,
}

/// Summary of a one-shot run.
#[derive(Clone, Debug, Default)]
pub struct OneShotStats {
    pub trials: usize,
    pub non_constant: usize,
    /// Trials in which C's own `Cudd_DebugCheck` failed afterwards (the
    /// cuddZddGetCofactors2 dead-count bug); the port must stay clean.
    pub c_dead_count_bug: usize,
}

/// Runs `trials` one-shot comparisons starting from `seed`.
pub fn run_oneshot(seed: u64, trials: usize) -> Result<OneShotStats, ZMismatch> {
    let mut st = OneShotStats::default();
    let mut rng = Rng::new(seed ^ 0x51ed_270b);
    for trial in 0..trials {
        let fail = |what: String| ZMismatch { seed, step: trial, op: None, what };
        let nb = 2 + rng.below(3);
        let shuffle = rng.below(2) == 0;
        let levels: Vec<i32> = (0..nb).map(|k| if shuffle { rng.below(k + 1) as i32 } else { k as i32 }).collect();
        let mut c = ZCSide::new(&levels, 2);
        let mut r = ZRSide::new(&levels, 2);
        // Build operands with a short random sequence of set operations.
        let mut ops = Vec::new();
        for _ in 0..(4 + rng.below(20)) {
            let (a, b) = (rng.below(1 << 16), rng.below(1 << 16));
            let op = match rng.below(6) {
                0 | 1 => ZOp::Singleton(a),
                2 | 3 => ZOp::Union(a, b),
                4 => ZOp::Change(a, b),
                _ => ZOp::Product(a, b),
            };
            ops.push(if r.zpool.len() < 3 { ZOp::Singleton(a) } else { op });
            let op = *ops.last().unwrap();
            if c.apply(&op) != r.apply(&op) {
                return Err(fail(format!("operand construction differs at {:?}", op)));
            }
        }
        let kind = [OneShot::DiffConst, OneShot::Divide, OneShot::DivideF, OneShot::UnateProduct][rng.below(4)];
        let (ia, ib) = (rng.below(1 << 16), rng.below(1 << 16));
        if std::env::var("G4A_VERBOSE").is_ok() {
            eprintln!("oneshot trial {} {:?} levels {:?} ops {:?} ia {} ib {}", trial, kind, levels, ops, ia, ib);
        }
        let (ca, cb) = (c.z(ia), c.z(ib));
        if kind != OneShot::DiffConst && r.z(ib) == r.dd.read_zero() {
            continue; /* division by the empty family: invalid input */
        }
        let (ra, rb) = (r.z(ia), r.z(ib));
        // SAFETY: the operands belong to the C manager and are referenced.
        let cres = unsafe {
            match kind {
                OneShot::DiffConst => Cudd_zddDiffConst(c.dd, ca, cb),
                OneShot::Divide => Cudd_zddDivide(c.dd, ca, cb),
                OneShot::DivideF => Cudd_zddDivideF(c.dd, ca, cb),
                OneShot::UnateProduct => Cudd_zddUnateProduct(c.dd, ca, cb),
            }
        };
        let rres = match kind {
            OneShot::DiffConst => Some(r.dd.zdd_diff_const(ra, rb)),
            OneShot::Divide => r.dd.zdd_divide(ra, rb),
            OneShot::DivideF => r.dd.zdd_divide_f(ra, rb),
            OneShot::UnateProduct => r.dd.zdd_unate_product(ra, rb),
        };
        let rres = rres.ok_or_else(|| fail(format!("{:?}: Rust NULL", kind)))?;
        if cres.is_null() {
            return Err(fail(format!("{:?}: C NULL", kind)));
        }
        let c_nc = cres as usize == 1;
        let r_nc = rres == cudd::DD_NON_CONSTANT;
        if c_nc != r_nc {
            return Err(fail(format!("{:?}: DD_NON_CONSTANT C {} Rust {}", kind, c_nc, r_nc)));
        }
        if c_nc {
            st.non_constant += 1;
        } else {
            // SAFETY: cres is a node of the C manager.
            let (cf, cs) = unsafe {
                ffi::Cudd_Ref(cres);
                let x = (c_family(c.dd, cres), Cudd_zddDagSize(cres));
                Cudd_RecursiveDerefZdd(c.dd, cres);
                x
            };
            r.dd.ref_(rres);
            let rf = (r_family(&r.dd, rres), r.dd.zdd_dag_size(rres));
            r.dd.recursive_deref_zdd(rres);
            if (cf.clone(), cs) != rf {
                return Err(fail(format!("{:?}: C {:?}/{} Rust {:?}/{}", kind, cf, cs, rf.0, rf.1)));
            }
        }
        let cc = c.counters(true);
        let rc = r.counters(true);
        if cc.keys_z != rc.keys_z || cc.keys != rc.keys || cc.gcs != rc.gcs {
            return Err(fail(format!("{:?}: counters differ:\n  C    {:?}\n  Rust {:?}", kind, cc, rc)));
        }
        if c.debug_check() != 0 {
            if kind == OneShot::DiffConst {
                return Err(fail(format!("{:?}: C DebugCheck failed", kind)));
            }
            st.c_dead_count_bug += 1;
            // C's dead count is corrupt: its destructor must not GC; Quit
            // does not, so dropping is safe.
        } else if cc != rc {
            return Err(fail(format!("{:?}: counters differ:\n  C    {:?}\n  Rust {:?}", kind, cc, rc)));
        }
        if r.debug_check() != 0 {
            return Err(fail(format!("{:?}: Rust DebugCheck failed", kind)));
        }
        st.trials += 1;
    }
    Ok(st)
}


/* ---------------------------------------------------------------------- */
/* ZDD variable group trees (Cudd_zddVarsFromBddVars, addMultiplicityGroups,
 * Cudd_SetZddTree / Cudd_ReadZddTree / Cudd_FreeZddTree).                  */
/* ---------------------------------------------------------------------- */

/// Field view of a C `MtrNode` (`mtrInt.h`, 64-bit layout).
#[repr(C)]
struct CMtrView {
    flags: u32,
    low: u32,
    size: u32,
    index: u32,
    parent: *mut CMtrView,
    child: *mut CMtrView,
    elder: *mut CMtrView,
    younger: *mut CMtrView,
}

/// Preorder (flags, low, size, index, depth) of a C tree with its younger
/// siblings.
fn c_tree(root: *mut ffi::MtrNode) -> Vec<(u32, u32, u32, u32, u32)> {
    fn walk(n: *mut CMtrView, depth: u32, out: &mut Vec<(u32, u32, u32, u32, u32)>) {
        let mut a = n;
        while !a.is_null() {
            // SAFETY: `a` is a live node of a tree owned by a live manager.
            let r = unsafe { &*a };
            out.push((r.flags, r.low, r.size, r.index, depth));
            walk(r.child, depth + 1, out);
            a = r.younger;
        }
    }
    let mut out = Vec::new();
    walk(root as *mut CMtrView, 0, &mut out);
    out
}

/// Same as [`c_tree`] for a Rust tree.
fn r_tree(a: &cudd::mtr::MtrArena, root: Option<cudd::mtr::MtrNode>) -> Vec<(u32, u32, u32, u32, u32)> {
    fn walk(
        a: &cudd::mtr::MtrArena,
        n: Option<cudd::mtr::MtrNode>,
        depth: u32,
        out: &mut Vec<(u32, u32, u32, u32, u32)>,
    ) {
        let mut x = n;
        while let Some(m) = x {
            let r = &a[m];
            out.push((r.flags, r.low, r.size, r.index, depth));
            walk(a, r.child, depth + 1, out);
            x = r.younger;
        }
    }
    let mut out = Vec::new();
    walk(a, root, 0, &mut out);
    out
}

/// Counters of [`run_tree_trials`].
#[derive(Debug, Default)]
pub struct TreeStats {
    pub trials: usize,
    /// Trials with a BDD group tree (copied and expanded into treeZ).
    pub with_bdd_tree: usize,
    /// Trials with multiplicity > 1 (addMultiplicityGroups ran).
    pub with_mult_groups: usize,
    /// Total treeZ nodes compared.
    pub tree_nodes: usize,
}

/// Fresh C and Rust managers per trial: `nb` BDD variables at random levels,
/// optionally a random BDD group tree (built as `Cudd_MakeTreeNode` does:
/// root `Mtr_InitGroupTree(0, nb)` with `index = invperm[0]`, groups by
/// level with `index = invperm[level]`), then `Cudd_zddVarsFromBddVars(dd,
/// mult)` with `mult` in 1..=3. The resulting `treeZ` (flags, low, size,
/// index, shape) and ZDD order must match; then `Cudd_SetZddTree` with a
/// fresh tree (fixVarTree) and `Cudd_FreeZddTree` are compared too.
pub fn run_tree_trials(seed: u64, trials: usize) -> Result<TreeStats, String> {
    let mut rng = Rng::new(seed ^ 0x7ee5_9a0d);
    let mut st = TreeStats::default();
    for t in 0..trials {
        let nb = 1 + rng.below(8);
        let shuffle = rng.below(2) == 0;
        let levels: Vec<i32> = (0..nb).map(|k| if shuffle { rng.below(k + 1) as i32 } else { k as i32 }).collect();
        let mult = 1 + rng.below(3) as i32;
        let with_tree = rng.below(3) != 0;
        let ngroups = rng.below(5);
        let groups: Vec<(u32, u32, u32)> = (0..ngroups)
            .map(|_| {
                let l = rng.below(nb);
                let sz = 1 + rng.below(nb - l);
                let fl = if rng.below(2) == 0 { cudd::mtr::MTR_DEFAULT } else { cudd::mtr::MTR_FIXED };
                (l as u32, sz as u32, fl)
            })
            .collect();
        let ctx = |what: String| format!("tree seed {} trial {} (nb {} mult {} levels {:?} tree {} groups {:?}): {}", seed, t, nb, mult, levels, with_tree, groups, what);

        // C side.
        let (c_res, c_tz, c_pz, c_set, c_freed);
        // SAFETY: plain C API calls on a manager owned by this block.
        unsafe {
            let dd = ffi::Cudd_Init(0, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
            for &l in &levels {
                assert!(!ffi::Cudd_bddNewVarAtLevel(dd, l).is_null());
            }
            let mut c_groups = Vec::new();
            if with_tree {
                let root = ffi::Mtr_InitGroupTree(0, nb as c_int);
                ffi::Cudd_SetTree(dd, root);
                let r = &mut *(root as *mut CMtrView);
                r.low = 0;
                r.index = Cudd_ReadInvPerm(dd, 0) as u32;
                for &(l, sz, fl) in &groups {
                    let g = ffi::Mtr_MakeGroup(root, l, sz, fl);
                    if !g.is_null() {
                        (*(g as *mut CMtrView)).index = Cudd_ReadInvPerm(dd, l as c_int) as u32;
                    }
                    c_groups.push(!g.is_null());
                }
            }
            c_res = (Cudd_zddVarsFromBddVars(dd, mult), c_groups);
            c_tz = c_tree(Cudd_ReadZddTree(dd));
            let sz = Cudd_ReadZddSize(dd);
            c_pz = (0..sz).map(|i| Cudd_ReadPermZdd(dd, i)).collect::<Vec<_>>();
            let nt = ffi::Mtr_InitGroupTree(0, sz);
            if sz > 1 {
                ffi::Mtr_MakeGroup(nt, 1, (sz - 1) as u32, cudd::mtr::MTR_FIXED);
            }
            Cudd_SetZddTree(dd, nt);
            c_set = c_tree(Cudd_ReadZddTree(dd));
            Cudd_FreeZddTree(dd);
            c_freed = Cudd_ReadZddTree(dd).is_null();
            ffi::Cudd_Quit(dd);
        }

        // Rust side.
        let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).expect("init");
        for &l in &levels {
            dd.bdd_new_var_at_level(l).expect("new var");
        }
        let mut r_groups = Vec::new();
        if with_tree {
            let root = dd.mtr_mut().init_group_tree(0, nb as i32);
            dd.set_tree(Some(root));
            let ip0 = dd.read_inv_perm(0) as u32;
            dd.mtr_mut()[root].low = 0;
            dd.mtr_mut()[root].index = ip0;
            for &(l, sz, fl) in &groups {
                let g = dd.mtr_mut().make_group(root, l, sz, fl);
                if let Some(g) = g {
                    let ip = dd.read_inv_perm(l as i32) as u32;
                    dd.mtr_mut()[g].index = ip;
                }
                r_groups.push(g.is_some());
            }
        }
        let r_res = (dd.zdd_vars_from_bdd_vars(mult), r_groups);
        let r_tz = r_tree(dd.mtr(), dd.read_zdd_tree());
        let sz = dd.read_zdd_size();
        let r_pz = (0..sz).map(|i| dd.read_perm_zdd(i)).collect::<Vec<_>>();
        let nt = dd.mtr_mut().init_group_tree(0, sz);
        if sz > 1 {
            dd.mtr_mut().make_group(nt, 1, (sz - 1) as u32, cudd::mtr::MTR_FIXED);
        }
        dd.set_zdd_tree(Some(nt));
        let r_set = r_tree(dd.mtr(), dd.read_zdd_tree());
        dd.free_zdd_tree();
        let r_freed = dd.read_zdd_tree().is_none();

        if c_res != r_res {
            return Err(ctx(format!("result/groups C {:?} Rust {:?}", c_res, r_res)));
        }
        if c_pz != r_pz {
            return Err(ctx(format!("permZ C {:?} Rust {:?}", c_pz, r_pz)));
        }
        if c_tz != r_tz {
            return Err(ctx(format!("treeZ C {:?}\nRust {:?}", c_tz, r_tz)));
        }
        if c_set != r_set || c_freed != r_freed {
            return Err(ctx(format!("SetZddTree C {:?} {} Rust {:?} {}", c_set, c_freed, r_set, r_freed)));
        }
        st.trials += 1;
        st.with_bdd_tree += with_tree as usize;
        st.with_mult_groups += (mult > 1) as usize;
        st.tree_nodes += c_tz.len();
    }
    Ok(st)
}
