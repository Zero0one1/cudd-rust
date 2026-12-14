//! V-audit: deterministic differential tests of the rare paths of the core
//! (cuddTable.c, cuddRef.c, cuddCache.c, cuddReorder.c, cuddAPI.c limits):
//! node and memory limits (`maxLive`, `maxmemhard`), small `maxMemory`
//! (loose-up-to, `maxmem` and the GC fraction changes, death-row
//! shrinking), garbage collection disabled, dead counting on, automatic
//! reordering with unusual settings (method NONE, tiny thresholds,
//! `maxReorderings`, randomised thresholds), termination requested during
//! a reordering, table growth (`Cudd_Reserve`, new variables at a level,
//! ZDD variables) and hook lists modified by running hooks.
//!
//! Each scenario runs in lockstep on the C library and on the port. After
//! every step the error code, the hard counters (keys, dead, minDead, slots,
//! GC count, peak node count, size, order), the node count, the reordering
//! threshold and count, `memused`, the cache size and the ZDD node count must
//! agree, as long as the cache statistics agree (C hashes real addresses, so
//! once hits differ the counters may drift: then only results, DebugCheck and
//! CheckZeroRef are compared, the shared soft-counter rule). Node results are
//! compared by DagSize and by value on sample assignments.
//!
//! `CUDD_DIFFTEST_SALT` / `CUDD_DIFFTEST_SCALE` change and multiply the
//! random scenarios.

use std::os::raw::{c_char, c_int, c_uint, c_void};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use cudd::{CuddHookType, CuddReorderingType, DdManager};
use difftest::{assignments, ffi, CSide, Op, OpResult, RSide, Rng};

type CMgr = *mut ffi::DdManager;
type CNode = *mut ffi::DdNode;
type CHook = unsafe extern "C" fn(CMgr, *const c_char, *mut c_void) -> c_int;

extern "C" {
    fn Cudd_SetMaxLive(dd: CMgr, max_live: c_uint);
    fn Cudd_SetMaxMemory(dd: CMgr, max_memory: usize) -> usize;
    fn Cudd_SetMinHit(dd: CMgr, hr: c_uint);
    fn Cudd_SetLooseUpTo(dd: CMgr, lut: c_uint);
    fn Cudd_DisableGarbageCollection(dd: CMgr);
    fn Cudd_EnableGarbageCollection(dd: CMgr);
    fn Cudd_TurnOnCountDead(dd: CMgr);
    fn Cudd_TurnOffCountDead(dd: CMgr);
    fn Cudd_AutodynEnable(dd: CMgr, method: c_int);
    fn Cudd_AutodynDisable(dd: CMgr);
    fn Cudd_ReorderingStatus(dd: CMgr, method: *mut c_int) -> c_int;
    fn Cudd_SetNextReordering(dd: CMgr, next: c_uint);
    fn Cudd_ReadNextReordering(dd: CMgr) -> c_uint;
    fn Cudd_SetMaxReorderings(dd: CMgr, mr: c_uint);
    fn Cudd_SetOrderRandomization(dd: CMgr, factor: c_uint);
    fn Cudd_SetMaxGrowth(dd: CMgr, mg: f64);
    fn Cudd_ClearErrorCode(dd: CMgr);
    fn Cudd_Reserve(dd: CMgr, amount: c_int) -> c_int;
    fn Cudd_bddAndLimit(dd: CMgr, f: CNode, g: CNode, limit: c_uint) -> CNode;
    fn Cudd_ReduceHeap(dd: CMgr, method: c_int, minsize: c_int) -> c_int;
    fn Cudd_CheckKeys(dd: CMgr) -> c_int;
    fn Cudd_zddReduceHeap(dd: CMgr, method: c_int, minsize: c_int) -> c_int;
    fn Cudd_zddIthVar(dd: CMgr, i: c_int) -> CNode;
    fn Cudd_zddReadNodeCount(dd: CMgr) -> std::os::raw::c_long;
    fn Cudd_RecursiveDerefZdd(dd: CMgr, n: CNode);
    fn Cudd_AddHook(dd: CMgr, f: CHook, where_: c_int) -> c_int;
    fn Cudd_RemoveHook(dd: CMgr, f: CHook, where_: c_int) -> c_int;
    fn Cudd_RegisterTerminationCallback(
        dd: CMgr,
        cb: Option<unsafe extern "C" fn(*const c_void) -> c_int>,
        arg: *mut c_void,
    );
    fn Cudd_UnregisterTerminationCallback(dd: CMgr);
}

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

/// The scenario tests share the termination/hook statics below.
static LOCK: Mutex<()> = Mutex::new(());

/* ------------------------------------------------------------------------ */
/* Control steps                                                            */
/* ------------------------------------------------------------------------ */

