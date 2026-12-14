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
/// Option of `Cudd_addResidue` (C: `CUDD_RESIDUE_DEFAULT`): least significant
/// bit on top, unsigned number.
pub const CUDD_RESIDUE_DEFAULT: i32 = 0;
/// Option of `Cudd_addResidue` (C: `CUDD_RESIDUE_MSB`): most significant bit on
/// top. Combine with [`CUDD_RESIDUE_TC`] by bitwise or.
pub const CUDD_RESIDUE_MSB: i32 = 1;
/// Option of `Cudd_addResidue` (C: `CUDD_RESIDUE_TC`): two's complement
/// numbers.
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
    /// Keep the method already in force: as an argument of `Cudd_ReduceHeap` it means the method set by `Cudd_AutodynEnable`.
    Same = 0,
    /// No reordering (`Cudd_ReduceHeap` returns at once).
    None,
    /// Random swaps: pairs of variables are chosen at random and swapped through adjacent swaps; the best order seen is kept. As many pairs as variables.
    Random,
    /// Like `Random`, but the first variable of each pair is above, and the second below, the level with the most nodes.
    RandomPivot,
    /// Rudell's sifting: each variable in turn is moved through all levels and left at its best position (the default method).
    Sift,
    /// Sifting repeated until it no longer reduces the size.
    SiftConverge,
    /// Symmetric sifting: sifting that detects symmetric variables and moves them as a group (Panda, Somenzi, Plessier).
    SymmSift,
    /// Symmetric sifting repeated until it no longer reduces the size.
    SymmSiftConv,
    /// Window permutation: all permutations of every window of 2 adjacent variables.
    Window2,
    /// Window permutation of every window of 3 adjacent variables.
    Window3,
    /// Window permutation of every window of 4 adjacent variables.
    Window4,
    /// `Window2` repeated until no window improves.
    Window2Conv,
    /// `Window3` repeated until no window improves.
    Window3Conv,
    /// `Window4` repeated until no window improves.
    Window4Conv,
    /// Group sifting (Panda, Somenzi): sifting that aggregates variables into groups according to the manager's group check ([`CuddAggregationType`]).
    GroupSift,
    /// Group sifting repeated, each pass followed by `Window4`, until the size no longer decreases.
    GroupSiftConv,
    /// Simulated annealing.
    Annealing,
    /// Genetic algorithm (Drechsler et al.). Uses `Cudd_Random`; the population size and number of crossovers are manager parameters.
    Genetic,
    /// Sifting combined with linear transformations of adjacent variables (Meinel, Somenzi, Theobald). Changes the functions' variables; see `Cudd_ReadLinear`.
    Linear,
    /// `Linear` repeated until it no longer reduces the size.
    LinearConverge,
    /// Lazy sifting: group sifting that keeps present-state and next-state variable pairs together (uses the variable types and pair indices, [`CuddVariableType`]).
    LazySift,
    /// Exact reordering: finds a minimum-size order by dynamic programming over sets of variables. Exponential in the number of variables: use it only for small problems.
    Exact,
}

