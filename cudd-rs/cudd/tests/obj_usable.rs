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
    assert_eq!(f.permute(&[0, 1, 2, 3, 4, -1]).map(|_| ()), BAD);
    assert_eq!(f.eval(&[1, 1]).map(|_| ()), BAD);
    assert_eq!(f.vector_compose(&x[..2]).map(|_| ()), BAD);
    assert_eq!(f.swap_variables(&x[0..2], &x[2..3]).map(|_| ()), BAD);
    assert_eq!(f.swap_variables(&x[0..1], &x[2..4]).map(|_| ()), BAD);
    assert_eq!(f.swap_variables(&[zero.clone()], &x[2..3]).map(|_| ()), BAD);
    assert_eq!(f.adj_permute_x(&[x[0].clone(), mgr.bdd_one()]).map(|_| ()), BAD);
    assert_eq!(f.pick_one_minterm(&[x[0].clone(), zero.clone()]).map(|_| ()), BAD);
    assert_eq!(f.split_set(&[mgr.bdd_one()], 1.0).map(|_| ()), BAD);
    assert_eq!(f.compose(&x[1], 99).map(|_| ()), BAD);
    assert_eq!(f.compose(&x[1], -1).map(|_| ()), BAD);
    assert_eq!(f.verify_sol(&x[..2], &[0]).map(|_| ()), BAD);
    assert_eq!(f.verify_sol(&x[..1], &[42]).map(|_| ()), BAD);
    assert_eq!(f.shortest_path(Some(&[1, 1]), None).map(|_| ()), BAD);
    let mut support = vec![0; 2];
    assert_eq!(f.shortest_path(None, Some(&mut support)).map(|_| ()), BAD);
    assert_eq!(f.shortest_length(Some(&[1])).map(|_| ()), BAD);
    assert_eq!(mgr.bdd_compute_cube(&x[..3], Some(&[1, 0])).map(|_| ()), BAD);
    assert_eq!(mgr.shuffle_heap(&[0, 1]), BAD);
    assert_eq!(mgr.shuffle_heap(&[0, 1, 2, 3, 4, 4]), BAD); // not a permutation
    assert_eq!(mgr.shuffle_heap(&[0, 1, 2, 3, 4, 7]), BAD);
    assert_eq!(mgr.xeqy(&x[..3], &x[3..5]).map(|_| ()), BAD);
    assert_eq!(mgr.xgty(&x[..3], &x[..3], &x[3..5]).map(|_| ()), BAD);
    assert_eq!(mgr.inequality(1, &x[..3], &x[3..5]).map(|_| ()), BAD);
    assert_eq!(mgr.dxygtdxz(&x[..2], &x[2..4], &x[4..5]).map(|_| ()), BAD);
    // The handler was called once per rejected argument; the manager's error
    // code is untouched.
    assert_eq!(HANDLER_CALLS.with(Cell::get), 26);
    assert_eq!(mgr.read_error_code(), cudd::CuddErrorType::NoError);
    healthy(&mgr);

    // The valid forms still work.
    assert!(f.permute(&[0, 1, 2, 3, 4, 5]).unwrap() == f);
    assert!(f.eval(&[1, 0, 0, 0, 0, 1]).unwrap().is_one());
    assert!(f.vector_compose(&x).unwrap() == f);
    assert!(f.swap_variables(&x[0..1], &x[1..2]).is_ok());
    assert!(f.compose(&x[1], 5).is_ok());
    assert!(mgr.bdd_compute_cube(&x[..3], Some(&[1, 0, 1])).is_ok());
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
    assert_eq!(f.eval(&[0, 0]).map(|_| ()), BAD);
    assert_eq!(f.vector_compose(&x[..1]).map(|_| ()), BAD);
    assert_eq!(f.non_sim_compose(&x[..1]).map(|_| ()), BAD);
    assert_eq!(f.swap_variables(&x[..2], &x[2..3]).map(|_| ()), BAD);
    assert_eq!(f.compose(&x[1], 4).map(|_| ()), BAD);
    assert_eq!(f.matrix_multiply(&f, &[mgr.add_one()]).map(|_| ()), BAD);
    assert_eq!(f.triangle(&f, &[mgr.add_zero()]).map(|_| ()), BAD);
    assert_eq!(f.times_plus(&f, &[mgr.add_zero()]).map(|_| ()), BAD);
    assert_eq!(mgr.add_compute_cube(&x[..2], Some(&[1])).map(|_| ()), BAD);
    assert_eq!(mgr.add_xeqy(&x[..2], &x[2..3]).map(|_| ()), BAD);
    assert_eq!(mgr.walsh(&x[..2], &x[2..3]).map(|_| ()), BAD);
    healthy(&mgr);
    assert_eq!(f.eval(&[1, 0, 0, 1]).unwrap().value(), Some(2.0));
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
    assert_eq!(nonempty.count(), Ok(i32::MAX));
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
    let diff: Result<(), CuddError> = Err(CuddError::DifferentManagers);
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
