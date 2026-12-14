//! AUDIT6: per-manager state of the shim must not outlive `Cudd_Quit`.
//!
//! A manager created right after `Cudd_Quit` usually gets the freed
//! manager's address. Before the fix, the shim's side tables (keyed by that
//! address) still held the old application hook, out-of-memory callback and
//! timeout handler, so the new manager saw them. C's answers for a fresh
//! manager: `Cudd_RegisterOutOfMemoryCallback` returns `Cudd_OutOfMem`,
//! `Cudd_ReadTimeoutHandler` returns `NULL`; `Cudd_ReadApplicationHook` is
//! an uninitialised read in C (`dd->hooks` is never set by `Cudd_Init`),
//! and `NULL` here. Also `Cudd_UnregisterOutOfMemoryCallback` installs
//! `Cudd_OutOfMemSilent`, which the next registration must return.

use cudd_capi::ffi::DdManagerC;
use cudd_capi::generated::{Cudd_OutOfMem, Cudd_OutOfMemSilent};
use cudd_capi::manual::*;
use std::ffi::c_void;

unsafe extern "C" fn my_oom(_size: usize) {}
unsafe extern "C" fn my_toh(_dd: *mut DdManagerC, _arg: *mut c_void) {}

fn same_fn(a: DdOomfpC, b: unsafe extern "C" fn(usize)) -> bool {
    a as usize == b as usize
}

#[test]
fn quit_forgets_per_manager_state() {
    let mut reused = 0;
    for _ in 0..10 {
        unsafe {
            let a = Cudd_Init(2, 0, 256, 1024, 0);
            assert!(!a.is_null());
            Cudd_SetApplicationHook(a, 0x1234 as *mut c_void);
            Cudd_RegisterOutOfMemoryCallback(a, my_oom);
            Cudd_RegisterTimeoutHandler(a, Some(my_toh), 0x5678 as *mut c_void);
            Cudd_Quit(a);
            let b = Cudd_Init(2, 0, 256, 1024, 0);
            if b == a {
                reused += 1;
            }
            assert!(Cudd_ReadApplicationHook(b).is_null(), "stale application hook");
            let mut arg = 1 as *mut c_void;
            assert!(Cudd_ReadTimeoutHandler(b, &mut arg).is_none(), "stale timeout handler");
            assert!(arg.is_null());
            assert!(same_fn(Cudd_RegisterOutOfMemoryCallback(b, my_oom), Cudd_OutOfMem), "stale OOM callback");
            Cudd_Quit(b);
        }
    }
    // The test is only meaningful if the allocator reused the address.
    assert!(reused > 0, "no manager address was reused; the test did not exercise the stale case");
}

#[test]
fn unregister_oom_callback_installs_silent() {
    unsafe {
        let dd = Cudd_Init(2, 0, 256, 1024, 0);
        assert!(same_fn(Cudd_RegisterOutOfMemoryCallback(dd, my_oom), Cudd_OutOfMem));
        Cudd_UnregisterOutOfMemoryCallback(dd);
        assert!(same_fn(Cudd_RegisterOutOfMemoryCallback(dd, Cudd_OutOfMem), Cudd_OutOfMemSilent));
        Cudd_Quit(dd);
    }
}
