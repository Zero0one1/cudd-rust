//! Procedures to approximate a given BDD (port of `cuddApprox.c`).
//!
//! Shiple's underapproximation (`Cudd_UnderApprox`), the remapping
//! underapproximation (`Cudd_RemapUnderApprox`) and the biased remapping
//! underapproximation (`Cudd_BiasedUnderApprox`), with their superset
//! counterparts.
//!
//! As in C, the per-node information lives in one contiguous page
//! (`Vec<NodeData>`) that is reached through a generic `DdHashTable`
//! (the C table stores `NodeData *`; here it stores the page index).
//! The level queues are `DdLevelQueue<GlobalQueueItem>` and
//! `DdLevelQueue<LocalQueueItem>`; the node of a C queue item is the
//! queue key. Blocks compiled only with `DD_DEBUG` are not ported.

use std::io::Write;

use super::cudd_h::*;
use super::cudd_int::*;
use super::lcache::DdHashTable;
use super::level_q::{DdLevelQueue, LQ_NIL};

const NOTHING: i8 = 0;
const REPLACE_T: i8 = 1;
const REPLACE_E: i8 = 2;
const REPLACE_N: i8 = 3;
const REPLACE_TT: i8 = 4;
const REPLACE_TE: i8 = 5;

const DONT_CARE: i32 = 0;
const CARE: i32 = 1;
const TOTAL_CARE: i32 = 2;
const CARE_ERROR: i32 = 3;

/// `DBL_MAX_EXP` from `<float.h>`.
const DBL_MAX_EXP: i32 = f64::MAX_EXP;

/// Port of `NodeData`: information stored on each node.
///
/// It keeps the number of minterms of the function rooted at this node in
/// terms of the number of variables specified by the user; the number of
/// minterms of the complement; the reference count of the node from within
/// the root function; the flag that says whether the node intersects the
/// care set; the flag that says whether the node should be replaced and
/// how; the results of subsetting in both phases.
#[derive(Clone, Copy, Default)]
struct NodeData {
    /// minterms for the regular node
    minterms_p: f64,
    /// minterms for the complemented node
    minterms_n: f64,
    /// references from within this function
    function_ref: i32,
    /// node intersects care set
    care: i8,
    /// replacement decision
    replace: i8,
    /// 1: even; 2: odd; 3: both
    parity: i16,
    /// result for even parity
    result_p: DdNode,
    /// result for odd parity
    result_n: DdNode,
}

/// Port of `ApproxInfo`: main bookkeeping data structure for the
/// approximation algorithms.
struct ApproxInfo {
    /// one constant
    one: DdNode,
    /// BDD zero constant
    zero: DdNode,
    /// per-node information
    page: Vec<NodeData>,
    /// hash table to access the per-node info (value: index in `page`)
    table: DdHashTable,
    /// index of the current node
    index: i32,
    /// max number of minterms
    max: f64,
    /// how many nodes are left
    size: i32,
    /// how many minterms are left
    minterms: f64,
}

impl ApproxInfo {
    /// `(NodeData *) cuddHashTableGenericLookup(info->table, node)`.
    #[inline]
    fn lookup(&self, node: DdNode) -> Option<usize> {
        self.table.cudd_hash_table_generic_lookup(node)
    }
}

/// Port of `GlobalQueueItem`: item of the queue used in the levelized
/// traversal of the BDD (the node is the queue key).
#[derive(Clone, Copy, Default, Debug)]
struct GlobalQueueItem {
    impact_p: f64,
    impact_n: f64,
}

/// Port of `LocalQueueItem`: type of the item of the local queue (the
/// node is the queue key).
#[derive(Clone, Copy, Default, Debug)]
struct LocalQueueItem {
    local_ref: i32,
}

