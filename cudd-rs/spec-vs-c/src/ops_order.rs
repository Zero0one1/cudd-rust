//! Adapters and checks for `spec::order`: reordering, the order API, groups, automatic
//! reordering and BDD/ZDD realignment.
//!
//! Every check builds its functions, records their models, reorders, and compares; it
//! never expects a particular order (the documentation promises none).

use std::os::raw::{c_int, c_uint};

use spec::order::{self as s, Group, METHODS};
use spec::{AddFn, Family, Tt};

use crate::cimpl::CImpl;
use crate::ffi::*;
use crate::gen::{self, Rng};
use crate::harness::{for_cases, Cfg, Check, Stats};
use crate::hooks::{self, HookEvent, C_HOOKS};
use crate::imp::DdImpl;

/// Hook lists (`Cudd_HookType`, cudd.h).
pub const PRE_GC_HOOK: usize = 0;
/// `CUDD_POST_GC_HOOK`.
pub const POST_GC_HOOK: usize = 1;
/// `CUDD_PRE_REORDERING_HOOK`.
pub const PRE_REORDERING_HOOK: usize = 2;
/// `CUDD_POST_REORDERING_HOOK`.
pub const POST_REORDERING_HOOK: usize = 3;

/// Operations of `spec::order` an implementation provides. Methods are indices into
/// [`spec::order::METHODS`].
pub trait OrderOps: DdImpl {
    /// `Cudd_ReduceHeap`.
    fn reduce_heap(&mut self, method: usize, minsize: i32) -> i32;
    /// `Cudd_ShuffleHeap`.
    fn shuffle_heap(&mut self, perm: &[usize]) -> i32;
    /// `Cudd_zddReduceHeap`.
    fn zdd_reduce_heap(&mut self, method: usize, minsize: i32) -> i32;
    /// `Cudd_zddShuffleHeap`.
    fn zdd_shuffle_heap(&mut self, perm: &[usize]) -> i32;
    /// `Cudd_ReadPerm`.
    fn read_perm(&self, i: i64) -> i64;
    /// `Cudd_ReadInvPerm`.
    fn read_inv_perm(&self, l: i64) -> i64;
    /// `Cudd_ReadPermZdd`.
    fn read_perm_zdd(&self, i: i64) -> i64;
    /// `Cudd_ReadInvPermZdd`.
    fn read_inv_perm_zdd(&self, l: i64) -> i64;
    /// `Cudd_MakeTreeNode` (`MTR_FIXED` if `fixed`, else `MTR_DEFAULT`); `true` if non-NULL.
    fn make_tree_node(&mut self, low: usize, size: usize, fixed: bool) -> bool;
    /// `Cudd_MakeZddTreeNode`.
    fn make_zdd_tree_node(&mut self, low: usize, size: usize, fixed: bool) -> bool;
    /// `Cudd_ReadReorderings`.
    fn read_reorderings(&self) -> u32;
    /// `Cudd_AutodynEnable`.
    fn autodyn_enable(&mut self, method: usize);
    /// `Cudd_AutodynDisable`.
    fn autodyn_disable(&mut self);
    /// `Cudd_ReorderingStatus`.
    fn reordering_status(&self) -> (bool, usize);
    /// `Cudd_AutodynEnableZdd`.
    fn autodyn_enable_zdd(&mut self, method: usize);
    /// `Cudd_AutodynDisableZdd`.
    fn autodyn_disable_zdd(&mut self);
    /// `Cudd_ReorderingStatusZdd`.
    fn reordering_status_zdd(&self) -> (bool, usize);
    /// `Cudd_SetNextReordering`.
    fn set_next_reordering(&mut self, t: u32);
    /// `Cudd_ReadNextReordering`.
    fn read_next_reordering(&self) -> u32;
    /// `Cudd_SetMaxReorderings`.
    fn set_max_reorderings(&mut self, m: u32);
    /// `Cudd_zddVarsFromBddVars` (updates the adapter's ZDD variable count on success).
    fn zdd_vars_from_bdd_vars(&mut self, m: i32) -> i32;
    /// `Cudd_zddRealignEnable`.
    fn zdd_realign_enable(&mut self);
    /// `Cudd_bddRealignEnable`.
    fn bdd_realign_enable(&mut self);
    /// `Cudd_AddHook` with recording hook function `id` (see `hooks`).
    fn add_hook(&mut self, id: usize, where_: usize) -> i32;
    /// `Cudd_RemoveHook`.
    fn remove_hook(&mut self, id: usize, where_: usize) -> i32;
    /// `Cudd_IsInHook`.
    fn is_in_hook(&mut self, id: usize, where_: usize) -> i32;
    /// `Cudd_ReadKeys - Cudd_ReadDead` (live BDD/ADD nodes, constants included).
    fn live_nodes(&self) -> u64;
}

// ---------------------------------------------------------------------------
// C adapter
// ---------------------------------------------------------------------------

