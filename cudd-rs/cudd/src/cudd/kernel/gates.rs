//! The gates: what code outside the core may do to the tables, besides calling the operations of the other files here.
//!
//! Each function changes one kind of field that cannot damage the diagram (marks, group links, options), or does a
//! complete step (`shrink_death_row`). The exception are the last four, for dddmp: between `take_out_of_chain` and
//! `put_back_in_chain` a node is not in the unique table. The rules S2 and S8 of `CORE_SPEC.md` don't hold then, and no
//! node may be created and no collection may run.

use super::cudd_h::*;
use super::cudd_int::*;
use crate::mtr::MtrArena;

/// Marks: the complement bit of `next`. A finished operation leaves no marks (S8).
impl DdManager {
    /// Marks the node (which may be marked already).
    #[inline(always)]
    pub(crate) fn set_mark(&mut self, n: DdNode) {
        let nd = &mut self.tables.nodes[n.idx()];
        nd.next = nd.next.complement();
    }

    /// Takes the mark away, if there is one.
    #[inline(always)]
    pub(crate) fn clear_mark(&mut self, n: DdNode) {
        let nd = &mut self.tables.nodes[n.idx()];
        nd.next = nd.next.regular();
    }

    /// Port of `ddDagInt`: performs the recursive step of `Cudd_DagSize`.
    /// Marks visited nodes by complementing their `next` field.
    #[doc(alias = "ddDagInt")]
    pub(crate) fn dd_dag_int(&mut self, n: DdNode) -> i32 {
        dag_int(&mut self.tables.nodes, n)
    }

    /// Port of `ddClearFlag`: performs a DFS from f, clearing the visited
    /// flag (the complement bit of `next`) of the nodes.
    #[doc(alias = "ddClearFlag")]
    pub(crate) fn dd_clear_flag(&mut self, f: DdNode) {
        clear_flag(&mut self.tables.nodes, f)
    }
}

/* `ddDagInt` and `ddClearFlag` as loops with an explicit stack: the else
** child is pushed and the walk continues with the then child, so there is
** no call per edge. The stack is local (not the manager's `stack`, which
** callers such as `Cudd_SupportIndices` use while clearing flags). They
** mark and unmark exactly the nodes the C recursion visits; only the order
** differs, which nothing observes (the count is a sum). */

/// `ddDagInt` (see [`DdManager::dd_dag_int`]).
fn dag_int(nodes: &mut [DdNodeData], n: DdNode) -> i32 {
    let mut count = 0;
    let mut stack: Vec<DdNode> = Vec::new();
    let mut n = n;
    loop {
        let nd = &mut nodes[n.idx()];
        if !nd.next.is_complement() {
            nd.next = nd.next.not();
            count += 1;
            if nd.index != CUDD_CONST_INDEX {
                stack.push(nd.e.regular());
                n = nd.t;
                continue;
            }
        }
        match stack.pop() {
            Some(e) => n = e,
            None => return count,
        }
    }
}

/// `ddClearFlag` (see [`DdManager::dd_clear_flag`]).
fn clear_flag(nodes: &mut [DdNodeData], f: DdNode) {
    let mut stack: Vec<DdNode> = Vec::new();
    let mut f = f;
    loop {
        let nd = &mut nodes[f.idx()];
        if nd.next.is_complement() {
            /* Clear visited flag. */
            nd.next = nd.next.regular();
            if nd.index != CUDD_CONST_INDEX {
                stack.push(nd.e.regular());
                f = nd.t;
                continue;
            }
        }
        match stack.pop() {
            Some(e) => f = e,
            None => return,
        }
    }
}

/// Fields of the subtables that the reordering methods use to remember groups, and options set by the user.
impl DdManager {
    /// Links level `x` to level `next` in the list of its group.
    #[inline(always)]
    pub(crate) fn set_group_next(&mut self, x: i32, next: u32) {
        self.tables.subtables[x as usize].next = next;
    }

    /// The same for a ZDD level.
    #[inline(always)]
    pub(crate) fn set_group_next_z(&mut self, x: i32, next: u32) {
        self.tables.subtable_z[x as usize].next = next;
    }

    pub(crate) fn set_bind_var(&mut self, level: usize, bind: i32) {
        self.tables.subtables[level].bind_var = bind;
    }

    pub(crate) fn set_level_type(&mut self, level: usize, t: CuddVariableType) {
        self.tables.subtables[level].var_type = t;
    }

    pub(crate) fn set_pair_index(&mut self, level: usize, pair: i32) {
        self.tables.subtables[level].pair_index = pair;
    }

    pub(crate) fn set_to_be_grouped(&mut self, level: usize, g: CuddLazyGroupType) {
        self.tables.subtables[level].var_to_be_grouped = g;
    }

    pub(crate) fn set_var_handled(&mut self, level: usize, handled: i32) {
        self.tables.subtables[level].var_handled = handled;
    }
}

