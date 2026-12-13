//! Lockstep differential runs of the G1a operations against the C library.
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
fn lockstep_g1a_10_vars() {
    let (salt, scale) = (salt(), scale());
    for seed in 1..=30u64 {
        let cfg = difftest::RunConfig::new(seed + salt * 1000, 1500 * scale);
        if let Err(m) = difftest::ops_g1a::run_g1a(&cfg, 40) {
            panic!("{}", m);
        }
    }
}

#[test]
fn lockstep_g1a_16_vars_sampled() {
    let (salt, scale) = (salt(), scale());
    for seed in 500..506u64 {
        let mut cfg = difftest::RunConfig::new(seed + salt * 1000, 2000 * scale);
        cfg.max_vars = 16;
        cfg.pool_max = 120;
        if let Err(m) = difftest::ops_g1a::run_g1a(&cfg, 35) {
            panic!("{}", m);
        }
    }
}

#[test]
fn lockstep_g1a_small_tables() {
    // Small unique table and cache: frequent GC, rehashing, cache collisions.
    let (salt, scale) = (salt(), scale());
    for seed in 900..910u64 {
        let mut cfg = difftest::RunConfig::new(seed + salt * 1000, 1500 * scale);
        cfg.unique_slots = 16;
        cfg.cache_size = 64;
        cfg.pool_max = 24;
        if let Err(m) = difftest::ops_g1a::run_g1a(&cfg, 50) {
            panic!("{}", m);
        }
    }
}

#[test]
fn lockstep_g1a_coverage() {
    // Every G1a operation must actually be exercised, with node results.
    let mut total = difftest::ops_g1a::G1aStats::default();
    for seed in 7000..7010u64 {
        let cfg = difftest::RunConfig::new(seed + salt() * 1000, 1000);
        match difftest::ops_g1a::run_g1a_stats(&cfg, 60) {
            Ok((_, s)) => total.merge(&s),
            Err(m) => panic!("{}", m),
        }
    }
    for (name, v) in &total.per_op {
        eprintln!("{:16} runs {:5} nodes {:5} null {:4} scalars {:5} components {:5}", name, v[0], v[1], v[2], v[3], v[4]);
    }
    assert_eq!(total.per_op.len(), 28, "some G1a operation never ran");
    for (name, v) in &total.per_op {
        assert!(v[1] + v[3] + v[4] > 0, "{} produced nothing to compare", name);
    }
}
