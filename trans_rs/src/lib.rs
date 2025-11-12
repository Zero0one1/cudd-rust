//! # CUDD - Colorado University Decision Diagram Library (Rust Edition)
//!
//! This is a safe Rust translation of the CUDD library for manipulating:
//! - **BDDs** (Binary Decision Diagrams)
//! - **ADDs** (Algebraic Decision Diagrams)
//! - **ZDDs** (Zero-Suppressed BDDs)
//!
//! ## Features
//!
//! - **Memory Safety**: Eliminates use-after-free, buffer overflows, and memory leaks
//! - **Type Safety**: Compile-time guarantees of correctness
//! - **Performance**: Zero-cost abstractions matching C performance
//! - **Modern**: Idiomatic Rust with iterators, Results, and Options
//!
//! ## Quick Start
//!
//! ```rust
//! use cudd::DdManager;
//!
//! // Create a new manager
//! let mut mgr = DdManager::new();
//!
//! // Create variables
//! let x = mgr.bdd_new_var().unwrap();
//! let y = mgr.bdd_new_var().unwrap();
//!
//! // Perform operations
//! let and_result = mgr.bdd_and(x, y).unwrap();
//! let or_result = mgr.bdd_or(x, y).unwrap();
//! ```
//!
//! ## Architecture
//!
//! The library is organized into modules:
//!
//! - `util` - Core utilities (timing, memory tracking, sorting)
//! - `st` - Symbol table (hash table implementation)
//! - `mtr` - Multi-way tree for variable grouping
//! - `epd` - Extended precision floating-point arithmetic
//! - `cudd` - Main BDD/ADD/ZDD operations
//! - `dddmp` - Serialization/deserialization (optional)

#![deny(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]
#![warn(rust_2018_idioms)]

// Public modules
pub mod error;
pub mod util;
pub mod st;
pub mod mtr;
pub mod epd;
pub mod cudd;

// Re-export main types at crate root
pub use error::{CuddError, Result};
pub use cudd::manager::DdManager;
pub use cudd::node::NodeRef;

// Optional features
#[cfg(feature = "dddmp")]
pub mod dddmp;
