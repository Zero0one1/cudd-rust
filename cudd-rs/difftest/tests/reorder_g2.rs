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
        total.printouts += s.printouts;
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

#[test]
fn random() {
    method_sweep(R::Random, 20, false);
}

#[test]
fn random_pivot() {
    method_sweep(R::RandomPivot, 20, false);
}

#[test]
fn group_sift_all_checks() {
    use cudd::CuddAggregationType as A;
    for (k, gc) in [A::GroupCheck7, A::GroupCheck5, A::NoCheck].into_iter().enumerate() {
        let mut total = ReorderStats::default();
        for seed in seeds(15) {
            let mut cfg = ReorderConfig::new(seed + k as u64, R::GroupSift);
            cfg.nvars = 6 + (seed % 7) as u32;
            cfg.params.groupcheck = Some(gc);
            cfg.params.recomb = Some([0, 10, -20][(seed % 3) as usize]);
            cfg.params.symmviolation = Some([0, 10, 40][(seed % 3) as usize]);
            cfg.params.arcviolation = Some([0, 10, 40][((seed / 3) % 3) as usize]);
            let s = check(&cfg);
            total.order_changes += s.order_changes;
            total.reorders += s.reorders;
        }
        eprintln!("GroupSift {:?}: {:?}", gc, total);
        assert!(total.order_changes > 0);
    }
}

/// Random group trees (MakeTreeNode), fixed and free, nested.
fn random_groups(seed: u64, nvars: u32) -> Vec<Group> {
    let mut rng = difftest::Rng::new(seed ^ 0xabcdef);
    let mut groups = Vec::new();
    let mut low = 0u32;
    while low + 1 < nvars {
        let size = 1 + rng.below(4) as u32;
        let size = size.min(nvars - low);
        if size >= 2 {
            groups.push(Group { low, size, fixed: rng.below(4) == 0 });
            if size >= 3 && rng.below(2) == 0 {
                groups.push(Group { low, size: 2, fixed: false });
            }
        }
        low += size;
    }
    if rng.below(3) == 0 {
        // A group that extends past the existing variables.
        groups.push(Group { low: nvars, size: 3, fixed: false });
    }
    groups
}

fn grouped_sweep(method: R, nseeds: usize) {
    let mut total = ReorderStats::default();
    for seed in seeds(nseeds) {
        let mut cfg = ReorderConfig::new(seed, method);
        cfg.nvars = 6 + (seed % 7) as u32;
        cfg.params.groups = random_groups(seed, cfg.nvars);
        cfg.shuffle = seed % 2 == 0;
        // Groups past the initial variables: create those variables first.
        let top = cfg.params.groups.iter().map(|g| g.low + g.size).max().unwrap_or(0);
        if top > cfg.nvars {
            cfg.extra_vars = top - cfg.nvars;
            cfg.extra_at_level = seed % 3 == 0;
        }
        let s = check(&cfg);
        total.order_changes += s.order_changes;
        total.reorders += s.reorders;
        total.shuffles += s.shuffles;
        total.printouts += s.printouts;
    }
    eprintln!("grouped {:?}: {:?}", method, total);
}

#[test]
fn grouped_sift_and_group_sift() {
    grouped_sweep(R::Sift, 20);
    grouped_sweep(R::GroupSift, 20);
    grouped_sweep(R::SiftConverge, 10);
    grouped_sweep(R::Random, 10);
}

#[test]
fn lazy_sift() {
    let mut total = ReorderStats::default();
    for seed in seeds(25) {
        let mut cfg = ReorderConfig::new(seed, R::LazySift);
        cfg.nvars = 6 + 2 * (seed % 4) as u32;
        let mut rng = difftest::Rng::new(seed);
        // Pair variable 2i with 2i+1 (as present/next state variables).
        for i in 0..(cfg.nvars as i32 / 2) {
            let g = rng.below(4) as u8;
            cfg.params.lazy.push(LazyAttr { index: 2 * i, pair: 2 * i + 1, group: g });
            cfg.params.lazy.push(LazyAttr { index: 2 * i + 1, pair: 2 * i, group: rng.below(4) as u8 });
        }
        let s = check(&cfg);
        total.order_changes += s.order_changes;
        total.reorders += s.reorders;
    }
    eprintln!("LazySift: {:?}", total);
}

