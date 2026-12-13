//! Shared helpers for the integration tests: invariant checks and truth
//! tables.
#![allow(dead_code)]

use cudd::{DdManager, DdNode};

/// Asserts that `Cudd_DebugCheck` and `Cudd_CheckKeys` report no problem.
///
/// `Cudd_CheckKeys` prints a statistics line on the manager's `out`; it is
/// temporarily redirected to a sink.
pub fn assert_invariants(dd: &mut DdManager) {
    let old = dd.set_stdout(Box::new(std::io::sink()));
    let ck = dd.check_keys();
    dd.set_stdout(old);
    assert_eq!(dd.debug_check(), 0, "Cudd_DebugCheck reported errors");
    assert_eq!(ck, 0, "Cudd_CheckKeys reported errors");
}

/// Truth table of a BDD over variables `0..n` (n <= 10), computed with
/// `Cudd_Eval`. Bit `a` of the result vector entry corresponds to the
/// assignment whose bit `i` is the value of variable `i`.
pub fn truth_table(dd: &DdManager, f: DdNode, n: usize) -> Vec<bool> {
    assert!(n <= 16);
    let size = std::cmp::max(dd.read_size() as usize, n);
    let one = dd.read_one();
    let mut inputs = vec![0i32; size];
    (0..1usize << n)
        .map(|a| {
            for (i, x) in inputs.iter_mut().enumerate().take(n) {
                *x = ((a >> i) & 1) as i32;
            }
            let r = dd.eval(f, &inputs);
            assert!(r.regular() == one, "BDD evaluates to a non-0/1 constant");
            r == one
        })
        .collect()
}

/// Truth table of the projection function of variable `i` over `n` vars.
pub fn var_table(i: usize, n: usize) -> Vec<bool> {
    (0..1usize << n).map(|a| (a >> i) & 1 == 1).collect()
}

/// Small deterministic xorshift generator for tests (independent of
/// `Cudd_Random`).
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}
