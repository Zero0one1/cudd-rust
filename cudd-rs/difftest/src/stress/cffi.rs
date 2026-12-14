//! C declarations used by the V-stress harnesses (in addition to
//! [`crate::ffi`]).

#![allow(non_snake_case, dead_code)]

use std::os::raw::{c_char, c_double, c_int, c_long, c_uint, c_ulong, c_void};

use crate::ffi::{DdManager, DdNode, FILE};

/// `DD_HFP`.
pub type DdHfp = unsafe extern "C" fn(dd: *mut DdManager, s: *const c_char, data: *mut c_void) -> c_int;
/// `DD_THFP`.
pub type DdThfp = unsafe extern "C" fn(arg: *const c_void) -> c_int;
/// `DD_TOHFP`.
pub type DdTohfp = unsafe extern "C" fn(dd: *mut DdManager, arg: *mut c_void);
/// `DD_AOP`.
pub type DdAop = unsafe extern "C" fn(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;

extern "C" {
    pub fn Cudd_SetMaxLive(dd: *mut DdManager, max_live: c_uint);
    pub fn Cudd_ReadMaxLive(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_SetMaxMemory(dd: *mut DdManager, max_memory: usize) -> usize;
    pub fn Cudd_ReadMemoryInUse(dd: *mut DdManager) -> usize;
    pub fn Cudd_SetMaxCacheHard(dd: *mut DdManager, mc: c_uint);
    pub fn Cudd_SetLooseUpTo(dd: *mut DdManager, lut: c_uint);
    pub fn Cudd_ReadErrorCode(dd: *mut DdManager) -> c_int;
    pub fn Cudd_ClearErrorCode(dd: *mut DdManager);
    pub fn Cudd_CheckZeroRef(dd: *mut DdManager) -> c_int;
    pub fn Cudd_CheckKeys(dd: *mut DdManager) -> c_int;
    pub fn Cudd_DebugCheck(dd: *mut DdManager) -> c_int;
    pub fn Cudd_AddHook(dd: *mut DdManager, f: DdHfp, where_: c_int) -> c_int;
    pub fn Cudd_RemoveHook(dd: *mut DdManager, f: DdHfp, where_: c_int) -> c_int;
    pub fn Cudd_SolveEqn(
        dd: *mut DdManager,
        f: *mut DdNode,
        y: *mut DdNode,
        g: *mut *mut DdNode,
        y_index: *mut *mut c_int,
        n: c_int,
    ) -> *mut DdNode;
    pub fn free(p: *mut c_void);
    pub fn Cudd_addResidue(dd: *mut DdManager, n: c_int, m: c_int, options: c_int, top: c_int) -> *mut DdNode;
    pub fn Cudd_IsInHook(dd: *mut DdManager, f: DdHfp, where_: c_int) -> c_int;
    pub fn Cudd_zddReduceHeap(dd: *mut DdManager, heuristic: c_int, minsize: c_int) -> c_int;
    pub fn Cudd_zddIthVar(dd: *mut DdManager, i: c_int) -> *mut DdNode;
    pub fn Cudd_zddUnion(dd: *mut DdManager, p: *mut DdNode, q: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_RecursiveDerefZdd(dd: *mut DdManager, n: *mut DdNode);
    pub fn Cudd_ReadZddSize(dd: *mut DdManager) -> c_int;
    pub fn Cudd_ReadPermZdd(dd: *mut DdManager, i: c_int) -> c_int;
    pub fn Cudd_SetTimeLimit(dd: *mut DdManager, tl: c_ulong) -> c_ulong;
    pub fn Cudd_UnsetTimeLimit(dd: *mut DdManager);
    pub fn Cudd_ResetStartTime(dd: *mut DdManager);
    pub fn Cudd_RegisterTimeoutHandler(dd: *mut DdManager, h: Option<DdTohfp>, arg: *mut c_void);
    pub fn Cudd_RegisterTerminationCallback(dd: *mut DdManager, cb: Option<DdThfp>, arg: *const c_void);
    pub fn Cudd_UnregisterTerminationCallback(dd: *mut DdManager);
    pub fn Cudd_AutodynEnable(dd: *mut DdManager, method: c_int);
    pub fn Cudd_AutodynDisable(dd: *mut DdManager);
    pub fn Cudd_AutodynEnableZdd(dd: *mut DdManager, method: c_int);
    pub fn Cudd_zddReadNodeCount(dd: *mut DdManager) -> c_long;
    pub fn Cudd_SetNextReordering(dd: *mut DdManager, next: c_uint);
    pub fn Cudd_ReadNextReordering(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadReorderings(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReduceHeap(dd: *mut DdManager, heuristic: c_int, minsize: c_int) -> c_int;
    pub fn Cudd_ReadNodeCount(dd: *mut DdManager) -> c_long;
    pub fn Cudd_ReadKeys(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadDead(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadGarbageCollections(dd: *mut DdManager) -> c_int;
    pub fn Cudd_ReadReorderingTime(dd: *mut DdManager) -> c_long;
    pub fn Cudd_ReadSize(dd: *mut DdManager) -> c_int;
    pub fn Cudd_ReadPerm(dd: *mut DdManager, i: c_int) -> c_int;
    pub fn Cudd_ReadPeakNodeCount(dd: *mut DdManager) -> c_long;
    pub fn Cudd_ReadSlots(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadMinDead(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_SetStdout(dd: *mut DdManager, fp: *mut FILE);
    pub fn Cudd_ReadStdout(dd: *mut DdManager) -> *mut FILE;
    pub fn Cudd_ReadStderr(dd: *mut DdManager) -> *mut FILE;
    pub fn Cudd_SetStderr(dd: *mut DdManager, fp: *mut FILE);
    pub fn Cudd_bddAndLimit(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, limit: c_uint) -> *mut DdNode;
    pub fn Cudd_bddAndAbstractLimit(
        dd: *mut DdManager,
        f: *mut DdNode,
        g: *mut DdNode,
        cube: *mut DdNode,
        limit: c_uint,
    ) -> *mut DdNode;
    pub fn Cudd_bddExistAbstractLimit(dd: *mut DdManager, f: *mut DdNode, cube: *mut DdNode, limit: c_uint) -> *mut DdNode;
    pub fn Cudd_bddExistAbstract(dd: *mut DdManager, f: *mut DdNode, cube: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddUnivAbstract(dd: *mut DdManager, f: *mut DdNode, cube: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddAndAbstract(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, cube: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddXorExistAbstract(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, cube: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddCompose(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, v: c_int) -> *mut DdNode;
    pub fn Cudd_bddPermute(dd: *mut DdManager, f: *mut DdNode, permut: *mut c_int) -> *mut DdNode;
    pub fn Cudd_bddVectorCompose(dd: *mut DdManager, f: *mut DdNode, vector: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddConstrain(dd: *mut DdManager, f: *mut DdNode, c: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddRestrict(dd: *mut DdManager, f: *mut DdNode, c: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddBooleanDiff(dd: *mut DdManager, f: *mut DdNode, x: c_int) -> *mut DdNode;
    pub fn Cudd_IndicesToCube(dd: *mut DdManager, array: *mut c_int, n: c_int) -> *mut DdNode;
    pub fn Cudd_BddToAdd(dd: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addBddPattern(dd: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addApply(dd: *mut DdManager, op: DdAop, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addPlus(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addTimes(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addMaximum(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addMinus(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addPermute(dd: *mut DdManager, f: *mut DdNode, permut: *mut c_int) -> *mut DdNode;
    pub fn Cudd_addExistAbstract(dd: *mut DdManager, f: *mut DdNode, cube: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addBddStrictThreshold(dd: *mut DdManager, f: *mut DdNode, value: c_double) -> *mut DdNode;
    pub fn Cudd_ReadZero(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_SharingSize(nodes: *mut *mut DdNode, n: c_int) -> c_int;
    pub fn Cudd_bddNewVar(dd: *mut DdManager) -> *mut DdNode;
    pub fn fopen(path: *const c_char, mode: *const c_char) -> *mut FILE;
    pub fn fclose(fp: *mut FILE) -> c_int;
}
