//! Conversions between C values and the safe Rust API.
//!
//! **This module holds every dereference of a C pointer in the crate**
//! (the other modules only call the `unsafe fn`s below inside `unsafe {}`
//! blocks). Each `unsafe fn` states the contract the C caller must meet;
//! it is the contract of the corresponding cudd.h function.

use cudd::{
    CuddAggregationType, CuddHookType, CuddLazyGroupType, CuddReorderingType, CuddVariableType,
    DdManager, DdNode,
};
use std::ffi::{c_char, c_int, c_void, CStr};
use std::io::Write;
use std::sync::atomic::{AtomicPtr, Ordering};

/*---------------------------------------------------------------------------*/
/* Opaque C types                                                            */
/*---------------------------------------------------------------------------*/

/// C `DdManager` (opaque). A `DdManager *` given to C points to a [`CMgr`].
#[repr(C)]
pub struct DdManagerC {
    _private: [u8; 0],
}

/// C `DdNode` (opaque). A `DdNode *` given to C is a fake pointer, see
/// [`node_out`]; it is never dereferenced, neither here nor (legitimately) in C.
#[repr(C)]
pub struct DdNodeC {
    _private: [u8; 0],
}

/// C `DdGen` (opaque). A `DdGen *` given to C points to a `CGen`.
#[repr(C)]
pub struct DdGenC {
    _private: [u8; 0],
}

/// C `FILE` (opaque).
#[repr(C)]
pub struct FILE {
    _private: [u8; 0],
}

extern "C" {
    static stdout: *mut FILE;
    static stderr: *mut FILE;
    fn fwrite(ptr: *const c_void, size: usize, n: usize, fp: *mut FILE) -> usize;
    fn fflush(fp: *mut FILE) -> c_int;
    pub fn malloc(size: usize) -> *mut c_void;
    pub fn realloc(p: *mut c_void, size: usize) -> *mut c_void;
    pub fn fgetc(fp: *mut FILE) -> c_int;
    pub fn ungetc(c: c_int, fp: *mut FILE) -> c_int;
    pub fn free(p: *mut c_void);
}

/// The C library's `stdout`.
pub fn c_stdout() -> *mut FILE {
    // SAFETY: reading the libc global `stdout` (a pointer value), which is
    // initialised before `main` and only replaced by `freopen`-style code.
    unsafe { stdout }
}

/// The C library's `stderr`.
pub fn c_stderr() -> *mut FILE {
    // SAFETY: as for `c_stdout`.
    unsafe { stderr }
}

/*---------------------------------------------------------------------------*/
/* DdNode * <-> DdNode                                                        */
/*---------------------------------------------------------------------------*/

/// Base of the fake `DdNode *` values. Its low 48 bits are zero and it makes
/// every fake pointer non-canonical on x86-64 (bits 48..63 are not a sign
/// extension of bit 47), so an accidental dereference in C faults at once
/// instead of reading memory.
const NODE_BASE: usize = 0xdd00_0000_0000_0000;

/// Manager slot of a node pointer: bits 32..47.
const SLOT_SHIFT: u32 = 32;
const SLOT_MASK: usize = 0xffff;

/// Number of managers that can be alive at the same time.
pub const MAX_MANAGERS: usize = 4096;

/// `DdNode` handle of manager slot `s` -> C `DdNode *`:
/// `NODE_BASE | s << 32 | raw`.
///
/// `raw()` is the public handle value; for every handle layout (`idx<<1|c`
/// today, `idx<<4|c` after trans-v2-perf) it has the complement bit in
/// bit 0 and fits 32 bits. So `Cudd_Not`, `Cudd_Regular`, `Cudd_Complement`,
/// `Cudd_NotCond` and `Cudd_IsComplement` (bit-0 macros in cudd.h) commute
/// with the encoding, and pointer order within a manager is handle order.
/// The slot lets the functions of cudd.h that take a node but no manager
/// (`Cudd_Ref`, `Cudd_T`, `Cudd_DagSize`, ...) find the manager, also with
/// several managers (in several threads). The Rust `NULL` handle maps to C
/// `NULL`.
#[inline]
pub fn node_out(s: u32, n: DdNode) -> *mut DdNodeC {
    let raw = n.raw() as usize;
    if raw & !1 == 0 {
        return raw as *mut DdNodeC;
    }
    (NODE_BASE | (s as usize) << SLOT_SHIFT | raw) as *mut DdNodeC
}

