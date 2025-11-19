//! Binary Serialization Example
//!
//! This example demonstrates how to use the DDDMP binary serialization format
//! to save and load BDDs and ADDs. Binary format is more compact and efficient
//! than text format, making it ideal for production use.
//!
//! Run with: `cargo run --example binary_serialization`

use cudd::{DdManager, dddmp};
use std::fs;

fn main() {
    println!("=== CUDD Rust: Binary Serialization Example ===\n");

    // Example 1: Basic BDD serialization
    example_basic_bdd_serialization();

    // Example 2: ADD serialization
    example_add_serialization();

    // Example 3: Format comparison (text vs binary)
    example_format_comparison();

    // Example 4: Large BDD serialization
    example_large_bdd();

    // Example 5: Round-trip verification
    example_round_trip();

    println!("\n=== All examples completed successfully! ===");
}

/// Example 1: Basic BDD serialization
fn example_basic_bdd_serialization() {
    println!("Example 1: Basic BDD Serialization");
    println!("-----------------------------------");

    // Create a simple BDD: (x AND y) OR z
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();
    let z = mgr.bdd_new_var().unwrap();

    let xy = mgr.bdd_and(x, y).unwrap();
    let f = mgr.bdd_or(xy, z).unwrap();

    println!("Created BDD: (x AND y) OR z");
    println!("Number of nodes: {}", mgr.bdd_dag_size(f));
    println!("Satisfying assignments: {}", mgr.bdd_count_minterm(f, 3));

    // Save to binary file
    let path = "/tmp/example_bdd.bin";
    dddmp::save_bdd_binary(&mgr, f, path).unwrap();
    println!("Saved BDD to: {}", path);

    // Check file size
    let file_size = fs::metadata(path).unwrap().len();
    println!("Binary file size: {} bytes", file_size);

    // Load from binary file
    let (mgr2, f2) = dddmp::load_bdd_binary(path).unwrap();
    println!("Loaded BDD from file");

    // Verify the loaded BDD
    assert_eq!(mgr.bdd_dag_size(f), mgr2.bdd_dag_size(f2));
    assert_eq!(mgr.bdd_count_minterm(f, 3), mgr2.bdd_count_minterm(f2, 3));
    println!("✓ Verification passed: BDD preserved correctly\n");

    // Cleanup
    fs::remove_file(path).ok();
}

/// Example 2: ADD serialization
fn example_add_serialization() {
    println!("Example 2: ADD Serialization");
    println!("----------------------------");

    // Create an ADD representing a simple function
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();

    // Convert to ADDs
    let ax = mgr.bdd_to_add(x).unwrap();
    let ay = mgr.bdd_to_add(y).unwrap();

    // Create arithmetic function: 2*x + 3*y
    let two = mgr.add_const(2.0).unwrap();
    let three = mgr.add_const(3.0).unwrap();

    let term1 = mgr.add_times(two, ax).unwrap();
    let term2 = mgr.add_times(three, ay).unwrap();
    let sum = mgr.add_plus(term1, term2).unwrap();

    println!("Created ADD: 2*x + 3*y");
    println!("Number of nodes: {}", mgr.bdd_dag_size(sum));

    // Save to binary file
    let path = "/tmp/example_add.bin";
    dddmp::save_add_binary(&mgr, sum, path).unwrap();
    println!("Saved ADD to: {}", path);

    // Load from binary file
    let (mgr2, sum2) = dddmp::load_add_binary(path).unwrap();
    println!("Loaded ADD from file");

    // Verify
    assert_eq!(mgr.bdd_dag_size(sum), mgr2.bdd_dag_size(sum2));
    println!("✓ Verification passed: ADD preserved correctly\n");

    // Cleanup
    fs::remove_file(path).ok();
}

/// Example 3: Format comparison (text vs binary)
fn example_format_comparison() {
    println!("Example 3: Format Comparison (Text vs Binary)");
    println!("----------------------------------------------");

    // Create a moderately complex BDD
    let mut mgr = DdManager::new();
    let mut vars = Vec::new();
    for _ in 0..10 {
        vars.push(mgr.bdd_new_var().unwrap());
    }

    // Create function: v0 AND v1 AND v2 AND ... AND v9
    let mut f = mgr.one();
    for &v in &vars {
        f = mgr.bdd_and(f, v).unwrap();
    }

    println!("Created BDD with 10 variables");
    println!("Number of nodes: {}", mgr.bdd_dag_size(f));

    // Save in both formats
    let text_path = "/tmp/comparison.txt";
    let bin_path = "/tmp/comparison.bin";

    dddmp::save_bdd_text(&mgr, f, text_path).unwrap();
    dddmp::save_bdd_binary(&mgr, f, bin_path).unwrap();

    // Compare file sizes
    let text_size = fs::metadata(text_path).unwrap().len();
    let bin_size = fs::metadata(bin_path).unwrap().len();

    println!("\nFile Size Comparison:");
    println!("  Text format: {} bytes", text_size);
    println!("  Binary format: {} bytes", bin_size);
    println!("  Reduction: {:.1}%", (1.0 - (bin_size as f64 / text_size as f64)) * 100.0);

    // Verify both formats load correctly
    let (mgr_text, f_text) = dddmp::load_bdd_text(text_path).unwrap();
    let (mgr_bin, f_bin) = dddmp::load_bdd_binary(bin_path).unwrap();

    assert_eq!(
        mgr_text.bdd_count_minterm(f_text, 10),
        mgr_bin.bdd_count_minterm(f_bin, 10)
    );
    println!("✓ Both formats produce identical results\n");

    // Cleanup
    fs::remove_file(text_path).ok();
    fs::remove_file(bin_path).ok();
}

