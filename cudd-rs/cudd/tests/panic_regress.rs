//! Regression tests of the V-panic work package: misuse of the public API
//! that panicked (or aborted) in the port, where C returns a result or an
//! error, and the argument checks of the `cudd::obj` layer.
//!
//! The expected C results come from probes against the C library (noted at
//! each test).

use std::cell::RefCell;

use cudd::obj::{Bdd, Cudd, CuddError};
use cudd::DdManager;

fn new_dd(nvars: i32) -> DdManager {
    DdManager::init(nvars as u32, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap()
}

// C (`Cudd_bddSwapVariables`, `Cudd_addSwapVariables`, `Cudd_SetVarMap` +
// `Cudd_bddVarMap` with n = -1 and n = 0): the loops over `n` do not run and
// the results are `f` itself (probe: c/negn.c).
#[test]
fn negative_n_swaps_nothing_like_c() {
    let mut dd = new_dd(4);
    let x: Vec<_> = (0..2).map(|i| dd.bdd_ith_var(i).unwrap()).collect();
    let y: Vec<_> = (2..4).map(|i| dd.bdd_ith_var(i).unwrap()).collect();
    let f = dd.bdd_and(x[0], x[1].not()).unwrap();
    dd.ref_(f);
    for n in [-1, 0, i32::MIN] {
        assert_eq!(dd.bdd_swap_variables(f, &x, &y, n), Some(f));
        assert_eq!(dd.set_var_map(&x, &y, n), 1);
        assert_eq!(dd.bdd_var_map(f), Some(f));
    }
    let fa = dd.bdd_to_add(f).unwrap();
    dd.ref_(fa);
    let ax: Vec<_> = (0..2).map(|i| dd.add_ith_var(i).unwrap()).collect();
    for &v in &ax {
        dd.ref_(v);
    }
    let ay: Vec<_> = (2..4).map(|i| dd.add_ith_var(i).unwrap()).collect();
    for &v in &ay {
        dd.ref_(v);
    }
    for n in [-1, 0, i32::MIN] {
        assert_eq!(dd.add_swap_variables(fa, &ax, &ay, n), Some(fa));
    }
    // Valid inputs are unchanged: a real swap.
    dd.set_var_map(&x, &y, 2);
    let g = dd.bdd_var_map(f).unwrap();
    dd.ref_(g);
    assert_eq!(dd.bdd_swap_variables(f, &x, &y, 2), Some(g));
    assert_ne!(g, f);
    for v in ax.into_iter().chain(ay) {
        dd.recursive_deref(v);
    }
    dd.recursive_deref(fa);
    dd.recursive_deref(g);
    dd.recursive_deref(f);
    assert_eq!(dd.check_zero_ref(), 0);
}

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn log_handler(m: &str) {
    LOG.with(|l| l.borrow_mut().push(m.to_string()));
}

fn logged() -> Vec<String> {
    LOG.with(|l| l.borrow().clone())
}

/// A manager whose error handler records the messages (per test thread).
fn mgr_with_log() -> Cudd {
    let mgr = Cudd::new();
    mgr.set_stderr(Box::new(std::io::sink()));
    mgr.set_handler(log_handler);
    mgr
}

#[test]
fn different_managers_are_errors() {
    let m1 = mgr_with_log();
    let m2 = Cudd::new();
    let x = m1.bdd_var(0).unwrap();
    let y = m2.bdd_var(0).unwrap();
    assert_eq!(x.and(&y), Err(CuddError::DifferentManager));
    assert_eq!(x.ite(&y, &x), Err(CuddError::DifferentManager));
    assert_eq!(x.swap_variables(&[x.clone()], &[y.clone()]), Err(CuddError::DifferentManager));
    assert_eq!(m1.xeqy(&[x.clone()], &[y.clone()]), Err(CuddError::DifferentManager));
    assert_eq!(CuddError::DifferentManager.to_string(), "Operands come from different manager.");
    assert_eq!(logged()[0], "Operands come from different manager.");
    // The operators and the bool-returning methods still panic.
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| x.leq(&y)));
    assert!(r.is_err());
}

