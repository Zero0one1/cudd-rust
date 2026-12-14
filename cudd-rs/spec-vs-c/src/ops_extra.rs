//! Adapters and checks for `spec::extra`: the matrix readers, `Cudd_DumpDaVinci`,
//! `Cudd_zddPrintCover`, the reordering reports, and the remaining dddmp formats (prefix,
//! BLIF and SMV stores, format conversion, CNF array load and CNF header).

use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_void};
use std::path::PathBuf;

use spec::extra as s;
use spec::{AddFn, Family, Tt};

use crate::cfile::MemFile;
use crate::cimpl::{CImpl, CNode};
use crate::ffi::*;
use crate::gen::{self, Rng};
use crate::harness::{for_cases, Cfg, Check, Stats};
use crate::imp::DdImpl;
use crate::ops_dddmp::{DddmpOps, Match, StoreArgs};

/// The results of `Cudd_addRead` / `Cudd_bddRead`: the return value, `E`, `nx`, `ny`, `m`,
/// `n`, and the row and column variables `x`, `y` (`xn`, `yn` for the ADD reader).
#[derive(Clone, Debug)]
pub struct ReadResult<N> {
    /// Return value.
    pub ret: i32,
    /// `E` (`None` when not set).
    pub e: Option<N>,
    /// `(nx, ny, m, n)` on return.
    pub dims: (i32, i32, i32, i32),
    /// `x[0..nx]`.
    pub x: Vec<N>,
    /// `y[0..ny]`.
    pub y: Vec<N>,
    /// `xn[0..nx]` (ADD reader only).
    pub xn: Vec<N>,
    /// `yn[0..ny]` (ADD reader only).
    pub yn: Vec<N>,
}

/// A dddmp "misc" store format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MiscFormat {
    /// `Dddmp_cuddBdd[Array]StorePrefix`.
    Prefix,
    /// `Dddmp_cuddBdd[Array]StoreBlif`.
    Blif,
    /// `Dddmp_cuddBdd[Array]StoreSmv`.
    Smv,
}

/// `Dddmp_cuddHeaderLoadCnf` results: `(nVars, nsuppvars, varIds, nRoots)`.
pub type CnfHeader = (usize, usize, Vec<usize>, usize);

/// Operations of `spec::extra` an implementation provides.
pub trait ExtraOps: DddmpOps {
    /// Runs `f` with the manager's stdout captured.
    fn capture_stdout<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> (R, String);
    /// `Cudd_addRead(fp, dd, &E, &x, &y, &xn, &yn, &nx = 0, &ny = 0, &m, &n, bx, sx, by, sy)`.
    fn add_read(&mut self, data: &[u8], b: [i32; 4]) -> ReadResult<Self::Add>;
    /// `Cudd_bddRead(fp, dd, &E, &x, &y, &nx = 0, &ny = 0, &m, &n, bx, sx, by, sy)`.
    fn bdd_read(&mut self, data: &[u8], b: [i32; 4]) -> ReadResult<Self::Bdd>;
    /// `Cudd_addHarwell(fp, dd, &E, &x, &y, &xn, &yn, &nx = 0, &ny = 0, &m, &n, bx, sx, by,
    /// sy, pr = 0)`.
    fn add_harwell(&mut self, data: &[u8], b: [i32; 4]) -> ReadResult<Self::Add>;
    /// `Cudd_DumpDaVinci`.
    fn dump_da_vinci(&mut self, fs: &[Self::Bdd], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String);
    /// `Cudd_zddPrintCover` (stdout captured).
    fn zdd_print_cover(&mut self, z: Self::Zdd) -> (i32, String);
    /// `Cudd_EnableReorderingReporting`.
    fn enable_reordering_reporting(&mut self) -> i32;
    /// `Cudd_DisableReorderingReporting`.
    fn disable_reordering_reporting(&mut self) -> i32;
    /// `Cudd_ReorderingReporting`.
    fn reordering_reporting(&mut self) -> i32;
    /// `Cudd_StdPreReordHook(dd, kind, method)`.
    fn std_pre_reord_hook(&mut self, kind: &str, method: usize) -> i32;
    /// `Cudd_StdPostReordHook(dd, kind, 0)`.
    fn std_post_reord_hook(&mut self, kind: &str) -> i32;
    /// `Cudd_PrintGroupedOrder(dd, "BDD", NULL)` (stdout captured).
    fn print_grouped_order(&mut self) -> (i32, String);
    /// `Cudd_ReadNodeCount`.
    fn read_node_count(&mut self) -> i64;
    /// `Cudd_zddReadNodeCount`.
    fn zdd_read_node_count(&mut self) -> i64;
    /// A dddmp misc store of `fs` (array version if `array`, else `fs.len() == 1`).
    fn store_misc(&mut self, fmt: MiscFormat, array: bool, fs: &[Self::Bdd], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String);
    /// `Dddmp_Text2Bin` (`to_binary`) or `Dddmp_Bin2Text` on the file `data`.
    fn convert(&mut self, data: &[u8], to_binary: bool) -> (i32, Vec<u8>);
    /// `Dddmp_cuddBddArrayStoreCnf(f, n, mode, noHeader = 0, NULL, bddIds, NULL, cnfIds,
    /// idInitial, -1, -1)`: `(status, file)`.
    fn array_store_cnf(&mut self, fs: &[Self::Bdd], mode: usize, bdd_ids: &[i32], cnf_ids: &[i32], id_initial: i32) -> (i32, Vec<u8>);
    /// `Dddmp_cuddBddArrayLoadCnf(DDDMP_ROOT_MATCHLIST, DDDMP_VAR_MATCHIDS, mode)`:
    /// `(status, roots, nRoots)`; the adapter accepts the variables the load created.
    fn array_load_cnf(&mut self, data: &[u8], mode: usize) -> (i32, Option<Vec<Self::Bdd>>, i32);
    /// `Dddmp_cuddHeaderLoadCnf`.
    fn header_load_cnf(&mut self, data: &[u8]) -> Option<CnfHeader>;
}

/// A file name for the conversion checks: under the workspace `target` directory (no
/// system temporary directory), one per process, thread and tag, overwritten by later calls
/// of the same thread. The process id is part of the name because thread ids restart in
/// every process: two test processes running at once (e.g. `rust_port` at two `SPEC_SEED`s)
/// used to share `c-in-t2` etc., and one process then converted the other's file
/// (`dddmp_bin2text`/`dddmp_text2bin` failed on one side only, V-sweep). `cargo clean`
/// removes the directory.
pub fn scratch_file(tag: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/spec-vs-c-files");
    std::fs::create_dir_all(&dir).expect("create the scratch directory");
    let thread: String = format!("{:?}", std::thread::current().id()).chars().filter(char::is_ascii_digit).collect();
    dir.join(format!("{tag}-p{}-t{thread}", std::process::id()))
}

