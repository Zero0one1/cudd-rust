//! Regression tests of the V-panic work package: misuse of the public API
//! that panicked (or aborted) in the port, where C returns a result or an
//! error, and the argument checks of the `cudd::obj` layer.
//!
//! The expected C results come from probes against the C library (noted at
//! each test).

use std::cell::RefCell;
use std::rc::Rc;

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
    assert_eq!(f.permute(&[1, 0, 2, usize::MAX]).map(|_| ()), inv);
    assert_eq!(f.vector_compose(&v[..2]).map(|_| ()), inv);
    assert_eq!(f.swap_variables(&v[..2], &v[2..3]).map(|_| ()), inv);
    // Variable indices.
    assert_eq!(f.decreasing(4).map(|_| ()), inv);
    assert_eq!(f.decreasing(usize::MAX).map(|_| ()), inv);
    assert_eq!(mgr.bdd_new_var_at_level(usize::MAX).map(|_| ()), inv);
    // Permutations of the wrong length or with duplicates.
    assert_eq!(mgr.shuffle_heap(&[0, 1, 2]), inv);
    assert_eq!(mgr.shuffle_heap(&[0, 1, 1, 3]), inv);
    assert_eq!(mgr.shuffle_heap(&[0, 1, 2, 4]), inv);
    // Vectors of variables.
    assert_eq!(mgr.xgty(&[], &[], &[]).map(|_| ()), inv);
    assert_eq!(mgr.xeqy(&v[..2], &v[2..3]).map(|_| ()), inv);
    // `inequality(i32::MIN, ..)` is the constant one, as in C (see
    // `extreme_constants_in_priority_functions_like_c`).
    assert_eq!(mgr.bdd_compute_cube(&v, Some(&[true, false])).map(|_| ()), inv);
    // Counts.
    assert_eq!(f.count_minterm(usize::MAX).map(|_| ()), inv);
    assert_eq!(f.apa_count_minterm(usize::MAX), None);
    assert_eq!(mgr.add_residue(3, 0, 0, 0).map(|_| ()), inv);
    assert_eq!(mgr.add_residue(3, 2, 0, usize::MAX).map(|_| ()), inv);
    let z = mgr.zdd_var(0).unwrap();
    assert_eq!(z.subset1(usize::MAX).map(|_| ()), inv);
    assert_eq!(z.change(i32::MAX as usize).map(|_| ()), inv);
    assert!(logged().iter().all(|m| m == "Invalid argument."));
    // Valid arguments still work.
    let p = f.permute(&[1, 0, 2, 3]).unwrap();
    assert_eq!(p, &v[1] & !&v[0]);
    mgr.shuffle_heap(&[3, 2, 1, 0]).unwrap();
    assert_eq!(mgr.read_perm(0), Some(3));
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

// P-32: the result of an operation is referenced in a second access to the
// manager. A deref queued during the operation (a termination callback
// dropping the only handle to the node being returned) must not run before
// that reference is taken: it killed the node, and the reference revived it
// without fixing the dead counts ("dead count != deleted" at the next GC).

/// Runs `op` (one call of the object layer) twice on `operands`. During the
/// second run the termination callback drops the result of the first, the
/// only handle to the nodes about to be returned.
fn drop_result_in_callback<A, R: 'static>(
    name: &str,
    operands: impl Fn(&Cudd) -> A,
    op: impl Fn(&A) -> R,
    dds: impl Fn(&R) -> Vec<Bdd>,
) {
    let m = Cudd::new();
    let other = Cudd::new(); // keeps copies of the expected functions
    let copies = |r: &R| -> Vec<Bdd> { dds(r).iter().map(|f| f.transfer(&other).unwrap()).collect() };
    let args = operands(&m);
    let first = op(&args);
    let want = copies(&first);
    // Empties the computed table; the next operation then reorders, which
    // polls the callback.
    m.reduce_heap(cudd::CUDD_REORDER_SIFT, 0).unwrap();
    let held = Rc::new(RefCell::new(Some(first)));
    let h = Rc::clone(&held);
    m.register_termination_callback(Box::new(move || {
        drop(h.borrow_mut().take());
        false
    }));
    m.autodyn_enable(cudd::CUDD_REORDER_SIFT);
    m.set_next_reordering(1);
    let second = op(&args);
    assert!(held.borrow().is_none(), "{name}: the callback was not polled");
    m.unregister_termination_callback();
    m.autodyn_disable();
    m.debug_check().unwrap_or_else(|e| panic!("{name}: debug_check: {e}"));
    m.check_keys().unwrap_or_else(|e| panic!("{name}: check_keys: {e}"));
    m.reduce_heap(cudd::CUDD_REORDER_SIFT, 0).unwrap(); // collects the dead nodes first
    assert!(copies(&second) == want, "{name}: wrong result");
    drop((second, args));
    let mut dd = m.manager();
    assert_eq!((dd.debug_check(), dd.check_zero_ref()), (0, 0), "{name}");
}

