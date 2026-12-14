//! Bounded proofs (Kani) of small properties of the port (work package VERIF-1).
//!
//! Compiled only under `cargo kani` (`#[cfg(kani)]` in `lib.rs`), so normal
//! builds are unaffected. Run one harness at a time, e.g.
//!
//! ```text
//! cargo kani -p cudd-rs --harness verif_kani::handles::not_involution
//! ```
//!
//! See `../../verif/REPORT.md` for bounds, results and timings.

/// Wrappers that expose crate-internal pure functions to the C-vs-Rust
/// equivalence harnesses of the `cudd-verif` crate (`../verif`), which needs
/// `unsafe` for FFI and so cannot live in this `forbid(unsafe_code)` crate.
pub mod exports {
    use crate::cudd::cudd_int::{dd_chash2, dd_hash, uptr, DdNode};

    /// `ddHash` on raw 32-bit operands.
    pub fn dd_hash_u32(f: u32, g: u32, s: i32) -> u32 {
        dd_hash(f, g, s)
    }

    /// Slot of a two-operand cache entry, exactly as computed by
    /// `cudd_cache_lookup2` (operator `h`, handles given as raw `u32`).
    pub fn cache_posn2(h: u64, f: u32, g: u32, shift: i32) -> u32 {
        dd_chash2(uptr(h), uptr(DdNode(f).ptr()), uptr(DdNode(g).ptr()), shift)
    }

    /// Slot of a three-operand cache entry, exactly as computed by
    /// `cudd_cache_lookup` (tag `op`, handles given as raw `u32`).
    pub fn cache_posn3(op: u64, f: u32, g: u32, h: u32, shift: i32) -> u32 {
        let uf = uptr(DdNode(f).ptr()) | (op & 0xe) as u32;
        let ug = uptr(DdNode(g).ptr()) | (op >> 4) as u32;
        let uh = uptr(DdNode(h).ptr());
        dd_chash2(uh, uf, ug, shift)
    }

    /// The pseudo pointer of a handle (`index << 4 | complement`).
    pub fn ptr_of(n: u32) -> u64 {
        DdNode(n).ptr()
    }
}

/// Level 1: handle algebra (`Cudd_Not`, `Cudd_Regular`, `Cudd_Complement`,
/// `Cudd_NotCond`, `Cudd_IsComplement`) for all `u32` handles, and the
/// pseudo-pointer encoding that replaces C pointer values (handle layout
/// `index << 4 | complement`, arena capped at 2^28 nodes).
mod handles {
    use crate::cudd::cudd_int::{cudd_clean, DdNode};

    fn any_node() -> DdNode {
        DdNode(kani::any())
    }

    #[kani::proof]
    fn not_involution() {
        let x = any_node();
        assert_eq!(x.not().not(), x);
        assert_ne!(x.not(), x);
        assert_eq!(x.not().is_complement(), !x.is_complement());
        assert_eq!(x.not().regular(), x.regular());
        assert_eq!(x.not().idx(), x.idx());
    }

    #[kani::proof]
    fn regular_complement_laws() {
        let x = any_node();
        // Regular / Complement are idempotent projections onto the two
        // polarities of the same node.
        assert_eq!(x.regular().regular(), x.regular());
        assert_eq!(x.complement().complement(), x.complement());
        assert!(!x.regular().is_complement());
        assert!(x.complement().is_complement());
        assert_eq!(x.complement(), x.regular().not());
        assert_eq!(x.complement().regular(), x.regular());
        assert_eq!(x.regular().idx(), x.idx());
        // A handle is its regular version or the complement of it.
        assert!(x == x.regular() || x == x.regular().not());
        assert_eq!(x.is_complement(), x != x.regular());
        // Complement sets, Not toggles: they only agree on regular handles.
        assert_eq!(x.complement() == x.not(), !x.is_complement());
        // Regular is the minimum of the pair in handle order.
        assert!(x.regular() <= x);
        assert!(x.regular() < x.complement());
    }

    #[kani::proof]
    fn not_cond_laws() {
        let x = any_node();
        let c: bool = kani::any();
        assert_eq!(x.not_cond(false), x);
        assert_eq!(x.not_cond(true), x.not());
        assert_eq!(x.not_cond(c).not_cond(c), x);
        assert_eq!(x.not_cond(c).is_complement(), x.is_complement() ^ c);
        // Canonical-form idiom used throughout CUDD:
        // Cudd_NotCond(Cudd_Regular(f), Cudd_IsComplement(f)) == f.
        assert_eq!(x.regular().not_cond(x.is_complement()), x);
    }