extern "C" {
    fn Cudd_ReduceHeap(table: *mut DdManager, heuristic: c_int, minsize: c_int) -> c_int;
    fn Cudd_ShuffleHeap(table: *mut DdManager, permutation: *mut c_int) -> c_int;
    fn Cudd_zddReduceHeap(table: *mut DdManager, heuristic: c_int, minsize: c_int) -> c_int;
    fn Cudd_zddShuffleHeap(table: *mut DdManager, permutation: *mut c_int) -> c_int;
    fn Cudd_MakeTreeNode(dd: *mut DdManager, low: c_uint, size: c_uint, typ: c_uint) -> *mut MtrNode;
    fn Cudd_MakeZddTreeNode(dd: *mut DdManager, low: c_uint, size: c_uint, typ: c_uint) -> *mut MtrNode;
    fn Cudd_AutodynEnable(unique: *mut DdManager, method: c_int);
    fn Cudd_ReorderingStatus(unique: *mut DdManager, method: *mut c_int) -> c_int;
    fn Cudd_AutodynEnableZdd(unique: *mut DdManager, method: c_int);
    fn Cudd_ReorderingStatusZdd(unique: *mut DdManager, method: *mut c_int) -> c_int;
    fn Cudd_SetNextReordering(dd: *mut DdManager, next: c_uint);
    fn Cudd_AddHook(dd: *mut DdManager, f: hooks::DdHfp, where_: c_int) -> c_int;
    fn Cudd_RemoveHook(dd: *mut DdManager, f: hooks::DdHfp, where_: c_int) -> c_int;
    fn Cudd_IsInHook(dd: *mut DdManager, f: hooks::DdHfp, where_: c_int) -> c_int;
}

/// `MTR_FIXED` (mtr.h).
const MTR_FIXED: c_uint = 4;

impl OrderOps for CImpl {
    fn reduce_heap(&mut self, method: usize, minsize: i32) -> i32 {
        // SAFETY: valid manager.
        let r = unsafe { Cudd_ReduceHeap(self.dd, method as c_int, minsize) };
        self.clear_memo();
        r
    }
    fn shuffle_heap(&mut self, perm: &[usize]) -> i32 {
        let mut p: Vec<c_int> = perm.iter().map(|&x| x as c_int).collect();
        // SAFETY: array of at least ReadSize entries.
        let r = unsafe { Cudd_ShuffleHeap(self.dd, p.as_mut_ptr()) };
        self.clear_memo();
        r
    }
    fn zdd_reduce_heap(&mut self, method: usize, minsize: i32) -> i32 {
        // SAFETY: valid manager.
        let r = unsafe { Cudd_zddReduceHeap(self.dd, method as c_int, minsize) };
        self.clear_memo();
        r
    }
    fn zdd_shuffle_heap(&mut self, perm: &[usize]) -> i32 {
        let mut p: Vec<c_int> = perm.iter().map(|&x| x as c_int).collect();
        // SAFETY: array of at least ReadZddSize entries.
        let r = unsafe { Cudd_zddShuffleHeap(self.dd, p.as_mut_ptr()) };
        self.clear_memo();
        r
    }
    fn read_perm(&self, i: i64) -> i64 {
        // SAFETY: any int is accepted.
        unsafe { Cudd_ReadPerm(self.dd, i as c_int) as i64 }
    }
    fn read_inv_perm(&self, l: i64) -> i64 {
        // SAFETY: any int is accepted.
        unsafe { Cudd_ReadInvPerm(self.dd, l as c_int) as i64 }
    }
    fn read_perm_zdd(&self, i: i64) -> i64 {
        // SAFETY: any int is accepted.
        unsafe { Cudd_ReadPermZdd(self.dd, i as c_int) as i64 }
    }
    fn read_inv_perm_zdd(&self, l: i64) -> i64 {
        // SAFETY: any int is accepted.
        unsafe { Cudd_ReadInvPermZdd(self.dd, l as c_int) as i64 }
    }
    fn make_tree_node(&mut self, low: usize, size: usize, fixed: bool) -> bool {
        // SAFETY: valid manager; the tree is owned by the manager.
        !unsafe { Cudd_MakeTreeNode(self.dd, low as c_uint, size as c_uint, if fixed { MTR_FIXED } else { 0 }) }.is_null()
    }
    fn make_zdd_tree_node(&mut self, low: usize, size: usize, fixed: bool) -> bool {
        // SAFETY: as above.
        !unsafe { Cudd_MakeZddTreeNode(self.dd, low as c_uint, size as c_uint, if fixed { MTR_FIXED } else { 0 }) }
            .is_null()
    }
    fn read_reorderings(&self) -> u32 {
        // SAFETY: valid manager.
        unsafe { Cudd_ReadReorderings(self.dd) }
    }
    fn autodyn_enable(&mut self, method: usize) {
        // SAFETY: valid manager.
        unsafe { Cudd_AutodynEnable(self.dd, method as c_int) }
    }
    fn autodyn_disable(&mut self) {
        // SAFETY: valid manager.
        unsafe { Cudd_AutodynDisable(self.dd) }
    }
    fn reordering_status(&self) -> (bool, usize) {
        let mut m: c_int = -1;
        // SAFETY: valid manager and out-pointer.
        let r = unsafe { Cudd_ReorderingStatus(self.dd, &mut m) };
        (r != 0, m as usize)
    }
    fn autodyn_enable_zdd(&mut self, method: usize) {
        // SAFETY: valid manager.
        unsafe { Cudd_AutodynEnableZdd(self.dd, method as c_int) }
    }
    fn autodyn_disable_zdd(&mut self) {
        // SAFETY: valid manager.
        unsafe { Cudd_AutodynDisableZdd(self.dd) }
    }
    fn reordering_status_zdd(&self) -> (bool, usize) {
        let mut m: c_int = -1;
        // SAFETY: valid manager and out-pointer.
        let r = unsafe { Cudd_ReorderingStatusZdd(self.dd, &mut m) };
        (r != 0, m as usize)
    }
    fn set_next_reordering(&mut self, t: u32) {
        // SAFETY: valid manager.
        unsafe { Cudd_SetNextReordering(self.dd, t) }
    }
    fn read_next_reordering(&self) -> u32 {
        // SAFETY: valid manager.
        unsafe { Cudd_ReadNextReordering(self.dd) }
    }
    fn set_max_reorderings(&mut self, m: u32) {
        // SAFETY: valid manager.
        unsafe { Cudd_SetMaxReorderings(self.dd, m) }
    }
    fn zdd_vars_from_bdd_vars(&mut self, m: i32) -> i32 {
        // SAFETY: valid manager.
        let r = unsafe { Cudd_zddVarsFromBddVars(self.dd, m) };
        // SAFETY: valid manager.
        let nz = unsafe { Cudd_ReadZddSize(self.dd) } as usize;
        self.set_nz(nz);
        r
    }
    fn zdd_realign_enable(&mut self) {
        // SAFETY: valid manager.
        unsafe { Cudd_zddRealignEnable(self.dd) }
    }
    fn bdd_realign_enable(&mut self) {
        // SAFETY: valid manager.
        unsafe { Cudd_bddRealignEnable(self.dd) }
    }
    fn add_hook(&mut self, id: usize, where_: usize) -> i32 {
        // SAFETY: valid manager and hook function.
        unsafe { Cudd_AddHook(self.dd, C_HOOKS[id], where_ as c_int) }
    }
    fn remove_hook(&mut self, id: usize, where_: usize) -> i32 {
        // SAFETY: as above.
        unsafe { Cudd_RemoveHook(self.dd, C_HOOKS[id], where_ as c_int) }
    }
    fn is_in_hook(&mut self, id: usize, where_: usize) -> i32 {
        // SAFETY: as above.
        unsafe { Cudd_IsInHook(self.dd, C_HOOKS[id], where_ as c_int) }
    }
    fn live_nodes(&self) -> u64 {
        // SAFETY: valid manager.
        unsafe { Cudd_ReadKeys(self.dd) as u64 - Cudd_ReadDead(self.dd) as u64 }
    }
}