fn vars16(m: &Cudd) -> Vec<Bdd> {
    (0..16).map(|i| m.bdd_var(i).unwrap()).collect()
}

/// A BDD of 16 variables that sifting shrinks.
fn bad_order(x: &[Bdd]) -> Bdd {
    (0..8).fold(x[0].cudd().bdd_zero(), |a, i| a | &x[i] & &x[i + 8] & &x[(i + 1) % 8])
}

// One result (`Bdd::mk`).
#[test]
fn single_result_is_referenced_before_queued_derefs() {
    drop_result_in_callback(
        "permute",
        |m| bad_order(&vars16(m)),
        |f| f.permute(&(0..16).map(|i| (i * 7 + 5) % 16).collect::<Vec<_>>()).unwrap(),
        |r| vec![r.clone()],
    );
}

// Three results, wrapped one after the other.
#[test]
fn classify_support_results_are_referenced_before_queued_derefs() {
    drop_result_in_callback(
        "classify_support",
        |m| {
            let x = vars16(m);
            let f = x[..12].iter().fold(m.bdd_zero(), |a, v| a ^ v);
            let g = x[4..].iter().fold(m.bdd_one(), |a, v| a & v);
            (f, g)
        },
        |(f, g)| f.classify_support(g).unwrap(),
        |(c, f, g)| vec![c.clone(), f.clone(), g.clone()],
    );
}

// The consistency condition and the solutions: the solutions' references are
// adjusted by further accesses to the manager, which run the queue.
#[test]
fn solve_eqn_results_are_referenced_before_queued_derefs() {
    drop_result_in_callback(
        "solve_eqn",
        |m| {
            let x = vars16(m);
            // Condition: (x1 ^ x10) & (x2 | x11) | (x3 ^ x12) & (x4 | x13),
            // which is not a subgraph of f.
            let f = x[0].ite(&(&x[1] ^ &x[10]), &(&x[2] | &x[11])).unwrap();
            let g = x[9].ite(&(&x[3] ^ &x[12]), &(&x[4] | &x[13])).unwrap();
            (f | g, &x[0] & &x[9])
        },
        |(f, y)| f.solve_eqn(y, 2).unwrap(),
        // The solutions depend on the variable order; the condition does not.
        |(c, _, _)| vec![c.clone()],
    );
}

