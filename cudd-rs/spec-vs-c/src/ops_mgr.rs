//! Adapters and checks for `spec::mgr`: error codes, node/memory/time limits, termination
//! callbacks, hooks, manager parameters and per-variable flags.

use std::cell::Cell;
use std::os::raw::{c_int, c_uint, c_ulong, c_void};

use spec::mgr::{self as s, error, HookList, Param, VarFlags, PARAMS};
use spec::Tt;

use crate::cimpl::{CImpl, CNode};
use crate::ffi::*;
use crate::gen::Rng;
use crate::harness::{for_cases, Cfg, Check, Stats};
use crate::hooks::{self, NHOOKS};
use crate::imp::DdImpl;
use crate::ops_order::{OrderOps, POST_GC_HOOK, POST_REORDERING_HOOK, PRE_GC_HOOK, PRE_REORDERING_HOOK};

/// A per-variable flag operation (`Cudd_bddBindVar`, `Cudd_bddSetPiVar`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlagOp {
    /// `Cudd_bddBindVar`.
    Bind,
    /// `Cudd_bddUnbindVar`.
    Unbind,
    /// `Cudd_bddSetPiVar`.
    SetPi,
    /// `Cudd_bddSetPsVar`.
    SetPs,
    /// `Cudd_bddSetNsVar`.
    SetNs,
    /// `Cudd_bddSetPairIndex`.
    SetPair(i32),
    /// `Cudd_bddSetVarToBeGrouped`.
    SetGrouped,
    /// `Cudd_bddSetVarHardGroup`.
    SetHard,
    /// `Cudd_bddResetVarToBeGrouped`.
    ResetGrouped,
    /// `Cudd_bddSetVarToBeUngrouped`.
    SetUngrouped,
}

/// Answers of the flag predicates for one index: `[VarIsBound, IsPiVar, IsPsVar, IsNsVar,
/// ReadPairIndex, IsVarToBeGrouped, IsVarHardGroup, IsVarToBeUngrouped]`.
pub type FlagAnswers = [i32; 8];

thread_local! {
    static TERMINATE: Cell<bool> = const { Cell::new(false) };
    static TERM_CALLS: Cell<u64> = const { Cell::new(0) };
}

/// Sets what the termination callbacks of both adapters answer.
pub fn set_terminate(b: bool) {
    TERMINATE.with(|t| t.set(b));
}

/// Number of termination-callback calls so far (reset by reading).
pub fn take_term_calls() -> u64 {
    TERM_CALLS.with(|c| c.replace(0))
}

fn term_answer() -> bool {
    TERM_CALLS.with(|c| c.set(c.get() + 1));
    TERMINATE.with(|t| t.get())
}

/// Operations of `spec::mgr` an implementation provides.
pub trait MgrOps: OrderOps {
    /// `Cudd_ReadErrorCode`.
    fn read_error_code(&self) -> i32;
    /// `Cudd_ClearErrorCode`.
    fn clear_error_code(&mut self);
    /// `Cudd_bddAndLimit`.
    fn bdd_and_limit(&mut self, f: Self::Bdd, g: Self::Bdd, limit: u32) -> Option<Self::Bdd>;
    /// `Cudd_ReadMemoryInUse`.
    fn read_memory_in_use(&self) -> usize;
    /// Registers (`Some`) or unregisters the recording termination callback (answers
    /// [`set_terminate`]).
    fn termination_callback(&mut self, on: bool);
    /// `Cudd_ResetStartTime`.
    fn reset_start_time(&mut self);
    /// `Cudd_TimeLimited`.
    fn time_limited(&self) -> bool;
    /// `Cudd_IncreaseTimeLimit`.
    fn increase_time_limit(&mut self, inc: u64);
    /// `Cudd_UnsetTimeLimit`.
    fn unset_time_limit(&mut self);
    /// Forces a garbage collection (`cuddGarbageCollect(dd, 1)`); returns the nodes freed.
    fn garbage_collect(&mut self) -> i32;
    /// The setter of `p`, with its return value where it has one.
    fn set_param(&mut self, p: Param, v: f64) -> Option<f64>;
    /// The getter of `p`.
    fn read_param(&self, p: Param) -> f64;
    /// `Cudd_SetBackground` with the constant `v`.
    fn set_background(&mut self, v: f64);
    /// `Cudd_ReadBackground`, referenced.
    fn read_background(&mut self) -> Self::Add;
    /// A flag setter; its return value.
    fn flag_op(&mut self, op: FlagOp, index: i32) -> i32;
    /// The flag predicates of `index`.
    fn flags(&self, index: i32) -> FlagAnswers;
}

// ---------------------------------------------------------------------------
// C adapter
// ---------------------------------------------------------------------------

type DdThfp = unsafe extern "C" fn(*const c_void) -> c_int;

extern "C" {
    fn Cudd_RegisterTerminationCallback(dd: *mut DdManager, cb: DdThfp, arg: *mut c_void);
    fn Cudd_UnregisterTerminationCallback(dd: *mut DdManager);
    fn Cudd_bddReadPairIndex(dd: *mut DdManager, index: c_int) -> c_int;
    fn cuddGarbageCollect(dd: *mut DdManager, clear_cache: c_int) -> c_int;
    fn Cudd_SetNextReordering(dd: *mut DdManager, next: c_uint);
}

