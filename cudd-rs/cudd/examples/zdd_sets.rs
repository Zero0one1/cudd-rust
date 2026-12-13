//! Families of sets with ZDDs (zero-suppressed decision diagrams).
//!
//! A ZDD represents a family of subsets of a universe `{0, .., n-1}` (one
//! ZDD variable per element). Unlike BDDs, ZDDs stay small for sparse
//! families, which makes them the tool of choice for combinatorial sets.
//!
//! The object layer has the `Zdd` type, the ZDD variables and constants;
//! the set algebra (`Cudd_zddUnion`, `Cudd_zddIntersect`, ...) is reached
//! through the C-style API. The helper `zop` below shows the pattern: borrow
//! the manager, call the C-style function on raw nodes, and wrap the result
//! in a `Zdd` (which takes a reference) before doing anything else.
//!
//! ```text
//! cargo run --example zdd_sets
//! ```

use cudd::obj::{Cudd, CuddError, Zdd};
use cudd::{DdManager, DdNode, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};

const N: i32 = 6; // universe {0, .., 5}

/// Runs a C-style ZDD operation and wraps its result.
fn zop(mgr: &Cudd, f: impl FnOnce(&mut DdManager) -> Option<DdNode>) -> Result<Zdd, CuddError> {
    let r = f(&mut mgr.manager()); // the borrow ends with this statement
    Zdd::from_raw(mgr, r)
}

fn union(a: &Zdd, b: &Zdd) -> Result<Zdd, CuddError> {
    zop(a.manager(), |dd| dd.zdd_union(a.node(), b.node()))
}

fn count(z: &Zdd) -> i32 {
    z.manager().manager().zdd_count(z.node())
}

/// The members of a family, each as a sorted list of elements.
fn members(z: &Zdd) -> Vec<Vec<i32>> {
    let dd = z.manager().manager();
    let mut out = Vec::new();
    let mut gen = dd.zdd_first_path(z.node()).expect("non-NULL ZDD");
    while gen.is_gen_empty() == 0 {
        // 1 = element present; 0 or 2 (no node on the path) = absent.
        out.push((0..N).filter(|&i| gen.cube()[i as usize] == 1).collect());
        dd.zdd_next_path(&mut gen);
    }
    out.sort();
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A manager with N ZDD variables (and no BDD variables).
    let mgr = Cudd::with_params(0, N as u32, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    let empty_family = mgr.zdd_zero(); // {}
    let base = mgr.zdd_one(N)?; //       {{}}: the family holding only the empty set

    // {{i}}: toggle element i in every member of {{}}.
    let singletons: Vec<Zdd> = (0..N).map(|i| zop(&mgr, |dd| dd.zdd_change(base.node(), i))).collect::<Result<_, _>>()?;
    let all_singletons = singletons.iter().try_fold(empty_family.clone(), |acc, s| union(&acc, s))?;

    // All 2-element subsets: {{i, j} : i < j}.
    let mut pairs = empty_family.clone();
    for i in 0..N {
        for j in i + 1..N {
            let p = zop(&mgr, |dd| dd.zdd_change(singletons[i as usize].node(), j))?;
            pairs = union(&pairs, &p)?;
        }
    }
    println!("pairs: {} sets, ZDD of {} nodes", count(&pairs), pairs.node_count());
    assert_eq!(count(&all_singletons), N);
    assert_eq!(count(&pairs), N * (N - 1) / 2);

    // Unate product {a ∪ b : a ∈ F, b ∈ G}: singletons × singletons gives the
    // pairs, plus {i} ∪ {i} = {i}.
    let prod = zop(&mgr, |dd| dd.zdd_unate_product(all_singletons.node(), all_singletons.node()))?;
    assert!(prod == union(&pairs, &all_singletons)?);

    // zdd_var(i) is the family of all subsets that contain i (2^(N-1) sets).
    let with0 = mgr.zdd_var(0)?;
    let with1 = mgr.zdd_var(1)?;
    assert_eq!(count(&with0), 1 << (N - 1));

    // Intersection and difference.
    let pairs_with0 = zop(&mgr, |dd| dd.zdd_intersect(pairs.node(), with0.node()))?;
    let pairs_without0 = zop(&mgr, |dd| dd.zdd_diff(pairs.node(), with0.node()))?;
    println!("pairs containing 0: {:?}", members(&pairs_with0));
    assert_eq!(members(&pairs_with0), vec![vec![0, 1], vec![0, 2], vec![0, 3], vec![0, 4], vec![0, 5]]);
    assert_eq!(count(&pairs_without0), count(&pairs) - count(&pairs_with0));
    assert!(union(&pairs_with0, &pairs_without0)? == pairs);

    // subset1(F, v): the members containing v, with v removed.
    let rest = zop(&mgr, |dd| dd.zdd_subset1(pairs.node(), 0))?;
    assert!(rest == zop(&mgr, |dd| dd.zdd_diff(all_singletons.node(), singletons[0].node()))?);

    // {0, 1} is the only pair containing both 0 and 1.
    let both = zop(&mgr, |dd| dd.zdd_intersect(pairs_with0.node(), with1.node()))?;
    println!("pairs containing 0 and 1: {:?}", members(&both));
    assert_eq!(members(&both), vec![vec![0, 1]]);

    // The empty family and {{}} behave as 0 and 1 of the algebra.
    assert!(union(&pairs, &empty_family)? == pairs);
    let with_empty = union(&pairs, &base)?;
    assert_eq!(count(&with_empty), count(&pairs) + 1);
    assert!(members(&with_empty).contains(&vec![]));
    Ok(())
}