// The same for a node wrapped by the caller: handles dropped during a
// `manager()` borrow are released only after `from_raw` has taken its
// reference.
#[test]
fn from_raw_references_before_queued_derefs() {
    let m = Cudd::new();
    let (x, y) = (m.bdd_var(0).unwrap(), m.bdd_var(1).unwrap());
    let f = &x & &y;
    let r = {
        let mut dd = m.manager();
        let r = dd.bdd_and(x.node(), y.node());
        drop(f); // queued: the only reference to the node of `r`
        r
    };
    let g = Bdd::from_raw(&m, r).unwrap();
    m.debug_check().unwrap();
    assert!(g == &x & &y);
    drop((g, x, y));
    let mut dd = m.manager();
    assert_eq!((dd.debug_check(), dd.check_zero_ref()), (0, 0));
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
    // Cudd_addResidue with n < 0 returns an uninitialized entry (C crashes):
    // an n that does not fit C's int.
    assert_eq!(mgr.add_residue(usize::MAX, 2, 0, 0).map(|_| ()), inv);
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
    // Counts over more variables than C's int holds (as i32 they were the
    // negative counts for which C's nvars + DBL_MIN_EXP overflows).
    assert_eq!(f.count_minterm(i32::MAX as usize + 6).map(|_| ()), inv);
    assert_eq!(f.ldbl_count_minterm(i32::MAX as usize + 2001).map(|_| ()), inv);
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
    // `eval` returns a Result since V-usable: a short input is Err(InvalidArg).
    assert_eq!(v[0].eval(&[true]).err(), Some(cudd::obj::CuddError::InvalidArg));
    let m = msg(catch_unwind(AssertUnwindSafe(|| { let _ = v[0].var_is_dependent(&mgr.bdd_one()); })));
    assert!(m.starts_with("Invalid argument:"), "{m}");
    let m = msg(catch_unwind(AssertUnwindSafe(|| { let _ = v[0].var_are_symmetric(usize::MAX, 0); })));
    assert!(m.starts_with("Invalid argument:"), "{m}");
    let m = msg(catch_unwind(AssertUnwindSafe(|| { let _ = v[0].min_hamming_dist(&[false], 2); })));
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

// Clipping with a depth that does not fit C's int (INT_MIN after a wrap, which
// C decrements) and division by the empty
// ZDD (C takes the constant's index as a variable) are InvalidArg.
#[test]
fn clipping_depth_and_empty_divisor_are_errors() {
    let mgr = mgr_with_log();
    let inv = Err(CuddError::InvalidArg);
    let v: Vec<Bdd> = (0..3).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let f = v[0].or(&v[1]).unwrap();
    assert_eq!(f.clipping_and(&v[2], i32::MAX as usize + 1, false).map(|_| ()), inv);
    assert_eq!(f.clipping_and_abstract(&v[2], &v[1], i32::MAX as usize + 1, true).map(|_| ()), inv);
    assert_eq!(f.clipping_and(&v[2], i32::MAX as usize, false).unwrap(), f.and(&v[2]).unwrap());
    // Four ZDD variables: the cover functions need an even number.
    let z: Vec<_> = (0..4).map(|i| mgr.zdd_var(i).unwrap()).collect();
    let p = z[0].union(&z[1]).unwrap();
    let e = mgr.zdd_zero();
    assert_eq!(p.divide(&e).map(|_| ()), inv);
    assert_eq!(p.divide_f(&e).map(|_| ()), inv);
    assert_eq!(p.weak_div(&e).map(|_| ()), inv);
    assert_eq!(p.weak_div_f(&e).map(|_| ()), inv);
    assert!(p.weak_div(&z[1]).is_ok());
    assert!(logged().iter().all(|m| m == "Invalid argument."));
}

// C (`Cudd_addRead` with "-2147483648 3" and "3 -2147483648" / "0 0 1"):
// `m - 1` wraps, giving 31 row bits; results r=1 nx=31 ny=2 and r=0 nx=2
// ny=31, size 31 (probe: c/rdmin.c). The port overflowed.
#[test]
fn add_read_with_int_min_dimensions_like_c() {
    for (k, text, want) in [(0, "-2147483648 3\n", (1, 31, 2, i32::MIN, 3)), (1, "3 -2147483648\n0 0 1\n", (0, 2, 31, 3, i32::MIN))] {
        let mut dd = new_dd(0);
        let (mut x, mut y, mut xn, mut yn) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut nx, mut ny, mut m, mut n) = (0, 0, 0, 0);
        let mut e = cudd::DdNode::default();
        let mut rd = text.as_bytes();
        let mut fp = cudd::cudd::read::CFile::new(&mut rd);
        let r = dd.add_read(&mut fp, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, 0, 1, 0, 1);
        assert_eq!((r, nx, ny, m, n), want, "case {k}");
        assert_eq!(dd.read_size(), 31, "case {k}");
    }
}