unsafe extern "C" fn c_term(_: *const c_void) -> c_int {
    term_answer() as c_int
}

impl MgrOps for CImpl {
    fn read_error_code(&self) -> i32 {
        self.error_code()
    }
    fn clear_error_code(&mut self) {
        self.clear_error();
    }
    fn bdd_and_limit(&mut self, f: CNode, g: CNode, limit: u32) -> Option<CNode> {
        // SAFETY: live nodes of this manager.
        let p = unsafe { Cudd_bddAndLimit(self.dd, f.0, g.0, limit) };
        self.keep(p)
    }
    fn read_memory_in_use(&self) -> usize {
        // SAFETY: valid manager.
        unsafe { Cudd_ReadMemoryInUse(self.dd) }
    }
    fn termination_callback(&mut self, on: bool) {
        // SAFETY: valid manager; the callback ignores its argument.
        unsafe {
            if on {
                Cudd_RegisterTerminationCallback(self.dd, c_term, std::ptr::null_mut())
            } else {
                Cudd_UnregisterTerminationCallback(self.dd)
            }
        }
    }
    fn reset_start_time(&mut self) {
        // SAFETY: valid manager.
        unsafe { Cudd_ResetStartTime(self.dd) }
    }
    fn time_limited(&self) -> bool {
        // SAFETY: valid manager.
        unsafe { Cudd_TimeLimited(self.dd) != 0 }
    }
    fn increase_time_limit(&mut self, inc: u64) {
        // SAFETY: valid manager.
        unsafe { Cudd_IncreaseTimeLimit(self.dd, inc as c_ulong) }
    }
    fn unset_time_limit(&mut self) {
        // SAFETY: valid manager.
        unsafe { Cudd_UnsetTimeLimit(self.dd) }
    }
    fn garbage_collect(&mut self) -> i32 {
        // SAFETY: valid manager; referenced nodes survive a collection.
        let r = unsafe { cuddGarbageCollect(self.dd, 1) };
        self.clear_memo();
        r
    }
    fn set_param(&mut self, p: Param, v: f64) -> Option<f64> {
        let dd = self.dd;
        // SAFETY: valid manager; values within the parameter's type.
        unsafe {
            match p {
                Param::MinHit => Cudd_SetMinHit(dd, v as c_uint),
                Param::LooseUpTo => Cudd_SetLooseUpTo(dd, v as c_uint),
                Param::MaxCacheHard => Cudd_SetMaxCacheHard(dd, v as c_uint),
                Param::SiftMaxVar => Cudd_SetSiftMaxVar(dd, v as c_int),
                Param::SiftMaxSwap => Cudd_SetSiftMaxSwap(dd, v as c_int),
                Param::MaxGrowth => Cudd_SetMaxGrowth(dd, v),
                Param::MaxGrowthAlternate => Cudd_SetMaxGrowthAlternate(dd, v),
                Param::ReorderingCycle => Cudd_SetReorderingCycle(dd, v as c_int),
                Param::Epsilon => Cudd_SetEpsilon(dd, v),
                Param::Groupcheck => Cudd_SetGroupcheck(dd, v as c_int),
                Param::Recomb => Cudd_SetRecomb(dd, v as c_int),
                Param::Symmviolation => Cudd_SetSymmviolation(dd, v as c_int),
                Param::Arcviolation => Cudd_SetArcviolation(dd, v as c_int),
                Param::PopulationSize => Cudd_SetPopulationSize(dd, v as c_int),
                Param::NumberXovers => Cudd_SetNumberXovers(dd, v as c_int),
                Param::OrderRandomization => Cudd_SetOrderRandomization(dd, v as c_uint),
                Param::MaxReorderings => Cudd_SetMaxReorderings(dd, v as c_uint),
                Param::NextReordering => Cudd_SetNextReordering(dd, v as c_uint),
                Param::MaxLive => Cudd_SetMaxLive(dd, v as c_uint),
                Param::MaxMemory => return Some(Cudd_SetMaxMemory(dd, v as usize) as f64),
                Param::TimeLimit => return Some(Cudd_SetTimeLimit(dd, v as c_ulong) as f64),
            }
        }
        None
    }
    fn read_param(&self, p: Param) -> f64 {
        let dd = self.dd;
        // SAFETY: valid manager.
        unsafe {
            match p {
                Param::MinHit => Cudd_ReadMinHit(dd) as f64,
                Param::LooseUpTo => Cudd_ReadLooseUpTo(dd) as f64,
                Param::MaxCacheHard => Cudd_ReadMaxCacheHard(dd) as f64,
                Param::SiftMaxVar => Cudd_ReadSiftMaxVar(dd) as f64,
                Param::SiftMaxSwap => Cudd_ReadSiftMaxSwap(dd) as f64,
                Param::MaxGrowth => Cudd_ReadMaxGrowth(dd),
                Param::MaxGrowthAlternate => Cudd_ReadMaxGrowthAlternate(dd),
                Param::ReorderingCycle => Cudd_ReadReorderingCycle(dd) as f64,
                Param::Epsilon => Cudd_ReadEpsilon(dd),
                Param::Groupcheck => Cudd_ReadGroupcheck(dd) as f64,
                Param::Recomb => Cudd_ReadRecomb(dd) as f64,
                Param::Symmviolation => Cudd_ReadSymmviolation(dd) as f64,
                Param::Arcviolation => Cudd_ReadArcviolation(dd) as f64,
                Param::PopulationSize => Cudd_ReadPopulationSize(dd) as f64,
                Param::NumberXovers => Cudd_ReadNumberXovers(dd) as f64,
                Param::OrderRandomization => Cudd_ReadOrderRandomization(dd) as f64,
                Param::MaxReorderings => Cudd_ReadMaxReorderings(dd) as f64,
                Param::NextReordering => Cudd_ReadNextReordering(dd) as f64,
                Param::MaxLive => Cudd_ReadMaxLive(dd) as f64,
                Param::MaxMemory => Cudd_ReadMaxMemory(dd) as f64,
                Param::TimeLimit => Cudd_ReadTimeLimit(dd) as f64,
            }
        }
    }
    fn set_background(&mut self, v: f64) {
        let c = self.add_const(v);
        // SAFETY: c is a referenced constant of this manager (kept alive by the adapter).
        unsafe { Cudd_SetBackground(self.dd, c.0) }
    }
    fn read_background(&mut self) -> CNode {
        // SAFETY: valid manager.
        let p = unsafe { Cudd_ReadBackground(self.dd) };
        self.keep(p).expect("background is never NULL")
    }
    fn flag_op(&mut self, op: FlagOp, i: i32) -> i32 {
        let dd = self.dd;
        // SAFETY: valid manager; every index is range-checked by CUDD.
        let r = unsafe {
            match op {
                FlagOp::Bind => Cudd_bddBindVar(dd, i),
                FlagOp::Unbind => Cudd_bddUnbindVar(dd, i),
                FlagOp::SetPi => Cudd_bddSetPiVar(dd, i),
                FlagOp::SetPs => Cudd_bddSetPsVar(dd, i),
                FlagOp::SetNs => Cudd_bddSetNsVar(dd, i),
                FlagOp::SetPair(p) => Cudd_bddSetPairIndex(dd, i, p),
                FlagOp::SetGrouped => Cudd_bddSetVarToBeGrouped(dd, i),
                FlagOp::SetHard => Cudd_bddSetVarHardGroup(dd, i),
                FlagOp::ResetGrouped => Cudd_bddResetVarToBeGrouped(dd, i),
                FlagOp::SetUngrouped => Cudd_bddSetVarToBeUngrouped(dd, i),
            }
        };
        r
    }
    fn flags(&self, i: i32) -> FlagAnswers {
        let dd = self.dd;
        // SAFETY: valid manager; indices are range-checked by CUDD.
        unsafe {
            [
                Cudd_bddVarIsBound(dd, i),
                Cudd_bddIsPiVar(dd, i),
                Cudd_bddIsPsVar(dd, i),
                Cudd_bddIsNsVar(dd, i),
                Cudd_bddReadPairIndex(dd, i),
                Cudd_bddIsVarToBeGrouped(dd, i),
                Cudd_bddIsVarHardGroup(dd, i),
                Cudd_bddIsVarToBeUngrouped(dd, i),
            ]
        }
    }
}

