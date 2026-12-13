//! Truth-table oracle for `cuddBddIte.c`: every function is checked against
//! its specification on all assignments of n <= 8 variables, canonicity is
//! asserted (equal truth tables give equal handles), and results survive
//! dereference / garbage collection / rebuild cycles.

mod common;

use std::collections::HashMap;

use common::*;
use cudd::{DdManager, DdNode};

const N: usize = 6;

type Table = Vec<bool>;

fn new_manager(n: usize) -> (DdManager, Vec<DdNode>) {
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let vars: Vec<DdNode> = (0..n).map(|_| dd.bdd_new_var().unwrap()).collect();
    (dd, vars)
}

fn map2(a: &Table, b: &Table, f: impl Fn(bool, bool) -> bool) -> Table {
    a.iter().zip(b).map(|(&x, &y)| f(x, y)).collect()
}

/// A pool of referenced BDDs together with their expected truth tables.
struct Pool {
    nodes: Vec<DdNode>,
    tables: Vec<Table>,
    /// Canonicity witness: truth table -> handle.
    canon: HashMap<Table, DdNode>,
}

impl Pool {
    fn new() -> Pool {
        Pool { nodes: Vec::new(), tables: Vec::new(), canon: HashMap::new() }
    }

    /// Checks `f` against `expect` (truth table and canonicity), references
    /// it and adds it to the pool.
    fn add(&mut self, dd: &mut DdManager, f: DdNode, expect: Table, what: &str) {
        let got = truth_table(dd, f, N);
        assert_eq!(got, expect, "{}: wrong truth table", what);
        if let Some(&h) = self.canon.get(&expect) {
            assert_eq!(h, f, "{}: canonicity violated", what);
        }
        dd.ref_(f);
        self.nodes.push(f);
        self.tables.push(expect);
    }

    fn remove(&mut self, dd: &mut DdManager, i: usize) {
        let f = self.nodes.swap_remove(i);
        self.tables.swap_remove(i);
        dd.recursive_deref(f);
    }

    /// Rebuilds the canonicity map from the live pool (handles of dead
    /// functions may legitimately be reused after GC).
    fn reset_canon(&mut self) {
        self.canon.clear();
        for (t, &n) in self.tables.iter().zip(&self.nodes) {
            if let Some(&h) = self.canon.get(t) {
                assert_eq!(h, n, "canonicity violated in pool");
            }
            self.canon.insert(t.clone(), n);
        }
    }
}

#[test]
fn constants_and_vars_are_canonical() {
    let (mut dd, vars) = new_manager(N);
    let one = dd.read_one();
    let zero = dd.read_logic_zero();
    assert_eq!(zero, one.not());
    let a = vars[0];
    // !(a | !a) == logic zero
    let t = dd.bdd_or(a, a.not()).unwrap();
    assert_eq!(t, one);
    assert_eq!(t.not(), zero);
    assert_eq!(dd.bdd_and(a, a.not()).unwrap(), zero);
    assert_eq!(dd.bdd_xor(a, a).unwrap(), zero);
    assert_eq!(dd.bdd_xnor(a, a).unwrap(), one);
    assert_eq!(dd.bdd_nand(a, a.not()).unwrap(), one);
    assert_eq!(dd.bdd_nor(a, a.not()).unwrap(), zero);
    assert_eq!(dd.bdd_ite(a, one, zero).unwrap(), a);
    assert_eq!(dd.bdd_ite(a, zero, one).unwrap(), a.not());
    for (i, &v) in vars.iter().enumerate() {
        assert_eq!(truth_table(&dd, v, N), var_table(i, N));
        assert_eq!(dd.bdd_ith_var(i as i32).unwrap(), v);
    }
    assert_eq!(truth_table(&dd, one, N), vec![true; 1 << N]);
    assert_eq!(truth_table(&dd, zero, N), vec![false; 1 << N]);
    assert_invariants(&mut dd);
}

