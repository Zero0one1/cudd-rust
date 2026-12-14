//! Lockstep differential runs of the G5 operations against the C library.
//!
//! Seeds and lengths can be changed without editing the test:
//! `CUDD_DIFFTEST_SALT` (added to every seed, default 0) and
//! `CUDD_DIFFTEST_SCALE` (multiplies the number of steps, default 1).

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn salt() -> u64 {
    env_u64("CUDD_DIFFTEST_SALT", 0)
}

fn scale() -> usize {
    env_u64("CUDD_DIFFTEST_SCALE", 1) as usize
}

#[test]
fn lockstep_g5_10_vars() {
    let (salt, scale) = (salt(), scale());
    for seed in 1..=30u64 {
        let cfg = difftest::RunConfig::new(seed + salt * 1000, 1500 * scale);
        if let Err(m) = difftest::ops_g5::run_g5(&cfg, 40) {
            panic!("{}", m);
        }
    }
}

#[test]
fn lockstep_g5_16_vars_small_tables() {
    // More variables (sampled truth tables, exact DagSize and counters) and
    // tiny unique table and cache, so that GC and table resizing happen
    // inside the G5 operations.
    let (salt, scale) = (salt(), scale());
    for seed in 100..=115u64 {
        let mut cfg = difftest::RunConfig::new(seed + salt * 1000, 1500 * scale);
        cfg.max_vars = 16;
        cfg.unique_slots = 16;
        cfg.cache_size = 64;
        match difftest::ops_g5::run_g5(&cfg, 50) {
            Ok((rs, _)) => {
                if let Some(d) = rs.diverged_at {
                    eprintln!("seed {}: keys/dead soft after cache divergence at step {}", cfg.seed, d);
                }
            }
            Err(m) => panic!("{}", m),
        }
    }
}

#[test]
fn lockstep_g5_coverage() {
    // Every G5 operation must actually be exercised, with node results.
    let mut total = difftest::ops_g5::G5Stats::default();
    for seed in 7000..7010u64 {
        let cfg = difftest::RunConfig::new(seed + salt() * 1000, 1000);
        match difftest::ops_g5::run_g5(&cfg, 60) {
            Ok((_, s)) => total.merge(&s),
            Err(m) => panic!("{}", m),
        }
    }
    for (name, v) in &total.per_op {
        eprintln!(
            "{:22} runs {:5} nodes {:5} null {:4} scalars {:5} components {:5} stderr {:4} changed {:5}",
            name, v[0], v[1], v[2], v[3], v[4], v[5], v[6]
        );
    }
    assert_eq!(total.per_op.len(), difftest::ops_g5::G5_OP_COUNT, "some G5 operation never ran");
    for (name, v) in &total.per_op {
        assert!(v[1] + v[3] + v[4] > 0, "{} produced nothing to compare", name);
    }
}
