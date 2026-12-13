//! Conformance of the C library to `spec::zdd`.

use spec_vs_c::harness::{assert_conforms, run_checks, Check};
use spec_vs_c::{ops_zdd, CImpl, Cfg};

/// Operations where C deviates from its documentation: (spec item, reason).
/// Each has an `#[ignore]`d strict test below.
const KNOWN_DEVIATIONS: &[(&str, &str)] = &[
    (
        "zdd_dag_size",
        "doc: 'duplicates Cudd_DagSize'; C's Cudd_zddDagSize does not count the terminal nodes (cuddZddMisc.c:226-231)",
    ),
    (
        "zdd_divide",
        "results correct, but Cudd_DebugCheck fails afterwards: cuddZddGetCofactors2 does not reference f1 before computing f0 (cuddZddFuncs.c:1437-1454), so cuddUniqueInterZdd 'reclaims' a live node and the dead counters go wrong",
    ),
    ("zdd_divide_f", "same as zdd_divide (cuddZddDivideF uses cuddZddGetCofactors2)"),
];

#[test]
fn zdd_conforms() {
    let st = run_checks(&Cfg::from_env(), &ops_zdd::checks::<CImpl>());
    assert_conforms(&st, KNOWN_DEVIATIONS);
}

#[test]
#[ignore = "C deviation: Cudd_zddDagSize omits terminal nodes although documented as duplicating Cudd_DagSize"]
fn zdd_dag_size_strict() {
    let checks: Vec<Check> = vec![("zdd_dag_size", ops_zdd::check_zdd_dag_size::<CImpl>)];
    let st = run_checks(&Cfg::from_env(), &checks);
    assert_conforms(&st, &[("zdd_dag_size (C semantics: internal nodes)", "not a spec item")]);
}

#[test]
#[ignore = "C bug: Cudd_zddDivide / Cudd_zddDivideF corrupt the ZDD dead-node counters (cuddZddFuncs.c:1437-1454); Cudd_DebugCheck fails"]
fn zdd_divide_strict() {
    let checks: Vec<Check> = vec![("zdd_divide", ops_zdd::check_divide::<CImpl>)];
    let st = run_checks(&Cfg::from_env(), &checks);
    assert_conforms(&st, &[]);
}

const CHILD_ENV: &str = "SPEC_VS_C_ZDD_CRASH_CHILD";

/// Runs one of `ops_zdd::crashing_checks` (named by the environment variable); only does
/// something inside the child process started by `run_in_child`.
#[test]
#[ignore = "helper of the *_strict tests below (runs only in their child process)"]
fn zdd_crash_child() {
    let Ok(name) = std::env::var(CHILD_ENV) else { return };
    let checks: Vec<Check> = ops_zdd::crashing_checks::<CImpl>().into_iter().filter(|(n, _)| *n == name).collect();
    assert_eq!(checks.len(), 1, "unknown crashing check {name}");
    let st = run_checks(&Cfg::from_env(), &checks);
    assert_conforms(&st, &[]);
}

/// Runs a crashing check in a child process so a crash does not kill the test binary.
fn run_in_child(name: &str) {
    let exe = std::env::current_exe().expect("current test binary");
    let out = std::process::Command::new(exe)
        .args(["--ignored", "--exact", "zdd_crash_child", "--nocapture", "--test-threads=1"])
        .env(CHILD_ENV, name)
        .output()
        .expect("spawn child test process");
    assert!(
        out.status.success(),
        "child process for {name} failed ({:?}):\n{}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `Cudd_zddDiffConst` stores `DD_NON_CONSTANT` in the computed table under the tag of
/// `cuddZddDiff`; the next lookup of the same pair (another `Cudd_zddDiffConst` or a
/// `Cudd_zddDiff`) dereferences `Cudd_Regular(DD_NON_CONSTANT) == NULL` and crashes.
#[test]
#[ignore = "C deviation: repeated Cudd_zddDiffConst / Cudd_zddDiff on the same pair segfaults (cuddZddSetop.c:259, cuddCache.c)"]
fn zdd_diff_const_repeat_strict() {
    run_in_child("zdd_diff_const_repeat");
}

/// `Cudd_zddVarsFromBddVars(dd, m)`, `m > 1`, with no BDD variables reads `invpermZ[0]`
/// of an empty array and walks an uninitialised group tree.
#[test]
#[ignore = "C deviation: Cudd_zddVarsFromBddVars with 0 BDD variables and multiplicity > 1 has undefined behaviour (cuddAPI.c:474, 4751)"]
fn zdd_vars_from_bdd_vars_no_bdd_vars_strict() {
    run_in_child("zdd_vars_from_bdd_vars_no_bdd_vars");
}
