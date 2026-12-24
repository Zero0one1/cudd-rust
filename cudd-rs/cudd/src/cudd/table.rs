//! Unique table management (port of `cuddTable.c`).
//!
//! Memory management differs from C only in mechanism: nodes live in the arena
//! `DdManager::nodes`, which grows in chunks of `DD_MEM_CHUNK` nodes exactly
//! when C would allocate a new chunk, and the free list is rebuilt after garbage
//! collection in the same order as C's sorted free list (newest chunk first,
//! increasing address within a chunk). Allocation failures cannot be observed
//! in safe Rust (the process aborts); the out-of-memory recovery branch of
//! `cuddAllocNode` is taken when the arena reaches its size limit
//! (`DD_MAX_ARENA_NODES`), the other ones are kept only where they matter for
//! bookkeeping.

use super::cudd_h::*;
use super::cudd_int::*;
use super::port_util::util_cpu_time;

/// Computes `ddHash` of a constant value (`hack` union in C: low word, high word).
#[inline(always)]
fn const_hash(value: f64, shift: i32) -> u32 {
    let b = value.to_bits();
    dd_hash(b as u32, (b >> 32) as u32, shift)
}

/// Insertion point in a collision list: `None` is the bucket head
/// (`&nodelist[pos]`), `Some(n)` is `&(n->next)`.
type PrevP = Option<DdNode>;

/// `Cudd_Prime`: returns the next prime >= p.
#[doc(alias = "Cudd_Prime")]
pub fn cudd_prime(p: u32) -> u32 {
    let mut p = p.wrapping_sub(1);
    loop {
        p = p.wrapping_add(1);
        let mut pn;
        if p & 1 != 0 {
            pn = true;
            let mut i: u32 = 3;
            while i.wrapping_mul(i) <= p {
                if p % i == 0 {
                    pn = false;
                    break;
                }
                i += 2;
            }
        } else {
            pn = false;
        }
        if pn {
            break;
        }
    }
    p
}

/// `cuddComputeFloorLog2` is in cache.rs in C; re-exported here for brevity.
use super::cache::cudd_compute_floor_log2;

