//! Functions for the computed table (port of `cuddCache.c`).
//!
//! Entries store "pseudo pointers" (`DdNode::ptr`) so that the C tagging
//! scheme for three-operand operators (tag bits stored in bits 1..3 of the
//! first two operands) carries over unchanged. They are stored as 32 bits
//! (`uptr`, the value the hash functions see anyway): the arena never holds
//! more than `DD_MAX_ARENA_NODES` nodes, so `index << 4 | tags` fits and
//! the truncation loses nothing. A 16-byte entry (C: 32 bytes) halves the
//! memory traffic of the computed table. Operations that C caches by
//! function pointer (`cuddCacheLookup2(dd, Cudd_bddAnd, ...)`) use a
//! `CacheOp` tag instead.

use std::io::Write;

use super::cudd_int::*;

/// Tags for the two- and one-operand cache functions, replacing the function
/// pointers (`DD_CTFP`, `DD_CTFP1`) that C uses as operator identifiers.
///
/// Later packages add one variant per C function they cache this way.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
    /// Value stored in the `h` field of the cache entry (the C function
    /// pointer). It is a multiple of 16, like a function address, and is never
    /// confused with a three-operand entry because those have bit 1 of `f` set.
    ///
    /// The tags are spaced `1 << 20` apart. The hash adds `h` to the
    /// pseudo-pointer `f` (`index << 4`); with tags only 16 apart, the keys
    /// `(f, op)` and `(f - 16, op + 1)` always hashed to the same slot,
    /// whatever the cache size. That made the Rust cache miss where C hits
    /// (C's function addresses are far from node addresses), and after a GC
    /// a recomputation re-creates intermediate nodes, so even `keys`/`dead`
    /// drifted from C in long ZDD runs. With this spacing such aliasing needs
    /// arena indices 65536 apart.
    #[inline(always)]
    pub(crate) fn h(self) -> u64 {
        (self as u64) << 20
    }
}

/// Port of `cuddComputeFloorLog2`: returns the floor of the logarithm to the
/// base 2 (0 for `value <= 1`).
#[doc(alias = "cuddComputeFloorLog2")]
pub(crate) fn cudd_compute_floor_log2(value: u32) -> i32 {
    let mut value = value;
    let mut floor_log = 0;
    while value > 1 {
        floor_log += 1;
        value >>= 1;
    }
    floor_log
}

impl DdManager {
    /// Port of `cuddInitCache`: initializes the computed table.
    #[doc(alias = "cuddInitCache")]
    pub(crate) fn cudd_init_cache(&mut self, cache_size: u32, max_cache_size: u32) -> i32 {
        /* Round cacheSize to largest power of 2 not greater than the requested
        ** initial cache size. */
        let log_size = cudd_compute_floor_log2(std::cmp::max(cache_size, self.slots / 2));
        let cache_size: u32 = 1u32 << log_size;
        self.tables.cache = vec![DdCache::default(); cache_size as usize];
        self.memused += (cache_size as usize + 1) * SIZEOF_DDCACHE;
        self.tables.cache_slots = cache_size;
        self.tables.cache_shift = (SIZEOF_INT * 8) as i32 - log_size;
        self.max_cache_hard = max_cache_size;
        /* If cacheSlack is non-negative, we can resize. */
        self.cache_slack = std::cmp::min(
            max_cache_size,
            DD_MAX_CACHE_TO_SLOTS_RATIO.wrapping_mul(self.slots),
        ) as i32
            - 2 * cache_size as i32;
        self.set_min_hit(DD_MIN_HIT);
        /* Initialize to avoid division by 0 and immediate resizing. */
        self.cache_misses = (cache_size as f64 * self.min_hit + 1.0) as i32 as f64;
        self.cache_misses_i = self.cache_misses as i64;
        self.cache_hits = 0.0;
        self.tot_cachehits = 0.0;
        /* The sum of cacheMisses and totCacheMisses is always correct,
        ** even though cacheMisses is larger than it should for the reasons
        ** explained above. */
        self.tot_cache_misses = -self.cache_misses;
        self.cachecollisions = 0.0;
        self.cacheinserts = 0.0;
        self.cache_last_inserts = 0.0;
        self.cachedeletions = 0.0;

        /* Initialize the cache: all entries have h == 0 and data == NULL. */
        1
    }

