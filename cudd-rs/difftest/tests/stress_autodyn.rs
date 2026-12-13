//! V-stress regime 2: automatic reordering triggered *inside* operations,
//! for every reordering method (except `CUDD_REORDER_EXACT`, whose C code
//! has undefined behaviour with unused variables, see PROGRESS.md
//! Deviations/G2-reorder), so that the `reordered` retry loops of all
//! operations run. The threshold is low and, in "storm" mode, re-armed to
//! `keys + d` after every reordering (by the post-reordering hook in the
//! lockstep runners, after every operation in the workloads), so most
//! operations are interrupted by a reordering at least once.
//!
//! Two drivers:
//! * the existing lockstep runners (core BDD ops, G1a, G1b, G5, G3 ADD,
//!   G1a ADD), configured through `difftest::stress::cfg`: per-step results,
//!   DagSize and counters compared by the runners; in addition the hook logs
//!   (every GC and reordering, with keys/dead/size and the new order) and
//!   the final CheckZeroRef/DebugCheck must agree;
//! * structured workloads (multiplier, adder in bad order, queens, CNF,
//!   mixed BDD/ADD stream) with per-operation counters compared.
//!
//! Seeds: `CUDD_DIFFTEST_SALT`; sizes: `CUDD_STRESS_SCALE`.

use cudd::CuddReorderingType as M;
use difftest::stress::cfg::{with_cfg, Report, StressCfg};
use difftest::stress::dd::{CDd, Dd, RDd};
use difftest::stress::regimes::*;
use difftest::stress::{salt, scale, seed};

const METHODS: [M; 19] = [
    M::Random,
    M::RandomPivot,
    M::Sift,
    M::SiftConverge,
    M::SymmSift,
    M::SymmSiftConv,
    M::Window2,
    M::Window3,
    M::Window4,
    M::Window2Conv,
    M::Window3Conv,
    M::Window4Conv,
    M::GroupSift,
    M::GroupSiftConv,
    M::Annealing,
    M::Genetic,
    M::Linear,
    M::LinearConverge,
    M::LazySift,
];

/// Methods whose reorderings are expensive: fewer steps.
fn slow(m: M) -> bool {
    matches!(m, M::Annealing | M::Genetic | M::SiftConverge | M::SymmSiftConv | M::GroupSiftConv | M::LinearConverge)
}

/// Checks the hook logs and final states recorded by a configured runner.
/// `leaks_ok`: references may remain (equal on both sides), for runs that
/// include `Cudd_SplitSet`, which leaks in C (PROGRESS.md, G5 notes).
/// Returns the number of reorderings.
fn check_report(rep: &Report, linear: bool, leaks_ok: bool) -> Result<usize, String> {
    if rep.log_c != rep.log_r {
        let i = rep.log_c.iter().zip(&rep.log_r).position(|(a, b)| a != b).unwrap_or(rep.log_c.len().min(rep.log_r.len()));
        return Err(format!(
            "hook logs differ at entry {} of C {} / Rust {}:\n  C    {:?}\n  Rust {:?}",
            i,
            rep.log_c.len(),
            rep.log_r.len(),
            rep.log_c.get(i),
            rep.log_r.get(i)
        ));
    }
    if rep.managers_c != rep.managers_r {
        return Err(format!("managers C {} Rust {}", rep.managers_c, rep.managers_r));
    }
    if rep.finals_c != rep.finals_r {
        return Err(format!("final checks differ: C {:?} Rust {:?}", rep.finals_c, rep.finals_r));
    }
    for f in &rep.finals_r {
        if !leaks_ok && (f.unreachable != 0 || (f.zero_ref != 0 && !linear)) {
            return Err(format!("references left: {:?}", f));
        }
        if f.debug_check != 0 && !only_unique_const_drift(&f.debug_text) {
            return Err(format!("DebugCheck: {:?}", f));
        }
    }
    Ok(rep.log_r.iter().filter(|l| l.starts_with("postReord")).count())
}