fn random_formulas(seed: u64, steps: usize, gc_every: usize) {
    let (mut dd, vars) = new_manager(N);
    let mut rng = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    let mut pool = Pool::new();
    let one = dd.read_one();
    pool.add(&mut dd, one, vec![true; 1 << N], "one");
    pool.add(&mut dd, one.not(), vec![false; 1 << N], "zero");
    for (i, &v) in vars.iter().enumerate() {
        pool.add(&mut dd, v, var_table(i, N), "var");
    }
    pool.reset_canon();

    for step in 0..steps {
        let len = pool.nodes.len();
        let (ia, ib, ic) = (rng.below(len), rng.below(len), rng.below(len));
        let (a, b, c) = (pool.nodes[ia], pool.nodes[ib], pool.nodes[ic]);
        let (ta, tb, tc) = (pool.tables[ia].clone(), pool.tables[ib].clone(), pool.tables[ic].clone());
        let what = format!("seed {} step {}", seed, step);
        match rng.below(14) {
            0 => {
                let r = dd.bdd_ite(a, b, c).unwrap();
                let t: Table = (0..1 << N).map(|k| if ta[k] { tb[k] } else { tc[k] }).collect();
                pool.add(&mut dd, r, t, &format!("{} ite", what));
            }
            1 => {
                let r = dd.bdd_and(a, b).unwrap();
                pool.add(&mut dd, r, map2(&ta, &tb, |x, y| x && y), &format!("{} and", what));
            }
            2 => {
                let r = dd.bdd_or(a, b).unwrap();
                pool.add(&mut dd, r, map2(&ta, &tb, |x, y| x || y), &format!("{} or", what));
            }
            3 => {
                let r = dd.bdd_nand(a, b).unwrap();
                pool.add(&mut dd, r, map2(&ta, &tb, |x, y| !(x && y)), &format!("{} nand", what));
            }
            4 => {
                let r = dd.bdd_nor(a, b).unwrap();
                pool.add(&mut dd, r, map2(&ta, &tb, |x, y| !(x || y)), &format!("{} nor", what));
            }
            5 => {
                let r = dd.bdd_xor(a, b).unwrap();
                pool.add(&mut dd, r, map2(&ta, &tb, |x, y| x ^ y), &format!("{} xor", what));
            }
            6 => {
                let r = dd.bdd_xnor(a, b).unwrap();
                pool.add(&mut dd, r, map2(&ta, &tb, |x, y| x == y), &format!("{} xnor", what));
            }
            7 => {
                // Limit versions with a generous limit must agree with the
                // unlimited ones; with limit 0 they may fail (None) but must
                // not corrupt the heap.
                let lim = if rng.below(2) == 0 { 1_000_000 } else { 0 };
                let t_ite: Table = (0..1 << N).map(|k| if ta[k] { tb[k] } else { tc[k] }).collect();
                // Each result is referenced (added to the pool) before the
                // next operation, as CUDD requires.
                for k in 0..4 {
                    let (r, t) = match k {
                        0 => (dd.bdd_and_limit(a, b, lim), map2(&ta, &tb, |x, y| x && y)),
                        1 => (dd.bdd_or_limit(a, b, lim), map2(&ta, &tb, |x, y| x || y)),
                        2 => (dd.bdd_xnor_limit(a, b, lim), map2(&ta, &tb, |x, y| x == y)),
                        _ => (dd.bdd_ite_limit(a, b, c, lim), t_ite.clone()),
                    };
                    match r {
                        Some(r) => pool.add(&mut dd, r, t, &format!("{} limit{} op{}", what, lim, k)),
                        None => {
                            assert_eq!(lim, 0, "{} limited op failed with a large limit", what);
                            assert_eq!(dd.read_error_code(), cudd::CUDD_TOO_MANY_NODES);
                            dd.clear_error_code();
                        }
                    }
                }
            }
            8 => {
                // Intersect: result r satisfies r <= a & b, and r == 0 iff
                // a & b == 0.
                let r = dd.bdd_intersect(a, b).unwrap();
                let tr = truth_table(&dd, r, N);
                let tab = map2(&ta, &tb, |x, y| x && y);
                assert!(tr.iter().zip(&tab).all(|(&x, &y)| !x || y), "{} intersect not <= a&b", what);
                assert_eq!(tr.iter().any(|&x| x), tab.iter().any(|&x| x), "{} intersect emptiness", what);
                pool.add(&mut dd, r, tr, &format!("{} intersect", what));
            }
            9 => {
                let leq = dd.bdd_leq(a, b);
                let expect = ta.iter().zip(&tb).all(|(&x, &y)| !x || y);
                assert_eq!(leq != 0, expect, "{} leq", what);
            }
            10 => {
                let keys = dd.read_keys();
                let r = dd.bdd_ite_constant(a, b, c);
                assert_eq!(dd.read_keys(), keys, "{} iteconstant created nodes", what);
                let t: Table = (0..1 << N).map(|k| if ta[k] { tb[k] } else { tc[k] }).collect();
                if r == cudd::DD_NON_CONSTANT {
                    // ITEconstant may answer non-constant only when the
                    // result is not constant.
                    assert!(t.iter().any(|&x| x) && t.iter().any(|&x| !x), "{} iteconstant", what);
                } else if t.iter().all(|&x| x) {
                    assert_eq!(r, one, "{} iteconstant one", what);
                } else if t.iter().all(|&x| !x) {
                    assert_eq!(r, one.not(), "{} iteconstant zero", what);
                } else {
                    // A non-constant answer equal to an operand is allowed.
                    assert_eq!(truth_table(&dd, r, N), t, "{} iteconstant value", what);
                }
            }
            11 => {
                let r = a.not();
                pool.add(&mut dd, r, ta.iter().map(|x| !x).collect(), &format!("{} not", what));
            }
            _ => {
                if pool.nodes.len() > 2 + N {
                    let i = 2 + N + rng.below(pool.nodes.len() - 2 - N);
                    pool.remove(&mut dd, i);
                }
            }
        }
        // Keep canonicity map in sync with additions.
        let last = pool.nodes.len() - 1;
        pool.canon.entry(pool.tables[last].clone()).or_insert(pool.nodes[last]);

        if gc_every > 0 && step % gc_every == gc_every - 1 {
            // Drop half of the pool, force a GC, and check the rest.
            while pool.nodes.len() > 2 + N + 8 {
                let i = 2 + N + rng.below(pool.nodes.len() - 2 - N);
                pool.remove(&mut dd, i);
            }
            dd.garbage_collect();
            assert_eq!(dd.read_dead(), 0);
            pool.reset_canon();
            for (n, t) in pool.nodes.iter().zip(&pool.tables) {
                assert_eq!(&truth_table(&dd, *n, N), t, "{} after GC", what);
            }
            assert_invariants(&mut dd);
        }
    }
    assert_invariants(&mut dd);
    while pool.nodes.len() > 2 + N {
        let i = pool.nodes.len() - 1;
        pool.remove(&mut dd, i);
    }
    dd.garbage_collect();
    assert_invariants(&mut dd);
    // Only the constant one and the (pool-referenced) projection functions
    // are left.
    assert_eq!(dd.read_node_count(), 1 + N as i64);
}

