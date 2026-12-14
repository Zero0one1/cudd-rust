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

mod matrix {
    use cudd_capi::ffi::{DdManagerC, DdNodeC, FILE};
    use cudd_capi::manual::{Cudd_Init, Cudd_Quit, Cudd_addRead, Cudd_bddRead};
    use std::ffi::{c_char, c_int, c_void};

    extern "C" {
        fn fmemopen(buf: *mut c_void, size: usize, mode: *const c_char) -> *mut FILE;
        fn fclose(fp: *mut FILE) -> c_int;
        fn malloc_usable_size(p: *mut c_void) -> usize;
        fn free(p: *mut c_void);
    }

    /// The variable arrays that `Cudd_addRead`/`Cudd_bddRead` `realloc` must
    /// hold `nx` (`ny`) C pointers. Before the fix they were allocated with
    /// the size of the 4-byte Rust handles, and filling them overflowed the
    /// heap block (valgrind: "Invalid write of size 8" in t_extra).
    fn check(p: *mut *mut DdNodeC, n: c_int) {
        assert!(!p.is_null());
        let have = unsafe { malloc_usable_size(p as *mut c_void) };
        assert!(have >= n as usize * 8, "array of {n} pointers has only {have} bytes");
    }

    #[test]
    fn read_allocates_whole_pointer_arrays() {
        // 4096 x 1024 matrix: 12 row and 10 column variables.
        let text = b"4096 1024\n4095 1023 2.5\n17 3 1.0\n";
        unsafe {
            let dd: *mut DdManagerC = Cudd_Init(0, 0, 256, 1024, 0);
            let mut e: *mut DdNodeC = std::ptr::null_mut();
            let (mut x, mut y, mut xn, mut yn) =
                (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
            let (mut nx, mut ny, mut m, mut n) = (0, 0, 0, 0);
            let fp = fmemopen(text.as_ptr() as *mut c_void, text.len(), c"r".as_ptr());
            assert!(!fp.is_null());
            let r = Cudd_addRead(fp, dd, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2);
            fclose(fp);
            assert_eq!((r, nx, ny), (1, 12, 10));
            for (p, k) in [(x, nx), (y, ny), (xn, nx), (yn, ny)] {
                check(p, k);
                free(p as *mut c_void);
            }
            cudd_capi::generated::Cudd_RecursiveDeref(dd, e);

            let (mut bx, mut by) = (std::ptr::null_mut(), std::ptr::null_mut());
            let (mut nx, mut ny) = (0, 0);
            let arcs = b"4096 1024\n4095 1023\n17 3\n";
            let fp = fmemopen(arcs.as_ptr() as *mut c_void, arcs.len(), c"r".as_ptr());
            let r = Cudd_bddRead(fp, dd, &mut e, &mut bx, &mut by, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2);
            fclose(fp);
            assert_eq!((r, nx, ny), (1, 12, 10));
            check(bx, nx);
            check(by, ny);
            free(bx as *mut c_void);
            free(by as *mut c_void);
            cudd_capi::generated::Cudd_RecursiveDeref(dd, e);
            Cudd_Quit(dd);
        }
    }
}