    /// A *valid* handle (`index << 4 | complement`, bits 1..3 clear), as
    /// produced by `from_idx` and `not`/`regular`/`complement`.
    pub(super) fn any_valid_node() -> DdNode {
        let x = DdNode(kani::any());
        kani::assume(x.0 & 0xe == 0);
        x
    }

    /// The pseudo pointer `ptr()` (the handle value itself since the perf
    /// merge) keeps bits 1..3 free for the cache tags, round-trips through
    /// `from_ptr` and `from_idx`, and is order-preserving, so comparing
    /// handles is the same as comparing the C-like pointers.
    #[kani::proof]
    fn ptr_encoding() {
        let x = any_valid_node();
        let y = any_valid_node();
        let p = x.ptr();
        assert_eq!(p & 0xe, 0);
        assert_eq!(DdNode::from_ptr(p), x);
        assert_eq!(cudd_clean(p), x.regular().ptr());
        assert_eq!((p & 1) == 1, x.is_complement());
        assert_eq!(x < y, x.ptr() < y.ptr());
        assert_eq!(x == y, x.ptr() == y.ptr());
        assert!(x.idx() < crate::cudd::cudd_int::DD_MAX_ARENA_NODES);
        assert_eq!(DdNode::from_idx(x.idx()), x.regular());
        // Distinct arena slots give distinct regular handles.
        assert_eq!(x.idx() == y.idx(), x.regular() == y.regular());
    }

    /// The handle operations preserve validity (bits 1..3 stay clear).
    #[kani::proof]
    fn ops_preserve_validity() {
        let x = any_valid_node();
        let c: bool = kani::any();
        for y in [x.not(), x.regular(), x.complement(), x.not_cond(c)] {
            assert_eq!(y.0 & 0xe, 0);
            assert_eq!(y.idx(), x.idx());
        }
    }
}

/// Level 2: hash functions stay within table bounds, and the unique-table
/// rehash invariant ("doubling the table keeps one more bit of the hash").
mod hashes {
    use crate::cudd::cudd_int::{dd_chash, dd_chash2, dd_hash};

    /// Valid shifts. Tables are powers of two with `shift = 32 - log2(slots)`;
    /// a table has at least 2 slots, so `shift <= 31`. `shift == 32` would be
    /// an overflowing shift (C UB, a panic in Rust).
    fn any_shift() -> i32 {
        let s: i32 = kani::any();
        kani::assume((1..=31).contains(&s));
        s
    }

    #[kani::proof]
    fn dd_hash_in_bounds() {
        let (f, g): (u32, u32) = (kani::any(), kani::any());
        let s = any_shift();
        let slots = 1u64 << (32 - s);
        assert!((dd_hash(f, g, s) as u64) < slots);
    }

    #[kani::proof]
    fn dd_chash2_in_bounds() {
        let (o, f, g): (u32, u32, u32) = (kani::any(), kani::any(), kani::any());
        let s = any_shift();
        let slots = 1u64 << (32 - s);
        assert!((dd_chash2(o, f, g, s) as u64) < slots);
    }

    #[kani::proof]
    fn dd_chash_in_bounds() {
        let (o, f, g, h): (u32, u32, u32, u32) = (kani::any(), kani::any(), kani::any(), kani::any());
        let s = any_shift();
        let slots = 1u64 << (32 - s);
        assert!((dd_chash(o, f, g, h, s) as u64) < slots);
    }

    /// `cuddRehash` splits old bucket `j` into new buckets `2j` and `2j+1`
    /// using only the low bit of the new hash. That is correct iff the new
    /// hash (shift `s-1`) of every key in bucket `j` is `2j` or `2j+1`.
    /// Symmetrically, `cuddShrinkSubtable` relies on the reverse direction.
    #[kani::proof]
    fn dd_hash_rehash_split() {
        let (f, g): (u32, u32) = (kani::any(), kani::any());
        let s: i32 = kani::any();
        kani::assume((2..=31).contains(&s));
        assert_eq!(dd_hash(f, g, s - 1) >> 1, dd_hash(f, g, s));
    }
}

