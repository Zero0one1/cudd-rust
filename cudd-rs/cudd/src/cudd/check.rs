//! Functions to check consistency of data structures (port of `cuddCheck.c`).
//!
//! Node "addresses" in messages are the pseudo pointers of
//! [`DdNode::ptr`](super::cudd_int::DdNode) (arena index times 16), not real
//! addresses. `Cudd_DebugCheck` keeps the internal edge counts in a vector
//! indexed by arena slot instead of an `st_table`; consequently the
//! "ref count error" messages (if any) come out in arena order rather than in
//! `st` hash order.

use std::io::Write;

use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_DebugCheck`: checks for inconsistencies in the DD heap.
    ///
    /// Returns 0 if no inconsistencies are found; [`CUDD_OUT_OF_MEM`] if
    /// there is not enough memory; 1 otherwise. Messages go to `err`.
    ///
    /// [`CUDD_OUT_OF_MEM`]: super::cudd_h::CUDD_OUT_OF_MEM
    #[doc(alias = "Cudd_DebugCheck")]
    pub fn debug_check(&mut self) -> i32 {
        #[cfg(any(test, feature = "fault-injection"))]
        self.fault_spec_point();
        let mut flag = 0;
        /* stores internal ref count for each node (0 = not in table) */
        let mut edge_table: Vec<i32> = vec![0; self.nodes.len()];
        let sentinel = DdNode::NULL;

        /* Check the BDD/ADD subtables. */
        for i in 0..self.size as u32 {
            let index = self.invperm[i as usize];
            if i as i32 != self.perm[index as usize] {
                let _ = writeln!(
                    self.err,
                    "Permutation corrupted: invperm[{}] = {}\t perm[{}] = {}",
                    i, index, index, { self.perm[index as usize] }
                );
            }
            let slots = self.subtables[i as usize].slots;
            let shift = self.subtables[i as usize].shift;

            let mut total_node: u32 = 0;
            let mut dead_node: u32 = 0;
            for j in 0..slots as usize {
                /* for each subtable slot */
                let mut f = self.subtables[i as usize].nodelist[j];
                while f != sentinel {
                    total_node += 1;
                    let ft = self.cudd_t(f);
                    let fe = self.cudd_e(f);
                    let fref = self.node(f).ref_;
                    if !ft.is_null() && !fe.is_null() && fref != 0 {
                        if self.node(f).index as i32 != index {
                            let _ = writeln!(self.err, "Error: node has illegal index");
                            self.cudd_print_node_err(f);
                            flag = 1;
                        }
                        if self.cudd_i(self.index_of(ft)) as u32 <= i
                            || self.cudd_i(self.index_of(fe.regular())) as u32 <= i
                        {
                            let _ = writeln!(self.err, "Error: node has illegal children");
                            self.cudd_print_node_err(f);
                            flag = 1;
                        }
                        if ft.regular() != ft {
                            let _ = writeln!(self.err, "Error: node has illegal form");
                            self.cudd_print_node_err(f);
                            flag = 1;
                        }
                        if ft == fe {
                            let _ = writeln!(self.err, "Error: node has identical children");
                            self.cudd_print_node_err(f);
                            flag = 1;
                        }
                        if self.node(ft).ref_ == 0 || self.node(fe.regular()).ref_ == 0 {
                            let _ = writeln!(self.err, "Error: live node has dead children");
                            self.cudd_print_node_err(f);
                            flag = 1;
                        }
                        if dd_hash(uptr(ft.ptr()), uptr(fe.ptr()), shift) != j as u32 {
                            let _ = writeln!(self.err, "Error: misplaced node");
                            self.cudd_print_node_err(f);
                            flag = 1;
                        }
                        /* Increment the internal reference count for the
                        ** then child of the current node.
                        */
                        edge_table[ft.idx()] += 1;
                        /* Increment the internal reference count for the
                        ** else child of the current node.
                        */
                        edge_table[fe.idx()] += 1;
                    } else if !ft.is_null() && !fe.is_null() && fref == 0 {
                        dead_node += 1;
                    } else {
                        let _ = writeln!(self.err, "Error: node has illegal Then or Else pointers");
                        self.cudd_print_node_err(f);
                        flag = 1;
                    }

                    f = self.node(f).next;
                } /* for each element of the collision list */
            } /* for each subtable slot */

            if total_node != self.subtables[i as usize].keys {
                let _ = writeln!(self.err, "Error: wrong number of total nodes");
                flag = 1;
            }
            if dead_node != self.subtables[i as usize].dead {
                let _ = writeln!(self.err, "Error: wrong number of dead nodes");
                flag = 1;
            }
        } /* for each BDD/ADD subtable */

        /* Check the ZDD subtables. */
        for i in 0..self.size_z as u32 {
            let index = self.invperm_z[i as usize];
            if i as i32 != self.perm_z[index as usize] {
                let _ = writeln!(
                    self.err,
                    "Permutation corrupted: invpermZ[{}] = {}\t permZ[{}] = {} in ZDD",
                    i, index, index, { self.perm_z[index as usize] }
                );
            }
            let slots = self.subtable_z[i as usize].slots;

            let mut total_node: u32 = 0;
            let mut dead_node: u32 = 0;
            for j in 0..slots as usize {
                /* for each subtable slot */
                let mut f = self.subtable_z[i as usize].nodelist[j];
                while !f.is_null() {
                    total_node += 1;
                    let ft = self.cudd_t(f);
                    let fe = self.cudd_e(f);
                    let fref = self.node(f).ref_;
                    if !ft.is_null() && !fe.is_null() && fref != 0 {
                        if self.node(f).index as i32 != index {
                            let _ = writeln!(self.err, "Error: ZDD node has illegal index");
                            self.cudd_print_node_err(f);
                            flag = 1;
                        }
                        if ft.is_complement() || fe.is_complement() {
                            let _ = writeln!(self.err, "Error: ZDD node has complemented children");
                            self.cudd_print_node_err(f);
                            flag = 1;
                        }
                        if self.cudd_iz(self.index_of(ft)) as u32 <= i
                            || self.cudd_iz(self.index_of(fe)) as u32 <= i
                        {
                            let _ = writeln!(self.err, "Error: ZDD node has illegal children");
                            self.cudd_print_node_err(f);
                            self.cudd_print_node_err(ft);
                            self.cudd_print_node_err(fe);
                            flag = 1;
                        }
                        if ft == self.dd_zero() {
                            let _ = writeln!(self.err, "Error: ZDD node has zero then child");
                            self.cudd_print_node_err(f);
                            flag = 1;
                        }
                        if self.node(ft).ref_ == 0 || self.node(fe).ref_ == 0 {
                            let _ = writeln!(self.err, "Error: ZDD live node has dead children");
                            self.cudd_print_node_err(f);
                            flag = 1;
                        }
                        edge_table[ft.idx()] += 1;
                        edge_table[fe.idx()] += 1;
                    } else if !ft.is_null() && !fe.is_null() && fref == 0 {
                        dead_node += 1;
                    } else {
                        let _ = writeln!(self.err, "Error: ZDD node has illegal Then or Else pointers");
                        self.cudd_print_node_err(f);
                        flag = 1;
                    }

                    f = self.node(f).next;
                } /* for each element of the collision list */
            } /* for each subtable slot */

            if total_node != self.subtable_z[i as usize].keys {
                let _ = writeln!(self.err, "Error: wrong number of total nodes in ZDD");
                flag = 1;
            }
            if dead_node != self.subtable_z[i as usize].dead {
                let _ = writeln!(self.err, "Error: wrong number of dead nodes in ZDD");
                flag = 1;
            }
        } /* for each ZDD subtable */

        /* Check the constant table. */
        let slots = self.constants.slots;
        let mut total_node: u32 = 0;
        let mut dead_node: u32 = 0;
        for j in 0..slots as usize {
            let mut f = self.constants.nodelist[j];
            while !f.is_null() {
                total_node += 1;
                let nd = *self.node(f);
                if nd.ref_ != 0 {
                    if nd.index != CUDD_CONST_INDEX {
                        let _ = writeln!(self.err, "Error: node has illegal index");
                        let _ = writeln!(
                            self.err,
                            "       node 0x{:x}, id = {}, ref = {}, value = {}",
                            f.ptr(),
                            nd.index,
                            nd.ref_,
                            super::port_util::fmt_g(nd.value())
                        );
                        flag = 1;
                    }
                } else {
                    dead_node += 1;
                }
                f = nd.next;
            }
        }
        if total_node != self.constants.keys {
            let _ = writeln!(self.err, "Error: wrong number of total nodes in constants");
            flag = 1;
        }
        if dead_node != self.constants.dead {
            let _ = writeln!(self.err, "Error: wrong number of dead nodes in constants");
            flag = 1;
        }
        for (k, &count) in edge_table.iter().enumerate() {
            if count == 0 {
                continue;
            }
            let f = DdNode::from_idx(k);
            let nd = *self.node(f);
            if count > nd.ref_ as i32 && nd.ref_ != DD_MAXREF {
                let _ = writeln!(
                    self.err,
                    "ref count error at node 0x{:x}, count = {}, id = {}, ref = {}, then = 0x{:x}, else = 0x{:x}",
                    f.ptr(),
                    count,
                    nd.index,
                    nd.ref_,
                    nd.t.ptr(),
                    nd.e.ptr()
                );
                self.debug_find_parent(f);
                flag = 1;
            }
        }

        flag
    }

    /// Port of `Cudd_CheckKeys`: checks for several conditions that should
    /// not occur (wrong key or dead counts, wrong table sizes, ...).
    ///
    /// Returns the number of subtables for which the number of keys is wrong.
    /// Prints the average length of the non-empty lists on `out`.
    #[doc(alias = "Cudd_CheckKeys")]
    pub fn check_keys(&mut self) -> i32 {
        let sentinel = DdNode::NULL;
        let mut count = 0;
        let mut total_keys: i32 = 0;
        let mut total_slots: i32 = 0;
        let mut total_dead: i32 = 0;
        let mut non_empty: i32 = 0;

        let size = self.size;

        for i in 0..size as usize {
            let subtable = &self.subtables[i];
            let mut keys = subtable.keys as i32;
            let mut dead = subtable.dead as i32;
            total_keys += keys;
            let slots = subtable.slots;
            let shift = subtable.shift;
            let log_slots = (SIZEOF_INT * 8) as i32 - shift;
            if log_slots < 32 && ((slots >> log_slots) << log_slots) != slots {
                let _ = writeln!(self.err, "Unique table {} is not the right power of 2", i);
                let _ = writeln!(self.err, "    slots = {} shift = {}", slots, shift);
            }
            total_slots += slots as i32;
            total_dead += dead;
            for j in 0..slots as usize {
                let mut node = self.subtables[i].nodelist[j];
                if node != sentinel {
                    non_empty += 1;
                }
                while node != sentinel {
                    keys -= 1;
                    if self.node(node).ref_ == 0 {
                        dead -= 1;
                    }
                    node = self.node(node).next;
                }
            }
            if keys != 0 {
                let _ = writeln!(
                    self.err,
                    "Wrong number of keys found in unique table {} (difference={})",
                    i, keys
                );
                count += 1;
            }
            if dead != 0 {
                let _ = writeln!(
                    self.err,
                    "Wrong number of dead found in unique table no. {} (difference={})",
                    i, dead
                );
            }
        } /* for each BDD/ADD subtable */

        /* Check the ZDD subtables. */
        let size = self.size_z;

        for i in 0..size as usize {
            let subtable = &self.subtable_z[i];
            let mut keys = subtable.keys as i32;
            let mut dead = subtable.dead as i32;
            total_keys += keys;
            total_slots += subtable.slots as i32;
            total_dead += dead;
            for j in 0..subtable.slots as usize {
                let mut node = self.subtable_z[i].nodelist[j];
                if !node.is_null() {
                    non_empty += 1;
                }
                while !node.is_null() {
                    keys -= 1;
                    if self.node(node).ref_ == 0 {
                        dead -= 1;
                    }
                    node = self.node(node).next;
                }
            }
            if keys != 0 {
                let _ = writeln!(
                    self.err,
                    "Wrong number of keys found in ZDD unique table no. {} (difference={})",
                    i, keys
                );
                count += 1;
            }
            if dead != 0 {
                let _ = writeln!(
                    self.err,
                    "Wrong number of dead found in ZDD unique table no. {} (difference={})",
                    i, dead
                );
            }
        } /* for each ZDD subtable */

        /* Check the constant table. */
        let subtable = &self.constants;
        let mut keys = subtable.keys as i32;
        let mut dead = subtable.dead as i32;
        total_keys += keys;
        total_slots += subtable.slots as i32;
        total_dead += dead;
        for j in 0..subtable.slots as usize {
            let mut node = self.constants.nodelist[j];
            if !node.is_null() {
                non_empty += 1;
            }
            while !node.is_null() {
                keys -= 1;
                if self.node(node).ref_ == 0 {
                    dead -= 1;
                }
                node = self.node(node).next;
            }
        }
        if keys != 0 {
            let _ = writeln!(
                self.err,
                "Wrong number of keys found in the constant table (difference={})",
                keys
            );
            count += 1;
        }
        if dead != 0 {
            let _ = writeln!(
                self.err,
                "Wrong number of dead found in the constant table (difference={})",
                dead
            );
        }
        if total_keys as u32 != self.keys.wrapping_add(self.keys_z) {
            let _ = writeln!(
                self.err,
                "Wrong number of total keys found (difference={})",
                (total_keys as u32).wrapping_sub(self.keys) as i32
            );
        }
        if total_slots as u32 != self.slots {
            let _ = writeln!(
                self.err,
                "Wrong number of total slots found (difference={})",
                (total_slots as u32).wrapping_sub(self.slots) as i32
            );
        }
        if self.min_dead != (self.gc_frac * self.slots as f64) as u32 {
            let _ = writeln!(
                self.err,
                "Wrong number of minimum dead found ({} vs. {})",
                self.min_dead,
                (self.gc_frac * self.slots as f64) as u32
            );
        }
        if total_dead as u32 != self.dead.wrapping_add(self.dead_z) {
            let _ = writeln!(
                self.err,
                "Wrong number of total dead found (difference={})",
                (total_dead as u32).wrapping_sub(self.dead) as i32
            );
        }
        let avg = self.keys as f64 / non_empty as f64;
        let _ = writeln!(
            self.out,
            "Average length of non-empty lists = {}",
            super::port_util::fmt_g(avg)
        );

        count
    }

    /// Port of `cuddHeapProfile`: prints information about the heap.
    ///
    /// Prints to `out` the number of live nodes for each subtable. Returns 1
    /// if successful; 0 otherwise. The header names the manager by a fixed
    /// pseudo address of 0 (there is no stable address in Rust).
    #[doc(alias = "cuddHeapProfile")]
    ///
    /// Public because C applications include cuddInt.h for it (testcudd.c).
    pub fn cudd_heap_profile(&mut self) -> i32 {
        let ntables = self.size;
        let mut largest: i32 = -1; /* index of the table with most live nodes */
        let mut maxnodes: i32 = -1; /* maximum number of live nodes in a table */
        let mut nonempty = 0; /* number of tables with live nodes */

        /* Print header. */
        if writeln!(self.out, "*** DD heap profile for 0x{:x} ***", 0).is_err() {
            return 0;
        }

        /* Print number of live nodes for each nonempty table. */
        for i in 0..ntables as usize {
            let nodes = self.subtables[i].keys.wrapping_sub(self.subtables[i].dead) as i32;
            if nodes != 0 {
                nonempty += 1;
                if writeln!(self.out, "{:5}: {:5} nodes", i, nodes).is_err() {
                    return 0;
                }
                if nodes > maxnodes {
                    maxnodes = nodes;
                    largest = i as i32;
                }
            }
        }

        let nodes = self.constants.keys.wrapping_sub(self.constants.dead) as i32;
        if nodes != 0 {
            nonempty += 1;
            if writeln!(self.out, "const: {:5} nodes", nodes).is_err() {
                return 0;
            }
            if nodes > maxnodes {
                maxnodes = nodes;
                largest = CUDD_CONST_INDEX as i32;
            }
        }

        /* Print summary. */
        if write!(
            self.out,
            "Summary: {} tables, {} non-empty, largest: {} ",
            ntables + 1,
            nonempty,
            largest
        )
        .is_err()
        {
            return 0;
        }
        if writeln!(self.out, "(with {} nodes)", maxnodes).is_err() {
            return 0;
        }

        1
    }

    /// Port of `cuddPrintNode`: prints out information on a node.
    #[doc(alias = "cuddPrintNode")]
    pub(crate) fn cudd_print_node(&self, f: DdNode, fp: &mut dyn Write) {
        let f = f.regular();
        let nd = self.node(f);
        let _ = writeln!(
            fp,
            "       node 0x{:x}, id = {}, ref = {}, then = 0x{:x}, else = 0x{:x}",
            f.ptr(),
            nd.index,
            nd.ref_,
            nd.t.ptr(),
            nd.e.ptr()
        );
    }

    /// `cuddPrintNode(f, table->err)`.
    fn cudd_print_node_err(&mut self, f: DdNode) {
        let mut err = std::mem::replace(&mut self.err, Box::new(std::io::sink()));
        self.cudd_print_node(f, &mut *err);
        self.err = err;
    }

    /// Port of `cuddPrintVarGroups`: prints the variable groups as a
    /// parenthesized list (on the process stdout, like C's `printf`).
    /// `zdd`: 0 for BDD, 1 for ZDD levels. With `silent != 0` only the syntax
    /// of the group tree is checked (C `assert`s, kept as `assert!`).
    #[doc(alias = "cuddPrintVarGroups")]
    pub(crate) fn cudd_print_var_groups(&self, root: crate::mtr::MtrNode, zdd: i32, silent: i32) {
        let mut out = std::io::stdout();
        self.cudd_print_var_groups_to(&mut out, root, zdd, silent);
    }

    /// [`Self::cudd_print_var_groups`] writing to `out` (for tests).
    pub(crate) fn cudd_print_var_groups_to(
        &self,
        out: &mut dyn Write,
        root: crate::mtr::MtrNode,
        zdd: i32,
        silent: i32,
    ) {
        use crate::mtr::{MTR_DEFAULT, MTR_FIXED, MTR_NEWNODE, MTR_SOFT, MTR_TERMINAL};
        let arena = &self.mtr;
        let r = &arena[root];
        assert!(r.younger.is_none_or(|y| arena[y].elder == Some(root)));
        assert!(r.elder.is_none_or(|e| arena[e].younger == Some(root)));
        let level = if zdd != 0 { self.perm_z[r.index as usize] } else { self.perm[r.index as usize] };
        if silent == 0 {
            let _ = write!(out, "({}", level);
        }
        if r.test(MTR_TERMINAL) || r.child.is_none() {
            if silent == 0 {
                let _ = write!(out, ",");
            }
        } else {
            let mut node = r.child;
            while let Some(n) = node {
                let nd = &arena[n];
                assert!(nd.low >= r.low && (nd.low + nd.size) as i32 <= (r.low + r.size) as i32);
                assert!(nd.parent == Some(root));
                self.cudd_print_var_groups_to(out, n, zdd, silent);
                node = arena[n].younger;
            }
        }
        if silent == 0 {
            let _ = write!(out, "{}", (level as i64 + r.size as i64 - 1) as i32);
            if r.flags != MTR_DEFAULT {
                let _ = write!(out, "|");
                if r.test(MTR_FIXED) {
                    let _ = write!(out, "F");
                }
                if r.test(MTR_NEWNODE) {
                    let _ = write!(out, "N");
                }
                if r.test(MTR_SOFT) {
                    let _ = write!(out, "S");
                }
            }
            let _ = write!(out, ")");
            if r.parent.is_none() {
                let _ = writeln!(out);
            }
        }
        assert!(r.flags & !(MTR_TERMINAL | MTR_SOFT | MTR_FIXED | MTR_NEWNODE) == 0);
    }

    /// Port of `debugFindParent`: searches the subtables above node for its
    /// parents.
    #[doc(alias = "debugFindParent")]
    fn debug_find_parent(&mut self, node: DdNode) {
        let top = self.cudd_i(self.index_of(node));
        for i in 0..std::cmp::min(top, self.size) as usize {
            let slots = self.subtables[i].slots;
            for j in 0..slots as usize {
                let mut f = self.subtables[i].nodelist[j];
                while !f.is_null() {
                    let nd = *self.node(f);
                    if nd.t == node || nd.e.regular() == node {
                        let _ = writeln!(
                            self.out,
                            "parent is at 0x{:x}, id = {}, ref = {}, then = 0x{:x}, else = 0x{:x}",
                            f.ptr(),
                            nd.index,
                            nd.ref_,
                            nd.t.ptr(),
                            nd.e.ptr()
                        );
                    }
                    f = nd.next;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::cudd::cudd_h::{CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    use crate::cudd::cudd_int::DdManager;
    use crate::mtr::MTR_FIXED;
    use crate::st::StTable;

    #[test]
    fn var_groups_tree_patch_and_collect_nodes() {
        let mut dd = DdManager::init(4, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
        let t = dd.mtr_mut().init_group_tree(0, 4);
        dd.set_tree(Some(t));
        let g = dd.mtr_mut().make_group(t, 1, 2, MTR_FIXED).unwrap();
        let mut out = Vec::new();
        dd.cudd_print_var_groups_to(&mut out, t, 0, 0);
        // `Mtr_MakeGroup` leaves `index` 0, so the group prints level perm[0].
        assert_eq!(String::from_utf8(out).unwrap(), "(0(0,1|F)3)\n");

        // Inserting a variable at level 0 grows the tree and patches `low`.
        dd.mtr_mut()[g].index = 1;
        let _ = dd.bdd_new_var_at_level(0).unwrap();
        assert_eq!(dd.mtr()[t].size, 5);
        assert_eq!(dd.mtr()[t].index, 4);
        assert_eq!(dd.mtr()[t].low, 0);
        assert_eq!(dd.mtr()[g].low, 2);
        let _ = dd.bdd_new_var().unwrap();
        assert_eq!(dd.mtr()[t].size, 6);
        dd.free_tree();
        assert!(dd.read_tree().is_none());

        let x0 = dd.bdd_ith_var(0).unwrap();
        let x1 = dd.bdd_ith_var(1).unwrap();
        let f = dd.bdd_and(x0, x1.not()).unwrap();
        dd.ref_(f);
        let mut visited: StTable<_, ()> = StTable::new_ptr();
        assert_eq!(dd.cudd_collect_nodes(f.regular(), &mut visited), 1);
        assert_eq!(visited.count(), 3);
        dd.recursive_deref(f);
    }
}
