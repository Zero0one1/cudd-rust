//! Utility functions and types.
//!
//! This module provides low-level utilities used throughout the CUDD library:
//! - Timing and performance measurement
//! - Memory tracking
//! - Sorting utilities
//! - String operations

pub mod timing;
pub mod memory;
pub mod sorting;

pub use timing::{CpuStats, Timer};
pub use memory::MemoryTracker;
pub use sorting::{cudd_sort, cudd_stable_sort};