/// C: `CUDD_REORDER_SAME`; the same as [`CuddReorderingType::Same`].
pub const CUDD_REORDER_SAME: CuddReorderingType = CuddReorderingType::Same;
/// C: `CUDD_REORDER_NONE`; the same as [`CuddReorderingType::None`].
pub const CUDD_REORDER_NONE: CuddReorderingType = CuddReorderingType::None;
/// C: `CUDD_REORDER_RANDOM`; the same as [`CuddReorderingType::Random`].
pub const CUDD_REORDER_RANDOM: CuddReorderingType = CuddReorderingType::Random;
/// C: `CUDD_REORDER_RANDOM_PIVOT`; the same as [`CuddReorderingType::RandomPivot`].
pub const CUDD_REORDER_RANDOM_PIVOT: CuddReorderingType = CuddReorderingType::RandomPivot;
/// C: `CUDD_REORDER_SIFT`; the same as [`CuddReorderingType::Sift`].
pub const CUDD_REORDER_SIFT: CuddReorderingType = CuddReorderingType::Sift;
/// C: `CUDD_REORDER_SIFT_CONVERGE`; the same as [`CuddReorderingType::SiftConverge`].
pub const CUDD_REORDER_SIFT_CONVERGE: CuddReorderingType = CuddReorderingType::SiftConverge;
/// C: `CUDD_REORDER_SYMM_SIFT`; the same as [`CuddReorderingType::SymmSift`].
pub const CUDD_REORDER_SYMM_SIFT: CuddReorderingType = CuddReorderingType::SymmSift;
/// C: `CUDD_REORDER_SYMM_SIFT_CONV`; the same as [`CuddReorderingType::SymmSiftConv`].
pub const CUDD_REORDER_SYMM_SIFT_CONV: CuddReorderingType = CuddReorderingType::SymmSiftConv;
/// C: `CUDD_REORDER_WINDOW2`; the same as [`CuddReorderingType::Window2`].
pub const CUDD_REORDER_WINDOW2: CuddReorderingType = CuddReorderingType::Window2;
/// C: `CUDD_REORDER_WINDOW3`; the same as [`CuddReorderingType::Window3`].
pub const CUDD_REORDER_WINDOW3: CuddReorderingType = CuddReorderingType::Window3;
/// C: `CUDD_REORDER_WINDOW4`; the same as [`CuddReorderingType::Window4`].
pub const CUDD_REORDER_WINDOW4: CuddReorderingType = CuddReorderingType::Window4;
/// C: `CUDD_REORDER_WINDOW2_CONV`; the same as [`CuddReorderingType::Window2Conv`].
pub const CUDD_REORDER_WINDOW2_CONV: CuddReorderingType = CuddReorderingType::Window2Conv;
/// C: `CUDD_REORDER_WINDOW3_CONV`; the same as [`CuddReorderingType::Window3Conv`].
pub const CUDD_REORDER_WINDOW3_CONV: CuddReorderingType = CuddReorderingType::Window3Conv;
/// C: `CUDD_REORDER_WINDOW4_CONV`; the same as [`CuddReorderingType::Window4Conv`].
pub const CUDD_REORDER_WINDOW4_CONV: CuddReorderingType = CuddReorderingType::Window4Conv;
/// C: `CUDD_REORDER_GROUP_SIFT`; the same as [`CuddReorderingType::GroupSift`].
pub const CUDD_REORDER_GROUP_SIFT: CuddReorderingType = CuddReorderingType::GroupSift;
/// C: `CUDD_REORDER_GROUP_SIFT_CONV`; the same as [`CuddReorderingType::GroupSiftConv`].
pub const CUDD_REORDER_GROUP_SIFT_CONV: CuddReorderingType = CuddReorderingType::GroupSiftConv;
/// C: `CUDD_REORDER_ANNEALING`; the same as [`CuddReorderingType::Annealing`].
pub const CUDD_REORDER_ANNEALING: CuddReorderingType = CuddReorderingType::Annealing;
/// C: `CUDD_REORDER_GENETIC`; the same as [`CuddReorderingType::Genetic`].
pub const CUDD_REORDER_GENETIC: CuddReorderingType = CuddReorderingType::Genetic;
/// C: `CUDD_REORDER_LINEAR`; the same as [`CuddReorderingType::Linear`].
pub const CUDD_REORDER_LINEAR: CuddReorderingType = CuddReorderingType::Linear;
/// C: `CUDD_REORDER_LINEAR_CONVERGE`; the same as [`CuddReorderingType::LinearConverge`].
pub const CUDD_REORDER_LINEAR_CONVERGE: CuddReorderingType = CuddReorderingType::LinearConverge;
/// C: `CUDD_REORDER_LAZY_SIFT`; the same as [`CuddReorderingType::LazySift`].
pub const CUDD_REORDER_LAZY_SIFT: CuddReorderingType = CuddReorderingType::LazySift;
/// C: `CUDD_REORDER_EXACT`; the same as [`CuddReorderingType::Exact`].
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
    /// No aggregation: group sifting sifts the existing groups only.
    NoCheck = 0,
    /// Reserved in CUDD 3.0 (group sifting reports "Unknown group ckecking method" and fails).
    GroupCheck,
    /// Reserved in CUDD 3.0 (see `GroupCheck`).
    GroupCheck2,
    /// Reserved in CUDD 3.0 (see `GroupCheck`).
    GroupCheck3,
    /// Reserved in CUDD 3.0 (see `GroupCheck`).
    GroupCheck4,
    /// Aggregate variables that pass the extended symmetry check (`ddExtSymmCheck`).
    GroupCheck5,
    /// Reserved in CUDD 3.0 (see `GroupCheck`).
    GroupCheck6,
    /// Extended symmetry check, plus a second-difference check that groups adjacent ungrouped variables after each is sifted; the default (`Cudd_SetGroupcheck`).
    GroupCheck7,
    /// Reserved in CUDD 3.0 (see `GroupCheck`).
    GroupCheck8,
    /// Reserved in CUDD 3.0 (see `GroupCheck`).
    GroupCheck9,
}

