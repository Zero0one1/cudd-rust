//! V-cov (`verif-cov/REPORT.md`): the single-root dddmp stores
//! `Dddmp_cuddBddStorePrefix` and `Dddmp_cuddBddStoreSmv`, which no other
//! suite calls (the array versions are covered by `dddmp_g6`). Each is run
//! on the C library and on the port, with and without variable / root /
//! model names, and to a named file and to an open stream; the files must
//! be equal after the node-name normalisation of `dddmp_g6`.

use std::ffi::CString;
use std::os::raw::{c_char, c_int};

use cudd::dddmp::store_misc::{cudd_bdd_store_prefix, cudd_bdd_store_smv};
use cudd::DdManager;
use difftest::ffi::{self, DdManager as CMgr, DdNode as CNode};
use difftest::ops_g6::normalize_node_names;

type CStore = unsafe extern "C" fn(
    *mut CMgr,
    c_int,
    *mut CNode,
    *mut *mut c_char,
    *mut *mut c_char,
    *mut c_char,
    *mut c_char,
    *mut ffi::FILE,
) -> c_int;

extern "C" {
    fn Dddmp_cuddBddStorePrefix(
        dd: *mut CMgr,
        n_roots: c_int,
        f: *mut CNode,
        inames: *mut *mut c_char,
        onames: *mut *mut c_char,
        model: *mut c_char,
        fname: *mut c_char,
        fp: *mut ffi::FILE,
    ) -> c_int;
    fn Dddmp_cuddBddStoreSmv(
        dd: *mut CMgr,
        n_roots: c_int,
        f: *mut CNode,
        inames: *mut *mut c_char,
        onames: *mut *mut c_char,
        model: *mut c_char,
        fname: *mut c_char,
        fp: *mut ffi::FILE,
    ) -> c_int;
    fn fopen(path: *const c_char, mode: *const c_char) -> *mut ffi::FILE;
}

const N: i32 = 4;

#[allow(clippy::too_many_arguments)]
fn r_store(
    kind: usize,
    dd: &mut DdManager,
    g: cudd::DdNode,
    inp: Option<&[Option<String>]>,
    onp: Option<&[Option<String>]>,
    mp: Option<&str>,
    fname: Option<&str>,
    fp: Option<&mut dyn std::io::Write>,
) -> i32 {
    if kind == 0 {
        cudd_bdd_store_prefix(dd, 1, g, inp, onp, mp, fname, fp)
    } else {
        cudd_bdd_store_smv(dd, 1, g, inp, onp, mp, fname, fp)
    }
}

#[test]
fn single_root_prefix_and_smv_stores_match_c() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cov_dddmp");
    std::fs::create_dir_all(&dir).unwrap();
    let names: Vec<Option<String>> = (0..N).map(|i| Some(format!("v{}", i))).collect();
    let onames: Vec<Option<String>> = vec![Some("out".to_string())];
    let mut compared = 0;
    for kind in 0..2 {
        let cfun: CStore = if kind == 0 { Dddmp_cuddBddStorePrefix } else { Dddmp_cuddBddStoreSmv };
        for variant in 0..4 {
            let with_names = variant & 1 != 0;
            let to_stream = variant & 2 != 0;
            let cpath = dir.join(format!("c_{}_{}.txt", kind, variant));
            let rpath = dir.join(format!("r_{}_{}.txt", kind, variant));
            // C side.
            // SAFETY: plain C calls on a manager owned here; the name arrays
            // and strings outlive the call; the FILE is closed afterwards.
            let cret = unsafe {
                let dd = ffi::Cudd_Init(N as u32, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
                let a = ffi::Cudd_bddAnd(dd, ffi::Cudd_bddIthVar(dd, 0), ffi::Cudd_bddIthVar(dd, 1));
                ffi::Cudd_Ref(a);
                let nx2 = (ffi::Cudd_bddIthVar(dd, 2) as usize ^ 1) as *mut CNode;
                let f = ffi::Cudd_bddOr(dd, a, nx2);
                ffi::Cudd_Ref(f);
                let g = ffi::Cudd_bddXor(dd, f, ffi::Cudd_bddIthVar(dd, 3));
                ffi::Cudd_Ref(g);
                let cn: Vec<CString> = names.iter().map(|s| CString::new(s.clone().unwrap()).unwrap()).collect();
                let mut cnp: Vec<*mut c_char> = cn.iter().map(|s| s.as_ptr() as *mut c_char).collect();
                let co = CString::new("out").unwrap();
                let mut cop = vec![co.as_ptr() as *mut c_char];
                let model = CString::new("m").unwrap();
                let fname = CString::new(cpath.to_str().unwrap()).unwrap();
                let (inp, onp, mp) = if with_names {
                    (cnp.as_mut_ptr(), cop.as_mut_ptr(), model.as_ptr() as *mut c_char)
                } else {
                    (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut())
                };
                let r = if to_stream {
                    let fp = fopen(fname.as_ptr(), b"w\0".as_ptr() as *const c_char);
                    assert!(!fp.is_null());
                    let r = cfun(dd, 1, g, inp, onp, mp, std::ptr::null_mut(), fp);
                    ffi::fclose(fp);
                    r
                } else {
                    cfun(dd, 1, g, inp, onp, mp, fname.as_ptr() as *mut c_char, std::ptr::null_mut())
                };
                for n in [a, f, g] {
                    ffi::Cudd_RecursiveDeref(dd, n);
                }
                assert_eq!(ffi::Cudd_CheckZeroRef(dd), 0);
                ffi::Cudd_Quit(dd);
                r
            };
            // Rust side.
            let mut dd = DdManager::init(N as u32, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
            let (x0, x1, x2, x3) =
                (dd.bdd_ith_var(0).unwrap(), dd.bdd_ith_var(1).unwrap(), dd.bdd_ith_var(2).unwrap(), dd.bdd_ith_var(3).unwrap());
            let a = dd.bdd_and(x0, x1).unwrap();
            dd.ref_(a);
            let f = dd.bdd_or(a, x2.not()).unwrap();
            dd.ref_(f);
            let g = dd.bdd_xor(f, x3).unwrap();
            dd.ref_(g);
            let (inp, onp, mp) = if with_names {
                (Some(&names[..]), Some(&onames[..]), Some("m"))
            } else {
                (None, None, None)
            };
            let rret = if to_stream {
                let mut file = std::fs::File::create(&rpath).unwrap();
                r_store(kind, &mut dd, g, inp, onp, mp, None, Some(&mut file))
            } else {
                r_store(kind, &mut dd, g, inp, onp, mp, Some(rpath.to_str().unwrap()), None)
            };
            for n in [a, f, g] {
                dd.recursive_deref(n);
            }
            assert_eq!(dd.check_zero_ref(), 0);
            assert_eq!(cret, rret, "kind {} variant {}: return values", kind, variant);
            let c = normalize_node_names(&std::fs::read_to_string(&cpath).unwrap());
            let r = normalize_node_names(&std::fs::read_to_string(&rpath).unwrap());
            assert!(!c.is_empty());
            assert_eq!(c, r, "kind {} variant {}: files differ", kind, variant);
            compared += 1;
        }
    }
    assert_eq!(compared, 8);
}