/// `Option<DdNode>` -> C `DdNode *` (`None` is `NULL`).
#[inline]
pub fn node_opt_out(s: u32, n: Option<DdNode>) -> *mut DdNodeC {
    match n {
        Some(n) => node_out(s, n),
        None => std::ptr::null_mut(),
    }
}

/// C `DdNode *` -> handle (inverse of [`node_out`]; `NULL` gives the `NULL`
/// handle).
#[inline]
pub fn node_in(p: *mut DdNodeC) -> DdNode {
    DdNode::from_raw((p as usize & 0xffff_ffff) as u32)
}

/// C `DdNode *` -> `Option<DdNode>` (`NULL` is `None`).
#[inline]
pub fn node_opt_in(p: *mut DdNodeC) -> Option<DdNode> {
    if p.is_null() {
        None
    } else {
        Some(node_in(p))
    }
}

/// Manager slot encoded in a node pointer.
#[inline]
pub fn node_slot(p: *mut DdNodeC) -> u32 {
    ((p as usize >> SLOT_SHIFT) & SLOT_MASK) as u32
}

/*---------------------------------------------------------------------------*/
/* DdManager *                                                               */
/*---------------------------------------------------------------------------*/

/// What a C `DdManager *` points to: the Rust manager plus the C-side state
/// of the shim.
pub struct CMgr {
    pub dd: DdManager,
    /// Slot in `MANAGERS` (1-based), encoded in every node pointer.
    pub slot: u32,
    /// The `FILE *` streams the manager prints to (`Cudd_ReadStdout`).
    pub out: *mut FILE,
    pub err: *mut FILE,
}

/// Live managers by slot (index 0 unused), for the functions that only get
/// a node.
static MANAGERS: [AtomicPtr<CMgr>; MAX_MANAGERS] = [const { AtomicPtr::new(std::ptr::null_mut()) }; MAX_MANAGERS];

impl CMgr {
    /// Boxes a manager, registers it, and sends its output to C's
    /// `stdout`/`stderr`, so it interleaves correctly with the C program's
    /// own `printf`s. `NULL` if all slots are taken.
    pub fn new_boxed(mut dd: DdManager) -> *mut DdManagerC {
        let out = c_stdout();
        let err = c_stderr();
        dd.set_stdout(Box::new(CFile(out)));
        dd.set_stderr(Box::new(CFile(err)));
        let p = Box::into_raw(Box::new(CMgr { dd, slot: 0, out, err }));
        for (i, m) in MANAGERS.iter().enumerate().skip(1) {
            if m.compare_exchange(std::ptr::null_mut(), p, Ordering::AcqRel, Ordering::Acquire).is_ok() {
                // SAFETY: `p` is the fresh box above, not yet shared.
                unsafe { (*p).slot = i as u32 };
                return p as *mut DdManagerC;
            }
        }
        // SAFETY: `p` came from `Box::into_raw` above and was never shared.
        drop(unsafe { Box::from_raw(p) });
        std::ptr::null_mut()
    }
}

/// Manager behind a C `DdManager *`, and its slot.
///
/// # Safety
/// `p` must come from `Cudd_Init` of this library and not have been passed
/// to `Cudd_Quit`; no other reference to the manager may be live (CUDD
/// managers are single-threaded, as in C).
#[inline]
pub unsafe fn mgr<'a>(p: *mut DdManagerC) -> (&'a mut DdManager, u32) {
    // SAFETY: per the contract, `p` is a live `Box<CMgr>` pointer.
    let c = unsafe { &mut *(p as *mut CMgr) };
    let s = c.slot;
    (&mut c.dd, s)
}

/// Shim state behind a C `DdManager *`.
///
/// # Safety
/// As for [`mgr`].
#[inline]
pub unsafe fn cmgr<'a>(p: *mut DdManagerC) -> &'a mut CMgr {
    // SAFETY: per the contract, `p` is a live `Box<CMgr>` pointer.
    unsafe { &mut *(p as *mut CMgr) }
}

