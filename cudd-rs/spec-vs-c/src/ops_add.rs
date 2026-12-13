//! Adapters and checks for `spec::add`.

use crate::cimpl::CImpl;
use crate::harness::Check;
use crate::imp::DdImpl;

/// Operations of `spec::add` that an implementation under test provides.
pub trait AddOps: DdImpl {}

impl AddOps for CImpl {}

/// All checks of this category, instantiated for implementation `I`.
pub fn checks<I: AddOps>() -> Vec<Check> {
    vec![]
}
