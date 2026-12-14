//! Hand-written wrappers: functions with out-parameters, callbacks,
//! generators, or a Rust signature the generator cannot map. The generator
//! leaves out every `Cudd_*` function defined here.
//!
//! Functions at the end of this file under "Unsupported" are exported so that
//! programs referencing them link, but abort with a message when called
//! (`gen/coverage.txt` lists them as `manual` and the crate docs/PROGRESS list
//! why).
#![allow(non_snake_case, clippy::missing_safety_doc)]

use crate::ffi::*;
use cudd::cudd::add_apply::{DdAop, DdMaop};
use cudd::cudd::essent::DdTlcInfo;
use cudd::cudd::util::DdGen;
use cudd::mtr::MtrNode;
use cudd::{CuddHookType, DdManager, DdNode};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_uint, c_void, CString};
use std::io::Write;
use std::sync::{LazyLock, Mutex};

/*---------------------------------------------------------------------------*/
/* Manager life cycle                                                        */
/*---------------------------------------------------------------------------*/

/// `DdManager * Cudd_Init(unsigned int numVars, unsigned int numVarsZ, unsigned int numSlots, unsigned int cacheSize, size_t maxMemory)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_Init(
    numVars: c_uint,
    numVarsZ: c_uint,
    numSlots: c_uint,
    cacheSize: c_uint,
    maxMemory: usize,
) -> *mut DdManagerC {
    match DdManager::init(numVars, numVarsZ, numSlots, cacheSize, maxMemory) {
        Some(dd) => CMgr::new_boxed(dd),
        None => std::ptr::null_mut(),
    }
}

/// `void Cudd_Quit(DdManager * unique)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_Quit(unique: *mut DdManagerC) {
    if unique.is_null() {
        return;
    }
    let (m, slot) = unsafe { mgr(unique) };
    let key = m as *mut DdManager as usize;
    // Everything the shim keeps per manager goes with it: a later Cudd_Init
    // often gets the same address (and slot), and must start from the C
    // defaults (no application hook, Cudd_OutOfMem, no timeout handler).
    custom_hooks().retain(|k, _| k.0 != key);
    timeout_handlers().remove(&key);
    oom_callbacks().remove(&key);
    app_hooks().remove(&key);
    mtr_nodes().retain(|&p, _| (p >> 32) & 0xffff != slot as usize);
    unsafe { mgr_free(unique) };
}

/*---------------------------------------------------------------------------*/
/* Streams                                                                   */
/*---------------------------------------------------------------------------*/

/// `FILE * Cudd_ReadStdout(DdManager * dd)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ReadStdout(dd: *mut DdManagerC) -> *mut FILE {
    unsafe { cmgr(dd) }.out
}

/// `void Cudd_SetStdout(DdManager * dd, FILE * fp)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_SetStdout(dd: *mut DdManagerC, fp: *mut FILE) {
    let c = unsafe { cmgr(dd) };
    c.out = fp;
    c.dd.set_stdout(Box::new(CFile(fp)));
}

/// `FILE * Cudd_ReadStderr(DdManager * dd)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ReadStderr(dd: *mut DdManagerC) -> *mut FILE {
    unsafe { cmgr(dd) }.err
}

/// `void Cudd_SetStderr(DdManager * dd, FILE * fp)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_SetStderr(dd: *mut DdManagerC, fp: *mut FILE) {
    let c = unsafe { cmgr(dd) };
    c.err = fp;
    c.dd.set_stderr(Box::new(CFile(fp)));
}

/*---------------------------------------------------------------------------*/
/* Functions of a node array (manager from the first node)                   */
/*---------------------------------------------------------------------------*/

/// `int Cudd_SharingSize(DdNode ** nodeArray, int n)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_SharingSize(nodeArray: *mut *mut DdNodeC, n: c_int) -> c_int {
    let v = unsafe { nodes_in(nodeArray, n) };
    let Some(first) = unsafe { arr_in(nodeArray, n) }.first().copied() else {
        return 0;
    };
    let (dd, _) = unsafe { mgr_of_node(first) };
    dd.sharing_size(&v)
}

/// `DdNode * Cudd_bddTransfer(DdManager * ddSource, DdManager * ddDestination, DdNode * f)`:
/// the result is a node of the destination manager (so it gets that
/// manager's slot; the generator would use the source's).
#[no_mangle]
pub unsafe extern "C" fn Cudd_bddTransfer(
    ddSource: *mut DdManagerC,
    ddDestination: *mut DdManagerC,
    f: *mut DdNodeC,
) -> *mut DdNodeC {
    if ddSource == ddDestination {
        // Two `&mut` to one manager would alias; C allows the call.
        unsupported("Cudd_bddTransfer with source == destination");
    }
    let (src, _) = unsafe { mgr(ddSource) };
    let (dst, s) = unsafe { mgr(ddDestination) };
    node_opt_out(s, src.bdd_transfer(dst, node_in(f)))
}

/*---------------------------------------------------------------------------*/
/* Out-parameters                                                            */
/*---------------------------------------------------------------------------*/

/// `int Cudd_ReorderingStatus(DdManager * unique, Cudd_ReorderingType * method)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ReorderingStatus(unique: *mut DdManagerC, method: *mut c_int) -> c_int {
    let (dd, _) = unsafe { mgr(unique) };
    let (r, m) = dd.reordering_status();
    unsafe { put(method, m as c_int) };
    r
}

/// `int Cudd_ReorderingStatusZdd(DdManager * unique, Cudd_ReorderingType * method)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ReorderingStatusZdd(unique: *mut DdManagerC, method: *mut c_int) -> c_int {
    let (dd, _) = unsafe { mgr(unique) };
    let (r, m) = dd.reordering_status_zdd();
    unsafe { put(method, m as c_int) };
    r
}

macro_rules! decomp {
    ($cname:ident, $rname:ident) => {
        #[doc = concat!("`int ", stringify!($cname), "(DdManager * dd, DdNode * f, DdNode *** parts)`: the array is `malloc`ed.")]
        #[no_mangle]
        pub unsafe extern "C" fn $cname(dd: *mut DdManagerC, f: *mut DdNodeC, parts: *mut *mut *mut DdNodeC) -> c_int {
            let (dd, s) = unsafe { mgr(dd) };
            let (r, v) = dd.$rname(node_in(f));
            if r > 0 {
                unsafe { put(parts, malloc_nodes(s, &v)) };
            }
            r
        }
    };
}
decomp!(Cudd_bddApproxConjDecomp, bdd_approx_conj_decomp);
decomp!(Cudd_bddApproxDisjDecomp, bdd_approx_disj_decomp);
decomp!(Cudd_bddIterConjDecomp, bdd_iter_conj_decomp);
decomp!(Cudd_bddIterDisjDecomp, bdd_iter_disj_decomp);
decomp!(Cudd_bddGenConjDecomp, bdd_gen_conj_decomp);
decomp!(Cudd_bddGenDisjDecomp, bdd_gen_disj_decomp);
decomp!(Cudd_bddVarConjDecomp, bdd_var_conj_decomp);
decomp!(Cudd_bddVarDisjDecomp, bdd_var_disj_decomp);

/// `DdNode * Cudd_bddClosestCube(DdManager * dd, DdNode * f, DdNode * g, int * distance)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_bddClosestCube(
    dd: *mut DdManagerC,
    f: *mut DdNodeC,
    g: *mut DdNodeC,
    distance: *mut c_int,
) -> *mut DdNodeC {
    let (dd, s) = unsafe { mgr(dd) };
    match dd.bdd_closest_cube(node_in(f), node_in(g)) {
        Some((c, d)) => {
            unsafe { put(distance, d) };
            node_out(s, c)
        }
        None => std::ptr::null_mut(),
    }
}