// ---------------------------------------------------------------------------
// Checks
// ---------------------------------------------------------------------------

/// The real BDD/ADD reordering methods (everything but SAME and NONE).
const REAL_METHODS: std::ops::RangeInclusive<usize> = 2..=21;
/// ZDD methods C accepts (the documented ones plus the linear methods).
const ZDD_METHODS: [usize; 8] = [2, 3, 4, 5, 6, 7, 18, 19];

/// The checks of this category.
pub fn checks<I: OrderOps>() -> Vec<Check> {
    vec![
        ("reduce_heap", check_reduce_heap::<I>),
        ("reduce_heap@none", check_reduce_heap_noop::<I>),
        ("reduce_heap@symm_return", check_symm_return::<I>),
        ("reduce_heap@same", check_reduce_heap_same::<I>),
        ("shuffle_heap", check_shuffle_heap::<I>),
        ("read_perm", check_read_perm::<I>),
        ("group_tree", check_group_tree::<I>),
        ("shuffle_heap@groups", check_shuffle_heap_groups::<I>),
        ("zdd_reduce_heap", check_zdd_reduce_heap::<I>),
        ("zdd_shuffle_heap", check_zdd_shuffle_heap::<I>),
        ("zdd_group_tree", check_zdd_group_tree::<I>),
        ("autodyn_status", check_autodyn_status::<I>),
        ("autodyn_threshold", check_autodyn::<I>),
        ("max_reorderings", check_max_reorderings::<I>),
        ("autodyn@small_threshold", check_autodyn_small_threshold::<I>),
        ("zdd_realign", check_zdd_realign::<I>),
        ("bdd_realign", check_bdd_realign::<I>),
    ]
}

/// Cases per variable count for the expensive per-method checks.
fn few(cfg: &Cfg) -> usize {
    cfg.cases / 4 + 1
}

/// A random function with at least one support variable when `n > 0`.
fn rand_tt(r: &mut Rng, n: usize) -> Tt {
    if n == 0 {
        gen::tt(r, n)
    } else {
        gen::tt_nonconst(r, n)
    }
}

/// Builds a few BDDs and one ADD; returns handles and models.
#[allow(clippy::type_complexity)]
fn build_fns<I: DdImpl>(d: &mut I, r: &mut Rng) -> (Vec<I::Bdd>, Vec<Tt>, I::Add, AddFn) {
    let n = d.nvars();
    let k = 1 + r.below(3) as usize;
    let tts: Vec<Tt> = (0..k).map(|_| rand_tt(r, n)).collect();
    let bs: Vec<I::Bdd> = tts.iter().map(|t| d.bdd_from_tt(t)).collect();
    let a = gen::add(r, n);
    let ah = d.add_from_fn(&a);
    (bs, tts, ah, a)
}

fn read_back<I: DdImpl>(d: &I, bs: &[I::Bdd]) -> Vec<Tt> {
    bs.iter().map(|&b| d.bdd_to_tt(b)).collect()
}

fn same_add(a: &AddFn, b: &AddFn) -> bool {
    a.approx_eq(b, 0.0)
}

