//! V-stress regime 1: memory pressure. Node limits (`Cudd_SetMaxLive`),
//! memory limits (`Cudd_SetMaxMemory`), termination callbacks, the `*Limit`
//! operations and tiny unique/computed tables make operations fail midway.
//! C and Rust must fail at the same operation with the same error code and
//! the same counters after every operation; after a failure no reference may
//! leak (`Cudd_CheckZeroRef`), the manager must be consistent
//! (`Cudd_DebugCheck`, `Cudd_CheckKeys`) and usable: lifting the limit and
//! running the workload again gives the unlimited result.
//!
//! Exception: once C's and the port's computed-table statistics differ
//! (C hashes pointers, the port pseudo-addresses; see
//! `regimes::cache_divergence`), the operation where a limit or a
//! termination poll strikes may differ too. Such runs are reported and must
//! still pass every per-side oracle; a difference with equal cache
//! statistics up to it fails the test.
//!
//! Seeds: `CUDD_DIFFTEST_SALT`; sizes/repetitions: `CUDD_STRESS_SCALE`.

use difftest::stress::cfg::{with_cfg, StressCfg};
use difftest::stress::dd::{CDd, Dd, RDd};
use difftest::stress::regimes::*;
use difftest::stress::{salt, scale, seed};

fn workloads() -> Vec<String> {
    let s = seed(1);
    let mut w = vec![
        "mult:5".to_string(),
        "adder-bad:7".to_string(),
        "queens:5".to_string(),
        format!("cnf:24:70:3:6:{}", s % 1000),
        format!("mixed:10:250:{}", s % 100_000),
    ];
    for i in 1..scale() {
        w.push(format!("mixed:12:400:{}", seed(100 + i as u64) % 100_000));
        w.push(format!("cnf:28:90:3:7:{}", seed(200 + i as u64) % 1000));
    }
    w
}

/// Runs `spec` on both sides, compares, applies the oracles. Returns true if
/// the limited run failed.
fn both(spec: &LimitSpec, reference: Option<&Vec<String>>) -> bool {
    let c = limit_run::<CDd>(spec);
    let r = limit_run::<RDd>(spec);
    let diverged = compare_outcomes_or_cache(&c, &r).unwrap_or_else(|e| panic!("{:?} (salt {}): {}", spec, salt(), e));
    let dc = check_outcome(&c, reference, is_linear(spec.autodyn.map(|a| a.0))).unwrap_or_else(|e| panic!("C {:?}: {}", spec, e));
    let dr = check_outcome(&r, reference, is_linear(spec.autodyn.map(|a| a.0))).unwrap_or_else(|e| panic!("Rust {:?}: {}", spec, e));
    match diverged {
        None => assert_eq!(dc, dr),
        Some(d) => eprintln!("{:?} (salt {}): computed tables diverged after operation {}; oracles only", spec, salt(), d + 1),
    }
    r.fail.is_some()
}

/// Runs every workload under every limit on both sides. Returns (runs,
/// failed runs, error codes, runs that hit the C `cuddUniqueConst` key drift).
fn sweep(limits: &[Limit], wls: Vec<String>) -> (usize, usize, std::collections::BTreeMap<i32, usize>, usize) {
    let mut drift = 0;
    let mut runs = 0;
    let mut fails = 0;
    let mut codes = std::collections::BTreeMap::new();
    let mut tolerated = 0;
    for w in wls {
        let reference = reference_summary::<RDd>(&w);
        assert_eq!(reference, reference_summary::<CDd>(&w), "{}: unlimited summaries differ", w);
        for &l in limits {
            let spec = LimitSpec::new(&w, l);
            runs += 1;
            let c = limit_run::<CDd>(&spec);
            let r = limit_run::<RDd>(&spec);
            let diverged =
                compare_outcomes_or_cache(&c, &r).unwrap_or_else(|e| panic!("{:?} (salt {}): {}", spec, salt(), e));
            let dc = check_outcome(&c, Some(&reference), false).unwrap_or_else(|e| panic!("C {:?}: {}", spec, e));
            let dr = check_outcome(&r, Some(&reference), false).unwrap_or_else(|e| panic!("Rust {:?}: {}", spec, e));
            match diverged {
                None => assert_eq!(dc, dr),
                Some(d) => {
                    eprintln!("{:?} (salt {}): computed tables diverged after operation {}; oracles only", spec, salt(), d + 1);
                    tolerated += 1;
                }
            }
            drift += dr as usize;
            if let Some(f) = &r.fail {
                fails += 1;
                *codes.entry(f.code).or_insert(0) += 1;
            }
        }
    }
    // Collisions are rare with the default cache size: a burst of tolerated
    // runs would hide real divergences.
    assert!(tolerated * 10 <= runs, "{} of {} runs tolerated after a cache divergence (salt {})", tolerated, runs, salt());
    (runs, fails, codes, drift)
}

