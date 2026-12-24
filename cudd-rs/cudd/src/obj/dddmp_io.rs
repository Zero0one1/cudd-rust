//! Storing and loading [`Bdd`]s and [`Add`]s with dddmp (a Rust convenience;
//! the C++ wrapper has no dddmp methods).
//!
//! The methods call the ports of `Dddmp_cuddBddArrayStore`,
//! `Dddmp_cuddAddArrayStore` and `DddmpCuddDdArrayLoad`, and add what a user of
//! the C functions does by hand:
//!
//! * loaded roots come back referenced; they are wrapped without another
//!   reference ([`Bdd::from_referenced`]);
//! * a binary load leaves the constant one with one reference less per
//!   terminal entry of the file (a C bug, kept in `cudd::dddmp`); the
//!   references are given back here;
//! * an ADD load can revive a projection node without fixing the dead counts
//!   (a C bug, kept in `cudd::dddmp`: the next garbage collection aborts);
//!   the projection nodes of the target variables are held during the load;
//! * a store relinks the stored constants with their `next` field set to
//!   `NULL` (a C bug, kept in `cudd::dddmp`), which cuts the collision lists
//!   of the constant table: later lookups of the cut-off constants create
//!   duplicates. Here the `next` fields are saved before and restored after
//!   the store, with garbage collection and automatic reordering paused so
//!   that the constant table cannot change meanwhile;
//! * a store takes the nodes out of the unique table while it writes, and
//!   leaves them there if a write fails (a C bug, CD-103, kept in
//!   `cudd::dddmp`): the same function built again would then get another node.
//!   Here the first write error is remembered, the store runs to its end
//!   without writing, and the error is returned afterwards;
//! * options that the C functions would index out of bounds (or that make
//!   them write files they cannot read back) are rejected with
//!   [`DddmpError::InvalidOptions`].
//!
//! The dddmp functions print their diagnostics on the process's stderr, as
//! in C.

use std::collections::HashSet;
use std::fmt;
use std::io::{Read, Write};
use std::path::Path;

use super::{c_int, Add, Bdd, Cudd, CuddError};
use crate::cudd::cudd_h::CuddErrorType;
use crate::cudd::cudd_int::{DdManager, DdNode};
use crate::dddmp::load::dddmp_cudd_dd_array_load_counting;
use crate::dddmp::{
    cudd_add_array_store, cudd_bdd_array_store, cudd_header_load, DddmpDecompType, DddmpFile, DddmpHeaderInfo,
    DddmpVarInfoType, DddmpVarMatchType, DDDMP_MODE_BINARY, DDDMP_MODE_DEFAULT, DDDMP_MODE_TEXT,
    DDDMP_ROOT_MATCHLIST, DDDMP_SUCCESS,
};

/// File format of a store.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DddmpMode {
    /// Text (`DDDMP_MODE_TEXT`): readable, and the only format for ADDs.
    #[default]
    Text,
    /// Binary (`DDDMP_MODE_BINARY`): compact; BDDs only.
    Binary,
}

/// Options of the store methods ([`Bdd::store`], [`Cudd::bdd_array_store`], ...).
///
/// `StoreOptions::default()` stores in text mode with variable ids on each
/// node line, and no names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreOptions {
    /// Text (default) or binary.
    pub mode: DddmpMode,
    /// The `.dd` name of the file (no whitespace).
    pub dd_name: Option<String>,
    /// One name per manager variable, by index (`.suppvarnames`,
    /// `.orderedvarnames`); needed to load with [`VarMatch::Names`]. No
    /// whitespace.
    pub var_names: Option<Vec<String>>,
    /// One auxiliary id per manager variable, by index (`.auxids`); needed to
    /// load with [`VarMatch::AuxIds`].
    pub aux_ids: Option<Vec<i32>>,
    /// One name per root (`.rootnames`). No whitespace.
    pub root_names: Option<Vec<String>>,
    /// The extra information on each node line in text mode (`.varinfo`).
    /// Default [`DddmpVarInfoType::VarIds`]. `VarNames` needs `var_names` and
    /// `VarAuxIds` needs `aux_ids`. Ignored in binary mode.
    pub var_info: DddmpVarInfoType,
}

