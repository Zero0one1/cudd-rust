//! Oracle tests for dynamic variable reordering (G2: cuddReorder.c,
//! cuddWindow.c, cuddSymmetry.c, cuddGroup.c, cuddLinear.c, cuddAnneal.c,
//! cuddGenetic.c, cuddExact.c, cuddInteract.c).
//!
//! Independent of the C library: after every reordering the functions in a
//! pool must have unchanged truth tables (minterm counts for linear
//! sifting, which changes the functions by design), handles must stay
//! canonical, `Cudd_DebugCheck`/`Cudd_CheckKeys` must be clean, `perm` and
//! `invperm` must be inverse permutations, and method-specific properties
//! hold: exact reordering reaches the minimum over all permutations,
//! sifting never increases the size, groups stay contiguous, and
//! `Cudd_ShuffleHeap` installs the requested order.

mod common;

use std::collections::HashMap;

use common::*;
use cudd::mtr::{MTR_DEFAULT, MTR_FIXED};
use cudd::{CuddReorderingType as R, DdManager, DdNode};

type Table = Vec<bool>;

/// A manager with `n` variables (all referenced by the test, so that none
/// of them is an isolated projection function) and a pool of random
/// functions with their truth tables.
struct Fixture {
    dd: DdManager,
    n: usize,
    vars: Vec<DdNode>,
    pool: Vec<DdNode>,
    tables: Vec<Table>,
}

impl Fixture {
    fn new(n: usize, nfuncs: usize, seed: u64) -> Fixture {
        let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
        let vars: Vec<DdNode> = (0..n).map(|_| dd.bdd_new_var().unwrap()).collect();
        for &v in &vars {
            dd.ref_(v);
        }
        let mut fx = Fixture { dd, n, vars, pool: Vec::new(), tables: Vec::new() };
        let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        // Seed the pool with literals, then combine.
        while fx.pool.len() < nfuncs {
            let f = if fx.pool.len() < 2 || rng.below(4) == 0 {
                let v = fx.vars[rng.below(n)];
                v.not_cond(rng.below(2) == 0)
            } else {
                let a = fx.pool[rng.below(fx.pool.len())];
                let b = fx.pool[rng.below(fx.pool.len())];
                let c = fx.vars[rng.below(n)].not_cond(rng.below(2) == 0);
                match rng.below(4) {
                    0 => fx.dd.bdd_and(a, b).unwrap(),
                    1 => fx.dd.bdd_or(a, c).unwrap(),
                    2 => fx.dd.bdd_xor(a, b).unwrap(),
                    _ => fx.dd.bdd_ite(c, a, b).unwrap(),
                }
            };
            fx.dd.ref_(f);
            let t = truth_table(&fx.dd, f, n);
            fx.pool.push(f);
            fx.tables.push(t);
        }
        // Drop the garbage of construction.
        fx.dd.garbage_collect_for_test();
        fx
    }

    /// Number of live nodes, the cost minimized by reordering (no variable
    /// is isolated because all projection functions are referenced).
    fn live(&self) -> u32 {
        self.dd.read_keys() - self.dd.read_dead()
    }

    fn perm(&self) -> Vec<i32> {
        (0..self.dd.read_size()).map(|i| self.dd.read_perm(i)).collect()
    }

    /// Truth tables unchanged, canonicity, invariants, perm/invperm.
    fn check(&mut self, what: &str) {
        let mut canon: HashMap<&Table, DdNode> = HashMap::new();
        for (k, (&f, t)) in self.pool.iter().zip(&self.tables).enumerate() {
            assert_eq!(&truth_table(&self.dd, f, self.n), t, "{}: function {} changed", what, k);
            if let Some(&h) = canon.get(t) {
                assert_eq!(h, f, "{}: canonicity violated", what);
            }
            canon.insert(t, f);
        }
        self.check_structure(what);
    }

    fn check_structure(&mut self, what: &str) {
        assert_invariants(&mut self.dd);
        let size = self.dd.read_size();
        let mut seen = vec![false; size as usize];
        for i in 0..size {
            let l = self.dd.read_perm(i);
            assert!((0..size).contains(&l), "{}: perm out of range", what);
            assert!(!seen[l as usize], "{}: perm is not a permutation", what);
            seen[l as usize] = true;
            assert_eq!(self.dd.read_inv_perm(l), i, "{}: invperm is not the inverse of perm", what);
        }
    }

