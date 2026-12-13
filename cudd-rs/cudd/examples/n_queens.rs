//! N queens with BDDs.
//!
//! One BDD variable per square says whether a queen sits there. The
//! solutions are the assignments with exactly one queen per row and no two
//! queens attacking each other; their number is the minterm count of the
//! final BDD.
//!
//! ```text
//! cargo run --release --example n_queens -- 8
//! ```

use cudd::cudd::cudd_h::CUDD_REORDER_SIFT;
use cudd::obj::{Bdd, Cudd};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let n: usize = std::env::args().nth(1).map(|s| s.parse()).transpose()?.unwrap_or(8);
    let mgr = Cudd::new();
    mgr.autodyn_enable(CUDD_REORDER_SIFT);
    // x[r][c]: a queen on row r, column c.
    let x: Vec<Vec<Bdd>> =
        (0..n).map(|_| (0..n).map(|_| mgr.bdd_new_var()).collect()).collect::<Result<_, _>>()?;

    let mut queens = mgr.bdd_one();
    for (r, row) in x.iter().enumerate() {
        // At least one queen on row r.
        queens &= row.iter().fold(mgr.bdd_zero(), |acc, q| acc | q);
        // A queen on (r, c) forbids every square it attacks.
        for (c, q) in row.iter().enumerate() {
            let mut free = mgr.bdd_one();
            for (r2, row2) in x.iter().enumerate() {
                for (c2, q2) in row2.iter().enumerate() {
                    let attacked = (r2, c2) != (r, c)
                        && (r2 == r || c2 == c || r2 + c == r + c2 || r2 + c2 == r + c);
                    if attacked {
                        free &= !q2;
                    }
                }
            }
            // q implies free: !q | free.
            queens &= !q | free;
        }
    }

    let solutions = queens.count_minterm((n * n) as i32)?;
    println!("{} queens: {} solutions, BDD of {} nodes", n, solutions, queens.node_count());

    // Print one solution.
    if !queens.is_zero() {
        let all: Vec<Bdd> = x.iter().flatten().cloned().collect();
        let one = queens.pick_one_minterm(&all)?;
        for row in &x {
            // A square holds a queen iff the minterm implies its variable.
            let line: String = row.iter().map(|q| if one <= *q { 'Q' } else { '.' }).collect();
            println!("{}", line);
        }
    }
    Ok(())
}
