//! FFI bindings to the C support libraries in `libcudd.a` and helpers for
//! the differential tests in `tests/`. This crate is test-only; `unsafe` is
//! confined here (the `cudd` crate forbids it).
#![allow(non_camel_case_types, non_snake_case, clippy::missing_safety_doc)]

use std::ffi::CStr;
use std::os::raw::{c_char, c_double, c_int, c_uint, c_void};

/// Opaque C `FILE`.
#[repr(C)]
pub struct FILE {
    _p: [u8; 0],
}

extern "C" {
    pub fn open_memstream(ptr: *mut *mut c_char, size: *mut usize) -> *mut FILE;
    pub fn fmemopen(buf: *mut c_void, size: usize, mode: *const c_char) -> *mut FILE;
    pub fn fclose(fp: *mut FILE) -> c_int;
    pub fn free(p: *mut c_void);
    pub fn snprintf(buf: *mut c_char, n: usize, fmt: *const c_char, ...) -> c_int;
}

/// Runs `f` with a C `FILE *` writing to memory and returns what was written.
pub fn capture<R>(f: impl FnOnce(*mut FILE) -> R) -> (R, String) {
    unsafe {
        let mut buf: *mut c_char = std::ptr::null_mut();
        let mut size: usize = 0;
        let fp = open_memstream(&mut buf, &mut size);
        assert!(!fp.is_null());
        let r = f(fp);
        fclose(fp);
        let s = if buf.is_null() {
            String::new()
        } else {
            let bytes = std::slice::from_raw_parts(buf as *const u8, size).to_vec();
            free(buf as *mut c_void);
            String::from_utf8(bytes).expect("C output is UTF-8")
        };
        (r, s)
    }
}

/// C `snprintf(buf, n, fmt, prec, v)` for a float conversion with `.*`.
pub fn c_format_prec(fmt: &str, prec: i32, v: f64) -> String {
    let cfmt = std::ffi::CString::new(fmt).unwrap();
    let mut buf = vec![0u8; 512];
    unsafe {
        let n = snprintf(buf.as_mut_ptr() as *mut c_char, buf.len(), cfmt.as_ptr(), prec as c_int, v as c_double);
        assert!(n >= 0 && (n as usize) < buf.len(), "snprintf output too long");
        buf.truncate(n as usize);
    }
    String::from_utf8(buf).unwrap()
}

// ---------------------------------------------------------------- st

#[repr(C)]
pub struct st_table {
    _p: [u8; 0],
}
#[repr(C)]
pub struct st_generator {
    _p: [u8; 0],
}
pub type st_compare_t = Option<unsafe extern "C" fn(*const c_void, *const c_void) -> c_int>;
pub type st_hash_t = Option<unsafe extern "C" fn(*const c_void, c_int) -> c_int>;
pub type st_foreach_t = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> c_int;
pub const ST_CONTINUE: c_int = 0;
pub const ST_STOP: c_int = 1;
pub const ST_DELETE: c_int = 2;

extern "C" {
    pub fn st_init_table(compare: st_compare_t, hash: st_hash_t) -> *mut st_table;
    pub fn st_init_table_with_params(
        compare: st_compare_t,
        hash: st_hash_t,
        size: c_int,
        density: c_int,
        grow_factor: c_double,
        reorder_flag: c_int,
    ) -> *mut st_table;
    pub fn st_free_table(t: *mut st_table);
    pub fn st_lookup(t: *mut st_table, key: *const c_void, value: *mut *mut c_void) -> c_int;
    pub fn st_insert(t: *mut st_table, key: *mut c_void, value: *mut c_void) -> c_int;
    pub fn st_add_direct(t: *mut st_table, key: *mut c_void, value: *mut c_void) -> c_int;
    pub fn st_find_or_add(t: *mut st_table, key: *mut c_void, slot: *mut *mut *mut c_void) -> c_int;
    pub fn st_find(t: *mut st_table, key: *const c_void, slot: *mut *mut *mut c_void) -> c_int;
    pub fn st_copy(t: *const st_table) -> *mut st_table;
    pub fn st_delete(t: *mut st_table, keyp: *mut *mut c_void, value: *mut *mut c_void) -> c_int;
    pub fn st_count(t: *const st_table) -> c_int;
    pub fn st_foreach(t: *mut st_table, func: st_foreach_t, arg: *mut c_void) -> c_int;
    pub fn st_strhash(s: *const c_void, modulus: c_int) -> c_int;
    pub fn st_numhash(x: *const c_void, size: c_int) -> c_int;
    pub fn st_ptrhash(x: *const c_void, size: c_int) -> c_int;
    pub fn st_numcmp(x: *const c_void, y: *const c_void) -> c_int;
    pub fn st_ptrcmp(x: *const c_void, y: *const c_void) -> c_int;
    pub fn st_init_gen(t: *const st_table) -> *mut st_generator;
    pub fn st_gen(g: *mut st_generator, key: *mut *mut c_void, value: *mut *mut c_void) -> c_int;
    pub fn st_free_gen(g: *mut st_generator);
    pub fn strcmp(a: *const c_char, b: *const c_char) -> c_int;
}

