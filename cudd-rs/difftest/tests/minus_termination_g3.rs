//! G3-add: `Cudd_addApply(Cudd_addMinus, F, G)` when a termination request
//! (no reordering) makes the negation in Minus's terminal case
//! (`F == 0` -> `cuddAddNegateRecur(G)`) return NULL.
//!
//! C reads that NULL as "not a terminal case", keeps recursing and can
//! finish with a correct result while `Cudd_ReadErrorCode` reports
//! `CUDD_TERMINATION`. The port must do the same (only reorderings and
//! failed constants are treated as failures, see PROGRESS.md).
//!
//! The termination callback answers "terminate" only on its first call. It
//! is consulted at deterministic points (the garbage-collection paths of
//! `cuddUniqueInter`/`cuddUniqueConst`, an empty free list in
//! `cuddAllocNode`) and at points that depend on the number of cache misses
//! (`checkWhetherToGiveUp` every 2048 misses, `cuddUniqueInter` every
//! 131072), which is a soft counter. The cache cannot resize (max cache
//! size = initial size), so `cacheMisses` = initial offset + (look-ups -
//! hits) on both sides; a case where either side's miss count reaches a
//! multiple of 2048 during the armed call is cache-dependent in C and is
//! only checked for NULL-or-correct values and invariants (counted and
//! printed). Every other case compares with C: NULL status, values over
//! all assignments, DagSize, error code, number of callback calls and
//! `Cudd_DebugCheck` strictly, and the hard counters under the shared
//! soft-counter rule (`check_counters_soft_states`, the captured-state form
//! of `check_counters_soft`): they may differ only if the cache statistics
//! differ, `Cudd_CheckZeroRef`, size and order are equal and DebugCheck is
//! clean on both sides.
//!
//! `CUDD_DIFFTEST_SALT` / `CUDD_DIFFTEST_SCALE` change and multiply the
//! cases.

use std::cell::Cell;
use std::os::raw::{c_double, c_int, c_uint, c_void};
use std::rc::Rc;

use cudd::{CuddErrorType, DdAop, DdNode};
use difftest::ffi;
use difftest::{check_counters_soft_states, CSide, Counters, RSide, Rng, SoftRuleState};

type CMgr = *mut ffi::DdManager;
type CNode = *mut ffi::DdNode;
type CAop = unsafe extern "C" fn(CMgr, *mut CNode, *mut CNode) -> CNode;

extern "C" {
    fn Cudd_addApply(dd: CMgr, op: CAop, f: CNode, g: CNode) -> CNode;
    fn Cudd_addMinus(dd: CMgr, f: *mut CNode, g: *mut CNode) -> CNode;
    fn Cudd_addConst(dd: CMgr, c: c_double) -> CNode;
    fn Cudd_addIthVar(dd: CMgr, i: c_int) -> CNode;
    fn Cudd_addIte(dd: CMgr, f: CNode, g: CNode, h: CNode) -> CNode;
    fn Cudd_V(node: CNode) -> c_double;
    fn Cudd_Ref(n: CNode);
    fn Cudd_RegisterTerminationCallback(
        dd: CMgr,
        cb: Option<unsafe extern "C" fn(*const c_void) -> c_int>,
        arg: *mut c_void,
    );
    fn Cudd_UnregisterTerminationCallback(dd: CMgr);
    fn Cudd_ClearErrorCode(dd: CMgr);
    fn Cudd_SetMaxCacheHard(dd: CMgr, mc: c_uint);
}

const N: usize = 10;
const CHECK_MASK: u64 = 0x7ff;

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

/// Fire-once termination callback for C: `arg` points to a call counter.
unsafe extern "C" fn c_fire_once(arg: *const c_void) -> c_int {
    // SAFETY: arg is the Cell<u32> owned by the running case.
    let calls = unsafe { &*(arg as *const Cell<u32>) };
    calls.set(calls.get() + 1);
    (calls.get() == 1) as c_int
}

/// `cacheMisses` of a manager whose cache never resized.
fn internal_misses(cache_slots: u32, look_ups: u64, hits: u64) -> u64 {
    let initial = (cache_slots as f64 * (30.0 / (100.0 - 30.0)) + 1.0) as i64 as u64;
    initial + (look_ups - hits)
}

/// True if a value in `before..=after` is a multiple of 2048 (a
/// `checkWhetherToGiveUp` point), with a small safety margin.
fn crosses_check_point(before: u64, after: u64) -> bool {
    let lo = before.saturating_sub(2);
    let hi = after + 2;
    (lo..=hi).any(|m| m & CHECK_MASK == 0)
}