// ---------------------------------------------------------------------------
// C adapter
// ---------------------------------------------------------------------------

extern "C" {
    fn Cudd_addRead(
        fp: *mut c_void,
        dd: *mut DdManager,
        e: *mut *mut DdNode,
        x: *mut *mut *mut DdNode,
        y: *mut *mut *mut DdNode,
        xn: *mut *mut *mut DdNode,
        yn: *mut *mut *mut DdNode,
        nx: *mut c_int,
        ny: *mut c_int,
        m: *mut c_int,
        n: *mut c_int,
        bx: c_int,
        sx: c_int,
        by: c_int,
        sy: c_int,
    ) -> c_int;
    fn Cudd_bddRead(
        fp: *mut c_void,
        dd: *mut DdManager,
        e: *mut *mut DdNode,
        x: *mut *mut *mut DdNode,
        y: *mut *mut *mut DdNode,
        nx: *mut c_int,
        ny: *mut c_int,
        m: *mut c_int,
        n: *mut c_int,
        bx: c_int,
        sx: c_int,
        by: c_int,
        sy: c_int,
    ) -> c_int;
    fn Cudd_addHarwell(
        fp: *mut c_void,
        dd: *mut DdManager,
        e: *mut *mut DdNode,
        x: *mut *mut *mut DdNode,
        y: *mut *mut *mut DdNode,
        xn: *mut *mut *mut DdNode,
        yn: *mut *mut *mut DdNode,
        nx: *mut c_int,
        ny: *mut c_int,
        m: *mut c_int,
        n: *mut c_int,
        bx: c_int,
        sx: c_int,
        by: c_int,
        sy: c_int,
        pr: c_int,
    ) -> c_int;
    fn Cudd_DumpDaVinci(dd: *mut DdManager, n: c_int, f: *mut *mut DdNode, i: *const *const c_char, o: *const *const c_char, fp: *mut c_void) -> c_int;
    fn Cudd_zddPrintCover(dd: *mut DdManager, node: *mut DdNode) -> c_int;
    fn Cudd_EnableReorderingReporting(dd: *mut DdManager) -> c_int;
    fn Cudd_DisableReorderingReporting(dd: *mut DdManager) -> c_int;
    fn Cudd_ReorderingReporting(dd: *mut DdManager) -> c_int;
    fn Cudd_PrintGroupedOrder(dd: *mut DdManager, s: *const c_char, data: *mut c_void) -> c_int;
    fn Cudd_StdPreReordHook(dd: *mut DdManager, s: *const c_char, data: *mut c_void) -> c_int;
    fn Cudd_StdPostReordHook(dd: *mut DdManager, s: *const c_char, data: *mut c_void) -> c_int;
    fn Dddmp_cuddBddStorePrefix(
        dd: *mut DdManager,
        n: c_int,
        f: *mut DdNode,
        i: *mut *mut c_char,
        o: *mut *mut c_char,
        model: *mut c_char,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddBddArrayStorePrefix(
        dd: *mut DdManager,
        n: c_int,
        f: *mut *mut DdNode,
        i: *mut *mut c_char,
        o: *mut *mut c_char,
        model: *mut c_char,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddBddStoreBlif(
        dd: *mut DdManager,
        n: c_int,
        f: *mut DdNode,
        i: *mut *mut c_char,
        o: *mut *mut c_char,
        model: *mut c_char,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddBddArrayStoreBlif(
        dd: *mut DdManager,
        n: c_int,
        f: *mut *mut DdNode,
        i: *mut *mut c_char,
        o: *mut *mut c_char,
        model: *mut c_char,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddBddStoreSmv(
        dd: *mut DdManager,
        n: c_int,
        f: *mut DdNode,
        i: *mut *mut c_char,
        o: *mut *mut c_char,
        model: *mut c_char,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddBddArrayStoreSmv(
        dd: *mut DdManager,
        n: c_int,
        f: *mut *mut DdNode,
        i: *mut *mut c_char,
        o: *mut *mut c_char,
        model: *mut c_char,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_Text2Bin(filein: *mut c_char, fileout: *mut c_char) -> c_int;
    fn Dddmp_Bin2Text(filein: *mut c_char, fileout: *mut c_char) -> c_int;
    fn Dddmp_cuddBddArrayStoreCnf(
        dd: *mut DdManager,
        f: *mut *mut DdNode,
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
        dd: *mut DdManager,
        rm: c_int,
        rootnames: *mut *mut c_char,
        m: c_int,
        names: *mut *mut c_char,
        aux: *mut c_int,
        compose: *mut c_int,
        mode: c_int,
        file: *mut c_char,
        fp: *mut c_void,
        roots: *mut *mut *mut DdNode,
        n_roots: *mut c_int,
    ) -> c_int;
    fn Dddmp_cuddHeaderLoadCnf(
        n_vars: *mut c_int,
        nsuppvars: *mut c_int,
        supp_var_names: *mut *mut *mut c_char,
        ordered_var_names: *mut *mut *mut c_char,
        var_ids: *mut *mut c_int,
        compose_ids: *mut *mut c_int,
        aux_ids: *mut *mut c_int,
        n_roots: *mut c_int,
        file: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn free(p: *mut c_void);
}

/// Owned C strings and a `char **` over them.
struct CStrs {
    _owned: Vec<CString>,
    ptrs: Vec<*mut c_char>,
}

impl CStrs {
    fn new(v: Option<&[String]>) -> Option<CStrs> {
        let owned: Vec<CString> = v?.iter().map(|s| CString::new(s.as_str()).expect("no NUL")).collect();
        let ptrs = owned.iter().map(|c| c.as_ptr() as *mut c_char).collect();
        Some(CStrs { _owned: owned, ptrs })
    }
}

fn cstrs_ptr(c: &mut Option<CStrs>) -> *mut *mut c_char {
    c.as_mut().map_or(std::ptr::null_mut(), |c| c.ptrs.as_mut_ptr())
}

/// Copies `k` referenced nodes out of a malloc'ed array and frees the array.
///
/// # Safety
/// `p` is NULL or a malloc'ed array of at least `k` nodes.
unsafe fn take_nodes(c: &CImpl, p: *mut *mut DdNode, k: usize) -> Vec<CNode> {
    if p.is_null() {
        return Vec::new();
    }
    // SAFETY: per the contract.
    let v = (0..k).filter_map(|i| c.adopt(unsafe { *p.add(i) })).collect();
    // SAFETY: per the contract.
    unsafe { free(p as *mut c_void) };
    v
}

/// Copies and frees a malloc'ed int array.
///
/// # Safety
/// `p` is NULL or a malloc'ed array of at least `k` ints.
unsafe fn take_ints(p: *mut c_int, k: usize) -> Vec<usize> {
    if p.is_null() {
        return Vec::new();
    }
    // SAFETY: per the contract.
    let v = (0..k).map(|i| unsafe { *p.add(i) } as usize).collect();
    // SAFETY: per the contract.
    unsafe { free(p as *mut c_void) };
    v
}

/// Frees a malloc'ed array of `k` malloc'ed strings.
///
/// # Safety
/// `p` is NULL or such an array.
unsafe fn free_strings(p: *mut *mut c_char, k: usize) {
    if p.is_null() {
        return;
    }
    for i in 0..k {
        // SAFETY: per the contract.
        unsafe { free(*p.add(i) as *mut c_void) };
    }
    // SAFETY: per the contract.
    unsafe { free(p as *mut c_void) };
}

fn path_cstring(p: &std::path::Path) -> CString {
    CString::new(p.to_str().expect("UTF-8 path")).expect("no NUL")
}

impl CImpl {
    fn c_add_read(&mut self, data: &[u8], b: [i32; 4], harwell: bool) -> ReadResult<CNode> {
        let inp = MemFile::reader(data);
        let mut e: *mut DdNode = std::ptr::null_mut();
        let (mut x, mut y, mut xn, mut yn): (*mut *mut DdNode, *mut *mut DdNode, *mut *mut DdNode, *mut *mut DdNode) =
            (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        let (mut nx, mut ny, mut m, mut n) = (0, 0, -1, -1);
        // SAFETY: valid manager, stream and out-pointers; the arrays start NULL (C
        // reallocates them).
        let ret = unsafe {
            if harwell {
                Cudd_addHarwell(inp.fp, self.dd, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, b[0], b[1], b[2], b[3], 0)
            } else {
                Cudd_addRead(inp.fp, self.dd, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, b[0], b[1], b[2], b[3])
            }
        };
        // SAFETY: on return the arrays hold nx / ny referenced nodes (or are NULL).
        let (xv, yv, xnv, ynv) = unsafe {
            (
                take_nodes(self, x, nx.max(0) as usize),
                take_nodes(self, y, ny.max(0) as usize),
                take_nodes(self, xn, nx.max(0) as usize),
                take_nodes(self, yn, ny.max(0) as usize),
            )
        };
        let e = if ret == 1 { self.adopt(e) } else { None };
        self.after_new_vars();
        ReadResult { ret, e, dims: (nx, ny, m, n), x: xv, y: yv, xn: xnv, yn: ynv }
    }

    fn after_new_vars(&mut self) {
        // SAFETY: valid manager.
        let n = unsafe { Cudd_ReadSize(self.dd) } as usize;
        self.set_n(n);
    }
}

impl ExtraOps for CImpl {
    fn capture_stdout<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> (R, String) {
        let out = MemFile::writer();
        // SAFETY: valid manager and stream; restored before the stream is closed.
        unsafe { Cudd_SetStdout(self.dd, out.fp) };
        let r = f(self);
        let text = out.text();
        // SAFETY: as above.
        unsafe { Cudd_SetStdout(self.dd, self.devnull()) };
        (r, text)
    }
    fn add_read(&mut self, data: &[u8], b: [i32; 4]) -> ReadResult<CNode> {
        self.c_add_read(data, b, false)
    }
    fn add_harwell(&mut self, data: &[u8], b: [i32; 4]) -> ReadResult<CNode> {
        self.c_add_read(data, b, true)
    }
    fn bdd_read(&mut self, data: &[u8], b: [i32; 4]) -> ReadResult<CNode> {
        let inp = MemFile::reader(data);
        let mut e: *mut DdNode = std::ptr::null_mut();
        let (mut x, mut y): (*mut *mut DdNode, *mut *mut DdNode) = (std::ptr::null_mut(), std::ptr::null_mut());
        let (mut nx, mut ny, mut m, mut n) = (0, 0, -1, -1);
        // SAFETY: as in add_read.
        let ret = unsafe { Cudd_bddRead(inp.fp, self.dd, &mut e, &mut x, &mut y, &mut nx, &mut ny, &mut m, &mut n, b[0], b[1], b[2], b[3]) };
        // SAFETY: as in add_read.
        let (xv, yv) = unsafe { (take_nodes(self, x, nx.max(0) as usize), take_nodes(self, y, ny.max(0) as usize)) };
        let e = if ret == 1 { self.adopt(e) } else { None };
        self.after_new_vars();
        ReadResult { ret, e, dims: (nx, ny, m, n), x: xv, y: yv, xn: Vec::new(), yn: Vec::new() }
    }
    fn dump_da_vinci(&mut self, fs: &[CNode], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String) {
        let out = MemFile::writer();
        let (i, o) = (CStrs::new(inames), CStrs::new(onames));
        let ip = i.as_ref().map_or(std::ptr::null(), |c| c.ptrs.as_ptr() as *const *const c_char);
        let op = o.as_ref().map_or(std::ptr::null(), |c| c.ptrs.as_ptr() as *const *const c_char);
        let mut v: Vec<*mut DdNode> = fs.iter().map(|h| h.0).collect();
        // SAFETY: live manager and nodes; name arrays cover the variables / outputs or are
        // NULL; open stream.
        let r = unsafe { Cudd_DumpDaVinci(self.dd, v.len() as c_int, v.as_mut_ptr(), ip, op, out.fp) };
        (r, out.text())
    }
    fn zdd_print_cover(&mut self, z: CNode) -> (i32, String) {
        // SAFETY: live node.
        self.capture_stdout(|c| unsafe { Cudd_zddPrintCover(c.dd, z.0) })
    }
    fn enable_reordering_reporting(&mut self) -> i32 {
        // SAFETY: valid manager.
        unsafe { Cudd_EnableReorderingReporting(self.dd) }
    }
    fn disable_reordering_reporting(&mut self) -> i32 {
        // SAFETY: valid manager.
        unsafe { Cudd_DisableReorderingReporting(self.dd) }
    }
    fn reordering_reporting(&mut self) -> i32 {
        // SAFETY: valid manager.
        unsafe { Cudd_ReorderingReporting(self.dd) }
    }
    fn std_pre_reord_hook(&mut self, kind: &str, method: usize) -> i32 {
        let k = CString::new(kind).expect("no NUL");
        // SAFETY: valid manager and string; the method travels in the pointer argument.
        unsafe { Cudd_StdPreReordHook(self.dd, k.as_ptr(), method as *mut c_void) }
    }
    fn std_post_reord_hook(&mut self, kind: &str) -> i32 {
        let k = CString::new(kind).expect("no NUL");
        // SAFETY: valid manager and string; the start time is 0.
        unsafe { Cudd_StdPostReordHook(self.dd, k.as_ptr(), std::ptr::null_mut()) }
    }
    fn print_grouped_order(&mut self) -> (i32, String) {
        // SAFETY: valid manager; the hook ignores its data argument.
        self.capture_stdout(|c| unsafe { Cudd_PrintGroupedOrder(c.dd, c"BDD".as_ptr(), std::ptr::null_mut()) })
    }
    fn read_node_count(&mut self) -> i64 {
        // SAFETY: valid manager.
        unsafe { Cudd_ReadNodeCount(self.dd) as i64 }
    }
    fn zdd_read_node_count(&mut self) -> i64 {
        // SAFETY: valid manager.
        unsafe { Cudd_zddReadNodeCount(self.dd) as i64 }
    }
    fn store_misc(&mut self, fmt: MiscFormat, array: bool, fs: &[CNode], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String) {
        let out = MemFile::writer();
        let (mut i, mut o) = (CStrs::new(inames), CStrs::new(onames));
        let (ip, op) = (cstrs_ptr(&mut i), cstrs_ptr(&mut o));
        let mut v: Vec<*mut DdNode> = fs.iter().map(|h| h.0).collect();
        let (dd, k, fp, null) = (self.dd, v.len() as c_int, out.fp, std::ptr::null_mut());
        let fv = v.as_mut_ptr();
        // SAFETY: live manager and nodes; name arrays cover the variables / roots or are
        // NULL; open stream.
        let r = unsafe {
            match (fmt, array) {
                (MiscFormat::Prefix, false) => Dddmp_cuddBddStorePrefix(dd, 1, *fv, ip, op, null, null, fp),
                (MiscFormat::Prefix, true) => Dddmp_cuddBddArrayStorePrefix(dd, k, fv, ip, op, null, null, fp),
                (MiscFormat::Blif, false) => Dddmp_cuddBddStoreBlif(dd, 1, *fv, ip, op, null, null, fp),
                (MiscFormat::Blif, true) => Dddmp_cuddBddArrayStoreBlif(dd, k, fv, ip, op, null, null, fp),
                (MiscFormat::Smv, false) => Dddmp_cuddBddStoreSmv(dd, 1, *fv, ip, op, null, null, fp),
                (MiscFormat::Smv, true) => Dddmp_cuddBddArrayStoreSmv(dd, k, fv, ip, op, null, null, fp),
            }
        };
        (r, out.text())
    }
    fn convert(&mut self, data: &[u8], to_binary: bool) -> (i32, Vec<u8>) {
        let (pin, pout) = (scratch_file("c-in"), scratch_file("c-out"));
        std::fs::write(&pin, data).expect("write the input file");
        let (cin, cout) = (path_cstring(&pin), path_cstring(&pout));
        // SAFETY: NUL-terminated file names; the functions only read them.
        let r = unsafe {
            if to_binary {
                Dddmp_Text2Bin(cin.as_ptr() as *mut c_char, cout.as_ptr() as *mut c_char)
            } else {
                Dddmp_Bin2Text(cin.as_ptr() as *mut c_char, cout.as_ptr() as *mut c_char)
            }
        };
        (r, std::fs::read(&pout).unwrap_or_default())
    }
    fn array_store_cnf(&mut self, fs: &[CNode], mode: usize, bdd_ids: &[i32], cnf_ids: &[i32], id_initial: i32) -> (i32, Vec<u8>) {
        let out = MemFile::writer();
        let (mut b, mut c) = (bdd_ids.to_vec(), cnf_ids.to_vec());
        let mut v: Vec<*mut DdNode> = fs.iter().map(|h| h.0).collect();
        let (mut cl, mut nv) = (-1, -1);
        let null = std::ptr::null_mut();
        // SAFETY: live manager and nodes; id arrays of ReadSize entries; open stream.
        let r = unsafe {
            Dddmp_cuddBddArrayStoreCnf(
                self.dd,
                v.as_mut_ptr(),
                v.len() as c_int,
                mode as c_int,
                0,
                null,
                b.as_mut_ptr(),
                std::ptr::null_mut(),
                c.as_mut_ptr(),
                id_initial,
                -1,
                -1,
                std::ptr::null_mut(),
                out.fp,
                &mut cl,
                &mut nv,
            )
        };
        (r, out.contents())
    }
    fn array_load_cnf(&mut self, data: &[u8], mode: usize) -> (i32, Option<Vec<CNode>>, i32) {
        let inp = MemFile::reader(data);
        let mut roots: *mut *mut DdNode = std::ptr::null_mut();
        let mut nr: c_int = 0;
        let null = std::ptr::null_mut();
        // SAFETY: live manager; out-pointers valid; open stream.
        let r = unsafe {
            Dddmp_cuddBddArrayLoadCnf(self.dd, 1, null, 0, null, std::ptr::null_mut(), std::ptr::null_mut(), mode as c_int, std::ptr::null_mut(), inp.fp, &mut roots, &mut nr)
        };
        let v = if roots.is_null() {
            None
        } else {
            // SAFETY: `roots` holds nr referenced nodes (malloc'ed array).
            Some(unsafe { take_nodes(self, roots, nr.max(0) as usize) })
        };
        self.after_new_vars();
        (r, v, nr)
    }
    fn header_load_cnf(&mut self, data: &[u8]) -> Option<CnfHeader> {
        let inp = MemFile::reader(data);
        let (mut nv, mut ns, mut nr) = (0, 0, 0);
        let mut supp: *mut *mut c_char = std::ptr::null_mut();
        let mut ord: *mut *mut c_char = std::ptr::null_mut();
        let (mut ids, mut comp, mut aux): (*mut c_int, *mut c_int, *mut c_int) =
            (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: out-pointers are valid; open stream.
        let r = unsafe {
            Dddmp_cuddHeaderLoadCnf(&mut nv, &mut ns, &mut supp, &mut ord, &mut ids, &mut comp, &mut aux, &mut nr, std::ptr::null_mut(), inp.fp)
        };
        // SAFETY: arrays returned by dddmp (nsuppvars entries; ordered names: nVars).
        let var_ids = unsafe {
            free_strings(supp, ns.max(0) as usize);
            free_strings(ord, nv.max(0) as usize);
            take_ints(comp, ns.max(0) as usize);
            take_ints(aux, ns.max(0) as usize);
            take_ints(ids, ns.max(0) as usize)
        };
        (r == 1).then_some((nv as usize, ns as usize, var_ids, nr as usize))
    }
}

// ---------------------------------------------------------------------------
// Checks
// ---------------------------------------------------------------------------

/// The checks of this category.
pub fn checks<I: ExtraOps>() -> Vec<Check> {
    vec![
        ("add_read", check_add_read::<I>),
        ("bdd_read", check_bdd_read::<I>),
        ("add_harwell", check_add_harwell::<I>),
        ("dump_da_vinci", check_da_vinci::<I>),
        ("zdd_print_cover", check_zdd_print_cover::<I>),
        ("reordering_reporting", check_reporting_flag::<I>),
        ("reorder_report", check_reorder_report::<I>),
        ("reorder_report@zdd", check_reorder_report_zdd::<I>),
        ("std_reord_hooks", check_std_hooks::<I>),
        ("print_grouped_order", check_print_grouped_order::<I>),
        ("dddmp_store_prefix", |c, s| check_store_misc::<I>(c, s, MiscFormat::Prefix)),
        ("dddmp_store_blif", |c, s| check_store_misc::<I>(c, s, MiscFormat::Blif)),
        ("dddmp_store_smv", |c, s| check_store_misc::<I>(c, s, MiscFormat::Smv)),
        ("dddmp_convert", check_convert::<I>),
        ("dddmp_array_load_cnf", |c, s| check_array_load_cnf::<I>(c, s, false)),
        ("dddmp_header_load_cnf", check_header_load_cnf::<I>),
    ]
}

/// The checks that crash C (run in a child process by the tests).
pub fn crashing_checks<I: ExtraOps>() -> Vec<Check> {
    vec![("dddmp_array_load_cnf@multi", |c, s| check_array_load_cnf::<I>(c, s, true))]
}

/// A random variable layout `(bx, sx, by, sy)` for at most 3 row and 3 column bits.
fn layout(r: &mut Rng) -> [i32; 4] {
    match r.below(3) {
        0 => [0, 2, 1, 2], // interleaved
        1 => [0, 1, 3, 1], // rows first
        _ => [3, 1, 0, 1], // columns first
    }
}

/// Random matrix dimensions and distinct positions (at most `k`).
fn positions(r: &mut Rng, k: usize) -> (usize, usize, Vec<(usize, usize)>) {
    let (m, n) = (1 + r.below(8) as usize, 1 + r.below(8) as usize);
    let mut ps: Vec<(usize, usize)> = Vec::new();
    for _ in 0..r.below(k as u64 + 1) {
        let p = (r.below(m as u64) as usize, r.below(n as u64) as usize);
        if !ps.contains(&p) {
            ps.push(p);
        }
    }
    (m, n, ps)
}

fn check_add_read<I: ExtraOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_read", 0, 4, |_| 0, |_, r, st, tag| {
        let b = layout(r);
        let (m, n, ps) = positions(r, 12);
        let vals = [1.0, -2.25, 0.5, 3.0, 7.75, -1.0];
        let entries: Vec<(usize, usize, f64)> = ps.iter().map(|&(i, j)| (i, j, vals[r.below(6) as usize])).collect();
        let mut text = format!("{m} {n}\n");
        for (i, j, v) in &entries {
            text += &format!("{i} {j} {v}\n");
        }
        let pre = r.below(7) as usize; // variables that already exist
        let mut d = I::new(pre, 0);
        let res = d.add_read(text.as_bytes(), b);
        let (kx, ky) = (s::index_bits(m), s::index_bits(n));
        let xs = s::read_var_indices(kx, b[0] as usize, b[1] as usize);
        let ys = s::read_var_indices(ky, b[2] as usize, b[3] as usize);
        let size = d.nvars();
        let got = res.e.map(|e| d.add_to_fn(e));
        let want = s::add_read(size, &entries, &xs, &ys, 0.0);
        let vars_ok = res.x.iter().zip(&xs).chain(res.y.iter().zip(&ys)).all(|(&h, &v)| d.add_to_fn(h) == AddFn::var(size, v))
            && res.xn.iter().zip(&xs).chain(res.yn.iter().zip(&ys)).all(|(&h, &v)| d.add_to_fn(h) == AddFn::var(size, v).map(|x| 1.0 - x));
        let ok = res.ret == 1
            && res.dims == (kx as i32, ky as i32, m as i32, n as i32)
            && (res.x.len(), res.y.len(), res.xn.len(), res.yn.len()) == (kx, ky, kx, ky)
            && vars_ok
            && got.as_ref() == Some(&want);
        st.record("add_read", ok, || {
            format!(
                "{tag} layout {b:?}, {pre} vars before: ret={} (nx,ny,m,n)={:?} want {:?}; ADD {:?} want {:?}; input {text:?}",
                res.ret,
                res.dims,
                (kx, ky, m, n),
                got.map(|g| g.values().to_vec()),
                want.values()
            )
        });
    });
}

/// A Harwell-Boeing `RUA` file (no right-hand side) for a matrix given by its entries,
/// 1-based in the file, columns in order.
fn harwell_text(m: usize, n: usize, entries: &[(usize, usize, f64)]) -> String {
    let mut cols: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
    for &(i, j, v) in entries {
        cols[j].push((i, v));
    }
    let mut ptr = vec![1usize];
    for c in &cols {
        ptr.push(ptr.last().copied().unwrap_or(1) + c.len());
    }
    let nnz = entries.len();
    let join = |v: Vec<String>| v.join(" ");
    let ptrs = join(ptr.iter().map(|p| p.to_string()).collect());
    let rows = join(cols.iter().flatten().map(|(i, _)| (i + 1).to_string()).collect());
    let vals = join(cols.iter().flatten().map(|(_, v)| v.to_string()).collect());
    format!(
        "{:<72}{:<8}\n{:>14}{:>14}{:>14}{:>14}{:>14}\n{:<14}{:>14}{:>14}{:>14}{:>14}\n{:<16}{:<16}{:<20}\n{ptrs}\n{rows}\n{vals}\n",
        "spec-vs-c test matrix",
        "SPECVSC",
        3,
        1,
        1,
        1,
        0,
        "RUA",
        m,
        n,
        nnz,
        0,
        "(16I5)",
        "(16I5)",
        "(5E16.8)"
    )
}

fn check_add_harwell<I: ExtraOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_harwell", 0, 4, |_| 0, |_, r, st, tag| {
        // the documented order x[0] y[0] x[1] y[1] ..., or another layout
        let b = if r.chance(0.5) { [0, 2, 1, 2] } else { layout(r) };
        let (m, n, ps) = positions(r, 12);
        let vals = [1.0, -2.25, 0.5, 3.0, 7.75, -1.0];
        let entries: Vec<(usize, usize, f64)> = ps.iter().map(|&(i, j)| (i, j, vals[r.below(6) as usize])).collect();
        let text = harwell_text(m, n, &entries);
        let pre = r.below(7) as usize;
        let mut d = I::new(pre, 0);
        let res = d.add_harwell(text.as_bytes(), b);
        let (kx, ky) = (s::index_bits(m), s::index_bits(n));
        let xs = s::read_var_indices(kx, b[0] as usize, b[1] as usize);
        let ys = s::read_var_indices(ky, b[2] as usize, b[3] as usize);
        let size = d.nvars();
        let got = res.e.map(|e| d.add_to_fn(e));
        let want = s::add_harwell(size, &entries, &xs, &ys);
        let ok = res.ret == 1 && res.dims == (kx as i32, ky as i32, m as i32, n as i32) && got.as_ref() == Some(&want);
        st.record("add_harwell", ok, || {
            format!(
                "{tag} layout {b:?}, {pre} vars before: ret={} (nx,ny,m,n)={:?} want {:?}; ADD {:?} want {:?}; input {text:?}",
                res.ret,
                res.dims,
                (kx, ky, m, n),
                got.map(|g| g.values().to_vec()),
                want.values()
            )
        });
    });
}

fn check_bdd_read<I: ExtraOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_read", 0, 4, |_| 0, |_, r, st, tag| {
        let b = layout(r);
        let (m, n, arcs) = positions(r, 12);
        let mut text = format!("{m} {n}\n");
        for (i, j) in &arcs {
            text += &format!("{i} {j}\n");
        }
        let pre = r.below(7) as usize;
        let mut d = I::new(pre, 0);
        let res = d.bdd_read(text.as_bytes(), b);
        let (kx, ky) = (s::index_bits(m), s::index_bits(n));
        let xs = s::read_var_indices(kx, b[0] as usize, b[1] as usize);
        let ys = s::read_var_indices(ky, b[2] as usize, b[3] as usize);
        let size = d.nvars();
        let got = res.e.map(|e| d.bdd_to_tt(e));
        let want = s::bdd_read(size, &arcs, &xs, &ys);
        let vars_ok = res.x.iter().zip(&xs).chain(res.y.iter().zip(&ys)).all(|(&h, &v)| d.bdd_to_tt(h) == Tt::var(size, v));
        let ok = res.ret == 1
            && res.dims == (kx as i32, ky as i32, m as i32, n as i32)
            && (res.x.len(), res.y.len()) == (kx, ky)
            && vars_ok
            && got.as_ref() == Some(&want);
        st.record("bdd_read", ok, || {
            format!(
                "{tag} layout {b:?}, {pre} vars before: ret={} (nx,ny,m,n)={:?} want {:?}; BDD {got:?} want {want:?}; input {text:?}",
                res.ret,
                res.dims,
                (kx, ky, m, n)
            )
        });
    });
}

