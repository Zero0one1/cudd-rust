//! Differential tests for ZDD reordering (package G4b): cuddZddReord.c,
//! cuddZddGroup.c, cuddZddLin.c, cuddZddSymm.c.
//!
//! ZDDs (and BDDs) are built in C and Rust in lockstep with the G4a
//! generator ([`gen_zop`] on [`ZCSide`] / [`ZRSide`]); interleaved with these
//! steps the harness runs ZDD reordering operations on both sides:
//! `Cudd_zddReduceHeap` with every method (including the ones ZDDs do not
//! support, which must fail on both sides), `Cudd_zddShuffleHeap`,
//! `Cudd_MakeZddTreeNode` / `Cudd_FreeZddTree`, sifting parameters,
//! `Cudd_zddRealignEnable` + `Cudd_ReduceHeap` (cuddZddAlignToBdd),
//! `Cudd_bddRealignEnable` + `Cudd_zddReduceHeap` (cuddBddAlignToZdd),
//! `Cudd_AutodynEnableZdd` with a small threshold (reordering from inside
//! `cuddUniqueInterZdd`), `Cudd_zddVarsFromBddVars` on a manager that
//! already has ZDD variables, and `Cudd_zddSymmProfile`.
//!
//! After every reordering operation, strictly:
//! * same return value;
//! * same counters (keys, dead, keysZ, deadZ, zddReadNodeCount, slots,
//!   minDead, GC count, sizes, `permZ`), same BDD `perm`, reorderings and
//!   next reordering threshold, same change of `Cudd_ReadMemoryInUse`
//!   across the operation;
//! * same ZDD group tree (flags, low, size, index, shape);
//! * every pool ZDD: same family / canonical DAG in C and Rust, and (except
//!   after linear sifting, which changes families in C too) the same family
//!   as before the operation; every pool BDD: same truth table and DagSize
//!   in C and Rust and unchanged;
//! * same `Cudd_zddSymmProfile` text;
//! * clean `Cudd_DebugCheck` on both sides and `Cudd_CheckKeys` in Rust.
//!
//! Families are listed only for at most `FAM_MAX_VARS` ZDD variables; larger
//! managers are compared by canonical DAG (equal `permZ` + equal DAG = equal
//! family) and by `Cudd_zddCountDouble`.

#![allow(non_snake_case)]

use std::collections::{BTreeSet, HashMap};
use std::os::raw::{c_char, c_double, c_int, c_long, c_uint, c_void};

use cudd::mtr::{MtrArena, MtrNode as RMtr, MTR_DEFAULT, MTR_FIXED};
use cudd::{CuddReorderingType as R, DdManager, DdNode};

use crate::ffi::{self, DdManager as CMgr, DdNode as CNode};
use crate::ops_g4a::{gen_zop, salt, scale, ZCSide, ZCounters, ZOp, ZRSide, ZRes, FAM_MAX_VARS};
use crate::Rng;

#[allow(dead_code)]
mod cffi {
    use super::*;
    extern "C" {
        pub fn Cudd_zddReduceHeap(table: *mut CMgr, heuristic: c_int, minsize: c_int) -> c_int;
        pub fn Cudd_zddShuffleHeap(table: *mut CMgr, permutation: *mut c_int) -> c_int;
        pub fn Cudd_ReduceHeap(table: *mut CMgr, heuristic: c_int, minsize: c_int) -> c_int;
        pub fn Cudd_MakeZddTreeNode(dd: *mut CMgr, low: c_uint, size: c_uint, type_: c_uint) -> *mut ffi::MtrNode;
        pub fn Cudd_ReadZddTree(dd: *mut CMgr) -> *mut ffi::MtrNode;
        pub fn Cudd_FreeZddTree(dd: *mut CMgr);
        pub fn Cudd_zddVarsFromBddVars(dd: *mut CMgr, multiplicity: c_int) -> c_int;
        pub fn Cudd_zddSymmProfile(table: *mut CMgr, lower: c_int, upper: c_int);
        pub fn Cudd_AutodynEnableZdd(unique: *mut CMgr, method: c_int);
        pub fn Cudd_AutodynDisableZdd(unique: *mut CMgr);
        pub fn Cudd_SetNextReordering(dd: *mut CMgr, next: c_uint);
        pub fn Cudd_ReadNextReordering(dd: *mut CMgr) -> c_uint;
        pub fn Cudd_zddRealignEnable(unique: *mut CMgr);
        pub fn Cudd_zddRealignDisable(unique: *mut CMgr);
        pub fn Cudd_bddRealignEnable(unique: *mut CMgr);
        pub fn Cudd_bddRealignDisable(unique: *mut CMgr);
        pub fn Cudd_SetSiftMaxVar(dd: *mut CMgr, smv: c_int);
        pub fn Cudd_SetSiftMaxSwap(dd: *mut CMgr, sms: c_int);
        pub fn Cudd_SetMaxGrowth(dd: *mut CMgr, mg: c_double);
        pub fn Cudd_ReadZddSize(dd: *mut CMgr) -> c_int;
        pub fn Cudd_ReadPermZdd(dd: *mut CMgr, i: c_int) -> c_int;
        pub fn Cudd_ReadInvPermZdd(dd: *mut CMgr, i: c_int) -> c_int;
        pub fn Cudd_ReadZero(dd: *mut CMgr) -> *mut CNode;
        pub fn Cudd_ReadZddOne(dd: *mut CMgr, i: c_int) -> *mut CNode;
        pub fn Cudd_T(node: *mut CNode) -> *mut CNode;
        pub fn Cudd_E(node: *mut CNode) -> *mut CNode;
        pub fn Cudd_NodeReadIndex(node: *mut CNode) -> u32;
        pub fn Cudd_zddCountDouble(zdd: *mut CMgr, P: *mut CNode) -> c_double;
        pub fn Cudd_zddDagSize(p_node: *mut CNode) -> c_int;
        pub fn Cudd_zddReadNodeCount(dd: *mut CMgr) -> c_long;
        pub fn Cudd_zddChange(dd: *mut CMgr, p: *mut CNode, var: c_int) -> *mut CNode;
        pub fn Cudd_zddUnion(dd: *mut CMgr, p: *mut CNode, q: *mut CNode) -> *mut CNode;
        pub fn Cudd_RecursiveDerefZdd(dd: *mut CMgr, n: *mut CNode);
        pub fn Cudd_ShuffleHeap(table: *mut CMgr, permutation: *mut c_int) -> c_int;
        pub fn Cudd_zddIsop(dd: *mut CMgr, L: *mut CNode, U: *mut CNode, zdd_I: *mut *mut CNode) -> *mut CNode;
        pub fn open_memstream(ptr: *mut *mut c_char, sizeloc: *mut usize) -> *mut ffi::FILE;
        pub fn fclose(fp: *mut ffi::FILE) -> c_int;
        pub fn fflush(fp: *mut ffi::FILE) -> c_int;
        pub fn free(p: *mut c_void);
    }
}
use cffi::*;

/// The ZDD reordering methods drawn by the generator. The first 12 are the
/// ones `zddReorderChildren` supports; the others must fail (return 0).
pub const ZMETHODS: [R; 17] = [
    R::Same,
    R::None,
    R::Random,
    R::RandomPivot,
    R::Sift,
    R::SiftConverge,
    R::SymmSift,
    R::SymmSiftConv,
    R::GroupSift,
    R::GroupSiftConv,
    R::Linear,
    R::LinearConverge,
    R::Window2,
    R::Window3Conv,
    R::Annealing,
    R::Genetic,
    R::Exact,
];

/// BDD methods used to trigger `cuddZddAlignToBdd` (cheap, deterministic).
const BMETHODS: [R; 4] = [R::Sift, R::Random, R::SymmSift, R::GroupSift];