/// The order read through `Cudd_ReadPerm`/`Cudd_ReadInvPerm` must be consistent.
fn record_perm<I: OrderOps>(d: &I, st: &mut Stats, tag: &str) {
    let order = d.order();
    let n = order.len();
    let ok = s::is_permutation(&order, n)
        && (0..n as i64).all(|i| d.read_perm(i) == s::read_perm(&order, i) && d.read_inv_perm(i) == s::read_inv_perm(&order, i));
    st.record("read_perm", ok, || format!("{tag} order={order:?}"));
}

fn check_reduce_heap<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for m in REAL_METHODS {
        let name = format!("reduce_heap@{}", METHODS[m]);
        let cases = Cfg { cases: few(cfg), ..cfg.clone() };
        for_cases::<I>(&cases, st, &name, 1, cfg.nmax_slow, |_| 0, |d, r, st, tag| {
            let (bs, tts, ah, a) = build_fns(d, r);
            let before_r = d.read_reorderings();
            let ret = d.reduce_heap(m, 0);
            let order = d.order();
            let after = read_back(d, &bs);
            let a2 = d.add_to_fn(ah);
            let ok = s::reduce_heap_ok(ret, d.nvars(), &order, &tts, &after) && same_add(&a, &a2);
            st.record(&name, ok, || format!("{tag} ret={ret} order={order:?} before={tts:?} after={after:?}"));
            let rr = d.read_reorderings();
            st.record("reorderings_count", rr == s::reorderings_after(before_r, true), || {
                format!("{tag} {name}: reorderings {before_r} -> {rr}")
            });
            record_perm(d, st, tag);
        });
    }
}

/// `CUDD_REORDER_NONE` and `minsize` above the live node count: no reordering, not counted.
fn check_reduce_heap_noop<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "reduce_heap@none", 1, cfg.nmax, |_| 0, |d, r, st, tag| {
        let (bs, tts, _, _) = build_fns(d, r);
        let o0 = d.order();
        let rr0 = d.read_reorderings();
        let use_minsize = r.chance(0.5);
        let (name, ret) = if use_minsize {
            let live = d.live_nodes() as i32;
            let m = 2 + r.below(REAL_METHODS.count() as u64) as usize;
            ("reduce_heap@minsize", d.reduce_heap(m, live + 1 + r.below(100) as i32))
        } else {
            ("reduce_heap@none", d.reduce_heap(1, 0))
        };
        let o1 = d.order();
        let after = read_back(d, &bs);
        let rr1 = d.read_reorderings();
        let ok = ret == 1 && o0 == o1 && after == tts;
        st.record(name, ok, || format!("{tag} ret={ret} {o0:?} -> {o1:?}"));
        st.record("reorderings_count", rr1 == s::reorderings_after(rr0, false), || {
            format!("{tag} {name}: reorderings {rr0} -> {rr1}")
        });
    });
}

/// A random totally symmetric function of `n` variables with full support.
fn symmetric_tt(r: &mut Rng, n: usize) -> Tt {
    loop {
        let bits: Vec<bool> = (0..=n).map(|_| r.chance(0.5)).collect();
        let t = Tt::from_fn(n, |m| bits[m.count_ones() as usize]);
        if s::totally_symmetric_full_support(&t) {
            return t;
        }
    }
}

/// A random family of `nz` elements that only depends on set sizes, with full support.
fn symmetric_family(r: &mut Rng, nz: usize) -> Family {
    let t = symmetric_tt(r, nz);
    Family::from_tt(&t)
}

fn check_symm_return<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "reduce_heap@symm_return", 2, cfg.nmax_slow, |_| 0, |_, r, st, tag| {
        let n = 2 + r.below(5) as usize;
        let conv = r.chance(0.5);
        let m = if conv { 7 } else { 6 };
        // BDD
        let mut d = I::new(n, 0);
        let t = symmetric_tt(r, n);
        let b = d.bdd_from_tt(&t);
        let ret = d.reduce_heap(m, 0);
        let ok = ret == s::reduce_heap_symm_return(n) && d.bdd_to_tt(b) == t;
        st.record("reduce_heap@symm_return", ok, || {
            format!("{tag} {} n={n} f={t:?}: returned {ret}, doc: {}", METHODS[m], s::reduce_heap_symm_return(n))
        });
        // ZDD
        let mut z = I::new(0, n);
        let fam = symmetric_family(r, n);
        let h = z.zdd_from_family(&fam);
        let ret = z.zdd_reduce_heap(m, 0);
        let ok = ret == s::reduce_heap_symm_return(n) && z.zdd_to_family(h) == fam;
        st.record("zdd_reduce_heap@symm_return", ok, || {
            format!("{tag} {} nz={n}: returned {ret}, doc: {}", METHODS[m], s::reduce_heap_symm_return(n))
        });
    });
}

