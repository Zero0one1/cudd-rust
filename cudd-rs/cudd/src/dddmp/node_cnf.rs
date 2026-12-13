//! Port of `dddmpNodeCnf.c`: functions to handle BDD node infos and
//! numbering while storing a CNF formula.
//!
//! Same scheme as `node_bdd.rs`: the CNF index of a node lives in its
//! `next` field (shifted left by one), the LSB is the "visited" flag.

use super::node_bdd::{relink_in_unique, unlink_from_unique};
use super::DDDMP_SUCCESS;
use crate::cudd::cudd_int::{DdManager, DdNode};

/// Port of `DddmpNumberDdNodesCnf`: removes nodes from the unique table and
/// numbers each node with a CNF variable (the BDD variable's CNF id for
/// nodes whose children are both constant). Returns the next free id.
#[doc(alias = "DddmpNumberDdNodesCnf")]
pub(crate) fn dddmp_number_dd_nodes_cnf(
    dd_mgr: &mut DdManager,
    f: &[DdNode],
    root_n: i32,
    cnf_ids: &[i32],
    id: i32,
) -> i32 {
    let mut id = id;
    for &fi in f.iter().take(root_n as usize) {
        remove_from_unique_recur_cnf(dd_mgr, fi);
    }
    for &fi in f.iter().take(root_n as usize) {
        id = number_node_recur_cnf(dd_mgr, fi, cnf_ids, id);
    }
    id
}

/// Port of `DddmpDdNodesCountEdgesAndNumber`: removes nodes from the unique
/// table, counts the incoming edges of each node, decides where to insert
/// cut points (`edgeInTh`, `pathLengthTh`) and numbers the cut points.
/// Returns the next free id.
#[doc(alias = "DddmpDdNodesCountEdgesAndNumber")]
pub(crate) fn dddmp_dd_nodes_count_edges_and_number(
    dd_mgr: &mut DdManager,
    f: &[DdNode],
    root_n: i32,
    edge_in_th: i32,
    path_length_th: i32,
    cnf_ids: &[i32],
    id: i32,
) -> i32 {
    let mut id = id;
    let n = root_n as usize;

    /*-------------------------- Remove From Unique ---------------------------*/

    for &fi in f.iter().take(n) {
        remove_from_unique_recur_cnf(dd_mgr, fi);
    }

    /*-------------------- Reset Counter and Reset Visited --------------------*/

    for &fi in f.iter().take(n) {
        let _ = dddmp_dd_nodes_reset_count_recur(dd_mgr, fi);
    }

    /*  Here we must have:
     *    cnfIndex = 0
     *    visitedFlag = 0
     *  FOR ALL nodes
     */

    /*----------------------- Count Incoming Edges ----------------------------*/

    for &fi in f.iter().take(n) {
        let _ = dddmp_dd_nodes_count_edges_recur(dd_mgr, fi);
    }

    /*  Here we must have:
     *    cnfIndex = incoming edge count
     *    visitedFlag = 0 (AGAIN ... remains untouched)
     *  FOR ALL nodes
     */

    /*------------------------- Count Path Length ----------------------------*/

    for &fi in f.iter().take(n) {
        dddmp_dd_nodes_check_incoming_and_scan_path(dd_mgr, fi, 0, edge_in_th, path_length_th);
    }

    /* Here we must have:
     *   cnfIndex = 1 if we want to insert there a cut point
     *              0 if we do NOT want to insert there a cut point
     *    visitedFlag = 1
     *  FOR ALL nodes
     */

    /*-------------------- Number Nodes and Set Visited -----------------------*/

    for &fi in f.iter().take(n) {
        id = dddmp_dd_nodes_number_edges_recur(dd_mgr, fi, cnf_ids, id);
    }

    /*  Here we must have:
     *    cnfIndex = CNF auxiliary variable enumeration
     *    visitedFlag = 0
     *  FOR ALL nodes
     */

    id
}

/// Port of `DddmpUnnumberDdNodesCnf`: restores the nodes in the unique
/// table, losing the numbering.
#[doc(alias = "DddmpUnnumberDdNodesCnf")]
pub(crate) fn dddmp_unnumber_dd_nodes_cnf(dd_mgr: &mut DdManager, f: &[DdNode], root_n: i32) {
    for &fi in f.iter().take(root_n as usize) {
        restore_in_unique_recur_cnf(dd_mgr, fi);
    }
}

