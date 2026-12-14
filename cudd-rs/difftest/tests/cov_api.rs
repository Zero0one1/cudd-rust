//! Coverage gaps of `cudd/src/cudd/api.rs`, `table.rs`, `reorder.rs`,
//! `bdd_ite.rs`, `bdd_abs.rs` and `add_apply.rs` found by the V-cov
//! measurement (`verif-cov/REPORT.md`): manager accessors and settings, the
//! variable-type / binding / grouping flags, garbage-collection control,
//! reordering reporting and ordering monitoring (hook output), GC and
//! reordering hooks, `Cudd_ReduceHeap` early exits and order randomisation,
//! `Cudd_Reserve`, `cuddDestroySubtables` with the subtables shifted down,
//! `Cudd_addLog`, `Cudd_bddIteConstant` normalisation and the cube checks of
//! `Cudd_bddExistAbstract`.
//!
//! The same script runs on the C library and on the Rust port; each step
//! appends a line to a log and the two logs must be equal. Values that
//! depend on addresses or time (cache occupancy, the CPU times printed by
//! the reordering hooks) are filtered or checked as properties on both sides.

use std::os::raw::{c_char, c_double, c_int, c_uint, c_ulong, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use cudd::{CuddErrorType, CuddHookType, CuddReorderingType as R, DdManager, DdMaop, DdNode, DD_NON_CONSTANT};
use difftest::ffi::{self, DdManager as CMgr, DdNode as CNode};

type CHook = unsafe extern "C" fn(*mut CMgr, *const c_char, *mut c_void) -> c_int;
type CMaop = unsafe extern "C" fn(*mut CMgr, *mut CNode) -> *mut CNode;

extern "C" {
    fn Cudd_ReadMaxIndex() -> c_uint;
    fn Cudd_bddSetPiVar(dd: *mut CMgr, index: c_int) -> c_int;
    fn Cudd_bddSetPsVar(dd: *mut CMgr, index: c_int) -> c_int;
    fn Cudd_bddSetNsVar(dd: *mut CMgr, index: c_int) -> c_int;
    fn Cudd_bddIsPiVar(dd: *mut CMgr, index: c_int) -> c_int;
    fn Cudd_bddIsPsVar(dd: *mut CMgr, index: c_int) -> c_int;
    fn Cudd_bddIsNsVar(dd: *mut CMgr, index: c_int) -> c_int;
    fn Cudd_bddBindVar(dd: *mut CMgr, index: c_int) -> c_int;
    fn Cudd_bddUnbindVar(dd: *mut CMgr, index: c_int) -> c_int;
    fn Cudd_bddVarIsBound(dd: *mut CMgr, index: c_int) -> c_int;
    fn Cudd_bddSetVarToBeGrouped(dd: *mut CMgr, index: c_int) -> c_int;
    fn Cudd_bddSetVarHardGroup(dd: *mut CMgr, index: c_int) -> c_int;
    fn Cudd_bddResetVarToBeGrouped(dd: *mut CMgr, index: c_int) -> c_int;
    fn Cudd_bddIsVarToBeGrouped(dd: *mut CMgr, index: c_int) -> c_int;
    fn Cudd_bddIsVarHardGroup(dd: *mut CMgr, index: c_int) -> c_int;
    fn Cudd_ReadLooseUpTo(dd: *mut CMgr) -> c_uint;
    fn Cudd_SetLooseUpTo(dd: *mut CMgr, lut: c_uint);
    fn Cudd_ReadMaxReorderings(dd: *mut CMgr) -> c_uint;
    fn Cudd_SetMaxReorderings(dd: *mut CMgr, mr: c_uint);
    fn Cudd_ReadOrderRandomization(dd: *mut CMgr) -> c_uint;
    fn Cudd_SetOrderRandomization(dd: *mut CMgr, factor: c_uint);
    fn Cudd_ReadNextReordering(dd: *mut CMgr) -> c_uint;
    fn Cudd_ReadNodesFreed(dd: *mut CMgr) -> c_double;
    fn Cudd_ReadNodesDropped(dd: *mut CMgr) -> c_double;
    fn Cudd_ReadUniqueLookUps(dd: *mut CMgr) -> c_double;
    fn Cudd_ReadUniqueLinks(dd: *mut CMgr) -> c_double;
    fn Cudd_ReadMaxGrowthAlternate(dd: *mut CMgr) -> c_double;
    fn Cudd_SetMaxGrowthAlternate(dd: *mut CMgr, mg: c_double);
    fn Cudd_ReadReorderingCycle(dd: *mut CMgr) -> c_int;
    fn Cudd_SetReorderingCycle(dd: *mut CMgr, cycle: c_int);
    fn Cudd_ReadMaxLive(dd: *mut CMgr) -> c_uint;
    fn Cudd_SetMaxLive(dd: *mut CMgr, ml: c_uint);
    fn Cudd_ReadMinusInfinity(dd: *mut CMgr) -> *mut CNode;
    fn Cudd_TimeLimited(dd: *mut CMgr) -> c_int;
    fn Cudd_ReadStartTime(dd: *mut CMgr) -> c_ulong;
    fn Cudd_SetStartTime(dd: *mut CMgr, st: c_ulong);
    fn Cudd_ReadTimeLimit(dd: *mut CMgr) -> c_ulong;
    fn Cudd_UpdateTimeLimit(dd: *mut CMgr);
    fn Cudd_IncreaseTimeLimit(dd: *mut CMgr, increase: c_ulong);
    fn Cudd_UnsetTimeLimit(dd: *mut CMgr);
    fn Cudd_GarbageCollectionEnabled(dd: *mut CMgr) -> c_int;
    fn Cudd_EnableGarbageCollection(dd: *mut CMgr);
    fn Cudd_DisableGarbageCollection(dd: *mut CMgr);
    fn Cudd_DeadAreCounted(dd: *mut CMgr) -> c_int;
    fn Cudd_TurnOnCountDead(dd: *mut CMgr);
    fn Cudd_TurnOffCountDead(dd: *mut CMgr);
    fn Cudd_EnableReorderingReporting(dd: *mut CMgr) -> c_int;
    fn Cudd_DisableReorderingReporting(dd: *mut CMgr) -> c_int;
    fn Cudd_ReorderingReporting(dd: *mut CMgr) -> c_int;
    fn Cudd_EnableOrderingMonitoring(dd: *mut CMgr) -> c_int;
    fn Cudd_DisableOrderingMonitoring(dd: *mut CMgr) -> c_int;
    fn Cudd_OrderingMonitoring(dd: *mut CMgr) -> c_int;
    fn Cudd_AddHook(dd: *mut CMgr, f: CHook, where_: c_int) -> c_int;
    fn Cudd_RemoveHook(dd: *mut CMgr, f: CHook, where_: c_int) -> c_int;
    fn Cudd_ReduceHeap(dd: *mut CMgr, heuristic: c_int, minsize: c_int) -> c_int;
    fn Cudd_Reserve(dd: *mut CMgr, amount: c_int) -> c_int;
    fn cuddDestroySubtables(dd: *mut CMgr, n: c_int) -> c_int;
    fn Cudd_addConst(dd: *mut CMgr, c: c_double) -> *mut CNode;
    fn Cudd_addIte(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, h: *mut CNode) -> *mut CNode;
    fn Cudd_addMonadicApply(dd: *mut CMgr, op: CMaop, f: *mut CNode) -> *mut CNode;
    fn Cudd_addLog(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_bddExistAbstract(dd: *mut CMgr, f: *mut CNode, cube: *mut CNode) -> *mut CNode;
    fn Cudd_ReadCacheUsedSlots(dd: *mut CMgr) -> c_double;
    fn Cudd_ClearErrorCode(dd: *mut CMgr);
}

const N: i32 = 8;
const SIFT: c_int = 4;

/// Replaces the CPU times printed by the standard reordering hooks.
fn filter_times(s: &str) -> String {
    let mut out = String::new();
    for line in s.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        let mut w2 = Vec::new();
        for (i, w) in words.iter().enumerate() {
            if words.get(i + 1) == Some(&"sec") {
                w2.push("T");
            } else {
                w2.push(w);
            }
        }
        out += &w2.join(" ");
        out.push('\n');
    }
    out
}

fn first_diff(c: &[String], r: &[String]) {
    for (i, (a, b)) in c.iter().zip(r.iter()).enumerate() {
        if a != b {
            panic!("line {}: C {:?} vs Rust {:?}\nC log:\n{}\nRust log:\n{}", i, a, b, c.join("\n"), r.join("\n"));
        }
    }
    if c.len() != r.len() {
        panic!("log lengths differ: C {} Rust {}\nC log:\n{}\nRust log:\n{}", c.len(), r.len(), c.join("\n"), r.join("\n"));
    }
}

/* ------------------------------------------------------------------ */
/* C side                                                              */
/* ------------------------------------------------------------------ */

static C_LOCK: Mutex<()> = Mutex::new(());
static C_PRE_GC: AtomicUsize = AtomicUsize::new(0);
static C_POST_GC: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn c_pre_gc(_dd: *mut CMgr, _s: *const c_char, _d: *mut c_void) -> c_int {
    C_PRE_GC.fetch_add(1, Ordering::SeqCst);
    1
}
unsafe extern "C" fn c_post_gc(_dd: *mut CMgr, _s: *const c_char, _d: *mut c_void) -> c_int {
    C_POST_GC.fetch_add(1, Ordering::SeqCst);
    1
}
unsafe extern "C" fn c_fail_hook(_dd: *mut CMgr, _s: *const c_char, _d: *mut c_void) -> c_int {
    0
}

unsafe fn c_capture(dd: *mut CMgr, f: impl FnOnce()) -> String {
    let tmp = ffi::tmpfile();
    assert!(!tmp.is_null());
    let old = ffi::Cudd_ReadStdout(dd);
    ffi::Cudd_SetStdout(dd, tmp);
    f();
    ffi::Cudd_SetStdout(dd, old);
    ffi::fflush(tmp);
    ffi::rewind(tmp);
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let k = ffi::fread(buf.as_mut_ptr() as *mut c_void, 1, buf.len(), tmp);
        if k == 0 {
            break;
        }
        out.extend_from_slice(&buf[..k]);
    }
    ffi::fclose(tmp);
    String::from_utf8_lossy(&out).into_owned()
}

