//! V-stress regime 3: time limits (`Cudd_SetTimeLimit`) with a timeout
//! handler, on both sides. Where an operation stops depends on the clock,
//! so C and Rust are not compared step by step; instead each side is checked
//! with oracles:
//! * a failed operation reports `CUDD_TIMEOUT_EXPIRED` (the handler is
//!   called by most API functions, but not all: `Cudd_BddToAdd`, for
//!   instance, never calls it, cuddBridge.c:318; the port does the same);
//! * after releasing everything, `Cudd_CheckZeroRef` is 0 and
//!   `Cudd_DebugCheck` passes (only the known C `cuddUniqueConst` drift is
//!   tolerated);
//! * with the limit lifted, the workload is run again in the same manager
//!   and its outputs (minterm counts and 64 sampled evaluations) equal those
//!   of an undisturbed run, which are equal on both sides.
//!
//! Also with automatic reordering, so that limits expire inside reorderings.
//! Seeds: `CUDD_DIFFTEST_SALT`; sizes: `CUDD_STRESS_SCALE`.

use cudd::CuddReorderingType as M;
use difftest::stress::dd::{CDd, Dd, RDd};
use difftest::stress::regimes::*;
use difftest::stress::{salt, scale, seed};

fn workloads() -> Vec<String> {
    let s = seed(31);
    let mut w = vec![
        "mult:7".to_string(),
        "adder-bad:11".to_string(),
        "queens:6".to_string(),
        format!("cnf:26:90:3:8:{}", s % 1000),
        format!("mixed:10:300:{}", s % 100_000),
    ];
    if scale() > 1 {
        w.push("mult:9".to_string());
        w.push("queens:7".to_string());
        w.push(format!("cnf:34:130:3:10:{}", seed(32) % 1000));
    }
    w
}

/// Runs every workload under several limits on side `D`; returns
/// (runs, runs that timed out, handler calls).
fn sweep<D: Dd>(autodyn: Option<(M, u32)>) -> (usize, usize, u64) {
    let (mut runs, mut timeouts, mut calls) = (0, 0, 0);
    for (j, w) in workloads().iter().enumerate() {
        let fs = seed(40 + j as u64);
        let reference = reference_fingerprint::<D>(w, fs);
        for ms in [0u64, 1, 3, 10, 30] {
            let o = timeout_run::<D>(w, ms, autodyn, fs)
                .unwrap_or_else(|e| panic!("{} {} {}ms {:?} (salt {}): {}", D::NAME, w, ms, autodyn, salt(), e));
            assert_eq!(o.fingerprint, reference, "{} {} {}ms {:?}: retry differs", D::NAME, w, ms, autodyn);
            if o.fail.is_some() {
                timeouts += 1;
            }
            calls += o.handler_calls;
            runs += 1;
        }
    }
    (runs, timeouts, calls)
}

#[test]
fn reference_runs_agree() {
    for (j, w) in workloads().iter().enumerate() {
        let fs = seed(40 + j as u64);
        assert_eq!(reference_fingerprint::<CDd>(w, fs), reference_fingerprint::<RDd>(w, fs), "{}", w);
        assert_eq!(reference_summary::<CDd>(w), reference_summary::<RDd>(w), "{}", w);
    }
}

#[test]
fn time_limits_c() {
    let (runs, t, calls) = sweep::<CDd>(None);
    eprintln!("time_limits_c: {} runs, {} timed out, {} handler calls", runs, t, calls);
    assert!(t > 0);
    assert!(calls > 0);
}

#[test]
fn time_limits_rust() {
    let (runs, t, calls) = sweep::<RDd>(None);
    eprintln!("time_limits_rust: {} runs, {} timed out, {} handler calls", runs, t, calls);
    assert!(t > 0);
    assert!(calls > 0);
}

#[test]
fn time_limits_with_autodyn_c() {
    let (runs, t, calls) = sweep::<CDd>(Some((M::Sift, 60)));
    eprintln!("time_limits_with_autodyn_c: {} runs, {} timed out, {} handler calls", runs, t, calls);
    assert!(t > 0);
    assert!(calls > 0);
}

#[test]
fn time_limits_with_autodyn_rust() {
    let (runs, t, calls) = sweep::<RDd>(Some((M::Sift, 60)));
    eprintln!("time_limits_with_autodyn_rust: {} runs, {} timed out, {} handler calls", runs, t, calls);
    assert!(t > 0);
    assert!(calls > 0);
}
