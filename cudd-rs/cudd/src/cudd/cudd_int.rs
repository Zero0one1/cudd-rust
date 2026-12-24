//! Internal data structures of the CUDD package (port of `cuddInt.h`).
//!
//! Representation (see `DESIGN.md` section 3):
//! * [`DdNode`] is an edge handle playing the role of a C `DdNode *`: bit 0 is
//!   the complement bit, bits 4.. are an index into the node arena
//!   (`DdManager::nodes`), bits 1..3 are zero. The value is thus the
//!   pseudo address `index << 4 | complement` (`DdNode::ptr`) that the hash
//!   functions see, at no cost (C hashes the pointer itself). The arena is
//!   limited to `DD_MAX_ARENA_NODES` = 2^28 nodes, so it fits in 32 bits.
//! * Arena slot 0 is the unique-table *sentinel* (`unique->sentinel` in C). Its
//!   handle `DdNode(0)` doubles as C's `NULL`: the sentinel is never a valid
//!   result, its children are `NULL`, and it terminates both sentinel-ended
//!   (BDD/ADD) and `NULL`-ended (ZDD, constant) collision chains. Consequently
//!   `DD_NON_CONSTANT` (`(DdNode *) 1` in C) is `DdNode(1)`, i.e. the
//!   complemented `NULL`, exactly as in C.
//! * Ordering on handles replaces C pointer comparison.

#![allow(non_upper_case_globals)]

use std::io::Write;

use super::cudd_h::*;

/*---------------------------------------------------------------------------*/
/* Constant declarations                                                     */
/*---------------------------------------------------------------------------*/

pub(crate) const DD_MAXREF: u32 = u32::MAX;
pub(crate) const DD_DEFAULT_RESIZE: i32 = 10;
#[cfg(not(kani))]
pub(crate) const DD_MEM_CHUNK: usize = 1022;
/// VERIF-1 hook: under `cargo kani` only, node chunks are tiny, so that the
/// model checker does not have to unroll 1022-iteration allocation and GC
/// loops. Normal builds use the C value above. See `verif/REPORT.md`.
#[cfg(kani)]
pub(crate) const DD_MEM_CHUNK: usize = 16;

pub(crate) const DD_ONE_VAL: f64 = 1.0;
pub(crate) const DD_ZERO_VAL: f64 = 0.0;
pub(crate) const DD_EPSILON: f64 = 1.0e-12;
pub(crate) const DD_PLUS_INF_VAL: f64 = f64::INFINITY;
pub(crate) const DD_MINUS_INF_VAL: f64 = f64::NEG_INFINITY;

/// Result of `Cudd_bddIteConstant` and friends meaning "not a constant"
/// (`DD_NON_CONSTANT`, i.e. `(DdNode *) 1`).
pub const DD_NON_CONSTANT: DdNode = DdNode(1);

pub(crate) const DD_MAX_SUBTABLE_DENSITY: u32 = 4;
pub(crate) const DD_GC_FRAC_LO: f64 = DD_MAX_SUBTABLE_DENSITY as f64 * 0.25;
pub(crate) const DD_GC_FRAC_HI: f64 = DD_MAX_SUBTABLE_DENSITY as f64 * 1.0;
pub(crate) const DD_GC_FRAC_MIN: f64 = 0.2;
pub(crate) const DD_MIN_HIT: u32 = 30;
pub(crate) const DD_MAX_LOOSE_FRACTION: usize = 5;
pub(crate) const DD_MAX_CACHE_FRACTION: usize = 3;
pub(crate) const DD_STASH_FRACTION: usize = 64;
pub(crate) const DD_MAX_CACHE_TO_SLOTS_RATIO: u32 = 4;

pub(crate) const DD_SIFT_MAX_VAR: i32 = 1000;
pub(crate) const DD_SIFT_MAX_SWAPS: i32 = 2000000;
pub(crate) const DD_DEFAULT_RECOMB: i32 = 0;
pub(crate) const DD_MAX_REORDER_GROWTH: f64 = 1.2;
pub(crate) const DD_FIRST_REORDER: u32 = 4004;
pub(crate) const DD_DYN_RATIO: u32 = 2;

