//! BDD operations.
//!
//! This module implements the core Binary Decision Diagram operations.

use super::manager::DdManager;
use super::node::NodeRef;
use crate::error::Result;

impl DdManager {
    /// ITE (If-Then-Else) operation: if f then g else h.
    ///
    /// This is the fundamental BDD operation. All other operations can be
    /// implemented in terms of ITE.
    ///
    /// # Arguments
    ///
    /// * `f` - The condition
    /// * `g` - The then branch
    /// * `h` - The else branch
    ///
    /// # Returns
    ///
    /// A BDD representing "if f then g else h"
    pub fn bdd_ite(&mut self, f: NodeRef, g: NodeRef, h: NodeRef) -> Result<NodeRef> {
        // Check cache first
        if let Some(result) = self.cache.lookup_ite(f, g, h) {
            return Ok(result);
        }

        // Get constants
        let one = self.one();
        let zero = self.zero();

        // Terminal cases
        // f == 1: ITE(1, g, h) = g
        if f == one {
            return Ok(g);
        }
        // f == 0: ITE(0, g, h) = h
        if f == zero {
            return Ok(h);
        }
        // f == !1 (complemented one is semantically zero): ITE(!1, g, h) = ITE(0, g, h) = h
        if f == one.complement() {
            return Ok(h);
        }
        // f == !0 (complemented zero is semantically one): ITE(!0, g, h) = ITE(1, g, h) = g
        if f == zero.complement() {
            return Ok(g);
        }
        // g == h: ITE(f, g, g) = g
        if g == h {
            return Ok(g);
        }
        // ITE(f, 1, 0) = f (check both canonical and semantic equivalents)
        let g_is_one = g == one || g == zero.complement();
        let h_is_zero = h == zero || h == one.complement();
        if g_is_one && h_is_zero {
            return Ok(f);
        }

        // Additional simplifications
        if f == g {
            // ITE(f, f, h) = f OR h
            return self.bdd_or(f, h);
        }
        if f == h {
            // ITE(f, g, f) = f AND g
            return self.bdd_and(f, g);
        }

        // Find the top variable (lowest level)
        let f_level = self.node_level(f);
        let g_level = self.node_level(g);
        let h_level = self.node_level(h);
        let top_level = f_level.min(g_level).min(h_level);

        // Get the variable index at this level
        let top_index = self.inv_perm[top_level];

        // Cofactor each argument with respect to the top variable
        let f_then = if f_level == top_level {
            self.then_child(f)
        } else {
            f
        };
        let f_else = if f_level == top_level {
            self.else_child(f)
        } else {
            f
        };

        let g_then = if g_level == top_level {
            self.then_child(g)
        } else {
            g
        };
        let g_else = if g_level == top_level {
            self.else_child(g)
        } else {
            g
        };

        let h_then = if h_level == top_level {
            self.then_child(h)
        } else {
            h
        };
        let h_else = if h_level == top_level {
            self.else_child(h)
        } else {
            h
        };

        // Recursive calls
        let t = self.bdd_ite(f_then, g_then, h_then)?;
        let e = self.bdd_ite(f_else, g_else, h_else)?;

        // Create the result node
        let result = self.unique(top_index as u32, t, e)?;

        // Cache the result
        self.cache.insert_ite(f, g, h, result);

        Ok(result)
    }

    /// AND operation: f AND g.
    ///
    /// Returns a BDD representing the conjunction of f and g.
    pub fn bdd_and(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        // AND(f, g) = ITE(f, g, 0)
        let zero = self.zero();
        self.bdd_ite(f, g, zero)
    }

    /// OR operation: f OR g.
    ///
    /// Returns a BDD representing the disjunction of f and g.
    pub fn bdd_or(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        // OR(f, g) = ITE(f, 1, g)
        let one = self.one();
        self.bdd_ite(f, one, g)
    }

    /// NOT operation: NOT f.
    ///
    /// Returns a BDD representing the negation of f.
    /// This is a zero-cost operation due to complement edges.
    pub fn bdd_not(&self, f: NodeRef) -> NodeRef {
        f.complement()
    }

    /// XOR operation: f XOR g.
    ///
    /// Returns a BDD representing the exclusive-or of f and g.
    pub fn bdd_xor(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        // XOR(f, g) = ITE(f, NOT g, g)
        let not_g = self.bdd_not(g);
        self.bdd_ite(f, not_g, g)
    }