impl Default for StoreOptions {
    fn default() -> StoreOptions {
        StoreOptions {
            mode: DddmpMode::Text,
            dd_name: None,
            var_names: None,
            aux_ids: None,
            root_names: None,
            var_info: DddmpVarInfoType::VarIds,
        }
    }
}

/// How the variables of a file are matched with the variables of the
/// manager when loading (`Dddmp_VarMatchType` with its argument).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum VarMatch {
    /// Same variable index as in the stored manager (`DDDMP_VAR_MATCHIDS`).
    /// Variables are created if needed.
    #[default]
    Ids,
    /// Same level in the variable order as in the stored manager
    /// (`DDDMP_VAR_MATCHPERMIDS`). The levels must exist in this manager.
    PermIds,
    /// By auxiliary id (`DDDMP_VAR_MATCHAUXIDS`): entry `i` is the auxid of
    /// manager variable `i`; the file needs `.auxids`. (As in C, the matching
    /// is correct only when the file's support contains every target
    /// variable, see PROGRESS.md, G6-dddmp.)
    AuxIds(Vec<i32>),
    /// By name (`DDDMP_VAR_MATCHNAMES`): entry `i` is the name of manager
    /// variable `i`; the file needs `.suppvarnames`.
    Names(Vec<String>),
    /// By composition (`DDDMP_VAR_COMPOSEIDS`): file variable id `j` becomes
    /// the manager variable of index `ids[j]`.
    ComposeIds(Vec<usize>),
}

/// Options of the load methods ([`Cudd::bdd_load`], ...). The file format
/// (text or binary) is read from the file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadOptions {
    /// Variable matching; default [`VarMatch::Ids`].
    pub var_match: VarMatch,
}

/// Errors of the dddmp methods of [`cudd::obj`](crate::obj).
#[derive(Debug)]
pub enum DddmpError {
    /// Creating, reading or writing the file failed.
    Io(std::io::Error),
    /// The options do not fit the manager, the roots or the file.
    InvalidOptions(String),
    /// The dddmp function returned failure (`DDDMP_FAILURE` or `NULL`); dddmp
    /// printed the reason on stderr, as in C. The text names the operation.
    Failed(String),
    /// The manager reported an error (out of memory, timeout, ...).
    Cudd(CuddError),
}

impl fmt::Display for DddmpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DddmpError::Io(e) => write!(f, "dddmp: {}", e),
            DddmpError::InvalidOptions(m) => write!(f, "dddmp: invalid options: {}", m),
            DddmpError::Failed(m) => write!(f, "dddmp: {} failed", m),
            DddmpError::Cudd(e) => write!(f, "dddmp: {}", e),
        }
    }
}

impl std::error::Error for DddmpError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            DddmpError::Io(e) => Some(e),
            DddmpError::Cudd(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for DddmpError {
    fn from(e: std::io::Error) -> DddmpError {
        DddmpError::Io(e)
    }
}

impl From<CuddError> for DddmpError {
    fn from(e: CuddError) -> DddmpError {
        DddmpError::Cudd(e)
    }
}

type DResult<T> = std::result::Result<T, DddmpError>;

fn invalid<T>(msg: String) -> DResult<T> {
    Err(DddmpError::InvalidOptions(msg))
}

/// A name the loaders can read back (`fscanf("%s")`).
fn check_token(what: &str, s: &str) -> DResult<()> {
    if s.is_empty() || s.chars().any(char::is_whitespace) {
        return invalid(format!("{} {:?} is empty or contains whitespace", what, s));
    }
    Ok(())
}

fn check_store_options(opts: &StoreOptions, nvars: usize, nroots: usize, add: bool) -> DResult<()> {
    if add && opts.mode == DddmpMode::Binary {
        return invalid("ADDs can only be stored in text mode".into());
    }
    if let Some(name) = &opts.dd_name {
        check_token("dd_name", name)?;
    }
    if let Some(names) = &opts.var_names {
        if names.len() < nvars {
            return invalid(format!("var_names has {} entries, the manager has {} variables", names.len(), nvars));
        }
        for n in names {
            check_token("variable name", n)?;
        }
    }
    if let Some(aux) = &opts.aux_ids {
        if aux.len() < nvars {
            return invalid(format!("aux_ids has {} entries, the manager has {} variables", aux.len(), nvars));
        }
    }
    if let Some(names) = &opts.root_names {
        if names.len() != nroots {
            return invalid(format!("root_names has {} entries for {} roots", names.len(), nroots));
        }
        for n in names {
            check_token("root name", n)?;
        }
    }
    if opts.mode == DddmpMode::Text {
        match opts.var_info {
            DddmpVarInfoType::VarNames if opts.var_names.is_none() => {
                return invalid("var_info VarNames needs var_names".into());
            }
            DddmpVarInfoType::VarAuxIds if opts.aux_ids.is_none() => {
                return invalid("var_info VarAuxIds needs aux_ids".into());
            }
            _ => {}
        }
    }
    Ok(())
}

/// The writer a dddmp store sees: it never fails. After the first error, or a panic of the user's writer, nothing more is
/// written; [`Cudd::store_raw`] reports it when the store has put all nodes back into the unique table.
struct KeepGoing<'a> {
    to: &'a mut dyn Write,
    failed: Option<std::thread::Result<std::io::Error>>,
}