pub(crate) const DD_P1: u32 = 12582917;
pub(crate) const DD_P2: u32 = 4256249;
pub(crate) const DD_P3: u32 = 741457;
pub(crate) const DD_P4: u32 = 1618033999;

/* Cache tags for 3-operand operators (see cuddInt.h for the encoding). */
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

/* Generator constants. */
pub(crate) const CUDD_GEN_CUBES: i32 = 0;
pub(crate) const CUDD_GEN_PRIMES: i32 = 1;
pub(crate) const CUDD_GEN_NODES: i32 = 2;
pub(crate) const CUDD_GEN_ZDD_PATHS: i32 = 3;
pub(crate) const CUDD_GEN_EMPTY: i32 = 0;
pub(crate) const CUDD_GEN_NONEMPTY: i32 = 1;

/// Maximum variable index (`CUDD_MAXINDEX`, 64-bit configuration).
pub const CUDD_MAXINDEX: u32 = u32::MAX >> 1;
/// The index of constant nodes (`CUDD_CONST_INDEX`).
pub const CUDD_CONST_INDEX: u32 = CUDD_MAXINDEX;

/// Upper bound on the size of the node arena. It keeps every pseudo pointer
/// ([`DdNode::ptr`], `index << 4 | tag bits`) below 2^32, so the computed
/// table can store 32-bit keys. Growing the arena beyond it is handled like
/// a failed `malloc` in `cuddAllocNode` (268M nodes, about 5.4 GB of nodes).
pub(crate) const DD_MAX_ARENA_NODES: usize = 1 << 28;

pub(crate) const STAB_SIZE: usize = 64;
pub(crate) const CUDD_CHECK_MASK: i64 = 0x7ff;

/* `sizeof` values of the C reference build (x86_64, see DESIGN.md). They are
** used only for the memory accounting in `memused`, which drives table growth
** policies; using the C values keeps those policies identical. */
pub(crate) const SIZEOF_DDNODE: usize = 32;
pub(crate) const SIZEOF_DDCACHE: usize = 32;
pub(crate) const SIZEOF_DDSUBTABLE: usize = 56;
pub(crate) const SIZEOF_DDMANAGER: usize = 1056;
pub(crate) const SIZEOF_PTR: usize = 8;
pub(crate) const SIZEOF_INT: usize = 4;

/*---------------------------------------------------------------------------*/
/* Edge handles                                                              */
/*---------------------------------------------------------------------------*/

/// A decision-diagram edge: the Rust counterpart of a C `DdNode *`.
///
/// Bit 0 is the complement bit; bits 4.. are the arena index of the node
/// (bits 1..3 are zero, like the low bits of an aligned C pointer). Handles
/// are plain values; they are only meaningful together with the
/// [`DdManager`] that created them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct DdNode(pub(crate) u32);

impl std::fmt::Debug for DdNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_complement() {
            write!(f, "!#{}", self.idx())
        } else {
            write!(f, "#{}", self.idx())
        }
    }
}

impl DdNode {
    /// The C `NULL` pointer (also the unique-table sentinel slot).
    pub(crate) const NULL: DdNode = DdNode(0);

    /// `Cudd_Not`: complements an edge.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    /// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    /// let x = dd.bdd_ith_var(0).unwrap();
    /// // BDD false is the complement of the constant one.
    /// assert_eq!(dd.read_one().not(), dd.read_logic_zero());
    /// assert!(x.not().is_complement());
    /// assert_eq!(x.not().not(), x);
    /// assert_eq!(x.not().regular(), x);
    /// ```
    #[inline(always)]
    #[doc(alias = "Cudd_Not")]
    #[allow(clippy::should_implement_trait)]
    pub fn not(self) -> DdNode {
        DdNode(self.0 ^ 1)
    }

    /// `Cudd_NotCond`: complements an edge if `c` is true.
    #[inline(always)]
    #[doc(alias = "Cudd_NotCond")]
    pub fn not_cond(self, c: bool) -> DdNode {
        DdNode(self.0 ^ (c as u32))
    }

    /// `Cudd_Regular`: returns the regular (uncomplemented) version of an edge.
    #[inline(always)]
    #[doc(alias = "Cudd_Regular")]
    pub fn regular(self) -> DdNode {
        DdNode(self.0 & !1)
    }

