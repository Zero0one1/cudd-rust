//! Error paths of the object layer added by the usability study (V-usable):
//! argument checks, `Zdd::count` overflow, mixed managers. Each test checks
//! that the manager is still consistent (`debug_check`, `check_keys`) after
//! the `Err`, and that later operations work.

use cudd::obj::{Add, Bdd, Cudd, CuddError, Zdd};
use std::cell::Cell;

fn healthy(mgr: &Cudd) {
    mgr.debug_check().expect("debug_check");
    mgr.check_keys().expect("check_keys");
    // The manager still computes.
    let n = mgr.read_size();
    if n >= 2 {
        let f = mgr.bdd_var(0).unwrap() & mgr.bdd_var(1).unwrap();
        assert_eq!(f.count_minterm(2).unwrap(), 1.0);
    }
}

fn bdd_vars(mgr: &Cudd, n: usize) -> Vec<Bdd> {
    (0..n).map(|_| mgr.bdd_new_var().unwrap()).collect()
}

thread_local! {
    static HANDLER_CALLS: Cell<u32> = const { Cell::new(0) };
}
fn counting_handler(_msg: &str) {
    HANDLER_CALLS.with(|c| c.set(c.get() + 1));
}

const BAD: Result<(), CuddError> = Err(CuddError::InvalidArg);

#[test]
fn bdd_short_slices_are_invalid_arg() {
    let mgr = Cudd::new();
    mgr.set_handler(counting_handler);
    let x = bdd_vars(&mgr, 6);
    let f = (&x[0] & &x[5]) | (&x[2] ^ &x[3]);
    let zero = mgr.bdd_zero();

    assert_eq!(f.permute(&[1]).map(|_| ()), BAD);
    assert_eq!(f.permute(&[0, 1, 2, 3, 4, 6]).map(|_| ()), BAD); // 6 is not a variable
    assert_eq!(f.permute(&[0, 1, 2, 3, 4, usize::MAX]).map(|_| ()), BAD);
    assert_eq!(f.eval(&[true, true]).map(|_| ()), BAD);
    assert_eq!(f.vector_compose(&x[..2]).map(|_| ()), BAD);
    assert_eq!(f.swap_variables(&x[0..2], &x[2..3]).map(|_| ()), BAD);
    assert!(f.swap_variables(&x[0..1], &x[2..4]).is_ok()); // V-panic: y may be longer than x
    assert_eq!(f.swap_variables(&[zero.clone()], &x[2..3]).map(|_| ()), BAD);
    assert_eq!(f.adj_permute_x(&[x[0].clone(), mgr.bdd_one()]).map(|_| ()), BAD);
    assert_eq!(f.pick_one_minterm(&[x[0].clone(), zero.clone()]).map(|_| ()), BAD);
    assert_eq!(f.split_set(&[mgr.bdd_one()], 1.0).map(|_| ()), BAD);
    assert_eq!(f.compose(&x[1], 99).map(|_| ()), BAD);
    assert_eq!(f.compose(&x[1], usize::MAX).map(|_| ()), BAD);
    assert_eq!(f.verify_sol(&x[..2], &[0]).map(|_| ()), BAD);
    assert_eq!(f.verify_sol(&x[..1], &[42]).map(|_| ()), BAD);
    assert_eq!(f.shortest_path(Some(&[1, 1]), None).map(|_| ()), BAD);
    let mut support = vec![false; 2];
    assert_eq!(f.shortest_path(None, Some(&mut support)).map(|_| ()), BAD);
    assert_eq!(f.shortest_length(Some(&[1])).map(|_| ()), BAD);
    assert_eq!(mgr.bdd_compute_cube(&x[..3], Some(&[true, false])).map(|_| ()), BAD);
    assert_eq!(mgr.shuffle_heap(&[0, 1]), BAD);
    assert_eq!(mgr.shuffle_heap(&[0, 1, 2, 3, 4, 4]), BAD); // not a permutation
    assert_eq!(mgr.shuffle_heap(&[0, 1, 2, 3, 4, 7]), BAD);
    assert_eq!(mgr.xeqy(&x[..3], &x[3..5]).map(|_| ()), BAD);
    assert_eq!(mgr.xgty(&x[..3], &x[..3], &x[3..5]).map(|_| ()), BAD);
    assert_eq!(mgr.inequality(1, &x[..3], &x[3..5]).map(|_| ()), BAD);
    assert_eq!(mgr.dxygtdxz(&x[..2], &x[2..4], &x[4..5]).map(|_| ()), BAD);
    // The handler was called once per rejected argument; the manager's error
    // code is untouched.
    assert_eq!(HANDLER_CALLS.with(Cell::get), 25);
    assert_eq!(mgr.read_error_code(), cudd::CuddErrorType::NoError);
    healthy(&mgr);

    // The valid forms still work.
    assert!(f.permute(&[0, 1, 2, 3, 4, 5]).unwrap() == f);
    assert!(f.eval(&[true, false, false, false, false, true]).unwrap().is_one());
    assert!(f.vector_compose(&x).unwrap() == f);
    assert!(f.swap_variables(&x[0..1], &x[1..2]).is_ok());
    assert!(f.compose(&x[1], 5).is_ok());
    assert!(mgr.bdd_compute_cube(&x[..3], Some(&[true, false, true])).is_ok());
    mgr.shuffle_heap(&[5, 4, 3, 2, 1, 0]).unwrap();
    assert!(f.shortest_path(Some(&[1; 6]), None).is_ok());
    healthy(&mgr);
}