impl DdManager {
    /// Port of `Cudd_Reserve`: expands the manager without creating variables.
    ///
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "Cudd_Reserve")]
    pub fn reserve(&mut self, amount: i32) -> i32 {
        let current_size = self.size;
        if amount < 0 {
            return 0;
        }
        if current_size.checked_add(amount).is_none() {
            /* overflow */
            return 0;
        }
        if amount <= self.max_size - self.size {
            return 1;
        }
        self.dd_resize_table(-1, amount) as i32
    }

    /*-----------------------------------------------------------------------*/
    /* Internal functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddAllocNode`: fast storage allocation for nodes in the table.
    ///
    /// Returns a new node if successful; `None` if memory is full (or a limit
    /// has been exceeded).
    #[doc(alias = "cuddAllocNode")]
    #[inline]
    pub(crate) fn cudd_alloc_node(&mut self) -> Option<DdNode> {
        if self.next_free.is_null() && !self.cudd_alloc_node_refill() {
            return None;
        }
        self.allocated += 1.0;
        let node = self.next_free;
        self.tables.next_free = self.nodes[node.idx()].next;
        Some(node)
    }

    /// The "free list is empty" branch of `cuddAllocNode`, kept out of line
    /// so that the common path stays small. Returns false where C returns
    /// `NULL`.
    #[cold]
    #[inline(never)]
    fn cudd_alloc_node_refill(&mut self) -> bool {
        /* free list is empty */
        /* Check for exceeded limits. */
        if self.termination_requested() {
            self.error_code = CuddErrorType::Termination;
            return false;
        }
        if self.time_limit_expired() {
            self.error_code = CuddErrorType::TimeoutExpired;
            return false;
        }
        if (self.keys.wrapping_sub(self.dead))
            .wrapping_add(self.keys_z.wrapping_sub(self.dead_z))
            > self.max_live
        {
            self.error_code = CuddErrorType::TooManyNodes;
            return false;
        }
        if !self.stash || self.memused > self.maxmemhard {
            let _ = self.cudd_garbage_collect(1);
        }
        if self.next_free.is_null() {
            if self.memused > self.maxmemhard {
                self.error_code = CuddErrorType::MaxMemExceeded;
                return false;
            }
            /* Try to allocate a new block. A Rust allocation cannot fail
            ** (the process aborts), but the arena has a hard size limit
            ** (DD_MAX_ARENA_NODES); reaching it takes C's path for a failed
            ** ALLOC, including the calls of the out-of-memory handlers that
            ** MMalloc makes. */
            let size = SIZEOF_DDNODE * (DD_MEM_CHUNK + 1);
            let mut mem = self.arena_has_room();
            if !mem {
                (self.out_of_mem_callback)(size);
                /* No more memory: Try collecting garbage. If this succeeds,
                ** we end up with mem still NULL, but unique->nextFree !=
                ** NULL. */
                if self.cudd_garbage_collect(1) == 0 {
                    /* Last resort: Free the memory stashed away, if there
                    ** any. If this succeeeds, mem != NULL and
                    ** unique->nextFree still NULL. */
                    if self.stash {
                        self.tables.stash = false;
                        /* Inhibit resizing of tables. */
                        self.cudd_slow_table_growth();
                        /* Now try again. */
                        mem = self.arena_has_room();
                        if !mem {
                            (super::api::mm_out_of_memory_handler())(size);
                        }
                    }
                    if !mem {
                        /* Out of luck. Call the default handler to do
                        ** whatever it specifies for a failed malloc. If this
                        ** handler returns, then set error code and return. */
                        (super::api::mm_out_of_memory_handler())(size);
                        self.error_code = CuddErrorType::MemoryOut;
                        return false;
                    }
                }
            }
            if !mem {
                return true;
            }
            /* successful allocation; slice memory */
            self.slice_new_chunk();
        }
        true
    }

    /// Appends a block of `DD_MEM_CHUNK` nodes to the arena and makes it the
    /// free list (the successful-`ALLOC` branch of `cuddAllocNode` and
    /// `cuddDynamicAllocNode`). The caller checked [`Self::arena_has_room`].
    pub(crate) fn slice_new_chunk(&mut self) {
        self.memused += (DD_MEM_CHUNK + 1) * SIZEOF_DDNODE;
        let start = self.nodes.len();
        self.tables.nodes.extend((1..=DD_MEM_CHUNK).map(|i| DdNodeData {
            index: 0,
            ref_: 0,
            next: if i < DD_MEM_CHUNK { DdNode::from_idx(start + i) } else { DdNode::NULL },
            t: DdNode::NULL,
            e: DdNode::NULL,
        }));
        self.tables.memory_list.push(start as u32);
        self.tables.next_free = DdNode::from_idx(start);
    }

    /// True if one more chunk of `DD_MEM_CHUNK` nodes fits in the arena
    /// (stands for a successful `ALLOC` of a node block).
    #[inline]
    pub(crate) fn arena_has_room(&self) -> bool {
        self.nodes.len() + DD_MEM_CHUNK <= self.max_arena_nodes
    }

    /// Port of `cuddInitTable`: creates and initializes the unique table.
    #[doc(alias = "cuddInitTable")]
    pub(crate) fn cudd_init_table(
        num_vars: u32,
        num_vars_z: u32,
        num_slots: u32,
        loose_up_to: u32,
    ) -> DdManager {
        let max_size = std::cmp::max(DD_DEFAULT_RESIZE, num_vars as i32);
        let max_size_z = std::cmp::max(DD_DEFAULT_RESIZE, num_vars_z as i32);

        /* Adjust the requested number of slots to a power of 2. */
        let mut slots: u32 = 8;
        while slots < num_slots {
            slots <<= 1;
        }
        let shift = (SIZEOF_INT * 8) as i32 - cudd_compute_floor_log2(slots);

        let total_slots = (num_vars + num_vars_z + 1).wrapping_mul(slots);

        let mut subtables: Vec<DdSubtable> = Vec::with_capacity(max_size as usize);
        subtables.resize_with(max_size as usize, DdSubtable::default);
        let mut subtable_z: Vec<DdSubtable> = Vec::with_capacity(max_size_z as usize);
        subtable_z.resize_with(max_size_z as usize, DdSubtable::default);
        let mut perm = vec![0i32; max_size as usize];
        let mut invperm = vec![0i32; max_size as usize];
        let mut perm_z = vec![0i32; max_size_z as usize];
        let mut invperm_z = vec![0i32; max_size_z as usize];
        let stack = vec![DdNode::NULL; std::cmp::max(max_size, max_size_z) as usize + 1];

        let death_row_depth: i32 = 1i32 << cudd_compute_floor_log2(loose_up_to >> 2);
        let death_row = vec![DdNode::NULL; death_row_depth as usize];

        for i in 0..num_vars as usize {
            let st = &mut subtables[i];
            st.slots = slots;
            st.shift = shift;
            st.keys = 0;
            st.dead = 0;
            st.next = i as u32;
            st.max_keys = slots * DD_MAX_SUBTABLE_DENSITY;
            st.bind_var = 0;
            st.var_type = CuddVariableType::PrimaryInput;
            st.pair_index = 0;
            st.var_handled = 0;
            st.var_to_be_grouped = CuddLazyGroupType::LazyNone;
            st.nodelist = vec![DdNode::NULL; slots as usize]; /* sentinel */
            perm[i] = i as i32;
            invperm[i] = i as i32;
        }
        for i in 0..num_vars_z as usize {
            let st = &mut subtable_z[i];
            st.slots = slots;
            st.shift = shift;
            st.keys = 0;
            st.dead = 0;
            st.next = i as u32;
            st.max_keys = slots * DD_MAX_SUBTABLE_DENSITY;
            st.nodelist = vec![DdNode::NULL; slots as usize];
            perm_z[i] = i as i32;
            invperm_z[i] = i as i32;
        }
        let constants = DdSubtable {
            nodelist: vec![DdNode::NULL; slots as usize],
            shift,
            slots,
            keys: 0,
            max_keys: slots * DD_MAX_SUBTABLE_DENSITY,
            dead: 0,
            next: 0,
            bind_var: 0,
            var_type: CuddVariableType::PrimaryInput,
            pair_index: 0,
            var_handled: 0,
            var_to_be_grouped: CuddLazyGroupType::LazyNone,
        };

        let mut memused = SIZEOF_DDMANAGER
            + (max_size + max_size_z) as usize * (SIZEOF_DDSUBTABLE + 2 * SIZEOF_INT)
            + (num_vars as usize + 1) * slots as usize * SIZEOF_PTR
            + (std::cmp::max(max_size, max_size_z) as usize + 1) * SIZEOF_PTR;
        memused += death_row_depth as usize * SIZEOF_PTR;

        DdManager {
            #[cfg(any(test, feature = "fault-injection"))]
            fault_cut: false,
            #[cfg(any(test, feature = "fault-injection"))]
            fault_spec_calls: Default::default(),
            tables: Tables {
                nodes: vec![DdNodeData::default()],
                one: DdNode::NULL,
                zero: DdNode::NULL,
                plusinfinity: DdNode::NULL,
                minusinfinity: DdNode::NULL,
                cache: Vec::new(),
                cache_slots: 0,
                cache_shift: 0,
                size: num_vars as i32,
                size_z: num_vars_z as i32,
                max_size,
                max_size_z,
                subtables,
                subtable_z,
                constants,
                slots: total_slots,
                keys: 0,
                keys_z: 0,
                dead: 0,
                dead_z: 0,
                perm,
                perm_z,
                invperm,
                invperm_z,
                vars: Vec::new(),
                univ: None,
                isolated: 0,
                linear_size: 0,
                interact: Vec::new(),
                linear: Vec::new(),
                memory_list: Vec::new(),
                next_free: DdNode::NULL,
                stash: false,
                death_row,
                death_row_depth,
                next_dead: 0,
                dead_mask: (death_row_depth - 1) as u32,
            },
            /* Slot 0: the sentinel (index 0, ref 0, children NULL). */
            background: DdNode::NULL,
            cache_misses: 0.0,
            cache_hits: 0.0,
            min_hit: 0.0,
            cache_slack: 0,
            max_cache_hard: 0,
            max_live: !0u32, /* very large number */
            min_dead: (DD_GC_FRAC_HI * total_slots as f64) as u32,
            gc_enabled: 1,
            gc_frac: DD_GC_FRAC_HI,
            loose_up_to,
            init_slots: slots,
            stack,
            allocated: 0.0,
            reclaimed: 0.0,
            map: None,
            original_size: 0,
            epsilon: DD_EPSILON,
            /* Initialize fields concerned with automatic dynamic reordering. */
            reordered: 0,
            reorderings: 0,
            max_reorderings: !0u32,
            sift_max_var: DD_SIFT_MAX_VAR,
            sift_max_swap: DD_SIFT_MAX_SWAPS,
            dd_total_number_swapping: 0,
            zdd_total_number_swapping: 0,
            reord_cycle: 0, /* do not use alternate threshold */
            max_growth: DD_MAX_REORDER_GROWTH,
            max_growth_alt: 2.0 * DD_MAX_REORDER_GROWTH,
            auto_dyn: 0,   /* initially disabled */
            auto_dyn_z: 0, /* initially disabled */
            auto_method: CuddReorderingType::Sift,
            auto_method_z: CuddReorderingType::Sift,
            realign: 0,   /* initially disabled */
            realign_z: 0, /* initially disabled */
            next_dyn: DD_FIRST_REORDER,
            count_dead: !0u32,
            mtr: crate::mtr::MtrArena::new(),
            tree: None,
            tree_z: None,
            groupcheck: CuddAggregationType::GroupCheck7,
            recomb: DD_DEFAULT_RECOMB,
            symmviolation: 0,
            arcviolation: 0,
            population_size: 0,
            number_xovers: 0,
            randomize_order: 0,
            local_caches: Vec::new(),
            hooks: None,
            pre_gc_hook: Vec::new(),
            post_gc_hook: Vec::new(),
            pre_reordering_hook: Vec::new(),
            post_reordering_hook: Vec::new(),
            out: Box::new(std::io::stdout()),
            err: Box::new(std::io::stderr()),
            error_code: CuddErrorType::NoError,
            start_time: util_cpu_time(),
            time_limit: !0u64,
            termination_callback: None,
            out_of_mem_callback: super::util::cudd_out_of_mem,
            timeout_handler: None,
            timeout_handler_gen: 0,
            memused,
            maxmem: 0,
            maxmemhard: !0usize,
            garbage_collections: 0,
            gc_time: 0,
            reord_time: 0,
            tot_cachehits: 0.0,
            tot_cache_misses: 0.0,
            cachecollisions: 0.0,
            cacheinserts: 0.0,
            cache_last_inserts: 0.0,
            cachedeletions: 0.0,
            peak_live_nodes: 0,
            cudd_rand: 0,
            cudd_rand2: 0,
            shuffle_select: 0,
            shuffle_table: [0; STAB_SIZE],
            max_arena_nodes: DD_MAX_ARENA_NODES,
            cache_misses_i: 0,
        }
    }

    /// Port of `cuddGarbageCollect`: performs garbage collection on the BDD
    /// and ZDD unique tables.
    ///
    /// If `clear_cache` is 0, the cache is not cleared. Returns the total
    /// number of deleted nodes.
    #[doc(alias = "cuddGarbageCollect")]
    pub(crate) fn cudd_garbage_collect(&mut self, clear_cache: i32) -> i32 {
        if self.time_limit_expired() {
            self.error_code = CuddErrorType::TimeoutExpired;
            return 0;
        }

        self.cudd_clear_death_row();

        if self.run_hooks(CuddHookType::PreGcHook, "DD", 0) == 0 {
            return 0;
        }

        if self.dead.wrapping_add(self.dead_z) == 0 {
            if self.run_hooks(CuddHookType::PostGcHook, "DD", 0) == 0 {
                return 0;
            }
            return 0;
        }

        /* If many nodes are being reclaimed, we want to resize the tables
        ** more aggressively, to reduce the frequency of garbage collection.
        */
        if clear_cache != 0
            && self.gc_frac == DD_GC_FRAC_LO
            && self.slots <= self.loose_up_to
            && self.stash
        {
            self.min_dead = (DD_GC_FRAC_HI * self.slots as f64) as u32;
            self.gc_frac = DD_GC_FRAC_HI;
            return 0;
        }

        let local_time = util_cpu_time();

        self.garbage_collections += 1;

        /* Remove references to garbage collected nodes from the cache. */
        if clear_cache != 0 {
            let nodes = &self.tables.nodes;
            let mut deletions = 0.0;
            for c in self.tables.cache.iter_mut() {
                if !c.data.is_null() {
                    let fr = nodes[(cudd_clean(c.f as u64) >> 4) as usize].ref_;
                    let gr = nodes[(cudd_clean(c.g as u64) >> 4) as usize].ref_;
                    if fr == 0
                        || gr == 0
                        || ((c.f & 0x2) != 0 && nodes[DdNode::from_ptr(c.h as u64).idx()].ref_ == 0)
                        || (c.data != DD_NON_CONSTANT && nodes[c.data.idx()].ref_ == 0)
                    {
                        c.data = DdNode::NULL;
                        deletions += 1.0;
                    }
                }
            }
            self.cachedeletions += deletions;
            self.cudd_local_cache_clear_dead();
        }

        /* Now return dead nodes to free list. Count them for sanity check. */
        let mut total_deleted: i32 = 0;

        for i in 0..self.size as usize {
            if self.subtables[i].dead == 0 {
                continue;
            }
            let deleted = Self::gc_sweep_list(&mut self.tables.nodes, &mut self.tables.subtables[i].nodelist);
            if deleted as u32 != self.subtables[i].dead {
                self.dd_report_ref_mess(i as i32, "cuddGarbageCollect");
            }
            total_deleted += deleted;
            self.tables.subtables[i].keys -= deleted as u32;
            self.tables.subtables[i].dead = 0;
        }
        if self.constants.dead != 0 {
            let deleted = Self::gc_sweep_list(&mut self.tables.nodes, &mut self.tables.constants.nodelist);
            if deleted as u32 != self.constants.dead {
                self.dd_report_ref_mess(CUDD_CONST_INDEX as i32, "cuddGarbageCollect");
            }
            total_deleted += deleted;
            self.tables.constants.keys -= deleted as u32;
            self.tables.constants.dead = 0;
        }
        if total_deleted as u32 != self.dead {
            self.dd_report_ref_mess(-1, "cuddGarbageCollect");
        }
        self.tables.keys -= total_deleted as u32;
        self.tables.dead = 0;

        let mut total_deleted_z: i32 = 0;

        for i in 0..self.size_z as usize {
            if self.subtable_z[i].dead == 0 {
                continue;
            }
            let deleted = Self::gc_sweep_list(&mut self.tables.nodes, &mut self.tables.subtable_z[i].nodelist);
            if deleted as u32 != self.subtable_z[i].dead {
                self.dd_report_ref_mess(i as i32, "cuddGarbageCollect");
            }
            total_deleted_z += deleted;
            self.tables.subtable_z[i].keys -= deleted as u32;
            self.tables.subtable_z[i].dead = 0;
        }

        /* No need to examine the constant table for ZDDs. */
        if total_deleted_z as u32 != self.dead_z {
            self.dd_report_ref_mess(-1, "cuddGarbageCollect");
        }
        self.tables.keys_z -= total_deleted_z as u32;
        self.tables.dead_z = 0;

        /* Rebuild the (sorted) free list: all nodes with ref == 0, scanning the
        ** memory chunks from the most recent one, in increasing address order
        ** within each chunk. */
        let mut sentry = DdNode::NULL;
        for &start in self.tables.memory_list.iter().rev() {
            let start = start as usize;
            for k in 0..DD_MEM_CHUNK {
                let n = start + k;
                if self.nodes[n].ref_ == 0 {
                    let h = DdNode::from_idx(n);
                    if sentry.is_null() {
                        self.tables.next_free = h;
                    } else {
                        self.tables.nodes[sentry.idx()].next = h;
                    }
                    sentry = h;
                }
            }
        }
        if !sentry.is_null() {
            self.tables.nodes[sentry.idx()].next = DdNode::NULL;
        }

        self.gc_time += util_cpu_time().wrapping_sub(local_time);
        #[cfg(any(test, feature = "fault-injection"))]
        self.fault_spec_point_inside();

        if self.run_hooks(CuddHookType::PostGcHook, "DD", 0) == 0 {
            return 0;
        }

        total_deleted + total_deleted_z
    }

    /// Removes the dead nodes from all the collision lists of one subtable
    /// (inner loop of `cuddGarbageCollect`). Returns the number of deleted
    /// nodes. Works for both sentinel- and NULL-terminated lists because the
    /// sentinel is slot 0.
    fn gc_sweep_list(nodes: &mut [DdNodeData], nodelist: &mut [DdNode]) -> i32 {
        let mut deleted = 0;
        for slot in nodelist.iter_mut() {
            let mut last: PrevP = None;
            let mut node = *slot;
            while !node.is_null() {
                let next = nodes[node.idx()].next;
                if nodes[node.idx()].ref_ == 0 {
                    deleted += 1;
                } else {
                    match last {
                        None => *slot = node,
                        Some(l) => nodes[l.idx()].next = node,
                    }
                    last = Some(node);
                }
                node = next;
            }
            match last {
                None => *slot = DdNode::NULL,
                Some(l) => nodes[l.idx()].next = DdNode::NULL,
            }
        }
        deleted
    }

    /// Port of `cuddZddGetNode`: wrapper for `cuddUniqueInterZdd` that applies
    /// the ZDD reduction rule.
    #[doc(alias = "cuddZddGetNode")]
    pub(crate) fn cudd_zdd_get_node(&mut self, id: i32, t: DdNode, e: DdNode) -> Option<DdNode> {
        if t == self.dd_zero() {
            return Some(e);
        }
        self.cudd_unique_inter_zdd(id, t, e)
    }

    /// Port of `cuddZddGetNodeIVO`: wrapper for `cuddUniqueInterZdd` that is
    /// independent of variable ordering (IVO).
    ///
    /// This function does not require parameter index to precede the indices
    /// of the top nodes of g and h in the variable order. Returns a pointer
    /// to the result node under normal conditions; `None` if reordering
    /// occurred or memory was exhausted.
    #[doc(alias = "cuddZddGetNodeIVO")]
    pub(crate) fn cudd_zdd_get_node_ivo(&mut self, index: i32, g: DdNode, h: DdNode) -> Option<DdNode> {
        let zdd_one = self.dd_one();
        let zdd_zero = self.dd_zero();

        let f = self.cudd_unique_inter_zdd(index, zdd_one, zdd_zero)?;
        self.cudd_ref(f);
        let t = match self.cudd_zdd_product(f, g) {
            Some(t) => t,
            None => {
                self.recursive_deref_zdd(f);
                return None;
            }
        };
        self.cudd_ref(t);
        self.recursive_deref_zdd(f);
        let r = match self.cudd_zdd_union(t, h) {
            Some(r) => r,
            None => {
                self.recursive_deref_zdd(t);
                return None;
            }
        };
        self.cudd_ref(r);
        self.recursive_deref_zdd(t);

        self.cudd_deref(r);
        Some(r)
    }

    /// Walks a sorted (BDD/ADD) collision list to the insertion point for
    /// `(t, e)`: the two `while` loops of `cuddUniqueInter`.
    #[inline(always)]
    fn find_insertion_point(&self, level: usize, pos: usize, t: DdNode, e: DdNode) -> (PrevP, DdNode) {
        let nodes = &self.nodes;
        let mut previous: PrevP = None;
        let mut looking = self.subtables[level].nodelist[pos];
        while t < nodes[looking.idx()].t {
            previous = Some(looking);
            looking = nodes[looking.idx()].next;
        }
        while t == nodes[looking.idx()].t && e < nodes[looking.idx()].e {
            previous = Some(looking);
            looking = nodes[looking.idx()].next;
        }
        (previous, looking)
    }

    /// Port of `cuddUniqueInter`: checks the unique table for the existence of
    /// an internal node; if it does not exist, it creates a new one.
    ///
    /// Does not modify the reference count of whatever is returned. A newly
    /// created internal node comes back with a reference count 0. Returns
    /// `None` if memory is exhausted, if a termination request was detected,
    /// if a timeout expired, or if reordering took place.
    #[doc(alias = "cuddUniqueInter")]
    ///
    /// Public because C applications include cuddInt.h for it (testcudd.c).
    pub fn cudd_unique_inter(&mut self, index: i32, t: DdNode, e: DdNode) -> Option<DdNode> {
        debug_assert_eq!(self.cache_misses_i, self.cache_misses as i64);
        if 0x1ffffi64 & self.cache_misses_i == 0 && self.unique_inter_give_up() {
            return None;
        }
        if index >= self.size && !self.unique_inter_resize(index) {
            return None;
        }

        let level = self.perm[index as usize] as usize;

        let mut pos = dd_hash(uptr(t.ptr()), uptr(e.ptr()), self.subtables[level].shift) as usize;
        let (mut previous, looking) = self.find_insertion_point(level, pos, t, e);
        if t == self.nodes[looking.idx()].t && e == self.nodes[looking.idx()].e {
            if self.nodes[looking.idx()].ref_ == 0 {
                self.cudd_reclaim(looking);
            }
            return Some(looking);
        }

        /* countDead is 0 if deads should be counted and ~0 if they should not. */
        if self.auto_dyn != 0
            && self.keys.wrapping_sub(self.dead & self.count_dead) >= self.next_dyn
            && self.max_reorderings > 0
        {
            self.unique_inter_reorder();
            return None;
        }

        if self.subtables[level].keys > self.subtables[level].max_keys {
            if !self.unique_inter_make_room(level) {
                return None;
            }
            /* Update pointer to insertion point. In the case of rehashing,
            ** the slot may have changed. In the case of garbage collection,
            ** the predecessor may have been dead. */
            pos = dd_hash(uptr(t.ptr()), uptr(e.ptr()), self.subtables[level].shift) as usize;
            previous = self.find_insertion_point(level, pos, t, e).0;
        }

        let gc_number = self.garbage_collections;
        let looking = self.cudd_alloc_node()?;
        self.tables.keys += 1;
        self.tables.subtables[level].keys += 1;

        if gc_number != self.garbage_collections {
            pos = dd_hash(uptr(t.ptr()), uptr(e.ptr()), self.subtables[level].shift) as usize;
            previous = self.find_insertion_point(level, pos, t, e).0;
        }
        let head = match previous {
            None => self.subtables[level].nodelist[pos],
            Some(p) => self.nodes[p.idx()].next,
        };
        {
            let n = &mut self.tables.nodes[looking.idx()];
            n.index = index as u32;
            n.t = t;
            n.e = e;
            n.next = head;
        }
        match previous {
            None => self.tables.subtables[level].nodelist[pos] = looking,
            Some(p) => self.tables.nodes[p.idx()].next = looking,
        }
        self.cudd_ref(t); /* we know T is a regular pointer */
        self.cudd_ref(e);

        Some(looking)
    }

    /* Out-of-line slow paths of `cuddUniqueInter`. They are the C code
    ** verbatim, split off so that the lookup path stays small. */

    /// The periodic termination / time-limit check of `cuddUniqueInter`.
    /// Returns true (after setting the error code) if C returns `NULL`.
    #[cold]
    #[inline(never)]
    fn unique_inter_give_up(&mut self) -> bool {
        if self.termination_requested() {
            self.error_code = CuddErrorType::Termination;
            return true;
        }
        if self.time_limit_expired() {
            self.error_code = CuddErrorType::TimeoutExpired;
            return true;
        }
        false
    }

    /// `index >= unique->size` in `cuddUniqueInter`: grows the table.
    /// Returns false if C returns `NULL`.
    #[cold]
    #[inline(never)]
    fn unique_inter_resize(&mut self, index: i32) -> bool {
        let amount = std::cmp::max(DD_DEFAULT_RESIZE, self.size / 20);
        self.dd_resize_table(index, amount)
    }

    /// The dynamic reordering branch of `cuddUniqueInter` (the caller then
    /// returns `NULL`).
    #[cold]
    #[inline(never)]
    fn unique_inter_reorder(&mut self) {
        let retval = self.reduce_heap(self.auto_method, 10); /* 10 = whatever */
        self.max_reorderings = self.max_reorderings.wrapping_sub(1);
        if retval == 0 {
            self.reordered = 2;
        } else if self.termination_requested() {
            self.error_code = CuddErrorType::Termination;
            self.reordered = 0;
        } else {
            let cpu_time = if self.time_limit != u64::MAX { util_cpu_time() } else { 0 };
            if self.time_limit != u64::MAX && cpu_time.wrapping_sub(self.start_time) > self.time_limit {
                self.error_code = CuddErrorType::TimeoutExpired;
                self.reordered = 0;
            } else if self.time_limit != u64::MAX
                && self.time_limit - (cpu_time.wrapping_sub(self.start_time)) < self.reord_time
            {
                /* If the remaining time is less than the time spent on
                 * reordering so far, we disable reordering.  */
                self.auto_dyn = 0;
            }
        }
    }

    /// The "subtable is full" branch of `cuddUniqueInter`: garbage collects
    /// or rehashes. Returns false if C returns `NULL`.
    #[cold]
    #[inline(never)]
    fn unique_inter_make_room(&mut self, level: usize) -> bool {
        if self.gc_enabled != 0
            && ((self.dead > self.min_dead)
                || ((self.dead > self.min_dead / 2)
                    && (self.subtables[level].dead as f64 > self.subtables[level].keys as f64 * 0.95)))
        {
            /* too many dead */
            if self.termination_requested() {
                self.error_code = CuddErrorType::Termination;
                return false;
            }
            if self.time_limit_expired() {
                self.error_code = CuddErrorType::TimeoutExpired;
                return false;
            }
            let _ = self.cudd_garbage_collect(1);
        } else {
            self.cudd_rehash(level as i32);
        }
        true
    }

    /// Port of `cuddUniqueInterIVO`: wrapper for `cuddUniqueInter` that is
    /// independent of variable ordering.
    #[doc(alias = "cuddUniqueInterIVO")]
    pub(crate) fn cudd_unique_inter_ivo(&mut self, index: i32, t: DdNode, e: DdNode) -> Option<DdNode> {
        let one = self.dd_one();
        let v = self.cudd_unique_inter(index, one, one.not())?;
        /* Since v is a projection function, we can skip the call to cuddRef. */
        self.cudd_bdd_ite_recur(v, t, e)
    }

    /// Port of `cuddUniqueInterZdd`: checks the unique table for the existence
    /// of an internal ZDD node; if it does not exist, it creates a new one.
    #[doc(alias = "cuddUniqueInterZdd")]
    pub(crate) fn cudd_unique_inter_zdd(&mut self, index: i32, t: DdNode, e: DdNode) -> Option<DdNode> {
        debug_assert_eq!(self.cache_misses_i, self.cache_misses as i64);
        if 0x1ffffi64 & self.cache_misses_i == 0 && self.unique_inter_give_up() {
            return None;
        }
        if index >= self.size_z && !self.unique_inter_zdd_resize(index) {
            return None;
        }

        let level = self.perm_z[index as usize] as usize;

        if self.subtable_z[level].keys > self.subtable_z[level].max_keys {
            if !self.unique_inter_zdd_make_room(level) {
                return None;
            }
        }

        let st = &self.subtable_z[level];
        let pos = dd_hash(uptr(t.ptr()), uptr(e.ptr()), st.shift) as usize;
        let mut looking = st.nodelist[pos];

        while !looking.is_null() {
            let n = &self.nodes[looking.idx()];
            if n.t == t && n.e == e {
                if n.ref_ == 0 {
                    self.cudd_reclaim_zdd(looking);
                }
                return Some(looking);
            }
            looking = n.next;
        }

        /* countDead is 0 if deads should be counted and ~0 if they should not. */
        if self.auto_dyn_z != 0
            && self.keys_z.wrapping_sub(self.dead_z & self.count_dead) >= self.next_dyn
        {
            self.unique_inter_zdd_reorder();
            return None;
        }

        self.tables.keys_z += 1;
        self.tables.subtable_z[level].keys += 1;

        let looking = self.cudd_alloc_node()?;
        let head = self.subtable_z[level].nodelist[pos];
        {
            let n = &mut self.tables.nodes[looking.idx()];
            n.index = index as u32;
            n.t = t;
            n.e = e;
            n.next = head;
        }
        self.tables.subtable_z[level].nodelist[pos] = looking;
        self.cudd_ref(t);
        self.cudd_ref(e);

        Some(looking)
    }

    /* Out-of-line slow paths of `cuddUniqueInterZdd`, the C code verbatim
    ** (the periodic termination / time-limit check is shared with
    ** `cuddUniqueInter`: `unique_inter_give_up`). */

    /// `index >= unique->sizeZ` in `cuddUniqueInterZdd`. Returns false if C
    /// returns `NULL`.
    #[cold]
    #[inline(never)]
    fn unique_inter_zdd_resize(&mut self, index: i32) -> bool {
        self.cudd_resize_table_zdd(index)
    }

    /// The "subtable is full" branch of `cuddUniqueInterZdd`: garbage
    /// collects or rehashes. Returns false if C returns `NULL`.
    #[cold]
    #[inline(never)]
    fn unique_inter_zdd_make_room(&mut self, level: usize) -> bool {
        if self.gc_enabled != 0
            && ((self.dead_z > self.min_dead)
                || (10u32.wrapping_mul(self.subtable_z[level].dead) > 9u32.wrapping_mul(self.subtable_z[level].keys)))
        {
            /* too many dead */
            if self.termination_requested() {
                self.error_code = CuddErrorType::Termination;
                return false;
            }
            if self.time_limit_expired() {
                self.error_code = CuddErrorType::TimeoutExpired;
                return false;
            }
            let _ = self.cudd_garbage_collect(1);
        } else {
            self.dd_rehash_zdd(level as i32);
        }
        true
    }

    /// The dynamic reordering branch of `cuddUniqueInterZdd` (the caller
    /// then returns `NULL`).
    #[cold]
    #[inline(never)]
    fn unique_inter_zdd_reorder(&mut self) {
        let retval = self.zdd_reduce_heap(self.auto_method_z, 10); /* 10 = whatever */
        if retval == 0 {
            self.reordered = 2;
        } else if self.termination_requested() {
            self.error_code = CuddErrorType::Termination;
            self.reordered = 0;
        } else if self.time_limit_expired() {
            self.error_code = CuddErrorType::TimeoutExpired;
            self.reordered = 0;
        }
    }

    /// Port of `cuddUniqueConst`: checks the unique table for the existence of
    /// a constant node; if it does not exist, it creates a new one.
    #[doc(alias = "cuddUniqueConst")]
    pub(crate) fn cudd_unique_const(&mut self, value: f64) -> Option<DdNode> {
        let mut value = value;
        if self.constants.keys > self.constants.max_keys {
            if self.gc_enabled != 0
                && ((self.dead > self.min_dead)
                    || (10u32.wrapping_mul(self.constants.dead)
                        > 9u32.wrapping_mul(self.constants.keys)))
            {
                /* too many dead */
                if self.termination_requested() {
                    self.error_code = CuddErrorType::Termination;
                    return None;
                }
                if self.time_limit_expired() {
                    self.error_code = CuddErrorType::TimeoutExpired;
                    return None;
                }
                let _ = self.cudd_garbage_collect(1);
            } else {
                self.cudd_rehash(CUDD_CONST_INDEX as i32);
            }
        }

        /* cuddAdjust(value) is a no-op with IEEE 754 arithmetic. */

        if value.abs() < self.epsilon {
            value = 0.0;
        }

        let pos = const_hash(value, self.constants.shift) as usize;
        let mut looking = self.constants.nodelist[pos];

        /* Here we compare values both for equality and for difference less
         * than epsilon. The first comparison is required when values are
         * infinite, since Infinity - Infinity is NaN and NaN < X is 0 for
         * every X.
         */
        while !looking.is_null() {
            let n = &self.nodes[looking.idx()];
            let v = n.value();
            if v == value || dd_equal_val(v, value, self.epsilon) {
                if n.ref_ == 0 {
                    self.cudd_reclaim(looking);
                }
                return Some(looking);
            }
            looking = n.next;
        }

        self.tables.keys += 1;
        self.tables.constants.keys += 1;

        let looking = self.cudd_alloc_node()?;
        let head = self.constants.nodelist[pos];
        {
            let n = &mut self.tables.nodes[looking.idx()];
            n.index = CUDD_CONST_INDEX;
            n.set_value(value);
            n.next = head;
        }
        self.tables.constants.nodelist[pos] = looking;

        Some(looking)
    }

    /// Port of `cuddRehash`: doubles the size of a unique subtable and
    /// rehashes its contents.
    #[doc(alias = "cuddRehash")]
    pub(crate) fn cudd_rehash(&mut self, i: i32) {
        if self.gc_frac == DD_GC_FRAC_HI && self.slots > self.loose_up_to {
            self.gc_frac = DD_GC_FRAC_LO;
            self.min_dead = (DD_GC_FRAC_LO * self.slots as f64) as u32;
        }

        if self.gc_frac != DD_GC_FRAC_MIN && self.memused > self.maxmem {
            self.gc_frac = DD_GC_FRAC_MIN;
            self.min_dead = (DD_GC_FRAC_MIN * self.slots as f64) as u32;
            self.cudd_shrink_death_row();
            if self.cudd_garbage_collect(1) > 0 {
                return;
            }
        }

        let slots;
        let oldslots;
        if i != CUDD_CONST_INDEX as i32 {
            let iu = i as usize;
            oldslots = self.subtables[iu].slots;
            let oldshift = self.subtables[iu].shift;
            let oldnodelist = std::mem::take(&mut self.tables.subtables[iu].nodelist);

            /* Compute the new size of the subtable. */
            slots = oldslots << 1;
            let shift = oldshift - 1;

            let mut nodelist = vec![DdNode::NULL; slots as usize];

            /* Move the nodes from the old table to the new table.
            ** This code depends on the type of hash function.
            ** It assumes that the effect of doubling the size of the table
            ** is to retain one more bit of the 32-bit hash value.
            ** The additional bit is the LSB. */
            /* `even_p`/`odd_p` are C's `evenP`/`oddP`: the last node of
            ** each new list, `NULL` while it still points at the bucket
            ** head (a node in a list is never `NULL`). */
            let nodes = &mut self.tables.nodes[..];
            for (&head, pair) in oldnodelist[..oldslots as usize].iter().zip(nodelist.chunks_exact_mut(2)) {
                let mut node = head;
                let mut even_p = DdNode::NULL;
                let mut odd_p = DdNode::NULL;
                while !node.is_null() {
                    let nd = &nodes[node.idx()];
                    let next = nd.next;
                    let pos = dd_hash(uptr(nd.t.ptr()), uptr(nd.e.ptr()), shift);
                    if pos & 1 != 0 {
                        if odd_p.is_null() {
                            pair[1] = node;
                        } else {
                            nodes[odd_p.idx()].next = node;
                        }
                        odd_p = node;
                    } else {
                        if even_p.is_null() {
                            pair[0] = node;
                        } else {
                            nodes[even_p.idx()].next = node;
                        }
                        even_p = node;
                    }
                    node = next;
                }
                /* Lists end in NULL (the sentinel); empty buckets are
                ** already NULL. */
                if !even_p.is_null() {
                    nodes[even_p.idx()].next = DdNode::NULL;
                }
                if !odd_p.is_null() {
                    nodes[odd_p.idx()].next = DdNode::NULL;
                }
            }
            let st = &mut self.tables.subtables[iu];
            st.nodelist = nodelist;
            st.slots = slots;
            st.shift = shift;
            st.max_keys = slots * DD_MAX_SUBTABLE_DENSITY;
        } else {
            oldslots = self.constants.slots;
            let oldshift = self.constants.shift;
            let oldnodelist = std::mem::take(&mut self.tables.constants.nodelist);

            /* The constant subtable is never subjected to reordering.
            ** Therefore, when it is resized, it is because it has just
            ** reached the maximum load. We can safely just double the size,
            ** with no need for the loop we use for the other tables.
            */
            slots = oldslots << 1;
            let shift = oldshift - 1;
            let mut nodelist = vec![DdNode::NULL; slots as usize];
            for j in 0..oldslots as usize {
                let mut node = oldnodelist[j];
                while !node.is_null() {
                    let next = self.nodes[node.idx()].next;
                    let pos = const_hash(self.nodes[node.idx()].value(), shift) as usize;
                    self.tables.nodes[node.idx()].next = nodelist[pos];
                    nodelist[pos] = node;
                    node = next;
                }
            }
            self.tables.constants.slots = slots;
            self.tables.constants.shift = shift;
            self.tables.constants.max_keys = slots * DD_MAX_SUBTABLE_DENSITY;
            self.tables.constants.nodelist = nodelist;
        }

        /* Update global data */
        self.memused = self
            .memused
            .wrapping_add(((slots - oldslots) as usize).wrapping_mul(SIZEOF_PTR));
        self.tables.slots = self.slots.wrapping_add(slots - oldslots);
        self.dd_fix_limits();
    }

    /// Port of `cuddShrinkSubtable`: halves the size of a subtable.
    #[doc(alias = "cuddShrinkSubtable")]
    pub(crate) fn cudd_shrink_subtable(&mut self, i: i32) {
        let iu = i as usize;
        let oldnodelist = std::mem::take(&mut self.tables.subtables[iu].nodelist);
        let oldslots = self.subtables[iu].slots;
        let slots = oldslots >> 1;
        let mut nodelist = vec![DdNode::NULL; slots as usize];
        self.tables.subtables[iu].slots = slots;
        self.tables.subtables[iu].shift += 1;
        self.tables.subtables[iu].max_keys = slots * DD_MAX_SUBTABLE_DENSITY;

        let shift = self.subtables[iu].shift;
        for j in 0..oldslots as usize {
            let mut node = oldnodelist[j];
            while !node.is_null() {
                let next = self.nodes[node.idx()].next;
                let t = self.nodes[node.idx()].t;
                let e = self.nodes[node.idx()].e;
                let posn = dd_hash(uptr(t.ptr()), uptr(e.ptr()), shift) as usize;
                let mut previous: PrevP = None;
                let mut looking = nodelist[posn];
                while t < self.nodes[looking.idx()].t {
                    previous = Some(looking);
                    looking = self.nodes[looking.idx()].next;
                }
                while t == self.nodes[looking.idx()].t && e < self.nodes[looking.idx()].e {
                    previous = Some(looking);
                    looking = self.nodes[looking.idx()].next;
                }
                self.tables.nodes[node.idx()].next = looking;
                match previous {
                    None => nodelist[posn] = node,
                    Some(p) => self.tables.nodes[p.idx()].next = node,
                }
                node = next;
            }
        }
        self.tables.subtables[iu].nodelist = nodelist;

        self.memused = (self.memused as i64
            + (slots as i64 - oldslots as i64) * SIZEOF_PTR as i64) as usize;
        self.tables.slots = self.slots.wrapping_add(slots).wrapping_sub(oldslots);
        self.min_dead = (self.gc_frac * self.slots as f64) as u32;
        self.cache_slack = std::cmp::min(
            self.max_cache_hard,
            DD_MAX_CACHE_TO_SLOTS_RATIO.wrapping_mul(self.slots),
        ) as i32
            - 2 * self.cache_slots as i32;
    }

    /// Initializes subtable fields for a fresh BDD/ADD subtable.
    fn init_new_subtable(st: &mut DdSubtable, num_slots: u32, level: usize) {
        st.slots = num_slots;
        st.shift = (SIZEOF_INT * 8) as i32 - cudd_compute_floor_log2(num_slots);
        st.keys = 0;
        st.max_keys = num_slots * DD_MAX_SUBTABLE_DENSITY;
        st.dead = 0;
        st.next = level as u32;
        st.bind_var = 0;
        st.var_type = CuddVariableType::PrimaryInput;
        st.pair_index = 0;
        st.var_handled = 0;
        st.var_to_be_grouped = CuddLazyGroupType::LazyNone;
        st.nodelist = vec![DdNode::NULL; num_slots as usize];
    }

    /// Copies all fields of subtable `from` into `to` (moving the nodelist),
    /// as done by the shifting loops of `cuddInsertSubtables`.
    fn move_subtable(subtables: &mut [DdSubtable], from: usize, to: usize) {
        let nodelist = std::mem::take(&mut subtables[from].nodelist);
        let src = subtables[from].clone();
        let dst = &mut subtables[to];
        dst.slots = src.slots;
        dst.shift = src.shift;
        dst.keys = src.keys;
        dst.max_keys = src.max_keys;
        dst.dead = src.dead;
        dst.next = to as u32;
        dst.nodelist = nodelist;
        dst.bind_var = src.bind_var;
        dst.var_type = src.var_type;
        dst.pair_index = src.pair_index;
        dst.var_handled = src.var_handled;
        dst.var_to_be_grouped = src.var_to_be_grouped;
    }

    /// Port of `cuddInsertSubtables`: inserts `n` new subtables in a unique
    /// table at `level`. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "cuddInsertSubtables")]
    pub(crate) fn cudd_insert_subtables(&mut self, n: i32, level: i32) -> i32 {
        let num_slots = self.init_slots;
        let oldsize = self.size;
        let nu = n as usize;
        let levelu = level as usize;
        /* Easy case: there is still room in the current table. */
        if oldsize + n <= self.max_size {
            /* Shift the tables at and below level. */
            let mut i = oldsize - 1;
            while i >= level {
                let iu = i as usize;
                Self::move_subtable(&mut self.tables.subtables, iu, iu + nu);
                let index = self.invperm[iu];
                self.tables.invperm[iu + nu] = index;
                self.tables.perm[index as usize] += n;
                i -= 1;
            }
            /* Create new subtables. */
            for i in 0..nu {
                Self::init_new_subtable(&mut self.tables.subtables[levelu + i], num_slots, levelu + i);
                self.tables.perm[oldsize as usize + i] = level + i as i32;
                self.tables.invperm[levelu + i] = oldsize + i as i32;
            }
            if let Some(map) = self.map.as_mut() {
                for i in 0..nu {
                    map[oldsize as usize + i] = oldsize + i as i32;
                }
            }
        } else {
            /* The current table is too small: we need to allocate a new,
            ** larger one; move all old subtables, and initialize the new
            ** subtables.
            */
            let newsize = oldsize + n + DD_DEFAULT_RESIZE;
            if self.map.is_some() {
                self.memused += (newsize - self.max_size) as usize * SIZEOF_INT;
            }
            self.memused += (newsize - self.max_size) as usize
                * ((num_slots as usize + 1) * SIZEOF_PTR + 2 * SIZEOF_INT + SIZEOF_DDSUBTABLE);
            let mut newsubtables: Vec<DdSubtable> = Vec::with_capacity(newsize as usize);
            newsubtables.resize_with(newsize as usize, DdSubtable::default);
            let mut newvars = vec![DdNode::NULL; newsize as usize];
            let mut newperm = vec![0i32; newsize as usize];
            let mut newinvperm = vec![0i32; newsize as usize];
            /* Copy levels before insertion points from old tables. */
            for i in 0..levelu {
                newsubtables[i] = std::mem::take(&mut self.tables.subtables[i]);
                newsubtables[i].next = i as u32;
                newvars[i] = self.vars[i];
                newperm[i] = self.perm[i];
                newinvperm[i] = self.invperm[i];
            }
            /* Finish initializing permutation for new table to old one. */
            for i in levelu..oldsize as usize {
                newperm[i] = self.perm[i];
            }
            /* Initialize new levels. */
            for i in levelu..levelu + nu {
                Self::init_new_subtable(&mut newsubtables[i], num_slots, i);
                newperm[oldsize as usize + i - levelu] = i as i32;
                newinvperm[i] = oldsize + i as i32 - level;
            }
            /* Copy the old tables for levels past the insertion point. */
            for i in levelu..oldsize as usize {
                newsubtables[i + nu] = std::mem::take(&mut self.tables.subtables[i]);
                newsubtables[i + nu].next = (i + nu) as u32;
                newvars[i] = self.vars[i];
                let index = self.invperm[i];
                newinvperm[i + nu] = index;
                newperm[index as usize] += n;
            }
            /* Update the map. */
            if let Some(map) = self.map.as_mut() {
                let mut newmap = vec![0i32; newsize as usize];
                newmap[..oldsize as usize].copy_from_slice(&map[..oldsize as usize]);
                for (i, m) in newmap.iter_mut().enumerate().take((oldsize + n) as usize).skip(oldsize as usize) {
                    *m = i as i32;
                }
                *map = newmap;
            }
            /* Install the new tables and free the old ones. */
            self.tables.subtables = newsubtables;
            self.tables.max_size = newsize;
            self.tables.vars = newvars;
            self.tables.perm = newperm;
            self.tables.invperm = newinvperm;
            /* Update the stack for iterative procedures. */
            if newsize > self.max_size_z {
                self.stack = vec![DdNode::NULL; newsize as usize + 1];
                self.memused += (newsize - std::cmp::max(self.max_size, self.max_size_z)) as usize
                    * SIZEOF_PTR;
            }
        }
        /* Update manager parameters to account for the new subtables. */
        self.tables.slots = self.slots.wrapping_add(n as u32 * num_slots);
        self.dd_fix_limits();
        self.tables.size += n;

        /* Now that the table is in a coherent state, create the new
        ** projection functions. We need to temporarily disable reordering,
        ** because we cannot reorder without projection functions in place.
        **/
        let one = self.one;
        let zero = one.not();

        let reorder_save = self.auto_dyn;
        self.auto_dyn = 0;
        for i in oldsize..oldsize + n {
            let iu = i as usize;
            match self.cudd_unique_inter(i, one, zero) {
                Some(v) => {
                    self.tables.vars[iu] = v;
                    self.cudd_ref(v);
                }
                None => {
                    self.auto_dyn = reorder_save;
                    /* Shift everything back so table remains coherent. */
                    for j in oldsize as usize..iu {
                        let v = self.vars[j];
                        self.iter_deref_bdd(v);
                        self.cudd_dealloc_node(v);
                        self.tables.vars[j] = DdNode::NULL;
                    }
                    for j in levelu..oldsize as usize {
                        let nodelist = std::mem::take(&mut self.tables.subtables[j + nu].nodelist);
                        let src = self.subtables[j + nu].clone();
                        let dst = &mut self.tables.subtables[j];
                        dst.slots = src.slots;
                        dst.shift = src.shift;
                        dst.keys = src.keys;
                        dst.max_keys = src.max_keys;
                        dst.dead = src.dead;
                        dst.next = j as u32;
                        dst.nodelist = nodelist;
                        dst.bind_var = src.bind_var;
                        dst.var_type = src.var_type;
                        dst.pair_index = src.pair_index;
                        dst.var_handled = src.var_handled;
                        dst.var_to_be_grouped = src.var_to_be_grouped;
                        let index = self.invperm[j + nu];
                        self.tables.invperm[j] = index;
                        self.tables.perm[index as usize] -= n;
                    }
                    self.tables.size = oldsize;
                    self.tables.slots = self.slots.wrapping_sub(n as u32 * num_slots);
                    self.dd_fix_limits();
                    let _ = self.debug_check();
                    return 0;
                }
            }
        }
        if let Some(tree) = self.tree {
            let index0 = self.invperm[0] as u32;
            let t = &mut self.mtr[tree];
            t.size = t.size.wrapping_add(n as u32);
            t.index = index0;
            self.dd_patch_tree(Some(tree));
        }
        self.auto_dyn = reorder_save;

        1
    }

    /// Port of `cuddDestroySubtables`: destroys the `n` most recently created
    /// subtables in a unique table. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "cuddDestroySubtables")]
    ///
    /// Public because C applications include cuddInt.h for it (testcudd.c).
    pub fn cudd_destroy_subtables(&mut self, n: i32) -> i32 {
        /* Sanity check and set up. */
        if n <= 0 {
            return 0;
        }
        let n = if n > self.size { self.size } else { n };

        let first_index = self.size - n;
        let last_index = self.size;

        /* Check for nodes labeled by the variables being destroyed
        ** that may still be in use.  It is allowed to destroy a variable
        ** only if there are no such nodes. Also, find the lowest level
        ** among the variables being destroyed. This will make further
        ** processing more efficient.
        */
        let mut lowest_level = self.size;
        for index in first_index..last_index {
            let level = self.perm[index as usize];
            if level < lowest_level {
                lowest_level = level;
            }
            let st = &self.subtables[level as usize];
            if st.keys.wrapping_sub(st.dead) != 1 {
                return 0;
            }
            /* The projection function should be isolated. If the ref count
            ** is 1, everything is OK. If the ref count is saturated, then
            ** we need to make sure that there are no nodes pointing to it.
            ** As for the external references, we assume the application is
            ** responsible for them.
            */
            let v = self.vars[index as usize];
            if self.nodes[v.idx()].ref_ != 1 {
                if self.nodes[v.idx()].ref_ != DD_MAXREF {
                    return 0;
                }
                let found = self.cudd_find_parent(v);
                if found {
                    return 0;
                } else {
                    self.tables.nodes[v.idx()].ref_ = 1;
                }
            }
            self.recursive_deref(v);
        }

        /* Collect garbage, because we cannot afford having dead nodes pointing
        ** to the dead nodes in the subtables being destroyed.
        */
        let _ = self.cudd_garbage_collect(1);

        /* Here we know we can destroy our subtables. */
        for index in first_index..last_index {
            let level = self.perm[index as usize] as usize;
            let slots = self.subtables[level].slots;
            self.tables.subtables[level].nodelist = Vec::new();
            self.memused -= SIZEOF_PTR * slots as usize;
            self.tables.slots -= slots;
            self.tables.dead -= self.subtables[level].dead;
        }

        /* Here all subtables to be destroyed have their keys field == 0 and
        ** their hash tables have been freed.
        ** We now scan the subtables from level lowestLevel + 1 to level size - 1,
        ** shifting the subtables as required. We keep a running count of
        ** how many subtables have been moved, so that we know by how many
        ** positions each subtable should be shifted.
        */
        let mut shift = 1;
        for level in (lowest_level + 1)..self.size {
            let lu = level as usize;
            if self.subtables[lu].keys == 0 {
                shift += 1;
                continue;
            }
            let newlevel = (level - shift) as usize;
            let nodelist = std::mem::take(&mut self.tables.subtables[lu].nodelist);
            let src = self.subtables[lu].clone();
            let dst = &mut self.tables.subtables[newlevel];
            dst.slots = src.slots;
            dst.shift = src.shift;
            dst.keys = src.keys;
            dst.max_keys = src.max_keys;
            dst.dead = src.dead;
            dst.next = newlevel as u32;
            dst.nodelist = nodelist;
            let index = self.invperm[lu];
            self.tables.perm[index as usize] = newlevel as i32;
            self.tables.invperm[newlevel] = index;
            let dst = &mut self.tables.subtables[newlevel];
            dst.bind_var = src.bind_var;
            dst.var_type = src.var_type;
            dst.pair_index = src.pair_index;
            dst.var_handled = src.var_handled;
            dst.var_to_be_grouped = src.var_to_be_grouped;
        }
        /* Destroy the map. If a surviving variable is
        ** mapped to a dying variable, and the map were used again,
        ** an out-of-bounds access to unique->vars would result. */
        if self.map.is_some() {
            self.cudd_cache_flush();
            self.map = None;
        }

        self.min_dead = (self.gc_frac * self.slots as f64) as u32;
        self.tables.size -= n;

        1
    }

    /// Port of `cuddResizeTableZdd`: increases the number of ZDD subtables in
    /// a unique table so that it meets or exceeds `index`. Returns true if
    /// successful.
    #[doc(alias = "cuddResizeTableZdd")]
    pub(crate) fn cudd_resize_table_zdd(&mut self, index: i32) -> bool {
        let num_slots = self.init_slots;
        let oldsize = self.size_z;
        /* Easy case: there is still room in the current table. */
        if index < self.max_size_z {
            for i in oldsize..=index {
                let iu = i as usize;
                let st = &mut self.tables.subtable_z[iu];
                st.slots = num_slots;
                st.shift = (SIZEOF_INT * 8) as i32 - cudd_compute_floor_log2(num_slots);
                st.keys = 0;
                st.max_keys = num_slots * DD_MAX_SUBTABLE_DENSITY;
                st.dead = 0;
                st.next = iu as u32;
                st.nodelist = vec![DdNode::NULL; num_slots as usize];
                self.tables.perm_z[iu] = i;
                self.tables.invperm_z[iu] = i;
            }
        } else {
            /* The current table is too small: we need to allocate a new,
            ** larger one; move all old subtables, and initialize the new
            ** subtables up to index included.
            */
            let newsize = index + DD_DEFAULT_RESIZE;
            self.memused += (newsize - self.max_size_z) as usize
                * ((num_slots as usize + 1) * SIZEOF_PTR + 2 * SIZEOF_INT + SIZEOF_DDSUBTABLE);
            if newsize > self.max_size {
                self.stack = vec![DdNode::NULL; newsize as usize + 1];
                self.memused += (newsize - std::cmp::max(self.max_size, self.max_size_z)) as usize
                    * SIZEOF_PTR;
            }
            self.tables.subtable_z.resize_with(newsize as usize, DdSubtable::default);
            self.tables.perm_z.resize(newsize as usize, 0);
            self.tables.invperm_z.resize(newsize as usize, 0);
            for i in 0..oldsize as usize {
                self.tables.subtable_z[i].next = i as u32;
            }
            for i in oldsize..=index {
                let iu = i as usize;
                let st = &mut self.tables.subtable_z[iu];
                st.slots = num_slots;
                st.shift = (SIZEOF_INT * 8) as i32 - cudd_compute_floor_log2(num_slots);
                st.keys = 0;
                st.max_keys = num_slots * DD_MAX_SUBTABLE_DENSITY;
                st.dead = 0;
                st.next = iu as u32;
                st.nodelist = vec![DdNode::NULL; num_slots as usize];
                self.tables.perm_z[iu] = i;
                self.tables.invperm_z[iu] = i;
            }
            self.tables.max_size_z = newsize;
        }
        self.tables.slots = self
            .slots
            .wrapping_add(((index + 1 - self.size_z) as u32).wrapping_mul(num_slots));
        self.dd_fix_limits();
        self.tables.size_z = index + 1;

        /* Now that the table is in a coherent state, update the ZDD
        ** universe. We need to temporarily disable reordering,
        ** because we cannot reorder without universe in place.
        */
        let reorder_save = self.auto_dyn_z;
        self.auto_dyn_z = 0;
        self.cudd_zdd_free_univ();
        if self.cudd_zdd_init_univ() == 0 {
            self.auto_dyn_z = reorder_save;
            return false;
        }
        self.auto_dyn_z = reorder_save;

        true
    }

    /// Port of `cuddSlowTableGrowth`: adjusts parameters of a table to slow
    /// down its growth.
    #[doc(alias = "cuddSlowTableGrowth")]
    pub(crate) fn cudd_slow_table_growth(&mut self) {
        self.max_cache_hard = self.cache_slots.wrapping_sub(1);
        self.cache_slack = -((self.cache_slots + 1) as i32);
        for i in 0..self.size as usize {
            self.tables.subtables[i].max_keys <<= 2;
        }
        self.gc_frac = DD_GC_FRAC_MIN;
        self.min_dead = (DD_GC_FRAC_MIN * self.slots as f64) as u32;
        self.cudd_shrink_death_row();
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `ddRehashZdd`: rehashes a ZDD unique subtable.
    #[doc(alias = "ddRehashZdd")]
    fn dd_rehash_zdd(&mut self, i: i32) {
        if self.slots > self.loose_up_to {
            self.min_dead = (DD_GC_FRAC_LO * self.slots as f64) as u32;
            self.gc_frac = DD_GC_FRAC_LO;
        }

        assert!(i != CUDD_MAXINDEX as i32);
        let iu = i as usize;
        let oldslots = self.subtable_z[iu].slots;
        let oldshift = self.subtable_z[iu].shift;
        let oldnodelist = std::mem::take(&mut self.tables.subtable_z[iu].nodelist);

        /* Compute the new size of the subtable. Normally, we just
        ** double.  However, after reordering, a table may be severely
        ** overloaded. Therefore, we iterate. */
        let mut slots = oldslots;
        let mut shift = oldshift;
        loop {
            slots <<= 1;
            shift -= 1;
            if slots.wrapping_mul(DD_MAX_SUBTABLE_DENSITY) >= self.subtable_z[iu].keys {
                break;
            }
        }

        let mut nodelist = vec![DdNode::NULL; slots as usize];
        for j in 0..oldslots as usize {
            let mut node = oldnodelist[j];
            while !node.is_null() {
                let next = self.nodes[node.idx()].next;
                let pos = dd_hash(
                    uptr(self.nodes[node.idx()].t.ptr()),
                    uptr(self.nodes[node.idx()].e.ptr()),
                    shift,
                ) as usize;
                self.tables.nodes[node.idx()].next = nodelist[pos];
                nodelist[pos] = node;
                node = next;
            }
        }
        let st = &mut self.tables.subtable_z[iu];
        st.nodelist = nodelist;
        st.slots = slots;
        st.shift = shift;
        st.max_keys = slots * DD_MAX_SUBTABLE_DENSITY;

        /* Update global data. */
        self.memused += (slots - oldslots) as usize * SIZEOF_PTR;
        self.tables.slots = self.slots.wrapping_add(slots - oldslots);
        self.dd_fix_limits();
    }

    /// Port of `ddResizeTable`: increases the number of subtables in a unique
    /// table so that it meets or exceeds `index`.
    ///
    /// The parameter `amount` determines how much spare space is allocated to
    /// prevent too frequent resizing. If `index` is negative, the table is
    /// resized, but no new variables are created. Returns true if successful.
    #[doc(alias = "ddResizeTable")]
    pub(crate) fn dd_resize_table(&mut self, index: i32, amount: i32) -> bool {
        let num_slots = self.init_slots;
        let oldsize = self.size;
        /* Easy case: there is still room in the current table. */
        if index >= 0 && index < self.max_size {
            for i in oldsize..=index {
                let iu = i as usize;
                Self::init_new_subtable(&mut self.tables.subtables[iu], num_slots, iu);
                self.tables.perm[iu] = i;
                self.tables.invperm[iu] = i;
            }
            if let Some(map) = self.map.as_mut() {
                for i in oldsize..=index {
                    map[i as usize] = i;
                }
            }
        } else {
            /* The current table is too small: we need to allocate a new,
            ** larger one; move all old subtables, and initialize the new
            ** subtables up to index included.
            */
            let newsize = if index < 0 { amount + oldsize } else { index + amount };
            /* C allocates the new arrays first and fails with
            ** CUDD_MEMORY_OUT, leaving the table unchanged, when one
            ** allocation fails. Reserve them all before changing anything:
            ** an infallible allocation would abort the process. */
            if !self.reserve_tables(newsize as usize) {
                super::api::mm_alloc_failed((newsize as usize).saturating_mul(std::mem::size_of::<DdSubtable>()));
                self.error_code = CuddErrorType::MemoryOut;
                return false;
            }
            if self.map.is_some() {
                self.memused += (newsize - self.max_size) as usize * SIZEOF_INT;
            }
            self.memused += (newsize - self.max_size) as usize
                * ((num_slots as usize + 1) * SIZEOF_PTR + 2 * SIZEOF_INT + SIZEOF_DDSUBTABLE);
            if newsize > self.max_size_z {
                self.stack = vec![DdNode::NULL; newsize as usize + 1];
                self.memused += (newsize - std::cmp::max(self.max_size, self.max_size_z)) as usize
                    * SIZEOF_PTR;
            }
            self.tables.subtables.resize_with(newsize as usize, DdSubtable::default);
            for i in 0..oldsize as usize {
                self.tables.subtables[i].next = i as u32;
            }
            self.tables.vars.resize(newsize as usize, DdNode::NULL);
            self.tables.perm.resize(newsize as usize, 0);
            self.tables.invperm.resize(newsize as usize, 0);
            for i in oldsize..=index {
                let iu = i as usize;
                Self::init_new_subtable(&mut self.tables.subtables[iu], num_slots, iu);
                self.tables.perm[iu] = i;
                self.tables.invperm[iu] = i;
            }
            if let Some(map) = self.map.as_mut() {
                map.resize(newsize as usize, 0);
                for i in oldsize..=index {
                    map[i as usize] = i;
                }
            }
            self.tables.max_size = newsize;
        }

        /* Now that the table is in a coherent state, create the new
        ** projection functions. We need to temporarily disable reordering,
        ** because we cannot reorder without projection functions in place.
        **/
        if index >= 0 {
            let one = self.one;
            let zero = one.not();

            self.tables.size = index + 1;
            if let Some(tree) = self.tree {
                let size = self.size as u32;
                let t = &mut self.mtr[tree];
                t.size = t.size.max(size);
            }
            self.tables.slots = self
                .slots
                .wrapping_add(((index + 1 - oldsize) as u32).wrapping_mul(num_slots));
            self.dd_fix_limits();

            let reorder_save = self.auto_dyn;
            self.auto_dyn = 0;
            for i in oldsize..=index {
                let iu = i as usize;
                match self.cudd_unique_inter(i, one, zero) {
                    Some(v) => {
                        self.tables.vars[iu] = v;
                        self.cudd_ref(v);
                    }
                    None => {
                        self.auto_dyn = reorder_save;
                        for j in oldsize as usize..iu {
                            let v = self.vars[j];
                            self.iter_deref_bdd(v);
                            self.cudd_dealloc_node(v);
                            self.tables.vars[j] = DdNode::NULL;
                        }
                        for j in oldsize..=index {
                            self.tables.subtables[j as usize].nodelist = Vec::new();
                        }
                        // C leaves these two counters too high, and the next collection aborts (CD-171).
                        self.tables.keys -= (i - oldsize) as u32;
                        self.tables.dead -= (i - oldsize) as u32;
                        self.tables.size = oldsize;
                        self.tables.slots = self
                            .slots
                            .wrapping_sub(((index + 1 - oldsize) as u32).wrapping_mul(num_slots));
                        self.dd_fix_limits();
                        return false;
                    }
                }
            }
            self.auto_dyn = reorder_save;
        }

        true
    }

    /// Reserves room for `newsize` subtables in the per-variable arrays (and
    /// the stack), as the `ALLOC`s of `ddResizeTable` do. Returns false if
    /// an allocation fails.
    fn reserve_tables(&mut self, newsize: usize) -> bool {
        fn more<T>(v: &mut Vec<T>, n: usize) -> bool {
            v.try_reserve_exact(n.saturating_sub(v.len())).is_ok()
        }
        more(&mut self.tables.subtables, newsize)
            && more(&mut self.tables.vars, newsize)
            && more(&mut self.tables.perm, newsize)
            && more(&mut self.tables.invperm, newsize)
            && self.map.as_mut().is_none_or(|m| more(m, newsize))
            && (newsize <= self.max_size_z as usize || more(&mut Vec::<DdNode>::new(), newsize + 1))
    }

    /// Port of `cuddFindParent`: searches the subtables above node for a
    /// parent. Returns true as soon as one parent is found.
    #[doc(alias = "cuddFindParent")]
    fn cudd_find_parent(&self, node: DdNode) -> bool {
        let mut i = self.cudd_i(self.index_of(node)) - 1;
        while i >= 0 {
            let st = &self.subtables[i as usize];
            for j in 0..st.slots as usize {
                let mut f = st.nodelist[j];
                while self.cudd_t(f) > node {
                    f = self.nodes[f.idx()].next;
                }
                while self.cudd_t(f) == node && self.cudd_e(f).regular() > node {
                    f = self.nodes[f.idx()].next;
                }
                if self.cudd_t(f) == node && self.cudd_e(f).regular() == node {
                    return true;
                }
            }
            i -= 1;
        }
        false
    }

    /// Port of `ddFixLimits`: adjusts the values of table limits; may resize
    /// the computed table.
    #[doc(alias = "ddFixLimits")]
    pub(crate) fn dd_fix_limits(&mut self) {
        self.min_dead = (self.gc_frac * self.slots as f64) as u32;
        self.cache_slack = std::cmp::min(
            self.max_cache_hard,
            DD_MAX_CACHE_TO_SLOTS_RATIO.wrapping_mul(self.slots),
        ) as i32
            - 2 * self.cache_slots as i32;
        if self.cache_slots < self.slots / 2 && self.cache_slack >= 0 {
            self.cudd_cache_resize();
        }
    }

    /// Port of `ddPatchTree`: fixes a variable tree after the insertion of
    /// new subtables (the `low` fields below the insertion point are
    /// inconsistent).
    #[doc(alias = "ddPatchTree")]
    fn dd_patch_tree(&mut self, treenode: Option<crate::mtr::MtrNode>) {
        let mut auxnode = treenode;
        while let Some(a) = auxnode {
            let index = self.mtr[a].index;
            self.mtr[a].low = self.perm[index as usize] as u32;
            if let Some(child) = self.mtr[a].child {
                self.dd_patch_tree(Some(child));
            }
            auxnode = self.mtr[a].younger;
        }
    }

    /// Port of `ddReportRefMess`: reports a problem in garbage collection.
    ///
    /// C calls `abort()`; the Rust port panics after printing the message.
    #[doc(alias = "ddReportRefMess")]
    fn dd_report_ref_mess(&mut self, i: i32, caller: &str) {
        if i == CUDD_CONST_INDEX as i32 {
            let _ = writeln!(self.err, "{}: problem in constants", caller);
        } else if i != -1 {
            let _ = writeln!(self.err, "{}: problem in table {}", caller, i);
        }
        let _ = writeln!(self.err, "  dead count != deleted");
        let _ = write!(
            self.err,
            "  This problem is often due to a missing call to Cudd_Ref\n  or to an extra call to Cudd_RecursiveDeref.\n  See the CUDD Programmer's Guide for additional details."
        );
        let _ = self.err.flush();
        panic!("{}: dead count != deleted (reference counting error)", caller);
    }
}