/// All (key, value) pairs of a C table in generator order.
pub unsafe fn st_items(t: *mut st_table) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    let g = st_init_gen(t);
    let mut k: *mut c_void = std::ptr::null_mut();
    let mut val: *mut c_void = std::ptr::null_mut();
    while st_gen(g, &mut k, &mut val) != 0 {
        v.push((k as usize, val as usize));
    }
    st_free_gen(g);
    v
}

// ---------------------------------------------------------------- mtr

/// Layout of the C `MtrNode` (64-bit build).
#[repr(C)]
pub struct CMtrNode {
    pub flags: u32,
    pub low: u32,
    pub size: u32,
    pub index: u32,
    pub parent: *mut CMtrNode,
    pub child: *mut CMtrNode,
    pub elder: *mut CMtrNode,
    pub younger: *mut CMtrNode,
}

extern "C" {
    pub fn Mtr_AllocNode() -> *mut CMtrNode;
    pub fn Mtr_DeallocNode(node: *mut CMtrNode);
    pub fn Mtr_InitTree() -> *mut CMtrNode;
    pub fn Mtr_FreeTree(node: *mut CMtrNode);
    pub fn Mtr_CopyTree(node: *const CMtrNode, expansion: c_int) -> *mut CMtrNode;
    pub fn Mtr_MakeFirstChild(parent: *mut CMtrNode, child: *mut CMtrNode);
    pub fn Mtr_MakeLastChild(parent: *mut CMtrNode, child: *mut CMtrNode);
    pub fn Mtr_CreateFirstChild(parent: *mut CMtrNode) -> *mut CMtrNode;
    pub fn Mtr_CreateLastChild(parent: *mut CMtrNode) -> *mut CMtrNode;
    pub fn Mtr_MakeNextSibling(first: *mut CMtrNode, second: *mut CMtrNode);
    pub fn Mtr_InitGroupTree(lower: c_int, size: c_int) -> *mut CMtrNode;
    pub fn Mtr_MakeGroup(root: *mut CMtrNode, low: c_uint, size: c_uint, flags: c_uint) -> *mut CMtrNode;
    pub fn Mtr_DissolveGroup(group: *mut CMtrNode) -> *mut CMtrNode;
    pub fn Mtr_FindGroup(root: *mut CMtrNode, low: c_uint, size: c_uint) -> *mut CMtrNode;
    pub fn Mtr_SwapGroups(first: *mut CMtrNode, second: *mut CMtrNode) -> c_int;
    pub fn Mtr_ReorderGroups(treenode: *mut CMtrNode, permutation: *mut c_int);
    pub fn Mtr_PrintGroupedOrder(root: *const CMtrNode, invperm: *const c_int, fp: *mut FILE) -> c_int;
    pub fn Mtr_ReadGroups(fp: *mut FILE, nleaves: c_int) -> *mut CMtrNode;
}

// ---------------------------------------------------------------- epd

/// Layout of the C `EpDouble`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CEpDouble {
    pub value: f64,
    pub exponent: c_int,
}