/// The Rust termination callback.
pub fn rust_term_callback() -> cudd::DdThfp {
    Box::new(term_answer)
}

// ---------------------------------------------------------------------------
// Checks
// ---------------------------------------------------------------------------

/// The checks of this category.
pub fn checks<I: MgrOps>() -> Vec<Check> {
    vec![
        ("error_code", check_error_code::<I>),
        ("bdd_and_limit", check_and_limit::<I>),
        ("bdd_and_limit@max_limit", check_and_limit_max::<I>),
        ("max_live", check_max_live::<I>),
        ("max_memory", check_max_memory::<I>),
        ("termination_callback", check_termination::<I>),
        ("time_limit", check_time_limit::<I>),
        ("time_limit_api", check_time_limit_api::<I>),
        ("hooks@list", check_hook_list::<I>),
        ("hooks@reordering", check_reordering_hooks::<I>),
        ("hooks@gc", check_gc_hooks::<I>),
        ("params", check_params::<I>),
        ("background", check_background::<I>),
        ("var_flags", check_var_flags::<I>),
        ("bdd_var_is_bound", check_var_is_bound::<I>),
        ("var_flags@reorder", check_var_flags_reorder::<I>),
    ]
}

fn rand_tt(r: &mut Rng, n: usize) -> Tt {
    Tt::from_fn(n, |_| r.chance(0.5))
}

/// Two random operands with large BDDs, built before any limit is set. The limit checks
/// use managers without ZDD variables, so the live BDD/ADD nodes are all the live nodes
/// the limits count.
fn operands<I: DdImpl>(d: &mut I, r: &mut Rng) -> (I::Bdd, I::Bdd, Tt) {
    let n = d.nvars();
    let (a, b) = (rand_tt(r, n), rand_tt(r, n));
    let (fa, fb) = (d.bdd_from_tt(&a), d.bdd_from_tt(&b));
    (fa, fb, a.and(&b))
}

fn big_n(r: &mut Rng) -> usize {
    8 + r.below(5) as usize
}

