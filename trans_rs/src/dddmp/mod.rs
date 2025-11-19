//! # DDDMP - Decision Diagram Dump Package
//!
//! This module provides serialization and deserialization of BDDs, ADDs, and ZDDs
//! to/from files in text and binary formats.
//!
//! ## Overview
//!
//! The DDDMP format is a standard way to store decision diagrams to disk and load them back.
//! It supports:
//! - Text format (human-readable, suitable for debugging and small diagrams)
//! - Binary format (compact, suitable for large diagrams)
//! - BDDs, ADDs, and ZDDs
//! - Variable names and metadata
//!
//! ## Format
//!
//! The text format consists of a header section followed by a nodes section:
//!
//! ```text
//! .ver DDDMP-2.0
//! .mode A
//! .nnodes 10
//! .nvars 5
//! .nsuppvars 3
//! .suppvarnames x y z
//! .nroots 1
//! .rootids 10
//! .nodes
//! 1 T 1 0 0
//! 2 2 2 1 -1
//! ...
//! .end
//! ```
//!
//! ## Examples
//!
//! ### Text Format (human-readable)
//!
//! ```rust
//! use cudd::DdManager;
//! use cudd::dddmp;
//!
//! let mut mgr = DdManager::new();
//! let x = mgr.bdd_new_var().unwrap();
//! let y = mgr.bdd_new_var().unwrap();
//! let f = mgr.bdd_and(x, y).unwrap();
//!
//! // Save to text file
//! dddmp::save_bdd_text(&mgr, f, "output.bdd").unwrap();
//!
//! // Load from text file
//! let (mut mgr2, f2) = dddmp::load_bdd_text("output.bdd").unwrap();
//! ```
//!
//! ### Binary Format (compact and efficient)
//!
//! ```rust
//! use cudd::DdManager;
//! use cudd::dddmp;
//!
//! let mut mgr = DdManager::new();
//! let x = mgr.bdd_new_var().unwrap();
//! let y = mgr.bdd_new_var().unwrap();
//! let f = mgr.bdd_and(x, y).unwrap();
//!
//! // Save to binary file (more compact)
//! dddmp::save_bdd_binary(&mgr, f, "output.bdd.bin").unwrap();
//!
//! // Load from binary file
//! let (mut mgr2, f2) = dddmp::load_bdd_binary("output.bdd.bin").unwrap();
//! ```

mod text;
mod binary;

pub use text::{save_bdd_text, save_add_text, load_bdd_text, load_add_text};
pub use binary::{save_bdd_binary, save_add_binary, save_zdd_binary, load_bdd_binary, load_add_binary, load_zdd_binary};

/// Serialization format
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Text format (ASCII, human-readable)
    Text,
    /// Binary format (compact)
    Binary,
}

/// Variable information to include in the file
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarInfo {
    /// Default (no extra info)
    Default,
    /// Variable IDs
    Ids,
    /// Variable names
    Names,
}

/// DDDMP file header
#[derive(Debug, Clone)]
pub(crate) struct DddmpHeader {
    /// Version string
    pub version: String,
    /// Format mode ('A' for text, 'B' for binary)
    pub mode: char,
    /// Type of diagram (BDD, ADD, ZDD)
    pub dd_type: DdType,
    /// Variable info type
    pub varinfo: VarInfo,
    /// Number of nodes
    pub nnodes: usize,
    /// Total number of variables in manager
    pub nvars: usize,
    /// Number of support variables (actually used)
    pub nsuppvars: usize,
    /// Support variable names
    pub suppvarnames: Vec<String>,
    /// Ordered variable names (all variables)
    #[allow(dead_code)]
    pub orderedvarnames: Option<Vec<String>>,
    /// Variable IDs
    pub ids: Vec<usize>,
    /// Permutation IDs
    pub permids: Vec<usize>,
    /// Auxiliary IDs
    pub auxids: Vec<usize>,
    /// Number of root nodes
    pub nroots: usize,
    /// Root node IDs (negative = complemented)
    pub rootids: Vec<isize>,
    /// Root names (optional)
    #[allow(dead_code)]
    pub rootnames: Option<Vec<String>>,
}

/// Type of decision diagram
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DdType {
    /// Binary Decision Diagram
    BDD,
    /// Algebraic Decision Diagram
    ADD,
    /// Zero-Suppressed Decision Diagram
    ZDD,
}

impl Default for DddmpHeader {
    fn default() -> Self {
        Self {
            version: "DDDMP-2.0".to_string(),
            mode: 'A',
            dd_type: DdType::BDD,
            varinfo: VarInfo::Default,
            nnodes: 0,
            nvars: 0,
            nsuppvars: 0,
            suppvarnames: Vec::new(),
            orderedvarnames: None,
            ids: Vec::new(),
            permids: Vec::new(),
            auxids: Vec::new(),
            nroots: 1,
            rootids: Vec::new(),
            rootnames: None,
        }
    }
}