/// `DdNode * Cudd_ShortestPath(DdManager * manager, DdNode * f, int * weight, int * support, int * length)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ShortestPath(
    manager: *mut DdManagerC,
    f: *mut DdNodeC,
    weight: *mut c_int,
    support: *mut c_int,
    length: *mut c_int,
) -> *mut DdNodeC {
    let (dd, s) = unsafe { mgr(manager) };
    let size = dd.read_size();
    let w = unsafe { opt_arr_in(weight, size) };
    let sup = if support.is_null() { None } else { Some(unsafe { arr_out(support, size) }) };
    let (r, l) = dd.shortest_path(node_in(f), w, sup);
    unsafe { put(length, l) };
    node_opt_out(s, r)
}

/// `DdNode * Cudd_LargestCube(DdManager * manager, DdNode * f, int * length)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_LargestCube(manager: *mut DdManagerC, f: *mut DdNodeC, length: *mut c_int) -> *mut DdNodeC {
    let (dd, s) = unsafe { mgr(manager) };
    let (r, l) = dd.largest_cube(node_in(f));
    unsafe { put(length, l) };
    node_opt_out(s, r)
}

/// `int Cudd_SupportIndices(DdManager * dd, DdNode * f, int ** indices)`:
/// `*indices` is `malloc`ed (`NULL` when the support is empty, as in C).
#[no_mangle]
pub unsafe extern "C" fn Cudd_SupportIndices(dd: *mut DdManagerC, f: *mut DdNodeC, indices: *mut *mut c_int) -> c_int {
    let (dd, _) = unsafe { mgr(dd) };
    let v = dd.support_indices(node_in(f));
    unsafe { put(indices, if v.is_empty() { std::ptr::null_mut() } else { malloc_copy(&v) }) };
    v.len() as c_int
}

/// `int Cudd_VectorSupportIndices(DdManager * dd, DdNode ** F, int n, int ** indices)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_VectorSupportIndices(
    dd: *mut DdManagerC,
    F: *mut *mut DdNodeC,
    n: c_int,
    indices: *mut *mut c_int,
) -> c_int {
    let (dd, _) = unsafe { mgr(dd) };
    let fv = unsafe { nodes_in(F, n) };
    let v = dd.vector_support_indices(&fv);
    unsafe { put(indices, if v.is_empty() { std::ptr::null_mut() } else { malloc_copy(&v) }) };
    v.len() as c_int
}

/// `DdNode * Cudd_VectorSupport(DdManager * dd, DdNode ** F, int n)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_VectorSupport(dd: *mut DdManagerC, F: *mut *mut DdNodeC, n: c_int) -> *mut DdNodeC {
    let (dd, s) = unsafe { mgr(dd) };
    let fv = unsafe { nodes_in(F, n) };
    node_opt_out(s, dd.vector_support(&fv))
}

/// `int * Cudd_VectorSupportIndex(DdManager * dd, DdNode ** F, int n)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_VectorSupportIndex(dd: *mut DdManagerC, F: *mut *mut DdNodeC, n: c_int) -> *mut c_int {
    let (dd, _) = unsafe { mgr(dd) };
    let fv = unsafe { nodes_in(F, n) };
    malloc_copy(&dd.vector_support_index(&fv))
}

/// `int Cudd_VectorSupportSize(DdManager * dd, DdNode ** F, int n)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_VectorSupportSize(dd: *mut DdManagerC, F: *mut *mut DdNodeC, n: c_int) -> c_int {
    let (dd, _) = unsafe { mgr(dd) };
    let fv = unsafe { nodes_in(F, n) };
    dd.vector_support_size(&fv)
}

/// `int Cudd_ClassifySupport(DdManager * dd, DdNode * f, DdNode * g, DdNode ** common, DdNode ** onlyF, DdNode ** onlyG)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ClassifySupport(
    dd: *mut DdManagerC,
    f: *mut DdNodeC,
    g: *mut DdNodeC,
    common: *mut *mut DdNodeC,
    onlyF: *mut *mut DdNodeC,
    onlyG: *mut *mut DdNodeC,
) -> c_int {
    let (dd, s) = unsafe { mgr(dd) };
    match dd.classify_support(node_in(f), node_in(g)) {
        Some((c, a, b)) => {
            unsafe {
                put(common, node_out(s, c));
                put(onlyF, node_out(s, a));
                put(onlyG, node_out(s, b));
            }
            1
        }
        None => 0,
    }
}

/// `int Cudd_bddPickOneCube(DdManager * ddm, DdNode * node, char * string)`:
/// `string` has one entry per variable.
#[no_mangle]
pub unsafe extern "C" fn Cudd_bddPickOneCube(ddm: *mut DdManagerC, node: *mut DdNodeC, string: *mut c_char) -> c_int {
    let (dd, _) = unsafe { mgr(ddm) };
    let size = dd.read_size();
    let buf = unsafe { arr_out(string as *mut i8, size) };
    dd.bdd_pick_one_cube(node_in(node), buf)
}

/// `DdNode * Cudd_IndicesToCube(DdManager * dd, int * array, int n)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_IndicesToCube(dd: *mut DdManagerC, array: *mut c_int, n: c_int) -> *mut DdNodeC {
    let (dd, s) = unsafe { mgr(dd) };
    node_opt_out(s, dd.indices_to_cube(unsafe { arr_in(array, n) }))
}

/// `DdNode * Cudd_zddIsop(DdManager * dd, DdNode * L, DdNode * U, DdNode ** zdd_I)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_zddIsop(
    dd: *mut DdManagerC,
    L: *mut DdNodeC,
    U: *mut DdNodeC,
    zdd_I: *mut *mut DdNodeC,
) -> *mut DdNodeC {
    let (dd, s) = unsafe { mgr(dd) };
    match dd.zdd_isop(node_in(L), node_in(U)) {
        Some((b, z)) => {
            unsafe { put(zdd_I, node_out(s, z)) };
            node_out(s, b)
        }
        None => std::ptr::null_mut(),
    }
}

/// `char * Cudd_zddCoverPathToString(DdManager * zdd, int * path, char * str)`:
/// writes into `str` if not `NULL` (it must hold `numVarsZ/2 + 1` chars),
/// else returns a `malloc`ed string.
#[no_mangle]
pub unsafe extern "C" fn Cudd_zddCoverPathToString(zdd: *mut DdManagerC, path: *mut c_int, str: *mut c_char) -> *mut c_char {
    let (dd, _) = unsafe { mgr(zdd) };
    let size = dd.read_zdd_size();
    let Some(s) = dd.zdd_cover_path_to_string(unsafe { arr_in(path, size) }) else {
        return std::ptr::null_mut();
    };
    if str.is_null() {
        return malloc_str(&s);
    }
    let out = unsafe { arr_out(str as *mut u8, s.len() as i32 + 1) };
    out[..s.len()].copy_from_slice(s.as_bytes());
    out[s.len()] = 0;
    str
}

/// `int Cudd_EpdCountMinterm(const DdManager * manager, DdNode * node, int nvars, EpDouble * epd)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_EpdCountMinterm(
    manager: *mut DdManagerC,
    node: *mut DdNodeC,
    nvars: c_int,
    epd: *mut EpDoubleC,
) -> c_int {
    let (dd, _) = unsafe { mgr(manager) };
    let (r, e) = dd.epd_count_minterm(node_in(node), nvars);
    unsafe { put(epd, EpDoubleC { value: e.value, exponent: e.exponent }) };
    r
}

/// C layout of `EpDouble` (epdInt.h: a `double` union and an `int`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EpDoubleC {
    pub value: f64,
    pub exponent: c_int,
}

/// `void EpdGetString(EpDouble const *epd, char *str)` (epd.h; used by
/// cuddObj.cc). `str` must hold the C maximum (24 chars).
#[no_mangle]
pub unsafe extern "C" fn EpdGetString(epd: *const EpDoubleC, str: *mut c_char) {
    if str.is_null() {
        return;
    }
    let e = unsafe { get(epd as *mut EpDoubleC) };
    let s = cudd::epd::epd_get_string(&cudd::epd::EpDouble { value: e.value, exponent: e.exponent });
    let out = unsafe { arr_out(str as *mut u8, s.len() as i32 + 1) };
    out[..s.len()].copy_from_slice(s.as_bytes());
    out[s.len()] = 0;
}

