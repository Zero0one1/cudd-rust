//! Port of the `dddmp` package (`dddmp/*.c`): storing and loading BDDs, ADDs
//! and CNF formulas to and from files.
//!
//! Every C file has its own module. The public functions are free functions
//! named after the C functions without the `Dddmp_` prefix
//! (`Dddmp_cuddBddStore` -> [`cudd_bdd_store`]); internal `Dddmp*` functions
//! keep their prefix (`DddmpCuddBddArrayStore` -> `dddmp_cudd_bdd_array_store`).
//!
//! C `FILE *` arguments:
//! * output: `Option<&mut dyn Write>`; when `None`, the file named by the
//!   `fname` argument is created, exactly where C calls `fopen(fname, "w")`;
//! * input: `Option<&mut DddmpFile>` ([`DddmpFile`] emulates the C stdio
//!   functions used by the loaders: `fscanf`, `fgets`, `fread`, `feof`), and
//!   `None` opens the file named by `file`.
//!
//! As in C, storing a DD temporarily unlinks its nodes from the unique table
//! and stores the node numbers in the `next` field of the nodes (see
//! `node_bdd.rs`). The numbering, and therefore the stored files, are
//! identical to the C ones.
//!
//! C `char **` name arrays become slices of `Option<String>` (`None` is a C
//! `NULL` entry). Arrays the C code may modify (it fills missing names with
//! `DUMMY<i>`) are passed as `&mut`.

#![allow(clippy::too_many_arguments)]

pub mod binary;
pub mod convert;
pub mod cstdio;
pub mod dbg;
pub mod load;
pub mod load_cnf;
pub mod node_add;
pub mod node_bdd;
pub mod node_cnf;
mod shim;
pub mod store_add;
pub mod store_bdd;
pub mod store_cnf;
pub mod store_misc;
pub mod util;

pub use self::convert::{bin2_text, text2_bin};
pub use self::cstdio::DddmpFile;
pub use self::dbg::cudd_bdd_display_binary;
pub use self::load::{cudd_add_array_load, cudd_add_load, cudd_bdd_array_load, cudd_bdd_load, cudd_header_load};
pub use self::load_cnf::{cudd_bdd_array_load_cnf, cudd_bdd_load_cnf, cudd_header_load_cnf};
pub use self::store_add::{cudd_add_array_store, cudd_add_store};
pub use self::store_bdd::{cudd_bdd_array_store, cudd_bdd_store};
pub use self::store_cnf::{cudd_bdd_array_store_cnf, cudd_bdd_store_cnf};
pub use self::store_misc::{
    cudd_bdd_array_store_blif, cudd_bdd_array_store_prefix, cudd_bdd_array_store_smv, cudd_bdd_store_blif,
    cudd_bdd_store_prefix, cudd_bdd_store_smv,
};

/*---------------------------------------------------------------------------*/
/* Constant declarations (dddmp.h)                                           */
/*---------------------------------------------------------------------------*/

/// `DDDMP_VERSION`.
pub const DDDMP_VERSION: &str = "DDDMP-2.0";

/// `DDDMP_FAILURE`.
pub const DDDMP_FAILURE: i32 = 0;
/// `DDDMP_SUCCESS`.
pub const DDDMP_SUCCESS: i32 = 1;

/// `DDDMP_MODE_TEXT` (`(int)'A'`).
pub const DDDMP_MODE_TEXT: i32 = b'A' as i32;
/// `DDDMP_MODE_BINARY` (`(int)'B'`).
pub const DDDMP_MODE_BINARY: i32 = b'B' as i32;
/// `DDDMP_MODE_DEFAULT` (`(int)'D'`).
pub const DDDMP_MODE_DEFAULT: i32 = b'D' as i32;

/* Constants of dddmpInt.h: codes of the binary format. */

/// `DDDMP_TERMINAL`.
pub(crate) const DDDMP_TERMINAL: u8 = 0;
/// `DDDMP_ABSOLUTE_ID`.
pub(crate) const DDDMP_ABSOLUTE_ID: u8 = 1;
/// `DDDMP_RELATIVE_ID`.
pub(crate) const DDDMP_RELATIVE_ID: u8 = 2;
/// `DDDMP_RELATIVE_1`.
pub(crate) const DDDMP_RELATIVE_1: u8 = 3;

/// `DDDMP_MAXSTRLEN`.
pub(crate) const DDDMP_MAXSTRLEN: usize = 500;