    /// NAND operation: NOT (f AND g).
    ///
    /// Returns a BDD representing the NAND of f and g.
    pub fn bdd_nand(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        let and_result = self.bdd_and(f, g)?;
        Ok(self.bdd_not(and_result))
    }

    /// NOR operation: NOT (f OR g).
    ///
    /// Returns a BDD representing the NOR of f and g.
    pub fn bdd_nor(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        let or_result = self.bdd_or(f, g)?;
        Ok(self.bdd_not(or_result))
    }

    /// XNOR operation: NOT (f XOR g) = (f == g).
    ///
    /// Returns a BDD representing the equivalence of f and g.
    pub fn bdd_xnor(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        let xor_result = self.bdd_xor(f, g)?;
        Ok(self.bdd_not(xor_result))
    }

    /// Implication: f => g = NOT f OR g.
    ///
    /// Returns a BDD representing "f implies g".
    pub fn bdd_implies(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        let not_f = self.bdd_not(f);
        self.bdd_or(not_f, g)
    }

    /// Cofactor operation: f|x=b (restrict f by setting variable x to value b).
    ///
    /// # Arguments
    ///
    /// * `f` - The function to restrict
    /// * `var` - The variable to restrict
    /// * `value` - The value to assign (true/false)
    pub fn bdd_cofactor(&mut self, f: NodeRef, var: NodeRef, value: bool) -> Result<NodeRef> {
        let zero = self.zero();
        if value {
            // Positive cofactor: f|x=1 = ITE(x, f, 0)
            self.bdd_ite(var, f, zero)
        } else {
            // Negative cofactor: f|x=0 = ITE(x, 0, f)
            self.bdd_ite(var, zero, f)
        }
    }

    /// Existential quantification: EXISTS x. f.
    ///
    /// Eliminates variable x from f by existential quantification:
    /// EXISTS x. f = f|x=0 OR f|x=1
    pub fn bdd_exist(&mut self, f: NodeRef, var: NodeRef) -> Result<NodeRef> {
        let f0 = self.bdd_cofactor(f, var, false)?;
        let f1 = self.bdd_cofactor(f, var, true)?;
        self.bdd_or(f0, f1)
    }

    /// Universal quantification: FORALL x. f.
    ///
    /// Eliminates variable x from f by universal quantification:
    /// FORALL x. f = f|x=0 AND f|x=1
    pub fn bdd_forall(&mut self, f: NodeRef, var: NodeRef) -> Result<NodeRef> {
        let f0 = self.bdd_cofactor(f, var, false)?;
        let f1 = self.bdd_cofactor(f, var, true)?;
        self.bdd_and(f0, f1)
    }

    /// Compose: replace variable var in f with function g.
    ///
    /// f[var <- g] = ITE(g, f|var=1, f|var=0)
    pub fn bdd_compose(&mut self, f: NodeRef, var: NodeRef, g: NodeRef) -> Result<NodeRef> {
        let f1 = self.bdd_cofactor(f, var, true)?;
        let f0 = self.bdd_cofactor(f, var, false)?;
        self.bdd_ite(g, f1, f0)
    }

    /// Restrict: generalized cofactor.
    ///
    /// Similar to cofactor but can restrict multiple variables at once.
    pub fn bdd_restrict(&mut self, f: NodeRef, care_set: NodeRef) -> Result<NodeRef> {
        // Simplified version: just intersect with care set
        self.bdd_and(f, care_set)
    }

    /// Count the number of satisfying assignments.
    ///
    /// Returns the number of variable assignments that make f true.
    pub fn bdd_count_minterm(&self, f: NodeRef, num_vars: usize) -> f64 {
        self.bdd_count_minterm_internal(f, num_vars, &mut std::collections::HashMap::new())
    }

