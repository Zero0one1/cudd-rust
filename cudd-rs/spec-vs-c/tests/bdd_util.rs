//! Conformance of the C library to `spec::bdd_util`.

use spec_vs_c::harness::{assert_conforms, run_checks};
use spec_vs_c::{ops_bdd_util, CImpl, Cfg};

/// Operations where C deviates from its documentation: (recorded name, reason).
/// Each has an `#[ignore]`d strict test below. See `spec/REPORT.md` for reproducers.
const KNOWN_DEVIATIONS: &[(&str, &str)] = &[
    (
        "bdd_np_and",
        "C bug: only the top variable of g is quantified (the recursion continues with plain AND, \
         cuddGenCof.c:1160), so the result can depend on variables not in f; and NPAnd(f, f) returns 1 \
         instead of f (cuddGenCof.c:1086-1088)",
    ),
    (
        "cof_minterm",
        "C bug: for a constant DD with more than one manager variable Cudd_CofMinterm reads \
         values[size-1] of a 1-element array (cuddSign.c:126-135): out-of-bounds read, garbage results",
    ),
    (
        "epd_count_minterm",
        "C bug: for the constant 0 BDD the count is max - max normalized by EpdNormalize, which turns 0.0 \
         into 1.0 * 2^(e-1023) (epd.c:745-816), so a tiny non-zero number is returned instead of 0",
    ),
    (
        "subset_with_mask_vars",
        "C bug: weight[i] is computed for the i-th mask variable but looked up by variable index \
         (cuddUtil.c:1719-1728 vs 3991); also C prefers THEN for weight == 0 where the doc says 'greater than 0.0'",
    ),
    (
        "bdd_char_to_vect",
        "C deviates from its doc: components can be larger than the BDD of f (e.g. n=4, f=0x959A: size 7 > 6; \
         f=1: projections of size 2 > 1), and NULL is returned in a manager with 0 variables",
    ),
    (
        "bdd_constrain_decomp",
        "C deviates from its doc on f = 0: all components are 1, so their conjunction is 1, not f \
         (cuddGenCof.c:1520 returns before any component is set)",
    ),
    (
        "bdd_largest_prime_unate",
        "C deviates on f = 0: returns the constant 1, which is not an implicant of 0 (cuddSat.c:1674-1690)",
    ),
    (
        "foreach_prime_irredundant",
        "doc contradiction, not a C bug: Cudd_FirstPrime (cuddUtil.c:2089-2091) promises an irredundant cover, \
         Cudd_ForeachPrime (cudd.h:403-404) says 'not necessarily irredundant'; C's greedy cover can be redundant",
    ),
];

#[test]
fn bdd_util_conforms() {
    let st = run_checks(&Cfg::from_env(), &ops_bdd_util::checks::<CImpl>());
    assert_conforms(&st, KNOWN_DEVIATIONS);
}

/// Runs all checks and asserts that `op` has no failures.
fn strict(op: &str) {
    let st = run_checks(&Cfg::from_env(), &ops_bdd_util::checks::<CImpl>());
    let s = st.ops.get(op).expect("operation was not checked");
    assert_eq!(s.fail, 0, "{op}: {} failures, e.g. {:#?}", s.fail, s.failures);
}

#[test]
#[ignore = "C deviation: Cudd_bddNPAnd result may depend on variables not in f; NPAnd(f,f) = 1"]
fn deviation_bdd_np_and() {
    strict("bdd_np_and");
}

#[test]
#[ignore = "C deviation: Cudd_CofMinterm reads out of bounds for constant DDs"]
fn deviation_cof_minterm() {
    strict("cof_minterm");
}

#[test]
#[ignore = "C deviation: Cudd_EpdCountMinterm of the zero BDD is a tiny non-zero number"]
fn deviation_epd_count_minterm() {
    strict("epd_count_minterm");
}

#[test]
#[ignore = "C deviation: Cudd_SubsetWithMaskVars indexes mask-variable weights by position"]
fn deviation_subset_with_mask_vars() {
    strict("subset_with_mask_vars");
}

#[test]
#[ignore = "C deviation: Cudd_bddCharToVect components can be larger than f's BDD"]
fn deviation_bdd_char_to_vect() {
    strict("bdd_char_to_vect");
}

#[test]
#[ignore = "C deviation: Cudd_bddConstrainDecomp of 0 is all ones"]
fn deviation_bdd_constrain_decomp() {
    strict("bdd_constrain_decomp");
}

#[test]
#[ignore = "C deviation: Cudd_bddLargestPrimeUnate of 0 returns 1"]
fn deviation_bdd_largest_prime_unate() {
    strict("bdd_largest_prime_unate");
}

#[test]
#[ignore = "doc contradiction: Cudd_FirstPrime promises an irredundant cover, cudd.h does not"]
fn deviation_foreach_prime_irredundant() {
    strict("foreach_prime_irredundant");
}

/// `Cudd_SplitSet(S, xVars, n, m)` with `|S| < m <= 2^n` overflows the stack in C
/// (unbounded recursion in `mintermsFromUniverse`, cuddSplit.c:533-570), so the check runs
/// in a child process; the doc requires NULL ("@return a BDD with m minterms of the on-set
/// of S if successful; NULL otherwise", cuddSplit.c:99).
#[test]
#[ignore = "C deviation: Cudd_SplitSet with m > |S| crashes (stack overflow) instead of returning NULL"]
fn deviation_split_set_infeasible() {
    if std::env::var_os("SPEC_SPLITSET_CHILD").is_some() {
        let st = run_checks(&Cfg::from_env(), &ops_bdd_util::crashing_checks::<CImpl>());
        assert_conforms(&st, &[]);
        return;
    }
    let exe = std::env::current_exe().expect("test executable");
    let out = std::process::Command::new(exe)
        .args(["--ignored", "--exact", "deviation_split_set_infeasible", "--test-threads=1", "--nocapture"])
        .env("SPEC_SPLITSET_CHILD", "1")
        .output()
        .expect("spawn child test process");
    let err = String::from_utf8_lossy(&out.stderr);
    let tail: String = err.chars().rev().take(800).collect::<Vec<_>>().into_iter().rev().collect();
    assert!(out.status.success(), "child process failed ({:?}); stderr tail:\n{tail}", out.status);
}