/// `CUDD_REORDER_SAME` uses the method selected for automatic reordering: the
/// pre-reordering hook receives that method.
fn check_reduce_heap_same<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "reduce_heap@same", 2, cfg.nmax_slow, |_| 0, |_, r, st, tag| {
        let n = 2 + r.below(4) as usize;
        let zdd = r.chance(0.5);
        let mut d = I::new(if zdd { 0 } else { n }, if zdd { n } else { 0 });
        let m = if zdd { ZDD_METHODS[r.below(6) as usize] } else { 2 + r.below(20) as usize };
        if zdd {
            d.autodyn_enable_zdd(m);
            d.autodyn_disable_zdd();
            let fam = gen::family(r, n);
            d.zdd_from_family(&fam);
        } else {
            d.autodyn_enable(m);
            d.autodyn_disable();
            let t = rand_tt(r, n);
            d.bdd_from_tt(&t);
        }
        d.add_hook(0, PRE_REORDERING_HOOK);
        hooks::take_events();
        let ret = if zdd { d.zdd_reduce_heap(0, 0) } else { d.reduce_heap(0, 0) };
        let ev = hooks::take_events();
        let kind = if zdd { "ZDD" } else { "BDD" };
        let ok = ret >= 1 && ev.len() == 1 && ev[0].data == m && ev[0].kind == kind;
        let name = if zdd { "zdd_reduce_heap@same" } else { "reduce_heap@same" };
        st.record(name, ok, || format!("{tag} method {}: ret={ret} hook calls {ev:?}", METHODS[m]));
    });
}

fn check_shuffle_heap<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "shuffle_heap", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let (bs, tts, ah, a) = build_fns(d, r);
        let perm = r.perm(n);
        let rr0 = d.read_reorderings();
        let ret = d.shuffle_heap(&perm);
        let order = d.order();
        let after = read_back(d, &bs);
        let ok = ret == 1 && order == s::shuffle_heap(&perm) && after == tts && same_add(&a, &d.add_to_fn(ah));
        st.record("shuffle_heap", ok, || format!("{tag} perm={perm:?} ret={ret} order={order:?}"));
        let rr1 = d.read_reorderings();
        st.record("reorderings_count", rr1 == rr0, || format!("{tag} shuffle: reorderings {rr0} -> {rr1}"));
        record_perm(d, st, tag);
    });
}

fn check_read_perm<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "read_perm", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let n = d.nvars();
        let perm = r.perm(n);
        d.shuffle_heap(&perm);
        let zperm = r.perm(d.nzvars());
        d.zdd_shuffle_heap(&zperm);
        let (o, zo) = (d.order(), d.zdd_order());
        let probes = [-1i64, -(1 + r.below(5) as i64), n as i64, n as i64 + 1 + r.below(5) as i64, s::CONST_INDEX];
        for &i in probes.iter().chain((0..n as i64).collect::<Vec<_>>().iter()) {
            let (gp, gi) = (d.read_perm(i), d.read_inv_perm(i));
            let ok = gp == s::read_perm(&o, i) && gi == s::read_inv_perm(&o, i);
            st.record("read_perm", ok, || format!("{tag} order={o:?} i={i}: perm {gp} inv {gi}"));
            let (gp, gi) = (d.read_perm_zdd(i), d.read_inv_perm_zdd(i));
            let ok = gp == s::read_perm(&zo, i) && gi == s::read_inv_perm(&zo, i);
            st.record("read_perm_zdd", ok, || format!("{tag} zorder={zo:?} i={i}: perm {gp} inv {gi}"));
        }
    });
}

/// A random laminar family of level intervals `[lo, hi)` of `0..n`, each with a fixed flag.
fn laminar(r: &mut Rng, lo: usize, hi: usize, depth: usize, out: &mut Vec<(usize, usize, bool)>) {
    if hi - lo < 2 || depth > 3 {
        return;
    }
    let mut a = lo;
    while a < hi {
        let len = 1 + r.below((hi - a) as u64) as usize;
        let b = a + len;
        if len >= 1 && r.chance(0.6) && !(a == lo && b == hi && depth > 0) {
            out.push((a, b, r.chance(0.5)));
            laminar(r, a, b, depth + 1, out);
        }
        a = b;
    }
}

/// Creates a random group tree; returns the groups as created.
fn make_groups<I: OrderOps>(d: &mut I, r: &mut Rng, zdd: bool) -> Vec<Group> {
    let order = if zdd { d.zdd_order() } else { d.order() };
    let n = order.len();
    let mut iv = Vec::new();
    laminar(r, 0, n, 0, &mut iv);
    // random creation order
    let p = r.perm(iv.len());
    let mut groups = Vec::new();
    for k in p {
        let (a, b, fixed) = iv[k];
        let ok = if zdd { d.make_zdd_tree_node(order[a], b - a, fixed) } else { d.make_tree_node(order[a], b - a, fixed) };
        if ok {
            groups.push(Group::at_creation(&order, order[a], b - a, fixed));
        }
    }
    groups
}

fn check_group_tree<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for m in REAL_METHODS {
        let name = format!("group_tree@{}", METHODS[m]);
        let cases = Cfg { cases: few(cfg), ..cfg.clone() };
        for_cases::<I>(&cases, st, &name, 2, cfg.nmax_slow, |_| 0, |_, r, st, tag| {
            let n = 2 + r.below(5) as usize;
            let mut d = I::new(n, 0);
            let perm = r.perm(n);
            d.shuffle_heap(&perm);
            let groups = make_groups(&mut d, r, false);
            let (bs, tts, _, _) = build_fns(&mut d, r);
            let o0 = d.order();
            let ret = d.reduce_heap(m, 0);
            let o1 = d.order();
            let after = read_back(&d, &bs);
            let ok = ret >= 1 && s::groups_respected(&groups, &o0, &o1) && after == tts;
            st.record(&name, ok, || format!("{tag} groups={groups:?} order {o0:?} -> {o1:?} ret={ret}"));
            let inv = d.check_invariants();
            st.record(&name, inv.is_ok(), || format!("{tag} invariants: {inv:?}"));
        });
    }
}