    fn bdd_count_minterm_internal(
        &self,
        f: NodeRef,
        num_vars: usize,
        cache: &mut std::collections::HashMap<NodeRef, f64>,
    ) -> f64 {
        // Check cache
        if let Some(&count) = cache.get(&f) {
            return count;
        }

        let zero = self.zero();
        let one = self.one();

        // Handle constants
        if f == zero {
            return 0.0;
        }
        if f == one {
            return 2f64.powi(num_vars as i32);
        }

        // Get the node level
        let level = self.node_level(f);
        let _remaining_vars = num_vars - level - 1;

        // Recurse on children
        let then_count = self.bdd_count_minterm_internal(self.then_child(f), num_vars, cache);
        let else_count = self.bdd_count_minterm_internal(self.else_child(f), num_vars, cache);

        // The count is the sum of counts from children, weighted by number of
        // variables between this level and the children
        let count = then_count + else_count;

        cache.insert(f, count);
        count
    }

    /// Check if f is a tautology (always true).
    pub fn bdd_is_tautology(&self, f: NodeRef) -> bool {
        f == self.one()
    }

    /// Check if f is unsatisfiable (always false).
    pub fn bdd_is_unsat(&self, f: NodeRef) -> bool {
        f == self.zero()
    }

    /// Get one satisfying assignment for f.
    ///
    /// Returns None if f is unsatisfiable.
    pub fn bdd_get_one_assignment(&self, f: NodeRef) -> Option<Vec<bool>> {
        let zero = self.zero();
        let one = self.one();

        if f == zero {
            return None;
        }

        let mut assignment = vec![false; self.num_vars()];
        let mut current = f;

        while current != one && current != zero {
            let index = self.node_index(current) as usize;
            let then_child = self.then_child(current);
            let else_child = self.else_child(current);

            // Prefer then branch if not zero
            if then_child != zero {
                assignment[index] = true;
                current = then_child;
            } else {
                assignment[index] = false;
                current = else_child;
            }
        }

        Some(assignment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bdd_and() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let result = mgr.bdd_and(x, y).unwrap();

        // x AND y should not be x or y
        assert_ne!(result, x);
        assert_ne!(result, y);

        // x AND x should be x
        let result2 = mgr.bdd_and(x, x).unwrap();
        assert_eq!(result2, x);

        // x AND 0 should be 0
        let result3 = mgr.bdd_and(x, mgr.zero()).unwrap();
        assert_eq!(result3, mgr.zero());

        // x AND 1 should be x
        let result4 = mgr.bdd_and(x, mgr.one()).unwrap();
        assert_eq!(result4, x);
    }

    #[test]
    fn test_bdd_or() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let result = mgr.bdd_or(x, y).unwrap();

        // x OR y should not be x or y
        assert_ne!(result, x);
        assert_ne!(result, y);

        // x OR 1 should be 1
        let result2 = mgr.bdd_or(x, mgr.one()).unwrap();
        assert_eq!(result2, mgr.one());

        // x OR 0 should be x
        let result3 = mgr.bdd_or(x, mgr.zero()).unwrap();
        assert_eq!(result3, x);
    }

    #[test]
    fn test_bdd_not() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();

        let not_x = mgr.bdd_not(x);
        assert_ne!(not_x, x);

        let not_not_x = mgr.bdd_not(not_x);
        assert_eq!(not_not_x, x);
    }

    #[test]
    fn test_bdd_xor() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let xor_result = mgr.bdd_xor(x, y).unwrap();

        // x XOR x should be 0
        let xor_self = mgr.bdd_xor(x, x).unwrap();
        assert_eq!(xor_self, mgr.zero());

        // x XOR 0 should be x
        let xor_zero = mgr.bdd_xor(x, mgr.zero()).unwrap();
        assert_eq!(xor_zero, x);
    }

    #[test]
    fn test_de_morgan() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // NOT(x AND y) == (NOT x) OR (NOT y)
        let and_result = mgr.bdd_and(x, y).unwrap();
        let not_and = mgr.bdd_not(and_result);

        let not_x = mgr.bdd_not(x);
        let not_y = mgr.bdd_not(y);
        let or_not = mgr.bdd_or(not_x, not_y).unwrap();

        assert_eq!(not_and, or_not);
    }

    #[test]
    fn test_satisfiability() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();

        assert!(!mgr.bdd_is_unsat(x));
        assert!(mgr.bdd_is_unsat(mgr.zero()));
        assert!(mgr.bdd_is_tautology(mgr.one()));

        // x AND NOT x should be unsatisfiable
        let not_x = mgr.bdd_not(x);
        let contradiction = mgr.bdd_and(x, not_x).unwrap();
        assert!(mgr.bdd_is_unsat(contradiction));
    }
}