/// A step of a scenario: a BDD operation of the shared harness or a
/// control call. Limits given as `Rel*` are relative to the current state
/// (computed on each side from its own counters, which agree while the run
/// is strict).
#[derive(Clone, Copy, Debug)]
enum Step {
    Op(Op),
    /// `Cudd_SetMaxLive(live + n)`.
    RelMaxLive(u32),
    /// `Cudd_SetMaxLive(~0)`.
    NoMaxLive,
    /// `Cudd_SetMaxMemory(memused + n)`.
    RelMaxMemory(usize),
    /// `Cudd_SetMaxMemory(~0)`.
    NoMaxMemory,
    SetMinHit(u32),
    SetLooseUpTo(u32),
    DisableGc,
    EnableGc,
    CountDead(bool),
    Autodyn(Option<CuddReorderingType>),
    /// `Cudd_SetNextReordering(keys + n)`.
    RelNextReordering(u32),
    MaxReorderings(u32),
    Randomize(u32),
    MaxGrowth(f64),
    ClearError,
    Reserve(i32),
    AndLimit(usize, usize, u32),
    ReduceHeap(CuddReorderingType, i32),
    /// `Cudd_zddIthVar(i)` followed by `Cudd_RecursiveDerefZdd` of the
    /// result after `Cudd_Ref` (grows the ZDD tables).
    ZddVar(i32),
    /// Arms the termination callback from the next pre-reordering hook on.
    ArmTerminationAtReorder,
}

/// What both sides report after a step.
#[derive(Clone, Debug, PartialEq)]
struct Snap {
    result: String,
    error: i32,
    counters: difftest::Counters,
    node_count: i64,
    next_dyn: u32,
    reorderings: u32,
    autodyn: i32,
    memused: usize,
    cache_slots: u32,
    zdd_nodes: i64,
}

/* ---- termination from a pre-reordering hook (C and Rust statics) ---- */

static C_ARMED: AtomicBool = AtomicBool::new(false);
static C_ARM_ON_REORDER: AtomicBool = AtomicBool::new(false);
static R_ARMED: AtomicBool = AtomicBool::new(false);
static R_ARM_ON_REORDER: AtomicBool = AtomicBool::new(false);

unsafe extern "C" fn c_term(_arg: *const c_void) -> c_int {
    C_ARMED.load(Ordering::SeqCst) as c_int
}

unsafe extern "C" fn c_arm_hook(_dd: CMgr, _s: *const c_char, _d: *mut c_void) -> c_int {
    if C_ARM_ON_REORDER.load(Ordering::SeqCst) {
        C_ARMED.store(true, Ordering::SeqCst);
    }
    1
}

fn r_arm_hook(_dd: &mut DdManager, _s: &str, _d: usize) -> i32 {
    if R_ARM_ON_REORDER.load(Ordering::SeqCst) {
        R_ARMED.store(true, Ordering::SeqCst);
    }
    1
}

fn c_snap(c: &CSide, result: String) -> Snap {
    let dd = c.dd;
    // SAFETY: read-only accessors of a live manager.
    unsafe {
        let mut m: c_int = 0;
        Snap {
            result,
            error: ffi::Cudd_ReadErrorCode(dd),
            counters: c.counters(),
            node_count: ffi::Cudd_ReadNodeCount(dd) as i64,
            next_dyn: Cudd_ReadNextReordering(dd),
            reorderings: ffi::Cudd_ReadReorderings(dd),
            autodyn: Cudd_ReorderingStatus(dd, &mut m),
            memused: ffi::Cudd_ReadMemoryInUse(dd),
            cache_slots: ffi::Cudd_ReadCacheSlots(dd),
            zdd_nodes: Cudd_zddReadNodeCount(dd) as i64,
        }
    }
}

fn r_snap(r: &mut RSide, result: String) -> Snap {
    let counters = r.counters();
    let dd = &mut r.dd;
    Snap {
        result,
        error: dd.read_error_code() as i32,
        counters,
        node_count: dd.read_node_count(),
        next_dyn: dd.read_next_reordering(),
        reorderings: dd.read_reorderings(),
        autodyn: dd.reordering_status().0,
        memused: dd.read_memory_in_use(),
        cache_slots: dd.read_cache_slots(),
        zdd_nodes: dd.zdd_read_node_count(),
    }
}

/// Runs a control step on the C side; returns a result description.
fn c_ctl(c: &mut CSide, s: &Step) -> String {
    let dd = c.dd;
    // SAFETY: plain C calls on a live manager; pool nodes are referenced.
    unsafe {
        match *s {
            Step::Op(_) => unreachable!(),
            Step::RelMaxLive(n) => {
                let live = ffi::Cudd_ReadKeys(dd) - ffi::Cudd_ReadDead(dd);
                Cudd_SetMaxLive(dd, live + n);
            }
            Step::NoMaxLive => Cudd_SetMaxLive(dd, !0),
            Step::RelMaxMemory(n) => {
                Cudd_SetMaxMemory(dd, ffi::Cudd_ReadMemoryInUse(dd) + n);
            }
            Step::NoMaxMemory => {
                Cudd_SetMaxMemory(dd, !0);
            }
            Step::SetMinHit(h) => Cudd_SetMinHit(dd, h),
            Step::SetLooseUpTo(l) => Cudd_SetLooseUpTo(dd, l),
            Step::DisableGc => Cudd_DisableGarbageCollection(dd),
            Step::EnableGc => Cudd_EnableGarbageCollection(dd),
            Step::CountDead(true) => Cudd_TurnOnCountDead(dd),
            Step::CountDead(false) => Cudd_TurnOffCountDead(dd),
            Step::Autodyn(Some(m)) => Cudd_AutodynEnable(dd, m as c_int),
            Step::Autodyn(None) => Cudd_AutodynDisable(dd),
            Step::RelNextReordering(n) => Cudd_SetNextReordering(dd, ffi::Cudd_ReadKeys(dd) + n),
            Step::MaxReorderings(n) => Cudd_SetMaxReorderings(dd, n),
            Step::Randomize(f) => Cudd_SetOrderRandomization(dd, f),
            Step::MaxGrowth(g) => Cudd_SetMaxGrowth(dd, g),
            Step::ClearError => Cudd_ClearErrorCode(dd),
            Step::Reserve(n) => return Cudd_Reserve(dd, n).to_string(),
            Step::AndLimit(a, b, l) => {
                let len = c.pool.len();
                let (f, g) = (c.pool[a % len], c.pool[b % len]);
                let r = Cudd_bddAndLimit(dd, f, g, l);
                if r.is_null() {
                    return "NULL".into();
                }
                ffi::Cudd_Ref(r);
                c.pool.push(r);
                return format!("node {}", ffi::Cudd_DagSize(r));
            }
            Step::ReduceHeap(m, min) => return Cudd_ReduceHeap(dd, m as c_int, min).to_string(),
            Step::ZddVar(i) => {
                let z = Cudd_zddIthVar(dd, i);
                if z.is_null() {
                    return "NULL".into();
                }
                ffi::Cudd_Ref(z);
                Cudd_RecursiveDerefZdd(dd, z);
            }
            Step::ArmTerminationAtReorder => {
                C_ARMED.store(false, Ordering::SeqCst);
                C_ARM_ON_REORDER.store(true, Ordering::SeqCst);
                Cudd_RegisterTerminationCallback(dd, Some(c_term), std::ptr::null_mut());
                Cudd_AddHook(dd, c_arm_hook, 2);
            }
        }
    }
    String::new()
}