/// Complete steps.
impl DdManager {
    /// Counts the constant `n` as dead again if nobody refers to it. Some
    /// recursions keep numbers as constant nodes in a local table, whose
    /// look-up revives a dead result (C: `table->dead++; table->constants.dead++`).
    #[inline(always)]
    pub(crate) fn recount_dead_constant(&mut self, n: DdNode) {
        debug_assert!(self.is_constant_int(n));
        if self.node(n).ref_ == 0 {
            self.tables.dead = self.tables.dead.wrapping_add(1);
            self.tables.constants.dead = self.tables.constants.dead.wrapping_add(1);
        }
    }

    /// Releases the nodes of the death row and leaves it with one entry
    /// (part of `Cudd_AutodynEnable`).
    pub(crate) fn shrink_death_row(&mut self) {
        self.cudd_clear_death_row();
        let t = &mut self.tables;
        t.death_row_depth = 1;
        t.dead_mask = (t.death_row_depth - 1) as u32;
        if t.next_dead as u32 > t.dead_mask {
            t.next_dead = 0;
        }
        t.death_row.truncate(t.death_row_depth as usize);
        t.death_row.resize(t.death_row_depth as usize, DdNode::NULL);
    }

    /// Gives fresh ZDD variables the order of the BDD variables, each
    /// replaced by `multiplicity` neighbours (part of `Cudd_zddVarsFromBddVars`).
    pub(crate) fn zdd_order_from_bdd(&mut self, multiplicity: i32) {
        let m = multiplicity as usize;
        for i in 0..self.size as usize {
            for j in 0..m {
                self.tables.perm_z[i * m + j] = self.perm[i] * multiplicity + j as i32;
                let p = self.perm_z[i * m + j] as usize;
                self.tables.invperm_z[p] = (i * m + j) as i32;
            }
        }
        for i in 0..self.size_z as usize {
            let u = self.univ.as_ref().unwrap()[i];
            let ip = self.invperm_z[i] as u32;
            self.node_mut(u).index = ip;
        }
    }
}

/// Views: a part outside the tables to write, together with the tables to read.
impl DdManager {
    pub(crate) fn mtr_and_tables(&mut self) -> (&mut MtrArena, &mut dyn std::io::Write, &Tables) {
        (&mut self.mtr, &mut *self.out, &self.tables)
    }

    pub(crate) fn local_caches_and_tables(
        &mut self,
    ) -> (&mut Vec<Option<super::lcache::DdLocalCacheData>>, &Tables) {
        (&mut self.local_caches, &self.tables)
    }
}

/// For dddmp, which numbers the nodes in their `next` field while it stores them.
impl DdManager {
    /// Writes a number in the `next` field of a node that is out of its
    /// chain, or of a constant (whose link the caller saves).
    pub(crate) fn write_number(&mut self, f: DdNode, id: i32) {
        self.node_mut(f).next = DdNode((id as u32) << 1);
    }

    /// Restores the link of a constant after a store.
    pub(crate) fn restore_constant_link(&mut self, n: DdNode, next: DdNode) {
        debug_assert!(self.is_constant_int(n));
        self.node_mut(n).next = next;
    }

    /// The unlinking loop shared by the `RemoveFromUniqueRecur*` functions:
    /// locates the subtable and collision list of `f` and unlinks `f`.
    pub(crate) fn take_out_of_chain(&mut self, f: DdNode) {
        let level = self.perm[self.index_of(f) as usize] as usize;
        let (t, e) = (self.cudd_t(f), self.cudd_e(f));
        let pos = dd_hash(uptr(t.ptr()), uptr(e.ptr()), self.subtables[level].shift) as usize;
        let mut node = self.subtables[level].nodelist[pos];
        let mut last: Option<DdNode> = None;
        while !node.is_null() {
            /* node != sentinel */
            let next = self.node(node).next;
            if node == f {
                match last {
                    Some(l) => self.node_mut(l).next = next,
                    None => self.tables.subtables[level].nodelist[pos] = next,
                }
                break;
            } else {
                last = Some(node);
                node = next;
            }
        }
        self.node_mut(f).next = DdNode::NULL;
    }

    /// The insertion code shared by the `RestoreInUniqueRecur*` functions.
    pub(crate) fn put_back_in_chain(&mut self, f: DdNode) {
        let level = self.perm[self.index_of(f) as usize] as usize;
        let t = self.cudd_t(f);
        let e = self.cudd_e(f);
        let pos = dd_hash(uptr(t.ptr()), uptr(e.ptr()), self.subtables[level].shift) as usize;
        /* previousP = &(nodelist[pos]): None stands for the bucket head. */
        let mut previous: Option<DdNode> = None;
        let mut looking = self.subtables[level].nodelist[pos];
        while t < self.cudd_t(looking) {
            previous = Some(looking);
            looking = self.node(looking).next;
        }
        while t == self.cudd_t(looking) && e < self.cudd_e(looking) {
            previous = Some(looking);
            looking = self.node(looking).next;
        }
        self.node_mut(f).next = looking;
        match previous {
            Some(p) => self.node_mut(p).next = f,
            None => self.tables.subtables[level].nodelist[pos] = f,
        }
    }
}
