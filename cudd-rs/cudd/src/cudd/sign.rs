//! Computation of signatures (port of `cuddSign.c`).
//!
//! The C memo table maps nodes to heap arrays that are shared with the
//! callers and freed according to reference counts; here the table owns the
//! vectors and callers receive copies (same values, same caching rule).

use std::collections::HashMap;
use std::io::Write;

use super::cudd_h::*;
use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_CofMinterm`: computes the fraction of minterms in the
    /// on-set of all the positive cofactors of a BDD or ADD.
    ///
    /// The result is an array of doubles with as many entries as there are
    /// variables in the manager plus one. The last position of the array
    /// contains the fraction of the minterms in the ON-set of the function
    /// represented by the BDD or ADD. The other positions of the array hold
    /// the variable signatures. Returns `None` on failure.
    ///
    /// For a constant `node` and more than one variable, C reads past the
    /// end of a one-element array (undefined behaviour); the port uses that
    /// element (the fraction of the constant) for every entry.
    #[doc(alias = "Cudd_CofMinterm")]
    pub fn cof_minterm(&mut self, node: DdNode) -> Option<Vec<f64>> {
        let mut table: HashMap<DdNode, Vec<f64>> = HashMap::new();
        let size = self.size;
        let values = self.dd_cof_minterm_aux(node, &mut table);
        let mut result: Option<Vec<f64>> = None;
        if let Some(values) = values {
            let mut r = vec![0.0f64; size as usize + 1];
            let first_level = if self.is_constant_int(node) {
                1
            } else {
                self.cudd_i(self.node(node).index)
            };
            let node_level = self.cudd_i(self.node(node).index);
            let at = |k: i32| -> f64 { values.get(k as usize).copied().unwrap_or(values[0]) };
            for i in 0..size {
                if i >= node_level {
                    r[self.invperm[i as usize] as usize] = at(i - first_level);
                } else {
                    r[self.invperm[i as usize] as usize] = at(size - first_level);
                }
            }
            r[size as usize] = at(size - first_level);
            result = Some(r);
        }

        if result.is_none() {
            let _ = writeln!(self.out, "out-of-memory, couldn't measure DD cofactors.");
            self.error_code = CuddErrorType::MemoryOut;
        }
        result
    }

    /// Port of `ddCofMintermAux`: recursive step for `Cudd_CofMinterm`.
    ///
    /// Traverses the DD node and computes the fraction of minterms in the
    /// on-set of all positive cofactors simultaneously. It allocates an
    /// array with two more entries than there are variables below the one
    /// labeling the node. One extra entry (the first in the array) is for
    /// the variable labeling the node. The other entry (the last one in the
    /// array) holds the fraction of minterms of the function rooted at node.
    /// Each other entry holds the value for one cofactor. The array is put
    /// in a table (when the node has more than one reference), to avoid
    /// repeated computation.
    #[doc(alias = "ddCofMintermAux")]
    fn dd_cof_minterm_aux(&mut self, node: DdNode, table: &mut HashMap<DdNode, Vec<f64>>) -> Option<Vec<f64>> {
        let size = self.size;

        if let Some(values) = table.get(&node) {
            return Some(values.clone());
        }

        let n = node.regular();
        let local_size = if self.is_constant_int(n) { 1 } else { size - self.cudd_i(self.node(n).index) + 1 };
        let mut values = vec![0.0f64; local_size as usize];

        if self.is_constant_int(n) {
            if node == self.dd_zero() || node == self.dd_one().not() {
                values[0] = 0.0;
            } else {
                values[0] = 1.0;
            }
        } else {
            let nv = self.cudd_t(n).not_cond(n != node);
            let nnv = self.cudd_e(n).not_cond(n != node);

            let values_t = self.dd_cof_minterm_aux(nv, table)?;
            let values_e = self.dd_cof_minterm_aux(nnv, table)?;

            let local_size_t =
                if self.is_constant_int(nv) { 1 } else { size - self.cudd_i(self.node(nv).index) + 1 };
            let local_size_e =
                if self.is_constant_int(nnv) { 1 } else { size - self.cudd_i(self.node(nnv).index) + 1 };
            values[0] = values_t[local_size_t as usize - 1];
            let ln = self.cudd_i(self.node(n).index);
            let lt = self.cudd_i(self.node(nv).index);
            let le = self.cudd_i(self.node(nnv).index);
            for i in 1..local_size {
                let v_t = if i >= lt - ln { values_t[(i - lt + ln) as usize] } else { values_t[local_size_t as usize - 1] };
                let v_e = if i >= le - ln { values_e[(i - le + ln) as usize] } else { values_e[local_size_e as usize - 1] };
                values[i as usize] = (v_t + v_e) / 2.0;
            }
        }

        if self.node(n).ref_ > 1 {
            table.insert(node, values.clone());
        }

        Some(values)
    }
}