#[test]
fn invalid_arguments_are_errors() {
    let mgr = mgr_with_log();
    let v: Vec<Bdd> = (0..4).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let f = &v[0] & !&v[1];
    let inv = Err(CuddError::InvalidArg);
    // Substitution arrays: short, or an entry that is not a variable.
    assert_eq!(f.permute(&[1, 0]).map(|_| ()), inv);
    assert_eq!(f.permute(&[1, 0, 2, 4]).map(|_| ()), inv);
    assert_eq!(f.permute(&[1, 0, 2, -1]).map(|_| ()), inv);
    assert_eq!(f.vector_compose(&v[..2]).map(|_| ()), inv);
    assert_eq!(f.swap_variables(&v[..2], &v[2..3]).map(|_| ()), inv);
    // Variable indices.
    assert_eq!(f.decreasing(4).map(|_| ()), inv);
    assert_eq!(f.decreasing(-1).map(|_| ()), inv);
    assert_eq!(mgr.bdd_new_var_at_level(-1).map(|_| ()), inv);
    // Permutations of the wrong length or with duplicates.
    assert_eq!(mgr.shuffle_heap(&[0, 1, 2]), inv);
    assert_eq!(mgr.shuffle_heap(&[0, 1, 1, 3]), inv);
    assert_eq!(mgr.shuffle_heap(&[0, 1, 2, 4]), inv);
    // Vectors of variables.
    assert_eq!(mgr.xgty(&[], &[], &[]).map(|_| ()), inv);
    assert_eq!(mgr.xeqy(&v[..2], &v[2..3]).map(|_| ()), inv);
    // `inequality(i32::MIN, ..)` is the constant one, as in C (see
    // `extreme_constants_in_priority_functions_like_c`).
    assert_eq!(mgr.bdd_compute_cube(&v, Some(&[1, 0])).map(|_| ()), inv);
    // Counts.
    assert_eq!(f.count_minterm(i32::MIN).map(|_| ()), inv);
    assert_eq!(f.apa_count_minterm(-1), None);
    assert_eq!(mgr.add_residue(3, 0, 0, 0).map(|_| ()), inv);
    assert_eq!(mgr.add_residue(3, 2, 0, -1).map(|_| ()), inv);
    let z = mgr.zdd_var(0).unwrap();
    assert_eq!(z.subset1(-1).map(|_| ()), inv);
    assert_eq!(z.change(i32::MAX).map(|_| ()), inv);
    assert!(logged().iter().all(|m| m == "Invalid argument."));
    // Valid arguments still work.
    let p = f.permute(&[1, 0, 2, 3]).unwrap();
    assert_eq!(p, &v[1] & !&v[0]);
    mgr.shuffle_heap(&[3, 2, 1, 0]).unwrap();
    assert_eq!(mgr.read_perm(0), 3);
    assert_eq!(f.count_minterm(4).unwrap(), 4.0);
    // C's sanity check of addResidue (n < 1 && m < 2) is kept: C returns
    // NULL without an error code, which C++ reports as unexpected.
    assert_eq!(mgr.add_residue(0, 1, 0, 0).map(|_| ()), Err(CuddError::Unexpected));
}

// `Cudd::Hamming` passes ADD projection functions to `Cudd_addHamming`,
// which treats them as BDDs: C crashes (probe: c/ham.c). The port maps them
// to the BDD variables, the C result for BDD variables.
#[test]
fn hamming_takes_add_variables() {
    let mgr = mgr_with_log();
    let x: Vec<_> = (0..2).map(|i| mgr.add_var(i).unwrap()).collect();
    let y: Vec<_> = (2..4).map(|i| mgr.add_var(i).unwrap()).collect();
    let h = mgr.hamming(&x, &y).unwrap();
    let mut want = mgr.add_zero();
    for i in 0..2 {
        let d = mgr.bdd_var(i).unwrap().xor(&mgr.bdd_var(i + 2).unwrap()).unwrap();
        want = want.plus(&d.to_add().unwrap()).unwrap();
    }
    assert_eq!(h, want);
    // Not a projection function.
    let two = x[0].plus(&x[0]).unwrap();
    assert_eq!(mgr.hamming(&[two], &y[..1]).map(|_| ()), Err(CuddError::InvalidArg));
}

// C: Cudd_LdblCountMinterm(x0, INT_MAX) computes powl(2, INT_MAX +
// LDBL_MIN_EXP) = HUGE_VALL and returns CUDD_OUT_OF_MEM (-1); 16000
// variables give 2^15999. The port's long double emulation overflowed an
// exponent computation (a panic).
#[test]
fn ldbl_count_minterm_with_huge_nvars_is_out_of_mem_like_c() {
    let mut dd = new_dd(6);
    let x0 = dd.bdd_ith_var(0).unwrap();
    let one = dd.read_one();
    assert_eq!(dd.ldbl_count_minterm(x0, i32::MAX), cudd::cudd::util_g1::LongDouble::OUT_OF_MEM);
    assert_eq!(dd.ldbl_count_minterm(one, i32::MAX - 20000), cudd::cudd::util_g1::LongDouble::OUT_OF_MEM);
    let big = dd.ldbl_count_minterm(x0, 16000);
    assert_eq!(big, cudd::cudd::util_g1::LongDouble::pow2(15999));
}

