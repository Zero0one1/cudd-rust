//! V-gaps: `Cudd_PrintInfo` text against the C library.
//!
//! The report covers the manager's parameters and statistics, including the
//! computed-table profile of `cuddCacheProfile` (mutation study survivor
//! M034, a diagnostics path no other test compared). Same workload on both
//! sides; every line must match except those whose values depend on node
//! addresses or the clock (listed in `SOFT`): there only the label must
//! match.

use cudd::{CuddReorderingType as R, DdManager, DdNode};
use difftest::ffi::{self, DdManager as CMgr, DdNode as CNode};
use std::os::raw::{c_char, c_int};

extern "C" {
    fn Cudd_PrintInfo(dd: *mut CMgr, fp: *mut ffi::FILE) -> c_int;
    fn Cudd_ReduceHeap(dd: *mut CMgr, h: c_int, minsize: c_int) -> c_int;
    fn open_memstream(ptr: *mut *mut c_char, sizeloc: *mut usize) -> *mut ffi::FILE;
    fn fclose(f: *mut ffi::FILE) -> c_int;
    fn free(p: *mut std::ffi::c_void);
}

/// Lines whose values depend on addresses (cache and unique-table hashing)
/// or on time: compared by label only.
const SOFT: &[&str] = &[
    "Number of cache entries",
    "Number of cache look-ups",
    "Number of cache hits",
    "Number of cache insertions",
    "Number of cache collisions",
    "Number of cache deletions",
    "Cache used slots",
    "Soft limit for cache size",
    "Used buckets in unique table",
    "Memory in use",
    "Time for reordering",
    "Total time",
    "Time for garbage collection",
    "Time for reordering",
];

fn label(line: &str) -> &str {
    match line.find([':', '=']) {
        Some(i) => line[..i].trim(),
        None => line.trim(),
    }
}

fn compare(c: &str, r: &str) -> usize {
    let (cl, rl): (Vec<&str>, Vec<&str>) = (c.lines().collect(), r.lines().collect());
    assert_eq!(
        cl.iter().map(|l| label(l)).collect::<Vec<_>>(),
        rl.iter().map(|l| label(l)).collect::<Vec<_>>(),
        "PrintInfo labels differ:\nC:\n{}\nRust:\n{}",
        c,
        r
    );
    let mut hard = 0;
    for (a, b) in cl.iter().zip(&rl) {
        if SOFT.iter().any(|s| label(a).starts_with(s)) {
            continue;
        }
        assert_eq!(a, b, "PrintInfo line differs:\nC:\n{}\nRust:\n{}", c, r);
        hard += 1;
    }
    if std::env::var_os("PI_TRACE").is_some() {
        eprintln!("{}\n{} of {} lines compared exactly", c, hard, cl.len());
    }
    hard
}

fn workload_rust(dd: &mut DdManager) {
    let x: Vec<DdNode> = (0..8).map(|i| dd.bdd_ith_var(i).unwrap()).collect();
    let mut acc = dd.read_logic_zero();
    dd.ref_(acc);
    for i in 0..4 {
        let t = dd.bdd_and(x[i], x[7 - i]).unwrap();
        dd.ref_(t);
        let n = dd.bdd_or(acc, t).unwrap();
        dd.ref_(n);
        dd.recursive_deref(t);
        dd.recursive_deref(acc);
        acc = n;
    }
    assert_eq!(dd.reduce_heap(R::Sift, 0), 1);
    let z = dd.zdd_ith_var(3).unwrap();
    dd.ref_(z);
    dd.recursive_deref_zdd(z);
    dd.recursive_deref(acc);
}

unsafe fn workload_c(dd: *mut CMgr) {
    let x: Vec<*mut CNode> = (0..8).map(|i| ffi::Cudd_bddIthVar(dd, i)).collect();
    let mut acc = ffi::Cudd_ReadLogicZero(dd);
    ffi::Cudd_Ref(acc);
    for i in 0..4 {
        let t = ffi::Cudd_bddAnd(dd, x[i], x[7 - i]);
        ffi::Cudd_Ref(t);
        let n = ffi::Cudd_bddOr(dd, acc, t);
        ffi::Cudd_Ref(n);
        ffi::Cudd_RecursiveDeref(dd, t);
        ffi::Cudd_RecursiveDeref(dd, acc);
        acc = n;
    }
    assert_eq!(Cudd_ReduceHeap(dd, R::Sift as c_int, 0), 1);
    let z = Cudd_zddIthVar(dd, 3);
    ffi::Cudd_Ref(z);
    Cudd_RecursiveDerefZdd(dd, z);
    ffi::Cudd_RecursiveDeref(dd, acc);
}

extern "C" {
    fn Cudd_zddIthVar(dd: *mut CMgr, i: c_int) -> *mut CNode;
    fn Cudd_RecursiveDerefZdd(dd: *mut CMgr, n: *mut CNode);
}

#[test]
fn print_info_matches_c() {
    // SAFETY: plain C calls on a manager created and freed here; the
    // memory stream is closed before its buffer is read and freed.
    let c_text = unsafe {
        let dd = ffi::Cudd_Init(0, 0, 256, 4096, 0);
        workload_c(dd);
        let mut buf: *mut c_char = std::ptr::null_mut();
        let mut size = 0usize;
        let fp = open_memstream(&mut buf, &mut size);
        assert!(!fp.is_null());
        assert_eq!(Cudd_PrintInfo(dd, fp), 1);
        fclose(fp);
        let s = String::from_utf8_lossy(std::slice::from_raw_parts(buf as *const u8, size)).to_string();
        free(buf as *mut std::ffi::c_void);
        ffi::Cudd_Quit(dd);
        s
    };
    let mut dd = DdManager::init(0, 0, 256, 4096, 0).unwrap();
    workload_rust(&mut dd);
    let mut out = Vec::new();
    assert_eq!(dd.print_info(&mut out), 1);
    let r_text = String::from_utf8(out).unwrap();
    assert!(c_text.contains("Cache used slots"), "C text without the cache profile:\n{}", c_text);
    assert!(compare(&c_text, &r_text) >= 30);
}
