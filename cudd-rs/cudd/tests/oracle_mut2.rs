//! V-mut2: tests for the gaps found by the second mutation study
//! (`verif/MUTATION_REPORT.md`, "Round 2, 2026-12-14"). Each test names the
//! surviving mutant(s) it kills.

mod common;

use common::*;
use cudd::{CuddErrorType, DdManager, DdNode};

fn no_oom(_: usize) {}

/// N009 (`cuddSlowTableGrowth`, `cacheSlack = -(cacheSlots + 1)` with the
/// minus dropped). When the node arena is full, the garbage collection frees
/// nothing and the stash is released, `cuddAllocNode` calls
/// `cuddSlowTableGrowth`, which stops the computed table from growing:
/// `maxCacheHard = cacheSlots - 1` and `cacheSlack = -(cacheSlots + 1)`, so
/// `Cudd_ReadMaxCache` (= 2 * cacheSlots + cacheSlack) is `cacheSlots - 1`.
/// C reaches this path only when `malloc` fails; the port's arena limit
/// (`fault_limit_arena`) takes the same path.
#[test]
fn slow_table_growth_after_the_stash_is_released() {
    let old = cudd::cudd::api::install_out_of_memory_handler(no_oom);
    let mut dd = DdManager::init(24, 0, 256, 4096, 0).unwrap();
    dd.register_out_of_memory_callback(no_oom);
    dd.fault_limit_arena(Some(2));
    let vars: Vec<DdNode> = (0..24).map(|i| dd.bdd_ith_var(i).unwrap()).collect();
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut kept = Vec::new();
    let mut f = dd.read_logic_zero();
    dd.ref_(f);
    let failed = loop {
        let a = vars[rng.below(24)];
        let b = vars[rng.below(24)];
        let Some(p) = dd.bdd_and(a, b.not()) else { break true };
        dd.ref_(p);
        let Some(g) = dd.bdd_xor(f, p) else {
            dd.recursive_deref(p);
            break true;
        };
        dd.ref_(g);
        dd.recursive_deref(p);
        kept.push(f);
        f = g;
        if kept.len() > 100_000 {
            break false;
        }
    };
    assert!(failed, "the arena limit was never reached");
    assert_eq!(dd.read_error_code(), CuddErrorType::MemoryOut);
    let slots = dd.read_cache_slots();
    assert_eq!(dd.read_max_cache_hard(), slots - 1, "maxCacheHard after cuddSlowTableGrowth");
    assert_eq!(dd.read_max_cache(), slots - 1, "Cudd_ReadMaxCache after cuddSlowTableGrowth");
    dd.fault_limit_arena(None);
    dd.clear_error_code();
    dd.recursive_deref(f);
    for k in kept {
        dd.recursive_deref(k);
    }
    assert_eq!(dd.check_zero_ref(), 0);
    assert_invariants(&mut dd);
    cudd::cudd::api::install_out_of_memory_handler(old);
}