#[test]
fn add_short_slices_are_invalid_arg() {
    let mgr = Cudd::new();
    let x: Vec<Add> = (0..4).map(|_| mgr.add_new_var().unwrap()).collect();
    let f = &x[0] + &x[3];
    assert_eq!(f.permute(&[0]).map(|_| ()), BAD);
    assert_eq!(f.eval(&[false, false]).map(|_| ()), BAD);
    assert_eq!(f.vector_compose(&x[..1]).map(|_| ()), BAD);
    assert_eq!(f.non_sim_compose(&x[..1]).map(|_| ()), BAD);
    assert_eq!(f.swap_variables(&x[..2], &x[2..3]).map(|_| ()), BAD);
    assert_eq!(f.compose(&x[1], 4).map(|_| ()), BAD);
    assert_eq!(f.matrix_multiply(&f, &[mgr.add_one()]).map(|_| ()), BAD);
    assert_eq!(f.triangle(&f, &[mgr.add_zero()]).map(|_| ()), BAD);
    assert_eq!(f.times_plus(&f, &[mgr.add_zero()]).map(|_| ()), BAD);
    assert_eq!(mgr.add_compute_cube(&x[..2], Some(&[true])).map(|_| ()), BAD);
    assert_eq!(mgr.add_xeqy(&x[..2], &x[2..3]).map(|_| ()), BAD);
    assert_eq!(mgr.walsh(&x[..2], &x[2..3]).map(|_| ()), BAD);
    healthy(&mgr);
    assert_eq!(f.eval(&[true, false, false, true]).unwrap().value(), Some(2.0));
}

#[test]
fn zdd_shuffle_heap_short_is_invalid_arg() {
    let mgr = Cudd::with_vars(0, 3);
    assert_eq!(mgr.zdd_shuffle_heap(&[0]), BAD);
    assert_eq!(mgr.zdd_shuffle_heap(&[0, 0, 1]), BAD);
    mgr.debug_check().unwrap();
}

#[test]
fn zdd_count_overflow_is_an_error() {
    let mgr = Cudd::with_vars(0, 40);
    for (top, expect) in [(40, Some(1)), (10, Some(1 << 30)), (9, None), (8, None), (0, None)] {
        let z: Zdd = mgr.zdd_one(top).unwrap();
        match expect {
            Some(n) => assert_eq!(z.count(), Ok(n)),
            None => assert_eq!(z.count(), Err(CuddError::InvalidArg)),
        }
    }
    // 2^31 - 1 sets: the largest count that fits (all non-empty subsets of 31 elements).
    let all31 = mgr.zdd_one(9).unwrap();
    let nonempty = all31.diff(&mgr.zdd_empty_set_family()).unwrap();
    assert_eq!(nonempty.count(), Ok(i32::MAX as usize));
    // 2^32 - 1 sets wrapped to -1 in C, which the C++ wrapper took for an
    // out-of-memory failure.
    let nonempty32 = mgr.zdd_one(8).unwrap().diff(&mgr.zdd_empty_set_family()).unwrap();
    assert_eq!(nonempty32.count(), Err(CuddError::InvalidArg));
    assert_eq!(nonempty32.count_u64(), Some((1 << 32) - 1));
    assert_eq!(mgr.zdd_one(0).unwrap().count_double(), Ok(2f64.powi(40)));
    mgr.debug_check().unwrap();
    mgr.check_keys().unwrap();
}