/// Runs a control step on the Rust side; returns a result description.
fn r_ctl(r: &mut RSide, s: &Step) -> String {
    let dd = &mut r.dd;
    match *s {
        Step::Op(_) => unreachable!(),
        Step::RelMaxLive(n) => {
            let live = dd.read_keys() - dd.read_dead();
            dd.set_max_live(live + n);
        }
        Step::NoMaxLive => dd.set_max_live(!0),
        Step::RelMaxMemory(n) => {
            let m = dd.read_memory_in_use() + n;
            dd.set_max_memory(m);
        }
        Step::NoMaxMemory => {
            dd.set_max_memory(!0);
        }
        Step::SetMinHit(h) => dd.set_min_hit(h),
        Step::SetLooseUpTo(l) => dd.set_loose_up_to(l),
        Step::DisableGc => dd.disable_garbage_collection(),
        Step::EnableGc => dd.enable_garbage_collection(),
        Step::CountDead(true) => dd.turn_on_count_dead(),
        Step::CountDead(false) => dd.turn_off_count_dead(),
        Step::Autodyn(Some(m)) => dd.autodyn_enable(m),
        Step::Autodyn(None) => dd.autodyn_disable(),
        Step::RelNextReordering(n) => {
            let k = dd.read_keys() + n;
            dd.set_next_reordering(k)
        }
        Step::MaxReorderings(n) => dd.set_max_reorderings(n),
        Step::Randomize(f) => dd.set_order_randomization(f),
        Step::MaxGrowth(g) => dd.set_max_growth(g),
        Step::ClearError => dd.clear_error_code(),
        Step::Reserve(n) => return dd.reserve(n).to_string(),
        Step::AndLimit(a, b, l) => {
            let len = r.pool.len();
            let (f, g) = (r.pool[a % len], r.pool[b % len]);
            return match r.dd.bdd_and_limit(f, g, l) {
                None => "NULL".into(),
                Some(n) => {
                    r.dd.ref_(n);
                    r.pool.push(n);
                    format!("node {}", r.dd.dag_size(n))
                }
            };
        }
        Step::ReduceHeap(m, min) => return dd.reduce_heap(m, min).to_string(),
        Step::ZddVar(i) => match dd.zdd_ith_var(i) {
            None => return "NULL".into(),
            Some(z) => {
                dd.ref_(z);
                dd.recursive_deref_zdd(z);
            }
        },
        Step::ArmTerminationAtReorder => {
            R_ARMED.store(false, Ordering::SeqCst);
            R_ARM_ON_REORDER.store(true, Ordering::SeqCst);
            dd.register_termination_callback(Box::new(|| R_ARMED.load(Ordering::SeqCst)));
            dd.add_hook(r_arm_hook, CuddHookType::PreReorderingHook);
        }
    }
    String::new()
}

fn describe_c(c: &CSide, res: OpResult<*mut ffi::DdNode>, rows: &[Vec<i32>]) -> String {
    match res {
        OpResult::Node(None) => "NULL".into(),
        OpResult::Node(Some(n)) => format!("node {} {:?}", c.dag_size(n), c.eval_rows(n, rows)),
        OpResult::Scalar(s) => s,
        OpResult::Unit => String::new(),
    }
}

fn describe_r(r: &mut RSide, res: OpResult<cudd::DdNode>, rows: &[Vec<i32>]) -> String {
    match res {
        OpResult::Node(None) => "NULL".into(),
        OpResult::Node(Some(n)) => {
            let d = r.dd.dag_size(n);
            format!("node {} {:?}", d, r.eval_rows(n, rows))
        }
        OpResult::Scalar(s) => s,
        OpResult::Unit => String::new(),
    }
}

/// Manager parameters of a scenario (`Cudd_Init` arguments).
#[derive(Clone, Copy, Debug)]
struct Init {
    vars: u32,
    vars_z: u32,
    slots: u32,
    cache: u32,
    max_memory: usize,
}