/// Level 2b: computed-table keys. Three-operand entries pack the operator tag
/// into bits 1..3 of the `f` and `g` pseudo pointers (`cuddCacheLookup`).
/// A collision of keys would make a lookup return the result of a different
/// operation, so the encoding must be injective, and three-operand keys must
/// never equal two-/one-operand keys (`CacheOp`, stored in `h`).
mod cache_keys {
    use super::handles::any_valid_node;
    use crate::cudd::cudd_int::*;

    /// Every three-operand tag defined in `cudd_int.rs` (all packages).
    const TAGS: [u64; 21] = [
        DD_ADD_ITE_TAG,
        DD_BDD_AND_ABSTRACT_TAG,
        DD_BDD_XOR_EXIST_ABSTRACT_TAG,
        DD_BDD_ITE_TAG,
        DD_ADD_BDD_DO_INTERVAL_TAG,
        DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG,
        DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG,
        DD_BDD_COMPOSE_RECUR_TAG,
        DD_ADD_COMPOSE_RECUR_TAG,
        DD_ADD_NON_SIM_COMPOSE_TAG,
        DD_EQUIV_DC_TAG,
        DD_ZDD_ITE_TAG,
        DD_ADD_ITE_CONSTANT_TAG,
        DD_ADD_EVAL_CONST_TAG,
        DD_BDD_ITE_CONSTANT_TAG,
        DD_ADD_OUT_SUM_TAG,
        DD_BDD_LEQ_UNLESS_TAG,
        DD_ADD_TRIANGLE_TAG,
        DD_BDD_MAX_EXP_TAG,
        DD_VARS_SYMM_BEFORE_TAG,
        DD_VARS_SYMM_BETWEEN_TAG,
    ];

    /// The key computed by `cudd_cache_lookup`/`cudd_cache_insert`.
    fn key3(op: u64, f: DdNode, g: DdNode, h: DdNode) -> (u32, u32, u32) {
        (
            uptr(f.ptr()) | (op & 0xe) as u32,
            uptr(g.ptr()) | (op >> 4) as u32,
            uptr(h.ptr()),
        )
    }

    fn any_tag() -> u64 {
        let i: usize = kani::any();
        kani::assume(i < TAGS.len());
        TAGS[i]
    }

    #[kani::proof]
    #[kani::unwind(22)]
    fn key3_injective() {
        let (o1, o2) = (any_tag(), any_tag());
        let (f1, g1, h1) = (any_valid_node(), any_valid_node(), any_valid_node());
        let (f2, g2, h2) = (any_valid_node(), any_valid_node(), any_valid_node());
        if key3(o1, f1, g1, h1) == key3(o2, f2, g2, h2) {
            assert!(o1 == o2 && f1 == f2 && g1 == g2 && h1 == h2);
        }
    }

    /// Two-operand entries store `f.ptr()`, `g.ptr()` and `op.h() = d << 20`
    /// (all truncated to `u32` in `DdCache`); one-operand entries store
    /// `f.ptr()` twice. Neither can match a
    /// three-operand key, because `f.ptr()` has bit 1 clear while every tag
    /// sets bit 1 of `f` (all tags are `0x?2 | 0x?6 | 0x?a | 0x?e`).
    #[kani::proof]
    #[kani::unwind(22)]
    fn key3_disjoint_from_key2() {
        let o = any_tag();
        let (f, g, h) = (any_valid_node(), any_valid_node(), any_valid_node());
        let (f2, g2) = (any_valid_node(), any_valid_node());
        let d: u32 = kani::any(); // CacheOp discriminant
        let key2 = (uptr(f2.ptr()), uptr(g2.ptr()), uptr((d as u64) << 20));
        assert_ne!(key3(o, f, g, h), key2);
    }

    /// All tags are distinct (a duplicate tag in some package would alias two
    /// operations in the cache).
    #[kani::proof]
    #[kani::unwind(22)]
    fn tags_distinct() {
        let i: usize = kani::any();
        let j: usize = kani::any();
        kani::assume(i < TAGS.len() && j < TAGS.len() && i != j);
        assert_ne!(TAGS[i], TAGS[j]);
    }
}

/// Shared helpers for the manager-level harnesses (levels 3-5).
mod common {
    use crate::cudd::cudd_int::*;

    /// Memory budget given to `Cudd_Init`: small, so that the derived tables
    /// (death row, cache) are tiny, but large enough that no limit is hit.
    pub(super) const MAXMEM: usize = 1 << 14;