use std::io::Write;

#[cfg(test)]
mod tests {
    use super::cudd_prime;
    use crate::cudd::cudd_h::CuddErrorType;
    use crate::cudd::cudd_int::{DdManager, DD_MEM_CHUNK};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static LOCAL_OOM: AtomicUsize = AtomicUsize::new(0);
    static GLOBAL_OOM: AtomicUsize = AtomicUsize::new(0);

    fn local_oom(size: usize) {
        assert_eq!(size, 32 * (DD_MEM_CHUNK + 1));
        LOCAL_OOM.fetch_add(1, Ordering::SeqCst);
    }

    fn global_oom(_size: usize) {
        GLOBAL_OOM.fetch_add(1, Ordering::SeqCst);
    }

    /// Builds the carry chain of an n-bit adder in the bad order (a's before
    /// b's): about 2^n live nodes. Returns None as soon as an operation fails.
    fn bad_carry(dd: &mut DdManager, n: i32) -> Option<crate::DdNode> {
        let mut carry = dd.read_logic_zero();
        dd.ref_(carry);
        for i in 0..n {
            let a = dd.bdd_ith_var(i)?;
            let b = dd.bdd_ith_var(n + i)?;
            let ab = dd.bdd_and(a, b)?;
            dd.ref_(ab);
            let axb = dd.bdd_xor(a, b)?;
            dd.ref_(axb);
            let c = dd.bdd_and(carry, axb)?;
            dd.ref_(c);
            let nc = dd.bdd_or(ab, c)?;
            dd.ref_(nc);
            dd.recursive_deref(ab);
            dd.recursive_deref(axb);
            dd.recursive_deref(c);
            dd.recursive_deref(carry);
            carry = nc;
        }
        Some(carry)
    }