    /// Adds a function with a random truth table (sum of random minterms);
    /// such functions are hard for heuristic reordering.
    fn add_random_function(&mut self, rng: &mut Rng) {
        let n = self.n;
        let mut f = self.dd.read_logic_zero();
        self.dd.ref_(f);
        let mut table = vec![false; 1 << n];
        for (a, bit) in table.iter_mut().enumerate() {
            if rng.below(2) == 0 {
                continue;
            }
            *bit = true;
            let mut cube = self.dd.read_one();
            self.dd.ref_(cube);
            for i in 0..n {
                let lit = self.vars[i].not_cond((a >> i) & 1 == 0);
                let c = self.dd.bdd_and(cube, lit).unwrap();
                self.dd.ref_(c);
                self.dd.recursive_deref(cube);
                cube = c;
            }
            let g = self.dd.bdd_or(f, cube).unwrap();
            self.dd.ref_(g);
            self.dd.recursive_deref(cube);
            self.dd.recursive_deref(f);
            f = g;
        }
        assert_eq!(truth_table(&self.dd, f, n), table);
        self.pool.push(f);
        self.tables.push(table);
    }

    fn minterms(&mut self) -> Vec<f64> {
        let n = self.n as i32;
        let pool = self.pool.clone();
        pool.iter().map(|&f| self.dd.count_minterm(f, n)).collect()
    }
}

trait GcForTest {
    fn garbage_collect_for_test(&mut self);
}

impl GcForTest for DdManager {
    /// Collects garbage through the public API: a reordering with
    /// `CUDD_REORDER_NONE` is a no-op, so use a shuffle to the current
    /// order, which runs the reordering preprocessing (garbage collection).
    fn garbage_collect_for_test(&mut self) {
        let size = self.read_size();
        let order: Vec<i32> = (0..size).map(|l| self.read_inv_perm(l)).collect();
        assert_eq!(self.shuffle_heap(&order), 1);
    }
}

const NON_LINEAR: [R; 18] = [
    R::Random,
    R::RandomPivot,
    R::Sift,
    R::SiftConverge,
    R::SymmSift,
    R::SymmSiftConv,
    R::Window2,
    R::Window3,
    R::Window4,
    R::Window2Conv,
    R::Window3Conv,
    R::Window4Conv,
    R::GroupSift,
    R::GroupSiftConv,
    R::Annealing,
    R::Genetic,
    R::LazySift,
    R::Exact,
];

/// Every non-linear method preserves all functions, canonicity and the
/// manager invariants, over several rounds interleaved with new functions.
#[test]
fn methods_preserve_functions() {
    for (m, &method) in NON_LINEAR.iter().enumerate() {
        for seed in 0..4u64 {
            let n = 5 + ((seed + m as u64) % 4) as usize;
            let mut fx = Fixture::new(n, 12 + 3 * seed as usize, seed * 31 + m as u64);
            fx.dd.srandom(seed as i32 + 1);
            fx.check("initial");
            for round in 0..3 {
                let before = fx.live();
                assert_eq!(fx.dd.reduce_heap(method, 0), 1, "{:?} failed", method);
                let what = format!("{:?} seed {} round {}", method, seed, round);
                fx.check(&what);
                if matches!(method, R::Sift | R::SiftConverge | R::SymmSift | R::SymmSiftConv | R::GroupSift) {
                    assert!(fx.live() <= before, "{}: sifting increased the size {} -> {}", what, before, fx.live());
                }
                // Add one more function under the new order.
                let a = fx.pool[round % fx.pool.len()];
                let b = fx.pool[(round * 7 + 3) % fx.pool.len()];
                let f = fx.dd.bdd_xor(a, b).unwrap();
                fx.dd.ref_(f);
                let t: Table = fx.tables[round % fx.tables.len()]
                    .iter()
                    .zip(&fx.tables[(round * 7 + 3) % fx.tables.len()])
                    .map(|(&x, &y)| x != y)
                    .collect();
                assert_eq!(truth_table(&fx.dd, f, n), t, "{}: new function wrong", what);
                fx.pool.push(f);
                fx.tables.push(t);
            }
        }
    }
}