#[test]
fn random_formulas_no_gc() {
    for seed in 1..=10 {
        random_formulas(seed, 600, 0);
    }
}

#[test]
fn random_formulas_with_gc_cycles() {
    for seed in 11..=30 {
        random_formulas(seed, 800, 97);
    }
}

#[test]
fn rebuild_after_gc_gives_same_handles_semantics() {
    // Build, deref everything, GC, rebuild: results are still correct and
    // no stale cache entry is returned.
    let (mut dd, vars) = new_manager(N);
    let build = |dd: &mut DdManager| -> DdNode {
        let mut f = dd.read_logic_zero();
        dd.ref_(f);
        for i in 0..N - 1 {
            let t = dd.bdd_xor(vars[i], vars[i + 1]).unwrap();
            dd.ref_(t);
            let g = dd.bdd_or(f, t).unwrap();
            dd.ref_(g);
            dd.recursive_deref(t);
            dd.recursive_deref(f);
            f = g;
        }
        f
    };
    let f = build(&mut dd);
    let tf = truth_table(&dd, f, N);
    let size = dd.dag_size(f);
    dd.recursive_deref(f);
    assert!(dd.read_dead() > 0);
    dd.garbage_collect();
    assert_eq!(dd.read_dead(), 0);
    assert_invariants(&mut dd);
    let g = build(&mut dd);
    assert_eq!(truth_table(&dd, g, N), tf);
    assert_eq!(dd.dag_size(g), size);
    assert_invariants(&mut dd);
    dd.recursive_deref(g);
    // Rebuild while the dead nodes are still in the table (reclaim path).
    let h = build(&mut dd);
    assert_eq!(truth_table(&dd, h, N), tf);
    assert_invariants(&mut dd);
    dd.recursive_deref(h);
}