    /// A manager with `nvars` BDD variables, 8 slots per subtable (the
    /// minimum), the minimum cache, and output discarded.
    pub(super) fn small_manager(nvars: u32) -> DdManager {
        let mut dd = DdManager::init(nvars, 0, 0, 0, MAXMEM).unwrap();
        dd.out = Box::new(std::io::sink());
        dd.err = Box::new(std::io::sink());
        dd
    }

    /// Environment stub for `util_cpu_time` (the port reads `/proc/self/stat`,
    /// which the model checker cannot execute). The clock is an arbitrary
    /// value: no time limit is set, so it only feeds statistics.
    pub(super) fn stub_cpu_time() -> i64 {
        kani::any()
    }

    /// "Unreachable" stubs. CBMC's symbolic execution does not prune branches
    /// with `kani::assume` facts, so with symbolic handles it would explore
    /// table growth, rehashing, GC and reordering symbolically (unbounded
    /// loops over symbolic sizes). In the bounded scenarios of levels 3-4 these
    /// paths are unreachable; replacing them by a failing assertion keeps the
    /// proof sound: if one were reachable, verification would FAIL here.
    pub(super) fn no_resize_table(_dd: &mut DdManager, _index: i32, _amount: i32) -> bool {
        assert!(false, "ddResizeTable reached");
        false
    }
    pub(super) fn no_rehash(_dd: &mut DdManager, _i: i32) {
        assert!(false, "cuddRehash reached");
    }
    pub(super) fn no_gc(_dd: &mut DdManager, _clear_cache: i32) -> i32 {
        assert!(false, "cuddGarbageCollect reached");
        0
    }
    pub(super) fn no_cache_resize(_dd: &mut DdManager) {
        assert!(false, "cuddCacheResize reached");
    }
    pub(super) fn no_reorder(_dd: &mut DdManager, _h: crate::CuddReorderingType, _m: i32) -> i32 {
        assert!(false, "Cudd_ReduceHeap reached");
        0
    }

    /// Level of the node an edge points to (constants: `CUDD_CONST_INDEX`).
    pub(super) fn level_of(dd: &DdManager, n: DdNode) -> i32 {
        dd.cudd_i(dd.node(n).index)
    }

    /// Structural invariants of the BDD unique table, checked node by node:
    /// every stored node sits in subtable `perm[index]`, in bucket
    /// `ddHash(T, E, shift)`, has a regular then-child, `T != E`, children at
    /// deeper levels, and each collision chain is strictly decreasing in
    /// `(T, E)` (hence no duplicates). Also checks `slots == 2^(32-shift)`,
    /// the `nodelist` length, and the key/dead counts (`Cudd_CheckKeys`).
    pub(super) fn check_unique_table(dd: &DdManager) {
        let mut total_keys = 0u32;
        let mut total_dead = 0u32;
        for lvl in 0..dd.size as usize {
            let st = &dd.subtables[lvl];
            assert!(st.shift >= 1 && st.shift <= 31);
            assert_eq!(st.slots as u64, 1u64 << (32 - st.shift));
            assert_eq!(st.nodelist.len(), st.slots as usize);
            let mut keys = 0u32;
            let mut dead = 0u32;
            for pos in 0..st.slots as usize {
                let mut n = st.nodelist[pos];
                let mut prev: Option<(DdNode, DdNode)> = None;
                while !n.is_null() {
                    assert!(!n.is_complement());
                    let nd = dd.node(n);
                    assert_eq!(dd.perm[nd.index as usize] as usize, lvl);
                    assert!(!nd.t.is_complement());
                    assert_ne!(nd.t, nd.e);
                    assert!(level_of(dd, nd.t) > lvl as i32);
                    assert!(level_of(dd, nd.e) > lvl as i32);
                    assert_eq!(dd_hash(uptr(nd.t.ptr()), uptr(nd.e.ptr()), st.shift) as usize, pos);
                    if let Some(p) = prev {
                        assert!((nd.t, nd.e) < p);
                    }
                    prev = Some((nd.t, nd.e));
                    keys += 1;
                    if nd.ref_ == 0 {
                        dead += 1;
                    }
                    n = nd.next;
                }
            }
            assert_eq!(keys, st.keys);
            assert_eq!(dead, st.dead);
            total_keys += keys;
            total_dead += dead;
        }
        // The 4 constants (one, zero, +inf, -inf) live in `constants`.
        assert_eq!(dd.keys, total_keys + dd.constants.keys);
        assert_eq!(dd.dead, total_dead + dd.constants.dead);
    }
}

