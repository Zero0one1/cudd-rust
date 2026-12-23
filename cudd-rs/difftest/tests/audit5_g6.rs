//! AUDIT5 (G6, dddmp): minimal deterministic lockstep tests of rare dddmp
//! paths, C vs Rust. Each test targets one divergence found by the
//! line-by-line audit of `src_c/dddmp/*.c` against `cudd/src/dddmp/*.rs`.

use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_void};
use std::path::PathBuf;

use cudd::dddmp::*;
use cudd::{DdManager, DdNode, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
use difftest::ffi::{self, DdManager as CDdManager, DdNode as CDdNode};

#[allow(non_snake_case, dead_code)]
extern "C" {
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
    fn Cudd_CheckKeys(table: *mut CDdManager) -> c_int;
    fn Cudd_AutodynEnable(dd: *mut CDdManager, method: c_int);
    fn Cudd_SetNextReordering(dd: *mut CDdManager, next: u32);
    fn Cudd_addConst(dd: *mut CDdManager, c: f64) -> *mut CDdNode;
    fn Cudd_addIte(dd: *mut CDdManager, f: *mut CDdNode, g: *mut CDdNode, h: *mut CDdNode) -> *mut CDdNode;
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
    fn Cudd_BddToAdd(dd: *mut CDdManager, b: *mut CDdNode) -> *mut CDdNode;
    fn Cudd_ShuffleHeap(table: *mut CDdManager, permutation: *mut c_int) -> c_int;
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
}

fn scratch(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("audit5_g6");
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}

/// The test functions, built on both sides with the same operations:
/// f0 = x0 x1 + x2 x3, f1 = x1 xor x3 (four variables).
fn build_c(dd: *mut CDdManager) -> Vec<*mut CDdNode> {
    unsafe {
        let x: Vec<*mut CDdNode> = (0..4).map(|i| ffi::Cudd_bddIthVar(dd, i)).collect();
        let a = ffi::Cudd_bddAnd(dd, x[0], x[1]);
        ffi::Cudd_Ref(a);
        let b = ffi::Cudd_bddAnd(dd, x[2], x[3]);
        ffi::Cudd_Ref(b);
        let f0 = ffi::Cudd_bddOr(dd, a, b);
        ffi::Cudd_Ref(f0);
        ffi::Cudd_RecursiveDeref(dd, a);
        ffi::Cudd_RecursiveDeref(dd, b);
        let f1 = ffi::Cudd_bddXor(dd, x[1], x[3]);
        ffi::Cudd_Ref(f1);
        vec![f0, f1]
    }
}

fn build_r(dd: &mut DdManager) -> Vec<DdNode> {
    let x: Vec<DdNode> = (0..4).map(|i| dd.bdd_ith_var(i).unwrap()).collect();
    let a = dd.bdd_and(x[0], x[1]).unwrap();
    dd.ref_(a);
    let b = dd.bdd_and(x[2], x[3]).unwrap();
    dd.ref_(b);
    let f0 = dd.bdd_or(a, b).unwrap();
    dd.ref_(f0);
    dd.recursive_deref(a);
    dd.recursive_deref(b);
    let f1 = dd.bdd_xor(x[1], x[3]).unwrap();
    dd.ref_(f1);
    vec![f0, f1]
}

fn new_c(n: u32) -> *mut CDdManager {
    unsafe { ffi::Cudd_Init(n, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0) }
}

fn new_r(n: u32) -> DdManager {
    DdManager::init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap()
}

/// Counters that show reference-count differences: nodes with a non-zero
/// reference count (`Cudd_CheckZeroRef`), live nodes (`ReadNodeCount`),
/// and the `CheckKeys` verdict.
fn c_counters(dd: *mut CDdManager) -> (i32, i64, i32) {
    unsafe { (ffi::Cudd_CheckZeroRef(dd), ffi::Cudd_ReadNodeCount(dd) as i64, Cudd_CheckKeys(dd)) }
}

fn r_counters(dd: &mut DdManager) -> (i32, i64, i32) {
    (dd.check_zero_ref(), dd.read_node_count() as i64, dd.check_keys())
}

/// DddmpCnfClauses2Bdd, load mode 2 (DDDMP_CNF_MODE_CONJ_QUANT): the
/// roots are returned unreferenced on both sides and the clause-loop cubes
/// are released (the recomputation of `cubeBddVar`/`cubeCnfVar` at
/// dddmpLoadCnf.c:1018-1028 is under `#if DDDMP_DEBUG_CNF`, i.e. not
/// compiled). The reference counts left in the managers must agree (the
/// random `dddmp_g6` sweep runs these loads on throw-away managers and
/// does not compare them).
#[test]
fn cnf_load_mode2_cube_refs() {
    let file = scratch("mode2.cnf");
    let cfile = CString::new(file.to_str().unwrap()).unwrap();
    /* Store with C (NODE mode: auxiliary CNF variables exist). */
    unsafe {
        let dd = new_c(4);
        let mut roots = build_c(dd);
        let (mut cl, mut nv) = (0, 0);
        let r = Dddmp_cuddBddArrayStoreCnf(
            dd,
            roots.as_mut_ptr(),
            2,
            0, /* DDDMP_CNF_MODE_NODE */
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            -1,
            -1,
            -1,
            cfile.as_ptr() as *mut c_char,
            std::ptr::null_mut(),
            &mut cl,
            &mut nv,
        );
        assert_eq!(r, 1);
        for f in roots {
            ffi::Cudd_RecursiveDeref(dd, f);
        }
        ffi::Cudd_Quit(dd);
    }
    /* Load mode 2 on fresh managers. */
    let cside = unsafe {
        let dd = new_c(4);
        let mut proots: *mut *mut CDdNode = std::ptr::null_mut();
        let mut n = 0;
        let r = Dddmp_cuddBddArrayLoadCnf(
            dd,
            1, /* DDDMP_ROOT_MATCHLIST */
            std::ptr::null_mut(),
            0, /* DDDMP_VAR_MATCHIDS */
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            2,
            cfile.as_ptr() as *mut c_char,
            std::ptr::null_mut(),
            &mut proots,
            &mut n,
        );
        assert_eq!(r, 1);
        let dags: Vec<i32> = (0..n as usize).map(|i| ffi::Cudd_DagSize(*proots.add(i))).collect();
        (dags, c_counters(dd))
    };
    let rside = {
        let mut dd = new_r(4);
        let (r, roots, n) = cudd_bdd_array_load_cnf(
            &mut dd,
            DDDMP_ROOT_MATCHLIST,
            None,
            DDDMP_VAR_MATCHIDS,
            None,
            None,
            None,
            2,
            Some(file.to_str().unwrap()),
            None,
        );
        assert_eq!(r, DDDMP_SUCCESS);
        let roots = roots.unwrap();
        let dags: Vec<i32> = (0..n as usize).map(|i| dd.dag_size(roots[i])).collect();
        (dags, r_counters(&mut dd))
    };
    assert_eq!(cside.0, rside.0, "DAG sizes of the loaded roots");
    assert_eq!(cside.1, rside.1, "(CheckZeroRef, ReadNodeCount, CheckKeys) after a mode-2 CNF load");
}

/* ------------------------------------------------------------------ */
/* Helpers                                                              */
/* ------------------------------------------------------------------ */

/// A C `char **` with possibly `NULL` entries. The strings that C
/// allocates into it (DUMMY names) are read back with [`CNames::read`].
struct CNames {
    _owned: Vec<CString>,
    ptrs: Vec<*mut c_char>,
}

impl CNames {
    fn new(v: &[Option<String>]) -> CNames {
        let owned: Vec<CString> = v.iter().flatten().map(|s| CString::new(s.as_str()).unwrap()).collect();
        let mut it = owned.iter();
        let ptrs = v
            .iter()
            .map(|s| match s {
                Some(_) => it.next().unwrap().as_ptr() as *mut c_char,
                None => std::ptr::null_mut(),
            })
            .collect();
        CNames { _owned: owned, ptrs }
    }
    fn ptr(&mut self) -> *mut *mut c_char {
        self.ptrs.as_mut_ptr()
    }
    fn read(&self) -> Vec<Option<String>> {
        self.ptrs
            .iter()
            .map(|&p| if p.is_null() { None } else { Some(unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned()) })
            .collect()
    }
}

fn cpath(p: &std::path::Path) -> CString {
    CString::new(p.to_str().unwrap()).unwrap()
}

fn bytes(p: &std::path::Path) -> Vec<u8> {
    std::fs::read(p).unwrap()
}

fn assert_same_file(c: &std::path::Path, r: &std::path::Path, what: &str) {
    let (bc, br) = (bytes(c), bytes(r));
    if bc != br {
        panic!(
            "{}: files differ\n--- C ---\n{}\n--- Rust ---\n{}",
            what,
            String::from_utf8_lossy(&bc),
            String::from_utf8_lossy(&br)
        );
    }
}

fn opt_ptr(v: &mut Option<Vec<i32>>) -> *mut c_int {
    match v {
        Some(v) => v.as_mut_ptr(),
        None => std::ptr::null_mut(),
    }
}

/// `n` variables; f0 = XOR of all variables, f1 = OR of x_i x_{i+1} for
/// i = 0, 3, 6, ... (so f1 has a support of about 2n/3 variables).
fn build_big_c(dd: *mut CDdManager, n: i32) -> Vec<*mut CDdNode> {
    unsafe {
        let mut f0 = ffi::Cudd_ReadLogicZero(dd);
        ffi::Cudd_Ref(f0);
        let mut f1 = ffi::Cudd_ReadLogicZero(dd);
        ffi::Cudd_Ref(f1);
        for i in 0..n {
            let x = ffi::Cudd_bddIthVar(dd, i);
            let t = ffi::Cudd_bddXor(dd, f0, x);
            ffi::Cudd_Ref(t);
            ffi::Cudd_RecursiveDeref(dd, f0);
            f0 = t;
            if i % 3 == 0 && i + 1 < n {
                let y = ffi::Cudd_bddIthVar(dd, i + 1);
                let a = ffi::Cudd_bddAnd(dd, x, y);
                ffi::Cudd_Ref(a);
                let t = ffi::Cudd_bddOr(dd, f1, a);
                ffi::Cudd_Ref(t);
                ffi::Cudd_RecursiveDeref(dd, a);
                ffi::Cudd_RecursiveDeref(dd, f1);
                f1 = t;
            }
        }
        vec![f0, f1]
    }
}

fn build_big_r(dd: &mut DdManager, n: i32) -> Vec<DdNode> {
    let mut f0 = dd.read_logic_zero();
    dd.ref_(f0);
    let mut f1 = dd.read_logic_zero();
    dd.ref_(f1);
    for i in 0..n {
        let x = dd.bdd_ith_var(i).unwrap();
        let t = dd.bdd_xor(f0, x).unwrap();
        dd.ref_(t);
        dd.recursive_deref(f0);
        f0 = t;
        if i % 3 == 0 && i + 1 < n {
            let y = dd.bdd_ith_var(i + 1).unwrap();
            let a = dd.bdd_and(x, y).unwrap();
            dd.ref_(a);
            let t = dd.bdd_or(f1, a).unwrap();
            dd.ref_(t);
            dd.recursive_deref(a);
            dd.recursive_deref(f1);
            f1 = t;
        }
    }
    vec![f0, f1]
}

/// A permutation of `n` levels: reverse the first half, keep the rest.
fn perm(n: i32) -> Vec<i32> {
    let h = n / 2;
    (0..n).map(|l| if l < h { h - 1 - l } else { l }).collect()
}

/* ------------------------------------------------------------------ */
/* BDD store with NULL names                                            */
/* ------------------------------------------------------------------ */

/// DddmpCuddBddArrayStore (dddmpStoreBdd.c:258-312, 340-354): NULL entries
/// of `varnames` get DUMMY<i> names written into the caller's array (in
/// the `.suppvarnames` loop with the variable index, in the
/// `.orderedvarnames` loop with the level), and a NULL root name gets
/// ROOT<i> (C writes it through `rootnames[ids[i]]`, which is the same
/// slot when variable i is in the support, as here). Text mode with
/// variable names on the node lines, and binary mode; the order is
/// permuted so that index and level differ.
#[test]
fn bdd_store_null_names() {
    let n = 6;
    for (k, &(mode, varinfo)) in [(b'A' as i32, 3), (b'A' as i32, 2), (b'B' as i32, 0)].iter().enumerate() {
        let names0: Vec<Option<String>> =
            vec![Some("a".into()), None, Some("c".into()), None, None, Some("f".into())];
        let roots0: Vec<Option<String>> = vec![None, Some("g".into())];
        let aux: Vec<i32> = (0..n).map(|i| 100 + 3 * i).collect();
        let (cf, rf) = (scratch(&format!("names{}.c", k)), scratch(&format!("names{}.r", k)));
        let p = perm(n);
        let c_after = unsafe {
            let dd = new_c(n as u32);
            let mut roots = build_c(dd);
            let mut pp = p.clone();
            assert_eq!(Cudd_ShuffleHeap(dd, pp.as_mut_ptr()), 1);
            let mut vn = CNames::new(&names0);
            let mut rn = CNames::new(&roots0);
            let mut ax = Some(aux.clone());
            let r = Dddmp_cuddBddArrayStore(
                dd,
                std::ptr::null_mut(),
                2,
                roots.as_mut_ptr(),
                rn.ptr(),
                vn.ptr(),
                opt_ptr(&mut ax),
                mode,
                varinfo,
                cpath(&cf).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
            );
            assert_eq!(r, 1);
            (vn.read(), rn.read(), ffi::Cudd_DebugCheck(dd), Cudd_CheckKeys(dd))
        };
        let r_after = {
            let mut dd = new_r(n as u32);
            let roots = build_r(&mut dd);
            assert_eq!(dd.shuffle_heap(&p), 1);
            let mut vn = names0.clone();
            let mut rn = roots0.clone();
            let vi = [DDDMP_VARIDS, DDDMP_VARPERMIDS, DDDMP_VARAUXIDS, DDDMP_VARNAMES, DDDMP_VARDEFAULT][varinfo as usize];
            let r = cudd_bdd_array_store(
                &mut dd,
                None,
                2,
                &roots,
                Some(&mut rn),
                Some(&mut vn),
                Some(&aux),
                mode,
                vi,
                Some(rf.to_str().unwrap()),
                None,
            );
            assert_eq!(r, DDDMP_SUCCESS);
            (vn, rn, dd.debug_check(), dd.check_keys())
        };
        assert_same_file(&cf, &rf, &format!("store {} varinfo {}", mode as u8 as char, varinfo));
        assert_eq!(c_after, r_after, "names written back, DebugCheck, CheckKeys");
    }
}

/* ------------------------------------------------------------------ */
/* Big BDDs: multi-byte integers, >= 256 support variables (pvars2byte) */
/* ------------------------------------------------------------------ */

/// DddmpCuddDdArrayLoad (dddmpLoad.c:867-876, 1026-1050, 1080-1086):
/// with 256 or more support variables the loader keeps the variable of
/// each node in `unsigned short` (pvars2byte) instead of `unsigned char`;
/// node and variable ids above 127 take several bytes in binary mode
/// (DddmpWriteInt/DddmpReadInt). The random sweep uses at most 10
/// variables. Store (binary and text) on a permuted order, compare bytes,
/// load back with id and permid matching, compare roots and counters.
#[test]
fn bdd_big_binary_2byte_vars() {
    let n = 300;
    let p = perm(n);
    for (k, &mode) in [b'B' as i32, b'A' as i32].iter().enumerate() {
        let (cf, rf) = (scratch(&format!("big{}.c", k)), scratch(&format!("big{}.r", k)));
        unsafe {
            let dd = new_c(n as u32);
            let mut roots = build_big_c(dd, n);
            let mut pp = p.clone();
            assert_eq!(Cudd_ShuffleHeap(dd, pp.as_mut_ptr()), 1);
            let r = Dddmp_cuddBddArrayStore(
                dd,
                std::ptr::null_mut(),
                2,
                roots.as_mut_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                mode,
                0,
                cpath(&cf).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
            );
            assert_eq!(r, 1);
            ffi::Cudd_Quit(dd);
        }
        {
            let mut dd = new_r(n as u32);
            let roots = build_big_r(&mut dd, n);
            assert_eq!(dd.shuffle_heap(&p), 1);
            let r = cudd_bdd_array_store(
                &mut dd,
                None,
                2,
                &roots,
                None,
                None,
                None,
                mode,
                DDDMP_VARIDS,
                Some(rf.to_str().unwrap()),
                None,
            );
            assert_eq!(r, DDDMP_SUCCESS);
        }
        assert_same_file(&cf, &rf, &format!("big store mode {}", mode as u8 as char));
        for vm in [0, 1] {
            /* Load into fresh managers: with id matching, a manager with
            ** fewer variables than the file (the loader creates them);
            ** with permid matching, a manager of the same size
            ** (Cudd_ReadInvPerm of a missing level gives -1, and C writes
            ** invconvertids[-1]: undefined behaviour). */
            let size = if vm == 0 { 5 } else { n as u32 };
            let c = unsafe {
                let dd = new_c(size);
                let mut proots: *mut *mut CDdNode = std::ptr::null_mut();
                let nr = Dddmp_cuddBddArrayLoad(
                    dd,
                    1,
                    std::ptr::null_mut(),
                    vm,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    mode,
                    cpath(&cf).as_ptr() as *mut c_char,
                    std::ptr::null_mut(),
                    &mut proots,
                );
                let dags: Vec<i32> = (0..nr as usize).map(|i| ffi::Cudd_DagSize(*proots.add(i))).collect();
                (nr, dags, ffi::Cudd_ReadSize(dd), c_counters(dd))
            };
            let r = {
                let mut dd = new_r(size);
                let vmm = [DDDMP_VAR_MATCHIDS, DDDMP_VAR_MATCHPERMIDS][vm as usize];
                let (nr, roots) = cudd_bdd_array_load(
                    &mut dd,
                    DDDMP_ROOT_MATCHLIST,
                    None,
                    vmm,
                    None,
                    None,
                    None,
                    mode,
                    Some(rf.to_str().unwrap()),
                    None,
                );
                let dags: Vec<i32> = roots.unwrap_or_default().iter().map(|&f| dd.dag_size(f)).collect();
                (nr, dags, dd.read_size(), r_counters(&mut dd))
            };
            assert_eq!(c, r, "big load mode {} varmatch {}", mode as u8 as char, vm);
        }
    }
}

/* ------------------------------------------------------------------ */
/* CNF store: default ids, DUMMY names, idInitial <= 0                  */
/* ------------------------------------------------------------------ */

/// DddmpCuddBddArrayStoreCnf (dddmpStoreCnf.c:405-504): with `bddIds`,
/// `bddAuxIds`, `cnfIds` or `varNames` NULL the header gets the warning
/// comment lines and the defaults are generated (DUMMY<bddId> names, also
/// for the NULL entries of a partial `varNames`, written into the
/// caller's array); `idInitial <= 0` becomes nVars + 1. The random sweep
/// always passes the id arrays and idInitial = 100. All three modes and
/// both header settings.
#[test]
fn cnf_store_defaults() {
    let n = 6;
    let p = perm(n);
    let mut k = 0;
    for mode in [0, 1, 2] {
        for (no_header, partial, edge, path) in [(0, false, -1, -1), (0, true, 1, 2), (1, true, 0, -1), (0, false, -1, 0)] {
            k += 1;
            let names0: Option<Vec<Option<String>>> =
                if partial { Some(vec![Some("a".into()), None, None, Some("d".into()), None, Some("f".into())]) } else { None };
            let (cf, rf) = (scratch(&format!("cnfdef{}.c", k)), scratch(&format!("cnfdef{}.r", k)));
            let c = unsafe {
                let dd = new_c(n as u32);
                let mut roots = build_c(dd);
                let mut pp = p.clone();
                assert_eq!(Cudd_ShuffleHeap(dd, pp.as_mut_ptr()), 1);
                let mut vn = names0.as_deref().map(CNames::new);
                let (mut cl, mut nv) = (0, 0);
                let r = Dddmp_cuddBddArrayStoreCnf(
                    dd,
                    roots.as_mut_ptr(),
                    2,
                    mode,
                    no_header,
                    vn.as_mut().map_or(std::ptr::null_mut(), |v| v.ptr()),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    0,
                    edge,
                    path,
                    cpath(&cf).as_ptr() as *mut c_char,
                    std::ptr::null_mut(),
                    &mut cl,
                    &mut nv,
                );
                (r, cl, nv, vn.map(|v| v.read()), ffi::Cudd_DebugCheck(dd), Cudd_CheckKeys(dd), c_counters(dd))
            };
            let r = {
                let mut dd = new_r(n as u32);
                let roots = build_r(&mut dd);
                assert_eq!(dd.shuffle_heap(&p), 1);
                let mut vn = names0.clone();
                let m = [DddmpDecompCnfStoreType::Node, DddmpDecompCnfStoreType::Maxterm, DddmpDecompCnfStoreType::Best]
                    [mode as usize];
                let (r, cl, nv) = cudd_bdd_array_store_cnf(
                    &mut dd,
                    &roots,
                    2,
                    m,
                    no_header,
                    vn.as_deref_mut(),
                    None,
                    None,
                    None,
                    0,
                    edge,
                    path,
                    Some(rf.to_str().unwrap()),
                    None,
                );
                let dc = dd.debug_check();
                let ck = dd.check_keys();
                (r, cl, nv, vn, dc, ck, r_counters(&mut dd))
            };
            assert_same_file(&cf, &rf, &format!("cnf mode {} header {} partial {}", mode, no_header, partial));
            assert_eq!(c, r, "cnf mode {} header {} partial {}: (ret, clauses, newvars, names, DebugCheck, CheckKeys, counters)", mode, no_header, partial);
        }
    }
}

/// StoreCnfNodeByNodeRecur (dddmpStoreCnf.c:923-927): a `bddIds` entry
/// that differs from the variable index stops the recursion with an error
/// (the store still reports success); the nodes below are never marked
/// visited, so DddmpUnnumberDdNodesCnf does not put them back in the
/// unique table (C defect). Same file and same manager state required.
#[test]
fn cnf_store_bad_bdd_ids() {
    let n = 4;
    for (k, mode) in [0, 2].iter().enumerate() {
        let bdd_ids: Vec<i32> = vec![0, 1, 7, 3];
        let (cf, rf) = (scratch(&format!("cnfbad{}.c", k)), scratch(&format!("cnfbad{}.r", k)));
        let c = unsafe {
            let dd = new_c(n as u32);
            let mut roots = build_c(dd);
            let mut b = Some(bdd_ids.clone());
            let (mut cl, mut nv) = (0, 0);
            let r = Dddmp_cuddBddArrayStoreCnf(
                dd,
                roots.as_mut_ptr(),
                2,
                *mode,
                0,
                std::ptr::null_mut(),
                opt_ptr(&mut b),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
                -1,
                -1,
                cpath(&cf).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
                &mut cl,
                &mut nv,
            );
            (r, cl, nv, Cudd_CheckKeys(dd), c_counters(dd))
        };
        let r = {
            let mut dd = new_r(n as u32);
            let roots = build_r(&mut dd);
            let m = [DddmpDecompCnfStoreType::Node, DddmpDecompCnfStoreType::Maxterm, DddmpDecompCnfStoreType::Best][*mode as usize];
            let (r, cl, nv) = cudd_bdd_array_store_cnf(
                &mut dd,
                &roots,
                2,
                m,
                0,
                None,
                Some(&bdd_ids),
                None,
                None,
                0,
                -1,
                -1,
                Some(rf.to_str().unwrap()),
                None,
            );
            let ck = dd.check_keys();
            (r, cl, nv, ck, r_counters(&mut dd))
        };
        assert_same_file(&cf, &rf, &format!("cnf bad bddIds mode {}", mode));
        assert_eq!(c, r, "cnf bad bddIds mode {}", mode);
    }
}

/* ------------------------------------------------------------------ */
/* Load with dynamic reordering                                         */
/* ------------------------------------------------------------------ */

/// DddmpCuddDdArrayLoad with automatic sifting enabled in the target
/// manager: `Cudd_bddIte` may reorder in the middle of the load (all the
/// partial results are referenced in `pnodes`). Same reorderings, order,
/// DAG sizes and counters required. Text and binary files of 60
/// variables, loaded with id and name matching.
#[test]
fn bdd_load_with_autodyn() {
    let n = 60;
    let names: Vec<Option<String>> = (0..n).map(|i| Some(format!("v{}", (i * 37) % n))).collect();
    for (k, &mode) in [b'A' as i32, b'B' as i32].iter().enumerate() {
        let f = scratch(&format!("dyn{}.c", k));
        unsafe {
            let dd = new_c(n as u32);
            let mut roots = build_big_c(dd, n);
            let mut vn = CNames::new(&names);
            let r = Dddmp_cuddBddArrayStore(
                dd,
                std::ptr::null_mut(),
                2,
                roots.as_mut_ptr(),
                std::ptr::null_mut(),
                vn.ptr(),
                std::ptr::null_mut(),
                mode,
                3,
                cpath(&f).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
            );
            assert_eq!(r, 1);
            ffi::Cudd_Quit(dd);
        }
        for vm in [0, 3] {
            let c = unsafe {
                let dd = new_c(n as u32);
                Cudd_AutodynEnable(dd, 4 /* CUDD_REORDER_SIFT */);
                Cudd_SetNextReordering(dd, 64);
                let mut vn = CNames::new(&names);
                let mut proots: *mut *mut CDdNode = std::ptr::null_mut();
                let nr = Dddmp_cuddBddArrayLoad(
                    dd,
                    1,
                    std::ptr::null_mut(),
                    vm,
                    vn.ptr(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    mode,
                    cpath(&f).as_ptr() as *mut c_char,
                    std::ptr::null_mut(),
                    &mut proots,
                );
                let dags: Vec<i32> = (0..nr as usize).map(|i| ffi::Cudd_DagSize(*proots.add(i))).collect();
                let perm: Vec<i32> = (0..n).map(|i| ffi::Cudd_ReadPerm(dd, i)).collect();
                (nr, dags, ffi::Cudd_ReadReorderings(dd), perm, c_counters(dd))
            };
            let r = {
                let mut dd = new_r(n as u32);
                dd.autodyn_enable(cudd::CUDD_REORDER_SIFT);
                dd.set_next_reordering(64);
                let vmm = [DDDMP_VAR_MATCHIDS, DDDMP_VAR_MATCHNAMES][(vm / 3) as usize];
                let (nr, roots) = cudd_bdd_array_load(
                    &mut dd,
                    DDDMP_ROOT_MATCHLIST,
                    None,
                    vmm,
                    Some(&names),
                    None,
                    None,
                    mode,
                    Some(f.to_str().unwrap()),
                    None,
                );
                let dags: Vec<i32> = roots.unwrap_or_default().iter().map(|&g| dd.dag_size(g)).collect();
                let perm: Vec<i32> = (0..n).map(|i| dd.read_perm(i)).collect();
                (nr, dags, dd.read_reorderings(), perm, r_counters(&mut dd))
            };
            assert_eq!(c, r, "load with autodyn: mode {} varmatch {}", mode as u8 as char, vm);
        }
    }
}

/* ------------------------------------------------------------------ */
/* ADD store: default mode, NULL names; ADD load by names               */
/* ------------------------------------------------------------------ */

/// DddmpCuddDdArrayStoreBdd for ADDs (dddmpStoreAdd.c:106-125): binary
/// mode is rejected, but DDDMP_MODE_DEFAULT passes the check and is then
/// turned into binary, so the header says `.mode B` over text node lines.
/// Also NULL variable names (DUMMY) and a load by names.
#[test]
fn add_store_default_mode_and_names() {
    let n = 5;
    let names0: Vec<Option<String>> = vec![None, Some("b".into()), None, Some("d".into()), Some("e".into())];
    let vals = [0.5, -2.0, 1.0, 0.0, 1e-7, 3.25];
    let (cf, rf) = (scratch("add.c"), scratch("add.r"));
    for (k, &(mode, varinfo)) in [(b'D' as i32, 3), (b'A' as i32, 3), (b'A' as i32, 1), (b'B' as i32, 0)].iter().enumerate() {
        let c = unsafe {
            let dd = new_c(n as u32);
            let mut acc = Cudd_addConst(dd, vals[0]);
            ffi::Cudd_Ref(acc);
            for i in 0..n {
                let v = ffi::Cudd_addIthVar(dd, i);
                ffi::Cudd_Ref(v);
                let kk = Cudd_addConst(dd, vals[(i as usize + 1) % vals.len()]);
                ffi::Cudd_Ref(kk);
                let t = if i % 2 == 0 { Cudd_addIte(dd, v, kk, acc) } else { Cudd_addIte(dd, v, acc, kk) };
                ffi::Cudd_Ref(t);
                ffi::Cudd_RecursiveDeref(dd, v);
                ffi::Cudd_RecursiveDeref(dd, kk);
                ffi::Cudd_RecursiveDeref(dd, acc);
                acc = t;
            }
            let mut roots = vec![acc];
            let mut vn = CNames::new(&names0);
            let r = Dddmp_cuddAddArrayStore(
                dd,
                std::ptr::null_mut(),
                1,
                roots.as_mut_ptr(),
                std::ptr::null_mut(),
                vn.ptr(),
                std::ptr::null_mut(),
                mode,
                varinfo,
                cpath(&cf).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
            );
            (r, vn.read())
        };
        let r = {
            let mut dd = new_r(n as u32);
            let mut acc = dd.add_const(vals[0]).unwrap();
            dd.ref_(acc);
            for i in 0..n {
                let v = dd.add_ith_var(i).unwrap();
                dd.ref_(v);
                let kk = dd.add_const(vals[(i as usize + 1) % vals.len()]).unwrap();
                dd.ref_(kk);
                let t = if i % 2 == 0 { dd.add_ite(v, kk, acc) } else { dd.add_ite(v, acc, kk) }.unwrap();
                dd.ref_(t);
                dd.recursive_deref(v);
                dd.recursive_deref(kk);
                dd.recursive_deref(acc);
                acc = t;
            }
            let mut vn = names0.clone();
            let vi = [DDDMP_VARIDS, DDDMP_VARPERMIDS, DDDMP_VARAUXIDS, DDDMP_VARNAMES, DDDMP_VARDEFAULT][varinfo as usize];
            let r = cudd_add_array_store(&mut dd, None, 1, &[acc], None, Some(&mut vn), None, mode, vi, Some(rf.to_str().unwrap()), None);
            (r, vn)
        };
        assert_eq!(c, r, "ADD store {}: (ret, names)", k);
        if c.0 == 0 {
            continue;
        }
        assert_same_file(&cf, &rf, &format!("ADD store {}", k));
        if mode == b'A' as i32 {
            /* Load by names into fresh managers. */
            let names = c.1.clone();
            let cl = unsafe {
                let dd = new_c(n as u32);
                let mut vn = CNames::new(&names);
                let mut proots: *mut *mut CDdNode = std::ptr::null_mut();
                let nr = Dddmp_cuddAddArrayLoad(
                    dd,
                    1,
                    std::ptr::null_mut(),
                    3,
                    vn.ptr(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    mode,
                    cpath(&cf).as_ptr() as *mut c_char,
                    std::ptr::null_mut(),
                    &mut proots,
                );
                let dags: Vec<i32> = (0..nr as usize).map(|i| ffi::Cudd_DagSize(*proots.add(i))).collect();
                (nr, dags, ffi::Cudd_CheckZeroRef(dd), ffi::Cudd_ReadNodeCount(dd) as i64)
            };
            let rl = {
                let mut dd = new_r(n as u32);
                let (nr, roots) = cudd_add_array_load(
                    &mut dd,
                    DDDMP_ROOT_MATCHLIST,
                    None,
                    DDDMP_VAR_MATCHNAMES,
                    Some(&names),
                    None,
                    None,
                    mode,
                    Some(cf.to_str().unwrap()),
                    None,
                );
                let dags: Vec<i32> = roots.unwrap_or_default().iter().map(|&g| dd.dag_size(g)).collect();
                (nr, dags, dd.check_zero_ref(), dd.read_node_count())
            };
            assert_eq!(cl, rl, "ADD load by names {}", k);
        }
    }
}

/* ------------------------------------------------------------------ */
/* Variable matching fallbacks                                          */
/* ------------------------------------------------------------------ */

/// DddmpCuddDdArrayLoad variable matching (dddmpLoad.c:739-836): auxids
/// or names that are not found in the manager ("ID matching forced (i)"
/// with the positional id i), NULL match names (ignored with a warning),
/// and the fallback to id matching when the file has no `.auxids` or no
/// `.suppvarnames`. The random sweep only matches names and auxids that
/// exist. Files stored with and without names/auxids, loaded by both
/// sides, roots compared by DAG size and truth table.
#[test]
fn bdd_load_match_fallbacks() {
    let n = 6;
    let p = perm(n);
    let file_names: Vec<Option<String>> = (0..n).map(|i| Some(format!("n{}", i))).collect();
    let file_aux: Vec<i32> = (0..n).map(|i| 10 + i).collect();
    /* Matching data given to the loader: some found, some not, some NULL. */
    let match_names: Vec<Option<String>> =
        vec![Some("n3".into()), None, Some("zz".into()), Some("n0".into()), Some("n1".into()), None];
    let match_aux: Vec<i32> = vec![13, 99, 10, 11, 5, 15];
    let mut k = 0;
    for &(with_names, with_aux) in &[(true, true), (false, false)] {
        for &mode in &[b'A' as i32, b'B' as i32] {
            k += 1;
            let f = scratch(&format!("match{}.c", k));
            unsafe {
                let dd = new_c(n as u32);
                let mut roots = build_c(dd);
                let mut pp = p.clone();
                assert_eq!(Cudd_ShuffleHeap(dd, pp.as_mut_ptr()), 1);
                let mut vn = CNames::new(&file_names);
                let mut ax = Some(file_aux.clone());
                let r = Dddmp_cuddBddArrayStore(
                    dd,
                    std::ptr::null_mut(),
                    2,
                    roots.as_mut_ptr(),
                    std::ptr::null_mut(),
                    if with_names { vn.ptr() } else { std::ptr::null_mut() },
                    if with_aux { opt_ptr(&mut ax) } else { std::ptr::null_mut() },
                    mode,
                    0,
                    cpath(&f).as_ptr() as *mut c_char,
                    std::ptr::null_mut(),
                );
                assert_eq!(r, 1);
                ffi::Cudd_Quit(dd);
            }
            for vm in [2, 3] {
                let rows: Vec<Vec<i32>> = (0..1 << n).map(|m| (0..n).map(|i| (m >> i) & 1).collect()).collect();
                let c = unsafe {
                    let dd = new_c(n as u32);
                    let mut vn = CNames::new(&match_names);
                    let mut ax = Some(match_aux.clone());
                    let mut proots: *mut *mut CDdNode = std::ptr::null_mut();
                    let nr = Dddmp_cuddBddArrayLoad(
                        dd,
                        1,
                        std::ptr::null_mut(),
                        vm,
                        vn.ptr(),
                        opt_ptr(&mut ax),
                        std::ptr::null_mut(),
                        mode,
                        cpath(&f).as_ptr() as *mut c_char,
                        std::ptr::null_mut(),
                        &mut proots,
                    );
                    let mut out = Vec::new();
                    for i in 0..nr as usize {
                        let g = *proots.add(i);
                        let tt: Vec<bool> = rows
                            .iter()
                            .map(|row| {
                                let mut a = row.clone();
                                ffi::Cudd_Eval(dd, g, a.as_mut_ptr()) == ffi::Cudd_ReadOne(dd)
                            })
                            .collect();
                        out.push((ffi::Cudd_DagSize(g), tt));
                    }
                    (nr, out, ffi::Cudd_ReadSize(dd), c_counters(dd))
                };
                let r = {
                    let mut dd = new_r(n as u32);
                    let vmm = [DDDMP_VAR_MATCHAUXIDS, DDDMP_VAR_MATCHNAMES][(vm - 2) as usize];
                    let (nr, roots) = cudd_bdd_array_load(
                        &mut dd,
                        DDDMP_ROOT_MATCHLIST,
                        None,
                        vmm,
                        Some(&match_names),
                        Some(&match_aux),
                        None,
                        mode,
                        Some(f.to_str().unwrap()),
                        None,
                    );
                    let mut out = Vec::new();
                    let one = dd.read_one();
                    for &g in roots.unwrap_or_default().iter() {
                        let tt: Vec<bool> = rows.iter().map(|row| dd.eval(g, row) == one).collect();
                        out.push((dd.dag_size(g), tt));
                    }
                    (nr, out, dd.read_size(), r_counters(&mut dd))
                };
                assert_eq!(c, r, "match fallback: names {} aux {} mode {} varmatch {}", with_names, with_aux, mode as u8 as char, vm);
            }
        }
    }
}

/* ------------------------------------------------------------------ */
/* Hand-written files: header parser corners                            */
/* ------------------------------------------------------------------ */

/// Loads the same file on both sides (BDD loader) and compares the result.
fn load_both_bdd(f: &std::path::Path, vm: c_int, names: &[Option<String>], mode: c_int, n: u32) -> (String, String) {
    let c = unsafe {
        let dd = new_c(n);
        let mut vn = CNames::new(names);
        let mut proots: *mut *mut CDdNode = std::ptr::null_mut();
        let nr = Dddmp_cuddBddArrayLoad(
            dd,
            1,
            std::ptr::null_mut(),
            vm,
            vn.ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            mode,
            cpath(f).as_ptr() as *mut c_char,
            std::ptr::null_mut(),
            &mut proots,
        );
        let size = ffi::Cudd_ReadSize(dd);
        let rows: Vec<Vec<i32>> = (0..1 << size).map(|m| (0..size).map(|i| (m >> i) & 1).collect()).collect();
        let mut out = Vec::new();
        for i in 0..nr.max(0) as usize {
            let g = *proots.add(i);
            let tt: Vec<bool> = rows
                .iter()
                .map(|row| {
                    let mut a = row.clone();
                    ffi::Cudd_Eval(dd, g, a.as_mut_ptr()) == ffi::Cudd_ReadOne(dd)
                })
                .collect();
            out.push((ffi::Cudd_DagSize(g), tt));
        }
        format!("{} {:?} size {} {:?}", nr, out, size, c_counters(dd))
    };
    let r = {
        let mut dd = new_r(n);
        let vmm = [DDDMP_VAR_MATCHIDS, DDDMP_VAR_MATCHPERMIDS, DDDMP_VAR_MATCHAUXIDS, DDDMP_VAR_MATCHNAMES][vm as usize];
        let (nr, roots) =
            cudd_bdd_array_load(&mut dd, DDDMP_ROOT_MATCHLIST, None, vmm, Some(names), None, None, mode, Some(f.to_str().unwrap()), None);
        let size = dd.read_size();
        let rows: Vec<Vec<i32>> = (0..1 << size).map(|m| (0..size).map(|i| (m >> i) & 1).collect()).collect();
        let one = dd.read_one();
        let mut out = Vec::new();
        for &g in roots.unwrap_or_default().iter() {
            let tt: Vec<bool> = rows.iter().map(|row| dd.eval(g, row) == one).collect();
            out.push((dd.dag_size(g), tt));
        }
        format!("{} {:?} size {} {:?}", nr, out, size, r_counters(&mut dd))
    };
    (c, r)
}

/// DddmpBddReadHeader (dddmpLoad.c:1275-1438): `#` comment lines, the
/// DDDMP-1.0 `.varnames` keyword, `.varinfo 4` node lines without extra
/// info, a keyword prefix match (`.ddname` read as `.dd`), header fields
/// in an unusual order, node lines spread over several lines, and
/// `.varinfo 2` (auxids) node lines.
#[test]
fn bdd_load_handwritten_headers() {
    let files: [&str; 3] = [
        "# comment line\n.ver DDDMP-1.0\n.mode A\n.varinfo 4\n.ddname legacy\n.nnodes 3\n.nvars 3\n.nsuppvars 2\n\
.varnames x z\n.ids 0 2\n.permids 0 2\n.nroots 1\n.rootids -3\n.nodes\n1 1 0 0\n2 1 1 -1\n3 0 1 2\n.end\n",
        ".ver DDDMP-2.0\n.mode A\n.varinfo 0\n# comment between fields\n.nvars 4\n.nnodes 3\n.nsuppvars 2\n\
.suppvarnames b d\n.orderedvarnames a b c d\n.ids 1 3\n.permids 3 1\n.nroots 2\n.rootnames r0 r1\n.rootids 3 -2\n.nodes\n1 T 1 0 0\n2 3 0 1 -1\n3   1\n1   1 2\n.end\n",
        ".ver DDDMP-2.0\n.mode A\n.varinfo 2\n.nnodes 3\n.nvars 2\n.nsuppvars 2\n.ids 0 1\n.permids 0 1\n.auxids 55 77\n.nroots 1\n.rootids 3\n.nodes\n1 T 1 0 0\n2 77 1 1 -1\n3 55 0 1 -2\n.end\n",
    ];
    let names: Vec<Option<String>> = vec![Some("z".into()), Some("d".into()), Some("x".into()), Some("b".into())];
    for (k, text) in files.iter().enumerate() {
        let f = scratch(&format!("hand{}.txt", k));
        std::fs::write(&f, text).unwrap();
        for vm in [0, 1, 3] {
            let (c, r) = load_both_bdd(&f, vm, &names, b'D' as i32, 4);
            assert_eq!(c, r, "hand-written file {} varmatch {}", k, vm);
        }
    }
}

/// DddmpBddReadHeaderCnf and DddmpReadCnfClauses (dddmpLoadCnf.c:560-843):
/// a lone `c` line (its next token, on the next line, is taken as the
/// comment word, so a `.ver` line there is skipped), a line that is
/// neither comment nor keyword, a clause spread over two lines, a last
/// clause without its terminating 0 (forced at end of file), and an
/// auxiliary variable that is not in `.cnfids`. Load modes 1 and 2.
#[test]
fn cnf_load_handwritten() {
    let text = "c # test\nc\nc .ver DDDMP-2.0\nc .nnodes 3\nc .nvars 3\nc .nsuppvars 2\nc .ids 0 2\nc .permids 0 2\n\
c .auxids 0 2\nc .cnfids 1 3\nc .nroots 1\nc .rootids 1\nx junk line\nc .nAddedCnfVar 1\np cnf 4 3\n1 -3 0\n4 3\n0\n-4 1 -3\n";
    let f = scratch("hand.cnf");
    std::fs::write(&f, text).unwrap();
    for mode in [1, 2] {
        let c = unsafe {
            let dd = new_c(3);
            let mut proots: *mut *mut CDdNode = std::ptr::null_mut();
            let mut nr = 0;
            let ret = Dddmp_cuddBddArrayLoadCnf(
                dd,
                1,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                mode,
                cpath(&f).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
                &mut proots,
                &mut nr,
            );
            let size = ffi::Cudd_ReadSize(dd);
            let rows: Vec<Vec<i32>> = (0..1 << size).map(|m| (0..size).map(|i| (m >> i) & 1).collect()).collect();
            let mut out = Vec::new();
            if ret == 1 && !proots.is_null() {
                for i in 0..nr as usize {
                    let g = *proots.add(i);
                    let tt: Vec<bool> = rows
                        .iter()
                        .map(|row| {
                            let mut a = row.clone();
                            ffi::Cudd_Eval(dd, g, a.as_mut_ptr()) == ffi::Cudd_ReadOne(dd)
                        })
                        .collect();
                    out.push((ffi::Cudd_DagSize(g), tt));
                }
            }
            format!("{} {} {:?} size {} {:?}", ret, nr, out, size, c_counters(dd))
        };
        let r = {
            let mut dd = new_r(3);
            let (ret, roots, nr) = cudd_bdd_array_load_cnf(
                &mut dd,
                DDDMP_ROOT_MATCHLIST,
                None,
                DDDMP_VAR_MATCHIDS,
                None,
                None,
                None,
                mode,
                Some(f.to_str().unwrap()),
                None,
            );
            let size = dd.read_size();
            let rows: Vec<Vec<i32>> = (0..1 << size).map(|m| (0..size).map(|i| (m >> i) & 1).collect()).collect();
            let one = dd.read_one();
            let mut out = Vec::new();
            for &g in roots.unwrap_or_default().iter() {
                let tt: Vec<bool> = rows.iter().map(|row| dd.eval(g, row) == one).collect();
                out.push((dd.dag_size(g), tt));
            }
            format!("{} {} {:?} size {} {:?}", ret, nr, out, size, r_counters(&mut dd))
        };
        assert_eq!(c, r, "hand-written CNF, load mode {}", mode);
    }
}

/* ------------------------------------------------------------------ */
/* CNF store of bigger BDDs and constant roots                          */
/* ------------------------------------------------------------------ */

/// DddmpDdNodesCountEdgesAndNumber / StoreCnfBest on a 45-variable BDD
/// pair (many shared nodes, long paths), with several edge-in and
/// path-length thresholds, plus constant roots (one and zero) mixed with
/// non-constant ones (rootStartLine stays -1, "Stored one or zero BDD"
/// warning). The random sweep uses at most 10 variables.
#[test]
fn cnf_store_big_best_and_constant_roots() {
    let n = 45;
    let mut k = 0;
    for mode in [0, 1, 2] {
        for (edge, path) in [(-1, -1), (0, -1), (1, 3), (2, 0), (-1, 5)] {
            if mode == 1 && (edge, path) != (-1, -1) {
                continue; /* thresholds are ignored by the maxterm mode */
            }
            k += 1;
            let (cf, rf) = (scratch(&format!("cnfbig{}.c", k)), scratch(&format!("cnfbig{}.r", k)));
            /* The maxterm mode, and the best mode without thresholds,
            ** enumerate all paths (2^(n-1) for the XOR): keep their BDDs
            ** small. */
            let nn = if mode == 1 || (mode == 2 && (edge, path) == (-1, -1)) { 12 } else { n };
            let c = unsafe {
                let dd = new_c(nn as u32);
                let mut roots = build_big_c(dd, nn);
                let one = ffi::Cudd_ReadOne(dd);
                roots.insert(1, one);
                roots.push(ffi::Cudd_ReadLogicZero(dd));
                let (mut cl, mut nv) = (0, 0);
                let mut cids = Some((0..nn).map(|i| 2 * i + 1).collect::<Vec<i32>>());
                let r = Dddmp_cuddBddArrayStoreCnf(
                    dd,
                    roots.as_mut_ptr(),
                    roots.len() as c_int,
                    mode,
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    opt_ptr(&mut cids),
                    1000,
                    edge,
                    path,
                    cpath(&cf).as_ptr() as *mut c_char,
                    std::ptr::null_mut(),
                    &mut cl,
                    &mut nv,
                );
                (r, cl, nv, ffi::Cudd_DebugCheck(dd), Cudd_CheckKeys(dd), c_counters(dd))
            };
            let r = {
                let mut dd = new_r(nn as u32);
                let mut roots = build_big_r(&mut dd, nn);
                let one = dd.read_one();
                roots.insert(1, one);
                roots.push(dd.read_logic_zero());
                let cids: Vec<i32> = (0..nn).map(|i| 2 * i + 1).collect();
                let m = [DddmpDecompCnfStoreType::Node, DddmpDecompCnfStoreType::Maxterm, DddmpDecompCnfStoreType::Best][mode as usize];
                let (r, cl, nv) = cudd_bdd_array_store_cnf(
                    &mut dd,
                    &roots,
                    roots.len() as i32,
                    m,
                    0,
                    None,
                    None,
                    None,
                    Some(&cids),
                    1000,
                    edge,
                    path,
                    Some(rf.to_str().unwrap()),
                    None,
                );
                let dc = dd.debug_check();
                let ck = dd.check_keys();
                (r, cl, nv, dc, ck, r_counters(&mut dd))
            };
            assert_same_file(&cf, &rf, &format!("big CNF mode {} edge {} path {}", mode, edge, path));
            assert_eq!(c, r, "big CNF mode {} edge {} path {}", mode, edge, path);
        }
    }
}

/* ------------------------------------------------------------------ */
/* ADD store and the constant table                                     */
/* ------------------------------------------------------------------ */

fn add_tree_c(dd: *mut CDdManager, level: i32, nvars: i32, k: &mut i32, leaves: &mut Vec<*mut CDdNode>) -> *mut CDdNode {
    unsafe {
        if level == nvars {
            let c = Cudd_addConst(dd, *k as f64 * 1.25 + 0.5);
            ffi::Cudd_Ref(c);
            leaves.push(c);
            *k += 1;
            return c;
        }
        let t = add_tree_c(dd, level + 1, nvars, k, leaves);
        let e = add_tree_c(dd, level + 1, nvars, k, leaves);
        let v = ffi::Cudd_addIthVar(dd, level);
        ffi::Cudd_Ref(v);
        let r = Cudd_addIte(dd, v, t, e);
        ffi::Cudd_Ref(r);
        ffi::Cudd_RecursiveDeref(dd, v);
        r
    }
}

fn add_tree_r(dd: &mut DdManager, level: i32, nvars: i32, k: &mut i32, leaves: &mut Vec<DdNode>) -> DdNode {
    if level == nvars {
        let c = dd.add_const(*k as f64 * 1.25 + 0.5).unwrap();
        dd.ref_(c);
        leaves.push(c);
        *k += 1;
        return c;
    }
    let t = add_tree_r(dd, level + 1, nvars, k, leaves);
    let e = add_tree_r(dd, level + 1, nvars, k, leaves);
    let v = dd.add_ith_var(level).unwrap();
    dd.ref_(v);
    let r = dd.add_ite(v, t, e).unwrap();
    dd.ref_(r);
    dd.recursive_deref(v);
    r
}

/// DddmpNumberAddNodes / RestoreInUniqueRecurAdd (dddmpNodeAdd.c, the
/// `if (1 || !Cudd_IsConstant(f))` of DddmpWriteNodeIndexAdd): an ADD
/// store writes node numbers in the `next` field of the constants too and
/// then sets it to NULL, cutting the collision chains of the constant
/// table (C defect, replicated). With 256 distinct leaves the chains are
/// long: after the store, `Cudd_addConst` of the same values must find
/// (or not find, creating a duplicate) the same constants on both sides,
/// and DebugCheck / CheckKeys / the counters must agree.
#[test]
fn add_store_cuts_constant_chains() {
    let nv = 8;
    let (cf, rf) = (scratch("addtree.c"), scratch("addtree.r"));
    let c = unsafe {
        let dd = new_c(nv as u32);
        let mut leaves = Vec::new();
        let mut k = 0;
        let f = add_tree_c(dd, 0, nv, &mut k, &mut leaves);
        let mut roots = vec![f];
        let r = Dddmp_cuddAddArrayStore(
            dd,
            std::ptr::null_mut(),
            1,
            roots.as_mut_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            b'A' as i32,
            4,
            cpath(&cf).as_ptr() as *mut c_char,
            std::ptr::null_mut(),
        );
        let same: Vec<bool> = (0..leaves.len()).map(|i| Cudd_addConst(dd, i as f64 * 1.25 + 0.5) == leaves[i]).collect();
        (r, same, ffi::Cudd_DebugCheck(dd), Cudd_CheckKeys(dd), ffi::Cudd_ReadKeys(dd), ffi::Cudd_ReadDead(dd))
    };
    let r = {
        let mut dd = new_r(nv as u32);
        let mut leaves = Vec::new();
        let mut k = 0;
        let f = add_tree_r(&mut dd, 0, nv, &mut k, &mut leaves);
        let r = cudd_add_array_store(&mut dd, None, 1, &[f], None, None, None, b'A' as i32, DDDMP_VARDEFAULT, Some(rf.to_str().unwrap()), None);
        let same: Vec<bool> = (0..leaves.len()).map(|i| dd.add_const(i as f64 * 1.25 + 0.5).unwrap() == leaves[i]).collect();
        let dc = dd.debug_check();
        let ck = dd.check_keys();
        (r, same, dc, ck, dd.read_keys(), dd.read_dead())
    };
    assert_same_file(&cf, &rf, "ADD tree store");
    eprintln!("constants still found after the store: C {} / Rust {}", c.1.iter().filter(|&&b| b).count(), r.1.iter().filter(|&&b| b).count());
    assert_eq!(c, r, "(ret, constants found again, DebugCheck, CheckKeys, keys, dead) after an ADD store");
}

/// DddmpCuddDdArrayLoad with tiny unique and computed tables: unique-table
/// resizings (16 -> 1936 slots) happen inside the `Cudd_bddIte` calls of
/// the load, with the binary-mode terminal entries of `pnodes`
/// unreferenced. (The load leaves too few dead nodes for a garbage
/// collection: 0 on both sides.) Same GC count, slots, roots and counters
/// required.
#[test]
fn bdd_load_tiny_tables() {
    let n = 120;
    for (k, &mode) in [b'A' as i32, b'B' as i32].iter().enumerate() {
        let f = scratch(&format!("tiny{}.c", k));
        unsafe {
            let dd = new_c(n as u32);
            let mut roots = build_big_c(dd, n);
            let r = Dddmp_cuddBddArrayStore(
                dd,
                std::ptr::null_mut(),
                2,
                roots.as_mut_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                mode,
                4,
                cpath(&f).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
            );
            assert_eq!(r, 1);
            ffi::Cudd_Quit(dd);
        }
        let c = unsafe {
            let dd = ffi::Cudd_Init(3, 0, 16, 64, 0);
            /* Some garbage to collect. */
            for i in 0..3 {
                let g = ffi::Cudd_bddXor(dd, ffi::Cudd_bddIthVar(dd, i), ffi::Cudd_bddIthVar(dd, (i + 1) % 3));
                ffi::Cudd_Ref(g);
                ffi::Cudd_RecursiveDeref(dd, g);
            }
            let mut proots: *mut *mut CDdNode = std::ptr::null_mut();
            let nr = Dddmp_cuddBddArrayLoad(
                dd,
                1,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                mode,
                cpath(&f).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
                &mut proots,
            );
            let dags: Vec<i32> = (0..nr as usize).map(|i| ffi::Cudd_DagSize(*proots.add(i))).collect();
            (nr, dags, ffi::Cudd_ReadGarbageCollections(dd), ffi::Cudd_ReadSlots(dd), c_counters(dd))
        };
        let r = {
            let mut dd = DdManager::init(3, 0, 16, 64, 0).unwrap();
            for i in 0..3 {
                let a = dd.bdd_ith_var(i).unwrap();
                let b = dd.bdd_ith_var((i + 1) % 3).unwrap();
                let g = dd.bdd_xor(a, b).unwrap();
                dd.ref_(g);
                dd.recursive_deref(g);
            }
            let (nr, roots) = cudd_bdd_array_load(
                &mut dd,
                DDDMP_ROOT_MATCHLIST,
                None,
                DDDMP_VAR_MATCHIDS,
                None,
                None,
                None,
                mode,
                Some(f.to_str().unwrap()),
                None,
            );
            let dags: Vec<i32> = roots.unwrap_or_default().iter().map(|&g| dd.dag_size(g)).collect();
            (nr, dags, dd.read_garbage_collections() as c_int, dd.read_slots(), r_counters(&mut dd))
        };
        eprintln!("tiny-table load mode {}: C {:?}", mode as u8 as char, c);
        assert_eq!(format!("{:?}", c), format!("{:?}", r), "tiny-table load mode {}", mode as u8 as char);
    }
}

/// DddmpCuddBddArrayStore applied to 0-1 ADDs (Cudd_BddToAdd): the BDD
/// numbering gives every constant the index 1 (DddmpReadNodeIndexBdd)
/// while counting both constants in `.nnodes`, NodeTextStoreBdd writes the
/// ADD zero as a `0 0 0` leaf, NodeBinaryStoreBdd codes the else edge to
/// the zero leaf as an absolute id. Garbage files, but they must be the
/// same bytes, with the same manager state afterwards.
#[test]
fn bdd_store_of_01_add() {
    for (k, &(mode, varinfo)) in [(b'A' as i32, 4), (b'A' as i32, 0), (b'B' as i32, 0)].iter().enumerate() {
        let (cf, rf) = (scratch(&format!("add01_{}.c", k)), scratch(&format!("add01_{}.r", k)));
        let c = unsafe {
            let dd = new_c(4);
            let roots = build_c(dd);
            let mut adds: Vec<*mut CDdNode> = roots
                .iter()
                .map(|&f| {
                    let a = Cudd_BddToAdd(dd, f);
                    ffi::Cudd_Ref(a);
                    a
                })
                .collect();
            let r = Dddmp_cuddBddArrayStore(
                dd,
                std::ptr::null_mut(),
                2,
                adds.as_mut_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                mode,
                varinfo,
                cpath(&cf).as_ptr() as *mut c_char,
                std::ptr::null_mut(),
            );
            (r, ffi::Cudd_DebugCheck(dd), Cudd_CheckKeys(dd), c_counters(dd))
        };
        let r = {
            let mut dd = new_r(4);
            let roots = build_r(&mut dd);
            let adds: Vec<DdNode> = roots
                .iter()
                .map(|&f| {
                    let a = dd.bdd_to_add(f).unwrap();
                    dd.ref_(a);
                    a
                })
                .collect();
            let vi = [DDDMP_VARIDS, DDDMP_VARPERMIDS, DDDMP_VARAUXIDS, DDDMP_VARNAMES, DDDMP_VARDEFAULT][varinfo as usize];
            let r = cudd_bdd_array_store(&mut dd, None, 2, &adds, None, None, None, mode, vi, Some(rf.to_str().unwrap()), None);
            let dc = dd.debug_check();
            let ck = dd.check_keys();
            (r, dc, ck, r_counters(&mut dd))
        };
        assert_same_file(&cf, &rf, &format!("0-1 ADD via BDD store {}", k));
        assert_eq!(c, r, "0-1 ADD via BDD store {}", k);
    }
}

/// CNF ids of 2^30 and more (C defect, CD-124 (c), kept): C stores `id << 1` in
/// the pointer-sized `next` field, but DddmpSetVisitedCnf and
/// DddmpClearVisitedCnf (dddmpNodeCnf.c:359, 489) cast it to `int`, so these ids
/// are read back negative. The port keeps `id << 1` in 32 bits and shifts it as
/// signed, which gives the same file.
#[test]
fn cnf_store_large_ids() {
    let n = 4;
    let max = i32::MAX;
    for (k, (cnf_ids, id_initial)) in [
        (vec![1, 2, 3, 4], 1 << 30),
        (vec![(1 << 30) - 1, 1 << 30, (1 << 30) + 1, max - 20], 5),
        (vec![max - 3, max - 2, max - 1, max], max - 40),
    ]
    .into_iter()
    .enumerate()
    {
        for (mode, m) in
            [DddmpDecompCnfStoreType::Node, DddmpDecompCnfStoreType::Maxterm, DddmpDecompCnfStoreType::Best].into_iter().enumerate()
        {
            let what = format!("large ids {} mode {}", k, mode);
            let (cf, rf) = (scratch(&format!("cnfbig{}_{}.c", k, mode)), scratch(&format!("cnfbig{}_{}.r", k, mode)));
            // SAFETY: valid manager and roots; the id array has one entry per variable.
            let c = unsafe {
                let dd = new_c(n as u32);
                let mut roots = build_c(dd);
                let mut ids = Some(cnf_ids.clone());
                let (mut cl, mut nv) = (0, 0);
                let r = Dddmp_cuddBddArrayStoreCnf(
                    dd,
                    roots.as_mut_ptr(),
                    2,
                    mode as c_int,
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    opt_ptr(&mut ids),
                    id_initial,
                    -1,
                    -1,
                    cpath(&cf).as_ptr() as *mut c_char,
                    std::ptr::null_mut(),
                    &mut cl,
                    &mut nv,
                );
                (r, cl, nv, ffi::Cudd_DebugCheck(dd), Cudd_CheckKeys(dd), c_counters(dd))
            };
            let r = {
                let mut dd = new_r(n as u32);
                let roots = build_r(&mut dd);
                let (r, cl, nv) = cudd_bdd_array_store_cnf(
                    &mut dd,
                    &roots,
                    2,
                    m,
                    0,
                    None,
                    None,
                    None,
                    Some(&cnf_ids),
                    id_initial,
                    -1,
                    -1,
                    Some(rf.to_str().unwrap()),
                    None,
                );
                (r, cl, nv, dd.debug_check(), dd.check_keys(), r_counters(&mut dd))
            };
            assert_same_file(&cf, &rf, &what);
            assert_eq!(c, r, "{}: (ret, clauses, newvars, DebugCheck, CheckKeys, counters)", what);
            if k == 0 && mode == 0 {
                let text = std::fs::read_to_string(&cf).unwrap();
                assert!(text.contains("\n--1073741821 0"), "the C defect is gone; update CD-124 (c)");
            }
        }
    }
}
