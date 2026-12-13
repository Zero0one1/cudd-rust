//! Adapters and checks for `spec::approx`.

use crate::cimpl::CImpl;
use crate::harness::Check;
use crate::imp::DdImpl;

/// Operations of `spec::approx` that an implementation under test provides.
pub trait ApproxOps: DdImpl {}

impl ApproxOps for CImpl {}

/// All checks of this category, instantiated for implementation `I`.
pub fn checks<I: ApproxOps>() -> Vec<Check> {
    vec![]
}
