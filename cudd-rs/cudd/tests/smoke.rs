mod common;
use common::*;
use cudd::DdManager;

#[test]
fn init_and_basic_ops() {
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    assert_eq!(dd.read_keys(), 4);
    assert_eq!(dd.read_memory_in_use(), 10523080);
    let a = dd.bdd_new_var().unwrap();
    dd.ref_(a);
    let b = dd.bdd_new_var().unwrap();
    dd.ref_(b);
    let f = dd.bdd_and(a, b).unwrap();
    dd.ref_(f);
    let g = dd.bdd_or(a.not(), b.not()).unwrap();
    assert_eq!(f.not(), g);
    assert_eq!(dd.dag_size(f), 3);
    assert_eq!(truth_table(&dd, f, 2), vec![false, false, false, true]);
    assert_invariants(&mut dd);
    dd.recursive_deref(f);
    dd.garbage_collect();
    assert_invariants(&mut dd);
}