#[test]
fn max_live() {
    let limits: Vec<Limit> = [30u32, 60, 120, 250, 500, 1000, 2000, 4000].iter().map(|&n| Limit::MaxLive(n)).collect();
    let (runs, fails, codes, drift) = sweep(&limits, workloads());
    eprintln!("max_live: {} runs, {} failed midway, codes {:?}, C cuddUniqueConst drift in {}", runs, fails, codes, drift);
    assert!(fails > runs / 4, "too few failures");
    assert_eq!(codes.keys().copied().collect::<Vec<_>>(), vec![cudd::CuddErrorType::TooManyNodes as i32]);
}

#[test]
fn max_memory() {
    // One node chunk is (DD_MEM_CHUNK + 1) * sizeof(DdNode) = 32736 bytes in
    // C's accounting (emulated by the port). The limit is only checked when
    // the free list is empty and a GC did not help, so the workloads must
    // keep many nodes alive.
    let limits: Vec<Limit> = [0usize, 1, 2, 4, 8, 16].iter().map(|&n| Limit::MaxMemExtra(n * 32736)).collect();
    let mut wls = vec!["queens:6".to_string(), "mult:7".to_string(), "adder-bad:10".to_string()];
    wls.push(format!("cnf:30:110:3:8:{}", seed(3) % 1000));
    let (runs, fails, codes, drift) = sweep(&limits, wls);
    eprintln!("max_memory: {} runs, {} failed midway, codes {:?}, C cuddUniqueConst drift in {}", runs, fails, codes, drift);
    assert!(fails > 0, "no failures");
}

#[test]
fn termination_callback() {
    let limits: Vec<Limit> = [1u64, 2, 3, 5, 8, 13, 40].iter().map(|&k| Limit::Terminate(k)).collect();
    let (runs, fails, codes, drift) = sweep(&limits, workloads());
    eprintln!("termination: {} runs, {} failed midway, codes {:?}, C cuddUniqueConst drift in {}", runs, fails, codes, drift);
    assert!(fails > 0, "no failures");
}

#[test]
fn limits_with_autodyn() {
    use cudd::CuddReorderingType as M;
    let mut fails = 0;
    let mut runs = 0;
    for (k, w) in workloads().iter().enumerate() {
        for (j, &m) in [M::Sift, M::SymmSift, M::Window3Conv, M::GroupSift].iter().enumerate() {
            for lim in [Limit::MaxLive(150 + 300 * ((k + j) as u32 % 4)), Limit::MaxMemExtra(1 << (13 + (k + j) % 6))] {
                let mut spec = LimitSpec::new(w, lim);
                spec.autodyn = Some((m, 40 + 30 * (j as u32)));
                runs += 1;
                // The retry result depends on the order: no reference summary.
                if both(&spec, None) {
                    fails += 1;
                }
            }
        }
    }
    eprintln!("limits_with_autodyn: {} runs, {} failed midway", runs, fails);
    assert!(fails > 0);
}

/// Tiny unique tables and computed tables. Results must agree; counters may
/// legitimately differ when C's cache hits depend on addresses, which is
/// detected by running C twice at different addresses.
#[test]
fn tiny_tables() {
    let mut exact = 0;
    let mut c_nondet = 0;
    let mut runs = 0;
    for w in workloads() {
        let reference = reference_summary::<RDd>(&w);
        for (slots, cache) in [(1u32, 1u32), (2, 4), (4, 16), (8, 64), (1, 256), (16, 2)] {
            for lim in [Limit::None, Limit::MaxLive(700)] {
                let mut spec = LimitSpec::new(&w, lim);
                spec.slots = slots;
                spec.cache = cache;
                spec.max_cache_hard = Some(cache.max(2));
                runs += 1;
                let c = limit_run::<CDd>(&spec);
                let r = limit_run::<RDd>(&spec);
                let dr = check_outcome(&r, Some(&reference), false).unwrap_or_else(|e| panic!("Rust {:?}: {}", spec, e));
                let dc = check_outcome(&c, Some(&reference), false).unwrap_or_else(|e| panic!("C {:?}: {}", spec, e));
                assert_eq!(dc, dr);
                match compare_outcomes(&c, &r) {
                    Ok(()) => exact += 1,
                    Err(e) => {
                        // Re-run C with a live manager in between, so that its
                        // nodes get other addresses.
                        let spacer = CDd::init(3, 256, 1 << 12, 1 << 26);
                        let c2 = limit_run::<CDd>(&spec);
                        drop(spacer);
                        if compare_outcomes(&c, &c2).is_ok() {
                            panic!("{:?} (salt {}): C reproducible but Rust differs: {}", spec, salt(), e);
                        }
                        c_nondet += 1;
                    }
                }
            }
        }
    }
    eprintln!("tiny_tables: {} runs, {} exact, {} where C is address-dependent", runs, exact, c_nondet);
}

