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
    /// See [`Vm::storm`].
    pub storm: Option<u32>,
    /// Per-operation counters in the outcome (strong lockstep check).
    pub trace: bool,
    /// Also `Cudd_DagSize` of every result in the trace.
    pub trace_dag: bool,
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
            storm: None,
            trace: true,
            trace_dag: false,
        }
    }
}

/// Everything observable about a [`limit_run`].
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub mem_at_setup: usize,
    pub fail: Option<Fail>,
    /// Counters, `Cudd_CheckZeroRef`, `DebugCheck|CheckKeys` and their
    /// printout, and [`Dd::unreachable_live`] after the failed run released
    /// all its references.
    pub after_fail: Option<(Snap, i32, i32, String, i64)>,
    /// Second run without the limit: summary of the outputs or failure.
    pub retry: Result<Vec<String>, Fail>,
    pub final_counters: crate::Counters,
    pub final_zero_ref: i32,
    pub final_debug: i32,
    pub final_debug_text: String,
    pub final_unreachable: i64,
    pub node_count: i64,
    pub trace: Vec<String>,
    /// Computed-table look-ups and hits after every traced operation; not
    /// compared by [`compare_outcomes`] (see [`cache_divergence`]).
    pub cache: Vec<(f64, f64)>,
}

const BIG_MEMORY: usize = 1 << 30;