impl KeepGoing<'_> {
    fn run(&mut self, f: impl FnOnce(&mut dyn Write) -> std::io::Result<()>) -> std::io::Result<()> {
        if self.failed.is_none() {
            let to = &mut *self.to;
            self.failed = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(to))) {
                Ok(Ok(())) => None,
                Ok(Err(e)) => Some(Ok(e)),
                Err(panic) => Some(Err(panic)),
            };
        }
        Ok(())
    }
}

impl Write for KeepGoing<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.run(|to| to.write_all(buf))?;
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.run(|to| to.flush())
    }
}

/// Runs a dddmp store and repairs the `next` fields of the stored constants
/// (see the module documentation).
fn guarded_store(dd: &mut DdManager, roots: &[DdNode], store: impl FnOnce(&mut DdManager) -> i32) -> i32 {
    let (gc, autodyn, autodyn_z) = (dd.gc_enabled, dd.auto_dyn, dd.auto_dyn_z);
    dd.gc_enabled = 0;
    dd.auto_dyn = 0;
    dd.auto_dyn_z = 0;
    // The constants reachable from the roots and their collision-list links.
    let mut seen = HashSet::new();
    let mut stack: Vec<DdNode> = roots.iter().map(|n| n.regular()).collect();
    let mut saved = Vec::new();
    while let Some(n) = stack.pop() {
        if !seen.insert(n) {
            continue;
        }
        if dd.is_constant_int(n) {
            saved.push((n, dd.node(n).next));
        } else {
            stack.push(dd.cudd_t(n).regular());
            stack.push(dd.cudd_e(n).regular());
        }
    }
    let r = store(dd);
    for (n, next) in saved {
        dd.restore_constant_link(n, next);
    }
    dd.gc_enabled = gc;
    dd.auto_dyn = autodyn;
    dd.auto_dyn_z = autodyn_z;
    r
}

fn mode_code(mode: DddmpMode) -> i32 {
    match mode {
        DddmpMode::Text => DDDMP_MODE_TEXT,
        DddmpMode::Binary => DDDMP_MODE_BINARY,
    }
}

impl Cudd {
    /// The error for a dddmp call that just failed: the manager's error if the
    /// call set one, otherwise [`DddmpError::Failed`]. The stores and loads run
    /// under [`Cudd::op`], so the code is never one of an earlier operation.
    fn dddmp_failure(&self, what: &str) -> DddmpError {
        if self.with(|dd| dd.read_error_code()) != CuddErrorType::NoError {
            DddmpError::Cudd(self.mgr_error())
        } else {
            DddmpError::Failed(what.to_string())
        }
    }

    /// After a linear reordering a node with index `i` need not test variable `i`:
    /// the stored file, or an ADD built from a file, would be another function.
    fn check_plain_vars(&self) -> DResult<()> {
        if self.indices_are_variables() {
            return Ok(());
        }
        invalid("a linear reordering has changed what the variable indices mean".into())
    }