extern "C" {
    pub fn EpdCmp(a: *const c_void, b: *const c_void) -> c_int;
    pub fn EpdGetString(epd: *const CEpDouble, s: *mut c_char);
    pub fn EpdConvert(value: f64, epd: *mut CEpDouble);
    pub fn EpdMultiply(epd1: *mut CEpDouble, value: f64);
    pub fn EpdMultiply2(epd1: *mut CEpDouble, epd2: *const CEpDouble);
    pub fn EpdMultiply2Decimal(epd1: *mut CEpDouble, epd2: *const CEpDouble);
    pub fn EpdMultiply3(e1: *const CEpDouble, e2: *const CEpDouble, e3: *mut CEpDouble);
    pub fn EpdMultiply3Decimal(e1: *const CEpDouble, e2: *const CEpDouble, e3: *mut CEpDouble);
    pub fn EpdDivide(epd1: *mut CEpDouble, value: f64);
    pub fn EpdDivide2(epd1: *mut CEpDouble, epd2: *const CEpDouble);
    pub fn EpdDivide3(e1: *const CEpDouble, e2: *const CEpDouble, e3: *mut CEpDouble);
    pub fn EpdAdd(epd1: *mut CEpDouble, value: f64);
    pub fn EpdAdd2(epd1: *mut CEpDouble, epd2: *const CEpDouble);
    pub fn EpdAdd3(e1: *const CEpDouble, e2: *const CEpDouble, e3: *mut CEpDouble);
    pub fn EpdSubtract(epd1: *mut CEpDouble, value: f64);
    pub fn EpdSubtract2(epd1: *mut CEpDouble, epd2: *const CEpDouble);
    pub fn EpdSubtract3(e1: *const CEpDouble, e2: *const CEpDouble, e3: *mut CEpDouble);
    pub fn EpdPow2(n: c_int, epd: *mut CEpDouble);
    pub fn EpdPow2Decimal(n: c_int, epd: *mut CEpDouble);
    pub fn EpdNormalize(epd: *mut CEpDouble);
    pub fn EpdNormalizeDecimal(epd: *mut CEpDouble);
    pub fn EpdGetValueAndDecimalExponent(epd: *const CEpDouble, value: *mut f64, exponent: *mut c_int);
    pub fn EpdGetExponent(value: f64) -> c_int;
    pub fn EpdGetExponentDecimal(value: f64) -> c_int;
    pub fn EpdMakeInf(epd: *mut CEpDouble, sign: c_int);
    pub fn EpdMakeZero(epd: *mut CEpDouble, sign: c_int);
    pub fn EpdMakeNan(epd: *mut CEpDouble);
    pub fn EpdIsInf(epd: *const CEpDouble) -> c_int;
    pub fn EpdIsZero(epd: *const CEpDouble) -> c_int;
    pub fn EpdIsNan(epd: *const CEpDouble) -> c_int;
    pub fn EpdIsNanOrInf(epd: *const CEpDouble) -> c_int;
    pub fn IsInfDouble(value: f64) -> c_int;
    pub fn IsNanDouble(value: f64) -> c_int;
    pub fn IsNanOrInfDouble(value: f64) -> c_int;
}

/// `EpdGetString` into a Rust string.
pub fn c_epd_get_string(e: &CEpDouble) -> String {
    let mut buf = [0 as c_char; 128];
    unsafe {
        EpdGetString(e, buf.as_mut_ptr());
        CStr::from_ptr(buf.as_ptr()).to_str().unwrap().to_string()
    }
}

// ---------------------------------------------------------------- apa / cudd

/// Opaque C `DdManager`.
#[repr(C)]
pub struct DdManager {
    _p: [u8; 0],
}

/// Layout of the C `DdNode` (64-bit build).
#[repr(C)]
pub struct CDdNode {
    pub index: u32,
    pub ref_: u32,
    pub next: *mut CDdNode,
    pub t: *mut CDdNode,
    pub e: *mut CDdNode,
}

