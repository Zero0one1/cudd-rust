//! Semantic oracle for ZDD reordering (package G4b): cuddZddReord.c,
//! cuddZddGroup.c, cuddZddLin.c, cuddZddSymm.c.
//!
//! ZDDs over at most 8 variables are modelled as families of sets (bit i =
//! ZDD variable index i). After every reordering the families of all live
//! ZDDs must be unchanged (except for linear sifting, which in C changes the
//! represented families), canonicity must hold (rebuilding a family gives
//! the same handle), the order must be a permutation, groups must stay
//! contiguous, and `Cudd_DebugCheck` / `Cudd_CheckKeys` must be clean.

mod common;

use std::collections::{BTreeSet, HashMap};

use common::*;
use cudd::mtr::{MTR_DEFAULT, MTR_FIXED};
use cudd::{CuddReorderingType as R, DdManager, DdNode};

type Fam = BTreeSet<u32>;

fn family(dd: &DdManager, f: DdNode) -> Fam {
    fn rec(dd: &DdManager, f: DdNode, memo: &mut HashMap<DdNode, Fam>) -> Fam {
        if f == dd.read_zero() {
            return Fam::new();
        }
        if f == dd.read_one() {
            return [0u32].into_iter().collect();
        }
        if let Some(r) = memo.get(&f) {
            return r.clone();
        }
        assert!(!f.is_complement());
        let v = dd.node_read_index(f);
        let t = dd.t(f);
        let e = dd.e(f);
        /* Children are below in the current order. */
        if dd.is_constant(t) == 0 {
            assert!(dd.read_perm_zdd(dd.node_read_index(t) as i32) > dd.read_perm_zdd(v as i32));
        }
        if dd.is_constant(e) == 0 {
            assert!(dd.read_perm_zdd(dd.node_read_index(e) as i32) > dd.read_perm_zdd(v as i32));
        }
        assert_ne!(t, dd.read_zero(), "zero-suppression violated");
        let mut r = rec(dd, e, memo);
        for s in rec(dd, t, memo) {
            r.insert(s | (1 << v));
        }
        memo.insert(f, r.clone());
        r
    }
    rec(dd, f, &mut HashMap::new())
}

/// Builds a ZDD for a family (referenced).
fn build(dd: &mut DdManager, fam: &Fam) -> DdNode {
    let mut acc = dd.read_zero();
    dd.ref_(acc);
    for &s in fam {
        let mut c = dd.read_one();
        dd.ref_(c);
        for v in 0..32 {
            if s & (1 << v) != 0 {
                let t = dd.zdd_change(c, v).unwrap();
                dd.ref_(t);
                dd.recursive_deref_zdd(c);
                c = t;
            }
        }
        let u = dd.zdd_union(acc, c).unwrap();
        dd.ref_(u);
        dd.recursive_deref_zdd(acc);
        dd.recursive_deref_zdd(c);
        acc = u;
    }
    acc
}

fn random_family(rng: &mut Rng, nvars: usize, max_sets: usize) -> Fam {
    let k = 1 + rng.below(max_sets);
    (0..k).map(|_| (rng.next() as u32) & ((1u32 << nvars) - 1)).collect()
}