struct CaseOut {
    null: bool,
    values: Vec<f64>,
    dag: i32,
    error: i32,
    calls: u32,
    soft: bool,
}

fn c_build(dd: CMgr, vars: &[CNode], t: &[f64], k: usize) -> CNode {
    // SAFETY: all nodes belong to dd; each result is referenced once.
    unsafe {
        if t.len() == 1 {
            let c = Cudd_addConst(dd, t[0]);
            Cudd_Ref(c);
            return c;
        }
        let lo: Vec<f64> = t.iter().step_by(2).copied().collect();
        let hi: Vec<f64> = t.iter().skip(1).step_by(2).copied().collect();
        let e = c_build(dd, vars, &lo, k + 1);
        let th = c_build(dd, vars, &hi, k + 1);
        let r = Cudd_addIte(dd, vars[k], th, e);
        assert!(!r.is_null());
        Cudd_Ref(r);
        ffi::Cudd_RecursiveDeref(dd, th);
        ffi::Cudd_RecursiveDeref(dd, e);
        r
    }
}

fn r_build(r: &mut RSide, vars: &[DdNode], t: &[f64], k: usize) -> DdNode {
    let dd = &mut r.dd;
    if t.len() == 1 {
        let c = dd.add_const(t[0]).unwrap();
        dd.ref_(c);
        return c;
    }
    let lo: Vec<f64> = t.iter().step_by(2).copied().collect();
    let hi: Vec<f64> = t.iter().skip(1).step_by(2).copied().collect();
    let e = r_build(r, vars, &lo, k + 1);
    let th = r_build(r, vars, &hi, k + 1);
    let dd = &mut r.dd;
    let x = dd.add_ite(vars[k], th, e).unwrap();
    dd.ref_(x);
    dd.recursive_deref(th);
    dd.recursive_deref(e);
    x
}

/// One case on the C side: builds the garbage and the operands, then runs
/// Minus with the fire-once callback armed.
fn run_c(c: &mut CSide, garbage: &[Vec<f64>], tf: &[f64], tg: &[f64]) -> CaseOut {
    let dd = c.dd;
    // SAFETY: FFI on a manager owned by `c`; every node is dereferenced.
    unsafe {
        Cudd_SetMaxCacheHard(dd, ffi::Cudd_ReadCacheSlots(dd));
        let vars: Vec<CNode> = (0..N)
            .map(|i| {
                let v = Cudd_addIthVar(dd, i as c_int);
                Cudd_Ref(v);
                v
            })
            .collect();
        for t in garbage {
            let x = c_build(dd, &vars, t, 0);
            ffi::Cudd_RecursiveDeref(dd, x);
        }
        let f = c_build(dd, &vars, tf, 0);
        let g = c_build(dd, &vars, tg, 0);
        let slots = ffi::Cudd_ReadCacheSlots(dd);
        let before = internal_misses(
            slots,
            ffi::Cudd_ReadCacheLookUps(dd) as u64,
            ffi::Cudd_ReadCacheHits(dd) as u64,
        );
        let calls = Box::new(Cell::new(0u32));
        Cudd_RegisterTerminationCallback(dd, Some(c_fire_once), &*calls as *const Cell<u32> as *mut c_void);
        let r = Cudd_addApply(dd, Cudd_addMinus, f, g);
        Cudd_UnregisterTerminationCallback(dd);
        let after = internal_misses(
            slots,
            ffi::Cudd_ReadCacheLookUps(dd) as u64,
            ffi::Cudd_ReadCacheHits(dd) as u64,
        );
        let soft = crosses_check_point(before, after) || ffi::Cudd_ReadCacheSlots(dd) != slots;
        let error = ffi::Cudd_ReadErrorCode(dd);
        Cudd_ClearErrorCode(dd);
        let mut out = CaseOut { null: r.is_null(), values: Vec::new(), dag: 0, error, calls: calls.get(), soft };
        if !r.is_null() {
            Cudd_Ref(r);
            let mut inputs = vec![0 as c_int; (ffi::Cudd_ReadSize(dd) as usize).max(N)];
            for m in 0..1usize << N {
                for (i, v) in inputs.iter_mut().enumerate().take(N) {
                    *v = ((m >> i) & 1) as c_int;
                }
                out.values.push(Cudd_V(ffi::Cudd_Eval(dd, r, inputs.as_mut_ptr())));
            }
            out.dag = ffi::Cudd_DagSize(r);
            ffi::Cudd_RecursiveDeref(dd, r);
        }
        for x in [f, g] {
            ffi::Cudd_RecursiveDeref(dd, x);
        }
        for v in vars {
            ffi::Cudd_RecursiveDeref(dd, v);
        }
        out
    }
}