fn maybe_inames(r: &mut Rng, n: usize) -> Option<Vec<String>> {
    r.chance(0.5).then(|| (0..n).map(|i| format!("v{i}_")).collect())
}

fn maybe_onames(r: &mut Rng, k: usize) -> Option<Vec<String>> {
    r.chance(0.5).then(|| (0..k).map(|i| format!("out{i}")).collect())
}

/// Random BDDs (1 to 3) and their truth tables.
fn random_bdds<I: DdImpl>(d: &mut I, r: &mut Rng) -> (Vec<I::Bdd>, Vec<Tt>) {
    let n = d.nvars();
    let k = 1 + r.below(3) as usize;
    let tts: Vec<Tt> = (0..k).map(|_| gen::tt(r, n)).collect();
    (tts.iter().map(|t| d.bdd_from_tt(t)).collect(), tts)
}

fn check_da_vinci<I: ExtraOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "dump_da_vinci", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let (hs, tts) = random_bdds(d, r);
        let (inames, onames) = (maybe_inames(r, n), maybe_onames(r, hs.len()));
        let (ret, text) = d.dump_da_vinci(&hs, inames.as_deref(), onames.as_deref());
        let var = |s: &str| -> Option<usize> {
            let i = match &inames {
                Some(v) => v.iter().position(|x| x == s)?,
                None => s.parse().ok()?,
            };
            (i < n).then_some(i)
        };
        let want_names: Vec<String> = onames.clone().unwrap_or_else(|| (0..hs.len()).map(|i| format!("f{i}")).collect());
        let got = s::davinci_functions(&text, n, &var);
        let ok = ret == 1
            && got.as_ref().is_some_and(|g| g.iter().map(|x| &x.0).eq(want_names.iter()) && g.iter().map(|x| &x.1).eq(tts.iter()));
        st.record("dump_da_vinci", ok, || format!("{tag} fs={tts:?} inames={inames:?} onames={onames:?} ret={ret}: read back {got:?}; text {text:?}"));
    });
}

