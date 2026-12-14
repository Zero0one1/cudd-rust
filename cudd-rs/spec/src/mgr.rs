//! Manager-level API: error codes, node and memory limits, termination callbacks, hooks,
//! and the documented setter/getter pairs of manager parameters (`M-n` entries of
//! `AMBIGUITIES.md`).

use crate::tt::Tt;

/// `Cudd_ErrorType` (cudd.h), in enum order.
pub mod error {
    /// `CUDD_NO_ERROR`.
    pub const NO_ERROR: i32 = 0;
    /// `CUDD_MEMORY_OUT`.
    pub const MEMORY_OUT: i32 = 1;
    /// `CUDD_TOO_MANY_NODES`.
    pub const TOO_MANY_NODES: i32 = 2;
    /// `CUDD_MAX_MEM_EXCEEDED`.
    pub const MAX_MEM_EXCEEDED: i32 = 3;
    /// `CUDD_TIMEOUT_EXPIRED`.
    pub const TIMEOUT_EXPIRED: i32 = 4;
    /// `CUDD_TERMINATION`.
    pub const TERMINATION: i32 = 5;
    /// `CUDD_INVALID_ARG`.
    pub const INVALID_ARG: i32 = 6;
    /// `CUDD_INTERNAL_ERROR`.
    pub const INTERNAL_ERROR: i32 = 7;
}

/// The error code after `Cudd_ClearErrorCode` and on a fresh manager.
///
/// > "Clear the error code of a manager." (src_c/cudd/cuddAPI.c:3970); "Returns the code of
/// > the last error. The error codes are defined in cudd.h." (cuddAPI.c:3951-3952)
pub fn cleared_error_code() -> i32 {
    error::NO_ERROR
}

/// The error code after a sequence of calls: the code of the last call that failed, or the
/// earlier code when no call failed ("the code of the last error", `M-1`: a successful call
/// does not clear the code). `codes` lists, per call, `Some(code)` for a failure.
pub fn error_code_after(initial: i32, codes: &[Option<i32>]) -> i32 {
    codes.iter().flatten().last().copied().unwrap_or(initial)
}

/// A computation that may be abandoned because of a documented limit: a NULL result must
/// come with the documented error code, a non-NULL one must be the exact result.
///
/// Used for:
/// * `Cudd_bddAndLimit` and the other `*Limit` functions: "These functions set the error
///   code to CUDD_TOO_MANY_NODES when they return NULL because of too many nodes."
///   (src_c/doc/cudd.tex.in:1036-1039);
/// * `Cudd_SetMaxLive`: "Sets the maximum allowed number of live nodes. When this number is
///   exceeded, the package returns NULL." (src_c/cudd/cuddAPI.c:4168-4170), with
///   `CUDD_TOO_MANY_NODES` (`M-2`);
/// * `Cudd_SetMaxMemory`: "Sets the maximum allowed memory. When this number is exceeded,
///   the package returns NULL." (cuddAPI.c:4207-4209), with `CUDD_MAX_MEM_EXCEEDED` or
///   `CUDD_MEMORY_OUT` (`M-3`);
/// * `Cudd_RegisterTerminationCallback`: "Registers a callback function that is called from
///   time to time to decide whether computation should be abandoned." (cuddAPI.c:852-854),
///   with `CUDD_TERMINATION` (`M-4`);
/// * `Cudd_SetTimeLimit`: "When deadline has expired, it returns NULL from the call in
///   progress, but it leaves the manager in a consistent state." (src_c/doc/cudd.tex.in:
///   1024-1026), with `CUDD_TIMEOUT_EXPIRED`.
pub fn abandoned_ok(result: Option<&Tt>, expected: &Tt, code: i32, allowed: &[i32]) -> bool {
    match result {
        Some(r) => r == expected,
        None => allowed.contains(&code),
    }
}

/// `Cudd_SetMaxLive` as a hard bound: after a successful call the number of live nodes
/// does not exceed the limit (`M-2`).
///
/// > "Sets the maximum allowed number of live nodes. When this number is exceeded, the
/// > package returns NULL." (src_c/cudd/cuddAPI.c:4168-4170)
pub fn max_live_respected(live_after_success: u64, max_live: u64) -> bool {
    live_after_success <= max_live
}