/// `double * Cudd_CofMinterm(DdManager * dd, DdNode * node)`: `malloc`ed.
#[no_mangle]
pub unsafe extern "C" fn Cudd_CofMinterm(dd: *mut DdManagerC, node: *mut DdNodeC) -> *mut f64 {
    let (dd, _) = unsafe { mgr(dd) };
    match dd.cof_minterm(node_in(node)) {
        Some(v) => malloc_copy(&v),
        None => std::ptr::null_mut(),
    }
}

/// `DdNode * Cudd_SolveEqn(DdManager * bdd, DdNode * F, DdNode * Y, DdNode ** G, int ** yIndex, int n)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_SolveEqn(
    bdd: *mut DdManagerC,
    F: *mut DdNodeC,
    Y: *mut DdNodeC,
    G: *mut *mut DdNodeC,
    yIndex: *mut *mut c_int,
    n: c_int,
) -> *mut DdNodeC {
    let (dd, s) = unsafe { mgr(bdd) };
    let mut g = vec![DdNode::default(); n.max(0) as usize];
    let (r, yi) = dd.solve_eqn(node_in(F), node_in(Y), &mut g, n);
    let gout = unsafe { arr_out(G, n) };
    for (o, &x) in gout.iter_mut().zip(g.iter()) {
        *o = node_out(s, x);
    }
    unsafe { put(yIndex, malloc_copy(&yi)) };
    node_opt_out(s, r)
}

/// `DdNode * Cudd_VerifySol(DdManager * bdd, DdNode * F, DdNode ** G, int * yIndex, int n)`:
/// frees `yIndex`, as C does.
#[no_mangle]
pub unsafe extern "C" fn Cudd_VerifySol(
    bdd: *mut DdManagerC,
    F: *mut DdNodeC,
    G: *mut *mut DdNodeC,
    yIndex: *mut c_int,
    n: c_int,
) -> *mut DdNodeC {
    let (dd, s) = unsafe { mgr(bdd) };
    let g = unsafe { nodes_in(G, n) };
    let yi = unsafe { arr_in(yIndex, n) }.to_vec();
    // C frees yIndex (it was allocated by Cudd_SolveEqn); the Rust port
    // takes the Vec by value for the same reason.
    unsafe { free(yIndex as *mut c_void) };
    node_opt_out(s, dd.verify_sol(node_in(F), &g, yi, n))
}

/// `int Cudd_PrintTwoLiteralClauses(DdManager * dd, DdNode * f, char ** names, FILE * fp)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_PrintTwoLiteralClauses(
    dd: *mut DdManagerC,
    f: *mut DdNodeC,
    names: *mut *mut c_char,
    fp: *mut FILE,
) -> c_int {
    let (dd, _) = unsafe { mgr(dd) };
    let used = used_indices(dd, &[node_in(f)], dd.read_size());
    let ns = unsafe { names_in_used(names as *const *const c_char, &used) };
    let nr = strs(&ns);
    let mut w = CFile(fp);
    let fpo: Option<&mut dyn Write> = if fp.is_null() { None } else { Some(&mut w) };
    dd.print_two_literal_clauses(node_in(f), nr.as_deref(), fpo)
}

/// Writes the x87 80-bit encoding of `Cudd_LdblCountMinterm` into `out`.
extern "C" fn ldbl_count_minterm_bits(dd: *mut DdManagerC, node: *mut DdNodeC, nvars: c_int, out: *mut [u8; 16]) {
    let (m, _) = unsafe { mgr(dd) };
    let (mant, se) = m.ldbl_count_minterm(node_in(node), nvars).to_x87_bits();
    let mut b = [0u8; 16];
    b[..8].copy_from_slice(&mant.to_le_bytes());
    b[8..10].copy_from_slice(&se.to_le_bytes());
    unsafe { put(out, b) };
}

/// `long double Cudd_LdblCountMinterm(const DdManager * manager, DdNode * node, int nvars)`.
///
/// Rust has no `long double`; the System V x86-64 ABI returns it in x87
/// `st(0)`. This naked function keeps the three arguments in their
/// registers, passes a 16-byte stack buffer as the fourth, lets
/// `ldbl_count_minterm_bits` fill it, and loads it with `fld tbyte`.
/// (At entry `rsp` is 8 mod 16; `sub rsp, 24` realigns it for the call.)
#[cfg(target_arch = "x86_64")]
#[unsafe(naked)]
#[no_mangle]
pub unsafe extern "C" fn Cudd_LdblCountMinterm(_manager: *mut DdManagerC, _node: *mut DdNodeC, _nvars: c_int) {
    std::arch::naked_asm!(
        "sub rsp, 24",
        "mov rcx, rsp",
        "call {helper}",
        "fld tbyte ptr [rsp]",
        "add rsp, 24",
        "ret",
        helper = sym ldbl_count_minterm_bits,
    )
}

#[cfg(not(target_arch = "x86_64"))]
unsupported_fns! {
    Cudd_LdblCountMinterm(dd: *mut DdManagerC, node: *mut DdNodeC, nvars: c_int); "long double return only on x86-64"
}

/*---------------------------------------------------------------------------*/
/* Generators (Cudd_ForeachCube, Cudd_ForeachNode, ...)                      */
/*---------------------------------------------------------------------------*/

/// What a C `DdGen *` points to. `buf` is the C-visible cube/path array; its
/// address stays fixed for the life of the generator, as in C.
pub struct CGen {
    mgr: *mut DdManagerC,
    gen: DdGen,
    buf: Vec<c_int>,
}

impl CGen {
    fn boxed(mgr: *mut DdManagerC, gen: DdGen) -> *mut CGen {
        let buf = gen.cube().to_vec();
        Box::into_raw(Box::new(CGen { mgr, gen, buf }))
    }
    fn sync(&mut self) -> *mut c_int {
        let c = self.gen.cube();
        let k = c.len().min(self.buf.len());
        self.buf[..k].copy_from_slice(&c[..k]);
        self.buf.as_mut_ptr()
    }
}

/// # Safety
/// `g` must be a live generator of this library.
unsafe fn cgen<'a>(g: *mut DdGenC) -> &'a mut CGen {
    // SAFETY: per the contract, `g` came from `Box::into_raw` in `CGen::boxed`.
    unsafe { &mut *(g as *mut CGen) }
}

/// `DdGen * Cudd_FirstCube(DdManager * dd, DdNode * f, int ** cube, CUDD_VALUE_TYPE * value)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_FirstCube(
    dd: *mut DdManagerC,
    f: *mut DdNodeC,
    cube: *mut *mut c_int,
    value: *mut f64,
) -> *mut DdGenC {
    let (m, _) = unsafe { mgr(dd) };
    let Some(gen) = m.first_cube(node_in(f)) else {
        return std::ptr::null_mut();
    };
    let g = CGen::boxed(dd, gen);
    let cg = unsafe { &mut *g };
    unsafe {
        put(cube, cg.sync());
        put(value, cg.gen.value());
    }
    g as *mut DdGenC
}

/// `int Cudd_NextCube(DdGen * gen, int ** cube, CUDD_VALUE_TYPE * value)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_NextCube(gen: *mut DdGenC, cube: *mut *mut c_int, value: *mut f64) -> c_int {
    let cg = unsafe { cgen(gen) };
    let (dd, _) = unsafe { mgr(cg.mgr) };
    let r = dd.next_cube(&mut cg.gen);
    unsafe {
        put(cube, cg.sync());
        put(value, cg.gen.value());
    }
    r
}

/// `DdGen * Cudd_FirstPrime(DdManager * dd, DdNode * l, DdNode * u, int ** cube)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_FirstPrime(
    dd: *mut DdManagerC,
    l: *mut DdNodeC,
    u: *mut DdNodeC,
    cube: *mut *mut c_int,
) -> *mut DdGenC {
    let (m, _) = unsafe { mgr(dd) };
    let Some(gen) = m.first_prime(node_in(l), node_in(u)) else {
        return std::ptr::null_mut();
    };
    let g = CGen::boxed(dd, gen);
    unsafe { put(cube, (*g).sync()) };
    g as *mut DdGenC
}