fn check_error_code<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "error_code", 0, 0, |_| 0, |_, r, st, tag| {
        let n = big_n(r);
        let mut d = I::new(n, 0);
        let fresh = d.read_error_code();
        let mut ok = fresh == s::cleared_error_code();
        let mut log = vec![format!("fresh {fresh}")];
        let mut code = fresh;
        for _ in 0..4 {
            let (f, g, _) = operands(&mut d, r);
            match r.below(3) {
                0 => {
                    // a limit of 0 new nodes: fails or succeeds; record which
                    let res = d.bdd_and_limit(f, g, 0);
                    let c = d.read_error_code();
                    code = s::error_code_after(code, &[if res.is_none() { Some(error::TOO_MANY_NODES) } else { None }]);
                    ok &= c == code;
                    log.push(format!("andLimit(0) {} -> {c}", if res.is_some() { "ok" } else { "NULL" }));
                }
                1 => {
                    let zero = d.bdd_zero();
                    let res = d.bdd_ite(f, g, zero);
                    let c = d.read_error_code();
                    ok &= res.is_some() && c == code;
                    log.push(format!("and -> {c}"));
                }
                _ => {
                    d.clear_error_code();
                    code = s::cleared_error_code();
                    let c = d.read_error_code();
                    ok &= c == code;
                    log.push(format!("clear -> {c}"));
                }
            }
        }
        st.record("error_code", ok, || format!("{tag} n={n} {log:?}"));
    });
}

/// `Cudd_bddAndLimit(f, g, limit)`: a result is exact and needed at most `limit` new
/// nodes; NULL comes with `CUDD_TOO_MANY_NODES`.
fn check_and_limit<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_and_limit", 0, 0, |_| 0, |_, r, st, tag| {
        let n = big_n(r);
        let mut d = I::new(n, 0);
        let (f, g, want) = operands(&mut d, r);
        let limit = r.below(64) as u32;
        let live0 = d.live_nodes();
        let res = d.bdd_and_limit(f, g, limit);
        let live1 = d.live_nodes();
        let code = d.read_error_code();
        let got = res.map(|h| d.bdd_to_tt(h));
        let new = live1.saturating_sub(live0);
        let ok = s::abandoned_ok(got.as_ref(), &want, code, &[error::TOO_MANY_NODES, error::MEMORY_OUT])
            && (res.is_none() || new <= limit as u64)
            && d.check_invariants().is_ok();
        st.record("bdd_and_limit", ok, || {
            format!("{tag} n={n} limit={limit}: {} with {new} new live nodes, error code {code}", if res.is_some() { "result" } else { "NULL" })
        });
    });
}

/// A limit no computation can exceed: the result must be computed.
fn check_and_limit_max<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_and_limit@max_limit", 0, 0, |_| 0, |_, r, st, tag| {
        let n = big_n(r);
        let mut d = I::new(n, 0);
        let (f, g, want) = operands(&mut d, r);
        let limit = u32::MAX - r.below(4) as u32;
        let res = d.bdd_and_limit(f, g, limit);
        let code = d.read_error_code();
        let got = res.map(|h| d.bdd_to_tt(h));
        st.record("bdd_and_limit@max_limit", got.as_ref() == Some(&want), || {
            format!("{tag} n={n} limit={limit}: {} error code {code}", if res.is_some() { "wrong result" } else { "NULL" })
        });
    });
}

/// `Cudd_SetMaxLive`: once set, results come with at most that many live nodes; NULL comes
/// with `CUDD_TOO_MANY_NODES` (`M-2`).
fn check_max_live<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "max_live", 0, 0, |_| 0, |_, r, st, tag| {
        let n = big_n(r);
        let mut d = I::new(n, 0);
        let (f, g, want) = operands(&mut d, r);
        let live0 = d.live_nodes();
        let max = live0 as u32 + r.below(64) as u32;
        d.set_param(Param::MaxLive, max as f64);
        let zero = d.bdd_zero();
        let res = d.bdd_ite(f, g, zero);
        let live1 = d.live_nodes();
        let code = d.read_error_code();
        let got = res.map(|h| d.bdd_to_tt(h));
        let ok = s::abandoned_ok(got.as_ref(), &want, code, &[error::TOO_MANY_NODES])
            && (res.is_none() || s::max_live_respected(live1, max as u64))
            && d.check_invariants().is_ok();
        st.record("max_live", ok, || {
            format!("{tag} n={n} live before={live0} maxLive={max}: {} with {live1} live nodes, error code {code}", if res.is_some() { "result" } else { "NULL" })
        });
    });
}

/// `Cudd_SetMaxMemory` below the memory in use: a result is exact, NULL comes with
/// `CUDD_MAX_MEM_EXCEEDED` or `CUDD_MEMORY_OUT` (`M-3`); the setter returns the previous
/// limit.
fn check_max_memory<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "max_memory", 0, 0, |_| 0, |_, r, st, tag| {
        let n = big_n(r);
        let mut d = I::new(n, 0);
        let (f, g, want) = operands(&mut d, r);
        let prev = d.read_param(Param::MaxMemory);
        let lim = d.read_memory_in_use() as f64 * (0.5 + r.below(100) as f64 / 100.0);
        let ret = d.set_param(Param::MaxMemory, lim.floor());
        let zero = d.bdd_zero();
        let res = d.bdd_ite(f, g, zero);
        let code = d.read_error_code();
        let got = res.map(|h| d.bdd_to_tt(h));
        let ok = ret == Some(prev)
            && s::abandoned_ok(got.as_ref(), &want, code, &[error::MAX_MEM_EXCEEDED, error::MEMORY_OUT])
            && d.check_invariants().is_ok();
        st.record("max_memory", ok, || {
            format!("{tag} n={n} SetMaxMemory({lim}) returned {ret:?} (previous {prev}): {} error code {code}", if res.is_some() { "result" } else { "NULL" })
        });
    });
}

