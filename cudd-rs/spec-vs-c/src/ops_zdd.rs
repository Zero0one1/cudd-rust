//! Adapters and checks for `spec::zdd`.

use crate::cimpl::CImpl;
use crate::harness::Check;
use crate::imp::DdImpl;

/// Operations of `spec::zdd` that an implementation under test provides.
pub trait ZddOps: DdImpl {}

impl ZddOps for CImpl {}

/// All checks of this category, instantiated for implementation `I`.
pub fn checks<I: ZddOps>() -> Vec<Check> {
    vec![]
}