/// `int Cudd_NextPrime(DdGen * gen, int ** cube)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_NextPrime(gen: *mut DdGenC, cube: *mut *mut c_int) -> c_int {
    let cg = unsafe { cgen(gen) };
    let (dd, _) = unsafe { mgr(cg.mgr) };
    let r = dd.next_prime(&mut cg.gen);
    unsafe { put(cube, cg.sync()) };
    r
}

/// `DdGen * Cudd_FirstNode(DdManager * dd, DdNode * f, DdNode ** node)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_FirstNode(dd: *mut DdManagerC, f: *mut DdNodeC, node: *mut *mut DdNodeC) -> *mut DdGenC {
    let (m, s) = unsafe { mgr(dd) };
    let Some(gen) = m.first_node(node_in(f)) else {
        return std::ptr::null_mut();
    };
    let nd = gen.node();
    let g = CGen::boxed(dd, gen);
    unsafe { put(node, node_out(s, nd)) };
    g as *mut DdGenC
}

/// `int Cudd_NextNode(DdGen * gen, DdNode ** node)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_NextNode(gen: *mut DdGenC, node: *mut *mut DdNodeC) -> c_int {
    let cg = unsafe { cgen(gen) };
    let (dd, s) = unsafe { mgr(cg.mgr) };
    let r = dd.next_node(&mut cg.gen);
    unsafe { put(node, node_out(s, cg.gen.node())) };
    r
}

/// `DdGen * Cudd_zddFirstPath(DdManager * zdd, DdNode * f, int ** path)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_zddFirstPath(zdd: *mut DdManagerC, f: *mut DdNodeC, path: *mut *mut c_int) -> *mut DdGenC {
    let (m, _) = unsafe { mgr(zdd) };
    let Some(gen) = m.zdd_first_path(node_in(f)) else {
        return std::ptr::null_mut();
    };
    let g = CGen::boxed(zdd, gen);
    unsafe { put(path, (*g).sync()) };
    g as *mut DdGenC
}

/// `int Cudd_zddNextPath(DdGen * gen, int ** path)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_zddNextPath(gen: *mut DdGenC, path: *mut *mut c_int) -> c_int {
    let cg = unsafe { cgen(gen) };
    let (dd, _) = unsafe { mgr(cg.mgr) };
    let r = dd.zdd_next_path(&mut cg.gen);
    unsafe { put(path, cg.sync()) };
    r
}

/// `int Cudd_GenFree(DdGen * gen)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_GenFree(gen: *mut DdGenC) -> c_int {
    if gen.is_null() {
        return 0;
    }
    // SAFETY: `gen` came from `Box::into_raw` in `CGen::boxed`.
    let cg = unsafe { Box::from_raw(gen as *mut CGen) };
    let (dd, _) = unsafe { mgr(cg.mgr) };
    dd.gen_free(cg.gen)
}

/// `int Cudd_IsGenEmpty(DdGen * gen)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_IsGenEmpty(gen: *mut DdGenC) -> c_int {
    if gen.is_null() {
        return 1;
    }
    unsafe { cgen(gen) }.gen.is_gen_empty()
}

/*---------------------------------------------------------------------------*/
/* Function-pointer arguments                                                */
/*---------------------------------------------------------------------------*/

/// C `DD_AOP`.
pub type DdAopC = unsafe extern "C" fn(*mut DdManagerC, *mut *mut DdNodeC, *mut *mut DdNodeC) -> *mut DdNodeC;
/// C `DD_MAOP`.
pub type DdMaopC = unsafe extern "C" fn(*mut DdManagerC, *mut DdNodeC) -> *mut DdNodeC;

fn aop_of(op: DdAopC) -> Option<DdAop> {
    use crate::generated::*;
    let table: [(DdAopC, DdAop); 16] = [
        (Cudd_addPlus, DdAop::Plus),
        (Cudd_addTimes, DdAop::Times),
        (Cudd_addThreshold, DdAop::Threshold),
        (Cudd_addSetNZ, DdAop::SetNZ),
        (Cudd_addDivide, DdAop::Divide),
        (Cudd_addMinus, DdAop::Minus),
        (Cudd_addMinimum, DdAop::Minimum),
        (Cudd_addMaximum, DdAop::Maximum),
        (Cudd_addOneZeroMaximum, DdAop::OneZeroMaximum),
        (Cudd_addDiff, DdAop::Diff),
        (Cudd_addAgreement, DdAop::Agreement),
        (Cudd_addOr, DdAop::Or),
        (Cudd_addNand, DdAop::Nand),
        (Cudd_addNor, DdAop::Nor),
        (Cudd_addXor, DdAop::Xor),
        (Cudd_addXnor, DdAop::Xnor),
    ];
    table.iter().find(|(f, _)| *f as usize == op as usize).map(|&(_, a)| a)
}

/// `DdNode * Cudd_addApply(DdManager * dd, DD_AOP op, DdNode * f, DdNode * g)`.
/// Only the operators of cudd.h are supported (the Rust port dispatches on
/// an enum); a user-defined operator aborts.
#[no_mangle]
pub unsafe extern "C" fn Cudd_addApply(dd: *mut DdManagerC, op: DdAopC, f: *mut DdNodeC, g: *mut DdNodeC) -> *mut DdNodeC {
    let Some(a) = aop_of(op) else {
        unsupported("Cudd_addApply with a user-defined operator");
    };
    let (dd, s) = unsafe { mgr(dd) };
    node_opt_out(s, dd.add_apply(a, node_in(f), node_in(g)))
}

/// `DdNode * Cudd_addMonadicApply(DdManager * dd, DD_MAOP op, DdNode * f)`
/// (only `Cudd_addLog`).
#[no_mangle]
pub unsafe extern "C" fn Cudd_addMonadicApply(dd: *mut DdManagerC, op: DdMaopC, f: *mut DdNodeC) -> *mut DdNodeC {
    if op as usize != crate::generated::Cudd_addLog as *const () as usize {
        unsupported("Cudd_addMonadicApply with a user-defined operator");
    }
    let (dd, s) = unsafe { mgr(dd) };
    node_opt_out(s, dd.add_monadic_apply(DdMaop::Log, node_in(f)))
}

/// C `DD_HFP`.
pub type DdHfpC = unsafe extern "C" fn(*mut DdManagerC, *const c_char, *mut c_void) -> c_int;

/// User-defined C hooks: (manager address, trampoline number) -> C hook.
fn custom_hooks() -> std::sync::MutexGuard<'static, HashMap<(usize, usize), usize>> {
    static H: LazyLock<Mutex<HashMap<(usize, usize), usize>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    H.lock().unwrap_or_else(|e| e.into_inner())
}

/// Calls user hook number `k` of `dd` (from the trampolines below).
fn call_custom_hook(k: usize, dd: &mut DdManager, s: &str, data: usize) -> i32 {
    let key = (dd as *mut DdManager as usize, k);
    let Some(f) = custom_hooks().get(&key).copied() else {
        return 1;
    };
    // SAFETY: `f` was registered by Cudd_AddHook as a `DD_HFP`.
    let f: DdHfpC = unsafe { std::mem::transmute::<usize, DdHfpC>(f) };
    let cs = CString::new(s).unwrap_or_default();
    // The hook may call back into this library with the manager pointer;
    // that re-borrows the manager while `dd` is suspended (as in C, where
    // hooks get the manager).
    unsafe { f(mgr_ptr(dd), cs.as_ptr(), data as *mut c_void) }
}