fn run_r(r: &mut RSide, garbage: &[Vec<f64>], tf: &[f64], tg: &[f64]) -> CaseOut {
    let slots = r.dd.read_cache_slots();
    r.dd.set_max_cache_hard(slots);
    let vars: Vec<DdNode> = (0..N)
        .map(|i| {
            let v = r.dd.add_ith_var(i as i32).unwrap();
            r.dd.ref_(v);
            v
        })
        .collect();
    for t in garbage {
        let x = r_build(r, &vars, t, 0);
        r.dd.recursive_deref(x);
    }
    let f = r_build(r, &vars, tf, 0);
    let g = r_build(r, &vars, tg, 0);
    let dd = &mut r.dd;
    let before = internal_misses(slots, dd.read_cache_look_ups() as u64, dd.read_cache_hits() as u64);
    let calls = Rc::new(Cell::new(0u32));
    let c2 = calls.clone();
    dd.register_termination_callback(Box::new(move || {
        c2.set(c2.get() + 1);
        c2.get() == 1
    }));
    let res = dd.add_apply(DdAop::Minus, f, g);
    dd.unregister_termination_callback();
    let after = internal_misses(slots, dd.read_cache_look_ups() as u64, dd.read_cache_hits() as u64);
    let soft = crosses_check_point(before, after) || dd.read_cache_slots() != slots;
    let error = dd.read_error_code() as i32;
    dd.clear_error_code();
    let mut out = CaseOut { null: res.is_none(), values: Vec::new(), dag: 0, error, calls: calls.get(), soft };
    if let Some(x) = res {
        dd.ref_(x);
        let mut inputs = vec![0i32; (dd.read_size() as usize).max(N)];
        for m in 0..1usize << N {
            for (i, v) in inputs.iter_mut().enumerate().take(N) {
                *v = ((m >> i) & 1) as i32;
            }
            out.values.push(dd.v(dd.eval(x, &inputs)));
        }
        out.dag = dd.dag_size(x);
        dd.recursive_deref(x);
    }
    for x in [f, g] {
        dd.recursive_deref(x);
    }
    for v in vars {
        dd.recursive_deref(v);
    }
    out
}

fn random_vals(rng: &mut Rng, zero_bias: usize) -> Vec<f64> {
    (0..1usize << N)
        .map(|_| if rng.below(zero_bias + 1) > 0 { 0.0 } else { (rng.below(40) as f64) / 4.0 - 3.0 })
        .collect()
}

struct Case {
    slots: u32,
    garbage: Vec<Vec<f64>>,
    tf: Vec<f64>,
    tg: Vec<f64>,
}

fn gen_case(salt: u64, case: u64) -> Case {
    let mut rng = Rng::new(0x3141_5926 ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (case + 1).wrapping_mul(0xd1b5_4a32_d192_ed03));
    /* Small unique and constant tables, so that garbage collection (and
    ** with it the callback) is also reached inside the operation. */
    let slots = [8u32, 16, 32][rng.below(3)];
    let garbage: Vec<Vec<f64>> = (0..1 + rng.below(6)).map(|_| random_vals(&mut rng, 1)).collect();
    /* F is exactly zero (Minus's terminal case at the top), or mostly zero
    ** (the terminal case inside the recursion). */
    let tf = if case % 2 == 0 { vec![0.0; 1 << N] } else { random_vals(&mut rng, 3) };
    let tg = random_vals(&mut rng, 1);
    Case { slots, garbage, tf, tg }
}

fn expected(k: &Case) -> Vec<f64> {
    k.tf.iter().zip(&k.tg).map(|(a, b)| a - b).collect()
}

fn values_hash(v: &[f64]) -> u64 {
    v.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ x.to_bits()).wrapping_mul(0x100_0000_01b3))
}

/// Outcome of one side, as a comparable line.
/// The strictly compared part of a side's outcome, as a line.
fn summary(o: &CaseOut, correct: bool, debug_check: i32) -> String {
    format!(
        "{} {} {} {} {} {:016x} {} {}",
        o.null as u8, o.dag, o.error, o.calls, o.soft as u8, values_hash(&o.values), correct as u8, debug_check
    )
}

