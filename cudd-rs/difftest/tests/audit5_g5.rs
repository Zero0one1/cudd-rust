//! AUDIT5: rare paths of the G5 procedures (cuddApprox, cuddSubsetHB,
//! cuddSubsetSP, cuddDecomp, cuddSplit, cuddExport, ...) against the C
//! library.
//!
//! `run_g5` never enables automatic reordering, so the `reordered` retry
//! loops of the G5 procedures (a reordering inside `cuddUniqueInter` makes
//! the recursion return NULL, the tables are freed and the procedure starts
//! again) are not exercised by the G5 sweep. Here the same sweep runs with
//! `Cudd_AutodynEnable(SIFT)` and a low reordering threshold on both
//! sides. Seeds: `CUDD_DIFFTEST_SALT` (times 1000) is added to every seed.
//!
//! The core operations of the sweep include `Op::Tree` (variable group
//! trees; kind 0 calls `Mtr_MakeGroup` directly on the manager's tree, see
//! C_DEFECTS CD-089). With such a tree, automatic sifting can loop forever,
//! in C and in the port alike: seed 308 with salt 77 (`AUDIT5_SEED=308
//! CUDD_DIFFTEST_SALT=77 ... -- --ignored debug_one_seed`, with
//! `AUDIT5_DEFECTS=1`) spins in `ddGroupSiftingDown` (cuddGroup.c:1310,
//! "Find bottom of y group", whose `subtables[].next` cycle never returns
//! to `y`) inside the `Cudd_bddOr` of step 1138; the Rust side, run first,
//! hangs at the same step. That is a C defect in the group-tree reordering
//! code (outside G5; a reproduction of CD-089, not root-caused further),
//! so the sweep replaces `Op::Tree` by `Op::ReadNodeCount` (the random
//! sequence is unchanged).
//!
//! Second C defect, in G5 itself: when the `h2` recursion of
//! `BuildConjuncts` (cuddDecomp.c:1881-1889) returns NULL because of a
//! reordering, C dereferences `factorsNv->g` and `factorsNnv->h` a second
//! time (they were released at lines 1878-1879). Reference counts underflow
//! (`ref = 4294967295` in `Cudd_DebugCheck`) and live nodes can be freed.
//! The port copied this until 2026-12-24 (P-34) and is now correct; see
//! `gen_conj_decomp_double_deref_under_reordering`. C_DEFECTS CD-044
//! (failure paths, class entry), item 4. The sweep
//! therefore replaces `Cudd_bddGen{Conj,Disj}Decomp` by
//! `Cudd_bddIter{Conj,Disj}Decomp`.
//!
//! Third C defect: `Cudd_DumpDDcal` can give two nodes the same name when a
//! reordering starts inside it (CD-150). Which nodes depends on their
//! addresses, so the two sides differ. The sweep dumps the factored form
//! instead.

use std::cell::Cell;
use std::os::raw::{c_char, c_int, c_uint, c_void};

use difftest::ffi;
use difftest::ops_g5::G5Op;

extern "C" {
    fn Cudd_AutodynEnable(unique: *mut ffi::DdManager, method: c_int);
    fn Cudd_SetNextReordering(dd: *mut ffi::DdManager, next: c_uint);
    fn Cudd_AddHook(
        dd: *mut ffi::DdManager,
        f: extern "C" fn(*mut ffi::DdManager, *const c_char, *mut c_void) -> c_int,
        where_: c_int,
    ) -> c_int;
}

/// `CUDD_POST_REORDERING_HOOK` (cudd.h, `Cudd_HookType`).
const CUDD_POST_REORDERING_HOOK: c_int = 3;
/// `CUDD_REORDER_SIFT` (cudd.h, `Cudd_ReorderingType`).
const C_REORDER_SIFT: c_int = 4;

thread_local! {
    static C_REORDERINGS: Cell<u64> = const { Cell::new(0) };
}

extern "C" fn count_reordering(_dd: *mut ffi::DdManager, _s: *const c_char, _d: *mut c_void) -> c_int {
    C_REORDERINGS.with(|c| c.set(c.get() + 1));
    1
}

