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
    ///
    /// # Examples
    ///
    /// ```
    /// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    /// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    /// let x = dd.bdd_ith_var(0).unwrap(); // projection functions need no ref_
    /// let y = dd.bdd_ith_var(1).unwrap();
    /// let f = dd.bdd_xor(x, y).unwrap();
    /// dd.ref_(f);
    /// // inputs[i] is the value of the variable with index i.
    /// assert_eq!(dd.eval(f, &[1, 0]), dd.read_one());
    /// assert_eq!(dd.eval(f, &[1, 1]), dd.read_logic_zero());
    /// dd.recursive_deref(f);
    /// # assert_eq!(dd.check_zero_ref(), 0);
    /// ```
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
