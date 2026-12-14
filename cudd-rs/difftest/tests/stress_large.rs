//! V-stress regime 4 (CI size): larger structured problems, 20-40
//! variables, compared C vs Rust in one process: results
//! (`DagSize:minterms` of every output), final counters (keys, dead, GCs,
//! peak live nodes, order), CheckZeroRef/DebugCheck after release, with and
//! without automatic reordering.
//!
//! The full-size runs (10^5-10^6 nodes, time and peak RSS per side, each
//! side in its own process) use the `stress` binary:
//! `stress large-cmp <workload> <method|none> [next]` (PROGRESS.md, V-stress).
//!
//! Sizes: `CUDD_STRESS_SCALE` (each step adds one bit / one queen / ten CNF
//! variables).

use cudd::CuddReorderingType as M;
use difftest::stress::dd::{CDd, RDd};
use difftest::stress::regimes::*;
use difftest::stress::{salt, scale, seed};

fn compare(w: &str, autodyn: Option<(M, u32)>) {
    let mut spec = LimitSpec::new(w, Limit::None);
    spec.trace = false;
    spec.autodyn = autodyn;
    let c = limit_run::<CDd>(&spec);
    let r = limit_run::<RDd>(&spec);
    if let Err(e) = compare_outcomes(&c, &r) {
        panic!("{} {:?} (salt {}): {}", w, autodyn, salt(), e);
    }
    let linear = is_linear(autodyn.map(|a| a.0));
    check_outcome(&r, None, linear).unwrap_or_else(|e| panic!("{} {:?}: {}", w, autodyn, e));
    eprintln!(
        "{} {:?}: peak {} nodes, {} GCs, outputs {:?}",
        w,
        autodyn.map(|a| a.0),
        r.final_counters.peak_node_count,
        r.final_counters.garbage_collections,
        r.retry.as_ref().map(|s| s.len())
    );
}

#[test]
fn large_without_reordering() {
    let k = scale() - 1;
    let s = seed(40);
    for w in [
        format!("adder-bad:{}", 12 + k),
        format!("mult:{}", 8 + k),
        format!("queens:{}", 6 + k.min(2)),
        format!("cnf:{}:{}:3:8:{}", 30 + 10 * k, 110 + 40 * k, s % 1000),
        format!("mixed:{}:1500:{}", 20 + 4 * k, s % 100_000),
    ] {
        compare(&w, None);
    }
}

#[test]
fn large_with_reordering() {
    let k = scale() - 1;
    let s = seed(41);
    for (w, m) in [
        (format!("adder-bad:{}", 11 + k), M::Sift),
        (format!("mult-bad:{}", 6 + k), M::SymmSift),
        (format!("cnf:{}:{}:3:8:{}", 26 + 10 * k, 90 + 40 * k, s % 1000), M::GroupSift),
        (format!("queens:{}", 5 + k.min(2)), M::Window3Conv),
    ] {
        compare(&w, Some((m, 2000)));
    }
}