fn check_zdd_print_cover<I: ExtraOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_print_cover", 0, cfg.nmax.min(5), |n| 2 * n, |d, r, st, tag| {
        let n = d.nvars();
        // a random set of cubes over n variables, encoded with two ZDD variables each
        let mut sets: Vec<u32> = Vec::new();
        for _ in 0..r.below(6) {
            let mut s = 0u32;
            for i in 0..n {
                match r.below(3) {
                    0 => s |= 1 << (2 * i),
                    1 => s |= 1 << (2 * i + 1),
                    _ => {}
                }
            }
            sets.push(s);
        }
        let fam = Family::from_sets(2 * n, sets);
        let z = d.zdd_from_family(&fam);
        let (ret, text) = d.zdd_print_cover(z);
        let ps = spec::io::parse_products(&text, n);
        let ok = ret == 1 && ps.as_ref().is_some_and(|p| s::zdd_print_cover_ok(&fam, p));
        st.record("zdd_print_cover", ok, || format!("{tag} n={n} cubes={:?} ret={ret}: {text:?}", s::cover_cubes(&fam).map(|v| v.iter().map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>())));
    });
}

fn check_reporting_flag<I: ExtraOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "reordering_reporting", 0, 0, |_| 0, |_, r, st, tag| {
        let mut d = I::new(2, 0);
        let mut calls: Vec<bool> = Vec::new();
        let mut rets: Vec<i32> = Vec::new();
        let mut ok = d.reordering_reporting() == 0;
        for _ in 0..r.below(5) {
            let on = r.chance(0.5);
            // repeated enables and a disable without enable are undocumented (X-5): alternate
            if calls.last() == Some(&on) || (calls.is_empty() && !on) {
                continue;
            }
            calls.push(on);
            rets.push(if on { d.enable_reordering_reporting() } else { d.disable_reordering_reporting() });
            ok &= d.reordering_reporting() == i32::from(s::reordering_reporting(&calls));
        }
        ok &= rets.iter().all(|&x| x == 1);
        st.record("reordering_reporting", ok, || format!("{tag} calls {calls:?} returned {rets:?}, now {}", d.reordering_reporting()));
    });
}