/// Truth table of a BDD over the first `n` variables, as a 0/1 string.
unsafe fn c_tt(dd: *mut CMgr, f: *mut CNode, n: usize) -> String {
    let mut s = String::new();
    let size = ffi::Cudd_ReadSize(dd) as usize;
    for m in 0..(1usize << n) {
        let mut inp: Vec<c_int> = (0..size).map(|i| if i < n { ((m >> i) & 1) as c_int } else { 0 }).collect();
        let r = ffi::Cudd_Eval(dd, f, inp.as_mut_ptr());
        s.push(if r == ffi::Cudd_ReadOne(dd) { '1' } else { '0' });
    }
    s
}

unsafe fn c_perm(dd: *mut CMgr) -> String {
    (0..ffi::Cudd_ReadSize(dd)).map(|i| ffi::Cudd_ReadPerm(dd, i).to_string()).collect::<Vec<_>>().join(",")
}

/// Builds `(x0 & x4) | (x1 & x5) | (x2 & x6) | (x3 & x7)` (bad order for sifting).
unsafe fn c_build(dd: *mut CMgr) -> *mut CNode {
    let mut f = ffi::Cudd_ReadLogicZero(dd);
    ffi::Cudd_Ref(f);
    for i in 0..4 {
        let a = ffi::Cudd_bddAnd(dd, ffi::Cudd_bddIthVar(dd, i), ffi::Cudd_bddIthVar(dd, i + 4));
        ffi::Cudd_Ref(a);
        let g = ffi::Cudd_bddOr(dd, f, a);
        ffi::Cudd_Ref(g);
        ffi::Cudd_RecursiveDeref(dd, a);
        ffi::Cudd_RecursiveDeref(dd, f);
        f = g;
    }
    f
}

