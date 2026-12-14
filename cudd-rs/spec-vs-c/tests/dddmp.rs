//! Conformance of the C library (dddmp) to `spec::dddmp`.

use spec_vs_c::harness::{assert_conforms, run_checks, Check};
use spec_vs_c::{ops_dddmp, CImpl, Cfg, RustImpl};

/// Operations where C deviates from its documentation: (recorded name, reason).
/// Each has an `#[ignore]`d strict test below. See `spec/REPORT.md` for reproducers.
const KNOWN_DEVIATIONS: &[(&str, &str)] = &[
    (
        "dddmp_load@matchauxids_text",
        "C bug: with DDDMP_VAR_MATCHAUXIDS the inverse aux-id table is built only for reading-manager variables \
         whose index occurs in the file's support (dddmpLoad.c:764-766, `invauxids[varmatchauxids[Hdr->ids[i]]]`), \
         so a stored variable whose aux id belongs to another reading variable is 'not found' and matched by ID",
    ),
    ("dddmp_load@matchauxids_binary", "C bug: same as dddmp_load@matchauxids_text (the matching is format-independent)"),
    (
        "dddmp_store_cnf@node",
        "C bug: Dddmp_cuddBddStoreCnf(DDDMP_CNF_MODE_NODE) in a manager whose order is not the identity writes \
         clauses that do not denote f (f = !x0 & !x1 with order [1,0]: the single clause '-3')",
    ),
    (
        "dddmp_store_cnf@constant",
        "C deviates from its doc: the CNF of a constant is 'p cnf -1 0' with no clauses, for 0 as well as 1 \
         (the constant 0 is stored as a satisfiable, empty CNF; the header is not DIMACS)",
    ),
    (
        "dddmp_load_cnf@mode0",
        "C deviates from its doc: Dddmp_cuddBddLoadCnf with mode 0 ('Return the Clauses without Conjunction', \
         dddmpLoadCnf.c:79-85) returns DDDMP_SUCCESS with nRoots = 1 but a NULL root array",
    ),
];

#[test]
fn dddmp_conforms() {
    let st = run_checks(&Cfg::from_env(), &ops_dddmp::checks::<CImpl>());
    assert_conforms(&st, KNOWN_DEVIATIONS);
}

/// Runs all checks and asserts that `op` has no failures.
fn strict(op: &str) {
    let st = run_checks(&Cfg::from_env(), &ops_dddmp::checks::<CImpl>());
    let s = st.ops.get(op).expect("operation was not checked");
    assert_eq!(s.fail, 0, "{op}: {} failures, e.g. {:#?}", s.fail, s.failures);
}

#[test]
#[ignore = "C bug: DDDMP_VAR_MATCHAUXIDS matches only reading variables whose index is in the file's support"]
fn deviation_dddmp_load_matchauxids_text() {
    strict("dddmp_load@matchauxids_text");
}

#[test]
#[ignore = "C bug: DDDMP_VAR_MATCHAUXIDS matches only reading variables whose index is in the file's support"]
fn deviation_dddmp_load_matchauxids_binary() {
    strict("dddmp_load@matchauxids_binary");
}

#[test]
#[ignore = "C bug: CNF node mode with a non-identity order writes wrong clauses"]
fn deviation_dddmp_store_cnf_node() {
    strict("dddmp_store_cnf@node");
}

#[test]
#[ignore = "C deviation: the CNF of a constant is 'p cnf -1 0' with no clauses"]
fn deviation_dddmp_store_cnf_constant() {
    strict("dddmp_store_cnf@constant");
}

#[test]
#[ignore = "C deviation: Dddmp_cuddBddLoadCnf mode 0 returns success with a NULL root array"]
fn deviation_dddmp_load_cnf_mode0() {
    strict("dddmp_load_cnf@mode0");
}

const CHILD_ENV: &str = "SPEC_VS_C_DDDMP_CRASH_CHILD";

/// Runs `ops_dddmp::crashing_checks` for the implementation named by the environment
/// variable (`c` or `rust`); only does something inside the child process.
#[test]
#[ignore = "helper of the crash tests below (runs only in their child process)"]
fn dddmp_crash_child() {
    let Ok(which) = std::env::var(CHILD_ENV) else { return };
    let checks: Vec<Check> =
        if which == "rust" { ops_dddmp::crashing_checks::<RustImpl>() } else { ops_dddmp::crashing_checks::<CImpl>() };
    let st = run_checks(&Cfg::from_env(), &checks);
    assert_conforms(&st, &[]);
}

fn crashing_checks_in_child(which: &str) -> (bool, String) {
    let exe = std::env::current_exe().expect("current test binary");
    let out = std::process::Command::new(exe)
        .args(["--ignored", "--exact", "dddmp_crash_child", "--nocapture", "--test-threads=1"])
        .env(CHILD_ENV, which)
        .output()
        .expect("spawn child test process");
    let err = String::from_utf8_lossy(&out.stderr);
    let tail: String = err.chars().rev().take(800).collect::<Vec<_>>().into_iter().rev().collect();
    (out.status.success(), format!("{:?}\n{tail}", out.status))
}

/// Loading the CNF file stored for a constant ('p cnf -1 0') makes C allocate a negative
/// size ("CUDD: out of memory allocating 18446744073709551612 bytes", process exit).
#[test]
#[ignore = "C bug: Dddmp_cuddBddLoadCnf of the file stored for a constant exits (malloc of a negative size)"]
fn deviation_dddmp_load_cnf_constant() {
    let (ok, msg) = crashing_checks_in_child("c");
    assert!(ok, "child process failed: {msg}");
}

/// The port fails the same way (it panics where C exits); part of the rust_port gate.
#[test]
fn rust_vs_c_dddmp_crashing_checks() {
    let (c_ok, c_msg) = crashing_checks_in_child("c");
    let (r_ok, r_msg) = crashing_checks_in_child("rust");
    assert_eq!(c_ok, r_ok, "C and Rust differ on dddmp_load_cnf@constant:\nC: {c_msg}\nRust: {r_msg}");
}
