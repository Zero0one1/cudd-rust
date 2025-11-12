//! Simple ADD (Algebraic Decision Diagram) example.
//!
//! This example demonstrates the basic usage of ADDs for representing
//! functions with numeric values.

use cudd::DdManager;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== CUDD ADD Example ===\n");

    // Create a new manager
    let mut mgr = DdManager::new();

    // Example 1: Simple constants
    println!("Example 1: Creating constant ADDs");
    let pi = mgr.add_const(3.14159)?;
    let e = mgr.add_const(2.71828)?;
    println!("  Created constants: π = 3.14159, e = 2.71828");
    println!("  π is constant: {}", mgr.is_constant(pi));
    println!("  π value: {}\n", mgr.get_const_value(pi));

    // Example 2: ADD variables
    println!("Example 2: Creating ADD variables");
    let x = mgr.add_ith_var(0)?;
    let y = mgr.add_ith_var(1)?;
    println!("  Created variables x₀ and x₁");
    println!("  x is constant: {}\n", mgr.is_constant(x));

    // Example 3: Arithmetic operations
    println!("Example 3: Arithmetic operations on constants");
    let sum = mgr.add_plus(pi, e)?;
    let product = mgr.add_times(pi, e)?;
    println!("  π + e = {}", mgr.get_const_value(sum));
    println!("  π × e = {}\n", mgr.get_const_value(product));

    // Example 4: IF-THEN-ELSE
    println!("Example 4: IF-THEN-ELSE operation");
    let high_value = mgr.add_const(100.0)?;
    let low_value = mgr.add_const(50.0)?;

    // If x then 100.0 else 50.0
    let decision = mgr.add_ite(x, high_value, low_value)?;
    println!("  Created: if x then 100.0 else 50.0");
    println!("  Result is constant: {}", mgr.is_constant(decision));
    println!("  Max value: {}", mgr.add_find_max(decision));
    println!("  Min value: {}\n", mgr.add_find_min(decision));

    // Example 5: Complex arithmetic with variables
    println!("Example 5: Arithmetic with decision diagrams");
    let two = mgr.add_const(2.0)?;

    // decision * 2: if x then 200.0 else 100.0
    let doubled = mgr.add_times(decision, two)?;
    println!("  (if x then 100 else 50) × 2");
    println!("  Max value: {}", mgr.add_find_max(doubled));
    println!("  Min value: {}\n", mgr.add_find_min(doubled));

    // Example 6: Thresholding
    println!("Example 6: Threshold operation");

    // Create ADD: if x then 100 else 50
    let values = mgr.add_ite(x, high_value, low_value)?;

    // Threshold at 75: returns 1 where value >= 75, 0 otherwise
    // Result: if x then 1 else 0
    let thresholded = mgr.add_threshold(values, 75.0)?;
    println!("  Threshold (if x then 100 else 50) at 75.0");
    println!("  Result is Boolean: {}\n", mgr.add_is_boolean(thresholded));

    // Example 7: Multi-variable ADDs
    println!("Example 7: Multi-variable decision diagram");
    let val_00 = mgr.add_const(10.0)?;
    let val_01 = mgr.add_const(20.0)?;
    let val_10 = mgr.add_const(30.0)?;
    let val_11 = mgr.add_const(40.0)?;

    // Build: if y then (if x then 40 else 30) else (if x then 20 else 10)
    let when_y_true = mgr.add_ite(x, val_11, val_10)?;
    let when_y_false = mgr.add_ite(x, val_01, val_00)?;
    let two_var_add = mgr.add_ite(y, when_y_true, when_y_false)?;

    println!("  Created 2-variable ADD:");
    println!("    if y=1 then (if x=1 then 40 else 30)");
    println!("           else (if x=1 then 20 else 10)");
    println!("  Max value: {}", mgr.add_find_max(two_var_add));
    println!("  Min value: {}\n", mgr.add_find_min(two_var_add));

    // Example 8: Minimum and Maximum operations
    println!("Example 8: Min/Max operations");
    let a = mgr.add_const(15.0)?;
    let b = mgr.add_const(25.0)?;
    let min_ab = mgr.add_minimum(a, b)?;
    let max_ab = mgr.add_maximum(a, b)?;
    println!("  min(15, 25) = {}", mgr.get_const_value(min_ab));
    println!("  max(15, 25) = {}\n", mgr.get_const_value(max_ab));

    // Example 9: Conversion between BDD and ADD
    println!("Example 9: BDD/ADD conversion");
    let bdd_var = mgr.bdd_new_var()?;
    let add_from_bdd = mgr.bdd_to_add(bdd_var)?;
    println!("  Converted BDD to ADD");
    println!("  Result is Boolean: {}\n", mgr.add_is_boolean(add_from_bdd));

    // Print statistics
    println!("=== Manager Statistics ===");
    println!("  Total nodes allocated: {}", mgr.stats().nodes_allocated);
    println!("  Live nodes: {}", mgr.node_count());
    println!("  Cache hit rate: {:.2}%", mgr.cache_hit_rate() * 100.0);

    Ok(())
}