macro_rules! trampolines {
    ($($k:literal $name:ident),*) => {
        $(fn $name(dd: &mut DdManager, s: &str, data: usize) -> i32 { call_custom_hook($k, dd, s, data) })*
        const TRAMPOLINES: [cudd::DdHfp; [$($k),*].len()] = [$($name),*];
    };
}
trampolines!(0 hook_t0, 1 hook_t1, 2 hook_t2, 3 hook_t3, 4 hook_t4, 5 hook_t5, 6 hook_t6, 7 hook_t7);

/// Rust hook for a C `DD_HFP`: the hooks of cudd.h map to their ports; a
/// user hook gets a trampoline (at most 8 user hooks per manager). With
/// `alloc == false`, only an existing mapping is returned.
fn rust_hook(dd: &mut DdManager, f: DdHfpC, alloc: bool) -> Option<cudd::DdHfp> {
    use crate::generated::{Cudd_PrintGroupedOrder, Cudd_StdPostReordHook, Cudd_StdPreReordHook};
    let a = f as usize;
    if a == Cudd_StdPreReordHook as *const () as usize {
        return Some(cudd::cudd::api::std_pre_reord_hook);
    }
    if a == Cudd_StdPostReordHook as *const () as usize {
        return Some(cudd::cudd::api::std_post_reord_hook);
    }
    if a == Cudd_PrintGroupedOrder as *const () as usize {
        return Some(cudd::cudd::api::print_grouped_order);
    }
    let key = dd as *mut DdManager as usize;
    let mut h = custom_hooks();
    for k in 0..TRAMPOLINES.len() {
        if h.get(&(key, k)) == Some(&a) {
            return Some(TRAMPOLINES[k]);
        }
    }
    if !alloc {
        return None;
    }
    for (k, t) in TRAMPOLINES.iter().enumerate() {
        if let std::collections::hash_map::Entry::Vacant(e) = h.entry((key, k)) {
            e.insert(a);
            return Some(*t);
        }
    }
    unsupported("more than 8 user-defined hooks in one manager");
}

/// `int Cudd_AddHook(DdManager * dd, DD_HFP f, Cudd_HookType where)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_AddHook(dd: *mut DdManagerC, f: DdHfpC, where_: c_int) -> c_int {
    let (dd, _) = unsafe { mgr(dd) };
    let w: CuddHookType = hookty(where_);
    let h = rust_hook(dd, f, true).expect("allocated");
    dd.add_hook(h, w)
}

/// `int Cudd_RemoveHook(DdManager * dd, DD_HFP f, Cudd_HookType where)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_RemoveHook(dd: *mut DdManagerC, f: DdHfpC, where_: c_int) -> c_int {
    let (dd, _) = unsafe { mgr(dd) };
    match rust_hook(dd, f, false) {
        Some(h) => dd.remove_hook(h, hookty(where_)),
        None => 0,
    }
}

/// `int Cudd_IsInHook(DdManager * dd, DD_HFP f, Cudd_HookType where)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_IsInHook(dd: *mut DdManagerC, f: DdHfpC, where_: c_int) -> c_int {
    let (dd, _) = unsafe { mgr(dd) };
    match rust_hook(dd, f, false) {
        Some(h) => dd.is_in_hook(h, hookty(where_)),
        None => 0,
    }
}

/// C `DD_THFP`.
pub type DdThfpC = unsafe extern "C" fn(*const c_void) -> c_int;

/// `void Cudd_RegisterTerminationCallback(DdManager * unique, DD_THFP callback, void * callback_arg)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_RegisterTerminationCallback(
    unique: *mut DdManagerC,
    callback: Option<DdThfpC>,
    callback_arg: *mut c_void,
) {
    let (dd, _) = unsafe { mgr(unique) };
    match callback {
        // SAFETY (closure): calls the C callback with its own argument, as
        // CUDD does.
        Some(cb) => dd.register_termination_callback(Box::new(move || unsafe { cb(callback_arg) } != 0)),
        None => dd.unregister_termination_callback(),
    }
}

/// C `DD_TOHFP`.
pub type DdTohfpC = unsafe extern "C" fn(*mut DdManagerC, *mut c_void);

/// Timeout handlers registered from C, by manager address (for
/// `Cudd_ReadTimeoutHandler`).
fn timeout_handlers() -> std::sync::MutexGuard<'static, HashMap<usize, (usize, usize)>> {
    static H: LazyLock<Mutex<HashMap<usize, (usize, usize)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    H.lock().unwrap_or_else(|e| e.into_inner())
}

/// `void Cudd_RegisterTimeoutHandler(DdManager * unique, DD_TOHFP handler, void * arg)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_RegisterTimeoutHandler(unique: *mut DdManagerC, handler: Option<DdTohfpC>, arg: *mut c_void) {
    let (dd, _) = unsafe { mgr(unique) };
    let key = dd as *mut DdManager as usize;
    match handler {
        Some(h) => {
            timeout_handlers().insert(key, (h as usize, arg as usize));
            // SAFETY (closure): calls the C handler with the manager and its
            // argument, as CUDD does.
            dd.register_timeout_handler(Some(Box::new(move |d: &mut DdManager| unsafe { h(mgr_ptr(d), arg) })));
        }
        None => {
            timeout_handlers().remove(&key);
            dd.register_timeout_handler(None);
        }
    }
}

/// `DD_TOHFP Cudd_ReadTimeoutHandler(DdManager * unique, void ** argp)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ReadTimeoutHandler(unique: *mut DdManagerC, argp: *mut *mut c_void) -> Option<DdTohfpC> {
    let (dd, _) = unsafe { mgr(unique) };
    // The shim's table, not `dd.read_timeout_handler()`: the Rust manager
    // moves the handler out while it runs, so the handler could not read
    // itself back (C returns it). The table follows every
    // Cudd_RegisterTimeoutHandler and is cleared by Cudd_Quit.
    let key = dd as *mut DdManager as usize;
    match timeout_handlers().get(&key) {
        Some(&(h, a)) => {
            unsafe { put(argp, a as *mut c_void) };
            // SAFETY: `h` was stored from a `DD_TOHFP` above.
            Some(unsafe { std::mem::transmute::<usize, DdTohfpC>(h) })
        }
        _ => {
            unsafe { put(argp, std::ptr::null_mut()) };
            None
        }
    }
}

/// C `DD_OOMFP`.
pub type DdOomfpC = unsafe extern "C" fn(usize);

/// Out-of-memory callbacks are recorded for C (`Cudd_RegisterOutOfMemoryCallback`
/// returns the previous one) but never called: Rust aborts on allocation
/// failure. Per manager address; absent means `Cudd_OutOfMem` (C default).
fn oom_callbacks() -> std::sync::MutexGuard<'static, HashMap<usize, usize>> {
    static H: LazyLock<Mutex<HashMap<usize, usize>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    H.lock().unwrap_or_else(|e| e.into_inner())
}

/// `DD_OOMFP Cudd_RegisterOutOfMemoryCallback(DdManager * unique, DD_OOMFP callback)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_RegisterOutOfMemoryCallback(unique: *mut DdManagerC, callback: DdOomfpC) -> DdOomfpC {
    let (dd, _) = unsafe { mgr(unique) };
    let key = dd as *mut DdManager as usize;
    let prev = oom_callbacks().insert(key, callback as usize);
    match prev {
        // SAFETY: stored from a `DD_OOMFP`.
        Some(p) => unsafe { std::mem::transmute::<usize, DdOomfpC>(p) },
        None => crate::generated::Cudd_OutOfMem,
    }
}

/// `void Cudd_UnregisterOutOfMemoryCallback(DdManager * unique)`: C installs
/// `Cudd_OutOfMemSilent`, which the next `Cudd_RegisterOutOfMemoryCallback`
/// returns.
#[no_mangle]
pub unsafe extern "C" fn Cudd_UnregisterOutOfMemoryCallback(unique: *mut DdManagerC) {
    let (dd, _) = unsafe { mgr(unique) };
    let key = dd as *mut DdManager as usize;
    oom_callbacks().insert(key, crate::generated::Cudd_OutOfMemSilent as *const () as usize);
    dd.unregister_out_of_memory_callback();
}

