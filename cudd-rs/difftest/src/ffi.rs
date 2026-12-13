//! Hand-written FFI bindings to the subset of `cudd.h` (and two internal
//! `cuddInt.h` functions) used by the differential tests.
//!
//! Later packages add the declarations they need here.

#![allow(non_snake_case, dead_code)]

use std::os::raw::{c_char, c_double, c_int, c_long, c_uint};

/// Opaque C `DdManager`.
#[repr(C)]
pub struct DdManager {
    _private: [u8; 0],
}

/// Opaque C `FILE`.
#[repr(C)]
pub struct FILE {
    _private: [u8; 0],
}

/// Opaque C `DdNode`.
#[repr(C)]
pub struct DdNode {
    _private: [u8; 0],
}

/// Opaque C `MtrNode`.
#[repr(C)]
pub struct MtrNode {
    _private: [u8; 0],
}

/// `node->size` of a C `MtrNode` (third 32-bit `MtrHalfWord`: `flags`,
/// `low`, `size`, `index`, then the pointers).
///
/// # Safety
/// `n` must point to a live `MtrNode`.
pub unsafe fn mtr_size(n: *mut MtrNode) -> u32 {
    *(n as *const u32).add(2)
}

/// `DD_TOHFP`: timeout handler.
pub type DdTohfp = unsafe extern "C" fn(dd: *mut DdManager, arg: *mut std::os::raw::c_void);

/// `CUDD_TIMEOUT_EXPIRED` (value of `Cudd_ErrorType`).
pub const CUDD_TIMEOUT_EXPIRED: c_int = 4;

/// `Cudd_Regular`.
pub fn regular(n: *mut DdNode) -> *mut DdNode {
    (n as usize & !1usize) as *mut DdNode
}

/// `Cudd_Regular(n)->ref`: the second 32-bit word of the C `DdNode`
/// (`DdHalfWord index; DdHalfWord ref; ...` with 64-bit `DdHalfWord`s off).
///
/// # Safety
/// `n` must point to a live node of a C manager.
pub unsafe fn node_ref(n: *mut DdNode) -> u32 {
    *(regular(n) as *const u32).add(1)
}

pub const CUDD_UNIQUE_SLOTS: c_uint = 256;
pub const CUDD_CACHE_SLOTS: c_uint = 262144;

