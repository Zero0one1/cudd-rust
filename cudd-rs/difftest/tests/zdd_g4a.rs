//! `cargo test -p difftest --test zdd_g4a`: ZDD algebra (G4a) against C.
//! Seeds are shifted by `CUDD_DIFFTEST_SALT`, lengths scaled by
//! `CUDD_DIFFTEST_SCALE`.

use difftest::ops_g4a::{run_lockstep, run_oneshot, run_tree_trials, salt, scale, ZConfig};

#[test]
fn zdd_lockstep_seeds() {
    let salt = salt();
    let mut total = 0;
    let mut diverged = Vec::new();
    for seed in 1..=24u64 {
        let verbose = std::env::var("G4A_VERBOSE").is_ok();
        if verbose {
            eprintln!("seed {}", seed + salt);
        }
        let cfg = ZConfig { seed: seed + salt, steps: 1200 * scale(), verbose, check_every: 100 };
        match run_lockstep(&cfg) {
            Ok(st) => {
                total += st.steps;
                if let Some(d) = st.diverged_at {
                    diverged.push((seed + salt, d));
                }
            }
            Err(m) => panic!("{}", m),
        }
    }
    eprintln!("zdd lockstep: {} steps; address-dependent keys/dead divergence (seed, step): {:?}", total, diverged);
}

#[test]
fn zdd_oneshot_trials() {
    let st = run_oneshot(7 + salt(), 400 * scale()).unwrap_or_else(|m| panic!("{}", m));
    eprintln!("{:?}", st);
    assert!(st.non_constant > 0, "no DD_NON_CONSTANT case exercised");
}

#[test]
fn zdd_group_tree_trials() {
    let st = run_tree_trials(11 + salt(), 600 * scale()).unwrap_or_else(|m| panic!("{}", m));
    eprintln!("{:?}", st);
    assert!(st.with_mult_groups > 0 && st.with_bdd_tree > 0);
}

/// Regression (V-sweep, salt 471236): seed 471245 reaches an odd number of
/// ZDD variables (Cudd_zddSupport, then Cudd_zddIsop creating only ZDD
/// variable 2v), and its Complement at step 1699 used to read permZ[sizeZ]
/// (unset in C, a panic in the port). Cover operations on an odd sizeZ are
/// now skipped on both sides (`cover_op_c_ub` in ops_g4a.rs).
#[test]
fn zdd_lockstep_odd_size_z_covers_skipped() {
    let cfg = ZConfig { seed: 471245, steps: 2000, verbose: false, check_every: 100 };
    let st = run_lockstep(&cfg).unwrap_or_else(|m| panic!("{}", m));
    assert_eq!(st.steps, 2000);
}
