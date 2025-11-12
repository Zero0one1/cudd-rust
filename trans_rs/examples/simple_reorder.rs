//! Example demonstrating variable reordering.
//!
//! This example shows how variable order affects BDD size and how
//! reordering can optimize the representation.

use cudd::cudd::manager::DdManager;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Variable Reordering Example ===\n");

    // Create a manager
    let mut mgr = DdManager::new();

    // Create variables for a 4-bit adder circuit
    // We'll use 8 variables: 4 for first operand, 4 for second
    println!("Creating 8 variables...");
    let vars: Vec<_> = (0..8)
        .map(|_| mgr.bdd_new_var().unwrap())
        .collect();

    // Build BDD for a simple arithmetic function
    // f = (a0 XOR b0) AND (a1 XOR b1) AND (a2 XOR b2) AND (a3 XOR b3)
    // This is true when corresponding bits differ
    println!("Building BDD for arithmetic function...\n");

    let xor0 = mgr.bdd_xor(vars[0], vars[4])?;
    let xor1 = mgr.bdd_xor(vars[1], vars[5])?;
    let xor2 = mgr.bdd_xor(vars[2], vars[6])?;
    let xor3 = mgr.bdd_xor(vars[3], vars[7])?;

    let t1 = mgr.bdd_and(xor0, xor1)?;
    let t2 = mgr.bdd_and(xor2, xor3)?;
    let f = mgr.bdd_and(t1, t2)?;

    // Keep the BDD alive
    mgr.ref_node(f);

    // Display initial state
    let initial_size = mgr.bdd_size();
    let initial_order = mgr.get_variable_order();
    println!("Initial state:");
    println!("  BDD size: {} nodes", initial_size);
    println!("  Variable order: {:?}", initial_order);
    println!();

    // Try a bad variable order (interleaved: a0, b0, a1, b1, ...)
    println!("Setting interleaved variable order...");
    let bad_order = vec![0, 4, 1, 5, 2, 6, 3, 7];
    mgr.set_variable_order(bad_order)?;
    let bad_size = mgr.bdd_size();
    let bad_order = mgr.get_variable_order();
    println!("  BDD size: {} nodes", bad_size);
    println!("  Variable order: {:?}", bad_order);
    println!();

    // Try a good variable order (grouped: a0, a1, a2, a3, b0, b1, b2, b3)
    println!("Setting grouped variable order...");
    let good_order = vec![0, 1, 2, 3, 4, 5, 6, 7];
    mgr.set_variable_order(good_order)?;
    let good_size = mgr.bdd_size();
    let good_order_vec = mgr.get_variable_order();
    println!("  BDD size: {} nodes", good_size);
    println!("  Variable order: {:?}", good_order_vec);
    println!();

    // Apply automatic sifting to find the best order
    println!("Applying sifting reordering...");
    let sifted_size = mgr.reorder_sift()?;
    let sifted_order = mgr.get_variable_order();
    println!("  BDD size: {} nodes", sifted_size);
    println!("  Variable order: {:?}", sifted_order);
    println!();

    // Summary
    println!("Summary:");
    println!("  Initial size: {} nodes", initial_size);
    println!("  Interleaved order size: {} nodes ({:+} from initial)",
             bad_size, bad_size as i32 - initial_size as i32);
    println!("  Grouped order size: {} nodes ({:+} from initial)",
             good_size, good_size as i32 - initial_size as i32);
    println!("  After sifting: {} nodes ({:+} from initial)",
             sifted_size, sifted_size as i32 - initial_size as i32);

    // Additional demonstration: swap individual variables
    println!("\n=== Manual Variable Swapping ===\n");

    // Reset to initial order
    mgr.set_variable_order(vec![0, 1, 2, 3, 4, 5, 6, 7])?;
    println!("Reset to initial order: {:?}", mgr.get_variable_order());
    println!("Size: {} nodes", mgr.bdd_size());

    // Swap adjacent variables
    println!("\nSwapping variables at levels 0 and 1...");
    mgr.swap_adjacent_variables(0)?;
    println!("New order: {:?}", mgr.get_variable_order());
    println!("Size: {} nodes", mgr.bdd_size());

    println!("\nSwapping variables at levels 2 and 3...");
    mgr.swap_adjacent_variables(2)?;
    println!("New order: {:?}", mgr.get_variable_order());
    println!("Size: {} nodes", mgr.bdd_size());

    // Demonstrate sifting a single variable
    println!("\n=== Sifting a Single Variable ===\n");

    // Reset to initial order
    mgr.set_variable_order(vec![0, 1, 2, 3, 4, 5, 6, 7])?;
    println!("Reset to initial order: {:?}", mgr.get_variable_order());

    println!("\nSifting variable 4 (index 4) to find its best position...");
    let best_size = mgr.sift_variable(4)?;
    println!("Best size found: {} nodes", best_size);
    println!("New order: {:?}", mgr.get_variable_order());

    println!("\n=== Reordering Complete ===");

    Ok(())
}