/// Port of `DddmpPrintBddAndNext`: prints debug information for an array
/// of BDDs on standard output (node "pointers" are arena handles).
#[doc(alias = "DddmpPrintBddAndNext")]
pub fn dddmp_print_bdd_and_next(dd_mgr: &DdManager, f: &[DdNode], root_n: i32) -> i32 {
    for (i, &fi) in f.iter().enumerate().take(root_n as usize) {
        println!("---> Bdd {}:", i);
        dddmp_print_bdd_and_next_recur(dd_mgr, fi);
    }
    DDDMP_SUCCESS
}

/// Port of `DddmpWriteNodeIndexCnf`: writes the index of a node in its
/// `next` field (constants are skipped).
#[doc(alias = "DddmpWriteNodeIndexCnf")]
pub(crate) fn dddmp_write_node_index_cnf(dd: &mut DdManager, f: DdNode, id: i32) -> i32 {
    if !dd.is_constant_int(f) {
        dd.node_mut(f).next = DdNode((id as u32) << 1);
    }
    DDDMP_SUCCESS
}

/// Port of `DddmpVisitedCnf`: returns true if the node is visited.
#[doc(alias = "DddmpVisitedCnf")]
pub(crate) fn dddmp_visited_cnf(dd: &DdManager, f: DdNode) -> bool {
    dd.node(f.regular()).next.0 & 1 != 0
}

/// Port of `DddmpSetVisitedCnf`: marks a node as visited.
#[doc(alias = "DddmpSetVisitedCnf")]
pub(crate) fn dddmp_set_visited_cnf(dd: &mut DdManager, f: DdNode) {
    let n = dd.node_mut(f.regular());
    n.next = DdNode(n.next.0 | 1);
}

/// Port of `DddmpReadNodeIndexCnf`: reads the index of a node (1 for
/// constants).
#[doc(alias = "DddmpReadNodeIndexCnf")]
pub(crate) fn dddmp_read_node_index_cnf(dd: &DdManager, f: DdNode) -> i32 {
    if !dd.is_constant_int(f) {
        (dd.node(f).next.0 as i32) >> 1
    } else {
        1
    }
}

/// Port of `DddmpWriteNodeIndexCnfWithTerminalCheck`: writes the CNF index
/// of a node: the CNF id of its variable if both children are constants,
/// otherwise a new CNF variable `id` (and `id` is incremented). Returns the
/// next free id.
#[doc(alias = "DddmpWriteNodeIndexCnfWithTerminalCheck")]
fn dddmp_write_node_index_cnf_with_terminal_check(dd: &mut DdManager, f: DdNode, cnf_ids: &[i32], id: i32) -> i32 {
    let mut id = id;
    if !dd.is_constant_int(f) {
        if dd.is_constant_int(dd.cudd_t(f)) && dd.is_constant_int(dd.cudd_e(f)) {
            /* If Variable SET ID as Variable ID */
            let v = cnf_ids[dd.index_of(f) as usize];
            dd.node_mut(f).next = DdNode((v as u32) << 1);
        } else {
            dd.node_mut(f).next = DdNode((id as u32) << 1);
            id += 1;
        }
    }
    id
}

/// Port of `DddmpClearVisitedCnf`: marks a node as not visited.
#[doc(alias = "DddmpClearVisitedCnf")]
fn dddmp_clear_visited_cnf(dd: &mut DdManager, f: DdNode) {
    let n = dd.node_mut(f.regular());
    n.next = DdNode(n.next.0 & !1);
}

/// Port of `NumberNodeRecurCnf`: numbers nodes recursively in post-order
/// ("visited" flag with inverse polarity).
#[doc(alias = "NumberNodeRecurCnf")]
fn number_node_recur_cnf(dd: &mut DdManager, f: DdNode, cnf_ids: &[i32], id: i32) -> i32 {
    let f = f.regular();
    let mut id = id;
    if !dddmp_visited_cnf(dd, f) {
        return id;
    }
    if !dd.is_constant_int(f) {
        id = number_node_recur_cnf(dd, dd.cudd_t(f), cnf_ids, id);
        id = number_node_recur_cnf(dd, dd.cudd_e(f), cnf_ids, id);
    }
    id = dddmp_write_node_index_cnf_with_terminal_check(dd, f, cnf_ids, id);
    dddmp_clear_visited_cnf(dd, f);
    id
}

