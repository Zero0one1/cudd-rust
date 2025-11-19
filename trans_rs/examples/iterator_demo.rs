//! Comprehensive demonstration of the Iterator API.
//!
//! This example demonstrates all three types of iterators:
//! 1. Cube iteration - enumerate satisfying assignments
//! 2. Prime iteration - enumerate prime implicants
//! 3. Node iteration - traverse BDD structure
//!
//! Run with: cargo run --example iterator_demo

use cudd::cudd::manager::DdManager;
use cudd::error::Result;

fn main() -> Result<()> {
    println!("=== CUDD Rust Iterator API Demo ===\n");

    let mut mgr = DdManager::new();

    // Create some variables
    let x = mgr.bdd_new_var()?;
    let y = mgr.bdd_new_var()?;
    let z = mgr.bdd_new_var()?;

    // ==================================================================
    // Example 1: Cube Iteration
    // ==================================================================
    println!("=== Example 1: Cube Iteration ===");
    println!("Function: (x AND y) OR z\n");

    let xy = mgr.bdd_and(x, y)?;
    let f = mgr.bdd_or(xy, z)?;

    println!("Satisfying assignments (cubes):");
    for (i, cube) in mgr.cube_iterator(f)?.enumerate() {
        print!("  Cube #{}: ", i + 1);
        print_cube(&cube);
    }
    println!();

    // ==================================================================
    // Example 2: Prime Iteration
    // ==================================================================
    println!("=== Example 2: Prime Iteration ===");
    println!("Function: x OR y\n");

    let f = mgr.bdd_or(x, y)?;

    println!("Prime implicants (minimal covers):");
    for (i, prime) in mgr.prime_iterator(f, f)?.enumerate() {
        print!("  Prime #{}: ", i + 1);
        print_cube(&prime);
    }
    println!();

    // ==================================================================
    // Example 3: Prime Iteration with Don't Cares
    // ==================================================================
    println!("=== Example 3: Prime Iteration with Don't Cares ===");
    println!("Lower bound: x AND y");
    println!("Upper bound: x OR y\n");

    let lower = mgr.bdd_and(x, y)?;
    let upper = mgr.bdd_or(x, y)?;

    println!("Prime implicants:");
    for (i, prime) in mgr.prime_iterator(lower, upper)?.enumerate() {
        print!("  Prime #{}: ", i + 1);
        print_cube(&prime);
    }
    println!();

    // ==================================================================
    // Example 4: Node Iteration
    // ==================================================================
    println!("=== Example 4: Node Iteration ===");
    println!("Function: (x AND y) OR z\n");

    let xy = mgr.bdd_and(x, y)?;
    let f = mgr.bdd_or(xy, z)?;

    println!("BDD structure (node traversal):");
    let node_count = mgr.node_iterator(f)?.count();
    println!("Total nodes in BDD: {}\n", node_count);

    // ==================================================================
    // Example 5: Iterator Combinators
    // ==================================================================
    println!("=== Example 5: Iterator Combinators ===");
    println!("Function: x OR y OR z\n");

    let yz = mgr.bdd_or(y, z)?;
    let f = mgr.bdd_or(x, yz)?;

    // Take only first 3 cubes
    println!("First 3 cubes:");
    for (i, cube) in mgr.cube_iterator(f)?.take(3).enumerate() {
        print!("  Cube #{}: ", i + 1);
        print_cube(&cube);
    }

    // Count total cubes
    let total_cubes = mgr.cube_iterator(f)?.count();
    println!("Total cubes: {}\n", total_cubes);

    // Filter cubes where x=1
    println!("Cubes where x=1:");
    for (i, cube) in mgr
        .cube_iterator(f)?
        .filter(|c| c[0] == 1)
        .enumerate()
    {
        print!("  Cube #{}: ", i + 1);
        print_cube(&cube);
    }
    println!();

    // ==================================================================
    // Example 6: Comparing Cube vs Prime Iteration
    // ==================================================================
    println!("=== Example 6: Cubes vs Primes ===");
    println!("Function: x OR y\n");

    let f = mgr.bdd_or(x, y)?;

    let cube_count = mgr.cube_iterator(f)?.count();
    let prime_count = mgr.prime_iterator(f, f)?.count();

    println!("Number of cubes:  {} (may have don't-cares)", cube_count);
    println!("Number of primes: {} (minimal cover)\n", prime_count);

    println!("Cubes:");
    for (i, cube) in mgr.cube_iterator(f)?.enumerate() {
        print!("  #{}: ", i + 1);
        print_cube(&cube);
    }

    println!("\nPrimes:");
    for (i, prime) in mgr.prime_iterator(f, f)?.enumerate() {
        print!("  #{}: ", i + 1);
        print_cube(&prime);
    }
    println!();

    // ==================================================================
    // Example 7: Using Iterators for Analysis
    // ==================================================================
    println!("=== Example 7: Using Iterators for Analysis ===");
    println!("Function: (x XOR y) AND z\n");

    let xy_xor = mgr.bdd_xor(x, y)?;
    let f = mgr.bdd_and(xy_xor, z)?;

    // Count solutions
    let solutions = mgr.cube_iterator(f)?.count();
    println!("Number of solutions: {}", solutions);

    // Count nodes
    let nodes = mgr.node_iterator(f)?.count();
    println!("BDD size (nodes): {}", nodes);

    // Find minimal prime cover size
    let primes = mgr.prime_iterator(f, f)?.count();
    println!("Prime cover size: {}", primes);

    println!("\n=== Demo Complete ===");

    Ok(())
}

/// Print a cube in a readable format.
fn print_cube(cube: &[u8]) {
    print!("[");
    for (i, &val) in cube.iter().enumerate() {
        if i > 0 {
            print!(", ");
        }
        match val {
            0 => print!("0"),
            1 => print!("1"),
            _ => print!("-"), // Don't care
        }
    }
    print!("]");

    // Show variable interpretation
    print!(" = ");
    let var_names = ["x", "y", "z"];
    let mut parts = vec![];
    for (i, &val) in cube.iter().enumerate().take(3) {
        if val != 2 {
            let var = var_names.get(i).unwrap_or(&"?");
            parts.push(format!("{}={}", var, val));
        }
    }
    if parts.is_empty() {
        print!("(tautology)");
    } else {
        print!("{}", parts.join(" ∧ "));
    }
    println!();
}
