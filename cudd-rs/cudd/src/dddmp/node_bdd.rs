//! Port of `dddmpNodeBdd.c`: functions to handle BDD node infos and
//! numbering.
//!
//! As in C, the node number is written in the `next` field of the node
//! (shifted left by one); the least significant bit of `next` is the
//! "visited" flag. Because `next` is also the unique-table chain link, the
//! nodes are first unlinked from the unique table and relinked afterwards.

use crate::cudd::cudd_int::{DdManager, DdNode};

/// Port of `DddmpNumberBddNodes`: removes nodes from the unique table and
/// numbers them (post-order, from 1). Returns the number of nodes.
///
/// No new nodes may be created before [`dddmp_unnumber_bdd_nodes`] has
/// re-inserted the nodes in the unique table.
#[doc(alias = "DddmpNumberBddNodes")]
pub(crate) fn dddmp_number_bdd_nodes(dd_mgr: &mut DdManager, f: &[DdNode], n: i32) -> i32 {
    let mut id = 0;
    for &fi in f.iter().take(n as usize) {
        remove_from_unique_recur_bdd(dd_mgr, fi);
    }
    for &fi in f.iter().take(n as usize) {
        id = number_node_recur_bdd(dd_mgr, fi, id);
    }
    id
}

/// Port of `DddmpUnnumberBddNodes`: restores the nodes in the unique table,
/// losing the numbering.
#[doc(alias = "DddmpUnnumberBddNodes")]
pub(crate) fn dddmp_unnumber_bdd_nodes(dd_mgr: &mut DdManager, f: &[DdNode], n: i32) {
    for &fi in f.iter().take(n as usize) {
        restore_in_unique_recur_bdd(dd_mgr, fi);
    }
}

/// Port of `DddmpWriteNodeIndexBdd`: writes the index of a node in its
/// `next` field (LSB, the "visited" flag, cleared). Constants are skipped.
#[doc(alias = "DddmpWriteNodeIndexBdd")]
pub(crate) fn dddmp_write_node_index_bdd(dd: &mut DdManager, f: DdNode, id: i32) {
    if !dd.is_constant_int(f) {
        dd.write_number(f, id);
    }
}

/// Port of `DddmpReadNodeIndexBdd`: reads the index of a node (1 for the
/// constant).
#[doc(alias = "DddmpReadNodeIndexBdd")]
pub(crate) fn dddmp_read_node_index_bdd(dd: &DdManager, f: DdNode) -> i32 {
    if !dd.is_constant_int(f) {
        (dd.node(f).next.0 as i32) >> 1
    } else {
        1
    }
}

/// Port of `DddmpVisitedBdd`: returns true if the node is visited.
#[doc(alias = "DddmpVisitedBdd")]
pub(crate) fn dddmp_visited_bdd(dd: &DdManager, f: DdNode) -> bool {
    dd.node(f.regular()).next.0 & 1 != 0
}

/// Port of `DddmpSetVisitedBdd`: marks a node as visited.
#[doc(alias = "DddmpSetVisitedBdd")]
pub(crate) fn dddmp_set_visited_bdd(dd: &mut DdManager, f: DdNode) {
    dd.set_mark(f);
}

/// Port of `DddmpClearVisitedBdd`: marks a node as not visited.
#[doc(alias = "DddmpClearVisitedBdd")]
pub(crate) fn dddmp_clear_visited_bdd(dd: &mut DdManager, f: DdNode) {
    dd.clear_mark(f);
}

/// Port of `NumberNodeRecurBdd`: numbers nodes recursively in post-order.
/// The "visited" flag is used with inverse polarity, because all nodes
/// were set "visited" when removing them from the unique table.
#[doc(alias = "NumberNodeRecurBdd")]
fn number_node_recur_bdd(dd: &mut DdManager, f: DdNode, id: i32) -> i32 {
    let f = f.regular();
    let mut id = id;
    if !dddmp_visited_bdd(dd, f) {
        return id;
    }
    if !dd.is_constant_int(f) {
        id = number_node_recur_bdd(dd, dd.cudd_t(f), id);
        id = number_node_recur_bdd(dd, dd.cudd_e(f), id);
    }
    id += 1;
    dddmp_write_node_index_bdd(dd, f, id);
    dddmp_clear_visited_bdd(dd, f);
    id
}

/// Port of `RemoveFromUniqueRecurBdd`: removes a node from the unique table
/// by unlinking it from its collision list, recurring on the children.
/// Constants remain untouched. Nodes are left with the "visited" flag set.
#[doc(alias = "RemoveFromUniqueRecurBdd")]
fn remove_from_unique_recur_bdd(dd_mgr: &mut DdManager, f: DdNode) {
    let f = f.regular();
    if dddmp_visited_bdd(dd_mgr, f) {
        return;
    }
    if !dd_mgr.is_constant_int(f) {
        remove_from_unique_recur_bdd(dd_mgr, dd_mgr.cudd_t(f));
        remove_from_unique_recur_bdd(dd_mgr, dd_mgr.cudd_e(f));
        dd_mgr.take_out_of_chain(f);
    }
    dddmp_set_visited_bdd(dd_mgr, f);
}

/// Port of `RestoreInUniqueRecurBdd`: restores a node in the unique table
/// (recursively). Nodes are inserted in the sorted position of their
/// collision list, as `cuddUniqueInter` does.
#[doc(alias = "RestoreInUniqueRecurBdd")]
fn restore_in_unique_recur_bdd(dd_mgr: &mut DdManager, f: DdNode) {
    let f = f.regular();
    if !dd_mgr.node(f).next.is_complement() {
        return;
    }
    if dd_mgr.is_constant_int(f) {
        /* StQ 11.02.2004:
        Bug fixed --> restore NULL within the next field */
        dd_mgr.restore_constant_link(f, DdNode::NULL);
        return;
    }
    restore_in_unique_recur_bdd(dd_mgr, dd_mgr.cudd_t(f));
    restore_in_unique_recur_bdd(dd_mgr, dd_mgr.cudd_e(f));
    dd_mgr.put_back_in_chain(f);
}
