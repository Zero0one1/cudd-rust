//! Heavy-branch subsetting (port of `cuddSubsetHB.c`).
//!
//! C stores the per-node counts in pages of doubles and ints and keeps
//! pointers into those pages in a `NodeData` struct per visited node
//! (`ResizeNodeDataPages`, `ResizeCountMintermPages`,
//! `ResizeCountNodePages` grow the pages). Here each [`HbNodeData`] owns
//! its counts and lives in a growable `Vec`; the `st_table`s are the ported
//! [`StTable`](crate::st::StTable) keyed by the node handle. The only
//! iteration over a table is the final dereferencing of the stored nodes,
//! whose order does not affect the result (every count ends the same).

use std::io::Write;

use super::cudd_h::*;
use super::cudd_int::*;
use crate::st::StTable;

/// `DBL_MAX_EXP` from `<float.h>`.
const DBL_MAX_EXP: i32 = f64::MAX_EXP;

/// Port of `NodeData` (`NodeData_t`): information on each node.
///
/// It keeps the number of minterms represented by the DAG rooted at this
/// node in terms of the number of variables specified by the user, number
/// of nodes in this DAG and the number of nodes of its child with lesser
/// number of minterms that are not shared by the child with more minterms.
/// C keeps pointers into pages (`mintermPointer`, `nodesPointer`,
/// `lightChildNodesPointer`); `nodes == None` is C's `nodesPointer ==
/// NULL`. C leaves `lightChildNodesPointer` uninitialized until the node
/// count pass sets it; here it starts at 0.
#[doc(alias = "NodeData_t")]
#[doc(alias = "ResizeNodeDataPages")]
#[doc(alias = "ResizeCountMintermPages")]
#[doc(alias = "ResizeCountNodePages")]
#[derive(Clone, Copy, Debug, Default)]
struct HbNodeData {
    minterms: f64,
    nodes: Option<i32>,
    light_child_nodes: i32,
}

/// Port of `SubsetInfo` (`SubsetInfo_t`): miscellaneous info. The page
/// bookkeeping fields are replaced by the `data` vector.
#[doc(alias = "SubsetInfo_t")]
struct HbSubsetInfo {
    zero: DdNode,
    one: DdNode,
    /// to store the 2^n value of the number of variables
    max: f64,
    /// all node data (C: `nodeDataPages`)
    data: Vec<HbNodeData>,
    mem_out: i32,
}

/// `visitedTable`: node (with complement bit) -> index in `info.data`.
type VisitedTable = StTable<DdNode, usize>;

