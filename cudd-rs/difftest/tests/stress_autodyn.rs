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
use difftest::stress::dd::{AddOp, CDd, Dd, RDd};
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
/// is repeated (up to four times) with heap blocks and a live C manager of
/// different sizes allocated in between, so that the C nodes get other
/// addresses. C hashes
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
    for k in 1..=4u32 {
        // Heap blocks of assorted sizes (the C library and Rust share
        // malloc), so that the C node chunks land elsewhere.
        let spacer: Vec<Vec<u8>> = (0..16 * k as usize).map(|i| vec![0u8; 24 + 40 * ((i * 7 + k as usize) % 97)]).collect();
        let c_spacer = CDd::init(k, 256 << k, 1 << (10 + 2 * k), 1 << 26);
        let (again, log_again) = attempt();
        drop(c_spacer);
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
    panic!("{} (salt {}): reproducible failure: {}", what, salt(), first)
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
    // `cuddBddSqueeze` does not check the result of its recursive call for
    // NULL in its two "c-remap" branches (cuddGenCof.c:2063 and :2086,
    // `cuddRef(t)` right after `t = cuddBddSqueeze(..)`). When a reordering
    // interrupts that call, C dereferences NULL (observed under linear
    // sifting, Cudd_SupersetCompress, salts 1, 2, 77); the port returns NULL
    // (gen_cof.rs:1456). Every operation that reaches it is skipped here:
    // Squeeze in G1a; Subset/SupersetCompress and the Approx/Iter
    // decompositions in G5.
    //
    // C bug with an address-dependent effect: `cuddHashTableResize` puts
    // the items of one-key tables in bucket `ddLCHash2(k, k)`
    // (cuddLCache.c:1346), while `cuddHashTableInsert1`/`Lookup1` use
    // `ddLCHash1(k)` (lines 762, 800). After a resize, most entries can no
    // longer be found; whether a given key still is depends on its pointer
    // bits, so C (addresses) and the port (arena handles, faithful hashing in
    // lcache.rs) recompute different subresults in the permutation and
    // vector-composition functions, which can create different temporary
    // nodes and shift the next reordering (Sift, seed 500056933, salt 7:
    // `Cudd_addVectorCompose` finds an entry in the port but not in C).
    // Those functions are skipped under autodyn: Permute, SwapVariables,
    // AdjPermuteX and VectorCompose here; their ADD versions (Permute,
    // Swap, VectorCompose, GeneralVectorCompose) in G1a ADD.
    //
    // C bug: when a reordering interrupts `Cudd_bddCharToVect`, its clean-up
    // loop dereferences `vect[dd->invperm[j]]` with the *new* `invperm`
    // (cuddGenCof.c:502-504), so it misses entries it set and dereferences
    // entries of the uninitialized array: C corrupts memory and segfaults
    // later (SymmSift, seed 517001551, salt 0, step 323; found by bisecting
    // the step count). The port initializes the vector with NULL, so it
    // decrements the reference count of the sentinel slot instead
    // (gen_cof.rs:294-296). CharToVect is skipped.
    //
    // G1a is skipped under linear sifting, like G1b: the cube arguments are
    // built with `Cudd_Support`, which under a linear transformation is no
    // longer a cube of projection functions; `Cudd_bddExistAbstract` then
    // returns NULL ("can only abstract positive cubes"), which the G1a
    // harness does not expect (C segfaults in `Cudd_Ref(NULL)`, Linear, seed
    // 551049167, salt 6; abort in cuddGarbageCollect, seed 551065005, salt 8).
    let mut sc1 = sc.clone();
    for op in ["Squeeze", "Permute", "SwapVariables", "AdjPermuteX", "VectorCompose", "CharToVect"] {
        sc1.skip_ops.push(op.to_string());
    }
    if !linear {
        reorders += checked(
            &format!("{} g1a", what),
            &sc1,
            linear,
            false,
            &|| difftest::ops_g1a::run_g1a_stats(&cfg, 40).map(|_| ()).map_err(|e| e2s(&e)),
            nondet,
        );
    }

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
    // `Cudd_SolveEqn` leaks the solution components of an interrupted
    // attempt (`c_bug_solve_eqn_leaks_components_on_reordering`): skipped.
    let mut sc1b = sc.clone();
    sc1b.skip_ops.push("SolveEqn".to_string());
    if !linear {
        say("g1b");
        reorders += checked(
            &format!("{} g1b", what),
            &sc1b,
            linear,
            false,
            &|| difftest::ops_g1b::run_g1b(&cfg, 40).map(|_| ()).map_err(|e| e2s(&e)),
            nondet,
        );
    }

    // G5 twice: without `Cudd_SplitSet` (strict reference checks) and with
    // it (it leaks in C, so only C == Rust). `Cudd_bddGen{Conj,Disj}Decomp`
    // are skipped: their `BuildConjuncts` dereferences two nodes twice when
    // the last `cuddBddIteRecur` fails, which happens when a reordering
    // interrupts it, and C then aborts (see PROGRESS.md, V-stress).
    // The compress/decomposition functions that reach `cuddBddSqueeze` are
    // skipped too (see G1a above). So is `Cudd_DumpDDcal`: it chooses the
    // mask that shortens node identifiers (cuddExport.c:745-759) before
    // calling `Cudd_VectorSupport` (line 771), which can reorder; the nodes
    // dumped afterwards can then get colliding identifiers, which depend on
    // C addresses vs. Rust handles (Window3, seed 622280572, salt 9001).
    let gen: Vec<String> = [
        "GenConjDecomp",
        "GenDisjDecomp",
        "SubsetCompress",
        "SupersetCompress",
        "ApproxConjDecomp",
        "ApproxDisjDecomp",
        "IterConjDecomp",
        "IterDisjDecomp",
        "DumpDDcal",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let mut sc5 = sc.clone();
    sc5.skip_ops = gen.to_vec();
    sc5.skip_ops.push("SplitSet".to_string());
    say("g5");
    reorders += checked(
        &format!("{} g5", what),
        &sc5,
        linear,
        false,
        &|| difftest::ops_g5::run_g5(&cfg, 40).map(|_| ()).map_err(|e| e2s(&e)),
        nondet,
    );
    // Not under linear sifting: `Cudd_SplitSet` needs variables, and with
    // transformed projection functions C's `mintermsFromUniverse` recurses
    // with a negative variable count until the stack overflows
    // (cuddSplit.c:564; Linear, seed 622280572, salt 9001), like the G1b
    // precondition failures above.
    if !linear {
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
    }

    let g3 = difftest::ops_g3::G3Config {
        seed: s,
        steps,
        nvars: 6 + (s % 3) as usize,
        check_every: 100,
        verbose: false,
        exact: true,
    };
    // `Cudd_addMinus` calls `cuddAddNegateRecur` from inside the apply
    // operator (cuddAddApply.c:318); see `add_minus_reordering_in_negate`.
    // `cuddAddPermuteRecur` leaks T and E when the projection function it
    // needs cannot be created (cuddCompose.c:1077); see
    // `c_bug_add_permute_leaks_on_reordering`.
    let mut sc3 = sc.clone();
    sc3.skip_ops.push("Apply(Minus".to_string());
    sc3.skip_ops.push("Permute".to_string());
    say("g3");
    reorders += checked(
        &format!("{} g3", what),
        &sc3,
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
    let mut sca = sc3.clone();
    for op in ["NonSimCompose", "Swap", "VectorCompose", "GeneralVectorCompose"] {
        sca.skip_ops.push(op.to_string());
    }
    // `Cudd_addRestrict` calls `Cudd_bddLiteralSetIntersection`, which loses a node when a projection function is an XOR
    // (CD-086; Linear, seed 16045364031486, salt 2026122494): DebugCheck then fails on both sides.
    if linear {
        sca.skip_ops.push("Restrict".to_string());
    }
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

/// Regime 5 (hooks) inside operations: the pre-GC hook vetoes every k-th
/// garbage collection (outside reorderings, see `StressCfg::veto_gc_every`)
/// in all runners, and, in the core runner only, the pre-reordering hook
/// also vetoes every j-th reordering. The hook logs (every call, with
/// keys/dead/size, and the order after each reordering), the runner results
/// and the final checks must agree.
///
/// A vetoed reordering makes the operation that triggered it return NULL
/// without an error code (cuddTable.c:1198-1201, `reordered = 2`; same in the
/// port). Only the core runner expects any operation to fail: the other
/// runners build arguments with unchecked calls (`Cudd_Ref(NULL)` in
/// ops_g3.rs `add_vars`, ops_g1a.rs Cofactor, ops_g1b.rs LargestPrimeUnate,
/// ops_g5.rs RandomFn, ...). Running them anyway (salts 0-8, 77, 4242, 9001,
/// 31337) found two C bugs on the failure paths, the port faithful or
/// already documented: `Cudd_addResidue` leaks its projection function
/// (`stress_hooks.rs` `c_bug_add_residue_leaks_var_on_failure`), and
/// `addWalshInt` tests `u` instead of `t` and references NULL
/// (cuddAddWalsh.c:357-365, PROGRESS.md G3 deviations; reachable through any
/// failure inside it, not only allocation failure).
#[test]
fn runners_veto() {
    let mut total = 0;
    let mut nondet = 0;
    let mut vetoes = 0;
    for (i, &m) in [M::Sift, M::Window3, M::SymmSift, M::GroupSift].iter().enumerate() {
        for k in 0..scale() as u64 {
            let s = seed(800 + 13 * i as u64 + k);
            let sc = StressCfg {
                autodyn: Some((m, 12 + (s % 20) as u32)),
                // Not much lower: a storm re-arms the next reordering at
                // `keys + storm` and every reordering flushes the cache, so
                // an operation that needs more new nodes than that restarts
                // forever (seen with 6: Cudd_addHamming, Sift, salt 6).
                storm: Some(24 + (s % 24) as u32),
                hooks: true,
                veto_gc_every: 2 + (s % 3) as u32,
                skip_tree_ops: true,
                final_checks: true,
                ..Default::default()
            };
            let what = format!("{:?} veto seed {}", m, s);
            total += runners(&sc, s, 400 * scale(), &what, &mut nondet);
            let sc = StressCfg { veto_reorder_every: 3 + (s % 4) as u32, ..sc };
            let mut cfg = difftest::RunConfig::new(s, 400 * scale());
            cfg.max_vars = 12;
            let run = || difftest::run(&cfg).map(|_| ()).map_err(|e| e.to_string());
            total += checked(&format!("{} core+reordering vetoes", what), &sc, false, false, &run, &mut nondet);
            let (_, rep) = with_cfg(sc.clone(), run);
            let n = |p: &str| rep.log_r.iter().filter(|l| l.starts_with(p)).count();
            if std::env::var_os("CUDD_STRESS_VERBOSE").is_some() {
                eprintln!(
                    "{:?} seed {} core: {} GCs ({} vetoed), {} reorderings ({} vetoed)",
                    m,
                    s,
                    n("preGC"),
                    n("veto GC"),
                    n("preReord"),
                    n("veto reordering")
                );
            }
            vetoes += n("veto");
        }
    }
    eprintln!("runners_veto: {} reorderings, {} vetoes (core runner), {} C address-dependent runs", total, vetoes, nondet);
    assert!(total > 0 && vetoes > 0);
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
/// `CUDD_INTERNAL_ERROR` (compose.rs). Rust only. The stale recursion also
/// uses unreferenced cofactors that the swallowed reordering may have
/// freed (use after free in C): the port then computes with whatever node
/// reuses the arena slot, which gives a wrong result, or indexes its arena
/// with a garbage index and panics (bounds check in `index_of`,
/// cudd_int.rs:552, from `cuddAddIteRecur`). Both seen with salt 31337.
/// Wrong results and (memory-safe) panics are counted; the manager must
/// stay consistent and leak-free in the runs that complete.
#[test]
fn nonsim_compose_reordering_inside_recursion() {
    let mut reorders = 0;
    let mut nulls = 0;
    let mut panics = 0;
    let mut calls = 0;
    let mut wrong = 0;
    for k in 0..(3 * scale()) as u64 {
        for next in [1u32, 3, 10] {
            calls += 1;
            let o = match std::panic::catch_unwind(|| nonsim_compose_rust(seed(900 + k), 120, next)) {
                Ok(o) => o,
                Err(_) => {
                    panics += 1;
                    continue;
                }
            };
            wrong += o.wrong;
            assert_eq!((o.debug_check, o.zero_ref), (0, 0), "{:?}", o);
            assert!(o.nulls.iter().all(|&e| e == cudd::CuddErrorType::InternalError), "{:?}", o);
            reorders += o.reorderings;
            nulls += o.nulls.len();
        }
    }
    eprintln!(
        "nonsim_compose_reordering_inside_recursion: {} reorderings, {} NULL results, {} wrong results, {} of {} runs panicked",
        reorders, nulls, wrong, panics, calls
    );
    assert!(reorders > 100);
    assert!(panics * 3 <= calls, "{} of {} runs panicked", panics, calls);
    assert!(wrong * 20 <= 120 * calls, "{} wrong results", wrong);
}

/// What the C-bug reproducers below observe; equal on both sides.
#[derive(Debug, PartialEq)]
struct Repro {
    result: bool,
    values_ok: bool,
    err: i32,
    reorderings: u32,
    keys: u32,
    dead: u32,
    debug: (i32, String),
    zero_ref: i32,
    unreachable: i64,
}

fn assignments(n: usize) -> Vec<Vec<i32>> {
    (0..1u32 << n).map(|m| (0..n).map(|i| ((m >> i) & 1) as i32).collect()).collect()
}

/// A manager with 6 variables and some live BDDs (more than the 10 live
/// nodes below which `Cudd_ReduceHeap` does nothing), and `x0 x1` and
/// `x2 ^ x3` as ADDs.
fn repro_setup<D: Dd>() -> (D, Vec<D::N>) {
    let mut dd = D::init(6, 256, 1 << 12, 1 << 30);
    let x: Vec<D::N> = (0..6).map(|i| dd.ith_var(i).unwrap()).collect();
    let a = dd.and(x[0], x[1]).unwrap();
    let b = dd.xor(x[2], x[3]).unwrap();
    let c = dd.xor(x[4], x[5]).unwrap();
    let d = dd.ite(c, a, b).unwrap();
    let fa = dd.bdd_to_add(a).unwrap();
    let fb = dd.bdd_to_add(b).unwrap();
    (dd, vec![a, b, c, d, fa, fb])
}

/// Arms automatic reordering so that the next new node triggers it.
fn arm<D: Dd>(dd: &mut D) {
    let s = dd.snap();
    dd.autodyn(M::Sift, s.keys - s.dead);
}

fn repro_finish<D: Dd>(mut dd: D, keep: Vec<D::N>, r: Option<D::N>, values_ok: bool) -> Repro {
    let snap = dd.snap();
    let err = dd.err();
    let debug = dd.debug_check_text();
    dd.autodyn_disable();
    for f in keep.into_iter().chain(r) {
        dd.d(f);
    }
    /* No garbage collection: with a corrupted dead count C aborts in
    ** cuddGarbageCollect ("dead count != deleted"). */
    Repro {
        result: r.is_some(),
        values_ok,
        err,
        reorderings: snap.reorderings,
        keys: snap.keys,
        dead: snap.dead,
        debug,
        zero_ref: dd.check_zero_ref(),
        unreachable: dd.unreachable_live(),
    }
}

fn minus_of_zero<D: Dd>() -> Repro {
    let (mut dd, keep) = repro_setup::<D>();
    let (fa, fb) = (keep[4], keep[5]);
    let g = dd.add_apply(AddOp::Plus, fa, fb).unwrap();
    let one = dd.one();
    let z = dd.not(one);
    let zero = dd.bdd_to_add(z).unwrap();
    arm(&mut dd);
    let r = dd.add_apply(AddOp::Minus, zero, g);
    let values_ok = r.is_some_and(|r| assignments(6).iter().all(|v| dd.add_value(r, v) == -dd.add_value(g, v)));
    let mut keep = keep;
    keep.extend([g, zero]);
    repro_finish(dd, keep, r, values_ok)
}

/// C bug: `Cudd_addMinus`, an operator for `Cudd_addApply`, computes
/// `0 - g` by calling `cuddAddNegateRecur` (cuddAddApply.c:318). When a
/// reordering interrupts that recursion, the operator returns NULL, which
/// `cuddAddApplyRecur` takes for "not a terminal case": it goes on
/// recursing in the new order and builds a complete result, but
/// `reordered` is 1, so `Cudd_addApply` starts over and drops that result
/// without a reference. The node, with reference count 0 and never counted
/// as dead, is found again by the second attempt, and `cuddReclaim`
/// decrements the dead counters below the true count (the unsigned counters
/// wrap). DebugCheck then reports "wrong number of dead nodes" and the next
/// garbage collection aborts C in `ddReportRefMess`. Seen in the G1a ADD
/// runner (Window3Conv, seed 550593949, salt 4242, where C also returned
/// wrong values) and the G3 runner (salt 77).
///
/// The port no longer reproduces it: the G3 core-fix (`93c7030`, PROGRESS.md
/// G3-add) makes a failed negation after a reordering a failure of the
/// operator, so the retry starts clean. This test pins both: C corrupted,
/// the port with the correct result and consistent counters.
#[test]
fn c_bug_add_minus_negate_reordering() {
    let c = minus_of_zero::<CDd>();
    let r = minus_of_zero::<RDd>();
    eprintln!("C    {:?}\nRust {:?}", c, r);
    assert!(c.result && c.reorderings == 1, "{:?}", c);
    assert_eq!(c.debug.0, 1, "{:?}", c);
    assert!(c.debug.1.contains("wrong number of dead nodes"), "{:?}", c);
    assert!(r.result && r.values_ok && r.reorderings == 1, "{:?}", r);
    assert_eq!((r.debug.0, r.zero_ref, r.unreachable), (0, 0, 0), "{:?}", r);
    assert_eq!(r.keys, c.keys, "same live nodes after the retry");
}

fn permute_with_new_var<D: Dd>() -> Repro {
    let (mut dd, keep) = repro_setup::<D>();
    let fa = keep[4];
    arm(&mut dd);
    /* x0 -> x2: the ADD projection function of x2 does not exist yet. */
    let r = dd.add_permute(fa, &[2, 1, 0, 3, 4, 5]);
    let values_ok = r.is_some_and(|r| assignments(6).iter().all(|v| dd.add_value(r, v) == (v[2] & v[1]) as f64));
    repro_finish(dd, keep, r, values_ok)
}

/// C bug: `cuddAddPermuteRecur` returns NULL without dereferencing `T` and
/// `E` when `cuddUniqueInter` cannot create the projection function of the
/// new variable (cuddCompose.c:1077, `if (var == NULL) return(NULL);`),
/// which happens whenever automatic reordering triggers there. The two
/// references leak. Seen in the G1a ADD runner (LazySift and Annealing,
/// seed 534611365, salt 77). The port keeps the leak (compose.rs,
/// `cudd_add_permute_recur`).
#[test]
fn c_bug_add_permute_leaks_on_reordering() {
    let c = permute_with_new_var::<CDd>();
    let r = permute_with_new_var::<RDd>();
    assert_eq!(c, r);
    eprintln!("{:?}", r);
    assert!(r.result && r.values_ok && r.reorderings == 1, "{:?}", r);
    assert_eq!(r.debug.0, 0, "{:?}", r);
    assert!(r.unreachable > 0, "{:?}", r);
}

/// `Cudd_SolveEqn` for `F = (y3 xor x0 x1) | (y4 & x2) | (y5 xor x1)` and
/// the unknowns y3..y5, with the next reordering due after `k` new nodes.
/// Returns (result?, reorderings, CheckZeroRef, unreachable live nodes)
/// after releasing everything.
fn solve_eqn_interrupted<D: Dd>(k: u32) -> (bool, u32, i32, i64) {
    let (mut dd, keep) = repro_setup::<D>();
    let x: Vec<D::N> = (0..6).map(|i| dd.ith_var(i).unwrap()).collect();
    let a = dd.and(x[0], x[1]).unwrap();
    let t1 = dd.xor(x[3], a).unwrap();
    let t2 = dd.and(x[4], x[2]).unwrap();
    let t3 = dd.xor(x[5], x[1]).unwrap();
    let t12 = dd.or(t1, t2).unwrap();
    let f = dd.or(t12, t3).unwrap();
    let y34 = dd.and(x[3], x[4]).unwrap();
    let y = dd.and(y34, x[5]).unwrap();
    let mut held = vec![a, t1, t2, t3, t12, f, y34, y];
    let s = dd.snap();
    dd.autodyn(M::Sift, s.keys - s.dead + k);
    let r = dd.solve_eqn(f, y, 3);
    let reorderings = dd.snap().reorderings;
    dd.autodyn_disable();
    let ok = r.is_some();
    if let Some((c, g)) = r {
        held.push(c);
        held.extend(g);
    }
    for h in held.into_iter().chain(keep) {
        dd.d(h);
    }
    (ok, reorderings, dd.check_zero_ref(), dd.unreachable_live())
}

/// C bug: `Cudd_SolveEqn` (cuddSolve.c:122-125) retries
/// `cuddSolveEqnRecur` after a reordering without releasing the solution
/// components `G[j]` that the interrupted attempt already stored (the
/// recursion stores `G[i]` on the way back, line 299, and its failure
/// branches do not release the deeper components either). The retry
/// overwrites them: one leaked reference per stored component. Found by
/// `runners_veto` (G1b runner, Window3, seed 813034115, salt 4, step 117;
/// the GC vetoes only moved a reordering into the call). The port is
/// faithful (solve.rs); same counts on both sides.
#[test]
fn c_bug_solve_eqn_leaks_components_on_reordering() {
    let mut leaky = 0;
    for k in 0..40 {
        let c = solve_eqn_interrupted::<CDd>(k);
        let r = solve_eqn_interrupted::<RDd>(k);
        assert_eq!(c, r, "k {}", k);
        if r.0 && r.1 > 0 && (r.2 != 0 || r.3 != 0) {
            leaky += 1;
        }
    }
    eprintln!("solve_eqn: {} of 40 thresholds leak", leaky);
    assert!(leaky > 0);
}

fn tiny_manager<D: Dd>() -> Repro {
    let mut dd = D::init(4, 256, 1 << 12, 1 << 30);
    let x: Vec<D::N> = (0..4).map(|i| dd.ith_var(i).unwrap()).collect();
    arm(&mut dd);
    let r = dd.and(x[0], x[1]);
    repro_finish(dd, vec![], r, true)
}

/// C behaviour: when automatic reordering is due but fewer than 10 nodes are
/// live, `Cudd_ReduceHeap` returns 1 without reordering, without setting
/// `reordered` and without moving the threshold (cuddReorder.c:142), so the
/// operation that triggered it returns NULL with error code
/// `CUDD_NO_ERROR`, and so does every later operation that needs a new node,
/// until the threshold is raised. Same on both sides.
#[test]
fn tiny_manager_autodyn_returns_null_without_error() {
    let c = tiny_manager::<CDd>();
    let r = tiny_manager::<RDd>();
    assert_eq!(c, r);
    eprintln!("{:?}", r);
    assert!(!r.result && r.err == 0 && r.reorderings == 0, "{:?}", r);
}

/// `ops_g5::norm_dot` when the root's level is not printed: after linear
/// sifting `Cudd_DumpDot` takes its levels from `Cudd_VectorSupport`, whose
/// "cube" of transformed projection functions misses support variables, so
/// the root (and its edges) are absent (C and port alike; salt 87001, seed
/// 1188962419, G5 runner, step 421). The unreached part must still be
/// renamed independently of the addresses and of the bucket order.
#[test]
fn norm_dot_root_level_not_printed() {
    let dump = |a: [&str; 5]| {
        format!(
            "digraph \"DD\" {{\n{{ rank = same; \" x0 \";\n\"{0}\";\n\"{1}\";\n}}\n{{ rank = same; \" x1 \";\n\"{2}\";\n}}\n\
             {{ rank = same; \"CONST NODES\";\n{{ node [shape = box]; \"{3}\";\n}}\n}}\n\
             \"F0\" -> \"{4}\" [style = dotted];\n\"{0}\" -> \"{2}\";\n\"{0}\" -> \"{3}\" [style = dashed];\n\
             \"{1}\" -> \"{3}\";\n\"{1}\" -> \"{2}\" [style = dashed];\n\"{2}\" -> \"{3}\";\n\"{2}\" -> \"{3}\" [style = dotted];\n\
             \"{3}\" [label = \"1\"];\n}}\n",
            a[0], a[1], a[2], a[3], a[4]
        )
    };
    // C-like and port-like addresses, the two top nodes in either bucket order.
    let c = difftest::ops_g5::norm_dot(&dump(["0x3a6", "0x44e", "0x38d", "0x372", "0x3e9"]));
    let r = difftest::ops_g5::norm_dot(&dump(["0x153", "0xb5", "0x1c", "0x1", "0x2a"]));
    let swapped = dump(["0x44e", "0x3a6", "0x38d", "0x372", "0x3e9"]).replacen("\"0x44e\";\n\"0x3a6\";", "\"0x3a6\";\n\"0x44e\";", 1);
    assert_eq!(c, r);
    assert!(!c.contains("#unreached"), "{}", c);
    assert_eq!(difftest::ops_g5::norm_dot(&swapped).matches("#unreached").count(), 0);
}