    /// Port of `cuddCacheInsert`: inserts a result in the cache for a function
    /// with three operands. The operator tag (see the `DD_*_TAG` constants) is
    /// stored into unused bits of the first two pointers.
    #[doc(alias = "cuddCacheInsert")]
    #[inline(always)]
    pub(crate) fn cudd_cache_insert(&mut self, op: u64, f: DdNode, g: DdNode, h: DdNode, data: DdNode) {
        let uf = uptr(f.ptr()) | (op & 0xe) as u32;
        let ug = uptr(g.ptr()) | (op >> 4) as u32;
        let uh = uptr(h.ptr());

        let posn = dd_chash2(uh, uf, ug, self.cache_shift) as usize;
        let entry = &mut self.tables.cache[posn];

        self.cachecollisions += (!entry.data.is_null()) as i32 as f64;
        self.cacheinserts += 1.0;

        entry.f = uf;
        entry.g = ug;
        entry.h = uh;
        entry.data = data;
    }

    /// Port of `cuddCacheInsert2`: inserts a result in the cache for a
    /// function with two operands.
    #[doc(alias = "cuddCacheInsert2")]
    #[inline(always)]
    pub(crate) fn cudd_cache_insert2(&mut self, op: CacheOp, f: DdNode, g: DdNode, data: DdNode) {
        let posn = dd_chash2(uptr(op.h()), uptr(f.ptr()), uptr(g.ptr()), self.cache_shift) as usize;
        let entry = &mut self.tables.cache[posn];

        if !entry.data.is_null() {
            self.cachecollisions += 1.0;
        }
        self.cacheinserts += 1.0;

        entry.f = uptr(f.ptr());
        entry.g = uptr(g.ptr());
        entry.h = uptr(op.h());
        entry.data = data;
    }

    /// Port of `cuddCacheInsert1`: inserts a result in the cache for a
    /// function with one operand.
    #[doc(alias = "cuddCacheInsert1")]
    #[inline(always)]
    pub(crate) fn cudd_cache_insert1(&mut self, op: CacheOp, f: DdNode, data: DdNode) {
        let posn = dd_chash2(uptr(op.h()), uptr(f.ptr()), uptr(f.ptr()), self.cache_shift) as usize;
        let entry = &mut self.tables.cache[posn];

        if !entry.data.is_null() {
            self.cachecollisions += 1.0;
        }
        self.cacheinserts += 1.0;

        entry.f = uptr(f.ptr());
        entry.g = uptr(f.ptr());
        entry.h = uptr(op.h());
        entry.data = data;
    }

    /// Cache miss bookkeeping shared by all lookup functions: decide whether
    /// to resize.
    #[inline(always)]
    fn cache_miss(&mut self) {
        self.cache_misses += 1.0;
        self.cache_misses_i = self.cache_misses_i.wrapping_add(1);
        if self.cache_slack >= 0 && self.cache_hits > self.cache_misses * self.min_hit {
            self.cudd_cache_resize();
        }
    }

    /// Port of `cuddCacheLookup`: looks up in the cache for the result of op
    /// applied to f, g, and h. Returns the result if found; `None` otherwise.
    #[doc(alias = "cuddCacheLookup")]
    #[inline(always)]
    pub(crate) fn cudd_cache_lookup(&mut self, op: u64, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
        let uf = uptr(f.ptr()) | (op & 0xe) as u32;
        let ug = uptr(g.ptr()) | (op >> 4) as u32;
        let uh = uptr(h.ptr());

        let posn = dd_chash2(uh, uf, ug, self.cache_shift) as usize;
        let en = self.cache[posn];
        if !en.data.is_null() && en.f == uf && en.g == ug && en.h == uh {
            let data = en.data.regular();
            self.cache_hits += 1.0;
            if self.nodes[data.idx()].ref_ == 0 {
                self.cudd_reclaim(data);
            }
            return Some(en.data);
        }

        /* Cache miss: decide whether to resize. */
        self.cache_miss();
        None
    }

    /// Port of `cuddCacheLookupZdd`: like [`DdManager::cudd_cache_lookup`] for
    /// ZDDs (reclaims with `cuddReclaimZdd`).
    #[doc(alias = "cuddCacheLookupZdd")]
    #[inline(always)]
    pub(crate) fn cudd_cache_lookup_zdd(&mut self, op: u64, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
        let uf = uptr(f.ptr()) | (op & 0xe) as u32;
        let ug = uptr(g.ptr()) | (op >> 4) as u32;
        let uh = uptr(h.ptr());

        let posn = dd_chash2(uh, uf, ug, self.cache_shift) as usize;
        let en = self.cache[posn];
        if !en.data.is_null() && en.f == uf && en.g == ug && en.h == uh {
            let data = en.data.regular();
            self.cache_hits += 1.0;
            if self.nodes[data.idx()].ref_ == 0 {
                self.cudd_reclaim_zdd(data);
            }
            return Some(en.data);
        }

        /* Cache miss: decide whether to resize. */
        self.cache_miss();
        None
    }