/// Port of `DddmpDdNodesCheckIncomingAndScanPath`: marks with 1 (cut point)
/// the nodes with more than `edgeInTh` incoming edges or at the end of a
/// path longer than `pathLengthTh`, with 0 the others ("visited" flag with
/// the right polarity).
#[doc(alias = "DddmpDdNodesCheckIncomingAndScanPath")]
fn dddmp_dd_nodes_check_incoming_and_scan_path(
    dd: &mut DdManager,
    f: DdNode,
    path_length_current: i32,
    edge_in_th: i32,
    path_length_th: i32,
) {
    let f = f.regular();
    let mut path_length_current = path_length_current;

    if dddmp_visited_cnf(dd, f) {
        return;
    }

    if dd.is_constant_int(f) {
        return;
    }

    path_length_current += 1;
    let ret_value = dddmp_read_node_index_cnf(dd, f);

    if (edge_in_th >= 0 && ret_value > edge_in_th) || (path_length_th >= 0 && path_length_current > path_length_th) {
        dddmp_write_node_index_cnf(dd, f, 1);
        path_length_current = 0;
    } else {
        dddmp_write_node_index_cnf(dd, f, 0);
    }

    dddmp_dd_nodes_check_incoming_and_scan_path(dd, dd.cudd_t(f), path_length_current, edge_in_th, path_length_th);
    dddmp_dd_nodes_check_incoming_and_scan_path(dd, dd.cudd_e(f), path_length_current, edge_in_th, path_length_th);

    dddmp_set_visited_cnf(dd, f);
}

/// Port of `DddmpDdNodesNumberEdgesRecur`: numbers the cut points ("visited"
/// flag with inverse polarity). Index 0 stays 0; an index >= 1 gets a CNF
/// variable.
#[doc(alias = "DddmpDdNodesNumberEdgesRecur")]
fn dddmp_dd_nodes_number_edges_recur(dd: &mut DdManager, f: DdNode, cnf_ids: &[i32], id: i32) -> i32 {
    let f = f.regular();
    let mut id = id;

    if !dddmp_visited_cnf(dd, f) {
        return id;
    }

    if dd.is_constant_int(f) {
        return id;
    }

    id = dddmp_dd_nodes_number_edges_recur(dd, dd.cudd_t(f), cnf_ids, id);
    id = dddmp_dd_nodes_number_edges_recur(dd, dd.cudd_e(f), cnf_ids, id);

    let ret_value = dddmp_read_node_index_cnf(dd, f);
    if ret_value >= 1 {
        id = dddmp_write_node_index_cnf_with_terminal_check(dd, f, cnf_ids, id);
    } else {
        dddmp_write_node_index_cnf(dd, f, 0);
    }

    dddmp_clear_visited_cnf(dd, f);
    id
}

/// Port of `DddmpDdNodesResetCountRecur`: resets the counter (index) and
/// the "visited" flag of all nodes.
#[doc(alias = "DddmpDdNodesResetCountRecur")]
fn dddmp_dd_nodes_reset_count_recur(dd: &mut DdManager, f: DdNode) -> i32 {
    let f = f.regular();

    if !dddmp_visited_cnf(dd, f) {
        return DDDMP_SUCCESS;
    }

    if !dd.is_constant_int(f) {
        let _ = dddmp_dd_nodes_reset_count_recur(dd, dd.cudd_t(f));
        let _ = dddmp_dd_nodes_reset_count_recur(dd, dd.cudd_e(f));
    }

    dddmp_write_node_index_cnf(dd, f, 0);
    dddmp_clear_visited_cnf(dd, f);
    DDDMP_SUCCESS
}