extern "C" {
    /* cuddInit.c */
    pub fn Cudd_Init(
        numVars: c_uint,
        numVarsZ: c_uint,
        numSlots: c_uint,
        cacheSize: c_uint,
        maxMemory: usize,
    ) -> *mut DdManager;
    pub fn Cudd_Quit(unique: *mut DdManager);

    /* cuddAPI.c */
    pub fn Cudd_bddNewVar(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_bddNewVarAtLevel(dd: *mut DdManager, level: c_int) -> *mut DdNode;
    pub fn Cudd_bddIthVar(dd: *mut DdManager, i: c_int) -> *mut DdNode;
    pub fn Cudd_ReadOne(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_ReadLogicZero(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_ReadSize(dd: *mut DdManager) -> c_int;
    pub fn Cudd_ReadPerm(dd: *mut DdManager, i: c_int) -> c_int;
    pub fn Cudd_ReadKeys(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadDead(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadMinDead(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadSlots(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadCacheSlots(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadCacheLookUps(dd: *mut DdManager) -> c_double;
    pub fn Cudd_ReadCacheHits(dd: *mut DdManager) -> c_double;
    pub fn Cudd_ReadNodeCount(dd: *mut DdManager) -> c_long;
    pub fn Cudd_ReadPeakNodeCount(dd: *mut DdManager) -> c_long;
    pub fn Cudd_ReadPeakLiveNodeCount(dd: *mut DdManager) -> c_int;
    pub fn Cudd_ReadGarbageCollections(dd: *mut DdManager) -> c_int;
    pub fn Cudd_ReadMemoryInUse(dd: *mut DdManager) -> usize;
    pub fn Cudd_ReadLooseUpTo(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadMaxCacheHard(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadReorderings(dd: *mut DdManager) -> c_uint;

    /* cuddRef.c */
    pub fn Cudd_Ref(n: *mut DdNode);
    pub fn Cudd_RecursiveDeref(table: *mut DdManager, n: *mut DdNode);
    pub fn Cudd_IterDerefBdd(table: *mut DdManager, n: *mut DdNode);
    pub fn Cudd_DelayedDerefBdd(table: *mut DdManager, n: *mut DdNode);

    /* cuddBddIte.c */
    pub fn Cudd_bddIte(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, h: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddIteConstant(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, h: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddIntersect(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddAnd(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddOr(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddNand(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddNor(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddXor(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddXnor(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddLeq(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> c_int;

    /* cuddUtil.c */
    pub fn Cudd_DagSize(node: *mut DdNode) -> c_int;
    pub fn Cudd_CountMinterm(manager: *mut DdManager, node: *mut DdNode, nvars: c_int) -> c_double;
    pub fn Cudd_CountPath(node: *mut DdNode) -> c_double;
    pub fn Cudd_T(node: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_E(node: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_NodeReadIndex(node: *mut DdNode) -> c_uint;
    pub fn Cudd_IsConstant(node: *mut DdNode) -> c_int;
    pub fn Cudd_IsNonConstant(f: *mut DdNode) -> c_int;
    pub fn Cudd_V(node: *mut DdNode) -> c_double;
    pub fn Cudd_bddIsVar(dd: *mut DdManager, f: *mut DdNode) -> c_int;
    pub fn Cudd_addIthVar(dd: *mut DdManager, i: c_int) -> *mut DdNode;
    pub fn Cudd_ReadZero(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_ApaPrintMinterm(fp: *mut FILE, dd: *mut DdManager, node: *mut DdNode, nvars: c_int) -> c_int;
    pub fn Cudd_ApaPrintMintermExp(
        fp: *mut FILE,
        dd: *mut DdManager,
        node: *mut DdNode,
        nvars: c_int,
        precision: c_int,
    ) -> c_int;
    pub fn Cudd_ApaPrintDensity(fp: *mut FILE, dd: *mut DdManager, node: *mut DdNode, nvars: c_int) -> c_int;
    pub fn Cudd_ReadInvPerm(dd: *mut DdManager, i: c_int) -> c_int;
    pub fn Cudd_ReadTree(dd: *mut DdManager) -> *mut MtrNode;
    pub fn Cudd_SetTree(dd: *mut DdManager, tree: *mut MtrNode);
    pub fn Cudd_FreeTree(dd: *mut DdManager);
    pub fn Cudd_PrintGroupedOrder(dd: *mut DdManager, str_: *const c_char, data: *mut std::os::raw::c_void) -> c_int;
    pub fn Mtr_InitGroupTree(lower: c_int, size: c_int) -> *mut MtrNode;
    pub fn Mtr_MakeGroup(root: *mut MtrNode, low: c_uint, size: c_uint, flags: c_uint) -> *mut MtrNode;
    pub fn Cudd_EstimateCofactor(dd: *mut DdManager, f: *mut DdNode, i: c_int, phase: c_int) -> c_int;
    pub fn Cudd_SupportSize(dd: *mut DdManager, f: *mut DdNode) -> c_int;
    pub fn Cudd_Support(dd: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddPickOneCube(ddm: *mut DdManager, node: *mut DdNode, string: *mut c_char) -> c_int;
    pub fn Cudd_Random(dd: *mut DdManager) -> i32;
    pub fn Cudd_Srandom(dd: *mut DdManager, seed: i32);

    /* cuddSat.c */
    pub fn Cudd_Eval(dd: *mut DdManager, f: *mut DdNode, inputs: *mut c_int) -> *mut DdNode;

    /* cuddCheck.c */
    pub fn Cudd_DebugCheck(table: *mut DdManager) -> c_int;
    pub fn Cudd_CheckZeroRef(table: *mut DdManager) -> c_int;

    pub fn Cudd_PrintDebug(dd: *mut DdManager, f: *mut DdNode, n: c_int, pr: c_int) -> c_int;
    pub fn Cudd_PrintMinterm(manager: *mut DdManager, node: *mut DdNode) -> c_int;
    pub fn Cudd_ReadStdout(dd: *mut DdManager) -> *mut FILE;
    pub fn Cudd_SetStdout(dd: *mut DdManager, fp: *mut FILE);

    /* libc stdio, to capture C output */
    pub fn tmpfile() -> *mut FILE;
    pub fn fclose(fp: *mut FILE) -> c_int;
    pub fn fflush(fp: *mut FILE) -> c_int;
    pub fn rewind(fp: *mut FILE);
    pub fn fread(ptr: *mut std::os::raw::c_void, size: usize, n: usize, fp: *mut FILE) -> usize;

    /* Time limits and timeout handlers (cuddAPI.c) */
    pub fn Cudd_SetTimeLimit(unique: *mut DdManager, tl: std::os::raw::c_ulong) -> std::os::raw::c_ulong;
    pub fn Cudd_ResetStartTime(unique: *mut DdManager);
    pub fn Cudd_RegisterTimeoutHandler(unique: *mut DdManager, handler: Option<DdTohfp>, arg: *mut std::os::raw::c_void);
    pub fn Cudd_ReadTimeoutHandler(unique: *mut DdManager, argp: *mut *mut std::os::raw::c_void) -> Option<DdTohfp>;
    pub fn Cudd_ReadErrorCode(dd: *mut DdManager) -> c_int;

    /* cuddInt.h (internal, but exported by libcudd.a) */
    pub fn cuddGarbageCollect(unique: *mut DdManager, clearCache: c_int) -> c_int;
}
