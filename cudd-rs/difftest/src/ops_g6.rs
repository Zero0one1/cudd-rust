//! Work package G6 (dddmp): differential tests of the dddmp store/load
//! functions against the C library.
//!
//! A pool of random BDDs is built in lockstep on a C and a Rust manager
//! (with the core [`gen_op`] generator), then every dddmp entry point is run
//! on both sides with the same arguments and the results are compared:
//!
//! * stored files must be byte-identical (BDD text/binary, ADD, CNF; the
//!   prefix/BLIF/SMV formats after renaming the address-derived node names);
//! * return values, header fields, CNF clause/variable counts must agree;
//! * every root loaded by one side from the file written by the other side
//!   (and from its own file) must have the same truth table and DAG size as
//!   the root loaded by the C library from the same file;
//! * `Cudd_DebugCheck` must give the same verdict on both managers (dddmp
//!   has reference-count bugs that are replicated, e.g. a binary load
//!   leaves the constant one with one reference less).

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_double, c_int, c_void};
use std::path::{Path, PathBuf};

use cudd::dddmp::*;
use cudd::DdNode;

use crate::ffi::{self, DdManager as CDdManager, DdNode as CDdNode};
use crate::{assignments, gen_op, CSide, RSide, Rng};

#[allow(non_snake_case, dead_code)]
extern "C" {
    fn Cudd_addIte(dd: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode, h: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_addConst(dd: *mut CDdManager, c: c_double) -> *mut CDdNode;
    fn Cudd_addIthVar(dd: *mut CDdManager, i: c_int) -> *mut CDdNode;
    fn Cudd_BddToAdd(dd: *mut CDdManager, b: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_V(node: *mut CDdNode) -> c_double;
    fn Cudd_CheckKeys(table: *mut CDdManager) -> c_int;

    fn Dddmp_cuddBddStore(
        dd: *mut CDdManager,
        ddname: *mut c_char,
        f: *mut CDdNode,
        varnames: *mut *mut c_char,
        auxids: *mut c_int,
        mode: c_int,
        varinfo: c_int,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddBddArrayStore(
        dd: *mut CDdManager,
        ddname: *mut c_char,
        nroots: c_int,
        f: *mut *mut CDdNode,
        rootnames: *mut *mut c_char,
        varnames: *mut *mut c_char,
        auxids: *mut c_int,
        mode: c_int,
        varinfo: c_int,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddAddArrayStore(
        dd: *mut CDdManager,
        ddname: *mut c_char,
        nroots: c_int,
        f: *mut *mut CDdNode,
        rootnames: *mut *mut c_char,
        varnames: *mut *mut c_char,
        auxids: *mut c_int,
        mode: c_int,
        varinfo: c_int,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddBddArrayLoad(
        dd: *mut CDdManager,
        rootmatchmode: c_int,
        rootmatchnames: *mut *mut c_char,
        varmatchmode: c_int,
        varmatchnames: *mut *mut c_char,
        varmatchauxids: *mut c_int,
        varcomposeids: *mut c_int,
        mode: c_int,
        file: *mut c_char,
        fp: *mut c_void,
        pproots: *mut *mut *mut CDdNode,
    ) -> c_int;
    fn Dddmp_cuddAddArrayLoad(
        dd: *mut CDdManager,
        rootmatchmode: c_int,
        rootmatchnames: *mut *mut c_char,
        varmatchmode: c_int,
        varmatchnames: *mut *mut c_char,
        varmatchauxids: *mut c_int,
        varcomposeids: *mut c_int,
        mode: c_int,
        file: *mut c_char,
        fp: *mut c_void,
        pproots: *mut *mut *mut CDdNode,
    ) -> c_int;
    fn Dddmp_cuddHeaderLoad(
        dd_type: *mut c_int,
        n_vars: *mut c_int,
        n_supp_vars: *mut c_int,
        supp_var_names: *mut *mut *mut c_char,
        ordered_var_names: *mut *mut *mut c_char,
        var_ids: *mut *mut c_int,
        var_compose_ids: *mut *mut c_int,
        var_aux_ids: *mut *mut c_int,
        n_roots: *mut c_int,
        file: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddHeaderLoadCnf(
        n_vars: *mut c_int,
        n_supp_vars: *mut c_int,
        supp_var_names: *mut *mut *mut c_char,
        ordered_var_names: *mut *mut *mut c_char,
        var_ids: *mut *mut c_int,
        var_compose_ids: *mut *mut c_int,
        var_aux_ids: *mut *mut c_int,
        n_roots: *mut c_int,
        file: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddBddArrayStoreCnf(
        dd: *mut CDdManager,
        f: *mut *mut CDdNode,
        root_n: c_int,
        mode: c_int,
        no_header: c_int,
        var_names: *mut *mut c_char,
        bdd_ids: *mut c_int,
        bdd_aux_ids: *mut c_int,
        cnf_ids: *mut c_int,
        id_initial: c_int,
        edge_in_th: c_int,
        path_length_th: c_int,
        fname: *mut c_char,
        fp: *mut c_void,
        clause_n: *mut c_int,
        var_new_n: *mut c_int,
    ) -> c_int;
    fn Dddmp_cuddBddArrayLoadCnf(
        dd: *mut CDdManager,
        rootmatchmode: c_int,
        rootmatchnames: *mut *mut c_char,
        varmatchmode: c_int,
        varmatchnames: *mut *mut c_char,
        varmatchauxids: *mut c_int,
        varcomposeids: *mut c_int,
        mode: c_int,
        file: *mut c_char,
        fp: *mut c_void,
        roots: *mut *mut *mut CDdNode,
        n_roots: *mut c_int,
    ) -> c_int;
    fn Dddmp_cuddBddArrayStorePrefix(
        dd: *mut CDdManager,
        nroots: c_int,
        f: *mut *mut CDdNode,
        input_names: *mut *mut c_char,
        output_names: *mut *mut c_char,
        model_name: *mut c_char,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddBddArrayStoreBlif(
        dd: *mut CDdManager,
        nroots: c_int,
        f: *mut *mut CDdNode,
        input_names: *mut *mut c_char,
        output_names: *mut *mut c_char,
        model_name: *mut c_char,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddBddArrayStoreSmv(
        dd: *mut CDdManager,
        nroots: c_int,
        f: *mut *mut CDdNode,
        input_names: *mut *mut c_char,
        output_names: *mut *mut c_char,
        model_name: *mut c_char,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_Text2Bin(filein: *mut c_char, fileout: *mut c_char) -> c_int;
    fn Dddmp_Bin2Text(filein: *mut c_char, fileout: *mut c_char) -> c_int;
    fn Dddmp_cuddBddDisplayBinary(file_in: *mut c_char, file_out: *mut c_char) -> c_int;
}

/// Statistics of a dddmp differential run.
#[derive(Clone, Debug, Default)]
pub struct DddmpStats {
    /// Files compared byte by byte (C store vs Rust store).
    pub files_identical: usize,
    /// Roots loaded on both sides and compared by truth table and DAG size.
    pub roots_compared: usize,
    /// `Cudd_DebugCheck` verdicts compared.
    pub checks_compared: usize,
    /// Debug checks that failed on both sides (replicated C bugs).
    pub checks_failed_both: usize,
    /// BDD text files written with `.varinfo` auxids/names but without
    /// them (C cannot read them back).
    pub unreadable_bdd_files: usize,
    /// C debug checks skipped because they would crash (reference count
    /// error at a constant node, see `Run::check`); CheckKeys is still
    /// compared.
    pub c_debugcheck_skipped: usize,
    /// Binary loads (each one followed by a `Cudd_Ref` of the constant one
    /// on both sides, compensating the replicated reference bug).
    pub binary_loads: usize,
    /// CNF files (identical on both sides) that C cannot read back (see
    /// `cnf_header_consistent`).
    pub cnf_inconsistent_headers: usize,
    /// `Dddmp_cuddBddDisplayBinary` calls not made in C because C would
    /// abort: it decodes the `.rootnames`/`.nodes` header lines as node
    /// codes, and a byte sequence there with five continuation bits trips
    /// `assert(i<4)` in `DddmpReadInt` (dddmpBinary.c:226). The Rust port
    /// replicates the assertion as a panic, which is caught and used as
    /// the guard.
    pub display_binary_c_aborts: usize,
    /// `Op::Tree(1, ..)` steps skipped on both sides during pool
    /// construction (C would abort at mtrGroup.c:648, see
    /// [`crate::skip_tree_print`]).
    pub tree_print_skipped: usize,
}

/// Whether C can read a CNF file back: its `.nsuppvars` equals the number
/// of its `.ids`, no root is constant (negative root id) and its `p cnf`
/// line has a non-negative variable count.
fn cnf_header_consistent(p: &Path) -> bool {
    let text = std::fs::read_to_string(p).unwrap_or_default();
    let mut nsupp = None;
    let mut nids = None;
    for l in text.lines() {
        let t: Vec<&str> = l.split_whitespace().collect();
        if t.len() >= 2 && t[0] == "c" && t[1] == ".nsuppvars" {
            nsupp = t.get(2).and_then(|x| x.parse::<usize>().ok());
        }
        if t.len() >= 2 && t[0] == "c" && t[1] == ".ids" {
            nids = Some(t.len() - 2);
        }
        if t.len() >= 2 && t[0] == "c" && t[1] == ".rootids" && t[2..].iter().any(|x| x.starts_with('-')) {
            /* A constant root (id -1): C reads `rel[-2]`. */
            return false;
        }
        if t.len() >= 3 && t[0] == "p" && t[1] == "cnf" && t[2].starts_with('-') {
            /* All roots constant: C allocates 2 * (-1) + 1 ints and exits
            ** in the out-of-memory handler. */
            return false;
        }
    }
    nsupp.is_some() && nsupp == nids
}

/// A shared byte buffer used to capture the Rust manager's `err`.
#[derive(Clone, Default)]
struct Capture(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);

impl std::io::Write for Capture {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A C array of C strings (`char **`), `NULL` entries for `None`.
struct CStrArray {
    _owned: Vec<Option<CString>>,
    ptrs: Vec<*mut c_char>,
}

impl CStrArray {
    fn new(v: &[Option<String>]) -> CStrArray {
        let owned: Vec<Option<CString>> = v.iter().map(|s| s.as_ref().map(|s| CString::new(s.as_str()).unwrap())).collect();
        let ptrs = owned.iter().map(|s| s.as_ref().map_or(std::ptr::null_mut(), |s| s.as_ptr() as *mut c_char)).collect();
        CStrArray { _owned: owned, ptrs }
    }
    fn ptr(&mut self) -> *mut *mut c_char {
        self.ptrs.as_mut_ptr()
    }
}

fn opt_ptr(a: &mut Option<CStrArray>) -> *mut *mut c_char {
    a.as_mut().map_or(std::ptr::null_mut(), |a| a.ptr())
}

fn opt_iptr(a: &mut Option<Vec<i32>>) -> *mut c_int {
    a.as_mut().map_or(std::ptr::null_mut(), |a| a.as_mut_ptr())
}

fn cpath(p: &Path) -> CString {
    CString::new(p.to_str().unwrap()).unwrap()
}

/// Reads a C array of `n` C strings (`NULL` array gives `None`).
///
/// # Safety
/// `a` must be `NULL` or point to `n` valid entries.
unsafe fn read_cstrs(a: *mut *mut c_char, n: c_int) -> Option<Vec<String>> {
    if a.is_null() {
        return None;
    }
    Some(
        (0..n as usize)
            .map(|i| {
                let p = *a.add(i);
                if p.is_null() {
                    "(null)".to_string()
                } else {
                    CStr::from_ptr(p).to_string_lossy().into_owned()
                }
            })
            .collect(),
    )
}

/// Reads a C array of `n` ints (`NULL` array gives `None`).
///
/// # Safety
/// `a` must be `NULL` or point to `n` valid entries.
unsafe fn read_ints(a: *mut c_int, n: c_int) -> Option<Vec<i32>> {
    if a.is_null() {
        return None;
    }
    Some((0..n as usize).map(|i| *a.add(i)).collect())
}

/// Replaces each distinct `node<hex>` token by `node#k` in order of first
/// appearance (C names the nodes after their addresses).
pub fn normalize_node_names(s: &str) -> String {
    let mut map: Vec<String> = Vec::new();
    let mut out = String::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if s[i..].starts_with("node") {
            let mut j = i + 4;
            while j < b.len() && b[j].is_ascii_hexdigit() {
                j += 1;
            }
            if j > i + 4 {
                let tok = &s[i + 4..j];
                let k = match map.iter().position(|x| x == tok) {
                    Some(k) => k,
                    None => {
                        map.push(tok.to_string());
                        map.len() - 1
                    }
                };
                out += &format!("node#{}", k);
                i = j;
                continue;
            }
        }
        out.push(b[i] as char);
        i += 1;
    }
    out
}

/// The two sides plus the comparison bookkeeping of one run.
struct Run<'a> {
    seed: u64,
    c: CSide,
    r: RSide,
    rng: Rng,
    dir: &'a Path,
    stats: DddmpStats,
    file_no: usize,
}

impl<'a> Run<'a> {
    fn err(&self, what: String) -> String {
        format!("dddmp difftest seed {}: {}", self.seed, what)
    }

    fn paths(&mut self, ext: &str) -> (PathBuf, PathBuf) {
        self.file_no += 1;
        (self.dir.join(format!("c{}.{}", self.file_no, ext)), self.dir.join(format!("r{}.{}", self.file_no, ext)))
    }

    fn same_bytes(&mut self, cp: &Path, rp: &Path, normalize: bool) -> Result<(), String> {
        let a = std::fs::read(cp).map_err(|e| self.err(format!("{}: {}", cp.display(), e)))?;
        let b = std::fs::read(rp).map_err(|e| self.err(format!("{}: {}", rp.display(), e)))?;
        let (a, b) = if normalize {
            (
                normalize_node_names(&String::from_utf8_lossy(&a)).into_bytes(),
                normalize_node_names(&String::from_utf8_lossy(&b)).into_bytes(),
            )
        } else {
            (a, b)
        };
        if a != b {
            return Err(self.err(format!("{} and {} differ", cp.display(), rp.display())));
        }
        self.stats.files_identical += 1;
        Ok(())
    }

    /// Compares the `Cudd_DebugCheck` + `Cudd_CheckKeys` verdicts.
    /// Compares the `Cudd_DebugCheck` and `Cudd_CheckKeys` verdicts.
    ///
    /// When the Rust check reports a reference count error at a constant
    /// node, the C `Cudd_DebugCheck` is not called: it would crash in
    /// `debugFindParent` (`cuddI(table, CUDD_CONST_INDEX)` reads out of
    /// bounds). Only `Cudd_CheckKeys` is compared then.
    fn check(&mut self, when: &str) -> Result<(), String> {
        let buf = Capture::default();
        let old_err = self.r.dd.set_stderr(Box::new(buf.clone()));
        let old_out = self.r.dd.set_stdout(Box::new(std::io::sink()));
        let rd = self.r.dd.debug_check();
        let rk = self.r.dd.check_keys();
        self.r.dd.set_stderr(old_err);
        self.r.dd.set_stdout(old_out);
        let text = String::from_utf8_lossy(&buf.0.borrow()).into_owned();
        let constant_ref_error =
            text.lines().any(|l| l.starts_with("ref count error") && l.contains(&format!("id = {},", cudd::CUDD_CONST_INDEX)));
        // SAFETY: plain C call on a valid manager.
        let ck = unsafe { Cudd_CheckKeys(self.c.dd) };
        self.stats.checks_compared += 1;
        if (ck != 0) != (rk != 0) {
            return Err(self.err(format!("CheckKeys verdict differs after {}: C {} Rust {}", when, ck, rk)));
        }
        if constant_ref_error {
            self.stats.c_debugcheck_skipped += 1;
            return Ok(());
        }
        // SAFETY: plain C call on a valid manager (no constant ref error).
        let cd = unsafe { ffi::Cudd_DebugCheck(self.c.dd) };
        if (cd != 0) != (rd != 0) {
            return Err(self.err(format!("DebugCheck verdict differs after {}: C {} Rust {}\n{}", when, cd, rd, text)));
        }
        if cd != 0 || ck != 0 {
            self.stats.checks_failed_both += 1;
        }
        Ok(())
    }

    fn compare_roots(&mut self, cr: &[*mut CDdNode], rr: &[DdNode], what: &str) -> Result<(), String> {
        if cr.len() != rr.len() {
            return Err(self.err(format!("{}: {} roots in C, {} in Rust", what, cr.len(), rr.len())));
        }
        // SAFETY: read-only accessor.
        let csize = unsafe { ffi::Cudd_ReadSize(self.c.dd) };
        let rsize = self.r.dd.read_size();
        if csize != rsize {
            return Err(self.err(format!("{}: manager size C {} Rust {}", what, csize, rsize)));
        }
        let rows = assignments(csize as usize, self.seed);
        for (k, (&cn, &rn)) in cr.iter().zip(rr).enumerate() {
            if cn.is_null() {
                continue;
            }
            let ct = self.c.eval_rows(cn, &rows);
            let rt = self.r.eval_rows(rn, &rows);
            if ct != rt {
                return Err(self.err(format!("{}: root {} truth tables differ", what, k)));
            }
            let cs = self.c.dag_size(cn);
            let rs = self.r.dd.dag_size(rn);
            if cs != rs {
                return Err(self.err(format!("{}: root {} DAG size C {} Rust {}", what, k, cs, rs)));
            }
            self.stats.roots_compared += 1;
        }
        Ok(())
    }

    fn pick_roots(&mut self, max: usize) -> (Vec<*mut CDdNode>, Vec<DdNode>) {
        let k = 1 + self.rng.below(max);
        let mut c = Vec::new();
        let mut r = Vec::new();
        for _ in 0..k {
            let i = self.rng.below(self.c.pool.len());
            c.push(self.c.pool[i]);
            r.push(self.r.pool[i]);
        }
        (c, r)
    }

    fn var_names(&self, size: usize) -> Vec<Option<String>> {
        (0..size).map(|i| Some(format!("x{}", i))).collect()
    }

    /// BDD array store (text or binary), cross loads and header loads.
    fn bdd_store_load(&mut self) -> Result<(), String> {
        let size = self.r.dd.read_size() as usize;
        let (mut cr, rr) = self.pick_roots(4);
        let mode = if self.rng.below(2) == 0 { DDDMP_MODE_TEXT } else { DDDMP_MODE_BINARY };
        let varinfo_i = self.rng.below(5);
        let varinfo = [DDDMP_VARIDS, DDDMP_VARPERMIDS, DDDMP_VARAUXIDS, DDDMP_VARNAMES, DDDMP_VARDEFAULT][varinfo_i];
        let with_names = self.rng.below(2) == 0;
        let with_aux = self.rng.below(2) == 0;
        let with_rootnames = self.rng.below(2) == 0;
        let ddname = if self.rng.below(2) == 0 { Some("dd".to_string()) } else { None };

        let mut names = if with_names { Some(self.var_names(size)) } else { None };
        let aux: Option<Vec<i32>> = if with_aux { Some((0..size as i32).map(|i| 100 + 3 * i).collect()) } else { None };
        let mut rootnames: Option<Vec<Option<String>>> =
            if with_rootnames { Some((0..cr.len()).map(|i| Some(format!("f{}", i))).collect()) } else { None };

        let (cp, rp) = self.paths("bdd");
        let mut c_names = names.as_deref().map(CStrArray::new);
        let mut c_rootnames = rootnames.as_deref().map(CStrArray::new);
        let c_ddname = ddname.as_ref().map(|s| CString::new(s.as_str()).unwrap());
        let mut c_aux = aux.clone();
        // SAFETY: valid manager, roots, arrays of `size` / `nroots` entries.
        let cret = unsafe {
            Dddmp_cuddBddArrayStore(
                self.c.dd,
                c_ddname.as_ref().map_or(std::ptr::null_mut(), |s| s.as_ptr() as *mut c_char),
                cr.len() as c_int,
                cr.as_mut_ptr(),
                opt_ptr(&mut c_rootnames),
                opt_ptr(&mut c_names),
                opt_iptr(&mut c_aux),
                mode,
                varinfo_i as c_int,
                cpath(&cp).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
            )
        };
        let rret = cudd_bdd_array_store(
            &mut self.r.dd,
            ddname.as_deref(),
            rr.len() as i32,
            &rr,
            rootnames.as_deref_mut(),
            names.as_deref_mut(),
            aux.as_deref(),
            mode,
            varinfo,
            Some(rp.to_str().unwrap()),
            None,
        );
        if cret != rret {
            return Err(self.err(format!("BddArrayStore returned C {} Rust {}", cret, rret)));
        }
        self.same_bytes(&cp, &rp, false)?;
        self.check("BddArrayStore")?;

        /* Header load. */
        self.header_load(&cp, &rp)?;

        if mode == DDDMP_MODE_TEXT && ((varinfo_i == 2 && !with_aux) || (varinfo_i == 3 && !with_names)) {
            /* `.varinfo` says auxids/names but the nodes are written
            ** without them: C misreads the node lines and crashes
            ** (`cuddRef(NULL)`); Rust fails cleanly. Not comparable. */
            self.stats.unreadable_bdd_files += 1;
            return Ok(());
        }

        /* Cross loads with a random variable matching mode. */
        let vm = self.rng.below(5);
        let vm = match vm {
            3 if !with_names => 0,
            2 if !with_aux => 0,
            v => v,
        };
        let varmatch = [DDDMP_VAR_MATCHIDS, DDDMP_VAR_MATCHPERMIDS, DDDMP_VAR_MATCHAUXIDS, DDDMP_VAR_MATCHNAMES, DDDMP_VAR_COMPOSEIDS][vm];
        let rm = if with_rootnames && self.rng.below(2) == 0 { 0 } else { 1 };
        let rootmatch = if rm == 0 { DDDMP_ROOT_MATCHNAMES } else { DDDMP_ROOT_MATCHLIST };
        let compose: Option<Vec<i32>> = if vm == 4 { Some((0..size as i32).rev().collect()) } else { None };
        if std::env::var("DDDMP_DIFFTEST_TRACE").is_ok() {
            eprintln!("  load: varmatch {} rootmatch {} names {} aux {} varinfo {} mode {}", vm, rm, with_names, with_aux, varinfo_i, mode);
        }
        for (file, who) in [(cp.clone(), "C file"), (rp.clone(), "Rust file")] {
            let (cl, rl) = self.load_both(false, &file, rootmatch, rm, varmatch, vm, &rootnames, &names, &aux, &compose)?;
            self.compare_roots(&cl, &rl, &format!("BddArrayLoad of the {}", who))?;
            if vm == 0 {
                /* Same variables: the loaded roots are the stored ones. */
                let rows = assignments(size, self.seed);
                for (k, &rn) in rl.iter().enumerate() {
                    if rm == 1 && self.r.eval_rows(rn, &rows) != self.r.eval_rows(rr[k], &rows) {
                        return Err(self.err(format!("BddArrayLoad of the {}: root {} is not the stored one", who, k)));
                    }
                }
            }
            self.release(&cl, &rl);
            self.check("BddArrayLoad")?;
        }

        /* Single-root store. */
        let (cp, rp) = self.paths("bdd");
        // SAFETY: as above.
        let cret = unsafe {
            Dddmp_cuddBddStore(
                self.c.dd,
                std::ptr::null_mut(),
                cr[0],
                opt_ptr(&mut c_names),
                opt_iptr(&mut c_aux),
                mode,
                varinfo_i as c_int,
                cpath(&cp).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
            )
        };
        let rret = cudd_bdd_store(
            &mut self.r.dd,
            None,
            rr[0],
            names.as_deref_mut(),
            aux.as_deref(),
            mode,
            varinfo,
            Some(rp.to_str().unwrap()),
            None,
        );
        if cret != rret {
            return Err(self.err(format!("BddStore returned C {} Rust {}", cret, rret)));
        }
        self.same_bytes(&cp, &rp, false)?;

        /* Conversion utilities on the C file. */
        let (cq, rq) = self.paths(if mode == DDDMP_MODE_TEXT { "bin" } else { "txt" });
        // SAFETY: valid file names.
        let cret = unsafe {
            if mode == DDDMP_MODE_TEXT {
                Dddmp_Text2Bin(cpath(&cp).as_ptr() as *mut c_char, cpath(&cq).as_ptr() as *mut c_char)
            } else {
                Dddmp_Bin2Text(cpath(&cp).as_ptr() as *mut c_char, cpath(&cq).as_ptr() as *mut c_char)
            }
        };
        let rret = if mode == DDDMP_MODE_TEXT {
            text2_bin(cp.to_str().unwrap(), rq.to_str().unwrap())
        } else {
            bin2_text(cp.to_str().unwrap(), rq.to_str().unwrap())
        };
        if cret != rret {
            return Err(self.err(format!("Text2Bin/Bin2Text returned C {} Rust {}", cret, rret)));
        }
        if cret == 1 {
            self.same_bytes(&cq, &rq, false)?;
        }
        let bin = if mode == DDDMP_MODE_BINARY { cp.clone() } else { cq.clone() };
        if bin.exists() {
            let (cd, rd) = self.paths("dbg");
            /* Rust first: where it panics on the replicated
            ** `assert(i<4)` of DddmpReadInt, C would abort the whole
            ** process, so C is not called (C defect, see
            ** `DddmpStats::display_binary_c_aborts`). */
            let (bs, rs) = (bin.to_str().unwrap().to_string(), rd.to_str().unwrap().to_string());
            let rret = match std::panic::catch_unwind(move || cudd_bdd_display_binary(&bs, &rs)) {
                Ok(r) => r,
                Err(_) => {
                    self.stats.display_binary_c_aborts += 1;
                    self.check("BddStore")?;
                    return Ok(());
                }
            };
            // SAFETY: valid file names.
            let cret = unsafe {
                Dddmp_cuddBddDisplayBinary(cpath(&bin).as_ptr() as *mut c_char, cpath(&cd).as_ptr() as *mut c_char)
            };
            if cret != rret {
                return Err(self.err(format!("DisplayBinary returned C {} Rust {}", cret, rret)));
            }
            /* On failure C returns without closing (nor flushing) the
            ** output file. */
            if cret == 1 {
                self.same_bytes(&cd, &rd, false)?;
            }
        }
        self.check("BddStore")?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn load_both(
        &mut self,
        add: bool,
        file: &Path,
        rootmatch: DddmpRootMatchType,
        rm: usize,
        varmatch: DddmpVarMatchType,
        vm: usize,
        rootnames: &Option<Vec<Option<String>>>,
        names: &Option<Vec<Option<String>>>,
        aux: &Option<Vec<i32>>,
        compose: &Option<Vec<i32>>,
    ) -> Result<(Vec<*mut CDdNode>, Vec<DdNode>), String> {
        let mut c_rootnames = rootnames.as_deref().map(CStrArray::new);
        let mut c_names = names.as_deref().map(CStrArray::new);
        let mut c_aux = aux.clone();
        let mut c_compose = compose.clone();
        let mut roots: *mut *mut CDdNode = std::ptr::null_mut();
        let load = if add { Dddmp_cuddAddArrayLoad } else { Dddmp_cuddBddArrayLoad };
        // SAFETY: valid manager and arrays; `roots` receives a malloc'ed array.
        let cn = unsafe {
            load(
                self.c.dd,
                rm as c_int,
                opt_ptr(&mut c_rootnames),
                vm as c_int,
                opt_ptr(&mut c_names),
                opt_iptr(&mut c_aux),
                opt_iptr(&mut c_compose),
                DDDMP_MODE_DEFAULT,
                cpath(file).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
                &mut roots,
            )
        };
        let rload = if add { cudd_add_array_load } else { cudd_bdd_array_load };
        let (rn, rroots) = rload(
            &mut self.r.dd,
            rootmatch,
            rootnames.as_deref(),
            varmatch,
            names.as_deref(),
            aux.as_deref(),
            compose.as_deref(),
            DDDMP_MODE_DEFAULT,
            Some(file.to_str().unwrap()),
            None,
        );
        if cn != rn {
            return Err(self.err(format!("ArrayLoad of {} returned C {} Rust {}", file.display(), cn, rn)));
        }
        let text = std::fs::read(file).unwrap_or_default();
        if text.windows(8).any(|w| w == b".mode B\n") {
            /* A binary load leaves the constant one with one reference
            ** less (C bug, replicated); after a few loads C frees the
            ** constant one and crashes. Compensate on both sides. */
            // SAFETY: plain C calls on a valid manager.
            unsafe { ffi::Cudd_Ref(ffi::Cudd_ReadOne(self.c.dd)) };
            let one = self.r.dd.read_one();
            self.r.dd.ref_(one);
            self.stats.binary_loads += 1;
        }
        let n = cn.max(0) as usize;
        // SAFETY: C returned `cn` roots in `roots`.
        let cl: Vec<*mut CDdNode> = if roots.is_null() { Vec::new() } else { unsafe { (0..n).map(|i| *roots.add(i)).collect() } };
        let rl: Vec<DdNode> = rroots.map(|v| v[..n].to_vec()).unwrap_or_default();
        Ok((cl, rl))
    }

    fn release(&mut self, cl: &[*mut CDdNode], rl: &[DdNode]) {
        for &c in cl {
            if !c.is_null() {
                // SAFETY: c is a referenced root of the C manager.
                unsafe { ffi::Cudd_RecursiveDeref(self.c.dd, c) };
            }
        }
        for &r in rl {
            self.r.dd.recursive_deref(r);
        }
    }

    fn header_load(&mut self, cp: &Path, rp: &Path) -> Result<(), String> {
        for file in [cp, rp] {
            let mut t: c_int = -1;
            let (mut nv, mut ns, mut nr): (c_int, c_int, c_int) = (0, 0, 0);
            let mut sn: *mut *mut c_char = std::ptr::null_mut();
            let mut on: *mut *mut c_char = std::ptr::null_mut();
            let (mut ids, mut cids, mut aids): (*mut c_int, *mut c_int, *mut c_int) =
                (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
            // SAFETY: out-parameters are valid; the arrays are leaked.
            let (cret, cinfo) = unsafe {
                let r = Dddmp_cuddHeaderLoad(
                    &mut t,
                    &mut nv,
                    &mut ns,
                    &mut sn,
                    &mut on,
                    &mut ids,
                    &mut cids,
                    &mut aids,
                    &mut nr,
                    cpath(file).as_ptr() as *mut c_char,
                    std::ptr::null_mut(),
                );
                (
                    r,
                    format!(
                        "{} {} {} {:?} {:?} {:?} {:?} {:?} {}",
                        t,
                        nv,
                        ns,
                        read_cstrs(sn, ns),
                        read_cstrs(on, nv),
                        read_ints(ids, ns),
                        read_ints(cids, ns),
                        read_ints(aids, ns),
                        nr
                    ),
                )
            };
            let h = cudd_header_load(Some(file.to_str().unwrap()), None);
            let rret = if h.is_some() { DDDMP_SUCCESS } else { DDDMP_FAILURE };
            if cret != rret {
                return Err(self.err(format!("HeaderLoad returned C {} Rust {}", cret, rret)));
            }
            if let Some(h) = h {
                let rinfo = format!(
                    "{} {} {} {:?} {:?} {:?} {:?} {:?} {}",
                    h.dd_type as i32,
                    h.n_vars,
                    h.nsuppvars,
                    h.supp_var_names,
                    h.ordered_var_names,
                    h.var_ids,
                    h.var_compose_ids,
                    h.var_aux_ids,
                    h.n_roots
                );
                if cinfo != rinfo {
                    return Err(self.err(format!("HeaderLoad differs:\n C    {}\n Rust {}", cinfo, rinfo)));
                }
            }
        }
        Ok(())
    }

    /// ADD store/load: ADDs are built in C (`Cudd_addIte` of constants),
    /// stored by C, loaded by both sides and stored again by both sides.
    fn add_store_load(&mut self) -> Result<(), String> {
        let size = self.r.dd.read_size() as usize;
        /* The ADDs are built in a scratch C manager (the Rust core has no
        ** ADD operators yet) and stored there, so that both main managers
        ** only load and store them. */
        // SAFETY: plain C call; the scratch manager is freed below.
        let dd = unsafe { ffi::Cudd_Init(size as u32, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0) };
        let values = [0.0, 1.0, -2.0, 0.5, 3.25, 1e-5, 123456789.0, 0.1];
        let nroots = 1 + self.rng.below(3);
        let mut adds = Vec::new();
        for _ in 0..nroots {
            // SAFETY: valid manager; results are referenced and released below.
            unsafe {
                let mut acc = Cudd_addConst(dd, values[self.rng.below(values.len())]);
                ffi::Cudd_Ref(acc);
                for _ in 0..1 + self.rng.below(2 * size + 1) {
                    let v = Cudd_addIthVar(dd, self.rng.below(size) as c_int);
                    ffi::Cudd_Ref(v);
                    let k = Cudd_addConst(dd, values[self.rng.below(values.len())]);
                    ffi::Cudd_Ref(k);
                    let n = if self.rng.below(2) == 0 { Cudd_addIte(dd, v, k, acc) } else { Cudd_addIte(dd, v, acc, k) };
                    ffi::Cudd_Ref(n);
                    ffi::Cudd_RecursiveDeref(dd, v);
                    ffi::Cudd_RecursiveDeref(dd, k);
                    ffi::Cudd_RecursiveDeref(dd, acc);
                    acc = n;
                }
                adds.push(acc);
            }
        }
        let with_names = self.rng.below(2) == 0;
        let names = if with_names { Some(self.var_names(size)) } else { None };
        let mut c_names = names.as_deref().map(CStrArray::new);
        let (c0, _) = self.paths("add");
        // SAFETY: valid manager, roots and arrays.
        let cret = unsafe {
            Dddmp_cuddAddArrayStore(
                dd,
                std::ptr::null_mut(),
                adds.len() as c_int,
                adds.as_mut_ptr(),
                std::ptr::null_mut(),
                opt_ptr(&mut c_names),
                std::ptr::null_mut(),
                DDDMP_MODE_TEXT,
                DDDMP_VARIDS as c_int,
                cpath(&c0).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
            )
        };
        // SAFETY: the scratch manager is freed once.
        unsafe { ffi::Cudd_Quit(dd) };
        let dd = self.c.dd;
        if cret != DDDMP_SUCCESS {
            return Err(self.err("C AddArrayStore failed".to_string()));
        }
        let (mut cl, rl) =
            self.load_both(true, &c0, DDDMP_ROOT_MATCHLIST, 1, DDDMP_VAR_MATCHIDS, 0, &None, &None, &None, &None)?;
        /* ADD truth tables: compare the leaf values. */
        let rows = assignments(size, self.seed);
        for (k, (&cn, &rn)) in cl.iter().zip(&rl).enumerate() {
            for row in &rows {
                let mut inputs: Vec<c_int> = row.clone();
                // SAFETY: cn is a valid ADD of the C manager.
                let cv = unsafe { Cudd_V(ffi::Cudd_Eval(dd, cn, inputs.as_mut_ptr())) };
                let rv = self.r.dd.eval(rn, row);
                let rv = self.r.dd.v(rv);
                if cv != rv {
                    return Err(self.err(format!("AddArrayLoad: root {} values differ ({} vs {})", k, cv, rv)));
                }
            }
            self.stats.roots_compared += 1;
        }
        let mut names_r = names.clone();
        let (cp, rp) = self.paths("add");
        // SAFETY: as above.
        let cret = unsafe {
            Dddmp_cuddAddArrayStore(
                dd,
                std::ptr::null_mut(),
                cl.len() as c_int,
                cl.as_mut_ptr(),
                std::ptr::null_mut(),
                opt_ptr(&mut c_names),
                std::ptr::null_mut(),
                DDDMP_MODE_TEXT,
                DDDMP_VARIDS as c_int,
                cpath(&cp).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
            )
        };
        let rret = cudd_add_array_store(
            &mut self.r.dd,
            None,
            rl.len() as i32,
            &rl,
            None,
            names_r.as_deref_mut(),
            None,
            DDDMP_MODE_TEXT,
            DDDMP_VARIDS,
            Some(rp.to_str().unwrap()),
            None,
        );
        if cret != rret {
            return Err(self.err(format!("AddArrayStore returned C {} Rust {}", cret, rret)));
        }
        self.same_bytes(&cp, &rp, false)?;
        self.same_bytes(&c0, &rp, false)?;
        self.release(&cl, &rl);
        self.check("ADD store/load")?;
        Ok(())
    }

    /// CNF store (all modes) and load (modes 1 and 2).
    fn cnf_store_load(&mut self) -> Result<(), String> {
        let size = self.r.dd.read_size() as usize;
        let (mut cr, rr) = self.pick_roots(2);
        let mode_i = self.rng.below(3);
        let mode = [DDDMP_CNF_MODE_NODE, DDDMP_CNF_MODE_MAXTERM, DDDMP_CNF_MODE_BEST][mode_i];
        let edge_in_th = self.rng.below(4) as i32 - 1;
        let path_length_th = self.rng.below(5) as i32 - 1;
        let no_header = (self.rng.below(4) == 0) as i32;
        let with_names = self.rng.below(2) == 0;
        let mut names = if with_names { Some(self.var_names(size)) } else { None };
        let bdd_ids: Option<Vec<i32>> = Some((0..size as i32).collect());
        let cnf_ids: Option<Vec<i32>> = Some((0..size as i32).map(|i| i + 1).collect());
        let aux_ids: Option<Vec<i32>> = if self.rng.below(2) == 0 { Some((0..size as i32).collect()) } else { None };
        let id_initial = 100;
        let mut c_names = names.as_deref().map(CStrArray::new);
        let (cp, rp) = self.paths("cnf");
        let (mut ccl, mut cvn): (c_int, c_int) = (0, 0);
        let (mut b1, mut a1, mut n1) = (bdd_ids.clone(), aux_ids.clone(), cnf_ids.clone());
        // SAFETY: valid manager, roots and arrays of `size` entries.
        let cret = unsafe {
            Dddmp_cuddBddArrayStoreCnf(
                self.c.dd,
                cr.as_mut_ptr(),
                cr.len() as c_int,
                mode_i as c_int,
                no_header,
                opt_ptr(&mut c_names),
                opt_iptr(&mut b1),
                opt_iptr(&mut a1),
                opt_iptr(&mut n1),
                id_initial,
                edge_in_th,
                path_length_th,
                cpath(&cp).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
                &mut ccl,
                &mut cvn,
            )
        };
        let (rret, rcl, rvn) = cudd_bdd_array_store_cnf(
            &mut self.r.dd,
            &rr,
            rr.len() as i32,
            mode,
            no_header,
            names.as_deref_mut(),
            bdd_ids.as_deref(),
            aux_ids.as_deref(),
            cnf_ids.as_deref(),
            id_initial,
            edge_in_th,
            path_length_th,
            Some(rp.to_str().unwrap()),
            None,
        );
        if (cret, ccl, cvn) != (rret, rcl, rvn) {
            return Err(self.err(format!(
                "BddArrayStoreCnf (mode {} th {} {}) returned C {:?} Rust {:?}",
                mode_i,
                edge_in_th,
                path_length_th,
                (cret, ccl, cvn),
                (rret, rcl, rvn)
            )));
        }
        self.same_bytes(&cp, &rp, false)?;
        self.check("BddArrayStoreCnf")?;
        if no_header != 0 {
            return Ok(());
        }
        if !cnf_header_consistent(&cp) {
            /* C writes `.nsuppvars` larger than the number of `.ids` for
            ** some root arrays (reading such a header makes C read
            ** uninitialized memory), and C cannot load a CNF of constant
            ** roots (it exits): the loads cannot be compared. */
            self.stats.cnf_inconsistent_headers += 1;
            return Ok(());
        }

        /* Header. */
        {
            let (mut nv, mut ns, mut nr): (c_int, c_int, c_int) = (0, 0, 0);
            let mut sn: *mut *mut c_char = std::ptr::null_mut();
            let mut on: *mut *mut c_char = std::ptr::null_mut();
            let (mut ids, mut cids, mut aids): (*mut c_int, *mut c_int, *mut c_int) =
                (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
            // SAFETY: out-parameters are valid; the arrays are leaked.
            let (cret, cinfo) = unsafe {
                let r = Dddmp_cuddHeaderLoadCnf(
                    &mut nv,
                    &mut ns,
                    &mut sn,
                    &mut on,
                    &mut ids,
                    &mut cids,
                    &mut aids,
                    &mut nr,
                    cpath(&cp).as_ptr() as *mut c_char,
                    std::ptr::null_mut(),
                );
                (
                    r,
                    format!(
                        "{} {} {:?} {:?} {:?} {:?} {:?} {}",
                        nv,
                        ns,
                        read_cstrs(sn, ns),
                        read_cstrs(on, nv),
                        read_ints(ids, ns),
                        read_ints(cids, ns),
                        read_ints(aids, ns),
                        nr
                    ),
                )
            };
            let h = cudd_header_load_cnf(Some(cp.to_str().unwrap()), None);
            let rret = if h.is_some() { DDDMP_SUCCESS } else { DDDMP_FAILURE };
            if cret != rret {
                return Err(self.err(format!("HeaderLoadCnf returned C {} Rust {}", cret, rret)));
            }
            if let Some(h) = h {
                let rinfo = format!(
                    "{} {} {:?} {:?} {:?} {:?} {:?} {}",
                    h.n_vars,
                    h.nsuppvars,
                    h.supp_var_names,
                    h.ordered_var_names,
                    h.var_ids,
                    h.var_compose_ids,
                    h.var_aux_ids,
                    h.n_roots
                );
                if cinfo != rinfo {
                    return Err(self.err(format!("HeaderLoadCnf differs:\n C    {}\n Rust {}", cinfo, rinfo)));
                }
            }
        }

        /* Load (mode 1: no quantification; mode 2: quantification, whose
        ** roots are returned unreferenced, as in C). */
        /* The loads run on fresh managers: the CNF loader dereferences some
        ** clause BDDs twice when root clause ranges overlap and returns
        ** unreferenced roots in mode 2 (C bugs, replicated), which can
        ** corrupt the C manager to the point of crashing Cudd_DebugCheck. */
        let rows = assignments(size, self.seed);
        let orig: Vec<Vec<bool>> = rr.iter().map(|&f| self.r.eval_rows(f, &rows)).collect();
        for load_mode in [1, 2] {
            let saved_c = std::mem::replace(&mut self.c, CSide::new(size as u32));
            let saved_r = std::mem::replace(&mut self.r, RSide::new(size as u32));
            let res = self.cnf_load(&cp, load_mode, &rows, &orig, rr.len(), edge_in_th, path_length_th, mode_i);
            /* Drop the fresh managers (their pools are empty). */
            self.c = saved_c;
            self.r = saved_r;
            res?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn cnf_load(
        &mut self,
        cp: &Path,
        load_mode: c_int,
        rows: &[Vec<i32>],
        orig: &[Vec<bool>],
        nstored: usize,
        edge_in_th: i32,
        path_length_th: i32,
        mode_i: usize,
    ) -> Result<(), String> {
        {
            let mut roots: *mut *mut CDdNode = std::ptr::null_mut();
            let mut cn: c_int = 0;
            // SAFETY: valid manager; `roots` receives a malloc'ed array.
            let cret = unsafe {
                Dddmp_cuddBddArrayLoadCnf(
                    self.c.dd,
                    DDDMP_ROOT_MATCHLIST as c_int,
                    std::ptr::null_mut(),
                    DDDMP_VAR_MATCHIDS as c_int,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    load_mode,
                    cpath(cp).as_ptr() as *mut c_char,
                    std::ptr::null_mut(),
                    &mut roots,
                    &mut cn,
                )
            };
            let (rret, rroots, rn) = cudd_bdd_array_load_cnf(
                &mut self.r.dd,
                DDDMP_ROOT_MATCHLIST,
                None,
                DDDMP_VAR_MATCHIDS,
                None,
                None,
                None,
                load_mode,
                Some(cp.to_str().unwrap()),
                None,
            );
            if (cret, cn) != (rret, rn) {
                return Err(self.err(format!("BddArrayLoadCnf mode {} returned C {:?} Rust {:?}", load_mode, (cret, cn), (rret, rn))));
            }
            let n = cn.max(0) as usize;
            // SAFETY: C returned `cn` roots.
            let cl: Vec<*mut CDdNode> = if roots.is_null() { Vec::new() } else { unsafe { (0..n).map(|i| *roots.add(i)).collect() } };
            let rl: Vec<DdNode> = rroots.map(|v| v[..n].to_vec()).unwrap_or_default();
            self.compare_roots(&cl, &rl, &format!("BddArrayLoadCnf mode {}", load_mode))?;
            if load_mode == 2 && n == nstored && edge_in_th == -1 && path_length_th == -1 && mode_i != 0 {
                /* Maxterm-by-maxterm CNF of the roots: no auxiliary
                ** variables. Only the LAST root is guaranteed to be the
                ** stored one: for root i < nRoots-1, C's DddmpCnfClauses2Bdd
                ** reads the clauses `rootids[i]-1 .. rootids[i+1]-1`
                ** inclusive (`toLine = rootids[i+1]`), i.e. also the first
                ** clause of root i+1, so it returns a conjunction with that
                ** clause (e.g. roots x7, x6 load as x6&x7, x6). The other
                ** roots are compared with C's (compare_roots above), not
                ** with the stored functions. */
                for (k, &rn) in rl.iter().enumerate().skip(n.saturating_sub(1)) {
                    let rsize = self.r.dd.read_size() as usize;
                    let got: Vec<bool> = rows
                        .iter()
                        .map(|row| {
                            let mut row2 = row.clone();
                            row2.resize(rsize.max(row.len()), 0);
                            self.r.dd.eval(rn, &row2) == self.r.dd.read_one()
                        })
                        .collect();
                    if got != orig[k] {
                        return Err(self.err(format!("CNF round trip: root {} is not the stored one", k)));
                    }
                }
            }
            if load_mode == 1 {
                self.release(&cl, &rl);
            }
            self.check(&format!("BddArrayLoadCnf mode {}", load_mode))?;
        }
        Ok(())
    }

    /// Prefix, BLIF and SMV stores (node names normalized).
    fn misc_stores(&mut self) -> Result<(), String> {
        let size = self.r.dd.read_size() as usize;
        let (mut cr, rr) = self.pick_roots(3);
        let with_in = self.rng.below(2) == 0;
        let with_out = self.rng.below(2) == 0;
        let inames = if with_in { Some(self.var_names(size)) } else { None };
        let onames: Option<Vec<Option<String>>> =
            if with_out { Some((0..cr.len()).map(|i| Some(format!("out{}", i))).collect()) } else { None };
        let model = if self.rng.below(2) == 0 { Some("m".to_string()) } else { None };
        let c_model = model.as_ref().map(|s| CString::new(s.as_str()).unwrap());
        for kind in 0..3 {
            let (cp, rp) = self.paths(["pre", "blif", "smv"][kind]);
            let mut ci = inames.as_deref().map(CStrArray::new);
            let mut co = onames.as_deref().map(CStrArray::new);
            let cfun = [Dddmp_cuddBddArrayStorePrefix, Dddmp_cuddBddArrayStoreBlif, Dddmp_cuddBddArrayStoreSmv][kind];
            // SAFETY: valid manager, roots, arrays.
            let cret = unsafe {
                cfun(
                    self.c.dd,
                    cr.len() as c_int,
                    cr.as_mut_ptr(),
                    opt_ptr(&mut ci),
                    opt_ptr(&mut co),
                    c_model.as_ref().map_or(std::ptr::null_mut(), |s| s.as_ptr() as *mut c_char),
                    cpath(&cp).as_ptr() as *mut c_char,
                    std::ptr::null_mut(),
                )
            };
            let rfun = [cudd_bdd_array_store_prefix, cudd_bdd_array_store_blif, cudd_bdd_array_store_smv][kind];
            let rret = rfun(
                &mut self.r.dd,
                rr.len() as i32,
                &rr,
                inames.as_deref(),
                onames.as_deref(),
                model.as_deref(),
                Some(rp.to_str().unwrap()),
                None,
            );
            if cret != rret {
                return Err(self.err(format!("misc store {} returned C {} Rust {}", kind, cret, rret)));
            }
            self.same_bytes(&cp, &rp, true)?;
        }
        self.check("misc stores")?;
        Ok(())
    }
}

/// The kind of an [`OpResult`] (node results are compared by the core
/// lockstep test; here only the pool positions must stay in sync).
fn describe<N>(r: crate::OpResult<N>) -> String {
    match r {
        crate::OpResult::Node(n) => format!("node {}", n.is_some()),
        crate::OpResult::Scalar(s) => s,
        crate::OpResult::Unit => "unit".to_string(),
    }
}

/// Runs one dddmp differential test: `steps` random BDD operations, then
/// `rounds` rounds of dddmp operations. Files go to `dir`.
pub fn run_dddmp(seed: u64, steps: usize, rounds: usize, dir: &Path) -> Result<DddmpStats, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut rng = Rng::new(seed);
    let nvars = 1 + rng.below(crate::MAX_VARS);
    let mut run = Run {
        seed,
        c: CSide::new(nvars as u32),
        r: RSide::new(nvars as u32),
        rng: Rng::new(seed ^ 0x5eed),
        dir,
        stats: DddmpStats::default(),
        file_no: 0,
    };
    for _ in 0..steps {
        let op = gen_op(&mut rng, run.c.pool.len(), nvars, nvars, 24);
        /* Tree(1): C would abort at mtrGroup.c:648 on an inconsistent tree. */
        if crate::skip_tree_print(&run.c, &run.r, &op).map_err(|e| run.err(format!("{:?}: {}", op, e)))? {
            run.stats.tree_print_skipped += 1;
            continue;
        }
        let a = describe(run.c.apply(&op));
        let b = describe(run.r.apply(&op));
        if a != b {
            return Err(run.err(format!("pool construction diverged at {:?}", op)));
        }
    }
    while run.c.pool.len() < 2 {
        let op = crate::Op::IthVar(run.c.pool.len());
        run.c.apply(&op);
        run.r.apply(&op);
    }
    /* ADD stores leave the constant table inconsistent (C bug, replicated:
    ** the constants are unlinked for numbering and relinked with `next`
    ** cut), after which every debug check fails on both sides: run the ADD
    ** rounds last. */
    let mut kinds: Vec<usize> = (0..rounds).map(|_| run.rng.below(4)).collect();
    kinds.sort_by_key(|&k| k == 1);
    for kind in kinds {
        if std::env::var("DDDMP_DIFFTEST_TRACE").is_ok() {
            eprintln!("round kind {} (files so far {})", kind, run.file_no);
        }
        match kind {
            0 => run.bdd_store_load()?,
            1 => run.add_store_load()?,
            2 => run.cnf_store_load()?,
            _ => run.misc_stores()?,
        }
    }
    Ok(run.stats)
}
