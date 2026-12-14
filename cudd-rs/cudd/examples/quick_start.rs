//! The quick-start example of the repository's root `README.md` (keep the two in sync).
//!
//! ```text
//! cargo run --example quick_start
//! ```

use cudd::obj::{Cudd, CuddError};
use cudd::CUDD_REORDER_SIFT;

fn main() -> Result<(), CuddError> {
    let mgr = Cudd::new(); // Cudd_Init with default sizes
    let x = (0..3).map(|i| mgr.bdd_var(i)).collect::<Result<Vec<_>, _>>()?; // Cudd_bddIthVar
    let maj = &x[0] & &x[1] | &x[0] & &x[2] | &x[1] & &x[2]; // Cudd_bddAnd, Cudd_bddOr
    assert_eq!(maj.count_minterm(3)?, 4.0); // Cudd_CountMinterm
    let ex = maj.exist_abstract(&x[0])?; // Cudd_bddExistAbstract
    assert!(ex == &x[1] | &x[2]); // canonical: same function, same node
    mgr.reduce_heap(CUDD_REORDER_SIFT, 0)?; // Cudd_ReduceHeap
    println!("majority: {} nodes", maj.node_count()); // Cudd_DagSize
    Ok(()) // no Cudd_RecursiveDeref or Cudd_Quit: dropping does both
}