/// Baseline: cost of building the smallest manager (no nondeterminism).
mod baseline {
    use super::common::*;

    #[kani::proof]
    #[kani::stub(crate::util::util_cpu_time, super::common::stub_cpu_time)]
    #[kani::unwind(17)]
    fn init_manager_2vars() {
        let dd = small_manager(2);
        check_unique_table(&dd);
    }
}

/// Level 3: unique-table canonicity. A bounded sequence of `cuddUniqueInter`
/// calls with nondeterministic arguments that satisfy its preconditions
/// (`T` regular, `T != E`, children below the node's level).
mod unique {
    use super::common::*;
    use crate::cudd::cudd_int::*;

    /// Small fixed-capacity pool of regular handles (no `Vec` growth).
    pub(super) struct Pool {
        pub(super) h: [DdNode; 8],
        pub(super) len: usize,
    }

    impl Pool {
        pub(super) fn new(dd: &DdManager, nvars: u32) -> Pool {
            let mut p = Pool { h: [DdNode::NULL; 8], len: 0 };
            p.push(dd.dd_one());
            for i in 0..nvars as usize {
                p.push(dd.vars[i]);
            }
            p
        }
        pub(super) fn push(&mut self, n: DdNode) {
            self.h[self.len] = n;
            self.len += 1;
        }
        pub(super) fn pick(&self) -> DdNode {
            let i: usize = kani::any();
            kani::assume(i < self.len);
            self.h[i]
        }
    }

    /// Picks a variable index `< nvars` and calls `cuddUniqueInter` with it
    /// *as a constant* in each branch. CBMC's symbolic execution does not use
    /// `kani::assume` facts to prune branches, so a symbolic index would make
    /// it explore `ddResizeTable` (the `index >= size` branch) symbolically.
    fn unique_inter_any_index(dd: &mut DdManager, nvars: u32, t: DdNode, e: DdNode) -> (i32, Option<DdNode>) {
        let sel: u8 = kani::any();
        kani::assume((sel as u32) < nvars);
        let index: i32 = match sel {
            0 => 0,
            1 => 1,
            _ => 2,
        };
        let lvl = dd.perm[index as usize];
        kani::assume(level_of(dd, t) > lvl && level_of(dd, e) > lvl);
        let r = match sel {
            0 => dd.cudd_unique_inter(0, t, e),
            1 => dd.cudd_unique_inter(1, t, e),
            _ => dd.cudd_unique_inter(2, t, e),
        };
        (index, r)
    }

    fn canonicity<const STEPS: usize>(nvars: u32) {
        let mut dd = small_manager(nvars);
        let mut pool = Pool::new(&dd, nvars);
        let mut calls = [(0i32, DdNode::NULL, DdNode::NULL, DdNode::NULL); STEPS];
        for k in 0..STEPS {
            let t = pool.pick();
            let e = pool.pick().not_cond(kani::any());
            kani::assume(t != e);
            let (index, r) = unique_inter_any_index(&mut dd, nvars, t, e);
            // No reordering, limits or callbacks are set up: must succeed.
            assert!(r.is_some());
            let r = r.unwrap();
            assert!(!r.is_complement());
            assert_eq!(dd.node(r).index, index as u32);
            assert_eq!(dd.node(r).t, t);
            assert_eq!(dd.node(r).e, e);
            dd.cudd_ref(r);
            // (a) canonicity: equal keys <=> equal handles, also with the
            // projection functions created by Cudd_Init.
            for j in 0..k {
                let (i2, t2, e2, r2) = calls[j];
                assert_eq!((index, t, e) == (i2, t2, e2), r == r2);
            }
            for v in 0..nvars as usize {
                let one = dd.dd_one();
                assert_eq!((index as usize, t, e) == (v, one, one.not()), r == dd.vars[v]);
            }
            calls[k] = (index, t, e, r);
            pool.push(r);
        }
        // (b), (c) and table well-formedness for every stored node.
        check_unique_table(&dd);
    }

    #[kani::proof]
    #[kani::stub(crate::util::util_cpu_time, super::common::stub_cpu_time)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::dd_resize_table, super::common::no_resize_table)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_rehash, super::common::no_rehash)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_garbage_collect, super::common::no_gc)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_cache_resize, super::common::no_cache_resize)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::reduce_heap, super::common::no_reorder)]
    #[kani::unwind(17)]
    fn canonicity_2vars_1step() {
        canonicity::<1>(2);
    }

