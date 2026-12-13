//! Procedures for dynamic variable ordering of ZDDs (partial port of
//! `cuddZddReord.c`).
//!
//! Ported faithfully: `Cudd_zddReduceHeap` (top level), `zddReorderPreprocess`,
//! `zddReorderPostprocess`.
//!
//! TODO(G2): `cuddZddTreeSifting` is a stub that leaves the order unchanged
//! and succeeds; `cuddZddAlignToBdd` performs only its checks and garbage
//! collection (the `zddShuffle` call is missing). The rest of the file
//! (swapping, sifting, shuffling) is not ported yet.

use super::cudd_h::*;
use super::cudd_int::*;
use super::port_util::util_cpu_time;

/// `DD_MAX_SUBTABLE_SPARSITY`.
const DD_MAX_SUBTABLE_SPARSITY: u32 = 8;

impl DdManager {
    /// Port of `Cudd_zddReduceHeap`: main dynamic reordering routine for
    /// ZDDs. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "Cudd_zddReduceHeap")]
    pub fn zdd_reduce_heap(&mut self, heuristic: CuddReorderingType, minsize: i32) -> i32 {
        let mut heuristic = heuristic;

        /* Don't reorder if there are too many dead nodes. */
        if self.keys_z.wrapping_sub(self.dead_z) < minsize as u32 {
            return 1;
        }

        if heuristic == CuddReorderingType::Same {
            heuristic = self.auto_method_z;
        }
        if heuristic == CuddReorderingType::None {
            return 1;
        }

        /* This call to Cudd_zddReduceHeap does initiate reordering. Therefore
        ** we count it.
        */
        self.reorderings = self.reorderings.wrapping_add(1);

        let local_time = util_cpu_time();

        /* Run the hook functions. */
        let hooks = self.pre_reordering_hook.clone();
        for hook in hooks {
            let res = hook(self, "ZDD", heuristic as usize);
            if res == 0 {
                return 0;
            }
        }

        /* Clear the cache and collect garbage. */
        self.zdd_reorder_preprocess();
        self.zdd_total_number_swapping = 0;

        let result = self.cudd_zdd_tree_sifting(heuristic);

        if result == 0 {
            return 0;
        }

        if self.zdd_reorder_postprocess() == 0 {
            return 0;
        }

        if self.realign_z != 0 && self.cudd_bdd_align_to_zdd() == 0 {
            return 0;
        }

        let next_dyn = self.keys_z.wrapping_mul(DD_DYN_RATIO);
        if self.reorderings < 20 || next_dyn > self.next_dyn {
            self.next_dyn = next_dyn;
        } else {
            self.next_dyn = self.next_dyn.wrapping_add(20);
        }

        self.reordered = 1;

        /* Run hook functions. */
        let hooks = self.post_reordering_hook.clone();
        for hook in hooks {
            let res = hook(self, "ZDD", local_time as usize);
            if res == 0 {
                return 0;
            }
        }
        /* Update cumulative reordering time. */
        self.reord_time = self.reord_time.wrapping_add(util_cpu_time().wrapping_sub(local_time));

        result
    }

    /// Port of `cuddZddAlignToBdd`: reorders ZDD variables according to the
    /// order of the BDD variables.
    ///
    /// TODO(G2): the `zddShuffle` call and `zddFixTree` are missing; only the
    /// checks and the garbage collection are performed.
    pub(crate) fn cudd_zdd_align_to_bdd(&mut self) -> i32 {
        /* We assume that a ratio of 0 is OK. */
        if self.size_z == 0 {
            return 1;
        }

        let m = self.size_z / self.size;
        /* Check whether the number of ZDD variables is a multiple of the
        ** number of BDD variables.
        */
        if m * self.size != self.size_z {
            return 0;
        }
        /* Eliminate dead nodes. Do not scan the cache again, because we
        ** assume that Cudd_ReduceHeap has already cleared it.
        */
        self.cudd_garbage_collect(0);
        // TODO(G2): result = zddShuffle(table, invpermZ); zddFixTree(...)
        1
    }

    /// Port of `cuddZddTreeSifting`.
    ///
    /// TODO(G2): stub. Leaves the ZDD variable order unchanged and reports
    /// success.
    pub(crate) fn cudd_zdd_tree_sifting(&mut self, _method: CuddReorderingType) -> i32 {
        1
    }

    /// Port of `zddReorderPreprocess`: prepares the ZDD heap for dynamic
    /// reordering (clears the cache and collects garbage).
    fn zdd_reorder_preprocess(&mut self) {
        /* Clear the cache. */
        self.cudd_cache_flush();

        /* Eliminate dead nodes. Do not scan the cache again. */
        self.cudd_garbage_collect(0);
    }

    /// Port of `zddReorderPostprocess`: shrinks almost empty ZDD subtables at
    /// the end of reordering to guarantee that they have a reasonable load
    /// factor. However, if there many nodes are being reclaimed, then no
    /// resizing occurs. Returns 1 in case of success; 0 otherwise.
    fn zdd_reorder_postprocess(&mut self) -> i32 {
        /* If we have very many reclaimed nodes, we do not want to shrink
        ** the subtables, because this will lead to more garbage
        ** collections. More garbage collections mean shorter mean life for
        ** nodes with zero reference count; hence lower probability of finding
        ** a result in the cache.
        */
        if self.reclaimed > self.allocated * 0.5 {
            return 1;
        }

        /* Resize subtables. */
        for i in 0..self.size_z as usize {
            let oldslots = self.subtable_z[i].slots;
            if oldslots < self.subtable_z[i].keys.wrapping_mul(DD_MAX_SUBTABLE_SPARSITY)
                || oldslots <= self.init_slots
            {
                continue;
            }
            let slots = oldslots >> 1;
            let oldnodelist = std::mem::replace(
                &mut self.subtable_z[i].nodelist,
                vec![DdNode::NULL; slots as usize],
            );
            self.subtable_z[i].slots = slots;
            self.subtable_z[i].shift += 1;
            self.subtable_z[i].max_keys = slots * DD_MAX_SUBTABLE_DENSITY;

            let shift = self.subtable_z[i].shift;
            for &head in oldnodelist.iter() {
                let mut node = head;
                while !node.is_null() {
                    let next = self.node(node).next;
                    let posn = dd_hash(
                        uptr(self.cudd_t(node).ptr()),
                        uptr(self.cudd_e(node).ptr()),
                        shift,
                    ) as usize;
                    self.nodes[node.idx()].next = self.subtable_z[i].nodelist[posn];
                    self.subtable_z[i].nodelist[posn] = node;
                    node = next;
                }
            }

            self.memused = self
                .memused
                .wrapping_sub((oldslots - slots) as usize * SIZEOF_PTR);
            self.slots = self.slots.wrapping_sub(oldslots - slots);
            self.min_dead = (self.gc_frac * self.slots as f64) as u32;
            self.cache_slack = std::cmp::min(
                self.max_cache_hard,
                DD_MAX_CACHE_TO_SLOTS_RATIO.wrapping_mul(self.slots),
            ) as i32
                - 2 * self.cache_slots as i32;
        }
        /* We don't look at the constant subtable, because it is not
        ** affected by reordering.
        */

        1
    }
}