/// Runs one configured lockstep runner and checks it. On a mismatch the run
/// is repeated (up to three times) with a live C manager of a different size
/// allocated in between, so that the C nodes get other addresses. C hashes
/// node addresses into its lossy computed table, so which subresults are
/// recomputed, and therefore where inside a recursion the reordering fires
/// and which nodes the recursion holds referenced at that moment, depends on
/// the addresses: C itself is not reproducible from run to run (observed:
/// Window3, seed 551001653, G1a ADD runner: same node count but different
/// reference counts at the start of a reordering in different processes,
/// hence different swap sizes and orders). The port hashes arena handles
/// and is deterministic. The mismatch is attributed to C address dependence
/// if a repetition passes or if C's own hook log changes between
/// repetitions; if C is reproducible and still differs from Rust, it fails.
fn checked(what: &str, sc: &StressCfg, linear: bool, leaks_ok: bool, run: &dyn Fn() -> Result<(), String>, nondet: &mut usize) -> usize {
    let attempt = || -> (Result<usize, String>, Vec<String>) {
        let (r, rep) = with_cfg(sc.clone(), run);
        (r.and_then(|_| check_report(&rep, linear, leaks_ok)), rep.log_c)
    };
    let (first, log_c) = attempt();
    let first = match first {
        Ok(n) => return n,
        Err(e) => e,
    };
    for k in 1..=3u32 {
        let spacer = CDd::init(k, 256 << k, 1 << (10 + 2 * k), 1 << 26);
        let (again, log_again) = attempt();
        drop(spacer);
        let why = match again {
            Ok(_) => "passes",
            Err(_) if log_again != log_c => "C hook log changes",
            Err(_) => continue,
        };
        eprintln!("{} (salt {}): C address-dependent ({} with C spacer {}): {}", what, salt(), why, k, first);
        *nondet += 1;
        return again.unwrap_or(0);
    }
    panic!("{} (salt {}): C reproducible, Rust differs: {}", what, salt(), first)
}