/// The C `DdManager *` that owns node pointer `p`.
pub fn mgr_ptr_of_node(p: *mut DdNodeC) -> *mut DdManagerC {
    let s = node_slot(p) as usize;
    if s == 0 || s >= MAX_MANAGERS {
        panic!("cudd-capi: {p:p} is not a DdNode pointer of this library");
    }
    let m = MANAGERS[s].load(Ordering::Acquire);
    if m.is_null() {
        panic!("cudd-capi: node {p:p} belongs to a manager that was freed");
    }
    m as *mut DdManagerC
}

/// Manager that owns node pointer `p` (for the cudd.h functions that take a
/// node but no manager), and its slot.
///
/// # Safety
/// `p` must be a node pointer of a live manager, used by this thread only.
pub unsafe fn mgr_of_node<'a>(p: *mut DdNodeC) -> (&'a mut DdManager, u32) {
    // SAFETY: forwarded contract.
    unsafe { mgr(mgr_ptr_of_node(p)) }
}

/// Recovers the C `DdManager *` of a manager owned by the shim (used by
/// hook trampolines, which receive `&mut DdManager`).
pub fn mgr_ptr(dd: &mut DdManager) -> *mut DdManagerC {
    // `dd` is a field of a boxed `CMgr`; the field offset is computed
    // without dereferencing anything.
    let off = std::mem::offset_of!(CMgr, dd);
    (dd as *mut DdManager as *mut u8).wrapping_sub(off) as *mut DdManagerC
}

/// Unregisters and frees a manager created by `Cudd_Init`.
///
/// # Safety
/// As for [`mgr`]; `p` must not be used afterwards.
pub unsafe fn mgr_free(p: *mut DdManagerC) {
    // SAFETY: `p` came from `Box::into_raw` in `CMgr::new_boxed`.
    let b = unsafe { Box::from_raw(p as *mut CMgr) };
    MANAGERS[b.slot as usize].store(std::ptr::null_mut(), Ordering::Release);
    drop(b);
}

/*---------------------------------------------------------------------------*/
/* Arrays, strings, out-parameters                                           */
/*---------------------------------------------------------------------------*/

/// Reads `len` C `DdNode *` from `p`.
///
/// # Safety
/// `p` must be readable for `len` pointers (or `len <= 0`).
pub unsafe fn nodes_in(p: *const *mut DdNodeC, len: i32) -> Vec<DdNode> {
    if p.is_null() || len <= 0 {
        return Vec::new();
    }
    // SAFETY: per the contract.
    let s = unsafe { std::slice::from_raw_parts(p, len as usize) };
    s.iter().map(|&q| node_in(q)).collect()
}

/// Like [`nodes_in`], `None` for `NULL`.
///
/// # Safety
/// As for [`nodes_in`].
pub unsafe fn opt_nodes_in(p: *const *mut DdNodeC, len: i32) -> Option<Vec<DdNode>> {
    if p.is_null() {
        None
    } else {
        // SAFETY: forwarded contract.
        Some(unsafe { nodes_in(p, len) })
    }
}

/// Borrows a C array of `T` (`int`, `double`, ...) of length `len`.
///
/// # Safety
/// `p` must be readable for `len` values and not written during `'a`.
pub unsafe fn arr_in<'a, T>(p: *const T, len: i32) -> &'a [T] {
    if p.is_null() || len <= 0 {
        return &[];
    }
    // SAFETY: per the contract.
    unsafe { std::slice::from_raw_parts(p, len as usize) }
}

/// Like [`arr_in`], `None` for `NULL`.
///
/// # Safety
/// As for [`arr_in`].
pub unsafe fn opt_arr_in<'a, T>(p: *const T, len: i32) -> Option<&'a [T]> {
    if p.is_null() {
        None
    } else {
        // SAFETY: forwarded contract.
        Some(unsafe { arr_in(p, len) })
    }
}