#[test]
fn sift_parameters() {
    let mut total = ReorderStats::default();
    for seed in seeds(25) {
        let mut cfg = ReorderConfig::new(seed, if seed % 2 == 0 { R::Sift } else { R::SiftConverge });
        cfg.nvars = 6 + (seed % 7) as u32;
        cfg.params.sift_max_var = Some(1 + (seed % 6) as i32);
        cfg.params.sift_max_swap = Some([1, 5, 20, 1000][(seed % 4) as usize]);
        cfg.params.max_growth = Some([1.0, 1.05, 1.2, 2.0][((seed / 4) % 4) as usize]);
        cfg.params.reord_cycle = Some((seed % 3) as i32);
        cfg.params.max_growth_alt = Some(1.5);
        if seed % 5 == 0 {
            cfg.params.bind = vec![0, 2];
        }
        let s = check(&cfg);
        total.order_changes += s.order_changes;
        total.reorders += s.reorders;
    }
    eprintln!("sift parameters: {:?}", total);
}

#[test]
#[ignore]
fn debug_groups() {
    let seed: u64 = std::env::var("G2_SEED").unwrap().parse().unwrap();
    let nvars = 6 + (seed % 7) as u32;
    eprintln!("nvars {} groups {:?}", nvars, random_groups(seed, nvars));
}

#[test]
fn window() {
    for m in [R::Window2, R::Window3, R::Window4, R::Window2Conv, R::Window3Conv, R::Window4Conv] {
        method_sweep(m, 15, false);
    }
}

#[test]
fn group_sift_conv() {
    method_sweep(R::GroupSiftConv, 15, false);
    grouped_sweep(R::GroupSiftConv, 10);
    grouped_sweep(R::Window3, 10);
}

#[test]
fn symm_sift() {
    method_sweep(R::SymmSift, 25, true);
    method_sweep(R::SymmSiftConv, 20, false);
    grouped_sweep(R::SymmSift, 10);
}

#[test]
fn autodyn_other_methods() {
    autodyn_sweep(R::SymmSift, 8);
    autodyn_sweep(R::GroupSift, 8);
    autodyn_sweep(R::Window3Conv, 6);
    autodyn_sweep(R::RandomPivot, 6);
}

#[test]
fn linear_sift() {
    method_sweep(R::Linear, 25, true);
    method_sweep(R::LinearConverge, 15, false);
    autodyn_sweep(R::Linear, 6);
}

/// Simulated annealing: every move is chosen with `Cudd_Random`, so the
/// final order only matches C if the RNG and the acceptance tests do.
#[test]
fn annealing() {
    method_sweep(R::Annealing, 15, true);
    autodyn_sweep(R::Annealing, 4);
}

/// Genetic algorithm with the default and user-specified population size
/// and number of crossovers (both drive `Cudd_Random`-based choices).
#[test]
fn genetic() {
    method_sweep(R::Genetic, 12, true);
    let mut total = ReorderStats::default();
    for seed in seeds(12) {
        let mut cfg = ReorderConfig::new(seed, R::Genetic);
        cfg.nvars = 5 + (seed % 6) as u32;
        // A population smaller than the number of variables makes C's
        // roulette read `wheel[numvars-1]` past the array (UB), so stay at
        // or above `nvars`.
        cfg.params.population = Some(cfg.nvars as i32 + [0, 2, 9, 30][(seed % 4) as usize]);
        cfg.params.xovers = Some([1, 3, 10, 50][((seed / 4) % 4) as usize]);
        let s = check(&cfg);
        total.order_changes += s.order_changes;
        total.reorders += s.reorders;
    }
    eprintln!("genetic with parameters: {:?}", total);
    assert!(total.order_changes > 0);
    autodyn_sweep(R::Genetic, 3);
}

/// Exact reordering (exponential, so small variable counts).
#[test]
fn exact() {
    let mut total = ReorderStats::default();
    for seed in seeds(15) {
        let mut cfg = ReorderConfig::new(seed, R::Exact);
        cfg.nvars = 3 + (seed % 7) as u32;
        cfg.shuffle = seed % 2 == 0;
        let s = check(&cfg);
        total.reorders += s.reorders;
        total.order_changes += s.order_changes;
        total.functions_checked += s.functions_checked;
        total.shuffles += s.shuffles;
    }
    eprintln!("Exact: {:?}", total);
    assert!(total.order_changes > 0);
    autodyn_sweep(R::Exact, 3);
}
