//! Port of `cplusplus/testmulti.cc`: several managers, one per thread.
//!
//! Each thread creates its own [`Cudd`] (a `Cudd` and its DDs are `!Send`,
//! so a manager can never be shared between threads), builds the hidden
//! weight bit function of `n + 32` variables under automatic sifting, runs
//! `ReduceHeap(CUDD_REORDER_SIFT_CONVERGE)` and reports the node count, the
//! minterm count, the variable order and a number from the manager's random
//! generator. The reports must match the C++ binary output
//! (`tests/data/obj/testmulti_c.ref`, identical to `cplusplus/multi.out`)
//! byte for byte.

use std::thread;

use cudd::cudd::cudd_h::{CUDD_REORDER_SIFT, CUDD_REORDER_SIFT_CONVERGE};
use cudd::obj::{Bdd, Cudd};

/// Port of `Task::operator()`.
fn task(n: i32) -> String {
    let mgr = Cudd::new();
    mgr.autodyn_enable(CUDD_REORDER_SIFT);
    let nvars = n + 32;
    let vars: Vec<Bdd> = (0..nvars).map(|_| mgr.bdd_new_var().unwrap()).collect();
    let mut os = format!("Report from thread {} with {} variables: ", n, nvars);
    // The hidden weight bit function is built from a tally circuit and
    // a multiplexer. First the tally circuit...
    let mut oldt = vec![mgr.bdd_one()];
    let mut t: Vec<Bdd> = Vec::new();
    for i in 1..=nvars as usize {
        t.clear();
        t.push(&oldt[0] & !&vars[i - 1]);
        for j in 1..i {
            t.push(vars[i - 1].ite(&oldt[j - 1], &oldt[j]).unwrap());
        }
        t.push(&oldt[i - 1] & &vars[i - 1]);
        oldt = t.clone();
    }
    // ...then the multiplexer.
    let mut hwb = mgr.bdd_zero();
    for i in 0..nvars as usize {
        hwb |= &t[i + 1] & &vars[i];
    }
    mgr.reduce_heap(CUDD_REORDER_SIFT_CONVERGE, 0).unwrap();

    let nodes = hwb.node_count();
    os += &format!("{} nodes and ", nodes);
    let (apa_minterms, digits) = hwb.apa_count_minterm(nvars).unwrap();
    os += &format!("{} minterms\n", mgr.apa_string_decimal(digits, &apa_minterms));
    os += &format!("Variable order: {}\n", mgr.order_string());
    mgr.srandom(n + 11);
    os += &format!("A random number from our generator: {}\n", mgr.random());
    drop((vars, oldt, t, hwb));
    let mut dd = mgr.manager();
    assert_eq!(dd.check_zero_ref(), 0, "thread {}: DDs left referenced", n);
    assert_eq!(dd.debug_check(), 0, "thread {}: DebugCheck", n);
    os
}

#[test]
fn testmulti_matches_cpp() {
    let nthreads = 4;
    // Each thread has its own output string, so that the reports are
    // printed without interleaving (testmulti.cc uses one ostringstream per
    // thread for the same reason).
    let handles: Vec<_> = (0..nthreads).map(|n| thread::spawn(move || task(n))).collect();
    let out: String = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let reference = include_str!("data/obj/testmulti_c.ref");
    if let Ok(path) = std::env::var("CUDD_OBJ_DUMP") {
        std::fs::write(path, &out).unwrap();
    }
    let (got, want): (Vec<&str>, Vec<&str>) = (out.lines().collect(), reference.lines().collect());
    assert_eq!(got.len(), want.len(), "line count");
    for (k, (g, w)) in got.iter().zip(&want).enumerate() {
        assert_eq!(g, w, "line {} differs", k + 1);
    }
}