/// C `EOF`.
pub(crate) const EOF: i32 = -1;

/*---------------------------------------------------------------------------*/
/* Type declarations (dddmp.h)                                               */
/*---------------------------------------------------------------------------*/

/// Format modes for storing CNF files (`Dddmp_DecompCnfStoreType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
#[doc(alias = "Dddmp_DecompCnfStoreType")]
pub enum DddmpDecompCnfStoreType {
    /// `DDDMP_CNF_MODE_NODE`: a CNF temporary variable for each BDD node.
    Node = 0,
    /// `DDDMP_CNF_MODE_MAXTERM`: no temporary variables.
    Maxterm,
    /// `DDDMP_CNF_MODE_BEST`: trade-off between the two previous methods.
    Best,
}
/// C: `DDDMP_CNF_MODE_NODE`; the same as [`DddmpDecompCnfStoreType::Node`].
pub const DDDMP_CNF_MODE_NODE: DddmpDecompCnfStoreType = DddmpDecompCnfStoreType::Node;
/// C: `DDDMP_CNF_MODE_MAXTERM`; the same as [`DddmpDecompCnfStoreType::Maxterm`].
pub const DDDMP_CNF_MODE_MAXTERM: DddmpDecompCnfStoreType = DddmpDecompCnfStoreType::Maxterm;
/// C: `DDDMP_CNF_MODE_BEST`; the same as [`DddmpDecompCnfStoreType::Best`].
pub const DDDMP_CNF_MODE_BEST: DddmpDecompCnfStoreType = DddmpDecompCnfStoreType::Best;

/// Format modes for loading CNF files (`Dddmp_DecompCnfLoadType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
#[doc(alias = "Dddmp_DecompCnfLoadType")]
pub enum DddmpDecompCnfLoadType {
    /// `DDDMP_CNF_MODE_NO_CONJ`: return the clauses without conjoining them.
    NoConj = 0,
    /// `DDDMP_CNF_MODE_NO_QUANT`: conjoin the clauses, keep the auxiliary variables.
    NoQuant,
    /// `DDDMP_CNF_MODE_CONJ_QUANT`: conjoin the clauses and quantify the auxiliary variables away.
    ConjQuant,
}
/// C: `DDDMP_CNF_MODE_NO_CONJ`; the same as [`DddmpDecompCnfLoadType::NoConj`].
pub const DDDMP_CNF_MODE_NO_CONJ: DddmpDecompCnfLoadType = DddmpDecompCnfLoadType::NoConj;
/// C: `DDDMP_CNF_MODE_NO_QUANT`; the same as [`DddmpDecompCnfLoadType::NoQuant`].
pub const DDDMP_CNF_MODE_NO_QUANT: DddmpDecompCnfLoadType = DddmpDecompCnfLoadType::NoQuant;
/// C: `DDDMP_CNF_MODE_CONJ_QUANT`; the same as [`DddmpDecompCnfLoadType::ConjQuant`].
pub const DDDMP_CNF_MODE_CONJ_QUANT: DddmpDecompCnfLoadType = DddmpDecompCnfLoadType::ConjQuant;

/// Supported decomposition types (`Dddmp_DecompType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
#[doc(alias = "Dddmp_DecompType")]
pub enum DddmpDecompType {
    /// `DDDMP_BDD`: a BDD.
    Bdd = 0,
    /// `DDDMP_ADD`: an ADD.
    Add,
    /// `DDDMP_CNF`: a CNF formula.
    Cnf,
    /// `DDDMP_NONE`: unknown or not set.
    None,
}
/// C: `DDDMP_BDD`; the same as [`DddmpDecompType::Bdd`].
pub const DDDMP_BDD: DddmpDecompType = DddmpDecompType::Bdd;
/// C: `DDDMP_ADD`; the same as [`DddmpDecompType::Add`].
pub const DDDMP_ADD: DddmpDecompType = DddmpDecompType::Add;
/// C: `DDDMP_CNF`; the same as [`DddmpDecompType::Cnf`].
pub const DDDMP_CNF: DddmpDecompType = DddmpDecompType::Cnf;
/// C: `DDDMP_NONE`; the same as [`DddmpDecompType::None`].
pub const DDDMP_NONE: DddmpDecompType = DddmpDecompType::None;