/// Outcome of a scenario: number of steps compared strictly, and the step
/// at which the cache statistics first differed (if they did).
struct Outcome {
    strict_steps: usize,
    diverged_at: Option<usize>,
}

fn run_scenario(name: &str, init: Init, steps: &[Step]) -> Outcome {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    C_ARMED.store(false, Ordering::SeqCst);
    C_ARM_ON_REORDER.store(false, Ordering::SeqCst);
    R_ARMED.store(false, Ordering::SeqCst);
    R_ARM_ON_REORDER.store(false, Ordering::SeqCst);
    // SAFETY: plain C call; the manager is freed by CSide's Drop.
    let cdd = unsafe { ffi::Cudd_Init(init.vars, init.vars_z, init.slots, init.cache, init.max_memory) };
    assert!(!cdd.is_null());
    let mut c = CSide { dd: cdd, pool: Vec::new() };
    let rdd = DdManager::init(init.vars, init.vars_z, init.slots, init.cache, init.max_memory).unwrap();
    let mut r = RSide { dd: rdd, pool: Vec::new() };

    let first = (c_snap(&c, String::new()), r_snap(&mut r, String::new()));
    assert_eq!(first.0, first.1, "{name}: state after Cudd_Init differs");

    let mut diverged_at: Option<usize> = None;
    let mut strict_steps = 0;
    let (mut nulls, mut errors, mut last) = (0, Vec::new(), None::<Snap>);
    let (mut zdd_failed, mut zdd_keys_drift) = (false, false);
    let verbose = std::env::var("CUDD_AUDIT_CASE").is_ok();
    for (k, s) in steps.iter().enumerate() {
        if verbose {
            eprintln!("step {k}: {s:?}");
        }
        let (cres, rres) = match s {
            Step::Op(op) => {
                if op.first_operand().is_some() && c.pool.is_empty() {
                    continue;
                }
                let cr = c.apply(op);
                let rr = r.apply(op);
                // Sample assignments over the variables after the step.
                let nvars = c.counters().size.max(r.counters().size).max(1) as usize;
                let rows = assignments(nvars, k as u64 + 1);
                let cres = describe_c(&c, cr, &rows);
                let rres = describe_r(&mut r, rr, &rows);
                (cres, rres)
            }
            _ => {
                if matches!(s, Step::AndLimit(..)) && c.pool.is_empty() {
                    continue;
                }
                // After a failed ZDD variable creation C may have freed the
                // ZDD universe (cuddZddInitUniv failure in
                // cuddResizeTableZdd leaves `univ` NULL with sizeZ grown):
                // any later ZDD variable access dereferences NULL in C
                // (undefined behaviour; the port panics on the missing
                // universe). No more ZDD steps then.
                if matches!(s, Step::ZddVar(_)) && zdd_failed {
                    continue;
                }
                (c_ctl(&mut c, s), r_ctl(&mut r, s))
            }
        };
        let cs = c_snap(&c, cres);
        let rs = r_snap(&mut r, rres);
        assert_eq!(c.pool.len(), r.pool.len(), "{name}: step {k} {s:?}: pool sizes differ");
        if cs.result == "NULL" {
            nulls += 1;
        }
        if cs.error != 0 && !errors.contains(&cs.error) {
            errors.push(cs.error);
        }
        last = Some(cs.clone());
        if diverged_at.is_none() {
            if cs == rs {
                strict_steps += 1;
            } else {
                // Shared soft rule: counters may drift only once the cache
                // statistics differ; results, error code, size and order
                // must still agree, and so must the referenced-node count.
                let cache_same = c.soft_counters().cache_stats() == r.soft_counters().cache_stats();
                let hard_same = cs.result == rs.result
                    && cs.error == rs.error
                    && cs.counters.size == rs.counters.size
                    && cs.counters.perm == rs.counters.perm;
                assert!(!cache_same && hard_same, "{name}: step {k} {s:?}: C and Rust differ:\n C {cs:?}\n R {rs:?}");
                assert_eq!(c.check_zero_ref(), r.check_zero_ref(), "{name}: step {k}: CheckZeroRef differs");
                diverged_at = Some(k);
            }
        } else {
            assert_eq!(cs.result, rs.result, "{name}: step {k} {s:?}: results differ (after cache divergence)");
            assert_eq!(c.check_zero_ref(), r.check_zero_ref(), "{name}: step {k}: CheckZeroRef differs");
        }
        if matches!(s, Step::ZddVar(_)) && cs.result == "NULL" {
            zdd_failed = true;
        }
        // DebugCheck must agree. It may fail (on both sides) only after a
        // ZDD node creation failed: C's cuddUniqueInterZdd increments keysZ
        // and the subtable keys before cuddAllocNode and does not undo it
        // on failure, and the port mirrors that defect.
        // SAFETY: plain C calls (Cudd_CheckKeys prints only on errors).
        let (cdc, cck) = unsafe { (ffi::Cudd_DebugCheck(c.dd), Cudd_CheckKeys(c.dd)) };
        let (rdc, rck) = (r.dd.debug_check(), r.dd.check_keys());
        assert_eq!(cck, rck, "{name}: step {k} {s:?}: CheckKeys differs");
        assert!(
            cdc == rdc && (cdc == 0 || zdd_failed),
            "{name}: step {k} {s:?}: DebugCheck C {cdc} Rust {rdc}\n C {cs:?}\n R {rs:?}"
        );
        if cdc != 0 && !zdd_keys_drift {
            zdd_keys_drift = true;
            println!("{name}: step {k}: ZDD key counts off after a failed ZDD allocation (C defect, mirrored)");
        }
    }
    // Release the pool on both sides and compare the final state.
    // SAFETY: pool nodes are referenced nodes of this manager.
    unsafe {
        Cudd_UnregisterTerminationCallback(c.dd);
        for &n in &c.pool {
            ffi::Cudd_RecursiveDeref(c.dd, n);
        }
    }
    c.pool.clear();
    r.dd.unregister_termination_callback();
    for n in std::mem::take(&mut r.pool) {
        r.dd.recursive_deref(n);
    }
    let (czr, rzr) = (c.check_zero_ref(), r.check_zero_ref());
    assert_eq!(czr, rzr, "{name}: final CheckZeroRef differs");
    // A failed cuddZddInitUniv leaves no universe: CheckZeroRef still
    // expects its two references to the constant one and reports 1.
    assert!(czr == 0 || (zdd_failed && czr == 1), "{name}: leaks ({czr})");
    if diverged_at.is_none() {
        assert_eq!(c.counters(), r.counters(), "{name}: final counters differ");
    }
    let (gcs, reord, peak) = last.map_or((0, 0, 0), |l| (l.counters.garbage_collections, l.reorderings, l.counters.peak_node_count));
    println!(
        "{name}: {} steps, {strict_steps} strict, cache divergence at {diverged_at:?}; C: {nulls} NULL results, error codes {errors:?}, {gcs} GCs, {reord} reorderings, peak {peak}",
        steps.len()
    );
    Outcome { strict_steps, diverged_at }
}