/// The BDD reordering methods the report names (`CUDD_REORDER_RANDOM` ..
/// `CUDD_REORDER_EXACT`).
const REPORT_METHODS: std::ops::RangeInclusive<usize> = 2..=21;

fn check_reorder_report<I: ExtraOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "reorder_report", 1, cfg.nmax.min(6), |_| 0, |_, r, st, tag| {
        let n = 1 + r.below(6) as usize;
        let mut d = I::new(n, 0);
        let (hs, tts) = random_bdds(&mut d, r);
        let method = r.below(*REPORT_METHODS.end() as u64 - 1) as usize + 2;
        let quiet = r.chance(0.2);
        if !quiet {
            d.enable_reordering_reporting();
        }
        let before = d.read_node_count();
        let (ret, text) = d.capture_stdout(|d| d.reduce_heap(method, 0));
        let after = d.read_node_count();
        let kept = hs.iter().zip(&tts).all(|(&h, t)| d.bdd_to_tt(h) == *t);
        let rep = s::parse_report(&text);
        let ok = ret == 1
            && kept
            && if quiet { text.is_empty() } else { rep.as_ref().is_some_and(|x| s::report_ok(x, "BDD", method, before, after)) };
        st.record("reorder_report", ok, || {
            format!("{tag} n={n} method {method} reporting={}: ret={ret} counts {before} -> {after}; printed {text:?}", !quiet)
        });
    });
}