fn c_script() -> Vec<String> {
    let _g = C_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut log = Vec::new();
    // SAFETY: plain C calls on managers owned here; every referenced node is
    // dereferenced before Cudd_Quit.
    unsafe {
        let dd = ffi::Cudd_Init(N as c_uint, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
        log.push(format!("maxindex {}", Cudd_ReadMaxIndex()));
        // Variable types.
        log.push(format!(
            "settype {} {} {} {} {}",
            Cudd_bddSetPiVar(dd, 0),
            Cudd_bddSetPsVar(dd, 1),
            Cudd_bddSetNsVar(dd, 2),
            Cudd_bddSetPiVar(dd, 99),
            Cudd_bddSetNsVar(dd, -1)
        ));
        for i in [0, 1, 2, 3, 99, -1] {
            log.push(format!("type {} {} {} {}", i, Cudd_bddIsPiVar(dd, i), Cudd_bddIsPsVar(dd, i), Cudd_bddIsNsVar(dd, i)));
        }
        // Binding.
        log.push(format!(
            "bind {} {} {} {} {} {}",
            Cudd_bddBindVar(dd, 3),
            Cudd_bddVarIsBound(dd, 3),
            Cudd_bddUnbindVar(dd, 3),
            Cudd_bddVarIsBound(dd, 3),
            Cudd_bddUnbindVar(dd, 99),
            Cudd_bddVarIsBound(dd, 99)
        ));
        // Grouping flags.
        log.push(format!(
            "group {} {} {} {} {}",
            Cudd_bddSetVarToBeGrouped(dd, 4),
            Cudd_bddIsVarToBeGrouped(dd, 4),
            Cudd_bddSetVarHardGroup(dd, 5),
            Cudd_bddIsVarHardGroup(dd, 5),
            Cudd_bddIsVarHardGroup(dd, 4)
        ));
        log.push(format!(
            "ungroup {} {} {} {} {} {}",
            Cudd_bddResetVarToBeGrouped(dd, 4),
            Cudd_bddResetVarToBeGrouped(dd, 5),
            Cudd_bddIsVarToBeGrouped(dd, 4),
            Cudd_bddIsVarHardGroup(dd, 5),
            Cudd_bddResetVarToBeGrouped(dd, 99),
            Cudd_bddIsVarHardGroup(dd, 99)
        ));
        // Parameters.
        let l0 = Cudd_ReadLooseUpTo(dd);
        Cudd_SetLooseUpTo(dd, 0);
        let l1 = Cudd_ReadLooseUpTo(dd);
        Cudd_SetLooseUpTo(dd, 5000);
        log.push(format!("looseupto {} {} {}", l0, l1, Cudd_ReadLooseUpTo(dd)));
        let m0 = Cudd_ReadMaxReorderings(dd);
        Cudd_SetMaxReorderings(dd, 7);
        log.push(format!("maxreord {} {}", m0, Cudd_ReadMaxReorderings(dd)));
        let r0 = Cudd_ReadOrderRandomization(dd);
        Cudd_SetOrderRandomization(dd, 3);
        log.push(format!("randomization {} {}", r0, Cudd_ReadOrderRandomization(dd)));
        log.push(format!(
            "stats {} {} {} {}",
            Cudd_ReadNodesFreed(dd),
            Cudd_ReadNodesDropped(dd),
            Cudd_ReadUniqueLookUps(dd),
            Cudd_ReadUniqueLinks(dd)
        ));
        let g0 = Cudd_ReadMaxGrowthAlternate(dd);
        Cudd_SetMaxGrowthAlternate(dd, 1.5);
        let c0 = Cudd_ReadReorderingCycle(dd);
        Cudd_SetReorderingCycle(dd, 2);
        log.push(format!("growthalt {} {} cycle {} {}", g0, Cudd_ReadMaxGrowthAlternate(dd), c0, Cudd_ReadReorderingCycle(dd)));
        let ml = Cudd_ReadMaxLive(dd);
        Cudd_SetMaxLive(dd, 100000);
        log.push(format!("maxlive {} {}", ml, Cudd_ReadMaxLive(dd)));
        log.push(format!("minusinf {}", ffi::Cudd_V(Cudd_ReadMinusInfinity(dd))));
        // Time limits (values relative to what was set; elapsed time varies).
        let t0 = Cudd_TimeLimited(dd);
        let st = Cudd_ReadStartTime(dd);
        Cudd_SetStartTime(dd, 12345);
        let st2 = Cudd_ReadStartTime(dd);
        Cudd_SetStartTime(dd, st);
        Cudd_UpdateTimeLimit(dd); // no limit: no effect
        let nolimit = Cudd_ReadTimeLimit(dd);
        ffi::Cudd_SetTimeLimit(dd, 1_000_000);
        let t1 = Cudd_TimeLimited(dd);
        Cudd_IncreaseTimeLimit(dd, 500);
        let inc = Cudd_ReadTimeLimit(dd);
        Cudd_UpdateTimeLimit(dd);
        let upd = Cudd_ReadTimeLimit(dd);
        Cudd_UnsetTimeLimit(dd);
        log.push(format!(
            "time {} {} {} {} {} {} {}",
            t0,
            st2,
            nolimit == c_ulong::MAX,
            t1,
            inc,
            upd <= 1_000_500 && upd > 900_000,
            Cudd_TimeLimited(dd)
        ));
        // Dead counting and GC control.
        let d0 = Cudd_DeadAreCounted(dd);
        Cudd_TurnOnCountDead(dd);
        let d1 = Cudd_DeadAreCounted(dd);
        Cudd_TurnOffCountDead(dd);
        log.push(format!("countdead {} {} {}", d0, d1, Cudd_DeadAreCounted(dd)));
        let e0 = Cudd_GarbageCollectionEnabled(dd);
        Cudd_DisableGarbageCollection(dd);
        let e1 = Cudd_GarbageCollectionEnabled(dd);
        Cudd_EnableGarbageCollection(dd);
        log.push(format!("gcenabled {} {} {}", e0, e1, Cudd_GarbageCollectionEnabled(dd)));

        // Reordering: early exits, hooks, reporting, monitoring.
        let f = c_build(dd);
        log.push(format!("f size {} perm {}", ffi::Cudd_DagSize(f), c_perm(dd)));
        log.push(format!("reduce none {} perm {}", Cudd_ReduceHeap(dd, 1, 0), c_perm(dd)));
        log.push(format!("reduce minsize {} perm {}", Cudd_ReduceHeap(dd, SIFT, 1 << 30), c_perm(dd)));
        Cudd_AddHook(dd, c_fail_hook, 2);
        log.push(format!("reduce failhook {} perm {}", Cudd_ReduceHeap(dd, SIFT, 0), c_perm(dd)));
        Cudd_RemoveHook(dd, c_fail_hook, 2);
        C_PRE_GC.store(0, Ordering::SeqCst);
        C_POST_GC.store(0, Ordering::SeqCst);
        Cudd_AddHook(dd, c_pre_gc, 0);
        Cudd_AddHook(dd, c_post_gc, 1);
        let er = Cudd_EnableReorderingReporting(dd);
        let rr = Cudd_ReorderingReporting(dd);
        let out = c_capture(dd, || {
            log.push(format!("reduce same {}", Cudd_ReduceHeap(dd, 0, 0)));
        });
        log.push(format!("reporting {} {} size {} perm {}", er, rr, ffi::Cudd_DagSize(f), c_perm(dd)));
        log.push(format!("report output:\n{}", filter_times(&out)));
        log.push(format!("next reordering {}", Cudd_ReadNextReordering(dd)));
        log.push(format!("disable reporting {} {}", Cudd_DisableReorderingReporting(dd), Cudd_ReorderingReporting(dd)));
        log.push(format!("gc hooks ran {} {}", C_PRE_GC.load(Ordering::SeqCst) > 0, C_POST_GC.load(Ordering::SeqCst) > 0));
        log.push(format!("gc hooks counts {} {}", C_PRE_GC.load(Ordering::SeqCst), C_POST_GC.load(Ordering::SeqCst)));
        Cudd_RemoveHook(dd, c_pre_gc, 0);
        Cudd_RemoveHook(dd, c_post_gc, 1);
        let em = Cudd_EnableOrderingMonitoring(dd);
        let om = Cudd_OrderingMonitoring(dd);
        let sh: Vec<c_int> = (0..N).rev().collect();
        let out = c_capture(dd, || {
            log.push(format!("shuffle {}", ffi_shuffle(dd, &sh)));
            log.push(format!("reduce sift {}", Cudd_ReduceHeap(dd, SIFT, 0)));
        });
        log.push(format!("monitoring {} {} perm {}", em, om, c_perm(dd)));
        log.push(format!("monitor output:\n{}", filter_times(&out)));
        log.push(format!("disable monitoring {} {}", Cudd_DisableOrderingMonitoring(dd), Cudd_OrderingMonitoring(dd)));
        log.push(format!("f tt {}", c_tt(dd, f, N as usize)));
        let used = Cudd_ReadCacheUsedSlots(dd);
        log.push(format!("cache used in range {}", (0.0..=1.0).contains(&used)));

        // Cudd_addLog through Cudd_addMonadicApply.
        let x0 = ffi::Cudd_addIthVar(dd, 0);
        ffi::Cudd_Ref(x0);
        let e = Cudd_addConst(dd, std::f64::consts::E);
        ffi::Cudd_Ref(e);
        let ten = Cudd_addConst(dd, 10.0);
        ffi::Cudd_Ref(ten);
        let a = Cudd_addIte(dd, x0, e, ten);
        ffi::Cudd_Ref(a);
        let la = Cudd_addMonadicApply(dd, Cudd_addLog, a);
        ffi::Cudd_Ref(la);
        let mut inp = vec![0 as c_int; ffi::Cudd_ReadSize(dd) as usize];
        let v0 = ffi::Cudd_V(ffi::Cudd_Eval(dd, la, inp.as_mut_ptr()));
        inp[0] = 1;
        let v1 = ffi::Cudd_V(ffi::Cudd_Eval(dd, la, inp.as_mut_ptr()));
        log.push(format!("addlog {} {:.12} {:.12} nonconst-null {}", ffi::Cudd_DagSize(la), v0, v1, Cudd_addLog(dd, a).is_null()));
        for n in [x0, e, ten, a, la] {
            ffi::Cudd_RecursiveDeref(dd, n);
        }

        // Cudd_bddIteConstant: ITE(F,G,!G) (returns DD_NON_CONSTANT before
        // bddVarToCanonical, whose G == !H branch is therefore dead in C too),
        // and patterns with constant results.
        let v = |i| ffi::Cudd_bddIthVar(dd, i);
        let not = |n: *mut CNode| (n as usize ^ 1) as *mut CNode;
        let g1 = ffi::Cudd_bddAnd(dd, v(0), v(1));
        ffi::Cudd_Ref(g1);
        let mut row = Vec::new();
        for (ff, gg, hh) in [
            (v(5), v(0), not(v(0))),
            (v(0), v(5), not(v(5))),
            (g1, v(6), not(v(6))),
            (v(6), g1, not(g1)),
            (g1, v(0), ffi::Cudd_ReadOne(dd)),
            (g1, not(v(1)), ffi::Cudd_ReadLogicZero(dd)),
            (v(2), v(3), v(2)),
            (v(2), v(3), not(v(2))),
            (f, ffi::Cudd_ReadOne(dd), f),
            (g1, f, ffi::Cudd_ReadOne(dd)),
        ] {
            let r = ffi::Cudd_bddIteConstant(dd, ff, gg, hh);
            row.push(if r as usize == 1 {
                "NC".to_string()
            } else if r == ffi::Cudd_ReadOne(dd) {
                "1".to_string()
            } else if r == ffi::Cudd_ReadLogicZero(dd) {
                "0".to_string()
            } else {
                format!("n{}", ffi::Cudd_DagSize(r))
            });
        }
        log.push(format!("iteconstant {}", row.join(" ")));

        // Cudd_bddExistAbstract: cube checks.
        let r1 = Cudd_bddExistAbstract(dd, f, ffi::Cudd_ReadLogicZero(dd));
        let ec1 = ffi::Cudd_ReadErrorCode(dd);
        Cudd_ClearErrorCode(dd);
        let r2 = Cudd_bddExistAbstract(dd, f, not(v(1)));
        let ec2 = ffi::Cudd_ReadErrorCode(dd);
        Cudd_ClearErrorCode(dd);
        log.push(format!("exist badcube {} {} {} {}", r1.is_null(), ec1, r2.is_null(), ec2));
        ffi::Cudd_RecursiveDeref(dd, g1);
        ffi::Cudd_RecursiveDeref(dd, f);
        log.push(format!("checks {} {}", ffi::Cudd_DebugCheck(dd), ffi::Cudd_CheckZeroRef(dd)));
        ffi::Cudd_Quit(dd);

        // Cudd_Reserve and cuddDestroySubtables with shifted subtables.
        let dd = ffi::Cudd_Init(4, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
        log.push(format!(
            "reserve {} {} {} size {}",
            Cudd_Reserve(dd, -1),
            Cudd_Reserve(dd, 0),
            Cudd_Reserve(dd, 40),
            ffi::Cudd_ReadSize(dd)
        ));
        log.push(format!("destroy0 {}", cuddDestroySubtables(dd, 0)));
        for _ in 0..3 {
            ffi::Cudd_bddNewVarAtLevel(dd, 1);
        }
        log.push(format!("after new size {} perm {}", ffi::Cudd_ReadSize(dd), c_perm(dd)));
        // A node using the first destroyed variable (checked first, before any
        // projection function is dereferenced) blocks the destruction.
        let h = ffi::Cudd_bddAnd(dd, ffi::Cudd_bddIthVar(dd, 4), ffi::Cudd_bddIthVar(dd, 0));
        ffi::Cudd_Ref(h);
        log.push(format!("destroy busy {} size {}", cuddDestroySubtables(dd, 3), ffi::Cudd_ReadSize(dd)));
        ffi::Cudd_RecursiveDeref(dd, h);
        log.push(format!("destroy {} size {} perm {}", cuddDestroySubtables(dd, 3), ffi::Cudd_ReadSize(dd), c_perm(dd)));
        let inv: Vec<String> = (0..ffi::Cudd_ReadSize(dd)).map(|i| ffi::Cudd_ReadInvPerm(dd, i).to_string()).collect();
        log.push(format!("invperm {} checks {} {}", inv.join(","), ffi::Cudd_DebugCheck(dd), ffi::Cudd_CheckZeroRef(dd)));
        let x = ffi::Cudd_bddAnd(dd, ffi::Cudd_bddIthVar(dd, 1), ffi::Cudd_bddIthVar(dd, 3));
        ffi::Cudd_Ref(x);
        log.push(format!("after destroy and {} {}", ffi::Cudd_DagSize(x), c_tt(dd, x, 4)));
        ffi::Cudd_RecursiveDeref(dd, x);
        ffi::Cudd_Quit(dd);
    }
    log
}

extern "C" {
    #[link_name = "Cudd_ShuffleHeap"]
    fn ffi_shuffle_raw(dd: *mut CMgr, permutation: *mut c_int) -> c_int;
}
unsafe fn ffi_shuffle(dd: *mut CMgr, p: &[c_int]) -> c_int {
    let mut v = p.to_vec();
    ffi_shuffle_raw(dd, v.as_mut_ptr())
}

/* ------------------------------------------------------------------ */
/* Rust side                                                           */
/* ------------------------------------------------------------------ */

static R_PRE_GC: AtomicUsize = AtomicUsize::new(0);
static R_POST_GC: AtomicUsize = AtomicUsize::new(0);

fn r_pre_gc(_dd: &mut DdManager, _s: &str, _d: usize) -> i32 {
    R_PRE_GC.fetch_add(1, Ordering::SeqCst);
    1
}
fn r_post_gc(_dd: &mut DdManager, _s: &str, _d: usize) -> i32 {
    R_POST_GC.fetch_add(1, Ordering::SeqCst);
    1
}
fn r_fail_hook(_dd: &mut DdManager, _s: &str, _d: usize) -> i32 {
    0
}

fn r_capture(dd: &mut DdManager, f: impl FnOnce(&mut DdManager)) -> String {
    let buf = difftest::SharedBuf::default();
    let old = dd.set_stdout(Box::new(buf.clone()));
    f(dd);
    dd.set_stdout(old);
    buf.text()
}

fn r_tt(dd: &DdManager, f: DdNode, n: usize) -> String {
    let mut s = String::new();
    let size = dd.read_size() as usize;
    for m in 0..(1usize << n) {
        let inp: Vec<i32> = (0..size).map(|i| if i < n { ((m >> i) & 1) as i32 } else { 0 }).collect();
        s.push(if dd.eval(f, &inp) == dd.read_one() { '1' } else { '0' });
    }
    s
}

fn r_perm(dd: &DdManager) -> String {
    (0..dd.read_size()).map(|i| dd.read_perm(i).to_string()).collect::<Vec<_>>().join(",")
}

fn r_build(dd: &mut DdManager) -> DdNode {
    let mut f = dd.read_logic_zero();
    dd.ref_(f);
    for i in 0..4 {
        let (xi, yi) = (dd.bdd_ith_var(i).unwrap(), dd.bdd_ith_var(i + 4).unwrap());
        let a = dd.bdd_and(xi, yi).unwrap();
        dd.ref_(a);
        let g = dd.bdd_or(f, a).unwrap();
        dd.ref_(g);
        dd.recursive_deref(a);
        dd.recursive_deref(f);
        f = g;
    }
    f
}

fn r_script() -> Vec<String> {
    let mut log = Vec::new();
    let mut dd = DdManager::init(N as u32, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let dd = &mut dd;
    log.push(format!("maxindex {}", DdManager::read_max_index()));
    log.push(format!(
        "settype {} {} {} {} {}",
        dd.bdd_set_pi_var(0),
        dd.bdd_set_ps_var(1),
        dd.bdd_set_ns_var(2),
        dd.bdd_set_pi_var(99),
        dd.bdd_set_ns_var(-1)
    ));
    for i in [0, 1, 2, 3, 99, -1] {
        log.push(format!("type {} {} {} {}", i, dd.bdd_is_pi_var(i), dd.bdd_is_ps_var(i), dd.bdd_is_ns_var(i)));
    }
    log.push(format!(
        "bind {} {} {} {} {} {}",
        dd.bdd_bind_var(3),
        dd.bdd_var_is_bound(3),
        dd.bdd_unbind_var(3),
        dd.bdd_var_is_bound(3),
        dd.bdd_unbind_var(99),
        dd.bdd_var_is_bound(99)
    ));
    log.push(format!(
        "group {} {} {} {} {}",
        dd.bdd_set_var_to_be_grouped(4),
        dd.bdd_is_var_to_be_grouped(4),
        dd.bdd_set_var_hard_group(5),
        dd.bdd_is_var_hard_group(5),
        dd.bdd_is_var_hard_group(4)
    ));
    log.push(format!(
        "ungroup {} {} {} {} {} {}",
        dd.bdd_reset_var_to_be_grouped(4),
        dd.bdd_reset_var_to_be_grouped(5),
        dd.bdd_is_var_to_be_grouped(4),
        dd.bdd_is_var_hard_group(5),
        dd.bdd_reset_var_to_be_grouped(99),
        dd.bdd_is_var_hard_group(99)
    ));
    let l0 = dd.read_loose_up_to();
    dd.set_loose_up_to(0);
    let l1 = dd.read_loose_up_to();
    dd.set_loose_up_to(5000);
    log.push(format!("looseupto {} {} {}", l0, l1, dd.read_loose_up_to()));
    let m0 = dd.read_max_reorderings();
    dd.set_max_reorderings(7);
    log.push(format!("maxreord {} {}", m0, dd.read_max_reorderings()));
    let r0 = dd.read_order_randomization();
    dd.set_order_randomization(3);
    log.push(format!("randomization {} {}", r0, dd.read_order_randomization()));
    log.push(format!(
        "stats {} {} {} {}",
        dd.read_nodes_freed(),
        dd.read_nodes_dropped(),
        dd.read_unique_look_ups(),
        dd.read_unique_links()
    ));
    let g0 = dd.read_max_growth_alternate();
    dd.set_max_growth_alternate(1.5);
    let c0 = dd.read_reordering_cycle();
    dd.set_reordering_cycle(2);
    log.push(format!("growthalt {} {} cycle {} {}", g0, dd.read_max_growth_alternate(), c0, dd.read_reordering_cycle()));
    let ml = dd.read_max_live();
    dd.set_max_live(100000);
    log.push(format!("maxlive {} {}", ml, dd.read_max_live()));
    let mi = dd.read_minus_infinity();
    log.push(format!("minusinf {}", dd.v(mi)));
    let t0 = dd.time_limited();
    let st = dd.read_start_time();
    dd.set_start_time(12345);
    let st2 = dd.read_start_time();
    dd.set_start_time(st);
    dd.update_time_limit();
    let nolimit = dd.read_time_limit();
    dd.set_time_limit(1_000_000);
    let t1 = dd.time_limited();
    dd.increase_time_limit(500);
    let inc = dd.read_time_limit();
    dd.update_time_limit();
    let upd = dd.read_time_limit();
    dd.unset_time_limit();
    log.push(format!(
        "time {} {} {} {} {} {} {}",
        t0,
        st2,
        nolimit == u64::MAX,
        t1,
        inc,
        upd <= 1_000_500 && upd > 900_000,
        dd.time_limited()
    ));
    let d0 = dd.dead_are_counted();
    dd.turn_on_count_dead();
    let d1 = dd.dead_are_counted();
    dd.turn_off_count_dead();
    log.push(format!("countdead {} {} {}", d0, d1, dd.dead_are_counted()));
    let e0 = dd.garbage_collection_enabled();
    dd.disable_garbage_collection();
    let e1 = dd.garbage_collection_enabled();
    dd.enable_garbage_collection();
    log.push(format!("gcenabled {} {} {}", e0, e1, dd.garbage_collection_enabled()));

    let f = r_build(dd);
    log.push(format!("f size {} perm {}", dd.dag_size(f), r_perm(dd)));
    log.push(format!("reduce none {} perm {}", dd.reduce_heap(R::None, 0), r_perm(dd)));
    log.push(format!("reduce minsize {} perm {}", dd.reduce_heap(R::Sift, 1 << 30), r_perm(dd)));
    dd.add_hook(r_fail_hook, CuddHookType::PreReorderingHook);
    log.push(format!("reduce failhook {} perm {}", dd.reduce_heap(R::Sift, 0), r_perm(dd)));
    dd.remove_hook(r_fail_hook, CuddHookType::PreReorderingHook);
    R_PRE_GC.store(0, Ordering::SeqCst);
    R_POST_GC.store(0, Ordering::SeqCst);
    dd.add_hook(r_pre_gc, CuddHookType::PreGcHook);
    dd.add_hook(r_post_gc, CuddHookType::PostGcHook);
    let er = dd.enable_reordering_reporting();
    let rr = dd.reordering_reporting();
    let out = r_capture(dd, |dd| {
        log.push(format!("reduce same {}", dd.reduce_heap(R::Same, 0)));
    });
    log.push(format!("reporting {} {} size {} perm {}", er, rr, dd.dag_size(f), r_perm(dd)));
    log.push(format!("report output:\n{}", filter_times(&out)));
    log.push(format!("next reordering {}", dd.read_next_reordering()));
    log.push(format!("disable reporting {} {}", dd.disable_reordering_reporting(), dd.reordering_reporting()));
    log.push(format!("gc hooks ran {} {}", R_PRE_GC.load(Ordering::SeqCst) > 0, R_POST_GC.load(Ordering::SeqCst) > 0));
    log.push(format!("gc hooks counts {} {}", R_PRE_GC.load(Ordering::SeqCst), R_POST_GC.load(Ordering::SeqCst)));
    dd.remove_hook(r_pre_gc, CuddHookType::PreGcHook);
    dd.remove_hook(r_post_gc, CuddHookType::PostGcHook);
    let em = dd.enable_ordering_monitoring();
    let om = dd.ordering_monitoring();
    let sh: Vec<i32> = (0..N).rev().collect();
    let out = r_capture(dd, |dd| {
        log.push(format!("shuffle {}", dd.shuffle_heap(&sh)));
        log.push(format!("reduce sift {}", dd.reduce_heap(R::Sift, 0)));
    });
    log.push(format!("monitoring {} {} perm {}", em, om, r_perm(dd)));
    log.push(format!("monitor output:\n{}", filter_times(&out)));
    log.push(format!("disable monitoring {} {}", dd.disable_ordering_monitoring(), dd.ordering_monitoring()));
    log.push(format!("f tt {}", r_tt(dd, f, N as usize)));
    let used = dd.read_cache_used_slots();
    log.push(format!("cache used in range {}", (0.0..=1.0).contains(&used)));

    let x0 = dd.add_ith_var(0).unwrap();
    dd.ref_(x0);
    let e = dd.add_const(std::f64::consts::E).unwrap();
    dd.ref_(e);
    let ten = dd.add_const(10.0).unwrap();
    dd.ref_(ten);
    let a = dd.add_ite(x0, e, ten).unwrap();
    dd.ref_(a);
    let la = dd.add_monadic_apply(DdMaop::Log, a).unwrap();
    dd.ref_(la);
    let mut inp = vec![0i32; dd.read_size() as usize];
    let v0 = dd.v(dd.eval(la, &inp));
    inp[0] = 1;
    let v1 = dd.v(dd.eval(la, &inp));
    let nonconst_null = dd.add_log(a).is_none();
    log.push(format!("addlog {} {:.12} {:.12} nonconst-null {}", dd.dag_size(la), v0, v1, nonconst_null));
    for n in [x0, e, ten, a, la] {
        dd.recursive_deref(n);
    }

    let v = |dd: &mut DdManager, i| dd.bdd_ith_var(i).unwrap();
    let (v0_, v1_, v2, v3, v5, v6) = (v(dd, 0), v(dd, 1), v(dd, 2), v(dd, 3), v(dd, 5), v(dd, 6));
    let g1 = dd.bdd_and(v0_, v1_).unwrap();
    dd.ref_(g1);
    let one = dd.read_one();
    let zero = dd.read_logic_zero();
    let mut row = Vec::new();
    for (ff, gg, hh) in [
        (v5, v0_, v0_.not()),
        (v0_, v5, v5.not()),
        (g1, v6, v6.not()),
        (v6, g1, g1.not()),
        (g1, v0_, one),
        (g1, v1_.not(), zero),
        (v2, v3, v2),
        (v2, v3, v2.not()),
        (f, one, f),
        (g1, f, one),
    ] {
        let r = dd.bdd_ite_constant(ff, gg, hh);
        row.push(if r == DD_NON_CONSTANT {
            "NC".to_string()
        } else if r == dd.read_one() {
            "1".to_string()
        } else if r == dd.read_logic_zero() {
            "0".to_string()
        } else {
            format!("n{}", dd.dag_size(r))
        });
    }
    log.push(format!("iteconstant {}", row.join(" ")));

    let r1 = dd.bdd_exist_abstract(f, zero);
    let ec1 = dd.read_error_code() as i32;
    dd.clear_error_code();
    let r2 = dd.bdd_exist_abstract(f, v1_.not());
    let ec2 = dd.read_error_code() as i32;
    dd.clear_error_code();
    log.push(format!("exist badcube {} {} {} {}", r1.is_none(), ec1, r2.is_none(), ec2));
    dd.recursive_deref(g1);
    dd.recursive_deref(f);
    log.push(format!("checks {} {}", dd.debug_check(), dd.check_zero_ref()));

    let mut dd2 = DdManager::init(4, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let dd = &mut dd2;
    log.push(format!("reserve {} {} {} size {}", dd.reserve(-1), dd.reserve(0), dd.reserve(40), dd.read_size()));
    log.push(format!("destroy0 {}", dd.cudd_destroy_subtables(0)));
    for _ in 0..3 {
        dd.bdd_new_var_at_level(1);
    }
    log.push(format!("after new size {} perm {}", dd.read_size(), r_perm(dd)));
    let (a6, a0) = (dd.bdd_ith_var(4).unwrap(), dd.bdd_ith_var(0).unwrap());
    let h = dd.bdd_and(a6, a0).unwrap();
    dd.ref_(h);
    log.push(format!("destroy busy {} size {}", dd.cudd_destroy_subtables(3), dd.read_size()));
    dd.recursive_deref(h);
    log.push(format!("destroy {} size {} perm {}", dd.cudd_destroy_subtables(3), dd.read_size(), r_perm(dd)));
    let inv: Vec<String> = (0..dd.read_size()).map(|i| dd.read_inv_perm(i).to_string()).collect();
    let checks = format!("{} {}", dd.debug_check(), dd.check_zero_ref());
    log.push(format!("invperm {} checks {}", inv.join(","), checks));
    let (b1, b3) = (dd.bdd_ith_var(1).unwrap(), dd.bdd_ith_var(3).unwrap());
    let x = dd.bdd_and(b1, b3).unwrap();
    dd.ref_(x);
    log.push(format!("after destroy and {} {}", dd.dag_size(x), r_tt(dd, x, 4)));
    dd.recursive_deref(x);
    log
}

#[test]
fn api_lockstep_with_c() {
    let c = c_script();
    let r = r_script();
    if std::env::var_os("COV_API_SHOW").is_some() {
        eprintln!("{}", r.join("\n"));
    }
    first_diff(&c, &r);
}

/// Rust-only accessors with no comparable C value (C stores raw pointers).
#[test]
fn api_rust_only_accessors() {
    let mut dd = DdManager::init(3, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    assert!(dd.read_application_hook().is_none());
    dd.set_application_hook(Some(Box::new(42u32)));
    let v = dd.read_application_hook().and_then(|h| h.downcast_mut::<u32>()).copied();
    assert_eq!(v, Some(42));
    dd.set_application_hook(None);
    assert!(dd.read_application_hook().is_none());
    fn oom(_: usize) {}
    let _old = dd.register_out_of_memory_callback(oom);
    dd.unregister_out_of_memory_callback();
    let buf = difftest::SharedBuf::default();
    let old = dd.set_stderr(Box::new(buf.clone()));
    let _ = write!(dd.read_stderr(), "hello");
    dd.set_stderr(old);
    assert_eq!(buf.text(), "hello");
    let f = dd.bdd_ith_var(0).unwrap();
    let g = dd.bdd_ith_var(1).unwrap();
    let h = dd.bdd_and(f, g).unwrap();
    dd.ref_(h);
    let used = dd.read_cache_used_slots();
    assert!((0.0..=1.0).contains(&used));
    dd.recursive_deref(h);
    assert_eq!(dd.read_error_code(), CuddErrorType::NoError);
    assert_eq!(dd.check_zero_ref(), 0);
}
