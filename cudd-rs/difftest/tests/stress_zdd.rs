//! V-stress, ZDD part (after G4b): the G4a ZDD lockstep runner (ZDD set
//! algebra, BDD operands, counts, prints, GCs; families and counters
//! compared with C after every step) under the stress configuration:
//!
//! * `zdd_autodyn_inside_operations`: automatic ZDD reordering with a low
//!   threshold, re-armed after every ZDD reordering (storm), for every
//!   method `cuddZddTreeSifting` supports; hook logs (every GC and
//!   reordering, with the ZDD order) and final checks compared;
//! * `zdd_hooks_veto`: the same with vetoing GC and reordering hooks;
//! * `zdd_memory_pressure`: node limits (`Cudd_SetMaxLive`), with and
//!   without ZDD auto-reordering.
//!
//! Operations whose preconditions a ZDD reordering breaks are skipped (the
//! G4b harness documents them, ops_g4b.rs `run_reorder`): `Cudd_zddIthVar`
//! (stale `lower`/levels after a reordering inside it), the cover
//! operations (Product, WeakDiv, WeakDivF, Complement, MakeBdd, Isop,
//! PrintCover: pairs (2i, 2i+1) must stay on adjacent levels) and the port
//! functions (same order for BDD and ZDD variables).
//!
//! Seeds: `CUDD_DIFFTEST_SALT`; sizes: `CUDD_STRESS_SCALE`.

use cudd::CuddReorderingType as M;
use difftest::ops_g4a::{run_lockstep, ZConfig};
use difftest::stress::cfg::{with_cfg, Report, StressCfg};
use difftest::stress::{salt, scale, seed};

/// The ZDD reordering methods of `cuddZddTreeSifting`.
const METHODS: [M; 8] =
    [M::Sift, M::SiftConverge, M::SymmSift, M::SymmSiftConv, M::Linear, M::LinearConverge, M::Random, M::RandomPivot];

const SKIP: [&str; 10] = ["IthVar", "PortFromBdd", "PortToBdd", "Product", "WeakDiv", "WeakDivF", "Complement", "MakeBdd", "Isop", "PrintCover"];

fn base(m: M, next: u32, storm: Option<u32>) -> StressCfg {
    StressCfg {
        autodyn_zdd: Some((m, next)),
        storm,
        hooks: true,
        final_checks: true,
        skip_ops: SKIP.iter().map(|s| s.to_string()).collect(),
        zdd_extra_vars: 2 + (next as usize % 7),
        ..Default::default()
    }
}

/// Runs the G4a runner with `sc`; checks logs and finals. Returns the number
/// of ZDD reorderings (post-reordering hook calls with "ZDD").
fn run(what: &str, sc: &StressCfg, s: u64, steps: usize, leaks_ok: bool) -> usize {
    let cfg = ZConfig { seed: s, steps, verbose: false, check_every: 50 };
    let (res, rep) = with_cfg(sc.clone(), || run_lockstep(&cfg).map(|_| ()).map_err(|e| e.to_string()));
    if let Err(e) = res {
        panic!("{} seed {} (salt {}): {}", what, s, salt(), e);
    }
    if std::env::var_os("CUDD_STRESS_VERBOSE").is_some() {
        eprintln!("{} seed {}: {} log lines, finals {:?}, last {:?}", what, s, rep.log_r.len(), rep.finals_r, rep.log_r.last());
    }
    check(what, s, &rep, leaks_ok);
    rep.log_r.iter().filter(|l| l.starts_with("postReord ZDD")).count()
}

fn check(what: &str, s: u64, rep: &Report, leaks_ok: bool) {
    if rep.log_c != rep.log_r {
        let i = rep.log_c.iter().zip(&rep.log_r).position(|(a, b)| a != b).unwrap_or(rep.log_c.len().min(rep.log_r.len()));
        panic!(
            "{} seed {} (salt {}): hook logs differ at {} of C {} / Rust {}:\n  C    {:?}\n  Rust {:?}",
            what,
            s,
            salt(),
            i,
            rep.log_c.len(),
            rep.log_r.len(),
            rep.log_c.get(i),
            rep.log_r.get(i)
        );
    }
    assert_eq!(rep.finals_c, rep.finals_r, "{} seed {} (salt {}): final checks", what, s, salt());
    for f in &rep.finals_r {
        if !leaks_ok {
            assert_eq!(f.zero_ref, 0, "{} seed {} (salt {}): references left {:?}", what, s, salt(), f);
        }
        assert_eq!(f.debug_check, 0, "{} seed {} (salt {}): DebugCheck {:?}", what, s, salt(), f);
    }
}

#[test]
fn zdd_autodyn_inside_operations() {
    for (i, &m) in METHODS.iter().enumerate() {
        let mut total = 0;
        for k in 0..3 * scale() as u64 {
            let s = seed(1300 + 11 * i as u64 + k);
            let storm = (k % 2 == 0).then_some(1 + (s % 6) as u32);
            total += run(&format!("{:?}", m), &base(m, 10 + (s % 10) as u32, storm), s, 600, false);
        }
        eprintln!("ZDD {:?}: {} ZDD reorderings inside operations", m, total);
        assert!(total > 0, "{:?}: no ZDD reordering", m);
    }
}

#[test]
fn zdd_hooks_veto() {
    let mut total = 0;
    let mut vetoes = 0;
    for (i, &m) in [M::Sift, M::SymmSift, M::Linear, M::Random].iter().enumerate() {
        for k in 0..2 * scale() as u64 {
            let s = seed(1400 + 7 * i as u64 + k);
            let sc = StressCfg {
                veto_gc_every: 2 + (s % 3) as u32,
                veto_reorder_every: 3 + (s % 4) as u32,
                ..base(m, 10 + (s % 10) as u32, Some(1 + (s % 6) as u32))
            };
            let cfg = ZConfig { seed: s, steps: 600, verbose: false, check_every: 50 };
            let (res, rep) = with_cfg(sc.clone(), || run_lockstep(&cfg).map(|_| ()).map_err(|e| e.to_string()));
            if let Err(e) = res {
                panic!("veto {:?} seed {} (salt {}): {}", m, s, salt(), e);
            }
            check(&format!("veto {:?}", m), s, &rep, false);
            total += rep.log_r.iter().filter(|l| l.starts_with("postReord ZDD")).count();
            vetoes += rep.log_r.iter().filter(|l| l.starts_with("veto")).count();
        }
    }
    eprintln!("zdd_hooks_veto: {} ZDD reorderings, {} vetoes", total, vetoes);
    assert!(total > 0 && vetoes > 0);
}

#[test]
fn zdd_memory_pressure() {
    let mut n = 0;
    for k in 0..(4 * scale()) as u64 {
        let s = seed(1500 + k);
        for (j, lim) in [40u32, 80, 160, 400].into_iter().enumerate() {
            let autodyn = (j % 2 == 1).then_some((METHODS[(k as usize + j) % 4], 10 + (s % 10) as u32));
            let sc = StressCfg {
                autodyn_zdd: autodyn,
                hooks: true,
                max_live: Some(lim),
                zdd_extra_vars: (k as usize + j) % 6,
                final_checks: true,
                skip_ops: SKIP.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            };
            run(&format!("max_live {} autodyn {:?}", lim, autodyn), &sc, s, 250, false);
            n += 1;
        }
    }
    eprintln!("zdd_memory_pressure: {} runs", n);
}
