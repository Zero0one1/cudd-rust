//! Port of `dddmpNodeBdd.c`: functions to handle BDD node infos and
//! numbering.
//!
//! As in C, the node number is written in the `next` field of the node
//! (shifted left by one); the least significant bit of `next` is the
//! "visited" flag. Because `next` is also the unique-table chain link, the
//! nodes are first unlinked from the unique table and relinked afterwards.

use crate::cudd::cudd_int::{dd_hash, uptr, DdManager, DdNode};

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
        dd.node_mut(f).next = DdNode((id as u32) << 1);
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
    let n = dd.node_mut(f.regular());
    n.next = DdNode(n.next.0 | 1);
}

/// Port of `DddmpClearVisitedBdd`: marks a node as not visited.
#[doc(alias = "DddmpClearVisitedBdd")]
pub(crate) fn dddmp_clear_visited_bdd(dd: &mut DdManager, f: DdNode) {
    let n = dd.node_mut(f.regular());
    n.next = DdNode(n.next.0 & !1);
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
        unlink_from_unique(dd_mgr, f);
        dd_mgr.node_mut(f).next = DdNode::NULL;
    }
    dddmp_set_visited_bdd(dd_mgr, f);
}

/// The unlinking loop shared by the `RemoveFromUniqueRecur*` functions:
/// locates the subtable and collision list of `f` and unlinks `f`.
pub(crate) fn unlink_from_unique(dd_mgr: &mut DdManager, f: DdNode) {
    let level = dd_mgr.perm[dd_mgr.index_of(f) as usize] as usize;
    let (t, e) = (dd_mgr.cudd_t(f), dd_mgr.cudd_e(f));
    let pos = dd_hash(uptr(t.ptr()), uptr(e.ptr()), dd_mgr.subtables[level].shift) as usize;
    let mut node = dd_mgr.subtables[level].nodelist[pos];
    let mut last: Option<DdNode> = None;
    while !node.is_null() {
        /* node != sentinel */
        let next = dd_mgr.node(node).next;
        if node == f {
            match last {
                Some(l) => dd_mgr.node_mut(l).next = next,
                None => dd_mgr.subtables[level].nodelist[pos] = next,
            }
            break;
        } else {
            last = Some(node);
            node = next;
        }
    }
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
        dd_mgr.node_mut(f).next = DdNode::NULL;
        return;
    }
    restore_in_unique_recur_bdd(dd_mgr, dd_mgr.cudd_t(f));
    restore_in_unique_recur_bdd(dd_mgr, dd_mgr.cudd_e(f));
    relink_in_unique(dd_mgr, f);
}

/// The insertion code shared by the `RestoreInUniqueRecur*` functions.
pub(crate) fn relink_in_unique(dd_mgr: &mut DdManager, f: DdNode) {
    let level = dd_mgr.perm[dd_mgr.index_of(f) as usize] as usize;
    let t = dd_mgr.cudd_t(f);
    let e = dd_mgr.cudd_e(f);
    let pos = dd_hash(uptr(t.ptr()), uptr(e.ptr()), dd_mgr.subtables[level].shift) as usize;
    /* previousP = &(nodelist[pos]): None stands for the bucket head. */
    let mut previous: Option<DdNode> = None;
    let mut looking = dd_mgr.subtables[level].nodelist[pos];
    while t < dd_mgr.cudd_t(looking) {
        previous = Some(looking);
        looking = dd_mgr.node(looking).next;
    }
    while t == dd_mgr.cudd_t(looking) && e < dd_mgr.cudd_e(looking) {
        previous = Some(looking);
        looking = dd_mgr.node(looking).next;
    }
    dd_mgr.node_mut(f).next = looking;
    match previous {
        Some(p) => dd_mgr.node_mut(p).next = f,
        None => dd_mgr.subtables[level].nodelist[pos] = f,
    }
}