extern "C" {
    pub fn Cudd_ApaNumberOfDigits(binary_digits: c_int) -> c_int;
    pub fn Cudd_ApaCopy(digits: c_int, source: *const u32, dest: *mut u32);
    pub fn Cudd_ApaAdd(digits: c_int, a: *const u32, b: *const u32, sum: *mut u32) -> u32;
    pub fn Cudd_ApaSubtract(digits: c_int, a: *const u32, b: *const u32, diff: *mut u32) -> u32;
    pub fn Cudd_ApaShortDivision(digits: c_int, dividend: *const u32, divisor: u32, quotient: *mut u32) -> u32;
    pub fn Cudd_ApaIntDivision(digits: c_int, dividend: *const u32, divisor: c_uint, quotient: *mut u32) -> c_uint;
    pub fn Cudd_ApaShiftRight(digits: c_int, in_: u32, a: *const u32, b: *mut u32);
    pub fn Cudd_ApaSetToLiteral(digits: c_int, number: *mut u32, literal: u32);
    pub fn Cudd_ApaPowerOfTwo(digits: c_int, number: *mut u32, power: c_int);
    pub fn Cudd_ApaCompare(df: c_int, first: *const u32, ds: c_int, second: *const u32) -> c_int;
    pub fn Cudd_ApaCompareRatios(
        df: c_int,
        first_num: *const u32,
        first_den: c_uint,
        ds: c_int,
        second_num: *const u32,
        second_den: c_uint,
    ) -> c_int;
    pub fn Cudd_ApaPrintHex(fp: *mut FILE, digits: c_int, number: *const u32) -> c_int;
    pub fn Cudd_ApaPrintDecimal(fp: *mut FILE, digits: c_int, number: *const u32) -> c_int;
    pub fn Cudd_ApaStringDecimal(digits: c_int, number: *const u32) -> *mut c_char;
    pub fn Cudd_ApaPrintExponential(fp: *mut FILE, digits: c_int, number: *const u32, precision: c_int) -> c_int;
    pub fn Cudd_ApaCountMinterm(dd: *const DdManager, node: *mut CDdNode, nvars: c_int, digits: *mut c_int) -> *mut u32;
    pub fn Cudd_ApaPrintMinterm(fp: *mut FILE, dd: *const DdManager, node: *mut CDdNode, nvars: c_int) -> c_int;
    pub fn Cudd_ApaPrintMintermExp(
        fp: *mut FILE,
        dd: *const DdManager,
        node: *mut CDdNode,
        nvars: c_int,
        precision: c_int,
    ) -> c_int;
    pub fn Cudd_ApaPrintDensity(fp: *mut FILE, dd: *mut DdManager, node: *mut CDdNode, nvars: c_int) -> c_int;

    pub fn Cudd_Init(nv: c_uint, nvz: c_uint, slots: c_uint, cache: c_uint, maxmem: usize) -> *mut DdManager;
    pub fn Cudd_Quit(dd: *mut DdManager);
    pub fn Cudd_bddIthVar(dd: *mut DdManager, i: c_int) -> *mut CDdNode;
    pub fn Cudd_bddAnd(dd: *mut DdManager, f: *mut CDdNode, g: *mut CDdNode) -> *mut CDdNode;
    pub fn Cudd_bddOr(dd: *mut DdManager, f: *mut CDdNode, g: *mut CDdNode) -> *mut CDdNode;
    pub fn Cudd_bddXor(dd: *mut DdManager, f: *mut CDdNode, g: *mut CDdNode) -> *mut CDdNode;
    pub fn Cudd_bddIte(dd: *mut DdManager, f: *mut CDdNode, g: *mut CDdNode, h: *mut CDdNode) -> *mut CDdNode;
    pub fn Cudd_BddToAdd(dd: *mut DdManager, b: *mut CDdNode) -> *mut CDdNode;
    pub fn Cudd_Ref(n: *mut CDdNode);
    pub fn Cudd_RecursiveDeref(dd: *mut DdManager, n: *mut CDdNode);
    pub fn Cudd_IsConstant(n: *mut CDdNode) -> c_int;
    pub fn Cudd_T(n: *mut CDdNode) -> *mut CDdNode;
    pub fn Cudd_E(n: *mut CDdNode) -> *mut CDdNode;
    pub fn Cudd_ReadOne(dd: *mut DdManager) -> *mut CDdNode;
    pub fn Cudd_ReadBackground(dd: *mut DdManager) -> *mut CDdNode;
    pub fn Cudd_DagSize(n: *mut CDdNode) -> c_int;
    pub fn Cudd_CheckZeroRef(dd: *mut DdManager) -> c_int;
}

// ---------------------------------------------------------------- util

pub type QSFP = unsafe extern "C" fn(*const c_void, *const c_void) -> c_int;

extern "C" {
    pub fn util_qsort(vbase: *mut c_void, n: c_int, size: c_int, compar: QSFP);
    pub fn util_print_time(t: std::os::raw::c_ulong) -> *mut c_char;
}

// ---------------------------------------------------------------- random

/// Seed salt from env `CUDD_DIFFTEST_SALT` (default 0 = the committed seeds).
pub fn salt() -> u64 {
    std::env::var("CUDD_DIFFTEST_SALT").ok().and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// Scale factor for iteration counts from env `CUDD_DIFFTEST_SCALE`
/// (default 1).
pub fn scale() -> usize {
    std::env::var("CUDD_DIFFTEST_SCALE")
        .ok()
        .and_then(|s| s.parse().ok())
        .filter(|&k: &usize| k > 0)
        .unwrap_or(1)
}

/// The seed to use for a test whose committed seed is `base`: `base` itself
/// when the salt is 0, otherwise a mix of `base` and the salt.
pub fn seed(base: u64) -> u64 {
    let s = salt();
    if s == 0 {
        base
    } else {
        Rng::new(base ^ s.wrapping_mul(0x9e37_79b9_7f4a_7c15)).next_u64()
    }
}

/// `n` multiplied by the scale factor.
pub fn scaled(n: usize) -> usize {
    n * scale()
}

/// SplitMix64 pseudo-random generator (deterministic test sequences).
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    /// Generator for a test whose committed seed is `base`, salted by
    /// `CUDD_DIFFTEST_SALT` (see [`seed`]).
    pub fn seeded(base: u64) -> Self {
        Rng(seed(base))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// Uniform in `0..n` (`n > 0`).
    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }

    /// Uniform in `lo..=hi`.
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as u64) as i64
    }

    pub fn chance(&mut self, num: u64, den: u64) -> bool {
        self.below(den) < num
    }
}
