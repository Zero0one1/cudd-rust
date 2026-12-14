//! Adapters and checks for `spec::dddmp`: store/load of BDDs and ADDs (text and binary),
//! variable matching on load, the header, and the CNF store/load.
//!
//! Files never touch the file system: C writes to and reads from in-memory `FILE *`
//! streams ([`MemFile`]), the port to a `Vec<u8>` / [`cudd::dddmp::DddmpFile`].

use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_void};

use spec::dddmp as s;
use spec::{AddFn, Tt};

use crate::cfile::MemFile;
use crate::cimpl::{CImpl, CNode};
use crate::ffi::*;
use crate::gen::{self, Rng};
use crate::harness::{for_cases, Cfg, Check, Stats};
use crate::imp::DdImpl;
use crate::ops_order::OrderOps;

/// Variable matching on load (`Dddmp_VarMatchType`, with its extra argument).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Match {
    /// `DDDMP_VAR_MATCHIDS`.
    Ids,
    /// `DDDMP_VAR_MATCHPERMIDS`.
    PermIds,
    /// `DDDMP_VAR_MATCHAUXIDS` with `varmatchauxids`.
    AuxIds(Vec<i32>),
    /// `DDDMP_VAR_MATCHNAMES` with `varmatchnames`.
    Names(Vec<String>),
    /// `DDDMP_VAR_COMPOSEIDS` with `varcomposeids`.
    ComposeIds(Vec<i32>),
}

/// What a store writes besides the DDs.
#[derive(Clone, Debug, Default)]
pub struct StoreArgs {
    /// `varnames` (one per manager variable).
    pub varnames: Option<Vec<String>>,
    /// `auxids` (one per manager variable).
    pub auxids: Option<Vec<i32>>,
    /// `true`: binary (`DDDMP_MODE_BINARY`), else text.
    pub binary: bool,
    /// Use the array functions (`Dddmp_cudd*ArrayStore` / `*ArrayLoad`).
    pub array: bool,
}

/// `Dddmp_cuddHeaderLoad` results: `(ddType, nVars, nsuppvars, varIds, nRoots)`.
pub type HeaderFields = (i32, usize, usize, Vec<usize>, usize);

/// Operations of `spec::dddmp` an implementation provides.
pub trait DddmpOps: OrderOps {
    /// Stores BDDs (`roots.len() == 1` unless `args.array`); returns the status and file.
    fn bdd_store(&mut self, roots: &[Self::Bdd], args: &StoreArgs) -> (i32, Vec<u8>);
    /// Loads BDDs (mode `DDDMP_MODE_DEFAULT`); returns the roots (`None`: failure).
    fn bdd_load(&mut self, data: &[u8], m: &Match, array: bool) -> Option<Vec<Self::Bdd>>;
    /// Stores ADDs (text).
    fn add_store(&mut self, roots: &[Self::Add], args: &StoreArgs) -> (i32, Vec<u8>);
    /// Loads ADDs.
    fn add_load(&mut self, data: &[u8], m: &Match, array: bool) -> Option<Vec<Self::Add>>;
    /// `Dddmp_cuddHeaderLoad`.
    fn header_load(&mut self, data: &[u8]) -> Option<HeaderFields>;
    /// `Dddmp_cuddBddStoreCnf(f, mode, noHeader=0, varNames=NULL, bddIds, bddAuxIds=NULL,
    /// cnfIds, idInitial, edgeInTh=-1, pathLengthTh=-1)`: `(status, clauseN, varNewN, file)`.
    fn store_cnf(&mut self, f: Self::Bdd, mode: usize, bdd_ids: &[i32], cnf_ids: &[i32], id_initial: i32) -> (i32, i32, i32, Vec<u8>);
    /// `Dddmp_cuddBddLoadCnf(DDDMP_VAR_MATCHIDS, mode)`: `(status, roots, nRoots)`; the
    /// adapter then accepts the variables the load created.
    fn load_cnf(&mut self, data: &[u8], mode: usize) -> (i32, Option<Vec<Self::Bdd>>, i32);
    /// `Cudd_ReadSize`.
    fn read_size(&self) -> usize;
}

// ---------------------------------------------------------------------------
// C adapter
// ---------------------------------------------------------------------------

