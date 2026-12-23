//! AUDITR: deterministic lockstep tests (C vs Rust) for rare paths of the
//! reordering algorithms and the group trees, found by a line-by-line audit
//! of cuddSymmetry/Linear/Group/Window/Exact/Genetic/Anneal/Reorder/Interact
//! and mtrGroup/mtrBasic. Each test targets one suspected divergence.

use difftest::ffi;
use std::os::raw::c_uint;

extern "C" {
    fn Cudd_MakeTreeNode(dd: *mut ffi::DdManager, low: c_uint, size: c_uint, type_: c_uint) -> *mut ffi::MtrNode;
}

/// `Cudd_MakeTreeNode` rejects a group whose last level `low + size - 1`
/// does not fit `MTR_MAXHIGH` (unsigned comparison in C: `size == 0`
/// wraps to `UINT_MAX`), before it creates the tree. The port compared the
/// value as `i32` against `i32::MAX`, which is never true: it created the
/// tree (and, for a huge `low`, a group past `MTR_MAXHIGH`).
#[test]
fn make_tree_node_maxhigh_check() {
    // (low, size): an empty group, and a group starting at level 2^31.
    for &(low, size) in &[(0u32, 0u32), (2, 0), (0x8000_0000, 1), (0x7fff_fffe, 3)] {
        let (c_null, c_tree) = unsafe {
            let dd = ffi::Cudd_Init(4, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
            let g = Cudd_MakeTreeNode(dd, low, size, 0);
            let t = !ffi::Cudd_ReadTree(dd).is_null();
            ffi::Cudd_Quit(dd);
            (g.is_null(), t)
        };
        let mut dd = cudd::DdManager::init(4, 0, 256, 262144, 0).unwrap();
        let g = dd.make_tree_node(low, size, 0);
        let r_tree = dd.read_tree().is_some();
        assert_eq!(
            (g.is_none(), r_tree),
            (c_null, c_tree),
            "Cudd_MakeTreeNode(low={}, size={}): (NULL, tree exists)",
            low,
            size
        );
    }
}

use cudd::{CuddAggregationType as A, CuddReorderingType as R};
use difftest::ops_g2::*;

fn seeds(n: usize, k: u64) -> impl Iterator<Item = u64> {
    let salt = salt();
    (1..=(n * scale()) as u64)
        .map(move |s| (s + 1000 * k).wrapping_mul(2_654_435_761).wrapping_add(salt.wrapping_mul(7919)))
}

const ALL_METHODS: [R; 19] = [
    R::Random,
    R::RandomPivot,
    R::Sift,
    R::SiftConverge,
    R::SymmSift,
    R::SymmSiftConv,
    R::Window2,
    R::Window3,
    R::Window4,
    R::Window2Conv,
    R::Window3Conv,
    R::Window4Conv,
    R::GroupSift,
    R::GroupSiftConv,
    R::Annealing,
    R::Genetic,
    R::Linear,
    R::LinearConverge,
    R::LazySift,
];

/// Parameters outside the ranges of `reorder_g2`: maxGrowth below 1 (every
/// sift stops after the first move that grows), siftMaxVar 0, siftMaxSwap
/// 0, symmetry/arc violation thresholds of 100% and more, recombination
/// thresholds from -100 to +1000 (GROUP_CHECK7 merges on almost every
/// second difference).
#[test]
fn extreme_parameters_all_methods() {
    let mut fails = Vec::new();
    for (k, &m) in ALL_METHODS.iter().enumerate() {
        let mut changes = 0;
        for seed in seeds(8, k as u64) {
            let mut cfg = ReorderConfig::new(seed, m);
            cfg.nvars = 5 + (seed % 8) as u32;
            cfg.rounds = 3;
            let v = (seed / 7) % 8;
            cfg.params.max_growth = Some([0.5, 0.99, 1.0, 10.0, 1.0001, 0.0, 3.0, 1.5][v as usize]);
            cfg.params.sift_max_var = Some([0, 1, 1000, 3][((seed / 3) % 4) as usize]);
            cfg.params.sift_max_swap = Some([0, 3, 1_000_000, 17][((seed / 5) % 4) as usize]);
            cfg.params.groupcheck = Some([A::GroupCheck7, A::GroupCheck5, A::NoCheck][((seed / 11) % 3) as usize]);
            cfg.params.recomb = Some([-100, 0, 100, 1000, 25][((seed / 13) % 5) as usize]);
            cfg.params.symmviolation = Some([100, 0, 1000, 50][((seed / 17) % 4) as usize]);
            cfg.params.arcviolation = Some([100, 0, 1000, 50][((seed / 19) % 4) as usize]);
            if m == R::Genetic {
                cfg.params.population = Some(cfg.nvars as i32 + [0, 1, 5][(seed % 3) as usize]);
                cfg.params.xovers = Some([0, 1, 7][((seed / 3) % 3) as usize]);
            }
            if m == R::LazySift {
                let mut rng = difftest::Rng::new(seed);
                for i in 0..(cfg.nvars as i32 / 2) {
                    cfg.params.lazy.push(LazyAttr { index: 2 * i, pair: 2 * i + 1, group: rng.below(4) as u8 });
                    cfg.params.lazy.push(LazyAttr { index: 2 * i + 1, pair: 2 * i, group: rng.below(4) as u8 });
                }
            }
            cfg.shuffle = seed % 3 == 0;
            match run_reorder(&cfg) {
                Ok(s) => changes += s.order_changes,
                Err(e) => fails.push(format!("{:?} {:?}: {}", m, cfg.params, e)),
            }
        }
        eprintln!("{:?}: {} order changes", m, changes);
    }
    assert!(fails.is_empty(), "{} failures:\n{}", fails.len(), fails.join("\n"));
}

/// Linear sifting with more than 64 variables: the linear transform matrix
/// has two words per row (`wordsPerRow > 1` in cuddInitLinear,
/// cuddXorLinear, Cudd_PrintLinear), and cuddResizeLinear runs when
/// variables are added between reorderings.
#[test]
fn linear_sifting_wide() {
    for seed in seeds(3, 77) {
        for m in [R::Linear, R::LinearConverge] {
            let mut cfg = ReorderConfig::new(seed, m);
            cfg.nvars = 62 + (seed % 5) as u32;
            cfg.extra_vars = 4;
            cfg.rounds = 3;
            cfg.ops_per_round = 120;
            cfg.pool_max = 30;
            if let Err(e) = run_reorder(&cfg) {
                panic!("{:?}: {}", m, e);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Deterministic builders: the same random functions on both sides.
// ---------------------------------------------------------------------------

mod c2 {
    use super::*;
    use std::os::raw::{c_int, c_void};
    extern "C" {
        pub fn Cudd_ReduceHeap(dd: *mut ffi::DdManager, heuristic: c_int, minsize: c_int) -> c_int;
        pub fn Cudd_RegisterTerminationCallback(
            dd: *mut ffi::DdManager,
            cb: Option<unsafe extern "C" fn(*const c_void) -> c_int>,
            arg: *mut c_void,
        );
        pub fn Cudd_AutodynEnable(dd: *mut ffi::DdManager, method: c_int);
        pub fn Cudd_ReorderingStatus(dd: *mut ffi::DdManager, method: *mut c_int) -> c_int;
        pub fn Cudd_SetGroupcheck(dd: *mut ffi::DdManager, gc: c_int);
        pub fn Cudd_bddSetPairIndex(dd: *mut ffi::DdManager, index: c_int, pair: c_int) -> c_int;
        pub fn Cudd_bddSetVarToBeGrouped(dd: *mut ffi::DdManager, index: c_int) -> c_int;
    }
}

/// The op sequence of a random build: (a, b, op, complement a, complement b).
fn script(seed: u64, nvars: usize, nops: usize) -> Vec<(usize, usize, u8, bool, bool)> {
    let mut rng = difftest::Rng::new(seed);
    let mut v = Vec::new();
    for k in 0..nops {
        let n = nvars + k;
        v.push((rng.below(n), rng.below(n), rng.below(3) as u8, rng.below(2) == 1, rng.below(2) == 1));
    }
    v
}

struct CB {
    dd: *mut ffi::DdManager,
    pool: Vec<*mut ffi::DdNode>,
}

impl CB {
    fn new(seed: u64, nvars: usize, nops: usize) -> CB {
        unsafe {
            let dd = ffi::Cudd_Init(nvars as u32, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
            let mut pool: Vec<*mut ffi::DdNode> = (0..nvars)
                .map(|i| {
                    let v = ffi::Cudd_bddIthVar(dd, i as i32);
                    ffi::Cudd_Ref(v);
                    v
                })
                .collect();
            for (a, b, op, ca, cb) in script(seed, nvars, nops) {
                let f = (pool[a] as usize ^ ca as usize) as *mut ffi::DdNode;
                let g = (pool[b] as usize ^ cb as usize) as *mut ffi::DdNode;
                let r = match op {
                    0 => ffi::Cudd_bddAnd(dd, f, g),
                    1 => ffi::Cudd_bddOr(dd, f, g),
                    _ => ffi::Cudd_bddXor(dd, f, g),
                };
                ffi::Cudd_Ref(r);
                pool.push(r);
            }
            CB { dd, pool }
        }
    }
    fn state(&self) -> String {
        unsafe {
            let n = ffi::Cudd_ReadSize(self.dd);
            let perm: Vec<String> = (0..n).map(|i| ffi::Cudd_ReadPerm(self.dd, i).to_string()).collect();
            format!(
                "keys={} nodes={} perm={}",
                ffi::Cudd_ReadKeys(self.dd),
                ffi::Cudd_ReadNodeCount(self.dd),
                perm.join(",")
            )
        }
    }
}

impl Drop for CB {
    fn drop(&mut self) {
        unsafe {
            for &f in &self.pool {
                ffi::Cudd_RecursiveDeref(self.dd, f);
            }
            ffi::Cudd_Quit(self.dd);
        }
    }
}

struct RB {
    dd: cudd::DdManager,
    /// The referenced functions (kept alive; the manager frees them).
    _pool: Vec<cudd::DdNode>,
}

impl RB {
    fn new(seed: u64, nvars: usize, nops: usize) -> RB {
        let mut dd = cudd::DdManager::init(nvars as u32, 0, 256, 262144, 0).unwrap();
        let mut pool: Vec<cudd::DdNode> = (0..nvars)
            .map(|i| {
                let v = dd.bdd_ith_var(i as i32).unwrap();
                dd.ref_(v);
                v
            })
            .collect();
        for (a, b, op, ca, cb) in script(seed, nvars, nops) {
            let f = pool[a].not_cond(ca);
            let g = pool[b].not_cond(cb);
            let r = match op {
                0 => dd.bdd_and(f, g),
                1 => dd.bdd_or(f, g),
                _ => dd.bdd_xor(f, g),
            }
            .unwrap();
            dd.ref_(r);
            pool.push(r);
        }
        RB { dd, _pool: pool }
    }
    fn state(&mut self) -> String {
        let n = self.dd.read_size();
        let perm: Vec<String> = (0..n).map(|i| self.dd.read_perm(i).to_string()).collect();
        format!("keys={} nodes={} perm={}", self.dd.read_keys(), self.dd.read_node_count(), perm.join(","))
    }
}

unsafe extern "C" fn c_term_cb(arg: *const std::os::raw::c_void) -> std::os::raw::c_int {
    let c = &*(arg as *const std::cell::Cell<(u32, u32)>);
    let (calls, at) = c.get();
    c.set((calls + 1, at));
    (calls + 1 >= at) as std::os::raw::c_int
}

/// A termination callback that fires at its k-th call, for every k up to
/// past the number of calls a full reordering makes: the C and Rust
/// reorderings must poll it the same number of times, stop at the same
/// point, and clear autoDyn the same way.
#[test]
fn termination_callback_at_every_poll() {
    use std::cell::Cell;
    use std::rc::Rc;
    let methods = [
        R::Sift,
        R::SiftConverge,
        R::SymmSift,
        R::SymmSiftConv,
        R::GroupSift,
        R::GroupSiftConv,
        R::LazySift,
        R::Random,
        R::Linear,
        R::Window3Conv,
        R::Annealing,
        R::Genetic,
    ];
    let mut checked = 0;
    for &m in &methods {
        for seed in seeds(2, 300 + m as u64) {
            let nvars = 7 + (seed % 4) as usize;
            let nops = 25 + (seed % 20) as usize;
            for at in 1..40u32 {
                let c = CB::new(seed, nvars, nops);
                let mut r = RB::new(seed, nvars, nops);
                assert_eq!(c.state(), r.state());
                let ccount = Box::new(Cell::new((0u32, at)));
                let rcount = Rc::new(Cell::new(0u32));
                let (cret, cstat, cstate) = unsafe {
                    ffi::Cudd_Srandom(c.dd, seed as i32);
                    if m == R::LazySift {
                        for i in 0..(nvars as i32 / 2) {
                            c2::Cudd_bddSetPairIndex(c.dd, 2 * i, 2 * i + 1);
                            c2::Cudd_bddSetPairIndex(c.dd, 2 * i + 1, 2 * i);
                            c2::Cudd_bddSetVarToBeGrouped(c.dd, 2 * i);
                        }
                    }
                    c2::Cudd_SetGroupcheck(c.dd, A::GroupCheck7 as i32);
                    c2::Cudd_AutodynEnable(c.dd, m as i32);
                    c2::Cudd_RegisterTerminationCallback(
                        c.dd,
                        Some(c_term_cb),
                        &*ccount as *const Cell<(u32, u32)> as *mut std::os::raw::c_void,
                    );
                    let ret = c2::Cudd_ReduceHeap(c.dd, m as i32, 0);
                    c2::Cudd_RegisterTerminationCallback(c.dd, None, std::ptr::null_mut());
                    let mut meth = 0;
                    let st = c2::Cudd_ReorderingStatus(c.dd, &mut meth);
                    (ret, st, c.state())
                };
                r.dd.srandom(seed as i32);
                if m == R::LazySift {
                    for i in 0..(nvars as i32 / 2) {
                        r.dd.bdd_set_pair_index(2 * i, 2 * i + 1);
                        r.dd.bdd_set_pair_index(2 * i + 1, 2 * i);
                        r.dd.bdd_set_var_to_be_grouped(2 * i);
                    }
                }
                r.dd.set_groupcheck(A::GroupCheck7);
                r.dd.autodyn_enable(m);
                let rc = rcount.clone();
                r.dd.register_termination_callback(Box::new(move || {
                    rc.set(rc.get() + 1);
                    rc.get() >= at
                }));
                let rret = r.dd.reduce_heap(m, 0);
                r.dd.unregister_termination_callback();
                let rstat = r.dd.reordering_status().0;
                let what = format!("{:?} seed {} nvars {} at {}", m, seed, nvars, at);
                assert_eq!(cret, rret, "{}: return value", what);
                assert_eq!(ccount.get().0, rcount.get(), "{}: number of callback polls", what);
                assert_eq!(cstat, rstat, "{}: autoDyn", what);
                assert_eq!(cstate, r.state(), "{}: order/size", what);
                checked += 1;
                if ccount.get().0 < at {
                    break; // never fired: larger k are the same
                }
            }
        }
    }
    eprintln!("{} termination-callback runs compared", checked);
}

/// A group of two variables whose second variable does not exist yet:
/// `ddFindNodeHiLo` gives a one-level range (lower == upper) and
/// `ddReorderChildren` runs the method on it. Excluded: RANDOM, ANNEALING
/// and GENETIC loop forever on one level in C and Rust alike (they draw
/// two distinct positions); RANDOM_PIVOT swaps a level that does not exist
/// (C undefined behaviour).
#[test]
fn one_level_partial_group() {
    let hang = [R::Random, R::RandomPivot, R::Annealing, R::Genetic];
    // WINDOW{2,3,4}_CONV reach ddWindowConv2(low, low). In the reference
    // build the self-recursion is deleted and the body runs with nwin = 0,
    // returning 1 without a swap, but it first writes `events[0]` into a
    // malloc(0) block (cuddWindow.c:252/258, valgrind: invalid write of
    // size 4), corrupting C's heap: later C calls in this process crashed
    // (SIGSEGV with some CUDD_DIFFTEST_SALT values). C is not run for these
    // methods; the port is checked against the reference control flow
    // (return 1, order and keys unchanged).
    let conv = [R::Window2Conv, R::Window3Conv, R::Window4Conv];
    for m in conv {
        let mut dd = cudd::DdManager::init(4, 0, 256, 262144, 0).unwrap();
        let (x0, x3) = (dd.bdd_ith_var(0).unwrap(), dd.bdd_ith_var(3).unwrap());
        let a = dd.bdd_and(x0, x3).unwrap();
        dd.ref_(a);
        assert!(dd.make_tree_node(3, 2, 0).is_some());
        let before = format!("keys={} perm3={}", dd.read_keys(), dd.read_perm(3));
        let rret = dd.reduce_heap(m, 0);
        let after = format!("keys={} perm3={}", dd.read_keys(), dd.read_perm(3));
        assert_eq!((rret, after), (1, before), "{:?}", m);
    }
    for m in ALL_METHODS.iter().copied().chain([R::Exact]).filter(|m| !hang.contains(m) && !conv.contains(m)) {
        let (cret, cstate) = unsafe {
            let dd = ffi::Cudd_Init(4, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
            let a = ffi::Cudd_bddAnd(dd, ffi::Cudd_bddIthVar(dd, 0), ffi::Cudd_bddIthVar(dd, 3));
            ffi::Cudd_Ref(a);
            let g = Cudd_MakeTreeNode(dd, 3, 2, 0);
            assert!(!g.is_null());
            let ret = c2::Cudd_ReduceHeap(dd, m as i32, 0);
            let s = format!("keys={} perm3={}", ffi::Cudd_ReadKeys(dd), ffi::Cudd_ReadPerm(dd, 3));
            ffi::Cudd_RecursiveDeref(dd, a);
            ffi::Cudd_Quit(dd);
            (ret, s)
        };
        let mut dd = cudd::DdManager::init(4, 0, 256, 262144, 0).unwrap();
        let (x0, x3) = (dd.bdd_ith_var(0).unwrap(), dd.bdd_ith_var(3).unwrap());
        let a = dd.bdd_and(x0, x3).unwrap();
        dd.ref_(a);
        assert!(dd.make_tree_node(3, 2, 0).is_some());
        let rret = dd.reduce_heap(m, 0);
        let rs = format!("keys={} perm3={}", dd.read_keys(), dd.read_perm(3));
        assert_eq!((cret, cstate), (rret, rs), "{:?}", m);
    }
}

/// Automatic reordering (inside cuddUniqueInter) with the extreme
/// parameters, a growth-alternation cycle and the lazy/group options, for
/// every method: every step compares results and all counters.
#[test]
fn autodyn_extreme_parameters() {
    let mut fails = Vec::new();
    let mut total = 0;
    for (k, &m) in ALL_METHODS.iter().enumerate() {
        for seed in seeds(3, 500 + k as u64) {
            let mut params = ReorderParams::default();
            params.max_growth = Some([0.5, 1.0, 10.0][(seed % 3) as usize]);
            params.max_growth_alt = Some([0.0, 2.0, 1.01][((seed / 3) % 3) as usize]);
            params.reord_cycle = Some([1, 2, 3][((seed / 9) % 3) as usize]);
            params.sift_max_var = Some([0, 2, 1000][((seed / 5) % 3) as usize]);
            params.sift_max_swap = Some([1, 40, 1_000_000][((seed / 7) % 3) as usize]);
            params.groupcheck = Some([A::GroupCheck7, A::GroupCheck5, A::NoCheck][((seed / 11) % 3) as usize]);
            params.recomb = Some([-100, 1000, 0][((seed / 13) % 3) as usize]);
            params.symmviolation = Some([100, 0][((seed / 17) % 2) as usize]);
            params.arcviolation = Some([100, 0][((seed / 19) % 2) as usize]);
            let cfg = AutodynConfig {
                seed,
                nvars: 4 + (seed % 5) as u32,
                max_vars: 12,
                steps: 400,
                method: m,
                next_reordering: 20 + (seed % 40) as u32,
                params,
                pool_max: 40,
            };
            match run_autodyn(&cfg) {
                Ok(s) => total += s.reorders,
                Err(e) => fails.push(format!("{:?} seed {}: {}", m, seed, e)),
            }
        }
    }
    eprintln!("autodyn extreme: {} reorderings", total);
    assert!(fails.is_empty(), "{} failures:\n{}", fails.len(), fails.join("\n"));
}

/// Group trees (nested, fixed and free) with bound variables, under the
/// extreme parameters, for every method: ddTreeSiftingAux /
/// ddReorderChildren / ddMergeGroups on each method, bindVar skips in
/// cuddSifting and ddGroupSifting. RANDOM_PIVOT is excluded: C draws the
/// pivot in `[0, upper - lower]` without adding `lower` (reproduced by the
/// port), so on a group that does not start at level 0 it swaps variables
/// out of their groups and C's Mtr_PrintGroupedOrder assertion aborts.
#[test]
fn grouped_bound_extreme_all_methods() {
    let mut fails = Vec::new();
    for (k, &m) in ALL_METHODS.iter().enumerate().filter(|(_, &m)| m != R::RandomPivot) {
        for seed in seeds(5, 700 + k as u64) {
            let mut cfg = ReorderConfig::new(seed, m);
            cfg.nvars = 6 + (seed % 7) as u32;
            cfg.rounds = 3;
            let mut rng = difftest::Rng::new(seed ^ 0x5151);
            let mut low = 0u32;
            while low + 1 < cfg.nvars {
                let size = (2 + rng.below(3) as u32).min(cfg.nvars - low);
                cfg.params.groups.push(Group { low, size, fixed: rng.below(5) == 0 });
                if size >= 3 && rng.below(2) == 0 {
                    cfg.params.groups.push(Group { low: low + 1, size: 2, fixed: rng.below(3) == 0 });
                }
                low += size + rng.below(2) as u32;
            }
            if rng.below(2) == 0 {
                cfg.params.groups.push(Group { low: 0, size: cfg.nvars, fixed: false });
            }
            cfg.params.bind = (0..cfg.nvars as i32).filter(|_| rng.below(4) == 0).collect();
            cfg.params.max_growth = Some([0.5, 1.0, 1.2, 10.0][(seed % 4) as usize]);
            cfg.params.groupcheck = Some([A::GroupCheck7, A::GroupCheck5, A::NoCheck][((seed / 4) % 3) as usize]);
            cfg.params.recomb = Some([-100, 1000, 0][((seed / 12) % 3) as usize]);
            cfg.params.sift_max_swap = Some([2, 1_000_000][((seed / 36) % 2) as usize]);
            if m == R::Genetic {
                cfg.params.population = Some(cfg.nvars as i32 + 3);
            }
            cfg.shuffle = seed % 2 == 0;
            // Linear sifting runs only on free leaf groups of two or more
            // variables: internal tree nodes are reordered with GROUP_SIFT
            // (cuddGroup.c:317-320) and fixed groups not at all. Without such
            // a leaf the linear matrix is never created, and the harness's
            // Cudd_ReadLinear comparison (ops_g2 compare_after_reorder) would
            // trip C's `table->size == table->linearSize` assertion
            // (cuddLinear.c:156; the matrix pointer is NULL). Skip those.
            if matches!(m, R::Linear | R::LinearConverge) {
                let gs = &cfg.params.groups;
                let contains = |a: &Group, b: &Group| {
                    a.low <= b.low && b.low + b.size <= a.low + a.size && (a.low, a.size) != (b.low, b.size)
                };
                let free_leaf = gs.iter().any(|g| !g.fixed && g.size >= 2 && !gs.iter().any(|h| contains(g, h)));
                if !free_leaf {
                    continue;
                }
            }
            if std::env::var("AUDITR_TRACE").is_ok() {
                eprintln!("{:?} seed {} nvars {} {:?}", m, seed, cfg.nvars, cfg.params);
            }
            if let Err(e) = run_reorder(&cfg) {
                fails.push(format!("{:?} {:?}: {}", m, cfg.params, e));
            }
        }
    }
    assert!(fails.is_empty(), "{} failures:\n{}", fails.len(), fails.join("\n"));
}

/// Mutation study round 2, N052 (`ddSiftingUp`, lower bound of the size that
/// can still be reached): a bound that is too small costs extra swaps but
/// never changes the final order, because the best position is found anyway.
/// `Cudd_SetSiftMaxSwap` makes the number of swaps visible: sifting stops
/// between two variables once the budget is used up. Sweeping the budget
/// compares the swap counts of C and the port. A large growth limit leaves
/// the lower bound as the only reason to stop early.
#[test]
fn sift_swap_budget_sweep_matches_c() {
    extern "C" {
        fn Cudd_SetSiftMaxSwap(dd: *mut ffi::DdManager, n: std::os::raw::c_int);
        fn Cudd_SetMaxGrowth(dd: *mut ffi::DdManager, g: f64);
    }
    let mut distinct = std::collections::BTreeSet::new();
    // Functions large enough that the bound stops some sifts.
    let (nvars, nops) = (12, 80);
    for (k, seed) in seeds(3, 52).enumerate() {
        for budget in 0..260 {
            let c = CB::new(seed, nvars, nops);
            // SAFETY: c.dd is a live manager.
            unsafe {
                Cudd_SetMaxGrowth(c.dd, 1000.0);
                Cudd_SetSiftMaxSwap(c.dd, budget);
                assert_eq!(c2::Cudd_ReduceHeap(c.dd, R::Sift as i32, 0), 1);
            }
            let mut r = RB::new(seed, nvars, nops);
            r.dd.set_max_growth(1000.0);
            r.dd.set_sift_max_swap(budget);
            assert_eq!(r.dd.reduce_heap(R::Sift, 0), 1);
            let (cs, rs) = (c.state(), r.state());
            assert_eq!(cs, rs, "seed {} swap budget {}: C vs Rust", seed, budget);
            distinct.insert((k, cs));
        }
    }
    // The budget matters: several different results per function set.
    assert!(distinct.len() >= 9, "only {} distinct results", distinct.len());
}
