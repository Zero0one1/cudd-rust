//! `cargo test -p difftest --test lockstep_g3`: G3-add (ADD and bridge)
//! lockstep runs against the C library.
//!
//! Env `CUDD_DIFFTEST_SALT` (default 0) shifts the seeds; env
//! `CUDD_DIFFTEST_SCALE` (default 1) multiplies the number of steps.

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

#[test]
fn lockstep_g3_seeds() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1) as usize;
    let mut total = 0;
    for seed in 1..=30u64 {
        let cfg = difftest::ops_g3::G3Config {
            seed: seed + salt.wrapping_mul(1_000_003),
            steps: 1000 * scale,
            nvars: 5 + (seed % 4) as usize,
            check_every: 100,
            verbose: false,
            exact: seed % 2 == 0,
        };
        match difftest::ops_g3::run_g3(&cfg) {
            Ok(st) => total += st.node_results,
            Err(m) => panic!("{}", m),
        }
    }
    eprintln!("G3 lockstep: 30 seeds, {} node results compared", total);
}
