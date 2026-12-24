//! Reference counting (port of `cuddRef.c`).
//!
//! The iterative procedures use the manager stack (`DdManager::stack`) exactly
//! as the C code does.

use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_Ref`: increases the reference count of a node. (C's
    /// "if it is not saturated" applies only to 32-bit builds; on 64-bit
    /// platforms C does not saturate counts, and neither does the port.)
    ///
    /// Call it on every node an operation returns that you keep beyond the
    /// next call that can create nodes: unreferenced nodes may be freed by
    /// garbage collection, and reordering moves only referenced diagrams.
    /// Each `ref_` must be balanced by one [`DdManager::recursive_deref`]
    /// ([`DdManager::recursive_deref_zdd`] for ZDDs). Complement handles are
    /// handled (the regular node is referenced). The object layer
    /// ([`crate::obj`]) does all this automatically.
    #[doc(alias = "Cudd_Ref")]
    pub fn ref_(&mut self, n: DdNode) {
        self.cudd_ref(n);
    }

    /// Port of `Cudd_RecursiveDeref`: decreases the reference count of node
    /// `n`. If `n` dies, recursively decreases the reference counts of its
    /// children.
    ///
    /// This disposes of a BDD or ADD that is no longer needed; the dead nodes
    /// are reclaimed at the next garbage collection (until then a cache hit
    /// can revive them). Use [`DdManager::recursive_deref_zdd`] for ZDDs.
    /// Dereferencing a node whose count is already 0 is a caller error that
    /// corrupts the count, as in C (the port does not check it here either);
    /// [`DdManager::debug_check`] and [`DdManager::check_keys`] detect the
    /// damage.
    #[doc(alias = "Cudd_RecursiveDeref")]
    #[inline]
    pub fn recursive_deref(&mut self, n: DdNode) {
        let live = self.keys.wrapping_sub(self.dead);
        if live > self.peak_live_nodes {
            self.peak_live_nodes = live;
        }
        /* Inline fast path: the node does not die (the first iteration of
        ** the C loop, which then pops the empty stack and stops). */
        let nd = &mut self.tables.nodes[n.idx()];
        if nd.ref_ != 1 {
            nd.ref_ = nd.ref_.wrapping_sub(1);
            return;
        }
        self.recursive_deref_dies(n);
    }

    /// The rest of `Cudd_RecursiveDeref` when `n` dies.
    #[inline(never)]
    fn recursive_deref_dies(&mut self, n: DdNode) {
        let mut sp: usize = 1;
        let mut nn = n.regular();

        /* Disjoint borrows of the fields the loop touches. */
        let DdManager { tables: Tables { nodes, perm, subtables, constants, dead, .. }, stack, .. } = &mut *self;
        let (nodes, stack, perm) = (&mut nodes[..], &mut stack[..], &perm[..]);

        loop {
            let nd = &mut nodes[nn.idx()];
            if nd.ref_ == 1 {
                nd.ref_ = 0;
                *dead += 1;
                if nd.index == CUDD_CONST_INDEX {
                    constants.dead += 1;
                    sp -= 1;
                    nn = stack[sp];
                } else {
                    let ord = perm[nd.index as usize] as usize;
                    stack[sp] = nd.e.regular();
                    sp += 1;
                    subtables[ord].dead += 1;
                    nn = nd.t;
                }
            } else {
                nd.ref_ = nd.ref_.wrapping_sub(1);
                sp -= 1;
                nn = stack[sp];
            }
            if sp == 0 {
                break;
            }
        }
    }

    /// Port of `Cudd_IterDerefBdd`: decreases the reference count of BDD node
    /// `n`; if `n` dies, recursively decreases the reference counts of its
    /// children. It cannot be used on ADDs (it assumes that no constant node
    /// will ever die).
    #[doc(alias = "Cudd_IterDerefBdd")]
    #[inline]
    pub fn iter_deref_bdd(&mut self, n: DdNode) {
        let live = self.keys.wrapping_sub(self.dead);
        if live > self.peak_live_nodes {
            self.peak_live_nodes = live;
        }
        /* Inline fast path: the node does not die. */
        let nd = &mut self.tables.nodes[n.idx()];
        if nd.ref_ != 1 {
            nd.ref_ = nd.ref_.wrapping_sub(1);
            return;
        }
        self.iter_deref_bdd_dies(n);
    }

    /// The rest of `Cudd_IterDerefBdd` when `n` dies.
    #[inline(never)]
    fn iter_deref_bdd_dies(&mut self, n: DdNode) {
        let mut sp: usize = 1;
        let mut nn = n.regular();

        let DdManager { tables: Tables { nodes, perm, subtables, dead, .. }, stack, .. } = &mut *self;
        let (nodes, stack, perm) = (&mut nodes[..], &mut stack[..], &perm[..]);

        loop {
            let nd = &mut nodes[nn.idx()];
            if nd.ref_ == 1 {
                nd.ref_ = 0;
                *dead += 1;
                let ord = perm[nd.index as usize] as usize;
                stack[sp] = nd.e.regular();
                sp += 1;
                subtables[ord].dead += 1;
                nn = nd.t;
            } else {
                nd.ref_ = nd.ref_.wrapping_sub(1);
                sp -= 1;
                nn = stack[sp];
            }
            if sp == 0 {
                break;
            }
        }
    }

    /// Port of `Cudd_DelayedDerefBdd`: decreases the reference count of BDD
    /// node `n`, using the death row (a queue of nodes whose dereferencing is
    /// delayed).
    #[doc(alias = "Cudd_DelayedDerefBdd")]
    pub fn delayed_deref_bdd(&mut self, n: DdNode) {
        let live = self.keys.wrapping_sub(self.dead);
        if live > self.peak_live_nodes {
            self.peak_live_nodes = live;
        }

        let n = n.regular();

        if self.nodes[n.idx()].index == CUDD_CONST_INDEX || self.nodes[n.idx()].ref_ > 1 {
            self.cudd_deref(n);
            return;
        }

        let mut nn = self.death_row[self.next_dead as usize];

        if !nn.is_null() {
            let mut sp: usize = 1;
            loop {
                let ni = nn.idx();
                if self.nodes[ni].ref_ == 1 {
                    self.tables.nodes[ni].ref_ = 0;
                    self.tables.dead += 1;
                    let ord = self.perm[self.nodes[ni].index as usize] as usize;
                    self.stack[sp] = self.nodes[ni].e.regular();
                    sp += 1;
                    self.tables.subtables[ord].dead += 1;
                    nn = self.nodes[ni].t;
                } else {
                    self.tables.nodes[ni].ref_ = self.nodes[ni].ref_.wrapping_sub(1);
                    sp -= 1;
                    nn = self.stack[sp];
                }
                if sp == 0 {
                    break;
                }
            }
        }
        self.tables.death_row[self.tables.next_dead as usize] = n;

        /* Udate insertion point. */
        self.tables.next_dead += 1;
        self.tables.next_dead &= self.dead_mask as i32;
    }

    /// Port of `Cudd_RecursiveDerefZdd`: decreases the reference count of ZDD
    /// node `n`; if `n` dies, recursively decreases the reference counts of
    /// its children.
    ///
    /// The ZDD counterpart of [`DdManager::recursive_deref`]; ZDD nodes must
    /// be released with this function (they live in the ZDD unique table).
    #[doc(alias = "Cudd_RecursiveDerefZdd")]
    #[inline]
    pub fn recursive_deref_zdd(&mut self, n: DdNode) {
        /* Inline fast path: the node does not die (the first iteration of
        ** the C loop, which then pops the empty stack and stops). */
        let nd = &mut self.tables.nodes[n.idx()];
        if nd.ref_ != 1 {
            nd.ref_ = nd.ref_.wrapping_sub(1);
            return;
        }
        self.recursive_deref_zdd_dies(n);
    }

    /// The rest of `Cudd_RecursiveDerefZdd` when `n` dies.
    #[inline(never)]
    fn recursive_deref_zdd_dies(&mut self, n: DdNode) {
        let mut sp: usize = 1;
        let mut nn = n;

        /* Disjoint field borrows: one bounds-checked node access per step. */
        let DdManager { tables: Tables { nodes, perm_z, subtable_z, dead_z, .. }, stack, .. } = &mut *self;
        let (nodes, stack, perm_z) = (&mut nodes[..], &mut stack[..], &perm_z[..]);

        loop {
            let nd = &mut nodes[nn.idx()];
            nd.ref_ = nd.ref_.wrapping_sub(1);

            if nd.ref_ == 0 {
                *dead_z += 1;
                let ord = perm_z[nd.index as usize] as usize;
                stack[sp] = nd.e;
                sp += 1;
                subtable_z[ord].dead += 1;
                nn = nd.t;
            } else {
                sp -= 1;
                nn = stack[sp];
            }
            if sp == 0 {
                break;
            }
        }
    }

    /// Port of `Cudd_Deref`: decreases the reference count of a node. Does not
    /// recursively dereference the children.
    ///
    /// C uses it in functions that build a result under a reference and then
    /// return it unreferenced (the usual contract of the C-style API): `ref_`
    /// the result while computing, release the temporaries with
    /// `recursive_deref`, and finally `deref` the result before returning it.
    /// To dispose of a diagram use [`DdManager::recursive_deref`] instead.
    #[doc(alias = "Cudd_Deref")]
    pub fn deref(&mut self, node: DdNode) {
        self.cudd_deref(node);
    }

    /// Port of `Cudd_CheckZeroRef`: checks the unique table for nodes with
    /// non-zero reference counts.
    ///
    /// Returns the number of nodes with non-zero reference count (except for
    /// the cases in which the manager itself holds references).
    #[doc(alias = "Cudd_CheckZeroRef")]
    pub fn check_zero_ref(&mut self) -> i32 {
        let mut count = 0;

        self.cudd_clear_death_row();

        /* First look at the BDD/ADD subtables. */
        let mut remain: i32 = 1; /* reference from the manager */
        let size = self.size;
        remain += 2 * size; /* reference from the BDD projection functions */

        for i in 0..size as usize {
            let st = &self.subtables[i];
            for j in 0..st.slots as usize {
                let mut node = st.nodelist[j];
                while !node.is_null() {
                    let nd = &self.nodes[node.idx()];
                    if nd.ref_ != 0 && nd.ref_ != DD_MAXREF {
                        let index = nd.index as usize;
                        if node != self.vars[index] || nd.ref_ != 1 {
                            count += 1;
                        }
                    }
                    node = nd.next;
                }
            }
        }

        /* Then look at the ZDD subtables. */
        let size = self.size_z;
        if size != 0 {
            /* references from ZDD universe */
            remain += 2;
        }

        for i in 0..size as usize {
            let st = &self.subtable_z[i];
            for j in 0..st.slots as usize {
                let mut node = st.nodelist[j];
                while !node.is_null() {
                    let nd = &self.nodes[node.idx()];
                    if nd.ref_ != 0 && nd.ref_ != DD_MAXREF {
                        let index = nd.index as usize;
                        let univ = self.univ.as_ref().unwrap();
                        if node == univ[self.perm_z[index] as usize] {
                            if nd.ref_ > 2 {
                                count += 1;
                            }
                        } else {
                            count += 1;
                        }
                    }
                    node = nd.next;
                }
            }
        }

        /* Now examine the constant table. Plusinfinity, minusinfinity, and
        ** zero are referenced by the manager. One is referenced by the
        ** manager, by the ZDD universe, and by all projection functions.
        ** All other nodes should have no references.
        */
        for j in 0..self.constants.slots as usize {
            let mut node = self.constants.nodelist[j];
            while !node.is_null() {
                let nd = &self.nodes[node.idx()];
                if nd.ref_ != 0 && nd.ref_ != DD_MAXREF {
                    if node == self.one {
                        if nd.ref_ as i32 != remain {
                            count += 1;
                        }
                    } else if node == self.zero
                        || node == self.plusinfinity
                        || node == self.minusinfinity
                    {
                        if nd.ref_ != 1 {
                            count += 1;
                        }
                    } else {
                        count += 1;
                    }
                }
                node = nd.next;
            }
        }
        count
    }

    /*-----------------------------------------------------------------------*/
    /* Internal functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddReclaim`: brings children of a dead node back.
    #[doc(alias = "cuddReclaim")]
    pub(crate) fn cudd_reclaim(&mut self, n: DdNode) {
        let mut sp: usize = 1;
        let initial_dead = self.dead as f64;

        let mut nn = n.regular();

        {
            let DdManager { tables: Tables { nodes, perm, subtables, constants, dead, .. }, stack, .. } = &mut *self;
            let (nodes, stack, perm) = (&mut nodes[..], &mut stack[..], &perm[..]);

            loop {
                let nd = &mut nodes[nn.idx()];
                if nd.ref_ == 0 {
                    nd.ref_ = 1;
                    *dead -= 1;
                    if nd.index == CUDD_CONST_INDEX {
                        constants.dead -= 1;
                        sp -= 1;
                        nn = stack[sp];
                    } else {
                        let ord = perm[nd.index as usize] as usize;
                        stack[sp] = nd.e.regular();
                        sp += 1;
                        subtables[ord].dead -= 1;
                        nn = nd.t;
                    }
                } else {
                    nd.ref_ = nd.ref_.wrapping_add(1);
                    sp -= 1;
                    nn = stack[sp];
                }
                if sp == 0 {
                    break;
                }
            }
        }

        let nn = n.regular();
        self.cudd_deref(nn);
        self.reclaimed += initial_dead - self.dead as f64;
    }

    /// Port of `cuddReclaimZdd`: brings children of a dead ZDD node back.
    #[doc(alias = "cuddReclaimZdd")]
    pub(crate) fn cudd_reclaim_zdd(&mut self, n: DdNode) {
        let mut sp: usize = 1;
        let mut nn = n;

        loop {
            let ni = nn.idx();
            self.tables.nodes[ni].ref_ = self.nodes[ni].ref_.wrapping_add(1);

            if self.nodes[ni].ref_ == 1 {
                self.tables.dead_z -= 1;
                self.reclaimed += 1.0;
                let ord = self.perm_z[self.nodes[ni].index as usize] as usize;
                self.stack[sp] = self.nodes[ni].e;
                sp += 1;
                self.tables.subtable_z[ord].dead -= 1;
                nn = self.nodes[ni].t;
            } else {
                sp -= 1;
                nn = self.stack[sp];
            }
            if sp == 0 {
                break;
            }
        }

        self.cudd_deref(n);
    }

    /// Port of `cuddShrinkDeathRow`: shrinks the death row by a factor of four.
    #[doc(alias = "cuddShrinkDeathRow")]
    pub(crate) fn cudd_shrink_death_row(&mut self) {
        if self.death_row_depth > 3 {
            for i in (self.death_row_depth / 4) as usize..self.death_row_depth as usize {
                let d = self.death_row[i];
                if d.is_null() {
                    break;
                }
                self.iter_deref_bdd(d);
                self.tables.death_row[i] = DdNode::NULL;
            }
            self.tables.death_row_depth /= 4;
            self.tables.dead_mask = (self.death_row_depth - 1) as u32;
            if self.next_dead as u32 > self.dead_mask {
                self.tables.next_dead = 0;
            }
            self.tables.death_row.truncate(self.death_row_depth as usize);
        }
    }

    /// Port of `cuddClearDeathRow`: clears the death row.
    #[doc(alias = "cuddClearDeathRow")]
    pub(crate) fn cudd_clear_death_row(&mut self) {
        for i in 0..self.death_row_depth as usize {
            let d = self.death_row[i];
            if d.is_null() {
                break;
            }
            self.iter_deref_bdd(d);
            self.tables.death_row[i] = DdNode::NULL;
        }
        self.tables.next_dead = 0;
    }

    /// Port of `cuddIsInDeathRow`: returns the position of `f` in the death
    /// row, or -1.
    #[doc(alias = "cuddIsInDeathRow")]
    pub(crate) fn cudd_is_in_death_row(&self, f: DdNode) -> i32 {
        for i in 0..self.death_row_depth as usize {
            if f == self.death_row[i] {
                return i as i32;
            }
        }
        -1
    }

    /// Port of `cuddTimesInDeathRow`: counts how many times `f` occurs in the
    /// death row.
    #[doc(alias = "cuddTimesInDeathRow")]
    pub(crate) fn cudd_times_in_death_row(&self, f: DdNode) -> i32 {
        let mut count = 0;
        for i in 0..self.death_row_depth as usize {
            count += (f == self.death_row[i]) as i32;
        }
        count
    }
}