/// C: `CUDD_NO_CHECK`; the same as [`CuddAggregationType::NoCheck`].
pub const CUDD_NO_CHECK: CuddAggregationType = CuddAggregationType::NoCheck;
/// C: `CUDD_GROUP_CHECK`; the same as [`CuddAggregationType::GroupCheck`].
pub const CUDD_GROUP_CHECK: CuddAggregationType = CuddAggregationType::GroupCheck;
/// C: `CUDD_GROUP_CHECK2`; the same as [`CuddAggregationType::GroupCheck2`].
pub const CUDD_GROUP_CHECK2: CuddAggregationType = CuddAggregationType::GroupCheck2;
/// C: `CUDD_GROUP_CHECK3`; the same as [`CuddAggregationType::GroupCheck3`].
pub const CUDD_GROUP_CHECK3: CuddAggregationType = CuddAggregationType::GroupCheck3;
/// C: `CUDD_GROUP_CHECK4`; the same as [`CuddAggregationType::GroupCheck4`].
pub const CUDD_GROUP_CHECK4: CuddAggregationType = CuddAggregationType::GroupCheck4;
/// C: `CUDD_GROUP_CHECK5`; the same as [`CuddAggregationType::GroupCheck5`].
pub const CUDD_GROUP_CHECK5: CuddAggregationType = CuddAggregationType::GroupCheck5;
/// C: `CUDD_GROUP_CHECK6`; the same as [`CuddAggregationType::GroupCheck6`].
pub const CUDD_GROUP_CHECK6: CuddAggregationType = CuddAggregationType::GroupCheck6;
/// C: `CUDD_GROUP_CHECK7`; the same as [`CuddAggregationType::GroupCheck7`].
pub const CUDD_GROUP_CHECK7: CuddAggregationType = CuddAggregationType::GroupCheck7;
/// C: `CUDD_GROUP_CHECK8`; the same as [`CuddAggregationType::GroupCheck8`].
pub const CUDD_GROUP_CHECK8: CuddAggregationType = CuddAggregationType::GroupCheck8;
/// C: `CUDD_GROUP_CHECK9`; the same as [`CuddAggregationType::GroupCheck9`].
pub const CUDD_GROUP_CHECK9: CuddAggregationType = CuddAggregationType::GroupCheck9;

/// Type of hooks (`Cudd_HookType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(i32)]
#[doc(alias = "Cudd_HookType")]
pub enum CuddHookType {
    /// Called before garbage collection.
    PreGcHook = 0,
    /// Called after garbage collection.
    PostGcHook,
    /// Called before variable reordering (BDD or ZDD).
    PreReorderingHook,
    /// Called after variable reordering (BDD or ZDD).
    PostReorderingHook,
}

/// C: `CUDD_PRE_GC_HOOK`; the same as [`CuddHookType::PreGcHook`].
pub const CUDD_PRE_GC_HOOK: CuddHookType = CuddHookType::PreGcHook;
/// C: `CUDD_POST_GC_HOOK`; the same as [`CuddHookType::PostGcHook`].
pub const CUDD_POST_GC_HOOK: CuddHookType = CuddHookType::PostGcHook;
/// C: `CUDD_PRE_REORDERING_HOOK`; the same as [`CuddHookType::PreReorderingHook`].
pub const CUDD_PRE_REORDERING_HOOK: CuddHookType = CuddHookType::PreReorderingHook;
/// C: `CUDD_POST_REORDERING_HOOK`; the same as [`CuddHookType::PostReorderingHook`].
pub const CUDD_POST_REORDERING_HOOK: CuddHookType = CuddHookType::PostReorderingHook;

/// Type of error codes (`Cudd_ErrorType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(i32)]
#[doc(alias = "Cudd_ErrorType")]
pub enum CuddErrorType {
    /// No error.
    NoError = 0,
    /// An allocation failed, or the node limit of 2^28 handles was reached (the Rust port's equivalent of a failed `malloc`).
    MemoryOut,
    /// A node limit was exceeded (`Cudd_SetMaxLive`, or the `limit` of a `*Limit` function).
    TooManyNodes,
    /// The memory limit (`Cudd_SetMaxMemory`) was exceeded.
    MaxMemExceeded,
    /// The time limit (`Cudd_SetTimeLimit`) expired.
    TimeoutExpired,
    /// The termination callback (`Cudd_RegisterTerminationCallback`) asked to stop.
    Termination,
    /// An argument was invalid (e.g. a non-cube where a cube is required, an index out of range).
    InvalidArg,
    /// An internal inconsistency was detected.
    InternalError,
}