/// Runs the six lockstep runners with `sc`; returns the number of
/// reorderings observed.
fn runners(sc: &StressCfg, s: u64, steps: usize, what: &str, nondet: &mut usize) -> usize {
    let verbose = std::env::var("CUDD_STRESS_VERBOSE").is_ok();
    let say = |r: &str| {
        if verbose {
            eprintln!("{} {}", what, r);
        }
    };
    let mut reorders = 0;
    let linear = is_linear(sc.autodyn.map(|a| a.0));
    let mut cfg = difftest::RunConfig::new(s, steps);
    cfg.max_vars = 12;
    let e2s = |e: &dyn std::fmt::Display| e.to_string();
    say("core");
    reorders += checked(&format!("{} core", what), sc, linear, false, &|| difftest::run(&cfg).map(|_| ()).map_err(|e| e2s(&e)), nondet);

    say("g1a");
    reorders += checked(
        &format!("{} g1a", what),
        sc,
        linear,
        false,
        &|| difftest::ops_g1a::run_g1a_stats(&cfg, 40).map(|_| ()).map_err(|e| e2s(&e)),
        nondet,
    );

    // G1b is skipped under linear sifting. Its functions take arrays of
    // variables or cubes (SubsetWithMaskVars, SolveEqn, PrioritySelect,
    // MakePrime, MaximallyExpand, CProjection, ...), and after a linear
    // transformation the projection functions, and cubes built from them,
    // are no longer variables/cubes. The preconditions break: C crashes
    // (`Cudd_SubsetWithMaskVars` dereferences the NULL of `Cudd_Cofactor`,
    // cuddUtil.c:1719; `Cudd_SolveEqn` writes `yIndex[n]` out of bounds,
    // cuddSolve.c:213; MaximallyExpand segfaults) or corrupts the dead
    // counts (PrioritySelect, MakePrime, CProjection: same DebugCheck report
    // on both sides). The port returns NULL, panics on a bounds check
    // (solve.rs:74) or reproduces the corruption.
    if !linear {
        say("g1b");
        reorders += checked(
            &format!("{} g1b", what),
            sc,
            linear,
            false,
            &|| difftest::ops_g1b::run_g1b(&cfg, 40).map(|_| ()).map_err(|e| e2s(&e)),
            nondet,
        );
    }

    say("g5");
    // G5 twice: without `Cudd_SplitSet` (strict reference checks) and with
    // it (it leaks in C, so only C == Rust). `Cudd_bddGen{Conj,Disj}Decomp`
    // are skipped: their `BuildConjuncts` dereferences two nodes twice when
    // the last `cuddBddIteRecur` fails, which happens when a reordering
    // interrupts it, and C then aborts (see PROGRESS.md, V-stress).
    let gen = ["GenConjDecomp".to_string(), "GenDisjDecomp".to_string()];
    let mut sc5 = sc.clone();
    sc5.skip_ops = gen.to_vec();
    sc5.skip_ops.push("SplitSet".to_string());
    reorders += checked(
        &format!("{} g5", what),
        &sc5,
        linear,
        false,
        &|| difftest::ops_g5::run_g5(&cfg, 40).map(|_| ()).map_err(|e| e2s(&e)),
        nondet,
    );
    let mut sc5 = sc.clone();
    sc5.skip_ops = gen.to_vec();
    let mut cfg5 = cfg.clone();
    cfg5.seed ^= 0x5157;
    reorders += checked(
        &format!("{} g5+SplitSet", what),
        &sc5,
        linear,
        true,
        &|| difftest::ops_g5::run_g5(&cfg5, 40).map(|_| ()).map_err(|e| e2s(&e)),
        nondet,
    );

    let g3 = difftest::ops_g3::G3Config {
        seed: s,
        steps,
        nvars: 6 + (s % 3) as usize,
        check_every: 100,
        verbose: false,
        exact: true,
    };
    say("g3");
    reorders += checked(
        &format!("{} g3", what),
        sc,
        linear,
        false,
        &|| difftest::ops_g3::run_g3(&g3).map(|_| ()).map_err(|e| e2s(&e)),
        nondet,
    );

    let mut add = difftest::ops_g1a::AddConfig::new(s, steps);
    add.exact = true;
    // `cuddAddNonSimComposeRecur` calls `Cudd_addIthVar` in the middle of
    // its recursion; a reordering there is swallowed and C then crashes on a
    // NULL vector entry (see `nonsim_compose_reordering_inside_recursion`).
    let mut sca = sc.clone();
    sca.skip_ops.push("NonSimCompose".to_string());
    say("g1a-add");
    reorders += checked(
        &format!("{} g1a-add", what),
        &sca,
        linear,
        false,
        &|| difftest::ops_g1a::run_g1a_add(&add).map(|_| ()).map_err(|e| e2s(&e)),
        nondet,
    );
    reorders
}

fn runner_sweep(methods: &[M], storm: bool) {
    for (i, &m) in methods.iter().enumerate() {
        let steps = if slow(m) { 250 } else { 600 } * scale();
        let mut total = 0;
        let mut nondet = 0;
        for k in 0..scale() as u64 {
            let s = seed(500 + 17 * i as u64 + k);
            let sc = StressCfg {
                autodyn: Some((m, 30 + (s % 50) as u32)),
                storm: storm.then_some(40 + (s % 80) as u32),
                hooks: true,
                skip_tree_ops: true,
                final_checks: true,
                ..Default::default()
            };
            total += runners(&sc, s, steps, &format!("{:?} storm {} seed {}", m, storm, s), &mut nondet);
        }
        eprintln!("{:?} (storm {}): {} reorderings inside operations, {} C address-dependent runs", m, storm, total, nondet);
        assert!(total > 0, "{:?}: no reordering happened", m);
    }
}

#[test]
fn runners_sift_family() {
    runner_sweep(&[M::Sift, M::SiftConverge, M::LazySift, M::GroupSift, M::GroupSiftConv], true);
}

#[test]
fn runners_symm_window() {
    runner_sweep(&[M::SymmSift, M::SymmSiftConv, M::Window2, M::Window3, M::Window4], true);
}

