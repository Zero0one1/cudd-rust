//! Stress regimes over the generic [`Dd`] interface.
//!
//! * [`limit_run`]: a workload under a node / memory / termination limit
//!   that makes an operation fail midway; then release everything, check
//!   references and consistency, lift the limit and run it again. Run on C
//!   and Rust, the [`Outcome`]s must be equal (deterministic regime).
//! * [`timeout_run`]: the same with a time limit and a timeout handler.
//!   Not deterministic, so each side is checked against oracles only.
//! * [`fingerprint`]: an order-independent semantic summary of functions
//!   (minterm counts plus evaluation on sampled assignments).

use cudd::CuddReorderingType;

use super::dd::{Dd, Snap};
use super::work::{run_named, Fail, Id, Rng, Vm};

/// A limit that makes operations fail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limit {
    None,
    /// `Cudd_SetMaxLive(n)`.
    MaxLive(u32),
    /// `Cudd_SetMaxMemory(memory in use after setup + extra)`.
    MaxMemExtra(usize),
    /// Termination callback returning true from its k-th call on.
    Terminate(u64),
}

#[derive(Clone, Debug)]
pub struct LimitSpec {
    pub workload: String,
    pub limit: Limit,
    pub slots: u32,
    pub cache: u32,
    pub max_cache_hard: Option<u32>,
    pub autodyn: Option<(CuddReorderingType, u32)>,
    /// Per-operation counters in the outcome (strong lockstep check).
    pub trace: bool,
}

impl LimitSpec {
    pub fn new(workload: &str, limit: Limit) -> LimitSpec {
        LimitSpec {
            workload: workload.to_string(),
            limit,
            slots: cudd::CUDD_UNIQUE_SLOTS,
            cache: cudd::CUDD_CACHE_SLOTS,
            max_cache_hard: None,
            autodyn: None,
            trace: true,
        }
    }
}

/// Everything observable about a [`limit_run`].
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub mem_at_setup: usize,
    pub fail: Option<Fail>,
    /// Counters, `Cudd_CheckZeroRef`, `DebugCheck|CheckKeys` and their
    /// printout after the failed run released all its references.
    pub after_fail: Option<(Snap, i32, i32, String)>,
    /// Second run without the limit: summary of the outputs or failure.
    pub retry: Result<Vec<String>, Fail>,
    pub final_counters: crate::Counters,
    pub final_zero_ref: i32,
    pub final_debug: i32,
    pub final_debug_text: String,
    pub node_count: i64,
    pub trace: Vec<String>,
}

const BIG_MEMORY: usize = 1 << 30;

/// Runs `spec` on one side.
pub fn limit_run<D: Dd>(spec: &LimitSpec) -> Outcome {
    let dd = D::init(0, spec.slots, spec.cache, BIG_MEMORY);
    let mut vm = Vm::new(dd);
    if spec.trace {
        vm.trace = Some(Vec::new());
    }
    if let Some(n) = spec.max_cache_hard {
        vm.dd.set_max_cache_hard(n);
    }
    if let Some((m, next)) = spec.autodyn {
        vm.dd.autodyn(m, next);
    }
    let mem_at_setup = vm.dd.mem();
    match spec.limit {
        Limit::None => {}
        Limit::MaxLive(n) => vm.dd.set_max_live(n),
        Limit::MaxMemExtra(m) => {
            vm.dd.set_max_memory(mem_at_setup + m);
        }
        Limit::Terminate(k) => vm.dd.terminate_after(Some(k)),
    }
    let first = run_named(&mut vm, &spec.workload);
    let mut fail = None;
    let mut after_fail = None;
    vm.release_all();
    if let Err(e) = first {
        fail = Some(e);
        let snap = vm.dd.snap();
        let zr = vm.dd.check_zero_ref();
        let (dc, text) = vm.dd.debug_check_text();
        after_fail = Some((snap, zr, dc, text));
    }
    // Lift the limit and run again in the same manager.
    match spec.limit {
        Limit::None => {}
        Limit::MaxLive(_) => vm.dd.set_max_live(u32::MAX),
        Limit::MaxMemExtra(_) => {
            vm.dd.set_max_memory(usize::MAX);
        }
        Limit::Terminate(_) => vm.dd.terminate_after(None),
    }
    vm.dd.clear_err();
    let retry = run_named(&mut vm, &spec.workload).map(|(ids, n)| vm.summary(&ids, n));
    vm.release_all();
    let final_zero_ref = vm.dd.check_zero_ref();
    let (final_debug, final_debug_text) = vm.dd.debug_check_text();
    let node_count = vm.dd.node_count();
    Outcome {
        mem_at_setup,
        fail,
        after_fail,
        retry,
        final_counters: vm.dd.counters(),
        final_zero_ref,
        final_debug,
        final_debug_text,
        node_count,
        trace: vm.trace.take().unwrap_or_default(),
    }
}