/* ------------------------------------------------------------------------ */
/* Scenario builders                                                        */
/* ------------------------------------------------------------------------ */

/// Pushes the carry chain of an n-bit adder in the bad order (a's before
/// b's), creating 2n new variables: with the pool at length `base`, the
/// layout becomes [.., a0..a(n-1), b0..b(n-1), carry], about 2^n live
/// nodes. The intermediate results are dereferenced (by the three kinds of
/// dereference), so dead nodes pile up. Returns the new pool length (if
/// every operation succeeded; under limits the layout may differ, which is
/// fine since both sides do the same).
fn bad_carry(steps: &mut Vec<Step>, base: usize, n: usize) -> usize {
    for _ in 0..2 * n {
        steps.push(Step::Op(Op::NewVar));
    }
    let a = |i: usize| base + i;
    let b = |i: usize| base + n + i;
    let carry = base + 2 * n;
    steps.push(Step::Op(Op::And(a(0), b(0)))); // carry
    for i in 1..n {
        steps.push(Step::Op(Op::And(a(i), b(i)))); // ab at carry+1
        steps.push(Step::Op(Op::Xor(a(i), b(i)))); // axb at carry+2
        steps.push(Step::Op(Op::And(carry, carry + 2))); // c at carry+3
        steps.push(Step::Op(Op::Or(carry + 1, carry + 3))); // nc at carry+4
        // swap_remove: each removal moves nc down one position.
        steps.push(Step::Op(Op::Deref(carry + 3)));
        steps.push(Step::Op(Op::DelayedDeref(carry + 2)));
        steps.push(Step::Op(Op::IterDeref(carry + 1)));
        steps.push(Step::Op(Op::Deref(carry)));
    }
    carry + 1
}

#[test]
fn audit_hook_lists_changed_by_running_hooks() {
    hooks::run();
}

/// `maxLive`: TOO_MANY_NODES when the free list runs empty, then recovery.
#[test]
fn audit_max_live() {
    let mut steps = vec![Step::RelMaxLive(1500)];
    let p = bad_carry(&mut steps, 0, 12);
    steps.push(Step::ClearError);
    steps.push(Step::NoMaxLive);
    bad_carry(&mut steps, p, 9);
    steps.push(Step::RelMaxLive(0));
    steps.push(Step::Op(Op::NewVar));
    steps.push(Step::Op(Op::IthVar(30)));
    steps.push(Step::Op(Op::GarbageCollect));
    run_scenario("max_live", Init { vars: 0, vars_z: 0, slots: 64, cache: 1 << 16, max_memory: 0 }, &steps);
}

/// `Cudd_bddAndLimit`: the temporary `maxLive` of the limit functions.
#[test]
fn audit_and_limit() {
    let mut steps = Vec::new();
    // Carry of a 10-bit adder in the bad order at pool position 20.
    let p = bad_carry(&mut steps, 0, 10);
    for k in 0..40 {
        steps.push(Step::Op(Op::Xor(p - 1, k % 20)));
        steps.push(Step::AndLimit(p + k, (k * 7) % 20 + 20, (k as u32 * 13) % 90));
        if k % 5 == 4 {
            steps.push(Step::ClearError);
            steps.push(Step::Op(Op::DelayedDeref(p + k / 2)));
        }
    }
    run_scenario("and_limit", Init { vars: 0, vars_z: 0, slots: 32, cache: 1 << 16, max_memory: 0 }, &steps);
}