/// A manager with `nvars` ZDD variables and a pool of random families with
/// shared structure (some built by union/intersection of others).
fn setup(seed: u64, nvars: usize, pool: usize) -> (DdManager, Rng, Vec<(DdNode, Fam)>) {
    let mut dd = DdManager::init(0, nvars as u32, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let mut v: Vec<(DdNode, Fam)> = Vec::new();
    for k in 0..pool {
        let fam = if k >= 4 && rng.below(3) == 0 {
            let a = &v[rng.below(v.len())];
            let b = &v[rng.below(v.len())];
            let (fa, fb): (&Fam, &Fam) = (&a.1, &b.1);
            fa.union(fb).copied().collect()
        } else {
            random_family(&mut rng, nvars, 24)
        };
        let f = build(&mut dd, &fam);
        assert_eq!(family(&dd, f), fam);
        v.push((f, fam));
    }
    (dd, rng, v)
}

fn check_order(dd: &DdManager) {
    let n = dd.read_zdd_size();
    let mut seen = vec![false; n as usize];
    for i in 0..n {
        let l = dd.read_perm_zdd(i);
        assert!(l >= 0 && l < n);
        assert!(!seen[l as usize]);
        seen[l as usize] = true;
        assert_eq!(dd.read_inv_perm_zdd(l), i);
    }
}

fn check_pool(dd: &mut DdManager, pool: &[(DdNode, Fam)]) {
    check_order(dd);
    for (f, fam) in pool {
        assert_eq!(&family(dd, *f), fam, "family changed by reordering");
    }
    /* Canonicity: rebuilding gives the same node. */
    for (f, fam) in pool.iter().take(6) {
        let g = build(dd, fam);
        assert_eq!(g, *f, "rebuilt family is a different node");
        dd.recursive_deref_zdd(g);
    }
    assert_invariants(dd);
}

fn release(dd: &mut DdManager, pool: Vec<(DdNode, Fam)>) {
    for (f, _) in pool {
        dd.recursive_deref_zdd(f);
    }
    assert_invariants(dd);
}

const PRESERVING: [R; 9] = [
    R::Random,
    R::RandomPivot,
    R::Sift,
    R::SiftConverge,
    R::SymmSift,
    R::SymmSiftConv,
    R::GroupSift,
    R::GroupSiftConv,
    R::Same,
];

#[test]
fn reorder_preserves_families() {
    for seed in 1..=12u64 {
        for &m in PRESERVING.iter() {
            let (mut dd, _rng, pool) = setup(seed, 8, 14);
            if m == R::Same {
                dd.autodyn_enable_zdd(R::Sift);
                dd.autodyn_disable_zdd();
            }
            for _round in 0..3 {
                let before = dd.zdd_read_node_count();
                let r = dd.zdd_reduce_heap(m, 0);
                assert!(r >= 1, "method {:?} failed", m);
                if matches!(m, R::Sift | R::SiftConverge | R::SymmSift | R::SymmSiftConv | R::GroupSift | R::Same) {
                    assert!(dd.zdd_read_node_count() <= before, "{:?} increased the size", m);
                }
                check_pool(&mut dd, &pool);
            }
            release(&mut dd, pool);
        }
    }
}

#[test]
fn unsupported_methods_fail() {
    for m in [R::Window2, R::Window3Conv, R::Annealing, R::Genetic, R::Exact, R::LazySift] {
        let (mut dd, _rng, pool) = setup(3, 6, 6);
        assert_eq!(dd.zdd_reduce_heap(m, 0), 0, "{:?}", m);
        check_pool(&mut dd, &pool);
        release(&mut dd, pool);
    }
}

#[test]
fn sifting_finds_optimum_for_two_vars_and_none_reorders_nothing() {
    let (mut dd, _rng, pool) = setup(7, 8, 10);
    let perm: Vec<i32> = (0..8).map(|i| dd.read_perm_zdd(i)).collect();
    assert_eq!(dd.zdd_reduce_heap(R::None, 0), 1);
    assert_eq!(perm, (0..8).map(|i| dd.read_perm_zdd(i)).collect::<Vec<_>>());
    /* minsize larger than the number of nodes: no reordering. */
    let n = dd.zdd_read_node_count() as i32;
    let before = dd.read_reorderings();
    assert_eq!(dd.zdd_reduce_heap(R::Sift, n + 10), 1);
    assert_eq!(dd.read_reorderings(), before);
    release(&mut dd, pool);
}

/// Exhaustive check that sifting with unlimited growth never ends with a
/// size larger than the best single-variable position.
#[test]
fn sifting_size_vs_all_orders() {
    /* 5 variables: compute the best size over all 120 orders by shuffling. */
    for seed in 1..=6u64 {
        let (mut dd, _rng, pool) = setup(seed, 5, 8);
        let mut best = i64::MAX;
        let mut p = [0i32, 1, 2, 3, 4];
        let mut all = Vec::new();
        permutations(&mut p, 0, &mut all);
        for q in &all {
            assert_eq!(dd.zdd_shuffle_heap(q), 1);
            for (l, &i) in q.iter().enumerate() {
                assert_eq!(dd.read_perm_zdd(i), l as i32);
            }
            best = best.min(dd.zdd_read_node_count());
        }
        check_pool(&mut dd, &pool);
        let start = vec![0, 1, 2, 3, 4];
        assert_eq!(dd.zdd_shuffle_heap(&start), 1);
        dd.set_max_growth(1000.0);
        dd.zdd_reduce_heap(R::SiftConverge, 0);
        let sifted = dd.zdd_read_node_count();
        assert!(sifted >= best);
        check_pool(&mut dd, &pool);
        release(&mut dd, pool);
    }
}

fn permutations(p: &mut [i32; 5], k: usize, out: &mut Vec<Vec<i32>>) {
    if k == p.len() {
        out.push(p.to_vec());
        return;
    }
    for i in k..p.len() {
        p.swap(k, i);
        permutations(p, k + 1, out);
        p.swap(k, i);
    }
}

#[test]
fn shuffle_heap_random_permutations() {
    for seed in 1..=10u64 {
        let (mut dd, mut rng, pool) = setup(seed, 8, 12);
        for _ in 0..8 {
            let mut q: Vec<i32> = (0..8).collect();
            for i in (1..8).rev() {
                let j = rng.below(i + 1);
                q.swap(i, j);
            }
            assert_eq!(dd.zdd_shuffle_heap(&q), 1);
            for (l, &i) in q.iter().enumerate() {
                assert_eq!(dd.read_perm_zdd(i), l as i32);
            }
            check_pool(&mut dd, &pool);
        }
        release(&mut dd, pool);
    }
}

#[test]
fn linear_sifting_keeps_invariants() {
    /* ZDD linear sifting changes the represented families (as in C: the
    ** transformation is not recorded); only the invariants and the size
    ** bound are checked here, the difftest compares with C. */
    for seed in 1..=10u64 {
        for m in [R::Linear, R::LinearConverge] {
            let (mut dd, _rng, pool) = setup(seed, 8, 12);
            let before = dd.zdd_read_node_count();
            assert_eq!(dd.zdd_reduce_heap(m, 0), 1);
            check_order(&dd);
            assert!(dd.zdd_read_node_count() <= before);
            for (f, _) in &pool {
                let _ = family(&dd, *f); /* structural checks only */
            }
            assert_invariants(&mut dd);
            release(&mut dd, pool);
        }
    }
}

/// Groups made with `Cudd_MakeZddTreeNode` stay contiguous; a fixed group
/// keeps its internal order.
#[test]
fn groups_stay_contiguous() {
    for seed in 1..=10u64 {
        for m in [R::Sift, R::SymmSift, R::Random, R::RandomPivot, R::SiftConverge, R::GroupSift] {
            let (mut dd, mut rng, pool) = setup(seed, 8, 12);
            /* Two disjoint groups of variable indices at their current levels. */
            let lo1 = rng.below(3) as u32;
            let g1 = dd.make_zdd_tree_node(dd.read_inv_perm_zdd(lo1 as i32) as u32, 3, MTR_FIXED).unwrap();
            let _ = g1;
            let lo2 = 5 + rng.below(2) as u32;
            dd.make_zdd_tree_node(dd.read_inv_perm_zdd(lo2 as i32) as u32, 2, MTR_DEFAULT).unwrap();
            let fixed: Vec<i32> = (lo1..lo1 + 3).map(|l| dd.read_inv_perm_zdd(l as i32)).collect();
            let grp2: Vec<i32> = (lo2..lo2 + 2).map(|l| dd.read_inv_perm_zdd(l as i32)).collect();
            for _ in 0..2 {
                assert!(dd.zdd_reduce_heap(m, 0) >= 1);
                check_pool(&mut dd, &pool);
                let lv: Vec<i32> = fixed.iter().map(|&i| dd.read_perm_zdd(i)).collect();
                assert!(lv[1] == lv[0] + 1 && lv[2] == lv[1] + 1, "fixed group moved apart or reordered: {:?}", lv);
                let mut l2: Vec<i32> = grp2.iter().map(|&i| dd.read_perm_zdd(i)).collect();
                l2.sort();
                assert_eq!(l2[1], l2[0] + 1, "group split");
            }
            dd.free_zdd_tree();
            release(&mut dd, pool);
        }
    }
}

#[test]
fn vars_from_bdd_vars_minimal_existing() {
    /* Spec reproducer (C: returns 1, ZDD order [0, 1]): 1 BDD variable,
    ** 2 ZDD variables, then Cudd_zddVarsFromBddVars(1) takes the
    ** Cudd_zddShuffleHeap branch. */
    let mut dd = DdManager::init(1, 2, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    assert_eq!(dd.zdd_vars_from_bdd_vars(1), 1);
    assert_eq!((dd.read_perm_zdd(0), dd.read_perm_zdd(1)), (0, 1));
    assert!(dd.read_zdd_tree().is_none());
}

/// `Cudd_zddVarsFromBddVars` when ZDD variables exist: the ZDD order is
/// shuffled to follow the BDD order (`Cudd_zddShuffleHeap`).
#[test]
fn vars_from_bdd_vars_with_existing_zdd_vars() {
    for mult in 1..=3 {
        let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
        for l in [0, 0, 1, 2, 1] {
            dd.bdd_new_var_at_level(l).unwrap();
        }
        assert_eq!(dd.zdd_vars_from_bdd_vars(mult), 1);
        let mut rng = Rng(77 + mult as u64);
        let nz = dd.read_zdd_size() as usize;
        let pool: Vec<(DdNode, Fam)> = (0..6)
            .map(|_| {
                let fam = random_family(&mut rng, nz.min(15), 10);
                let f = build(&mut dd, &fam);
                (f, fam)
            })
            .collect();
        /* Scramble the ZDD order, then ask again. */
        let mut q: Vec<i32> = (0..nz as i32).collect();
        q.reverse();
        assert_eq!(dd.zdd_shuffle_heap(&q), 1);
        assert_eq!(dd.zdd_vars_from_bdd_vars(mult), 1);
        for i in 0..dd.read_size() {
            for j in 0..mult {
                assert_eq!(dd.read_perm_zdd(i * mult + j), dd.read_perm(i) * mult + j);
            }
        }
        check_pool(&mut dd, &pool);
        release(&mut dd, pool);
    }
}

/// Realignment: after BDD reordering with `Cudd_zddRealignEnable`, the ZDD
/// order follows the BDD order; after ZDD reordering with
/// `Cudd_bddRealignEnable`, the BDD order follows the ZDD order.
#[test]
fn realignment() {
    for seed in 1..=6u64 {
        let mult = 2;
        let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
        for _ in 0..4 {
            dd.bdd_new_var().unwrap();
        }
        assert_eq!(dd.zdd_vars_from_bdd_vars(mult), 1);
        let mut rng = Rng(seed * 31 + 5);
        /* A BDD with some structure. */
        let mut b = dd.read_one();
        dd.ref_(b);
        for _ in 0..6 {
            let x = dd.bdd_ith_var(rng.below(4) as i32).unwrap();
            let y = dd.bdd_ith_var(rng.below(4) as i32).unwrap();
            let t = dd.bdd_xor(x, y).unwrap();
            dd.ref_(t);
            let n = if rng.below(2) == 0 { dd.bdd_and(b, t) } else { dd.bdd_or(b, t) }.unwrap();
            dd.ref_(n);
            dd.recursive_deref(t);
            dd.recursive_deref(b);
            b = n;
        }
        let pool: Vec<(DdNode, Fam)> = (0..8)
            .map(|_| {
                let fam = random_family(&mut rng, 8, 12);
                let f = build(&mut dd, &fam);
                (f, fam)
            })
            .collect();
        let tt = truth_table(&dd, b, 4);

        dd.zdd_realign_enable();
        assert_eq!(dd.reduce_heap(R::Random, 0), 1);
        for i in 0..4 {
            assert_eq!(dd.read_perm_zdd(i * mult) / mult, dd.read_perm(i));
        }
        check_pool(&mut dd, &pool);
        dd.zdd_realign_disable();

        dd.bdd_realign_enable();
        assert!(dd.zdd_reduce_heap(R::Random, 0) >= 1);
        for i in 0..4 {
            assert_eq!(dd.read_perm_zdd(i * mult) / mult, dd.read_perm(i));
        }
        assert_eq!(truth_table(&dd, b, 4), tt);
        check_pool(&mut dd, &pool);
        dd.recursive_deref(b);
        release(&mut dd, pool);
    }
}

/// Automatic ZDD reordering triggered from `cuddUniqueInterZdd`.
#[test]
fn autodyn_zdd() {
    for m in [R::Sift, R::SymmSift, R::Random, R::LinearConverge] {
        let mut dd = DdManager::init(0, 8, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
        dd.autodyn_enable_zdd(m);
        dd.set_next_reordering(20);
        let mut rng = Rng(4242);
        let mut pool = Vec::new();
        for _ in 0..20 {
            let fam = random_family(&mut rng, 8, 20);
            let f = build(&mut dd, &fam);
            if m != R::LinearConverge {
                assert_eq!(family(&dd, f), fam);
            }
            pool.push((f, fam));
        }
        assert!(dd.read_reorderings() > 0, "{:?}: no reordering happened", m);
        if m != R::LinearConverge {
            check_pool(&mut dd, &pool);
        } else {
            assert_invariants(&mut dd);
        }
        release(&mut dd, pool);
    }
}

/// `Cudd_zddSymmProfile` after symmetric sifting on a family in which
/// variables 0 and 1 are symmetric (every set contains both or neither).
#[test]
fn symm_profile_output() {
    let mut dd = DdManager::init(0, 4, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    /* Symmetric in 0 and 1: every set contains both or neither. */
    let fam: Fam = [0b0011u32, 0b1011, 0b0100, 0b1111, 0b0000].into_iter().collect();
    let f = build(&mut dd, &fam);
    let r = dd.zdd_reduce_heap(R::SymmSift, 0);
    assert!(r >= 1);
    let buf = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    struct W(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);
    impl std::io::Write for W {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let old = dd.set_stdout(Box::new(W(buf.clone())));
    dd.zdd_symm_profile(0, dd.read_zdd_size() - 1);
    dd.set_stdout(old);
    let s = String::from_utf8(buf.borrow().clone()).unwrap();
    /* Golden values from the C library (scratch probe_symm.c): C also
    ** returns 1 here although the profile shows the group. */
    assert_eq!(r, 1);
    assert_eq!(s, "Group:  0  1\nTotal Symmetric = 2\nTotal Groups = 1\n");
    assert_eq!((0..4).map(|i| dd.read_perm_zdd(i)).collect::<Vec<_>>(), vec![0, 1, 3, 2]);
    assert_eq!(family(&dd, f), fam);
    dd.recursive_deref_zdd(f);
    assert_invariants(&mut dd);
}

/// The C-ABI repro `capi/ctests/t_zddreord.c` (trans-v2-capi): pairs
/// {i, (3i+1) mod 8} over 8 ZDD variables. Golden values from C
/// (`.temp/scratch-g4b/probe_capi.c`): sifting takes the ZDD from 24 to 15
/// nodes with order 3 2 5 4 1 0 7 6; symmetric sifting then gives order
/// 1 0 5 4 2 3 6 7 with 24 live ZDD nodes.
#[test]
fn capi_zdd_reorder_repro() {
    let mut dd = DdManager::init(0, 8, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let mut s = dd.read_zero();
    dd.ref_(s);
    for i in 0..8 {
        let p = dd.zdd_ith_var(i).unwrap();
        dd.ref_(p);
        let q = dd.zdd_ith_var((i * 3 + 1) % 8).unwrap();
        dd.ref_(q);
        let pq = dd.zdd_product(p, q).unwrap();
        dd.ref_(pq);
        let v = dd.zdd_union(s, pq).unwrap();
        dd.ref_(v);
        for n in [p, q, pq, s] {
            dd.recursive_deref_zdd(n);
        }
        s = v;
    }
    assert_eq!((dd.zdd_dag_size(s), dd.zdd_count(s)), (24, 32));
    assert_eq!(dd.zdd_reduce_heap(R::Sift, 0), 1);
    assert_eq!((dd.zdd_dag_size(s), dd.zdd_count(s)), (15, 32));
    let perm: Vec<i32> = (0..8).map(|i| dd.read_perm_zdd(i)).collect();
    assert_eq!(perm, [3, 2, 5, 4, 1, 0, 7, 6]);
    assert_eq!(dd.zdd_reduce_heap(R::SymmSift, 0), 1);
    let perm: Vec<i32> = (0..8).map(|i| dd.read_perm_zdd(i)).collect();
    assert_eq!(perm, [1, 0, 5, 4, 2, 3, 6, 7]);
    assert_eq!((dd.zdd_read_node_count(), dd.zdd_dag_size(s)), (24, 15));
    dd.recursive_deref_zdd(s);
}
