//! Conformance of the C library to `spec::extra` (matrix readers, daVinci, zddPrintCover,
//! reordering reports, and the remaining dddmp formats).

use spec_vs_c::harness::{assert_conforms, run_checks, Check};
use spec_vs_c::{ops_extra, CImpl, Cfg, RustImpl};

/// Operations where C deviates from its documentation: (recorded name, reason).
/// Each has an `#[ignore]`d strict test below. See `spec/REPORT.md` for reproducers.
const KNOWN_DEVIATIONS: &[(&str, &str)] = &[
    (
        "zdd_print_cover",
        "C bug: Cudd_zddPrintCover prints '@' for a variable when a ZDD node has equal children (a cover holding \
         a cube both with and without a literal, e.g. {x0, 1}): zddPrintCoverAux sets list[index] = 2, which \
         the printer maps to '@' ('should never happen', cuddZddUtil.c:1040-1041, 1055-1058)",
    ),
    (
        "print_grouped_order",
        "C bug: Mtr_PrintGroupedOrder omits the ',' after a group when exactly one level of the parent follows \
         it ('(0,(1,2)(3))'): the test is `level < root->low + root->size - 1` instead of `< root->low + \
         root->size` (src_c/mtr/mtrGroup.c:658)",
    ),
    (
        "dddmp_store_smv@syntax",
        "C deviates from its doc: the 'SMV notation' written by Dddmp_cuddBdd[Array]StoreSmv ends only the \
         constant's DEFINE line with ';' (node and output definitions have none, dddmpStoreMisc.c:1357-1362, 1509-1513), \
         so the file is not valid SMV",
    ),
    (
        "dddmp_header_load_cnf",
        "C bug: Dddmp_cuddBddArrayStoreCnf writes '.nsuppvars' as the sum of the roots' support sizes (no union, \
         dddmpStoreCnf.c:370-388), so Dddmp_cuddHeaderLoadCnf returns too many support variables and reads \
         varIds past the '.ids' line",
    ),
];

#[test]
fn extra_conforms() {
    let st = run_checks(&Cfg::from_env(), &ops_extra::checks::<CImpl>());
    assert_conforms(&st, KNOWN_DEVIATIONS);
}

/// Runs all checks and asserts that `op` has no failures.
fn strict(op: &str) {
    let st = run_checks(&Cfg::from_env(), &ops_extra::checks::<CImpl>());
    let s = st.ops.get(op).expect("operation was not checked");
    assert_eq!(s.fail, 0, "{op}: {} failures, e.g. {:#?}", s.fail, s.failures);
}

#[test]
#[ignore = "C bug: Cudd_zddPrintCover prints '@' for nodes with equal children"]
fn deviation_zdd_print_cover() {
    strict("zdd_print_cover");
}

#[test]
#[ignore = "C bug: Cudd_PrintGroupedOrder omits a ',' after some groups"]
fn deviation_print_grouped_order() {
    strict("print_grouped_order");
}

#[test]
#[ignore = "C deviation: the SMV store leaves DEFINE lines without ';'"]
fn deviation_dddmp_store_smv_syntax() {
    strict("dddmp_store_smv@syntax");
}

#[test]
#[ignore = "C bug: the CNF array store writes a wrong .nsuppvars"]
fn deviation_dddmp_header_load_cnf() {
    strict("dddmp_header_load_cnf");
}

const CHILD_ENV: &str = "SPEC_VS_C_EXTRA_CRASH_CHILD";

/// Runs `ops_extra::crashing_checks` for the implementation named by the environment
/// variable (`c` or `rust`); only does something inside the child process.
#[test]
#[ignore = "helper of the crash tests below (runs only in their child process)"]
fn extra_crash_child() {
    let Ok(which) = std::env::var(CHILD_ENV) else { return };
    let checks: Vec<Check> =
        if which == "rust" { ops_extra::crashing_checks::<RustImpl>() } else { ops_extra::crashing_checks::<CImpl>() };
    let st = run_checks(&Cfg::from_env(), &checks);
    assert_conforms(&st, &[]);
}

fn crashing_checks_in_child(which: &str) -> (bool, String) {
    let exe = std::env::current_exe().expect("current test binary");
    let out = std::process::Command::new(exe)
        .args(["--ignored", "--exact", "extra_crash_child", "--nocapture", "--test-threads=1"])
        .env(CHILD_ENV, which)
        .output()
        .expect("spawn child test process");
    let err = String::from_utf8_lossy(&out.stderr);
    let tail: String = err.chars().rev().take(800).collect::<Vec<_>>().into_iter().rev().collect();
    (out.status.success(), format!("{:?}\n{tail}", out.status))
}

/// `Dddmp_cuddBddArrayLoadCnf` of a file with two or three roots: root i takes the clauses
/// up to and *including* the first clause of root i + 1 (`toLine = rootids[i+1]`,
/// dddmpLoadCnf.c:987), and that clause is dereferenced twice; wrong roots, then a
/// segmentation fault.
#[test]
#[ignore = "C bug: Dddmp_cuddBddArrayLoadCnf with several roots returns wrong roots and crashes"]
fn deviation_dddmp_array_load_cnf_multi() {
    let (ok, msg) = crashing_checks_in_child("c");
    assert!(ok, "child process failed: {msg}");
}

/// The port fails the same way (wrong roots, then a panic in load_cnf.rs); part of the
/// rust_port gate.
#[test]
fn rust_vs_c_extra_crashing_checks() {
    let (c_ok, c_msg) = crashing_checks_in_child("c");
    let (r_ok, r_msg) = crashing_checks_in_child("rust");
    assert_eq!(c_ok, r_ok, "C and Rust differ on dddmp_array_load_cnf@multi:\nC: {c_msg}\nRust: {r_msg}");
}