    #[kani::proof]
    #[kani::stub(crate::util::util_cpu_time, super::common::stub_cpu_time)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::dd_resize_table, super::common::no_resize_table)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_rehash, super::common::no_rehash)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_garbage_collect, super::common::no_gc)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_cache_resize, super::common::no_cache_resize)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::reduce_heap, super::common::no_reorder)]
    #[kani::unwind(17)]
    fn canonicity_2vars_2steps() {
        canonicity::<2>(2);
    }

    #[kani::proof]
    #[kani::stub(crate::util::util_cpu_time, super::common::stub_cpu_time)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::dd_resize_table, super::common::no_resize_table)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_rehash, super::common::no_rehash)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_garbage_collect, super::common::no_gc)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_cache_resize, super::common::no_cache_resize)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::reduce_heap, super::common::no_reorder)]
    #[kani::unwind(17)]
    fn canonicity_2vars_3steps() {
        canonicity::<3>(2);
    }

    #[kani::proof]
    #[kani::stub(crate::util::util_cpu_time, super::common::stub_cpu_time)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::dd_resize_table, super::common::no_resize_table)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_rehash, super::common::no_rehash)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_garbage_collect, super::common::no_gc)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_cache_resize, super::common::no_cache_resize)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::reduce_heap, super::common::no_reorder)]
    #[kani::unwind(17)]
    fn canonicity_3vars_3steps() {
        canonicity::<3>(3);
    }

    #[kani::proof]
    #[kani::stub(crate::util::util_cpu_time, super::common::stub_cpu_time)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::dd_resize_table, super::common::no_resize_table)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_rehash, super::common::no_rehash)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_garbage_collect, super::common::no_gc)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_cache_resize, super::common::no_cache_resize)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::reduce_heap, super::common::no_reorder)]
    #[kani::unwind(17)]
    fn canonicity_3vars_4steps() {
        canonicity::<4>(3);
    }
}

/// Truth tables over `n <= 3` variables: bit `k` is the value at the
/// assignment where variable `i` has value `(k >> i) & 1`.
mod tt {
    use super::common::*;
    use crate::cudd::cudd_int::*;

    /// Evaluates a BDD edge on an assignment by walking the DAG, tracking
    /// complement parity (the semantics of complement edges).
    pub(super) fn eval(dd: &DdManager, f: DdNode, k: u32) -> bool {
        let mut n = f;
        let mut c = false;
        loop {
            c ^= n.is_complement();
            let r = n.regular();
            let idx = dd.node(r).index;
            if idx == CUDD_CONST_INDEX {
                assert_eq!(r, dd.dd_one()); // BDDs only reach the one node
                return !c;
            }
            n = if (k >> idx) & 1 == 1 { dd.node(r).t } else { dd.node(r).e };
        }
    }

    /// Truth table of `f` over `nvars` variables.
    pub(super) fn table(dd: &DdManager, f: DdNode, nvars: u32) -> u32 {
        let mut t = 0u32;
        for k in 0..(1u32 << nvars) {
            if eval(dd, f, k) {
                t |= 1 << k;
            }
        }
        t
    }

    /// Reference construction of the canonical BDD of a truth table, using
    /// only `cuddUniqueInter` and the CUDD reduction rules (`T == E`, regular
    /// then-child). Variables are in the initial order (index == level).
    /// The result is referenced.
    pub(super) fn build(dd: &mut DdManager, tt: u32, nvars: u32) -> DdNode {
        build_rec(dd, tt, 0, nvars)
    }

    fn build_rec(dd: &mut DdManager, tt: u32, var: u32, nvars: u32) -> DdNode {
        if var == nvars {
            let one = dd.dd_one();
            let r = if tt & 1 == 1 { one } else { one.not() };
            dd.cudd_ref(r);
            return r;
        }
        // Split on variable `var`: assignments with bit `var` = 1 / 0.
        let (mut hi, mut lo) = (0u32, 0u32);
        for k in 0..(1u32 << (nvars - var)) {
            // k enumerates the remaining variables var..nvars-1, var lowest.
            let bit = (tt >> k) & 1;
            if k & 1 == 1 {
                hi |= bit << (k >> 1);
            } else {
                lo |= bit << (k >> 1);
            }
        }
        let t = build_rec(dd, hi, var + 1, nvars);
        let e = build_rec(dd, lo, var + 1, nvars);
        let r = if t == e {
            t
        } else if t.is_complement() {
            dd.cudd_unique_inter(var as i32, t.not(), e.not()).unwrap().not()
        } else {
            dd.cudd_unique_inter(var as i32, t, e).unwrap()
        };
        dd.cudd_ref(r);
        dd.cudd_deref(t);
        dd.cudd_deref(e);
        r
    }