/// A termination callback that asks to stop: results are exact, NULL comes with
/// `CUDD_TERMINATION` and leaves the manager consistent; after unregistering, the same
/// computation succeeds (`M-4`).
fn check_termination<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "termination_callback", 0, 0, |_| 0, |_, r, st, tag| {
        let n = big_n(r);
        let mut d = I::new(n, 0);
        let (f, g, want) = operands(&mut d, r);
        let stop = r.chance(0.7);
        set_terminate(stop);
        take_term_calls();
        d.termination_callback(true);
        let zero = d.bdd_zero();
        let res = d.bdd_ite(f, g, zero);
        let code = d.read_error_code();
        let calls = take_term_calls();
        let got = res.map(|h| d.bdd_to_tt(h));
        let allowed: &[i32] = if stop { &[error::TERMINATION] } else { &[] };
        let mut ok = s::abandoned_ok(got.as_ref(), &want, code, allowed) && d.check_invariants().is_ok();
        d.termination_callback(false);
        set_terminate(false);
        d.clear_error_code();
        let again = d.bdd_ite(f, g, zero).map(|h| d.bdd_to_tt(h));
        ok &= again.as_ref() == Some(&want);
        st.record("termination_callback", ok, || {
            format!("{tag} n={n} callback answers {stop} ({calls} calls): {} error code {code}; after unregistering: {}", if res.is_some() { "result" } else { "NULL" }, if again.is_some() { "result" } else { "NULL" })
        });
    });
}

/// An expired time limit: results are exact, NULL comes with `CUDD_TIMEOUT_EXPIRED` and
/// leaves the manager consistent; after `Cudd_UnsetTimeLimit` the computation succeeds.
fn check_time_limit<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "time_limit", 0, 0, |_| 0, |_, r, st, tag| {
        let n = big_n(r);
        let mut d = I::new(n, 0);
        let (f, g, want) = operands(&mut d, r);
        // a start time in the past is not settable; a zero limit expires after 1 ms of CPU
        d.reset_start_time();
        d.set_param(Param::TimeLimit, 0.0);
        let t = std::time::Instant::now();
        while t.elapsed().as_millis() < 3 {
            std::hint::spin_loop();
        }
        let zero = d.bdd_zero();
        let res = d.bdd_ite(f, g, zero);
        let code = d.read_error_code();
        let got = res.map(|h| d.bdd_to_tt(h));
        let mut ok = s::abandoned_ok(got.as_ref(), &want, code, &[error::TIMEOUT_EXPIRED]) && d.check_invariants().is_ok();
        d.unset_time_limit();
        d.clear_error_code();
        let again = d.bdd_ite(f, g, zero).map(|h| d.bdd_to_tt(h));
        ok &= again.as_ref() == Some(&want);
        st.record("time_limit", ok, || {
            format!("{tag} n={n}: {} error code {code}; after unsetting: {}", if res.is_some() { "result" } else { "NULL" }, if again.is_some() { "result" } else { "NULL" })
        });
    });
}

/// `Cudd_SetTimeLimit` returns the old limit; `Cudd_TimeLimited`, `Cudd_IncreaseTimeLimit`
/// and `Cudd_UnsetTimeLimit` behave as their names say.
fn check_time_limit_api<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "time_limit_api", 0, 0, |_| 0, |_, r, st, tag| {
        let mut d = I::new(2, 0);
        let mut ok = !d.time_limited();
        let mut log = vec![format!("fresh limited={}", d.time_limited())];
        let mut cur: Option<f64> = None;
        for _ in 0..5 {
            match r.below(3) {
                0 => {
                    let v = r.below(1 << 30) as f64;
                    let old = d.set_param(Param::TimeLimit, v);
                    ok &= cur.is_none_or(|c| old == Some(c)) && d.read_param(Param::TimeLimit) == v && d.time_limited();
                    log.push(format!("set {v} -> old {old:?}"));
                    cur = Some(v);
                }
                1 => {
                    let inc = r.below(1000);
                    d.increase_time_limit(inc);
                    let rd = d.read_param(Param::TimeLimit);
                    // "Increases the time limit for the manager." (cuddAPI.c:790); without a
                    // limit, the limit becomes the increment (M-8)
                    let want = cur.map_or(inc as f64, |c| c + inc as f64);
                    ok &= rd == want && d.time_limited();
                    log.push(format!("increase {inc} -> {rd}"));
                    cur = Some(want);
                }
                _ => {
                    d.unset_time_limit();
                    ok &= !d.time_limited();
                    log.push("unset".into());
                    cur = None;
                }
            }
        }
        st.record("time_limit_api", ok, || format!("{tag} {log:?}"));
    });
}