/// The core lockstep runner (all base operations) under a node limit, with
/// reference checks before `Cudd_Quit`. DebugCheck runs at the end only, so
/// that a run that hit the C `cuddUniqueConst` key drift continues; the
/// drift is then accepted only if C and Rust print the same report and it
/// mentions nothing but the constant table.
#[test]
fn lockstep_runner_with_max_live() {
    let mut drift = 0;
    let n = 6 * scale();
    for i in 0..n as u64 {
        let s = seed(10 + i);
        let mut cfg = difftest::RunConfig::new(s, 1500);
        cfg.max_vars = 14;
        cfg.check_every = 0;
        let lim = [400u32, 900, 2000, 5000, 250, 1300][i as usize % 6];
        let sc = StressCfg { max_live: Some(lim), final_checks: true, ..Default::default() };
        let (res, rep) = with_cfg(sc, || difftest::run(&cfg));
        assert_eq!(rep.finals_c, rep.finals_r, "seed {} max_live {}: final checks differ", s, lim);
        let f = &rep.finals_r[0];
        assert_eq!(f.zero_ref, 0, "seed {}: {:?}", s, f);
        match res {
            Ok(_) => assert_eq!(f.debug_check, 0, "seed {}: {:?}", s, f),
            Err(e) if e.what.starts_with("DebugCheck") && only_unique_const_drift(&f.debug_text) => drift += 1,
            Err(e) => panic!("max_live {} (salt {}): {}", lim, salt(), e),
        }
    }
    eprintln!("lockstep_runner_with_max_live: {} runs, {} with the C cuddUniqueConst drift", n, drift);
}

/// C bug, reproduced faithfully by the port: `cuddUniqueConst`
/// (cuddTable.c:1570-1574) increments `keys` and `constants.keys` before
/// `cuddAllocNode`; when the allocation fails (here: `Cudd_SetMaxLive`) the
/// counts are not restored, so `Cudd_DebugCheck`/`Cudd_CheckKeys` report a
/// constant table off by one per failure, forever after. `Cudd_CountMinterm`
/// creates one constant per shared node (`ddCountMintermAux`), which makes
/// it easy to hit. Both sides must show exactly the same drift.
fn unique_const_drift<D: Dd>() -> (Vec<f64>, i32, String, u32) {
    let d = D::init(0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 1 << 30);
    let mut vm = difftest::stress::work::Vm::new(d);
    let outs = difftest::stress::work::multiplier(&mut vm, 5, true).unwrap();
    // With maxLive 0 every refill of the free list fails: exhaust the free
    // list with operations whose results stay referenced.
    vm.dd.set_max_live(0);
    'fill: for i in 0..outs.len() {
        for j in 0..outs.len() {
            if vm.xor(outs[i], outs[j]).is_err() {
                break 'fill;
            }
        }
    }
    vm.dd.clear_err();
    let n = vm.get(outs[5]);
    let counts: Vec<f64> = (0..3).map(|_| vm.dd.minterm(n, 10)).collect();
    vm.dd.set_max_live(u32::MAX);
    let (dc, text) = vm.dd.debug_check_text();
    let keys = vm.dd.snap().keys;
    vm.release_all();
    (counts, dc, text, keys)
}

#[test]
fn c_bug_unique_const_key_drift() {
    let c = unique_const_drift::<CDd>();
    let r = unique_const_drift::<RDd>();
    assert_eq!(c, r);
    assert!(c.0.iter().all(|&m| m == -1.0), "CountMinterm did not fail: {:?}", c.0);
    assert_ne!(c.1, 0, "expected the C drift");
    assert!(only_unique_const_drift(&c.2), "{}", c.2);
}