/// Loads `text` as a BDD dump with the C-style and the obj loaders.
fn load_both(text: &str) -> (i32, bool) {
    use cudd::dddmp::*;
    let mut dd = new_dd(4);
    dd.set_stderr(Box::new(std::io::sink()));
    let mut fp = DddmpFile::from_bytes(text.as_bytes().to_vec());
    let (n, _) = cudd_bdd_array_load(&mut dd, DDDMP_ROOT_MATCHLIST, None, DDDMP_VAR_MATCHIDS, None, None, None, DDDMP_MODE_DEFAULT, None, Some(&mut fp));
    let mgr = Cudd::new();
    let obj = mgr.bdd_load_from(&mut text.as_bytes(), &cudd::obj::LoadOptions::default()).is_ok();
    (n, obj)
}

const DUMP_HEAD: &str = ".ver DDDMP-2.0\n.mode A\n.varinfo 0\n.nnodes 3\n.nvars 2\n.nsuppvars 2\n.ids 0 1\n.permids 0 1\n";

// Malformed dddmp dumps on which C reads out of bounds or through an
// uninitialized pointer (child ids not read yet, root ids past the nodes,
// missing .ids, an ADD constant under a BDD node) fail to load in both
// layers instead of panicking or overflowing the stack.
#[test]
fn malformed_dddmp_dumps_fail_to_load() {
    let ok = format!("{DUMP_HEAD}.nroots 1\n.rootids 3\n.nodes\n1 T 1 0 0\n2 1 1 1 -1\n3 0 0 2 1\n.end\n");
    assert_eq!(load_both(&ok), (1, true));
    for bad in [
        // Node 2 refers to node 3, not read yet.
        format!("{DUMP_HEAD}.nroots 1\n.rootids 3\n.nodes\n1 T 1 0 0\n2 1 1 3 -1\n3 0 0 2 1\n.end\n"),
        // A child id past the nodes, and INT_MIN.
        format!("{DUMP_HEAD}.nroots 1\n.rootids 3\n.nodes\n1 T 1 0 0\n2 1 1 1 -99\n3 0 0 2 1\n.end\n"),
        format!("{DUMP_HEAD}.nroots 1\n.rootids 3\n.nodes\n1 T 1 0 0\n2 1 1 1 -2147483648\n3 0 0 2 1\n.end\n"),
        // Root ids past the nodes.
        format!("{DUMP_HEAD}.nroots 1\n.rootids 4\n.nodes\n1 T 1 0 0\n2 1 1 1 -1\n3 0 0 2 1\n.end\n"),
        format!("{DUMP_HEAD}.nroots 1\n.rootids -2147483648\n.nodes\n1 T 1 0 0\n2 1 1 1 -1\n3 0 0 2 1\n.end\n"),
        // An ADD constant under a BDD node.
        format!("{DUMP_HEAD}.nroots 1\n.rootids 3\n.nodes\n1 T 5 0 0\n2 1 1 1 -1\n3 0 0 2 1\n.end\n"),
        // No .ids.
        ok.replace(".ids 0 1\n", ""),
    ] {
        assert_eq!(load_both(&bad), (0, false), "{bad}");
    }
}

// Without a BDD group tree, C's Cudd_zddVarsFromBddVars groups all ZDD
// variables and walks a mask of `size` entries over sizeZ / multiplicity of
// them: with extra ZDD variables it writes past the mask. InvalidArg.
#[test]
fn zdd_vars_from_bdd_vars_with_extra_zdd_variables_is_an_error() {
    let mgr = mgr_with_log();
    let _v: Vec<Bdd> = (0..2).map(|i| mgr.bdd_var(i).unwrap()).collect();
    assert!(mgr.zdd_vars_from_bdd_vars(2).is_ok());
    let _z = mgr.zdd_var(9).unwrap();
    assert_eq!(mgr.zdd_vars_from_bdd_vars(2), Err(CuddError::InvalidArg));
    assert!(mgr.zdd_vars_from_bdd_vars(1).is_ok());
    assert!(mgr.zdd_vars_from_bdd_vars(5).is_ok());
}