/// True if the `DebugCheck`/`CheckKeys` printout reports nothing but a
/// drift of the constant table's key count: the signature of the C bug in
/// `cuddUniqueConst` (cuddTable.c:1570-1574 increments `keys` and
/// `constants.keys` before `cuddAllocNode`, and does not undo it when the
/// allocation fails because of a node/memory limit, a termination callback
/// or a timeout). The port reproduces it faithfully.
pub fn only_unique_const_drift(text: &str) -> bool {
    let bad: Vec<&str> =
        text.lines().filter(|l| l.contains("Error") || l.contains("Wrong") || l.contains("wrong")).collect();
    !bad.is_empty() && bad.iter().all(|l| l.contains("in constants") || l.contains("constant table"))
}

/// Oracle checks of one [`Outcome`] (independent of the other side).
/// Returns `Ok(true)` if the manager is inconsistent only by the known C
/// `cuddUniqueConst` key drift (see [`only_unique_const_drift`]).
pub fn check_outcome(o: &Outcome, reference: Option<&Vec<String>>) -> Result<bool, String> {
    let mut drift = false;
    if let Some((_, zr, dc, text)) = &o.after_fail {
        if *zr != 0 {
            return Err(format!("{} references left after the failed run", zr));
        }
        if *dc != 0 {
            if !only_unique_const_drift(text) {
                return Err(format!("DebugCheck/CheckKeys {} after the failed run:\n{}", dc, text));
            }
            drift = true;
        }
    }
    if o.final_zero_ref != 0 {
        return Err(format!("final CheckZeroRef {}", o.final_zero_ref));
    }
    if o.final_debug != 0 {
        if !only_unique_const_drift(&o.final_debug_text) {
            return Err(format!("final DebugCheck {}:\n{}", o.final_debug, o.final_debug_text));
        }
        drift = true;
    }
    match (&o.retry, reference) {
        (Err(e), _) => Err(format!("retry without limit failed: {:?}", e)),
        (Ok(s), Some(r)) if s != r => Err(format!("retry result {:?} differs from the unlimited reference {:?}", s, r)),
        _ => Ok(drift),
    }
}

/// First difference between two traces, for messages.
pub fn first_trace_diff(a: &[String], b: &[String]) -> Option<(usize, String, String)> {
    let n = a.len().max(b.len());
    (0..n).find_map(|i| {
        let x = a.get(i).cloned().unwrap_or_default();
        let y = b.get(i).cloned().unwrap_or_default();
        (x != y).then_some((i, x, y))
    })
}

/// Compares the outcomes of C and Rust; on a difference, names the first
/// differing trace line.
pub fn compare_outcomes(c: &Outcome, r: &Outcome) -> Result<(), String> {
    if c == r {
        return Ok(());
    }
    if let Some((i, x, y)) = first_trace_diff(&c.trace, &r.trace) {
        return Err(format!("trace line {}: C `{}` Rust `{}`", i, x, y));
    }
    let mut cc = c.clone();
    let mut rr = r.clone();
    cc.trace.clear();
    rr.trace.clear();
    Err(format!("outcomes differ:\n  C    {:?}\n  Rust {:?}", cc, rr))
}

/* ------------------------------------------------------------------------ */
/* Order-independent fingerprints                                           */
/* ------------------------------------------------------------------------ */