fn check_shuffle_heap_groups<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "shuffle_heap@groups", 2, cfg.nmax_slow, |_| 0, |_, r, st, tag| {
        let n = 2 + r.below(5) as usize;
        let mut d = I::new(n, 0);
        let groups = make_groups(&mut d, r, false);
        let (bs, tts, _, _) = build_fns(&mut d, r);
        let o0 = d.order();
        // half of the time a permutation that keeps the groups (from a reordering)
        let perm = if r.chance(0.5) {
            let mut e = I::new(n, 0);
            for g in &groups {
                e.make_tree_node(g.vars[0], g.vars.len(), g.fixed);
            }
            let t = rand_tt(r, n);
            e.bdd_from_tt(&t);
            e.reduce_heap(2 + r.below(5) as usize * 2, 0);
            e.order()
        } else {
            r.perm(n)
        };
        let ret = d.shuffle_heap(&perm);
        let o1 = d.order();
        let after = read_back(&d, &bs);
        let ok = s::shuffle_heap_with_groups_ok(ret, &groups, &o0, &perm, &o1) && after == tts;
        st.record("shuffle_heap@groups", ok, || format!("{tag} groups={groups:?} perm={perm:?} ret={ret} order {o0:?} -> {o1:?}"));
    });
}

fn build_families<I: DdImpl>(d: &mut I, r: &mut Rng) -> (Vec<I::Zdd>, Vec<Family>) {
    let nz = d.nzvars();
    let k = 1 + r.below(3) as usize;
    let fams: Vec<Family> = (0..k).map(|_| gen::family(r, nz)).collect();
    let hs = fams.iter().map(|f| d.zdd_from_family(f)).collect();
    (hs, fams)
}

fn check_zdd_reduce_heap<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for m in 2..=21usize {
        let supported = ZDD_METHODS.contains(&m);
        let name = if supported { format!("zdd_reduce_heap@{}", METHODS[m]) } else { "zdd_reduce_heap@unsupported".to_string() };
        let cases = Cfg { cases: few(cfg), ..cfg.clone() };
        for_cases::<I>(&cases, st, &name, 1, cfg.nmax_slow, |n| n, |d, r, st, tag| {
            let (hs, fams) = build_families(d, r);
            let z0 = d.zdd_order();
            let ret = d.zdd_reduce_heap(m, 0);
            let z1 = d.zdd_order();
            let after: Vec<Family> = hs.iter().map(|&h| d.zdd_to_family(h)).collect();
            let ok = if supported {
                s::reduce_heap_ok(ret, d.nzvars(), &z1, &fams, &after)
            } else {
                // O-9: an unavailable method fails (0) without changing anything, or works
                (ret == 0 && z0 == z1 && after == fams) || s::reduce_heap_ok(ret, d.nzvars(), &z1, &fams, &after)
            };
            st.record(&name, ok, || {
                let lost: Vec<String> = fams.iter().zip(&after).filter(|(a, b)| a != b).map(|(a, b)| format!("{a:?} became {b:?}")).collect();
                format!("{tag} {} ret={ret} zorder {z0:?} -> {z1:?} changed families: {lost:?}", METHODS[m])
            });
        });
    }
}

fn check_zdd_shuffle_heap<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_shuffle_heap", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let (hs, fams) = build_families(d, r);
        let perm = r.perm(d.nzvars());
        let ret = d.zdd_shuffle_heap(&perm);
        let z1 = d.zdd_order();
        let after: Vec<Family> = hs.iter().map(|&h| d.zdd_to_family(h)).collect();
        let ok = ret == 1 && z1 == perm && after == fams;
        st.record("zdd_shuffle_heap", ok, || format!("{tag} perm={perm:?} ret={ret} zorder={z1:?}"));
    });
}

fn check_zdd_group_tree<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for m in ZDD_METHODS.into_iter().filter(|&m| m != 7) {
        zdd_group_tree_method::<I>(cfg, st, m);
    }
}

/// `Cudd_zddReduceHeap(CUDD_REORDER_SYMM_SIFT_CONV)` under a ZDD group tree: in C (and in
/// the faithful port) some cases never terminate and allocate without bound, so this runs
/// in a child process with a memory limit (`tests/order.rs`).
fn check_zdd_group_tree_symm_conv<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    zdd_group_tree_method::<I>(cfg, st, 7);
}

/// Checks that crash or exhaust memory (run in a child process); not part of [`checks`].
pub fn crashing_checks<I: OrderOps>() -> Vec<Check> {
    vec![("zdd_group_tree@symm_sift_conv", check_zdd_group_tree_symm_conv::<I>)]
}