fn check_reorder_report_zdd<I: ExtraOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "reorder_report@zdd", 1, cfg.nmax.min(6), |n| n, |_, r, st, tag| {
        let nz = 1 + r.below(6) as usize;
        let mut d = I::new(0, nz);
        let fam = gen::family(r, nz);
        let z = d.zdd_from_family(&fam);
        let method = [4usize, 5, 2, 3][r.below(4) as usize]; // methods Cudd_zddReduceHeap documents
        d.enable_reordering_reporting();
        let before = d.zdd_read_node_count();
        let (ret, text) = d.capture_stdout(|d| d.zdd_reduce_heap(method, 0));
        let after = d.zdd_read_node_count();
        let kept = d.zdd_to_family(z) == fam;
        let rep = s::parse_report(&text);
        let ok = ret == 1 && kept && rep.as_ref().is_some_and(|x| s::report_ok(x, "ZDD", method, before, after));
        st.record("reorder_report@zdd", ok, || format!("{tag} nz={nz} method {method}: ret={ret} counts {before} -> {after}; printed {text:?}"));
    });
}

fn check_std_hooks<I: ExtraOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "std_reord_hooks", 1, cfg.nmax.min(6), |n| n, |d, r, st, tag| {
        let _ = random_bdds(d, r);
        let kind = if r.chance(0.5) { "BDD" } else { "ZDD" };
        let method = r.below(*REPORT_METHODS.end() as u64 - 1) as usize + 2;
        let count = if kind == "BDD" { d.read_node_count() } else { d.zdd_read_node_count() };
        let (rets, text) = d.capture_stdout(|d| (d.std_pre_reord_hook(kind, method), d.std_post_reord_hook(kind)));
        let rep = s::parse_report(&text);
        let ok = rets == (1, 1) && rep.as_ref().is_some_and(|x| s::report_ok(x, kind, method, count, count));
        st.record("std_reord_hooks", ok, || format!("{tag} {kind} method {method} count {count}: returned {rets:?}, printed {text:?}"));
    });
}

