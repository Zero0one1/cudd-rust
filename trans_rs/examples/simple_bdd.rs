//! Simple BDD example demonstrating basic operations.

use cudd::DdManager;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Creating a new BDD manager...");
    let mut mgr = DdManager::new();

    println!("Creating variables x, y, z...");
    let x = mgr.bdd_new_var()?;
    let y = mgr.bdd_new_var()?;
    let z = mgr.bdd_new_var()?;

    println!("\nPerforming basic operations:");

    // AND
    let x_and_y = mgr.bdd_and(x, y)?;
    println!("  x AND y created");

    // OR
    let x_or_y = mgr.bdd_or(x, y)?;
    println!("  x OR y created");

    // NOT
    let not_x = mgr.bdd_not(x);
    println!("  NOT x created");

    // XOR
    let x_xor_y = mgr.bdd_xor(x, y)?;
    println!("  x XOR y created");

    // More complex: (x AND y) OR (NOT z)
    let not_z = mgr.bdd_not(z);
    let complex = mgr.bdd_or(x_and_y, not_z)?;
    println!("  (x AND y) OR (NOT z) created");

    // Check properties
    println!("\nChecking properties:");
    println!("  Is x a tautology? {}", mgr.bdd_is_tautology(x));
    println!("  Is ZERO unsatisfiable? {}", mgr.bdd_is_unsat(mgr.zero()));
    println!("  Is ONE a tautology? {}", mgr.bdd_is_tautology(mgr.one()));

    // Get a satisfying assignment
    if let Some(assignment) = mgr.bdd_get_one_assignment(complex) {
        println!("\nOne satisfying assignment for (x AND y) OR (NOT z):");
        for (i, &val) in assignment.iter().enumerate() {
            println!("  var{} = {}", i, val);
        }
    }

    // Statistics
    println!("\nManager statistics:");
    mgr.print_stats();

    Ok(())
}