    /// Port of `cuddCacheLookup2`: looks up in the cache for the result of op
    /// applied to f and g.
    #[doc(alias = "cuddCacheLookup2")]
    #[inline(always)]
    pub(crate) fn cudd_cache_lookup2(&mut self, op: CacheOp, f: DdNode, g: DdNode) -> Option<DdNode> {
        let posn = dd_chash2(uptr(op.h()), uptr(f.ptr()), uptr(g.ptr()), self.cache_shift) as usize;
        let en = self.cache[posn];
        if !en.data.is_null() && en.f == uptr(f.ptr()) && en.g == uptr(g.ptr()) && en.h == uptr(op.h()) {
            let data = en.data.regular();
            self.cache_hits += 1.0;
            if self.nodes[data.idx()].ref_ == 0 {
                self.cudd_reclaim(data);
            }
            return Some(en.data);
        }

        /* Cache miss: decide whether to resize. */
        self.cache_miss();
        None
    }

    /// Port of `cuddCacheLookup1`: looks up in the cache for the result of op
    /// applied to f.
    #[doc(alias = "cuddCacheLookup1")]
    #[inline(always)]
    pub(crate) fn cudd_cache_lookup1(&mut self, op: CacheOp, f: DdNode) -> Option<DdNode> {
        let posn = dd_chash2(uptr(op.h()), uptr(f.ptr()), uptr(f.ptr()), self.cache_shift) as usize;
        let en = self.cache[posn];
        if !en.data.is_null() && en.f == uptr(f.ptr()) && en.h == uptr(op.h()) {
            let data = en.data.regular();
            self.cache_hits += 1.0;
            if self.nodes[data.idx()].ref_ == 0 {
                self.cudd_reclaim(data);
            }
            return Some(en.data);
        }

        /* Cache miss: decide whether to resize. */
        self.cache_miss();
        None
    }

    /// Port of `cuddCacheLookup2Zdd`.
    ///
    /// Deviation: an entry holding `DD_NON_CONSTANT` (stored by
    /// `Cudd_zddDiffConst`) is returned without the reclaim test. C evaluates
    /// `Cudd_Regular(DD_NON_CONSTANT)->ref`, a NULL dereference that crashes
    /// (verified against the C library); here it would reclaim the sentinel.
    #[doc(alias = "cuddCacheLookup2Zdd")]
    #[inline(always)]
    pub(crate) fn cudd_cache_lookup2_zdd(&mut self, op: CacheOp, f: DdNode, g: DdNode) -> Option<DdNode> {
        let posn = dd_chash2(uptr(op.h()), uptr(f.ptr()), uptr(g.ptr()), self.cache_shift) as usize;
        let en = self.cache[posn];
        if !en.data.is_null() && en.f == uptr(f.ptr()) && en.g == uptr(g.ptr()) && en.h == uptr(op.h()) {
            let data = en.data.regular();
            self.cache_hits += 1.0;
            if !data.is_null() && self.nodes[data.idx()].ref_ == 0 {
                self.cudd_reclaim_zdd(data);
            }
            return Some(en.data);
        }

        /* Cache miss: decide whether to resize. */
        self.cache_miss();
        None
    }

    /// Port of `cuddCacheLookup1Zdd`.
    #[doc(alias = "cuddCacheLookup1Zdd")]
    #[inline(always)]
    pub(crate) fn cudd_cache_lookup1_zdd(&mut self, op: CacheOp, f: DdNode) -> Option<DdNode> {
        let posn = dd_chash2(uptr(op.h()), uptr(f.ptr()), uptr(f.ptr()), self.cache_shift) as usize;
        let en = self.cache[posn];
        if !en.data.is_null() && en.f == uptr(f.ptr()) && en.h == uptr(op.h()) {
            let data = en.data.regular();
            self.cache_hits += 1.0;
            if self.nodes[data.idx()].ref_ == 0 {
                self.cudd_reclaim_zdd(data);
            }
            return Some(en.data);
        }

        /* Cache miss: decide whether to resize. */
        self.cache_miss();
        None
    }

