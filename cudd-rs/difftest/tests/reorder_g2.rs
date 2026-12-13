//! G2 differential tests: `Cudd_ReduceHeap` / `Cudd_ShuffleHeap` / automatic
//! reordering against the C library. Seeds: `CUDD_DIFFTEST_SALT`; sizes:
//! `CUDD_DIFFTEST_SCALE`.

use cudd::CuddReorderingType as R;
use difftest::ops_g2::*;

fn seeds(n: usize) -> impl Iterator<Item = u64> {
    let salt = salt();
    (1..=(n * scale()) as u64).map(move |s| s.wrapping_mul(1_000_003).wrapping_add(salt.wrapping_mul(7919)))
}

fn check(cfg: &ReorderConfig) -> ReorderStats {
    match run_reorder(cfg) {
        Ok(s) => s,
        Err(e) => panic!("{}", e),
    }
}

fn method_sweep(method: R, nseeds: usize, shuffle: bool) {
    let mut total = ReorderStats::default();
    for seed in seeds(nseeds) {
        let mut cfg = ReorderConfig::new(seed, method);
        cfg.nvars = 6 + (seed % 7) as u32;
        cfg.shuffle = shuffle;
        let s = check(&cfg);
        total.reorders += s.reorders;
        total.order_changes += s.order_changes;
        total.functions_checked += s.functions_checked;
        total.shuffles += s.shuffles;
    }
    eprintln!("{:?}: {:?}", method, total);
    assert!(total.order_changes > 0, "{:?} never changed the order", method);
}

#[test]
fn sift() {
    method_sweep(R::Sift, 30, true);
}

#[test]
fn sift_converge() {
    method_sweep(R::SiftConverge, 20, false);
}

fn autodyn_sweep(method: R, nseeds: usize) {
    let mut reorders = 0;
    let mut steps = 0;
    for seed in seeds(nseeds) {
        let cfg = AutodynConfig {
            seed,
            nvars: 4 + (seed % 5) as u32,
            max_vars: 12,
            steps: 600,
            method,
            next_reordering: 40 + (seed % 60) as u32,
            params: ReorderParams::default(),
            pool_max: 40,
        };
        match run_autodyn(&cfg) {
            Ok(s) => {
                reorders += s.reorders;
                steps += s.ops;
            }
            Err(e) => panic!("{}", e),
        }
    }
    eprintln!("autodyn {:?}: {} reorderings in {} steps", method, reorders, steps);
    assert!(reorders > 0);
}

#[test]
fn autodyn_sift() {
    autodyn_sweep(R::Sift, 20);
}