/// Hook lists (`Cudd_AddHook`, `Cudd_RemoveHook`, `Cudd_IsInHook`): the model is the list
/// of functions per hook type, in insertion order.
///
/// > AddHook: "@return 1 if the function is successfully added; 2 if the function was
/// > already in the list; 0 otherwise." (src_c/cudd/cuddAPI.c:3436-3437); RemoveHook:
/// > "@return 1 if successful; 0 the function was not in the list." (cuddAPI.c:3499);
/// > IsInHook: "@return 1 if the function is found; 0 otherwise." (cuddAPI.c:3552)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HookList(pub Vec<usize>);

impl HookList {
    /// `Cudd_AddHook`: the return value; appends `f` if new.
    pub fn add(&mut self, f: usize) -> i32 {
        if self.0.contains(&f) {
            2
        } else {
            self.0.push(f);
            1
        }
    }
    /// `Cudd_RemoveHook`: the return value; removes `f` if present.
    pub fn remove(&mut self, f: usize) -> i32 {
        match self.0.iter().position(|&g| g == f) {
            Some(p) => {
                self.0.remove(p);
                1
            }
            None => 0,
        }
    }
    /// `Cudd_IsInHook`.
    pub fn is_in(&self, f: usize) -> i32 {
        self.0.contains(&f) as i32
    }
}

/// One call of a hook function as observed by the function itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookCall {
    /// Which function of the list was called.
    pub func: usize,
    /// The string argument.
    pub kind: String,
    /// For pre-reordering hooks, the method argument (index into `order::METHODS`).
    pub method: Option<usize>,
}

/// The calls of a reordering hook list during one reordering.
///
/// > "A function added to a hook receives a pointer to the manager, a pointer to a constant
/// > string, and a pointer to void as arguments ... The second argument is one of "DD,"
/// > "BDD," and "ZDD." This allows the hook functions to tell the type of diagram for which
/// > reordering or garbage collection takes place. ... The hook functions called before
/// > reordering are passed, in addition to the pointer to the manager, also the method used
/// > for reordering. The hook functions called after reordering are passed the start time.
/// > ... The function of a given hook are called in the order in which they were added to
/// > the hook." (src_c/doc/cudd.tex.in:995-1008)
///
/// `kind` is `"BDD"` for `Cudd_ReduceHeap` and `"ZDD"` for `Cudd_zddReduceHeap` (`M-5`);
/// `method` is `Some(m)` for the pre-reordering list and `None` for the post list (the
/// start time is not checked). Each function is called exactly once, in list order.
pub fn reordering_hook_calls(list: &HookList, kind: &str, method: Option<usize>) -> Vec<HookCall> {
    list.0.iter().map(|&f| HookCall { func: f, kind: kind.to_string(), method }).collect()
}

/// Garbage collection hooks: around every garbage collection, every pre-GC function is
/// called, then every post-GC function, each in list order, with the string `"DD"`
/// (`M-5`). Relation on a recorded trace of `(pre?, func, kind)` events: the trace is a
/// repetition of complete rounds.
///
/// > "before garbage collection (CUDD_PRE_GC_HOOK); after garbage collection
/// > (CUDD_POST_GC_HOOK)" (src_c/doc/cudd.tex.in:990-991); "The hook functions called
/// > before or after garbage collection do not use it [the third argument]."
/// > (cudd.tex.in:1001-1002)
pub fn gc_hook_trace_ok(pre: &HookList, post: &HookList, trace: &[(bool, usize, String)]) -> bool {
    let round: Vec<(bool, usize, String)> = pre
        .0
        .iter()
        .map(|&f| (true, f, "DD".to_string()))
        .chain(post.0.iter().map(|&f| (false, f, "DD".to_string())))
        .collect();
    if round.is_empty() {
        return trace.is_empty();
    }
    trace.len() % round.len() == 0 && trace.chunks(round.len()).all(|c| c == round.as_slice())
}

