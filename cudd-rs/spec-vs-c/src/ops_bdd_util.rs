//! Adapters and checks for `spec::bdd_util`.

use crate::cimpl::CImpl;
use crate::harness::Check;
use crate::imp::DdImpl;

/// Operations of `spec::bdd_util` that an implementation under test provides.
pub trait BddUtilOps: DdImpl {}

impl BddUtilOps for CImpl {}

/// All checks of this category, instantiated for implementation `I`.
pub fn checks<I: BddUtilOps>() -> Vec<Check> {
    vec![]
}
