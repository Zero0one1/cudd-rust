//! `cargo test -p difftest --test auditz_zdd_reorder`: deterministic lockstep
//! scenarios (V-auditz round 2) for ZDD reordering paths that the random G4b
//! driver reaches rarely or not at all:
//!
//! * nested, `MTR_FIXED` and partial ZDD group trees under every ZDD method;
//! * `CUDD_REORDER_RANDOM` with groups away from level 0 and
//!   `CUDD_REORDER_RANDOM_PIVOT` with a tree (only groups that start at level
//!   0: C draws the pivot partner without adding `lower`, see `gen_rop`);
//! * symmetry groups of 3 and 4 variables built from families that are
//!   symmetric by construction, and the convergence passes of
//!   `cuddZddSymmSiftingConv` (also with a small `siftMaxVar`, which makes
//!   the passes iterate stale entries of `var` like C);
//! * early stops: `siftMaxVar`, `siftMaxSwap`, an expired time limit and a
//!   termination callback that fires on its k-th call (call counts compared);
//! * realignment with multiplicity 2 and 3 plus a ZDD tree derived from a
//!   BDD group tree (`cuddZddAlignToBdd` / `cuddBddAlignToZdd`);
//! * cover operations with an odd number of ZDD variables on covers that do
//!   not use the unpaired last variable (the only case where C is defined).
//!
//! Every reordering step goes through `ops_g4b::run_script`, which compares
//! the full G4b snapshot (counters, `permZ`, `perm`, tree, `univ`, symmetry
//! profile, pool families and DAGs) and `Cudd_DebugCheck` after each step.

#![allow(non_snake_case)]

use std::cell::Cell;
use std::collections::BTreeSet;
use std::os::raw::{c_int, c_uint, c_ulong, c_void};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use cudd::mtr::{MTR_DEFAULT, MTR_FIXED};
use cudd::{CuddReorderingType as R, DdManager};

use difftest::ffi::{self, DdManager as CMgr, DdNode as CNode};
use difftest::ops_g4a::{ZCSide, ZOp, ZRSide, ZRes};
use difftest::ops_g4b::{run_script, ROp, ScriptStep};
use difftest::Rng;