    /// Nondeterministic truth table over `nvars` variables.
    pub(super) fn any_tt(nvars: u32) -> u32 {
        let t: u32 = kani::any();
        kani::assume((t as u64) < (1u64 << (1u32 << nvars)));
        t
    }

    /// Sanity harness for the reference builder: its result evaluates to the
    /// truth table it was built from (2 variables, all 16 functions).
    #[kani::proof]
    #[kani::stub(crate::util::util_cpu_time, super::common::stub_cpu_time)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::dd_resize_table, super::common::no_resize_table)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_rehash, super::common::no_rehash)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_garbage_collect, super::common::no_gc)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_cache_resize, super::common::no_cache_resize)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::reduce_heap, super::common::no_reorder)]
    #[kani::unwind(17)]
    fn build_matches_table_2vars() {
        let mut dd = small_manager(2);
        let t = any_tt(2);
        let f = build(&mut dd, t, 2);
        assert_eq!(table(&dd, f, 2), t);
    }
}

/// Level 4: functional correctness and canonicity of `Cudd_bddIte` and
/// `Cudd_bddAnd` for all Boolean functions of 2 (and 3) variables.
mod ite {
    use super::common::*;
    use super::tt::*;

    fn and_all(nvars: u32) {
        let mut dd = small_manager(nvars);
        let (tf, tg) = (any_tt(nvars), any_tt(nvars));
        let f = build(&mut dd, tf, nvars);
        let g = build(&mut dd, tg, nvars);
        let r = dd.bdd_and(f, g).unwrap();
        dd.cudd_ref(r);
        let spec = tf & tg;
        assert_eq!(table(&dd, r, nvars), spec);
        // Canonicity: the result is the very node of the reference build.
        let c = build(&mut dd, spec, nvars);
        assert_eq!(r, c);
        check_unique_table(&dd);
    }

    fn ite_all(nvars: u32) {
        let mut dd = small_manager(nvars);
        let (tf, tg, th) = (any_tt(nvars), any_tt(nvars), any_tt(nvars));
        let f = build(&mut dd, tf, nvars);
        let g = build(&mut dd, tg, nvars);
        let h = build(&mut dd, th, nvars);
        let r = dd.bdd_ite(f, g, h).unwrap();
        dd.cudd_ref(r);
        let mask = (1u32 << (1u32 << nvars)) - 1;
        let spec = ((tf & tg) | (!tf & th)) & mask;
        assert_eq!(table(&dd, r, nvars), spec);
        let c = build(&mut dd, spec, nvars);
        assert_eq!(r, c);
        check_unique_table(&dd);
    }

    #[kani::proof]
    #[kani::stub(crate::util::util_cpu_time, super::common::stub_cpu_time)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::dd_resize_table, super::common::no_resize_table)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_rehash, super::common::no_rehash)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_garbage_collect, super::common::no_gc)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_cache_resize, super::common::no_cache_resize)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::reduce_heap, super::common::no_reorder)]
    #[kani::unwind(17)]
    fn bdd_and_2vars() {
        and_all(2);
    }

    #[kani::proof]
    #[kani::stub(crate::util::util_cpu_time, super::common::stub_cpu_time)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::dd_resize_table, super::common::no_resize_table)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_rehash, super::common::no_rehash)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_garbage_collect, super::common::no_gc)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_cache_resize, super::common::no_cache_resize)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::reduce_heap, super::common::no_reorder)]
    #[kani::unwind(17)]
    fn bdd_ite_2vars() {
        ite_all(2);
    }

    #[kani::proof]
    #[kani::stub(crate::util::util_cpu_time, super::common::stub_cpu_time)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::dd_resize_table, super::common::no_resize_table)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_rehash, super::common::no_rehash)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_garbage_collect, super::common::no_gc)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_cache_resize, super::common::no_cache_resize)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::reduce_heap, super::common::no_reorder)]
    #[kani::unwind(17)]
    fn bdd_and_3vars() {
        and_all(3);
    }