impl DdManager {
    /// Port of `Cudd_UnderApprox`: extracts a dense subset from a BDD with
    /// Shiple's underapproximation method.
    ///
    /// This procedure uses a variant of Tom Shiple's underapproximation
    /// method. The main difference from the original method is that density
    /// is used as cost function. The parameter `num_vars` is the maximum
    /// number of variables to be used in minterm calculation. If 0 is
    /// passed, a value is computed that avoids overflow. Returns the subset
    /// if successful; `None` if the procedure runs out of memory.
    #[doc(alias = "Cudd_UnderApprox")]
    pub fn under_approx(&mut self, f: DdNode, num_vars: i32, threshold: i32, safe: i32, quality: f64) -> Option<DdNode> {
        let mut subset;
        loop {
            self.reordered = 0;
            subset = self.cudd_under_approx(f, num_vars, threshold, safe, quality);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        subset
    }

    /// Port of `Cudd_OverApprox`: extracts a dense superset from a BDD with
    /// Shiple's underapproximation method (applied to the complement).
    #[doc(alias = "Cudd_OverApprox")]
    pub fn over_approx(&mut self, f: DdNode, num_vars: i32, threshold: i32, safe: i32, quality: f64) -> Option<DdNode> {
        let g = f.not();
        let mut subset;
        loop {
            self.reordered = 0;
            subset = self.cudd_under_approx(g, num_vars, threshold, safe, quality);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        subset.map(|s| s.not())
    }

    /// Port of `Cudd_RemapUnderApprox`: extracts a dense subset from a BDD
    /// with the remapping underapproximation method.
    #[doc(alias = "Cudd_RemapUnderApprox")]
    pub fn remap_under_approx(&mut self, f: DdNode, num_vars: i32, threshold: i32, quality: f64) -> Option<DdNode> {
        let mut subset;
        loop {
            self.reordered = 0;
            subset = self.cudd_remap_under_approx(f, num_vars, threshold, quality);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        subset
    }

    /// Port of `Cudd_RemapOverApprox`: extracts a dense superset from a BDD
    /// with the remapping underapproximation method (applied to the
    /// complement).
    #[doc(alias = "Cudd_RemapOverApprox")]
    pub fn remap_over_approx(&mut self, f: DdNode, num_vars: i32, threshold: i32, quality: f64) -> Option<DdNode> {
        let g = f.not();
        let mut subset;
        loop {
            self.reordered = 0;
            subset = self.cudd_remap_under_approx(g, num_vars, threshold, quality);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        subset.map(|s| s.not())
    }

    /// Port of `Cudd_BiasedUnderApprox`: extracts a dense subset from a BDD
    /// with the biased underapproximation method.
    ///
    /// The bias is a function. This procedure tries to approximate where
    /// the bias is 0 and preserve the given function where the bias is 1.
    #[doc(alias = "Cudd_BiasedUnderApprox")]
    pub fn biased_under_approx(
        &mut self,
        f: DdNode,
        b: DdNode,
        num_vars: i32,
        threshold: i32,
        quality1: f64,
        quality0: f64,
    ) -> Option<DdNode> {
        let mut subset;
        loop {
            self.reordered = 0;
            subset = self.cudd_biased_under_approx(f, b, num_vars, threshold, quality1, quality0);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        subset
    }

    /// Port of `Cudd_BiasedOverApprox`: extracts a dense superset from a
    /// BDD with the biased underapproximation method (applied to the
    /// complement).
    #[doc(alias = "Cudd_BiasedOverApprox")]
    pub fn biased_over_approx(
        &mut self,
        f: DdNode,
        b: DdNode,
        num_vars: i32,
        threshold: i32,
        quality1: f64,
        quality0: f64,
    ) -> Option<DdNode> {
        let g = f.not();
        let mut subset;
        loop {
            self.reordered = 0;
            subset = self.cudd_biased_under_approx(g, b, num_vars, threshold, quality1, quality0);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        subset.map(|s| s.not())
    }

    /// Releases the bookkeeping of an approximation (`FREE(info->page);
    /// cuddHashTableGenericQuit(info->table); FREE(info)`).
    fn approx_info_free(info: ApproxInfo) {
        info.table.cudd_hash_table_generic_quit();
    }

    /// Port of `cuddUnderApprox`: applies Tom Shiple's underapproximation
    /// algorithm.
    ///
    /// Proceeds in three phases: collect information on each node in the
    /// BDD (DFS); traverse the BDD top-down and compute for each node
    /// whether its elimination increases density; traverse the BDD via DFS
    /// and actually perform the elimination.
    #[doc(alias = "cuddUnderApprox")]
    pub(crate) fn cudd_under_approx(
        &mut self,
        f: DdNode,
        num_vars: i32,
        threshold: i32,
        safe: i32,
        quality: f64,
    ) -> Option<DdNode> {
        if f.is_null() {
            let _ = writeln!(self.err, "Cannot subset, nil object");
            return None;
        }

        if self.is_constant_int(f) {
            return Some(f);
        }

        /* Create table where node data are accessible via a hash table. */
        let mut info = match self.gather_info(f, num_vars, safe) {
            Some(i) => i,
            None => {
                let _ = writeln!(self.err, "Out-of-memory; Cannot subset");
                self.error_code = CUDD_MEMORY_OUT;
                return None;
            }
        };

        /* Mark nodes that should be replaced by zero. */
        let result = self.ua_mark_nodes(f, &mut info, threshold, safe, quality);
        if result == 0 {
            let _ = writeln!(self.err, "Out-of-memory; Cannot subset");
            Self::approx_info_free(info);
            self.error_code = CUDD_MEMORY_OUT;
            return None;
        }

        /* Build the result. */
        let subset = self.ua_build_subset(f, &mut info);
        if let Some(s) = subset {
            self.report_wrong_prediction(info.size, s);
        }
        Self::approx_info_free(info);

        subset
    }

    /// The `#if 1` block shared by the three approximation procedures:
    /// warns if the predicted size is smaller than the actual one.
    fn report_wrong_prediction(&mut self, predicted: i32, subset: DdNode) {
        if predicted < self.dag_size(subset) {
            let actual = self.dag_size(subset);
            let _ = writeln!(self.err, "Wrong prediction: {} versus actual {}", predicted, actual);
        }
    }

    /// Port of `cuddRemapUnderApprox`: applies the remapping
    /// underapproximation algorithm.
    #[doc(alias = "cuddRemapUnderApprox")]
    pub(crate) fn cudd_remap_under_approx(
        &mut self,
        f: DdNode,
        num_vars: i32,
        threshold: i32,
        quality: f64,
    ) -> Option<DdNode> {
        if f.is_null() {
            let _ = writeln!(self.err, "Cannot subset, nil object");
            self.error_code = CUDD_INVALID_ARG;
            return None;
        }

        if self.is_constant_int(f) {
            return Some(f);
        }

        /* Create table where node data are accessible via a hash table. */
        let mut info = match self.gather_info(f, num_vars, CUDD_TRUE) {
            Some(i) => i,
            None => {
                let _ = writeln!(self.err, "Out-of-memory; Cannot subset");
                self.error_code = CUDD_MEMORY_OUT;
                return None;
            }
        };

        /* Mark nodes that should be replaced by zero. */
        let result = self.ra_mark_nodes(f, &mut info, threshold, quality);
        if result == 0 {
            let _ = writeln!(self.err, "Out-of-memory; Cannot subset");
            Self::approx_info_free(info);
            self.error_code = CUDD_MEMORY_OUT;
            return None;
        }

        /* Build the result. */
        let subset = self.ra_build_subset(f, &mut info);
        if let Some(s) = subset {
            self.report_wrong_prediction(info.size, s);
        }
        Self::approx_info_free(info);

        subset
    }

    /// Port of `cuddBiasedUnderApprox`: applies the biased remapping
    /// underapproximation algorithm.
    #[doc(alias = "cuddBiasedUnderApprox")]
    pub(crate) fn cudd_biased_under_approx(
        &mut self,
        f: DdNode,
        b: DdNode,
        num_vars: i32,
        threshold: i32,
        quality1: f64,
        quality0: f64,
    ) -> Option<DdNode> {
        if f.is_null() {
            let _ = writeln!(self.err, "Cannot subset, nil object");
            self.error_code = CUDD_INVALID_ARG;
            return None;
        }

        if self.is_constant_int(f) {
            return Some(f);
        }

        /* Create table where node data are accessible via a hash table. */
        let mut info = match self.gather_info(f, num_vars, CUDD_TRUE) {
            Some(i) => i,
            None => {
                let _ = writeln!(self.err, "Out-of-memory; Cannot subset");
                self.error_code = CUDD_MEMORY_OUT;
                return None;
            }
        };

        let mut cache = DdHashTable::cudd_hash_table_init(self, 2, 2)?;
        let result = self.ba_apply_bias(f.regular(), b, &mut info, &mut cache);
        if result == CARE_ERROR {
            let _ = writeln!(self.err, "Out-of-memory; Cannot subset");
            cache.cudd_hash_table_quit(self);
            Self::approx_info_free(info);
            self.error_code = CUDD_MEMORY_OUT;
            return None;
        }
        cache.cudd_hash_table_quit(self);

        /* Mark nodes that should be replaced by zero. */
        let result = self.ba_mark_nodes(f, &mut info, threshold, quality1, quality0);
        if result == 0 {
            let _ = writeln!(self.err, "Out-of-memory; Cannot subset");
            Self::approx_info_free(info);
            self.error_code = CUDD_MEMORY_OUT;
            return None;
        }

        /* Build the result. */
        let subset = self.ra_build_subset(f, &mut info);
        if let Some(s) = subset {
            self.report_wrong_prediction(info.size, s);
        }
        Self::approx_info_free(info);

        subset
    }

    /// Port of `updateParity`: recursively updates the parity of the paths
    /// reaching a node. Assumes that node is regular and propagates the
    /// invariant.
    #[doc(alias = "updateParity")]
    fn update_parity(&self, node: DdNode, info: &mut ApproxInfo, newparity: i32) {
        let info_n = match info.lookup(node) {
            Some(i) => i,
            None => return,
        };
        if (info.page[info_n].parity as i32 & newparity) != 0 {
            return;
        }
        info.page[info_n].parity |= newparity as i16;
        if self.is_constant_int(node) {
            return;
        }
        self.update_parity(self.cudd_t(node), info, newparity);
        let e = self.cudd_e(node);
        if e.is_complement() {
            self.update_parity(e.not(), info, 3 - newparity);
        } else {
            self.update_parity(e, info, newparity);
        }
    }

    /// Port of `gatherInfoAux`: recursively counts minterms and computes
    /// reference counts of each node in the BDD. Returns the page index of
    /// the node's data, or `None` on failure.
    #[doc(alias = "gatherInfoAux")]
    fn gather_info_aux(&self, node: DdNode, info: &mut ApproxInfo, parity: i32) -> Option<usize> {
        let n = node.regular();

        /* Check whether entry for this node exists. */
        if let Some(info_n) = info.lookup(n) {
            if parity != 0 {
                /* Update parity and propagate. */
                self.update_parity(n, info, 1 + node.is_complement() as i32);
            }
            return Some(info_n);
        }

        /* Compute the cofactors. */
        let nt = self.cudd_t(n).not_cond(n != node);
        let ne = self.cudd_e(n).not_cond(n != node);

        let info_t = self.gather_info_aux(nt, info, parity)?;
        let info_e = self.gather_info_aux(ne, info, parity)?;

        info.page[info_t].function_ref += 1;
        info.page[info_e].function_ref += 1;

        /* Point to the correct location in the page. */
        let info_n = info.index as usize;
        info.index += 1;
        let pt = info.page[info_t];
        let pe = info.page[info_e];
        let d = &mut info.page[info_n];
        d.parity |= (1 + node.is_complement() as i32) as i16;

        d.minterms_p = pt.minterms_p / 2.0;
        d.minterms_n = pt.minterms_n / 2.0;
        if ne.is_complement() ^ node.is_complement() {
            d.minterms_p += pe.minterms_n / 2.0;
            d.minterms_n += pe.minterms_p / 2.0;
        } else {
            d.minterms_p += pe.minterms_p / 2.0;
            d.minterms_n += pe.minterms_n / 2.0;
        }

        /* Insert entry for the node in the table. */
        if info.table.cudd_hash_table_generic_insert(n, info_n) == 0 {
            return None;
        }
        Some(info_n)
    }

    /// Port of `gatherInfo`: gathers information about each node.
    ///
    /// Counts minterms and computes reference counts of each node in the
    /// BDD. The minterm count is separately computed for the node and its
    /// complement. This is to avoid cancellation errors.
    #[doc(alias = "gatherInfo")]
    fn gather_info(&mut self, node: DdNode, num_vars: i32, parity: i32) -> Option<ApproxInfo> {
        /* If user did not give numVars value, set it to the maximum
        ** exponent that the pow function can take. The -1 is due to the
        ** discrepancy in the value that pow takes and the value that
        ** log gives.
        */
        let num_vars = if num_vars == 0 { DBL_MAX_EXP - 1 } else { num_vars };

        let max = 2.0f64.powf(num_vars as f64);
        let one = self.dd_one();
        let zero = one.not();
        let size = self.dag_size(node);
        /* All the information gathered will be stored in a contiguous
        ** piece of memory, which is allocated here. This can be done
        ** efficiently because we have counted the number of nodes of the
        ** BDD. info->index points to the next available entry in the array
        ** that stores the per-node information. */
        let page = vec![NodeData::default(); size.max(0) as usize]; /* clear all page */
        let table = DdHashTable::cudd_hash_table_init(self, 1, size as u32)?;
        let mut info = ApproxInfo { one, zero, page, table, index: 0, max, size, minterms: 0.0 };
        /* We visit the DAG in post-order DFS. Hence, the constant node is
        ** in first position, and the root of the DAG is in last position. */

        /* Info for the constant node: Initialize only fields different from 0. */
        if info.table.cudd_hash_table_generic_insert(info.one, 0) == 0 {
            Self::approx_info_free(info);
            return None;
        }
        info.page[0].minterms_p = info.max;
        info.index = 1;

        let info_top = match self.gather_info_aux(node, &mut info, parity) {
            Some(t) => t,
            None => {
                Self::approx_info_free(info);
                return None;
            }
        };
        if node.is_complement() {
            info.minterms = info.page[info_top].minterms_n;
        } else {
            info.minterms = info.page[info_top].minterms_p;
        }

        info.page[info_top].function_ref = 1;
        Some(info)
    }

    /// Port of `computeSavings`: counts the nodes that would be eliminated
    /// if a given node were replaced by zero.
    ///
    /// This procedure uses a queue passed by the caller for efficiency:
    /// since the queue is left empty at the end of the search, it can be
    /// reused as is by the next search. Returns the count (always strictly
    /// positive) if successful; 0 otherwise.
    #[doc(alias = "computeSavings")]
    fn compute_savings(
        &self,
        f: DdNode,
        skip: DdNode,
        info: &ApproxInfo,
        queue: &mut DdLevelQueue<LocalQueueItem>,
    ) -> i32 {
        let mut savings = 0;

        let mut node = f.regular();
        if node.is_null() {
            return 0;
        }
        let skip = skip.regular();
        /* Insert the given node in the level queue. Its local reference
        ** count is set equal to the function reference count so that the
        ** search will continue from it when it is retrieved. */
        let item = match queue.cudd_level_queue_first(node, self.cudd_i(self.index_of(node))) {
            Some(i) => i,
            None => return 0,
        };
        let info_n = info.lookup(node).unwrap();
        queue.data_mut(item).local_ref = info.page[info_n].function_ref;

        /* Process the queue. */
        while queue.first != LQ_NIL {
            let item = queue.first;
            node = queue.key(item);
            if node != skip {
                let info_n = info.lookup(node).unwrap();
                if queue.data(item).local_ref == info.page[info_n].function_ref {
                    /* This node is not shared. */
                    savings += 1;
                    let node_t = self.cudd_t(node);
                    if !self.is_constant_int(node_t) {
                        let it = match queue.cudd_level_queue_enqueue(node_t, self.cudd_i(self.index_of(node_t))) {
                            Some(i) => i,
                            None => return 0,
                        };
                        queue.data_mut(it).local_ref += 1;
                    }
                    let node_e = self.cudd_e(node).regular();
                    if !self.is_constant_int(node_e) {
                        let it = match queue.cudd_level_queue_enqueue(node_e, self.cudd_i(self.index_of(node_e))) {
                            Some(i) => i,
                            None => return 0,
                        };
                        queue.data_mut(it).local_ref += 1;
                    }
                }
            }
            queue.cudd_level_queue_dequeue(self.cudd_i(self.index_of(node)));
        }

        savings
    }

    /// Port of `updateRefs`: updates function reference counts to account
    /// for replacement. Returns the number of nodes saved if successful; 0
    /// otherwise.
    #[doc(alias = "updateRefs")]
    fn update_refs(
        &self,
        f: DdNode,
        skip: DdNode,
        info: &mut ApproxInfo,
        queue: &mut DdLevelQueue<LocalQueueItem>,
    ) -> i32 {
        let mut savings = 0;

        let mut node = f.regular();
        /* Insert the given node in the level queue. Its function reference
        ** count is set equal to 0 so that the search will continue from it
        ** when it is retrieved. */
        if queue.cudd_level_queue_first(node, self.cudd_i(self.index_of(node))).is_none() {
            return 0;
        }
        let info_n = info.lookup(node).unwrap();
        info.page[info_n].function_ref = 0;

        if !skip.is_null() {
            /* Increase the function reference count of the node to be skipped
            ** by 1 to account for the node pointing to it that will be created. */
            let skip = skip.regular();
            let info_n = info.lookup(skip).unwrap();
            info.page[info_n].function_ref += 1;
        }

        /* Process the queue. */
        while queue.first != LQ_NIL {
            let item = queue.first;
            node = queue.key(item);
            let info_n = info.lookup(node).unwrap();
            if info.page[info_n].function_ref == 0 {
                /* This node is not shared or to be be skipped. */
                savings += 1;
                let node_t = self.cudd_t(node);
                if !self.is_constant_int(node_t) {
                    if queue.cudd_level_queue_enqueue(node_t, self.cudd_i(self.index_of(node_t))).is_none() {
                        return 0;
                    }
                    let i = info.lookup(node_t).unwrap();
                    info.page[i].function_ref -= 1;
                }
                let node_e = self.cudd_e(node).regular();
                if !self.is_constant_int(node_e) {
                    if queue.cudd_level_queue_enqueue(node_e, self.cudd_i(self.index_of(node_e))).is_none() {
                        return 0;
                    }
                    let i = info.lookup(node_e).unwrap();
                    info.page[i].function_ref -= 1;
                }
            }
            queue.cudd_level_queue_dequeue(self.cudd_i(self.index_of(node)));
        }

        savings
    }

    /// `cuddLevelQueueEnqueue` on the global queue followed by an update
    /// of the impacts (C dereferences the returned item without a check).
    fn enqueue_impact(
        &self,
        queue: &mut DdLevelQueue<GlobalQueueItem>,
        node: DdNode,
        add_p: f64,
        add_n: f64,
    ) {
        let item = queue
            .cudd_level_queue_enqueue(node, self.cudd_i(self.index_of(node)))
            .expect("cuddLevelQueueEnqueue");
        let d = queue.data_mut(item);
        d.impact_p += add_p;
        d.impact_n += add_n;
    }

    /// Port of `UAmarkNodes`: marks nodes for replacement by zero. Returns
    /// 1 if successful; 0 otherwise.
    #[doc(alias = "UAmarkNodes")]
    fn ua_mark_nodes(&self, f: DdNode, info: &mut ApproxInfo, threshold: i32, safe: i32, quality: f64) -> i32 {
        let mut queue = match DdLevelQueue::<GlobalQueueItem>::cudd_level_queue_init(self.size, info.size, self) {
            Some(q) => q,
            None => return 0,
        };
        let mut local_queue =
            match DdLevelQueue::<LocalQueueItem>::cudd_level_queue_init(self.size, self.init_slots as i32, self) {
                Some(q) => q,
                None => {
                    queue.cudd_level_queue_quit();
                    return 0;
                }
            };
        let mut node = f.regular();
        let item = match queue.cudd_level_queue_enqueue(node, self.cudd_i(self.index_of(node))) {
            Some(i) => i,
            None => {
                queue.cudd_level_queue_quit();
                local_queue.cudd_level_queue_quit();
                return 0;
            }
        };
        if f.is_complement() {
            queue.data_mut(item).impact_p = 0.0;
            queue.data_mut(item).impact_n = 1.0;
        } else {
            queue.data_mut(item).impact_p = 1.0;
            queue.data_mut(item).impact_n = 0.0;
        }
        while queue.first != LQ_NIL {
            /* If the size of the subset is below the threshold, quit. */
            if info.size <= threshold {
                break;
            }
            let item = queue.first;
            node = queue.key(item);
            node = node.regular();
            let info_n = info.lookup(node).unwrap();
            if safe != 0 && info.page[info_n].parity == 3 {
                queue.cudd_level_queue_dequeue(self.cudd_i(self.index_of(node)));
                continue;
            }
            let impact_p = queue.data(item).impact_p;
            let impact_n = queue.data(item).impact_n;
            let num_onset = info.page[info_n].minterms_p * impact_p + info.page[info_n].minterms_n * impact_n;
            let mut savings = self.compute_savings(node, DdNode::NULL, info, &mut local_queue);
            if savings == 0 {
                queue.cudd_level_queue_quit();
                local_queue.cudd_level_queue_quit();
                return 0;
            }
            queue.cudd_level_queue_dequeue(self.cudd_i(self.index_of(node)));
            if (1.0 - num_onset / info.minterms) > quality * (1.0 - savings as f64 / info.size as f64) {
                info.page[info_n].replace = CUDD_TRUE as i8;
                info.size -= savings;
                info.minterms -= num_onset;
                savings -= self.update_refs(node, DdNode::NULL, info, &mut local_queue);
                assert!(savings == 0);
                continue;
            }
            let nt = self.cudd_t(node);
            if !self.is_constant_int(nt) {
                self.enqueue_impact(&mut queue, nt, impact_p / 2.0, impact_n / 2.0);
            }
            let ne = self.cudd_e(node);
            if !self.is_constant_int(ne) {
                if ne.is_complement() {
                    self.enqueue_impact(&mut queue, ne.regular(), impact_n / 2.0, impact_p / 2.0);
                } else {
                    self.enqueue_impact(&mut queue, ne.regular(), impact_p / 2.0, impact_n / 2.0);
                }
            }
        }

        queue.cudd_level_queue_quit();
        local_queue.cudd_level_queue_quit();
        1
    }

    /// Port of `UAbuildSubset`: builds the subset BDD. Based on the info
    /// table, replaces selected nodes by zero.
    #[doc(alias = "UAbuildSubset")]
    fn ua_build_subset(&mut self, node: DdNode, info: &mut ApproxInfo) -> Option<DdNode> {
        if self.is_constant_int(node) {
            return Some(node);
        }

        let n = node.regular();

        let info_n = match info.lookup(n) {
            Some(i) => {
                if info.page[i].replace == CUDD_TRUE as i8 {
                    return Some(info.zero);
                }
                if n == node {
                    if !info.page[i].result_p.is_null() {
                        return Some(info.page[i].result_p);
                    }
                } else if !info.page[i].result_n.is_null() {
                    return Some(info.page[i].result_n);
                }
                i
            }
            None => {
                let _ = writeln!(self.err, "Something is wrong, ought to be in info table");
                self.error_code = CUDD_INTERNAL_ERROR;
                return None;
            }
        };

        let nt = self.cudd_t(n).not_cond(node.is_complement());
        let ne = self.cudd_e(n).not_cond(node.is_complement());

        let mut t = self.ua_build_subset(nt, info)?;
        self.cudd_ref(t);

        let mut e = match self.ua_build_subset(ne, info) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let index = self.index_of(n);
        let r;
        if t.is_complement() {
            t = t.not();
            e = e.not();
            let rr = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
            match rr {
                Some(x) => r = x.not(),
                None => {
                    self.recursive_deref(e);
                    self.recursive_deref(t);
                    return None;
                }
            }
        } else {
            let rr = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
            match rr {
                Some(x) => r = x,
                None => {
                    self.recursive_deref(e);
                    self.recursive_deref(t);
                    return None;
                }
            }
        }
        self.cudd_deref(t);
        self.cudd_deref(e);

        if n == node {
            info.page[info_n].result_p = r;
        } else {
            info.page[info_n].result_n = r;
        }

        Some(r)
    }

    /// Body shared by `RAmarkNodes` and `BAmarkNodes` (the C functions are
    /// identical except for the quality, the constant tests and the
    /// handling of the shared grandchild with `REPLACE_T`, which can never
    /// apply there). `quality0 == None` selects the `RAmarkNodes` variant.
    fn remap_mark_nodes(
        &mut self,
        f: DdNode,
        info: &mut ApproxInfo,
        threshold: i32,
        quality1: f64,
        quality0: Option<f64>,
    ) -> i32 {
        let biased = quality0.is_some();
        let mut queue = match DdLevelQueue::<GlobalQueueItem>::cudd_level_queue_init(self.size, info.size, self) {
            Some(q) => q,
            None => return 0,
        };
        let mut local_queue =
            match DdLevelQueue::<LocalQueueItem>::cudd_level_queue_init(self.size, self.init_slots as i32, self) {
                Some(q) => q,
                None => {
                    queue.cudd_level_queue_quit();
                    return 0;
                }
            };
        /* Enqueue regular pointer to root and initialize impact. */
        let mut node = f.regular();
        let item = match queue.cudd_level_queue_enqueue(node, self.cudd_i(self.index_of(node))) {
            Some(i) => i,
            None => {
                queue.cudd_level_queue_quit();
                local_queue.cudd_level_queue_quit();
                return 0;
            }
        };
        if f.is_complement() {
            queue.data_mut(item).impact_p = 0.0;
            queue.data_mut(item).impact_n = 1.0;
        } else {
            queue.data_mut(item).impact_p = 1.0;
            queue.data_mut(item).impact_n = 0.0;
        }
        /* The nodes retrieved here are guaranteed to be non-terminal.
        ** The initial node is not terminal because constant nodes are
        ** dealt with in the calling procedure. Subsequent nodes are inserted
        ** only if they are not terminal. */
        while queue.first != LQ_NIL {
            let item = queue.first;
            /* If the size of the subset is below the threshold, quit. */
            if info.size <= threshold {
                break;
            }
            node = queue.key(item);
            let info_n = match info.lookup(node) {
                Some(i) => i,
                None => {
                    queue.cudd_level_queue_quit();
                    local_queue.cudd_level_queue_quit();
                    return 0;
                }
            };
            let quality = match quality0 {
                Some(q0) => {
                    if info.page[info_n].care != 0 {
                        quality1
                    } else {
                        q0
                    }
                }
                None => quality1,
            };
            if info.page[info_n].parity == 3 {
                /* This node can be reached through paths of different parity.
                ** It is not safe to replace it, because remapping will give
                ** an incorrect result, while replacement by 0 may cause node
                ** splitting. */
                queue.cudd_level_queue_dequeue(self.cudd_i(self.index_of(node)));
                continue;
            }
            let t = self.cudd_t(node);
            let e = self.cudd_e(node);
            let mut shared = DdNode::NULL;
            let impact_p = queue.data(item).impact_p;
            let impact_n = queue.data(item).impact_n;
            let num_onset;
            let mut savings;
            let mut replace;
            if self.bdd_leq(t, e) != 0 {
                /* Here we know that E is regular. */
                let info_t = info.lookup(t).unwrap();
                let info_e = info.lookup(e).unwrap();
                let impact;
                let minterms;
                if info.page[info_n].parity == 1 {
                    impact = impact_p;
                    minterms = info.page[info_e].minterms_p / 2.0 - info.page[info_t].minterms_p / 2.0;
                    if info.page[info_e].function_ref == 1 && !self.is_constant_int(e) {
                        savings = 1 + self.compute_savings(e, DdNode::NULL, info, &mut local_queue);
                        if savings == 1 {
                            queue.cudd_level_queue_quit();
                            local_queue.cudd_level_queue_quit();
                            return 0;
                        }
                    } else {
                        savings = 1;
                    }
                    replace = REPLACE_E;
                } else {
                    impact = impact_n;
                    minterms = info.page[info_t].minterms_n / 2.0 - info.page[info_e].minterms_n / 2.0;
                    if info.page[info_t].function_ref == 1 && !self.is_constant_int(t) {
                        savings = 1 + self.compute_savings(t, DdNode::NULL, info, &mut local_queue);
                        if savings == 1 {
                            queue.cudd_level_queue_quit();
                            local_queue.cudd_level_queue_quit();
                            return 0;
                        }
                    } else {
                        savings = 1;
                    }
                    replace = REPLACE_T;
                }
                num_onset = impact * minterms;
            } else if self.bdd_leq(e, t) != 0 {
                /* Here E may be complemented. */
                let ereg = e.regular();
                let info_t = info.lookup(t).unwrap();
                let info_e = info.lookup(ereg).unwrap();
                let impact;
                let minterms;
                if info.page[info_n].parity == 1 {
                    impact = impact_p;
                    minterms = info.page[info_t].minterms_p / 2.0
                        - (if e == ereg { info.page[info_e].minterms_p } else { info.page[info_e].minterms_n }) / 2.0;
                    if info.page[info_t].function_ref == 1 && !self.is_constant_int(t) {
                        savings = 1 + self.compute_savings(t, DdNode::NULL, info, &mut local_queue);
                        if savings == 1 {
                            queue.cudd_level_queue_quit();
                            local_queue.cudd_level_queue_quit();
                            return 0;
                        }
                    } else {
                        savings = 1;
                    }
                    replace = REPLACE_T;
                } else {
                    impact = impact_n;
                    minterms = (if e == ereg { info.page[info_e].minterms_n } else { info.page[info_e].minterms_p })
                        / 2.0
                        - info.page[info_t].minterms_n / 2.0;
                    /* RAmarkNodes tests cuddIsConstant(Ereg), BAmarkNodes
                    ** Cudd_IsConstantInt(E): the same test. */
                    if info.page[info_e].function_ref == 1 && !self.is_constant_int(ereg) {
                        savings = 1 + self.compute_savings(e, DdNode::NULL, info, &mut local_queue);
                        if savings == 1 {
                            queue.cudd_level_queue_quit();
                            local_queue.cudd_level_queue_quit();
                            return 0;
                        }
                    } else {
                        savings = 1;
                    }
                    replace = REPLACE_E;
                }
                num_onset = impact * minterms;
            } else {
                let ereg = e.regular();
                let tt = self.cudd_t(t);
                let et = self.cudd_t(ereg).not_cond(e.is_complement());
                if self.index_of(t) == self.index_of(ereg) && tt == et {
                    shared = tt;
                    replace = REPLACE_TT;
                } else {
                    let te = self.cudd_e(t);
                    let ee = self.cudd_e(ereg).not_cond(e.is_complement());
                    if self.index_of(t) == self.index_of(ereg) && te == ee {
                        shared = te;
                        replace = REPLACE_TE;
                    } else {
                        replace = REPLACE_N;
                    }
                }
                let mut onset =
                    info.page[info_n].minterms_p * impact_p + info.page[info_n].minterms_n * impact_n;
                savings = self.compute_savings(node, shared, info, &mut local_queue);
                if !shared.is_null() {
                    let info_s = info.lookup(shared.regular()).unwrap();
                    let s = info.page[info_s];
                    if shared.is_complement() {
                        onset -= (s.minterms_n * impact_p + s.minterms_p * impact_n) / 2.0;
                    } else {
                        onset -= (s.minterms_p * impact_p + s.minterms_n * impact_n) / 2.0;
                    }
                    savings -= 1;
                }
                num_onset = onset;
            }

            queue.cudd_level_queue_dequeue(self.cudd_i(self.index_of(node)));
            if (1.0 - num_onset / info.minterms) > quality * (1.0 - savings as f64 / info.size as f64) {
                info.page[info_n].replace = replace;
                info.size -= savings;
                info.minterms -= num_onset;
                if replace == REPLACE_N {
                    savings -= self.update_refs(node, DdNode::NULL, info, &mut local_queue);
                } else if replace == REPLACE_T {
                    savings -= self.update_refs(node, e, info, &mut local_queue);
                } else if replace == REPLACE_E {
                    savings -= self.update_refs(node, t, info, &mut local_queue);
                } else {
                    savings -= self.update_refs(node, shared, info, &mut local_queue) - 1;
                }
                assert!(savings == 0);
            } else {
                replace = NOTHING;
            }
            if replace == REPLACE_N {
                continue;
            }
            let nt = self.cudd_t(node);
            if (replace == REPLACE_E || replace == NOTHING) && !self.is_constant_int(nt) {
                if replace == REPLACE_E {
                    self.enqueue_impact(&mut queue, nt, impact_p, impact_n);
                } else {
                    self.enqueue_impact(&mut queue, nt, impact_p / 2.0, impact_n / 2.0);
                }
            }
            let ne = self.cudd_e(node);
            if (replace == REPLACE_T || replace == NOTHING) && !self.is_constant_int(ne) {
                if ne.is_complement() {
                    if replace == REPLACE_T {
                        self.enqueue_impact(&mut queue, ne.regular(), impact_n, impact_p);
                    } else {
                        self.enqueue_impact(&mut queue, ne.regular(), impact_n / 2.0, impact_p / 2.0);
                    }
                } else if replace == REPLACE_T {
                    self.enqueue_impact(&mut queue, ne.regular(), impact_p, impact_n);
                } else {
                    self.enqueue_impact(&mut queue, ne.regular(), impact_p / 2.0, impact_n / 2.0);
                }
            }
            if (replace == REPLACE_TT || replace == REPLACE_TE) && !self.is_constant_int(shared) {
                if !biased {
                    /* RAmarkNodes */
                    if shared.is_complement() {
                        self.enqueue_impact(&mut queue, shared.regular(), impact_n, impact_p);
                    } else {
                        self.enqueue_impact(&mut queue, shared.regular(), impact_p, impact_n);
                    }
                } else {
                    /* BAmarkNodes: replace is TT or TE here, so the
                    ** REPLACE_T branches of the C code are dead and the
                    ** halved impacts are always used. */
                    #[allow(clippy::collapsible_else_if)]
                    if shared.is_complement() {
                        if replace == REPLACE_T {
                            self.enqueue_impact(&mut queue, shared.regular(), impact_n, impact_p);
                        } else {
                            self.enqueue_impact(&mut queue, shared.regular(), impact_n / 2.0, impact_p / 2.0);
                        }
                    } else {
                        if replace == REPLACE_T {
                            self.enqueue_impact(&mut queue, shared.regular(), impact_p, impact_n);
                        } else {
                            self.enqueue_impact(&mut queue, shared.regular(), impact_p / 2.0, impact_n / 2.0);
                        }
                    }
                }
            }
        }

        queue.cudd_level_queue_quit();
        local_queue.cudd_level_queue_quit();
        1
    }

    /// Port of `RAmarkNodes`: marks nodes for remapping. Returns 1 if
    /// successful; 0 otherwise.
    #[doc(alias = "RAmarkNodes")]
    fn ra_mark_nodes(&mut self, f: DdNode, info: &mut ApproxInfo, threshold: i32, quality: f64) -> i32 {
        self.remap_mark_nodes(f, info, threshold, quality, None)
    }

    /// Port of `BAmarkNodes`: marks nodes for remapping (biased version).
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "BAmarkNodes")]
    fn ba_mark_nodes(
        &mut self,
        f: DdNode,
        info: &mut ApproxInfo,
        threshold: i32,
        quality1: f64,
        quality0: f64,
    ) -> i32 {
        self.remap_mark_nodes(f, info, threshold, quality1, Some(quality0))
    }

    /// `r = (t == e) ? t : cuddUniqueInter(dd, index, t, e)`.
    #[inline]
    fn approx_unique(&mut self, index: u32, t: DdNode, e: DdNode) -> Option<DdNode> {
        if t == e {
            Some(t)
        } else {
            self.cudd_unique_inter(index as i32, t, e)
        }
    }

    /// Port of `RAbuildSubset`: builds the subset BDD for
    /// `cuddRemapUnderApprox`. Based on the info table, performs remapping
    /// or replacement at selected nodes.
    #[doc(alias = "RAbuildSubset")]
    fn ra_build_subset(&mut self, node: DdNode, info: &mut ApproxInfo) -> Option<DdNode> {
        if self.is_constant_int(node) {
            return Some(node);
        }

        let n = node.regular();

        let nt = self.cudd_t(n).not_cond(node.is_complement());
        let ne = self.cudd_e(n).not_cond(node.is_complement());

        let info_n = match info.lookup(n) {
            Some(i) => {
                if n == node {
                    if !info.page[i].result_p.is_null() {
                        return Some(info.page[i].result_p);
                    }
                } else if !info.page[i].result_n.is_null() {
                    return Some(info.page[i].result_n);
                }
                let replace = info.page[i].replace;
                if replace == REPLACE_T {
                    return self.ra_build_subset(ne, info);
                } else if replace == REPLACE_E {
                    return self.ra_build_subset(nt, info);
                } else if replace == REPLACE_N {
                    return Some(info.zero);
                } else if replace == REPLACE_TT {
                    let ntt = self.cudd_t(self.cudd_t(n)).not_cond(node.is_complement());
                    let index = self.index_of(self.cudd_t(n));
                    let mut e = info.zero;
                    let mut t = self.ra_build_subset(ntt, info)?;
                    self.cudd_ref(t);
                    let r;
                    if t.is_complement() {
                        t = t.not();
                        e = e.not();
                        match self.approx_unique(index, t, e) {
                            Some(x) => r = x.not(),
                            None => {
                                self.recursive_deref(t);
                                return None;
                            }
                        }
                    } else {
                        match self.approx_unique(index, t, e) {
                            Some(x) => r = x,
                            None => {
                                self.recursive_deref(t);
                                return None;
                            }
                        }
                    }
                    self.cudd_deref(t);
                    return Some(r);
                } else if replace == REPLACE_TE {
                    let nte = self.cudd_e(self.cudd_t(n)).not_cond(node.is_complement());
                    let index = self.index_of(self.cudd_t(n));
                    let t = info.one;
                    let mut e = self.ra_build_subset(nte, info)?;
                    self.cudd_ref(e);
                    e = e.not();
                    let r = match self.approx_unique(index, t, e) {
                        Some(x) => x.not(),
                        None => {
                            self.recursive_deref(e);
                            return None;
                        }
                    };
                    self.cudd_deref(e);
                    return Some(r);
                }
                i
            }
            None => {
                let _ = writeln!(self.err, "Something is wrong, ought to be in info table");
                self.error_code = CUDD_INTERNAL_ERROR;
                return None;
            }
        };

        let mut t = self.ra_build_subset(nt, info)?;
        self.cudd_ref(t);

        let mut e = match self.ra_build_subset(ne, info) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let index = self.index_of(n);
        let r;
        if t.is_complement() {
            t = t.not();
            e = e.not();
            match self.approx_unique(index, t, e) {
                Some(x) => r = x.not(),
                None => {
                    self.recursive_deref(e);
                    self.recursive_deref(t);
                    return None;
                }
            }
        } else {
            match self.approx_unique(index, t, e) {
                Some(x) => r = x,
                None => {
                    self.recursive_deref(e);
                    self.recursive_deref(t);
                    return None;
                }
            }
        }
        self.cudd_deref(t);
        self.cudd_deref(e);

        if n == node {
            info.page[info_n].result_p = r;
        } else {
            info.page[info_n].result_n = r;
        }

        Some(r)
    }

    /// Port of `BAapplyBias`: finds don't care nodes by traversing f and b
    /// in parallel. Returns the care status of the visited f node if
    /// successful; `CARE_ERROR` otherwise.
    #[doc(alias = "BAapplyBias")]
    fn ba_apply_bias(&mut self, f: DdNode, b: DdNode, info: &mut ApproxInfo, cache: &mut DdHashTable) -> i32 {
        let one = self.dd_one();
        let zero = one.not();

        let info_f = match info.lookup(f) {
            Some(i) => i,
            None => return CARE_ERROR,
        };
        if f == one {
            return TOTAL_CARE;
        }
        if b == zero {
            return info.page[info_f].care as i32;
        }
        if info.page[info_f].care as i32 == TOTAL_CARE {
            return TOTAL_CARE;
        }

        if self.node(f).ref_ != 1 || self.node(b.regular()).ref_ != 1 {
            if let Some(res) = cache.cudd_hash_table_lookup2(self, f, b) {
                if self.node(res).ref_ == 0 {
                    self.dead += 1;
                    self.constants.dead += 1;
                }
                return info.page[info_f].care as i32;
            }
        }

        let topf = self.perm[self.index_of(f) as usize];
        let bb = b.regular();
        let topb = self.cudd_i(self.index_of(bb));
        let (ft, fe) = if topf <= topb { (self.cudd_t(f), self.cudd_e(f)) } else { (f, f) };
        let (bt, be) = if topb <= topf {
            /* We know that b is not constant because f is not. */
            let mut bt = self.cudd_t(bb);
            let mut be = self.cudd_e(bb);
            if b.is_complement() {
                bt = bt.not();
                be = be.not();
            }
            (bt, be)
        } else {
            (b, b)
        };

        let care_t = self.ba_apply_bias(ft, bt, info, cache);
        if care_t == CARE_ERROR {
            return CARE_ERROR;
        }
        let care_e = self.ba_apply_bias(fe.regular(), be, info, cache);
        if care_e == CARE_ERROR {
            return CARE_ERROR;
        }
        if care_t == TOTAL_CARE && care_e == TOTAL_CARE {
            info.page[info_f].care = TOTAL_CARE as i8;
        } else {
            info.page[info_f].care = CARE as i8;
        }

        if self.node(f).ref_ != 1 || self.node(b.regular()).ref_ != 1 {
            let mut fanout = self.node(f).ref_ as isize * self.node(b.regular()).ref_ as isize;
            fanout -= 1; /* cuddSatDec */
            if cache.cudd_hash_table_insert2(self, f, b, one, fanout) == 0 {
                return CARE_ERROR;
            }
        }
        info.page[info_f].care as i32
    }
}

