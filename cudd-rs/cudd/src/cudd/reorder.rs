//! Functions for dynamic variable reordering (partial port of
//! `cuddReorder.c`).
//!
//! Ported faithfully: `Cudd_ReduceHeap` (top level: thresholds, counters,
//! hooks, pre/post-processing, `nextDyn` update, `reordered` flag),
//! `ddReorderPreprocess`, `ddReorderPostprocess`.
//!
//! TODO(G2): the reordering algorithms themselves. `cuddTreeSifting` and
//! `cuddInitInteract` are stubs that leave the order unchanged and succeed;
//! `cuddBddAlignToZdd` performs only its garbage collection and bookkeeping.
//! Everything else in `cuddReorder.c` (swapping, sifting, shuffling, ...) is
//! not ported yet.

use super::cudd_h::*;
use super::cudd_int::*;
use super::port_util::util_cpu_time;

impl DdManager {
    /// Port of `Cudd_ReduceHeap`: main dynamic reordering routine.
    ///
    /// Calls one of the possible reordering procedures (currently a stub,
    /// see the module documentation). Returns 1 in case of success; 0
    /// otherwise.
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
        let hooks = self.pre_reordering_hook.clone();
        for hook in hooks {
            let res = hook(self, "BDD", heuristic as usize);
            if res == 0 {
                return 0;
            }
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
        let hooks = self.post_reordering_hook.clone();
        for hook in hooks {
            let res = hook(self, "BDD", local_time as usize);
            if res == 0 {
                return 0;
            }
        }
        /* Update cumulative reordering time. */
        self.reord_time = self.reord_time.wrapping_add(util_cpu_time().wrapping_sub(local_time));

        result
    }

    /// Port of `cuddTreeSifting`.
    ///
    /// TODO(G2): stub. Leaves the variable order unchanged and reports
    /// success.
    pub(crate) fn cudd_tree_sifting(&mut self, _method: CuddReorderingType) -> i32 {
        1
    }

    /// Port of `cuddInitInteract`.
    ///
    /// TODO(G2): stub (the interaction matrix is not built yet).
    pub(crate) fn cudd_init_interact(&mut self) -> i32 {
        1
    }

    /// Port of `cuddBddAlignToZdd`: reorders BDD variables according to the
    /// order of the ZDD variables.
    ///
    /// TODO(G2): the final `cuddShuffleHeap` call is missing; only the
    /// preliminary checks, garbage collection and isolated-variable count are
    /// performed.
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
        /* Eliminate dead nodes. Do not scan the cache again, because we
        ** assume that Cudd_zddReduceHeap has already cleared it.
        */
        self.cudd_garbage_collect(0);

        /* Initialize number of isolated projection functions. */
        self.isolated = 0;
        for i in 0..self.size as usize {
            if self.node(self.vars[i]).ref_ == 1 {
                self.isolated += 1;
            }
        }

        /* Initialize the interaction matrix. */
        if self.cudd_init_interact() == 0 {
            return 0;
        }
        // TODO(G2): result = cuddShuffleHeap(table, invperm);
        1
    }

    /// Port of `ddReorderPreprocess`: prepares the DD heap for dynamic
    /// reordering (clears the caches, collects garbage, counts the isolated
    /// projection functions and initializes the interaction matrix).
    pub(crate) fn dd_reorder_preprocess(&mut self) -> i32 {
        /* Clear the cache. */
        self.cudd_cache_flush();
        self.cudd_local_cache_clear_all();

        /* Eliminate dead nodes. Do not scan the cache again. */
        self.cudd_garbage_collect(0);

        /* Initialize number of isolated projection functions. */
        self.isolated = 0;
        for i in 0..self.size as usize {
            if self.node(self.vars[i]).ref_ == 1 {
                self.isolated += 1;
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
    pub(crate) fn dd_reorder_postprocess(&mut self) -> i32 {
        // TODO(G2): FREE(table->interact);
        1
    }
}