/// `DD_OOMFP Cudd_InstallOutOfMemoryHandler(DD_OOMFP newHandler)`: recorded
/// only (see `oom_callbacks`).
#[no_mangle]
pub unsafe extern "C" fn Cudd_InstallOutOfMemoryHandler(newHandler: DdOomfpC) -> DdOomfpC {
    static H: Mutex<usize> = Mutex::new(0);
    let mut h = H.lock().unwrap_or_else(|e| e.into_inner());
    let prev = std::mem::replace(&mut *h, newHandler as usize);
    if prev == 0 {
        crate::generated::Cudd_OutOfMem
    } else {
        // SAFETY: stored from a `DD_OOMFP`.
        unsafe { std::mem::transmute::<usize, DdOomfpC>(prev) }
    }
}

/// Application hooks (`void *`) by manager address.
fn app_hooks() -> std::sync::MutexGuard<'static, HashMap<usize, usize>> {
    static H: LazyLock<Mutex<HashMap<usize, usize>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    H.lock().unwrap_or_else(|e| e.into_inner())
}

/// `void Cudd_SetApplicationHook(DdManager * dd, void * value)` (kept by the
/// shim; the Rust manager's hook holds a Rust value instead).
#[no_mangle]
pub unsafe extern "C" fn Cudd_SetApplicationHook(dd: *mut DdManagerC, value: *mut c_void) {
    let (dd, _) = unsafe { mgr(dd) };
    app_hooks().insert(dd as *mut DdManager as usize, value as usize);
}

/// `void * Cudd_ReadApplicationHook(DdManager * dd)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ReadApplicationHook(dd: *mut DdManagerC) -> *mut c_void {
    let (dd, _) = unsafe { mgr(dd) };
    app_hooks().get(&(dd as *mut DdManager as usize)).copied().unwrap_or(0) as *mut c_void
}

/*---------------------------------------------------------------------------*/
/* MtrNode * (variable group trees)                                          */
/*---------------------------------------------------------------------------*/

/// Base of fake `MtrNode *` values: `MTR_BASE | slot << 32 | id << 4`
/// (non-canonical, never dereferenced; mtr.h keeps `MtrNode` opaque).
const MTR_BASE: usize = 0xde00_0000_0000_0000;

/// `MtrNode *` handed to C -> Rust handle.
fn mtr_nodes() -> std::sync::MutexGuard<'static, HashMap<usize, MtrNode>> {
    static H: LazyLock<Mutex<HashMap<usize, MtrNode>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    H.lock().unwrap_or_else(|e| e.into_inner())
}

fn mtr_out(slot: u32, t: Option<MtrNode>) -> *mut c_void {
    match t {
        None => std::ptr::null_mut(),
        Some(t) => {
            let p = MTR_BASE | (slot as usize) << 32 | (t.id() as usize) << 4;
            mtr_nodes().insert(p, t);
            p as *mut c_void
        }
    }
}

fn mtr_in(p: *mut c_void) -> Option<MtrNode> {
    if p.is_null() {
        return None;
    }
    match mtr_nodes().get(&(p as usize)) {
        Some(&t) => Some(t),
        None => unsupported("an MtrNode * not obtained from this library"),
    }
}

/// `MtrNode * Cudd_MakeTreeNode(DdManager * dd, unsigned int low, unsigned int size, unsigned int type)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_MakeTreeNode(dd: *mut DdManagerC, low: c_uint, size: c_uint, type_: c_uint) -> *mut c_void {
    let (dd, s) = unsafe { mgr(dd) };
    mtr_out(s, dd.make_tree_node(low, size, type_))
}

/// `MtrNode * Cudd_MakeZddTreeNode(DdManager * dd, unsigned int low, unsigned int size, unsigned int type)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_MakeZddTreeNode(dd: *mut DdManagerC, low: c_uint, size: c_uint, type_: c_uint) -> *mut c_void {
    let (dd, s) = unsafe { mgr(dd) };
    mtr_out(s, dd.make_zdd_tree_node(low, size, type_))
}

/// `MtrNode * Cudd_ReadTree(DdManager * dd)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ReadTree(dd: *mut DdManagerC) -> *mut c_void {
    let (dd, s) = unsafe { mgr(dd) };
    mtr_out(s, dd.read_tree())
}

/// `void Cudd_SetTree(DdManager * dd, MtrNode * tree)`: the tree must come
/// from this manager (`Cudd_MakeTreeNode`/`Cudd_ReadTree`); trees built
/// with the C mtr library are not supported.
#[no_mangle]
pub unsafe extern "C" fn Cudd_SetTree(dd: *mut DdManagerC, tree: *mut c_void) {
    let (dd, _) = unsafe { mgr(dd) };
    dd.set_tree(mtr_in(tree));
}

/// `MtrNode * Cudd_ReadZddTree(DdManager * dd)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ReadZddTree(dd: *mut DdManagerC) -> *mut c_void {
    let (dd, s) = unsafe { mgr(dd) };
    mtr_out(s, dd.read_zdd_tree())
}

/// `void Cudd_SetZddTree(DdManager * dd, MtrNode * tree)` (as `Cudd_SetTree`).
#[no_mangle]
pub unsafe extern "C" fn Cudd_SetZddTree(dd: *mut DdManagerC, tree: *mut c_void) {
    let (dd, _) = unsafe { mgr(dd) };
    dd.set_zdd_tree(mtr_in(tree));
}

/*---------------------------------------------------------------------------*/
/* DdTlcInfo * (two-literal clauses)                                         */
/*---------------------------------------------------------------------------*/

/// `DdTlcInfo * Cudd_FindTwoLiteralClauses(DdManager * dd, DdNode * f)`: a boxed `DdTlcInfo`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_FindTwoLiteralClauses(dd: *mut DdManagerC, f: *mut DdNodeC) -> *mut c_void {
    let (dd, _) = unsafe { mgr(dd) };
    match dd.find_two_literal_clauses(node_in(f)) {
        Some(t) => Box::into_raw(Box::new(t)) as *mut c_void,
        None => std::ptr::null_mut(),
    }
}

/// `int Cudd_ReadIthClause(DdTlcInfo * tlc, int i, unsigned int * var1, unsigned int * var2, int * phase1, int * phase2)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ReadIthClause(
    tlc: *mut c_void,
    i: c_int,
    var1: *mut c_uint,
    var2: *mut c_uint,
    phase1: *mut c_int,
    phase2: *mut c_int,
) -> c_int {
    if tlc.is_null() {
        return 0;
    }
    // SAFETY: `tlc` came from `Box::into_raw` in Cudd_FindTwoLiteralClauses.
    let t = unsafe { &*(tlc as *const DdTlcInfo) };
    match t.read_ith_clause(i) {
        Some((a, b, p, q)) => {
            unsafe {
                put(var1, a);
                put(var2, b);
                put(phase1, p);
                put(phase2, q);
            }
            1
        }
        None => 0,
    }
}

/// `void Cudd_tlcInfoFree(DdTlcInfo * t)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_tlcInfoFree(t: *mut c_void) {
    if !t.is_null() {
        // SAFETY: `t` came from `Box::into_raw` in Cudd_FindTwoLiteralClauses.
        unsafe { Box::from_raw(t as *mut DdTlcInfo) }.tlc_info_free();
    }
}

/*---------------------------------------------------------------------------*/
/* Cudd_PrioritySelect                                                       */
/*---------------------------------------------------------------------------*/

/// C `DD_PRFP`.
pub type DdPrfpC =
    unsafe extern "C" fn(*mut DdManagerC, c_int, *mut *mut DdNodeC, *mut *mut DdNodeC, *mut *mut DdNodeC) -> *mut DdNodeC;