/// A reordering step.
#[derive(Clone, Debug, PartialEq)]
pub enum ROp {
    /// `Cudd_zddReduceHeap(method, minsize)`.
    ReduceHeap(R, i32),
    /// `Cudd_zddShuffleHeap(perm)`.
    Shuffle(Vec<i32>),
    /// `Cudd_MakeZddTreeNode(low, size, type)`.
    MakeTree(u32, u32, u32),
    FreeTree,
    /// `Cudd_SetSiftMaxVar`, `Cudd_SetSiftMaxSwap`, `Cudd_SetMaxGrowth`.
    Params(i32, i32, f64),
    /// Realignment flags (ZDD to BDD after BDD reordering, BDD to ZDD
    /// after ZDD reordering).
    Realign(bool, bool),
    /// `Cudd_ReduceHeap(method, 0)` (BDD reordering).
    BddReduceHeap(R),
    /// `Cudd_AutodynEnableZdd(method)` + `Cudd_SetNextReordering(keysZ + k)`,
    /// or `Cudd_AutodynDisableZdd` for `None`.
    Autodyn(Option<R>, u32),
    /// `Cudd_zddVarsFromBddVars(mult)` (ZDD variables exist).
    VarsFromBdd(i32),
}

impl ROp {
    /// True if the operation may change the families of existing ZDDs
    /// (linear sifting does, in C too).
    /// `auto_method` is `autoMethodZ`: CUDD_REORDER_SAME reorders with it.
    fn may_change_families(&self, auto_method: R) -> bool {
        match self {
            ROp::ReduceHeap(m, _) => {
                let m = if *m == R::Same { auto_method } else { *m };
                matches!(m, R::Linear | R::LinearConverge)
            }
            _ => false,
        }
    }
}

/// A canonical serialisation of a ZDD plus (when small) its family.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZView {
    pub sets: Option<BTreeSet<u32>>,
    pub dag: Vec<(u32, i32, i32)>,
    pub count: String,
}

fn ser<K: Copy + Eq + std::hash::Hash>(f: K, node: &dyn Fn(K) -> Result<(u32, K, K), bool>) -> Vec<(u32, i32, i32)> {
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
                ids.insert(f, out.len() as i32 - 1);
                out.len() as i32 - 1
            }
        }
    }
    let mut out = Vec::new();
    rec(f, node, &mut HashMap::new(), &mut out);
    out
}

fn sets<K: Copy + Eq + std::hash::Hash>(f: K, node: &dyn Fn(K) -> Result<(u32, K, K), bool>) -> BTreeSet<u32> {
    fn rec<K: Copy + Eq + std::hash::Hash>(
        f: K,
        node: &dyn Fn(K) -> Result<(u32, K, K), bool>,
        memo: &mut HashMap<K, BTreeSet<u32>>,
    ) -> BTreeSet<u32> {
        match node(f) {
            Err(false) => BTreeSet::new(),
            Err(true) => [0u32].into_iter().collect(),
            Ok((v, t, e)) => {
                if let Some(r) = memo.get(&f) {
                    return r.clone();
                }
                let mut r = rec(e, node, memo);
                for s in rec(t, node, memo) {
                    r.insert(s | (1 << v));
                }
                memo.insert(f, r.clone());
                r
            }
        }
    }
    rec(f, node, &mut HashMap::new())
}

fn c_view(dd: *mut CMgr, f: *mut CNode) -> ZView {
    // SAFETY: f is a live node of dd; read-only accessors.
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
        let small = Cudd_ReadZddSize(dd) <= FAM_MAX_VARS;
        ZView {
            sets: if small { Some(sets(f, &node)) } else { None },
            dag: ser(f, &node),
            count: format!("{:e}/{}", Cudd_zddCountDouble(dd, f), Cudd_zddDagSize(f)),
        }
    }
}

fn r_view(dd: &mut DdManager, f: DdNode) -> ZView {
    let small = dd.read_zdd_size() <= FAM_MAX_VARS;
    let count = format!("{:e}/{}", dd.zdd_count_double(f), dd.zdd_dag_size(f));
    let d: &DdManager = dd;
    let (zero, one) = (d.read_zero(), d.read_one());
    let node = |n: DdNode| {
        if n == zero {
            Err(false)
        } else if n == one {
            Err(true)
        } else {
            Ok((d.node_read_index(n), d.t(n), d.e(n)))
        }
    };
    ZView { sets: if small { Some(sets(f, &node)) } else { None }, dag: ser(f, &node), count }
}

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

type TreeRow = (u32, u32, u32, u32, u32);