/// `maxmemhard`: MAX_MEM_EXCEEDED once the free list is empty and memory is
/// above the hard limit (the garbage collection before it may help).
#[test]
fn audit_max_memory_hard() {
    let mut steps = vec![Step::RelMaxMemory(80_000)];
    let p = bad_carry(&mut steps, 0, 12);
    steps.push(Step::ClearError);
    steps.push(Step::NoMaxMemory);
    bad_carry(&mut steps, p, 8);
    run_scenario("max_memory_hard", Init { vars: 0, vars_z: 0, slots: 64, cache: 1 << 16, max_memory: 0 }, &steps);
}

/// Small `maxMemory`: small loose-up-to and death row, `maxmem` exceeded
/// (GC fraction MIN in cuddRehash, death row shrunk), no cache resizing.
#[test]
fn audit_small_max_memory() {
    let mut steps = Vec::new();
    bad_carry(&mut steps, 0, 13);
    for k in 0..30 {
        steps.push(Step::Op(Op::DelayedDeref(26 + (k % 3))));
        steps.push(Step::Op(Op::Ite(k % 26, 26, (k + 5) % 26)));
    }
    steps.push(Step::Op(Op::GarbageCollect));
    steps.push(Step::Op(Op::ReadNodeCount));
    run_scenario("small_max_memory", Init { vars: 0, vars_z: 0, slots: 16, cache: 4096, max_memory: 300_000 }, &steps);
    // Same with a moderate limit and the loose-up-to changed on the fly.
    let mut steps = vec![Step::SetLooseUpTo(500)];
    let p = bad_carry(&mut steps, 0, 12);
    steps.push(Step::SetLooseUpTo(0));
    bad_carry(&mut steps, p, 10);
    run_scenario("small_max_memory_2", Init { vars: 4, vars_z: 2, slots: 8, cache: 8192, max_memory: 1 << 20 }, &steps);
}

/// Garbage collection disabled (every full subtable is rehashed) and dead
/// nodes counted for the reordering threshold.
#[test]
fn audit_gc_disabled_and_count_dead() {
    let mut steps = vec![Step::DisableGc];
    let p = bad_carry(&mut steps, 0, 10);
    steps.push(Step::EnableGc);
    steps.push(Step::CountDead(true));
    steps.push(Step::Autodyn(Some(CuddReorderingType::Sift)));
    steps.push(Step::RelNextReordering(200));
    bad_carry(&mut steps, p, 9);
    steps.push(Step::CountDead(false));
    steps.push(Step::Op(Op::GarbageCollect));
    run_scenario("gc_disabled_count_dead", Init { vars: 0, vars_z: 0, slots: 16, cache: 1 << 16, max_memory: 0 }, &steps);
}

/// Automatic reordering with unusual settings: method NONE (every call that
/// reaches the threshold fails without an error code), a threshold below
/// the minimum size, `maxReorderings`, randomised thresholds, alternate
/// growth.
#[test]
fn audit_autodyn_settings() {
    let init = Init { vars: 0, vars_z: 0, slots: 32, cache: 1 << 16, max_memory: 0 };
    let mut steps = vec![Step::Autodyn(Some(CuddReorderingType::None)), Step::RelNextReordering(40)];
    bad_carry(&mut steps, 0, 6);
    run_scenario("autodyn_none", init, &steps);

    let mut steps = vec![Step::Autodyn(Some(CuddReorderingType::Sift)), Step::MaxReorderings(2)];
    steps.push(Step::RelNextReordering(30));
    let p = bad_carry(&mut steps, 0, 9);
    steps.push(Step::RelNextReordering(10));
    bad_carry(&mut steps, p, 5);
    run_scenario("autodyn_max_reorderings", init, &steps);

    let mut steps = vec![
        Step::Autodyn(Some(CuddReorderingType::Sift)),
        Step::Randomize(15),
        Step::MaxGrowth(1.05),
        Step::RelNextReordering(50),
    ];
    let p = bad_carry(&mut steps, 0, 10);
    steps.push(Step::Autodyn(Some(CuddReorderingType::Random)));
    steps.push(Step::RelNextReordering(20));
    bad_carry(&mut steps, p, 6);
    steps.push(Step::Autodyn(None));
    steps.push(Step::ReduceHeap(CuddReorderingType::SiftConverge, 0));
    steps.push(Step::ReduceHeap(CuddReorderingType::Same, 1_000_000));
    run_scenario("autodyn_randomized", init, &steps);
}

/// Termination requested during an automatic reordering: sifting stops,
/// autoDyn is turned off and cuddUniqueInter reports CUDD_TERMINATION.
#[test]
fn audit_termination_during_reordering() {
    let mut steps = vec![
        Step::Autodyn(Some(CuddReorderingType::Sift)),
        Step::ArmTerminationAtReorder,
        Step::RelNextReordering(60),
    ];
    let p = bad_carry(&mut steps, 0, 8);
    steps.push(Step::ClearError);
    bad_carry(&mut steps, p, 5);
    run_scenario("termination_in_reorder", Init { vars: 0, vars_z: 0, slots: 32, cache: 1 << 16, max_memory: 0 }, &steps);
}

