//! ZDD (G4a) differential tests against C.
//!
//! Usage: `difftest_g4a [SEED [STEPS [COUNT [ONESHOT_TRIALS]]]] [-v]`
//! (defaults 1, 2000, 1, 0). Seeds are shifted by `CUDD_DIFFTEST_SALT`.

use difftest::ops_g4a::{run_lockstep, run_oneshot, salt, ZConfig};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "-v");
    let nums: Vec<u64> = args.iter().filter(|a| *a != "-v").map(|a| a.parse().expect("numeric argument")).collect();
    let seed = nums.first().copied().unwrap_or(1) + salt();
    let steps = nums.get(1).copied().unwrap_or(2000) as usize;
    let count = nums.get(2).copied().unwrap_or(1);
    let oneshot = nums.get(3).copied().unwrap_or(0) as usize;
    let mut failed = 0;
    let (mut z, mut b, mut sc, mut total) = (0, 0, 0, 0);
    let mut diverged = Vec::new();
    for s in seed..seed + count {
        match run_lockstep(&ZConfig { seed: s, steps, verbose, check_every: 100 }) {
            Ok(st) => {
                let fc = st.final_counters.clone().unwrap();
                if verbose || count <= 20 {
                    println!(
                        "zdd seed {} ok: mult {} nb {} steps {} (zdd {} bdd {} scalar {}), keysZ {} deadZ {} keys {} gcs {}",
                        s, st.mult, st.nb, st.steps, st.zdd_results, st.bdd_results, st.scalars, fc.keys_z, fc.dead_z,
                        fc.keys, fc.gcs
                    );
                }
                if let Some(d) = st.diverged_at {
                    diverged.push((s, d));
                }
                z += st.zdd_results;
                b += st.bdd_results;
                sc += st.scalars;
                total += st.steps;
            }
            Err(m) => {
                println!("MISMATCH {}", m);
                failed += 1;
            }
        }
    }
    println!(
        "lockstep: {} seeds, {} steps, {} ZDD results, {} BDD results, {} scalar/print results, {} failed",
        count, total, z, b, sc, failed
    );
    println!(
        "address-dependent keys/dead divergence (cache stats differed, live counts equal) in {} seeds (seed, step): {:?}",
        diverged.len(),
        diverged
    );
    if oneshot > 0 {
        match run_oneshot(seed, oneshot) {
            Ok(st) => println!("oneshot: {:?}", st),
            Err(m) => {
                println!("ONESHOT MISMATCH {}", m);
                failed += 1;
            }
        }
    }
    if failed > 0 {
        std::process::exit(1);
    }
}