    /// `Cudd_Complement`: returns the complemented version of an edge.
    #[inline(always)]
    #[doc(alias = "Cudd_Complement")]
    pub fn complement(self) -> DdNode {
        DdNode(self.0 | 1)
    }

    /// `Cudd_IsComplement`: true if the edge is complemented.
    #[inline(always)]
    #[doc(alias = "Cudd_IsComplement")]
    pub fn is_complement(self) -> bool {
        self.0 & 1 != 0
    }

    /// True for the C `NULL` pointer.
    #[inline(always)]
    pub(crate) fn is_null(self) -> bool {
        self.0 == 0
    }

    /// Arena index of the node this edge points to.
    #[inline(always)]
    pub(crate) fn idx(self) -> usize {
        (self.0 >> 4) as usize
    }

    /// Regular handle of arena slot `i`.
    #[inline(always)]
    pub(crate) fn from_idx(i: usize) -> DdNode {
        debug_assert!(i < DD_MAX_ARENA_NODES);
        DdNode((i as u32) << 4)
    }

    /// Raw handle value (`index << 4 | complement`), e.g. for debugging or for
    /// external tools that need a stable integer key.
    #[inline(always)]
    pub fn raw(self) -> u32 {
        self.0
    }

    /// "Pointer" value of this edge as C would see it, assuming 16-byte
    /// aligned nodes: `(index << 4) | complement`. Bits 1..3 are free; they
    /// are used for the operator tags of the computed table, exactly as in C.
    /// This is the handle value itself.
    #[inline(always)]
    pub(crate) fn ptr(self) -> u64 {
        self.0 as u64
    }

    /// Inverse of [`DdNode::ptr`] for values whose bits 1..3 are clear.
    #[inline(always)]
    pub(crate) fn from_ptr(p: u64) -> DdNode {
        DdNode(((p >> 4) << 4 | (p & 1)) as u32)
    }
}

/// `(unsigned)(ptruint) p`: low 32 bits of a pseudo pointer, as used by hash
/// functions.
#[inline(always)]
pub(crate) fn uptr(p: u64) -> u32 {
    p as u32
}

/// `cuddClean`: clears the 4 least significant bits of a pseudo pointer.
#[inline(always)]
pub(crate) fn cudd_clean(p: u64) -> u64 {
    p & !0xf
}

/*---------------------------------------------------------------------------*/
/* Structure declarations                                                    */
/*---------------------------------------------------------------------------*/

/// Arena slot: the C `struct DdNode`.
///
/// For a constant node the value is stored in the bits of `t` (low word) and
/// `e` (high word), mirroring the C union.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DdNodeData {
    pub(crate) index: u32,
    pub(crate) ref_: u32,
    pub(crate) next: DdNode,
    pub(crate) t: DdNode,
    pub(crate) e: DdNode,
}

impl DdNodeData {
    /// `cuddV`.
    #[inline(always)]
    pub(crate) fn value(&self) -> f64 {
        f64::from_bits((self.t.0 as u64) | ((self.e.0 as u64) << 32))
    }

    #[inline(always)]
    pub(crate) fn set_value(&mut self, v: f64) {
        let b = v.to_bits();
        self.t = DdNode(b as u32);
        self.e = DdNode((b >> 32) as u32);
    }
}

/// Computed-table entry (`DdCache`). `f`, `g`, `h` are pseudo pointers
/// (possibly carrying tag bits); `data` is `NULL` for an invalid entry.
/// The pseudo pointers are kept as their low 32 bits (`uptr`), which is
/// lossless because the arena is limited to [`DD_MAX_ARENA_NODES`] nodes.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DdCache {
    pub(crate) f: u32,
    pub(crate) g: u32,
    pub(crate) h: u32,
    pub(crate) data: DdNode,
}

/// Subtable for one index (`DdSubtable`).
#[derive(Clone, Debug)]
pub(crate) struct DdSubtable {
    pub(crate) nodelist: Vec<DdNode>,
    pub(crate) shift: i32,
    pub(crate) slots: u32,
    pub(crate) keys: u32,
    pub(crate) max_keys: u32,
    pub(crate) dead: u32,
    pub(crate) next: u32,
    pub(crate) bind_var: i32,
    pub(crate) var_type: CuddVariableType,
    pub(crate) pair_index: i32,
    pub(crate) var_handled: i32,
    pub(crate) var_to_be_grouped: CuddLazyGroupType,
}

