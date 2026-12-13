//! Runs the G3-add differential tests (ADDs and the BDD/ADD bridge).
//!
//! Usage: `difftest_g3 [SEED [STEPS [COUNT [NVARS]]]] [-v]` runs seeds
//! SEED..SEED+COUNT with STEPS operations each (defaults: 1, 1000, 1,
//! 5 + seed % 4).

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "-v");
    let nums: Vec<u64> = args.iter().filter(|a| *a != "-v").map(|a| a.parse().expect("numeric argument")).collect();
    let seed = nums.first().copied().unwrap_or(1);
    let steps = nums.get(1).copied().unwrap_or(1000) as usize;
    let count = nums.get(2).copied().unwrap_or(1);
    let mut failed = 0;
    for s in seed..seed + count {
        let cfg = difftest::ops_g3::G3Config {
            seed: s,
            steps,
            nvars: nums.get(3).map(|&n| n as usize).unwrap_or(5 + (s % 4) as usize),
            check_every: 100,
            verbose,
            exact: s % 2 == 0,
        };
        match difftest::ops_g3::run_g3(&cfg) {
            Ok(st) => {
                let fc = st.final_counters.unwrap();
                println!(
                    "seed {} ok ({}): {} steps, {} node results ({} NULL), keys {} dead {} slots {} gcs {}, keys/dead divergences {}",
                    s,
                    if cfg.exact { "exact" } else { "live" },
                    st.steps,
                    st.node_results,
                    st.null_results,
                    fc.keys,
                    fc.dead,
                    fc.slots,
                    fc.garbage_collections,
                    st.counter_divergences
                );
            }
            Err(m) => {
                println!("MISMATCH {}", m);
                failed += 1;
            }
        }
    }
    if failed > 0 {
        std::process::exit(1);
    }
}
