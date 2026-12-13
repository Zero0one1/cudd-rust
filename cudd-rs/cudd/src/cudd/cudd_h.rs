//! Public constants and types of `cudd.h`.
//!
//! C enumerations become Rust enums with CamelCase variants; the original C
//! constant names are also provided (e.g. [`CUDD_REORDER_SIFT`]) so that C code
//! can be migrated mechanically.

#![allow(non_upper_case_globals)]

use super::cudd_int::DdManager;

/// Readable true (`CUDD_TRUE`).
pub const CUDD_TRUE: i32 = 1;
/// Readable false (`CUDD_FALSE`).
pub const CUDD_FALSE: i32 = 0;
/// Special return value for out-of-memory conditions (`CUDD_OUT_OF_MEM`).
pub const CUDD_OUT_OF_MEM: i32 = -1;
/// Initial size of subtables (`CUDD_UNIQUE_SLOTS`).
pub const CUDD_UNIQUE_SLOTS: u32 = 256;
/// Default size of the cache (`CUDD_CACHE_SLOTS`).
pub const CUDD_CACHE_SLOTS: u32 = 262144;
/// Residue function constants.
pub const CUDD_RESIDUE_DEFAULT: i32 = 0;
pub const CUDD_RESIDUE_MSB: i32 = 1;
pub const CUDD_RESIDUE_TC: i32 = 2;

/// Type of the value of a terminal node (`CUDD_VALUE_TYPE`).
pub type CuddValueType = f64;

/// Type of an arbitrary precision "digit" (`DdApaDigit`).
pub type DdApaDigit = u32;

/// Variable reordering algorithms (`Cudd_ReorderingType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
#[repr(i32)]
#[doc(alias = "Cudd_ReorderingType")]
pub enum CuddReorderingType {
    Same = 0,
    None,
    Random,
    RandomPivot,
    Sift,
    SiftConverge,
    SymmSift,
    SymmSiftConv,
    Window2,
    Window3,
    Window4,
    Window2Conv,
    Window3Conv,
    Window4Conv,
    GroupSift,
    GroupSiftConv,
    Annealing,
    Genetic,
    Linear,
    LinearConverge,
    LazySift,
    Exact,
}

pub const CUDD_REORDER_SAME: CuddReorderingType = CuddReorderingType::Same;
pub const CUDD_REORDER_NONE: CuddReorderingType = CuddReorderingType::None;
pub const CUDD_REORDER_RANDOM: CuddReorderingType = CuddReorderingType::Random;
pub const CUDD_REORDER_RANDOM_PIVOT: CuddReorderingType = CuddReorderingType::RandomPivot;
pub const CUDD_REORDER_SIFT: CuddReorderingType = CuddReorderingType::Sift;
pub const CUDD_REORDER_SIFT_CONVERGE: CuddReorderingType = CuddReorderingType::SiftConverge;
pub const CUDD_REORDER_SYMM_SIFT: CuddReorderingType = CuddReorderingType::SymmSift;
pub const CUDD_REORDER_SYMM_SIFT_CONV: CuddReorderingType = CuddReorderingType::SymmSiftConv;
pub const CUDD_REORDER_WINDOW2: CuddReorderingType = CuddReorderingType::Window2;
pub const CUDD_REORDER_WINDOW3: CuddReorderingType = CuddReorderingType::Window3;
pub const CUDD_REORDER_WINDOW4: CuddReorderingType = CuddReorderingType::Window4;
pub const CUDD_REORDER_WINDOW2_CONV: CuddReorderingType = CuddReorderingType::Window2Conv;
pub const CUDD_REORDER_WINDOW3_CONV: CuddReorderingType = CuddReorderingType::Window3Conv;
pub const CUDD_REORDER_WINDOW4_CONV: CuddReorderingType = CuddReorderingType::Window4Conv;
pub const CUDD_REORDER_GROUP_SIFT: CuddReorderingType = CuddReorderingType::GroupSift;
pub const CUDD_REORDER_GROUP_SIFT_CONV: CuddReorderingType = CuddReorderingType::GroupSiftConv;
pub const CUDD_REORDER_ANNEALING: CuddReorderingType = CuddReorderingType::Annealing;
pub const CUDD_REORDER_GENETIC: CuddReorderingType = CuddReorderingType::Genetic;
pub const CUDD_REORDER_LINEAR: CuddReorderingType = CuddReorderingType::Linear;
pub const CUDD_REORDER_LINEAR_CONVERGE: CuddReorderingType = CuddReorderingType::LinearConverge;
pub const CUDD_REORDER_LAZY_SIFT: CuddReorderingType = CuddReorderingType::LazySift;
pub const CUDD_REORDER_EXACT: CuddReorderingType = CuddReorderingType::Exact;

impl CuddReorderingType {
    /// Converts the C integer value back to the enum (as a C cast would).
    pub fn from_i32(v: i32) -> Option<Self> {
        use CuddReorderingType::*;
        const ALL: [CuddReorderingType; 22] = [
            Same, None, Random, RandomPivot, Sift, SiftConverge, SymmSift, SymmSiftConv, Window2,
            Window3, Window4, Window2Conv, Window3Conv, Window4Conv, GroupSift, GroupSiftConv,
            Annealing, Genetic, Linear, LinearConverge, LazySift, Exact,
        ];
        ALL.get(usize::try_from(v).ok()?).copied()
    }
}

/// Type of aggregation methods (`Cudd_AggregationType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
#[repr(i32)]
#[doc(alias = "Cudd_AggregationType")]
pub enum CuddAggregationType {
    NoCheck = 0,
    GroupCheck,
    GroupCheck2,
    GroupCheck3,
    GroupCheck4,
    GroupCheck5,
    GroupCheck6,
    GroupCheck7,
    GroupCheck8,
    GroupCheck9,
}

