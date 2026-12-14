//! Regression test (APPDIFF): `Cudd_DumpDot` and `Cudd_DumpDDcal` with a
//! NULL entry in `inames`, C vs Rust.
//!
//! nanotrav's `Bnet_bddArrayDump` sets the names of variables that are not
//! inputs or present states to NULL (e.g. the next-state variables of the
//! transition relation dumped by `-closure`/`-envelope` with `-dumpfile`).
//! C's dot dump prints such a variable as its index (`" 28 "`) and the
//! DDcal header as `v28`; the DDcal node lines pass the NULL to `%s`, which
//! glibc prints as `(null)`. The port used to fill the names with the
//! string `"(null)"` because `&str` entries cannot be NULL, so the dot
//! and DDcal header lines differed (appdiff nanotrav seed 1, cases 287,
//! 598, 663). `dump_dot_nullable`/`dump_ddcal_nullable` take
//! `Option<&str>` entries.

use difftest::ffi;
use difftest::ops_g5::{norm_ddcal, norm_dot, MemFile};
use std::ffi::CString;
use std::os::raw::{c_char, c_int};

extern "C" {
    fn Cudd_DumpDot(
        dd: *mut ffi::DdManager,
        n: c_int,
        f: *mut *mut ffi::DdNode,
        inames: *const *const c_char,
        onames: *const *const c_char,
        fp: *mut ffi::FILE,
    ) -> c_int;
    fn Cudd_DumpDDcal(
        dd: *mut ffi::DdManager,
        n: c_int,
        f: *mut *mut ffi::DdNode,
        inames: *const *const c_char,
        onames: *const *const c_char,
        fp: *mut ffi::FILE,
    ) -> c_int;
}

const NVARS: usize = 5;

/// Names with NULL entries at the odd indices.
fn names() -> Vec<Option<String>> {
    (0..NVARS).map(|i| if i % 2 == 0 { Some(format!("x{}", i)) } else { None }).collect()
}

/// The same function in each library: a chain of ands and ors over all
/// variables, so every variable is in the support.
fn c_dumps(kind: u8) -> String {
    let names = names();
    let cn: Vec<Option<CString>> = names.iter().map(|n| n.as_ref().map(|s| CString::new(s.as_str()).unwrap())).collect();
    let ip: Vec<*const c_char> = cn.iter().map(|c| c.as_ref().map_or(std::ptr::null(), |c| c.as_ptr())).collect();
    let on = [CString::new("F").unwrap()];
    let op: Vec<*const c_char> = on.iter().map(|c| c.as_ptr()).collect();
    // SAFETY: plain C calls on a fresh manager; the name arrays outlive them.
    unsafe {
        let dd = ffi::Cudd_Init(NVARS as u32, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 1 << 30);
        let mut f = ffi::Cudd_bddIthVar(dd, 0);
        ffi::Cudd_Ref(f);
        for i in 1..NVARS {
            let v = ffi::Cudd_bddIthVar(dd, i as c_int);
            let g = if i % 2 == 1 { ffi::Cudd_bddAnd(dd, f, v) } else { ffi::Cudd_bddOr(dd, f, v) };
            ffi::Cudd_Ref(g);
            ffi::Cudd_RecursiveDeref(dd, f);
            f = g;
        }
        let m = MemFile::new();
        let mut fs = [f];
        let r = match kind {
            0 => Cudd_DumpDot(dd, 1, fs.as_mut_ptr(), ip.as_ptr(), op.as_ptr(), m.fp),
            _ => Cudd_DumpDDcal(dd, 1, fs.as_mut_ptr(), ip.as_ptr(), op.as_ptr(), m.fp),
        };
        assert_eq!(r, 1);
        let text = m.finish();
        ffi::Cudd_RecursiveDeref(dd, f);
        ffi::Cudd_Quit(dd);
        text
    }
}

fn r_dumps(kind: u8) -> String {
    let names = names();
    let inames: Vec<Option<&str>> = names.iter().map(|n| n.as_deref()).collect();
    let mut dd = cudd::DdManager::init(NVARS as u32, 0, 256, 262144, 1 << 30).unwrap();
    let mut f = dd.bdd_ith_var(0).unwrap();
    dd.ref_(f);
    for i in 1..NVARS {
        let v = dd.bdd_ith_var(i as i32).unwrap();
        let g = if i % 2 == 1 { dd.bdd_and(f, v) } else { dd.bdd_or(f, v) }.unwrap();
        dd.ref_(g);
        dd.recursive_deref(f);
        f = g;
    }
    let mut buf = Vec::new();
    let r = match kind {
        0 => dd.dump_dot_nullable(1, &[f], Some(&inames), Some(&["F"]), &mut buf),
        _ => dd.dump_ddcal_nullable(1, &[f], Some(&inames), Some(&["F"]), &mut buf),
    };
    assert_eq!(r, 1);
    dd.recursive_deref(f);
    String::from_utf8(buf).unwrap()
}

#[test]
fn dump_dot_null_inames() {
    let c = c_dumps(0);
    let r = r_dumps(0);
    assert!(c.contains("\" 1 \" -> "), "C dot:\n{}", c);
    assert_eq!(norm_dot(&c), norm_dot(&r), "C:\n{}\nRust:\n{}", c, r);
}

#[test]
fn dump_ddcal_null_inames() {
    let c = c_dumps(1);
    let r = r_dumps(1);
    assert!(c.starts_with("x0 * v1 * "), "C ddcal:\n{}", c);
    assert!(c.contains("(null)"), "C ddcal:\n{}", c);
    assert_eq!(norm_ddcal(&c), norm_ddcal(&r), "C:\n{}\nRust:\n{}", c, r);
}