/// Port of `DddmpDdNodesCountEdgesRecur`: counts the incoming edges of each
/// node (stored in the index field).
#[doc(alias = "DddmpDdNodesCountEdgesRecur")]
fn dddmp_dd_nodes_count_edges_recur(dd: &mut DdManager, f: DdNode) -> i32 {
    let f = f.regular();

    if dd.is_constant_int(f) {
        return DDDMP_SUCCESS;
    }

    if dd.is_constant_int(dd.cudd_t(f)) && dd.is_constant_int(dd.cudd_e(f)) {
        return DDDMP_SUCCESS;
    }

    let mut index_value = dddmp_read_node_index_cnf(dd, f);

    /* IF (first time) THEN recur */
    if index_value == 0 {
        let _ = dddmp_dd_nodes_count_edges_recur(dd, dd.cudd_t(f));
        let _ = dddmp_dd_nodes_count_edges_recur(dd, dd.cudd_e(f));
    }

    /* Increment Incoming-Edge Count Flag */
    index_value += 1;
    dddmp_write_node_index_cnf(dd, f, index_value);

    DDDMP_SUCCESS
}

/// Port of `RemoveFromUniqueRecurCnf`: removes a node from the unique table
/// (recursively). Constants remain untouched.
#[doc(alias = "RemoveFromUniqueRecurCnf")]
fn remove_from_unique_recur_cnf(dd_mgr: &mut DdManager, f: DdNode) {
    let f = f.regular();
    if dddmp_visited_cnf(dd_mgr, f) {
        return;
    }
    if !dd_mgr.is_constant_int(f) {
        remove_from_unique_recur_cnf(dd_mgr, dd_mgr.cudd_t(f));
        remove_from_unique_recur_cnf(dd_mgr, dd_mgr.cudd_e(f));
        unlink_from_unique(dd_mgr, f);
        dd_mgr.node_mut(f).next = DdNode::NULL;
    }
    dddmp_set_visited_cnf(dd_mgr, f);
}

/// Port of `RestoreInUniqueRecurCnf`: restores a node in the unique table
/// (recursively).
#[doc(alias = "RestoreInUniqueRecurCnf")]
fn restore_in_unique_recur_cnf(dd_mgr: &mut DdManager, f: DdNode) {
    let f = f.regular();
    if !dd_mgr.node(f).next.is_complement() {
        return;
    }
    if dd_mgr.is_constant_int(f) {
        /* StQ 11.02.2004:
        Bug fixed --> restore NULL within the next field */
        dd_mgr.node_mut(f).next = DdNode::NULL;
        return;
    }
    restore_in_unique_recur_cnf(dd_mgr, dd_mgr.cudd_t(f));
    restore_in_unique_recur_cnf(dd_mgr, dd_mgr.cudd_e(f));
    relink_in_unique(dd_mgr, f);
}

/// Port of `DddmpPrintBddAndNextRecur`: prints debug information for a BDD
/// (no visited check, as in C). "Pointers" are the raw handle values.
#[doc(alias = "DddmpPrintBddAndNextRecur")]
fn dddmp_print_bdd_and_next_recur(dd_mgr: &DdManager, f: DdNode) -> i32 {
    let f_ptr = f.regular();
    if f.is_complement() {
        print!("sign=- ptr={} ", f_ptr.raw());
    } else {
        print!("sign=+ ptr={} ", f_ptr.raw());
    }

    if dd_mgr.is_constant_int(f_ptr) {
        println!("one");
        return DDDMP_SUCCESS;
    }

    println!(
        "thenPtr={} elsePtr={} BddId={} CnfId={} Visited={}",
        dd_mgr.cudd_t(f_ptr).raw(),
        dd_mgr.cudd_e(f_ptr).raw(),
        dd_mgr.index_of(f_ptr),
        dddmp_read_node_index_cnf(dd_mgr, f_ptr),
        dddmp_visited_cnf(dd_mgr, f_ptr) as i32
    );

    let mut t_ptr = dd_mgr.cudd_t(f_ptr);
    let mut e_ptr = dd_mgr.cudd_e(f_ptr);
    if f.is_complement() {
        t_ptr = t_ptr.not();
        e_ptr = e_ptr.not();
    }

    let _ = dddmp_print_bdd_and_next_recur(dd_mgr, t_ptr);
    let _ = dddmp_print_bdd_and_next_recur(dd_mgr, e_ptr);

    DDDMP_SUCCESS
}
