//! Binary format serialization for decision diagrams.
//!
//! Binary format is more compact than text format and suitable for large diagrams.
//! Implementation is deferred to a future version.

use std::path::Path;

use crate::{CuddError, Result};
use crate::cudd::manager::DdManager;
use crate::cudd::node::NodeRef;

/// Save a BDD to a binary file.
///
/// **Note**: Binary format is not yet implemented. Use text format instead.
pub fn save_bdd_binary<P: AsRef<Path>>(
    _mgr: &DdManager,
    _root: NodeRef,
    _path: P,
) -> Result<()> {
    Err(CuddError::NotImplemented("Binary format serialization not yet implemented".to_string()))
}

/// Save an ADD to a binary file.
///
/// **Note**: Binary format is not yet implemented. Use text format instead.
pub fn save_add_binary<P: AsRef<Path>>(
    _mgr: &DdManager,
    _root: NodeRef,
    _path: P,
) -> Result<()> {
    Err(CuddError::NotImplemented("Binary format serialization not yet implemented".to_string()))
}

/// Load a BDD from a binary file.
///
/// **Note**: Binary format is not yet implemented. Use text format instead.
pub fn load_bdd_binary<P: AsRef<Path>>(_path: P) -> Result<(DdManager, NodeRef)> {
    Err(CuddError::NotImplemented("Binary format deserialization not yet implemented".to_string()))
}

/// Load an ADD from a binary file.
///
/// **Note**: Binary format is not yet implemented. Use text format instead.
pub fn load_add_binary<P: AsRef<Path>>(_path: P) -> Result<(DdManager, NodeRef)> {
    Err(CuddError::NotImplemented("Binary format deserialization not yet implemented".to_string()))
}
