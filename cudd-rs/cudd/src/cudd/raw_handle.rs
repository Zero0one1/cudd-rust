//! X-capi core-fix: public inverse of [`DdNode::raw`].
//!
//! The C ABI layer (`cudd-capi`) gives C programs a `DdNode *` for every
//! handle and must turn it back into a handle. It only relies on two facts
//! that hold for every layout of the handle: bit 0 of `raw()` is the
//! complement bit, and `raw()` of a regular handle is even.
//!
//! This is safe Rust: an invalid value only gives an invalid handle, which
//! makes later calls panic (index out of bounds) or misbehave like a stale
//! C pointer, never undefined behaviour.

use super::cudd_int::DdNode;

impl DdNode {
    /// Rebuilds a handle from its [`DdNode::raw`] value.
    #[inline(always)]
    pub fn from_raw(raw: u32) -> DdNode {
        DdNode(raw)
    }
}
