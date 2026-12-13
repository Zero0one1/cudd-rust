//! Satisfiability-related functions (partial port of `cuddSat.c`).
//!
//! Ported: `Cudd_Eval`. TODO(later package): the rest of `cuddSat.c`.

use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_Eval`: finds the value of a DD for a given variable
    /// assignment.
    ///
    /// The variable assignment is passed in an array of int's, that should
    /// specify a zero or a one for each variable in the support of the
    /// function. Returns a pointer to a constant node. No new nodes are
    /// produced.
    #[doc(alias = "Cudd_Eval")]
    pub fn eval(&self, f: DdNode, inputs: &[i32]) -> DdNode {
        let mut comple = f.is_complement();
        let mut ptr = f.regular();

        while !self.is_constant_int(ptr) {
            let nd = self.node(ptr);
            if inputs[nd.index as usize] == 1 {
                ptr = nd.t;
            } else {
                comple ^= nd.e.is_complement();
                ptr = nd.e.regular();
            }
        }
        ptr.not_cond(comple)
    }
}