fn check_print_grouped_order<I: ExtraOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "print_grouped_order", 0, 4, |_| 0, |_, r, st, tag| {
        let n = 1 + r.below(6) as usize;
        let mut d = I::new(n, 0);
        let _ = random_bdds(&mut d, r);
        // disjoint groups of consecutive variables (identity order), some fixed
        let mut groups: Vec<(Vec<usize>, bool)> = Vec::new();
        let mut i = 0;
        while i < n {
            let size = 1 + r.below((n - i) as u64) as usize;
            if r.chance(0.5) {
                let fixed = r.chance(0.3);
                if d.make_tree_node(i, size, fixed) {
                    groups.push(((i..i + size).collect(), fixed));
                }
            }
            i += size;
        }
        let sifted = r.chance(0.5) && d.reduce_heap(4, 0) == 1;
        let order = d.order();
        let (ret, text) = d.print_grouped_order();
        let g = s::parse_grouped_order(&text);
        let ok = ret == 1 && g.as_ref().is_some_and(|g| s::grouped_order_ok(g, &order, &groups));
        st.record("print_grouped_order", ok, || format!("{tag} n={n} groups {groups:?} sifted={sifted} order {order:?}: ret={ret} printed {text:?}"));
    });
}

fn check_store_misc<I: ExtraOps>(cfg: &Cfg, st: &mut Stats, fmt: MiscFormat) {
    let name = match fmt {
        MiscFormat::Prefix => "dddmp_store_prefix",
        MiscFormat::Blif => "dddmp_store_blif",
        MiscFormat::Smv => "dddmp_store_smv",
    };
    for_cases::<I>(cfg, st, name, 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let array = r.chance(0.5);
        let (mut hs, mut tts) = random_bdds(d, r);
        if !array {
            hs.truncate(1);
            tts.truncate(1);
        }
        let (inames, onames) = (maybe_inames(r, n), maybe_onames(r, hs.len()));
        let (ret, text) = d.store_misc(fmt, array, &hs, inames.as_deref(), onames.as_deref());
        let var = |s: &str| -> Option<usize> {
            match &inames {
                Some(v) => v.iter().position(|x| x == s),
                None => (0..n).find(|&i| s::dddmp_input_name(i) == s),
            }
        };
        let outs: Vec<String> = onames.clone().unwrap_or_else(|| (0..hs.len()).map(s::dddmp_output_name).collect());
        let (defs, syntax_ok) = match fmt {
            MiscFormat::Prefix => (s::prefix_functions(&text, n, &var), true),
            MiscFormat::Blif => {
                let b = spec::io::parse_blif(&text);
                let defs = b.map(|b| outs.iter().filter_map(|o| Some((o.clone(), b.function(o, n, &var)?))).collect());
                (defs, true)
            }
            MiscFormat::Smv => match s::smv_functions(&text, n, &var) {
                Some((d, t)) => (Some(d), t),
                None => (None, true),
            },
        };
        let ok = ret == 1 && defs.as_ref().is_some_and(|m| s::dddmp_store_ok(m, &tts, &outs));
        let msg = || format!("{tag} array={array} fs={tts:?} inames={inames:?} onames={onames:?} ret={ret}; text {text:?}");
        st.record(&format!("{name}{}", if array { "@array" } else { "" }), ok, msg);
        if fmt == MiscFormat::Smv {
            st.record("dddmp_store_smv@syntax", syntax_ok, msg);
        }
    });
}