/// `DdNode * Cudd_PrioritySelect(DdManager * dd, DdNode * R, DdNode ** x, DdNode ** y, DdNode ** z, DdNode * Pi, int n, DD_PRFP Pifunc)`:
/// `Pifunc` must be `NULL` or one of the priority functions of cudd.h
/// (`Cudd_Xgty`, `Cudd_Dxygtdxz`, `Cudd_Dxygtdyz`).
#[no_mangle]
pub unsafe extern "C" fn Cudd_PrioritySelect(
    dd: *mut DdManagerC,
    R: *mut DdNodeC,
    x: *mut *mut DdNodeC,
    y: *mut *mut DdNodeC,
    z: *mut *mut DdNodeC,
    Pi: *mut DdNodeC,
    n: c_int,
    Pifunc: Option<DdPrfpC>,
) -> *mut DdNodeC {
    use crate::generated::{Cudd_Dxygtdxz, Cudd_Dxygtdyz, Cudd_Xgty};
    let f: Option<cudd::cudd::priority::DdPrfp> = match Pifunc {
        None => None,
        Some(p) if p as usize == Cudd_Xgty as *const () as usize => Some(DdManager::xgty),
        Some(p) if p as usize == Cudd_Dxygtdxz as *const () as usize => Some(DdManager::dxygtdxz),
        Some(p) if p as usize == Cudd_Dxygtdyz as *const () as usize => Some(DdManager::dxygtdyz),
        Some(_) => unsupported("Cudd_PrioritySelect with a user-defined priority function"),
    };
    let (dd, s) = unsafe { mgr(dd) };
    let (xv, yv, zv) = unsafe { (nodes_in(x, n), nodes_in(y, n), opt_nodes_in(z, n)) };
    node_opt_out(s, dd.priority_select(node_in(R), &xv, &yv, zv.as_deref(), node_opt_in(Pi), n, f))
}

/*---------------------------------------------------------------------------*/
/* Matrix readers (FILE * input)                                             */
/*---------------------------------------------------------------------------*/

/// A C `FILE *` as `BufRead`, one byte at a time with `fgetc`. A byte that
/// was peeked but not consumed is pushed back with `ungetc` on drop, so the
/// C stream is left exactly after what the reader consumed.
struct CRead {
    fp: *mut FILE,
    buf: [u8; 1],
    full: bool,
}

impl std::io::Read for CRead {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        use std::io::BufRead;
        let n = {
            let b = self.fill_buf()?;
            let n = b.len().min(out.len());
            out[..n].copy_from_slice(&b[..n]);
            n
        };
        self.consume(n);
        Ok(n)
    }
}

impl std::io::BufRead for CRead {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        if !self.full {
            let c = unsafe { fgetc(self.fp) };
            if c < 0 {
                return Ok(&[]);
            }
            self.buf[0] = c as u8;
            self.full = true;
        }
        Ok(&self.buf)
    }
    fn consume(&mut self, n: usize) {
        if n > 0 {
            self.full = false;
        }
    }
}

impl Drop for CRead {
    fn drop(&mut self) {
        if self.full {
            unsafe { ungetc(self.buf[0] as c_int, self.fp) };
        }
    }
}

/// Reads the C in/out array `*p` of `*len` nodes (`*p` may be `NULL`).
unsafe fn vars_in(p: *mut *mut *mut DdNodeC, len: *mut c_int) -> Vec<DdNode> {
    let arr = unsafe { get(p) };
    unsafe { nodes_in(arr, get(len)) }
}

/// Stores `v` back into `*p`, `realloc`ing it as C does.
unsafe fn vars_out(s: u32, p: *mut *mut *mut DdNodeC, v: &[DdNode]) {
    let old = unsafe { get(p) };
    if v.is_empty() {
        return;
    }
    // C pointers, not handles: `size_of_val(v)` (4-byte handles) allocated
    // half the array, and the loop below wrote past its end.
    let bytes = v.len() * std::mem::size_of::<*mut DdNodeC>();
    let q = unsafe { realloc(old as *mut c_void, bytes) } as *mut *mut DdNodeC;
    if q.is_null() {
        return;
    }
    let out = unsafe { arr_out(q, v.len() as i32) };
    for (o, &x) in out.iter_mut().zip(v) {
        *o = node_out(s, x);
    }
    unsafe { put(p, q) };
}

macro_rules! matrix_reader {
    ($cname:ident, $rname:ident, [$($xs:ident),*], $(, $pr:ident)?) => {
        #[doc = concat!("`", stringify!($cname), "`: reads with `fgetc`; the variable arrays are `realloc`ed as in C.")]
        #[no_mangle]
        pub unsafe extern "C" fn $cname(
            fp: *mut FILE, dd: *mut DdManagerC, E: *mut *mut DdNodeC,
            $($xs: *mut *mut *mut DdNodeC,)*
            nx: *mut c_int, ny: *mut c_int, m: *mut c_int, n: *mut c_int,
            bx: c_int, sx: c_int, by: c_int, sy: c_int $(, $pr: c_int)?
        ) -> c_int {
            let (dd, s) = unsafe { mgr(dd) };
            let mut lens = unsafe { [get(nx), get(ny), get(m), get(n)] };
            let mut e = DdNode::default();
            matrix_reader!(@vecs s, nx, ny, [$($xs),*]);
            let mut rd = CRead { fp, buf: [0], full: false };
            let r = {
                let mut cf = cudd::cudd::read::CFile::new(&mut rd);
                let [a, b, c, d] = &mut lens;
                dd.$rname(&mut cf, &mut e, $(&mut $xs.1,)* a, b, c, d, bx, sx, by, sy $(, $pr)?)
            };
            drop(rd);
            unsafe {
                put(nx, lens[0]); put(ny, lens[1]); put(m, lens[2]); put(n, lens[3]);
                $(vars_out(s, $xs.0, &$xs.1);)*
                // C assigns *E as soon as it builds the matrix, also on a
                // later error return.
                if e != DdNode::default() { put(E, node_out(s, e)); }
            }
            r
        }
    };
    (@vecs $s:ident, $nx:ident, $ny:ident, [$($xs:ident),*]) => {
        $(let mut $xs = ($xs, unsafe { vars_in($xs, matrix_reader!(@len $xs, $nx, $ny)) });)*
    };
    (@len x, $nx:ident, $ny:ident) => { $nx };
    (@len xn, $nx:ident, $ny:ident) => { $nx };
    (@len y, $nx:ident, $ny:ident) => { $ny };
    (@len yn_, $nx:ident, $ny:ident) => { $ny };
}

matrix_reader!(Cudd_addRead, add_read, [x, y, xn, yn_],);
matrix_reader!(Cudd_bddRead, bdd_read, [x, y],);
matrix_reader!(Cudd_addHarwell, add_harwell, [x, y, xn, yn_], , pr);

/*---------------------------------------------------------------------------*/
/* Arbitrary precision (DdApaNumber = DdApaDigit *, malloc'ed)               */
/*---------------------------------------------------------------------------*/

/// `DdApaNumber Cudd_NewApaNumber(int digits)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_NewApaNumber(digits: c_int) -> *mut u32 {
    malloc_copy(&vec![0u32; digits.max(0) as usize])
}

/// `void Cudd_FreeApaNumber(DdApaNumber number)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_FreeApaNumber(number: *mut u32) {
    unsafe { free(number as *mut c_void) };
}

/// `void Cudd_ApaCopy(int digits, DdConstApaNumber source, DdApaNumber dest)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaCopy(digits: c_int, source: *const u32, dest: *mut u32) {
    let s = unsafe { arr_in(source, digits) }.to_vec();
    cudd::cudd::apa::apa_copy(digits, &s, unsafe { arr_out(dest, digits) });
}

/// `DdApaDigit Cudd_ApaAdd(int digits, DdConstApaNumber a, DdConstApaNumber b, DdApaNumber sum)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaAdd(digits: c_int, a: *const u32, b: *const u32, sum: *mut u32) -> u32 {
    let (a, b) = unsafe { (arr_in(a, digits).to_vec(), arr_in(b, digits).to_vec()) };
    cudd::cudd::apa::apa_add(digits, &a, &b, unsafe { arr_out(sum, digits) })
}

