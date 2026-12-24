//! Functions for dynamic variable reordering (port of `cuddReorder.c`).
//!
//! The core of all methods is `cudd_swap_in_place` (`cuddSwapInPlace`), which swaps
//! two adjacent variables (Rudell's algorithm). The reordering methods
//! themselves live in the modules that port their C files; the dispatch is
//! `cuddTreeSifting` / `ddReorderChildren` in `group.rs`.
//!
//! # Move lists
//!
//! C keeps sifting moves in singly linked lists of `Move` records that are
//! carved out of the node free list (`cuddDynamicAllocNode`) and returned to
//! it with `cuddDeallocMove`. The port keeps the move data in a
//! `MoveList` (a `Vec` whose *last* element is the C list head), but still
//! takes one arena node from the free list per move and gives it back in the
//! same order as C, so that the free list, the memory chunks and therefore
//! all later node allocations evolve exactly as in C.
//!
//! Code compiled only with `DD_STATS`, `DD_DEBUG` or `DD_VERBOSE` in C is not
//! ported (the reference build does not define these macros).

use super::cudd_h::*;
use super::cudd_int::*;
use super::port_util::util_cpu_time;
use crate::mtr::MtrNode;
use crate::util::util_qsort;

/// A sifting move (`Move` in cuddInt.h).
///
/// `node` is the arena slot that C would use to store the record; it is taken
/// from the free list by [`DdManager::cudd_new_move`] and returned by
/// [`DdManager::cudd_free_moves`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct Move {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) flags: u32,
    pub(crate) size: i32,
    pub(crate) node: DdNode,
}

/// A C `Move *` list. The last element is the head of the C list, so a C
/// traversal `for (move = moves; move != NULL; move = move->next)` is
/// `moves.iter().rev()`, and prepending (`move->next = moves; moves = move`)
/// is `moves.push(move)`.
pub(crate) type MoveList = Vec<Move>;

/// `IndexKey` (cuddInt.h): pairs a variable index with a key count.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct IndexKey {
    pub(crate) index: i32,
    pub(crate) keys: i32,
}

/// Move flags of linear sifting (cuddInt.h).
pub(crate) const CUDD_SWAP_MOVE: u32 = 0;
pub(crate) const CUDD_LINEAR_TRANSFORM_MOVE: u32 = 1;
pub(crate) const CUDD_INVERSE_TRANSFORM_MOVE: u32 = 2;

/// Position of a pointer in a collision list (C `DdNodePtr *previousP`):
/// either a bucket of the list being edited or the `next` field of a node.
#[derive(Clone, Copy)]
pub(crate) enum Link {
    Slot(usize),
    Node(DdNode),
}

#[inline(always)]
pub(crate) fn link_get(list: &[DdNode], nodes: &[DdNodeData], l: Link) -> DdNode {
    match l {
        Link::Slot(i) => list[i],
        Link::Node(n) => nodes[n.idx()].next,
    }
}

#[inline(always)]
pub(crate) fn link_set(list: &mut [DdNode], nodes: &mut [DdNodeData], l: Link, v: DdNode) {
    match l {
        Link::Slot(i) => list[i] = v,
        Link::Node(n) => nodes[n.idx()].next = v,
    }
}

/// Finds the insertion point of `(t, e)` in the sorted collision list that
/// starts at `list[posn]` (the two `while` loops of C).
#[inline(always)]
pub(crate) fn find_link(list: &[DdNode], nodes: &[DdNodeData], posn: usize, t: DdNode, e: DdNode) -> (Link, DdNode) {
    let mut previous_p = Link::Slot(posn);
    let mut tmp = list[posn];
    while t < nodes[tmp.idx()].t {
        previous_p = Link::Node(tmp);
        tmp = nodes[tmp.idx()].next;
    }
    while t == nodes[tmp.idx()].t && e < nodes[tmp.idx()].e {
        previous_p = Link::Node(tmp);
        tmp = nodes[tmp.idx()].next;
    }
    (previous_p, tmp)
}

/// [`find_link`] with the predecessor as a node (`NULL`: the bucket itself)
/// and one bounds-checked arena access per visited node. Returns
/// `(prev, cand, found)`: `cand` is the first node not before `(t, e)` (the
/// node C's `*previousP` points to), `found` whether it is `(t, e)`.
#[inline(always)]
pub(crate) fn chain_find(
    list: &[DdNode],
    nodes: &[DdNodeData],
    posn: usize,
    t: DdNode,
    e: DdNode,
) -> (DdNode, DdNode, bool) {
    let mut prev = DdNode::NULL;
    let mut cand = list[posn];
    let mut c = nodes[cand.idx()];
    while t < c.t {
        prev = cand;
        cand = c.next;
        c = nodes[cand.idx()];
    }
    while t == c.t && e < c.e {
        prev = cand;
        cand = c.next;
        c = nodes[cand.idx()];
    }
    (prev, cand, t == c.t && e == c.e)
}

/// Links `node` (whose `next` the caller has set) after `prev`, or at the
/// head of `list[posn]` when `prev` is `NULL` (C's `*previousP = node`).
#[inline(always)]
pub(crate) fn chain_link(list: &mut [DdNode], nodes: &mut [DdNodeData], posn: usize, prev: DdNode, node: DdNode) {
    if prev.is_null() {
        list[posn] = node;
    } else {
        nodes[prev.idx()].next = node;
    }
}

/// The "GC the y layer" loop of `cuddSwapInPlace` and `cuddLinearInPlace`:
/// frees the nodes of `list` whose reference count is 0 (dereferencing their
/// children, `cuddDeallocNode` onto `next_free`) and relinks the others in
/// order. Returns the number of freed nodes.
#[inline(always)]
pub(crate) fn gc_reorder_layer(nodes: &mut [DdNodeData], next_free: &mut DdNode, list: &mut [DdNode]) -> i32 {
    let mut freed = 0;
    for head in list.iter_mut() {
        let mut last = DdNode::NULL;
        let mut f = *head;
        while f != DdNode::NULL {
            let fd = nodes[f.idx()];
            if fd.ref_ == 0 {
                /* cuddDeref(cuddT(f)), cuddDeref(cuddE(f)),
                ** cuddDeallocNode(table, f) */
                let t = &mut nodes[fd.t.idx()].ref_;
                *t = t.wrapping_sub(1);
                let e = &mut nodes[fd.e.idx()].ref_;
                *e = e.wrapping_sub(1);
                nodes[f.idx()].next = *next_free;
                *next_free = f;
                freed += 1;
            } else {
                if last.is_null() {
                    *head = f;
                } else {
                    nodes[last.idx()].next = f;
                }
                last = f;
            }
            f = fd.next;
        } /* while f */
        if last.is_null() {
            *head = DdNode::NULL;
        } else {
            nodes[last.idx()].next = DdNode::NULL;
        }
    }
    freed
}

