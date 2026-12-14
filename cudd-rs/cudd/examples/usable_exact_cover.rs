//! Exact covers with ZDDs: domino tilings of a board, and k-subsets.
//!
//! Given a universe of elements and a list of candidate sets, an exact
//! cover is a selection of candidates such that every element is in exactly
//! one selected set. With one ZDD variable per candidate, the solutions are
//! a family of sets of candidates:
//!
//! * for each element `e`, the constraint "exactly one of the candidates
//!   containing `e`" is the family `{{c} : e ∈ c}` (built with `change`),
//!   unate-multiplied by the power set of the other candidates (any choice);
//! * the exact covers are the intersection of these families.
//!
//! The members are enumerated with the C-style path generator
//! (`Cudd_zddFirstPath`), through `Cudd::manager()`.
//!
//! ```text
//! cargo run --example usable_exact_cover
//! cargo run --release --example usable_exact_cover -- 8   # 8x8 board
//! ```

use cudd::obj::{Cudd, CuddError, Zdd};

/// The members of `z`, each as the sorted list of its variable indices.
fn members(z: &Zdd) -> Vec<Vec<usize>> {
    let dd = z.cudd().manager();
    let mut out = Vec::new();
    let mut gen = dd.zdd_first_path(z.node()).expect("a valid ZDD");
    // is_gen_empty() is C's Cudd_IsGenEmpty: nonzero once the paths are exhausted.
    while gen.is_gen_empty() == 0 {
        // One entry per ZDD variable: 1 = in the set; 0 or 2 = not in it.
        out.push(gen.cube().iter().enumerate().filter(|&(_, &l)| l == 1).map(|(i, _)| i).collect());
        dd.zdd_next_path(&mut gen);
    }
    out
}

/// The family of all subsets of `vars`.
fn power_set(mgr: &Cudd, vars: &[usize]) -> Result<Zdd, CuddError> {
    let empty_set = mgr.zdd_empty_set_family(); // {{}}
    let mut p = empty_set.clone();
    for &v in vars {
        // {{}, {v}}
        let choice = &empty_set | &empty_set.change(v as i32)?;
        p = p.unate_product(&choice)?;
    }
    Ok(p)
}

/// The exact covers of `0..nelems` by `sets`, as a family of sets of
/// candidate indices. The manager has one ZDD variable per candidate.
fn exact_covers(mgr: &Cudd, nelems: usize, sets: &[Vec<usize>]) -> Result<Zdd, CuddError> {
    let empty_set = mgr.zdd_empty_set_family();
    let mut covers = mgr.zdd_one(0)?; // every selection of candidates
    for e in 0..nelems {
        let (with_e, without_e): (Vec<usize>, Vec<usize>) = (0..sets.len()).partition(|&c| sets[c].contains(&e));
        let mut exactly_one = mgr.zdd_zero();
        for &c in &with_e {
            exactly_one |= empty_set.change(c as i32)?;
        }
        covers = covers.intersect(&exactly_one.unate_product(&power_set(mgr, &without_e)?)?)?;
    }
    Ok(covers)
}

/// The dominoes of a `w x h` board; cell `(r, c)` is element `r * w + c`.
fn dominoes(w: usize, h: usize) -> Vec<Vec<usize>> {
    let mut sets = Vec::new();
    for r in 0..h {
        for c in 0..w {
            if c + 1 < w {
                sets.push(vec![r * w + c, r * w + c + 1]);
            }
            if r + 1 < h {
                sets.push(vec![r * w + c, (r + 1) * w + c]);
            }
        }
    }
    sets
}

/// The k-subsets of `0..n`: `by_size[j]` holds the j-subsets of the
/// elements seen so far.
fn k_subsets(mgr: &Cudd, n: usize, k: usize) -> Result<Zdd, CuddError> {
    let mut by_size = vec![mgr.zdd_zero(); k + 1];
    by_size[0] = mgr.zdd_empty_set_family();
    for v in 0..n {
        for j in (1..=k).rev() {
            let grown = by_size[j - 1].change(v as i32)?;
            by_size[j] |= grown;
        }
    }
    Ok(by_size.swap_remove(k))
}

fn main() -> Result<(), CuddError> {
    // Knuth's example from "Dancing links" (elements 1..7 renumbered 0..6).
    let knuth = vec![vec![2, 4, 5], vec![0, 3, 6], vec![1, 2, 5], vec![0, 3], vec![1, 6], vec![3, 4, 6]];
    let mgr = Cudd::with_vars(0, knuth.len() as u32);
    let covers = exact_covers(&mgr, 7, &knuth)?;
    println!("Knuth's example: exact covers {:?}", members(&covers));
    assert_eq!(members(&covers), vec![vec![0, 3, 4]]);

    // Domino tilings of a side x side board (36 for 4x4, 6728 for 6x6, 12988816 for 8x8).
    let side: usize = std::env::args().nth(1).map_or(6, |a| a.parse().expect("board side"));
    let sets = dominoes(side, side);
    let mgr = Cudd::with_vars(0, sets.len() as u32);
    let tilings = exact_covers(&mgr, side * side, &sets)?;
    let n = tilings.count_u64().expect("fewer than 2^64 tilings");
    println!("{side}x{side} board: {n} domino tilings, ZDD of {} nodes; the first three:", tilings.node_count());
    for t in members(&tilings).iter().take(3) {
        let cells: Vec<&Vec<usize>> = t.iter().map(|&c| &sets[c]).collect();
        println!("  {cells:?}");
    }
    let expected = [(2, 2), (4, 36), (6, 6728), (8, 12988816)];
    if let Some(&(_, e)) = expected.iter().find(|&&(s, _)| s == side) {
        assert_eq!(n, e);
    }

    // The 5-subsets of a 20-element set: C(20, 5) = 15504 sets in a small ZDD.
    let mgr = Cudd::with_vars(0, 20);
    let five = k_subsets(&mgr, 20, 5)?;
    println!("5-subsets of 20 elements: {:?} sets, {} nodes", five.count_u64(), five.node_count());
    assert_eq!(five.count_u64(), Some(15504));
    assert!(members(&five).iter().all(|s| s.len() == 5));
    Ok(())
}