/// `DdApaDigit Cudd_ApaSubtract(int digits, DdConstApaNumber a, DdConstApaNumber b, DdApaNumber diff)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaSubtract(digits: c_int, a: *const u32, b: *const u32, diff: *mut u32) -> u32 {
    let (a, b) = unsafe { (arr_in(a, digits).to_vec(), arr_in(b, digits).to_vec()) };
    cudd::cudd::apa::apa_subtract(digits, &a, &b, unsafe { arr_out(diff, digits) })
}

/// `DdApaDigit Cudd_ApaShortDivision(int digits, DdConstApaNumber dividend, DdApaDigit divisor, DdApaNumber quotient)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaShortDivision(digits: c_int, dividend: *const u32, divisor: u32, quotient: *mut u32) -> u32 {
    let d = unsafe { arr_in(dividend, digits) }.to_vec();
    cudd::cudd::apa::apa_short_division(digits, &d, divisor, unsafe { arr_out(quotient, digits) })
}

/// `unsigned int Cudd_ApaIntDivision(int digits, DdConstApaNumber dividend, unsigned int divisor, DdApaNumber quotient)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaIntDivision(digits: c_int, dividend: *const u32, divisor: c_uint, quotient: *mut u32) -> c_uint {
    let d = unsafe { arr_in(dividend, digits) }.to_vec();
    cudd::cudd::apa::apa_int_division(digits, &d, divisor, unsafe { arr_out(quotient, digits) })
}

/// `void Cudd_ApaShiftRight(int digits, DdApaDigit in, DdConstApaNumber a, DdApaNumber b)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaShiftRight(digits: c_int, in_: u32, a: *const u32, b: *mut u32) {
    let a = unsafe { arr_in(a, digits) }.to_vec();
    cudd::cudd::apa::apa_shift_right(digits, in_, &a, unsafe { arr_out(b, digits) });
}

/// `void Cudd_ApaSetToLiteral(int digits, DdApaNumber number, DdApaDigit literal)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaSetToLiteral(digits: c_int, number: *mut u32, literal: u32) {
    cudd::cudd::apa::apa_set_to_literal(digits, unsafe { arr_out(number, digits) }, literal);
}

/// `void Cudd_ApaPowerOfTwo(int digits, DdApaNumber number, int power)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaPowerOfTwo(digits: c_int, number: *mut u32, power: c_int) {
    cudd::cudd::apa::apa_power_of_two(digits, unsafe { arr_out(number, digits) }, power);
}

/// `int Cudd_ApaCompare(int digitsFirst, DdConstApaNumber first, int digitsSecond, DdConstApaNumber second)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaCompare(digitsFirst: c_int, first: *const u32, digitsSecond: c_int, second: *const u32) -> c_int {
    let (a, b) = unsafe { (arr_in(first, digitsFirst), arr_in(second, digitsSecond)) };
    cudd::cudd::apa::apa_compare(digitsFirst, a, digitsSecond, b)
}

/// `int Cudd_ApaCompareRatios(int digitsFirst, DdConstApaNumber firstNum, unsigned int firstDen, int digitsSecond, DdConstApaNumber secondNum, unsigned int secondDen)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaCompareRatios(
    digitsFirst: c_int,
    firstNum: *const u32,
    firstDen: c_uint,
    digitsSecond: c_int,
    secondNum: *const u32,
    secondDen: c_uint,
) -> c_int {
    let (a, b) = unsafe { (arr_in(firstNum, digitsFirst), arr_in(secondNum, digitsSecond)) };
    cudd::cudd::apa::apa_compare_ratios(digitsFirst, a, firstDen, digitsSecond, b, secondDen)
}

/// `int Cudd_ApaPrintHex(FILE * fp, int digits, DdConstApaNumber number)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaPrintHex(fp: *mut FILE, digits: c_int, number: *const u32) -> c_int {
    cudd::cudd::apa::apa_print_hex(&mut CFile(fp), digits, unsafe { arr_in(number, digits) })
}

/// `int Cudd_ApaPrintDecimal(FILE * fp, int digits, DdConstApaNumber number)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaPrintDecimal(fp: *mut FILE, digits: c_int, number: *const u32) -> c_int {
    cudd::cudd::apa::apa_print_decimal(&mut CFile(fp), digits, unsafe { arr_in(number, digits) })
}

/// `char * Cudd_ApaStringDecimal(int digits, DdConstApaNumber number)`: `malloc`ed.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaStringDecimal(digits: c_int, number: *const u32) -> *mut c_char {
    malloc_str(&cudd::cudd::apa::apa_string_decimal(digits, unsafe { arr_in(number, digits) }))
}

/// `int Cudd_ApaPrintExponential(FILE * fp, int digits, DdConstApaNumber number, int precision)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaPrintExponential(fp: *mut FILE, digits: c_int, number: *const u32, precision: c_int) -> c_int {
    cudd::cudd::apa::apa_print_exponential(&mut CFile(fp), digits, unsafe { arr_in(number, digits) }, precision)
}

/// `DdApaNumber Cudd_ApaCountMinterm(const DdManager * manager, DdNode * node, int nvars, int * digits)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaCountMinterm(manager: *mut DdManagerC, node: *mut DdNodeC, nvars: c_int, digits: *mut c_int) -> *mut u32 {
    let (dd, _) = unsafe { mgr(manager) };
    match dd.apa_count_minterm(node_in(node), nvars) {
        Some((v, d)) => {
            unsafe { put(digits, d) };
            malloc_copy(&v)
        }
        None => std::ptr::null_mut(),
    }
}

/// `int Cudd_ApaPrintMinterm(FILE * fp, const DdManager * dd, DdNode * node, int nvars)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaPrintMinterm(fp: *mut FILE, dd: *mut DdManagerC, node: *mut DdNodeC, nvars: c_int) -> c_int {
    let (dd, _) = unsafe { mgr(dd) };
    cudd::cudd::apa::apa_print_minterm(&mut CFile(fp), &*dd, node_in(node), nvars)
}

/// `int Cudd_ApaPrintMintermExp(FILE * fp, const DdManager * dd, DdNode * node, int nvars, int precision)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaPrintMintermExp(
    fp: *mut FILE,
    dd: *mut DdManagerC,
    node: *mut DdNodeC,
    nvars: c_int,
    precision: c_int,
) -> c_int {
    let (dd, _) = unsafe { mgr(dd) };
    cudd::cudd::apa::apa_print_minterm_exp(&mut CFile(fp), &*dd, node_in(node), nvars, precision)
}

/// `int Cudd_ApaPrintDensity(FILE * fp, DdManager * dd, DdNode * node, int nvars)`.
#[no_mangle]
pub unsafe extern "C" fn Cudd_ApaPrintDensity(fp: *mut FILE, dd: *mut DdManagerC, node: *mut DdNodeC, nvars: c_int) -> c_int {
    let (dd, _) = unsafe { mgr(dd) };
    cudd::cudd::apa::apa_print_density(&mut CFile(fp), &*dd, node_in(node), nvars)
}

/*---------------------------------------------------------------------------*/
/* Unsupported: exported so that programs link; abort when called           */
/*---------------------------------------------------------------------------*/

/// Aborts with a message naming the unsupported feature.
pub fn unsupported(what: &str) -> ! {
    let _ = writeln!(CFile(c_stderr()), "cudd-capi: {what} is not supported by the Rust port's C layer");
    std::process::abort()
}

macro_rules! unsupported_fns {
    ($($name:ident ( $($a:ident : $t:ty),* ) $(-> $r:ty)? ; $why:literal)*) => {
        $(
            #[doc = concat!("Not supported (aborts): ", $why)]
            #[no_mangle]
            pub unsafe extern "C" fn $name($($a: $t),*) $(-> $r)? {
                $(let _ = $a;)*
                unsupported(concat!(stringify!($name), " (", $why, ")"))
            }
        )*
    };
}

// No stubs left: every cudd.h function has a Rust counterpart (G4b ported
// the last three). Keep this list for functions that cannot be supported.
unsupported_fns! {
}
