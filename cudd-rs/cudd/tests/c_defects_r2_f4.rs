//! Port choices for C defects verified in round 2 of the defect catalogue (C_DEFECTS_R2.md):
//! where C has undefined behaviour the port must panic on a bounds or handle check instead of
//! reading arbitrary memory. The C reproducers are in `c_defects/repro/`.

use cudd::{CuddReorderingType, DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// CD-146: `Cudd_addIte` with a constant condition other than 0/1 makes C take `cuddT` of a
/// constant (cuddAddIte.c:484, SIGSEGV under ASan). The port panics on the handle instead.
#[test]
fn cd146_add_ite_with_non_01_constant_condition_panics() {
    let mut dd = DdManager::init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    let two = dd.add_const(2.0).unwrap();
    dd.ref_(two);
    let three = dd.add_const(3.0).unwrap();
    dd.ref_(three);
    let four = dd.add_const(4.0).unwrap();
    dd.ref_(four);
    let r = catch_unwind(AssertUnwindSafe(|| dd.add_ite(two, three, four)));
    assert!(r.is_err(), "the port must reject a non-0/1 constant condition with a panic");
}

/// CD-147: `Cudd_bddSetPairIndex` does not check the pair index; lazy sifting then reads
/// `perm[pairIndex]` (cuddGroup.c:1629-1630, out of bounds in C). The setter is faithful (it
/// accepts the value); the port's lazy sifting panics on the index.
#[test]
fn cd147_out_of_range_pair_index_then_lazy_sift_panics() {
    let n: i32 = 8;
    let mut dd = DdManager::init(n as u32, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    let mut f = dd.read_logic_zero();
    dd.ref_(f);
    for i in 0..n - 1 {
        let a = dd.bdd_ith_var(i).unwrap();
        let b = dd.bdd_ith_var(i + 1).unwrap();
        let t = dd.bdd_and(a, b).unwrap();
        dd.ref_(t);
        let g = dd.bdd_or(f, t).unwrap();
        dd.ref_(g);
        dd.recursive_deref(t);
        dd.recursive_deref(f);
        f = g;
    }
    for i in 0..n {
        assert_eq!(dd.bdd_set_pair_index(i, 100_000 + i), 1);
    }
    assert_eq!(dd.bdd_read_pair_index(0), 100_000);
    let r = catch_unwind(AssertUnwindSafe(|| dd.reduce_heap(CuddReorderingType::LazySift, 0)));
    assert!(r.is_err(), "lazy sifting with an out-of-range pair index must panic, not read out of bounds");
}