#[test]
fn mixed_managers_named_methods_return_err() {
    let m1 = Cudd::new();
    let m2 = Cudd::new();
    m1.set_handler(counting_handler);
    let x = bdd_vars(&m1, 3);
    let y = bdd_vars(&m2, 3);
    let diff: Result<(), CuddError> = Err(CuddError::DifferentManager);
    assert_eq!(x[0].and(&y[0]).map(|_| ()), diff);
    assert_eq!(x[0].or(&y[0]).map(|_| ()), diff);
    assert_eq!(x[0].ite(&x[1], &y[0]).map(|_| ()), diff);
    assert_eq!(x[0].and_abstract(&x[1], &y[0]).map(|_| ()), diff);
    assert_eq!(x[0].swap_variables(&x[..1], &y[..1]).map(|_| ()), diff);
    assert_eq!(x[0].compose(&y[1], 0).map(|_| ()), diff);
    assert_eq!(x[0].vector_compose(&y).map(|_| ()), diff);
    assert_eq!(m1.bdd_compute_cube(&[x[0].clone(), y[1].clone()], None).map(|_| ()), diff);
    assert_eq!(m1.xeqy(&x[..1], &y[..1]).map(|_| ()), diff);
    assert_eq!(m1.dump_dot(&[y[0].clone()], None, None), diff);
    let z1 = Cudd::with_vars(0, 2);
    let z2 = Cudd::with_vars(0, 2);
    let a = z1.zdd_var(0).unwrap();
    let b = z2.zdd_var(0).unwrap();
    assert_eq!(a.union(&b).map(|_| ()), diff);
    let (p, q) = (m1.add_var(0).unwrap(), m2.add_var(0).unwrap());
    assert_eq!(p.plus(&q).map(|_| ()), diff);
    assert_eq!(HANDLER_CALLS.with(Cell::get), 11); // m1's handler (its BDD and ADD calls)
    assert_eq!(x[0].and(&y[0]).unwrap_err().to_string(), "Operands come from different manager.");

    // Comparisons: `==` and `!=` are false/true, the order is `None`.
    assert!(x[0] != y[0]);
    assert_eq!(x[0].partial_cmp(&y[0]), None);
    assert!(!(x[0] <= y[0]) && !(x[0] >= y[0]) && !(x[0] < y[0]) && !(x[0] > y[0]));
    assert_eq!(a.partial_cmp(&b), None);
    assert!(!(p <= q));
    m1.debug_check().unwrap();
    m2.debug_check().unwrap();
    // Same manager still compares.
    assert!(&x[0] & &x[1] <= x[0]);
    assert_eq!((&x[0] & &x[1]).partial_cmp(&x[0]), Some(std::cmp::Ordering::Less));
}

#[test]
#[should_panic(expected = "Operands come from different manager.")]
fn mixed_managers_operators_still_panic() {
    let m1 = Cudd::new();
    let m2 = Cudd::new();
    let _ = m1.bdd_var(0).unwrap() | m2.bdd_var(0).unwrap();
}

// ---------------------------------------------------------------------------
// Iterators: Bdd::cubes and Zdd::sets.
// ---------------------------------------------------------------------------

/// The BDD of one cube, built after the iteration.
fn cube_bdd(mgr: &Cudd, cube: &[Option<bool>]) -> Bdd {
    let mut c = mgr.bdd_one();
    for (i, l) in cube.iter().enumerate() {
        if let Some(pos) = l {
            let v = mgr.bdd_var(i).unwrap();
            c &= if *pos { v } else { !v };
        }
    }
    c
}

#[test]
fn cubes_partition_the_function() {
    let mgr = Cudd::new();
    let x = bdd_vars(&mgr, 8);
    // A few functions, including the constants.
    let fs = vec![
        mgr.bdd_zero(),
        mgr.bdd_one(),
        x[3].clone(),
        !&x[0],
        (&x[0] & &x[5]) | (&x[2] ^ &x[7]) | (!&x[1] & &x[4]),
        x.iter().fold(mgr.bdd_zero(), |a, v| a ^ v),
    ];
    for f in &fs {
        let cubes: Vec<Vec<Option<bool>>> = f.cubes().collect();
        assert!(cubes.iter().all(|c| c.len() == 8));
        let mut union = mgr.bdd_zero();
        let mut minterms = 0f64;
        for c in &cubes {
            let cb = cube_bdd(&mgr, c);
            assert!((&union & &cb).is_zero(), "cubes overlap");
            union |= &cb;
            minterms += cb.count_minterm(8).unwrap();
        }
        assert!(union == *f);
        assert_eq!(minterms, f.count_minterm(8).unwrap());
    }
    healthy(&mgr);
}

