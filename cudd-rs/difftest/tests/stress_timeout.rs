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
//! Then the retry starts from whatever order the interrupted run left, which
//! is not the reference run's order (that one never reorders). Outputs that
//! depend on the order are not determined by the workload alone: the
//! `mixed` workload's `Cudd_bddConstrain`/`Cudd_bddRestrict` results (and
//! everything computed from them, `Vm::order_dep`), and whether a limit
//! operation (`Cudd_bddAndLimit` and the abstraction limits) succeeds. So
//! under autodyn "retry == reference" holds only for the order-independent
//! outputs; the order-dependent ones (and a `CUDD_TOO_MANY_NODES` retry
//! failure) are checked in lockstep instead: C's retry against Rust's retry,
//! whenever both retries start from the same state (same failing step, same
//! counters, order and reordering threshold). Where a run stops is
//! clock-dependent, and so is its order even without a timeout: sifting
//! stops early, and turns autodyn off, once the time limit has passed
//! (cuddReorder.c:492). The lockstep test therefore adds a 60 s limit, which
//! never expires, so that every workload is compared at least once.
//! Without autodyn the order never changes, so every output is compared
//! with the reference. Marks spread to nearly all of `mixed`'s outputs, so
//! `mixed-canon` (the same stream with xor/or in place of constrain and
//! restrict) keeps the reference oracle on a mixed workload under autodyn.
//! Seeds: `CUDD_DIFFTEST_SALT`; sizes: `CUDD_STRESS_SCALE`.

use cudd::CuddReorderingType as M;
use difftest::stress::dd::{CDd, Dd, RDd};
use difftest::stress::regimes::TimeoutOutcome;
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
        format!("mixed-canon:10:300:{}", s % 100_000),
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
            check_retry(&o, &reference, autodyn.is_some(), &format!("{} {} {}ms {:?}", D::NAME, w, ms, autodyn));
            if o.fail.is_some() {
                timeouts += 1;
            }
            calls += o.handler_calls;
            runs += 1;
        }
    }
    (runs, timeouts, calls)
}

/// The retry against the reference: every output without autodyn; the
/// order-independent ones with autodyn (see the module documentation).
fn check_retry(o: &TimeoutOutcome, reference: &[String], autodyn: bool, what: &str) {
    if !autodyn {
        assert!(o.retry_fail.is_none(), "{} (salt {}): retry failed {:?}", what, salt(), o.retry_fail);
        assert_eq!(o.fingerprint, reference, "{} (salt {}): retry differs", what, salt());
        return;
    }
    if o.retry_fail.is_some() {
        return;
    }
    assert_eq!(o.fingerprint.len(), reference.len(), "{} (salt {}): number of outputs", what, salt());
    for (i, (f, r)) in o.fingerprint.iter().zip(reference).enumerate() {
        if !o.order_dep[i] {
            assert_eq!(f, r, "{} (salt {}): retry differs at order-independent output {}", what, salt(), i);
        }
    }
}

/// Lockstep under autodyn: C and Rust from the same seed and limit; when
/// both retries start from the same state, they must agree on everything
/// (order-dependent outputs and retry failures included).
#[test]
fn time_limits_with_autodyn_lockstep() {
    let (mut runs, mut same, mut dep_compared) = (0, 0, 0);
    for (j, w) in workloads().iter().enumerate() {
        let fs = seed(40 + j as u64);
        let reference = reference_fingerprint::<CDd>(w, fs);
        for ms in [0u64, 1, 3, 10, 30, 60_000] {
            let a = Some((M::Sift, 60));
            let what = format!("{} {}ms", w, ms);
            let c = timeout_run::<CDd>(w, ms, a, fs).unwrap_or_else(|e| panic!("{} (salt {}): {}", what, salt(), e));
            let r = timeout_run::<RDd>(w, ms, a, fs).unwrap_or_else(|e| panic!("{} (salt {}): {}", what, salt(), e));
            check_retry(&c, &reference, true, &format!("C {}", what));
            check_retry(&r, &reference, true, &format!("Rust {}", what));
            runs += 1;
            if std::env::var_os("CUDD_STRESS_VERBOSE").is_some() {
                eprintln!("{}: order-dependent {:?}", what, c.order_dep.iter().map(|&d| d as u8).collect::<Vec<_>>());
                eprintln!("{}:\n  C    {}\n  Rust {}", what, c.state, r.state);
            }
            assert!(ms < 60_000 || c.state == r.state, "{} (salt {}): start states differ:\n  C    {}\n  Rust {}", what, salt(), c.state, r.state);
            if c.state == r.state {
                same += 1;
                assert_eq!(c.retry_fail, r.retry_fail, "{} (salt {}): retry failures differ", what, salt());
                assert_eq!(c.order_dep, r.order_dep, "{} (salt {}): order-dependence marks", what, salt());
                assert_eq!(c.fingerprint, r.fingerprint, "{} (salt {}): retries differ (same start state {})", what, salt(), c.state);
                dep_compared += c.order_dep.iter().filter(|&&d| d).count();
            }
        }
    }
    eprintln!(
        "time_limits_with_autodyn_lockstep: {} runs, {} with equal start states, {} order-dependent outputs compared",
        runs, same, dep_compared
    );
    assert!(same >= workloads().len() && dep_compared > 0);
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