impl Default for DdSubtable {
    fn default() -> Self {
        DdSubtable {
            nodelist: Vec::new(),
            shift: 0,
            slots: 0,
            keys: 0,
            max_keys: 0,
            dead: 0,
            next: 0,
            bind_var: 0,
            var_type: CuddVariableType::PrimaryInput,
            pair_index: 0,
            var_handled: 0,
            var_to_be_grouped: CuddLazyGroupType::LazyNone,
        }
    }
}

/// The data that `CORE_SPEC.md` speaks about: nodes, unique table, computed table, variable order, counts.
///
/// The rest of the crate can read all fields (`dd.keys`, through `Deref`), but
/// only the modules of `kernel` can write them. There is no `DerefMut`, so
/// that a write elsewhere does not compile.
pub struct Tables {
    pub(crate) nodes: Vec<DdNodeData>,
    pub(crate) one: DdNode,
    pub(crate) zero: DdNode,
    pub(crate) plusinfinity: DdNode,
    pub(crate) minusinfinity: DdNode,
    pub(crate) cache: Vec<DdCache>,
    pub(crate) cache_slots: u32,
    pub(crate) cache_shift: i32,
    pub(crate) size: i32,
    pub(crate) size_z: i32,
    pub(crate) max_size: i32,
    pub(crate) max_size_z: i32,
    pub(crate) subtables: Vec<DdSubtable>,
    pub(crate) subtable_z: Vec<DdSubtable>,
    pub(crate) constants: DdSubtable,
    pub(crate) slots: u32,
    pub(crate) keys: u32,
    pub(crate) keys_z: u32,
    pub(crate) dead: u32,
    pub(crate) dead_z: u32,
    pub(crate) perm: Vec<i32>,
    pub(crate) perm_z: Vec<i32>,
    pub(crate) invperm: Vec<i32>,
    pub(crate) invperm_z: Vec<i32>,
    pub(crate) vars: Vec<DdNode>,
    pub(crate) univ: Option<Vec<DdNode>>,
    pub(crate) isolated: u32,
    pub(crate) linear_size: i32,
    /// Interacting variable matrix (`interact`, a bit vector of `ptruint`).
    pub(crate) interact: Vec<u64>,
    /// Linear transform matrix (`linear`).
    pub(crate) linear: Vec<u64>,
    /// Start index (in `nodes`) of each chunk of `DD_MEM_CHUNK` nodes, in
    /// allocation order (C keeps the newest chunk at the head of its list).
    pub(crate) memory_list: Vec<u32>,
    pub(crate) next_free: DdNode,
    /// Whether the emergency memory reserve is still set aside (`stash`).
    pub(crate) stash: bool,
    pub(crate) death_row: Vec<DdNode>,
    pub(crate) death_row_depth: i32,
    pub(crate) next_dead: i32,
    pub(crate) dead_mask: u32,
}

impl std::ops::Deref for DdManager {
    type Target = Tables;
    #[inline(always)]
    fn deref(&self) -> &Tables {
        &self.tables
    }
}

