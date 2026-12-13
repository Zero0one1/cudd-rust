//! Port of `dddmpNodeAdd.c`: functions to handle ADD node infos and
//! numbering.
//!
//! Same scheme as `node_bdd.rs`, except that constant nodes are numbered
//! too (an ADD has several terminal nodes): their number is written in the
//! `next` field, which for a constant is the link of its collision list in
//! the constant table. As in C, that link is lost: after the store the
//! `next` field of each stored constant is `NULL`.

use super::node_bdd::{relink_in_unique, unlink_from_unique};
use crate::cudd::cudd_int::{DdManager, DdNode};

/// Port of `DddmpNumberAddNodes`: removes nodes from the unique table and
/// numbers them (post-order, from 1). Returns the number of nodes.
#[doc(alias = "DddmpNumberAddNodes")]
pub(crate) fn dddmp_number_add_nodes(dd_mgr: &mut DdManager, f: &[DdNode], n: i32) -> i32 {
    let mut id = 0;
    for &fi in f.iter().take(n as usize) {
        remove_from_unique_recur_add(dd_mgr, fi);
    }
    for &fi in f.iter().take(n as usize) {
        id = number_node_recur_add(dd_mgr, fi, id);
    }
    id
}

/// Port of `DddmpUnnumberAddNodes`: restores the nodes in the unique table,
/// losing the numbering.
#[doc(alias = "DddmpUnnumberAddNodes")]
pub(crate) fn dddmp_unnumber_add_nodes(dd_mgr: &mut DdManager, f: &[DdNode], n: i32) {
    for &fi in f.iter().take(n as usize) {
        restore_in_unique_recur_add(dd_mgr, fi);
    }
}

/// Port of `DddmpWriteNodeIndexAdd`: writes the index of a node (constants
/// included) in its `next` field.
#[doc(alias = "DddmpWriteNodeIndexAdd")]
pub(crate) fn dddmp_write_node_index_add(dd: &mut DdManager, f: DdNode, id: i32) {
    /* if (1 || !Cudd_IsConstant (f)) */
    dd.node_mut(f).next = DdNode((id as u32) << 1);
}

/// Port of `DddmpReadNodeIndexAdd`: reads the index of a node (constants
/// included).
#[doc(alias = "DddmpReadNodeIndexAdd")]
pub(crate) fn dddmp_read_node_index_add(dd: &DdManager, f: DdNode) -> i32 {
    /* if (1 || !Cudd_IsConstant (f)) */
    (dd.node(f).next.0 as i32) >> 1
}

/// Port of `DddmpVisitedAdd`: returns true if the node is visited.
#[doc(alias = "DddmpVisitedAdd")]
pub(crate) fn dddmp_visited_add(dd: &DdManager, f: DdNode) -> bool {
    dd.node(f.regular()).next.0 & 1 != 0
}

/// Port of `DddmpSetVisitedAdd`: marks a node as visited.
#[doc(alias = "DddmpSetVisitedAdd")]
pub(crate) fn dddmp_set_visited_add(dd: &mut DdManager, f: DdNode) {
    let n = dd.node_mut(f.regular());
    n.next = DdNode(n.next.0 | 1);
}

/// Port of `DddmpClearVisitedAdd`: marks a node as not visited.
#[doc(alias = "DddmpClearVisitedAdd")]
pub(crate) fn dddmp_clear_visited_add(dd: &mut DdManager, f: DdNode) {
    let n = dd.node_mut(f.regular());
    n.next = DdNode(n.next.0 & !1);
}

/// Port of `NumberNodeRecurAdd`: numbers nodes recursively in post-order
/// ("visited" flag with inverse polarity).
#[doc(alias = "NumberNodeRecurAdd")]
fn number_node_recur_add(dd: &mut DdManager, f: DdNode, id: i32) -> i32 {
    let f = f.regular();
    let mut id = id;
    if !dddmp_visited_add(dd, f) {
        return id;
    }
    if !dd.is_constant_int(f) {
        id = number_node_recur_add(dd, dd.cudd_t(f), id);
        id = number_node_recur_add(dd, dd.cudd_e(f), id);
    }
    id += 1;
    dddmp_write_node_index_add(dd, f, id);
    dddmp_clear_visited_add(dd, f);
    id
}

/// Port of `RemoveFromUniqueRecurAdd`: removes a node from the unique table
/// (recursively). Constants remain untouched.
#[doc(alias = "RemoveFromUniqueRecurAdd")]
fn remove_from_unique_recur_add(dd_mgr: &mut DdManager, f: DdNode) {
    let f = f.regular();
    if dddmp_visited_add(dd_mgr, f) {
        return;
    }
    if !dd_mgr.is_constant_int(f) {
        remove_from_unique_recur_add(dd_mgr, dd_mgr.cudd_t(f));
        remove_from_unique_recur_add(dd_mgr, dd_mgr.cudd_e(f));
        unlink_from_unique(dd_mgr, f);
        dd_mgr.node_mut(f).next = DdNode::NULL;
    }
    dddmp_set_visited_add(dd_mgr, f);
}

/// Port of `RestoreInUniqueRecurAdd`: restores a node in the unique table
/// (recursively).
#[doc(alias = "RestoreInUniqueRecurAdd")]
fn restore_in_unique_recur_add(dd_mgr: &mut DdManager, f: DdNode) {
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
    restore_in_unique_recur_add(dd_mgr, dd_mgr.cudd_t(f));
    restore_in_unique_recur_add(dd_mgr, dd_mgr.cudd_e(f));
    relink_in_unique(dd_mgr, f);
}