/// Extra variable info stored in text mode (`Dddmp_VarInfoType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
#[doc(alias = "Dddmp_VarInfoType")]
pub enum DddmpVarInfoType {
    /// `DDDMP_VARIDS`: store the variable index of each node.
    VarIds = 0,
    /// `DDDMP_VARPERMIDS`: store the variable's permutation id (its level at store time).
    VarPermIds,
    /// `DDDMP_VARAUXIDS`: store the caller's auxiliary ids.
    VarAuxIds,
    /// `DDDMP_VARNAMES`: store the variable names.
    VarNames,
    /// `DDDMP_VARDEFAULT`: no extra information per node.
    VarDefault,
}
/// C: `DDDMP_VARIDS`; the same as [`DddmpVarInfoType::VarIds`].
pub const DDDMP_VARIDS: DddmpVarInfoType = DddmpVarInfoType::VarIds;
/// C: `DDDMP_VARPERMIDS`; the same as [`DddmpVarInfoType::VarPermIds`].
pub const DDDMP_VARPERMIDS: DddmpVarInfoType = DddmpVarInfoType::VarPermIds;
/// C: `DDDMP_VARAUXIDS`; the same as [`DddmpVarInfoType::VarAuxIds`].
pub const DDDMP_VARAUXIDS: DddmpVarInfoType = DddmpVarInfoType::VarAuxIds;
/// C: `DDDMP_VARNAMES`; the same as [`DddmpVarInfoType::VarNames`].
pub const DDDMP_VARNAMES: DddmpVarInfoType = DddmpVarInfoType::VarNames;
/// C: `DDDMP_VARDEFAULT`; the same as [`DddmpVarInfoType::VarDefault`].
pub const DDDMP_VARDEFAULT: DddmpVarInfoType = DddmpVarInfoType::VarDefault;

/// Variable matching in BDD load (`Dddmp_VarMatchType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
#[doc(alias = "Dddmp_VarMatchType")]
pub enum DddmpVarMatchType {
    /// `DDDMP_VAR_MATCHIDS`: match the stored variables to the manager's by index.
    MatchIds = 0,
    /// `DDDMP_VAR_MATCHPERMIDS`: match by permutation id (level).
    MatchPermIds,
    /// `DDDMP_VAR_MATCHAUXIDS`: match by auxiliary id (needs the `varmatchauxids` array).
    MatchAuxIds,
    /// `DDDMP_VAR_MATCHNAMES`: match by name (needs the `varmatchnames` array, and names in the file).
    MatchNames,
    /// `DDDMP_VAR_COMPOSEIDS`: map the stored ids through the `varcomposeids` array.
    ComposeIds,
}
/// C: `DDDMP_VAR_MATCHIDS`; the same as [`DddmpVarMatchType::MatchIds`].
pub const DDDMP_VAR_MATCHIDS: DddmpVarMatchType = DddmpVarMatchType::MatchIds;
/// C: `DDDMP_VAR_MATCHPERMIDS`; the same as [`DddmpVarMatchType::MatchPermIds`].
pub const DDDMP_VAR_MATCHPERMIDS: DddmpVarMatchType = DddmpVarMatchType::MatchPermIds;
/// C: `DDDMP_VAR_MATCHAUXIDS`; the same as [`DddmpVarMatchType::MatchAuxIds`].
pub const DDDMP_VAR_MATCHAUXIDS: DddmpVarMatchType = DddmpVarMatchType::MatchAuxIds;
/// C: `DDDMP_VAR_MATCHNAMES`; the same as [`DddmpVarMatchType::MatchNames`].
pub const DDDMP_VAR_MATCHNAMES: DddmpVarMatchType = DddmpVarMatchType::MatchNames;
/// C: `DDDMP_VAR_COMPOSEIDS`; the same as [`DddmpVarMatchType::ComposeIds`].
pub const DDDMP_VAR_COMPOSEIDS: DddmpVarMatchType = DddmpVarMatchType::ComposeIds;

/// BDD root matching in BDD load (`Dddmp_RootMatchType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
#[doc(alias = "Dddmp_RootMatchType")]
pub enum DddmpRootMatchType {
    /// `DDDMP_ROOT_MATCHNAMES`: select the roots by name (`rootmatchnames`).
    MatchNames = 0,
    /// `DDDMP_ROOT_MATCHLIST`: load the roots in file order.
    MatchList,
}
/// C: `DDDMP_ROOT_MATCHNAMES`; the same as [`DddmpRootMatchType::MatchNames`].
pub const DDDMP_ROOT_MATCHNAMES: DddmpRootMatchType = DddmpRootMatchType::MatchNames;
/// C: `DDDMP_ROOT_MATCHLIST`; the same as [`DddmpRootMatchType::MatchList`].
pub const DDDMP_ROOT_MATCHLIST: DddmpRootMatchType = DddmpRootMatchType::MatchList;