extern "C" {
    fn Cudd_RecursiveDerefZdd(dd: *mut CMgr, n: *mut CNode);
    fn Cudd_zddIthVar(dd: *mut CMgr, i: c_int) -> *mut CNode;
    fn Cudd_zddVarsFromBddVars(dd: *mut CMgr, multiplicity: c_int) -> c_int;
    fn Cudd_MakeTreeNode(dd: *mut CMgr, low: c_uint, size: c_uint, type_: c_uint) -> *mut c_void;
    fn Cudd_SetTimeLimit(dd: *mut CMgr, tl: c_ulong) -> c_ulong;
    fn Cudd_UnsetTimeLimit(dd: *mut CMgr);
    fn Cudd_SetStartTime(dd: *mut CMgr, st: c_ulong);
    fn Cudd_RegisterTerminationCallback(dd: *mut CMgr, cb: extern "C" fn(*const c_void) -> c_int, arg: *mut c_void);
    fn Cudd_UnregisterTerminationCallback(dd: *mut CMgr);
    fn Cudd_ReorderingStatusZdd(dd: *mut CMgr, method: *mut c_int) -> c_int;
    fn Cudd_zddUnateProduct(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_zddDivide(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_zddDivideF(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_zddReadNodeCount(dd: *mut CMgr) -> std::os::raw::c_long;
}

/// C and Rust sides in lockstep.
struct P {
    c: ZCSide,
    r: ZRSide,
}

impl P {
    fn new(levels: &[i32], mult: i32) -> P {
        P { c: ZCSide::new(levels, mult), r: ZRSide::new(levels, mult) }
    }

    /// `nb` BDD variables, the BDD groups `bgroups` (`Cudd_MakeTreeNode`,
    /// index = level), then `Cudd_zddVarsFromBddVars(mult)`.
    fn with_bdd_tree(nb: usize, bgroups: &[(u32, u32, u32)], mult: i32) -> P {
        // SAFETY: plain C calls; the manager is owned (and freed) by ZCSide.
        let cdd = unsafe {
            let dd = ffi::Cudd_Init(0, 0, ffi::CUDD_UNIQUE_SLOTS, difftest::ops_g4a::cache_slots(), 0);
            assert!(!dd.is_null());
            for l in 0..nb {
                assert!(!ffi::Cudd_bddNewVarAtLevel(dd, l as c_int).is_null());
            }
            for &(low, size, ty) in bgroups {
                assert!(!Cudd_MakeTreeNode(dd, low, size, ty).is_null());
            }
            assert_eq!(Cudd_zddVarsFromBddVars(dd, mult), 1);
            dd
        };
        let mut rdd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, difftest::ops_g4a::cache_slots(), 0).expect("init");
        for l in 0..nb {
            rdd.bdd_new_var_at_level(l as i32).expect("new var");
        }
        for &(low, size, ty) in bgroups {
            assert!(rdd.make_tree_node(low, size, ty).is_some());
        }
        assert_eq!(rdd.zdd_vars_from_bdd_vars(mult), 1);
        P {
            c: ZCSide { dd: cdd, zpool: Vec::new(), bpool: Vec::new(), nb },
            r: ZRSide { dd: rdd, zpool: Vec::new(), bpool: Vec::new(), nb },
        }
    }

    fn size_z(&self) -> usize {
        self.r.dd.read_zdd_size() as usize
    }

    /// Applies a G4a step on both sides; returns the C result (equal to Rust's).
    fn step(&mut self, op: ZOp) -> ZRes {
        let (a, b) = (self.c.apply(&op), self.r.apply(&op));
        assert_eq!(a, b, "{:?}", op);
        a
    }

    /// A ZDD step; returns the pool index of the result.
    fn z(&mut self, op: ZOp) -> usize {
        let res = self.step(op.clone());
        assert!(matches!(res, ZRes::Zdd(Some(_))), "{:?}: {:?}", op, res);
        self.c.zpool.len() - 1
    }

    fn one(&mut self) -> usize {
        let sz = self.size_z();
        self.z(ZOp::ReadZddOne(sz))
    }
    fn sing(&mut self, v: usize) -> usize {
        self.z(ZOp::Singleton(v))
    }
    fn uni(&mut self, a: usize, b: usize) -> usize {
        self.z(ZOp::Union(a, b))
    }
    fn chg(&mut self, a: usize, v: usize) -> usize {
        self.z(ZOp::Change(a, v))
    }

    /// Keeps only the pool ZDDs at `keep` (in this order); the others are
    /// dereferenced on both sides.
    fn keep(&mut self, keep: &[usize]) {
        let kc: Vec<*mut CNode> = keep.iter().map(|&k| self.c.zpool[k]).collect();
        let kr: Vec<cudd::DdNode> = keep.iter().map(|&k| self.r.zpool[k]).collect();
        let set: BTreeSet<usize> = keep.iter().copied().collect();
        assert_eq!(set.len(), keep.len());
        for k in 0..self.c.zpool.len() {
            if !set.contains(&k) {
                // SAFETY: a referenced pool node of this manager.
                unsafe { Cudd_RecursiveDerefZdd(self.c.dd, self.c.zpool[k]) };
                let n = self.r.zpool[k];
                self.r.dd.recursive_deref_zdd(n);
            }
        }
        self.c.zpool = kc;
        self.r.zpool = kr;
    }

    /// Families with at least `n` random sets over all variables (no
    /// symmetry intended), built from singletons, unions and changes.
    fn random_pool(&mut self, rng: &mut Rng, n: usize) {
        let sz = self.size_z();
        for _ in 0..n {
            let mut f = self.sing(rng.below(sz));
            for _ in 0..1 + rng.below(4) {
                let mut s = self.sing(rng.below(sz));
                for _ in 0..rng.below(4) {
                    s = self.chg(s, rng.below(sz));
                }
                f = self.uni(f, s);
            }
            if rng.below(3) == 0 {
                self.chg(f, rng.below(sz));
            }
        }
    }

    /// The family of all subsets of `block` with a size in `sizes`
    /// (symmetric in `block`); intermediate results stay in the pool.
    fn sizes_of(&mut self, block: &[usize], sizes: &[usize]) -> usize {
        let one = self.one();
        let empty = self.z(ZOp::Diff(one, one));
        let mut f: Vec<usize> = (0..=block.len()).map(|j| if j == 0 { one } else { empty }).collect();
        for &v in block {
            for j in (1..=block.len()).rev() {
                let t = self.chg(f[j - 1], v);
                f[j] = self.uni(f[j], t);
            }
        }
        let mut acc = empty;
        for &k in sizes {
            acc = self.uni(acc, f[k]);
        }
        acc
    }

    fn run(&mut self, ops: &[ROp]) -> Vec<ScriptStep> {
        run_script(&mut self.c, &mut self.r, ops).unwrap_or_else(|e| panic!("{}", e))
    }

    /// `Cudd_ReorderingStatusZdd` on both sides (must agree).
    fn autodyn_z(&mut self) -> i32 {
        let mut m: c_int = 0;
        // SAFETY: plain accessor.
        let c = unsafe { Cudd_ReorderingStatusZdd(self.c.dd, &mut m) };
        let (r, rm) = self.r.dd.reordering_status_zdd();
        assert_eq!((c, m), (r, rm as c_int), "ReorderingStatusZdd");
        c
    }
}

/// Progress line on stderr when `AUDITZ_TRACE` is set (to locate a hang).
fn trace(s: &str) {
    if std::env::var_os("AUDITZ_TRACE").is_some() {
        eprintln!("{}", s);
    }
}

/// Group sizes listed by `Cudd_zddSymmProfile` ("Group:  i  j  k" lines).
fn symm_groups(profile: &str) -> Vec<usize> {
    profile.lines().filter(|l| l.starts_with("Group:")).map(|l| l.split_whitespace().count() - 1).collect()
}

/// Levels of the variables `idx` after reordering.
fn levels_of(st: &ScriptStep, idx: &[i32]) -> Vec<i32> {
    idx.iter().map(|&i| st.perm_z[i as usize]).collect()
}

const ALL_METHODS: [R; 10] = [
    R::Sift,
    R::SiftConverge,
    R::SymmSift,
    R::SymmSiftConv,
    R::GroupSift,
    R::GroupSiftConv,
    R::Linear,
    R::LinearConverge,
    R::Random,
    R::RandomPivot,
];

/// Nested, fixed and partial ZDD group trees under every method. The fixed
/// groups keep their relative order and stay contiguous (checked on the
/// Rust side; C agrees through the snapshot comparison).
#[test]
fn trees_nested_fixed_partial() {
    let levels: Vec<i32> = (0..10).collect();
    /* Trees as lists of (level, size, flags), created in this order. Only
    ** groups that start at level 0 may be multi-variable leaves under
    ** RANDOM_PIVOT and SYMM_SIFT_CONV (C bugs, see ops_g4b::gen_rop). */
    /* (name, groups, RANDOM_PIVOT ok, SYMM_SIFT_CONV ok). RANDOM_PIVOT
    ** needs every non-fixed multi-variable leaf to start at level 0;
    ** SYMM_SIFT_CONV needs no non-fixed multi-variable leaf at all (its
    ** convergence passes sift stale `var` entries outside [lower, upper]:
    ** C and Rust both loop forever, seen with "leaf at 0 plus fixed"). */
    let trees: Vec<(&str, Vec<(u32, u32, u32)>, bool, bool)> = vec![
        ("outer first, fixed inner", vec![(0, 6, MTR_DEFAULT), (1, 2, MTR_FIXED), (3, 3, MTR_DEFAULT), (7, 3, MTR_FIXED)], false, false),
        ("inner first", vec![(2, 2, MTR_FIXED), (5, 3, MTR_DEFAULT), (1, 8, MTR_DEFAULT)], false, false),
        ("three levels deep", vec![(0, 8, MTR_DEFAULT), (0, 5, MTR_DEFAULT), (0, 2, MTR_FIXED), (5, 3, MTR_FIXED)], true, true),
        ("partial, one fixed block", vec![(4, 4, MTR_FIXED)], true, true),
        ("leaf at 0 plus fixed", vec![(0, 5, MTR_DEFAULT), (6, 3, MTR_FIXED)], true, false),
    ];
    let mut fixed_checked = 0;
    for (ti, (name, groups, pivot_ok, conv_ok)) in trees.iter().enumerate() {
        for (mi, &m) in ALL_METHODS.iter().enumerate() {
            if (m == R::RandomPivot && !pivot_ok) || (m == R::SymmSiftConv && !conv_ok) {
                continue;
            }
            let mut p = P::new(&levels, 1);
            let mut rng = Rng::new(0xa0d1_7000 + (ti * 16 + mi) as u64);
            p.random_pool(&mut rng, 10);
            let mut ops: Vec<ROp> = groups.iter().map(|&(l, s, f)| ROp::MakeTree(l, s, f)).collect();
            trace(&format!("trees: {} {:?}", name, m));
            ops.push(ROp::ReduceHeap(m, 0));
            /* A second pass on the (now stale-low) tree. */
            ops.push(ROp::ReduceHeap(if m == R::Linear { R::Sift } else { m }, 0));
            let out = p.run(&ops);
            for st in &out[groups.len()..] {
                assert_eq!(st.ret, "1", "{} {:?}", name, m);
            }
            for &(l, s, f) in groups {
                if f != MTR_FIXED {
                    continue;
                }
                /* Indices of the fixed block at creation (identity order). */
                let idx: Vec<i32> = (l as i32..(l + s) as i32).collect();
                for st in &out[groups.len()..] {
                    let lv = levels_of(st, &idx);
                    for w in lv.windows(2) {
                        assert_eq!(w[1], w[0] + 1, "{} {:?}: fixed block {:?} at {:?}", name, m, idx, lv);
                    }
                }
                fixed_checked += 1;
            }
        }
    }
    assert!(fixed_checked > 20);
}

/// RANDOM with groups away from level 0, RANDOM_PIVOT with a leaf at level
/// 0, for several `Cudd_Srandom` seeds.
#[test]
fn random_methods_with_trees() {
    let levels: Vec<i32> = (0..9).collect();
    let cases: Vec<(R, Vec<(u32, u32, u32)>)> = vec![
        (R::Random, vec![(2, 4, MTR_DEFAULT), (6, 3, MTR_DEFAULT)]),
        (R::Random, vec![(1, 7, MTR_DEFAULT), (3, 2, MTR_FIXED)]),
        (R::RandomPivot, vec![(0, 5, MTR_DEFAULT)]),
        (R::RandomPivot, vec![(0, 7, MTR_DEFAULT), (0, 4, MTR_DEFAULT), (4, 3, MTR_FIXED)]),
    ];
    let mut moved = 0;
    for (ci, (m, groups)) in cases.iter().enumerate() {
        for seed in [1, 7, 12345] {
            let mut p = P::new(&levels, 1);
            // SAFETY: plain C call.
            unsafe { ffi::Cudd_Srandom(p.c.dd, seed) };
            p.r.dd.srandom(seed);
            let mut rng = Rng::new(0xa0d1_7100 + ci as u64 * 31 + seed as u64);
            p.random_pool(&mut rng, 12);
            let mut ops: Vec<ROp> = groups.iter().map(|&(l, s, f)| ROp::MakeTree(l, s, f)).collect();
            ops.push(ROp::ReduceHeap(*m, 0));
            ops.push(ROp::ReduceHeap(*m, 0));
            let out = p.run(&ops);
            let id: Vec<i32> = (0..9).collect();
            if out.last().unwrap().perm_z != id {
                moved += 1;
            }
        }
    }
    assert!(moved > 0, "random reordering never changed the order");
}

/// Symmetric blocks of 3 and 4 variables, placed apart; SymmSift and
/// SymmSiftConv (with and without a small siftMaxVar) must agree with C.
/// Over the seeds, groups of size 3 and 4 must be found, and the convergence
/// passes must change the result at least once.
#[test]
fn symmetry_groups_and_conv() {
    let n = 11usize;
    let levels: Vec<i32> = (0..n as i32).collect();
    let mut max_group = 0;
    let mut sizes_seen = BTreeSet::new();
    let mut conv_differs = 0;
    for seed in 0..8u64 {
        let mut rng = Rng::new(0xa0d1_7200 + seed);
        /* Two disjoint blocks of sizes 3 and 4, spread over the order. */
        let mut vars: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            let j = rng.below(i + 1);
            vars.swap(i, j);
        }
        let b1: Vec<usize> = vars[0..3].to_vec();
        let b2: Vec<usize> = vars[3..7].to_vec();
        let free: Vec<usize> = vars[7..].to_vec();
        let build = |p: &mut P, rng: &mut Rng| {
            let mut keep = Vec::new();
            for _ in 0..4 {
                let k1 = 1 + rng.below(2);
                let a = p.sizes_of(&b1, &[k1]);
                let k2 = rng.below(4);
                let b = p.sizes_of(&b2, &[k2, k2 + 1]);
                /* Tag each with a free variable and unite: every family is
                ** symmetric in b1 and in b2 (the intermediate ones, which
                ** are not, are dropped by `keep`). */
                let t1 = free[rng.below(free.len())];
                let t2 = free[rng.below(free.len())];
                let at = p.chg(a, t1);
                let bt = p.chg(b, t2);
                let u = p.uni(at, bt);
                let sym = if k2 == 0 { a } else { p.sizes_of(&b2, &[k2]) };
                let v = p.uni(u, sym);
                keep.push(v);
            }
            /* A family over the free variables only (symmetric in both). */
            let f0 = p.sing(free[0]);
            let f1 = p.chg(f0, free[1 % free.len()]);
            let f2 = p.sing(free[2 % free.len()]);
            let fu = p.uni(f1, f2);
            keep.push(fu);
            p.keep(&keep);
        };
        let mut finals = Vec::new();
        for (k, ops) in [
            vec![ROp::ReduceHeap(R::SymmSift, 0)],
            vec![ROp::ReduceHeap(R::SymmSiftConv, 0)],
            vec![ROp::Params(3, 2_000_000, 1.2), ROp::ReduceHeap(R::SymmSiftConv, 0)],
            vec![ROp::Params(1000, 2_000_000, 1.05), ROp::ReduceHeap(R::SymmSift, 0), ROp::ReduceHeap(R::SymmSiftConv, 0)],
        ]
        .into_iter()
        .enumerate()
        {
            let mut p = P::new(&levels, 1);
            let mut brng = Rng::new(0xa0d1_7280 + seed);
            build(&mut p, &mut brng);
            let out = p.run(&ops);
            let last = out.last().unwrap();
            assert_eq!(last.ret, "1", "seed {} script {}", seed, k);
            let g = symm_groups(&last.profile);
            for &s in &g {
                sizes_seen.insert(s);
                max_group = max_group.max(s);
            }
            finals.push(last.perm_z.clone());
        }
        if finals[0] != finals[1] {
            conv_differs += 1;
        }
    }
    assert!(sizes_seen.contains(&3) && sizes_seen.contains(&4), "symmetry group sizes seen: {:?}", sizes_seen);
    assert!(max_group >= 4);
    eprintln!("symmetry_groups_and_conv: group sizes {:?}, conv differs from one pass in {} of 8 seeds", sizes_seen, conv_differs);
}

static C_CALLS: AtomicUsize = AtomicUsize::new(0);
static C_LIMIT: AtomicUsize = AtomicUsize::new(0);

extern "C" fn c_term(_arg: *const c_void) -> c_int {
    let n = C_CALLS.fetch_add(1, Ordering::SeqCst) + 1;
    (n >= C_LIMIT.load(Ordering::SeqCst)) as c_int
}

/// siftMaxVar / siftMaxSwap, an expired time limit and a termination
/// callback, under each sifting family (tree and no tree). One test: the
/// callback counters are process-wide.
#[test]
fn early_stops() {
    let levels: Vec<i32> = (0..10).collect();
    let methods = [R::Sift, R::SiftConverge, R::SymmSift, R::SymmSiftConv, R::GroupSift, R::GroupSiftConv, R::Linear, R::LinearConverge];
    let mut runs = 0;
    let mut tl_stopped = 0;
    for (mi, &m) in methods.iter().enumerate() {
        for tree in [false, true] {
            if tree && m == R::SymmSiftConv {
                continue; /* C bug inside subgroups, see gen_rop */
            }
            let mk = |seed: u64| {
                let mut p = P::new(&levels, 1);
                let mut rng = Rng::new(seed);
                p.random_pool(&mut rng, 12);
                p
            };
            let seed = 0xa0d1_7300 + mi as u64 * 2 + tree as u64;
            let tree_ops: Vec<ROp> = if tree {
                vec![ROp::MakeTree(0, 6, MTR_DEFAULT), ROp::MakeTree(6, 2, MTR_DEFAULT)]
            } else {
                vec![]
            };
            /* siftMaxVar and siftMaxSwap. */
            for (v, s) in [(1, 2_000_000), (2, 2_000_000), (1000, 1), (1000, 5), (1000, 23), (3, 7)] {
                let mut p = mk(seed);
                let mut ops = tree_ops.clone();
                ops.push(ROp::Params(v, s, 1.2));
                ops.push(ROp::ReduceHeap(m, 0));
                let out = p.run(&ops);
                assert_eq!(out.last().unwrap().ret, "1");
                runs += 1;
            }
            /* Expired time limit (start time 0, limit 0): the sifting loop
            ** stops at its first iteration and clears autoDynZ. */
            {
                let mut p = mk(seed);
                let mut ops = tree_ops.clone();
                ops.push(ROp::Autodyn(Some(R::Sift), 1_000_000));
                p.run(&ops);
                assert_eq!(p.autodyn_z(), 1);
                // SAFETY: plain setters.
                unsafe {
                    Cudd_SetStartTime(p.c.dd, 0);
                    Cudd_SetTimeLimit(p.c.dd, 0);
                }
                p.r.dd.set_start_time(0);
                p.r.dd.set_time_limit(0);
                let out = p.run(&[ROp::ReduceHeap(m, 0)]);
                let st = p.autodyn_z();
                if st == 0 {
                    tl_stopped += 1;
                }
                // SAFETY: plain setter.
                unsafe { Cudd_UnsetTimeLimit(p.c.dd) };
                p.r.dd.unset_time_limit();
                let _ = out;
                p.run(&[ROp::Autodyn(None, 0), ROp::ReduceHeap(R::Sift, 0)]);
                runs += 1;
            }
            /* Termination callback that fires on its k-th call. */
            for k in 1..=4usize {
                let mut p = mk(seed);
                if !tree_ops.is_empty() {
                    p.run(&tree_ops);
                }
                C_CALLS.store(0, Ordering::SeqCst);
                C_LIMIT.store(k, Ordering::SeqCst);
                // SAFETY: c_term ignores its argument.
                unsafe { Cudd_RegisterTerminationCallback(p.c.dd, c_term, std::ptr::null_mut()) };
                let rcalls = Rc::new(Cell::new(0usize));
                let rc2 = rcalls.clone();
                p.r.dd.register_termination_callback(Box::new(move || {
                    rc2.set(rc2.get() + 1);
                    rc2.get() >= k
                }));
                p.run(&[ROp::Autodyn(Some(R::Sift), 1_000_000), ROp::ReduceHeap(m, 0)]);
                let ccalls = C_CALLS.load(Ordering::SeqCst);
                assert_eq!(ccalls, rcalls.get(), "{:?} tree {} k {}: termination callback calls", m, tree, k);
                assert!(ccalls >= 1);
                let st = p.autodyn_z();
                assert_eq!(st, (ccalls < k) as i32, "{:?} tree {} k {}: autoDynZ after stop", m, tree, k);
                // SAFETY: plain call.
                unsafe { Cudd_UnregisterTerminationCallback(p.c.dd) };
                p.r.dd.unregister_termination_callback();
                p.run(&[ROp::Autodyn(None, 0), ROp::ReduceHeap(R::Sift, 0)]);
                runs += 1;
            }
        }
    }
    assert!(tl_stopped > 0, "the expired time limit never stopped a reordering");
    eprintln!("early_stops: {} runs, time limit stopped {}", runs, tl_stopped);
}

/// Multiplicity 2 and 3 with ZDD groups derived from a BDD group tree;
/// ZDD-to-BDD and BDD-to-ZDD realignment.
#[test]
fn realign_multiplicity_with_tree() {
    let cases: Vec<(usize, Vec<(u32, u32, u32)>, i32)> = vec![
        (5, vec![(0, 2, MTR_DEFAULT), (2, 3, MTR_DEFAULT)], 2),
        (4, vec![(1, 2, MTR_DEFAULT)], 3),
        (6, vec![(0, 6, MTR_DEFAULT), (0, 3, MTR_DEFAULT), (3, 2, MTR_FIXED)], 2),
        (4, vec![], 2),
    ];
    let mut aligned = 0;
    for (ci, (nb, bgroups, mult)) in cases.iter().enumerate() {
        for (si, script) in [
            vec![ROp::Realign(true, false), ROp::BddReduceHeap(R::Sift), ROp::BddReduceHeap(R::GroupSift)],
            vec![ROp::Realign(true, false), ROp::BddReduceHeap(R::SymmSift), ROp::BddReduceHeap(R::Random)],
            vec![ROp::Realign(false, true), ROp::ReduceHeap(R::Sift, 0), ROp::ReduceHeap(R::GroupSift, 0)],
            vec![ROp::Realign(true, true), ROp::ReduceHeap(R::SymmSift, 0), ROp::BddReduceHeap(R::Sift), ROp::ReduceHeap(R::Sift, 0)],
        ]
        .into_iter()
        .enumerate()
        {
            if ci == 2 && si == 3 {
                /* C defect (bddFixTree / zddFixTree take low = perm[index]):
                ** loops forever in C and Rust; see realign_fix_tree_stale_low. */
                continue;
            }
            let mut p = P::with_bdd_tree(*nb, bgroups, *mult);
            let mut rng = Rng::new(0xa0d1_7400 + (ci * 8 + si) as u64);
            p.random_pool(&mut rng, 10);
            /* BDDs so the BDD reordering has something to move. */
            for _ in 0..6 {
                let a = rng.below(64);
                p.step(ZOp::BIthVar(a));
            }
            for _ in 0..6 {
                let (a, b) = (rng.below(64), rng.below(64));
                let op = match rng.below(3) {
                    0 => ZOp::BAnd(a, b),
                    1 => ZOp::BOr(a, b),
                    _ => ZOp::BXor(a, b),
                };
                p.step(op);
            }
            let before = p.r.counters(true).perm_z;
            trace(&format!("realign: case {} script {}", ci, si));
            let out = p.run(&script);
            for st in &out[1..] {
                assert_eq!(st.ret, "1", "case {} script {}", ci, si);
            }
            if out.last().unwrap().perm_z != before {
                aligned += 1;
            }
            /* After ZDD-to-BDD alignment, ZDD variables follow the BDD order
            ** in blocks of `mult`. */
            if si < 2 {
                let sz = p.size_z() as i32;
                let m = *mult;
                for zi in 0..sz {
                    let b = zi / m;
                    assert_eq!(p.r.dd.read_perm_zdd(zi), p.r.dd.read_perm(b) * m + zi % m, "case {} script {}", ci, si);
                }
            }
        }
    }
    assert!(aligned > 0);
}

/// Cover operations with an odd number of ZDD variables: multiplicity 2,
/// then one extra ZDD variable (index 2nb, no partner). The covers use only
/// the paired variables, where C does not read `permZ[sizeZ]`.
#[test]
fn cover_ops_odd_size_z() {
    let nb = 4usize;
    let levels: Vec<i32> = (0..nb as i32).collect();
    for seed in 0..6u64 {
        let mut p = P::new(&levels, 2);
        let extra = (2 * nb) as c_int;
        // SAFETY: plain C call; the result is referenced by the pool.
        let cn = unsafe { Cudd_zddIthVar(p.c.dd, extra) };
        assert!(!cn.is_null());
        // SAFETY: cn is a node of c.dd.
        unsafe { ffi::Cudd_Ref(cn) };
        p.c.zpool.push(cn);
        let rn = p.r.dd.zdd_ith_var(extra).expect("zdd_ith_var");
        p.r.dd.ref_(rn);
        p.r.zpool.push(rn);
        assert_eq!(p.size_z(), 2 * nb + 1);
        // SAFETY: plain accessor.
        assert_eq!(unsafe { Cudd_zddReadNodeCount(p.c.dd) } as i64, p.r.dd.zdd_read_node_count() as i64);
        let mut rng = Rng::new(0xa0d1_7500 + seed);
        /* Covers: unions of cubes over the paired variables 0 .. 2nb-1. */
        let mut covers = Vec::new();
        for _ in 0..5 {
            let mut f: Option<usize> = None;
            for _ in 0..1 + rng.below(3) {
                let one = p.one();
                let mut cube = one;
                for b in 0..nb {
                    match rng.below(3) {
                        0 => cube = p.chg(cube, 2 * b),
                        1 => cube = p.chg(cube, 2 * b + 1),
                        _ => {}
                    }
                }
                f = Some(match f {
                    None => cube,
                    Some(g) => p.uni(g, cube),
                });
            }
            covers.push(f.unwrap());
        }
        for _ in 0..nb {
            let a = rng.below(64);
            p.step(ZOp::BIthVar(a));
        }
        for _ in 0..12 {
            let a = covers[rng.below(covers.len())];
            let b = covers[rng.below(covers.len())];
            let op = match rng.below(6) {
                0 => ZOp::Product(a, b),
                1 => ZOp::WeakDiv(a, b),
                2 => ZOp::WeakDivF(a, b),
                3 => ZOp::Complement(a),
                4 => ZOp::MakeBdd(a),
                _ => ZOp::Isop(rng.below(64), rng.below(64)),
            };
            let res = p.step(op);
            assert!(!matches!(res, ZRes::Zdd(None)), "NULL result");
        }
        /* UnateProduct, Divide, DivideF (not in the G4a generator). */
        for _ in 0..6 {
            let (a, b) = (covers[rng.below(covers.len())], covers[rng.below(covers.len())]);
            for which in 0..3 {
                let (ca, cb) = (p.c.zpool[a], p.c.zpool[b]);
                let (ra, rb) = (p.r.zpool[a], p.r.zpool[b]);
                // SAFETY: pool nodes of c.dd.
                let cr = unsafe {
                    match which {
                        0 => Cudd_zddUnateProduct(p.c.dd, ca, cb),
                        1 => Cudd_zddDivide(p.c.dd, ca, cb),
                        _ => Cudd_zddDivideF(p.c.dd, ca, cb),
                    }
                };
                let rr = match which {
                    0 => p.r.dd.zdd_unate_product(ra, rb),
                    1 => p.r.dd.zdd_divide(ra, rb),
                    _ => p.r.dd.zdd_divide_f(ra, rb),
                };
                assert!(!cr.is_null() && rr.is_some());
                // SAFETY: cr is a node of c.dd.
                unsafe { ffi::Cudd_Ref(cr) };
                p.c.zpool.push(cr);
                let rr = rr.unwrap();
                p.r.dd.ref_(rr);
                p.r.zpool.push(rr);
                let i = p.c.zpool.len() - 1;
                /* Union(i, i) reports the family and DAG size of both. */
                let _ = p.step(ZOp::Union(i, i));
            }
        }
        /* Everything, including the extra variable, through a snapshot. */
        p.run(&[ROp::Params(1000, 2_000_000, 1.2)]);
    }
}

/// Prints the ZDD tree (flags, low, size, index, depth) and orders.
fn dump_tree(p: &P) -> String {
    fn walk(a: &cudd::mtr::MtrArena, n: Option<cudd::mtr::MtrNode>, d: u32, out: &mut Vec<(u32, u32, u32, u32, u32)>) {
        let mut x = n;
        while let Some(m) = x {
            let t = &a[m];
            out.push((t.flags as u32, t.low as u32, t.size as u32, t.index as u32, d));
            walk(a, t.child, d + 1, out);
            x = t.younger;
        }
    }
    let mut out = Vec::new();
    walk(p.r.dd.mtr(), p.r.dd.read_zdd_tree(), 0, &mut out);
    let pz: Vec<i32> = (0..p.r.dd.read_zdd_size()).map(|i| p.r.dd.read_perm_zdd(i)).collect();
    let pb: Vec<i32> = (0..p.r.dd.read_size()).map(|i| p.r.dd.read_perm(i)).collect();
    format!("treeZ {:?}\npermZ {:?}\nperm {:?}", out, pz, pb)
}

/// C defect kept by the port: `cuddBddAlignToZdd` ends with `bddFixTree`,
/// which sets `low = perm[index]` with `index` the group's first variable at
/// creation. After ZDD symmetric sifting moved BDD variable 0 below 1 and 2
/// inside the group {0,1,2}, the group gets low 2 (levels 2..4) although its
/// variables are at levels 0..2. The next BDD sifting then splits the groups
/// and the next ZDD sifting loops forever, in C and in Rust (the realign
/// test skips that step). Here C and Rust agree on the stale tree.
#[test]
fn realign_fix_tree_stale_low() {
    let mut p = P::with_bdd_tree(6, &[(0, 6, MTR_DEFAULT), (0, 3, MTR_DEFAULT), (3, 2, MTR_FIXED)], 2);
    let mut rng = Rng::new(0xa0d1_7400 + (2 * 8 + 3) as u64);
    p.random_pool(&mut rng, 10);
    for _ in 0..6 {
        let a = rng.below(64);
        p.step(ZOp::BIthVar(a));
    }
    for _ in 0..6 {
        let (a, b) = (rng.below(64), rng.below(64));
        let op = match rng.below(3) {
            0 => ZOp::BAnd(a, b),
            1 => ZOp::BOr(a, b),
            _ => ZOp::BXor(a, b),
        };
        p.step(op);
    }
    trace(&format!("start\n{}", dump_tree(&p)));
    p.run(&[ROp::Realign(true, true), ROp::ReduceHeap(R::SymmSift, 0)]);
    trace(&format!("after ZDD SymmSift\n{}", dump_tree(&p)));
    let perm: Vec<i32> = (0..6).map(|i| p.r.dd.read_perm(i)).collect();
    // SAFETY: plain accessor.
    let cperm: Vec<i32> = (0..6).map(|i| unsafe { ffi::Cudd_ReadPerm(p.c.dd, i) }).collect();
    assert_eq!(perm, cperm);
    /* The BDD group of variables 0..2 (low/index from the BDD tree). */
    let bdd_group = |dd: &DdManager| {
        let a = dd.mtr();
        let mut stack = vec![dd.read_tree()];
        let mut found = None;
        while let Some(x) = stack.pop() {
            let Some(n) = x else { continue };
            let t = &a[n];
            if t.size == 3 {
                found = Some((t.low as i32, t.index as i32));
            }
            stack.push(t.child);
            stack.push(t.younger);
        }
        found.unwrap_or_else(|| panic!("no group of size 3 in the BDD tree; perm {:?}", (0..dd.read_size()).map(|i| dd.read_perm(i)).collect::<Vec<_>>()))
    };
    {
        let a = p.r.dd.mtr();
        let mut stack = vec![p.r.dd.read_tree()];
        while let Some(x) = stack.pop() {
            let Some(n) = x else { continue };
            let t = &a[n];
            trace(&format!("bdd tree node flags {} low {} size {} index {}", t.flags, t.low, t.size, t.index));
            stack.push(t.child);
            stack.push(t.younger);
        }
    }
    let (low, index) = bdd_group(&p.r.dd);
    let lv: Vec<i32> = (0..3).map(|i| perm[i]).collect();
    let min = *lv.iter().min().unwrap();
    assert_eq!(index, 0);
    assert_eq!(low, perm[0], "bddFixTree: low = perm[index]");
    assert!(low != min, "expected the stale case: levels {:?}, low {}", lv, low);
    p.run(&[ROp::BddReduceHeap(R::Sift)]);
    trace(&format!("after BDD Sift\n{}", dump_tree(&p)));
}