    /// Port of `cuddConstantLookup`: looks up in the cache for the result of
    /// op applied to f, g, and h. Assumes that the calling procedure (e.g.,
    /// `Cudd_bddIteConstant`) is only interested in whether the result is
    /// constant or not; does not reclaim.
    #[doc(alias = "cuddConstantLookup")]
    #[inline(always)]
    pub(crate) fn cudd_constant_lookup(&mut self, op: u64, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
        let uf = uptr(f.ptr()) | (op & 0xe) as u32;
        let ug = uptr(g.ptr()) | (op >> 4) as u32;
        let uh = uptr(h.ptr());

        let posn = dd_chash2(uh, uf, ug, self.cache_shift) as usize;
        let en = self.cache[posn];

        /* We do not reclaim here because the result should not be
         * referenced, but only tested for being a constant.
         */
        if !en.data.is_null() && en.f == uf && en.g == ug && en.h == uh {
            self.cache_hits += 1.0;
            return Some(en.data);
        }

        /* Cache miss: decide whether to resize. */
        self.cache_miss();
        None
    }

    /// Port of `cuddCacheProfile`: computes and prints a profile of the cache
    /// usage (the version compiled without `DD_CACHE_PROFILE`).
    #[doc(alias = "cuddCacheProfile")]
    ///
    /// Public because C applications include cuddInt.h for it (testcudd.c).
    pub fn cudd_cache_profile(&mut self, fp: &mut dyn Write) -> i32 {
        let slots = self.cache_slots as usize;
        let mut nzeroes = 0;
        for i in 0..slots {
            nzeroes += (self.cache[i].h == 0) as i32;
        }
        let ex_used = 100.0
            * (1.0 - (-(self.cacheinserts - self.cache_last_inserts) / slots as f64).exp());
        let r = writeln!(
            fp,
            "Cache used slots = {}% (expected {}%)",
            crate::util::cfmt::fmt_f(100.0 - nzeroes as f64 * 100.0 / slots as f64, 2),
            crate::util::cfmt::fmt_f(ex_used, 2)
        );
        if r.is_err() {
            return 0;
        }
        1
    }

    /// Port of `cuddCacheResize`: resizes the cache (doubling its size).
    #[doc(alias = "cuddCacheResize")]
    pub(crate) fn cudd_cache_resize(&mut self) {
        let oldslots = self.cache_slots;
        self.tables.cache_slots = oldslots << 1;
        let slots = self.cache_slots;

        let oldcache = std::mem::replace(&mut self.tables.cache, vec![DdCache::default(); slots as usize]);

        self.tables.cache_shift -= 1;
        let shift = self.cache_shift;
        self.memused += (slots - oldslots) as usize * SIZEOF_DDCACHE;
        self.cache_slack -= slots as i32; /* need these many slots to double again */

        /* Copy from old cache to new one. */
        let mut moved = 0;
        for old in oldcache.iter() {
            if !old.data.is_null() {
                let posn = dd_chash2(old.h, old.f, old.g, shift) as usize;
                self.tables.cache[posn] = *old;
                moved += 1;
            }
        }

        /* Reinitialize measurements so as to avoid division by 0 and
        ** immediate resizing.
        */
        let offset = (slots as f64 * self.min_hit + 1.0) as i32 as f64;
        self.tot_cache_misses += self.cache_misses - offset;
        self.cache_misses = offset;
        self.cache_misses_i = offset as i64;
        self.tot_cachehits += self.cache_hits;
        self.cache_hits = 0.0;
        self.cache_last_inserts = self.cacheinserts - moved as f64;
    }

    /// Clears the result of every computed-table slot, highest slot first:
    /// what testcudd.c's `-c` option does through cuddInt.h
    /// (`for (i = dd->cacheSlots - 1; i >= 0; i--) dd->cache[i].data = NULL;`).
    /// Unlike `cuddCacheFlush` it updates no statistics.
    #[doc(hidden)]
    pub fn testcudd_clear_cache_data(&mut self) {
        for i in (0..self.cache_slots as usize).rev() {
            self.tables.cache[i].data = DdNode::NULL;
        }
    }

    /// Port of `cuddCacheFlush`: flushes the cache.
    #[doc(alias = "cuddCacheFlush")]
    pub(crate) fn cudd_cache_flush(&mut self) {
        let mut deletions = 0.0;
        for c in self.tables.cache.iter_mut() {
            deletions += (!c.data.is_null()) as i32 as f64;
            c.data = DdNode::NULL;
        }
        self.cachedeletions += deletions;
        self.cache_last_inserts = self.cacheinserts;
    }
}
