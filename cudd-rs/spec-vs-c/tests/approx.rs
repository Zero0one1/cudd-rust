//! Conformance of the C library to `spec::approx`.

use spec_vs_c::harness::{assert_conforms, run_checks, Stats};
use spec_vs_c::{ops_approx, CImpl, Cfg};

/// Operations where C deviates from its documentation: (spec item, reason).
/// Each has an `#[ignore]`d strict test below. Reproducers: `spec/REPORT.md`.
const KNOWN_DEVIATIONS: &[(&str, &str)] = &[
    (
        "subset_short_paths",
        "C deviation: with hardlimit=1 the result can exceed threshold nodes (doc cuddSubsetSP.c:169-171 \
         promises it never does); threshold=0 makes C fail (NULL, CUDD_INTERNAL_ERROR)",
    ),
    (
        "superset_short_paths",
        "C deviation: same as subset_short_paths (computed on the complement)",
    ),
    (
        "subset_compress",
        "C deviation: threshold=0 makes C fail (NULL, CUDD_INTERNAL_ERROR) via Cudd_SubsetShortPaths",
    ),
    (
        "superset_compress",
        "C deviation: threshold=0 makes C fail (NULL, CUDD_INTERNAL_ERROR) via Cudd_SubsetShortPaths",
    ),
];

fn run_one(check: &str) -> Stats {
    let checks: Vec<_> = ops_approx::checks::<CImpl>().into_iter().filter(|(n, _)| *n == check).collect();
    assert_eq!(checks.len(), 1, "no check named {check}");
    run_checks(&Cfg::from_env(), &checks)
}

fn assert_op_clean(st: &Stats, op: &str) {
    println!("{}", st.table());
    let s = st.ops.get(op).expect("operation not recorded");
    assert_eq!(s.fail, 0, "{op} fails its spec: {:#?}", s.failures);
}

#[test]
fn approx_conforms() {
    let st = run_checks(&Cfg::from_env(), &ops_approx::checks::<CImpl>());
    // `<op>/informative:*` entries measure properties the documentation does not promise.
    let mut known: Vec<(&str, &str)> = KNOWN_DEVIATIONS.to_vec();
    for k in st.ops.keys() {
        if k.contains("/informative") {
            known.push((k.as_str(), "informative: not promised by the documentation"));
        }
    }
    assert_conforms(&st, &known);
}

#[test]
#[ignore = "C deviation: Cudd_SubsetShortPaths exceeds a hard threshold and fails (NULL) for threshold 0"]
fn strict_subset_short_paths() {
    assert_op_clean(&run_one("subset_short_paths"), "subset_short_paths");
}

#[test]
#[ignore = "C deviation: Cudd_SupersetShortPaths exceeds a hard threshold and fails (NULL) for threshold 0"]
fn strict_superset_short_paths() {
    assert_op_clean(&run_one("subset_short_paths"), "superset_short_paths");
}

#[test]
#[ignore = "C deviation: Cudd_SubsetCompress fails (NULL, CUDD_INTERNAL_ERROR) for threshold 0"]
fn strict_subset_compress() {
    assert_op_clean(&run_one("subset_compress"), "subset_compress");
}

#[test]
#[ignore = "C deviation: Cudd_SupersetCompress fails (NULL, CUDD_INTERNAL_ERROR) for threshold 0"]
fn strict_superset_compress() {
    assert_op_clean(&run_one("subset_compress"), "superset_compress");
}
