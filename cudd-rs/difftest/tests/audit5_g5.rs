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

use std::cell::Cell;
use std::os::raw::{c_char, c_int, c_uint, c_void};

use difftest::ffi;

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

#[test]
fn g5_sweep_with_autodyn_sift() {
    let mut total_c = 0u64;
    for seed in 300..=323u64 {
        let mut cfg = difftest::RunConfig::new(seed + salt() * 1000, 1200);
        cfg.max_vars = 12;
        if seed % 2 == 1 {
            // Tiny tables as well: garbage collections inside the retries.
            cfg.unique_slots = 16;
            cfg.cache_size = 64;
        }
        C_REORDERINGS.with(|c| c.set(0));
        let next = 40 + (seed % 5) as u32 * 30;
        let res = difftest::ops_g5::run_g5_setup(&cfg, 50, &mut |c, r| {
            // SAFETY: plain C calls on the live manager of this run.
            unsafe {
                Cudd_AutodynEnable(c.dd, C_REORDER_SIFT);
                Cudd_SetNextReordering(c.dd, next);
                assert_eq!(Cudd_AddHook(c.dd, count_reordering, CUDD_POST_REORDERING_HOOK), 1);
            }
            r.dd.autodyn_enable(cudd::CUDD_REORDER_SIFT);
            r.dd.set_next_reordering(next);
        });
        if let Err(m) = res {
            panic!("{}", m);
        }
        total_c += C_REORDERINGS.with(|c| c.get());
    }
    eprintln!("g5 autodyn sweep: {} reorderings in C", total_c);
    assert!(total_c > 0, "no reordering happened");
}