#[test]
fn runners_window_conv_random() {
    runner_sweep(&[M::Window2Conv, M::Window3Conv, M::Window4Conv, M::Random, M::RandomPivot], true);
}

#[test]
fn runners_linear_anneal_genetic() {
    runner_sweep(&[M::Linear, M::LinearConverge, M::Annealing, M::Genetic], true);
}

#[test]
fn runners_no_storm() {
    runner_sweep(&[M::Sift, M::SymmSift, M::Window3Conv, M::Linear], false);
}

/// Structured workloads with per-operation counters compared.
#[test]
fn workloads_all_methods() {
    let s = seed(7);
    let mut wls = vec![
        "mult-bad:5".to_string(),
        "adder-bad:6".to_string(),
        "queens:5".to_string(),
        format!("cnf:20:50:3:6:{}", s % 1000),
        format!("mixed:9:200:{}", s % 100_000),
    ];
    for i in 1..scale() {
        wls.push(format!("mixed:11:400:{}", seed(70 + i as u64) % 100_000));
        wls.push("mult-bad:6".to_string());
    }
    let mut reorders = 0;
    let mut runs = 0;
    for (i, &m) in METHODS.iter().enumerate() {
        for (j, w) in wls.iter().enumerate() {
            let mut spec = LimitSpec::new(w, Limit::None);
            spec.autodyn = Some((m, 20 + 10 * ((i + j) as u32 % 5)));
            spec.storm = (j % 2 == 0).then_some(4 + 6 * (i as u32 % 3));
            spec.trace_dag = true;
            if slow(m) && j % 2 == 1 {
                continue;
            }
            let c = limit_run::<CDd>(&spec);
            let r = limit_run::<RDd>(&spec);
            if let Err(e) = compare_outcomes(&c, &r) {
                panic!("{:?} {} (salt {}): {}", m, w, salt(), e);
            }
            check_outcome(&c, None, is_linear(Some(m))).unwrap_or_else(|e| panic!("C {:?} {}: {}", m, w, e));
            check_outcome(&r, None, is_linear(Some(m))).unwrap_or_else(|e| panic!("Rust {:?} {}: {}", m, w, e));
            reorders += r.trace.last().map_or(0, |l| {
                l.split_whitespace().find_map(|t| t.strip_prefix('r')?.parse::<usize>().ok()).unwrap_or(0)
            });
            runs += 1;
        }
    }
    eprintln!("workloads_all_methods: {} runs, {} reorderings", runs, reorders);
    assert!(reorders > 0);
}

/// C bug: `cuddAddNonSimComposeRecur` (cuddCompose.c:1494) calls the API
/// function `Cudd_addIthVar`, whose own retry loop absorbs a dynamic
/// reordering triggered in the middle of the recursion; the recursion then
/// continues with a stale top variable and can hand a cleared vector entry
/// (NULL) to `cuddAddIteRecur`, which crashes C (observed with seed
/// 534001602, LazySift, in the G1a ADD runner). The port keeps the call
/// structure; where C dereferences NULL it returns NULL with
/// `CUDD_INTERNAL_ERROR` (compose.rs). Rust only: results must be right or
/// NULL, the manager consistent and without leaks.
#[test]
fn nonsim_compose_reordering_inside_recursion() {
    let mut reorders = 0;
    let mut nulls = 0;
    for k in 0..(3 * scale()) as u64 {
        for next in [1u32, 3, 10] {
            let o = nonsim_compose_rust(seed(900 + k), 120, next);
            assert_eq!(o.wrong, 0, "{:?}", o);
            assert_eq!((o.debug_check, o.zero_ref), (0, 0), "{:?}", o);
            assert!(o.nulls.iter().all(|&e| e == cudd::CuddErrorType::InternalError), "{:?}", o);
            reorders += o.reorderings;
            nulls += o.nulls.len();
        }
    }
    eprintln!("nonsim_compose_reordering_inside_recursion: {} reorderings, {} NULL results", reorders, nulls);
    assert!(reorders > 100);
}
