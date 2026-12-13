//! Runs differential tests between the C and Rust CUDD.
//!
//! Usage: `difftest [SEED [STEPS [COUNT [MAXVARS [POOLMAX [SLOTS [CACHE]]]]]]] [-v]`
//! runs seeds SEED..SEED+COUNT with STEPS operations each (defaults: 1, 2000,
//! 1, 10, 48, 256, 262144). SLOTS and CACHE are the `Cudd_Init` table sizes.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "-v");
    let nums: Vec<u64> = args.iter().filter(|a| *a != "-v").map(|a| a.parse().expect("numeric argument")).collect();
    let seed = nums.first().copied().unwrap_or(1);
    let steps = nums.get(1).copied().unwrap_or(2000) as usize;
    let count = nums.get(2).copied().unwrap_or(1);
    let mut failed = 0;
    for s in seed..seed + count {
        let mut cfg = difftest::RunConfig::new(s, steps);
        cfg.verbose = verbose;
        if let Some(&mv) = nums.get(3) {
            cfg.max_vars = mv as usize;
        }
        if let Some(&pm) = nums.get(4) {
            cfg.pool_max = pm as usize;
        }
        if let Some(&us) = nums.get(5) {
            cfg.unique_slots = us as u32;
        }
        if let Some(&cs) = nums.get(6) {
            cfg.cache_size = cs as u32;
        }
        match difftest::run(&cfg) {
            Ok(st) => {
                let fc = st.final_counters.unwrap();
                println!(
                    "seed {} ok: {} steps, vars {} keys {} dead {} slots {} gcs {} cache {}, soft mismatches {}{}",
                    s,
                    st.steps,
                    fc.size,
                    fc.keys,
                    fc.dead,
                    fc.slots,
                    fc.garbage_collections,
                    st.final_soft.as_ref().map(|s| s.cache_slots).unwrap_or(0),
                    st.soft_mismatches,
                    match st.first_soft_mismatch {
                        Some((step, c, r)) => format!(" (first at step {}: C {:?} Rust {:?})", step, c, r),
                        None => String::new(),
                    }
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