/// The decision diagram manager (`DdManager`).
///
/// Field names follow the C fields (snake_cased). Methods are spread over the
/// modules that port the corresponding C files.
pub struct DdManager {
    /// The node table and the computed table. Private: see [`Tables`].
    pub(in crate::cudd::kernel) tables: Tables,
    #[cfg(any(test, feature = "fault-injection"))]
    pub(crate) fault_cut: bool, // the free list was cut by `fault_truncate_free_list`
    #[cfg(any(test, feature = "fault-injection"))]
    pub(crate) fault_spec_calls: std::cell::Cell<u64>,
    /* Node arena (replaces the C memory chunks). Slot 0 is the sentinel. */
    /* Constants */
    pub(crate) background: DdNode,
    /* Computed Table */
    pub(crate) cache_misses: f64,
    pub(crate) cache_hits: f64,
    pub(crate) min_hit: f64,
    pub(crate) cache_slack: i32,
    pub(crate) max_cache_hard: u32,
    /* Unique Table */
    pub(crate) max_live: u32,
    pub(crate) min_dead: u32,
    pub(crate) gc_enabled: i32,
    pub(crate) gc_frac: f64,
    pub(crate) loose_up_to: u32,
    pub(crate) init_slots: u32,
    pub(crate) stack: Vec<DdNode>,
    pub(crate) allocated: f64,
    pub(crate) reclaimed: f64,
    pub(crate) map: Option<Vec<i32>>,
    pub(crate) original_size: u32,
    /* Memory Management */
    /* General Parameters */
    pub(crate) epsilon: f64,
    /* Dynamic Reordering Parameters */
    pub(crate) reordered: i32,
    pub(crate) reorderings: u32,
    pub(crate) max_reorderings: u32,
    pub(crate) sift_max_var: i32,
    pub(crate) sift_max_swap: i32,
    pub(crate) dd_total_number_swapping: i32,
    pub(crate) zdd_total_number_swapping: i32,
    pub(crate) reord_cycle: i32,
    pub(crate) max_growth: f64,
    pub(crate) max_growth_alt: f64,
    pub(crate) auto_dyn: i32,
    pub(crate) auto_dyn_z: i32,
    pub(crate) auto_method: CuddReorderingType,
    pub(crate) auto_method_z: CuddReorderingType,
    pub(crate) realign: i32,
    pub(crate) realign_z: i32,
    pub(crate) next_dyn: u32,
    pub(crate) count_dead: u32,
    /// Arena owning every variable group tree node of this manager
    /// (`tree`, `tree_z`, and trees built by the application before
    /// `set_tree`). Replaces C's individually malloc'ed `MtrNode`s.
    pub(crate) mtr: crate::mtr::MtrArena,
    /// `tree`: variable group tree for BDDs (`None` = C `NULL`).
    pub(crate) tree: Option<crate::mtr::MtrNode>,
    /// `treeZ`: variable group tree for ZDDs.
    pub(crate) tree_z: Option<crate::mtr::MtrNode>,
    pub(crate) groupcheck: CuddAggregationType,
    pub(crate) recomb: i32,
    pub(crate) symmviolation: i32,
    pub(crate) arcviolation: i32,
    pub(crate) population_size: i32,
    pub(crate) number_xovers: i32,
    pub(crate) randomize_order: u32,
    /// Local caches currently in existence (`localCaches`); a slab indexed
    /// by [`DdLocalCache`](super::lcache::DdLocalCache) handles.
    pub(crate) local_caches: Vec<Option<super::lcache::DdLocalCacheData>>,
    pub(crate) hooks: Option<Box<dyn std::any::Any>>,
    pub(crate) pre_gc_hook: Vec<DdHfp>,
    pub(crate) post_gc_hook: Vec<DdHfp>,
    pub(crate) pre_reordering_hook: Vec<DdHfp>,
    pub(crate) post_reordering_hook: Vec<DdHfp>,
    pub(crate) out: Box<dyn Write>,
    pub(crate) err: Box<dyn Write>,
    pub(crate) error_code: CuddErrorType,
    pub(crate) start_time: u64,
    pub(crate) time_limit: u64,
    pub(crate) termination_callback: Option<DdThfp>,
    pub(crate) out_of_mem_callback: DdOomfp,
    pub(crate) timeout_handler: Option<DdTohfp>,
    /// Incremented by every `register_timeout_handler`; lets
    /// `timeout_handler_check` tell whether the handler re-registered
    /// (C: the handler may overwrite `dd->timeoutHandler` while it runs).
    pub(crate) timeout_handler_gen: u64,
    /* Statistical counters. */
    pub(crate) memused: usize,
    pub(crate) maxmem: usize,
    pub(crate) maxmemhard: usize,
    pub(crate) garbage_collections: i32,
    pub(crate) gc_time: u64,
    pub(crate) reord_time: u64,
    pub(crate) tot_cachehits: f64,
    pub(crate) tot_cache_misses: f64,
    pub(crate) cachecollisions: f64,
    pub(crate) cacheinserts: f64,
    pub(crate) cache_last_inserts: f64,
    pub(crate) cachedeletions: f64,
    pub(crate) peak_live_nodes: u32,
    /* Random number generator. */
    pub(crate) cudd_rand: i32,
    pub(crate) cudd_rand2: i32,
    pub(crate) shuffle_select: i32,
    pub(crate) shuffle_table: [i32; STAB_SIZE],
    /// Arena size limit (no C counterpart): [`DD_MAX_ARENA_NODES`]; tests
    /// lower it to exercise the failed-allocation path of `cuddAllocNode`.
    pub(crate) max_arena_nodes: usize,
    /// `(int64_t) cacheMisses`, kept in step with `cache_misses` by
    /// cache.rs (the only writer, as cuddCache.c is in C). The periodic
    /// checks `(int64_t) MASK & (int64_t) cacheMisses` read it instead of
    /// converting the double each time. `cache_misses` is always integral
    /// and far below 2^53, so the two agree exactly.
    pub(crate) cache_misses_i: i64,
}