/// Serializes the state read by the shared soft-counter rule.
fn state_to_text(st: &SoftRuleState) -> String {
    let k = &st.counters;
    let perm: Vec<String> = k.perm.iter().map(|p| p.to_string()).collect();
    format!(
        "{} {} {} {} {} {} {} {} {} {} {} {} {} {}",
        k.size,
        k.keys,
        k.dead,
        k.slots,
        k.min_dead,
        k.garbage_collections,
        k.peak_node_count,
        if perm.is_empty() { "-".to_string() } else { perm.join(",") },
        st.cache_stats.0,
        st.cache_stats.1,
        st.cache_stats.2,
        st.debug_check,
        st.check_zero_ref,
        k.memory_in_use_wo_cache
    )
}

fn state_from_text(t: &str) -> SoftRuleState {
    let f: Vec<&str> = t.split(' ').collect();
    assert_eq!(f.len(), 14, "bad state line {:?}", t);
    let perm = if f[7] == "-" { Vec::new() } else { f[7].split(',').map(|x| x.parse().unwrap()).collect() };
    SoftRuleState {
        counters: Counters {
            size: f[0].parse().unwrap(),
            keys: f[1].parse().unwrap(),
            dead: f[2].parse().unwrap(),
            slots: f[3].parse().unwrap(),
            min_dead: f[4].parse().unwrap(),
            garbage_collections: f[5].parse().unwrap(),
            peak_node_count: f[6].parse().unwrap(),
            perm,
            memory_in_use_wo_cache: f[13].parse().unwrap(),
        },
        cache_stats: (f[8].parse().unwrap(), f[9].parse().unwrap(), f[10].parse().unwrap()),
        debug_check: f[11].parse().unwrap(),
        check_zero_ref: f[12].parse().unwrap(),
    }
}

const TEST_NAME: &str = "minus_negation_terminated_without_reordering_matches_c";
const CHILD_ENV: &str = "CUDD_G3_MINUS_TERM_CHILD_START";

/// Child mode: runs the C side of cases `start..total` and prints one line
/// per case (C crashes on some inputs; the parent restarts after them).
fn child(salt: u64, total: u64, start: u64) {
    use std::io::Write;
    let mut out = std::io::stdout();
    for case in start..total {
        writeln!(out, "START {}", case).unwrap();
        out.flush().unwrap();
        let k = gen_case(salt, case);
        let mut c = CSide::with_sizes(N as u32, k.slots, 256);
        let co = run_c(&mut c, &k.garbage, &k.tf, &k.tg);
        let correct = co.null || co.values == expected(&k);
        /* Same order as check_counters_soft: counters, cache statistics,
        ** DebugCheck, CheckZeroRef. */
        let counters = c.counters();
        let cache_stats = c.soft_counters().cache_stats();
        let debug_check = c.debug_check();
        let check_zero_ref = c.check_zero_ref();
        let st = SoftRuleState { counters, cache_stats, debug_check, check_zero_ref };
        let line = format!("{}|{}", summary(&co, correct, debug_check), state_to_text(&st));
        writeln!(out, "C {} {}", case, line).unwrap();
        out.flush().unwrap();
    }
}