    fn store_raw(&self, add: bool, roots: &[DdNode], opts: &StoreOptions, fp: &mut dyn Write) -> DResult<()> {
        self.check_plain_vars()?;
        check_store_options(opts, self.read_size(), roots.len(), add)?;
        let nroots = self.int(roots.len())?;
        let mut varnames: Option<Vec<Option<String>>> =
            opts.var_names.as_ref().map(|v| v.iter().cloned().map(Some).collect());
        let mut rootnames: Option<Vec<Option<String>>> =
            opts.root_names.as_ref().map(|v| v.iter().cloned().map(Some).collect());
        let mode = mode_code(opts.mode);
        let mut fp = KeepGoing { to: fp, failed: None };
        let r = self.op(|dd| {
            guarded_store(dd, roots, |dd| {
                let store = if add { cudd_add_array_store } else { cudd_bdd_array_store };
                store(
                    dd,
                    opts.dd_name.as_deref(),
                    nroots,
                    roots,
                    rootnames.as_deref_mut(),
                    varnames.as_deref_mut(),
                    opts.aux_ids.as_deref(),
                    mode,
                    opts.var_info,
                    None,
                    Some(&mut fp),
                )
            })
        });
        match fp.failed {
            Some(Ok(e)) => return Err(DddmpError::Io(e)),
            Some(Err(panic)) => std::panic::resume_unwind(panic),
            None => {}
        }
        if r != DDDMP_SUCCESS {
            return Err(self.dddmp_failure(if add { "Dddmp_cuddAddArrayStore" } else { "Dddmp_cuddBddArrayStore" }));
        }
        Ok(())
    }

    fn store_file(&self, add: bool, roots: &[DdNode], opts: &StoreOptions, path: &Path) -> DResult<()> {
        // Before the file is created: an existing one must survive the error.
        self.check_plain_vars()?;
        let mut w = std::io::BufWriter::new(std::fs::File::create(path)?);
        self.store_raw(add, roots, opts, &mut w)?;
        w.flush()?;
        Ok(())
    }

    /// Checks the load options against the header and the manager, so that
    /// the loader cannot index out of bounds.
    fn check_load(&self, add: bool, file: &DddmpFile, opts: &LoadOptions) -> DResult<DddmpHeaderInfo> {
        let hdr = match cudd_header_load(None, Some(&mut file.clone())) {
            Some(h) => h,
            None => return Err(DddmpError::Failed("reading the dddmp header".into())),
        };
        let want = if add { DddmpDecompType::Add } else { DddmpDecompType::Bdd };
        if hdr.dd_type != want {
            return Err(DddmpError::Failed(format!("loading: the file holds a {:?}, not a {:?};", hdr.dd_type, want)));
        }
        let nvars = self.with(|dd| dd.read_size());
        let ids: &[i32] = hdr.var_ids.as_deref().unwrap_or(&[]);
        let permids: &[i32] = hdr.var_compose_ids.as_deref().unwrap_or(&[]);
        if ids.iter().any(|&i| i < 0) {
            return Err(DddmpError::Failed("loading: negative variable id in the file;".into()));
        }
        let fits = |len: usize| ids.iter().all(|&i| (i as usize) < len);
        match &opts.var_match {
            VarMatch::Ids => {}
            VarMatch::PermIds => {
                if let Some(&p) = permids.iter().find(|&&p| p < 0 || p >= nvars) {
                    return invalid(format!("the file uses level {}, the manager has {} variables", p, nvars));
                }
            }
            VarMatch::AuxIds(aux) => {
                if aux.len() < nvars as usize || !fits(aux.len()) || aux.iter().any(|&a| a < 0) {
                    return invalid(format!(
                        "AuxIds needs a non-negative entry for each of the {} manager variables and each file variable id",
                        nvars
                    ));
                }
            }
            VarMatch::Names(names) => {
                if names.len() < nvars as usize {
                    return invalid(format!("Names has {} entries, the manager has {} variables", names.len(), nvars));
                }
            }
            VarMatch::ComposeIds(v) => {
                if !fits(v.len()) || v.iter().any(|&a| c_int(a).is_none()) {
                    return invalid("ComposeIds needs an entry that fits C's int for each file variable id".into());
                }
            }
        }
        Ok(hdr)
    }