fn c_tree(root: *mut ffi::MtrNode) -> Vec<TreeRow> {
    fn walk(n: *mut CMtrView, depth: u32, out: &mut Vec<TreeRow>) {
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

fn r_tree(a: &MtrArena, root: Option<RMtr>) -> Vec<TreeRow> {
    fn walk(a: &MtrArena, n: Option<RMtr>, depth: u32, out: &mut Vec<TreeRow>) {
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

fn c_capture(dd: *mut CMgr, f: impl FnOnce()) -> String {
    // SAFETY: open_memstream/fclose/free used as documented.
    unsafe {
        let mut buf: *mut c_char = std::ptr::null_mut();
        let mut size: usize = 0;
        let fp = open_memstream(&mut buf, &mut size);
        assert!(!fp.is_null());
        let old = ffi::Cudd_ReadStdout(dd);
        ffi::Cudd_SetStdout(dd, fp);
        f();
        fflush(fp);
        ffi::Cudd_SetStdout(dd, old);
        fclose(fp);
        let bytes = std::slice::from_raw_parts(buf as *const u8, size).to_vec();
        free(buf as *mut c_void);
        String::from_utf8(bytes).unwrap()
    }
}

fn r_capture(dd: &mut DdManager, f: impl FnOnce(&mut DdManager)) -> String {
    let buf = crate::SharedBuf::default();
    let old = dd.set_stdout(Box::new(buf.clone()));
    f(dd);
    dd.set_stdout(old);
    buf.text()
}

/// Everything compared after a reordering operation.
#[derive(Debug, PartialEq)]
struct Snapshot {
    counters: ZCounters,
    perm: Vec<i32>,
    reorderings: u32,
    next_reordering: u32,
    tree: Vec<TreeRow>,
    zdds: Vec<ZView>,
    bdds: Vec<(Vec<bool>, i32)>,
    profile: String,
    /// `Cudd_ReadZddOne(i)` (the `univ` chain) at every level, as DAGs.
    univ: Vec<Vec<(u32, i32, i32)>>,
}

fn c_snapshot(c: &ZCSide) -> Snapshot {
    let dd = c.dd;
    // SAFETY: read-only accessors / printing on a live manager.
    unsafe {
        let size = ffi::Cudd_ReadSize(dd);
        let rows = crate::assignments(size as usize, 7);
        let one = ffi::Cudd_ReadOne(dd);
        let bdds = c
            .bpool
            .iter()
            .map(|&n| {
                let t = rows
                    .iter()
                    .map(|row| {
                        let mut inp = row.clone();
                        ffi::Cudd_Eval(dd, n, inp.as_mut_ptr()) == one
                    })
                    .collect();
                (t, ffi::Cudd_DagSize(n))
            })
            .collect();
        let sz = Cudd_ReadZddSize(dd);
        Snapshot {
            counters: c.counters(true),
            perm: (0..size).map(|i| ffi::Cudd_ReadPerm(dd, i)).collect(),
            reorderings: ffi::Cudd_ReadReorderings(dd),
            next_reordering: Cudd_ReadNextReordering(dd),
            tree: c_tree(Cudd_ReadZddTree(dd)),
            zdds: c.zpool.iter().map(|&f| c_view(dd, f)).collect(),
            bdds,
            profile: c_capture(dd, || Cudd_zddSymmProfile(dd, 0, sz - 1)),
            univ: (0..sz).map(|i| c_view(dd, Cudd_ReadZddOne(dd, i)).dag).collect(),
        }
    }
}

fn r_snapshot(r: &mut ZRSide) -> Snapshot {
    let size = r.dd.read_size();
    let rows = crate::assignments(size as usize, 7);
    let one = r.dd.read_one();
    let bpool = r.bpool.clone();
    let bdds = bpool
        .iter()
        .map(|&n| {
            let t = rows.iter().map(|row| r.dd.eval(n, row) == one).collect();
            (t, r.dd.dag_size(n))
        })
        .collect();
    let zpool = r.zpool.clone();
    let zdds = zpool.iter().map(|&f| r_view(&mut r.dd, f)).collect();
    let sz = r.dd.read_zdd_size();
    let counters = r.counters(true);
    let dd = &mut r.dd;
    Snapshot {
        counters,
        perm: (0..size).map(|i| dd.read_perm(i)).collect(),
        reorderings: dd.read_reorderings(),
        next_reordering: dd.read_next_reordering(),
        tree: r_tree(dd.mtr(), dd.read_zdd_tree()),
        zdds,
        bdds,
        profile: r_capture(dd, |d| d.zdd_symm_profile(0, sz - 1)),
        univ: (0..sz)
            .map(|i| {
                let u = dd.read_zdd_one(i).unwrap();
                r_view(dd, u).dag
            })
            .collect(),
    }
}

/// Applies a reordering step to the C side; returns the scalar result.
fn c_apply(c: &mut ZCSide, op: &ROp) -> String {
    let dd = c.dd;
    // SAFETY: plain C API calls on a live manager; arrays have sizeZ entries.
    unsafe {
        match op {
            ROp::ReduceHeap(m, minsize) => Cudd_zddReduceHeap(dd, *m as c_int, *minsize).to_string(),
            ROp::Shuffle(p) => {
                let mut p = p.clone();
                Cudd_zddShuffleHeap(dd, p.as_mut_ptr()).to_string()
            }
            ROp::MakeTree(low, size, ty) => (!Cudd_MakeZddTreeNode(dd, *low, *size, *ty).is_null()).to_string(),
            ROp::FreeTree => {
                Cudd_FreeZddTree(dd);
                String::new()
            }
            ROp::Params(v, s, g) => {
                Cudd_SetSiftMaxVar(dd, *v);
                Cudd_SetSiftMaxSwap(dd, *s);
                Cudd_SetMaxGrowth(dd, *g);
                String::new()
            }
            ROp::Realign(z, b) => {
                if *z {
                    Cudd_zddRealignEnable(dd)
                } else {
                    Cudd_zddRealignDisable(dd)
                }
                if *b {
                    Cudd_bddRealignEnable(dd)
                } else {
                    Cudd_bddRealignDisable(dd)
                }
                String::new()
            }
            ROp::BddReduceHeap(m) => Cudd_ReduceHeap(dd, *m as c_int, 0).to_string(),
            ROp::Autodyn(Some(m), k) => {
                Cudd_AutodynEnableZdd(dd, *m as c_int);
                Cudd_SetNextReordering(dd, Cudd_zddReadNodeCount(dd) as c_uint + *k);
                String::new()
            }
            ROp::Autodyn(None, _) => {
                Cudd_AutodynDisableZdd(dd);
                String::new()
            }
            ROp::VarsFromBdd(m) => Cudd_zddVarsFromBddVars(dd, *m).to_string(),
        }
    }
}

/// Applies a reordering step to the Rust side; returns the scalar result.
fn r_apply(r: &mut ZRSide, op: &ROp) -> String {
    let dd = &mut r.dd;
    match op {
        ROp::ReduceHeap(m, minsize) => dd.zdd_reduce_heap(*m, *minsize).to_string(),
        ROp::Shuffle(p) => dd.zdd_shuffle_heap(p).to_string(),
        ROp::MakeTree(low, size, ty) => dd.make_zdd_tree_node(*low, *size, *ty).is_some().to_string(),
        ROp::FreeTree => {
            dd.free_zdd_tree();
            String::new()
        }
        ROp::Params(v, s, g) => {
            dd.set_sift_max_var(*v);
            dd.set_sift_max_swap(*s);
            dd.set_max_growth(*g);
            String::new()
        }
        ROp::Realign(z, b) => {
            if *z {
                dd.zdd_realign_enable()
            } else {
                dd.zdd_realign_disable()
            }
            if *b {
                dd.bdd_realign_enable()
            } else {
                dd.bdd_realign_disable()
            }
            String::new()
        }
        ROp::BddReduceHeap(m) => dd.reduce_heap(*m, 0).to_string(),
        ROp::Autodyn(Some(m), k) => {
            dd.autodyn_enable_zdd(*m);
            let n = dd.zdd_read_node_count() as u32;
            dd.set_next_reordering(n + *k);
            String::new()
        }
        ROp::Autodyn(None, _) => {
            dd.autodyn_disable_zdd();
            String::new()
        }
        ROp::VarsFromBdd(m) => dd.zdd_vars_from_bdd_vars(*m).to_string(),
    }
}

/// Parameters of a G4b run.
#[derive(Clone, Debug)]
pub struct G4bConfig {
    pub seed: u64,
    pub steps: usize,
    pub verbose: bool,
    /// Percentage of steps that are reordering operations.
    pub reorder_pct: usize,
}

/// Statistics of a successful run.
#[derive(Clone, Debug, Default)]
pub struct G4bStats {
    pub steps: usize,
    pub build_steps: usize,
    pub reorder_ops: usize,
    /// Successful `Cudd_zddReduceHeap` calls that changed `permZ`.
    pub order_changes: usize,
    pub reduce_heap: usize,
    pub reduce_heap_failed: usize,
    pub shuffles: usize,
    pub trees_made: usize,
    pub bdd_reorders: usize,
    pub align_checks: usize,
    pub vars_from_bdd: usize,
    /// Reorderings counted by the manager (includes auto-dyn).
    pub reorderings: u32,
    pub zdd_checks: usize,
    pub bdd_checks: usize,
    pub size_z: i32,
    pub mult: i32,
}

/// Manager shape: (BDD variable levels, multiplicity). Up to 8 BDD variables
/// and multiplicity 1..=3 (up to 24 ZDD variables; families are listed only
/// up to `FAM_MAX_VARS`).
fn shape(rng: &mut Rng) -> (Vec<i32>, i32) {
    let mult = 1 + rng.below(3) as i32;
    let nb = match mult {
        1 => 3 + rng.below(9),
        2 => 2 + rng.below(6),
        _ => 2 + rng.below(4),
    };
    let shuffle = rng.below(3) != 0;
    let levels = (0..nb).map(|k| if shuffle { rng.below(k + 1) as i32 } else { k as i32 }).collect();
    (levels, mult)
}

#[allow(clippy::too_many_arguments)]
fn gen_rop(rng: &mut Rng, size_z: usize, size: usize, mult: i32, autodyn: Option<R>, auto_method: R, has_tree: bool, groups: Option<&[(u32, u32)]>, align_ok: bool) -> ROp {
    /* cuddZddSwapping with CUDD_REORDER_RANDOM_PIVOT draws
    ** `x = Cudd_Random() % (pivot - lower - 1)` without adding `lower`:
    ** inside a group that does not start at level 0 it swaps levels of
    ** other groups and leaves their `next` rings broken (C then loops
    ** forever in Cudd_zddSymmProfile and the next group sifting). Without a
    ** tree the temporary group starts at level 0 and the draw is in range.
    ** Likewise cuddZddSymmSiftingConv: its convergence passes iterate
    ** `min(siftMaxVar, sizeZ)` entries of `var` (stale ones past `classes`
    ** included) without the `x < lower || x > upper` test of the first pass,
    ** so inside a subgroup it sifts variables of other groups across the
    ** group bounds (C then loops forever in zddGroupSiftingDown; observed
    ** with gdb). So RANDOM_PIVOT and SYMM_SIFT_CONV (explicit, through
    ** CUDD_REORDER_SAME or auto-dyn) never run on a manager with a ZDD group
    ** tree; with the temporary tree of cuddZddTreeSifting both are fine. */
    let tree_unsafe = |m: R| matches!(m, R::RandomPivot | R::SymmSiftConv);
    let pivot = |m: R| tree_unsafe(m) || (m == R::Same && tree_unsafe(auto_method));
    let pivot_autodyn = autodyn.is_some() && tree_unsafe(auto_method);
    loop {
        let op = match rng.below(100) {
            0..=44 => {
                let m = if rng.below(20) == 0 { ZMETHODS[12 + rng.below(5)] } else { ZMETHODS[rng.below(12)] };
                let minsize = if rng.below(10) == 0 { rng.below(200) as i32 } else { 0 };
                if has_tree && pivot(m) {
                    continue;
                }
                ROp::ReduceHeap(m, minsize)
            }
            45..=56 => {
                /* Cudd_zddShuffleHeap neither checks nor updates the ZDD
                ** group tree (unlike Cudd_ShuffleHeap); a permutation that
                ** splits a group makes the next tree sifting loop forever in
                ** C (out of memory). Shuffle only without a tree. */
                if has_tree {
                    continue;
                }
                let mut p: Vec<i32> = (0..size_z as i32).collect();
                for i in (1..p.len()).rev() {
                    let j = rng.below(i + 1);
                    p.swap(i, j);
                }
                ROp::Shuffle(p)
            }
            57..=66 => {
                /* A group inside the existing levels; low is the index at
                ** the first level (Cudd_MakeZddTreeNode takes an index).
                ** ZDD reordering updates only the `index` fields of the
                ** tree (no Mtr_ReorderGroups / zddFixTree, unlike BDDs), so
                ** after a reordering the `low` fields are stale and
                ** Mtr_MakeGroup builds a tree whose groups are not
                ** contiguous: the next tree sifting then loops forever in C
                ** (out of memory). New groups only on a consistent tree. */
                /* Mtr_MakeGroup (mtrGroup.c) tests only the last child
                ** included in the new group for a cut, not the next one:
                ** a group that partially overlaps the following sibling is
                ** accepted, the tree then has overlapping groups, and the
                ** next tree sifting loops forever in C.  No partial
                ** overlaps. */
                let Some(groups) = groups else { continue };
                if size_z < 2 || pivot_autodyn {
                    continue;
                }
                let level = rng.below(size_z - 1);
                let sz = 1 + rng.below((size_z - level).min(5));
                let (lo, hi) = (level as u32, (level + sz) as u32);
                if groups.iter().skip(1).any(|&(l, s)| lo < l + s && l < hi && !(lo <= l && l + s <= hi) && !(l <= lo && hi <= l + s)) {
                    continue;
                }
                let ty = if rng.below(3) == 0 { MTR_FIXED } else { MTR_DEFAULT };
                ROp::MakeTree(level as u32, sz as u32, ty)
            }
            67..=69 => ROp::FreeTree,
            70..=74 => {
                let v = if rng.below(4) == 0 { 1 + rng.below(size_z.max(1)) as i32 } else { 1000 };
                let s = if rng.below(4) == 0 { 1 + rng.below(60) as i32 } else { 2_000_000 };
                let g = [1.2, 1.0, 1.5, 2.0, 1.05][rng.below(5)];
                ROp::Params(v, s, g)
            }
            75..=79 => ROp::Realign(rng.below(2) == 0, rng.below(2) == 0),
            80..=86 => {
                /* cuddZddAlignToBdd permutes level blocks of M = sizeZ / size
                ** and zddFixTree only recomputes `low` from `index`: a ZDD
                ** group that is not one such block (a user group, or
                ** multiplicity groups after the number of BDD variables
                ** changed) is split or reversed. C then reads subtableZ past
                ** its end in the next tree sifting (segfault observed; Rust
                ** panics) or loops in group sifting. So BDD reordering with
                ** ZDD realignment only when zdd_tree_aligned holds. */
                if !align_ok {
                    continue;
                }
                ROp::BddReduceHeap(BMETHODS[rng.below(BMETHODS.len())])
            }
            87..=93 => {
                if autodyn.is_some() && rng.below(2) == 0 {
                    ROp::Autodyn(None, 0)
                } else {
                    let m = ZMETHODS[rng.below(12)];
                    if has_tree && pivot(m) {
                        continue;
                    }
                    ROp::Autodyn(Some(m), 1 + rng.below(40) as u32)
                }
            }
            94..=97 => {
                /* Size cap only (keeps runs fast): no new ZDD variables past
                ** 48 from here. */
                if size == 0 || pivot_autodyn || (size as i32 * mult > 48 && size as i32 * mult > size_z as i32) {
                    continue;
                }
                ROp::VarsFromBdd(mult)
            }
            _ => continue,
        };
        return op;
    }
}

/// The groups `(low, size)` of the ZDD group tree, root included, if every
/// node has `low == permZ[index]` (the state after
/// `Cudd_zddVarsFromBddVars`, `Cudd_MakeZddTreeNode` and `zddFixTree`; ZDD
/// reordering leaves `low` stale) and siblings are sorted by `low`
/// (Mtr_MakeGroup assumes it; zddFixTree, unlike the BDD side's
/// Mtr_ReorderGroups, does not reorder siblings, so after a realignment a
/// new group can swallow a sibling outside its range and C's group sifting
/// loops forever); `None` otherwise.
fn tree_groups(dd: &DdManager) -> Option<Vec<(u32, u32)>> {
    fn walk(dd: &DdManager, n: Option<RMtr>, out: &mut Vec<(u32, u32)>) -> bool {
        let mut x = n;
        let mut prev_end = 0;
        while let Some(m) = x {
            let t = &dd.mtr()[m];
            if (t.index as i32) < dd.read_zdd_size() && t.low as i32 != dd.read_perm_zdd(t.index as i32) {
                return false;
            }
            if (t.low as u32) < prev_end {
                return false;
            }
            prev_end = t.low as u32 + t.size as u32;
            out.push((t.low as u32, t.size as u32));
            if !walk(dd, t.child, out) {
                return false;
            }
            x = t.younger;
        }
        true
    }
    let mut out = Vec::new();
    if walk(dd, dd.read_zdd_tree(), &mut out) {
        Some(out)
    } else {
        None
    }
}

/// The variables of every group of the ZDD group tree (root excluded), from
/// its `index` and `size` (`low` is stale after ZDD reordering), plus
/// `sizeZ`. Reordering must keep these sets: groups move as blocks, and
/// zddMergeGroups updates `index` when a group is reordered inside.
fn group_members(dd: &DdManager) -> (i32, Vec<BTreeSet<i32>>) {
    let n = dd.read_zdd_size();
    let rows = r_tree(dd.mtr(), dd.read_zdd_tree());
    let sets = rows
        .iter()
        .filter(|row| row.4 > 0)
        .map(|&(_, _, size, index, _)| {
            if (index as i32) >= n {
                return BTreeSet::new();
            }
            let l0 = dd.read_perm_zdd(index as i32);
            (l0..(l0 + size as i32).min(n)).map(|l| dd.read_inv_perm_zdd(l)).collect()
        })
        .collect();
    (n, sets)
}

/// Whether `cuddZddAlignToBdd` is sane and keeps the ZDD groups. It permutes
/// the level blocks `[kM, kM+M)` (`M = sizeZ / size`) of the current ZDD order:
/// BDD variable `i` takes the block holding ZDD variable `i*M`. So (a) these
/// blocks must differ for different `i` (otherwise `invpermZ` is not a
/// permutation and zddShuffle corrupts the manager), and (b) every group of
/// the ZDD tree (root excluded) must be exactly one level block; zddFixTree
/// then only recomputes `low`. True also when alignment is a no-op (`sizeZ`
/// not a multiple of `size`, or no ZDD variables).
fn zdd_tree_aligned(dd: &DdManager) -> bool {
    let (n, size) = (dd.read_zdd_size() as u32, dd.read_size() as u32);
    if size == 0 || n == 0 || n % size != 0 {
        return true;
    }
    let m = n / size;
    let mut seen = vec![false; size as usize];
    for i in 0..size {
        let b = (dd.read_perm_zdd((i * m) as i32) as u32 / m) as usize;
        if std::mem::replace(&mut seen[b], true) {
            return false;
        }
    }
    r_tree(dd.mtr(), dd.read_zdd_tree()).iter().filter(|row| row.4 > 0).all(|&(_, _, gsize, index, _)| {
        index < n && gsize == m && dd.read_perm_zdd(index as i32) as u32 % m == 0
    })
}

/// Precondition of `Cudd_zddPortFromBdd` (cuddZddPort.c: "the variable
/// order is the same for both types of variables"): zddPortFromBddStep
/// builds ZDD nodes from the BDD levels (`cuddI`, `dd->invperm`), so a
/// different ZDD order yields nodes with illegal children in C.
fn port_order_ok(dd: &DdManager) -> bool {
    dd.read_zdd_size() == dd.read_size() && (0..dd.read_size()).all(|i| dd.read_perm(i) == dd.read_perm_zdd(i))
}

/// Precondition of the cover operations (cuddZddFuncs.c: "Those two ZDD
/// variables should be adjacent in the order"): cuddZddGetCofactors3 takes
/// the pair of a variable as `level >> 1`, and cuddZddProduct & co. then
/// build `cuddZddGetNode(pv, .., cuddZddGetNode(nv, ..))`, so every pair
/// (2i, 2i+1) must sit on levels (2k, 2k+1) with 2i on top.  Otherwise C
/// creates nodes with illegal children (confirmed with DebugCheck).
/// `Cudd_zddIsop` too: cuddZddGetNodeIVO builds its nodes with
/// cuddZddProduct (DebugCheck failure seen in C and Rust).
fn cover_order_ok(dd: &DdManager) -> bool {
    let n = dd.read_zdd_size();
    n % 2 == 0
        && (0..n).step_by(2).all(|l| {
            let v = dd.read_inv_perm_zdd(l);
            v % 2 == 0 && dd.read_inv_perm_zdd(l + 1) == v + 1
        })
}

/// Resolves the index argument of `MakeTree` (generated as a level) on the
/// C side, so that both sides get the same index.
fn resolve(c: &ZCSide, op: ROp) -> ROp {
    match op {
        // SAFETY: plain accessor.
        ROp::MakeTree(level, sz, ty) => ROp::MakeTree(unsafe { Cudd_ReadInvPermZdd(c.dd, level as c_int) } as u32, sz, ty),
        o => o,
    }
}

/// Runs one G4b lockstep sequence.
pub fn run_reorder(cfg: &G4bConfig) -> Result<G4bStats, String> {
    let mut rng = Rng::new(cfg.seed ^ 0x9b4_0e0d);
    let (levels, mult) = shape(&mut rng);
    let mut c = ZCSide::new(&levels, mult);
    let mut r = ZRSide::new(&levels, mult);
    let mut st = G4bStats { mult, ..Default::default() };
    let fail = |step: usize, op: &str, what: String| {
        format!("g4b seed {} step {} (levels {:?} mult {}) op {}: {}", cfg.seed, step, levels, mult, op, what)
    };
    let mut autodyn: Option<R> = None;
    /* autoMethodZ: set by Cudd_AutodynEnableZdd unless the method is
    ** CUDD_REORDER_SAME, kept by Cudd_AutodynDisableZdd. */
    let mut auto_method = R::Sift;
    let mut members = group_members(&r.dd);

    for step in 1..=cfg.steps {
        let reorder = r.zpool.len() >= 3 && r.bpool.len() >= 2 && rng.below(100) < cfg.reorder_pct;
        if !reorder {
            let mut op = gen_zop(&mut rng, r.zpool.len(), r.bpool.len(), mult);
            /* Keep the managers small: the operations that create variables
            ** (ISOP: ZDD variables 2i+1; support / cover conversion: BDD
            ** variables) are skipped past 24 ZDD or 12 BDD variables. */
            /* Reordering breaks the order preconditions of the port and cover
            ** operations (see port_order_ok / cover_order_ok); C builds
            ** illegal ZDDs then, so those operations wait for an order that
            ** satisfies them. */
            while ((r.dd.read_zdd_size() > 24 || r.dd.read_size() > 12)
                && matches!(
                    op,
                    ZOp::Isop(..) | ZOp::BddIsop(..) | ZOp::Support(_) | ZOp::MakeBdd(_) | ZOp::PortFromBdd(_) | ZOp::PortToBdd(_)
                ))
                /* Under ZDD auto-reordering the order can change inside the
                ** operation (the retry loop then runs on an order that
                ** violates the precondition: C DebugCheck failure seen after
                ** Cudd_zddPortFromBdd), so these wait for auto-dyn off. */
                || (matches!(
                    op,
                    ZOp::PortFromBdd(_) | ZOp::Product(..) | ZOp::WeakDiv(..) | ZOp::WeakDivF(..) | ZOp::Complement(_) | ZOp::MakeBdd(_) | ZOp::Isop(..)
                ) && autodyn.is_some())
                || (matches!(op, ZOp::PortFromBdd(_)) && !port_order_ok(&r.dd))
                /* Cudd_zddIthVar computes `lower = univ[permZ[i]+1]` and the
                ** filler range once; when cuddUniqueInterZdd reorders, the
                ** retry uses the stale `lower`/levels and C builds an illegal
                ** ZDD, later a cycle (probe_ithvar.c: DebugCheck fails, wrong
                ** count, then a crash).  No IthVar under ZDD auto-reordering. */
                || (matches!(op, ZOp::IthVar(_)) && autodyn.is_some())
                || (matches!(
                    op,
                    ZOp::Product(..) | ZOp::WeakDiv(..) | ZOp::WeakDivF(..) | ZOp::Complement(_) | ZOp::MakeBdd(_) | ZOp::PrintCover(_) | ZOp::Isop(..)
                ) && !cover_order_ok(&r.dd))
            {
                op = gen_zop(&mut rng, r.zpool.len(), r.bpool.len(), mult);
            }
            if cfg.verbose {
                eprintln!("step {} {:?}", step, op);
            }
            let before = r.dd.read_reorderings();
            let (co, ro) = if std::env::var_os("G4B_RUST_FIRST").is_some() {
                let ro = r.apply(&op);
                (c.apply(&op), ro)
            } else {
                let co = c.apply(&op);
                (co, r.apply(&op))
            };
            if co != ro {
                return Err(fail(step, &format!("{:?}", op), format!("results differ:\n  C    {:?}\n  Rust {:?}", co, ro)));
            }
            st.build_steps += 1;
            if let ZRes::Zdd(Some(_)) | ZRes::Pair(Some(_)) = ro {
                st.zdd_checks += 1;
            }
            /* After an automatic reordering, compare everything. */
            if r.dd.read_reorderings() != before || step % 16 == 0 || std::env::var_os("G4B_CHECK_ALL").is_some() {
                let g = group_members(&r.dd);
                if g.0 == members.0 && g != members {
                    return Err(fail(step, &format!("{:?} (autodyn {:?})", op, autodyn), format!("group members changed: {:?} -> {:?}", members.1, g.1)));
                }
                members = g;
                let cs = c_snapshot(&c);
                let rs = r_snapshot(&mut r);
                if let Some(d) = first_diff(&cs, &rs) {
                    return Err(fail(step, &format!("{:?} (autodyn {:?})", op, autodyn), d));
                }
                check_debug(&mut c, &mut r).map_err(|e| fail(step, &format!("{:?}", op), e))?;
            }
        } else {
            let size_z = r.dd.read_zdd_size() as usize;
            let size = r.dd.read_size() as usize;
            let op = resolve(&c, gen_rop(&mut rng, size_z, size, mult, autodyn, auto_method, r.dd.read_zdd_tree().is_some(), tree_groups(&r.dd).as_deref(), r.dd.zdd_realignment_enabled() == 0 || zdd_tree_aligned(&r.dd)));
            if cfg.verbose {
                eprintln!("step {} {:?}", step, op);
                eprintln!(
                    "   tree {:?} permZ {:?}",
                    r_tree(r.dd.mtr(), r.dd.read_zdd_tree()),
                    (0..r.dd.read_zdd_size()).map(|i| r.dd.read_perm_zdd(i)).collect::<Vec<_>>()
                );
            }
            let _ = c_snapshot(&c); /* same calls on both sides */
            let before = r_snapshot(&mut r);
            // SAFETY: plain accessor.
            let cmem0 = unsafe { ffi::Cudd_ReadMemoryInUse(c.dd) };
            let rmem0 = r.dd.read_memory_in_use();
            let (co, ro) = if std::env::var_os("G4B_RUST_FIRST").is_some() {
                let ro = r_apply(&mut r, &op);
                (c_apply(&mut c, &op), ro)
            } else {
                let co = c_apply(&mut c, &op);
                (co, r_apply(&mut r, &op))
            };
            // SAFETY: plain accessor.
            let cmem1 = unsafe { ffi::Cudd_ReadMemoryInUse(c.dd) };
            let rmem1 = r.dd.read_memory_in_use();
            let opname = format!("{:?}", op);
            if co != ro {
                return Err(fail(step, &opname, format!("return values differ: C {} Rust {}", co, ro)));
            }
            if cmem1.wrapping_sub(cmem0) != rmem1.wrapping_sub(rmem0) {
                return Err(fail(
                    step,
                    &opname,
                    format!(
                        "memory-in-use change differs: C {} Rust {}",
                        cmem1.wrapping_sub(cmem0) as isize,
                        rmem1.wrapping_sub(rmem0) as isize
                    ),
                ));
            }
            let cs = c_snapshot(&c);
            let rs = r_snapshot(&mut r);
            if let Some(d) = first_diff(&cs, &rs) {
                return Err(fail(step, &opname, d));
            }
            check_debug(&mut c, &mut r).map_err(|e| fail(step, &opname, e))?;
            /* Families preserved (Rust before vs after). */
            if !op.may_change_families(auto_method) && before.zdds.len() == rs.zdds.len() {
                for (k, (b, a)) in before.zdds.iter().zip(rs.zdds.iter()).enumerate() {
                    if b.sets.is_some() && a.sets.is_some() && b.sets != a.sets {
                        return Err(fail(step, &opname, format!("zdd pool {} family changed by reordering", k)));
                    }
                    /* Cudd_zddCountDouble sums in node order: above 2^53 the
                    ** rounding depends on the variable order. */
                    let cnt = |v: &ZView| v.count.split('/').next().and_then(|x| x.parse::<f64>().ok()).unwrap_or(f64::NAN);
                    let (cb, ca) = (cnt(b), cnt(a));
                    let same = if cb.max(ca) < 9.007_199_254_740_992e15 { cb == ca } else { (cb - ca).abs() <= 1e-12 * cb.max(ca) };
                    if !same {
                        return Err(fail(step, &opname, format!("zdd pool {} count changed by reordering: {} -> {} (sizeZ {} -> {})", k, b.count, a.count, before.counters.perm_z.len(), rs.counters.perm_z.len())));
                    }
                }
            }
            if before.bdds.len() == rs.bdds.len() && before.perm.len() == rs.perm.len() {
                for (k, (b, a)) in before.bdds.iter().zip(rs.bdds.iter()).enumerate() {
                    if b.0 != a.0 {
                        return Err(fail(step, &opname, format!("bdd pool {} function changed", k)));
                    }
                }
            }
            let aligned = match &op {
                ROp::BddReduceHeap(_) => r.dd.zdd_realignment_enabled() != 0,
                ROp::ReduceHeap(..) => r.dd.bdd_realignment_enabled() != 0,
                _ => false,
            };
            if aligned && co != "0" {
                st.align_checks += 1;
            }
            match &op {
                ROp::ReduceHeap(..) => {
                    st.reduce_heap += 1;
                    if co == "0" {
                        st.reduce_heap_failed += 1;
                    }
                    if before.counters.perm_z != rs.counters.perm_z {
                        st.order_changes += 1;
                    }
                }
                ROp::Shuffle(_) => st.shuffles += 1,
                ROp::MakeTree(..) if co == "true" => st.trees_made += 1,
                ROp::BddReduceHeap(_) => st.bdd_reorders += 1,
                ROp::VarsFromBdd(_) => st.vars_from_bdd += 1,
                ROp::Autodyn(m, _) => {
                    autodyn = *m;
                    if let Some(m) = *m {
                        if m != R::Same {
                            auto_method = m;
                        }
                    }
                }
                _ => {}
            }
            let g = group_members(&r.dd);
            if !matches!(op, ROp::MakeTree(..) | ROp::FreeTree | ROp::VarsFromBdd(_)) && g.0 == members.0 && g != members {
                return Err(fail(step, &opname, format!("group members changed: {:?} -> {:?}", members.1, g.1)));
            }
            members = g;
            st.reorder_ops += 1;
            st.zdd_checks += rs.zdds.len();
            st.bdd_checks += rs.bdds.len();
        }
        st.steps = step;
    }
    st.reorderings = r.dd.read_reorderings();
    st.size_z = r.dd.read_zdd_size();
    Ok(st)
}

fn first_diff(c: &Snapshot, r: &Snapshot) -> Option<String> {
    if c == r {
        return None;
    }
    if c.counters != r.counters {
        return Some(format!("counters differ:\n  C    {:?}\n  Rust {:?}", c.counters, r.counters));
    }
    if c.perm != r.perm {
        return Some(format!("BDD perm differs: C {:?} Rust {:?}", c.perm, r.perm));
    }
    if (c.reorderings, c.next_reordering) != (r.reorderings, r.next_reordering) {
        return Some(format!(
            "reorderings/next differ: C {:?} Rust {:?}",
            (c.reorderings, c.next_reordering),
            (r.reorderings, r.next_reordering)
        ));
    }
    if c.tree != r.tree {
        return Some(format!("ZDD trees differ:\n  C    {:?}\n  Rust {:?}", c.tree, r.tree));
    }
    if c.univ != r.univ {
        let k = c.univ.iter().zip(r.univ.iter()).position(|(a, b)| a != b);
        return Some(format!("univ differs at level {:?}", k));
    }
    if c.profile != r.profile {
        return Some(format!("SymmProfile differs:\n--- C\n{}--- Rust\n{}", c.profile, r.profile));
    }
    for (k, (a, b)) in c.zdds.iter().zip(r.zdds.iter()).enumerate() {
        if a != b {
            return Some(format!("zdd pool {} differs: C {:?}\n Rust {:?}", k, a, b));
        }
    }
    for (k, (a, b)) in c.bdds.iter().zip(r.bdds.iter()).enumerate() {
        if a != b {
            return Some(format!("bdd pool {} differs (dag C {} Rust {})", k, a.1, b.1));
        }
    }
    Some("snapshot differs (pool lengths)".to_string())
}

fn check_debug(c: &mut ZCSide, r: &mut ZRSide) -> Result<(), String> {
    let (cdc, rdc) = (c.debug_check(), r.debug_check());
    if cdc != 0 || rdc != 0 {
        return Err(format!("DebugCheck C {} Rust {}", cdc, rdc));
    }
    Ok(())
}

/// Committed-seed driver used by the test and the binary: `count` seeds
/// from `first` (plus [`salt`]), `steps` (times [`scale`]) steps each.
/// Subtable shrinking in `zddReorderPostprocess`: builds a large ZDD (more
/// than `4 * 256` nodes on some levels, so those subtables grow), keeps a few
/// small ZDDs, drops the large one and reorders with `method`.  The
/// reordering frees the dead nodes and halves the sparse subtables; C
/// computes the memory change with unsigned arithmetic (see
/// `zdd_reorder_postprocess`).  Compares the return value, the change of
/// `Cudd_ReadMemoryInUse`, slots, keysZ, permZ, the kept ZDDs and
/// DebugCheck.  Returns the number of slots freed by the reordering.
pub fn run_shrink(seed: u64, method: R) -> Result<i64, String> {
    const NZ: i32 = 24;
    let mut rng = Rng::new(seed ^ 0x5_4121_7c);
    let sets: Vec<Vec<i32>> = (0..6000).map(|_| (0..NZ).filter(|_| rng.below(2) == 0).collect()).collect();
    let mut r = DdManager::init(0, NZ as u32, 256, 1 << 18, 0).ok_or("Rust init failed")?;
    // SAFETY: C API calls on a fresh manager; every node used is referenced.
    unsafe {
        let c = ffi::Cudd_Init(0, NZ as c_uint, 256, 1 << 18, 0);
        /* C side. */
        let cset = |s: &[i32]| {
            let mut f = ffi::Cudd_ReadOne(c);
            ffi::Cudd_Ref(f);
            for &v in s {
                let g = Cudd_zddChange(c, f, v);
                ffi::Cudd_Ref(g);
                Cudd_RecursiveDerefZdd(c, f);
                f = g;
            }
            f
        };
        let mut cbig = Cudd_ReadZero(c);
        ffi::Cudd_Ref(cbig);
        let mut ckeep = Vec::new();
        for (k, s) in sets.iter().enumerate() {
            let f = cset(s);
            let u = Cudd_zddUnion(c, cbig, f);
            ffi::Cudd_Ref(u);
            Cudd_RecursiveDerefZdd(c, cbig);
            cbig = u;
            if k % 1500 == 7 {
                ckeep.push(f);
            } else {
                Cudd_RecursiveDerefZdd(c, f);
            }
        }
        Cudd_RecursiveDerefZdd(c, cbig);
        /* Rust side. */
        let rset = |r: &mut DdManager, s: &[i32]| {
            let mut f = r.read_one();
            r.ref_(f);
            for &v in s {
                let g = r.zdd_change(f, v).expect("zddChange");
                r.ref_(g);
                r.recursive_deref_zdd(f);
                f = g;
            }
            f
        };
        let mut rbig = r.read_zero();
        r.ref_(rbig);
        let mut rkeep = Vec::new();
        for (k, s) in sets.iter().enumerate() {
            let f = rset(&mut r, s);
            let u = r.zdd_union(rbig, f).expect("zddUnion");
            r.ref_(u);
            r.recursive_deref_zdd(rbig);
            rbig = u;
            if k % 1500 == 7 {
                rkeep.push(f);
            } else {
                r.recursive_deref_zdd(f);
            }
        }
        r.recursive_deref_zdd(rbig);

        let cslots0 = ffi::Cudd_ReadSlots(c);
        let rslots0 = r.read_slots();
        let cmem0 = ffi::Cudd_ReadMemoryInUse(c);
        let rmem0 = r.read_memory_in_use();
        let cres = Cudd_zddReduceHeap(c, method as c_int, 0);
        let rres = r.zdd_reduce_heap(method, 0);
        let cmem = ffi::Cudd_ReadMemoryInUse(c).wrapping_sub(cmem0);
        let rmem = r.read_memory_in_use().wrapping_sub(rmem0);
        let mut err = Vec::new();
        if cres != rres {
            err.push(format!("return C {} Rust {}", cres, rres));
        }
        if cmem != rmem {
            err.push(format!("memory-in-use change C {} Rust {}", cmem as isize, rmem as isize));
        }
        let (cslots, rslots) = (ffi::Cudd_ReadSlots(c), r.read_slots());
        if (cslots0, cslots) != (rslots0, rslots) {
            err.push(format!("slots C {}->{} Rust {}->{}", cslots0, cslots, rslots0, rslots));
        }
        let cperm: Vec<i32> = (0..NZ).map(|i| Cudd_ReadPermZdd(c, i)).collect();
        let rperm: Vec<i32> = (0..NZ).map(|i| r.read_perm_zdd(i)).collect();
        if cperm != rperm {
            err.push(format!("permZ C {:?} Rust {:?}", cperm, rperm));
        }
        if Cudd_zddReadNodeCount(c) != r.zdd_read_node_count() as c_long {
            err.push("zddReadNodeCount differs".to_string());
        }
        for (k, (&cf, &rf)) in ckeep.iter().zip(rkeep.iter()).enumerate() {
            if c_view(c, cf) != r_view(&mut r, rf) {
                err.push(format!("kept ZDD {} differs", k));
            }
        }
        let (cd, rd) = (ffi::Cudd_DebugCheck(c), r.debug_check());
        if cd != 0 || rd != 0 {
            err.push(format!("DebugCheck C {} Rust {}", cd, rd));
        }
        for f in ckeep {
            Cudd_RecursiveDerefZdd(c, f);
        }
        ffi::Cudd_Quit(c);
        if err.is_empty() {
            Ok(cslots0 as i64 - cslots as i64)
        } else {
            Err(format!("g4b shrink seed {} {:?}: {}", seed, method, err.join("; ")))
        }
    }
}

/// `Cudd_zddVarsFromBddVars(2)` on a manager that already has ZDD variables
/// (the branch that calls `Cudd_zddShuffleHeap`, cuddAPI.c:461), then ISOPs:
/// the nanotrav pattern (ZDD variables made once, BDD variables added and
/// reordered, ZDD variables re-derived before `Cudd_zddIsop`).  Compares the
/// return values, `permZ` (also against `2 * perm[i] + j`), the ZDD group
/// tree, every ISOP (BDD: DagSize and minterms; ZDD: family and canonical
/// DAG) and DebugCheck.  Returns the number of ISOPs compared.
pub fn run_vars_from_bdd_isop(seed: u64) -> Result<usize, String> {
    let mut rng = Rng::new(seed ^ 0x15_0b_dd2);
    let nb = 3 + rng.below(3) as i32;
    let extra = 1 + rng.below(3) as i32;
    let n = nb + extra;
    let fail = |what: String| format!("g4b varsFromBdd+isop seed {}: {}", seed, what);
    let mut r = DdManager::init(nb as u32, 0, 256, 1 << 16, 0).ok_or("Rust init failed")?;
    let mut perm: Vec<i32> = (0..n).collect();
    for i in (1..perm.len()).rev() {
        let j = rng.below(i + 1);
        perm.swap(i, j);
    }
    // SAFETY: C API calls on a fresh manager; every node used is referenced.
    unsafe {
        let c = ffi::Cudd_Init(nb as c_uint, 0, 256, 1 << 16, 0);
        let first = (Cudd_zddVarsFromBddVars(c, 2), r.zdd_vars_from_bdd_vars(2));
        for _ in 0..extra {
            ffi::Cudd_bddNewVar(c);
            r.bdd_new_var();
        }
        let mut p = perm.clone();
        let shuffled = (Cudd_ShuffleHeap(c, p.as_mut_ptr()), r.shuffle_heap(&perm));
        let second = (Cudd_zddVarsFromBddVars(c, 2), r.zdd_vars_from_bdd_vars(2));
        let mut err = Vec::new();
        if first.0 != first.1 || shuffled.0 != shuffled.1 || second.0 != second.1 || second.0 != 1 {
            err.push(format!("returns C {:?} Rust {:?} (first, shuffle, second)", (first.0, shuffled.0, second.0), (first.1, shuffled.1, second.1)));
        }
        let cperm: Vec<i32> = (0..2 * n).map(|i| Cudd_ReadPermZdd(c, i)).collect();
        let rperm: Vec<i32> = (0..2 * n).map(|i| r.read_perm_zdd(i)).collect();
        let want: Vec<i32> = (0..2 * n).map(|i| 2 * r.read_perm(i / 2) + i % 2).collect();
        if cperm != rperm || rperm != want {
            err.push(format!("permZ C {:?} Rust {:?} expected {:?}", cperm, rperm, want));
        }
        let (ct, rt) = (c_tree(Cudd_ReadZddTree(c)), r_tree(r.mtr(), r.read_zdd_tree()));
        if ct != rt {
            err.push(format!("ZDD tree C {:?} Rust {:?}", ct, rt));
        }
        /* Random bounds L <= U over the BDD variables. */
        let mut done = 0;
        for _ in 0..30 {
            let lits: Vec<(i32, bool)> = (0..3 + rng.below(6)).map(|_| (rng.below(n as usize) as i32, rng.below(2) == 0)).collect();
            let ops: Vec<bool> = lits.iter().map(|_| rng.below(2) == 0).collect();
            let split = rng.below(lits.len());
            let cbuild = |lits: &[(i32, bool)], ops: &[bool]| {
                let mut f = ffi::Cudd_ReadOne(c);
                ffi::Cudd_Ref(f);
                for (k, &(v, neg)) in lits.iter().enumerate() {
                    let mut x = ffi::Cudd_bddIthVar(c, v);
                    if neg {
                        x = (x as usize ^ 1) as *mut CNode;
                    }
                    let g = if ops[k] || k == 0 { ffi::Cudd_bddAnd(c, f, x) } else { ffi::Cudd_bddOr(c, f, x) };
                    ffi::Cudd_Ref(g);
                    ffi::Cudd_RecursiveDeref(c, f);
                    f = g;
                }
                f
            };
            let rbuild = |r: &mut DdManager, lits: &[(i32, bool)], ops: &[bool]| {
                let mut f = r.read_one();
                r.ref_(f);
                for (k, &(v, neg)) in lits.iter().enumerate() {
                    let x = r.bdd_ith_var(v).expect("ithVar").not_cond(neg);
                    let g = if ops[k] || k == 0 { r.bdd_and(f, x) } else { r.bdd_or(f, x) }.expect("and/or");
                    r.ref_(g);
                    r.recursive_deref(f);
                    f = g;
                }
                f
            };
            /* L = a & b, U = a | b. */
            let (ca, cb) = (cbuild(&lits[..split.max(1)], &ops), cbuild(&lits[split.max(1)..], &ops[split.max(1)..]));
            let (ra, rb) = (rbuild(&mut r, &lits[..split.max(1)], &ops), rbuild(&mut r, &lits[split.max(1)..], &ops[split.max(1)..]));
            let (cl, cu) = (ffi::Cudd_bddAnd(c, ca, cb), ffi::Cudd_bddOr(c, ca, cb));
            ffi::Cudd_Ref(cl);
            ffi::Cudd_Ref(cu);
            let (rl, ru) = (r.bdd_and(ra, rb).expect("and"), r.bdd_or(ra, rb).expect("or"));
            r.ref_(rl);
            r.ref_(ru);
            let mut cz: *mut CNode = std::ptr::null_mut();
            let cbdd = Cudd_zddIsop(c, cl, cu, &mut cz);
            let rres = r.zdd_isop(rl, ru);
            match (cbdd.is_null(), rres) {
                (false, Some((rbdd, rz))) => {
                    ffi::Cudd_Ref(cbdd);
                    ffi::Cudd_Ref(cz);
                    r.ref_(rbdd);
                    r.ref_(rz);
                    let cb_ = (ffi::Cudd_DagSize(cbdd), ffi::Cudd_CountMinterm(c, cbdd, n));
                    let rb_ = (r.dag_size(rbdd), r.count_minterm(rbdd, n));
                    if cb_ != rb_ {
                        err.push(format!("ISOP BDD C {:?} Rust {:?}", cb_, rb_));
                    }
                    if c_view(c, cz) != r_view(&mut r, rz) {
                        err.push("ISOP cover differs".to_string());
                    }
                    ffi::Cudd_RecursiveDeref(c, cbdd);
                    Cudd_RecursiveDerefZdd(c, cz);
                    r.recursive_deref(rbdd);
                    r.recursive_deref_zdd(rz);
                    done += 1;
                }
                (cn, rn) => err.push(format!("ISOP NULL C {} Rust {}", cn, rn.is_none())),
            }
            for f in [ca, cb, cl, cu] {
                ffi::Cudd_RecursiveDeref(c, f);
            }
            for f in [ra, rb, rl, ru] {
                r.recursive_deref(f);
            }
            if !err.is_empty() {
                break;
            }
        }
        let (cd, rd) = (ffi::Cudd_DebugCheck(c), r.debug_check());
        if cd != 0 || rd != 0 {
            err.push(format!("DebugCheck C {} Rust {}", cd, rd));
        }
        ffi::Cudd_Quit(c);
        if err.is_empty() {
            Ok(done)
        } else {
            Err(fail(err.join("; ")))
        }
    }
}

pub fn run_seeds(first: u64, count: u64, steps: usize, reorder_pct: usize, verbose: bool) -> Result<G4bStats, String> {
    let mut tot = G4bStats::default();
    for s in first..first + count {
        let cfg = G4bConfig { seed: s + salt(), steps: steps * scale(), verbose, reorder_pct };
        let st = run_reorder(&cfg)?;
        tot.steps += st.steps;
        tot.build_steps += st.build_steps;
        tot.reorder_ops += st.reorder_ops;
        tot.order_changes += st.order_changes;
        tot.reduce_heap += st.reduce_heap;
        tot.reduce_heap_failed += st.reduce_heap_failed;
        tot.shuffles += st.shuffles;
        tot.trees_made += st.trees_made;
        tot.bdd_reorders += st.bdd_reorders;
        tot.align_checks += st.align_checks;
        tot.vars_from_bdd += st.vars_from_bdd;
        tot.reorderings += st.reorderings;
        tot.zdd_checks += st.zdd_checks;
        tot.bdd_checks += st.bdd_checks;
        tot.size_z = tot.size_z.max(st.size_z);
    }
    Ok(tot)
}

/// One step of [`run_script`]: the return value of the reordering step (C
/// and Rust agree) and the `Cudd_zddSymmProfile` text after it.
#[derive(Clone, Debug)]
pub struct ScriptStep {
    pub ret: String,
    pub profile: String,
    pub perm_z: Vec<i32>,
}

/// V-auditz: applies a fixed list of reordering steps to both sides (already
/// built by the caller) and compares after every step exactly like
/// [`run_reorder`]: return values, change of `Cudd_ReadMemoryInUse`, the
/// full snapshot (counters, `permZ`, BDD `perm`, reorderings, ZDD tree,
/// `univ`, symmetry profile, every pool ZDD and BDD), `Cudd_DebugCheck`, and
/// that the families of the pool ZDDs did not change (except after linear
/// sifting). `MakeTree` takes a level here (resolved to an index as in the
/// random driver).
pub fn run_script(c: &mut ZCSide, r: &mut ZRSide, ops: &[ROp]) -> Result<Vec<ScriptStep>, String> {
    let mut out = Vec::new();
    for (k, op) in ops.iter().enumerate() {
        let op = resolve(c, op.clone());
        let opname = format!("script step {} {:?}", k, op);
        let _ = c_snapshot(c); /* same calls on both sides */
        let before = r_snapshot(r);
        // SAFETY: plain accessor.
        let cmem0 = unsafe { ffi::Cudd_ReadMemoryInUse(c.dd) };
        let rmem0 = r.dd.read_memory_in_use();
        let trace = std::env::var_os("AUDITZ_TRACE").is_some();
        /* AUDITZ_RUST_FIRST: apply the step to Rust first (to tell which
        ** side hangs). */
        let (co, ro) = if std::env::var_os("AUDITZ_RUST_FIRST").is_some() {
            if trace {
                eprintln!("  {} (Rust)", opname);
            }
            let ro = r_apply(r, &op);
            if trace {
                eprintln!("  {} (C)", opname);
            }
            (c_apply(c, &op), ro)
        } else {
            if trace {
                eprintln!("  {} (C)", opname);
            }
            let co = c_apply(c, &op);
            if trace {
                eprintln!("  {} (Rust)", opname);
            }
            (co, r_apply(r, &op))
        };
        // SAFETY: plain accessor.
        let cmem1 = unsafe { ffi::Cudd_ReadMemoryInUse(c.dd) };
        let rmem1 = r.dd.read_memory_in_use();
        if co != ro {
            return Err(format!("{}: return values differ: C {} Rust {}", opname, co, ro));
        }
        if cmem1.wrapping_sub(cmem0) != rmem1.wrapping_sub(rmem0) {
            return Err(format!(
                "{}: memory-in-use change differs: C {} Rust {}",
                opname,
                cmem1.wrapping_sub(cmem0) as isize,
                rmem1.wrapping_sub(rmem0) as isize
            ));
        }
        let cs = c_snapshot(c);
        let rs = r_snapshot(r);
        if let Some(d) = first_diff(&cs, &rs) {
            return Err(format!("{}: {}", opname, d));
        }
        check_debug(c, r).map_err(|e| format!("{}: {}", opname, e))?;
        if !op.may_change_families(R::Sift) && before.zdds.len() == rs.zdds.len() {
            for (i, (b, a)) in before.zdds.iter().zip(rs.zdds.iter()).enumerate() {
                if b.sets.is_some() && a.sets.is_some() && b.sets != a.sets {
                    return Err(format!("{}: zdd pool {} family changed by reordering", opname, i));
                }
            }
        }
        out.push(ScriptStep { ret: co, profile: rs.profile, perm_z: rs.counters.perm_z });
    }
    Ok(out)
}