/// Linear sifting changes the functions by an affine bijection of the
/// input space, so it preserves minterm counts (and the invariants).
#[test]
fn linear_sifting_preserves_minterm_counts() {
    for method in [R::Linear, R::LinearConverge] {
        for seed in 0..6u64 {
            let n = 5 + (seed % 4) as usize;
            let mut fx = Fixture::new(n, 14, 100 + seed);
            let before = fx.minterms();
            for round in 0..3 {
                assert_eq!(fx.dd.reduce_heap(method, 0), 1);
                fx.check_structure(&format!("{:?} seed {} round {}", method, seed, round));
                assert_eq!(fx.minterms(), before, "{:?} seed {}: minterm counts changed", method, seed);
            }
            // The linear transformation matrix is invertible over GF(2):
            // its diagonal starts as the identity and every row stays
            // non-zero.
            for i in 0..n as i32 {
                assert!((0..n as i32).any(|j| fx.dd.read_linear(i, j) != 0), "zero row {} in the linear matrix", i);
            }
        }
    }
}

/// All permutations of 6 variables through `Cudd_ShuffleHeap`: the
/// requested order is installed and the functions are unchanged. The
/// minimum size seen is the optimum that `CUDD_REORDER_EXACT` must reach.
#[test]
fn shuffle_heap_all_permutations_and_exact_optimum() {
    fn permutations(n: usize) -> Vec<Vec<i32>> {
        if n == 0 {
            return vec![vec![]];
        }
        let mut out = Vec::new();
        for p in permutations(n - 1) {
            for pos in 0..=p.len() {
                let mut q = p.clone();
                q.insert(pos, (n - 1) as i32);
                out.push(q);
            }
        }
        out
    }
    let mut beaten = 0;
    for seed in 0..10u64 {
        let n = 6;
        let mut fx = Fixture::new(n, 2, 500 + seed);
        let mut rng = Rng(4242 + seed);
        for _ in 0..2 {
            fx.add_random_function(&mut rng);
        }
        let mut best = u32::MAX;
        for p in permutations(n) {
            assert_eq!(fx.dd.shuffle_heap(&p), 1);
            for (level, &index) in p.iter().enumerate() {
                assert_eq!(fx.dd.read_perm(index), level as i32, "shuffle did not install {:?}", p);
            }
            best = best.min(fx.live());
        }
        fx.check("after all permutations");
        // Sifting from the reverse order, for comparison: exact must do at
        // least as well, and strictly better on some instances.
        let rev: Vec<i32> = (0..n as i32).rev().collect();
        assert_eq!(fx.dd.shuffle_heap(&rev), 1);
        assert_eq!(fx.dd.reduce_heap(R::SymmSiftConv, 0), 1);
        let sifted = fx.live();
        assert_eq!(fx.dd.shuffle_heap(&rev), 1);
        assert_eq!(fx.dd.reduce_heap(R::Exact, 0), 1);
        fx.check("exact");
        assert_eq!(fx.live(), best, "seed {}: exact reordering is not optimal", seed);
        eprintln!("seed {}: optimum {} symm-sift {}", seed, best, sifted);
        if sifted > best {
            beaten += 1;
        }
    }
    eprintln!("exact beat symmetric sifting on {} instances", beaten);
    assert!(beaten > 0, "the instances do not distinguish exact reordering from sifting");
}

/// Variable groups (`Cudd_MakeTreeNode`) stay contiguous under every
/// method that honors the group tree; fixed groups also keep their
/// internal order.
#[test]
fn groups_stay_contiguous() {
    let methods = [R::Sift, R::SiftConverge, R::GroupSift, R::GroupSiftConv, R::SymmSift, R::Window3, R::Random, R::LazySift];
    for (m, &method) in methods.iter().enumerate() {
        let mut changed = 0;
        for seed in 0..4u64 {
            let n = 8;
            let mut fx = Fixture::new(n, 14, 900 + seed * 7 + m as u64);
            // Variables are created in index order, so index == level here.
            let fixed_low = 1 + (seed % 2) as u32;
            fx.dd.make_tree_node(fixed_low, 3, MTR_FIXED).unwrap();
            fx.dd.make_tree_node(5, 2, MTR_DEFAULT).unwrap();
            for round in 0..3 {
                let perm_before = fx.perm();
                assert_eq!(fx.dd.reduce_heap(method, 0), 1);
                changed += (fx.perm() != perm_before) as usize;
                let what = format!("{:?} seed {} round {}", method, seed, round);
                fx.check(&what);
                let lv = |fx: &Fixture, i: u32| fx.dd.read_perm(i as i32);
                let f0 = lv(&fx, fixed_low);
                for k in 1..3 {
                    assert_eq!(lv(&fx, fixed_low + k), f0 + k as i32, "{}: fixed group broken: {:?}", what, fx.perm());
                }
                let (a, b) = (lv(&fx, 5), lv(&fx, 6));
                assert_eq!((a - b).abs(), 1, "{}: group {{5,6}} not contiguous: {:?}", what, fx.perm());
            }
        }
        assert!(changed > 0, "{:?} never changed the order", method);
    }
}