impl DdManager {
    /// Port of `Cudd_SubsetHeavyBranch`: extracts a dense subset from a BDD
    /// with the heavy branch heuristic.
    ///
    /// This procedure builds a subset by throwing away one of the children
    /// of each node, starting from the root, until the result is small
    /// enough. The child that is eliminated from the result is the one that
    /// contributes the fewer minterms. Returns the subset if successful;
    /// `None` if the procedure runs out of memory.
    #[doc(alias = "Cudd_SubsetHeavyBranch")]
    pub fn subset_heavy_branch(&mut self, f: DdNode, num_vars: i32, threshold: i32) -> Option<DdNode> {
        let mut subset;
        loop {
            self.reordered = 0;
            subset = self.cudd_subset_heavy_branch(f, num_vars, threshold);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        subset
    }

    /// Port of `Cudd_SupersetHeavyBranch`: extracts a dense superset from a
    /// BDD with the heavy branch heuristic (subset of the complement).
    #[doc(alias = "Cudd_SupersetHeavyBranch")]
    pub fn superset_heavy_branch(&mut self, f: DdNode, num_vars: i32, threshold: i32) -> Option<DdNode> {
        let g = f.not();
        let mut subset;
        loop {
            self.reordered = 0;
            subset = self.cudd_subset_heavy_branch(g, num_vars, threshold);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        subset.map(|s| s.not())
    }

    /// Port of `cuddSubsetHeavyBranch`: the main procedure that returns a
    /// subset by choosing the heavier branch in the BDD.
    ///
    /// Starting at root, annotate each node with the number of minterms (in
    /// terms of the total number of variables specified - numVars), number
    /// of nodes taken by the DAG rooted at this node and number of
    /// additional nodes taken by the child that has the lesser minterms.
    /// The child with the lower number of minterms is thrown away and a
    /// dynamic count of the nodes of the subset is kept. Once the threshold
    /// is reached the subset is returned to the calling procedure.
    #[doc(alias = "cuddSubsetHeavyBranch")]
    pub(crate) fn cudd_subset_heavy_branch(&mut self, f: DdNode, num_vars: i32, threshold: i32) -> Option<DdNode> {
        if f.is_null() {
            let _ = writeln!(self.err, "Cannot subset, nil object");
            self.error_code = CUDD_INVALID_ARG;
            return None;
        }

        /* If user does not know numVars value, set it to the maximum
         * exponent that the pow function can take. The -1 is due to the
         * discrepancy in the value that pow takes and the value that
         * log gives.
         */
        let num_vars = if num_vars == 0 {
            /* set default value */
            DBL_MAX_EXP - 1
        } else {
            num_vars
        };

        if self.is_constant_int(f) {
            return Some(f);
        }

        let one = self.read_one();
        let mut info = HbSubsetInfo {
            one,
            zero: one.not(),
            max: 2.0f64.powf(num_vars as f64),
            data: Vec::new(),
            mem_out: 0,
        };

        /* Create visited table where structures for node data are allocated and
           stored in a st_table */
        let mut visited_table = match self.subset_count_minterm(f, num_vars, &mut info) {
            Some(t) if info.mem_out == 0 => t,
            _ => {
                let _ = writeln!(self.err, "Out-of-memory; Cannot subset");
                self.error_code = CUDD_MEMORY_OUT;
                return None;
            }
        };

        let num_nodes = self.subset_count_nodes(f, &mut visited_table, num_vars, &mut info);
        if info.mem_out != 0 {
            let _ = writeln!(self.err, "Out-of-memory; Cannot subset");
            self.error_code = CUDD_MEMORY_OUT;
            return None;
        }

        if !visited_table.is_member(&f) {
            let _ = writeln!(self.err, "Something is wrong, ought to be node quality table");
            self.error_code = CUDD_INTERNAL_ERROR;
        }

        let mut size = num_nodes;

        /* table to store nodes being created. */
        let mut store_table: StTable<DdNode, ()> = StTable::new_ptr();
        /* insert the constant */
        self.cudd_ref(info.one);
        store_table.insert(self.read_one(), ());

        /* table to store approximations of nodes */
        let mut approx_table: StTable<DdNode, DdNode> = StTable::new_ptr();

        let subset = self.hb_build_subset_bdd(
            f,
            &mut size,
            &visited_table,
            threshold,
            &mut store_table,
            &mut approx_table,
            &mut info,
        );
        if let Some(s) = subset {
            self.cudd_ref(s);
        }

        if info.mem_out != 0 {
            self.error_code = CUDD_MEMORY_OUT;
            self.reordered = 0;
        }

        let values: Vec<DdNode> = approx_table.iter().map(|(_, &v)| v).collect();
        for value in values {
            self.recursive_deref(value);
        }
        drop(approx_table);

        let keys: Vec<DdNode> = store_table.iter().map(|(&k, _)| k).collect();
        for key in keys {
            self.recursive_deref(key);
        }
        drop(store_table);

        drop(visited_table);

        if let Some(s) = subset {
            self.cudd_deref(s);
        }
        subset
    }

    /// Port of `SubsetCountMintermAux`: recursively counts minterms of each
    /// node in the DAG. Creates the node data structure and stores the
    /// minterm count as part of the node data structure.
    #[doc(alias = "SubsetCountMintermAux")]
    fn subset_count_minterm_aux(
        &self,
        node: DdNode,
        max: f64,
        table: &mut VisitedTable,
        info: &mut HbSubsetInfo,
    ) -> f64 {
        /* Constant case */
        if self.is_constant_int(node) {
            if node == info.zero {
                return 0.0;
            } else {
                return max;
            }
        }

        /* check if entry for this node exists */
        if let Some(&d) = table.lookup(&node) {
            return info.data[d].minterms;
        }

        /* Make the node regular to extract cofactors */
        let n = node.regular();

        /* store the cofactors */
        let nv = self.cudd_t(n).not_cond(node.is_complement());
        let nnv = self.cudd_e(n).not_cond(node.is_complement());

        let min1 = self.subset_count_minterm_aux(nv, max, table, info) / 2.0;
        if info.mem_out != 0 {
            return 0.0;
        }
        let min2 = self.subset_count_minterm_aux(nnv, max, table, info) / 2.0;
        if info.mem_out != 0 {
            return 0.0;
        }
        let min = min1 + min2;

        /* store the minterm count of this node in the page; initialize
        ** nodesPointer to NULL. */
        info.data.push(HbNodeData { minterms: min, nodes: None, light_child_nodes: 0 });
        let new_entry = info.data.len() - 1;

        /* insert entry for the node in the table */
        table.insert(node, new_entry);
        min
    }

    /// Port of `SubsetCountMinterm`: counts minterms of each node in the
    /// DAG. Similar to `Cudd_CountMinterm` except this returns the minterm
    /// count for all the nodes in the BDD in an `st_table`.
    #[doc(alias = "SubsetCountMinterm")]
    fn subset_count_minterm(&self, node: DdNode, nvars: i32, info: &mut HbSubsetInfo) -> Option<VisitedTable> {
        info.max = 2.0f64.powf(nvars as f64);
        let mut table: VisitedTable = StTable::new_ptr();
        info.data = Vec::new();
        let max = info.max;
        self.subset_count_minterm_aux(node, max, &mut table, info);
        if info.mem_out != 0 {
            info.mem_out = 1;
            return None;
        }
        Some(table)
    }

    /// Port of `SubsetCountNodesAux`: recursively counts the number of
    /// nodes under the DAG. Also counts the number of nodes under the
    /// lighter child of this node.
    ///
    /// Note that the same DAG may be the lighter child of two different
    /// nodes and have different counts.
    #[doc(alias = "SubsetCountNodesAux")]
    fn subset_count_nodes_aux(&self, node: DdNode, table: &mut VisitedTable, max: f64, info: &mut HbSubsetInfo) -> i32 {
        if node.is_null() || self.is_constant_int(node) {
            return 0;
        }

        /* if this node has been processed do nothing */
        let dummy_n = match table.lookup(&node) {
            Some(&d) => {
                if info.data[d].nodes.is_some() {
                    return 0;
                }
                d
            }
            None => return 0,
        };

        let n = node.regular();
        let nv = self.cudd_t(n).not_cond(node.is_complement());
        let nnv = self.cudd_e(n).not_cond(node.is_complement());

        /* find the minterm counts for the THEN and ELSE branches */
        let min_nv = if self.is_constant_int(nv) {
            if nv == info.zero {
                0.0
            } else {
                max
            }
        } else {
            match table.lookup(&nv) {
                Some(&d) => info.data[d].minterms,
                None => return 0,
            }
        };
        let min_nnv = if self.is_constant_int(nnv) {
            if nnv == info.zero {
                0.0
            } else {
                max
            }
        } else {
            match table.lookup(&nnv) {
                Some(&d) => info.data[d].minterms,
                None => return 0,
            }
        };

        /* recur based on which has larger minterm, */
        let tval;
        let eval;
        if min_nv >= min_nnv {
            tval = self.subset_count_nodes_aux(nv, table, max, info);
            if info.mem_out != 0 {
                return 0;
            }
            eval = self.subset_count_nodes_aux(nnv, table, max, info);
            if info.mem_out != 0 {
                return 0;
            }

            /* store the node count of the lighter child. */
            info.data[dummy_n].light_child_nodes = eval; /* Here the ELSE child is lighter */
        } else {
            eval = self.subset_count_nodes_aux(nnv, table, max, info);
            if info.mem_out != 0 {
                return 0;
            }
            tval = self.subset_count_nodes_aux(nv, table, max, info);
            if info.mem_out != 0 {
                return 0;
            }

            /* store the node count of the lighter child. */
            info.data[dummy_n].light_child_nodes = tval; /* Here the THEN child is lighter */
        }
        /* updating the page index for node count storage. */
        let pmin = tval + eval + 1;
        info.data[dummy_n].nodes = Some(pmin);

        /* if this node has been reached first, it belongs to a heavier
           branch. Its complement will be reached later on a lighter branch.
           Hence the complement has zero node count. */
        if let Some(&dummy_nbar) = table.lookup(&node.not()) {
            info.data[dummy_nbar].light_child_nodes = 0;
            /* The lighter child has less nodes than the parent.
             * So if parent 0 then lighter child zero
             */
            info.data[dummy_nbar].nodes = Some(0); /* maybe should point to zero */
        }
        pmin
    }

    /// Port of `SubsetCountNodes`: counts the nodes under the current node
    /// and its lighter child.
    #[doc(alias = "SubsetCountNodes")]
    fn subset_count_nodes(&self, node: DdNode, table: &mut VisitedTable, nvars: i32, info: &mut HbSubsetInfo) -> i32 {
        info.max = 2.0f64.powf(nvars as f64);
        let max = info.max;
        let num = self.subset_count_nodes_aux(node, table, max, info);
        if info.mem_out != 0 {
            info.mem_out = 1;
            return 0;
        }
        num
    }

    /// Port of `StoreNodes`: recursively stores nodes that are retained in
    /// the subset.
    ///
    /// C begins with `if (Cudd_IsConstantInt(dd)) return;`, which tests the
    /// manager (its first field, the sentinel node, has index 0), so it is
    /// never true; constants stop the recursion because the constant one is
    /// always in `storeTable`. The port omits the dead test.
    #[doc(alias = "StoreNodes")]
    fn hb_store_nodes(&mut self, store_table: &mut StTable<DdNode, ()>, node: DdNode) {
        let n = node.regular();
        if store_table.is_member(&n) {
            return;
        }
        self.cudd_ref(n);
        store_table.insert(n, ());

        let nt = self.cudd_t(n);
        let ne = self.cudd_e(n);

        self.hb_store_nodes(store_table, nt);
        self.hb_store_nodes(store_table, ne);
    }

    /// Port of `BuildSubsetBdd` (cuddSubsetHB.c): builds the subset BDD
    /// using the heavy branch method.
    ///
    /// Using the three different counts labelling each node, the procedure
    /// chooses the heavier branch starting from the root and keeps track of
    /// the number of nodes it discards at each step, thus keeping count of
    /// the size of the subset BDD dynamically. Once the threshold is
    /// satisfied, the procedure then calls ITE to build the BDD.
    #[doc(alias = "BuildSubsetBdd")]
    #[allow(clippy::too_many_arguments)]
    fn hb_build_subset_bdd(
        &mut self,
        node: DdNode,
        size: &mut i32,
        visited_table: &VisitedTable,
        threshold: i32,
        store_table: &mut StTable<DdNode, ()>,
        approx_table: &mut StTable<DdNode, DdNode>,
        info: &mut HbSubsetInfo,
    ) -> Option<DdNode> {
        /*If the size of the subset is below the threshold, dont do
          anything. */
        if *size <= threshold {
            /* store nodes below this, so we can recombine if possible */
            self.hb_store_nodes(store_table, node);
            return Some(node);
        }

        if self.is_constant_int(node) {
            return Some(node);
        }

        /* Look up minterm count for this node. */
        let curr_node_qual = match visited_table.lookup(&node) {
            Some(&d) => d,
            None => {
                let _ = writeln!(self.err, "Something is wrong, ought to be in node quality table");
                /* C continues with an uninitialized pointer here. */
                panic!("BuildSubsetBdd: node not in node quality table");
            }
        };

        /* Get children. */
        let n = node.regular();
        /* complement if necessary */
        let nv = self.cudd_t(n).not_cond(node.is_complement());
        let nnv = self.cudd_e(n).not_cond(node.is_complement());

        let min_nv = if !self.is_constant_int(nv) {
            /* find out minterms and nodes contributed by then child */
            match visited_table.lookup(&nv) {
                Some(&d) => info.data[d].minterms,
                None => {
                    let _ = writeln!(self.out, "Something wrong, couldnt find nodes in node quality table");
                    self.error_code = CUDD_INTERNAL_ERROR;
                    return None;
                }
            }
        } else if nv == info.zero {
            0.0
        } else {
            info.max
        };
        let min_nnv = if !self.is_constant_int(nnv) {
            /* find out minterms and nodes contributed by else child */
            match visited_table.lookup(&nnv) {
                Some(&d) => info.data[d].minterms,
                None => {
                    let _ = writeln!(self.out, "Something wrong, couldnt find nodes in node quality table");
                    self.error_code = CUDD_INTERNAL_ERROR;
                    return None;
                }
            }
        } else if nnv == info.zero {
            0.0
        } else {
            info.max
        };

        /* keep track of size of subset by subtracting the number of
         * differential nodes contributed by lighter child
         */
        *size -= info.data[curr_node_qual].light_child_nodes;
        let then_branch;
        let else_branch;
        if min_nv >= min_nnv {
            /*SubsetCountNodesAux procedure takes
            the Then branch in case of a tie */

            /* recur with the Then branch */
            then_branch =
                self.hb_build_subset_bdd(nv, size, visited_table, threshold, store_table, approx_table, info)?;
            self.cudd_ref(then_branch);
            /* The Else branch is either a node that already exists in the
             * subset, or one whose approximation has been computed, or
             * Zero.
             */
            if store_table.is_member(&nnv.regular()) {
                else_branch = nnv;
            } else if let Some(&a) = approx_table.lookup(&nnv) {
                else_branch = a;
            } else {
                else_branch = info.zero;
            }
            self.cudd_ref(else_branch);
        } else {
            /* recur with the Else branch */
            else_branch =
                self.hb_build_subset_bdd(nnv, size, visited_table, threshold, store_table, approx_table, info)?;
            self.cudd_ref(else_branch);
            /* The Then branch is either a node that already exists in the
             * subset, or one whose approximation has been computed, or
             * Zero.
             */
            if store_table.is_member(&nv.regular()) {
                then_branch = nv;
            } else if let Some(&a) = approx_table.lookup(&nv) {
                then_branch = a;
            } else {
                then_branch = info.zero;
            }
            self.cudd_ref(then_branch);
        }

        /* construct the Bdd with the top variable and the two children */
        let topid = self.node_read_index(n);
        let topv = self.read_vars(topid as i32).expect("Cudd_ReadVars");
        self.cudd_ref(topv);
        let new = self.cudd_bdd_ite_recur(topv, then_branch, else_branch);
        if let Some(nw) = new {
            self.cudd_ref(nw);
        }
        self.recursive_deref(topv);
        self.recursive_deref(then_branch);
        self.recursive_deref(else_branch);

        let new = new?;
        /* store this node in the store table */
        if !store_table.is_member(&new.regular()) {
            self.cudd_ref(new);
            store_table.insert(new.regular(), ());
        }
        /* store the approximation for this node */
        if n != new.regular() {
            if approx_table.is_member(&node) {
                let _ = writeln!(self.err, "This node should not be in the approximated table");
            } else {
                self.cudd_ref(new);
                approx_table.insert(node, new);
            }
        }
        self.cudd_deref(new);
        Some(new)
    }
}