    /// Reaching the arena limit takes C's failed-ALLOC path of cuddAllocNode:
    /// manager callback, GC, free the stash (once), global handler, and
    /// CUDD_MEMORY_OUT.
    #[test]
    fn arena_limit_is_a_failed_alloc() {
        let mut dd = DdManager::init(32, 0, 256, 4096, 0).unwrap();
        dd.register_out_of_memory_callback(local_oom);
        let old = crate::cudd::api::install_out_of_memory_handler(global_oom);
        dd.max_arena_nodes = dd.nodes.len() + 4 * DD_MEM_CHUNK;
        assert!(dd.stash);
        /* 2^14 nodes do not fit. */
        assert!(bad_carry(&mut dd, 14).is_none());
        assert_eq!(dd.read_error_code(), CuddErrorType::MemoryOut);
        assert!(!dd.stash);
        assert!(LOCAL_OOM.load(Ordering::SeqCst) >= 1);
        assert_eq!(GLOBAL_OOM.load(Ordering::SeqCst), 2);
        assert!(dd.nodes.len() <= dd.max_arena_nodes);
        assert_eq!(dd.debug_check(), 0);
        /* Small functions still work: the GC reclaims the failed attempt. */
        dd.clear_error_code();
        let c = bad_carry(&mut dd, 6).expect("fits");
        dd.recursive_deref(c);
        assert_eq!(dd.debug_check(), 0);

        /* Same for cuddDynamicAllocNode (used by reordering): manager
        ** callback, free the stash (once), global handler, CUDD_MEMORY_OUT. */
        dd.clear_error_code();
        dd.tables.stash = true;
        let (l0, g0) = (LOCAL_OOM.load(Ordering::SeqCst), GLOBAL_OOM.load(Ordering::SeqCst));
        dd.max_arena_nodes = dd.nodes.len();
        let mut taken = Vec::new();
        while let Some(n) = dd.cudd_dynamic_alloc_node() {
            taken.push(n);
            assert!(taken.len() <= dd.nodes.len());
        }
        assert_eq!(dd.read_error_code(), CuddErrorType::MemoryOut);
        assert!(!dd.stash);
        assert_eq!(LOCAL_OOM.load(Ordering::SeqCst), l0 + 1);
        assert_eq!(GLOBAL_OOM.load(Ordering::SeqCst), g0 + 2);
        assert_eq!(dd.nodes.len(), dd.max_arena_nodes);
        for n in taken.into_iter().rev() {
            dd.cudd_dealloc_node(n);
        }
        assert_eq!(dd.debug_check(), 0);
        crate::cudd::api::install_out_of_memory_handler(old);
    }

    #[test]
    fn prime() {
        assert_eq!(cudd_prime(1), 1);
        assert_eq!(cudd_prime(2), 3);
        assert_eq!(cudd_prime(8), 11);
        assert_eq!(cudd_prime(100), 101);
    }
}