// A clone during a `manager()` borrow queues its Cudd_Ref; a later drop
// outside the borrow must run the queued operations first. Otherwise the
// queued Cudd_Ref revives a dead node without fixing the dead counts, and
// Cudd_DebugCheck fails.
#[test]
fn queued_ref_runs_before_a_later_drop() {
    let m = Cudd::new();
    m.set_stderr(Box::new(std::io::sink()));
    let f = m.bdd_var(0).unwrap() & m.bdd_var(1).unwrap();
    {
        let _dd = m.manager();
        let g = f.clone();
        drop(g);
    }
    drop(f);
    let mut dd = m.manager();
    assert_eq!(dd.debug_check(), 0);
    assert_eq!(dd.check_zero_ref(), 0);
}

// Arguments on which C recurses without end, reads out of bounds or crashes
// (C probes noted): the object layer returns InvalidArg.
#[test]
fn more_invalid_arguments_are_errors() {
    let mgr = mgr_with_log();
    let inv = Err(CuddError::InvalidArg);
    let v: Vec<Bdd> = (0..4).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let a: Vec<_> = (0..4).map(|i| mgr.add_var(i).unwrap()).collect();
    let f = &v[0] & &v[1];
    // Cudd_SplitSet: repeated variables, or more minterms than f has
    // (C: segmentation fault).
    assert_eq!(f.split_set(&[v[0].clone(), v[0].clone(), v[1].clone()], 1.0).map(|_| ()), inv);
    assert_eq!(v[1].split_set(&v[..2], 3.0).map(|_| ()), inv);
    assert!(v[1].split_set(&v[..2], 2.0).is_ok());
    // Short paths and compression: numVars below the support size (C
    // writes past pathLengthArray).
    let g = &v[0] & &v[1] & &v[2];
    assert_eq!(g.subset_short_paths(1, 4, false).map(|_| ()), inv);
    assert_eq!(g.superset_compress(2, 4).map(|_| ()), inv);
    assert!(g.subset_short_paths(0, 4, false).is_ok());
    assert!(g.subset_compress(3, 4).is_ok());
    // ADD ite with a condition that is not a 0-1 ADD, Xeqy and Walsh of
    // ADDs that are not variables (C recurses without end).
    let two = a[0].plus(&a[0]).unwrap();
    assert_eq!(two.ite(&a[1], &a[2]).map(|_| ()), inv);
    assert!(a[0].ite(&a[1], &a[2]).is_ok());
    assert_eq!(mgr.add_xeqy(&[two.clone()], &a[1..2]).map(|_| ()), inv);
    assert_eq!(mgr.walsh(&a[..1], &[two.clone()]).map(|_| ()), inv);
    // Cudd_addResidue with n < 0 returns an uninitialized entry (C crashes).
    assert_eq!(mgr.add_residue(-1, 2, 0, 0).map(|_| ()), inv);
    assert!(mgr.add_residue(0, 3, 0, 0).is_ok());
    // Cudd_bddAndAbstract does not check the cube: a complemented cube.
    assert_eq!(f.and_abstract(&v[2], &mgr.bdd_zero()).map(|_| ()), inv);
    assert_eq!(f.and_abstract(&v[2], &!&v[1]).map(|_| ()), inv);
    assert!(f.and_abstract(&v[2], &v[1]).is_ok());
    // Constants where C reads x[i]->index.
    let one = mgr.bdd_one();
    assert_eq!(f.swap_variables(&[one.clone()], &v[..1]).map(|_| ()), inv);
    assert_eq!(f.pick_one_minterm(&[v[0].clone(), one]).map(|_| ()), inv);
    assert_eq!(a[0].swap_variables(&[mgr.add_one()], &a[..1]).map(|_| ()), inv);
    // Cudd_zddProduct after a ZDD reordering (cuddZddGetCofactors3 reads
    // permZ of a level; C crashes).
    let z: Vec<_> = (0..4).map(|i| mgr.zdd_var(i).unwrap()).collect();
    assert!(z[0].product(&z[1]).is_ok());
    mgr.zdd_shuffle_heap(&[1, 0, 2, 3]).unwrap();
    assert_eq!(z[0].product(&z[1]).map(|_| ()), inv);
    assert_eq!(z[0].weak_div(&z[1]).map(|_| ()), inv);
    // Count bounds: C computes nvars + DBL_MIN_EXP (or LDBL_MIN_EXP).
    assert_eq!(f.count_minterm(i32::MIN + 5).map(|_| ()), inv);
    assert_eq!(f.ldbl_count_minterm(i32::MIN + 2000).map(|_| ()), inv);
    assert!(f.count_minterm(i32::MIN + 1021).is_ok());
}

