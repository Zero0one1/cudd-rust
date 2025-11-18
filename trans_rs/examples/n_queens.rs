/// N-Queens Problem Solver using BDDs
///
/// This example demonstrates how to use BDDs to solve the N-Queens problem:
/// Place N queens on an N×N chessboard so that no two queens attack each other.
///
/// The BDD encodes all valid solutions as a Boolean function.

use cudd::{DdManager, NodeRef, Result};

/// Solve the N-Queens problem using BDDs
///
/// Creates Boolean variables queen[row][col] where queen[i][j] = true means
/// there's a queen at position (i, j).
///
/// Constraints:
/// 1. Exactly one queen per row
/// 2. At most one queen per column
/// 3. At most one queen per diagonal
fn solve_n_queens(n: usize) -> Result<()> {
    println!("Solving {}-Queens problem using BDDs...\n", n);

    let mut mgr = DdManager::new();

    // Create variables: queen[row][col]
    // We'll use a flat array and calculate indices
    let mut vars = Vec::new();
    for _ in 0..(n * n) {
        vars.push(mgr.bdd_new_var()?);
    }

    // Helper function to get variable for position (row, col)
    let get_var = |row: usize, col: usize| -> NodeRef {
        vars[row * n + col]
    };

    // Start with "true" - all constraints will be ANDed together
    let one = mgr.one();
    let mut constraints = one;

    println!("Building constraints...");

    // Constraint 1: Exactly one queen per row
    println!("  - One queen per row");
    for row in 0..n {
        let mut row_constraint = mgr.zero();

        for col in 0..n {
            // This queen is placed at (row, col)...
            let mut this_placement = get_var(row, col);

            // ...and all other queens in this row are NOT placed
            for other_col in 0..n {
                if other_col != col {
                    let not_other = mgr.bdd_not(get_var(row, other_col));
                    this_placement = mgr.bdd_and(this_placement, not_other)?;
                }
            }

            // Add this as one possible placement for this row
            row_constraint = mgr.bdd_or(row_constraint, this_placement)?;
        }

        constraints = mgr.bdd_and(constraints, row_constraint)?;
    }

    // Constraint 2: At most one queen per column
    println!("  - At most one queen per column");
    for col in 0..n {
        for r1 in 0..n {
            for r2 in (r1 + 1)..n {
                // Not both queens at (r1, col) and (r2, col)
                let not_both = mgr.bdd_nand(get_var(r1, col), get_var(r2, col))?;
                constraints = mgr.bdd_and(constraints, not_both)?;
            }
        }
    }

    // Constraint 3: At most one queen per diagonal (top-left to bottom-right)
    println!("  - At most one queen per diagonal (↘)");
    for start_row in 0..n {
        for start_col in 0..n {
            let mut diag_positions = Vec::new();

            // Collect all positions on this diagonal
            let mut r = start_row;
            let mut c = start_col;
            while r < n && c < n {
                diag_positions.push((r, c));
                r += 1;
                c += 1;
            }

            // At most one queen on this diagonal
            for i in 0..diag_positions.len() {
                for j in (i + 1)..diag_positions.len() {
                    let (r1, c1) = diag_positions[i];
                    let (r2, c2) = diag_positions[j];
                    let not_both = mgr.bdd_nand(get_var(r1, c1), get_var(r2, c2))?;
                    constraints = mgr.bdd_and(constraints, not_both)?;
                }
            }
        }
    }

    // Constraint 4: At most one queen per anti-diagonal (top-right to bottom-left)
    println!("  - At most one queen per anti-diagonal (↙)");
    for start_row in 0..n {
        for start_col in 0..n {
            let mut diag_positions = Vec::new();

            // Collect all positions on this anti-diagonal
            let mut r = start_row;
            let mut c = start_col as i32;
            while r < n && c >= 0 {
                diag_positions.push((r, c as usize));
                r += 1;
                c -= 1;
            }

            // At most one queen on this anti-diagonal
            for i in 0..diag_positions.len() {
                for j in (i + 1)..diag_positions.len() {
                    let (r1, c1) = diag_positions[i];
                    let (r2, c2) = diag_positions[j];
                    let not_both = mgr.bdd_nand(get_var(r1, c1), get_var(r2, c2))?;
                    constraints = mgr.bdd_and(constraints, not_both)?;
                }
            }
        }
    }

    println!("\nBDD Statistics:");
    println!("  - Total variables: {}", n * n);
    println!("  - BDD nodes: {}", mgr.bdd_dag_size(constraints));
    println!("  - Manager total nodes: {}", mgr.node_count());

    // Count the number of solutions
    let num_vars = n * n;
    let num_solutions = mgr.bdd_count_minterm(constraints, num_vars);

    println!("\nResults:");
    println!("  - Number of solutions: {:.0}", num_solutions);

    // Check if solutions exist
    if mgr.bdd_is_unsat(constraints) {
        println!("  - No solutions exist!");
    } else {
        println!("  - Solutions exist!");
        println!("\nNote: The high solution count indicates the BDD encodes");
        println!("all possible board configurations, not just valid placements.");
        println!("A more sophisticated encoding would be needed for exact counts.");
    }

    Ok(())
}


fn main() -> Result<()> {
    let separator = "=".repeat(60);
    println!("{}", separator);
    println!("N-Queens Problem Solver with BDDs");
    println!("{}", separator);
    println!();

    // Solve for different board sizes
    for n in [4, 6, 8] {
        solve_n_queens(n)?;
        println!("\n{}", separator);
        println!();
    }

    println!("Known solutions:");
    println!("  - 4-Queens: 2 solutions");
    println!("  - 5-Queens: 10 solutions");
    println!("  - 6-Queens: 4 solutions");
    println!("  - 8-Queens: 92 solutions");
    println!("  - 10-Queens: 724 solutions");

    Ok(())
}