#[test]
fn sets_enumerate_the_family() {
    let mgr = Cudd::with_vars(0, 6);
    let base = mgr.zdd_empty_set_family();
    // All 2-subsets of 0..6, plus {} and {0, 2, 4}.
    let mut fam = base.clone();
    for i in 0..6 {
        for j in i + 1..6 {
            fam |= base.change(i).unwrap().change(j).unwrap();
        }
    }
    fam |= base.change(0).unwrap().change(2).unwrap().change(4).unwrap();
    let mut sets: Vec<Vec<usize>> = fam.sets().collect();
    assert_eq!(sets.len() as u64, fam.count_u64().unwrap());
    sets.sort();
    sets.dedup();
    assert_eq!(sets.len(), 17);
    assert!(sets.contains(&vec![]) && sets.contains(&vec![0, 2, 4]) && sets.contains(&vec![3, 5]));
    // Rebuild the family from the items.
    let mut rebuilt = mgr.zdd_zero();
    for s in &sets {
        let mut z = base.clone();
        for &e in s {
            z = z.change(e).unwrap();
        }
        rebuilt |= z;
    }
    assert!(rebuilt == fam);
    assert_eq!(mgr.zdd_zero().sets().count(), 0);
    assert_eq!(base.sets().collect::<Vec<_>>(), vec![Vec::<usize>::new()]);
    mgr.debug_check().unwrap();
    mgr.check_keys().unwrap();
}

#[test]
fn iterators_are_safe_under_drop_and_misuse() {
    let mgr = Cudd::new();
    mgr.autodyn_enable(cudd::CUDD_REORDER_SIFT);
    let x = bdd_vars(&mgr, 12);
    let f = (0..6).fold(mgr.bdd_zero(), |acc, i| acc | (&x[i] & &x[i + 6]));
    let total = f.cubes().count();
    assert!(total > 1);

    // Dropped half-way: the borrow ends, the manager works.
    let mut it = f.cubes();
    let first = it.next().unwrap();
    drop(it);
    assert!(cube_bdd(&mgr, &first) <= f);

    // Calling the object layer during the iteration panics (it would
    // invalidate the generator) and leaves everything consistent.
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        for _c in f.cubes() {
            let _ = &x[0] & &x[1];
        }
    }));
    assert!(r.is_err());
    healthy(&mgr);

    // Cloning and dropping DDs during the iteration is fine (queued).
    let mut kept = Vec::new();
    for (i, _c) in f.cubes().enumerate() {
        let g = x[i % 12].clone();
        if i % 2 == 0 {
            kept.push(g);
        }
    }
    drop(kept);
    // The only handles are the DD (and its manager); the Cudd handle goes first.
    let g = f.clone();
    drop(x);
    drop(f);
    drop(mgr);
    let n = g.cubes().count();
    assert_eq!(n, total);
    g.cudd().debug_check().unwrap();

    // Two iterators of one manager at once: the second panics.
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _a = g.cubes();
        let _b = g.cubes();
    }));
    assert!(r.is_err());
    assert_eq!(g.cubes().count(), total);
    g.cudd().debug_check().unwrap();
    g.cudd().check_keys().unwrap();
}

#[test]
fn add_cubes_display_and_reexports() {
    use cudd::obj::{CuddReorderingType, DddmpVarInfoType, StoreOptions};
    let mgr = Cudd::new();
    let x: Vec<Add> = (0..3).map(|_| mgr.add_new_var().unwrap()).collect();
    let f = &(&x[0] * &mgr.constant(2.0).unwrap()) + &(&x[2] * &mgr.constant(0.5).unwrap());
    // Oracle: every assignment's value is the value of the cube covering it.
    let cubes: Vec<(Vec<Option<bool>>, f64)> = f.cubes().collect();
    for a in 0..8u32 {
        let inputs: Vec<bool> = (0..3).map(|i| (a >> i) & 1 == 1).collect();
        let v = f.eval(&inputs).unwrap().value().unwrap();
        let covering: Vec<f64> = cubes
            .iter()
            .filter(|(c, _)| c.iter().zip(&inputs).all(|(l, &b)| l.is_none_or(|p| p == b)))
            .map(|&(_, w)| w)
            .collect();
        if v == 0.0 {
            assert!(covering.is_empty());
        } else {
            assert_eq!(covering, vec![v]);
        }
    }
    assert_eq!(f.to_string(), "[0-1: 0.5, 1-0: 2, 1-1: 2.5]");
    let z = Cudd::with_vars(0, 3);
    let fam = &z.zdd_empty_set_family().change(2).unwrap() | &z.zdd_empty_set_family();
    let shown = fam.to_string();
    assert!(shown == "{{2}, {}}" || shown == "{{}, {2}}", "{shown}");
    // Re-exported types work with the obj methods.
    mgr.autodyn_enable(CuddReorderingType::Sift);
    assert_eq!(mgr.reordering_status(), (true, CuddReorderingType::Sift));
    let _ = StoreOptions { var_info: DddmpVarInfoType::VarIds, ..Default::default() };
    healthy(&mgr);
    z.debug_check().unwrap();
}