    #[kani::proof]
    #[kani::stub(crate::util::util_cpu_time, super::common::stub_cpu_time)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::dd_resize_table, super::common::no_resize_table)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_rehash, super::common::no_rehash)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_garbage_collect, super::common::no_gc)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_cache_resize, super::common::no_cache_resize)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::reduce_heap, super::common::no_reorder)]
    #[kani::unwind(17)]
    fn bdd_ite_3vars() {
        ite_all(3);
    }
}

/// Level 5: reference counting and garbage collection. Live roots (and every
/// node reachable from them) survive `cuddGarbageCollect`, dead nodes are
/// swept, the key/dead counts stay right, and rebuilding afterwards gives the
/// same canonical handles.
mod refcount {
    use super::common::*;
    use super::tt::*;
    use crate::cudd::cudd_int::*;

    /// `n` (regular) is linked in its unique-table bucket.
    fn in_table(dd: &DdManager, n: DdNode) -> bool {
        let nd = dd.node(n);
        let lvl = dd.perm[nd.index as usize] as usize;
        let st = &dd.subtables[lvl];
        let pos = dd_hash(uptr(nd.t.ptr()), uptr(nd.e.ptr()), st.shift) as usize;
        let mut m = st.nodelist[pos];
        while !m.is_null() {
            if m == n {
                return true;
            }
            m = dd.node(m).next;
        }
        false
    }

    /// Every internal node reachable from `f` has `ref > 0` and is still in
    /// the unique table (i.e. it was not swept to the free list).
    fn check_reachable_live(dd: &DdManager, f: DdNode, depth: u32) {
        let r = f.regular();
        assert!(dd.node(r).ref_ > 0);
        if dd.node(r).index == CUDD_CONST_INDEX {
            return;
        }
        assert!(depth > 0);
        assert!(in_table(dd, r));
        let (t, e) = (dd.node(r).t, dd.node(r).e);
        check_reachable_live(dd, t, depth - 1);
        check_reachable_live(dd, e, depth - 1);
    }

    fn gc_safety(nvars: u32) {
        let mut dd = small_manager(nvars);
        let specs = [any_tt(nvars), any_tt(nvars), any_tt(nvars)];
        let a = build(&mut dd, specs[0], nvars);
        let b = build(&mut dd, specs[1], nvars);
        // A third root that shares structure with the first two.
        let c = dd.bdd_and(a, b).unwrap();
        dd.cudd_ref(c);
        let roots = [a, b, c];
        let specs = [specs[0], specs[1], specs[0] & specs[1]];
        let mut alive = [true; 3];
        for i in 0..3 {
            if kani::any() {
                dd.recursive_deref(roots[i]);
                alive[i] = false;
            }
        }
        let _ = dd.garbage_collect();
        assert_eq!(dd.dead, 0);
        check_unique_table(&dd);
        for i in 0..3 {
            if alive[i] {
                check_reachable_live(&dd, roots[i], nvars);
                assert_eq!(table(&dd, roots[i], nvars), specs[i]);
            }
        }
        // Allocate again (reusing freed slots): live roots are untouched and
        // canonicity still holds.
        for i in 0..3 {
            let r = build(&mut dd, specs[i], nvars);
            if alive[i] {
                assert_eq!(r, roots[i]);
            }
            assert_eq!(table(&dd, r, nvars), specs[i]);
        }
        check_unique_table(&dd);
    }

    #[kani::proof]
    #[kani::stub(crate::util::util_cpu_time, super::common::stub_cpu_time)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::dd_resize_table, super::common::no_resize_table)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_rehash, super::common::no_rehash)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_cache_resize, super::common::no_cache_resize)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::reduce_heap, super::common::no_reorder)]
    #[kani::unwind(17)]
    fn gc_safety_2vars() {
        gc_safety(2);
    }

    #[kani::proof]
    #[kani::stub(crate::util::util_cpu_time, super::common::stub_cpu_time)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::dd_resize_table, super::common::no_resize_table)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_rehash, super::common::no_rehash)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::cudd_cache_resize, super::common::no_cache_resize)]
    #[kani::stub(crate::cudd::cudd_int::DdManager::reduce_heap, super::common::no_reorder)]
    #[kani::unwind(17)]
    fn gc_safety_3vars() {
        gc_safety(3);
    }
}