    /// Loads all roots; each returned node carries one reference owned by the caller.
    fn load_raw(&self, add: bool, mut file: DddmpFile, opts: &LoadOptions) -> DResult<Vec<DdNode>> {
        if add {
            self.check_plain_vars()?;
        }
        let hdr = self.check_load(add, &file, opts)?;
        // Checked to fit by `check_load`.
        let compose_ids = match &opts.var_match {
            VarMatch::ComposeIds(c) => self.ints(c)?,
            _ => Vec::new(),
        };
        // ADD loads: the variables whose projection nodes are held during the load.
        let held_vars: Vec<i32> = if add {
            let size = self.with(|dd| dd.read_size());
            let ids = hdr.var_ids.as_deref().unwrap_or(&[]);
            let mut v: Vec<i32> = (0..size).collect();
            match &opts.var_match {
                VarMatch::Ids => v.extend_from_slice(ids),
                VarMatch::ComposeIds(_) => v.extend(ids.iter().map(|&i| compose_ids[i as usize])),
                // Levels of this manager, names and auxids map to existing variables.
                VarMatch::PermIds | VarMatch::Names(_) | VarMatch::AuxIds(_) => {}
            }
            v.sort_unstable();
            v.dedup();
            v
        } else {
            Vec::new()
        };
        let (mode, names, aux, compose): (DddmpVarMatchType, Option<Vec<Option<String>>>, _, _) = match &opts.var_match
        {
            VarMatch::Ids => (DddmpVarMatchType::MatchIds, None, None, None),
            VarMatch::PermIds => (DddmpVarMatchType::MatchPermIds, None, None, None),
            VarMatch::AuxIds(a) => (DddmpVarMatchType::MatchAuxIds, None, Some(a.as_slice()), None),
            VarMatch::Names(n) => {
                (DddmpVarMatchType::MatchNames, Some(n.iter().cloned().map(Some).collect()), None, None)
            }
            VarMatch::ComposeIds(_) => (DddmpVarMatchType::ComposeIds, None, None, Some(compose_ids.as_slice())),
        };
        let dd_type = if add { DddmpDecompType::Add } else { DddmpDecompType::Bdd };
        let (n, roots) = self.op(|dd| {
            // ADD loads build each node as `Cudd_addIte(var, T, E)` between a
            // `Cudd_Ref`/`Cudd_RecursiveDeref` of `var = Cudd_addIthVar(..)`,
            // then `cuddRef` the result. When the result is the projection node
            // itself (`T = 1`, `E = 0`) and nothing else references it, the deref
            // kills it and `cuddRef` revives it without fixing the dead counts:
            // the next garbage collection aborts (C bug, kept in cudd::dddmp).
            // Holding the projection nodes during the load avoids it.
            let mut held = Vec::with_capacity(held_vars.len());
            for &v in &held_vars {
                if let Some(p) = dd.add_ith_var(v) {
                    dd.ref_(p);
                    held.push(p);
                }
            }
            // Guard: the final deref loop of a binary load releases the constant
            // one once per terminal entry, which was never referenced.
            let one = dd.read_one();
            dd.ref_(one);
            let mut unref_terminals = 0usize;
            let r = dddmp_cudd_dd_array_load_counting(
                dd_type,
                dd,
                DDDMP_ROOT_MATCHLIST,
                None,
                mode,
                names.as_deref(),
                aux,
                compose,
                DDDMP_MODE_DEFAULT,
                None,
                Some(&mut file),
                &mut unref_terminals,
            );
            if r.0 > 0 {
                for _ in 0..unref_terminals {
                    dd.ref_(one);
                }
            }
            dd.recursive_deref(one);
            for p in held {
                dd.recursive_deref(p);
            }
            r
        });
        let what = if add { "Dddmp_cuddAddArrayLoad" } else { "Dddmp_cuddBddArrayLoad" };
        let roots = match roots {
            Some(r) if n > 0 => r,
            _ => return Err(self.dddmp_failure(what)),
        };
        if roots.iter().any(|r| r.is_null()) {
            // C references the non-NULL roots: release them.
            self.with(|dd| {
                for &r in roots.iter().filter(|r| !r.is_null()) {
                    dd.recursive_deref(r);
                }
            });
            return Err(DddmpError::Failed(format!("{} (a root is NULL)", what)));
        }
        Ok(roots)
    }

    fn read_file(path: &Path) -> DResult<DddmpFile> {
        Ok(DddmpFile::from_bytes(std::fs::read(path)?))
    }

    // ------------------------------------------------------------------
    // BDDs
    // ------------------------------------------------------------------