/// Minterm count over `nvars` and the values on 64 sampled assignments of
/// each function: does not depend on the variable order.
pub fn fingerprint<D: Dd>(vm: &mut Vm<D>, ids: &[Id], nvars: i32, seed: u64) -> Vec<String> {
    let mut rng = Rng::new(seed);
    let rows: Vec<Vec<i32>> = (0..64).map(|_| (0..nvars.max(1)).map(|_| (rng.next() & 1) as i32).collect()).collect();
    ids.iter()
        .map(|&a| {
            let m = vm.minterm(a, nvars);
            let bits: String = rows.iter().map(|row| if vm.eval(a, row) { '1' } else { '0' }).collect();
            format!("{:e}/{}", m, bits)
        })
        .collect()
}

/* ------------------------------------------------------------------------ */
/* Timeouts                                                                 */
/* ------------------------------------------------------------------------ */

#[derive(Clone, Debug)]
pub struct TimeoutOutcome {
    pub fail: Option<Fail>,
    pub handler_calls: u64,
    pub elapsed_ms: u128,
    pub fingerprint: Vec<String>,
    /// The manager showed the known C `cuddUniqueConst` key drift.
    pub const_drift: bool,
}

/// Runs `workload` with a `ms` time limit and a counting timeout handler,
/// checks the manager after a timeout, then lifts the limit and runs the
/// workload again. Returns the outcome and the fingerprint of the retry.
pub fn timeout_run<D: Dd>(
    workload: &str,
    ms: u64,
    autodyn: Option<(CuddReorderingType, u32)>,
    seed: u64,
) -> Result<TimeoutOutcome, String> {
    let dd = D::init(0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, BIG_MEMORY);
    let mut vm = Vm::new(dd);
    vm.dd.count_timeouts();
    if let Some((m, next)) = autodyn {
        vm.dd.autodyn(m, next);
    }
    vm.dd.reset_start_time();
    vm.dd.set_time_limit(ms);
    let t0 = std::time::Instant::now();
    let first = run_named(&mut vm, workload);
    let elapsed_ms = t0.elapsed().as_millis();
    vm.release_all();
    let fail = first.err();
    if let Some(f) = &fail {
        if f.code != cudd::CuddErrorType::TimeoutExpired as i32 {
            return Err(format!("{}: failure {:?} is not a timeout", D::NAME, f));
        }
    }
    let zr = vm.dd.check_zero_ref();
    let (dc, text) = vm.dd.debug_check_text();
    let drift = dc != 0 && only_unique_const_drift(&text);
    if zr != 0 || (dc != 0 && !drift) {
        return Err(format!("{}: after timeout {:?}: CheckZeroRef {} DebugCheck {}:\n{}", D::NAME, fail, zr, dc, text));
    }
    let handler_calls = vm.dd.timeout_calls();
    vm.dd.unset_time_limit();
    vm.dd.clear_err();
    let (ids, n) = run_named(&mut vm, workload).map_err(|e| format!("{}: retry failed {:?}", D::NAME, e))?;
    let fp = fingerprint(&mut vm, &ids, n, seed);
    vm.release_all();
    let zr = vm.dd.check_zero_ref();
    let (dc, text) = vm.dd.debug_check_text();
    if zr != 0 || (dc != 0 && !only_unique_const_drift(&text)) {
        return Err(format!("{}: final CheckZeroRef {} DebugCheck {}:\n{}", D::NAME, zr, dc, text));
    }
    Ok(TimeoutOutcome { fail, handler_calls, elapsed_ms, fingerprint: fp, const_drift: drift })
}

/// Reference fingerprint of a workload (no limits, no reordering).
pub fn reference_fingerprint<D: Dd>(workload: &str, seed: u64) -> Vec<String> {
    let dd = D::init(0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, BIG_MEMORY);
    let mut vm = Vm::new(dd);
    let (ids, n) = run_named(&mut vm, workload).expect("reference run");
    let fp = fingerprint(&mut vm, &ids, n, seed);
    vm.release_all();
    fp
}

/// Reference summary (`DagSize:minterms` per output) of a workload.
pub fn reference_summary<D: Dd>(workload: &str) -> Vec<String> {
    let dd = D::init(0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, BIG_MEMORY);
    let mut vm = Vm::new(dd);
    let (ids, n) = run_named(&mut vm, workload).expect("reference run");
    let s = vm.summary(&ids, n);
    vm.release_all();
    s
}
