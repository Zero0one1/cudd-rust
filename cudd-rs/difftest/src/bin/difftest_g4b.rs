//! ZDD reordering (G4b) differential tests against C.
//!
//! Usage: `difftest_g4b [SEED [COUNT [STEPS [REORDER_PCT]]]] [-v]`
//! (defaults 1, 1, 400, 25). Seeds are shifted by `CUDD_DIFFTEST_SALT`.

use difftest::ops_g4b::{run_reorder, G4bConfig};
use difftest::ops_g4a::salt;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "-v");
    let nums: Vec<u64> = args.iter().filter(|a| *a != "-v").map(|a| a.parse().expect("numeric argument")).collect();
    let seed = nums.first().copied().unwrap_or(1) + salt();
    let count = nums.get(1).copied().unwrap_or(1);
    let steps = nums.get(2).copied().unwrap_or(400) as usize;
    let pct = nums.get(3).copied().unwrap_or(25) as usize;
    let mut failed = 0;
    let mut tot = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0u32, 0usize);
    for s in seed..seed + count {
        match run_reorder(&G4bConfig { seed: s, steps, verbose, reorder_pct: pct }) {
            Ok(st) => {
                if verbose || count <= 20 {
                    println!("g4b seed {} ok: {:?}", s, st);
                }
                tot.0 += st.steps;
                tot.1 += st.reorder_ops;
                tot.2 += st.reduce_heap;
                tot.3 += st.order_changes;
                tot.4 += st.shuffles;
                tot.5 += st.align_checks;
                tot.6 += st.reorderings;
                tot.7 += st.zdd_checks;
            }
            Err(m) => {
                println!("MISMATCH {}", m);
                failed += 1;
            }
        }
    }
    println!(
        "g4b: {} seeds, {} steps, {} reorder ops ({} zddReduceHeap, {} order changes, {} shuffles, {} realignments), {} reorderings counted, {} ZDD comparisons, {} failed",
        count, tot.0, tot.1, tot.2, tot.3, tot.4, tot.5, tot.6, tot.7, failed
    );
    if failed > 0 {
        std::process::exit(1);
    }
}
