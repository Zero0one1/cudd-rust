//! Conformance of the C library to `spec::mgr` (limits, error codes, hooks, parameters,
//! variable flags).

use spec_vs_c::harness::{assert_conforms, run_checks};
use spec_vs_c::{ops_mgr, CImpl, Cfg};

/// Operations where C deviates from its documentation: (recorded name, reason).
/// Each has an `#[ignore]`d strict test below. See `spec/REPORT.md` for reproducers.
const KNOWN_DEVIATIONS: &[(&str, &str)] = &[
    (
        "bdd_and_limit",
        "C deviates from its doc: Cudd_bddAndLimit returns results that needed far more than `limit` new nodes \
         (e.g. limit 21, 75 new nodes) with CUDD_NO_ERROR; the limit (as maxLive) is only checked when the node \
         free list is empty (cuddAllocNode, cuddTable.c:234-249)",
    ),
    (
        "max_live",
        "C deviates from its doc: after Cudd_SetMaxLive the package keeps returning results past the limit \
         (e.g. maxLive 245, 298 live nodes after the call); the limit is only checked when the node free list is \
         empty (cuddTable.c:234-249)",
    ),
    (
        "bdd_var_is_bound",
        "C deviates from its doc (M-9): Cudd_bddVarIsBound returns the bindVar flag (1 after Cudd_bddBindVar, \
         0 initially), the opposite of '@details This function returns 1 if a variable is enabled for sifting' \
         (cuddAPI.c:4283-4291)",
    ),
];

#[test]
fn mgr_conforms() {
    let st = run_checks(&Cfg::from_env(), &ops_mgr::checks::<CImpl>());
    assert_conforms(&st, KNOWN_DEVIATIONS);
}

/// Runs all checks and asserts that `op` has no failures.
fn strict(op: &str) {
    let st = run_checks(&Cfg::from_env(), &ops_mgr::checks::<CImpl>());
    let s = st.ops.get(op).expect("operation was not checked");
    assert_eq!(s.fail, 0, "{op}: {} failures, e.g. {:#?}", s.fail, s.failures);
}

#[test]
#[ignore = "C deviation: Cudd_bddAndLimit exceeds its node limit without returning NULL"]
fn deviation_bdd_and_limit() {
    strict("bdd_and_limit");
}

#[test]
#[ignore = "C deviation: Cudd_SetMaxLive is not enforced until the free list is empty"]
fn deviation_max_live() {
    strict("max_live");
}

#[test]
#[ignore = "C deviation: Cudd_bddVarIsBound has the opposite polarity of its doc"]
fn deviation_bdd_var_is_bound() {
    strict("bdd_var_is_bound");
}