/// Example 4: Large BDD serialization
fn example_large_bdd() {
    println!("Example 4: Large BDD Serialization");
    println!("----------------------------------");

    // Create a larger BDD with multiple operations
    let mut mgr = DdManager::new();
    let mut vars = Vec::new();
    for _ in 0..15 {
        vars.push(mgr.bdd_new_var().unwrap());
    }

    // Create a more complex function:
    // (v0 OR v1) AND (v2 OR v3) AND ... AND (v13 OR v14)
    let mut f = mgr.one();
    for i in (0..vars.len()).step_by(2) {
        if i + 1 < vars.len() {
            let pair = mgr.bdd_or(vars[i], vars[i + 1]).unwrap();
            f = mgr.bdd_and(f, pair).unwrap();
        }
    }

    println!("Created BDD with 15 variables");
    println!("Number of nodes: {}", mgr.bdd_dag_size(f));
    println!("Satisfying assignments: {}", mgr.bdd_count_minterm(f, 15));

    // Measure save time
    let path = "/tmp/large_bdd.bin";
    let start = std::time::Instant::now();
    dddmp::save_bdd_binary(&mgr, f, path).unwrap();
    let save_time = start.elapsed();

    let file_size = fs::metadata(path).unwrap().len();
    println!("\nSerialization Performance:");
    println!("  File size: {} bytes", file_size);
    println!("  Save time: {:.3}ms", save_time.as_secs_f64() * 1000.0);

    // Measure load time
    let start = std::time::Instant::now();
    let (mgr2, f2) = dddmp::load_bdd_binary(path).unwrap();
    let load_time = start.elapsed();
    println!("  Load time: {:.3}ms", load_time.as_secs_f64() * 1000.0);

    // Verify
    assert_eq!(mgr.bdd_dag_size(f), mgr2.bdd_dag_size(f2));
    assert_eq!(mgr.bdd_count_minterm(f, 15), mgr2.bdd_count_minterm(f2, 15));
    println!("✓ Large BDD preserved correctly\n");

    // Cleanup
    fs::remove_file(path).ok();
}

/// Example 5: Round-trip verification
fn example_round_trip() {
    println!("Example 5: Round-Trip Verification");
    println!("-----------------------------------");

    // Create a BDD
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();
    let z = mgr.bdd_new_var().unwrap();

    let xy = mgr.bdd_and(x, y).unwrap();
    let f = mgr.bdd_xor(xy, z).unwrap();
    let original_count = mgr.bdd_count_minterm(f, 3);

    println!("Original BDD: (x AND y) XOR z");
    println!("Minterm count: {}", original_count);

    // Save and load multiple times
    let path1 = "/tmp/round_trip_1.bin";
    let path2 = "/tmp/round_trip_2.bin";
    let path3 = "/tmp/round_trip_3.bin";

    // Round 1
    dddmp::save_bdd_binary(&mgr, f, path1).unwrap();
    let (mgr1, f1) = dddmp::load_bdd_binary(path1).unwrap();
    let count1 = mgr1.bdd_count_minterm(f1, 3);

    // Round 2
    dddmp::save_bdd_binary(&mgr1, f1, path2).unwrap();
    let (mgr2, f2) = dddmp::load_bdd_binary(path2).unwrap();
    let count2 = mgr2.bdd_count_minterm(f2, 3);

    // Round 3
    dddmp::save_bdd_binary(&mgr2, f2, path3).unwrap();
    let (mgr3, f3) = dddmp::load_bdd_binary(path3).unwrap();
    let count3 = mgr3.bdd_count_minterm(f3, 3);

    println!("\nRound-trip results:");
    println!("  Round 1 minterm count: {}", count1);
    println!("  Round 2 minterm count: {}", count2);
    println!("  Round 3 minterm count: {}", count3);

    // Verify all rounds produce identical results
    assert_eq!(original_count, count1);
    assert_eq!(original_count, count2);
    assert_eq!(original_count, count3);
    println!("✓ All rounds produce identical results\n");

    // Cleanup
    fs::remove_file(path1).ok();
    fs::remove_file(path2).ok();
    fs::remove_file(path3).ok();
}
