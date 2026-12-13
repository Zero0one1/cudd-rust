//! Variable reordering: how much the variable order matters, and sifting.
//!
//! The function `f = x0 y0 | x1 y1 | ... | x(n-1) y(n-1)` has a BDD of
//! `2^(n+1) - 1` nodes in the order `x0 .. x(n-1) y0 .. y(n-1)`, but only
//! `2n + 1` nodes when each `x_i` sits next to its `y_i`. This example builds `f`
//! in the bad order, calls `reduce_heap(CUDD_REORDER_SIFT)` (Rudell's
//! sifting), prints the sizes and the new order, and then restores the bad
//! order with `shuffle_heap`.
//!
//! Reordering never changes the functions: every `Bdd` handle stays valid
//! and keeps its meaning; only the shape of the shared graph changes.
//!
//! ```text
//! cargo run --example reorder_sift            # n = 10
//! cargo run --example reorder_sift -- 12
//! ```

use cudd::obj::{Bdd, Cudd};
use cudd::CUDD_REORDER_SIFT;

fn order(mgr: &Cudd, names: &[String]) -> String {
    (0..mgr.read_size()).map(|level| names[mgr.read_inv_perm(level) as usize].as_str()).collect::<Vec<_>>().join(" ")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let n: usize = std::env::args().nth(1).map(|s| s.parse()).transpose()?.unwrap_or(10);
    let mgr = Cudd::new();
    // Variables 0..n are x0..x(n-1), variables n..2n are y0..y(n-1).
    let x: Vec<Bdd> = (0..n).map(|_| mgr.bdd_new_var()).collect::<Result<_, _>>()?;
    let y: Vec<Bdd> = (0..n).map(|_| mgr.bdd_new_var()).collect::<Result<_, _>>()?;
    let names: Vec<String> = (0..n).map(|i| format!("x{}", i)).chain((0..n).map(|i| format!("y{}", i))).collect();

    let f = x.iter().zip(&y).fold(mgr.bdd_zero(), |acc, (xi, yi)| acc | (xi & yi));
    let minterms = f.count_minterm(2 * n as i32)?;
    let before = f.node_count();
    println!("order before: {}", order(&mgr, &names));
    println!("f has {} nodes ({} live nodes in the manager)", before, mgr.read_node_count());

    // Sift: each variable is moved through all positions and left at the best one.
    mgr.reduce_heap(CUDD_REORDER_SIFT, 0)?;
    let after = f.node_count();
    println!("order after sifting: {}", order(&mgr, &names));
    println!("f has {} nodes after sifting ({} reordering(s))", after, mgr.read_reorderings());

    // With complement edges there is a single constant node.
    assert_eq!(before, (1 << (n + 1)) - 1, "x-before-y order: 2^(n+1) - 2 internal nodes + 1 constant");
    assert_eq!(after, 2 * n as i32 + 1, "pairs adjacent: 2n internal nodes + 1 constant");
    // Same function as before (and same handle as a fresh build in the new order).
    assert_eq!(f.count_minterm(2 * n as i32)?, minterms);
    let g = x.iter().zip(&y).rev().fold(mgr.bdd_zero(), |acc, (xi, yi)| acc | (xi & yi));
    assert!(f == g);
    // Every x_i ends up next to its y_i.
    for i in 0..n {
        let (lx, ly) = (mgr.read_perm(i as i32), mgr.read_perm((n + i) as i32));
        assert_eq!((lx - ly).abs(), 1, "x{} and y{} should be adjacent", i, i);
    }

    // shuffle_heap takes the variable index for every level: back to x.., y...
    let identity: Vec<i32> = (0..2 * n as i32).collect();
    mgr.shuffle_heap(&identity)?;
    println!("order after shuffle_heap: {}", order(&mgr, &names));
    println!("f has {} nodes again", f.node_count());
    assert_eq!(f.node_count(), before);
    assert!(f == g);
    Ok(())
}