/// Automatic dynamic reordering triggered by a small `nextDyn`: reorderings
/// happen during the operations and never change results (for linear
/// sifting, which changes the functions, only the invariants are checked).
#[test]
fn automatic_reordering() {
    for (k, method) in [R::Sift, R::SymmSift, R::GroupSift, R::Window2Conv, R::Linear, R::Annealing].into_iter().enumerate() {
        let n = 8;
        let mut fx = Fixture::new(n, 4, 1234 + k as u64);
        fx.dd.autodyn_enable(method);
        fx.dd.set_next_reordering(fx.dd.read_keys() + 20);
        let mut rng = Rng(77 + k as u64);
        let linear = matches!(method, R::Linear);
        for _step in 0..300 {
            let ia = rng.below(fx.pool.len());
            let ib = rng.below(fx.pool.len());
            let iv = rng.below(n);
            let (a, b, v) = (fx.pool[ia], fx.pool[ib], fx.vars[iv]);
            let (ta, tb, tv) = (&fx.tables[ia], &fx.tables[ib], var_table(iv, n));
            let (f, expect): (DdNode, Table) = match rng.below(3) {
                0 => (fx.dd.bdd_and(a, b.not()).unwrap(), (0..ta.len()).map(|i| ta[i] && !tb[i]).collect()),
                1 => (fx.dd.bdd_ite(v, a, b).unwrap(), (0..ta.len()).map(|i| if tv[i] { ta[i] } else { tb[i] }).collect()),
                _ => (fx.dd.bdd_xor(a, v).unwrap(), (0..ta.len()).map(|i| ta[i] != tv[i]).collect()),
            };
            fx.dd.ref_(f);
            if !linear {
                assert_eq!(truth_table(&fx.dd, f, n), expect, "{:?}: wrong result", method);
            }
            fx.pool.push(f);
            fx.tables.push(expect);
            if fx.pool.len() > 30 {
                let g = fx.pool.remove(4);
                fx.tables.remove(4);
                fx.dd.recursive_deref(g);
            }
        }
        assert!(fx.dd.read_reorderings() > 0, "{:?}: no automatic reordering happened", method);
        if linear {
            fx.check_structure("autodyn linear");
        } else {
            fx.check(&format!("autodyn {:?}", method));
        }
    }
}