/// Table growth: Cudd_Reserve, new variables beyond maxSize, variables
/// inserted at a level, ZDD variables (cuddResizeTableZdd), with the
/// computed table resized by ddFixLimits.
#[test]
fn audit_table_growth() {
    let mut steps = vec![Step::Reserve(-1), Step::Reserve(5), Step::Reserve(40)];
    for _ in 0..30 {
        steps.push(Step::Op(Op::NewVar));
    }
    steps.push(Step::Op(Op::IthVar(1)));
    for l in [0usize, 3, 17, 40, 2, 60] {
        steps.push(Step::Op(Op::NewVarAtLevel(l)));
        steps.push(Step::Op(Op::And(l, l + 9)));
    }
    for i in [0, 3, 11, 25, 60] {
        steps.push(Step::ZddVar(i));
    }
    steps.push(Step::Reserve(200));
    for k in 0..20 {
        steps.push(Step::Op(Op::Xor(k, k + 13)));
        steps.push(Step::Op(Op::Ite(k + 30, k + 2, k + 5)));
    }
    steps.push(Step::ReduceHeap(CuddReorderingType::Sift, 0));
    run_scenario("table_growth", Init { vars: 2, vars_z: 0, slots: 8, cache: 16, max_memory: 0 }, &steps);
}

/// Random scenarios mixing the control steps with BDD operations.
#[test]
fn audit_random_rare_configs() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1).max(1);
    let mut strict = 0;
    let mut total = 0;
    for case in 0..(10 * scale) {
        let mut rng = Rng::new(0xa0d1_7000 + case + salt * 1_000_003);
        let init = Init {
            vars: rng.below(6) as u32,
            vars_z: rng.below(3) as u32,
            slots: 8 << rng.below(4),
            cache: [16, 1 << 12, 1 << 16][rng.below(3)],
            max_memory: [0, 400_000, 1 << 20][rng.below(3)],
        };
        let mut steps = Vec::new();
        for _ in 0..3 + rng.below(4) {
            let step = match rng.below(12) {
                0 => Step::RelMaxLive(50 + rng.below(1500) as u32),
                1 => Step::RelMaxMemory(5_000 + rng.below(100_000)),
                2 => Step::DisableGc,
                3 => Step::CountDead(true),
                4 => Step::Autodyn(Some(CuddReorderingType::Sift)),
                5 => Step::RelNextReordering(rng.below(400) as u32),
                6 => Step::MaxReorderings(rng.below(3) as u32),
                7 => Step::SetLooseUpTo(rng.below(4000) as u32),
                8 => Step::Randomize([0, 3, 31][rng.below(3)]),
                9 => Step::SetMinHit(rng.below(99) as u32),
                10 => Step::Reserve(rng.below(30) as i32),
                _ => Step::Autodyn(Some(CuddReorderingType::Random)),
            };
            steps.push(step);
            if matches!(step, Step::Autodyn(_)) {
                steps.push(Step::RelNextReordering(rng.below(300) as u32));
            }
        }
        bad_carry(&mut steps, 0, 6 + rng.below(6));
        for _ in 0..60 {
            let p = rng.below(64);
            let q = rng.below(64);
            let s = match rng.below(16) {
                0..=2 => Step::Op(Op::And(p, q)),
                3..=4 => Step::Op(Op::Xor(p, q)),
                5..=6 => Step::Op(Op::Ite(p, q, rng.below(64))),
                7 => Step::Op(Op::Deref(p)),
                8 => Step::Op(Op::DelayedDeref(p)),
                9 => Step::Op(Op::IterDeref(p)),
                10 => Step::Op(Op::NewVarAtLevel(p)),
                11 => Step::ClearError,
                12 => Step::AndLimit(p, q, rng.below(400) as u32),
                13 => Step::ZddVar(rng.below(12) as i32),
                14 => Step::Op(Op::GarbageCollect),
                _ => Step::Op(Op::IthVar(p)),
            };
            steps.push(s);
        }
        if let Ok(only) = std::env::var("CUDD_AUDIT_CASE") {
            if only.parse::<u64>().ok() != Some(case) {
                continue;
            }
            println!("{init:?}");
            for (k, s) in steps.iter().enumerate() {
                println!("  {k}: {s:?}");
            }
        }
        let o = run_scenario(&format!("random {case}"), init, &steps);
        strict += o.strict_steps;
        total += steps.len();
        let _ = o.diverged_at;
    }
    println!("random rare configs: {strict} of {total} steps compared strictly");
}

/* ------------------------------------------------------------------------ */
/* Hook lists changed by running hooks                                      */
/* ------------------------------------------------------------------------ */

mod hooks {
    use super::*;

