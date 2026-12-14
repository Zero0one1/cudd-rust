//! AUDITR: deterministic lockstep tests (C vs Rust) for rare paths of the
//! reordering algorithms and the group trees, found by a line-by-line audit
//! of cuddSymmetry/Linear/Group/Window/Exact/Genetic/Anneal/Reorder/Interact
//! and mtrGroup/mtrBasic. Each test targets one suspected divergence.

use difftest::ffi;
use std::os::raw::c_uint;

extern "C" {
    fn Cudd_MakeTreeNode(dd: *mut ffi::DdManager, low: c_uint, size: c_uint, type_: c_uint) -> *mut ffi::MtrNode;
}

/// `Cudd_MakeTreeNode` rejects a group whose last level `low + size - 1`
/// does not fit `MTR_MAXHIGH` (unsigned comparison in C: `size == 0`
/// wraps to `UINT_MAX`), before it creates the tree. The port compared the
/// value as `i32` against `i32::MAX`, which is never true: it created the
/// tree (and, for a huge `low`, a group past `MTR_MAXHIGH`).
#[test]
fn make_tree_node_maxhigh_check() {
    // (low, size): an empty group, and a group starting at level 2^31.
    for &(low, size) in &[(0u32, 0u32), (2, 0), (0x8000_0000, 1), (0x7fff_fffe, 3)] {
        let (c_null, c_tree) = unsafe {
            let dd = ffi::Cudd_Init(4, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
            let g = Cudd_MakeTreeNode(dd, low, size, 0);
            let t = !ffi::Cudd_ReadTree(dd).is_null();
            ffi::Cudd_Quit(dd);
            (g.is_null(), t)
        };
        let mut dd = cudd::DdManager::init(4, 0, 256, 262144, 0).unwrap();
        let g = dd.make_tree_node(low, size, 0);
        let r_tree = dd.read_tree().is_some();
        assert_eq!(
            (g.is_none(), r_tree),
            (c_null, c_tree),
            "Cudd_MakeTreeNode(low={}, size={}): (NULL, tree exists)",
            low,
            size
        );
    }
}

use cudd::{CuddAggregationType as A, CuddReorderingType as R};
use difftest::ops_g2::*;

fn seeds(n: usize, k: u64) -> impl Iterator<Item = u64> {
    let salt = salt();
    (1..=(n * scale()) as u64)
        .map(move |s| (s + 1000 * k).wrapping_mul(2_654_435_761).wrapping_add(salt.wrapping_mul(7919)))
}

const ALL_METHODS: [R; 19] = [
    R::Random,
    R::RandomPivot,
    R::Sift,
    R::SiftConverge,
    R::SymmSift,
    R::SymmSiftConv,
    R::Window2,
    R::Window3,
    R::Window4,
    R::Window2Conv,
    R::Window3Conv,
    R::Window4Conv,
    R::GroupSift,
    R::GroupSiftConv,
    R::Annealing,
    R::Genetic,
    R::Linear,
    R::LinearConverge,
    R::LazySift,
];

/// Parameters outside the ranges of `reorder_g2`: maxGrowth below 1 (every
/// sift stops after the first move that grows), siftMaxVar 0, siftMaxSwap
/// 0, symmetry/arc violation thresholds of 100% and more, recombination
/// thresholds from -100 to +1000 (GROUP_CHECK7 merges on almost every
/// second difference).
#[test]
fn extreme_parameters_all_methods() {
    let mut fails = Vec::new();
    for (k, &m) in ALL_METHODS.iter().enumerate() {
        let mut changes = 0;
        for seed in seeds(8, k as u64) {
            let mut cfg = ReorderConfig::new(seed, m);
            cfg.nvars = 5 + (seed % 8) as u32;
            cfg.rounds = 3;
            let v = (seed / 7) % 8;
            cfg.params.max_growth = Some([0.5, 0.99, 1.0, 10.0, 1.0001, 0.0, 3.0, 1.5][v as usize]);
            cfg.params.sift_max_var = Some([0, 1, 1000, 3][((seed / 3) % 4) as usize]);
            cfg.params.sift_max_swap = Some([0, 3, 1_000_000, 17][((seed / 5) % 4) as usize]);
            cfg.params.groupcheck = Some([A::GroupCheck7, A::GroupCheck5, A::NoCheck][((seed / 11) % 3) as usize]);
            cfg.params.recomb = Some([-100, 0, 100, 1000, 25][((seed / 13) % 5) as usize]);
            cfg.params.symmviolation = Some([100, 0, 1000, 50][((seed / 17) % 4) as usize]);
            cfg.params.arcviolation = Some([100, 0, 1000, 50][((seed / 19) % 4) as usize]);
            if m == R::Genetic {
                cfg.params.population = Some(cfg.nvars as i32 + [0, 1, 5][(seed % 3) as usize]);
                cfg.params.xovers = Some([0, 1, 7][((seed / 3) % 3) as usize]);
            }
            if m == R::LazySift {
                let mut rng = difftest::Rng::new(seed);
                for i in 0..(cfg.nvars as i32 / 2) {
                    cfg.params.lazy.push(LazyAttr { index: 2 * i, pair: 2 * i + 1, group: rng.below(4) as u8 });
                    cfg.params.lazy.push(LazyAttr { index: 2 * i + 1, pair: 2 * i, group: rng.below(4) as u8 });
                }
            }
            cfg.shuffle = seed % 3 == 0;
            match run_reorder(&cfg) {
                Ok(s) => changes += s.order_changes,
                Err(e) => fails.push(format!("{:?} {:?}: {}", m, cfg.params, e)),
            }
        }
        eprintln!("{:?}: {} order changes", m, changes);
    }
    assert!(fails.is_empty(), "{} failures:\n{}", fails.len(), fails.join("\n"));
}

/// Linear sifting with more than 64 variables: the linear transform matrix
/// has two words per row (`wordsPerRow > 1` in cuddInitLinear,
/// cuddXorLinear, Cudd_PrintLinear), and cuddResizeLinear runs when
/// variables are added between reorderings.
#[test]
fn linear_sifting_wide() {
    for seed in seeds(3, 77) {
        for m in [R::Linear, R::LinearConverge] {
            let mut cfg = ReorderConfig::new(seed, m);
            cfg.nvars = 62 + (seed % 5) as u32;
            cfg.extra_vars = 4;
            cfg.rounds = 3;
            cfg.ops_per_round = 120;
            cfg.pool_max = 30;
            if let Err(e) = run_reorder(&cfg) {
                panic!("{:?}: {}", m, e);
            }
        }
    }
}