#[test]
fn minus_negation_terminated_without_reordering_matches_c() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1);
    let total = 150 * scale;
    if let Ok(start) = std::env::var(CHILD_ENV) {
        child(salt, total, start.parse().unwrap());
        return;
    }
    /* C side, in child processes. */
    let mut c_lines: Vec<Option<String>> = vec![None; total as usize];
    let mut c_crashed = Vec::new();
    let mut start = 0u64;
    while start < total {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST_NAME, "--nocapture", "--test-threads=1"])
            .env(CHILD_ENV, start.to_string())
            .output()
            .expect("spawn child");
        let text = String::from_utf8_lossy(&out.stdout);
        let mut last_started = None;
        for l in text.lines() {
            if let Some(rest) = l.strip_prefix("START ") {
                last_started = Some(rest.parse::<u64>().unwrap());
            } else if let Some(rest) = l.strip_prefix("C ") {
                let (case, line) = rest.split_once(' ').unwrap();
                c_lines[case.parse::<usize>().unwrap()] = Some(line.to_string());
            }
        }
        if out.status.success() {
            break;
        }
        let crashed = last_started.expect("child failed before its first case");
        assert!(c_lines[crashed as usize].is_none(), "child failed after case {}: {:?}", crashed, out.status);
        c_crashed.push(crashed);
        start = crashed + 1;
    }

    let (mut compared, mut soft, mut continued, mut null_results, mut fired) = (0, 0, 0, 0, 0);
    let (mut crash_keys_off, mut both_keys_off, mut cache_diverged) = (0, 0, 0);
    let termination = CuddErrorType::Termination as i32;
    for case in 0..total {
        let k = gen_case(salt, case);
        let mut r = RSide::with_sizes(N as u32, k.slots, 256);
        let ro = run_r(&mut r, &k.garbage, &k.tf, &k.tg);
        let correct = ro.null || ro.values == expected(&k);
        let counters = r.counters();
        let cache_stats = r.soft_counters().cache_stats();
        let dc = r.debug_check();
        let check_zero_ref = r.check_zero_ref();
        let r_state = SoftRuleState { counters, cache_stats, debug_check: dc, check_zero_ref };
        let tag = format!("case {} (slots {}, F {})", case, k.slots, if case % 2 == 0 { "zero" } else { "random" });
        assert!(correct, "Rust returned wrong values, {}", tag);
        let Some(c_line) = &c_lines[case as usize] else {
            /* C crashed (segfault after a failed constant in Minus's
            ** terminal case): the port must report the failure. */
            assert!(c_crashed.contains(&case));
            assert!(ro.null && ro.error == termination, "C crashes; Rust must return NULL, {}", tag);
            /* C's cuddUniqueConst counts the new key before cuddAllocNode
            ** fails, so the constant table's key count is one too high
            ** afterwards (the port is faithful; C would report the same if
            ** it did not crash). Counted, not hidden. */
            if dc != 0 {
                crash_keys_off += 1;
            }
            continue;
        };
        /* DebugCheck is part of the compared line: the same cuddUniqueConst
        ** key-count defect also shows up where C survives (a failed constant
        ** deep inside the negation, after which C continues). */
        if dc != 0 {
            both_keys_off += 1;
        }
        let (c_line, c_state) = c_line.split_once('|').unwrap();
        let c_state = state_from_text(c_state);
        let c_soft = c_line.split(' ').nth(4) == Some("1");
        let c_correct = c_line.split(' ').nth(6) == Some("1");
        assert!(c_correct, "C returned wrong values, {}", tag);
        if c_soft || ro.soft {
            soft += 1;
            continue;
        }
        /* Strict: NULL status, DagSize, error code, callback calls, values,
        ** DebugCheck. */
        let r_line = summary(&ro, correct, dc);
        assert_eq!(c_line, r_line, "C vs Rust (null dag error calls soft values correct debugcheck), {}", tag);
        /* Hard counters under the shared soft-counter rule: C's computed
        ** table hashes heap addresses, so a recomputation on one side can
        ** change keys/dead/slots while every result is the same. */
        match check_counters_soft_states(&c_state, &r_state) {
            Ok(false) => {}
            Ok(true) => {
                cache_diverged += 1;
                eprintln!(
                    "soft-counter rule applied, {}: cache C {:?} Rust {:?}, slots C {} Rust {}, CheckZeroRef {}",
                    tag, c_state.cache_stats, r_state.cache_stats, c_state.counters.slots, r_state.counters.slots,
                    r_state.check_zero_ref
                );
            }
            Err(e) => panic!("{}, {}", e, tag),
        }
        compared += 1;
        if ro.calls > 0 {
            fired += 1;
        }
        if ro.null {
            null_results += 1;
        } else if ro.error == termination {
            /* Terminated, yet finished with the right result: C went on
            ** after the NULL from the negation. */
            continued += 1;
        }
    }
    eprintln!(
        "minus_termination_g3: {} cases compared with C ({} reached the callback, {} finished correct with \
         CUDD_TERMINATION set, {} NULL); {} cases where C segfaults (Rust returns NULL; {} of them with \
         cuddUniqueConst's key count off by one); {} compared cases where C and Rust both report that key \
         count in DebugCheck; {} compared cases with counters accepted under the soft-counter rule (cache \
         statistics differ); {} cases whose miss count reaches a give-up check point, checked for correctness only",
        compared, fired, continued, null_results, c_crashed.len(), crash_keys_off, both_keys_off, cache_diverged, soft
    );
    assert!(continued > 0, "no case exercised the terminated-negation path");
}