/// Mutably borrows a C array of length `len`.
///
/// # Safety
/// `p` must be writable for `len` values and not aliased during `'a`.
pub unsafe fn arr_out<'a, T>(p: *mut T, len: i32) -> &'a mut [T] {
    if p.is_null() || len <= 0 {
        return &mut [];
    }
    // SAFETY: per the contract.
    unsafe { std::slice::from_raw_parts_mut(p, len as usize) }
}

/// Writes through an out-parameter if it is not `NULL`.
///
/// # Safety
/// `p` must be `NULL` or valid for a write of `T`.
pub unsafe fn put<T>(p: *mut T, v: T) {
    if !p.is_null() {
        // SAFETY: per the contract.
        unsafe { p.write(v) };
    }
}

/// Reads an in/out parameter.
///
/// # Safety
/// `p` must be valid for a read of `T`.
pub unsafe fn get<T: Copy>(p: *mut T) -> T {
    // SAFETY: per the contract.
    unsafe { p.read() }
}

/// Copies a C string (lossy UTF-8; CUDD names are ASCII).
///
/// # Safety
/// `p` must be a NUL-terminated string.
pub unsafe fn cstr(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: per the contract.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// Like [`cstr`], `None` for `NULL`.
///
/// # Safety
/// As for [`cstr`].
pub unsafe fn opt_cstr(p: *const c_char) -> Option<String> {
    if p.is_null() {
        None
    } else {
        // SAFETY: forwarded contract.
        Some(unsafe { cstr(p) })
    }
}

/// Reads a C array of `len` names (`const char *const *`); `None` for `NULL`.
/// `NULL` entries become empty strings.
///
/// # Safety
/// `p` must be `NULL` or readable for `len` string pointers.
pub unsafe fn names_in(p: *const *const c_char, len: i32) -> Option<Vec<String>> {
    if p.is_null() {
        return None;
    }
    // SAFETY: per the contract.
    let s = unsafe { arr_in(p, len) };
    Some(s.iter().map(|&q| unsafe { cstr(q) }).collect())
}

/// Variable indices of the internal nodes reachable from `roots`, as a mask
/// of length `n`. This is the set of names C's dump and print functions read
/// (`inames[i]` only for `sorted[i]`, or `names[f->index]` for visited
/// nodes), so C callers may pass shorter name arrays.
pub fn used_indices(dd: &DdManager, roots: &[DdNode], n: i32) -> Vec<bool> {
    let mut used = vec![false; n.max(0) as usize];
    let mut seen = std::collections::HashSet::new();
    let mut stack: Vec<DdNode> = roots.iter().map(|r| r.regular()).filter(|r| r.raw() != 0).collect();
    while let Some(f) = stack.pop() {
        if !seen.insert(f) || dd.is_constant(f) != 0 {
            continue;
        }
        if let Some(u) = used.get_mut(dd.node_read_index(f) as usize) {
            *u = true;
        }
        stack.push(dd.t(f).regular());
        stack.push(dd.e(f).regular());
    }
    used
}

/// Reads the names `p[i]` for which `used[i]` is set (others become empty
/// strings and are never read); `None` for `NULL`. `NULL` entries become
/// empty strings.
///
/// # Safety
/// `p` must be `NULL` or readable at every index where `used` is set.
pub unsafe fn names_in_used(p: *const *const c_char, used: &[bool]) -> Option<Vec<String>> {
    if p.is_null() {
        return None;
    }
    Some(
        used.iter()
            .enumerate()
            // SAFETY: per the contract, `p.add(i)` is readable when `used[i]`.
            .map(|(i, &u)| if u { unsafe { cstr(p.add(i).read()) } } else { String::new() })
            .collect(),
    )
}

/// `Option<Vec<String>>` -> `Option<Vec<&str>>` (for `Option<&[&str]>`).
pub fn strs(v: &Option<Vec<String>>) -> Option<Vec<&str>> {
    v.as_ref().map(|v| v.iter().map(|s| s.as_str()).collect())
}

/// Copies a slice into a `malloc`ed C array (the C caller frees it with
/// `free`, as for libcudd). Returns `NULL` for an allocation failure; an
/// empty slice still gives a valid (1-element) block, as `ALLOC` would.
pub fn malloc_copy<T: Copy>(v: &[T]) -> *mut T {
    let bytes = std::mem::size_of_val(v).max(std::mem::size_of::<T>());
    // SAFETY: plain allocation; the block is written below only within
    // its size.
    let p = unsafe { malloc(bytes) } as *mut T;
    if !p.is_null() {
        // SAFETY: `p` is a fresh block of at least `v.len()` elements.
        unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), p, v.len()) };
    }
    p
}