/// A documented manager parameter with a setter and a getter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Param {
    /// `Cudd_SetMinHit` / `Cudd_ReadMinHit`: "Sets the hit rate that causes resizinig of
    /// the computed table." (src_c/cudd/cuddAPI.c:1551-1552), a percentage (`M-6`).
    MinHit,
    /// `Cudd_SetLooseUpTo`: "If the value passed to this function is 0, the function
    /// determines a suitable value based on the available memory." (cuddAPI.c:1597-1599)
    LooseUpTo,
    /// `Cudd_SetMaxCacheHard`: "If the value passed to this function is 0, the function
    /// determines a suitable maximum cache size based on the available memory."
    /// (cuddAPI.c:1660-1662)
    MaxCacheHard,
    /// `Cudd_SetSiftMaxVar` (cuddAPI.c:2165-2167).
    SiftMaxVar,
    /// `Cudd_SetSiftMaxSwap` (cuddAPI.c:2209-2213).
    SiftMaxSwap,
    /// `Cudd_SetMaxGrowth` (cuddAPI.c:2256-2261).
    MaxGrowth,
    /// `Cudd_SetMaxGrowthAlternate` (cuddAPI.c:2303-2307).
    MaxGrowthAlternate,
    /// `Cudd_SetReorderingCycle` (cuddAPI.c:2348-2350).
    ReorderingCycle,
    /// `Cudd_SetEpsilon`: "Sets the epsilon parameter of the manager to ep."
    /// (cuddAPI.c:2656)
    Epsilon,
    /// `Cudd_SetGroupcheck`: "Sets the parameter groupcheck of the manager to gc."
    /// (cuddAPI.c:2697)
    Groupcheck,
    /// `Cudd_SetRecomb` (cuddAPI.c:2866-2871).
    Recomb,
    /// `Cudd_SetSymmviolation`: "The value should be between 0 and 100." (cuddAPI.c:2920)
    Symmviolation,
    /// `Cudd_SetArcviolation`: "The value should be between 0 and 100." (cuddAPI.c:2969)
    Arcviolation,
    /// `Cudd_SetPopulationSize` (cuddAPI.c:3013-3018).
    PopulationSize,
    /// `Cudd_SetNumberXovers` (cuddAPI.c:3061-3067).
    NumberXovers,
    /// `Cudd_SetOrderRandomization` (cuddAPI.c:3107).
    OrderRandomization,
    /// `Cudd_SetMaxReorderings` (cuddAPI.c:1958-1960).
    MaxReorderings,
    /// `Cudd_SetNextReordering` (cuddAPI.c:4106-4110).
    NextReordering,
    /// `Cudd_SetMaxLive` (cuddAPI.c:4168-4170).
    MaxLive,
    /// `Cudd_SetMaxMemory`: "@return the previous limit." (cuddAPI.c:4210)
    MaxMemory,
    /// `Cudd_SetTimeLimit`: "The time must be expressed in milliseconds. @return the old
    /// time limit." (cuddAPI.c:736-738)
    TimeLimit,
}

/// All parameters of [`Param`].
pub const PARAMS: [Param; 21] = [
    Param::MinHit,
    Param::LooseUpTo,
    Param::MaxCacheHard,
    Param::SiftMaxVar,
    Param::SiftMaxSwap,
    Param::MaxGrowth,
    Param::MaxGrowthAlternate,
    Param::ReorderingCycle,
    Param::Epsilon,
    Param::Groupcheck,
    Param::Recomb,
    Param::Symmviolation,
    Param::Arcviolation,
    Param::PopulationSize,
    Param::NumberXovers,
    Param::OrderRandomization,
    Param::MaxReorderings,
    Param::NextReordering,
    Param::MaxLive,
    Param::MaxMemory,
    Param::TimeLimit,
];

/// The value the getter returns right after `set(v)`: `v` itself, except where the doc
/// gives 0 a special meaning ("a suitable value": any non-zero value is accepted, `None`).
/// Values are passed as `f64` (integers are exact).
pub fn param_read_after_set(p: Param, v: f64) -> Option<f64> {
    match p {
        Param::LooseUpTo | Param::MaxCacheHard if v == 0.0 => None,
        _ => Some(v),
    }
}