/// Results of C CUDD 3.0 for [`exact_with_unused_variables`] (produced by a
/// C replica of the test linked with the reference `libcudd.a`): sizes after
/// sifting and after exact reordering, and the final `perm`. Seed 3 shows
/// that C's exact reordering is not optimal with unused variables (23 > 22):
/// its "skip unused variables" test looks at the wrong level.
const EXACT_UNUSED_GOLDEN: &str = "\
seed 0 sifted 17 exact 17 perm 0 5 4 3 2 1 6
seed 1 sifted 15 exact 15 perm 6 2 3 0 1 5 4
seed 2 sifted 14 exact 14 perm 6 5 3 2 1 0 4
seed 3 sifted 22 exact 23 perm 6 4 3 2 5 1 0
seed 4 sifted 12 exact 12 perm 6 5 4 2 1 0 3
seed 5 sifted 12 exact 12 perm 6 5 4 3 1 2 0
seed 6 sifted 19 exact 19 perm 6 1 5 3 2 0 4
seed 7 sifted 15 exact 15 perm 6 5 4 3 1 0 2
seed 8 sifted 15 exact 15 perm 6 5 4 1 3 2 0
seed 9 sifted 11 exact 11 perm 6 5 4 3 2 1 0
seed 10 sifted 14 exact 14 perm 6 5 3 2 1 0 4
seed 11 sifted 15 exact 15 perm 6 5 3 2 1 0 4
seed 12 sifted 19 exact 19 perm 5 4 3 6 2 1 0
seed 13 sifted 12 exact 12 perm 6 5 4 3 2 1 0
seed 14 sifted 19 exact 20 perm 3 1 4 5 2 0 6
seed 15 sifted 21 exact 21 perm 3 2 4 5 1 6 0
seed 16 sifted 11 exact 11 perm 6 5 4 3 2 1 0
seed 17 sifted 15 exact 15 perm 5 3 6 2 1 0 4
seed 18 sifted 14 exact 14 perm 6 4 3 5 2 1 0
seed 19 sifted 17 exact 17 perm 0 4 5 3 2 1 6
seed 20 sifted 12 exact 12 perm 6 5 3 2 4 1 0
seed 21 sifted 24 exact 23 perm 6 2 0 3 1 4 5
seed 22 sifted 15 exact 15 perm 5 2 1 4 3 0 6
seed 23 sifted 22 exact 22 perm 6 3 4 1 5 2 0
seed 24 sifted 13 exact 13 perm 6 5 3 4 2 1 0
seed 25 sifted 12 exact 12 perm 6 5 4 3 2 1 0
seed 26 sifted 12 exact 12 perm 6 5 4 3 2 1 0
seed 27 sifted 24 exact 24 perm 6 2 3 1 4 5 0
seed 28 sifted 22 exact 21 perm 4 3 2 5 0 1 6
seed 29 sifted 14 exact 14 perm 6 4 5 3 2 1 0
seed 30 sifted 18 exact 18 perm 3 4 2 1 5 6 0
seed 31 sifted 16 exact 16 perm 6 2 3 4 5 1 0
seed 32 sifted 16 exact 16 perm 6 5 3 4 2 1 0
seed 33 sifted 11 exact 11 perm 6 5 4 3 2 1 0
seed 34 sifted 25 exact 24 perm 6 2 1 3 4 0 5
seed 35 sifted 25 exact 25 perm 4 6 5 3 2 1 0
seed 36 sifted 22 exact 22 perm 6 2 1 4 5 3 0
seed 37 sifted 23 exact 22 perm 6 5 4 2 3 1 0
seed 38 sifted 12 exact 12 perm 6 5 4 3 2 1 0
seed 39 sifted 12 exact 12 perm 6 4 3 2 5 1 0
";

/// Exact reordering with unused variables inside the reordered range (the
/// case where C can overflow its subset table, see `cudd_exact`): functions
/// are preserved, and sizes and order agree with the C golden values.
#[test]
fn exact_with_unused_variables() {
    let golden: Vec<&str> = EXACT_UNUSED_GOLDEN.lines().collect();
    for seed in 0..40u64 {
        let n = 7;
        let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
        let vars: Vec<DdNode> = (0..n).map(|_| dd.bdd_new_var().unwrap()).collect();
        let mut rng = Rng(31 + seed);
        // A random set of 2..=4 used variables; the others stay unused.
        let mut used: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            used.swap(i, rng.below(i + 1));
        }
        used.truncate(2 + rng.below(3));
        let mut pool = Vec::new();
        let mut tables = Vec::new();
        for _ in 0..4 {
            let mut f = dd.read_logic_zero();
            dd.ref_(f);
            for _ in 0..5 {
                let mut cube = dd.read_one();
                dd.ref_(cube);
                for &i in &used {
                    if rng.below(3) == 0 {
                        continue;
                    }
                    let lit = vars[i].not_cond(rng.below(2) == 0);
                    let c = dd.bdd_and(cube, lit).unwrap();
                    dd.ref_(c);
                    dd.recursive_deref(cube);
                    cube = c;
                }
                let g = dd.bdd_or(f, cube).unwrap();
                dd.ref_(g);
                dd.recursive_deref(cube);
                dd.recursive_deref(f);
                f = g;
            }
            tables.push(truth_table(&dd, f, n));
            pool.push(f);
        }
        let rev: Vec<i32> = (0..n as i32).rev().collect();
        assert_eq!(dd.shuffle_heap(&rev), 1);
        assert_eq!(dd.reduce_heap(R::Sift, 0), 1);
        let sifted = dd.read_keys() - dd.read_dead();
        assert_eq!(dd.shuffle_heap(&rev), 1);
        assert_eq!(dd.reduce_heap(R::Exact, 0), 1);
        assert_invariants(&mut dd);
        for (f, t) in pool.iter().zip(&tables) {
            assert_eq!(&truth_table(&dd, *f, n), t, "seed {}: exact changed a function", seed);
        }
        let perm: Vec<String> = (0..n as i32).map(|i| dd.read_perm(i).to_string()).collect();
        let got = format!("seed {} sifted {} exact {} perm {}", seed, sifted, dd.read_keys() - dd.read_dead(), perm.join(" "));
        assert_eq!(got, golden[seed as usize], "differs from C");
    }
}