    /// Stores `roots` in one dddmp file at `path` (`Dddmp_cuddBddArrayStore`).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::{Cudd, LoadOptions, StoreOptions, DddmpMode};
    ///
    /// let mgr = Cudd::new();
    /// let x = mgr.bdd_var(0)?;
    /// let y = mgr.bdd_var(1)?;
    /// let roots = [&x & &y, &x ^ &y];
    /// let opts = StoreOptions { mode: DddmpMode::Binary, ..Default::default() };
    /// let mut buf = Vec::new();
    /// mgr.bdd_array_store_to(&roots, &mut buf, &opts)?;
    ///
    /// let other = Cudd::new();
    /// let loaded = other.bdd_array_load_from(&mut &buf[..], &LoadOptions::default())?;
    /// assert_eq!(loaded.len(), 2);
    /// assert!(loaded[1].transfer(&mgr)? == roots[1]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn bdd_array_store(&self, roots: &[Bdd], path: impl AsRef<Path>, opts: &StoreOptions) -> DResult<()> {
        let nodes = self.own_nodes(roots)?;
        self.store_file(false, &nodes, opts, path.as_ref())
    }

    /// [`Cudd::bdd_array_store`] writing to `fp`.
    pub fn bdd_array_store_to(&self, roots: &[Bdd], fp: &mut dyn Write, opts: &StoreOptions) -> DResult<()> {
        let nodes = self.own_nodes(roots)?;
        self.store_raw(false, &nodes, opts, fp)
    }

    /// Loads the first BDD of the dddmp file at `path` (text or binary). As
    /// `Dddmp_cuddBddLoad`, further roots of the file are ignored.
    pub fn bdd_load(&self, path: impl AsRef<Path>, opts: &LoadOptions) -> DResult<Bdd> {
        let file = Cudd::read_file(path.as_ref())?;
        Ok(first(self.wrap_all(false, file, opts, Bdd::from_referenced)?))
    }

    /// [`Cudd::bdd_load`] reading from `fp` (to its end).
    pub fn bdd_load_from(&self, fp: &mut dyn Read, opts: &LoadOptions) -> DResult<Bdd> {
        let file = DddmpFile::from_reader(fp)?;
        Ok(first(self.wrap_all(false, file, opts, Bdd::from_referenced)?))
    }

    /// Loads all the BDDs of the dddmp file at `path`, in file order
    /// (`Dddmp_cuddBddArrayLoad` with `DDDMP_ROOT_MATCHLIST`).
    pub fn bdd_array_load(&self, path: impl AsRef<Path>, opts: &LoadOptions) -> DResult<Vec<Bdd>> {
        let file = Cudd::read_file(path.as_ref())?;
        self.wrap_all(false, file, opts, Bdd::from_referenced)
    }

    /// [`Cudd::bdd_array_load`] reading from `fp` (to its end).
    pub fn bdd_array_load_from(&self, fp: &mut dyn Read, opts: &LoadOptions) -> DResult<Vec<Bdd>> {
        let file = DddmpFile::from_reader(fp)?;
        self.wrap_all(false, file, opts, Bdd::from_referenced)
    }

    // ------------------------------------------------------------------
    // ADDs (text mode only for stores)
    // ------------------------------------------------------------------

    /// Stores `roots` in one dddmp file at `path` (`Dddmp_cuddAddArrayStore`,
    /// text mode only).
    pub fn add_array_store(&self, roots: &[Add], path: impl AsRef<Path>, opts: &StoreOptions) -> DResult<()> {
        let nodes = self.own_nodes(roots)?;
        self.store_file(true, &nodes, opts, path.as_ref())
    }

    /// [`Cudd::add_array_store`] writing to `fp`.
    pub fn add_array_store_to(&self, roots: &[Add], fp: &mut dyn Write, opts: &StoreOptions) -> DResult<()> {
        let nodes = self.own_nodes(roots)?;
        self.store_raw(true, &nodes, opts, fp)
    }

    /// Loads the first ADD of the dddmp file at `path`.
    pub fn add_load(&self, path: impl AsRef<Path>, opts: &LoadOptions) -> DResult<Add> {
        let file = Cudd::read_file(path.as_ref())?;
        Ok(first(self.wrap_all(true, file, opts, Add::from_referenced)?))
    }

    /// [`Cudd::add_load`] reading from `fp` (to its end).
    pub fn add_load_from(&self, fp: &mut dyn Read, opts: &LoadOptions) -> DResult<Add> {
        let file = DddmpFile::from_reader(fp)?;
        Ok(first(self.wrap_all(true, file, opts, Add::from_referenced)?))
    }

    /// Loads all the ADDs of the dddmp file at `path`, in file order.
    pub fn add_array_load(&self, path: impl AsRef<Path>, opts: &LoadOptions) -> DResult<Vec<Add>> {
        let file = Cudd::read_file(path.as_ref())?;
        self.wrap_all(true, file, opts, Add::from_referenced)
    }

    /// [`Cudd::add_array_load`] reading from `fp` (to its end).
    pub fn add_array_load_from(&self, fp: &mut dyn Read, opts: &LoadOptions) -> DResult<Vec<Add>> {
        let file = DddmpFile::from_reader(fp)?;
        self.wrap_all(true, file, opts, Add::from_referenced)
    }

    fn own_nodes<D: super::DdHandle>(&self, roots: &[D]) -> DResult<Vec<DdNode>> {
        roots
            .iter()
            .map(|d| {
                self.check_same(d.cudd()).map_err(DddmpError::Cudd)?;
                Ok(d.node())
            })
            .collect()
    }

    fn wrap_all<D>(&self, add: bool, file: DddmpFile, opts: &LoadOptions, wrap: fn(&Cudd, DdNode) -> D) -> DResult<Vec<D>> {
        let nodes = self.load_raw(add, file, opts)?;
        Ok(nodes.into_iter().map(|n| wrap(self, n)).collect())
    }
}

