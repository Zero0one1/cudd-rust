//! Families of sets with ZDDs (zero-suppressed decision diagrams).
//!
//! A ZDD represents a family of subsets of a universe `{0, .., n-1}` (one
//! ZDD variable per element). Unlike BDDs, ZDDs stay small for sparse
//! families, which makes them the tool of choice for combinatorial sets.
//!
//! The object layer's `Zdd` has the set algebra (`union`, `intersect`,
//! `diff`, `change`, `subset1`, `unate_product`, and the operators `|`, `&`,
//! `-`), inclusion (`leq`, `<=`) and counting (`count_u64`). Enumerating the
//! members uses the C-style path generator through `mgr.manager()`.
//!
//! ```text
//! cargo run --example zdd_sets
//! ```

use cudd::obj::{Cudd, Zdd};

const N: i32 = 6; // universe {0, .., 5}

/// The members of a family, each as a sorted list of elements (C-style
/// `Cudd_zddFirstPath`/`Cudd_zddNextPath`).
fn members(z: &Zdd) -> Vec<Vec<i32>> {
    let dd = z.cudd().manager();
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

fn count(z: &Zdd) -> u64 {
    z.count_u64().expect("fewer than 2^64 sets")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A manager with N ZDD variables (and no BDD variables).
    let mgr = Cudd::with_vars(0, N as u32);
    let empty_family = mgr.zdd_zero(); // {}
    let base = mgr.zdd_empty_set_family(); // {{}}: the family holding only the empty set

    // {{i}}: toggle element i in every member of {{}}.
    let singletons: Vec<Zdd> = (0..N).map(|i| base.change(i)).collect::<Result<_, _>>()?;
    let all_singletons = singletons.iter().fold(empty_family.clone(), |acc, s| acc | s);

    // All 2-element subsets: {{i, j} : i < j}.
    let mut pairs = empty_family.clone();
    for i in 0..N {
        for j in i + 1..N {
            pairs |= singletons[i as usize].change(j)?;
        }
    }
    println!("pairs: {} sets, ZDD of {} nodes", count(&pairs), pairs.node_count());
    assert_eq!(count(&all_singletons), N as u64);
    assert_eq!(count(&pairs), (N * (N - 1) / 2) as u64);

    // Unate product {a ∪ b : a ∈ F, b ∈ G}: singletons × singletons gives the
    // pairs, plus {i} ∪ {i} = {i}.
    let prod = all_singletons.unate_product(&all_singletons)?;
    assert!(prod == &pairs | &all_singletons);

    // zdd_var(i) is the family of all subsets that contain i (2^(N-1) sets).
    let with0 = mgr.zdd_var(0)?;
    let with1 = mgr.zdd_var(1)?;
    assert_eq!(count(&with0), 1 << (N - 1));

    // Intersection and difference.
    let pairs_with0 = pairs.intersect(&with0)?;
    let pairs_without0 = &pairs - &with0;
    println!("pairs containing 0: {:?}", members(&pairs_with0));
    assert_eq!(members(&pairs_with0), vec![vec![0, 1], vec![0, 2], vec![0, 3], vec![0, 4], vec![0, 5]]);
    assert_eq!(count(&pairs_without0), count(&pairs) - count(&pairs_with0));
    assert!(&pairs_with0 | &pairs_without0 == pairs);
    assert!(pairs_with0.leq(&pairs) && !pairs.leq(&pairs_with0)); // inclusion, also `<=`

    // subset1(F, v): the members containing v, with v removed.
    let rest = pairs.subset1(0)?;
    assert!(rest == &all_singletons - &singletons[0]);

    // {0, 1} is the only pair containing both 0 and 1.
    let both = pairs_with0.intersect(&with1)?;
    println!("pairs containing 0 and 1: {:?}", members(&both));
    assert_eq!(members(&both), vec![vec![0, 1]]);

    // The empty family and {{}} behave as 0 and 1 of the algebra.
    assert!(&pairs | &empty_family == pairs);
    let with_empty = &pairs | &base;
    assert_eq!(count(&with_empty), count(&pairs) + 1);
    assert!(members(&with_empty).contains(&vec![]));

    // Large families: all subsets of 40 elements, counted exactly.
    let big = Cudd::with_vars(0, 40);
    assert_eq!(big.zdd_one(0)?.count_u64(), Some(1 << 40));
    Ok(())
}
