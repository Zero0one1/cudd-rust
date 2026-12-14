//! Thread-local manager configuration applied by the [`crate::CSide`] and
//! [`crate::RSide`] constructors and destructors.
//!
//! With it, every existing lockstep runner (`run`, `run_g1a_stats`,
//! `run_g1b`, `run_g5`, `run_g3`, `run_g1a_add`, ...) can be executed under a
//! stress regime without changing the runner: automatic reordering with a
//! low threshold (optionally re-armed after every reordering, a "storm"),
//! node and memory limits, GC/reordering hooks that log every call (and may
//! veto), and final reference/consistency checks before `Cudd_Quit`.
//! Without a configuration (the default) nothing changes.

use std::cell::RefCell;
use std::ffi::CStr;
use std::os::raw::{c_char, c_int, c_void};

use cudd::{CuddHookType, CuddReorderingType, DdManager};

use super::cffi;
use crate::ffi;

#[derive(Clone, Debug, Default)]
pub struct StressCfg {
    /// `Cudd_AutodynEnable(method)` + `Cudd_SetNextReordering(next)`.
    pub autodyn: Option<(CuddReorderingType, u32)>,
    /// `Cudd_AutodynEnableZdd(method)` + `Cudd_SetNextReordering(next)`
    /// (BDD and ZDD share the threshold `nextDyn`; ZDD compares it with
    /// `keysZ`). With a storm, a ZDD reordering re-arms it at
    /// `Cudd_zddReadNodeCount + storm`.
    pub autodyn_zdd: Option<(CuddReorderingType, u32)>,
    /// G4a ZDD runner: BDD variables added to the random shape (more ZDD
    /// variables, larger families, ZDD reorderings with real work).
    pub zdd_extra_vars: usize,
    /// Re-arm: the post-reordering hook sets the next threshold to
    /// `keys + storm` (reorderings inside almost every operation).
    pub storm: Option<u32>,
    /// `Cudd_SetMaxLive`.
    pub max_live: Option<u32>,
    /// `Cudd_SetMaxMemory(memory in use after Cudd_Init + this)`.
    pub max_memory_extra: Option<usize>,
    /// `Cudd_SetMaxCacheHard`.
    pub max_cache_hard: Option<u32>,
    /// Register logging hooks of all four kinds.
    pub hooks: bool,
    /// The pre-GC hook returns 0 on every k-th call (0: never), except
    /// between a pre-reordering and a post-reordering hook call: C ignores a
    /// failed GC in `ddReorderPreprocess` (cuddReorder.c:1783) and then
    /// reorders with dead nodes in the tables, which corrupts the dead
    /// counts (C bug, `stress_hooks.rs` `c_bug_gc_veto_inside_reordering`).
    pub veto_gc_every: u32,
    /// The pre-reordering hook returns 0 on every k-th call (0: never).
    pub veto_reorder_every: u32,
    /// Skip `Op::Tree(0)`/`Op::Tree(2)` (with reordering they reach C UB,
    /// see PROGRESS.md Deviations/G2-reorder).
    pub skip_tree_ops: bool,
    /// Record `Cudd_CheckZeroRef`, `Cudd_DebugCheck | Cudd_CheckKeys` and
    /// counters right before `Cudd_Quit`.
    pub final_checks: bool,
    /// G1b/G5 operations to skip on both sides, by name (`G5Op::name`,
    /// the variant name of a `G1bOp`).
    pub skip_ops: Vec<String>,
}

/// State recorded right before a manager is quit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Final {
    pub zero_ref: i32,
    pub debug_check: i32,
    /// What `Cudd_DebugCheck` and `Cudd_CheckKeys` printed.
    pub debug_text: String,
    /// Live nodes not reachable from a projection function
    /// ([`super::dd::Dd::unreachable_live`]).
    pub unreachable: i64,
    pub keys: u32,
    pub dead: u32,
    pub gcs: i32,
    pub reorderings: u32,
    pub node_count: i64,
}

/// What a configured run recorded on each side.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub log_c: Vec<String>,
    pub log_r: Vec<String>,
    pub finals_c: Vec<Final>,
    pub finals_r: Vec<Final>,
    pub managers_c: usize,
    pub managers_r: usize,
}