    /// What hook A does to the pre-GC list while it runs.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum Action {
        /// Appends hook B.
        AddB,
        /// Removes hook C (which comes after A).
        RemoveC,
        /// Removes hook Z (which comes before A).
        RemoveZ,
    }

    static ACTION: AtomicUsize = AtomicUsize::new(0);
    /// The hook list under test (`Cudd_HookType` value).
    static WHERE: AtomicUsize = AtomicUsize::new(0);

    fn r_where() -> CuddHookType {
        match WHERE.load(Ordering::SeqCst) {
            0 => CuddHookType::PreGcHook,
            1 => CuddHookType::PostGcHook,
            2 => CuddHookType::PreReorderingHook,
            _ => CuddHookType::PostReorderingHook,
        }
    }

    fn c_where() -> c_int {
        WHERE.load(Ordering::SeqCst) as c_int
    }
    // Call logs: one letter per call.
    static C_LOG: Mutex<String> = Mutex::new(String::new());
    static R_LOG: Mutex<String> = Mutex::new(String::new());

    fn log(l: &Mutex<String>, ch: char) {
        l.lock().unwrap_or_else(|e| e.into_inner()).push(ch);
    }

    unsafe extern "C" fn cz(_dd: CMgr, _s: *const c_char, _d: *mut c_void) -> c_int {
        log(&C_LOG, 'Z');
        1
    }
    unsafe extern "C" fn ca(dd: CMgr, _s: *const c_char, _d: *mut c_void) -> c_int {
        log(&C_LOG, 'A');
        // SAFETY: plain C calls on the running manager.
        unsafe {
            match ACTION.load(Ordering::SeqCst) {
                0 => {
                    Cudd_AddHook(dd, cb, c_where());
                }
                1 => {
                    Cudd_RemoveHook(dd, cc, c_where());
                }
                _ => {
                    Cudd_RemoveHook(dd, cz, c_where());
                }
            }
        }
        1
    }
    unsafe extern "C" fn cb(_dd: CMgr, _s: *const c_char, _d: *mut c_void) -> c_int {
        log(&C_LOG, 'B');
        1
    }
    unsafe extern "C" fn cc(_dd: CMgr, _s: *const c_char, _d: *mut c_void) -> c_int {
        log(&C_LOG, 'C');
        1
    }

    fn rz(_dd: &mut DdManager, _s: &str, _d: usize) -> i32 {
        log(&R_LOG, 'Z');
        1
    }
    fn ra(dd: &mut DdManager, _s: &str, _d: usize) -> i32 {
        log(&R_LOG, 'A');
        match ACTION.load(Ordering::SeqCst) {
            0 => {
                dd.add_hook(rb, r_where());
            }
            1 => {
                dd.remove_hook(rc, r_where());
            }
            _ => {
                dd.remove_hook(rz, r_where());
            }
        }
        1
    }
    fn rb(_dd: &mut DdManager, _s: &str, _d: usize) -> i32 {
        log(&R_LOG, 'B');
        1
    }
    fn rc(_dd: &mut DdManager, _s: &str, _d: usize) -> i32 {
        log(&R_LOG, 'C');
        1
    }

    /// Hooks Z, A, C on the list `WHERE`; A changes the list; the event
    /// (`trigger`: 0 garbage collection, 1 BDD reordering, 2 ZDD reordering)
    /// happens twice. Returns the call log.
    fn c_case(action: Action, trigger: u8) -> String {
        C_LOG.lock().unwrap_or_else(|e| e.into_inner()).clear();
        ACTION.store(action as usize, Ordering::SeqCst);
        // SAFETY: plain C calls; the manager is freed at the end.
        unsafe {
            let dd = ffi::Cudd_Init(4, 4, 256, 1024, 0);
            Cudd_AddHook(dd, cz, c_where());
            Cudd_AddHook(dd, ca, c_where());
            Cudd_AddHook(dd, cc, c_where());
            for _ in 0..2 {
                let x = ffi::Cudd_bddIthVar(dd, 0);
                let y = ffi::Cudd_bddIthVar(dd, 1);
                let f = ffi::Cudd_bddAnd(dd, x, y);
                ffi::Cudd_Ref(f);
                ffi::Cudd_RecursiveDeref(dd, f);
                let ret = match trigger {
                    0 => ffi::cuddGarbageCollect(dd, 1),
                    1 => Cudd_ReduceHeap(dd, CuddReorderingType::Sift as c_int, 0),
                    _ => Cudd_zddReduceHeap(dd, CuddReorderingType::Sift as c_int, 0),
                };
                log(&C_LOG, if ret == 0 { '0' } else { '|' });
            }
            ffi::Cudd_Quit(dd);
        }
        C_LOG.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn r_case(action: Action, trigger: u8) -> String {
        R_LOG.lock().unwrap_or_else(|e| e.into_inner()).clear();
        ACTION.store(action as usize, Ordering::SeqCst);
        let mut dd = DdManager::init(4, 4, 256, 1024, 0).unwrap();
        dd.add_hook(rz, r_where());
        dd.add_hook(ra, r_where());
        dd.add_hook(rc, r_where());
        for _ in 0..2 {
            let x = dd.bdd_ith_var(0).unwrap();
            let y = dd.bdd_ith_var(1).unwrap();
            let f = dd.bdd_and(x, y).unwrap();
            dd.ref_(f);
            dd.recursive_deref(f);
            let ret = match trigger {
                0 => dd.garbage_collect(),
                1 => dd.reduce_heap(CuddReorderingType::Sift, 0),
                _ => dd.zdd_reduce_heap(CuddReorderingType::Sift, 0),
            };
            log(&R_LOG, if ret == 0 { '0' } else { '|' });
        }
        drop(dd);
        R_LOG.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn run() {
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut bad = Vec::new();
        // (hook list, event): GC lists with a collection, reordering lists
        // with a BDD and a ZDD reordering.
        for (wh, trigger) in [(0, 0u8), (1, 0), (2, 1), (3, 1), (2, 2), (3, 2)] {
            WHERE.store(wh, Ordering::SeqCst);
            for action in [Action::AddB, Action::RemoveC, Action::RemoveZ] {
                let c = c_case(action, trigger);
                let r = r_case(action, trigger);
                println!("list {wh} event {trigger} {action:?}: C {c}  Rust {r}");
                if c != r {
                    bad.push(format!("list {wh} event {trigger} {action:?}: C {c} Rust {r}"));
                }
            }
        }
        assert!(bad.is_empty(), "hook calls differ: {bad:?}");
    }
}