/*---------------------------------------------------------------------------*/
/* Macro declarations                                                        */
/*---------------------------------------------------------------------------*/

/// `ddHash`: hash function for the unique table.
#[inline(always)]
pub(crate) fn dd_hash(f: u32, g: u32, s: i32) -> u32 {
    (f.wrapping_mul(DD_P1).wrapping_add(g)).wrapping_mul(DD_P2) >> s
}

/// `ddCHash`: hash function for the cache (three operands plus operator).
#[inline(always)]
#[allow(dead_code)]
pub(crate) fn dd_chash(o: u32, f: u32, g: u32, h: u32, s: i32) -> u32 {
    ((f.wrapping_add(o).wrapping_mul(DD_P1).wrapping_add(g))
        .wrapping_mul(DD_P2)
        .wrapping_add(h))
    .wrapping_mul(DD_P3)
        >> s
}

/// `ddCHash2`: hash function for the cache for functions with two operands.
#[inline(always)]
pub(crate) fn dd_chash2(o: u32, f: u32, g: u32, s: i32) -> u32 {
    (f.wrapping_add(o).wrapping_mul(DD_P1).wrapping_add(g)).wrapping_mul(DD_P2) >> s
}

/// `ddEqualVal`.
#[inline(always)]
pub(crate) fn dd_equal_val(x: f64, y: f64, e: f64) -> bool {
    (x - y).abs() < e
}

impl DdManager {
    /// Node data of the node an edge points to (complement bit ignored).
    #[inline(always)]
    pub(crate) fn node(&self, n: DdNode) -> &DdNodeData {
        &self.nodes[n.idx()]
    }

    /// Mutable node data of the node an edge points to.
    #[inline(always)]
    pub(in crate::cudd::kernel) fn node_mut(&mut self, n: DdNode) -> &mut DdNodeData {
        &mut self.tables.nodes[n.idx()]
    }

    /// `cuddT`: then child (argument must be regular).
    #[inline(always)]
    pub(crate) fn cudd_t(&self, n: DdNode) -> DdNode {
        self.nodes[n.idx()].t
    }

    /// `cuddE`: else child (argument must be regular).
    #[inline(always)]
    pub(crate) fn cudd_e(&self, n: DdNode) -> DdNode {
        self.nodes[n.idx()].e
    }

    /// `cuddV`: value of a constant node.
    #[inline(always)]
    pub(crate) fn cudd_v(&self, n: DdNode) -> f64 {
        self.nodes[n.idx()].value()
    }

    /// Index field of the node (complement ignored).
    #[inline(always)]
    pub(crate) fn index_of(&self, n: DdNode) -> u32 {
        self.nodes[n.idx()].index
    }

    /// `cuddIsConstant` / `Cudd_IsConstantInt`.
    #[inline(always)]
    pub(crate) fn is_constant_int(&self, n: DdNode) -> bool {
        self.nodes[n.idx()].index == CUDD_CONST_INDEX
    }

    /// `cuddRef`. On 64-bit platforms C does not saturate (`x++`).
    #[inline(always)]
    pub(crate) fn cudd_ref(&mut self, n: DdNode) {
        let r = &mut self.tables.nodes[n.idx()].ref_;
        *r = r.wrapping_add(1);
    }

    /// `cuddDeref`. On 64-bit platforms C does not saturate (`x--`).
    #[inline(always)]
    pub(crate) fn cudd_deref(&mut self, n: DdNode) {
        let r = &mut self.tables.nodes[n.idx()].ref_;
        *r = r.wrapping_sub(1);
    }

