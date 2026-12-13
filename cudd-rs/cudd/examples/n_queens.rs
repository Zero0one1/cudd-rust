//! N queens with BDDs.
//!
//! One BDD variable per square says whether a queen sits there. The
//! solutions are the assignments with exactly one queen per row and no two
//! queens attacking each other; their number is the minterm count of the
//! final BDD. Automatic sifting keeps the BDD small while it is built.
//!
//! ```text
//! cargo run --example n_queens          # 8 queens
//! cargo run --release --example n_queens -- 10
//! ```

use cudd::obj::{Bdd, Cudd};
use cudd::CUDD_REORDER_SIFT;

/// Number of solutions of the n-queens problem, n = 0..=12 (OEIS A000170).
const KNOWN: [f64; 13] = [1.0, 1.0, 0.0, 0.0, 2.0, 10.0, 4.0, 40.0, 92.0, 352.0, 724.0, 2680.0, 14200.0];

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
    println!(
        "{} queens: {} solutions, BDD of {} nodes ({} reorderings)",
        n,
        solutions,
        queens.node_count(),
        mgr.read_reorderings()
    );
    if let Some(&known) = KNOWN.get(n) {
        assert_eq!(solutions, known, "wrong number of solutions");
    }

    // Print one solution and check it.
    if !queens.is_zero() {
        let all: Vec<Bdd> = x.iter().flatten().cloned().collect();
        let one = queens.pick_one_minterm(&all)?;
        assert!(one <= queens, "the minterm must be a solution");
        let mut placed = Vec::new();
        for (r, row) in x.iter().enumerate() {
            // A square holds a queen iff the minterm implies its variable.
            let line: String = row
                .iter()
                .enumerate()
                .map(|(c, q)| {
                    if one <= *q {
                        placed.push((r as i64, c as i64));
                        'Q'
                    } else {
                        '.'
                    }
                })
                .collect();
            println!("{}", line);
        }
        assert_eq!(placed.len(), n, "one queen per row");
        for (i, &(r1, c1)) in placed.iter().enumerate() {
            for &(r2, c2) in &placed[i + 1..] {
                assert!(r1 != r2 && c1 != c2 && (r1 - r2).abs() != (c1 - c2).abs(), "queens attack each other");
            }
        }
    }
    Ok(())
}