fn zdd_group_tree_method<I: OrderOps>(cfg: &Cfg, st: &mut Stats, m: usize) {
    {
        let name = format!("zdd_group_tree@{}", METHODS[m]);
        let cases = Cfg { cases: few(cfg), ..cfg.clone() };
        for_cases::<I>(&cases, st, &name, 2, cfg.nmax_slow, |_| 0, |_, r, st, tag| {
            let nz = 2 + r.below(5) as usize;
            let mut d = I::new(0, nz);
            let perm = r.perm(nz);
            d.zdd_shuffle_heap(&perm);
            let groups = make_groups(&mut d, r, true);
            let (hs, fams) = build_families(&mut d, r);
            let z0 = d.zdd_order();
            let ret = d.zdd_reduce_heap(m, 0);
            let z1 = d.zdd_order();
            let after: Vec<Family> = hs.iter().map(|&h| d.zdd_to_family(h)).collect();
            let ok = ret >= 1 && s::groups_respected(&groups, &z0, &z1) && after == fams;
            st.record(&name, ok, || format!("{tag} groups={groups:?} zorder {z0:?} -> {z1:?} ret={ret} families preserved: {}", after == fams));
        });
    }
}

fn check_autodyn_status<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "autodyn_status", 0, 0, |_| 0, |_, r, st, tag| {
        for zdd in [false, true] {
            let mut d = I::new(2, 2);
            let init = if zdd { d.reordering_status_zdd() } else { d.reordering_status() };
            let mut calls = Vec::new();
            let mut ok = !init.0;
            for _ in 0..1 + r.below(6) {
                let c = if r.chance(0.7) { Some(if zdd { *r.pick(&[0, 2, 3, 4, 5, 6, 7]) } else { r.below(22) as usize }) } else { None };
                match (c, zdd) {
                    (Some(m), false) => d.autodyn_enable(m),
                    (Some(m), true) => d.autodyn_enable_zdd(m),
                    (None, false) => d.autodyn_disable(),
                    (None, true) => d.autodyn_disable_zdd(),
                }
                calls.push(c);
                let got = if zdd { d.reordering_status_zdd() } else { d.reordering_status() };
                let want = s::reordering_status(init.1, &calls);
                ok &= got == want;
            }
            let name = if zdd { "autodyn_status_zdd" } else { "autodyn_status" };
            st.record(name, ok, || format!("{tag} initial={init:?} calls={calls:?}"));
        }
    });
}

/// Automatic reordering: triggered when the live node count reaches the threshold (as
/// seen by a pre-reordering hook), functions preserved; never when disabled.
fn check_autodyn<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "autodyn_threshold", 6, 8, |_| 0, |_, r, st, tag| {
        let n = 6 + r.below(3) as usize;
        let enabled = r.chance(0.75);
        let mut d = I::new(n, 0);
        let m = *r.pick(&[4usize, 5, 6, 8, 14, 18, 20]);
        if enabled {
            d.autodyn_enable(m);
        } else {
            d.autodyn_enable(m);
            d.autodyn_disable();
        }
        d.add_hook(0, PRE_REORDERING_HOOK);
        hooks::take_events();
        let live0 = d.live_nodes();
        let thr = live0 as u32 + 10 + r.below(150) as u32;
        d.set_next_reordering(thr);
        let rr0 = d.read_reorderings();
        let mut bs = Vec::new();
        let mut tts = Vec::new();
        for _ in 0..6 {
            let a = rand_tt(r, n);
            let b = rand_tt(r, n);
            let (ha, hb) = (d.bdd_from_tt(&a), d.bdd_from_tt(&b));
            let zero = d.bdd_zero();
            if let Some(h) = d.bdd_ite(ha, hb, zero) {
                bs.push(h);
                tts.push(a.and(&b));
            }
            bs.extend([ha, hb]);
            tts.extend([a, b]);
        }
        let ev = hooks::take_events();
        let rr = d.read_reorderings() - rr0;
        let after = read_back(&d, &bs);
        let live_end = d.live_nodes();
        let name = if enabled { "autodyn_threshold" } else { "autodyn_disabled" };
        let ok = if enabled {
            ev.len() as u32 == rr
                && ev.iter().all(|e: &HookEvent| e.kind == "BDD" && s::autodyn_trigger_ok(e.live, e.threshold))
                && (rr > 0 || live_end <= thr as u64)
                && after == tts
        } else {
            ev.is_empty() && rr == 0 && after == tts
        };
        st.record(name, ok, || {
            format!("{tag} n={n} {} thr={thr} live0={live0} live_end={live_end} reorderings={rr} events={:?}", METHODS[m], ev.iter().map(|e| (e.live, e.threshold)).collect::<Vec<_>>())
        });
    });
}

fn check_max_reorderings<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "max_reorderings", 6, 8, |_| 0, |_, r, st, tag| {
        let n = 6 + r.below(3) as usize;
        let zdd = r.chance(0.5);
        let max = r.below(3) as u32;
        let mut d = if zdd { I::new(0, n) } else { I::new(n, 0) };
        if zdd {
            d.autodyn_enable_zdd(4);
        } else {
            d.autodyn_enable(4);
        }
        d.set_max_reorderings(max);
        let rr0 = d.read_reorderings();
        for _ in 0..8 {
            // at least 11: below 10 live nodes automatic reordering makes operations fail
            // (`autodyn@small_threshold`)
            let live = if zdd { 0 } else { d.live_nodes() as u32 };
            d.set_next_reordering(live.max(10) + 1);
            if zdd {
                let f = gen::family(r, n);
                d.zdd_from_family(&f);
            } else {
                let t = rand_tt(r, n);
                d.bdd_from_tt(&t);
            }
        }
        let rr = d.read_reorderings() - rr0;
        let name = if zdd { "max_reorderings_zdd" } else { "max_reorderings" };
        st.record(name, s::max_reorderings_ok(rr, max), || format!("{tag} max={max}: {rr} automatic reorderings"));
    });
}

