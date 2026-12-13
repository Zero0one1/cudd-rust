//! Miscellaneous utility functions for ZDDs (port of `cuddZddMisc.c`).
//!
//! `Cudd_zddSymmProfile` lives in cuddZddSymm.c (ZDD reordering, G4b).

use std::collections::HashSet;
use std::io::Write;

use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_zddDagSize`: counts the number of nodes in a ZDD.
    ///
    /// This function duplicates `Cudd_DagSize` and is only retained for
    /// compatibility. (C takes no manager; the port needs it to read the
    /// node arena.)
    #[doc(alias = "Cudd_zddDagSize")]
    pub fn zdd_dag_size(&self, p_node: DdNode) -> i32 {
        let mut table: HashSet<DdNode> = HashSet::new();
        self.cudd_zdd_dag_int(p_node, &mut table)
    }

    /// Port of `Cudd_zddCountMinterm`: counts the number of minterms of a ZDD.
    ///
    /// Counts the number of minterms of the ZDD rooted at `node`. This
    /// procedure takes a parameter `path` that specifies how many variables
    /// are in the support of the function. If the procedure runs out of
    /// memory, it returns `CUDD_OUT_OF_MEM`.
    #[doc(alias = "Cudd_zddCountMinterm")]
    pub fn zdd_count_minterm(&mut self, node: DdNode, path: i32) -> f64 {
        let dc_var = self.size_z as f64 - path as f64;
        self.zdd_count_double(node) / 2.0f64.powf(dc_var)
    }

    /// Port of `Cudd_zddPrintSubtable`: prints the ZDD table for debugging
    /// purposes.
    ///
    /// As in C, the subtable headers and the final newline go to the standard
    /// output (`printf`/`putchar`) and the node lines to the manager's `out`.
    /// Node IDs are arena indices (C prints the address divided by
    /// `sizeof(DdNode)`).
    #[doc(alias = "Cudd_zddPrintSubtable")]
    pub fn zdd_print_subtable(&mut self) {
        let base = self.one;

        for i in (0..self.size_z as usize).rev() {
            let _ = self.out.flush();
            print!("subtable[{}]:\n", i);
            let slots = self.subtable_z[i].slots as usize;
            for j in (0..slots).rev() {
                let mut z1 = self.subtable_z[i].nodelist[j];
                while !z1.is_null() {
                    let nd = *self.node(z1);
                    let _ = write!(self.out, "ID = 0x{:x}\tindex = {}\tr = {}\t", z1.idx(), nd.index, nd.ref_);
                    let z1_next = nd.t;
                    if self.is_constant_int(z1_next) {
                        let _ = write!(self.out, "T = {}\t\t", (z1_next == base) as i32);
                    } else {
                        let _ = write!(self.out, "T = 0x{:x}\t", z1_next.idx());
                    }
                    let z1_next = nd.e;
                    if self.is_constant_int(z1_next) {
                        let _ = write!(self.out, "E = {}\n", (z1_next == base) as i32);
                    } else {
                        let _ = write!(self.out, "E = 0x{:x}\n", z1_next.idx());
                    }

                    z1 = nd.next;
                }
            }
        }
        let _ = self.out.flush();
        print!("\n");
    }

    /// Port of `cuddZddDagInt`: performs the recursive step of
    /// `Cudd_zddDagSize`. The visited set is the C `st_table`.
    #[doc(alias = "cuddZddDagInt")]
    fn cudd_zdd_dag_int(&self, n: DdNode, tab: &mut HashSet<DdNode>) -> i32 {
        if n.is_null() {
            return 0;
        }
        if tab.contains(&n) {
            return 0;
        }
        if self.is_constant_int(n) {
            return 0;
        }
        tab.insert(n);
        1 + self.cudd_zdd_dag_int(self.cudd_t(n), tab) + self.cudd_zdd_dag_int(self.cudd_e(n), tab)
    }
}