/// The first root; the others are dropped (released), as `Dddmp_cuddBddLoad`
/// does. The loaders never return an empty array on success.
fn first<D>(v: Vec<D>) -> D {
    v.into_iter().next().expect("dddmp: a successful load has at least one root")
}

impl Bdd {
    /// Stores this BDD in a dddmp file at `path` (`Dddmp_cuddBddStore`).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::{Cudd, LoadOptions, StoreOptions};
    ///
    /// let mgr = Cudd::new();
    /// let x = mgr.bdd_var(0)?;
    /// let y = mgr.bdd_var(1)?;
    /// let f = &x | !&y;
    /// let mut buf = Vec::new();
    /// f.store_to(&mut buf, &StoreOptions::default())?; // text mode
    /// assert!(buf.starts_with(b".ver DDDMP-2.0"));
    ///
    /// let g = mgr.bdd_load_from(&mut &buf[..], &LoadOptions::default())?;
    /// assert!(g == f); // same manager: the very same node
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn store(&self, path: impl AsRef<Path>, opts: &StoreOptions) -> DResult<()> {
        self.mgr.store_file(false, &[self.node], opts, path.as_ref())
    }

    /// [`Bdd::store`] writing to `fp`.
    pub fn store_to(&self, fp: &mut dyn Write, opts: &StoreOptions) -> DResult<()> {
        self.mgr.store_raw(false, &[self.node], opts, fp)
    }
}

impl Add {
    /// Stores this ADD in a dddmp file at `path` (`Dddmp_cuddAddStore`, text
    /// mode only).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::{Cudd, LoadOptions, StoreOptions};
    ///
    /// let mgr = Cudd::new();
    /// let x = mgr.add_var(0)?;
    /// let f = &x * &mgr.constant(2.5)? + mgr.constant(1.0)?;
    /// let mut buf = Vec::new();
    /// f.store_to(&mut buf, &StoreOptions::default())?;
    /// let g = Cudd::new().add_load_from(&mut &buf[..], &LoadOptions::default())?;
    /// assert_eq!(g.eval(&[true])?.value(), Some(3.5));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn store(&self, path: impl AsRef<Path>, opts: &StoreOptions) -> DResult<()> {
        self.mgr.store_file(true, &[self.node], opts, path.as_ref())
    }

    /// [`Add::store`] writing to `fp`.
    pub fn store_to(&self, fp: &mut dyn Write, opts: &StoreOptions) -> DResult<()> {
        self.mgr.store_raw(true, &[self.node], opts, fp)
    }
}