fn check_hook_list<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "hooks@list", 0, 0, |_| 0, |_, r, st, tag| {
        let mut d = I::new(2, 0);
        let mut model = [HookList::default(), HookList::default(), HookList::default(), HookList::default()];
        let mut ok = true;
        let mut log = Vec::new();
        for _ in 0..12 {
            let w = r.below(4) as usize;
            let f = r.below(NHOOKS as u64) as usize;
            let (got, want, op) = match r.below(3) {
                0 => (d.add_hook(f, w), model[w].add(f), "add"),
                1 => (d.remove_hook(f, w), model[w].remove(f), "remove"),
                _ => (d.is_in_hook(f, w), model[w].is_in(f), "is_in"),
            };
            ok &= got == want;
            log.push(format!("{op}(f{f}, {w}) = {got} (want {want})"));
        }
        st.record("hooks@list", ok, || format!("{tag} {log:?}"));
    });
}

/// Reordering hooks: each function of the pre list is called once, in order, with
/// "BDD"/"ZDD" and the method; then each of the post list.
fn check_reordering_hooks<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "hooks@reordering", 0, 0, |_| 0, |_, r, st, tag| {
        let n = 2 + r.below(5) as usize;
        let zdd = r.chance(0.4);
        let mut d = I::new(n, n);
        let mut pre = HookList::default();
        let mut post = HookList::default();
        for _ in 0..r.below(5) {
            let f = r.below(NHOOKS as u64) as usize;
            if r.chance(0.5) {
                pre.add(f);
                d.add_hook(f, PRE_REORDERING_HOOK);
            } else {
                post.add(f);
                d.add_hook(f, POST_REORDERING_HOOK);
            }
        }
        let t = rand_tt(r, n);
        let _f = d.bdd_from_tt(&t);
        let m = *r.pick(&[4usize, 5, 6, 14]);
        hooks::take_events();
        let ret = if zdd { d.zdd_reduce_heap(m, 0) } else { d.reduce_heap(m, 0) };
        let ev = hooks::take_events();
        let kind = if zdd { "ZDD" } else { "BDD" };
        let want: Vec<(usize, String, Option<usize>)> = s::reordering_hook_calls(&pre, kind, Some(m))
            .into_iter()
            .chain(s::reordering_hook_calls(&post, kind, None))
            .map(|c| (c.func, c.kind, c.method))
            .collect();
        let npre = pre.0.len();
        let got: Vec<(usize, String, Option<usize>)> =
            ev.iter().enumerate().map(|(k, e)| (e.id, e.kind.clone(), if k < npre { Some(e.data) } else { None })).collect();
        st.record("hooks@reordering", ret >= 1 && got == want, || format!("{tag} pre={pre:?} post={post:?} ret={ret} calls {got:?}, want {want:?}"));
    });
}

/// Garbage-collection hooks: complete rounds (every pre function, then every post
/// function, in list order, with "DD") around each collection.
fn check_gc_hooks<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "hooks@gc", 0, 0, |_| 0, |_, r, st, tag| {
        let n = big_n(r);
        let mut d = I::new(n, 0);
        let mut pre = HookList::default();
        let mut post = HookList::default();
        for _ in 0..1 + r.below(4) {
            let f = r.below(NHOOKS as u64) as usize;
            if r.chance(0.5) {
                pre.add(f);
                d.add_hook(f, PRE_GC_HOOK);
            } else {
                post.add(f);
                d.add_hook(f, POST_GC_HOOK);
            }
        }
        hooks::take_events();
        let mut steps = Vec::new();
        for _ in 0..3 {
            if r.chance(0.5) {
                // garbage: an operation whose result is dropped (the adapters reference results)
                let (f, g, _) = operands(&mut d, r);
                let zero = d.bdd_zero();
                let _ = d.bdd_ite(f, g, zero);
                steps.push("build");
            } else {
                d.garbage_collect();
                steps.push("gc");
            }
        }
        let ev = hooks::take_events();
        let trace = classify_gc_trace(&pre, &post, &ev);
        let ok = s::gc_hook_trace_ok(&pre, &post, &trace) && (!steps.contains(&"gc") || !trace.is_empty() || (pre.0.is_empty() && post.0.is_empty()));
        st.record("hooks@gc", ok, || {
            format!("{tag} n={n} pre={pre:?} post={post:?} steps={steps:?} calls {:?}", ev.iter().map(|e| (e.id, e.kind.as_str())).collect::<Vec<_>>())
        });
    });
}

/// Labels recorded GC hook calls as pre/post events. The recording functions cannot tell
/// which list called them (a function may be in both), so each event takes the label of
/// the expected round position when the function matches it, and its list membership
/// otherwise (the relation then rejects the trace).
fn classify_gc_trace(pre: &HookList, post: &HookList, ev: &[hooks::HookEvent]) -> Vec<(bool, usize, String)> {
    let round: Vec<(bool, usize)> = pre.0.iter().map(|&f| (true, f)).chain(post.0.iter().map(|&f| (false, f))).collect();
    ev.iter()
        .enumerate()
        .map(|(k, e)| match round.get(k % round.len().max(1)) {
            Some(&(is_pre, f)) if f == e.id => (is_pre, e.id, e.kind.clone()),
            _ => (pre.0.contains(&e.id), e.id, e.kind.clone()),
        })
        .collect()
}

