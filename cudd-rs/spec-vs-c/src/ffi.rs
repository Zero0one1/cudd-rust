//! Hand-maintained `extern "C"` declarations for the public CUDD 3.0 API (`cudd.h`).
//!
//! The declarations were transcribed from `src_c/cudd/cudd.h` (one line per prototype,
//! same parameter names; C `int` -> `c_int`, `DdNode *` -> `*mut DdNode`, ...).
//! Omitted: functions taking `long double`, `FILE`-printing/dumping functions, hooks,
//! callbacks and reordering-control functions (not needed by the conformance checks).
//! The pointer-tagging macros of `cudd.h` (`Cudd_Not`, `Cudd_Regular`, ...) are
//! re-implemented at the bottom of this file.
#![allow(non_snake_case, clippy::missing_safety_doc, dead_code)]

use std::os::raw::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

/// Opaque `DdManager`.
#[repr(C)]
pub struct DdManager {
    _p: [u8; 0],
}
/// Opaque `DdNode`.
#[repr(C)]
pub struct DdNode {
    _p: [u8; 0],
}
/// Opaque `DdGen`.
#[repr(C)]
pub struct DdGen {
    _p: [u8; 0],
}
/// Opaque `DdTlcInfo`.
#[repr(C)]
pub struct DdTlcInfo {
    _p: [u8; 0],
}
/// Opaque `MtrNode`.
#[repr(C)]
pub struct MtrNode {
    _p: [u8; 0],
}
/// `DdApaDigit`.
pub type DdApaDigit = u32;
/// `DD_AOP`: ADD binary apply operator.
pub type DdAop = unsafe extern "C" fn(*mut DdManager, *mut *mut DdNode, *mut *mut DdNode) -> *mut DdNode;
/// `DD_MAOP`: ADD monadic apply operator.
pub type DdMaop = unsafe extern "C" fn(*mut DdManager, *mut DdNode) -> *mut DdNode;
/// `DD_PRFP`: priority function for `Cudd_PrioritySelect`.
pub type DdPrfp =
    unsafe extern "C" fn(*mut DdManager, c_int, *mut *mut DdNode, *mut *mut DdNode, *mut *mut DdNode) -> *mut DdNode;

/// `CUDD_UNIQUE_SLOTS`.
pub const CUDD_UNIQUE_SLOTS: c_uint = 256;
/// `CUDD_RESIDUE_DEFAULT`.
pub const CUDD_RESIDUE_DEFAULT: c_int = 0;
/// `CUDD_RESIDUE_MSB`.
pub const CUDD_RESIDUE_MSB: c_int = 1;
/// `CUDD_RESIDUE_TC`.
pub const CUDD_RESIDUE_TC: c_int = 2;
/// `CUDD_OUT_OF_MEM`.
pub const CUDD_OUT_OF_MEM: c_int = -1;

