//! Minimal FFI bindings to the C CUDD library (the subset the benchmarks use).

#![allow(non_snake_case, dead_code)]

use std::os::raw::{c_double, c_int, c_long, c_uint, c_void};

#[repr(C)]
pub struct DdManager {
    _private: [u8; 0],
}

#[repr(C)]
pub struct DdNode {
    _private: [u8; 0],
}

#[repr(C)]
pub struct FILE {
    _private: [u8; 0],
}

/// `DD_AOP`.
pub type DdAop = unsafe extern "C" fn(*mut DdManager, *mut *mut DdNode, *mut *mut DdNode) -> *mut DdNode;

extern "C" {
    pub fn Cudd_Init(numVars: c_uint, numVarsZ: c_uint, numSlots: c_uint, cacheSize: c_uint, maxMemory: usize)
        -> *mut DdManager;
    pub fn Cudd_Quit(dd: *mut DdManager);

    pub fn Cudd_bddIthVar(dd: *mut DdManager, i: c_int) -> *mut DdNode;
    pub fn Cudd_ReadOne(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_ReadLogicZero(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_ReadZero(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_Ref(n: *mut DdNode);
    pub fn Cudd_RecursiveDeref(dd: *mut DdManager, n: *mut DdNode);

    pub fn Cudd_bddAnd(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddOr(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddXor(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddIte(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, h: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddExistAbstract(dd: *mut DdManager, f: *mut DdNode, cube: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddAndAbstract(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, cube: *mut DdNode)
        -> *mut DdNode;
    pub fn Cudd_bddSwapVariables(
        dd: *mut DdManager,
        f: *mut DdNode,
        x: *mut *mut DdNode,
        y: *mut *mut DdNode,
        n: c_int,
    ) -> *mut DdNode;
    pub fn Cudd_IndicesToCube(dd: *mut DdManager, array: *mut c_int, n: c_int) -> *mut DdNode;

    pub fn Cudd_addIthVar(dd: *mut DdManager, i: c_int) -> *mut DdNode;
    pub fn Cudd_addConst(dd: *mut DdManager, c: c_double) -> *mut DdNode;
    pub fn Cudd_addApply(dd: *mut DdManager, op: DdAop, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addPlus(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addTimes(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addMatrixMultiply(
        dd: *mut DdManager,
        a: *mut DdNode,
        b: *mut DdNode,
        z: *mut *mut DdNode,
        nz: c_int,
    ) -> *mut DdNode;
    pub fn Cudd_BddToAdd(dd: *mut DdManager, b: *mut DdNode) -> *mut DdNode;

    pub fn Cudd_DagSize(n: *mut DdNode) -> c_int;
    pub fn Cudd_CountMinterm(dd: *mut DdManager, n: *mut DdNode, nvars: c_int) -> c_double;
    pub fn Cudd_ReadNodeCount(dd: *mut DdManager) -> c_long;
    pub fn Cudd_ReadPeakNodeCount(dd: *mut DdManager) -> c_long;
    pub fn Cudd_ReadKeys(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadDead(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadSlots(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadMinDead(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadGarbageCollections(dd: *mut DdManager) -> c_int;
    pub fn Cudd_ReadCacheSlots(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadCacheLookUps(dd: *mut DdManager) -> c_double;
    pub fn Cudd_ReadCacheHits(dd: *mut DdManager) -> c_double;
    pub fn Cudd_PrintInfo(dd: *mut DdManager, fp: *mut FILE) -> c_int;
    /// `heuristic` is a `Cudd_ReorderingType` (4 = `CUDD_REORDER_SIFT`).
    pub fn Cudd_ReduceHeap(dd: *mut DdManager, heuristic: c_int, minsize: c_int) -> c_int;
    pub fn Cudd_ReadPerm(dd: *mut DdManager, i: c_int) -> c_int;

    /* libc */
    pub fn tmpfile() -> *mut FILE;
    pub fn fflush(fp: *mut FILE) -> c_int;
    pub fn rewind(fp: *mut FILE);
    pub fn fread(ptr: *mut c_void, size: usize, n: usize, fp: *mut FILE) -> usize;
    pub fn fclose(fp: *mut FILE) -> c_int;
}