fn rand_param_value(r: &mut Rng, p: Param) -> f64 {
    let (lo, hi) = s::param_range(p);
    match p {
        Param::Epsilon | Param::MaxGrowth | Param::MaxGrowthAlternate => lo + (hi - lo) * (r.below(1 << 20) as f64 / (1u64 << 20) as f64),
        _ => (lo + r.below((hi - lo) as u64 + 1) as f64).floor(),
    }
}

/// Every documented setter/getter pair: the getter returns what was set.
fn check_params<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "params", 0, 0, |_| 0, |_, r, st, tag| {
        let mut d = I::new(2, 0);
        let mut bad = Vec::new();
        for p in PARAMS {
            let v = if r.chance(0.2) && matches!(p, Param::LooseUpTo | Param::MaxCacheHard) { 0.0 } else { rand_param_value(r, p) };
            d.set_param(p, v);
            let got = d.read_param(p);
            let ok = match s::param_read_after_set(p, v) {
                Some(w) => got == w,
                None => got != 0.0,
            };
            if !ok {
                bad.push(format!("{p:?}: set {v}, read {got}"));
            }
        }
        st.record("params", bad.is_empty(), || format!("{tag} {bad:?}"));
    });
}

fn check_background<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "background", 0, 0, |_| 0, |_, r, st, tag| {
        let mut d = I::new(2, 0);
        let v = (r.below(2001) as f64 - 1000.0) / 8.0;
        d.set_background(v);
        let b = d.read_background();
        let want = s::background_after_set(v);
        let c = d.add_const(want);
        let ok = d.add_to_fn(b) == d.add_to_fn(c);
        st.record("background", ok, || format!("{tag} set {v}, read {:?}", d.add_to_fn(b)));
    });
}

/// Lazy-sifting grouping state set by one setter call from the initial state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lazy {
    Untouched,
    Soft,
    Hard,
    Reset,
    Ungroup,
}

fn expected_answers(f: &VarFlags, lazy: Lazy, typed: bool, paired: bool) -> [Option<i32>; 8] {
    let t = |k: u8| if typed { Some((f.vtype == k) as i32) } else { None };
    let (g, h, u) = match lazy {
        Lazy::Untouched => (None, None, None),
        Lazy::Soft => (Some(1), Some(0), Some(0)),
        Lazy::Hard => (Some(1), Some(1), Some(0)),
        Lazy::Reset => (Some(0), Some(0), Some(0)),
        Lazy::Ungroup => (Some(0), Some(0), Some(1)),
    };
    [Some(s::var_is_bound_answer(f.bound, true)), t(0), t(1), t(2), if paired { Some(f.pair) } else { None }, g, h, u]
}

/// Compares the predicates; column 0 (`Cudd_bddVarIsBound`) only when `with_bound` (it is
/// checked separately by `bdd_var_is_bound`, `M-9`).
fn answers_match(got: &FlagAnswers, want: &[Option<i32>; 8], with_bound: bool) -> bool {
    // IsVarToBeGrouped is a truth value (no documented return values)
    got.iter().zip(want).enumerate().all(|(k, (&g, w))| match w {
        None => true,
        Some(_) if k == 0 && !with_bound => true,
        Some(w) if k == 5 => (g != 0) as i32 == *w,
        Some(w) => g == *w,
    })
}

struct FlagModel {
    flags: Vec<VarFlags>,
    lazy: Vec<Lazy>,
    typed: Vec<bool>,
    paired: Vec<bool>,
}

/// Applies random flag setters to random variables (each lazy-sifting setter at most once
/// per variable), checking the return values; returns the model.
fn set_random_flags<I: MgrOps>(d: &mut I, r: &mut Rng, n: usize, log: &mut Vec<String>) -> (FlagModel, bool) {
    let mut m = FlagModel {
        flags: vec![VarFlags::default(); n],
        lazy: vec![Lazy::Untouched; n],
        typed: vec![false; n],
        paired: vec![false; n],
    };
    let mut ok = true;
    for _ in 0..3 * n {
        let i = r.below(n as u64 + 2) as i32 - 1; // includes -1 and n (invalid)
        let op = match r.below(10) {
            0 => FlagOp::Bind,
            1 => FlagOp::Unbind,
            2 => FlagOp::SetPi,
            3 => FlagOp::SetPs,
            4 => FlagOp::SetNs,
            5 => FlagOp::SetPair(r.below(n as u64) as i32),
            6 => FlagOp::SetGrouped,
            7 => FlagOp::SetHard,
            8 => FlagOp::ResetGrouped,
            _ => FlagOp::SetUngrouped,
        };
        let valid = i >= 0 && (i as usize) < n;
        let lazy_op = matches!(op, FlagOp::SetGrouped | FlagOp::SetHard | FlagOp::ResetGrouped | FlagOp::SetUngrouped);
        if valid && lazy_op && m.lazy[i as usize] != Lazy::Untouched {
            continue;
        }
        let ret = d.flag_op(op, i);
        log.push(format!("{op:?}({i}) = {ret}"));
        ok &= ret == valid as i32;
        if !valid {
            continue;
        }
        let k = i as usize;
        let f = &mut m.flags[k];
        match op {
            FlagOp::Bind => f.bound = true,
            FlagOp::Unbind => f.bound = false,
            FlagOp::SetPi | FlagOp::SetPs | FlagOp::SetNs => {
                f.vtype = match op {
                    FlagOp::SetPi => 0,
                    FlagOp::SetPs => 1,
                    _ => 2,
                };
                m.typed[k] = true;
            }
            FlagOp::SetPair(p) => {
                f.pair = p;
                m.paired[k] = true;
            }
            FlagOp::SetGrouped => m.lazy[k] = Lazy::Soft,
            FlagOp::SetHard => m.lazy[k] = Lazy::Hard,
            FlagOp::ResetGrouped => m.lazy[k] = Lazy::Reset,
            FlagOp::SetUngrouped => m.lazy[k] = Lazy::Ungroup,
        }
    }
    (m, ok)
}

