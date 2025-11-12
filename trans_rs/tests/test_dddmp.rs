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

#[test]
fn test_binary_format_not_implemented() {
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();

    // Binary format should return NotImplemented error
    let result = dddmp::save_bdd_binary(&mgr, x, "/tmp/test.bin");
    assert!(result.is_err());
    if let Err(e) = result {
        assert!(e.to_string().contains("not implemented"));
    }

    let result = dddmp::load_bdd_binary("/tmp/test.bin");
    assert!(result.is_err());
    if let Err(e) = result {
        assert!(e.to_string().contains("not implemented"));
    }
}