pub const CUDD_NO_CHECK: CuddAggregationType = CuddAggregationType::NoCheck;
pub const CUDD_GROUP_CHECK: CuddAggregationType = CuddAggregationType::GroupCheck;
pub const CUDD_GROUP_CHECK2: CuddAggregationType = CuddAggregationType::GroupCheck2;
pub const CUDD_GROUP_CHECK3: CuddAggregationType = CuddAggregationType::GroupCheck3;
pub const CUDD_GROUP_CHECK4: CuddAggregationType = CuddAggregationType::GroupCheck4;
pub const CUDD_GROUP_CHECK5: CuddAggregationType = CuddAggregationType::GroupCheck5;
pub const CUDD_GROUP_CHECK6: CuddAggregationType = CuddAggregationType::GroupCheck6;
pub const CUDD_GROUP_CHECK7: CuddAggregationType = CuddAggregationType::GroupCheck7;
pub const CUDD_GROUP_CHECK8: CuddAggregationType = CuddAggregationType::GroupCheck8;
pub const CUDD_GROUP_CHECK9: CuddAggregationType = CuddAggregationType::GroupCheck9;

/// Type of hooks (`Cudd_HookType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(i32)]
#[doc(alias = "Cudd_HookType")]
pub enum CuddHookType {
    PreGcHook = 0,
    PostGcHook,
    PreReorderingHook,
    PostReorderingHook,
}

pub const CUDD_PRE_GC_HOOK: CuddHookType = CuddHookType::PreGcHook;
pub const CUDD_POST_GC_HOOK: CuddHookType = CuddHookType::PostGcHook;
pub const CUDD_PRE_REORDERING_HOOK: CuddHookType = CuddHookType::PreReorderingHook;
pub const CUDD_POST_REORDERING_HOOK: CuddHookType = CuddHookType::PostReorderingHook;

/// Type of error codes (`Cudd_ErrorType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(i32)]
#[doc(alias = "Cudd_ErrorType")]
pub enum CuddErrorType {
    NoError = 0,
    MemoryOut,
    TooManyNodes,
    MaxMemExceeded,
    TimeoutExpired,
    Termination,
    InvalidArg,
    InternalError,
}

pub const CUDD_NO_ERROR: CuddErrorType = CuddErrorType::NoError;
pub const CUDD_MEMORY_OUT: CuddErrorType = CuddErrorType::MemoryOut;
pub const CUDD_TOO_MANY_NODES: CuddErrorType = CuddErrorType::TooManyNodes;
pub const CUDD_MAX_MEM_EXCEEDED: CuddErrorType = CuddErrorType::MaxMemExceeded;
pub const CUDD_TIMEOUT_EXPIRED: CuddErrorType = CuddErrorType::TimeoutExpired;
pub const CUDD_TERMINATION: CuddErrorType = CuddErrorType::Termination;
pub const CUDD_INVALID_ARG: CuddErrorType = CuddErrorType::InvalidArg;
pub const CUDD_INTERNAL_ERROR: CuddErrorType = CuddErrorType::InternalError;

/// Group type for lazy sifting (`Cudd_LazyGroupType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
#[repr(i32)]
#[doc(alias = "Cudd_LazyGroupType")]
pub enum CuddLazyGroupType {
    LazyNone = 0,
    LazySoftGroup,
    LazyHardGroup,
    LazyUngroup,
}

pub const CUDD_LAZY_NONE: CuddLazyGroupType = CuddLazyGroupType::LazyNone;
pub const CUDD_LAZY_SOFT_GROUP: CuddLazyGroupType = CuddLazyGroupType::LazySoftGroup;
pub const CUDD_LAZY_HARD_GROUP: CuddLazyGroupType = CuddLazyGroupType::LazyHardGroup;
pub const CUDD_LAZY_UNGROUP: CuddLazyGroupType = CuddLazyGroupType::LazyUngroup;

/// Variable type for lazy sifting (`Cudd_VariableType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(i32)]
#[doc(alias = "Cudd_VariableType")]
pub enum CuddVariableType {
    PrimaryInput = 0,
    PresentState,
    NextState,
}

pub const CUDD_VAR_PRIMARY_INPUT: CuddVariableType = CuddVariableType::PrimaryInput;
pub const CUDD_VAR_PRESENT_STATE: CuddVariableType = CuddVariableType::PresentState;
pub const CUDD_VAR_NEXT_STATE: CuddVariableType = CuddVariableType::NextState;

/// Hook function (`DD_HFP`): `int (*)(DdManager *, const char *, void *)`.
///
/// Hooks are plain function pointers (not closures) because CUDD identifies
/// hooks by function identity (`Cudd_RemoveHook`, `Cudd_IsInHook`). The `void *`
/// argument becomes a `usize` (it carries a reordering method or a time stamp).
#[doc(alias = "DD_HFP")]
pub type DdHfp = fn(&mut DdManager, &str, usize) -> i32;

/// Out-of-memory callback (`DD_OOMFP`).
#[doc(alias = "DD_OOMFP")]
pub type DdOomfp = fn(usize);

/// Termination callback (`DD_THFP` plus its argument `tcbArg`).
#[doc(alias = "DD_THFP")]
pub type DdThfp = Box<dyn FnMut() -> bool>;

/// Timeout handler (`DD_TOHFP` plus its argument `tohArg`).
#[doc(alias = "DD_TOHFP")]
pub type DdTohfp = Box<dyn FnMut(&mut DdManager)>;