/// `ddUniqueCompare`: orders variables by decreasing number of keys.
#[doc(alias = "ddUniqueCompare")]
pub(crate) fn dd_unique_compare(p_x: &IndexKey, p_y: &IndexKey) -> i32 {
    p_y.keys.wrapping_sub(p_x.keys)
}

impl DdManager {
    /*-----------------------------------------------------------------------*/
    /* Exported functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `Cudd_ReduceHeap`: main dynamic reordering routine.
    ///
    /// Calls one of the possible reordering procedures (swapping, sifting,
    /// symmetric sifting, group sifting, window permutation, simulated
    /// annealing, genetic algorithm, exact). Returns 1 in case of success;
    /// 0 otherwise. In the case of symmetric sifting (with and without
    /// convergence) returns 1 plus the number of symmetric variables.
    ///
    /// `heuristic` is a [`CuddReorderingType`]; `CUDD_REORDER_SAME` means the
    /// method of [`DdManager::autodyn_enable`] and `CUDD_REORDER_NONE` returns
    /// 1 at once. Nothing is done (and 1 is returned) when the number of live
    /// nodes (`keys - dead`) is below `minsize`. Side effects, as in C: the
    /// variable order of every diagram changes (referenced handles stay valid
    /// and keep their functions), dead nodes are collected, the computed table
    /// is cleared, and the pre/post reordering hooks run (a pre-reordering
    /// hook that returns 0 makes the call return 0). Unreferenced nodes must
    /// not be used afterwards.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    /// use cudd::CUDD_REORDER_SIFT;
    /// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    /// // f = x0 y0 | x1 y1 | x2 y2 in the bad order x0 x1 x2 y0 y1 y2.
    /// let v: Vec<_> = (0..6).map(|i| dd.bdd_ith_var(i).unwrap()).collect();
    /// let mut f = dd.read_logic_zero();
    /// dd.ref_(f);
    /// for i in 0..3 {
    ///     let t = dd.bdd_and(v[i], v[i + 3]).unwrap();
    ///     dd.ref_(t);
    ///     let g = dd.bdd_or(f, t).unwrap();
    ///     dd.ref_(g);
    ///     dd.recursive_deref(t);
    ///     dd.recursive_deref(f);
    ///     f = g;
    /// }
    /// assert_eq!(dd.dag_size(f), 15);
    /// // Sifting brings each x_i next to its y_i. Referenced nodes stay valid.
    /// assert_eq!(dd.reduce_heap(CUDD_REORDER_SIFT, 0), 1);
    /// assert_eq!(dd.dag_size(f), 7);
    /// assert_eq!(dd.count_minterm(f, 6), 37.0);
    /// dd.recursive_deref(f);
    /// # assert_eq!(dd.check_zero_ref(), 0);
    /// ```
    #[doc(alias = "Cudd_ReduceHeap")]
    pub fn reduce_heap(&mut self, heuristic: CuddReorderingType, minsize: i32) -> i32 {
        let mut heuristic = heuristic;

        /* Don't reorder if there are too many dead nodes. */
        if self.keys.wrapping_sub(self.dead) < minsize as u32 {
            return 1;
        }

        if heuristic == CuddReorderingType::Same {
            heuristic = self.auto_method;
        }
        if heuristic == CuddReorderingType::None {
            return 1;
        }

        /* This call to Cudd_ReduceHeap does initiate reordering. Therefore
        ** we count it.
        */
        self.reorderings = self.reorderings.wrapping_add(1);

        let local_time = util_cpu_time();

        /* Run the hook functions. */
        if self.run_hooks(CuddHookType::PreReorderingHook, "BDD", heuristic as usize) == 0 {
            return 0;
        }

        if self.dd_reorder_preprocess() == 0 {
            return 0;
        }
        self.dd_total_number_swapping = 0;

        if self.keys > self.peak_live_nodes {
            self.peak_live_nodes = self.keys;
        }

        /* See if we should use alternate threshold for maximum growth. */
        let result;
        if self.reord_cycle != 0 && self.reorderings % self.reord_cycle as u32 == 0 {
            let save_growth = self.max_growth;
            self.max_growth = self.max_growth_alt;
            result = self.cudd_tree_sifting(heuristic);
            self.max_growth = save_growth;
        } else {
            result = self.cudd_tree_sifting(heuristic);
        }

        if result == 0 {
            return 0;
        }

        if self.dd_reorder_postprocess() == 0 {
            return 0;
        }
        #[cfg(any(test, feature = "fault-injection"))]
        self.fault_spec_point();

        if self.realign != 0 && self.cudd_zdd_align_to_bdd() == 0 {
            return 0;
        }

        let next_dyn = (self.keys.wrapping_sub(self.constants.keys).wrapping_add(1))
            .wrapping_mul(DD_DYN_RATIO)
            .wrapping_add(self.constants.keys);
        if self.reorderings < 20 || next_dyn > self.next_dyn {
            self.next_dyn = next_dyn;
        } else {
            self.next_dyn = self.next_dyn.wrapping_add(20);
        }
        if self.randomize_order != 0 {
            let r = self.random() as u32;
            self.next_dyn = self.next_dyn.wrapping_add(r & self.randomize_order);
        }
        self.reordered = 1;

        /* Run hook functions. */
        if self.run_hooks(CuddHookType::PostReorderingHook, "BDD", local_time as usize) == 0 {
            return 0;
        }
        /* Update cumulative reordering time. */
        self.reord_time = self.reord_time.wrapping_add(util_cpu_time().wrapping_sub(local_time));

