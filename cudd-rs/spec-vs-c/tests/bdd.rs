//! Conformance of the C library to `spec::bdd`.

use spec_vs_c::harness::{assert_conforms, run_checks, Check};
use spec_vs_c::{ops_bdd, CImpl, Cfg};

/// Operations where C deviates from its documentation: (spec item, reason).
/// Each has an `#[ignore]`d strict test below.
const KNOWN_DEVIATIONS: &[(&str, &str)] = &[
    (
        "inequality/N=0",
        "Cudd_Inequality with N = 0 returns 1 iff c >= 0, but 0 - 0 >= c holds iff c <= 0 (cuddPriority.c:731-733)",
    ),
    ("bdd_and_limit/uint_max", LIMIT_OVERFLOW),
    ("bdd_or_limit/uint_max", LIMIT_OVERFLOW),
    ("bdd_xnor_limit/uint_max", LIMIT_OVERFLOW),
    ("bdd_ite_limit/uint_max", LIMIT_OVERFLOW),
    ("bdd_exist_abstract_limit/uint_max", LIMIT_OVERFLOW),
    ("bdd_and_abstract_limit/uint_max", LIMIT_OVERFLOW),
];

const LIMIT_OVERFLOW: &str = "*Limit functions compute maxLive = live + limit in unsigned int, which wraps for \
     limit near UINT_MAX, so they return NULL (CUDD_TOO_MANY_NODES) as soon as the node free list is exhausted \
     although far fewer than `limit` new nodes are needed (e.g. cuddBddIte.c:356, cuddTable.c:245)";

#[test]
fn bdd_conforms() {
    let st = run_checks(&Cfg::from_env(), &ops_bdd::checks::<CImpl>());
    assert_conforms(&st, KNOWN_DEVIATIONS);
}

/// Runs the named checks and asserts that the listed operations have no failures.
fn strict(check_names: &[&str], ops: &[&str]) {
    let checks: Vec<Check> = ops_bdd::checks::<CImpl>().into_iter().filter(|(n, _)| check_names.contains(n)).collect();
    assert_eq!(checks.len(), check_names.len());
    let st = run_checks(&Cfg::from_env(), &checks);
    println!("{}", st.table());
    for op in ops {
        let s = st.ops.get(*op).unwrap_or_else(|| panic!("{op} not recorded"));
        assert_eq!(s.fail, 0, "{op} fails its spec: {:?}", s.failures);
    }
}

#[test]
#[ignore = "C deviation: Cudd_Inequality with N = 0 has the result inverted (returns 1 iff c >= 0)"]
fn deviation_inequality_n0() {
    strict(&["inequality"], &["inequality/N=0"]);
}

#[test]
#[ignore = "C deviation: *Limit functions overflow maxLive for limit near UINT_MAX and return NULL spuriously"]
fn deviation_limit_uint_max() {
    strict(
        &["limit/uint_max"],
        &[
            "bdd_and_limit/uint_max",
            "bdd_or_limit/uint_max",
            "bdd_xnor_limit/uint_max",
            "bdd_ite_limit/uint_max",
            "bdd_exist_abstract_limit/uint_max",
            "bdd_and_abstract_limit/uint_max",
        ],
    );
}

/// `Cudd_bddAndAbstract` with a cube containing a negative literal (`x1'`): the C code
/// reads `cube->index` through the complemented pointer and crashes (SIGSEGV). The doc
/// ("abstracts the variables in cube") does not require a positive cube; the sibling
/// functions `Cudd_bddExistAbstract` etc. reject such cubes with NULL. Classified as an
/// undocumented precondition with undefined behaviour (AMBIGUITIES B-1), not as a doc
/// violation. Runs the call in a child process so the crash cannot kill the test binary.
#[test]
#[ignore = "undocumented precondition: Cudd_bddAndAbstract crashes (SIGSEGV) on a cube with a negative literal"]
fn crash_and_abstract_negative_literal_cube() {
    use spec::Tt;
    use spec_vs_c::ops_bdd::BddOps;
    use spec_vs_c::DdImpl;
    if std::env::var_os("SPEC_VS_C_CHILD").is_some() {
        let n = 3;
        let mut d = CImpl::new(n, 0);
        let f = Tt::var(n, 1).xor(&Tt::var(n, 2));
        let (bf, one, cube) = (d.bdd_from_tt(&f), d.bdd_one(), d.bdd_from_tt(&Tt::var(n, 1).not()));
        let res = d.bdd_and_abstract(bf, one, cube).map(|r| d.bdd_to_tt(r));
        // Acceptable outcomes: NULL, or the abstraction of the cube's variables.
        assert!(res.is_none() || res == Some(f.exists(0b10)), "got {res:?}");
        return;
    }
    let exe = std::env::current_exe().unwrap();
    let status = std::process::Command::new(exe)
        .args(["--ignored", "--exact", "crash_and_abstract_negative_literal_cube", "--nocapture"])
        .env("SPEC_VS_C_CHILD", "1")
        .status()
        .unwrap();
    assert!(status.success(), "child process failed: {status}");
}
