//! Conformance of the C library to `spec::approx`.

use spec_vs_c::harness::{assert_conforms, run_checks};
use spec_vs_c::{ops_approx, CImpl, Cfg};

/// Operations where C deviates from its documentation: (spec item, reason).
/// Each has an `#[ignore]`d strict test below.
const KNOWN_DEVIATIONS: &[(&str, &str)] = &[];

#[test]
fn approx_conforms() {
    let st = run_checks(&Cfg::from_env(), &ops_approx::checks::<CImpl>());
    assert_conforms(&st, KNOWN_DEVIATIONS);
}