        result
    }

    /// Port of `Cudd_ShuffleHeap`: reorders variables according to the given
    /// permutation.
    ///
    /// The i-th entry of the permutation array contains the index of the
    /// variable that should be brought to the i-th level. The array must
    /// have at least `read_size()` entries. Returns 1 in case of success; 0
    /// otherwise.
    #[doc(alias = "Cudd_ShuffleHeap")]
    pub fn shuffle_heap(&mut self, permutation: &[i32]) -> i32 {
        /* Don't waste time in case of identity permutation. */
        let mut identity = true;
        for i in 0..self.size as usize {
            if permutation[i] != self.invperm[i] {
                identity = false;
                break;
            }
        }
        if identity {
            return 1;
        }
        if self.dd_reorder_preprocess() == 0 {
            return 0;
        }
        if self.keys > self.peak_live_nodes {
            self.peak_live_nodes = self.keys;
        }

        let mut perm = vec![0i32; self.size as usize];
        for i in 0..self.size as usize {
            perm[permutation[i] as usize] = i as i32;
        }
        let tree = self.tree;
        if self.dd_check_permuation(tree, &perm, permutation) == 0 {
            return 0;
        }
        if self.dd_update_mtr_tree(tree, &perm, permutation) == 0 {
            return 0;
        }
        drop(perm);

        let result = self.dd_shuffle(permutation);

        if self.dd_reorder_postprocess() == 0 {
            return 0;
        }

        result
    }

    /*-----------------------------------------------------------------------*/
    /* Internal functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddDynamicAllocNode`: dynamically allocates a node.
    ///
    /// Similar to `cuddAllocNode`, but it does not attempt garbage
    /// collection, because during reordering there are no dead nodes.
    /// A Rust allocation cannot fail (the process aborts), but the node
    /// arena has a hard size limit (`DD_MAX_ARENA_NODES`); reaching it takes
    /// C's path for a failed `ALLOC` (handlers, stash, `CUDD_MEMORY_OUT`).
    #[doc(alias = "cuddDynamicAllocNode")]
    #[inline]
    pub(crate) fn cudd_dynamic_alloc_node(&mut self) -> Option<DdNode> {
        if self.next_free.is_null() && !self.dynamic_alloc_new_chunk() {
            return None;
        }
        let node = self.next_free;
        self.tables.next_free = self.nodes[node.idx()].next;
        Some(node)
    }

    /// The empty-free-list branch of `cuddDynamicAllocNode` (allocates and
    /// slices a new block). Returns false if C returns `NULL`.
    #[cold]
    #[inline(never)]
    fn dynamic_alloc_new_chunk(&mut self) -> bool {
        {
            /* free list is empty */
            /* Try to allocate a new block. */
            let size = SIZEOF_DDNODE * (DD_MEM_CHUNK + 1);
            let mut mem = self.arena_has_room();
            if !mem {
                /* MMalloc calls the handler, here table->outOfMemCallback. */
                (self.out_of_mem_callback)(size);
                if self.stash {
                    self.tables.stash = false;
                    /* Inhibit resizing of tables. */
                    self.max_cache_hard = self.cache_slots.wrapping_sub(1);
                    self.cache_slack = -(self.cache_slots.wrapping_add(1) as i32);
                    for i in 0..self.size as usize {
                        self.tables.subtables[i].max_keys <<= 2;
                    }
                    mem = self.arena_has_room();
                    if !mem {
                        (super::api::mm_out_of_memory_handler())(size);
                    }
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
            /* Successful allocation; slice memory. */
            self.slice_new_chunk();
        }
        true
    }

    /// Allocates a move record the way C does (`(Move *)
    /// cuddDynamicAllocNode(table)` followed by the field assignments).
    pub(crate) fn cudd_new_move(&mut self, x: i32, y: i32, flags: u32, size: i32) -> Option<Move> {
        let node = self.cudd_dynamic_alloc_node()?;
        Some(Move { x, y, flags, size, node })
    }

    /// Frees a move list in C list order (`while (moves != NULL) { move =
    /// moves->next; cuddDeallocMove(table, moves); moves = move; }`).
    pub(crate) fn cudd_free_moves(&mut self, moves: MoveList) {
        for m in moves.iter().rev() {
            self.cudd_dealloc_move(m.node);
        }
    }

    /// Port of `cuddSifting`: implementation of Rudell's sifting algorithm.
    ///
    /// Assumes that no dead nodes are present. Returns 1 if successful; 0
    /// otherwise.
    #[doc(alias = "cuddSifting")]
    pub(crate) fn cudd_sifting(&mut self, lower: i32, upper: i32) -> i32 {
        let size = self.size;

        /* Find order in which to sift variables. */
        let mut var: Vec<IndexKey> = (0..size)
            .map(|i| {
                let x = self.perm[i as usize];
                IndexKey { index: i, keys: self.subtables[x as usize].keys as i32 }
            })
            .collect();

        util_qsort(&mut var, dd_unique_compare);

        /* Now sift. */
        for i in 0..std::cmp::min(self.sift_max_var, size) {
            if self.dd_total_number_swapping >= self.sift_max_swap {
                break;
            }
            if self.reordering_time_exceeded() {
                self.auto_dyn = 0; /* prevent further reordering */
                break;
            }
            if self.termination_requested() {
                self.auto_dyn = 0; /* prevent further reordering */
                break;
            }
            let x = self.perm[var[i as usize].index as usize];

            if x < lower || x > upper || self.subtables[x as usize].bind_var == 1 {
                continue;
            }
            let result = self.dd_sifting_aux(x, lower, upper);
            if result == 0 {
                return 0;
            }
        }

        1
    }

    /// `util_cpu_time() - table->startTime + table->reordTime >
    /// table->timeLimit` (unsigned arithmetic), as tested by the sifting
    /// loops. Without a time limit (`~0UL`) the test is never true, so the
    /// clock is not read.
    pub(crate) fn reordering_time_exceeded(&self) -> bool {
        self.time_limit != u64::MAX
            && util_cpu_time().wrapping_sub(self.start_time).wrapping_add(self.reord_time) > self.time_limit
    }

    /// Port of `cuddSwapping`: reorders variables by a sequence of
    /// (non-adjacent) swaps (Plessier's algorithm).
    ///
    /// Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "cuddSwapping")]
    pub(crate) fn cudd_swapping(&mut self, lower: i32, upper: i32, heuristic: CuddReorderingType) -> i32 {
        let nvars = upper - lower + 1;
        let iterate = nvars;
        let mut pivot = 0;

        for _i in 0..iterate {
            if self.dd_total_number_swapping >= self.sift_max_swap {
                break;
            }
            let x;
            let mut y;
            if heuristic == CuddReorderingType::RandomPivot {
                let mut max = -1;
                for j in lower..=upper {
                    let keys = self.subtables[j as usize].keys as i32;
                    if keys > max {
                        max = keys;
                        pivot = j;
                    }
                }

                let mut modulo = upper - pivot;
                if modulo == 0 {
                    y = pivot;
                } else {
                    y = pivot + 1 + (self.random() % modulo);
                }

                modulo = pivot - lower - 1;
                if modulo < 1 {
                    x = lower;
                } else {
                    let mut xx;
                    loop {
                        xx = self.random() % modulo;
                        if xx != y {
                            break;
                        }
                    }
                    x = xx;
                }
            } else {
                x = (self.random() % nvars) + lower;
                loop {
                    y = (self.random() % nvars) + lower;
                    if x != y {
                        break;
                    }
                }
            }
            let previous_size = self.keys.wrapping_sub(self.isolated) as i32;
            let moves = match self.dd_swap_any(x, y) {
                Some(m) => m,
                None => return 0,
            };
            let result = self.dd_sifting_backward(previous_size, &moves);
            self.cudd_free_moves(moves);
            if result == 0 {
                return 0;
            }
        }

        1
    }

    /// Port of `cuddNextHigh`: finds the next subtable with a larger index.
    #[doc(alias = "cuddNextHigh")]
    #[inline(always)]
    pub(crate) fn cudd_next_high(&self, x: i32) -> i32 {
        x + 1
    }

    /// Port of `cuddNextLow`: finds the next subtable with a smaller index.
    #[doc(alias = "cuddNextLow")]
    #[inline(always)]
    pub(crate) fn cudd_next_low(&self, x: i32) -> i32 {
        x - 1
    }

    /// Port of `cuddSwapInPlace`: swaps two adjacent variables.
    ///
    /// It assumes that no dead nodes are present on entry to this procedure.
    /// The procedure then guarantees that no dead nodes will be present when
    /// it terminates. Assumes that `x < y`. Returns the number of keys in the
    /// table (minus the isolated projection functions) if successful; 0
    /// otherwise.
    #[doc(alias = "cuddSwapInPlace")]
    pub(crate) fn cudd_swap_in_place(&mut self, x: i32, y: i32) -> i32 {
        debug_assert!(x < y);
        debug_assert!(self.cudd_next_high(x) == y);
        debug_assert!(self.subtables[x as usize].keys != 0);
        debug_assert!(self.subtables[y as usize].keys != 0);
        debug_assert!(self.subtables[x as usize].dead == 0);
        debug_assert!(self.subtables[y as usize].dead == 0);

        let (xu, yu) = (x as usize, y as usize);
        self.dd_total_number_swapping += 1;

        /* Get parameters of x subtable. */
        let xindex = self.invperm[xu];
        let mut xlist = std::mem::take(&mut self.tables.subtables[xu].nodelist);
        let oldxkeys = self.subtables[xu].keys as i32;
        let mut xslots = self.subtables[xu].slots as i32;
        let mut xshift = self.subtables[xu].shift;

        /* Get parameters of y subtable. */
        let yindex = self.invperm[yu];
        let mut ylist = std::mem::take(&mut self.tables.subtables[yu].nodelist);
        let oldykeys = self.subtables[yu].keys as i32;
        let yslots = self.subtables[yu].slots as i32;
        let yshift = self.subtables[yu].shift;

        let mut newxkeys;
        let mut newykeys;

        if self.cudd_test_interact(xindex, yindex) == 0 {
            newxkeys = oldxkeys;
            newykeys = oldykeys;
        } else {
            newxkeys = 0;
            newykeys = oldykeys;

            /* Check whether the two projection functions involved in this
            ** swap are isolated. At the end, we'll be able to tell how many
            ** isolated projection functions are there by checking only these
            ** two functions again. This is done to eliminate the isolated
            ** projection functions from the node count.
            */
            let mut isolated = -(((self.node(self.vars[xindex as usize]).ref_ == 1) as i32)
                + ((self.node(self.vars[yindex as usize]).ref_ == 1) as i32));

            /* The nodes in the x layer that do not depend on
            ** y will stay there; the others are put in a chain.
            ** The chain is handled as a LIFO; g points to the beginning.
            */
            let mut g = DdNode::NULL;
            let yidx = yindex as u32;
            if (oldxkeys >= xslots || xslots as u32 == self.init_slots)
                && oldxkeys <= DD_MAX_SUBTABLE_DENSITY as i32 * xslots
            {
                /* `last` is the node C's previousP points into (NULL: the
                ** bucket itself). */
                let nodes = &mut self.tables.nodes[..];
                for head in xlist[..xslots as usize].iter_mut() {
                    let mut last = DdNode::NULL;
                    let mut f = *head;
                    while f != DdNode::NULL {
                        let fd = nodes[f.idx()];
                        if nodes[fd.t.idx()].index != yidx && nodes[fd.e.idx()].index != yidx {
                            /* stays */
                            newxkeys += 1;
                            if last.is_null() {
                                *head = f;
                            } else {
                                nodes[last.idx()].next = f;
                            }
                            last = f;
                        } else {
                            let fm = &mut nodes[f.idx()];
                            fm.index = yidx;
                            fm.next = g;
                            g = f;
                        }
                        f = fd.next;
                    } /* while there are elements in the collision chain */
                    if last.is_null() {
                        *head = DdNode::NULL;
                    } else {
                        nodes[last.idx()].next = DdNode::NULL;
                    }
                } /* for each slot of the x subtable */
            } else {
                /* resize xlist */
                let mut h = DdNode::NULL;
                /* Empty current xlist. Nodes that stay go to list h;
                ** nodes that move go to list g. */
                {
                    let nodes = &mut self.tables.nodes;
                    for i in 0..xslots as usize {
                        let mut f = xlist[i];
                        while f != DdNode::NULL {
                            let next = nodes[f.idx()].next;
                            let f1 = nodes[f.idx()].t;
                            let f0 = nodes[f.idx()].e;
                            if nodes[f1.idx()].index != yidx && nodes[f0.idx()].index != yidx {
                                /* stays */
                                nodes[f.idx()].next = h;
                                h = f;
                                newxkeys += 1;
                            } else {
                                nodes[f.idx()].index = yidx;
                                nodes[f.idx()].next = g;
                                g = f;
                            }
                            f = next;
                        } /* while there are elements in the collision chain */
                    } /* for each slot of the x subtable */
                }
                /* Decide size of new subtable. */
                let mut newxshift = xshift;
                let mut newxslots = xslots as u32;
                while oldxkeys as u32 > DD_MAX_SUBTABLE_DENSITY * newxslots {
                    newxshift -= 1;
                    newxslots <<= 1;
                }
                while (oldxkeys as u32) < newxslots && newxslots > self.init_slots {
                    newxshift += 1;
                    newxslots >>= 1;
                }
                /* Try to allocate new table (cannot fail in safe Rust). */
                self.tables.slots = self.slots.wrapping_add((newxslots as i32 - xslots) as u32);
                self.min_dead = (self.gc_frac * self.slots as f64) as u32;
                self.cache_slack = std::cmp::min(self.max_cache_hard, DD_MAX_CACHE_TO_SLOTS_RATIO.wrapping_mul(self.slots))
                    as i32
                    - 2 * self.cache_slots as i32;
                self.memused = self
                    .memused
                    .wrapping_add(((newxslots as i32 - xslots) as isize as usize).wrapping_mul(SIZEOF_PTR));
                xslots = newxslots as i32;
                xshift = newxshift;
                /* Initialize new subtable. */
                xlist = vec![DdNode::NULL; xslots as usize];
                /* Move nodes that were parked in list h to their new home. */
                let nodes = &mut self.tables.nodes;
                let mut f = h;
                while f != DdNode::NULL {
                    let next = nodes[f.idx()].next;
                    let f1 = nodes[f.idx()].t;
                    let f0 = nodes[f.idx()].e;
                    /* Check xlist for pair (f11,f01). */
                    let posn = dd_hash(uptr(f1.ptr()), uptr(f0.ptr()), xshift) as usize;
                    /* For each element tmp in collision list xlist[posn]. */
                    let (previous_p, _tmp) = find_link(&xlist, nodes, posn, f1, f0);
                    nodes[f.idx()].next = link_get(&xlist, nodes, previous_p);
                    link_set(&mut xlist, nodes, previous_p, f);
                    f = next;
                }
            }

            /* Take care of the x nodes that must be re-expressed.
            ** They form a linked list pointed by g. Their index has been
            ** already changed to yindex.
            */
            let xidx = xindex as u32;
            let mut f = g;
            while f != DdNode::NULL {
                let fd = self.nodes[f.idx()];
                let next = fd.next;
                /* Find f1, f0, f11, f10, f01, f00. */
                let f1 = fd.t;
                debug_assert!(!f1.is_complement());
                let n1 = self.nodes[f1.idx()];
                let (f11, mut f10) = if n1.index == yidx { (n1.t, n1.e) } else { (f1, f1) };
                debug_assert!(!f11.is_complement());
                let comple = fd.e.is_complement();
                let f0 = fd.e.regular();
                let n0 = self.nodes[f0.idx()];
                let (mut f01, mut f00) = if n0.index == yidx { (n0.t, n0.e) } else { (f0, f0) };
                if comple {
                    f01 = f01.not();
                    f00 = f00.not();
                }
                /* Decrease ref count of f1. */
                self.cudd_deref(f1);
                /* Create the new T child. */
                let newf1;
                if f11 == f01 {
                    newf1 = f11;
                    self.cudd_ref(newf1);
                } else {
                    /* Check xlist for triple (xindex,f11,f01). */
                    let posn = dd_hash(uptr(f11.ptr()), uptr(f01.ptr()), xshift) as usize;
                    let (prev, cand, found) = chain_find(&xlist, &self.nodes, posn, f11, f01);
                    if found {
                        newf1 = cand;
                        self.cudd_ref(newf1);
                    } else {
                        /* no match */
                        newf1 = match self.cudd_dynamic_alloc_node() {
                            Some(n) => n,
                            None => return self.swap_out_of_mem(xu, yu, xlist, ylist),
                        };
                        /* Insert newf1 in the collision list xlist[posn];
                        ** increase the ref counts of f11 and f01.
                        */
                        self.tables.nodes[newf1.idx()] = DdNodeData { index: xidx, ref_: 1, next: cand, t: f11, e: f01 };
                        newxkeys += 1;
                        chain_link(&mut xlist, &mut self.tables.nodes, posn, prev, newf1);
                        self.cudd_ref(f11);
                        self.cudd_ref(f01.regular());
                    }
                }
                debug_assert!(!newf1.is_complement());

                /* Do the same for f0, keeping complement dots into account. */
                /* Decrease ref count of f0. */
                self.cudd_deref(f0);
                /* Create the new E child. */
                let mut newf0;
                if f10 == f00 {
                    newf0 = f00;
                    self.cudd_ref(newf0.regular());
                } else {
                    /* make sure f10 is regular */
                    let newcomplement = f10.is_complement();
                    if newcomplement {
                        f10 = f10.not();
                        f00 = f00.not();
                    }
                    /* Check xlist for triple (xindex,f10,f00). */
                    let posn = dd_hash(uptr(f10.ptr()), uptr(f00.ptr()), xshift) as usize;
                    let (prev, cand, found) = chain_find(&xlist, &self.nodes, posn, f10, f00);
                    if found {
                        newf0 = cand;
                        self.cudd_ref(newf0);
                    } else {
                        /* no match */
                        newf0 = match self.cudd_dynamic_alloc_node() {
                            Some(n) => n,
                            None => {
                                /* C has already set f->T = newf1. */
                                self.tables.nodes[f.idx()].t = newf1;
                                return self.swap_out_of_mem(xu, yu, xlist, ylist);
                            }
                        };
                        /* Insert newf0 in the collision list xlist[posn];
                        ** increase the ref counts of f10 and f00.
                        */
                        self.tables.nodes[newf0.idx()] = DdNodeData { index: xidx, ref_: 1, next: cand, t: f10, e: f00 };
                        newxkeys += 1;
                        chain_link(&mut xlist, &mut self.tables.nodes, posn, prev, newf0);
                        self.cudd_ref(f10);
                        self.cudd_ref(f00.regular());
                    }
                    if newcomplement {
                        newf0 = newf0.not();
                    }
                }

                /* Insert the modified f in ylist.
                ** The modified f does not already exists in ylist.
                ** (Because of the uniqueness of the cofactors.)
                */
                let posn = dd_hash(uptr(newf1.ptr()), uptr(newf0.ptr()), yshift) as usize;
                newykeys += 1;
                let (prev, cand, _) = chain_find(&ylist, &self.nodes, posn, newf1, newf0);
                {
                    let fm = &mut self.tables.nodes[f.idx()];
                    fm.t = newf1;
                    fm.e = newf0;
                    fm.next = cand;
                }
                chain_link(&mut ylist, &mut self.tables.nodes, posn, prev, f);
                f = next;
            } /* while f != NULL */

            /* GC the y layer. */

            /* For each node f in ylist. (Same loop as gc_reorder_layer, kept
            ** inline: the shared helper costs 0.8% more instructions here.) */
            {
                let Tables { nodes, next_free, .. } = &mut self.tables;
                let nodes = &mut nodes[..];
                for head in ylist[..yslots as usize].iter_mut() {
                    let mut last = DdNode::NULL;
                    let mut f = *head;
                    while f != DdNode::NULL {
                        let fd = nodes[f.idx()];
                        if fd.ref_ == 0 {
                            /* cuddDeref(cuddT(f)), cuddDeref(cuddE(f)),
                            ** cuddDeallocNode(table, f) */
                            let t = &mut nodes[fd.t.idx()].ref_;
                            *t = t.wrapping_sub(1);
                            let e = &mut nodes[fd.e.idx()].ref_;
                            *e = e.wrapping_sub(1);
                            nodes[f.idx()].next = *next_free;
                            *next_free = f;
                            newykeys -= 1;
                        } else {
                            if last.is_null() {
                                *head = f;
                            } else {
                                nodes[last.idx()].next = f;
                            }
                            last = f;
                        }
                        f = fd.next;
                    } /* while f */
                    if last.is_null() {
                        *head = DdNode::NULL;
                    } else {
                        nodes[last.idx()].next = DdNode::NULL;
                    }
                } /* for i */
            }

            isolated += ((self.node(self.vars[xindex as usize]).ref_ == 1) as i32)
                + ((self.node(self.vars[yindex as usize]).ref_ == 1) as i32);
            self.tables.isolated = self.isolated.wrapping_add(isolated as u32);
        }

        /* Set the appropriate fields in table. */
        self.tables.subtables[xu].nodelist = ylist;
        self.tables.subtables[xu].slots = yslots as u32;
        self.tables.subtables[xu].shift = yshift;
        self.tables.subtables[xu].keys = newykeys as u32;
        self.tables.subtables[xu].max_keys = yslots as u32 * DD_MAX_SUBTABLE_DENSITY;
        let i = self.subtables[xu].bind_var;
        self.tables.subtables[xu].bind_var = self.subtables[yu].bind_var;
        self.tables.subtables[yu].bind_var = i;
        /* Adjust fields for lazy sifting. */
        let var_type = self.subtables[xu].var_type;
        self.tables.subtables[xu].var_type = self.subtables[yu].var_type;
        self.tables.subtables[yu].var_type = var_type;
        let i = self.subtables[xu].pair_index;
        self.tables.subtables[xu].pair_index = self.subtables[yu].pair_index;
        self.tables.subtables[yu].pair_index = i;
        let i = self.subtables[xu].var_handled;
        self.tables.subtables[xu].var_handled = self.subtables[yu].var_handled;
        self.tables.subtables[yu].var_handled = i;
        let group_type = self.subtables[xu].var_to_be_grouped;
        self.tables.subtables[xu].var_to_be_grouped = self.subtables[yu].var_to_be_grouped;
        self.tables.subtables[yu].var_to_be_grouped = group_type;

        self.tables.subtables[yu].nodelist = xlist;
        self.tables.subtables[yu].slots = xslots as u32;
        self.tables.subtables[yu].shift = xshift;
        self.tables.subtables[yu].keys = newxkeys as u32;
        self.tables.subtables[yu].max_keys = xslots as u32 * DD_MAX_SUBTABLE_DENSITY;

        self.tables.perm[xindex as usize] = y;
        self.tables.perm[yindex as usize] = x;
        self.tables.invperm[xu] = yindex;
        self.tables.invperm[yu] = xindex;

        self.tables.keys = self
            .keys
            .wrapping_add((newxkeys + newykeys - oldxkeys - oldykeys) as u32);

        self.keys.wrapping_sub(self.isolated) as i32
    }

    /// The `cuddSwapOutOfMem` exit of `cuddSwapInPlace`: puts the lists back and
    /// returns 0. Reached when the node arena is full (or by fault injection). As
    /// in C, the tables are left half swapped (CD-088).
    fn swap_out_of_mem(&mut self, xu: usize, yu: usize, xlist: Vec<DdNode>, ylist: Vec<DdNode>) -> i32 {
        use std::io::Write;
        let _ = writeln!(self.err, "Error: cuddSwapInPlace out of memory");
        self.tables.subtables[xu].nodelist = xlist;
        self.tables.subtables[yu].nodelist = ylist;
        0
    }

    /// Port of `cuddBddAlignToZdd`: reorders BDD variables according to the
    /// order of the ZDD variables.
    ///
    /// The number of ZDD variables must be a multiple of the number of BDD
    /// variables. Let `M` be the ratio of the two numbers; the ZDD variables
    /// from `M*i` to `(M+1)*i-1` correspond to BDD variable `i`. This
    /// function should be normally called from `Cudd_zddReduceHeap`, which
    /// clears the cache. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "cuddBddAlignToZdd")]
    pub(crate) fn cudd_bdd_align_to_zdd(&mut self) -> i32 {
        /* We assume that a ratio of 0 is OK. */
        if self.size == 0 {
            return 1;
        }

        let m = self.size_z / self.size;
        /* Check whether the number of ZDD variables is a multiple of the
        ** number of BDD variables.
        */
        if m * self.size != self.size_z {
            return 0;
        }
        /* Create and initialize the inverse permutation array. */
        let mut invperm = vec![0i32; self.size as usize];
        let mut i = 0;
        while i < self.size_z {
            let index_z = self.invperm_z[i as usize];
            let index = index_z / m;
            invperm[(i / m) as usize] = index;
            i += m;
        }
        /* Eliminate dead nodes. Do not scan the cache again, because we
        ** assume that Cudd_zddReduceHeap has already cleared it.
        */
        self.cudd_garbage_collect(0);

        /* Initialize number of isolated projection functions. */
        self.tables.isolated = 0;
        for i in 0..self.size as usize {
            if self.node(self.vars[i]).ref_ == 1 {
                self.tables.isolated += 1;
            }
        }

        /* Initialize the interaction matrix. */
        let result = self.cudd_init_interact();
        if result == 0 {
            return 0;
        }

        let result = self.dd_shuffle(&invperm);
        drop(invperm);
        /* Free interaction matrix. */
        self.tables.interact = Vec::new();
        /* Fix the BDD variable group tree. */
        let tree = self.tree;
        self.bdd_fix_tree(tree);
        result
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `ddSwapAny`: swaps any two variables. Returns the set of
    /// moves, or `None` if memory is exhausted.
    #[doc(alias = "ddSwapAny")]
    fn dd_swap_any(&mut self, x: i32, y: i32) -> Option<MoveList> {
        let (mut x, mut y) = (x, y);
        if x > y {
            std::mem::swap(&mut x, &mut y);
        }

        let x_ref = x;
        let y_ref = y;

        let mut x_next = self.cudd_next_high(x);
        let mut y_next = self.cudd_next_low(y);
        let mut moves: MoveList = Vec::new();
        let mut limit_size = self.keys.wrapping_sub(self.isolated) as i32;
        let mut size;

        macro_rules! swap_and_record {
            ($a:expr, $b:expr) => {{
                size = self.cudd_swap_in_place($a, $b);
                if size == 0 {
                    self.cudd_free_moves(moves);
                    return None;
                }
                match self.cudd_new_move($a, $b, 0, size) {
                    Some(m) => moves.push(m),
                    None => {
                        self.cudd_free_moves(moves);
                        return None;
                    }
                }
            }};
        }

        loop {
            if x_next == y_next {
                swap_and_record!(x, x_next);
                swap_and_record!(y_next, y);
                swap_and_record!(x, x_next);

                std::mem::swap(&mut x, &mut y);
            } else if x == y_next {
                swap_and_record!(x, x_next);

                std::mem::swap(&mut x, &mut y);
            } else {
                swap_and_record!(x, x_next);
                swap_and_record!(y_next, y);

                x = x_next;
                y = y_next;
            }

            x_next = self.cudd_next_high(x);
            y_next = self.cudd_next_low(y);
            if x_next > y_ref {
                break;
            }

            if size as f64 > self.max_growth * limit_size as f64 {
                break;
            }
            if size < limit_size {
                limit_size = size;
            }
        }
        if y_next >= x_ref {
            swap_and_record!(y_next, y);
        }

        Some(moves)
    }

    /// Port of `ddSiftingAux`: given `xLow <= x <= xHigh` moves `x` up and
    /// down between the boundaries. Finds the best position and does the
    /// required changes. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "ddSiftingAux")]
    fn dd_sifting_aux(&mut self, x: i32, x_low: i32, x_high: i32) -> i32 {
        let mut x = x;
        let initial_size = self.keys.wrapping_sub(self.isolated) as i32;

        let mut move_down: MoveList = Vec::new();
        let mut move_up: MoveList = Vec::new();

        if x == x_low {
            move_down = match self.dd_sifting_down(x, x_high) {
                Some(m) => m,
                None => return 0,
            };
            /* At this point x --> xHigh unless bounding occurred. */
            /* Move backward and stop at best position. */
            let result = self.dd_sifting_backward(initial_size, &move_down);
            if result == 0 {
                self.cudd_free_moves(move_down);
                return 0;
            }
        } else if x == x_high {
            move_up = match self.dd_sifting_up(x, x_low) {
                Some(m) => m,
                None => return 0,
            };
            /* At this point x --> xLow unless bounding occurred. */
            /* Move backward and stop at best position. */
            let result = self.dd_sifting_backward(initial_size, &move_up);
            if result == 0 {
                self.cudd_free_moves(move_up);
                return 0;
            }
        } else if (x - x_low) > (x_high - x) {
            /* must go down first: shorter */
            move_down = match self.dd_sifting_down(x, x_high) {
                Some(m) => m,
                None => return 0,
            };
            /* At this point x --> xHigh unless bounding occurred. */
            if let Some(m) = move_down.last() {
                x = m.y;
            }
            move_up = match self.dd_sifting_up(x, x_low) {
                Some(m) => m,
                None => {
                    self.cudd_free_moves(move_down);
                    return 0;
                }
            };
            /* Move backward and stop at best position */
            let result = self.dd_sifting_backward(initial_size, &move_up);
            if result == 0 {
                self.cudd_free_moves(move_down);
                self.cudd_free_moves(move_up);
                return 0;
            }
        } else {
            /* must go up first: shorter */
            move_up = match self.dd_sifting_up(x, x_low) {
                Some(m) => m,
                None => return 0,
            };
            /* At this point x --> xLow unless bounding occurred. */
            if let Some(m) = move_up.last() {
                x = m.x;
            }
            move_down = match self.dd_sifting_down(x, x_high) {
                Some(m) => m,
                None => {
                    self.cudd_free_moves(move_up);
                    return 0;
                }
            };
            /* Move backward and stop at best position. */
            let result = self.dd_sifting_backward(initial_size, &move_down);
            if result == 0 {
                self.cudd_free_moves(move_down);
                self.cudd_free_moves(move_up);
                return 0;
            }
        }

        self.cudd_free_moves(move_down);
        self.cudd_free_moves(move_up);

        1
    }

    /// Port of `ddSiftingUp`: sifts a variable up.
    ///
    /// Moves `y` up until either it reaches the bound (`xLow`) or the size of
    /// the DD heap increases too much. Returns the set of moves in case of
    /// success; `None` if memory is full.
    #[doc(alias = "ddSiftingUp")]
    fn dd_sifting_up(&mut self, y: i32, x_low: i32) -> Option<MoveList> {
        let mut y = y;
        let mut moves: MoveList = Vec::new();
        let yindex = self.invperm[y as usize];

        /* Initialize the lower bound.
        ** The part of the DD below y will not change.
        ** The part of the DD above y that does not interact with y will not
        ** change. The rest may vanish in the best case, except for
        ** the nodes at level xLow, which will not vanish, regardless.
        */
        let mut l = self.keys.wrapping_sub(self.isolated) as i32;
        let mut limit_size = l;
        for x in (x_low + 1)..y {
            let xindex = self.invperm[x as usize];
            if self.cudd_test_interact(xindex, yindex) != 0 {
                let isolated = (self.node(self.vars[xindex as usize]).ref_ == 1) as i32;
                l -= self.subtables[x as usize].keys as i32 - isolated;
            }
        }
        let isolated = (self.node(self.vars[yindex as usize]).ref_ == 1) as i32;
        l -= self.subtables[y as usize].keys as i32 - isolated;

        let mut x = self.cudd_next_low(y);
        while x >= x_low && l <= limit_size {
            let xindex = self.invperm[x as usize];
            let size = self.cudd_swap_in_place(x, y);
            if size == 0 {
                self.cudd_free_moves(moves);
                return None;
            }
            /* Update the lower bound. */
            if self.cudd_test_interact(xindex, yindex) != 0 {
                let isolated = (self.node(self.vars[xindex as usize]).ref_ == 1) as i32;
                l += self.subtables[y as usize].keys as i32 - isolated;
            }
            match self.cudd_new_move(x, y, 0, size) {
                Some(m) => moves.push(m),
                None => {
                    self.cudd_free_moves(moves);
                    return None;
                }
            }
            if size as f64 > limit_size as f64 * self.max_growth {
                break;
            }
            if size < limit_size {
                limit_size = size;
            }
            y = x;
            x = self.cudd_next_low(y);
        }
        Some(moves)
    }

    /// Port of `ddSiftingDown`: sifts a variable down.
    ///
    /// Moves `x` down until either it reaches the bound (`xHigh`) or the size
    /// of the DD heap increases too much. Returns the set of moves in case of
    /// success; `None` if memory is full.
    #[doc(alias = "ddSiftingDown")]
    fn dd_sifting_down(&mut self, x: i32, x_high: i32) -> Option<MoveList> {
        let mut x = x;
        let mut moves: MoveList = Vec::new();
        /* Initialize R */
        let xindex = self.invperm[x as usize];
        let mut size = self.keys.wrapping_sub(self.isolated) as i32;
        let mut limit_size = size;
        let mut r = 0i32;
        let mut y = x_high;
        while y > x {
            let yindex = self.invperm[y as usize];
            if self.cudd_test_interact(xindex, yindex) != 0 {
                let isolated = (self.node(self.vars[yindex as usize]).ref_ == 1) as i32;
                r += self.subtables[y as usize].keys as i32 - isolated;
            }
            y -= 1;
        }

        y = self.cudd_next_high(x);
        while y <= x_high && size - r < limit_size {
            /* Update upper bound on node decrease. */
            let yindex = self.invperm[y as usize];
            if self.cudd_test_interact(xindex, yindex) != 0 {
                let isolated = (self.node(self.vars[yindex as usize]).ref_ == 1) as i32;
                r -= self.subtables[y as usize].keys as i32 - isolated;
            }
            size = self.cudd_swap_in_place(x, y);
            if size == 0 {
                self.cudd_free_moves(moves);
                return None;
            }
            match self.cudd_new_move(x, y, 0, size) {
                Some(m) => moves.push(m),
                None => {
                    self.cudd_free_moves(moves);
                    return None;
                }
            }
            if size as f64 > limit_size as f64 * self.max_growth {
                break;
            }
            if size < limit_size {
                limit_size = size;
            }
            x = y;
            y = self.cudd_next_high(x);
        }
        Some(moves)
    }

    /// Port of `ddSiftingBackward`: given a set of moves, returns the DD heap
    /// to the position giving the minimum size. In case of ties, returns to
    /// the closest position giving the minimum size. Returns 1 in case of
    /// success; 0 otherwise.
    #[doc(alias = "ddSiftingBackward")]
    fn dd_sifting_backward(&mut self, size: i32, moves: &MoveList) -> i32 {
        let mut size = size;
        for m in moves.iter().rev() {
            if m.size < size {
                size = m.size;
            }
        }

        for m in moves.iter().rev() {
            if m.size == size {
                return 1;
            }
            let res = self.cudd_swap_in_place(m.x, m.y);
            if res == 0 {
                return 0;
            }
        }

        1
    }

    /// Port of `ddReorderPreprocess`: prepares the DD heap for dynamic
    /// reordering.
    ///
    /// Does garbage collection, to guarantee that there are no dead nodes;
    /// clears the cache, which is invalidated by dynamic reordering;
    /// initializes the number of isolated projection functions; and
    /// initializes the interaction matrix. Returns 1 in case of success; 0
    /// otherwise.
    #[doc(alias = "ddReorderPreprocess")]
    pub(crate) fn dd_reorder_preprocess(&mut self) -> i32 {
        /* Clear the cache. */
        self.cudd_cache_flush();
        self.cudd_local_cache_clear_all();

        /* Eliminate dead nodes. Do not scan the cache again. */
        self.cudd_garbage_collect(0);

        /* Initialize number of isolated projection functions. */
        self.tables.isolated = 0;
        for i in 0..self.size as usize {
            if self.node(self.vars[i]).ref_ == 1 {
                self.tables.isolated += 1;
            }
        }

        /* Initialize the interaction matrix. */
        let res = self.cudd_init_interact();
        if res == 0 {
            return 0;
        }

        1
    }

    /// Port of `ddReorderPostprocess`: cleans up at the end of reordering
    /// (frees the interaction matrix).
    #[doc(alias = "ddReorderPostprocess")]
    pub(crate) fn dd_reorder_postprocess(&mut self) -> i32 {
        /* Free interaction matrix. */
        self.tables.interact = Vec::new();

        1
    }

    /// Port of `ddShuffle` (cuddReorder.c): reorders variables according to
    /// a given permutation.
    ///
    /// The i-th permutation array contains the index of the variable that
    /// should be brought to the i-th level. Assumes that no dead nodes are
    /// present and that the interaction matrix is properly initialized. The
    /// reordering is achieved by a series of upward sifts. Returns 1 if
    /// successful; 0 otherwise.
    #[doc(alias = "ddShuffle")]
    pub(crate) fn dd_shuffle(&mut self, permutation: &[i32]) -> i32 {
        self.dd_total_number_swapping = 0;

        let numvars = self.size;

        for level in 0..numvars {
            let index = permutation[level as usize];
            let position = self.perm[index as usize];
            let result = self.dd_sift_up(position, level);
            if result == 0 {
                return 0;
            }
        }

        1
    }

    /// Port of `ddSiftUp` (cuddReorder.c): moves one variable up.
    ///
    /// Takes a variable from position `x` and sifts it up to position
    /// `xLow`; `xLow` should be less than or equal to `x`. Returns 1 if
    /// successful; 0 otherwise.
    #[doc(alias = "ddSiftUp")]
    pub(crate) fn dd_sift_up(&mut self, x: i32, x_low: i32) -> i32 {
        let mut x = x;
        let mut y = self.cudd_next_low(x);
        while y >= x_low {
            let size = self.cudd_swap_in_place(y, x);
            if size == 0 {
                return 0;
            }
            x = y;
            y = self.cudd_next_low(x);
        }
        1
    }

    /// Port of `bddFixTree`: fixes the BDD variable group tree after a
    /// shuffle. Assumes that the order of the variables in a terminal node
    /// has not been changed.
    #[doc(alias = "bddFixTree")]
    fn bdd_fix_tree(&mut self, treenode: Option<MtrNode>) {
        let Some(t) = treenode else { return };
        let index = self.mtr[t].index;
        self.mtr[t].low = if (index as i32) < self.size { self.perm[index as usize] as u32 } else { index };
        if self.mtr[t].child.is_some() {
            let c = self.mtr[t].child;
            self.bdd_fix_tree(c);
        }
        if self.mtr[t].younger.is_some() {
            let y = self.mtr[t].younger;
            self.bdd_fix_tree(y);
        }
        if let Some(p) = self.mtr[t].parent {
            if self.mtr[t].low < self.mtr[p].low {
                self.mtr[p].low = self.mtr[t].low;
                self.mtr[p].index = self.mtr[t].index;
            }
        }
    }

    /// Port of `ddUpdateMtrTree`: updates the BDD variable group tree before
    /// a shuffle. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "ddUpdateMtrTree")]
    fn dd_update_mtr_tree(&mut self, treenode: Option<MtrNode>, perm: &[i32], invperm: &[i32]) -> i32 {
        let Some(t) = treenode else { return 1 };

        let mut min_level = CUDD_MAXINDEX as i32;
        let mut max_level = 0;
        let mut min_index = -1;
        /* i : level */
        let low = self.mtr[t].low;
        let tsize = self.mtr[t].size;
        let mut i = low;
        while i < low.wrapping_add(tsize) {
            let (index, level) = self.tree_level_entry(i, perm);
            if level < min_level {
                min_level = level;
                min_index = index;
            }
            if level > max_level {
                max_level = level;
            }
            i += 1;
        }
        let size = (max_level - min_level + 1) as u32;
        if min_index == -1 {
            return 0;
        }
        if size == tsize {
            self.mtr[t].low = min_level as u32;
            self.mtr[t].index = min_index as u32;
        } else {
            return 0;
        }

        if self.mtr[t].child.is_some() {
            let c = self.mtr[t].child;
            if self.dd_update_mtr_tree(c, perm, invperm) == 0 {
                return 0;
            }
        }
        if self.mtr[t].younger.is_some() {
            let y = self.mtr[t].younger;
            if self.dd_update_mtr_tree(y, perm, invperm) == 0 {
                return 0;
            }
        }
        1
    }

    /// `index = table->invperm[i]; level = perm[index];` for the tree
    /// checks of `Cudd_ShuffleHeap`. A group may extend past the variables
    /// in use; C then reads uninitialized entries (or past the end) of
    /// `invperm` and of the local `perm`. The port uses the convention of
    /// `Cudd_MakeTreeNode` for such levels: position equals index. See
    /// PROGRESS.md, deviations.
    fn tree_level_entry(&self, i: u32, perm: &[i32]) -> (i32, i32) {
        if (i as i32) < self.size {
            let index = self.invperm[i as usize];
            (index, perm[index as usize])
        } else {
            (i as i32, i as i32)
        }
    }

    /// Port of `ddCheckPermuation`: checks the BDD variable group tree before
    /// a shuffle. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "ddCheckPermuation")]
    fn dd_check_permuation(&self, treenode: Option<MtrNode>, perm: &[i32], invperm: &[i32]) -> i32 {
        let Some(t) = treenode else { return 1 };

        let mut min_level = self.size;
        let mut max_level = 0;
        /* i : level */
        let low = self.mtr[t].low;
        let tsize = self.mtr[t].size;
        let mut i = low;
        while i < low.wrapping_add(tsize) {
            let (_index, level) = self.tree_level_entry(i, perm);
            if level < min_level {
                min_level = level;
            }
            if level > max_level {
                max_level = level;
            }
            i += 1;
        }
        let size = (max_level - min_level + 1) as u32;
        if size != tsize {
            return 0;
        }

        if let Some(c) = self.mtr[t].child {
            if self.dd_check_permuation(Some(c), perm, invperm) == 0 {
                return 0;
            }
        }
        if let Some(y) = self.mtr[t].younger {
            if self.dd_check_permuation(Some(y), perm, invperm) == 0 {
                return 0;
            }
        }
        1
    }
}