fn salt() -> u64 {
    std::env::var("CUDD_DIFFTEST_SALT").ok().and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// Runs the G5 sweep for one seed with automatic sifting on both sides.
/// Returns the number of reorderings in C. With `defects` the operations
/// that hit the two C defects described above are kept.
fn autodyn_try(seed: u64, salt: u64, verbose: bool, defects: bool, check_every: Option<usize>) -> Result<u64, difftest::Mismatch> {
    let mut cfg = difftest::RunConfig::new(seed + salt * 1000, 1200);
    cfg.max_vars = 12;
    cfg.verbose = verbose;
    if let Some(n) = check_every {
        cfg.check_every = n;
    }
    if seed % 2 == 1 {
        // Tiny tables as well: garbage collections inside the retries.
        cfg.unique_slots = 16;
        cfg.cache_size = 64;
    }
    C_REORDERINGS.with(|c| c.set(0));
    let next = 40 + (seed % 5) as u32 * 30;
    difftest::ops_g5::run_g5_setup(
        &cfg,
        50,
        &mut |c, r| {
            // SAFETY: plain C calls on the live manager of this run.
            unsafe {
                Cudd_AutodynEnable(c.dd, C_REORDER_SIFT);
                Cudd_SetNextReordering(c.dd, next);
                assert_eq!(Cudd_AddHook(c.dd, count_reordering, CUDD_POST_REORDERING_HOOK), 1);
            }
            r.dd.autodyn_enable(cudd::CUDD_REORDER_SIFT);
            r.dd.set_next_reordering(next);
        },
        &|op| match op {
            difftest::Op::Tree(..) if !defects => difftest::Op::ReadNodeCount,
            op => op,
        },
        &|op| match op {
            G5Op::Decomp(a, k @ (4 | 5)) if !defects => G5Op::Decomp(a, k - 2),
            G5Op::Dump(4, a, b, s) if !defects => G5Op::Dump(5, a, b, s),
            op => op,
        },
    )?;
    Ok(C_REORDERINGS.with(|c| c.get()))
}

fn autodyn_run(seed: u64, salt: u64, verbose: bool, defects: bool) -> u64 {
    let check_every = std::env::var("AUDIT5_CHECK_EVERY").ok().and_then(|v| v.parse().ok());
    autodyn_try(seed, salt, verbose, defects, check_every).unwrap_or_else(|m| panic!("{}", m))
}

#[test]
fn g5_sweep_with_autodyn_sift() {
    let mut total_c = 0u64;
    let trace = std::env::var("AUDIT5_TRACE").is_ok();
    for seed in 300..=339u64 {
        if trace {
            eprintln!("seed {}", seed);
        }
        total_c += autodyn_run(seed, salt(), false, false);
    }
    eprintln!("g5 autodyn sweep: {} reorderings in C", total_c);
    assert!(total_c > 0, "no reordering happened");
}

/// The `BuildConjuncts` double dereference of C (module doc): seed 323 with salt 9001, `Cudd_DebugCheck`
/// after every step. Step 990 is `Cudd_bddGenConjDecomp` with a reordering
/// inside the `h2` recursion; afterwards the C manager fails
/// `Cudd_DebugCheck` and the Rust manager passes.
/// (With salt 77, seed 326, the same corruption after the
/// `Cudd_bddGenConjDecomp` of step 267 makes C abort in the garbage
/// collection of step 276.)
#[test]
fn gen_conj_decomp_double_deref_under_reordering() {
    let m = autodyn_try(323, 9001, false, true, Some(1)).expect_err("the C defect no longer shows");
    assert_eq!(m.step, 990, "{}", m);
    assert_eq!(m.what, "DebugCheck C 1 Rust 0");
}

/// Debugging aid: `AUDIT5_SEED=<seed> cargo test ... -- --ignored
/// --nocapture debug_one_seed` runs one seed verbosely (`AUDIT5_DEFECTS=1`
/// keeps the defect-triggering operations, `AUDIT5_CHECK_EVERY=<n>` sets
/// the `Cudd_DebugCheck` period, `AUDIT5_WATCHDOG=<secs>` prints native
/// backtraces after that many seconds).
#[test]
#[ignore]
fn debug_one_seed() {
    let seed: u64 = std::env::var("AUDIT5_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(300);
    if let Some(secs) = std::env::var("AUDIT5_WATCHDOG").ok().and_then(|v| v.parse::<u64>().ok()) {
        watchdog(secs);
    }
    autodyn_run(seed, salt(), true, std::env::var("AUDIT5_DEFECTS").is_ok());
}

extern "C" {
    fn signal(sig: c_int, handler: extern "C" fn(c_int)) -> usize;
    fn pthread_self() -> u64;
    fn pthread_kill(thread: u64, sig: c_int) -> c_int;
    fn backtrace(buffer: *mut *mut c_void, size: c_int) -> c_int;
    fn backtrace_symbols_fd(buffer: *const *mut c_void, size: c_int, fd: c_int);
}

extern "C" fn print_backtrace(_sig: c_int) {
    let mut buf = [std::ptr::null_mut::<c_void>(); 64];
    // SAFETY: glibc backtrace into a local buffer, symbols written to fd 2.
    unsafe {
        let n = backtrace(buf.as_mut_ptr(), 64);
        backtrace_symbols_fd(buf.as_ptr(), n, 2);
    }
}

/// Debugging aid (ptrace is not available here): after `secs` seconds,
/// prints the native backtrace of the calling thread every 2 seconds
/// (SIGUSR1 + glibc `backtrace_symbols_fd`).
fn watchdog(secs: u64) {
    const SIGUSR1: c_int = 10;
    // SAFETY: installs a handler; pthread ids are passed by value.
    unsafe {
        signal(SIGUSR1, print_backtrace);
        let me = pthread_self();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(secs));
            for _ in 0..3 {
                eprintln!("=== watchdog backtrace ===");
                pthread_kill(me, SIGUSR1);
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        });
    }
}

