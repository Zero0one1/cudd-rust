//! Conformance of the C library to `spec::add`.

use spec_vs_c::harness::{assert_conforms, run_checks};
use spec_vs_c::{ops_add, CImpl, Cfg};

/// Operations where C deviates from its documentation: (recorded name, reason).
/// Each has an `#[ignore]`d strict test below. See `spec/REPORT.md` for reproducers.
const KNOWN_DEVIATIONS: &[(&str, &str)] = &[
    ("add_eval_const@f_zero", "f == 0 and g constant: C returns g instead of the documented background value"),
    ("add_matrix_multiply@reuse", "computed-table key omits the summation variables z: a second call on the same A, B with another z returns the first result"),
    ("add_new_var_at_level@beyond", "level > number of variables: C returns the variable with index `level`, not 'largest previous index plus 1'"),
    ("add_non_sim_compose", "both branches of a substituted variable share one computed-table key (key quantified), so the else branch can reuse the then result"),
    ("add_residue@tc", "CUDD_RESIDUE_TC has no effect: the two's-complement weight is applied after the last bit has been processed"),
    ("add_round_off@second_n", "computed-table key omits N: a second call on the same ADD with another N returns the first result"),
    ("count_minterm_add@constant_table", "CountMinterm creates constants below epsilon while epsilon is 0; afterwards addConst(0.0) can return one of them instead of the arithmetic zero"),
    ("equal_sup_norm@boundary", "documented 'less than or equal to the tolerance', C tests strictly less"),
    ("equal_sup_norm@reuse", "computed-table key omits the tolerance: a success with a large tolerance is reused for a smaller one"),
];

#[test]
fn add_conforms() {
    let st = run_checks(&Cfg::from_env(), &ops_add::checks::<CImpl>());
    assert_conforms(&st, KNOWN_DEVIATIONS);
}

/// Runs the check named `check` and asserts that the recorded operation `op` never fails.
fn strict(check: &str, op: &str) {
    let checks: Vec<_> = ops_add::checks::<CImpl>().into_iter().filter(|(n, _)| *n == check).collect();
    assert_eq!(checks.len(), 1, "no check named {check}");
    let st = run_checks(&Cfg::from_env(), &checks);
    let s = st.ops.get(op).unwrap_or_else(|| panic!("{op} not recorded"));
    assert_eq!(s.fail, 0, "{op}: {} failures, e.g. {:?}", s.fail, s.failures);
}

#[test]
#[ignore = "C deviation: Cudd_addEvalConst(f = 0, g constant) returns g, not the background (cuddAddIte.c:252-254)"]
fn dev_add_eval_const_f_zero() {
    strict("add_eval_const", "add_eval_const@f_zero");
}

#[test]
#[ignore = "C deviation: Cudd_addMatrixMultiply caches on (A,B) only, ignoring z (cuddMatMult.c:378-380)"]
fn dev_add_matrix_multiply_reuse() {
    strict("add_matrix_multiply", "add_matrix_multiply@reuse");
}

#[test]
#[ignore = "C deviation: Cudd_addNewVarAtLevel(level > size) returns Cudd_addIthVar(level) (cuddAPI.c:151)"]
fn dev_add_new_var_at_level_beyond() {
    strict("add_new_var_at_level", "add_new_var_at_level@beyond");
}

#[test]
#[ignore = "C deviation: Cudd_addNonSimCompose gives wrong results (shared cache key for both branches, cuddCompose.c:1494-1506, 1464)"]
fn dev_add_non_sim_compose() {
    strict("add_non_sim_compose", "add_non_sim_compose");
}

#[test]
#[ignore = "C deviation: CUDD_RESIDUE_TC is a no-op in Cudd_addResidue (cuddAddWalsh.c:235-239)"]
fn dev_add_residue_tc() {
    strict("add_residue", "add_residue@tc");
}

#[test]
#[ignore = "C deviation: Cudd_addRoundOff caches on f only, ignoring N (cuddAddNeg.c:238-239)"]
fn dev_add_round_off_second_n() {
    strict("add_round_off", "add_round_off@second_n");
}

#[test]
#[ignore = "C deviation: Cudd_CountMinterm leaves sub-epsilon constants that later shadow 0.0 (cuddUtil.c:604-607, cuddTable.c:1542-1558)"]
fn dev_count_minterm_add_constant_table() {
    strict("count_minterm_add@constant_table", "count_minterm_add@constant_table");
}

#[test]
#[ignore = "C deviation: Cudd_EqualSupNorm uses |f-g| < tolerance, documented <= (cuddSat.c:780, cuddInt.h:893)"]
fn dev_equal_sup_norm_boundary() {
    strict("equal_sup_norm", "equal_sup_norm@boundary");
}

#[test]
#[ignore = "C deviation: Cudd_EqualSupNorm caches successes on (f,g), ignoring the tolerance (cuddSat.c:796-801)"]
fn dev_equal_sup_norm_reuse() {
    strict("equal_sup_norm", "equal_sup_norm@reuse");
}
