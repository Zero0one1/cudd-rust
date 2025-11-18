//! Demonstration of BDD analysis utilities.
//!
//! This example shows how to use the new analysis functions in v0.3.0 Phase 1:
//! - `bdd_support_indices`: Get variable indices in the support
//! - `bdd_shortest_path`: Find a shortest satisfying assignment
//! - `bdd_min_hamming_dist`: Compute minimum Hamming distance between BDDs

use cudd::cudd::manager::DdManager;

fn main() {
    println!("BDD Analysis Utilities Demo\n");
    println!("============================\n");

    // Create manager
    let mut mgr = DdManager::new();

    // Create variables for a simple circuit
    let a = mgr.bdd_new_var().unwrap();
    let b = mgr.bdd_new_var().unwrap();
    let c = mgr.bdd_new_var().unwrap();
    let d = mgr.bdd_new_var().unwrap();

    println!("Created 4 variables: a (x0), b (x1), c (x2), d (x3)\n");

    // Example 1: Support Analysis
    println!("Example 1: Support Analysis");
    println!("---------------------------");

    // Create f = (a AND b) OR c
    let ab = mgr.bdd_and(a, b).unwrap();
    let f = mgr.bdd_or(ab, c).unwrap();

    println!("Function f = (a AND b) OR c");

    // Get support using traditional method (returns NodeRefs)
    let support_nodes = mgr.bdd_support(f);
    println!("Support (nodes): {} variables", support_nodes.len());

    // Get support using new efficient method (returns indices)
    let support_indices = mgr.bdd_support_indices(f);
    println!("Support (indices): {:?}", support_indices);
    println!("  -> f depends on variables: a({}), b({}), c({})",
             support_indices[0], support_indices[1], support_indices[2]);
    println!();

    // Example 2: Shortest Path (Compact SAT Witness)
    println!("Example 2: Shortest Path (Minimal Satisfying Assignment)");
    println!("--------------------------------------------------------");

    // Create g = a OR b OR c OR d
    let ab_or = mgr.bdd_or(a, b).unwrap();
    let abc_or = mgr.bdd_or(ab_or, c).unwrap();
    let g = mgr.bdd_or(abc_or, d).unwrap();

    println!("Function g = a OR b OR c OR d");
    println!("BDD size: {} nodes", mgr.bdd_dag_size(g));

    // Find shortest satisfying assignment
    let shortest = mgr.bdd_shortest_path(g).unwrap();
    let shortest_support = mgr.bdd_support_indices(shortest);

    println!("Shortest satisfying assignment:");
    println!("  -> Sets {} variable(s) to satisfy g", shortest_support.len());
    println!("  -> Variable indices: {:?}", shortest_support);
    println!("  -> This is a minimal witness (compact certificate)");
    println!();

    // Example 3: Hamming Distance (Equivalence Checking)
    println!("Example 3: Minimum Hamming Distance");
    println!("------------------------------------");

    // Create two similar functions
    let h1 = mgr.bdd_and(a, b).unwrap();
    let h2 = mgr.bdd_and(a, c).unwrap();

    println!("Function h1 = a AND b");
    println!("Function h2 = a AND c");

    // Compute Hamming distance
    let dist = mgr.bdd_min_hamming_dist(h1, h2, 4).unwrap();
    println!("Minimum Hamming distance: {}", dist);
    println!("  -> At least {} variable(s) must differ in their assignments", dist);
    println!();

    // Check distance between function and its complement
    let h1_not = mgr.bdd_not(h1);
    let dist_complement = mgr.bdd_min_hamming_dist(h1, h1_not, 4).unwrap();
    println!("Distance between h1 and NOT(h1): {}", dist_complement);
    println!("  -> Complementary functions always differ");
    println!();

    // Example 4: Practical Application - Circuit Analysis
    println!("Example 4: Practical Application - Finding Differences");
    println!("------------------------------------------------------");

    // Two implementations of a function
    let b_or_c = mgr.bdd_or(b, c).unwrap();
    let impl1 = mgr.bdd_and(a, b_or_c).unwrap();  // a AND (b OR c)

    let a_and_b = mgr.bdd_and(a, b).unwrap();
    let a_and_c = mgr.bdd_and(a, c).unwrap();
    let impl2 = mgr.bdd_or(a_and_b, a_and_c).unwrap();  // (a AND b) OR (a AND c)

    println!("Implementation 1: a AND (b OR c)");
    println!("Implementation 2: (a AND b) OR (a AND c)");

    // Check if they're equivalent
    let xor = mgr.bdd_xor(impl1, impl2).unwrap();
    let are_equivalent = xor == mgr.zero();

    if are_equivalent {
        println!("✓ Implementations are logically equivalent!");
        println!("  (Hamming distance = 0)");
    } else {
        let dist = mgr.bdd_min_hamming_dist(impl1, impl2, 4).unwrap();
        println!("✗ Implementations differ!");
        println!("  Minimum Hamming distance: {}", dist);

        // Find a shortest counterexample
        let diff_path = mgr.bdd_shortest_path(xor).unwrap();
        let diff_vars = mgr.bdd_support_indices(diff_path);
        println!("  Counterexample involves variables: {:?}", diff_vars);
    }
    println!();

    // Example 5: Performance Comparison
    println!("Example 5: Performance Advantage");
    println!("---------------------------------");

    // Create a large function
    let b_or_c_large = mgr.bdd_or(b, c).unwrap();
    let mut large_f = a;
    for _ in 0..10 {
        large_f = mgr.bdd_and(large_f, b_or_c_large).unwrap();
    }

    // Traditional support returns NodeRefs (need to extract indices manually)
    let support_nodes = mgr.bdd_support(large_f);
    println!("Traditional bdd_support: {} NodeRef objects", support_nodes.len());

    // New support_indices is more efficient
    let support_indices = mgr.bdd_support_indices(large_f);
    println!("New bdd_support_indices: {} indices directly", support_indices.len());
    println!("  -> More efficient: No need to extract indices from NodeRefs");
    println!("  -> More convenient: Direct Vec<usize> result");
    println!();

    println!("Analysis complete!");
    println!("\nKey Takeaways:");
    println!("1. bdd_support_indices - Fast variable dependency analysis");
    println!("2. bdd_shortest_path - Minimal SAT witnesses for debugging");
    println!("3. bdd_min_hamming_dist - Quantify BDD similarity for equivalence checking");
}
