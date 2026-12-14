//! V-gaps: `cuddDestroySubtables` refusing a destruction, against the C
//! library.
//!
//! C defect (reproduced by the port, pinned here): the check loop
//! dereferences the projection function of each variable as soon as that
//! variable passes the check, so when a later variable of the range is
//! still in use the function returns 0 with the earlier projection
//! functions already dead (ref 0, counted in `dead`). The next garbage
//! collection frees them while `vars[]` still points to them.

use cudd::DdManager;
use difftest::ffi::{self, DdManager as CMgr};
use std::os::raw::c_int;

extern "C" {
    fn cuddDestroySubtables(dd: *mut CMgr, n: c_int) -> c_int;
}

const N: i32 = 6;

/// (return value, dead before, dead after, size after) of destroying the
/// last two variables while the last one is used by `x0 & x(N-1)`.
#[derive(Debug, PartialEq)]
struct Obs {
    ret: i32,
    dead_before: u32,
    dead_after: u32,
    size: i32,
}

#[test]
fn refused_destroy_subtables_matches_c() {
    // SAFETY: plain C calls on a manager created here; the manager is only
    // inspected (no garbage collection) after the refusal, then freed.
    let c = unsafe {
        let dd = ffi::Cudd_Init(N as u32, 0, 256, 1024, 0);
        let f = ffi::Cudd_bddAnd(dd, ffi::Cudd_bddIthVar(dd, 0), ffi::Cudd_bddIthVar(dd, N - 1));
        ffi::Cudd_Ref(f);
        let dead_before = ffi::Cudd_ReadDead(dd);
        let ret = cuddDestroySubtables(dd, 2);
        let o = Obs { ret, dead_before, dead_after: ffi::Cudd_ReadDead(dd), size: ffi::Cudd_ReadSize(dd) };
        ffi::Cudd_Quit(dd);
        o
    };
    let mut dd = DdManager::init(N as u32, 0, 256, 1024, 0).unwrap();
    let (a, w) = (dd.bdd_ith_var(0).unwrap(), dd.bdd_ith_var(N - 1).unwrap());
    let f = dd.bdd_and(a, w).unwrap();
    dd.ref_(f);
    let dead_before = dd.read_dead();
    let ret = dd.cudd_destroy_subtables(2);
    let r = Obs { ret, dead_before, dead_after: dd.read_dead(), size: dd.read_size() };
    assert_eq!(c, r);
    // The defect: refused, yet the projection function of x(N-2) is dead.
    assert_eq!(r, Obs { ret: 0, dead_before: 0, dead_after: 1, size: N });
    let v = dd.bdd_ith_var(N - 2).unwrap();
    assert_eq!(dd.node_ref_count(v), 0);
}