extern "C" {
    fn Dddmp_cuddBddStore(
        dd: *mut DdManager,
        ddname: *mut c_char,
        f: *mut DdNode,
        varnames: *mut *mut c_char,
        auxids: *mut c_int,
        mode: c_int,
        varinfo: c_int,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddBddArrayStore(
        dd: *mut DdManager,
        ddname: *mut c_char,
        n: c_int,
        f: *mut *mut DdNode,
        rootnames: *mut *mut c_char,
        varnames: *mut *mut c_char,
        auxids: *mut c_int,
        mode: c_int,
        varinfo: c_int,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddBddLoad(
        dd: *mut DdManager,
        m: c_int,
        names: *mut *mut c_char,
        aux: *mut c_int,
        compose: *mut c_int,
        mode: c_int,
        file: *mut c_char,
        fp: *mut c_void,
    ) -> *mut DdNode;
    fn Dddmp_cuddBddArrayLoad(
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
    ) -> c_int;
    fn Dddmp_cuddAddStore(
        dd: *mut DdManager,
        ddname: *mut c_char,
        f: *mut DdNode,
        varnames: *mut *mut c_char,
        auxids: *mut c_int,
        mode: c_int,
        varinfo: c_int,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddAddArrayStore(
        dd: *mut DdManager,
        ddname: *mut c_char,
        n: c_int,
        f: *mut *mut DdNode,
        rootnames: *mut *mut c_char,
        varnames: *mut *mut c_char,
        auxids: *mut c_int,
        mode: c_int,
        varinfo: c_int,
        fname: *mut c_char,
        fp: *mut c_void,
    ) -> c_int;
    fn Dddmp_cuddAddLoad(
        dd: *mut DdManager,
        m: c_int,
        names: *mut *mut c_char,
        aux: *mut c_int,
        compose: *mut c_int,
        mode: c_int,
        file: *mut c_char,
        fp: *mut c_void,
    ) -> *mut DdNode;
    fn Dddmp_cuddAddArrayLoad(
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
    ) -> c_int;
    fn Dddmp_cuddHeaderLoad(
        dd_type: *mut c_int,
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
    fn Dddmp_cuddBddStoreCnf(
        dd: *mut DdManager,
        f: *mut DdNode,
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
    fn Dddmp_cuddBddLoadCnf(
        dd: *mut DdManager,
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
    fn free(p: *mut c_void);
}

const MODE_TEXT: c_int = b'A' as c_int;
const MODE_BINARY: c_int = b'B' as c_int;
const MODE_DEFAULT: c_int = b'D' as c_int;
/// `DDDMP_VARIDS`.
const VARIDS: c_int = 0;

/// A C `char **` built from strings (kept alive by the owner).
struct CStrings {
    _owned: Vec<CString>,
    ptrs: Vec<*mut c_char>,
}

impl CStrings {
    fn new(v: &[String]) -> CStrings {
        let owned: Vec<CString> = v.iter().map(|s| CString::new(s.as_str()).expect("no NUL")).collect();
        let ptrs = owned.iter().map(|c| c.as_ptr() as *mut c_char).collect();
        CStrings { _owned: owned, ptrs }
    }
    fn ptr(&mut self) -> *mut *mut c_char {
        self.ptrs.as_mut_ptr()
    }
}

/// The C arguments of a match mode: `(mode, names, auxids, composeids)` plus owners.
struct CMatch {
    mode: c_int,
    names: Option<CStrings>,
    ints: Vec<c_int>,
}

impl CMatch {
    fn new(m: &Match) -> CMatch {
        match m {
            Match::Ids => CMatch { mode: 0, names: None, ints: Vec::new() },
            Match::PermIds => CMatch { mode: 1, names: None, ints: Vec::new() },
            Match::AuxIds(a) => CMatch { mode: 2, names: None, ints: a.clone() },
            Match::Names(n) => CMatch { mode: 3, names: Some(CStrings::new(n)), ints: Vec::new() },
            Match::ComposeIds(c) => CMatch { mode: 4, names: None, ints: c.clone() },
        }
    }
    fn names(&mut self) -> *mut *mut c_char {
        self.names.as_mut().map_or(std::ptr::null_mut(), |n| n.ptr())
    }
    fn aux(&mut self) -> *mut c_int {
        if self.mode == 2 {
            self.ints.as_mut_ptr()
        } else {
            std::ptr::null_mut()
        }
    }
    fn compose(&mut self) -> *mut c_int {
        if self.mode == 4 {
            self.ints.as_mut_ptr()
        } else {
            std::ptr::null_mut()
        }
    }
}

impl CImpl {
    fn c_store(&mut self, add: bool, roots: &[CNode], args: &StoreArgs) -> (i32, Vec<u8>) {
        let out = MemFile::writer();
        let mut names = args.varnames.as_ref().map(|v| CStrings::new(v));
        let names_p = names.as_mut().map_or(std::ptr::null_mut(), |n| n.ptr());
        let mut aux = args.auxids.clone();
        let aux_p = aux.as_mut().map_or(std::ptr::null_mut(), |a| a.as_mut_ptr());
        let mode = if args.binary { MODE_BINARY } else { MODE_TEXT };
        let mut rs: Vec<*mut DdNode> = roots.iter().map(|r| r.0).collect();
        let null = std::ptr::null_mut();
        // SAFETY: live manager and nodes; arrays of ReadSize entries or NULL; open stream.
        let r = unsafe {
            match (add, args.array) {
                (false, false) => Dddmp_cuddBddStore(self.dd, null, rs[0], names_p, aux_p, mode, VARIDS, null, out.fp),
                (false, true) => {
                    Dddmp_cuddBddArrayStore(self.dd, null, rs.len() as c_int, rs.as_mut_ptr(), std::ptr::null_mut(), names_p, aux_p, mode, VARIDS, null, out.fp)
                }
                (true, false) => Dddmp_cuddAddStore(self.dd, null, rs[0], names_p, aux_p, mode, VARIDS, null, out.fp),
                (true, true) => {
                    Dddmp_cuddAddArrayStore(self.dd, null, rs.len() as c_int, rs.as_mut_ptr(), std::ptr::null_mut(), names_p, aux_p, mode, VARIDS, null, out.fp)
                }
            }
        };
        (r, out.contents())
    }

    fn c_load(&mut self, add: bool, data: &[u8], m: &Match, array: bool) -> Option<Vec<CNode>> {
        let inp = MemFile::reader(data);
        let mut cm = CMatch::new(m);
        let (names, aux, compose) = (cm.names(), cm.aux(), cm.compose());
        let null = std::ptr::null_mut();
        let out = if array {
            let mut roots: *mut *mut DdNode = std::ptr::null_mut();
            // SAFETY: live manager; arrays sized for the manager's variables; open stream.
            let n = unsafe {
                if add {
                    Dddmp_cuddAddArrayLoad(self.dd, 1, null, cm.mode, names, aux, compose, MODE_DEFAULT, std::ptr::null_mut(), inp.fp, &mut roots)
                } else {
                    Dddmp_cuddBddArrayLoad(self.dd, 1, null, cm.mode, names, aux, compose, MODE_DEFAULT, std::ptr::null_mut(), inp.fp, &mut roots)
                }
            };
            if n <= 0 || roots.is_null() {
                None
            } else {
                // SAFETY: `roots` holds n referenced nodes, malloc'ed by dddmp.
                let v = (0..n as usize).map(|i| CNode(unsafe { *roots.add(i) })).collect();
                // SAFETY: allocated with malloc by dddmp.
                unsafe { free(roots as *mut c_void) };
                Some(v)
            }
        } else {
            // SAFETY: as above.
            let p = unsafe {
                if add {
                    Dddmp_cuddAddLoad(self.dd, cm.mode, names, aux, compose, MODE_DEFAULT, std::ptr::null_mut(), inp.fp)
                } else {
                    Dddmp_cuddBddLoad(self.dd, cm.mode, names, aux, compose, MODE_DEFAULT, std::ptr::null_mut(), inp.fp)
                }
            };
            // the loaded root is referenced
            self.adopt(p).map(|h| vec![h])
        };
        // SAFETY: valid manager.
        let n = unsafe { Cudd_ReadSize(self.dd) } as usize;
        if n != self.nvars() {
            self.set_n(n);
        }
        out
    }
}

/// Copies a malloc'ed C int array and frees it.
///
/// # Safety
/// `p` is NULL or a malloc'ed array of at least `n` ints.
unsafe fn take_ints(p: *mut c_int, n: usize) -> Vec<usize> {
    if p.is_null() {
        return Vec::new();
    }
    // SAFETY: per the contract.
    let v = (0..n).map(|i| unsafe { *p.add(i) } as usize).collect();
    // SAFETY: per the contract.
    unsafe { free(p as *mut c_void) };
    v
}

/// Frees a malloc'ed array of `n` malloc'ed strings.
///
/// # Safety
/// `p` is NULL or such an array.
unsafe fn free_strings(p: *mut *mut c_char, n: usize) {
    if p.is_null() {
        return;
    }
    for i in 0..n {
        // SAFETY: per the contract.
        unsafe { free(*p.add(i) as *mut c_void) };
    }
    // SAFETY: per the contract.
    unsafe { free(p as *mut c_void) };
}

impl DddmpOps for CImpl {
    fn bdd_store(&mut self, roots: &[CNode], args: &StoreArgs) -> (i32, Vec<u8>) {
        self.c_store(false, roots, args)
    }
    fn bdd_load(&mut self, data: &[u8], m: &Match, array: bool) -> Option<Vec<CNode>> {
        self.c_load(false, data, m, array)
    }
    fn add_store(&mut self, roots: &[CNode], args: &StoreArgs) -> (i32, Vec<u8>) {
        self.c_store(true, roots, args)
    }
    fn add_load(&mut self, data: &[u8], m: &Match, array: bool) -> Option<Vec<CNode>> {
        self.c_load(true, data, m, array)
    }
    fn header_load(&mut self, data: &[u8]) -> Option<HeaderFields> {
        let inp = MemFile::reader(data);
        let (mut t, mut nv, mut ns, mut nr) = (0, 0, 0, 0);
        let mut supp: *mut *mut c_char = std::ptr::null_mut();
        let mut ord: *mut *mut c_char = std::ptr::null_mut();
        let (mut ids, mut comp, mut aux): (*mut c_int, *mut c_int, *mut c_int) =
            (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: out-pointers are valid; open stream.
        let r = unsafe {
            Dddmp_cuddHeaderLoad(&mut t, &mut nv, &mut ns, &mut supp, &mut ord, &mut ids, &mut comp, &mut aux, &mut nr, std::ptr::null_mut(), inp.fp)
        };
        // SAFETY: arrays returned by dddmp (nsuppvars entries; ordered names: nVars).
        let var_ids = unsafe {
            free_strings(supp, ns.max(0) as usize);
            free_strings(ord, nv.max(0) as usize);
            take_ints(comp, ns.max(0) as usize);
            take_ints(aux, ns.max(0) as usize);
            take_ints(ids, ns.max(0) as usize)
        };
        (r == 1).then_some((t, nv as usize, ns as usize, var_ids, nr as usize))
    }
    fn store_cnf(&mut self, f: CNode, mode: usize, bdd_ids: &[i32], cnf_ids: &[i32], id_initial: i32) -> (i32, i32, i32, Vec<u8>) {
        let out = MemFile::writer();
        let (mut b, mut c) = (bdd_ids.to_vec(), cnf_ids.to_vec());
        let (mut cl, mut nv) = (-1, -1);
        let null = std::ptr::null_mut();
        // SAFETY: live manager and node; id arrays of ReadSize entries; open stream.
        let r = unsafe {
            Dddmp_cuddBddStoreCnf(self.dd, f.0, mode as c_int, 0, null, b.as_mut_ptr(), std::ptr::null_mut(), c.as_mut_ptr(), id_initial, -1, -1, std::ptr::null_mut(), out.fp, &mut cl, &mut nv)
        };
        (r, cl, nv, out.contents())
    }
    fn load_cnf(&mut self, data: &[u8], mode: usize) -> (i32, Option<Vec<CNode>>, i32) {
        let inp = MemFile::reader(data);
        let mut roots: *mut *mut DdNode = std::ptr::null_mut();
        let mut nr: c_int = 0;
        let null = std::ptr::null_mut();
        // SAFETY: live manager; out-pointers valid; open stream.
        let r = unsafe { Dddmp_cuddBddLoadCnf(self.dd, 0, null, std::ptr::null_mut(), std::ptr::null_mut(), mode as c_int, std::ptr::null_mut(), inp.fp, &mut roots, &mut nr) };
        let v = if roots.is_null() {
            None
        } else {
            // SAFETY: `roots` holds nr referenced nodes (malloc'ed array).
            let v = (0..nr.max(0) as usize).map(|i| CNode(unsafe { *roots.add(i) })).collect();
            // SAFETY: malloc'ed by dddmp.
            unsafe { free(roots as *mut c_void) };
            Some(v)
        };
        let n = self.read_size();
        self.set_n(n);
        (r, v, nr)
    }
    fn read_size(&self) -> usize {
        // SAFETY: valid manager.
        unsafe { Cudd_ReadSize(self.dd) as usize }
    }
}

// ---------------------------------------------------------------------------
// Checks
// ---------------------------------------------------------------------------

/// The checks of this category.
pub fn checks<I: DddmpOps>() -> Vec<Check> {
    vec![
        ("dddmp_bdd_store_load@text", |c, s| check_bdd_roundtrip::<I>(c, s, false, false)),
        ("dddmp_bdd_store_load@binary", |c, s| check_bdd_roundtrip::<I>(c, s, true, false)),
        ("dddmp_bdd_array_store_load@text", |c, s| check_bdd_roundtrip::<I>(c, s, false, true)),
        ("dddmp_bdd_array_store_load@binary", |c, s| check_bdd_roundtrip::<I>(c, s, true, true)),
        ("dddmp_add_store_load", |c, s| check_add_roundtrip::<I>(c, s, false)),
        ("dddmp_add_array_store_load", |c, s| check_add_roundtrip::<I>(c, s, true)),
        ("dddmp_load@matchpermids", check_match_perm_ids::<I>),
        ("dddmp_load@matchnames", |c, s| check_match_keys::<I>(c, s, true)),
        ("dddmp_load@matchauxids", |c, s| check_match_keys::<I>(c, s, false)),
        ("dddmp_load@composeids", check_compose_ids::<I>),
        ("dddmp_header", check_header::<I>),
        ("dddmp_store_cnf", check_store_cnf::<I>),
        ("dddmp_store_cnf@constant", check_store_cnf_constant::<I>),
        ("dddmp_load_cnf", check_load_cnf::<I>),
    ]
}

/// Checks that crash (C aborts, the port panics); run in a child process, not part of
/// [`checks`].
pub fn crashing_checks<I: DddmpOps>() -> Vec<Check> {
    vec![("dddmp_load_cnf@constant", check_load_cnf_constant::<I>)]
}

fn suffix(binary: bool) -> &'static str {
    if binary {
        "binary"
    } else {
        "text"
    }
}

/// Random functions, including constants and complemented edges now and then.
fn some_tts(r: &mut Rng, n: usize, k: usize) -> Vec<Tt> {
    (0..k).map(|_| gen::tt(r, n)).collect()
}

/// A manager with `n` variables in a random order.
fn shuffled<I: DddmpOps>(r: &mut Rng, n: usize) -> I {
    let mut d = I::new(n, 0);
    if n > 1 {
        let p = r.perm(n);
        d.shuffle_heap(&p);
    }
    d
}

/// Store -> load identity (`DDDMP_VAR_MATCHIDS`), across managers with different orders.
fn check_bdd_roundtrip<I: DddmpOps>(cfg: &Cfg, st: &mut Stats, binary: bool, array: bool) {
    let name = format!("dddmp_bdd{}_store_load@{}", if array { "_array" } else { "" }, suffix(binary));
    for_cases::<I>(cfg, st, &name, 0, cfg.nmax, |_| 0, |_, r, st, tag| {
        let n = r.below(cfg.nmax as u64 + 1) as usize;
        let k = if array { 1 + r.below(3) as usize } else { 1 };
        let fs = some_tts(r, n, k);
        let mut d1 = shuffled::<I>(r, n);
        let hs: Vec<I::Bdd> = fs.iter().map(|t| d1.bdd_from_tt(t)).collect();
        let (ret, data) = d1.bdd_store(&hs, &StoreArgs { binary, array, ..Default::default() });
        let mut d2 = shuffled::<I>(r, n);
        let got = d2.bdd_load(&data, &Match::Ids, array);
        let tts = got.as_ref().map(|v| v.iter().map(|&h| d2.bdd_to_tt(h)).collect::<Vec<_>>());
        let want: Vec<Tt> = fs.iter().map(s::load_match_ids).collect();
        let ok = ret == 1 && tts.as_ref() == Some(&want);
        st.record(&name, ok, || {
            format!("{tag} n={n} store order {:?} load order {:?} ret={ret}: stored {fs:?}, loaded {tts:?}\n{}", d1.order(), d2.order(), String::from_utf8_lossy(&data))
        });
    });
}

fn check_add_roundtrip<I: DddmpOps>(cfg: &Cfg, st: &mut Stats, array: bool) {
    let name = if array { "dddmp_add_array_store_load" } else { "dddmp_add_store_load" };
    for_cases::<I>(cfg, st, name, 0, cfg.nmax, |_| 0, |_, r, st, tag| {
        let n = r.below(cfg.nmax as u64 + 1) as usize;
        let k = if array { 1 + r.below(3) as usize } else { 1 };
        let fs: Vec<AddFn> = (0..k).map(|_| gen::add(r, n)).collect();
        let mut d1 = shuffled::<I>(r, n);
        let hs: Vec<I::Add> = fs.iter().map(|a| d1.add_from_fn(a)).collect();
        let (ret, data) = d1.add_store(&hs, &StoreArgs { array, ..Default::default() });
        let mut d2 = shuffled::<I>(r, n);
        let got = d2.add_load(&data, &Match::Ids, array);
        let fns = got.as_ref().map(|v| v.iter().map(|&h| d2.add_to_fn(h)).collect::<Vec<_>>());
        let want: Vec<AddFn> = fs.iter().map(s::load_match_ids).collect();
        let ok = ret == 1 && fns.as_ref() == Some(&want);
        st.record(name, ok, || format!("{tag} n={n} ret={ret}: stored {fs:?}, loaded {fns:?}\n{}", String::from_utf8_lossy(&data)));
    });
}

fn check_match_perm_ids<I: DddmpOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "dddmp_load@matchpermids", 0, cfg.nmax, |_| 0, |_, r, st, tag| {
        let n = 1 + r.below(cfg.nmax as u64) as usize;
        let binary = r.chance(0.5);
        let name = &format!("dddmp_load@matchpermids_{}", suffix(binary));
        let f = gen::tt(r, n);
        let mut d1 = shuffled::<I>(r, n);
        let h = d1.bdd_from_tt(&f);
        let (ret, data) = d1.bdd_store(&[h], &StoreArgs { binary, ..Default::default() });
        let mut d2 = shuffled::<I>(r, n);
        let got = d2.bdd_load(&data, &Match::PermIds, false).map(|v| d2.bdd_to_tt(v[0]));
        let want = s::load_match_perm_ids(&f, &d1.order(), &d2.order());
        st.record(name, ret == 1 && got == want, || {
            format!("{tag} n={n} store order {:?} load order {:?}: f={f:?} loaded {got:?} want {want:?}", d1.order(), d2.order())
        });
    });
}

/// `DDDMP_VAR_MATCHNAMES` (`names`) or `DDDMP_VAR_MATCHAUXIDS`: random distinct keys when
/// storing, the reading manager gets a permutation of them.
fn check_match_keys<I: DddmpOps>(cfg: &Cfg, st: &mut Stats, names: bool) {
    let base = if names { "dddmp_load@matchnames" } else { "dddmp_load@matchauxids" };
    for_cases::<I>(cfg, st, base, 0, cfg.nmax, |_| 0, |_, r, st, tag| {
        let n = 1 + r.below(cfg.nmax as u64) as usize;
        let binary = r.chance(0.5);
        let name = &format!("{base}_{}", suffix(binary));
        let f = gen::tt(r, n);
        let keys: Vec<i32> = {
            let mut k: Vec<i32> = (0..n as i32).map(|i| 3 * i + 7).collect();
            let p = r.perm(n);
            k = p.iter().map(|&j| k[j]).collect();
            k
        };
        let perm = r.perm(n);
        let reading: Vec<i32> = perm.iter().map(|&j| keys[j]).collect();
        let mut d1 = shuffled::<I>(r, n);
        let h = d1.bdd_from_tt(&f);
        let args = if names {
            StoreArgs { varnames: Some(keys.iter().map(|k| format!("v{k}")).collect()), binary, ..Default::default() }
        } else {
            StoreArgs { auxids: Some(keys.clone()), binary, ..Default::default() }
        };
        let (ret, data) = d1.bdd_store(&[h], &args);
        let mut d2 = shuffled::<I>(r, n);
        let m = if names { Match::Names(reading.iter().map(|k| format!("v{k}")).collect()) } else { Match::AuxIds(reading.clone()) };
        let got = d2.bdd_load(&data, &m, false).map(|v| d2.bdd_to_tt(v[0]));
        let want = s::load_match_keys(&f, &keys, &reading);
        st.record(name, ret == 1 && got == want, || {
            format!("{tag} n={n} stored keys {keys:?} reading keys {reading:?}: f={f:?} loaded {got:?} want {want:?}")
        });
    });
}

fn check_compose_ids<I: DddmpOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "dddmp_load@composeids", 0, cfg.nmax, |_| 0, |_, r, st, tag| {
        let n = 1 + r.below(cfg.nmax as u64) as usize;
        let binary = r.chance(0.5);
        let name = &format!("dddmp_load@composeids_{}", suffix(binary));
        let f = gen::tt(r, n);
        let comp = r.perm(n);
        let mut d1 = shuffled::<I>(r, n);
        let h = d1.bdd_from_tt(&f);
        let (ret, data) = d1.bdd_store(&[h], &StoreArgs { binary, ..Default::default() });
        let mut d2 = shuffled::<I>(r, n);
        let m = Match::ComposeIds(comp.iter().map(|&c| c as i32).collect());
        let got = d2.bdd_load(&data, &m, false).map(|v| d2.bdd_to_tt(v[0]));
        let want = s::load_compose_ids(&f, &comp);
        st.record(name, ret == 1 && got == want, || format!("{tag} n={n} composeids {comp:?}: f={f:?} loaded {got:?} want {want:?}"));
    });
}

fn check_header<I: DddmpOps>(cfg: &Cfg, st: &mut Stats) {
    let name = "dddmp_header";
    for_cases::<I>(cfg, st, name, 0, cfg.nmax, |_| 0, |_, r, st, tag| {
        let n = r.below(cfg.nmax as u64 + 1) as usize;
        let add = r.chance(0.3);
        let binary = !add && r.chance(0.5);
        let k = 1 + r.below(3) as usize;
        let mut d = shuffled::<I>(r, n);
        let (ret, data, sups) = if add {
            let fs: Vec<AddFn> = (0..k).map(|_| gen::add(r, n)).collect();
            let hs: Vec<I::Add> = fs.iter().map(|a| d.add_from_fn(a)).collect();
            let (ret, data) = d.add_store(&hs, &StoreArgs { array: true, ..Default::default() });
            (ret, data, fs.iter().map(|f| f.support()).collect::<Vec<u32>>())
        } else {
            let fs = some_tts(r, n, k);
            let hs: Vec<I::Bdd> = fs.iter().map(|t| d.bdd_from_tt(t)).collect();
            let (ret, data) = d.bdd_store(&hs, &StoreArgs { array: true, binary, ..Default::default() });
            (ret, data, fs.iter().map(|f| f.support()).collect::<Vec<u32>>())
        };
        let got = d.header_load(&data);
        let w = s::header(add as i32, n, &sups);
        let want: HeaderFields = (w.dd_type, w.n_vars, w.nsuppvars, w.var_ids, w.n_roots);
        st.record(name, ret == 1 && got.as_ref() == Some(&want), || {
            format!("{tag} n={n} {} {}: header {got:?}, want {want:?}", if add { "ADD" } else { "BDD" }, suffix(binary))
        });
    });
}

const CNF_MODES: [&str; 3] = ["node", "maxterm", "best"];

/// The non-comment lines of a CNF file (for failure messages).
fn cnf_body(text: &str) -> String {
    text.lines().filter(|l| !l.starts_with('c')).collect::<Vec<_>>().join(" / ")
}

/// One CNF store of `f` and its relation; `None` when it holds, else the failure message.
fn store_cnf_case<I: DddmpOps>(d: &mut I, f: &Tt, mode: usize) -> Option<String> {
    let n = f.n();
    let h = d.bdd_from_tt(f);
    let bdd_ids: Vec<i32> = (0..n as i32).collect();
    let cnf_of: Vec<i32> = (1..=n as i32).collect();
    let (ret, cl, nv, data) = d.store_cnf(h, mode, &bdd_ids, &cnf_of, n as i32 + 1);
    let text = String::from_utf8_lossy(&data).into_owned();
    let cnf = s::parse_dimacs(&text);
    let ok = ret == 1
        && cnf.as_ref().is_some_and(|c| {
            // auxiliary ids are idInitial .. idInitial + varNewN - 1
            let aux_ok = c.clauses.iter().flatten().all(|l| l.unsigned_abs() as i64 <= n as i64 + nv.max(0) as i64);
            s::cnf_denotes(f, c, &cnf_of) && s::cnf_counts_ok(c, cl) && aux_ok
        });
    (!ok).then(|| {
        let why = match &cnf {
            None => "not DIMACS".to_string(),
            Some(c) => format!("denotes f: {}, counts ok: {}", s::cnf_denotes(f, c, &cnf_of), s::cnf_counts_ok(c, cl)),
        };
        format!("n={n} f={f:?} {}: ret={ret} clauseN={cl} varNewN={nv} ({why}): {}", CNF_MODES[mode], cnf_body(&text))
    })
}

/// `Dddmp_cuddBddStoreCnf` of a non-constant function: the clauses denote the function
/// (auxiliary variables quantified) and the reported counts match the file.
fn check_store_cnf<I: DddmpOps>(cfg: &Cfg, st: &mut Stats) {
    for mode in 0..3 {
        let name = format!("dddmp_store_cnf@{}", CNF_MODES[mode]);
        for_cases::<I>(cfg, st, &name, 0, cfg.nmax_slow, |_| 0, |_, r, st, tag| {
            let n = 1 + r.below(cfg.nmax_slow as u64) as usize;
            let f = gen::tt_nonconst(r, n);
            let mut d = shuffled::<I>(r, n);
            let msg = store_cnf_case(&mut d, &f, mode);
            st.record(&name, msg.is_none(), || format!("{tag} {}", msg.clone().unwrap_or_default()));
        });
    }
}

/// `Dddmp_cuddBddStoreCnf` of the constants 0 and 1.
fn check_store_cnf_constant<I: DddmpOps>(cfg: &Cfg, st: &mut Stats) {
    let name = "dddmp_store_cnf@constant";
    for_cases::<I>(cfg, st, name, 0, 0, |_| 0, |_, r, st, tag| {
        let n = r.below(4) as usize;
        let f = Tt::constant(n, r.chance(0.5));
        let mut d = I::new(n, 0);
        let mode = r.below(3) as usize;
        let msg = store_cnf_case(&mut d, &f, mode);
        st.record(name, msg.is_none(), || format!("{tag} {}", msg.clone().unwrap_or_default()));
    });
}

/// `Dddmp_cuddBddLoadCnf` of a file written by `Dddmp_cuddBddStoreCnf(f)`: mode 2 returns
/// `f`; mode 1 one BDD whose existential abstraction over the auxiliary variables is `f`;
/// mode 0 the clauses as BDDs, whose conjunction, abstracted likewise, is `f`.
fn check_load_cnf<I: DddmpOps>(cfg: &Cfg, st: &mut Stats) {
    for lmode in 0..3 {
        let name = format!("dddmp_load_cnf@mode{lmode}");
        for_cases::<I>(cfg, st, &name, 0, 4, |_| 0, |_, r, st, tag| {
            let n = 1 + r.below(4) as usize;
            let f = gen::tt_nonconst(r, n);
            load_cnf_case::<I>(st, &name, tag, r, &f, lmode);
        });
    }
}

/// `Dddmp_cuddBddLoadCnf` of the file stored for a constant (C aborts in malloc, the port
/// panics: run in a child process).
fn check_load_cnf_constant<I: DddmpOps>(cfg: &Cfg, st: &mut Stats) {
    let name = "dddmp_load_cnf@constant";
    for_cases::<I>(cfg, st, name, 0, 0, |_| 0, |_, r, st, tag| {
        let n = r.below(4) as usize;
        let f = Tt::constant(n, r.chance(0.5));
        let lmode = r.below(3) as usize;
        load_cnf_case::<I>(st, name, tag, r, &f, lmode);
    });
}

fn load_cnf_case<I: DddmpOps>(st: &mut Stats, name: &str, tag: &str, r: &mut Rng, f: &Tt, lmode: usize) {
    let n = f.n();
    let smode = r.below(3) as usize;
    // node mode with a non-identity order writes wrong clauses (`dddmp_store_cnf@node`); the
    // load is checked on correct files
    let mut d = if smode == 0 { I::new(n, 0) } else { shuffled::<I>(r, n) };
    let h = d.bdd_from_tt(f);
    let bdd_ids: Vec<i32> = (0..n as i32).collect();
    let cnf_of: Vec<i32> = (1..=n as i32).collect();
    let (_, _, _, data) = d.store_cnf(h, smode, &bdd_ids, &cnf_of, n as i32 + 1);
    let mut d2 = I::new(n, 0);
    let (ret, roots, nr) = d2.load_cnf(&data, lmode);
    let size = d2.read_size();
    if size > spec::MAX_VARS {
        return; // too many auxiliary variables for truth tables
    }
    let aux: u32 = ((1u32 << size) - 1) & !((1u32 << n) - 1);
    let restrict = |g: &Tt| Tt::from_fn(n, |m| g.get(m));
    let tts: Option<Vec<Tt>> = roots.as_ref().map(|v| v.iter().map(|&x| d2.bdd_to_tt(x)).collect());
    let ok = ret == 1
        && match (&tts, lmode) {
            (Some(v), 2) => v.len() == 1 && nr == 1 && v[0].support() & aux == 0 && restrict(&v[0]) == s::load_cnf_mode2(f),
            (Some(v), 1) => v.len() == 1 && nr == 1 && restrict(&v[0].exists(aux)) == *f,
            (Some(v), _) => {
                let conj = v.iter().fold(Tt::one(size), |a, b| a.and(b));
                restrict(&conj.exists(aux)) == *f
            }
            (None, _) => false,
        };
    st.record(name, ok, || {
        format!(
            "{tag} n={n} f={f:?} stored with {} (order {:?}), load mode {lmode}: ret={ret} nRoots={nr} roots={} manager size {size}; file: {}",
            CNF_MODES[smode],
            d.order(),
            tts.as_ref().map_or("NULL".to_string(), |v| format!("{v:?}")),
            cnf_body(&String::from_utf8_lossy(&data))
        )
    });
}