/// C: `CUDD_NO_ERROR`; the same as [`CuddErrorType::NoError`].
pub const CUDD_NO_ERROR: CuddErrorType = CuddErrorType::NoError;
/// C: `CUDD_MEMORY_OUT`; the same as [`CuddErrorType::MemoryOut`].
pub const CUDD_MEMORY_OUT: CuddErrorType = CuddErrorType::MemoryOut;
/// C: `CUDD_TOO_MANY_NODES`; the same as [`CuddErrorType::TooManyNodes`].
pub const CUDD_TOO_MANY_NODES: CuddErrorType = CuddErrorType::TooManyNodes;
/// C: `CUDD_MAX_MEM_EXCEEDED`; the same as [`CuddErrorType::MaxMemExceeded`].
pub const CUDD_MAX_MEM_EXCEEDED: CuddErrorType = CuddErrorType::MaxMemExceeded;
/// C: `CUDD_TIMEOUT_EXPIRED`; the same as [`CuddErrorType::TimeoutExpired`].
pub const CUDD_TIMEOUT_EXPIRED: CuddErrorType = CuddErrorType::TimeoutExpired;
/// C: `CUDD_TERMINATION`; the same as [`CuddErrorType::Termination`].
pub const CUDD_TERMINATION: CuddErrorType = CuddErrorType::Termination;
/// C: `CUDD_INVALID_ARG`; the same as [`CuddErrorType::InvalidArg`].
pub const CUDD_INVALID_ARG: CuddErrorType = CuddErrorType::InvalidArg;
/// C: `CUDD_INTERNAL_ERROR`; the same as [`CuddErrorType::InternalError`].
pub const CUDD_INTERNAL_ERROR: CuddErrorType = CuddErrorType::InternalError;

/// Group type for lazy sifting (`Cudd_LazyGroupType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
#[repr(i32)]
#[doc(alias = "Cudd_LazyGroupType")]
pub enum CuddLazyGroupType {
    /// Not grouped.
    LazyNone = 0,
    /// Soft group: may be split by lazy sifting.
    LazySoftGroup,
    /// Hard group: kept together.
    LazyHardGroup,
    /// Ungrouped.
    LazyUngroup,
}

/// C: `CUDD_LAZY_NONE`; the same as [`CuddLazyGroupType::LazyNone`].
pub const CUDD_LAZY_NONE: CuddLazyGroupType = CuddLazyGroupType::LazyNone;
/// C: `CUDD_LAZY_SOFT_GROUP`; the same as [`CuddLazyGroupType::LazySoftGroup`].
pub const CUDD_LAZY_SOFT_GROUP: CuddLazyGroupType = CuddLazyGroupType::LazySoftGroup;
/// C: `CUDD_LAZY_HARD_GROUP`; the same as [`CuddLazyGroupType::LazyHardGroup`].
pub const CUDD_LAZY_HARD_GROUP: CuddLazyGroupType = CuddLazyGroupType::LazyHardGroup;
/// C: `CUDD_LAZY_UNGROUP`; the same as [`CuddLazyGroupType::LazyUngroup`].
pub const CUDD_LAZY_UNGROUP: CuddLazyGroupType = CuddLazyGroupType::LazyUngroup;

/// Variable type for lazy sifting (`Cudd_VariableType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(i32)]
#[doc(alias = "Cudd_VariableType")]
pub enum CuddVariableType {
    /// Primary input variable.
    PrimaryInput = 0,
    /// Present-state variable.
    PresentState,
    /// Next-state variable.
    NextState,
}

/// C: `CUDD_VAR_PRIMARY_INPUT`; the same as [`CuddVariableType::PrimaryInput`].
pub const CUDD_VAR_PRIMARY_INPUT: CuddVariableType = CuddVariableType::PrimaryInput;
/// C: `CUDD_VAR_PRESENT_STATE`; the same as [`CuddVariableType::PresentState`].
pub const CUDD_VAR_PRESENT_STATE: CuddVariableType = CuddVariableType::PresentState;
/// C: `CUDD_VAR_NEXT_STATE`; the same as [`CuddVariableType::NextState`].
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