// The cover functions pair ZDD variables 2i and 2i+1: with an odd number of
// ZDD variables C's cuddZddGetNegVarLevel reads permZ[sizeZ] (UB, also
// found by AUDITZ). obj product / weak_div / weak_div_f: InvalidArg.
#[test]
fn cover_ops_with_an_odd_number_of_zdd_variables_are_errors() {
    let mgr = mgr_with_log();
    let z: Vec<_> = (0..3).map(|i| mgr.zdd_var(i).unwrap()).collect();
    let inv = Err(CuddError::InvalidArg);
    assert_eq!(z[2].product(&z[0]).map(|_| ()), inv);
    assert_eq!(z[2].weak_div(&z[0]).map(|_| ()), inv);
    assert_eq!(z[2].weak_div_f(&z[0]).map(|_| ()), inv);
    let _w = mgr.zdd_var(3).unwrap();
    assert!(z[2].product(&z[0]).is_ok());
}

// `Cudd_addCompose`, `Cudd_addVectorCompose` and `Cudd_addNonSimCompose` take
// 0-1 ADDs. With another ADD, `cuddAddIteRecur` reached a constant that is
// neither 1 nor 0 and read its value as child nodes: an index panic in the
// port (which left the manager with referenced nodes), a wild pointer in C.
// Found by tests/fuzz_obj.rs at salts 771204 and 20261223.
#[test]
fn composing_with_an_add_that_is_not_0_1_is_an_error() {
    let m = Cudd::new();
    let inv = Err(CuddError::InvalidArg);
    {
        let x: Vec<_> = (0..3).map(|i| m.add_var(i).unwrap()).collect();
        let two = m.constant(2.0).unwrap();
        let f = &(&x[0] * &m.constant(3.0).unwrap()) + &m.constant(5.0).unwrap();
        for g in [two.clone(), &x[1] * &two, &x[1] + &x[2]] {
            assert_eq!(f.compose(&g, 0).map(drop), inv);
            for i in 0..3 {
                let mut v = x.clone();
                v[i] = g.clone();
                assert_eq!(f.vector_compose(&v).map(drop), inv);
                assert_eq!(f.non_sim_compose(&v).map(drop), inv);
            }
        }
        // 0-1 ADDs, constants included, are still composed.
        let (one, zero) = (m.add_one(), m.add_zero());
        let and = &x[1] * &x[2];
        for g in [&one, &zero, &and] {
            let v = [g.clone(), x[1].clone(), x[2].clone()];
            let want = &(g * &m.constant(3.0).unwrap()) + &m.constant(5.0).unwrap();
            assert!(f.compose(g, 0).unwrap() == want);
            assert!(f.vector_compose(&v).unwrap() == want);
            assert!(f.non_sim_compose(&v).unwrap() == want);
        }
        // Entries after the last variable are ignored, whatever they are.
        let mut v = x.clone();
        v.push(two);
        assert!(f.vector_compose(&v).unwrap() == f);
    }
    assert_eq!(m.manager().check_zero_ref(), 0);
    assert_eq!(m.debug_check(), Ok(()));
}

// After a linear reordering `vars[i]` can be a function of several variables.
// `Cudd_SubsetShortPaths` and `Cudd_SubsetHeavyBranch` rebuild nodes with
// `ITE(vars[i], T, E)`: C and the C-style port return functions that are not
// subsets, `Cudd_SubsetCompress` crashes in C and panicked in the port. Found
// by tests/fuzz_obj.rs at salt 550917 (3000 seeds).
#[test]
fn approximations_after_a_linear_reordering_are_right_or_an_error() {
    use cudd::CuddReorderingType;
    let mut s = 88172645463325252u64;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        ((s >> 20) % 6) as usize
    };
    let (mut ok, mut rejected) = (0, 0);
    for k in 0..200 {
        let m = Cudd::with_vars(6, 0);
        let x: Vec<Bdd> = (0..6).map(|i| m.bdd_var(i).unwrap()).collect();
        let fs: Vec<Bdd> = (0..3)
            .map(|_| (0..3).fold(m.bdd_zero(), |f, _| x[rnd()].ite(&(&x[rnd()] ^ &x[rnd()]), &f).unwrap()))
            .collect();
        let linear = k % 4 != 0;
        let method = if linear { CuddReorderingType::LinearConverge } else { CuddReorderingType::SiftConverge };
        m.reduce_heap(method, 0).unwrap();
        for f in &fs {
            for (sub, r) in [
                (true, f.subset_short_paths(0, 2, false)),
                (true, f.subset_heavy_branch(0, 2)),
                (true, f.subset_compress(0, 2)),
                (false, f.superset_short_paths(0, 2, false)),
                (false, f.superset_heavy_branch(0, 2)),
                (false, f.superset_compress(0, 2)),
            ] {
                match r {
                    Ok(r) => {
                        ok += 1;
                        assert!(if sub { r.leq(f) } else { f.leq(&r) });
                    }
                    Err(e) => {
                        rejected += 1;
                        assert!(linear && e == CuddError::InvalidArg);
                    }
                }
            }
        }
        assert_eq!(m.debug_check(), Ok(()));
    }
    assert!(ok > 0 && rejected > 0, "{ok} {rejected}");
}

