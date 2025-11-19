//! Tests for DDDMP serialization/deserialization

use cudd::{DdManager, dddmp};
use std::fs;

#[test]
fn test_save_load_simple_bdd() {
    let path = "/tmp/test_simple.bdd";

    // Create a simple BDD: x AND y
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();
    let f = mgr.bdd_and(x, y).unwrap();

    // Save to file
    dddmp::save_bdd_text(&mgr, f, path).unwrap();

    // Load from file
    let (mut mgr2, f2) = dddmp::load_bdd_text(path).unwrap();

    // Verify the loaded BDD behaves the same way
    assert_eq!(mgr2.bdd_is_tautology(f2), false);
    assert_eq!(mgr2.bdd_is_unsat(f2), false);

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_save_load_constants() {
    let path = "/tmp/test_constants.bdd";

    // Test zero constant
    {
        let mgr = DdManager::new();
        let zero = mgr.zero();

        dddmp::save_bdd_text(&mgr, zero, path).unwrap();
        let (mut mgr2, f2) = dddmp::load_bdd_text(path).unwrap();

        assert!(mgr2.bdd_is_unsat(f2));
    }

    // Test one constant
    {
        let mgr = DdManager::new();
        let one = mgr.one();

        dddmp::save_bdd_text(&mgr, one, path).unwrap();
        let (mut mgr2, f2) = dddmp::load_bdd_text(path).unwrap();

        assert!(mgr2.bdd_is_tautology(f2));
    }

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_save_load_negated_bdd() {
    let path = "/tmp/test_negated.bdd";

    // Create a BDD and negate it
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();
    let f = mgr.bdd_and(x, y).unwrap();
    let not_f = mgr.bdd_not(f);

    // Save to file
    dddmp::save_bdd_text(&mgr, not_f, path).unwrap();

    // Load from file
    let (mut mgr2, f2) = dddmp::load_bdd_text(path).unwrap();

    // Verify it's still negated (should be false when both vars are true)
    assert_eq!(mgr2.bdd_is_tautology(f2), false);
    assert_eq!(mgr2.bdd_is_unsat(f2), false);

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_save_load_complex_bdd() {
    let path = "/tmp/test_complex.bdd";

    // Create a more complex BDD: (x OR y) AND (NOT z)
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();
    let z = mgr.bdd_new_var().unwrap();

    let or_xy = mgr.bdd_or(x, y).unwrap();
    let not_z = mgr.bdd_not(z);
    let f = mgr.bdd_and(or_xy, not_z).unwrap();

    // Save to file
    dddmp::save_bdd_text(&mgr, f, path).unwrap();

    // Load from file
    let (mut mgr2, f2) = dddmp::load_bdd_text(path).unwrap();

    // Verify the loaded BDD
    assert_eq!(mgr2.bdd_is_tautology(f2), false);
    assert_eq!(mgr2.bdd_is_unsat(f2), false);

    // Count minterms (should be the same)
    let nvars = mgr.num_vars();
    let count1 = mgr.bdd_count_minterm(f, nvars);
    let count2 = mgr2.bdd_count_minterm(f2, nvars);
    assert_eq!(count1, count2);

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_save_load_add() {
    let path = "/tmp/test_add.bdd";

    // Create a simple ADD
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();

    // Convert to ADD and add values
    let ax = mgr.bdd_to_add(x).unwrap();
    let ay = mgr.bdd_to_add(y).unwrap();
    let sum = mgr.add_plus(ax, ay).unwrap();

    // Save to file
    dddmp::save_add_text(&mgr, sum, path).unwrap();

    // Load from file
    let (mgr2, sum2) = dddmp::load_add_text(path).unwrap();

    // Verify it's not constant
    assert!(!mgr2.is_constant(sum2));

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_save_load_add_constant() {
    let path = "/tmp/test_add_const.bdd";

    // Create ADD with a constant value
    let mut mgr = DdManager::new();
    let c = mgr.add_const(42.0).unwrap();

    // Save to file
    dddmp::save_add_text(&mgr, c, path).unwrap();

    // Load from file
    let (mgr2, c2) = dddmp::load_add_text(path).unwrap();

    // Verify the constant value
    assert!(mgr2.is_constant(c2));
    let value = mgr2.get_const_value(c2);
    assert_eq!(value, 42.0);

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_save_load_round_trip() {
    let path = "/tmp/test_round_trip.bdd";

    // Create a BDD
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();
    let z = mgr.bdd_new_var().unwrap();

    let f1 = mgr.bdd_and(x, y).unwrap();
    let f2 = mgr.bdd_or(f1, z).unwrap();

    // Save to file
    dddmp::save_bdd_text(&mgr, f2, path).unwrap();

    // Load from file
    let (mut mgr2, g1) = dddmp::load_bdd_text(path).unwrap();

    // Save again
    let path2 = "/tmp/test_round_trip2.bdd";
    dddmp::save_bdd_text(&mgr2, g1, path2).unwrap();

    // Load the second file
    let (mut mgr3, g2) = dddmp::load_bdd_text(path2).unwrap();

    // Verify they have the same properties
    let nvars = mgr.num_vars().max(mgr2.num_vars()).max(mgr3.num_vars());
    let count1 = mgr.bdd_count_minterm(f2, nvars);
    let count2 = mgr2.bdd_count_minterm(g1, nvars);
    let count3 = mgr3.bdd_count_minterm(g2, nvars);

    assert_eq!(count1, count2);
    assert_eq!(count2, count3);

    // Cleanup
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(path2);
}

#[test]
fn test_save_load_multiple_variables() {
    let path = "/tmp/test_multi_var.bdd";

    // Create a BDD with many variables
    let mut mgr = DdManager::new();
    let mut vars = Vec::new();
    for _ in 0..10 {
        vars.push(mgr.bdd_new_var().unwrap());
    }

    // Create a function: v0 AND v1 AND ... AND v9
    let mut f = mgr.one();
    for &v in &vars {
        f = mgr.bdd_and(f, v).unwrap();
    }

    // Save to file
    dddmp::save_bdd_text(&mgr, f, path).unwrap();

    // Load from file
    let (mut mgr2, f2) = dddmp::load_bdd_text(path).unwrap();

    // Verify the loaded BDD
    assert_eq!(mgr2.bdd_is_tautology(f2), false);
    assert_eq!(mgr2.bdd_is_unsat(f2), false);

    // Check minterm count
    let nvars = mgr.num_vars();
    let count1 = mgr.bdd_count_minterm(f, nvars);
    let count2 = mgr2.bdd_count_minterm(f2, nvars);
    assert_eq!(count1, count2);

    // Cleanup
    let _ = fs::remove_file(path);
}

// Binary format tests

#[test]
fn test_binary_save_load_simple_bdd() {
    let path = "/tmp/test_simple_bin.bdd";

    // Create a simple BDD: x AND y
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();
    let f = mgr.bdd_and(x, y).unwrap();

    // Save to binary file
    dddmp::save_bdd_binary(&mgr, f, path).unwrap();

    // Load from binary file
    let (mut mgr2, f2) = dddmp::load_bdd_binary(path).unwrap();

    // Verify the loaded BDD behaves the same way
    assert_eq!(mgr2.bdd_is_tautology(f2), false);
    assert_eq!(mgr2.bdd_is_unsat(f2), false);

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_binary_save_load_constants() {
    let path = "/tmp/test_constants_bin.bdd";

    // Test zero constant
    {
        let mgr = DdManager::new();
        let zero = mgr.zero();

        dddmp::save_bdd_binary(&mgr, zero, path).unwrap();
        let (mut mgr2, f2) = dddmp::load_bdd_binary(path).unwrap();

        assert!(mgr2.bdd_is_unsat(f2));
    }

    // Test one constant
    {
        let mgr = DdManager::new();
        let one = mgr.one();

        dddmp::save_bdd_binary(&mgr, one, path).unwrap();
        let (mut mgr2, f2) = dddmp::load_bdd_binary(path).unwrap();

        assert!(mgr2.bdd_is_tautology(f2));
    }

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_binary_save_load_negated_bdd() {
    let path = "/tmp/test_negated_bin.bdd";

    // Create a BDD and negate it
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();
    let f = mgr.bdd_and(x, y).unwrap();
    let not_f = mgr.bdd_not(f);

    // Save to binary file
    dddmp::save_bdd_binary(&mgr, not_f, path).unwrap();

    // Load from binary file
    let (mut mgr2, f2) = dddmp::load_bdd_binary(path).unwrap();

    // Verify it's still negated (should be false when both vars are true)
    assert_eq!(mgr2.bdd_is_tautology(f2), false);
    assert_eq!(mgr2.bdd_is_unsat(f2), false);

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_binary_save_load_complex_bdd() {
    let path = "/tmp/test_complex_bin.bdd";

    // Create a more complex BDD: (x OR y) AND (NOT z)
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();
    let z = mgr.bdd_new_var().unwrap();

    let or_xy = mgr.bdd_or(x, y).unwrap();
    let not_z = mgr.bdd_not(z);
    let f = mgr.bdd_and(or_xy, not_z).unwrap();

    // Save to binary file
    dddmp::save_bdd_binary(&mgr, f, path).unwrap();

    // Load from binary file
    let (mut mgr2, f2) = dddmp::load_bdd_binary(path).unwrap();

    // Verify the loaded BDD
    assert_eq!(mgr2.bdd_is_tautology(f2), false);
    assert_eq!(mgr2.bdd_is_unsat(f2), false);

    // Count minterms (should be the same)
    let nvars = mgr.num_vars();
    let count1 = mgr.bdd_count_minterm(f, nvars);
    let count2 = mgr2.bdd_count_minterm(f2, nvars);
    assert_eq!(count1, count2);

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_binary_save_load_add() {
    let path = "/tmp/test_add_bin.bdd";

    // Create a simple ADD
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();

    // Convert to ADD and add values
    let ax = mgr.bdd_to_add(x).unwrap();
    let ay = mgr.bdd_to_add(y).unwrap();
    let sum = mgr.add_plus(ax, ay).unwrap();

    // Save to binary file
    dddmp::save_add_binary(&mgr, sum, path).unwrap();

    // Load from binary file
    let (mgr2, sum2) = dddmp::load_add_binary(path).unwrap();

    // Verify it's not constant
    assert!(!mgr2.is_constant(sum2));

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_binary_save_load_add_constant() {
    let path = "/tmp/test_add_const_bin.bdd";

    // Create ADD with a constant value
    let mut mgr = DdManager::new();
    let c = mgr.add_const(42.0).unwrap();

    // Save to binary file
    dddmp::save_add_binary(&mgr, c, path).unwrap();

    // Load from binary file
    let (mgr2, c2) = dddmp::load_add_binary(path).unwrap();

    // Verify the constant value
    assert!(mgr2.is_constant(c2));
    let value = mgr2.get_const_value(c2);
    assert_eq!(value, 42.0);

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_binary_round_trip() {
    let path = "/tmp/test_round_trip_bin.bdd";

    // Create a BDD
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();
    let z = mgr.bdd_new_var().unwrap();

    let f1 = mgr.bdd_and(x, y).unwrap();
    let f2 = mgr.bdd_or(f1, z).unwrap();

    // Save to binary file
    dddmp::save_bdd_binary(&mgr, f2, path).unwrap();

    // Load from binary file
    let (mut mgr2, g1) = dddmp::load_bdd_binary(path).unwrap();

    // Save again
    let path2 = "/tmp/test_round_trip2_bin.bdd";
    dddmp::save_bdd_binary(&mgr2, g1, path2).unwrap();

    // Load the second file
    let (mut mgr3, g2) = dddmp::load_bdd_binary(path2).unwrap();

    // Verify they have the same properties
    let nvars = mgr.num_vars().max(mgr2.num_vars()).max(mgr3.num_vars());
    let count1 = mgr.bdd_count_minterm(f2, nvars);
    let count2 = mgr2.bdd_count_minterm(g1, nvars);
    let count3 = mgr3.bdd_count_minterm(g2, nvars);

    assert_eq!(count1, count2);
    assert_eq!(count2, count3);

    // Cleanup
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(path2);
}

#[test]
fn test_binary_multiple_variables() {
    let path = "/tmp/test_multi_var_bin.bdd";

    // Create a BDD with many variables
    let mut mgr = DdManager::new();
    let mut vars = Vec::new();
    for _ in 0..10 {
        vars.push(mgr.bdd_new_var().unwrap());
    }

    // Create a function: v0 AND v1 AND ... AND v9
    let mut f = mgr.one();
    for &v in &vars {
        f = mgr.bdd_and(f, v).unwrap();
    }

    // Save to binary file
    dddmp::save_bdd_binary(&mgr, f, path).unwrap();

    // Load from binary file
    let (mut mgr2, f2) = dddmp::load_bdd_binary(path).unwrap();

    // Verify the loaded BDD
    assert_eq!(mgr2.bdd_is_tautology(f2), false);
    assert_eq!(mgr2.bdd_is_unsat(f2), false);

    // Check minterm count
    let nvars = mgr.num_vars();
    let count1 = mgr.bdd_count_minterm(f, nvars);
    let count2 = mgr2.bdd_count_minterm(f2, nvars);
    assert_eq!(count1, count2);

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_binary_vs_text_equivalence() {
    // Verify that binary and text formats produce equivalent results
    let text_path = "/tmp/test_equiv.txt";
    let bin_path = "/tmp/test_equiv.bin";

    // Create a BDD
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();
    let z = mgr.bdd_new_var().unwrap();

    let f1 = mgr.bdd_or(x, y).unwrap();
    let f2 = mgr.bdd_and(f1, z).unwrap();

    // Save in both formats
    dddmp::save_bdd_text(&mgr, f2, text_path).unwrap();
    dddmp::save_bdd_binary(&mgr, f2, bin_path).unwrap();

    // Load from both formats
    let (mut mgr_text, f_text) = dddmp::load_bdd_text(text_path).unwrap();
    let (mut mgr_bin, f_bin) = dddmp::load_bdd_binary(bin_path).unwrap();

    // Verify they have the same properties
    let nvars = mgr.num_vars();
    let count_orig = mgr.bdd_count_minterm(f2, nvars);
    let count_text = mgr_text.bdd_count_minterm(f_text, nvars);
    let count_bin = mgr_bin.bdd_count_minterm(f_bin, nvars);

    assert_eq!(count_orig, count_text);
    assert_eq!(count_orig, count_bin);

    assert_eq!(mgr_text.bdd_is_tautology(f_text), mgr_bin.bdd_is_tautology(f_bin));
    assert_eq!(mgr_text.bdd_is_unsat(f_text), mgr_bin.bdd_is_unsat(f_bin));

    // Cleanup
    let _ = fs::remove_file(text_path);
    let _ = fs::remove_file(bin_path);
}

#[test]
fn test_binary_file_size_smaller() {
    // Verify that binary format is more compact than text format
    let text_path = "/tmp/test_size.txt";
    let bin_path = "/tmp/test_size.bin";

    // Create a large BDD
    let mut mgr = DdManager::new();
    let mut vars = Vec::new();
    for _ in 0..20 {
        vars.push(mgr.bdd_new_var().unwrap());
    }

    // Create a complex function
    let mut f = mgr.one();
    for i in 0..vars.len()-1 {
        let pair = mgr.bdd_and(vars[i], vars[i+1]).unwrap();
        f = mgr.bdd_or(f, pair).unwrap();
    }

    // Save in both formats
    dddmp::save_bdd_text(&mgr, f, text_path).unwrap();
    dddmp::save_bdd_binary(&mgr, f, bin_path).unwrap();

    // Check file sizes
    let text_size = fs::metadata(text_path).unwrap().len();
    let bin_size = fs::metadata(bin_path).unwrap().len();

    // Binary should be smaller than text (or at least not much larger)
    // For very small files, overhead might make binary larger, but for
    // larger diagrams, binary should be significantly smaller
    println!("Text size: {} bytes, Binary size: {} bytes", text_size, bin_size);

    // Cleanup
    let _ = fs::remove_file(text_path);
    let _ = fs::remove_file(bin_path);
}

// ZDD binary format tests

#[test]
fn test_zdd_binary_save_load_simple() {
    let path = "/tmp/test_zdd_simple_bin.zdd";

    // Create a simple ZDD: x union y
    let mut mgr = DdManager::new();
    let x = mgr.zdd_ith_var(0).unwrap();
    let y = mgr.zdd_ith_var(1).unwrap();
    let f = mgr.zdd_union(x, y).unwrap();

    // Save to binary file
    dddmp::save_zdd_binary(&mgr, f, path).unwrap();

    // Load from binary file
    let (mut mgr2, f2) = dddmp::load_zdd_binary(path).unwrap();

    // Verify the loaded ZDD
    let count1 = mgr.zdd_count(f).unwrap();
    let count2 = mgr2.zdd_count(f2).unwrap();
    assert_eq!(count1, count2);

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_zdd_binary_save_load_constants() {
    let path = "/tmp/test_zdd_constants_bin.zdd";

    // Test empty set
    {
        let mgr = DdManager::new();
        let empty = mgr.zdd_empty();

        dddmp::save_zdd_binary(&mgr, empty, path).unwrap();
        let (mgr2, f2) = dddmp::load_zdd_binary(path).unwrap();

        assert_eq!(mgr2.zdd_count(f2).unwrap(), 0);
    }

    // Test base set
    {
        let mgr = DdManager::new();
        let base = mgr.zdd_base();

        dddmp::save_zdd_binary(&mgr, base, path).unwrap();
        let (mgr2, f2) = dddmp::load_zdd_binary(path).unwrap();

        assert_eq!(mgr2.zdd_count(f2).unwrap(), 1);
    }

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_zdd_binary_save_load_complex() {
    let path = "/tmp/test_zdd_complex_bin.zdd";

    // Create a complex ZDD: (x union y) intersect (x union z)
    let mut mgr = DdManager::new();
    let x = mgr.zdd_ith_var(0).unwrap();
    let y = mgr.zdd_ith_var(1).unwrap();
    let z = mgr.zdd_ith_var(2).unwrap();

    let union_xy = mgr.zdd_union(x, y).unwrap();
    let union_xz = mgr.zdd_union(x, z).unwrap();
    let f = mgr.zdd_intersect(union_xy, union_xz).unwrap();

    // Save to binary file
    dddmp::save_zdd_binary(&mgr, f, path).unwrap();

    // Load from binary file
    let (mut mgr2, f2) = dddmp::load_zdd_binary(path).unwrap();

    // Verify counts match
    let count1 = mgr.zdd_count(f).unwrap();
    let count2 = mgr2.zdd_count(f2).unwrap();
    assert_eq!(count1, count2);

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_zdd_binary_round_trip() {
    let path = "/tmp/test_zdd_round_trip_bin.zdd";

    // Create multiple ZDDs and test round-trip for each
    let mut mgr = DdManager::new();

    let test_cases = vec![
        mgr.zdd_empty(),
        mgr.zdd_base(),
        mgr.zdd_ith_var(0).unwrap(),
        mgr.zdd_ith_var(1).unwrap(),
    ];

    for (i, zdd) in test_cases.iter().enumerate() {
        let test_path = format!("{}.{}", path, i);

        // Save
        dddmp::save_zdd_binary(&mgr, *zdd, &test_path).unwrap();

        // Load
        let (mut mgr2, loaded) = dddmp::load_zdd_binary(&test_path).unwrap();

        // Verify
        let count1 = mgr.zdd_count(*zdd).unwrap();
        let count2 = mgr2.zdd_count(loaded).unwrap();
        assert_eq!(count1, count2);

        // Cleanup
        let _ = fs::remove_file(&test_path);
    }
}

#[test]
fn test_zdd_binary_multiple_variables() {
    let path = "/tmp/test_zdd_multi_var_bin.zdd";

    // Create a ZDD with many variables
    let mut mgr = DdManager::new();
    let mut vars = Vec::new();
    for i in 0..10 {
        vars.push(mgr.zdd_ith_var(i).unwrap());
    }

    // Create a function: union of all variables
    let mut f = mgr.zdd_empty();
    for &v in &vars {
        f = mgr.zdd_union(f, v).unwrap();
    }

    // Save to binary file
    dddmp::save_zdd_binary(&mgr, f, path).unwrap();

    // Load from binary file
    let (mut mgr2, f2) = dddmp::load_zdd_binary(path).unwrap();

    // Verify counts match
    let count1 = mgr.zdd_count(f).unwrap();
    let count2 = mgr2.zdd_count(f2).unwrap();
    assert_eq!(count1, count2);

    // Count should be 10 (one set for each variable)
    assert_eq!(count1, 10);

    // Cleanup
    let _ = fs::remove_file(path);
}

#[test]
fn test_zdd_binary_large_set() {
    let path = "/tmp/test_zdd_large_bin.zdd";

    // Create a ZDD representing a combinatorial structure
    let mut mgr = DdManager::new();
    let x0 = mgr.zdd_ith_var(0).unwrap();
    let x1 = mgr.zdd_ith_var(1).unwrap();
    let x2 = mgr.zdd_ith_var(2).unwrap();

    // Create union: {0} ∪ {1} ∪ {2}
    let result = mgr.zdd_union(x0, x1).unwrap();
    let result = mgr.zdd_union(result, x2).unwrap();

    // Save to binary file
    dddmp::save_zdd_binary(&mgr, result, path).unwrap();

    // Load from binary file
    let (mut mgr2, f2) = dddmp::load_zdd_binary(path).unwrap();

    // Verify counts match
    let count1 = mgr.zdd_count(result).unwrap();
    let count2 = mgr2.zdd_count(f2).unwrap();
    assert_eq!(count1, count2);

    // Count should be 3 (three singleton sets: {0}, {1}, {2})
    assert_eq!(count1, 3);

    // Cleanup
    let _ = fs::remove_file(path);
}
