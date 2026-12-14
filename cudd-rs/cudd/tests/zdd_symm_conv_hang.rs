//! Regression (V-cov, C_DEFECTS CD-085): `Cudd_zddReduceHeap(SYMM_SIFT_CONV)`
//! inside a ZDD group tree. C's `cuddZddSymmSiftingConv` sifts stale `var[]`
//! entries in its convergence pass, so the `next` rings stop closing; then
//! either `cuddZddSymmSummary` or the parent's `zddGroupSiftingDown` ring
//! walk loops forever. libcudd 3.0.0 never returns for the seeds below
//! (`verif-cov/zdd_symm_conv_hang.c` is the same scenario in C; seeds 27,
//! 344, 516, 759 hang among 1..800, the other 796 finish with DebugCheck 0).
//!
//! The port stops those loops exactly when C's would never end (see
//! `cudd_zdd_symm_summary`, `zdd_ring_bottom`, `zdd_sift_loop_stuck`) and
//! fails that `Cudd_zddReduceHeap` call with 0; the next call starts with
//! fresh rings and succeeds. Where C returns the port is unchanged;
//! `difftest/tests/cov_reorder.rs::zdd_symm_conv_tree_lockstep` compares it
//! with C over many seeds. Not every C hang of this family is caught (see
//! verif-cov/REPORT.md); these seeds are.
//!
//! Rust-only (C hangs). The scenario runs in a thread with a time limit, so a
//! regression fails the test instead of hanging the suite.

use std::sync::mpsc;
use std::time::Duration;

use cudd::{CuddReorderingType, DdManager};

struct Outcome {
    results: Vec<i32>,
    debug_check: i32,
    counts_before: Vec<i32>,
    counts_after: Vec<i32>,
    order: Vec<i32>,
}

/// Port of `verif-cov/zdd_symm_conv_hang.c`.
fn scenario(seed: u64) -> Outcome {
    let n = 9;
    let mut st: u64 = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut rnd = |k: u64| {
        st ^= st << 13;
        st ^= st >> 7;
        st ^= st << 17;
        (st % k) as i32
    };
    let mut dd = DdManager::init(n, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let mut f = Vec::new();
    for _ in 0..4 {
        let mut acc = dd.read_logic_zero();
        dd.ref_(acc);
        for _ in 0..4 {
            let a = dd.bdd_ith_var(rnd(n as u64)).unwrap();
            let b = dd.bdd_ith_var(rnd(n as u64)).unwrap();
            let t = dd.bdd_and(a, b).unwrap();
            dd.ref_(t);
            let g = dd.bdd_or(acc, t).unwrap();
            dd.ref_(g);
            dd.recursive_deref(t);
            dd.recursive_deref(acc);
            acc = g;
        }
        f.push(acc);
    }
    assert_eq!(dd.zdd_vars_from_bdd_vars(1), 1);
    let z: Vec<_> = f
        .iter()
        .map(|&g| {
            let x = dd.zdd_port_from_bdd(g).unwrap();
            dd.ref_(x);
            x
        })
        .collect();
    let counts_before = z.iter().map(|&x| dd.zdd_count(x)).collect();
    assert!(dd.make_zdd_tree_node(3, 3, cudd::mtr::MTR_DEFAULT).is_some());
    let results = (0..3).map(|_| dd.zdd_reduce_heap(CuddReorderingType::SymmSiftConv, 0)).collect();
    let debug_check = dd.debug_check();
    let counts_after = z.iter().map(|&x| dd.zdd_count(x)).collect();
    let order = (0..dd.read_zdd_size()).map(|i| dd.read_perm_zdd(i)).collect();
    for (g, x) in f.into_iter().zip(z) {
        dd.recursive_deref_zdd(x);
        dd.recursive_deref(g);
    }
    Outcome { results, debug_check, counts_before, counts_after, order }
}

#[test]
fn zdd_symm_sift_conv_in_zdd_tree_terminates_where_c_hangs() {
    for (seed, expected) in [(27u64, [0, 1, 1]), (344, [1, 0, 1]), (516, [0, 1, 1]), (759, [0, 1, 1])] {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(scenario(seed));
        });
        let o = rx
            .recv_timeout(Duration::from_secs(120))
            .unwrap_or_else(|_| panic!("seed {}: zdd SYMM_SIFT_CONV did not return (C hangs here)", seed));
        assert_eq!(o.results, expected, "seed {}: Cudd_zddReduceHeap results", seed);
        assert_eq!(o.debug_check, 0, "seed {}: DebugCheck", seed);
        assert_eq!(o.counts_before, o.counts_after, "seed {}: a ZDD changed its family", seed);
        let mut sorted = o.order.clone();
        sorted.sort();
        assert_eq!(sorted, (0..9).collect::<Vec<_>>(), "seed {}: ZDD order is not a permutation", seed);
    }
}