// CD-166 and CD-065: a reordering that starts inside `Cudd_bddMakePrime` makes it fail, and inside
// `Cudd_zddIthVar` it gives an illegal ZDD. The object layer switches automatic reordering off there.
#[test]
fn make_prime_and_zdd_var_with_automatic_reordering() {
    use cudd::CuddReorderingType;
    for seed in 1..=20u64 {
        let mut s = seed.wrapping_mul(0x9e3779b97f4a7c15);
        let mut rnd = move |n: u64| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s % n
        };
        let m = Cudd::with_vars(6, 0);
        let x: Vec<Bdd> = (0..6).map(|i| m.bdd_var(i).unwrap()).collect();
        let minterm = |k: usize| (0..6).fold(m.bdd_one(), |c, i| if (k >> i) & 1 == 1 { &c & &x[i] } else { &c & &!&x[i] });
        let on: Vec<usize> = (0..64).filter(|_| rnd(3) > 0).collect();
        let f = on.iter().fold(m.bdd_zero(), |f, &k| &f | &minterm(k));
        let c = minterm(on[0]);
        m.reduce_heap(CuddReorderingType::Sift, 0).unwrap();
        m.autodyn_enable(CuddReorderingType::Sift);
        m.set_next_reordering(0);
        let p = c.make_prime(&f).unwrap();
        m.autodyn_disable();
        assert!(c.leq(&p) && p.leq(&f));
        for v in &x {
            let q = p.exist_abstract(v).unwrap();
            assert!(q == p || !q.leq(&f), "not prime");
        }

        let z = Cudd::with_vars(0, 12);
        let empty = z.zdd_empty_set_family();
        let fam = (0..40).fold(empty.clone(), |f, _| {
            let set = (0..12).fold(empty.clone(), |t, v| if rnd(2) == 0 { t.change(v).unwrap() } else { t });
            f.union(&set).unwrap()
        });
        z.autodyn_enable_zdd(CuddReorderingType::Sift);
        for v in 0..12 {
            z.set_next_reordering(0);
            assert_eq!(z.zdd_var(v).unwrap().count_u64(), Some(1 << 11));
        }
        z.autodyn_disable_zdd();
        assert!(fam.count_u64().unwrap() <= 41);
        assert_eq!((m.debug_check(), z.debug_check()), (Ok(()), Ok(())));
    }
}

// The `Gen` decompositions have the same problem as the approximations above (CD-164): they are
// rejected after a linear reordering that matters. The other decompositions stay right.
#[test]
fn decompositions_after_a_linear_reordering_are_right_or_an_error() {
    use cudd::CuddReorderingType;
    let mut s = 88172645463325252u64;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        ((s >> 20) % 6) as usize
    };
    let (mut ok, mut rejected) = (0, 0);
    for k in 0..200 {
        let m = Cudd::with_vars(6, 0);
        let x: Vec<Bdd> = (0..6).map(|i| m.bdd_var(i).unwrap()).collect();
        let fs: Vec<Bdd> = (0..3)
            .map(|_| (0..3).fold(m.bdd_zero(), |f, _| x[rnd()].ite(&(&x[rnd()] ^ &x[rnd()]), &f).unwrap()))
            .collect();
        let linear = k % 4 != 0;
        let method = if linear { CuddReorderingType::LinearConverge } else { CuddReorderingType::SiftConverge };
        m.reduce_heap(method, 0).unwrap();
        for f in &fs {
            for (gen, conj, r) in [
                (true, true, f.gen_conj_decomp()),
                (true, false, f.gen_disj_decomp()),
                (false, true, f.approx_conj_decomp()),
                (false, false, f.approx_disj_decomp()),
                (false, true, f.iter_conj_decomp()),
                (false, false, f.iter_disj_decomp()),
                (false, true, f.var_conj_decomp()),
                (false, false, f.var_disj_decomp()),
            ] {
                match r {
                    Ok((g, h)) => {
                        ok += 1;
                        assert!(*f == if conj { &g & &h } else { &g | &h });
                    }
                    Err(e) => {
                        rejected += 1;
                        assert!(gen && linear && e == CuddError::InvalidArg);
                    }
                }
            }
        }
        assert_eq!(m.debug_check(), Ok(()));
    }
    assert!(ok > 0 && rejected > 0, "{ok} {rejected}");
}