/*---------------------------------------------------------------------------*/
/* Structure declarations (dddmpInt.h)                                       */
/*---------------------------------------------------------------------------*/

/// `struct binary_dd_code`: code byte of a node in binary mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct BinaryDdCode {
    pub(crate) unused: u8,
    pub(crate) v: u8,
    pub(crate) t: u8,
    pub(crate) ecompl: u8,
    pub(crate) e: u8,
}

/// `Dddmp_Hdr_t` (`struct Dddmp_Hdr_s`): the header of a DD file.
///
/// `varinfo` and `mode` keep the raw values read from the file, as C does
/// with its unchecked enum cast and `char` field.
#[derive(Clone, Debug)]
pub(crate) struct DddmpHdr {
    pub(crate) ver: Option<String>,
    pub(crate) mode: i32,
    pub(crate) dd_type: DddmpDecompType,
    pub(crate) varinfo: i32,
    pub(crate) dd: Option<String>,
    pub(crate) nnodes: i32,
    pub(crate) n_vars: i32,
    pub(crate) nsuppvars: i32,
    pub(crate) ordered_var_names: Option<Vec<String>>,
    pub(crate) supp_var_names: Option<Vec<String>>,
    pub(crate) ids: Option<Vec<i32>>,
    pub(crate) permids: Option<Vec<i32>>,
    pub(crate) auxids: Option<Vec<i32>>,
    pub(crate) cnfids: Option<Vec<i32>>,
    pub(crate) n_roots: i32,
    pub(crate) rootids: Option<Vec<i32>>,
    pub(crate) rootnames: Option<Vec<String>>,
    pub(crate) n_added_cnf_var: i32,
    pub(crate) n_vars_cnf: i32,
    pub(crate) n_clauses_cnf: i32,
}

/// Results of `Dddmp_cuddHeaderLoad` and `Dddmp_cuddHeaderLoadCnf` (the C
/// output parameters).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DddmpHeaderInfo {
    /// `ddType` (always [`DDDMP_CNF`] for CNF headers, which do not return it).
    pub dd_type: DddmpDecompType,
    /// `nVars`.
    pub n_vars: i32,
    /// `nsuppvars`.
    pub nsuppvars: i32,
    /// `suppVarNames`.
    pub supp_var_names: Option<Vec<String>>,
    /// `orderedVarNames`.
    pub ordered_var_names: Option<Vec<String>>,
    /// `varIds`.
    pub var_ids: Option<Vec<i32>>,
    /// `varComposeIds` (the `.permids` of the file).
    pub var_compose_ids: Option<Vec<i32>>,
    /// `varAuxIds`.
    pub var_aux_ids: Option<Vec<i32>>,
    /// `nRoots`.
    pub n_roots: i32,
}

/*---------------------------------------------------------------------------*/
/* Macro declarations (dddmp.h)                                              */
/*---------------------------------------------------------------------------*/

/// `Dddmp_Warning(expr, errMsg)`: prints a warning on stderr if `expr` holds.
/// The location printed is the one of the Rust source.
#[doc(alias = "Dddmp_Warning")]
macro_rules! dddmp_warning {
    ($expr:expr, $msg:expr) => {
        if $expr {
            eprintln!("WARNING: {}", $msg);
            eprintln!("         File {} -> Line {}", file!(), line!());
        }
    };
}
pub(crate) use dddmp_warning;

/// The message part of `Dddmp_CheckAndReturn` / `Dddmp_CheckAndGotoLabel`
/// (the caller does the `return` / `goto`).
#[doc(alias = "Dddmp_CheckAndReturn")]
macro_rules! dddmp_fatal {
    ($msg:expr) => {{
        eprintln!("FATAL ERROR: {}", $msg);
        eprintln!("             File {} -> Line {}", file!(), line!());
    }};
}
pub(crate) use dddmp_fatal;

/// `fprintf(fp, ...)`: formats and writes, returning the number of bytes
/// written or `EOF` on error, like C.
macro_rules! fprintf {
    ($fp:expr, $($arg:tt)*) => {
        $crate::dddmp::cstdio::fputs_ret(&mut *$fp, &format!($($arg)*))
    };
}
pub(crate) use fprintf;