/// Automatic reordering with a threshold at or below the live node count while fewer than
/// 10 nodes are live: the next node-creating operation must still succeed (`O-8`; G-3: a
/// NULL result needs a documented reason).
fn check_autodyn_small_threshold<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "autodyn@small_threshold", 0, 0, |_| 0, |_, r, st, tag| {
        let n = 2 + r.below(3) as usize;
        let zdd = r.chance(0.5);
        let mut d = I::new(n, n);
        let m = *r.pick(&[4usize, 5, 6]);
        if zdd {
            d.autodyn_enable_zdd(m);
        } else {
            d.autodyn_enable(m);
        }
        let live = d.live_nodes() as u32;
        let thr = 1 + r.below(live as u64) as u32;
        d.set_next_reordering(thr);
        let (i, j) = (r.below(n as u64) as usize, r.below(n as u64) as usize);
        let ok = if zdd {
            let base = d.zdd_base();
            let z = d.zdd_change(base, i);
            z.map(|z| d.zdd_to_family(z)) == Some(Family::from_sets(n, [1u32 << i]))
        } else {
            let (x, y, zero) = (d.bdd_ith_var(i), d.bdd_ith_var(j), d.bdd_zero());
            let f = d.bdd_ite(x, y, zero);
            f.map(|f| d.bdd_to_tt(f)) == Some(Tt::var(n, i).and(&Tt::var(n, j)))
        };
        st.record("autodyn@small_threshold", ok, || {
            format!("{tag} n={n} {} autodyn {} threshold={thr} live={live}: {} returned NULL or a wrong result", if zdd { "ZDD" } else { "BDD" }, METHODS[m], if zdd { format!("zddChange(1, {i})") } else { format!("bddAnd(x{i}, x{j})") })
        });
    });
}

/// BDD reordering with ZDD realignment: ZDD blocks follow the BDD order.
fn check_zdd_realign<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_realign", 1, 4, |_| 0, |_, r, st, tag| {
        let n = 1 + r.below(4) as usize;
        let m = 1 + r.below((12 / n).min(3) as u64) as usize;
        let mut d = I::new(n, 0);
        let ret0 = d.zdd_vars_from_bdd_vars(m as i32);
        let (hs, fams) = build_families(&mut d, r);
        let (bs, tts, _, _) = build_fns(&mut d, r);
        d.zdd_realign_enable();
        let shuffle = r.chance(0.3);
        let (name, ret) = if shuffle {
            ("zdd_realign@shuffle_heap", d.shuffle_heap(&r.perm(n)))
        } else {
            ("zdd_realign", d.reduce_heap(*r.pick(&[2usize, 4, 5, 8, 9, 14, 16]), 0))
        };
        let (o, zo) = (d.order(), d.zdd_order());
        let fa: Vec<Family> = hs.iter().map(|&h| d.zdd_to_family(h)).collect();
        let ok = ret0 == 1 && ret >= 1 && s::orders_aligned(&o, &zo, m) && fa == fams && read_back(&d, &bs) == tts;
        st.record(name, ok, || format!("{tag} n={n} M={m} ret={ret} order={o:?} zorder={zo:?}"));
        // ZDD variables not a multiple of the BDD variables: Cudd_ReduceHeap returns 0
        if n >= 2 && n * m < 12 {
            let mut e = I::new(n, n * m + 1);
            let t = rand_tt(r, n);
            e.bdd_from_tt(&t);
            e.zdd_realign_enable();
            let ret = e.reduce_heap(4, 0);
            st.record("zdd_realign@not_multiple", ret == 0, || format!("{tag} n={n} nz={}: ReduceHeap returned {ret}", n * m + 1));
        }
    });
}

/// ZDD reordering with BDD realignment: the BDD order follows the ZDD blocks.
fn check_bdd_realign<I: OrderOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_realign", 1, 4, |_| 0, |_, r, st, tag| {
        let n = 1 + r.below(4) as usize;
        let m = 1 + r.below((12 / n).min(3) as u64) as usize;
        let mut d = I::new(n, 0);
        let ret0 = d.zdd_vars_from_bdd_vars(m as i32);
        let (hs, fams) = build_families(&mut d, r);
        let (bs, tts, _, _) = build_fns(&mut d, r);
        d.bdd_realign_enable();
        let ret = d.zdd_reduce_heap(*r.pick(&[2usize, 4, 5, 6]), 0);
        let (o, zo) = (d.order(), d.zdd_order());
        let fa: Vec<Family> = hs.iter().map(|&h| d.zdd_to_family(h)).collect();
        let ok = ret0 == 1 && ret >= 1 && s::orders_aligned(&o, &zo, m) && fa == fams && read_back(&d, &bs) == tts;
        st.record("bdd_realign", ok, || format!("{tag} n={n} M={m} ret={ret} order={o:?} zorder={zo:?}"));
        if n >= 2 && n * m < 12 {
            let mut e = I::new(n, n * m + 1);
            let f = gen::family(r, n * m + 1);
            e.zdd_from_family(&f);
            e.bdd_realign_enable();
            let ret = e.zdd_reduce_heap(4, 0);
            st.record("bdd_realign@not_multiple", ret == 0, || format!("{tag} n={n} nz={}: zddReduceHeap returned {ret}", n * m + 1));
        }
    });
}
