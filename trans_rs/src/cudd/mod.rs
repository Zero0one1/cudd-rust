//! Core CUDD library implementation.
//!
//! This module contains the main BDD/ADD/ZDD operations and data structures.

pub mod node;
pub mod manager;
pub mod unique;
pub mod cache;
pub mod bdd;
pub mod add;
pub mod zdd;
pub mod reorder;
pub mod hooks;
pub mod io;
pub mod iter;

pub use node::{NodeId, NodeRef};
pub use manager::DdManager;

/// Constants used throughout the CUDD library.
pub mod constants {
    /// Index used for constant nodes.
    pub const CUDD_CONST_INDEX: u32 = u32::MAX;

    /// Maximum reference count (permanent node).
    pub const CUDD_MAXREF: u32 = u32::MAX;

    /// Default initial number of subtables.
    pub const CUDD_UNIQUE_SLOTS: usize = 256;

    /// Default cache size.
    pub const CUDD_CACHE_SLOTS: usize = 262144;
}