fn check_convert<I: ExtraOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "dddmp_convert", 1, cfg.nmax.min(6), |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let (hs, tts) = random_bdds(d, r);
        let to_binary = r.chance(0.5);
        let name = if to_binary { "dddmp_text2bin" } else { "dddmp_bin2text" };
        let (sret, data) = d.bdd_store(&hs, &StoreArgs { binary: !to_binary, array: true, ..StoreArgs::default() });
        let (ret, out) = d.convert(&data, to_binary);
        let mut d2 = I::new(n, 0);
        let loaded = d2.bdd_load(&out, &Match::Ids, true);
        let got: Option<Vec<Tt>> = loaded.as_ref().map(|v| v.iter().map(|&h| d2.bdd_to_tt(h)).collect());
        let ok = sret == 1 && ret == 1 && got.as_ref().is_some_and(|g| s::convert_ok(&tts, g, s::header_mode(&out), to_binary));
        st.record(name, ok, || {
            format!("{tag} fs={tts:?} store={sret} convert={ret}: loaded {got:?}, header mode {:?}; output {:?}", s::header_mode(&out), String::from_utf8_lossy(&out))
        });
    });
}

/// `Dddmp_cuddBddArrayLoadCnf` of a file written by `Dddmp_cuddBddArrayStoreCnf`: one
/// root, or (`multi`, run in a child process because C crashes) two or three roots.
fn check_array_load_cnf<I: ExtraOps>(cfg: &Cfg, st: &mut Stats, multi: bool) {
    for lmode in 1..3 {
        let name = format!("dddmp_array_load_cnf@{}mode{lmode}", if multi { "multi_" } else { "" });
        for_cases::<I>(cfg, st, &name, 0, 4, |_| 0, |_, r, st, tag| {
            let n = 1 + r.below(4) as usize;
            let mut d = I::new(n, 0);
            let k = if multi { 2 + r.below(2) as usize } else { 1 };
            let tts: Vec<Tt> = (0..k).map(|_| gen::tt_nonconst(r, n)).collect();
            let hs: Vec<I::Bdd> = tts.iter().map(|t| d.bdd_from_tt(t)).collect();
            // maxterm or best mode (node mode with these ids is checked by dddmp_store_cnf)
            let smode = 1 + r.below(2) as usize;
            let bdd_ids: Vec<i32> = (0..n as i32).collect();
            let cnf_of: Vec<i32> = (1..=n as i32).collect();
            let (sret, data) = d.array_store_cnf(&hs, smode, &bdd_ids, &cnf_of, n as i32 + 1);
            let mut d2 = I::new(n, 0);
            let (ret, roots, nr) = d2.array_load_cnf(&data, lmode);
            let size = d2.nvars();
            if size > spec::MAX_VARS {
                return; // too many auxiliary variables for truth tables
            }
            let aux: u32 = ((1u32 << size) - 1) & !((1u32 << n) - 1);
            let restrict = |g: &Tt| Tt::from_fn(n, |m| g.get(m));
            let got: Option<Vec<Tt>> = roots.as_ref().map(|v| v.iter().map(|&x| d2.bdd_to_tt(x)).collect());
            let ok = sret == 1
                && ret == 1
                && nr == k as i32
                && got.as_ref().is_some_and(|v| {
                    v.len() == k
                        && v.iter().zip(&tts).all(|(g, f)| {
                            if lmode == 2 {
                                g.support() & aux == 0 && restrict(g) == *f
                            } else {
                                restrict(&g.exists(aux)) == *f
                            }
                        })
                });
            st.record(&name, ok, || {
                format!("{tag} n={n} fs={tts:?} store mode {smode} ret {sret}, load mode {lmode}: ret={ret} nRoots={nr} roots={got:?}; file {:?}", String::from_utf8_lossy(&data))
            });
        });
    }
}

fn check_header_load_cnf<I: ExtraOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "dddmp_header_load_cnf", 0, 4, |_| 0, |_, r, st, tag| {
        let n = 1 + r.below(6) as usize;
        let mut d = I::new(n, 0);
        let k = 1 + r.below(3) as usize;
        let tts: Vec<Tt> = (0..k).map(|_| gen::tt_nonconst(r, n)).collect();
        let hs: Vec<I::Bdd> = tts.iter().map(|t| d.bdd_from_tt(t)).collect();
        let bdd_ids: Vec<i32> = (0..n as i32).collect();
        let cnf_of: Vec<i32> = (1..=n as i32).collect();
        let (sret, data) = d.array_store_cnf(&hs, 1 + r.below(2) as usize, &bdd_ids, &cnf_of, n as i32 + 1);
        let got = d.header_load_cnf(&data);
        let supports: Vec<u32> = tts.iter().map(|t| t.support()).collect();
        let h = spec::dddmp::header(0, n, &supports);
        let want: CnfHeader = (h.n_vars, h.nsuppvars, h.var_ids, h.n_roots);
        let ok = sret == 1 && got.as_ref() == Some(&want);
        st.record("dddmp_header_load_cnf", ok, || format!("{tag} fs={tts:?}: header {got:?}, want {want:?}"));
    });
}