extern "C" {
    fn Cudd_SetMaxReorderings(dd: *mut ffi::DdManager, mr: c_uint);
    fn Cudd_ReadMaxReorderings(dd: *mut ffi::DdManager) -> c_uint;
}

/// C defect (core, not G5), found while chasing the salt-77 hang: when
/// `keys - dead >= nextDyn` but `keys - dead < 10`, `cuddUniqueInter`
/// calls `Cudd_ReduceHeap(..., 10)`, which returns 1 early (below its
/// `minsize`) without reordering. Before that it has already decremented
/// `maxReorderings`, and the early return leaves `dd->reordered == 0`, so
/// `cuddUniqueInter` returns NULL, the caller's `do { } while (reordered
/// == 1)` loop does not retry, and `Cudd_bddAnd` returns NULL with
/// `Cudd_ReadErrorCode == CUDD_NO_ERROR`: a spurious failure. `nextDyn`
/// can fall below 10 on its own after a reordering with few live nodes.
///
/// This is C_DEFECTS CD-012. The port reproduces it exactly (NULL,
/// NoError, maxReorderings 999, 0 reorderings).
#[test]
fn autodyn_below_minsize_spurious_null() {
    const MAX: u32 = 1000;
    // C
    // SAFETY: plain C calls; the manager is freed at the end.
    let (c_keys, c_ok, c_size, c_max, c_reord, c_err) = unsafe {
        let dd = ffi::Cudd_Init(0, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
        let x: Vec<_> = (0..4).map(|_| ffi::Cudd_bddNewVar(dd)).collect();
        let live = ffi::Cudd_ReadKeys(dd) - ffi::Cudd_ReadDead(dd);
        Cudd_AutodynEnable(dd, C_REORDER_SIFT);
        Cudd_SetNextReordering(dd, live);
        Cudd_SetMaxReorderings(dd, MAX);
        let f = ffi::Cudd_bddAnd(dd, x[0], x[1]);
        let ok = !f.is_null();
        let size = if ok { ffi::Cudd_DagSize(f) } else { -1 };
        let out = (
            live,
            ok,
            size,
            Cudd_ReadMaxReorderings(dd),
            ffi::Cudd_ReadReorderings(dd),
            ffi::Cudd_ReadErrorCode(dd),
        );
        ffi::Cudd_Quit(dd);
        out
    };
    assert!(c_keys < 10, "the scenario needs fewer than 10 live nodes, C has {}", c_keys);
    assert!(!c_ok, "C no longer returns the spurious NULL");
    assert_eq!((c_max, c_reord, c_err), (MAX - 1, 0, 0));
    // Rust
    let mut dd = cudd::DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let x: Vec<_> = (0..4).map(|_| dd.bdd_new_var().unwrap()).collect();
    let live = dd.read_keys() - dd.read_dead();
    dd.autodyn_enable(cudd::CUDD_REORDER_SIFT);
    dd.set_next_reordering(live);
    dd.set_max_reorderings(MAX);
    let f = dd.bdd_and(x[0], x[1]);
    let r_size = f.map_or(-1, |f| dd.dag_size(f));
    assert_eq!(live, c_keys);
    assert_eq!(dd.read_error_code(), cudd::CuddErrorType::NoError);
    assert_eq!(
        (f.is_some(), r_size, dd.read_max_reorderings(), dd.read_reorderings()),
        (c_ok, c_size, c_max, c_reord)
    );
}