// Methods that cannot return a Result panic with "Invalid argument: ...".
#[test]
fn non_result_methods_panic_with_a_message() {
    let mgr = mgr_with_log();
    let v: Vec<Bdd> = (0..3).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let msg = |r: std::thread::Result<()>| -> String {
        let e = r.unwrap_err();
        e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
    };
    use std::panic::{catch_unwind, AssertUnwindSafe};
    let m = msg(catch_unwind(AssertUnwindSafe(|| drop(v[0].eval(&[1])))));
    assert!(m.starts_with("Invalid argument:"), "{m}");
    let m = msg(catch_unwind(AssertUnwindSafe(|| { let _ = v[0].var_is_dependent(&mgr.bdd_one()); })));
    assert!(m.starts_with("Invalid argument:"), "{m}");
    let m = msg(catch_unwind(AssertUnwindSafe(|| { let _ = v[0].var_are_symmetric(-1, 0); })));
    assert!(m.starts_with("Invalid argument:"), "{m}");
    let m = msg(catch_unwind(AssertUnwindSafe(|| { let _ = v[0].min_hamming_dist(&[0], 2); })));
    assert!(m.starts_with("Invalid argument:"), "{m}");
}

// C (`Cudd_Inequality`, `Cudd_Disequality` with c = INT_MIN / INT_MAX and
// N = 1, 4, 30): `c - 1` and `c + 1` wrap before the terminal-case check and
// the results are the constants (probe: c/ineq.c). The port overflowed.
#[test]
fn extreme_constants_in_priority_functions_like_c() {
    let mut dd = new_dd(62);
    let x: Vec<_> = (0..31).map(|i| dd.bdd_ith_var(2 * i).unwrap()).collect();
    let y: Vec<_> = (0..31).map(|i| dd.bdd_ith_var(2 * i + 1).unwrap()).collect();
    let one = dd.read_one();
    for n in [1, 4, 30] {
        assert_eq!(dd.inequality(n, i32::MIN, &x, &y), Some(one));
        assert_eq!(dd.inequality(n, i32::MAX, &x, &y), Some(one.not()));
        assert_eq!(dd.disequality(n, i32::MIN, &x, &y), Some(one));
        assert_eq!(dd.disequality(n, i32::MAX, &x, &y), Some(one));
    }
    let mgr = mgr_with_log();
    let v: Vec<Bdd> = (0..62).map(|i| mgr.bdd_var(i).unwrap()).collect();
    // Interleaved: x - y is exponential in the order x..., y....
    let x: Vec<Bdd> = v.iter().step_by(2).cloned().collect();
    let y: Vec<Bdd> = v.iter().skip(1).step_by(2).cloned().collect();
    assert!(mgr.inequality(i32::MIN, &x[..4], &y[..4]).unwrap().is_one());
    assert!(mgr.disequality(i32::MAX, &x[..4], &y[..4]).unwrap().is_one());
    // With 31 bits there is no terminal case and C overflows `c + 2`.
    assert_eq!(mgr.disequality(i32::MAX, &x, &y).map(|_| ()), Err(CuddError::InvalidArg));
    assert!(mgr.disequality(5, &x, &y).is_ok());
}

// Clipping with depth INT_MIN (C decrements it) and division by the empty
// ZDD (C takes the constant's index as a variable) are InvalidArg.
#[test]
fn clipping_depth_and_empty_divisor_are_errors() {
    let mgr = mgr_with_log();
    let inv = Err(CuddError::InvalidArg);
    let v: Vec<Bdd> = (0..3).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let f = v[0].or(&v[1]).unwrap();
    assert_eq!(f.clipping_and(&v[2], i32::MIN, 0).map(|_| ()), inv);
    assert_eq!(f.clipping_and_abstract(&v[2], &v[1], i32::MIN, 1).map(|_| ()), inv);
    assert_eq!(f.clipping_and(&v[2], i32::MAX, 0).unwrap(), f.and(&v[2]).unwrap());
    let z: Vec<_> = (0..3).map(|i| mgr.zdd_var(i).unwrap()).collect();
    let p = z[0].union(&z[1]).unwrap();
    let e = mgr.zdd_zero();
    assert_eq!(p.divide(&e).map(|_| ()), inv);
    assert_eq!(p.divide_f(&e).map(|_| ()), inv);
    assert_eq!(p.weak_div(&e).map(|_| ()), inv);
    assert_eq!(p.weak_div_f(&e).map(|_| ()), inv);
    assert!(p.weak_div(&z[1]).is_ok());
    assert!(logged().iter().all(|m| m == "Invalid argument."));
}