#[derive(Default)]
struct State {
    cfg: Option<StressCfg>,
    rep: Report,
    gc_calls_c: u32,
    gc_calls_r: u32,
    reord_calls_c: u32,
    reord_calls_r: u32,
    in_reorder_c: bool,
    in_reorder_r: bool,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn cfg() -> Option<StressCfg> {
    STATE.with(|s| s.borrow().cfg.clone())
}

/// Runs `f` with `cfg` applied to every `CSide`/`RSide` manager created on
/// this thread, and returns what was recorded.
pub fn with_cfg<T>(cfg: StressCfg, f: impl FnOnce() -> T) -> (T, Report) {
    STATE.with(|s| {
        *s.borrow_mut() = State { cfg: Some(cfg), ..State::default() };
    });
    let out = f();
    let rep = STATE.with(|s| std::mem::take(&mut *s.borrow_mut()).rep);
    (out, rep)
}

/// True if the generated operation must be skipped (on both sides).
pub fn skip_op(op: &crate::Op) -> bool {
    matches!(op, crate::Op::Tree(0, ..) | crate::Op::Tree(2, ..)) && cfg().is_some_and(|c| c.skip_tree_ops)
}

/// True if the operation `name` must be skipped (on both sides).
/// Extra BDD variables for the G4a ZDD runner's shape (0 without a
/// configuration).
pub fn zdd_extra_vars() -> usize {
    STATE.with(|s| s.borrow().cfg.as_ref().map_or(0, |c| c.zdd_extra_vars))
}

pub fn skip_named(name: &str) -> bool {
    STATE.with(|s| s.borrow().cfg.as_ref().is_some_and(|c| c.skip_ops.iter().any(|n| n == name)))
}

/// True if an operation must be skipped, given its `Debug` form: a
/// `skip_ops` entry equal to the variant name, or one containing `(` that
/// is a prefix of the `Debug` form (`"Apply(Minus"`).
pub fn skip_debug(debug: &str) -> bool {
    let v = variant_name(debug);
    STATE.with(|s| {
        s.borrow()
            .cfg
            .as_ref()
            .is_some_and(|c| c.skip_ops.iter().any(|n| n == v || (n.contains('(') && debug.starts_with(n.as_str()))))
    })
}

/// Variant name of an operation's `Debug` form (`"And"` for `And(1, 2)`).
pub fn variant_name(debug: &str) -> &str {
    debug.split(['(', ' ', '{']).next().unwrap_or(debug)
}

fn cache_log() -> bool {
    std::env::var_os("STRESS_CACHE_LOG").is_some()
}

/* ---- C ---------------------------------------------------------------- */

fn c_log(dd: *mut ffi::DdManager, kind: &str, s: *const c_char, data: Option<usize>) {
    // SAFETY: s is the NUL-terminated string CUDD passes to hooks.
    let s = unsafe { CStr::from_ptr(s) }.to_string_lossy();
    // SAFETY: read-only accessors.
    let (keys, dead, size) = unsafe { (cffi::Cudd_ReadKeys(dd), cffi::Cudd_ReadDead(dd), cffi::Cudd_ReadSize(dd)) };
    let line = match data {
        Some(d) => format!("{} {} {} k{} d{} n{}", kind, s, d, keys, dead, size),
        None => format!("{} {} k{} d{} n{}", kind, s, keys, dead, size),
    };
    // ZDD live nodes, when the configuration reorders ZDDs.
    let line = if cfg().is_some_and(|c| c.autodyn_zdd.is_some()) {
        // SAFETY: read-only accessor.
        format!("{} z{}", line, unsafe { cffi::Cudd_zddReadNodeCount(dd) })
    } else {
        line
    };
    // Triage aid: STRESS_CACHE_LOG=1 appends computed-table hits/lookups.
    // SAFETY: read-only accessors.
    let line = if cache_log() {
        unsafe { format!("{} h{}/{}", line, ffi::Cudd_ReadCacheHits(dd), ffi::Cudd_ReadCacheLookUps(dd)) }
    } else {
        line
    };
    STATE.with(|st| st.borrow_mut().rep.log_c.push(line));
}

unsafe extern "C" fn c_pre_gc(dd: *mut ffi::DdManager, s: *const c_char, data: *mut c_void) -> c_int {
    c_log(dd, "preGC", s, Some(data as usize));
    STATE.with(|st| {
        let mut st = st.borrow_mut();
        st.gc_calls_c += 1;
        let k = st.cfg.as_ref().map_or(0, |c| c.veto_gc_every);
        let veto = k != 0 && st.gc_calls_c % k == 0 && !st.in_reorder_c;
        if veto {
            st.rep.log_c.push("veto GC".to_string());
        }
        (!veto) as c_int
    })
}

unsafe extern "C" fn c_post_gc(dd: *mut ffi::DdManager, s: *const c_char, data: *mut c_void) -> c_int {
    c_log(dd, "postGC", s, Some(data as usize));
    1
}

unsafe extern "C" fn c_pre_reord(dd: *mut ffi::DdManager, s: *const c_char, data: *mut c_void) -> c_int {
    c_log(dd, "preReord", s, Some(data as usize));
    STATE.with(|st| {
        let mut st = st.borrow_mut();
        st.reord_calls_c += 1;
        let k = st.cfg.as_ref().map_or(0, |c| c.veto_reorder_every);
        let veto = k != 0 && st.reord_calls_c % k == 0;
        if veto {
            st.rep.log_c.push("veto reordering".to_string());
        }
        st.in_reorder_c = !veto;
        (!veto) as c_int
    })
}

unsafe extern "C" fn c_post_reord(dd: *mut ffi::DdManager, s: *const c_char, _data: *mut c_void) -> c_int {
    // The data argument is the start time of the reordering: not comparable.
    c_log(dd, "postReord", s, None);
    STATE.with(|st| st.borrow_mut().in_reorder_c = false);
    let storm = cfg().and_then(|c| c.storm);
    // SAFETY: s is the NUL-terminated string CUDD passes to hooks.
    let zdd = unsafe { CStr::from_ptr(s) }.to_bytes() == b"ZDD";
    if let Some(d) = storm {
        // SAFETY: plain C calls.
        unsafe {
            let base = if zdd { cffi::Cudd_zddReadNodeCount(dd) as u32 } else { cffi::Cudd_ReadKeys(dd) };
            cffi::Cudd_SetNextReordering(dd, base + d)
        };
    }
    let perm: Vec<i32> = if zdd {
        (0..unsafe { cffi::Cudd_ReadZddSize(dd) }).map(|i| unsafe { cffi::Cudd_ReadPermZdd(dd, i) }).collect()
    } else {
        (0..unsafe { cffi::Cudd_ReadSize(dd) }).map(|i| unsafe { cffi::Cudd_ReadPerm(dd, i) }).collect()
    };
    STATE.with(|st| st.borrow_mut().rep.log_c.push(format!("perm {:?}", perm)));
    1
}

/// Applies the configuration to a new C manager.
pub fn init_c(dd: *mut ffi::DdManager) {
    let Some(c) = cfg() else { return };
    STATE.with(|s| s.borrow_mut().rep.managers_c += 1);
    // SAFETY: plain C calls on a fresh manager.
    unsafe {
        if let Some((m, next)) = c.autodyn {
            cffi::Cudd_AutodynEnable(dd, m as c_int);
            cffi::Cudd_SetNextReordering(dd, next);
        }
        if let Some((m, next)) = c.autodyn_zdd {
            cffi::Cudd_AutodynEnableZdd(dd, m as c_int);
            cffi::Cudd_SetNextReordering(dd, next);
        }
        if let Some(n) = c.max_live {
            cffi::Cudd_SetMaxLive(dd, n);
        }
        if let Some(m) = c.max_memory_extra {
            cffi::Cudd_SetMaxMemory(dd, cffi::Cudd_ReadMemoryInUse(dd) + m);
        }
        if let Some(n) = c.max_cache_hard {
            cffi::Cudd_SetMaxCacheHard(dd, n);
        }
        if c.hooks || c.storm.is_some() {
            cffi::Cudd_AddHook(dd, c_pre_gc, CuddHookType::PreGcHook as c_int);
            cffi::Cudd_AddHook(dd, c_post_gc, CuddHookType::PostGcHook as c_int);
            cffi::Cudd_AddHook(dd, c_pre_reord, CuddHookType::PreReorderingHook as c_int);
            cffi::Cudd_AddHook(dd, c_post_reord, CuddHookType::PostReorderingHook as c_int);
        }
    }
}

/// Records the final checks of a C manager about to be quit.
pub fn before_quit_c(dd: *mut ffi::DdManager) {
    let Some(c) = cfg() else { return };
    if !c.final_checks {
        return;
    }
    // SAFETY: plain C calls on a live manager.
    let zero_ref = unsafe { cffi::Cudd_CheckZeroRef(dd) };
    let (debug_check, debug_text) = super::dd::c_debug_check_text(dd);
    let unreachable = super::dd::c_unreachable_live(dd);
    // SAFETY: plain C calls on a live manager.
    let f = unsafe {
        Final {
            zero_ref,
            debug_check,
            debug_text,
            unreachable,
            keys: cffi::Cudd_ReadKeys(dd),
            dead: cffi::Cudd_ReadDead(dd),
            gcs: cffi::Cudd_ReadGarbageCollections(dd),
            reorderings: cffi::Cudd_ReadReorderings(dd),
            node_count: cffi::Cudd_ReadNodeCount(dd) as i64,
        }
    };
    STATE.with(|s| s.borrow_mut().rep.finals_c.push(f));
}

/* ---- Rust ------------------------------------------------------------- */

fn r_log(dd: &DdManager, kind: &str, s: &str, data: Option<usize>) {
    let (keys, dead, size) = (dd.read_keys(), dd.read_dead(), dd.read_size());
    let line = match data {
        Some(d) => format!("{} {} {} k{} d{} n{}", kind, s, d, keys, dead, size),
        None => format!("{} {} k{} d{} n{}", kind, s, keys, dead, size),
    };
    let line = if cfg().is_some_and(|c| c.autodyn_zdd.is_some()) { format!("{} z{}", line, dd.zdd_read_node_count()) } else { line };
    let line = if cache_log() { format!("{} h{}/{}", line, dd.read_cache_hits(), dd.read_cache_look_ups()) } else { line };
    STATE.with(|st| st.borrow_mut().rep.log_r.push(line));
}

fn r_pre_gc(dd: &mut DdManager, s: &str, data: usize) -> i32 {
    r_log(dd, "preGC", s, Some(data));
    STATE.with(|st| {
        let mut st = st.borrow_mut();
        st.gc_calls_r += 1;
        let k = st.cfg.as_ref().map_or(0, |c| c.veto_gc_every);
        let veto = k != 0 && st.gc_calls_r % k == 0 && !st.in_reorder_r;
        if veto {
            st.rep.log_r.push("veto GC".to_string());
        }
        (!veto) as i32
    })
}

fn r_post_gc(dd: &mut DdManager, s: &str, data: usize) -> i32 {
    r_log(dd, "postGC", s, Some(data));
    1
}

fn r_pre_reord(dd: &mut DdManager, s: &str, data: usize) -> i32 {
    r_log(dd, "preReord", s, Some(data));
    STATE.with(|st| {
        let mut st = st.borrow_mut();
        st.reord_calls_r += 1;
        let k = st.cfg.as_ref().map_or(0, |c| c.veto_reorder_every);
        let veto = k != 0 && st.reord_calls_r % k == 0;
        if veto {
            st.rep.log_r.push("veto reordering".to_string());
        }
        st.in_reorder_r = !veto;
        (!veto) as i32
    })
}

fn r_post_reord(dd: &mut DdManager, s: &str, _data: usize) -> i32 {
    r_log(dd, "postReord", s, None);
    STATE.with(|st| st.borrow_mut().in_reorder_r = false);
    let zdd = s == "ZDD";
    if let Some(d) = cfg().and_then(|c| c.storm) {
        let k = if zdd { dd.zdd_read_node_count() as u32 } else { dd.read_keys() };
        dd.set_next_reordering(k + d);
    }
    let perm: Vec<i32> = if zdd {
        (0..dd.read_zdd_size()).map(|i| dd.read_perm_zdd(i)).collect()
    } else {
        (0..dd.read_size()).map(|i| dd.read_perm(i)).collect()
    };
    STATE.with(|st| st.borrow_mut().rep.log_r.push(format!("perm {:?}", perm)));
    1
}

/// Applies the configuration to a new Rust manager.
pub fn init_r(mut dd: DdManager) -> DdManager {
    let Some(c) = cfg() else { return dd };
    STATE.with(|s| s.borrow_mut().rep.managers_r += 1);
    if let Some((m, next)) = c.autodyn {
        dd.autodyn_enable(m);
        dd.set_next_reordering(next);
    }
    if let Some((m, next)) = c.autodyn_zdd {
        dd.autodyn_enable_zdd(m);
        dd.set_next_reordering(next);
    }
    if let Some(n) = c.max_live {
        dd.set_max_live(n);
    }
    if let Some(m) = c.max_memory_extra {
        let used = dd.read_memory_in_use();
        dd.set_max_memory(used + m);
    }
    if let Some(n) = c.max_cache_hard {
        dd.set_max_cache_hard(n);
    }
    if c.hooks || c.storm.is_some() {
        dd.add_hook(r_pre_gc, CuddHookType::PreGcHook);
        dd.add_hook(r_post_gc, CuddHookType::PostGcHook);
        dd.add_hook(r_pre_reord, CuddHookType::PreReorderingHook);
        dd.add_hook(r_post_reord, CuddHookType::PostReorderingHook);
    }
    dd
}

/// Records the final checks of a Rust manager about to be dropped.
pub fn before_quit_r(dd: &mut DdManager) {
    let Some(c) = cfg() else { return };
    if !c.final_checks {
        return;
    }
    // Same call order as `before_quit_c`.
    let zero_ref = dd.check_zero_ref();
    let (debug_check, debug_text) = super::dd::r_debug_check_text(dd);
    let unreachable = super::dd::r_unreachable_live(dd);
    let f = Final {
        zero_ref,
        debug_check,
        debug_text,
        unreachable,
        keys: dd.read_keys(),
        dead: dd.read_dead(),
        gcs: dd.read_garbage_collections(),
        reorderings: dd.read_reorderings(),
        node_count: dd.read_node_count(),
    };
    STATE.with(|s| s.borrow_mut().rep.finals_r.push(f));
}