fn flags_ok<I: MgrOps>(d: &I, m: &FlagModel, n: usize, with_bound: bool, bad: &mut Vec<String>) -> bool {
    let mut ok = true;
    for i in 0..n {
        let got = d.flags(i as i32);
        let want = expected_answers(&m.flags[i], m.lazy[i], m.typed[i], m.paired[i]);
        if !answers_match(&got, &want, with_bound) {
            ok = false;
            bad.push(format!("var {i}: {got:?}, want {want:?}"));
        }
    }
    for i in [-1i32, n as i32] {
        // invalid index: VarIsBound 0, typed predicates -1, ReadPairIndex -1, lazy predicates -1
        let got = d.flags(i);
        let want = [0, -1, -1, -1, -1, -1, -1, -1];
        if got != want {
            ok = false;
            bad.push(format!("invalid index {i}: {got:?}, want {want:?}"));
        }
    }
    ok
}

/// The flag setters' return values and the predicates after them (fresh manager per case;
/// `Cudd_bddVarIsBound` is `bdd_var_is_bound`).
fn check_var_flags<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "var_flags", 1, cfg.nmax, |_| 0, |_, r, st, tag| {
        let n = 1 + r.below(cfg.nmax as u64) as usize;
        let mut d = I::new(n, 0);
        let mut log = Vec::new();
        let (m, ret_ok) = set_random_flags(&mut d, r, n, &mut log);
        let mut bad = Vec::new();
        let ok = ret_ok && flags_ok(&d, &m, n, false, &mut bad);
        st.record("var_flags", ok, || format!("{tag} n={n} calls={log:?} wrong: {bad:?}"));
    });
}

/// `Cudd_bddVarIsBound` as documented (`M-9`): 1 for a variable that can be sifted
/// (initially all), 0 after `Cudd_bddBindVar` until `Cudd_bddUnbindVar`, 0 out of range.
fn check_var_is_bound<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_var_is_bound", 1, cfg.nmax, |_| 0, |_, r, st, tag| {
        let n = 1 + r.below(cfg.nmax as u64) as usize;
        let mut d = I::new(n, 0);
        let mut bound = vec![false; n];
        let mut ok = true;
        let mut log = Vec::new();
        for step in 0..1 + r.below(2 * n as u64) {
            if step > 0 {
                let i = r.below(n as u64) as usize;
                let b = r.chance(0.5);
                d.flag_op(if b { FlagOp::Bind } else { FlagOp::Unbind }, i as i32);
                bound[i] = b;
                log.push(format!("{}({i})", if b { "Bind" } else { "Unbind" }));
            }
            for i in -1..=n as i32 {
                let valid = i >= 0 && (i as usize) < n;
                let want = s::var_is_bound_answer(valid && bound[i as usize], valid);
                let got = d.flags(i)[0];
                if got != want {
                    ok = false;
                    log.push(format!("VarIsBound({i}) = {got}, want {want}"));
                }
            }
        }
        st.record("bdd_var_is_bound", ok, || format!("{tag} n={n} {log:?}"));
    });
}

/// The flags belong to the variables: they follow them through reordering (`M-7`); every
/// predicate answers the same for each variable index before and after.
fn check_var_flags_reorder<I: MgrOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "var_flags@reorder", 2, cfg.nmax_slow, |_| 0, |_, r, st, tag| {
        let n = 2 + r.below(cfg.nmax_slow as u64 - 1) as usize;
        let mut d = I::new(n, 0);
        let p = r.perm(n);
        d.shuffle_heap(&p);
        let t = rand_tt(r, n);
        let _f = d.bdd_from_tt(&t);
        let mut log = Vec::new();
        set_random_flags(&mut d, r, n, &mut log);
        let before: Vec<FlagAnswers> = (0..n).map(|i| d.flags(i as i32)).collect();
        let o0 = d.order();
        let method = *r.pick(&[4usize, 6, 14, 18, 19, 21]);
        let how = if r.chance(0.3) {
            let p = r.perm(n);
            d.shuffle_heap(&p);
            "shuffle".to_string()
        } else {
            d.reduce_heap(method, 0);
            spec::order::METHODS[method].to_string()
        };
        let o1 = d.order();
        let after: Vec<FlagAnswers> = (0..n).map(|i| d.flags(i as i32)).collect();
        let bad: Vec<String> =
            (0..n).filter(|&i| before[i] != after[i]).map(|i| format!("var {i}: {:?} became {:?}", before[i], after[i])).collect();
        let ok = bad.is_empty();
        st.record("var_flags@reorder", ok, || format!("{tag} {how}: order {o0:?} -> {o1:?} calls={log:?} wrong after reordering: {bad:?}"));
    });
}
