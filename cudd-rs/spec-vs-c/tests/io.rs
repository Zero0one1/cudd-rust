//! Conformance of the C library to `spec::io` (printing and dumping, read back).

use spec_vs_c::harness::{assert_conforms, run_checks};
use spec_vs_c::{ops_io, CImpl, Cfg, RustImpl};

/// Operations where C deviates from its documentation: (recorded name, reason).
/// Each has an `#[ignore]`d strict test below. See `spec/REPORT.md` for reproducers.
const KNOWN_DEVIATIONS: &[(&str, &str)] = &[
    (
        "dump_factored_form",
        "C bug: Cudd_DumpFactoredForm closes a parenthesised complemented ELSE factor with '(' instead of ')' \
         (cuddExport.c:1387; the string version, cuddExport.c:1478, is right), e.g. 'f0 = x0 * (x1 * x2) + \
         !x0 * !(x1 * x2('",
    ),
    (
        "print_debug@zero",
        "C deviates from its doc: for the zero BDD/ADD and pr > 0, Cudd_PrintDebug prints ': is the zero DD' \
         instead of the documented statistics (and products/node list) (cuddUtil.c:329-333)",
    ),
];

#[test]
fn io_conforms() {
    let st = run_checks(&Cfg::from_env(), &ops_io::checks::<CImpl>());
    assert_conforms(&st, KNOWN_DEVIATIONS);
}

/// Runs all checks and asserts that `op` has no failures.
fn strict(op: &str) {
    let st = run_checks(&Cfg::from_env(), &ops_io::checks::<CImpl>());
    let s = st.ops.get(op).expect("operation was not checked");
    assert_eq!(s.fail, 0, "{op}: {} failures, e.g. {:#?}", s.fail, s.failures);
}

#[test]
#[ignore = "C bug: Cudd_DumpFactoredForm prints '(' for a closing parenthesis"]
fn deviation_dump_factored_form() {
    strict("dump_factored_form");
}

#[test]
#[ignore = "C deviation: Cudd_PrintDebug of the zero DD prints no statistics"]
fn deviation_print_debug_zero() {
    strict("print_debug@zero");
}

/// Regression test for a fixed port bug: the port named BLIF nodes by their small
/// arena index, so without inames a node (e.g. the constant, `1`) could be named
/// like an input and the network read back computed another function.
#[test]
fn rust_dump_blif_regression() {
    let st = run_checks(&Cfg::from_env(), &ops_io::checks::<RustImpl>());
    for op in ["dump_blif", "dump_blif_body"] {
        let s = &st.ops[op];
        assert_eq!(s.fail, 0, "{op}: {} failures, e.g. {:#?}", s.fail, s.failures);
    }
}
