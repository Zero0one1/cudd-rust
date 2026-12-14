//! Cache-key encoding of the computed table (`cudd/src/cudd/cache.rs`,
//! `cudd_int.rs`): injectivity of the keys and in-range slots.
//!
//! Keys are the triples `(f, g, h)` stored in a `DdCache` entry:
//! * 3-operand ops (`cuddCacheInsert`/`Lookup`, tag `op`):
//!   `(ptr f | op & 0xe, ptr g | op >> 4, ptr h)`;
//! * 2-operand ops (`cuddCacheInsert2`/`Lookup2`): `(ptr f, ptr g, op.h())`;
//! * 1-operand ops (`cuddCacheInsert1`/`Lookup1`): `(ptr f, ptr f, op.h())`.
//! The key statements below are restated from cache.rs; `check_sync.py`
//! checks each restated statement occurs verbatim in the port.
use vstd::prelude::*;
use crate::handles::*;
use crate::hashes::*;

verus! {

pub(crate) const DD_ADD_ITE_TAG: u64 = 0x02;
pub(crate) const DD_BDD_AND_ABSTRACT_TAG: u64 = 0x06;
pub(crate) const DD_BDD_XOR_EXIST_ABSTRACT_TAG: u64 = 0x0a;
pub(crate) const DD_BDD_ITE_TAG: u64 = 0x0e;
pub(crate) const DD_ADD_BDD_DO_INTERVAL_TAG: u64 = 0x22;
pub(crate) const DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG: u64 = 0x26;
pub(crate) const DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG: u64 = 0x2a;
pub(crate) const DD_BDD_COMPOSE_RECUR_TAG: u64 = 0x2e;
pub(crate) const DD_ADD_COMPOSE_RECUR_TAG: u64 = 0x42;
pub(crate) const DD_ADD_NON_SIM_COMPOSE_TAG: u64 = 0x46;
pub(crate) const DD_EQUIV_DC_TAG: u64 = 0x4a;
pub(crate) const DD_ZDD_ITE_TAG: u64 = 0x4e;
pub(crate) const DD_ADD_ITE_CONSTANT_TAG: u64 = 0x62;
pub(crate) const DD_ADD_EVAL_CONST_TAG: u64 = 0x66;
pub(crate) const DD_BDD_ITE_CONSTANT_TAG: u64 = 0x6a;
pub(crate) const DD_ADD_OUT_SUM_TAG: u64 = 0x6e;
pub(crate) const DD_BDD_LEQ_UNLESS_TAG: u64 = 0x82;
pub(crate) const DD_ADD_TRIANGLE_TAG: u64 = 0x86;
pub(crate) const DD_BDD_MAX_EXP_TAG: u64 = 0x8a;
pub(crate) const DD_VARS_SYMM_BEFORE_TAG: u64 = 0x8e;
pub(crate) const DD_VARS_SYMM_BETWEEN_TAG: u64 = 0xa2;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum CacheOp {
    /// `Cudd_bddAnd` (used by `cuddBddAndRecur`).
    BddAnd = 1,
    /// `Cudd_bddXor` (used by `cuddBddXorRecur`).
    BddXor,
    /// `Cudd_bddIntersect` (used by `cuddBddIntersectRecur`).
    BddIntersect,
    /// `Cudd_bddLeq`.
    BddLeq,
    /* G4a (ZDD algebra). */
    /// `cuddZddUnion`.
    CuddZddUnion,
    /// `cuddZddIntersect`.
    CuddZddIntersect,
    /// `cuddZddDiff` (shared with `Cudd_zddDiffConst`).
    CuddZddDiff,
    /// `cuddZddChangeAux`.
    CuddZddChangeAux,
    /// `zdd_subset1_aux`.
    ZddSubset1Aux,
    /// `zdd_subset0_aux`.
    ZddSubset0Aux,
    /// `cuddZddProduct`.
    CuddZddProduct,
    /// `cuddZddUnateProduct`.
    CuddZddUnateProduct,
    /// `cuddZddWeakDiv`.
    CuddZddWeakDiv,
    /// `cuddZddWeakDivF`.
    CuddZddWeakDivF,
    /// `cuddZddDivide`.
    CuddZddDivide,
    /// `cuddZddDivideF`.
    CuddZddDivideF,
    /// `cuddZddComplement`.
    CuddZddComplement,
    /// `cuddBddIsop`.
    CuddBddIsop,
    /// `cuddZddIsop`.
    CuddZddIsop,
    /// `cuddMakeBddFromZddCover`.
    CuddMakeBddFromZddCover,
    /// `Cudd_zddPortFromBdd`.
    ZddPortFromBdd,
    /// `Cudd_zddPortToBdd`.
    ZddPortToBdd,
    /// `Cudd_bddExistAbstract` (used by `cuddBddExistAbstractRecur`).
    BddExistAbstract,
    /// `Cudd_bddVarIsDependent`.
    BddVarIsDependent,
    /// `cuddBddBooleanDiffRecur`.
    BddBooleanDiffRecur,
    /// `Cudd_Cofactor` (used by `cuddCofactorRecur`).
    Cofactor,
    /// `Cudd_bddVarMap` (one operand, used by `cuddBddVarMapRecur`).
    BddVarMap,
    /// `Cudd_bddConstrain` (used by `cuddBddConstrainRecur`).
    BddConstrain,
    /// `Cudd_bddRestrict` (used by `cuddBddRestrictRecur`).
    BddRestrict,
    /// `Cudd_bddNPAnd` (used by `cuddBddNPAndRecur`).
    BddNPAnd,
    /// `Cudd_addConstrain` (used by `cuddAddConstrainRecur`).
    AddConstrain,
    /// `Cudd_addRestrict` (used by `cuddAddRestrictRecur`).
    AddRestrict,
    /// `cuddBddCharToVect`.
    BddCharToVect,
    /// `Cudd_bddSqueeze` (used by `cuddBddSqueeze`).
    BddSqueeze,
    /// `Cudd_bddInterpolate` (used by `cuddBddInterpolate`).
    BddInterpolate,
    /* G3-add: ADD operators (cuddAddApply.c; C uses their addresses). */
    /// `Cudd_addPlus`.
    AddPlus,
    /// `Cudd_addTimes`.
    AddTimes,
    /// `Cudd_addThreshold`.
    AddThreshold,
    /// `Cudd_addSetNZ`.
    AddSetNZ,
    /// `Cudd_addDivide`.
    AddDivide,
    /// `Cudd_addMinus`.
    AddMinus,
    /// `Cudd_addMinimum`.
    AddMinimum,
    /// `Cudd_addMaximum`.
    AddMaximum,
    /// `Cudd_addOneZeroMaximum`.
    AddOneZeroMaximum,
    /// `Cudd_addDiff`.
    AddDiff,
    /// `Cudd_addAgreement`.
    AddAgreement,
    /// `Cudd_addOr`.
    AddOr,
    /// `Cudd_addNand`.
    AddNand,
    /// `Cudd_addNor`.
    AddNor,
    /// `Cudd_addXor`.
    AddXor,
    /// `Cudd_addXnor`.
    AddXnor,
    /// `Cudd_addLog` (monadic).
    AddLog,
    /* G3-add: other ADD functions cached by function address. */
    /// `Cudd_addExistAbstract` (cuddAddAbs.c).
    AddExistAbstract,
    /// `Cudd_addUnivAbstract` (cuddAddAbs.c).
    AddUnivAbstract,
    /// `Cudd_addOrAbstract` (cuddAddAbs.c).
    AddOrAbstract,
    /// `Cudd_addFindMax` (cuddAddFind.c).
    AddFindMax,
    /// `Cudd_addFindMin` (cuddAddFind.c).
    AddFindMin,
    /// `addDoIthBit` (static, cuddAddFind.c).
    AddDoIthBit,
    /// `Cudd_addScalarInverse` (cuddAddInv.c).
    AddScalarInverse,
    /// `Cudd_addEvalConst` (cuddAddIte.c).
    AddEvalConst,
    /// `Cudd_addCmpl` (cuddAddIte.c).
    AddCmpl,
    /// `Cudd_addLeq` (cuddAddIte.c).
    AddLeq,
    /// `Cudd_addNegate` (cuddAddNeg.c).
    AddNegate,
    /// `Cudd_addRoundOff` (cuddAddNeg.c).
    AddRoundOff,
    /// `addMMRecur` (static, cuddMatMult.c).
    AddMMRecur,
    /// `Cudd_addBddPattern` (cuddBridge.c).
    AddBddPattern,
    /// `addBddDoThreshold` (static, cuddBridge.c).
    AddBddDoThreshold,
    /// `addBddDoStrictThreshold` (static, cuddBridge.c).
    AddBddDoStrictThreshold,
    /// `addBddDoIthBit` (static, cuddBridge.c).
    AddBddDoIthBit,
    /// `ddBddToAddRecur` (static, cuddBridge.c).
    DdBddToAddRecur,
    /// `Cudd_Decreasing` (G1-bdd, cuddSat.c).
    Decreasing,
    /// `Cudd_EqualSupNorm` (G1-bdd, cuddSat.c).
    EqualSupNorm,
    /// `Cudd_bddLiteralSetIntersection` (G1-bdd, cuddLiteral.c).
    BddLiteralSetIntersection,
    /// `Cudd_FindEssential` (G1-bdd, cuddEssent.c).
    FindEssential,
    /// `Cudd_bddClippingAnd` (G1-bdd, cuddClip.c; over-approximation).
    BddClippingAnd,
    /// `cuddBddClippingAnd` (G1-bdd, cuddClip.c; under-approximation).
    CuddBddClippingAnd,
    /// `Cudd_CProjection` (G1-bdd, cuddPriority.c).
    CProjection,
    /// `Cudd_bddClosestCube` (G1-bdd, cuddPriority.c).
    BddClosestCube,
}

impl CacheOp {
    pub(crate) fn h(self) -> (r: u64)
        ensures
            r == (self as u64) << 20u64,
    {
        (self as u64) << 20
    }
}

/// Shape of a 3-operand tag: bits 1..3 go into `f`, bits 5..7 into `g`;
/// bit 0 and bit 4 are 0 (they would hit the complement bits), bit 1 is
/// set (so 3-operand keys never look like 1-/2-operand keys).
pub open spec fn tag_shape(t: u64) -> bool {
    t < 0x100 && t & 0x11u64 == 0 && t & 0x2u64 != 0
}

/// All 21 tags have the shape and are pairwise distinct.
pub proof fn law_tags()
    ensures
        true,
{
        assert(tag_shape(DD_ADD_ITE_TAG)) by (compute);
        assert(tag_shape(DD_BDD_AND_ABSTRACT_TAG)) by (compute);
        assert(tag_shape(DD_BDD_XOR_EXIST_ABSTRACT_TAG)) by (compute);
        assert(tag_shape(DD_BDD_ITE_TAG)) by (compute);
        assert(tag_shape(DD_ADD_BDD_DO_INTERVAL_TAG)) by (compute);
        assert(tag_shape(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG)) by (compute);
        assert(tag_shape(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG)) by (compute);
        assert(tag_shape(DD_BDD_COMPOSE_RECUR_TAG)) by (compute);
        assert(tag_shape(DD_ADD_COMPOSE_RECUR_TAG)) by (compute);
        assert(tag_shape(DD_ADD_NON_SIM_COMPOSE_TAG)) by (compute);
        assert(tag_shape(DD_EQUIV_DC_TAG)) by (compute);
        assert(tag_shape(DD_ZDD_ITE_TAG)) by (compute);
        assert(tag_shape(DD_ADD_ITE_CONSTANT_TAG)) by (compute);
        assert(tag_shape(DD_ADD_EVAL_CONST_TAG)) by (compute);
        assert(tag_shape(DD_BDD_ITE_CONSTANT_TAG)) by (compute);
        assert(tag_shape(DD_ADD_OUT_SUM_TAG)) by (compute);
        assert(tag_shape(DD_BDD_LEQ_UNLESS_TAG)) by (compute);
        assert(tag_shape(DD_ADD_TRIANGLE_TAG)) by (compute);
        assert(tag_shape(DD_BDD_MAX_EXP_TAG)) by (compute);
        assert(tag_shape(DD_VARS_SYMM_BEFORE_TAG)) by (compute);
        assert(tag_shape(DD_VARS_SYMM_BETWEEN_TAG)) by (compute);
        assert(DD_ADD_ITE_TAG != DD_BDD_AND_ABSTRACT_TAG);
        assert(DD_ADD_ITE_TAG != DD_BDD_XOR_EXIST_ABSTRACT_TAG);
        assert(DD_ADD_ITE_TAG != DD_BDD_ITE_TAG);
        assert(DD_ADD_ITE_TAG != DD_ADD_BDD_DO_INTERVAL_TAG);
        assert(DD_ADD_ITE_TAG != DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG);
        assert(DD_ADD_ITE_TAG != DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG);
        assert(DD_ADD_ITE_TAG != DD_BDD_COMPOSE_RECUR_TAG);
        assert(DD_ADD_ITE_TAG != DD_ADD_COMPOSE_RECUR_TAG);
        assert(DD_ADD_ITE_TAG != DD_ADD_NON_SIM_COMPOSE_TAG);
        assert(DD_ADD_ITE_TAG != DD_EQUIV_DC_TAG);
        assert(DD_ADD_ITE_TAG != DD_ZDD_ITE_TAG);
        assert(DD_ADD_ITE_TAG != DD_ADD_ITE_CONSTANT_TAG);
        assert(DD_ADD_ITE_TAG != DD_ADD_EVAL_CONST_TAG);
        assert(DD_ADD_ITE_TAG != DD_BDD_ITE_CONSTANT_TAG);
        assert(DD_ADD_ITE_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_ADD_ITE_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_ADD_ITE_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_ADD_ITE_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_ADD_ITE_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_ADD_ITE_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_BDD_XOR_EXIST_ABSTRACT_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_BDD_ITE_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_ADD_BDD_DO_INTERVAL_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_BDD_COMPOSE_RECUR_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_ADD_COMPOSE_RECUR_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_ADD_NON_SIM_COMPOSE_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_EQUIV_DC_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_ZDD_ITE_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_ADD_ITE_CONSTANT_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_ADD_EVAL_CONST_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_BDD_ITE_CONSTANT_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_BDD_AND_ABSTRACT_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_BDD_ITE_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_ADD_BDD_DO_INTERVAL_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_BDD_COMPOSE_RECUR_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_ADD_COMPOSE_RECUR_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_ADD_NON_SIM_COMPOSE_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_EQUIV_DC_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_ZDD_ITE_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_ADD_ITE_CONSTANT_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_ADD_EVAL_CONST_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_BDD_ITE_CONSTANT_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_BDD_XOR_EXIST_ABSTRACT_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_BDD_ITE_TAG != DD_ADD_BDD_DO_INTERVAL_TAG);
        assert(DD_BDD_ITE_TAG != DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG);
        assert(DD_BDD_ITE_TAG != DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG);
        assert(DD_BDD_ITE_TAG != DD_BDD_COMPOSE_RECUR_TAG);
        assert(DD_BDD_ITE_TAG != DD_ADD_COMPOSE_RECUR_TAG);
        assert(DD_BDD_ITE_TAG != DD_ADD_NON_SIM_COMPOSE_TAG);
        assert(DD_BDD_ITE_TAG != DD_EQUIV_DC_TAG);
        assert(DD_BDD_ITE_TAG != DD_ZDD_ITE_TAG);
        assert(DD_BDD_ITE_TAG != DD_ADD_ITE_CONSTANT_TAG);
        assert(DD_BDD_ITE_TAG != DD_ADD_EVAL_CONST_TAG);
        assert(DD_BDD_ITE_TAG != DD_BDD_ITE_CONSTANT_TAG);
        assert(DD_BDD_ITE_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_BDD_ITE_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_BDD_ITE_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_BDD_ITE_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_BDD_ITE_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_BDD_ITE_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_BDD_COMPOSE_RECUR_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_ADD_COMPOSE_RECUR_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_ADD_NON_SIM_COMPOSE_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_EQUIV_DC_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_ZDD_ITE_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_ADD_ITE_CONSTANT_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_ADD_EVAL_CONST_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_BDD_ITE_CONSTANT_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_ADD_BDD_DO_INTERVAL_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_BDD_COMPOSE_RECUR_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_ADD_COMPOSE_RECUR_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_ADD_NON_SIM_COMPOSE_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_EQUIV_DC_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_ZDD_ITE_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_ADD_ITE_CONSTANT_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_ADD_EVAL_CONST_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_BDD_ITE_CONSTANT_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG != DD_BDD_COMPOSE_RECUR_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG != DD_ADD_COMPOSE_RECUR_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG != DD_ADD_NON_SIM_COMPOSE_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG != DD_EQUIV_DC_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG != DD_ZDD_ITE_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG != DD_ADD_ITE_CONSTANT_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG != DD_ADD_EVAL_CONST_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG != DD_BDD_ITE_CONSTANT_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_BDD_COMPOSE_RECUR_TAG != DD_ADD_COMPOSE_RECUR_TAG);
        assert(DD_BDD_COMPOSE_RECUR_TAG != DD_ADD_NON_SIM_COMPOSE_TAG);
        assert(DD_BDD_COMPOSE_RECUR_TAG != DD_EQUIV_DC_TAG);
        assert(DD_BDD_COMPOSE_RECUR_TAG != DD_ZDD_ITE_TAG);
        assert(DD_BDD_COMPOSE_RECUR_TAG != DD_ADD_ITE_CONSTANT_TAG);
        assert(DD_BDD_COMPOSE_RECUR_TAG != DD_ADD_EVAL_CONST_TAG);
        assert(DD_BDD_COMPOSE_RECUR_TAG != DD_BDD_ITE_CONSTANT_TAG);
        assert(DD_BDD_COMPOSE_RECUR_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_BDD_COMPOSE_RECUR_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_BDD_COMPOSE_RECUR_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_BDD_COMPOSE_RECUR_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_BDD_COMPOSE_RECUR_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_BDD_COMPOSE_RECUR_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_ADD_COMPOSE_RECUR_TAG != DD_ADD_NON_SIM_COMPOSE_TAG);
        assert(DD_ADD_COMPOSE_RECUR_TAG != DD_EQUIV_DC_TAG);
        assert(DD_ADD_COMPOSE_RECUR_TAG != DD_ZDD_ITE_TAG);
        assert(DD_ADD_COMPOSE_RECUR_TAG != DD_ADD_ITE_CONSTANT_TAG);
        assert(DD_ADD_COMPOSE_RECUR_TAG != DD_ADD_EVAL_CONST_TAG);
        assert(DD_ADD_COMPOSE_RECUR_TAG != DD_BDD_ITE_CONSTANT_TAG);
        assert(DD_ADD_COMPOSE_RECUR_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_ADD_COMPOSE_RECUR_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_ADD_COMPOSE_RECUR_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_ADD_COMPOSE_RECUR_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_ADD_COMPOSE_RECUR_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_ADD_COMPOSE_RECUR_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_ADD_NON_SIM_COMPOSE_TAG != DD_EQUIV_DC_TAG);
        assert(DD_ADD_NON_SIM_COMPOSE_TAG != DD_ZDD_ITE_TAG);
        assert(DD_ADD_NON_SIM_COMPOSE_TAG != DD_ADD_ITE_CONSTANT_TAG);
        assert(DD_ADD_NON_SIM_COMPOSE_TAG != DD_ADD_EVAL_CONST_TAG);
        assert(DD_ADD_NON_SIM_COMPOSE_TAG != DD_BDD_ITE_CONSTANT_TAG);
        assert(DD_ADD_NON_SIM_COMPOSE_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_ADD_NON_SIM_COMPOSE_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_ADD_NON_SIM_COMPOSE_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_ADD_NON_SIM_COMPOSE_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_ADD_NON_SIM_COMPOSE_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_ADD_NON_SIM_COMPOSE_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_EQUIV_DC_TAG != DD_ZDD_ITE_TAG);
        assert(DD_EQUIV_DC_TAG != DD_ADD_ITE_CONSTANT_TAG);
        assert(DD_EQUIV_DC_TAG != DD_ADD_EVAL_CONST_TAG);
        assert(DD_EQUIV_DC_TAG != DD_BDD_ITE_CONSTANT_TAG);
        assert(DD_EQUIV_DC_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_EQUIV_DC_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_EQUIV_DC_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_EQUIV_DC_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_EQUIV_DC_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_EQUIV_DC_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_ZDD_ITE_TAG != DD_ADD_ITE_CONSTANT_TAG);
        assert(DD_ZDD_ITE_TAG != DD_ADD_EVAL_CONST_TAG);
        assert(DD_ZDD_ITE_TAG != DD_BDD_ITE_CONSTANT_TAG);
        assert(DD_ZDD_ITE_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_ZDD_ITE_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_ZDD_ITE_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_ZDD_ITE_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_ZDD_ITE_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_ZDD_ITE_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_ADD_ITE_CONSTANT_TAG != DD_ADD_EVAL_CONST_TAG);
        assert(DD_ADD_ITE_CONSTANT_TAG != DD_BDD_ITE_CONSTANT_TAG);
        assert(DD_ADD_ITE_CONSTANT_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_ADD_ITE_CONSTANT_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_ADD_ITE_CONSTANT_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_ADD_ITE_CONSTANT_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_ADD_ITE_CONSTANT_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_ADD_ITE_CONSTANT_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_ADD_EVAL_CONST_TAG != DD_BDD_ITE_CONSTANT_TAG);
        assert(DD_ADD_EVAL_CONST_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_ADD_EVAL_CONST_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_ADD_EVAL_CONST_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_ADD_EVAL_CONST_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_ADD_EVAL_CONST_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_ADD_EVAL_CONST_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_BDD_ITE_CONSTANT_TAG != DD_ADD_OUT_SUM_TAG);
        assert(DD_BDD_ITE_CONSTANT_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_BDD_ITE_CONSTANT_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_BDD_ITE_CONSTANT_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_BDD_ITE_CONSTANT_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_BDD_ITE_CONSTANT_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_ADD_OUT_SUM_TAG != DD_BDD_LEQ_UNLESS_TAG);
        assert(DD_ADD_OUT_SUM_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_ADD_OUT_SUM_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_ADD_OUT_SUM_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_ADD_OUT_SUM_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_BDD_LEQ_UNLESS_TAG != DD_ADD_TRIANGLE_TAG);
        assert(DD_BDD_LEQ_UNLESS_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_BDD_LEQ_UNLESS_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_BDD_LEQ_UNLESS_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_ADD_TRIANGLE_TAG != DD_BDD_MAX_EXP_TAG);
        assert(DD_ADD_TRIANGLE_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_ADD_TRIANGLE_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_BDD_MAX_EXP_TAG != DD_VARS_SYMM_BEFORE_TAG);
        assert(DD_BDD_MAX_EXP_TAG != DD_VARS_SYMM_BETWEEN_TAG);
        assert(DD_VARS_SYMM_BEFORE_TAG != DD_VARS_SYMM_BETWEEN_TAG);
}

/// The 3-operand key, as cuddCacheInsert / cuddCacheLookup compute it.
pub(crate) fn key3(op: u64, f: DdNode, g: DdNode, h: DdNode) -> (r: (u32, u32, u32))
    ensures
        r.0 == f.bits() | (op & 0xeu64) as u32,
        r.1 == g.bits() | (op >> 4u64) as u32,
        r.2 == h.bits(),
{
    let uf = uptr(f.ptr()) | (op & 0xe) as u32;
    let ug = uptr(g.ptr()) | (op >> 4) as u32;
    let uh = uptr(h.ptr());
    (uf, ug, uh)
}

/// The 2-operand key (cuddCacheInsert2 / Lookup2).
pub(crate) fn key2(op: CacheOp, f: DdNode, g: DdNode) -> (r: (u32, u32, u32))
    ensures
        r.0 == f.bits(),
        r.1 == g.bits(),
        r.2 == ((op as u64) << 20u64) as u32,
{
    let kf = uptr(f.ptr());
    let kg = uptr(g.ptr());
    let kh = uptr(op.h());
    (kf, kg, kh)
}

/// 3-operand keys are injective in (tag, f, g, h) over valid handles and
/// well-shaped tags.
pub(crate) fn law_key3_injective(t1: u64, f1: DdNode, g1: DdNode, h1: DdNode, t2: u64, f2: DdNode, g2: DdNode, h2: DdNode)
    requires
        tag_shape(t1),
        tag_shape(t2),
        valid(f1),
        valid(g1),
        valid(f2),
        valid(g2),
    ensures
        true,
{
    let k1 = key3(t1, f1, g1, h1);
    let k2 = key3(t2, f2, g2, h2);
    proof {
        let (a1, b1, a2, b2) = (f1.bits(), g1.bits(), f2.bits(), g2.bits());
        if k1 == k2 {
            assert(a1 == a2 && (t1 & 0xeu64) == (t2 & 0xeu64)) by (bit_vector)
                requires
                    a1 & 0xeu32 == 0u32,
                    a2 & 0xeu32 == 0u32,
                    a1 | (t1 & 0xeu64) as u32 == a2 | (t2 & 0xeu64) as u32,
            ;
            assert(b1 == b2 && (t1 >> 4u64) == (t2 >> 4u64)) by (bit_vector)
                requires
                    b1 & 0xeu32 == 0u32,
                    b2 & 0xeu32 == 0u32,
                    t1 < 0x100u64,
                    t2 < 0x100u64,
                    t1 & 0x11u64 == 0u64,
                    t2 & 0x11u64 == 0u64,
                    b1 | (t1 >> 4u64) as u32 == b2 | (t2 >> 4u64) as u32,
            ;
            assert(t1 == t2) by (bit_vector)
                requires
                    t1 < 0x100u64,
                    t2 < 0x100u64,
                    t1 & 0x11u64 == 0u64,
                    t2 & 0x11u64 == 0u64,
                    (t1 & 0xeu64) == (t2 & 0xeu64),
                    (t1 >> 4u64) == (t2 >> 4u64),
            ;
        }
    }
    assert(k1 == k2 ==> t1 == t2 && f1 == f2 && g1 == g2 && h1 == h2);
}

/// A 3-operand key never equals a 2-operand key (bit 1 of the first
/// component), hence never a 1-operand key either (key2 with g = f).
pub(crate) fn law_key3_disjoint_key2(t: u64, f1: DdNode, g1: DdNode, h1: DdNode, op: CacheOp, f2: DdNode, g2: DdNode)
    requires
        tag_shape(t),
        valid(f2),
    ensures
        true,
{
    let k1 = key3(t, f1, g1, h1);
    let k2 = key2(op, f2, g2);
    proof {
        let (a1, a2) = (f1.bits(), f2.bits());
        assert(a1 | (t & 0xeu64) as u32 != a2) by (bit_vector)
            requires
                a2 & 0xeu32 == 0u32,
                t & 0x2u64 != 0u64,
        ;
    }
    assert(k1.0 != k2.0);  // so lookup1, which skips g, cannot hit it either
}

/// 2-operand keys are injective in (op, f, g): `op.h()` keeps the
/// discriminant in bits 20..31 of the u32 key (all discriminants < 4096).
pub(crate) fn law_key2_injective(o1: CacheOp, f1: DdNode, g1: DdNode, o2: CacheOp, f2: DdNode, g2: DdNode)
    ensures
        true,
{
    let k1 = key2(o1, f1, g1);
    let k2 = key2(o2, f2, g2);
    proof {
        let d1 = o1 as u64;
        let d2 = o2 as u64;
        assert(d1 < 4096 && d2 < 4096);
        assert((d1 << 20u64) as u32 == (d2 << 20u64) as u32 ==> d1 == d2) by (bit_vector)
            requires
                d1 < 4096u64,
                d2 < 4096u64,
        ;
    }
    assert(k1 == k2 ==> o1 == o2 && f1 == f2 && g1 == g2);
}

/// Cache geometry: with `cache_slots = 2^(32 - shift)` (what cuddInitCache
/// sets: `1 << log_size`, `shift = 32 - log_size`), every slot index
/// `ddCHash2(.., shift)` is `< cache_slots`, and cuddCacheResize's step
/// (`slots << 1`, `shift - 1`) keeps the relation while `shift >= 2`.
pub(crate) fn law_cache_geometry(log_size: u32, o: u32, f: u32, g: u32)
    requires
        1 <= log_size <= 31,
    ensures
        true,
{
    let cache_size: u32 = 1u32 << log_size;
    let cache_shift: i32 = 32 - log_size as i32;
    let posn = dd_chash2(o, f, g, cache_shift);
    proof {
        assert((1u64 << ((32u64 - (cache_shift as u64)) as u64)) == cache_size as u64) by (bit_vector)
            requires
                1u32 <= log_size <= 31u32,
                cache_shift as u64 == (32u64 - log_size as u64) as u64,
                cache_size == 1u32 << log_size,
        ;
    }
    assert(posn < cache_size);
    if log_size <= 30 {
        let slots = cache_size << 1;
        let shift = cache_shift - 1;
        proof {
            assert(slots == 1u32 << ((32 - shift) as u32)) by (bit_vector)
                requires
                    1u32 <= log_size <= 30u32,
                    cache_size == 1u32 << log_size,
                    slots == cache_size << 1u32,
                    (32 - shift) as u32 == log_size + 1,
            ;
        }
    }
}

} // verus!
