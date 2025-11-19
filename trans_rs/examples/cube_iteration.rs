//! Example demonstrating cube iteration over BDDs.
//!
//! This example shows how to use the iterator API to enumerate
//! all satisfying assignments (cubes) of a BDD.

use cudd::cudd::iter::CubeValue;
use cudd::cudd::manager::DdManager;
use cudd::error::Result;

fn main() -> Result<()> {
    println!("=== Cube Iteration Example ===\n");

    // Create a manager
    let mut mgr = DdManager::new();

    // Example 1: Simple AND
    println!("Example 1: x AND y");
    println!("------------------");
    let x = mgr.bdd_new_var()?;
    let y = mgr.bdd_new_var()?;
    let f = mgr.bdd_and(x, y)?;

    println!("Cubes:");
    for (i, cube) in mgr.cube_iterator(f)?.enumerate() {
        print_cube(i + 1, &cube);
    }
    println!();

    // Example 2: OR operation
    println!("Example 2: x OR y");
    println!("------------------");
    let f = mgr.bdd_or(x, y)?;

    println!("Cubes:");
    for (i, cube) in mgr.cube_iterator(f)?.enumerate() {
        print_cube(i + 1, &cube);
    }
    println!();

    // Example 3: XOR operation
    println!("Example 3: x XOR y");
    println!("-------------------");
    let f = mgr.bdd_xor(x, y)?;

    println!("Cubes:");
    for (i, cube) in mgr.cube_iterator(f)?.enumerate() {
        print_cube(i + 1, &cube);
    }
    println!();

    // Example 4: Three variables
    println!("Example 4: (x AND y) OR z");
    println!("---------------------------");
    let z = mgr.bdd_new_var()?;
    let xy = mgr.bdd_and(x, y)?;
    let f = mgr.bdd_or(xy, z)?;

    println!("Cubes:");
    for (i, cube) in mgr.cube_iterator(f)?.enumerate() {
        print_cube(i + 1, &cube);
    }
    println!();

    // Example 5: Using iterator combinators
    println!("Example 5: Iterator Combinators");
    println!("--------------------------------");
    let yz = mgr.bdd_or(y, z)?;
    let f = mgr.bdd_or(x, yz)?;

    // Take only first 3 cubes
    let first_3: Vec<_> = mgr.cube_iterator(f)?.take(3).collect();
    println!("First 3 cubes:");
    for (i, cube) in first_3.iter().enumerate() {
        print_cube(i + 1, cube);
    }
    println!();

    // Count total cubes
    let cube_count = mgr.cube_iterator(f)?.count();
    println!("Total number of cubes: {}", cube_count);
    println!();

    // Example 6: Filtering cubes
    println!("Example 6: Filtering Cubes");
    println!("--------------------------");
    let f = mgr.bdd_or(x, y)?;

    // Find cubes where x is true (value 1)
    let x_true_cubes: Vec<_> = mgr
        .cube_iterator(f)?
        .filter(|cube| cube[0] == CubeValue::True as u8)
        .collect();

    println!("Cubes where x=1:");
    for (i, cube) in x_true_cubes.iter().enumerate() {
        print_cube(i + 1, cube);
    }
    println!();

    // Example 7: Zero function (no cubes)
    println!("Example 7: Zero Function");
    println!("-------------------------");
    let zero = mgr.zero();
    let cube_count = mgr.cube_iterator(zero)?.count();
    println!("Number of cubes in ZERO: {}", cube_count);
    println!();

    // Example 8: One function (single cube with all don't cares)
    println!("Example 8: One Function");
    println!("-----------------------");
    let one = mgr.one();
    println!("Cubes:");
    for (i, cube) in mgr.cube_iterator(one)?.enumerate() {
        print_cube(i + 1, &cube);
    }

    Ok(())
}

/// Print a cube in a readable format.
fn print_cube(num: usize, cube: &[u8]) {
    print!("  Cube #{}: [", num);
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

    // Also show variable interpretation
    print!(" -> ");
    let mut first = true;
    for (i, &val) in cube.iter().enumerate() {
        if val != 2 {
            // Not don't care
            if !first {
                print!(", ");
            }
            let var_name = match i {
                0 => "x",
                1 => "y",
                2 => "z",
                _ => "?",
            };
            print!("{}={}", var_name, val);
            first = false;
        }
    }
    if first {
        print!("(all don't care)");
    }
    println!();
}