/// The valid argument range for random tests of `p` (inclusive bounds).
pub fn param_range(p: Param) -> (f64, f64) {
    match p {
        Param::MinHit => (1.0, 99.0),
        Param::Symmviolation | Param::Arcviolation => (0.0, 100.0),
        Param::Groupcheck => (0.0, 2.0),
        Param::MaxGrowth | Param::MaxGrowthAlternate => (1.0, 4.0),
        Param::Epsilon => (1e-15, 1e-3),
        Param::Recomb => (-100.0, 100.0),
        Param::SiftMaxVar | Param::SiftMaxSwap | Param::PopulationSize | Param::NumberXovers => (0.0, 100000.0),
        Param::ReorderingCycle => (0.0, 100.0),
        Param::OrderRandomization => (0.0, 255.0),
        Param::MaxReorderings | Param::NextReordering | Param::MaxLive => (0.0, 4.0e9),
        Param::LooseUpTo | Param::MaxCacheHard => (0.0, 1.0e7),
        Param::MaxMemory => (1.0e6, 1.0e10),
        Param::TimeLimit => (0.0, 1.0e9),
    }
}

/// Per-variable flags with the documented return conventions (`Cudd_bddBindVar`,
/// `Cudd_bddSetPiVar`, `Cudd_bddSetPairIndex`, `Cudd_bddSetVarToBeGrouped`, ...).
///
/// > BindVar: "@return 1 if successful; 0 otherwise (i.e., invalid variable index)."
/// > (src_c/cudd/cuddAPI.c:4234); IsPiVar: "@return 1 if the variable's type is primary
/// > input; 0 if the variable exists but is not a primary input; -1 if the variable does
/// > not exist." (cuddAPI.c:4383-4385); ReadPairIndex: "@return the corresponding variable
/// > index if the variable exists; -1 otherwise." (cuddAPI.c:4478-4479); "Initially all
/// > variables can be sifted." (cuddAPI.c:4260)
///
/// Model of one variable: bound flag, variable type, pair index, lazy-sifting grouping
/// state. The flags are properties *of the variable* ("Sets a variable type to primary
/// input", "Prevents sifting of a variable"), so they follow the variable when it moves:
/// any reordering leaves every variable's flags unchanged (`M-7`). A variable index
/// outside the manager makes setters return 0 and the typed predicates return -1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VarFlags {
    /// Bound by `Cudd_bddBindVar` (see [`var_is_bound_answer`] for `Cudd_bddVarIsBound`).
    pub bound: bool,
    /// Variable type: 0 = primary input, 1 = present state, 2 = next state
    /// (`Cudd_bddIsPiVar`, `Cudd_bddIsPsVar`, `Cudd_bddIsNsVar`).
    pub vtype: u8,
    /// `Cudd_bddReadPairIndex`.
    pub pair: i32,
    /// `Cudd_bddIsVarToBeGrouped` / `Cudd_bddIsVarHardGroup` / `Cudd_bddIsVarToBeUngrouped`
    /// as a triple of 0/1 answers.
    pub group: (i32, i32, i32),
}

/// `Cudd_bddVarIsBound(index)` as documented: 1 if the variable can be sifted (it is not
/// bound), 0 if it is bound or the index is out of range (`M-9`: the function's name and
/// `@brief` suggest the opposite polarity of the `@details` text).
///
/// > "Tells whether a variable can be sifted. This function returns 1 if a variable is
/// > enabled for sifting.  Initially all variables can be sifted. This function returns 0
/// > if there has been a previous call to Cudd_bddBindVar for that variable not followed by
/// > a call to Cudd_bddUnbindVar. The function returns 0 also in the case in which the
/// > index of the variable is out of bounds." (src_c/cudd/cuddAPI.c:4283-4291)
pub fn var_is_bound_answer(bound: bool, valid_index: bool) -> i32 {
    (valid_index && !bound) as i32
}

/// `Cudd_SetBackground` / `Cudd_ReadBackground`: "Sets the background constant of the
/// manager." (src_c/cudd/cuddAPI.c:1406); the getter returns the constant last set.
pub fn background_after_set(v: f64) -> f64 {
    v
}