/// `malloc`ed array of C `DdNode *`.
pub fn malloc_nodes(s: u32, v: &[DdNode]) -> *mut *mut DdNodeC {
    let pv: Vec<*mut DdNodeC> = v.iter().map(|&x| node_out(s, x)).collect();
    malloc_copy(&pv)
}

/// `malloc`ed NUL-terminated copy of a string.
pub fn malloc_str(s: &str) -> *mut c_char {
    let mut b: Vec<u8> = s.as_bytes().to_vec();
    b.push(0);
    malloc_copy(&b) as *mut c_char
}

/*---------------------------------------------------------------------------*/
/* FILE * as std::io::Write                                                  */
/*---------------------------------------------------------------------------*/

/// A C `FILE *` used as a Rust writer (`fwrite`/`fflush`).
pub struct CFile(pub *mut FILE);

impl Write for CFile {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.0.is_null() || buf.is_empty() {
            return Ok(buf.len());
        }
        // SAFETY: `self.0` is a `FILE *` given by the C caller (or libc's
        // stdout/stderr); fwrite reads `buf.len()` bytes from `buf`.
        let k = unsafe { fwrite(buf.as_ptr() as *const c_void, 1, buf.len(), self.0) };
        if k == 0 {
            Err(std::io::Error::other("fwrite failed"))
        } else {
            Ok(k)
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        if !self.0.is_null() {
            // SAFETY: as in `write`.
            unsafe { fflush(self.0) };
        }
        Ok(())
    }
}

/*---------------------------------------------------------------------------*/
/* C enums                                                                   */
/*---------------------------------------------------------------------------*/

/// `Cudd_ReorderingType` from C (an out-of-range value aborts).
pub fn reord(v: c_int) -> CuddReorderingType {
    CuddReorderingType::from_i32(v).unwrap_or_else(|| panic!("cudd-capi: bad Cudd_ReorderingType {v}"))
}

/// `Cudd_AggregationType` from C.
pub fn aggr(v: c_int) -> CuddAggregationType {
    use CuddAggregationType::*;
    const ALL: [CuddAggregationType; 10] = [
        NoCheck, GroupCheck, GroupCheck2, GroupCheck3, GroupCheck4, GroupCheck5, GroupCheck6,
        GroupCheck7, GroupCheck8, GroupCheck9,
    ];
    *ALL.get(v as usize).unwrap_or_else(|| panic!("cudd-capi: bad Cudd_AggregationType {v}"))
}

/// `Cudd_HookType` from C.
pub fn hookty(v: c_int) -> CuddHookType {
    use CuddHookType::*;
    const ALL: [CuddHookType; 4] = [PreGcHook, PostGcHook, PreReorderingHook, PostReorderingHook];
    *ALL.get(v as usize).unwrap_or_else(|| panic!("cudd-capi: bad Cudd_HookType {v}"))
}

/// `Cudd_LazyGroupType` from C.
pub fn lazyty(v: c_int) -> CuddLazyGroupType {
    use CuddLazyGroupType::*;
    const ALL: [CuddLazyGroupType; 4] = [LazyNone, LazySoftGroup, LazyHardGroup, LazyUngroup];
    *ALL.get(v as usize).unwrap_or_else(|| panic!("cudd-capi: bad Cudd_LazyGroupType {v}"))
}

/// `Cudd_VariableType` from C.
pub fn varty(v: c_int) -> CuddVariableType {
    use CuddVariableType::*;
    const ALL: [CuddVariableType; 3] = [PrimaryInput, PresentState, NextState];
    *ALL.get(v as usize).unwrap_or_else(|| panic!("cudd-capi: bad Cudd_VariableType {v}"))
}
