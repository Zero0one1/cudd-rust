//! Simple ZDD (Zero-suppressed Decision Diagram) example.
//!
//! This example demonstrates basic ZDD operations for representing sparse sets.
//!
//! Run with: cargo run --example simple_zdd

use cudd::DdManager;

fn main() {
    println!("=== ZDD Example ===\n");

    let mut mgr = DdManager::new();

    // Get the empty set and base set
    let empty = mgr.zdd_empty();
    let base = mgr.zdd_base();

    println!("1. Basic ZDD constants:");
    println!("   Empty set (∅): count = {}", mgr.zdd_count(empty).unwrap());
    println!("   Base set ({{∅}}): count = {}", mgr.zdd_count(base).unwrap());
    println!();

    // Create ZDD variables representing singleton sets
    println!("2. Creating ZDD variables (singleton sets):");
    let x0 = mgr.zdd_ith_var(0).unwrap();
    let x1 = mgr.zdd_ith_var(1).unwrap();
    let x2 = mgr.zdd_ith_var(2).unwrap();

    println!("   x0 represents {{{{0}}}} - count = {}", mgr.zdd_count(x0).unwrap());
    println!("   x1 represents {{{{1}}}} - count = {}", mgr.zdd_count(x1).unwrap());
    println!("   x2 represents {{{{2}}}} - count = {}", mgr.zdd_count(x2).unwrap());
    println!();

    // Union: combine two sets
    println!("3. Union operation:");
    let s1 = mgr.zdd_union(x0, x1).unwrap();
    println!("   {{{{0}}}} ∪ {{{{1}}}} = {{{{0}}, {{1}}}}, count = {}", mgr.zdd_count(s1).unwrap());
    println!("   DAG size: {} nodes", mgr.zdd_dag_size(s1));
    println!();

    // Three-way union
    let s2 = mgr.zdd_union(s1, x2).unwrap();
    println!("   {{{{0}}, {{1}}}} ∪ {{{{2}}}} = {{{{0}}, {{1}}, {{2}}}}, count = {}", mgr.zdd_count(s2).unwrap());
    println!();

    // Intersection: find common elements
    println!("4. Intersection operation:");
    let inter1 = mgr.zdd_intersect(x0, x1).unwrap();
    println!("   {{{{0}}}} ∩ {{{{1}}}} = ∅ (empty), count = {}", mgr.zdd_count(inter1).unwrap());

    let inter2 = mgr.zdd_intersect(s2, s1).unwrap();
    println!("   {{{{0}}, {{1}}, {{2}}}} ∩ {{{{0}}, {{1}}}} = {{{{0}}, {{1}}}}, count = {}", mgr.zdd_count(inter2).unwrap());
    println!();

    // Difference: remove elements
    println!("5. Difference operation:");
    let diff = mgr.zdd_diff(s2, x1).unwrap();
    println!("   {{{{0}}, {{1}}, {{2}}}} \\ {{{{1}}}} = {{{{0}}, {{2}}}}, count = {}", mgr.zdd_count(diff).unwrap());
    println!();

    // Subset operations
    println!("6. Subset operations:");
    println!("   Subset1 (sets containing variable 0):");
    let sub1 = mgr.zdd_subset1(s2, 0).unwrap();
    println!("      Sets in {{{{0}}, {{1}}, {{2}}}} containing 0: count = {}", mgr.zdd_count(sub1).unwrap());

    println!("   Subset0 (sets not containing variable 0):");
    let sub0 = mgr.zdd_subset0(s2, 0).unwrap();
    println!("      Sets in {{{{0}}, {{1}}, {{2}}}} not containing 0: count = {}", mgr.zdd_count(sub0).unwrap());
    println!();

    // Change operation
    println!("7. Change operation (toggle variable):");
    let changed = mgr.zdd_change(x0, 0).unwrap();
    println!("   Toggle var 0 in {{{{0}}}}: {{}} (empty element), count = {}", mgr.zdd_count(changed).unwrap());

    let changed2 = mgr.zdd_change(base, 1).unwrap();
    println!("   Toggle var 1 in {{{{}}}} (base): {{{{1}}}}, count = {}", mgr.zdd_count(changed2).unwrap());
    println!();

    // ITE operation
    println!("8. ITE (If-Then-Else) operation:");
    let cond = x0;
    let then_part = x1;
    let else_part = x2;
    let ite_result = mgr.zdd_ite(cond, then_part, else_part).unwrap();
    println!("   ITE(x0, x1, x2): count = {}", mgr.zdd_count(ite_result).unwrap());
    println!();

    // Demonstrate ZDD efficiency with sparse sets
    println!("9. ZDD efficiency for sparse sets:");
    let mut sparse_set = base;
    for i in [0, 5, 10, 15, 20] {
        let var = mgr.zdd_ith_var(i).unwrap();
        sparse_set = mgr.zdd_union(sparse_set, var).unwrap();
    }
    println!("   Created sparse set with variables {{0, 5, 10, 15, 20}}");
    println!("   Set count: {}", mgr.zdd_count(sparse_set).unwrap());
    println!("   DAG size: {} nodes (compact representation!)", mgr.zdd_dag_size(sparse_set));
    println!();

    // Statistics
    println!("10. Manager statistics:");
    let stats = mgr.stats();
    println!("   Nodes allocated: {}", stats.nodes_allocated);
    println!("   Cache hits: {}", stats.cache_hits);
    println!("   Cache misses: {}", stats.cache_misses);
    println!("   Cache hit rate: {:.2}%", mgr.cache_hit_rate() * 100.0);
    println!();

    println!("=== ZDD Example Complete ===");
}