    /// `cuddI`: level of a variable index (constants map to themselves).
    #[inline(always)]
    pub(crate) fn cudd_i(&self, index: u32) -> i32 {
        if index == CUDD_CONST_INDEX {
            index as i32
        } else {
            self.perm[index as usize]
        }
    }

    /// `cuddIZ`: ZDD level of a variable index.
    #[inline(always)]
    pub(crate) fn cudd_iz(&self, index: u32) -> i32 {
        if index == CUDD_CONST_INDEX {
            index as i32
        } else {
            self.perm_z[index as usize]
        }
    }

    /// `DD_ONE`.
    #[inline(always)]
    pub(crate) fn dd_one(&self) -> DdNode {
        self.one
    }

    /// `DD_ZERO`.
    #[inline(always)]
    pub(crate) fn dd_zero(&self) -> DdNode {
        self.zero
    }

    /// `cuddDeallocNode`: adds a node to the head of the free list.
    #[inline(always)]
    pub(crate) fn cudd_dealloc_node(&mut self, node: DdNode) {
        let nf = self.next_free;
        self.tables.nodes[node.idx()].next = nf;
        self.tables.next_free = node.regular();
    }

    /// `cuddDeallocMove`.
    #[inline(always)]
    #[allow(dead_code)]
    pub(crate) fn cudd_dealloc_move(&mut self, node: DdNode) {
        let nf = self.next_free;
        let n = &mut self.tables.nodes[node.idx()];
        n.ref_ = 0;
        n.next = nf;
        self.tables.next_free = node.regular();
    }

    /// True if a time limit is set and it has expired:
    /// `util_cpu_time() - startTime > timeLimit` (unsigned arithmetic).
    ///
    /// When no limit is set (`timeLimit == ~0UL`) the comparison can never be
    /// true, so the clock is not read.
    #[inline]
    pub(crate) fn time_limit_expired(&self) -> bool {
        self.time_limit != u64::MAX
            && super::port_util::util_cpu_time().wrapping_sub(self.start_time) > self.time_limit
    }

    /// Calls the termination callback if one is registered.
    #[inline]
    pub(crate) fn termination_requested(&mut self) -> bool {
        match self.termination_callback.as_mut() {
            Some(cb) => cb(),
            None => false,
        }
    }

    /// `checkWhetherToGiveUp`: returns true (after setting the error code) if
    /// the caller must return `NULL`.
    #[inline(always)]
    pub(crate) fn check_whether_to_give_up(&mut self) -> bool {
        debug_assert_eq!(self.cache_misses_i, self.cache_misses as i64);
        if CUDD_CHECK_MASK & self.cache_misses_i == 0 {
            if self.termination_requested() {
                self.error_code = CuddErrorType::Termination;
                return true;
            }
            if self.time_limit_expired() {
                self.error_code = CuddErrorType::TimeoutExpired;
                return true;
            }
        }
        false
    }

    /// Invokes the timeout handler, if any; used by the public wrappers after
    /// `if (dd->errorCode == CUDD_TIMEOUT_EXPIRED && dd->timeoutHandler)`.
    ///
    /// C calls `dd->timeoutHandler(dd, dd->tohArg)`; whatever the handler
    /// stores in `dd->timeoutHandler` during the call (NULL, another handler)
    /// stays. Here the closure is moved out for the call and put back only if
    /// no `register_timeout_handler` happened meanwhile.
    pub(crate) fn timeout_handler_check(&mut self) {
        if self.error_code == CuddErrorType::TimeoutExpired && self.timeout_handler.is_some() {
            let gen = self.timeout_handler_gen;
            let mut h = self.timeout_handler.take().unwrap();
            h(self);
            if self.timeout_handler_gen == gen {
                self.timeout_handler = Some(h);
            }
        }
    }
}

/// `st_ptrhash`/`st_ptrcmp` see a `DdNode *`; the handle's pseudo-address
/// `DdNode::ptr` (`index << 4 | complement`) stands in for it, so st tables
/// keyed by nodes hash like C up to the address values. Iteration order of
/// such tables therefore differs from C (see PROGRESS.md, Design issues).
impl crate::st::StKeyBits for DdNode {
    #[inline]
    fn st_bits(&self) -> usize {
        self.ptr() as usize
    }
}