/// C releases two nodes twice when a reordering (or a failure) stops the last step of `BuildConjuncts` (CD-044, item 4),
/// and the reference counts underflow. The port copied this until 2026-12-24 (P-34).
#[test]
fn gen_decomp_with_automatic_reordering_keeps_the_counts() {
    use cudd::CuddReorderingType;
    let (mut reordered, mut bad) = (0, 0);
    for seed in 1..=40u64 {
        for k in 0..40u32 {
            let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut rnd = move |n: u64| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                (s >> 20) % n
            };
            let m = Cudd::with_vars(7, 0);
            let x: Vec<Bdd> = (0..7).map(|i| m.bdd_var(i).unwrap()).collect();
            let mut f = m.bdd_zero();
            for _ in 0..12 {
                let mut c = m.bdd_one();
                for _ in 0..3 {
                    let v = &x[rnd(7) as usize];
                    c = if rnd(2) == 0 { &c & v } else { &c & &!v };
                }
                f = &f | &c;
            }
            m.autodyn_enable(CuddReorderingType::Sift);
            m.set_next_reordering(m.read_keys() - m.read_dead() + k);
            let before = m.read_reorderings();
            let conj = seed % 2 == 0;
            let (g, h) = if conj { f.gen_conj_decomp() } else { f.gen_disj_decomp() }.unwrap();
            reordered += (m.read_reorderings() != before) as u32;
            m.autodyn_disable();
            assert!(f == if conj { &g & &h } else { &g | &h });
            bad += m.debug_check().is_err() as u32;
        }
    }
    assert!(reordered > 100, "only {reordered} calls with a reordering inside");
    assert_eq!(bad, 0, "inconsistent managers, of {reordered} calls with a reordering inside");
}