/// Runs `spec` on one side.
pub fn limit_run<D: Dd>(spec: &LimitSpec) -> Outcome {
    let dd = D::init(0, spec.slots, spec.cache, BIG_MEMORY);
    let mut vm = Vm::new(dd);
    if spec.trace {
        vm.trace = Some(Vec::new());
    }
    vm.trace_dag = spec.trace_dag;
    vm.storm = spec.storm;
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
        let un = vm.dd.unreachable_live();
        after_fail = Some((snap, zr, dc, text, un));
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
    let final_unreachable = vm.dd.unreachable_live();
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
        final_unreachable,
        node_count,
        trace: vm.trace.take().unwrap_or_default(),
        cache: std::mem::take(&mut vm.cache_trace),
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

/// True for the linear-sifting methods, after which the projection
/// functions are no longer single nodes, so that `Cudd_CheckZeroRef` counts
/// their other nodes (C and Rust alike). Leaks are then checked with
/// [`Dd::unreachable_live`] only.
pub fn is_linear(m: Option<CuddReorderingType>) -> bool {
    matches!(m, Some(CuddReorderingType::Linear | CuddReorderingType::LinearConverge))
}

/// Oracle checks of one [`Outcome`] (independent of the other side).
/// Returns `Ok(true)` if the manager is inconsistent only by the known C
/// `cuddUniqueConst` key drift (see [`only_unique_const_drift`]). `linear`:
/// see [`is_linear`].
pub fn check_outcome(o: &Outcome, reference: Option<&Vec<String>>, linear: bool) -> Result<bool, String> {
    let mut drift = false;
    if let Some((_, zr, dc, text, un)) = &o.after_fail {
        if *un != 0 || (*zr != 0 && !linear) {
            return Err(format!("references left after the failed run: CheckZeroRef {}, unreachable live nodes {}", zr, un));
        }
        if *dc != 0 {
            if !only_unique_const_drift(text) {
                return Err(format!("DebugCheck/CheckKeys {} after the failed run:\n{}", dc, text));
            }
            drift = true;
        }
    }
    if o.final_unreachable != 0 || (o.final_zero_ref != 0 && !linear) {
        return Err(format!("final CheckZeroRef {}, unreachable live nodes {}", o.final_zero_ref, o.final_unreachable));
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

/// The first traced operation after which C's and the port's computed-table
/// statistics differ, if that is no later than the first difference of the
/// traces (or of the outcomes, when the traces agree).
///
/// C hashes node pointers (and operator function pointers) into its computed
/// table, the port hashes pseudo-addresses: an entry one side overwrites
/// in a collision can still be a hit on the other. From then on, the number
/// of cache misses differs, and with it every check keyed to it:
/// `checkWhetherToGiveUp` polls the termination callback and the clock only
/// when `cacheMisses & CUDD_CHECK_MASK == 0` (cuddInt.h:1037), and
/// `cuddUniqueInter` when `cacheMisses & 0x1ffff == 0` (cuddTable.c:1138);
/// a recomputation also re-creates nodes (keys, dead, GC timing). Seen at
/// `CUDD_DIFFTEST_SALT=86002`: `mixed:10:250:49841` with a termination
/// callback, C's `Cudd_addExistAbstract` insertion at operation 74 overwrote
/// an entry, the port found an `Cudd_addMaximum` result at operation 116 that
/// C had lost, and C's 2048-miss poll came one look-up earlier (inside
/// `Cudd_IndicesToCube`, operation 221, instead of 222). C itself is
/// reproducible (same binary, any heap/ASLR placement: only differences of
/// addresses enter the collisions), so this is not clock-dependent, but it is
/// a property of C's memory layout, not of the algorithm.
pub fn cache_divergence(c: &Outcome, r: &Outcome) -> Option<usize> {
    let d = c.cache.iter().zip(&r.cache).position(|(x, y)| x != y)?;
    let t = first_trace_diff(&c.trace, &r.trace).map_or(usize::MAX, |(i, _, _)| i);
    (d <= t).then_some(d)
}

/// [`compare_outcomes`], tolerating a difference that follows a divergence
/// of the computed tables ([`cache_divergence`]); the caller still applies
/// the per-side oracles ([`check_outcome`]). Returns `Ok(Some(op))` for a
/// tolerated difference.
pub fn compare_outcomes_or_cache(c: &Outcome, r: &Outcome) -> Result<Option<usize>, String> {
    match compare_outcomes(c, r) {
        Ok(()) => Ok(None),
        Err(e) => match cache_divergence(c, r) {
            Some(d) => Ok(Some(d)),
            None => Err(e),
        },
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
    let no_cache = |o: &Outcome| Outcome { cache: Vec::new(), ..o.clone() };
    if no_cache(c) == no_cache(r) {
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
    /// Per fingerprint entry: the function depends on the variable order
    /// (`Vm::order_dep`, a constrain/restrict result or computed from one).
    pub order_dep: Vec<bool>,
    /// The retry failed: only possible through a limit operation
    /// (`CUDD_TOO_MANY_NODES`) when automatic reordering left a different
    /// order than the reference run had; `fingerprint` is then empty.
    pub retry_fail: Option<Fail>,
    /// Manager state the retry starts from: failure of the limited run,
    /// keys, dead, GCs, reorderings, size, variable order and the next
    /// reordering threshold. Equal on both sides => the retries are
    /// deterministic replays of each other (lockstep).
    pub state: String,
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
    let sn = vm.dd.snap();
    let (perm, next) = vm.dd.order_state();
    let state = format!(
        "{:?} k{} d{} g{} r{} s{} {:?} next{}",
        fail, sn.keys, sn.dead, sn.gcs, sn.reorderings, sn.size, perm, next
    );
    let (fp, order_dep, retry_fail) = match run_named(&mut vm, workload) {
        Ok((ids, n)) => {
            let dep = ids.iter().map(|i| vm.order_dep.contains(i)).collect();
            (fingerprint(&mut vm, &ids, n, seed), dep, None)
        }
        Err(e) if autodyn.is_some() && e.code == cudd::CuddErrorType::TooManyNodes as i32 => (Vec::new(), Vec::new(), Some(e)),
        Err(e) => return Err(format!("{}: retry failed {:?}", D::NAME, e)),
    };
    vm.release_all();
    let zr = vm.dd.check_zero_ref();
    let (dc, text) = vm.dd.debug_check_text();
    if zr != 0 || (dc != 0 && !only_unique_const_drift(&text)) {
        return Err(format!("{}: final CheckZeroRef {} DebugCheck {}:\n{}", D::NAME, zr, dc, text));
    }
    Ok(TimeoutOutcome { fail, handler_calls, elapsed_ms, fingerprint: fp, order_dep, retry_fail, state, const_drift: drift })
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

/* ------------------------------------------------------------------------ */
/* Cudd_addNonSimCompose with reordering inside the recursion (Rust only)   */
/* ------------------------------------------------------------------------ */

/// Random 0-1 ADD over `n` variables built from BDD operations.
fn rand_bdd(dd: &mut cudd::DdManager, rng: &mut super::work::Rng, n: i32) -> cudd::DdNode {
    let mut f = dd.read_one().not();
    dd.ref_(f);
    for _ in 0..3 {
        let mut c = dd.read_one();
        dd.ref_(c);
        for _ in 0..3 {
            let v = dd.bdd_ith_var(rng.below(n as usize) as i32).unwrap();
            let lit = if rng.below(2) == 0 { v } else { v.not() };
            let t = dd.bdd_and(c, lit).unwrap();
            dd.ref_(t);
            dd.recursive_deref(c);
            c = t;
        }
        let t = dd.bdd_or(f, c).unwrap();
        dd.ref_(t);
        dd.recursive_deref(f);
        dd.recursive_deref(c);
        f = t;
    }
    f
}

fn rand_bdd_odd(dd: &mut cudd::DdManager, rng: &mut super::work::Rng, n: i32) -> cudd::DdNode {
    let mut f = dd.read_one().not();
    dd.ref_(f);
    for _ in 0..3 {
        let mut c = dd.read_one();
        dd.ref_(c);
        for _ in 0..2 {
            let v = dd.bdd_ith_var(1 + 2 * rng.below(n as usize / 2) as i32).unwrap();
            let lit = if rng.below(2) == 0 { v } else { v.not() };
            let t = dd.bdd_and(c, lit).unwrap();
            dd.ref_(t);
            dd.recursive_deref(c);
            c = t;
        }
        let t = dd.bdd_or(f, c).unwrap();
        dd.ref_(t);
        dd.recursive_deref(f);
        dd.recursive_deref(c);
        f = t;
    }
    f
}

fn add_value(dd: &mut cudd::DdManager, f: cudd::DdNode, x: &[i32]) -> f64 {
    let c = dd.eval(f, x);
    dd.v(c)
}

/// Outcome of [`nonsim_compose_rust`].
#[derive(Clone, Debug, Default)]
pub struct NonSimOutcome {
    pub calls: usize,
    /// Results that differ from the pointwise composition.
    pub wrong: usize,
    /// NULL results, with their error codes.
    pub nulls: Vec<cudd::CuddErrorType>,
    pub reorderings: u32,
    pub debug_check: i32,
    pub zero_ref: i32,
}

/// Rust only: `Cudd_addNonSimCompose` with automatic reordering armed so
/// that it fires inside the `Cudd_addIthVar` call that
/// `cuddAddNonSimComposeRecur` makes in the middle of its recursion (C bug:
/// that call consumes the `reordered` flag, the recursion continues with a
/// stale order and C can pass a cleared vector entry, NULL, to
/// `cuddAddIteRecur` and crash). The vectors are non-interacting (the
/// replacements of the even variables depend on odd ones only), so every
/// result is checked pointwise against f(vector(x)).
pub fn nonsim_compose_rust(seed: u64, calls: usize, next: u32) -> NonSimOutcome {
    let n = 8i32;
    let mut dd = cudd::DdManager::init(n as u32, 0, 256, 1 << 16, 0).unwrap();
    dd.set_stderr(Box::new(std::io::sink()));
    let mut rng = super::work::Rng::new(seed);
    let mut o = NonSimOutcome { calls, ..Default::default() };
    for _ in 0..calls {
        dd.autodyn_disable();
        // f = sum of three 0-1 ADDs (values 0..3)
        let mut f = dd.add_const(0.0).unwrap();
        dd.ref_(f);
        for _ in 0..3 {
            let b = rand_bdd(&mut dd, &mut rng, n);
            let a = dd.bdd_to_add(b).unwrap();
            dd.ref_(a);
            dd.recursive_deref(b);
            let t = dd.add_apply(cudd::DdAop::Plus, f, a).unwrap();
            dd.ref_(t);
            dd.recursive_deref(f);
            dd.recursive_deref(a);
            f = t;
        }
        // Substituted variables: the even ones; replacements depend on the
        // odd ones only (non-interacting, so the composition order does not
        // matter).
        let mut vector = Vec::new();
        for i in 0..n {
            let v = if i % 2 == 0 {
                let b = rand_bdd_odd(&mut dd, &mut rng, n);
                let a = dd.bdd_to_add(b).unwrap();
                dd.ref_(a);
                dd.recursive_deref(b);
                a
            } else {
                let a = dd.add_ith_var(i).unwrap();
                dd.ref_(a);
                a
            };
            vector.push(v);
        }
        dd.autodyn_enable(cudd::CuddReorderingType::Sift);
        let live = dd.read_keys() - dd.read_dead();
        dd.set_next_reordering(live + next);
        match dd.add_non_sim_compose(f, &vector) {
            None => {
                o.nulls.push(dd.read_error_code());
                dd.clear_error_code();
            }
            Some(r) => {
                dd.ref_(r);
                for a in 0..(1usize << n) {
                    let x: Vec<i32> = (0..n).map(|i| ((a >> i) & 1) as i32).collect();
                    let y: Vec<i32> = vector.iter().map(|&g| add_value(&mut dd, g, &x) as i32).collect();
                    if add_value(&mut dd, r, &x) != add_value(&mut dd, f, &y) {
                        o.wrong += 1;
                        break;
                    }
                }
                dd.recursive_deref(r);
            }
        }
        dd.recursive_deref(f);
        for g in vector {
            dd.recursive_deref(g);
        }
    }
    o.reorderings = dd.read_reorderings();
    o.debug_check = dd.debug_check();
    o.zero_ref = dd.check_zero_ref();
    o
}