extern "C" {
    /// C library `free` (CUDD's `FREE` is `free` in the default build).
    pub fn free(p: *mut c_void);
    /// C library `fopen`.
    pub fn fopen(path: *const c_char, mode: *const c_char) -> *mut c_void;
    /// C library `fclose`.
    pub fn fclose(f: *mut c_void) -> c_int;
    pub fn Cudd_SetStdout(dd: *mut DdManager, fp: *mut c_void);
    pub fn Cudd_ReadStdout(dd: *mut DdManager) -> *mut c_void;
    pub fn Cudd_addNewVar(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_addNewVarAtLevel(dd: *mut DdManager, level: c_int) -> *mut DdNode;
    pub fn Cudd_bddNewVar(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_bddNewVarAtLevel(dd: *mut DdManager, level: c_int) -> *mut DdNode;
    pub fn Cudd_bddIsVar(dd: *mut DdManager, f: *mut DdNode) -> c_int;
    pub fn Cudd_addIthVar(dd: *mut DdManager, i: c_int) -> *mut DdNode;
    pub fn Cudd_bddIthVar(dd: *mut DdManager, i: c_int) -> *mut DdNode;
    pub fn Cudd_zddIthVar(dd: *mut DdManager, i: c_int) -> *mut DdNode;
    pub fn Cudd_zddVarsFromBddVars(dd: *mut DdManager, multiplicity: c_int) -> c_int;
    pub fn Cudd_ReadMaxIndex() -> c_uint;
    pub fn Cudd_addConst(dd: *mut DdManager, c: f64) -> *mut DdNode;
    pub fn Cudd_IsConstant(node: *mut DdNode) -> c_int;
    pub fn Cudd_IsNonConstant(f: *mut DdNode) -> c_int;
    pub fn Cudd_T(node: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_E(node: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_V(node: *mut DdNode) -> f64;
    pub fn Cudd_ReadStartTime(unique: *mut DdManager) -> c_ulong;
    pub fn Cudd_ReadElapsedTime(unique: *mut DdManager) -> c_ulong;
    pub fn Cudd_SetStartTime(unique: *mut DdManager, st: c_ulong);
    pub fn Cudd_ResetStartTime(unique: *mut DdManager);
    pub fn Cudd_ReadTimeLimit(unique: *mut DdManager) -> c_ulong;
    pub fn Cudd_SetTimeLimit(unique: *mut DdManager, tl: c_ulong) -> c_ulong;
    pub fn Cudd_UpdateTimeLimit(unique: *mut DdManager);
    pub fn Cudd_IncreaseTimeLimit(unique: *mut DdManager, increase: c_ulong);
    pub fn Cudd_UnsetTimeLimit(unique: *mut DdManager);
    pub fn Cudd_TimeLimited(unique: *mut DdManager) -> c_int;
    pub fn Cudd_AutodynDisable(unique: *mut DdManager);
    pub fn Cudd_AutodynDisableZdd(unique: *mut DdManager);
    pub fn Cudd_zddRealignmentEnabled(unique: *mut DdManager) -> c_int;
    pub fn Cudd_zddRealignEnable(unique: *mut DdManager);
    pub fn Cudd_zddRealignDisable(unique: *mut DdManager);
    pub fn Cudd_bddRealignmentEnabled(unique: *mut DdManager) -> c_int;
    pub fn Cudd_bddRealignEnable(unique: *mut DdManager);
    pub fn Cudd_bddRealignDisable(unique: *mut DdManager);
    pub fn Cudd_ReadOne(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_ReadZddOne(dd: *mut DdManager, i: c_int) -> *mut DdNode;
    pub fn Cudd_ReadZero(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_ReadLogicZero(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_ReadPlusInfinity(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_ReadMinusInfinity(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_ReadBackground(dd: *mut DdManager) -> *mut DdNode;
    pub fn Cudd_SetBackground(dd: *mut DdManager, bck: *mut DdNode);
    pub fn Cudd_ReadCacheSlots(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadCacheUsedSlots(dd: *mut DdManager) -> f64;
    pub fn Cudd_ReadCacheLookUps(dd: *mut DdManager) -> f64;
    pub fn Cudd_ReadCacheHits(dd: *mut DdManager) -> f64;
    pub fn Cudd_ReadRecursiveCalls(dd: *mut DdManager) -> f64;
    pub fn Cudd_ReadMinHit(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_SetMinHit(dd: *mut DdManager, hr: c_uint);
    pub fn Cudd_ReadLooseUpTo(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_SetLooseUpTo(dd: *mut DdManager, lut: c_uint);
    pub fn Cudd_ReadMaxCache(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadMaxCacheHard(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_SetMaxCacheHard(dd: *mut DdManager, mc: c_uint);
    pub fn Cudd_ReadSize(dd: *mut DdManager) -> c_int;
    pub fn Cudd_ReadZddSize(dd: *mut DdManager) -> c_int;
    pub fn Cudd_ReadSlots(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadUsedSlots(dd: *mut DdManager) -> f64;
    pub fn Cudd_ExpectedUsedSlots(dd: *mut DdManager) -> f64;
    pub fn Cudd_ReadKeys(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadDead(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadMinDead(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadReorderings(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadMaxReorderings(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_SetMaxReorderings(dd: *mut DdManager, mr: c_uint);
    pub fn Cudd_ReadReorderingTime(dd: *mut DdManager) -> c_long;
    pub fn Cudd_ReadGarbageCollections(dd: *mut DdManager) -> c_int;
    pub fn Cudd_ReadGarbageCollectionTime(dd: *mut DdManager) -> c_long;
    pub fn Cudd_ReadNodesFreed(dd: *mut DdManager) -> f64;
    pub fn Cudd_ReadNodesDropped(dd: *mut DdManager) -> f64;
    pub fn Cudd_ReadUniqueLookUps(dd: *mut DdManager) -> f64;
    pub fn Cudd_ReadUniqueLinks(dd: *mut DdManager) -> f64;
    pub fn Cudd_ReadSiftMaxVar(dd: *mut DdManager) -> c_int;
    pub fn Cudd_SetSiftMaxVar(dd: *mut DdManager, smv: c_int);
    pub fn Cudd_ReadSiftMaxSwap(dd: *mut DdManager) -> c_int;
    pub fn Cudd_SetSiftMaxSwap(dd: *mut DdManager, sms: c_int);
    pub fn Cudd_ReadMaxGrowth(dd: *mut DdManager) -> f64;
    pub fn Cudd_SetMaxGrowth(dd: *mut DdManager, mg: f64);
    pub fn Cudd_ReadMaxGrowthAlternate(dd: *mut DdManager) -> f64;
    pub fn Cudd_SetMaxGrowthAlternate(dd: *mut DdManager, mg: f64);
    pub fn Cudd_ReadReorderingCycle(dd: *mut DdManager) -> c_int;
    pub fn Cudd_SetReorderingCycle(dd: *mut DdManager, cycle: c_int);
    pub fn Cudd_NodeReadIndex(node: *mut DdNode) -> c_uint;
    pub fn Cudd_ReadPerm(dd: *mut DdManager, i: c_int) -> c_int;
    pub fn Cudd_ReadPermZdd(dd: *mut DdManager, i: c_int) -> c_int;
    pub fn Cudd_ReadInvPerm(dd: *mut DdManager, i: c_int) -> c_int;
    pub fn Cudd_ReadInvPermZdd(dd: *mut DdManager, i: c_int) -> c_int;
    pub fn Cudd_ReadVars(dd: *mut DdManager, i: c_int) -> *mut DdNode;
    pub fn Cudd_ReadEpsilon(dd: *mut DdManager) -> f64;
    pub fn Cudd_SetEpsilon(dd: *mut DdManager, ep: f64);
    pub fn Cudd_ReadGroupcheck(dd: *mut DdManager) -> c_int;
    pub fn Cudd_SetGroupcheck(dd: *mut DdManager, gc: c_int);
    pub fn Cudd_GarbageCollectionEnabled(dd: *mut DdManager) -> c_int;
    pub fn Cudd_EnableGarbageCollection(dd: *mut DdManager);
    pub fn Cudd_DisableGarbageCollection(dd: *mut DdManager);
    pub fn Cudd_DeadAreCounted(dd: *mut DdManager) -> c_int;
    pub fn Cudd_TurnOnCountDead(dd: *mut DdManager);
    pub fn Cudd_TurnOffCountDead(dd: *mut DdManager);
    pub fn Cudd_ReadRecomb(dd: *mut DdManager) -> c_int;
    pub fn Cudd_SetRecomb(dd: *mut DdManager, recomb: c_int);
    pub fn Cudd_ReadSymmviolation(dd: *mut DdManager) -> c_int;
    pub fn Cudd_SetSymmviolation(dd: *mut DdManager, symmviolation: c_int);
    pub fn Cudd_ReadArcviolation(dd: *mut DdManager) -> c_int;
    pub fn Cudd_SetArcviolation(dd: *mut DdManager, arcviolation: c_int);
    pub fn Cudd_ReadPopulationSize(dd: *mut DdManager) -> c_int;
    pub fn Cudd_SetPopulationSize(dd: *mut DdManager, populationSize: c_int);
    pub fn Cudd_ReadNumberXovers(dd: *mut DdManager) -> c_int;
    pub fn Cudd_SetNumberXovers(dd: *mut DdManager, numberXovers: c_int);
    pub fn Cudd_ReadOrderRandomization(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_SetOrderRandomization(dd: *mut DdManager, factor: c_uint);
    pub fn Cudd_ReadMemoryInUse(dd: *mut DdManager) -> usize;
    pub fn Cudd_ReadPeakNodeCount(dd: *mut DdManager) -> c_long;
    pub fn Cudd_ReadPeakLiveNodeCount(dd: *mut DdManager) -> c_int;
    pub fn Cudd_ReadNodeCount(dd: *mut DdManager) -> c_long;
    pub fn Cudd_zddReadNodeCount(dd: *mut DdManager) -> c_long;
    pub fn Cudd_EnableOrderingMonitoring(dd: *mut DdManager) -> c_int;
    pub fn Cudd_DisableOrderingMonitoring(dd: *mut DdManager) -> c_int;
    pub fn Cudd_OrderingMonitoring(dd: *mut DdManager) -> c_int;
    pub fn Cudd_ReadErrorCode(dd: *mut DdManager) -> c_int;
    pub fn Cudd_ClearErrorCode(dd: *mut DdManager);
    pub fn Cudd_ReadNextReordering(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_ReadSwapSteps(dd: *mut DdManager) -> f64;
    pub fn Cudd_ReadMaxLive(dd: *mut DdManager) -> c_uint;
    pub fn Cudd_SetMaxLive(dd: *mut DdManager, maxLive: c_uint);
    pub fn Cudd_ReadMaxMemory(dd: *mut DdManager) -> usize;
    pub fn Cudd_SetMaxMemory(dd: *mut DdManager, maxMemory: usize) -> usize;
    pub fn Cudd_bddBindVar(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_bddUnbindVar(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_bddVarIsBound(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_addExistAbstract(manager: *mut DdManager, f: *mut DdNode, cube: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addUnivAbstract(manager: *mut DdManager, f: *mut DdNode, cube: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addOrAbstract(manager: *mut DdManager, f: *mut DdNode, cube: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addApply(dd: *mut DdManager, op: DdAop, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addPlus(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addTimes(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addThreshold(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addSetNZ(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addDivide(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addMinus(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addMinimum(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addMaximum(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addOneZeroMaximum(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addDiff(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addAgreement(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addOr(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addNand(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addNor(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addXor(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addXnor(dd: *mut DdManager, f: *mut *mut DdNode, g: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addMonadicApply(dd: *mut DdManager, op: DdMaop, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addLog(dd: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addFindMax(dd: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addFindMin(dd: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addIthBit(dd: *mut DdManager, f: *mut DdNode, bit: c_int) -> *mut DdNode;
    pub fn Cudd_addScalarInverse(dd: *mut DdManager, f: *mut DdNode, epsilon: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addIte(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, h: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addIteConstant(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, h: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addEvalConst(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addLeq(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> c_int;
    pub fn Cudd_addCmpl(dd: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addNegate(dd: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addRoundOff(dd: *mut DdManager, f: *mut DdNode, N: c_int) -> *mut DdNode;
    pub fn Cudd_addWalsh(dd: *mut DdManager, x: *mut *mut DdNode, y: *mut *mut DdNode, n: c_int) -> *mut DdNode;
    pub fn Cudd_addResidue(dd: *mut DdManager, n: c_int, m: c_int, options: c_int, top: c_int) -> *mut DdNode;
    pub fn Cudd_bddAndAbstract(manager: *mut DdManager, f: *mut DdNode, g: *mut DdNode, cube: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddAndAbstractLimit(manager: *mut DdManager, f: *mut DdNode, g: *mut DdNode, cube: *mut DdNode, limit: c_uint) -> *mut DdNode;
    pub fn Cudd_ApaNumberOfDigits(binaryDigits: c_int) -> c_int;
    pub fn Cudd_NewApaNumber(digits: c_int) -> *mut DdApaDigit;
    pub fn Cudd_FreeApaNumber(number: *mut DdApaDigit);
    pub fn Cudd_ApaCopy(digits: c_int, source: *const DdApaDigit, dest: *mut DdApaDigit);
    pub fn Cudd_ApaAdd(digits: c_int, a: *const DdApaDigit, b: *const DdApaDigit, sum: *mut DdApaDigit) -> DdApaDigit;
    pub fn Cudd_ApaSubtract(digits: c_int, a: *const DdApaDigit, b: *const DdApaDigit, diff: *mut DdApaDigit) -> DdApaDigit;
    pub fn Cudd_ApaShortDivision(digits: c_int, dividend: *const DdApaDigit, divisor: DdApaDigit, quotient: *mut DdApaDigit) -> DdApaDigit;
    pub fn Cudd_ApaIntDivision(digits: c_int, dividend: *const DdApaDigit, divisor: c_uint, quotient: *mut DdApaDigit) -> c_uint;
    pub fn Cudd_ApaShiftRight(digits: c_int, in_: DdApaDigit, a: *const DdApaDigit, b: *mut DdApaDigit);
    pub fn Cudd_ApaSetToLiteral(digits: c_int, number: *mut DdApaDigit, literal: DdApaDigit);
    pub fn Cudd_ApaPowerOfTwo(digits: c_int, number: *mut DdApaDigit, power: c_int);
    pub fn Cudd_ApaCompare(digitsFirst: c_int, first: *const DdApaDigit, digitsSecond: c_int, second: *const DdApaDigit) -> c_int;
    pub fn Cudd_ApaCompareRatios(digitsFirst: c_int, firstNum: *const DdApaDigit, firstDen: c_uint, digitsSecond: c_int, secondNum: *const DdApaDigit, secondDen: c_uint) -> c_int;
    pub fn Cudd_ApaStringDecimal(digits: c_int, number: *const DdApaDigit) -> *mut c_char;
    pub fn Cudd_ApaCountMinterm(manager: *const DdManager, node: *mut DdNode, nvars: c_int, digits: *mut c_int) -> *mut DdApaDigit;
    pub fn Cudd_UnderApprox(dd: *mut DdManager, f: *mut DdNode, numVars: c_int, threshold: c_int, safe: c_int, quality: f64) -> *mut DdNode;
    pub fn Cudd_OverApprox(dd: *mut DdManager, f: *mut DdNode, numVars: c_int, threshold: c_int, safe: c_int, quality: f64) -> *mut DdNode;
    pub fn Cudd_RemapUnderApprox(dd: *mut DdManager, f: *mut DdNode, numVars: c_int, threshold: c_int, quality: f64) -> *mut DdNode;
    pub fn Cudd_RemapOverApprox(dd: *mut DdManager, f: *mut DdNode, numVars: c_int, threshold: c_int, quality: f64) -> *mut DdNode;
    pub fn Cudd_BiasedUnderApprox(dd: *mut DdManager, f: *mut DdNode, b: *mut DdNode, numVars: c_int, threshold: c_int, quality1: f64, quality0: f64) -> *mut DdNode;
    pub fn Cudd_BiasedOverApprox(dd: *mut DdManager, f: *mut DdNode, b: *mut DdNode, numVars: c_int, threshold: c_int, quality1: f64, quality0: f64) -> *mut DdNode;
    pub fn Cudd_bddExistAbstract(manager: *mut DdManager, f: *mut DdNode, cube: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddExistAbstractLimit(manager: *mut DdManager, f: *mut DdNode, cube: *mut DdNode, limit: c_uint) -> *mut DdNode;
    pub fn Cudd_bddXorExistAbstract(manager: *mut DdManager, f: *mut DdNode, g: *mut DdNode, cube: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddUnivAbstract(manager: *mut DdManager, f: *mut DdNode, cube: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddBooleanDiff(manager: *mut DdManager, f: *mut DdNode, x: c_int) -> *mut DdNode;
    pub fn Cudd_bddVarIsDependent(dd: *mut DdManager, f: *mut DdNode, var: *mut DdNode) -> c_int;
    pub fn Cudd_bddCorrelation(manager: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> f64;
    pub fn Cudd_bddCorrelationWeights(manager: *mut DdManager, f: *mut DdNode, g: *mut DdNode, prob: *mut f64) -> f64;
    pub fn Cudd_bddIte(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, h: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddIteLimit(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, h: *mut DdNode, limit: c_uint) -> *mut DdNode;
    pub fn Cudd_bddIteConstant(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, h: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddIntersect(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddAnd(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddAndLimit(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, limit: c_uint) -> *mut DdNode;
    pub fn Cudd_bddOr(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddOrLimit(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, limit: c_uint) -> *mut DdNode;
    pub fn Cudd_bddNand(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddNor(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddXor(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddXnor(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddXnorLimit(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, limit: c_uint) -> *mut DdNode;
    pub fn Cudd_bddLeq(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> c_int;
    pub fn Cudd_addBddThreshold(dd: *mut DdManager, f: *mut DdNode, value: f64) -> *mut DdNode;
    pub fn Cudd_addBddStrictThreshold(dd: *mut DdManager, f: *mut DdNode, value: f64) -> *mut DdNode;
    pub fn Cudd_addBddInterval(dd: *mut DdManager, f: *mut DdNode, lower: f64, upper: f64) -> *mut DdNode;
    pub fn Cudd_addBddIthBit(dd: *mut DdManager, f: *mut DdNode, bit: c_int) -> *mut DdNode;
    pub fn Cudd_BddToAdd(dd: *mut DdManager, B: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addBddPattern(dd: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddTransfer(ddSource: *mut DdManager, ddDestination: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_DebugCheck(table: *mut DdManager) -> c_int;
    pub fn Cudd_CheckKeys(table: *mut DdManager) -> c_int;
    pub fn Cudd_bddClippingAnd(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, maxDepth: c_int, direction: c_int) -> *mut DdNode;
    pub fn Cudd_bddClippingAndAbstract(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, cube: *mut DdNode, maxDepth: c_int, direction: c_int) -> *mut DdNode;
    pub fn Cudd_Cofactor(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_CheckCube(dd: *mut DdManager, g: *mut DdNode) -> c_int;
    pub fn Cudd_VarsAreSymmetric(dd: *mut DdManager, f: *mut DdNode, index1: c_int, index2: c_int) -> c_int;
    pub fn Cudd_bddCompose(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, v: c_int) -> *mut DdNode;
    pub fn Cudd_addCompose(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, v: c_int) -> *mut DdNode;
    pub fn Cudd_addPermute(manager: *mut DdManager, node: *mut DdNode, permut: *mut c_int) -> *mut DdNode;
    pub fn Cudd_addSwapVariables(dd: *mut DdManager, f: *mut DdNode, x: *mut *mut DdNode, y: *mut *mut DdNode, n: c_int) -> *mut DdNode;
    pub fn Cudd_bddPermute(manager: *mut DdManager, node: *mut DdNode, permut: *mut c_int) -> *mut DdNode;
    pub fn Cudd_bddVarMap(manager: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_SetVarMap(manager: *mut DdManager, x: *mut *mut DdNode, y: *mut *mut DdNode, n: c_int) -> c_int;
    pub fn Cudd_bddSwapVariables(dd: *mut DdManager, f: *mut DdNode, x: *mut *mut DdNode, y: *mut *mut DdNode, n: c_int) -> *mut DdNode;
    pub fn Cudd_bddAdjPermuteX(dd: *mut DdManager, B: *mut DdNode, x: *mut *mut DdNode, n: c_int) -> *mut DdNode;
    pub fn Cudd_addVectorCompose(dd: *mut DdManager, f: *mut DdNode, vector: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addGeneralVectorCompose(dd: *mut DdManager, f: *mut DdNode, vectorOn: *mut *mut DdNode, vectorOff: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addNonSimCompose(dd: *mut DdManager, f: *mut DdNode, vector: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddVectorCompose(dd: *mut DdManager, f: *mut DdNode, vector: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddApproxConjDecomp(dd: *mut DdManager, f: *mut DdNode, conjuncts: *mut *mut *mut DdNode) -> c_int;
    pub fn Cudd_bddApproxDisjDecomp(dd: *mut DdManager, f: *mut DdNode, disjuncts: *mut *mut *mut DdNode) -> c_int;
    pub fn Cudd_bddIterConjDecomp(dd: *mut DdManager, f: *mut DdNode, conjuncts: *mut *mut *mut DdNode) -> c_int;
    pub fn Cudd_bddIterDisjDecomp(dd: *mut DdManager, f: *mut DdNode, disjuncts: *mut *mut *mut DdNode) -> c_int;
    pub fn Cudd_bddGenConjDecomp(dd: *mut DdManager, f: *mut DdNode, conjuncts: *mut *mut *mut DdNode) -> c_int;
    pub fn Cudd_bddGenDisjDecomp(dd: *mut DdManager, f: *mut DdNode, disjuncts: *mut *mut *mut DdNode) -> c_int;
    pub fn Cudd_bddVarConjDecomp(dd: *mut DdManager, f: *mut DdNode, conjuncts: *mut *mut *mut DdNode) -> c_int;
    pub fn Cudd_bddVarDisjDecomp(dd: *mut DdManager, f: *mut DdNode, disjuncts: *mut *mut *mut DdNode) -> c_int;
    pub fn Cudd_FindEssential(dd: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddIsVarEssential(manager: *mut DdManager, f: *mut DdNode, id: c_int, phase: c_int) -> c_int;
    pub fn Cudd_FindTwoLiteralClauses(dd: *mut DdManager, f: *mut DdNode) -> *mut DdTlcInfo;
    pub fn Cudd_ReadIthClause(tlc: *mut DdTlcInfo, i: c_int, var1: *mut c_uint, var2: *mut c_uint, phase1: *mut c_int, phase2: *mut c_int) -> c_int;
    pub fn Cudd_tlcInfoFree(t: *mut DdTlcInfo);
    pub fn Cudd_bddConstrain(dd: *mut DdManager, f: *mut DdNode, c: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddRestrict(dd: *mut DdManager, f: *mut DdNode, c: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddNPAnd(dd: *mut DdManager, f: *mut DdNode, c: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addConstrain(dd: *mut DdManager, f: *mut DdNode, c: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddConstrainDecomp(dd: *mut DdManager, f: *mut DdNode) -> *mut *mut DdNode;
    pub fn Cudd_addRestrict(dd: *mut DdManager, f: *mut DdNode, c: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddCharToVect(dd: *mut DdManager, f: *mut DdNode) -> *mut *mut DdNode;
    pub fn Cudd_bddLICompaction(dd: *mut DdManager, f: *mut DdNode, c: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddSqueeze(dd: *mut DdManager, l: *mut DdNode, u: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddInterpolate(dd: *mut DdManager, l: *mut DdNode, u: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddMinimize(dd: *mut DdManager, f: *mut DdNode, c: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_SubsetCompress(dd: *mut DdManager, f: *mut DdNode, nvars: c_int, threshold: c_int) -> *mut DdNode;
    pub fn Cudd_SupersetCompress(dd: *mut DdManager, f: *mut DdNode, nvars: c_int, threshold: c_int) -> *mut DdNode;
    pub fn Cudd_Init(numVars: c_uint, numVarsZ: c_uint, numSlots: c_uint, cacheSize: c_uint, maxMemory: usize) -> *mut DdManager;
    pub fn Cudd_Quit(unique: *mut DdManager);
    pub fn Cudd_ReadLinear(table: *mut DdManager, x: c_int, y: c_int) -> c_int;
    pub fn Cudd_bddLiteralSetIntersection(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addMatrixMultiply(dd: *mut DdManager, A: *mut DdNode, B: *mut DdNode, z: *mut *mut DdNode, nz: c_int) -> *mut DdNode;
    pub fn Cudd_addTimesPlus(dd: *mut DdManager, A: *mut DdNode, B: *mut DdNode, z: *mut *mut DdNode, nz: c_int) -> *mut DdNode;
    pub fn Cudd_addTriangle(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, z: *mut *mut DdNode, nz: c_int) -> *mut DdNode;
    pub fn Cudd_addOuterSum(dd: *mut DdManager, M: *mut DdNode, r: *mut DdNode, c: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_Xgty(dd: *mut DdManager, N: c_int, z: *mut *mut DdNode, x: *mut *mut DdNode, y: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_Xeqy(dd: *mut DdManager, N: c_int, x: *mut *mut DdNode, y: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addXeqy(dd: *mut DdManager, N: c_int, x: *mut *mut DdNode, y: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_Dxygtdxz(dd: *mut DdManager, N: c_int, x: *mut *mut DdNode, y: *mut *mut DdNode, z: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_Dxygtdyz(dd: *mut DdManager, N: c_int, x: *mut *mut DdNode, y: *mut *mut DdNode, z: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_Inequality(dd: *mut DdManager, N: c_int, c: c_int, x: *mut *mut DdNode, y: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_Disequality(dd: *mut DdManager, N: c_int, c: c_int, x: *mut *mut DdNode, y: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddInterval(dd: *mut DdManager, N: c_int, x: *mut *mut DdNode, lowerB: c_uint, upperB: c_uint) -> *mut DdNode;
    pub fn Cudd_CProjection(dd: *mut DdManager, R: *mut DdNode, Y: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_addHamming(dd: *mut DdManager, xVars: *mut *mut DdNode, yVars: *mut *mut DdNode, nVars: c_int) -> *mut DdNode;
    pub fn Cudd_MinHammingDist(dd: *mut DdManager, f: *mut DdNode, minterm: *mut c_int, upperBound: c_int) -> c_int;
    pub fn Cudd_bddClosestCube(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, distance: *mut c_int) -> *mut DdNode;
    pub fn Cudd_Ref(n: *mut DdNode);
    pub fn Cudd_RecursiveDeref(table: *mut DdManager, n: *mut DdNode);
    pub fn Cudd_IterDerefBdd(table: *mut DdManager, n: *mut DdNode);
    pub fn Cudd_DelayedDerefBdd(table: *mut DdManager, n: *mut DdNode);
    pub fn Cudd_RecursiveDerefZdd(table: *mut DdManager, n: *mut DdNode);
    pub fn Cudd_Deref(node: *mut DdNode);
    pub fn Cudd_CheckZeroRef(manager: *mut DdManager) -> c_int;
    pub fn Cudd_Eval(dd: *mut DdManager, f: *mut DdNode, inputs: *mut c_int) -> *mut DdNode;
    pub fn Cudd_ShortestPath(manager: *mut DdManager, f: *mut DdNode, weight: *mut c_int, support: *mut c_int, length: *mut c_int) -> *mut DdNode;
    pub fn Cudd_LargestCube(manager: *mut DdManager, f: *mut DdNode, length: *mut c_int) -> *mut DdNode;
    pub fn Cudd_ShortestLength(manager: *mut DdManager, f: *mut DdNode, weight: *mut c_int) -> c_int;
    pub fn Cudd_Decreasing(dd: *mut DdManager, f: *mut DdNode, i: c_int) -> *mut DdNode;
    pub fn Cudd_Increasing(dd: *mut DdManager, f: *mut DdNode, i: c_int) -> *mut DdNode;
    pub fn Cudd_EquivDC(dd: *mut DdManager, F: *mut DdNode, G: *mut DdNode, D: *mut DdNode) -> c_int;
    pub fn Cudd_bddLeqUnless(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, D: *mut DdNode) -> c_int;
    pub fn Cudd_EqualSupNorm(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, tolerance: f64, pr: c_int) -> c_int;
    pub fn Cudd_bddMakePrime(dd: *mut DdManager, cube: *mut DdNode, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddMaximallyExpand(dd: *mut DdManager, lb: *mut DdNode, ub: *mut DdNode, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddLargestPrimeUnate(dd: *mut DdManager, f: *mut DdNode, phaseBdd: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_CofMinterm(dd: *mut DdManager, node: *mut DdNode) -> *mut f64;
    pub fn Cudd_SolveEqn(bdd: *mut DdManager, F: *mut DdNode, Y: *mut DdNode, G: *mut *mut DdNode, yIndex: *mut *mut c_int, n: c_int) -> *mut DdNode;
    pub fn Cudd_VerifySol(bdd: *mut DdManager, F: *mut DdNode, G: *mut *mut DdNode, yIndex: *mut c_int, n: c_int) -> *mut DdNode;
    pub fn Cudd_SplitSet(manager: *mut DdManager, S: *mut DdNode, xVars: *mut *mut DdNode, n: c_int, m: f64) -> *mut DdNode;
    pub fn Cudd_SubsetHeavyBranch(dd: *mut DdManager, f: *mut DdNode, numVars: c_int, threshold: c_int) -> *mut DdNode;
    pub fn Cudd_SupersetHeavyBranch(dd: *mut DdManager, f: *mut DdNode, numVars: c_int, threshold: c_int) -> *mut DdNode;
    pub fn Cudd_SubsetShortPaths(dd: *mut DdManager, f: *mut DdNode, numVars: c_int, threshold: c_int, hardlimit: c_int) -> *mut DdNode;
    pub fn Cudd_SupersetShortPaths(dd: *mut DdManager, f: *mut DdNode, numVars: c_int, threshold: c_int, hardlimit: c_int) -> *mut DdNode;
    pub fn Cudd_SymmProfile(table: *mut DdManager, lower: c_int, upper: c_int);
    pub fn Cudd_Prime(p: c_uint) -> c_uint;
    pub fn Cudd_Reserve(manager: *mut DdManager, amount: c_int) -> c_int;
    pub fn Cudd_DagSize(node: *mut DdNode) -> c_int;
    pub fn Cudd_EstimateCofactor(dd: *mut DdManager, node: *mut DdNode, i: c_int, phase: c_int) -> c_int;
    pub fn Cudd_EstimateCofactorSimple(node: *mut DdNode, i: c_int) -> c_int;
    pub fn Cudd_SharingSize(nodeArray: *mut *mut DdNode, n: c_int) -> c_int;
    pub fn Cudd_CountMinterm(manager: *mut DdManager, node: *mut DdNode, nvars: c_int) -> f64;
    pub fn Cudd_EpdCountMinterm(manager: *const DdManager, node: *mut DdNode, nvars: c_int, epd: *mut c_void) -> c_int;
    pub fn Cudd_CountPath(node: *mut DdNode) -> f64;
    pub fn Cudd_CountPathsToNonZero(node: *mut DdNode) -> f64;
    pub fn Cudd_SupportIndices(dd: *mut DdManager, f: *mut DdNode, indices: *mut *mut c_int) -> c_int;
    pub fn Cudd_Support(dd: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_SupportIndex(dd: *mut DdManager, f: *mut DdNode) -> *mut c_int;
    pub fn Cudd_SupportSize(dd: *mut DdManager, f: *mut DdNode) -> c_int;
    pub fn Cudd_VectorSupportIndices(dd: *mut DdManager, F: *mut *mut DdNode, n: c_int, indices: *mut *mut c_int) -> c_int;
    pub fn Cudd_VectorSupport(dd: *mut DdManager, F: *mut *mut DdNode, n: c_int) -> *mut DdNode;
    pub fn Cudd_VectorSupportIndex(dd: *mut DdManager, F: *mut *mut DdNode, n: c_int) -> *mut c_int;
    pub fn Cudd_VectorSupportSize(dd: *mut DdManager, F: *mut *mut DdNode, n: c_int) -> c_int;
    pub fn Cudd_ClassifySupport(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, common: *mut *mut DdNode, onlyF: *mut *mut DdNode, onlyG: *mut *mut DdNode) -> c_int;
    pub fn Cudd_CountLeaves(node: *mut DdNode) -> c_int;
    pub fn Cudd_bddPickOneCube(ddm: *mut DdManager, node: *mut DdNode, string: *mut c_char) -> c_int;
    pub fn Cudd_bddPickOneMinterm(dd: *mut DdManager, f: *mut DdNode, vars: *mut *mut DdNode, n: c_int) -> *mut DdNode;
    pub fn Cudd_bddPickArbitraryMinterms(dd: *mut DdManager, f: *mut DdNode, vars: *mut *mut DdNode, n: c_int, k: c_int) -> *mut *mut DdNode;
    pub fn Cudd_SubsetWithMaskVars(dd: *mut DdManager, f: *mut DdNode, vars: *mut *mut DdNode, nvars: c_int, maskVars: *mut *mut DdNode, mvars: c_int) -> *mut DdNode;
    pub fn Cudd_FirstCube(dd: *mut DdManager, f: *mut DdNode, cube: *mut *mut c_int, value: *mut f64) -> *mut DdGen;
    pub fn Cudd_NextCube(gen: *mut DdGen, cube: *mut *mut c_int, value: *mut f64) -> c_int;
    pub fn Cudd_FirstPrime(dd: *mut DdManager, l: *mut DdNode, u: *mut DdNode, cube: *mut *mut c_int) -> *mut DdGen;
    pub fn Cudd_NextPrime(gen: *mut DdGen, cube: *mut *mut c_int) -> c_int;
    pub fn Cudd_bddComputeCube(dd: *mut DdManager, vars: *mut *mut DdNode, phase: *mut c_int, n: c_int) -> *mut DdNode;
    pub fn Cudd_addComputeCube(dd: *mut DdManager, vars: *mut *mut DdNode, phase: *mut c_int, n: c_int) -> *mut DdNode;
    pub fn Cudd_CubeArrayToBdd(dd: *mut DdManager, array: *mut c_int) -> *mut DdNode;
    pub fn Cudd_BddToCubeArray(dd: *mut DdManager, cube: *mut DdNode, array: *mut c_int) -> c_int;
    pub fn Cudd_FirstNode(dd: *mut DdManager, f: *mut DdNode, node: *mut *mut DdNode) -> *mut DdGen;
    pub fn Cudd_NextNode(gen: *mut DdGen, node: *mut *mut DdNode) -> c_int;
    pub fn Cudd_GenFree(gen: *mut DdGen) -> c_int;
    pub fn Cudd_IsGenEmpty(gen: *mut DdGen) -> c_int;
    pub fn Cudd_IndicesToCube(dd: *mut DdManager, array: *mut c_int, n: c_int) -> *mut DdNode;
    pub fn Cudd_AverageDistance(dd: *mut DdManager) -> f64;
    pub fn Cudd_Random(dd: *mut DdManager) -> i32;
    pub fn Cudd_Srandom(dd: *mut DdManager, seed: i32);
    pub fn Cudd_Density(dd: *mut DdManager, f: *mut DdNode, nvars: c_int) -> f64;
    pub fn Cudd_zddCount(zdd: *mut DdManager, P: *mut DdNode) -> c_int;
    pub fn Cudd_zddCountDouble(zdd: *mut DdManager, P: *mut DdNode) -> f64;
    pub fn Cudd_zddProduct(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddUnateProduct(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddWeakDiv(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddDivide(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddWeakDivF(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddDivideF(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddComplement(dd: *mut DdManager, node: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddIsop(dd: *mut DdManager, L: *mut DdNode, U: *mut DdNode, zdd_I: *mut *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddIsop(dd: *mut DdManager, L: *mut DdNode, U: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_MakeBddFromZddCover(dd: *mut DdManager, node: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddDagSize(p_node: *mut DdNode) -> c_int;
    pub fn Cudd_zddCountMinterm(zdd: *mut DdManager, node: *mut DdNode, path: c_int) -> f64;
    pub fn Cudd_zddPortFromBdd(dd: *mut DdManager, B: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddPortToBdd(dd: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddIte(dd: *mut DdManager, f: *mut DdNode, g: *mut DdNode, h: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddUnion(dd: *mut DdManager, P: *mut DdNode, Q: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddIntersect(dd: *mut DdManager, P: *mut DdNode, Q: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddDiff(dd: *mut DdManager, P: *mut DdNode, Q: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddDiffConst(zdd: *mut DdManager, P: *mut DdNode, Q: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_zddSubset1(dd: *mut DdManager, P: *mut DdNode, var: c_int) -> *mut DdNode;
    pub fn Cudd_zddSubset0(dd: *mut DdManager, P: *mut DdNode, var: c_int) -> *mut DdNode;
    pub fn Cudd_zddChange(dd: *mut DdManager, P: *mut DdNode, var: c_int) -> *mut DdNode;
    pub fn Cudd_zddSymmProfile(table: *mut DdManager, lower: c_int, upper: c_int);
    pub fn Cudd_zddFirstPath(zdd: *mut DdManager, f: *mut DdNode, path: *mut *mut c_int) -> *mut DdGen;
    pub fn Cudd_zddNextPath(gen: *mut DdGen, path: *mut *mut c_int) -> c_int;
    pub fn Cudd_zddSupport(dd: *mut DdManager, f: *mut DdNode) -> *mut DdNode;
    pub fn Cudd_bddSetPiVar(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_bddSetPsVar(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_bddSetNsVar(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_bddIsPiVar(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_bddIsPsVar(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_bddIsNsVar(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_bddSetPairIndex(dd: *mut DdManager, index: c_int, pairIndex: c_int) -> c_int;
    pub fn Cudd_bddSetVarToBeGrouped(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_bddSetVarHardGroup(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_bddResetVarToBeGrouped(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_bddIsVarToBeGrouped(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_bddSetVarToBeUngrouped(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_bddIsVarToBeUngrouped(dd: *mut DdManager, index: c_int) -> c_int;
    pub fn Cudd_bddIsVarHardGroup(dd: *mut DdManager, index: c_int) -> c_int;
}

/// `Cudd_Not`.
pub fn Cudd_Not(p: *mut DdNode) -> *mut DdNode {
    (p as usize ^ 1) as *mut DdNode
}
/// `Cudd_NotCond`.
pub fn Cudd_NotCond(p: *mut DdNode, c: bool) -> *mut DdNode {
    (p as usize ^ c as usize) as *mut DdNode
}
/// `Cudd_Regular`.
pub fn Cudd_Regular(p: *mut DdNode) -> *mut DdNode {
    (p as usize & !1) as *mut DdNode
}
/// `Cudd_Complement`.
pub fn Cudd_Complement(p: *mut DdNode) -> *mut DdNode {
    (p as usize | 1) as *mut DdNode
}
/// `Cudd_IsComplement`.
pub fn Cudd_IsComplement(p: *mut DdNode) -> bool {
    p as usize & 1 == 1
}
