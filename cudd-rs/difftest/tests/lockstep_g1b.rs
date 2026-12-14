//! Lockstep differential runs of the G1b operations against the C library.
//!
//! Seeds and lengths can be changed without editing the test:
//! `CUDD_DIFFTEST_SALT` (added to every seed, default 0) and
//! `CUDD_DIFFTEST_SCALE` (multiplies the number of steps, default 1).

use difftest::ops_g1b::{clipping_semantic, closest_cube_semantic, min_hamming_semantic, run_g1b, G1bStats};

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn salt() -> u64 {
    env_u64("CUDD_DIFFTEST_SALT", 0)
}

fn scale() -> usize {
    env_u64("CUDD_DIFFTEST_SCALE", 1) as usize
}

fn report(name: &str, seeds: usize, steps: usize, st: &G1bStats) {
    eprintln!("{}: {} seeds x {} steps", name, seeds, steps);
    for (k, v) in &st.ops {
        eprintln!(
            "  {:24} applied {:6}  node results {:6}  scalar results {:6}  skipped {:5}",
            k, v.0, v.1, v.2, v.3
        );
    }
    eprintln!(
        "  MinHammingDist: {} cache-independent (exact), {} cache-dependent (set), {} of these C != Rust",
        st.mhd_exact, st.mhd_set, st.mhd_differ
    );
    if st.tree_print_skipped > 0 {
        eprintln!("  group-tree prints skipped (C assertion mtrGroup.c:648): {}", st.tree_print_skipped);
    }
    assert!(st.mhd_exact > 0, "{}: no cache-independent MinHammingDist call", name);
}

#[test]
fn lockstep_g1b_10_vars() {
    let (salt, scale) = (salt(), scale());
    let mut total = G1bStats::default();
    let seeds = 30;
    let steps = 1500 * scale;
    for seed in 1..=seeds as u64 {
        let cfg = difftest::RunConfig::new(seed + salt * 1000, steps);
        match run_g1b(&cfg, 40) {
            Ok((_, st)) => total.merge(&st),
            Err(m) => panic!("{}", m),
        }
    }
    report("lockstep_g1b_10_vars", seeds, steps, &total);
}

#[test]
fn lockstep_g1b_permuted_order() {
    // Variables created at random levels (NewVarAtLevel): non-identity orders.
    let (salt, scale) = (salt(), scale());
    let mut total = G1bStats::default();
    let seeds = 20;
    let steps = 1500 * scale;
    for seed in 500..500 + seeds as u64 {
        let mut cfg = difftest::RunConfig::new(seed + salt * 1000, steps);
        cfg.init_vars = 0;
        match run_g1b(&cfg, 50) {
            Ok((_, st)) => total.merge(&st),
            Err(m) => panic!("{}", m),
        }
    }
    report("lockstep_g1b_permuted_order", seeds, steps, &total);
}

#[test]
fn lockstep_g1b_small_tables() {
    // Small unique table and cache: frequent GC and table growth.
    let (salt, scale) = (salt(), scale());
    let seeds = 10;
    let steps = 2000 * scale;
    let mut total = G1bStats::default();
    for seed in 900..900 + seeds as u64 {
        let mut cfg = difftest::RunConfig::new(seed + salt * 1000, steps);
        cfg.unique_slots = 8;
        cfg.cache_size = 64;
        cfg.max_vars = 14;
        cfg.pool_max = 80;
        match run_g1b(&cfg, 45) {
            Ok((rs, st)) => {
                if let Some(d) = rs.diverged_at {
                    eprintln!("seed {}: keys/dead soft after cache divergence at step {}", cfg.seed, d);
                }
                total.merge(&st)
            }
            Err(m) => panic!("{}", m),
        }
    }
    report("lockstep_g1b_small_tables", seeds, steps, &total);
}

#[test]
fn clipping_bounds_both_sides() {
    let (salt, scale) = (salt(), scale());
    let (total, same) = clipping_semantic(77 + salt, 20 * scale, 9).unwrap_or_else(|e| panic!("{}", e));
    eprintln!("clipping: {} cases, {} identical C/Rust results", total, same);
}

#[test]
fn closest_cube_both_sides() {
    let (salt, scale) = (salt(), scale());
    let (total, same) = closest_cube_semantic(91 + salt, 25 * scale, 9).unwrap_or_else(|e| panic!("{}", e));
    eprintln!("closest cube: {} cases, {} identical C/Rust cubes", total, same);
}

#[test]
fn min_hamming_dist_model() {
    // The C result can depend on its local hash table (addresses); both
    // the exact and the set-valued comparison must be exercised.
    let (salt, scale) = (salt(), scale());
    let st = min_hamming_semantic(4242 + salt, 40 * scale, 10).unwrap_or_else(|e| panic!("{}", e));
    eprintln!(
        "MinHammingDist model: {} cache-independent (exact), {} cache-dependent (set), {} of these C != Rust",
        st.mhd_exact, st.mhd_set, st.mhd_differ
    );
    assert!(st.mhd_exact > 0, "no cache-independent MinHammingDist call");
    assert!(st.mhd_set > 0, "no cache-dependent MinHammingDist call");
}