/// A dddmp store takes the nodes out of the unique table while it writes. In C they stay outside if a write fails
/// (CD-103), and the same function gets a second node. The object layer always puts them back.
#[test]
fn failed_store_leaves_the_manager_intact() {
    use cudd::obj::{Add, DddmpError, DddmpMode, StoreOptions};
    use std::panic::{catch_unwind, AssertUnwindSafe};
    /// Accepts `left` bytes, then fails or panics.
    struct Full {
        left: usize,
        panics: bool,
    }
    impl std::io::Write for Full {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            if self.left == 0 {
                assert!(!self.panics, "a panic of the writer");
                return Err(std::io::Error::other("full"));
            }
            let n = b.len().min(self.left);
            self.left -= n;
            Ok(n)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    type Store<'a> = &'a dyn Fn(&mut dyn std::io::Write, &StoreOptions) -> Result<(), DddmpError>;
    let m = Cudd::with_vars(8, 0);
    let bdd = || (0..4).fold(m.bdd_zero(), |f, i| &f | &(&m.bdd_var(i).unwrap() & &m.bdd_var(i + 4).unwrap()));
    let add = || (0..4).fold(m.add_zero(), |f, i| &f + &(&m.add_var(i).unwrap() * &m.constant(i as f64 + 2.5).unwrap()));
    let (f, g): (Bdd, Add) = (bdd(), add());
    let cases: [(DddmpMode, Store); 3] = [
        (DddmpMode::Text, &|w, o| f.store_to(w, o)),
        (DddmpMode::Binary, &|w, o| f.store_to(w, o)),
        (DddmpMode::Text, &|w, o| g.store_to(w, o)),
    ];
    for (mode, store) in cases {
        let opts = StoreOptions { mode, ..Default::default() };
        let mut file = Vec::new();
        store(&mut file, &opts).unwrap();
        for left in 0..file.len() {
            let r = store(&mut Full { left, panics: false }, &opts);
            assert!(matches!(r, Err(DddmpError::Io(_))), "{mode:?}, {left} bytes: {r:?}");
            m.debug_check().unwrap();
            assert!(bdd() == f && add() == g, "{mode:?}, {left} bytes: a function has two nodes");
        }
        let mut w = Full { left: file.len() / 2, panics: true };
        assert!(catch_unwind(AssertUnwindSafe(|| store(&mut w, &opts))).is_err());
        assert!(bdd() == f && add() == g, "{mode:?}: a function has two nodes after a panic");
        let mut again = Vec::new();
        store(&mut again, &opts).unwrap();
        assert_eq!(again, file);
    }
    m.check_keys().unwrap();
}

/// A request for a variable that needs many new ones, and runs into the node limit halfway, is taken back completely. C
/// leaves the node counters too high and aborts in the next garbage collection (CD-171).
#[test]
fn failed_variable_creation_leaves_no_trace() {
    let m = Cudd::with_vars(4, 0);
    let (nodes, dead) = (m.read_keys(), m.read_dead());
    m.set_max_live(1000);
    assert_eq!(m.bdd_var(1999).unwrap_err(), CuddError::TooManyNodes);
    m.set_max_live(u32::MAX);
    assert_eq!((m.read_size(), m.read_keys(), m.read_dead()), (4, nodes, dead));
    m.debug_check().unwrap();
    m.check_keys().unwrap();
    m.reduce_heap(cudd::CuddReorderingType::Sift, 0).unwrap();
    let f = &m.bdd_var(1999).unwrap() & &m.bdd_var(0).unwrap();
    assert_eq!((m.read_size(), f.node_count()), (2000, 3));
}

/// C chooses the length of the node names and then calls a function that can reorder, so that two nodes can get the same
/// name (CD-150). The C-style layer does the same; the object layer switches automatic reordering off for the call.
#[test]
fn dump_ddcal_with_automatic_reordering_names_each_node_once() {
    use cudd::CuddReorderingType;
    let names_twice = |text: &str| {
        let names: Vec<&str> = text.lines().filter(|l| l.starts_with('n')).map(|l| l.split(' ').next().unwrap()).collect();
        (1..names.len()).any(|i| names[..i].contains(&names[i]))
    };
    // Counts for the C-style layer and for the object layer.
    let mut bad = [0, 0];
    for (seed, object) in (1..=600u64).flat_map(|s| [(s, 0), (s, 1)]) {
        let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut rnd = move |n: u64| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            ((s >> 20) % n) as usize
        };
        let m = Cudd::with_vars(12, 0);
        let x: Vec<Bdd> = (0..12).map(|i| m.bdd_var(i).unwrap()).collect();
        let f = (0..2 + rnd(4)).fold(m.bdd_zero(), |f, i| &f | &(&x[i] & &x[i + 6]));
        // Other functions, so that new nodes come from another part of the arena.
        for _ in 0..rnd(40) {
            (0..6).fold(m.bdd_one(), |g, _| &(&g ^ &x[rnd(12)]) & &x[rnd(12)]);
        }
        m.autodyn_enable(CuddReorderingType::Sift);
        m.set_next_reordering(1);
        let before = m.read_reorderings();
        let mut text = Vec::new();
        if object == 1 {
            m.dump_ddcal_to(&[f.clone()], None, None, &mut text).unwrap();
            assert!(m.read_reorderings() == before && m.reordering_status().0);
        } else {
            assert_eq!(m.manager().dump_ddcal(1, &[f.node()], None, None, &mut text), 1);
            assert!(m.read_reorderings() > before);
        }
        bad[object] += names_twice(std::str::from_utf8(&text).unwrap()) as u32;
    }
    assert!(bad[0] > 0, "the case did not occur");
    assert_eq!(bad[1], 0, "files with a name for two nodes (C-style layer: {})", bad[0]);
}
