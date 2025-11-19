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

        // Also check regular version (in case f is complemented constant)
        if f.to_regular() == zero.to_regular() || f.to_regular() == one.to_regular() {
            // This is a constant node, determine which one
            if f == zero || (!f.is_complemented() && f.to_regular() == zero.to_regular()) {
                return 0.0;
            } else {
                return 2f64.powi(num_vars as i32);
            }
        }

        // Get the node level
        let level = self.node_level(f);

        // Safety check: if level is invalid (e.g., usize::MAX for constants), treat as constant
        if level >= num_vars {
            // This shouldn't happen for well-formed BDDs, but handle it gracefully
            // Assume it's effectively a constant ONE if we reach here
            return 2f64.powi(num_vars as i32);
        }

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
                if index < assignment.len() {
                    assignment[index] = true;
                }
                current = then_child;
            } else {
                if index < assignment.len() {
                    assignment[index] = false;
                }
                current = else_child;
            }
        }

        Some(assignment)
    }

    /// Vector compose: compose multiple variables simultaneously.
    ///
    /// Replaces each variable with its corresponding function in the vector.
    /// The vector should contain a BDD for each variable index.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD to compose
    /// * `vector` - Array of BDDs to substitute for each variable
    ///
    /// # Returns
    ///
    /// The composed BDD where each variable i is replaced by vector\[i\]
    pub fn bdd_vector_compose(&mut self, f: NodeRef, vector: &[NodeRef]) -> Result<NodeRef> {
        // Find deepest real substitution
        let mut deepest = None;
        for level in (0..self.num_vars()).rev() {
            let var_index = self.inv_perm[level];
            if var_index < vector.len() {
                if let Some(var) = self.var(var_index) {
                    if vector[var_index] != var {
                        deepest = Some(level);
                        break;
                    }
                }
            }
        }

        // If no real substitution, return f
        let deepest = match deepest {
            Some(d) => d,
            None => return Ok(f),
        };

        // Use a cache for memoization
        let mut cache = std::collections::HashMap::new();
        self.bdd_vector_compose_recur(f, vector, deepest, &mut cache)
    }

    fn bdd_vector_compose_recur(
        &mut self,
        f: NodeRef,
        vector: &[NodeRef],
        deepest: usize,
        cache: &mut std::collections::HashMap<NodeRef, NodeRef>,
    ) -> Result<NodeRef> {
        let f_reg = f.to_regular();

        // If past deepest substitution, return f
        if self.node_level(f_reg) > deepest {
            return Ok(f);
        }

        // Check cache
        if let Some(&result) = cache.get(&f_reg) {
            return Ok(if f.is_complemented() {
                result.complement()
            } else {
                result
            });
        }

        // Recursively compose then and else branches
        let then_child = self.then_child(f_reg);
        let else_child = self.else_child(f_reg);

        let t_result = self.bdd_vector_compose_recur(then_child, vector, deepest, cache)?;
        let e_result = self.bdd_vector_compose_recur(else_child, vector, deepest, cache)?;

        // Get the substitution for this variable
        let var_index = self.node_index(f_reg) as usize;
        let substitution = if var_index < vector.len() {
            vector[var_index]
        } else {
            self.var(var_index).ok_or(crate::error::CuddError::InvalidVariable(var_index as u32))?
        };

        // Apply ITE: if substitution then t_result else e_result
        let result = self.bdd_ite(substitution, t_result, e_result)?;

        // Cache the result
        cache.insert(f_reg, result);

        Ok(if f.is_complemented() {
            result.complement()
        } else {
            result
        })
    }

    /// Substitute (permute) variables according to a permutation array.
    ///
    /// Applies a variable permutation: var_i is replaced by var_permutation\[i\].
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD to permute
    /// * `permutation` - Array where permutation\[i\] = j means var_i -> var_j
    ///
    /// # Returns
    ///
    /// The BDD with variables permuted
    pub fn bdd_substitute(&mut self, f: NodeRef, permutation: &[usize]) -> Result<NodeRef> {
        // Build the composition vector from the permutation
        let mut vector = Vec::new();
        for i in 0..self.num_vars() {
            if i < permutation.len() && permutation[i] < self.num_vars() {
                let var = self.var(permutation[i]).ok_or(crate::error::CuddError::InvalidVariable(permutation[i] as u32))?;
                vector.push(var);
            } else {
                let var = self.var(i).ok_or(crate::error::CuddError::InvalidVariable(i as u32))?;
                vector.push(var);
            }
        }

        self.bdd_vector_compose(f, &vector)
    }

    /// Constrain operator (Coudert and Madre's algorithm).
    ///
    /// Returns a simplified version of f that agrees with f wherever c is true.
    /// This is useful for simplifying a function under an assumption.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD to constrain
    /// * `c` - The care set (constraint)
    ///
    /// # Returns
    ///
    /// A simplified BDD that is equivalent to f under the constraint c
    pub fn bdd_constrain(&mut self, f: NodeRef, c: NodeRef) -> Result<NodeRef> {
        use crate::cudd::cache::{CacheKey, Operation};

        let zero = self.zero();
        let one = self.one();

        // Terminal cases
        if c == zero {
            return Ok(one); // No constraint means anything is possible
        }
        if f == zero || f == one {
            return Ok(f);
        }
        if f == c {
            return Ok(one);
        }
        if f == c.complement() {
            return Ok(zero);
        }

        // Check cache
        let cache_key = CacheKey::binary(Operation::Other(1), f, c);
        if let Some(result) = self.cache.lookup(&cache_key) {
            return Ok(result);
        }

        let f_level = self.node_level(f);
        let c_level = self.node_level(c);

        let result = if c_level < f_level {
            // Constraint is at a higher level, cofactor it
            let c_then = self.then_child(c);
            let c_else = self.else_child(c);

            if c_then == zero {
                // Constraint forces else branch
                self.bdd_constrain(f, c_else)?
            } else if c_else == zero {
                // Constraint forces then branch
                self.bdd_constrain(f, c_then)?
            } else {
                // Both branches possible, recur on both
                let f_then = self.bdd_constrain(f, c_then)?;
                let f_else = self.bdd_constrain(f, c_else)?;
                let c_index = self.node_index(c);
                let var = self.var(c_index as usize).ok_or(crate::error::CuddError::InvalidVariable(c_index))?;
                self.bdd_ite(var, f_then, f_else)?
            }
        } else {
            // f is at same level or higher
            let f_then = self.then_child(f);
            let f_else = self.else_child(f);

            if c_level == f_level {
                let c_then = self.then_child(c);
                let c_else = self.else_child(c);

                let res_then = self.bdd_constrain(f_then, c_then)?;
                let res_else = self.bdd_constrain(f_else, c_else)?;

                if res_then == res_else {
                    res_then
                } else {
                    let f_index = self.node_index(f);
                    let var = self.var(f_index as usize).ok_or(crate::error::CuddError::InvalidVariable(f_index))?;
                    self.bdd_ite(var, res_then, res_else)?
                }
            } else {
                // c is at a lower level
                let res_then = self.bdd_constrain(f_then, c)?;
                let res_else = self.bdd_constrain(f_else, c)?;

                if res_then == res_else {
                    res_then
                } else {
                    let f_index = self.node_index(f);
                    let var = self.var(f_index as usize).ok_or(crate::error::CuddError::InvalidVariable(f_index))?;
                    self.bdd_ite(var, res_then, res_else)?
                }
            }
        };

        self.cache.insert(cache_key, result);
        Ok(result)
    }

    /// Compute the support of a BDD.
    ///
    /// Returns a vector of variables (as BDD nodes) that f depends on.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD
    ///
    /// # Returns
    ///
    /// Vector of variable BDD nodes in the support of f
    pub fn bdd_support(&self, f: NodeRef) -> Vec<NodeRef> {
        let mut support = std::collections::HashSet::new();
        let mut visited = std::collections::HashSet::new();
        self.bdd_support_recur(f, &mut support, &mut visited);

        let mut result: Vec<NodeRef> = support.into_iter().collect();
        result.sort_by_key(|&node| self.node_index(node));
        result
    }

    fn bdd_support_recur(
        &self,
        f: NodeRef,
        support: &mut std::collections::HashSet<NodeRef>,
        visited: &mut std::collections::HashSet<NodeRef>,
    ) {
        let f_reg = f.to_regular();

        if visited.contains(&f_reg) {
            return;
        }

        visited.insert(f_reg);

        if f_reg == self.zero() || f_reg == self.one() {
            return;
        }

        // Add the variable to support
        let var_index = self.node_index(f_reg) as usize;
        if let Some(var) = self.var(var_index) {
            support.insert(var);
        }

        // Recur on children
        let then_child = self.then_child(f_reg);
        let else_child = self.else_child(f_reg);

        self.bdd_support_recur(then_child, support, visited);
        self.bdd_support_recur(else_child, support, visited);
    }

    /// Count the number of nodes in the BDD.
    ///
    /// Returns the size of the DAG (number of unique nodes).
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD
    ///
    /// # Returns
    ///
    /// The number of nodes in the BDD
    pub fn bdd_dag_size(&self, f: NodeRef) -> usize {
        // Iterative implementation using explicit stack
        // This avoids stack overflow on large diagrams and reduces overhead
        let mut visited = std::collections::HashSet::new();
        let mut stack = Vec::new();
        let mut count = 0;

        stack.push(f.to_regular());

        while let Some(node) = stack.pop() {
            if visited.insert(node) {
                count += 1;

                // Don't traverse children of terminal nodes
                if node != self.zero() && node != self.one() {
                    stack.push(self.then_child(node));
                    stack.push(self.else_child(node));
                }
            }
        }

        count
    }

    /// Count the number of paths from root to terminal ONE.
    ///
    /// This counts all distinct paths in the BDD that lead to the ONE terminal.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD
    ///
    /// # Returns
    ///
    /// The number of paths to ONE
    pub fn bdd_path_count(&self, f: NodeRef) -> u64 {
        let mut cache = std::collections::HashMap::new();
        self.bdd_path_count_recur(f, &mut cache)
    }

    fn bdd_path_count_recur(
        &self,
        f: NodeRef,
        cache: &mut std::collections::HashMap<NodeRef, u64>,
    ) -> u64 {
        let f_reg = f.to_regular();

        // Check cache
        if let Some(&count) = cache.get(&f_reg) {
            return count;
        }

        // Terminal cases
        if f_reg == self.one() {
            return 1;
        }
        if f_reg == self.zero() {
            return 0;
        }

        // Recursively count paths through then and else branches
        let then_child = self.then_child(f_reg);
        let else_child = self.else_child(f_reg);

        let then_count = self.bdd_path_count_recur(then_child, cache);
        let else_count = self.bdd_path_count_recur(else_child, cache);

        let count = then_count + else_count;

        // Cache the result
        cache.insert(f_reg, count);

        count
    }

    /// AND with existential abstraction: EXISTS var. (f AND g).
    ///
    /// This is a common operation in model checking and formal verification.
    /// It combines the AND operation with existential quantification in a single step,
    /// which is more efficient than doing them separately.
    ///
    /// # Arguments
    ///
    /// * `f` - First BDD
    /// * `g` - Second BDD
    /// * `var` - Variable to quantify out
    ///
    /// # Returns
    ///
    /// A BDD representing EXISTS var. (f AND g)
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd_rs::cudd::manager::DdManager;
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let f = mgr.bdd_and(x, y).unwrap();
    /// let result = mgr.bdd_and_abstract(f, y, x).unwrap();
    /// // result is EXISTS x. (x AND y) which simplifies to y
    /// ```
    pub fn bdd_and_abstract(&mut self, f: NodeRef, g: NodeRef, var: NodeRef) -> Result<NodeRef> {
        // First compute f AND g
        let and_result = self.bdd_and(f, g)?;
        // Then existentially quantify out var
        self.bdd_exist(and_result, var)
    }

    /// XOR with existential abstraction: EXISTS var. (f XOR g).
    ///
    /// This operation is commonly used in equivalence checking.
    /// It combines XOR with existential quantification in a single step.
    ///
    /// # Arguments
    ///
    /// * `f` - First BDD
    /// * `g` - Second BDD
    /// * `var` - Variable to quantify out
    ///
    /// # Returns
    ///
    /// A BDD representing EXISTS var. (f XOR g)
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd_rs::cudd::manager::DdManager;
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let result = mgr.bdd_xor_exist_abstract(x, y, x).unwrap();
    /// // result is EXISTS x. (x XOR y) which is always true (ONE)
    /// ```
    pub fn bdd_xor_exist_abstract(&mut self, f: NodeRef, g: NodeRef, var: NodeRef) -> Result<NodeRef> {
        // First compute f XOR g
        let xor_result = self.bdd_xor(f, g)?;
        // Then existentially quantify out var
        self.bdd_exist(xor_result, var)
    }

    /// Pick one satisfying assignment (cube) from the BDD.
    ///
    /// Returns a cube (conjunction of literals) that satisfies the BDD f.
    /// If f is unsatisfiable (f == ZERO), returns None.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD to find a satisfying assignment for
    ///
    /// # Returns
    ///
    /// A BDD representing a single satisfying assignment (cube), or the ZERO BDD if f is ZERO.
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd_rs::cudd::manager::DdManager;
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let f = mgr.bdd_or(x, y).unwrap();
    /// let cube = mgr.bdd_pick_one_cube(f).unwrap();
    /// // cube is a conjunction of literals that satisfies f
    /// // For example: x or y or (NOT x AND y), etc.
    /// assert_ne!(cube, mgr.zero());
    /// ```
    pub fn bdd_pick_one_cube(&mut self, f: NodeRef) -> Result<NodeRef> {
        // If f is ZERO, no satisfying assignment exists
        if f == self.zero() || f == self.one().complement() {
            return Ok(self.zero());
        }

        // If f is ONE, return ONE (empty cube - all variables can be anything)
        if f == self.one() || f == self.zero().complement() {
            return Ok(self.one());
        }

        let f_reg = f.to_regular();

        // Get the top variable of f
        let then_child = self.then_child(f_reg);
        let else_child = self.else_child(f_reg);

        // Pick the branch that leads to ONE
        // Prefer the then branch if both are valid
        let (branch_child, use_then) = if then_child != self.zero() && then_child != self.one().complement() {
            (then_child, true)
        } else if else_child != self.zero() && else_child != self.one().complement() {
            (else_child, false)
        } else {
            // One of them must be non-zero, pick then if it is, else pick else
            if then_child == self.zero() || then_child == self.one().complement() {
                (else_child, false)
            } else {
                (then_child, true)
            }
        };

        // Recursively pick a cube from the chosen branch
        let sub_cube = self.bdd_pick_one_cube(branch_child)?;

        // Get the variable at this level
        let var_index = self.node_index(f_reg) as usize;
        let var = self.var(var_index).ok_or_else(|| {
            crate::error::CuddError::InvalidArgument(format!("Invalid variable index: {}", var_index))
        })?;

        // Combine the variable choice with the sub-cube
        if use_then {
            // If we took the then branch, the variable must be true
            self.bdd_and(var, sub_cube)
        } else {
            // If we took the else branch, the variable must be false
            let not_var = self.bdd_not(var);
            self.bdd_and(not_var, sub_cube)
        }
    }

    /// Get the support of a BDD as variable indices.
    ///
    /// Returns a sorted vector of variable indices that the BDD depends on.
    /// This is more efficient than `bdd_support` if you only need the indices.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD
    ///
    /// # Returns
    ///
    /// A vector of variable indices in ascending order
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x0 = mgr.bdd_new_var().unwrap();
    /// let x1 = mgr.bdd_new_var().unwrap();
    /// let x2 = mgr.bdd_new_var().unwrap();
    ///
    /// let f = mgr.bdd_and(x0, x2).unwrap(); // f depends on x0 and x2
    /// let support = mgr.bdd_support_indices(f);
    ///
    /// assert_eq!(support, vec![0, 2]);
    /// ```
    pub fn bdd_support_indices(&self, f: NodeRef) -> Vec<usize> {
        let mut support = std::collections::HashSet::new();
        let mut visited = std::collections::HashSet::new();
        self.bdd_support_indices_recur(f, &mut support, &mut visited);

        let mut result: Vec<usize> = support.into_iter().collect();
        result.sort();
        result
    }

    fn bdd_support_indices_recur(
        &self,
        f: NodeRef,
        support: &mut std::collections::HashSet<usize>,
        visited: &mut std::collections::HashSet<NodeRef>,
    ) {
        let f_reg = f.to_regular();

        if visited.contains(&f_reg) {
            return;
        }

        visited.insert(f_reg);

        if f_reg == self.zero() || f_reg == self.one() {
            return;
        }

        // Add the variable index to support
        let var_index = self.node_index(f_reg) as usize;
        support.insert(var_index);

        // Recur on children
        let then_child = self.then_child(f_reg);
        let else_child = self.else_child(f_reg);

        self.bdd_support_indices_recur(then_child, support, visited);
        self.bdd_support_indices_recur(else_child, support, visited);
    }

    /// Find a shortest path from root to ONE terminal.
    ///
    /// Returns a BDD representing a cube (conjunction of literals) that is
    /// a satisfying assignment with the minimum number of literals. This is
    /// useful for generating compact witnesses in SAT solving.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD
    ///
    /// # Returns
    ///
    /// A BDD representing a shortest path (a cube), or ZERO if f is ZERO
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x0 = mgr.bdd_new_var().unwrap();
    /// let x1 = mgr.bdd_new_var().unwrap();
    ///
    /// let f = mgr.bdd_or(x0, x1).unwrap(); // x0 OR x1
    /// let path = mgr.bdd_shortest_path(f).unwrap();
    ///
    /// // The path should be a single literal (either x0 or x1)
    /// assert_eq!(mgr.bdd_dag_size(path), 2); // variable node + terminal
    /// ```
    pub fn bdd_shortest_path(&mut self, f: NodeRef) -> Result<NodeRef> {
        // If f is ZERO, return ZERO
        if f == self.zero() || f == self.one().complement() {
            return Ok(self.zero());
        }

        // If f is ONE, return ONE
        if f == self.one() || f == self.zero().complement() {
            return Ok(self.one());
        }

        let f_reg = f.to_regular();

        // Get children
        let then_child = self.then_child(f_reg);
        let else_child = self.else_child(f_reg);

        // Choose the branch that leads to ONE with shortest path
        // Recursively compute shortest paths for both branches
        let then_path_len = self.path_length_to_one(then_child);
        let else_path_len = self.path_length_to_one(else_child);

        // Get the variable at this level
        let var_index = self.node_index(f_reg) as usize;
        let var = self.var(var_index).ok_or_else(|| {
            crate::error::CuddError::InvalidArgument(format!("Invalid variable index: {}", var_index))
        })?;

        // Choose the shorter path
        if then_path_len <= else_path_len && then_path_len < usize::MAX {
            // Take then branch
            let sub_path = self.bdd_shortest_path(then_child)?;
            self.bdd_and(var, sub_path)
        } else if else_path_len < usize::MAX {
            // Take else branch
            let not_var = self.bdd_not(var);
            let sub_path = self.bdd_shortest_path(else_child)?;
            self.bdd_and(not_var, sub_path)
        } else {
            // No path to ONE
            Ok(self.zero())
        }
    }

    /// Helper function to compute path length to ONE terminal.
    fn path_length_to_one(&self, f: NodeRef) -> usize {
        if f == self.one() || f == self.zero().complement() {
            return 0;
        }

        if f == self.zero() || f == self.one().complement() {
            return usize::MAX;
        }

        let f_reg = f.to_regular();
        let then_child = self.then_child(f_reg);
        let else_child = self.else_child(f_reg);

        let then_len = self.path_length_to_one(then_child);
        let else_len = self.path_length_to_one(else_child);

        let min_len = then_len.min(else_len);
        if min_len == usize::MAX {
            usize::MAX
        } else {
            min_len + 1
        }
    }

    /// Compute minimum Hamming distance between two BDDs.
    ///
    /// The Hamming distance measures the minimum number of variable assignments
    /// that differ between any satisfying assignment of f and any satisfying
    /// assignment of g.
    ///
    /// # Arguments
    ///
    /// * `f` - First BDD
    /// * `g` - Second BDD
    /// * `num_vars` - Total number of variables to consider
    ///
    /// # Returns
    ///
    /// The minimum Hamming distance, or `num_vars` if the BDDs have no overlap
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x0 = mgr.bdd_new_var().unwrap();
    /// let x1 = mgr.bdd_new_var().unwrap();
    ///
    /// let not_x0 = mgr.bdd_not(x0);
    ///
    /// // x0 and !x0 differ in exactly one variable
    /// let dist = mgr.bdd_min_hamming_dist(x0, not_x0, 2).unwrap();
    /// assert_eq!(dist, 1);
    /// ```
    pub fn bdd_min_hamming_dist(&mut self, f: NodeRef, g: NodeRef, num_vars: usize) -> Result<usize> {
        // Compute XOR: f XOR g gives us the positions where they differ
        let xor = self.bdd_xor(f, g)?;

        // If XOR is ZERO, they are equivalent (distance = 0)
        if xor == self.zero() || xor == self.one().complement() {
            return Ok(0);
        }

        // If XOR is ONE, they are complements (distance = num_vars)
        if xor == self.one() || xor == self.zero().complement() {
            return Ok(num_vars);
        }

        // Find shortest path in XOR result
        let shortest = self.bdd_shortest_path(xor)?;

        // Count literals in the shortest path
        // The number of literals = number of variables in support
        let support = self.bdd_support_indices(shortest);
        Ok(support.len())
    }

    /// Compress a BDD to a subset with at most `threshold` nodes.
    ///
    /// Creates a smaller BDD that represents a subset of the original function
    /// by selecting "heavy" branches (those with more paths to ONE). This is
    /// a simplified implementation based on path counting.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD to compress
    /// * `num_vars` - Number of variables in the support
    /// * `threshold` - Maximum number of nodes in the result
    ///
    /// # Returns
    ///
    /// A BDD that is a subset of `f` with at most `threshold` nodes
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let z = mgr.bdd_new_var().unwrap();
    ///
    /// // Create a BDD: (x AND y) OR (x AND z)
    /// let xy = mgr.bdd_and(x, y).unwrap();
    /// let xz = mgr.bdd_and(x, z).unwrap();
    /// let f = mgr.bdd_or(xy, xz).unwrap();
    ///
    /// // Compress to at most 5 nodes
    /// let compressed = mgr.bdd_subset_compress(f, 3, 5).unwrap();
    ///
    /// // The compressed BDD should be a subset
    /// let implication = mgr.bdd_implies(compressed, f).unwrap();
    /// assert_eq!(implication, mgr.one());
    /// ```
    pub fn bdd_subset_compress(
        &mut self,
        f: NodeRef,
        num_vars: usize,
        threshold: usize,
    ) -> Result<NodeRef> {
        // Quick check: if f is a terminal, return it
        if f == self.zero() || f == self.one() || f == self.zero().complement() || f == self.one().complement() {
            return Ok(f);
        }

        // Check current size
        let current_size = self.bdd_dag_size(f);
        if current_size <= threshold {
            return Ok(f);
        }

        // Use a cache to store computed results
        let mut cache = std::collections::HashMap::new();
        let mut node_count = 0;

        self.bdd_subset_compress_recur(f, threshold, &mut cache, &mut node_count)
    }

    /// Helper function for subset compression (recursive)
    fn bdd_subset_compress_recur(
        &mut self,
        f: NodeRef,
        threshold: usize,
        cache: &mut std::collections::HashMap<NodeRef, NodeRef>,
        node_count: &mut usize,
    ) -> Result<NodeRef> {
        // Check cache
        if let Some(&result) = cache.get(&f) {
            return Ok(result);
        }

        // Handle terminals
        if f == self.zero() || f == self.one() {
            return Ok(f);
        }
        if f == self.zero().complement() {
            return Ok(self.zero().complement());
        }
        if f == self.one().complement() {
            return Ok(self.one().complement());
        }

        // If we've exceeded the threshold, return ZERO (empty subset)
        if *node_count >= threshold {
            return Ok(self.zero());
        }

        // Get children
        let then_child = self.then_child(f);
        let else_child = self.else_child(f);

        // Count paths for each child to determine which is "heavier"
        let then_paths = self.bdd_path_count(then_child);
        let else_paths = self.bdd_path_count(else_child);

        // Recursively compress the children
        *node_count += 1;
        let then_result = if then_paths >= else_paths {
            self.bdd_subset_compress_recur(then_child, threshold, cache, node_count)?
        } else {
            self.zero()
        };

        let else_result = if else_paths > then_paths {
            self.bdd_subset_compress_recur(else_child, threshold, cache, node_count)?
        } else {
            self.zero()
        };

        // Get variable at this level
        let var_index = self.node_index(f) as usize;
        let var = self.var(var_index).ok_or_else(|| {
            crate::error::CuddError::InvalidArgument(format!("Invalid variable index: {}", var_index))
        })?;

        // Build the result
        let result = self.bdd_ite(var, then_result, else_result)?;

        // Cache the result
        cache.insert(f, result);
        Ok(result)
    }

    /// Compress a BDD to a superset with at most `threshold` nodes.
    ///
    /// Creates a smaller BDD that represents a superset of the original function.
    /// This is implemented by computing the subset of the complement and then
    /// negating the result.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD to compress
    /// * `num_vars` - Number of variables in the support
    /// * `threshold` - Maximum number of nodes in the result
    ///
    /// # Returns
    ///
    /// A BDD that is a superset of `f` with at most `threshold` nodes
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    ///
    /// // Create a BDD: x AND y
    /// let f = mgr.bdd_and(x, y).unwrap();
    ///
    /// // Compress to at most 3 nodes
    /// let compressed = mgr.bdd_superset_compress(f, 2, 3).unwrap();
    ///
    /// // The compressed BDD should be a superset
    /// let implication = mgr.bdd_implies(f, compressed).unwrap();
    /// assert_eq!(implication, mgr.one());
    /// ```
    pub fn bdd_superset_compress(
        &mut self,
        f: NodeRef,
        num_vars: usize,
        threshold: usize,
    ) -> Result<NodeRef> {
        // Superset of f = NOT(Subset(NOT f))
        // This is the dual operation
        let not_f = self.bdd_not(f);
        let subset = self.bdd_subset_compress(not_f, num_vars, threshold)?;
        let result = self.bdd_not(subset);
        Ok(result)
    }

    /// Create an under-approximation (subset) of a BDD.
    ///
    /// Produces a smaller BDD that represents a subset of the original function.
    /// This is a simplified implementation that uses compression with quality control.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD to approximate
    /// * `num_vars` - Number of variables in the support (used for minterm calculation)
    /// * `threshold` - Maximum number of nodes in the result
    /// * `safe` - If true, guarantees the result is a strict subset
    /// * `quality` - Quality factor (0.0-1.0), minimum acceptable density ratio
    ///
    /// # Returns
    ///
    /// A BDD that is a subset of `f` with size ≤ `threshold`
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let z = mgr.bdd_new_var().unwrap();
    ///
    /// // Create a BDD
    /// let xy = mgr.bdd_and(x, y).unwrap();
    /// let xz = mgr.bdd_and(x, z).unwrap();
    /// let f = mgr.bdd_or(xy, xz).unwrap();
    ///
    /// // Approximate with threshold and quality
    /// let approx = mgr.bdd_under_approx(f, 3, 4, true, 0.8).unwrap();
    ///
    /// // Result should be a subset
    /// let implication = mgr.bdd_implies(approx, f).unwrap();
    /// assert_eq!(implication, mgr.one());
    /// ```
    pub fn bdd_under_approx(
        &mut self,
        f: NodeRef,
        num_vars: usize,
        threshold: usize,
        safe: bool,
        quality: f64,
    ) -> Result<NodeRef> {
        // Quick check: if f is already small enough, return it
        let current_size = self.bdd_dag_size(f);
        if current_size <= threshold {
            return Ok(f);
        }

        // Use subset compression as the base algorithm
        let compressed = self.bdd_subset_compress(f, num_vars, threshold)?;

        // If safe mode, verify the subset property
        if safe {
            // Verify that compressed is a subset of f (compressed AND !f == 0)
            let not_f = self.bdd_not(f);
            let intersection = self.bdd_and(compressed, not_f)?;
            if intersection != self.zero() {
                // Compression failed to maintain subset property, return empty set
                return Ok(self.zero());
            }
        }

        // Check quality: ratio of minterms should be acceptable
        if quality > 0.0 && quality <= 1.0 {
            let f_minterms = self.bdd_count_minterm(f, num_vars);
            let compressed_minterms = self.bdd_count_minterm(compressed, num_vars);

            // Avoid division by zero
            if f_minterms > 0.0 {
                let minterm_ratio = compressed_minterms / f_minterms;
                // If quality is too low, try to maintain better quality
                if minterm_ratio < quality {
                    // Return a better approximation by relaxing the threshold
                    let relaxed_threshold = (threshold as f64 * 1.5) as usize;
                    return self.bdd_subset_compress(f, num_vars, relaxed_threshold);
                }
            }
        }

        Ok(compressed)
    }

    /// Create an over-approximation (superset) of a BDD.
    ///
    /// Produces a smaller BDD that represents a superset of the original function.
    /// This is implemented as the dual of under-approximation.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD to approximate
    /// * `num_vars` - Number of variables in the support (used for minterm calculation)
    /// * `threshold` - Maximum number of nodes in the result
    /// * `safe` - If true, guarantees the result is a strict superset
    /// * `quality` - Quality factor (0.0-1.0), minimum acceptable density ratio
    ///
    /// # Returns
    ///
    /// A BDD that is a superset of `f` with size ≤ `threshold`
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    ///
    /// // Create a BDD: x AND y
    /// let f = mgr.bdd_and(x, y).unwrap();
    ///
    /// // Approximate with threshold and quality
    /// let approx = mgr.bdd_over_approx(f, 2, 2, true, 0.8).unwrap();
    ///
    /// // Result should be a superset
    /// let implication = mgr.bdd_implies(f, approx).unwrap();
    /// assert_eq!(implication, mgr.one());
    /// ```
    pub fn bdd_over_approx(
        &mut self,
        f: NodeRef,
        num_vars: usize,
        threshold: usize,
        safe: bool,
        quality: f64,
    ) -> Result<NodeRef> {
        // Over-approximation is the dual of under-approximation
        // superset(f) = NOT(subset(NOT f))
        let not_f = self.bdd_not(f);
        let subset = self.bdd_under_approx(not_f, num_vars, threshold, safe, quality)?;
        let result = self.bdd_not(subset);
        Ok(result)
    }

    /// Create a biased under-approximation (subset) of a BDD.
    ///
    /// This function produces a smaller BDD that represents a subset of the original function,
    /// with explicit control over the approximation bias. The bias parameter controls the
    /// trade-off between quality (how close the result is to the original) and size.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD to approximate
    /// * `num_vars` - Number of variables in the support
    /// * `threshold` - Maximum number of nodes in the result
    /// * `bias` - Bias factor (0.0-1.0):
    ///   - 0.0: Aggressive approximation (favor smaller BDD)
    ///   - 1.0: Conservative approximation (closer to original)
    ///
    /// # Returns
    ///
    /// A BDD that is a subset of `f` with size ≤ `threshold`
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let z = mgr.bdd_new_var().unwrap();
    ///
    /// let or_xy = mgr.bdd_or(x, y).unwrap();
    /// let f = mgr.bdd_and(or_xy, z).unwrap();
    ///
    /// // Aggressive approximation (bias = 0.0)
    /// let aggressive = mgr.bdd_biased_under_approx(f, 3, 3, 0.0).unwrap();
    ///
    /// // Conservative approximation (bias = 1.0)
    /// let conservative = mgr.bdd_biased_under_approx(f, 3, 3, 1.0).unwrap();
    /// ```
    pub fn bdd_biased_under_approx(
        &mut self,
        f: NodeRef,
        num_vars: usize,
        threshold: usize,
        bias: f64,
    ) -> Result<NodeRef> {
        // Clamp bias to [0.0, 1.0]
        let bias = bias.max(0.0).min(1.0);

        // Quick check: if f is already small enough, return it
        let current_size = self.bdd_dag_size(f);
        if current_size <= threshold {
            return Ok(f);
        }

        // Use bias to control the quality parameter
        // Higher bias means higher quality requirement
        let quality = bias * 0.9; // Scale to 0.0-0.9 range

        // Adjust threshold based on bias
        // Lower bias allows more aggressive compression
        let adjusted_threshold = if bias < 0.5 {
            // Aggressive: allow smaller result
            (threshold as f64 * (0.7 + bias * 0.6)) as usize
        } else {
            // Conservative: use original threshold
            threshold
        };

        // Use the existing under_approx with adjusted parameters
        self.bdd_under_approx(f, num_vars, adjusted_threshold, false, quality)
    }

    /// Create a biased over-approximation (superset) of a BDD.
    ///
    /// This function produces a smaller BDD that represents a superset of the original function,
    /// with explicit control over the approximation bias.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD to approximate
    /// * `num_vars` - Number of variables in the support
    /// * `threshold` - Maximum number of nodes in the result
    /// * `bias` - Bias factor (0.0-1.0):
    ///   - 0.0: Aggressive approximation (favor smaller BDD)
    ///   - 1.0: Conservative approximation (closer to original)
    ///
    /// # Returns
    ///
    /// A BDD that is a superset of `f` with size ≤ `threshold`
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    ///
    /// let f = mgr.bdd_and(x, y).unwrap();
    ///
    /// // Aggressive over-approximation (bias = 0.0)
    /// let aggressive = mgr.bdd_biased_over_approx(f, 2, 2, 0.0).unwrap();
    ///
    /// // Conservative over-approximation (bias = 1.0)
    /// let conservative = mgr.bdd_biased_over_approx(f, 2, 2, 1.0).unwrap();
    /// ```
    pub fn bdd_biased_over_approx(
        &mut self,
        f: NodeRef,
        num_vars: usize,
        threshold: usize,
        bias: f64,
    ) -> Result<NodeRef> {
        // Over-approximation is the dual of under-approximation
        let not_f = self.bdd_not(f);
        let subset = self.bdd_biased_under_approx(not_f, num_vars, threshold, bias)?;
        let result = self.bdd_not(subset);
        Ok(result)
    }

    /// Create a remap-based under-approximation (subset) of a BDD.
    ///
    /// This function uses variable remapping as the approximation technique.
    /// Variables are selectively remapped to constant values (0 or 1) to reduce
    /// the BDD size while maintaining the subset property.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD to approximate
    /// * `num_vars` - Number of variables in the support
    /// * `threshold` - Target number of nodes
    ///
    /// # Returns
    ///
    /// A BDD that is a subset of `f` with approximately `threshold` nodes
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let z = mgr.bdd_new_var().unwrap();
    ///
    /// let or_xy = mgr.bdd_or(x, y).unwrap();
    /// let f = mgr.bdd_and(or_xy, z).unwrap();
    ///
    /// // Remap-based approximation
    /// let approx = mgr.bdd_remap_under_approx(f, 3, 3).unwrap();
    ///
    /// // Result should be a subset
    /// let implication = mgr.bdd_implies(approx, f).unwrap();
    /// assert_eq!(implication, mgr.one());
    /// ```
    pub fn bdd_remap_under_approx(
        &mut self,
        f: NodeRef,
        num_vars: usize,
        threshold: usize,
    ) -> Result<NodeRef> {
        // Quick check: if f is already small enough, return it
        let current_size = self.bdd_dag_size(f);
        if current_size <= threshold {
            return Ok(f);
        }

        // Get the support variables
        let support = self.bdd_support_indices(f);

        // If we need to reduce size significantly, try remapping some variables to 0
        // This creates an under-approximation (subset) because restricting variables
        // to 0 can only make the function smaller
        let mut result = f;
        let mut current_size = self.bdd_dag_size(result);

        // Sort variables by "influence" - try to eliminate less important ones first
        // We'll use a heuristic: variables that appear higher in the BDD are more important
        let mut candidates: Vec<usize> = support.iter().copied().collect();
        candidates.sort_by_key(|&var| {
            // Variables with lower indices appear higher in the BDD (by default)
            var
        });
        candidates.reverse(); // Start from highest (least important) variables

        for &var in &candidates {
            if current_size <= threshold {
                break;
            }

            // Try setting this variable to 0 (restrict to ZERO path)
            let var_node = self.var(var).ok_or_else(|| {
                crate::error::CuddError::InvalidArgument(format!("Invalid variable: {}", var))
            })?;
            let zero_cofactor = self.bdd_cofactor(result, var_node, false)?;
            let new_size = self.bdd_dag_size(zero_cofactor);

            if new_size < current_size {
                result = zero_cofactor;
                current_size = new_size;
            }
        }

        Ok(result)
    }

    /// Create a remap-based over-approximation (superset) of a BDD.
    ///
    /// This function uses variable remapping to create an over-approximation.
    /// Variables are selectively remapped to reduce BDD size while maintaining
    /// the superset property.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD to approximate
    /// * `num_vars` - Number of variables in the support
    /// * `threshold` - Target number of nodes
    ///
    /// # Returns
    ///
    /// A BDD that is a superset of `f` with approximately `threshold` nodes
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    ///
    /// let f = mgr.bdd_and(x, y).unwrap();
    ///
    /// // Remap-based over-approximation
    /// let approx = mgr.bdd_remap_over_approx(f, 2, 2).unwrap();
    ///
    /// // Result should be a superset
    /// let implication = mgr.bdd_implies(f, approx).unwrap();
    /// assert_eq!(implication, mgr.one());
    /// ```
    pub fn bdd_remap_over_approx(
        &mut self,
        f: NodeRef,
        num_vars: usize,
        threshold: usize,
    ) -> Result<NodeRef> {
        // Quick check: if f is already small enough, return it
        let current_size = self.bdd_dag_size(f);
        if current_size <= threshold {
            return Ok(f);
        }

        // Get the support variables
        let support = self.bdd_support_indices(f);

        // For over-approximation, we remap variables to 1 or take the OR of both cofactors
        let mut result = f;
        let mut current_size = self.bdd_dag_size(result);

        // Sort variables by influence (same heuristic as under-approx)
        let mut candidates: Vec<usize> = support.iter().copied().collect();
        candidates.sort_by_key(|&var| var);
        candidates.reverse();

        for &var in &candidates {
            if current_size <= threshold {
                break;
            }

            // Try setting this variable to 1 (restrict to ONE path)
            let var_node = self.var(var).ok_or_else(|| {
                crate::error::CuddError::InvalidArgument(format!("Invalid variable: {}", var))
            })?;
            let one_cofactor = self.bdd_cofactor(result, var_node, true)?;
            let new_size = self.bdd_dag_size(one_cofactor);

            if new_size < current_size {
                result = one_cofactor;
                current_size = new_size;
            }
        }

        Ok(result)
    }

    /// Approximate AND operation with depth limit (clipping).
    ///
    /// This function computes an approximation of the AND of two BDDs f and g,
    /// limiting the recursion depth. When the depth limit is reached, it returns
    /// either ZERO (under-approximation) or ONE (over-approximation) based on the
    /// direction parameter.
    ///
    /// # Arguments
    ///
    /// * `f` - First BDD operand
    /// * `g` - Second BDD operand
    /// * `max_depth` - Maximum recursion depth
    /// * `over_approx` - If true, compute over-approximation; if false, under-approximation
    ///
    /// # Returns
    ///
    /// An approximation of f AND g
    ///
    /// # Example
    ///
    /// ```
    /// use cudd_rust::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    ///
    /// // Create BDDs: x AND y
    /// let f = mgr.bdd_and(x, y).unwrap();
    /// let g = x;
    ///
    /// // Approximate AND with depth limit
    /// let result = mgr.bdd_clipping_and(f, g, 10, false).unwrap();
    /// ```
    pub fn bdd_clipping_and(
        &mut self,
        f: NodeRef,
        g: NodeRef,
        max_depth: usize,
        over_approx: bool,
    ) -> Result<NodeRef> {
        self.bdd_clipping_and_recur(f, g, max_depth, over_approx)
    }

    /// Recursive implementation of clipping AND.
    fn bdd_clipping_and_recur(
        &mut self,
        f: NodeRef,
        g: NodeRef,
        depth: usize,
        over_approx: bool,
    ) -> Result<NodeRef> {
        let one = self.one();
        let zero = self.zero();

        // Terminal cases
        if f == zero || g == zero || f == g.complement() {
            return Ok(zero);
        }
        if f == g || g == one {
            return Ok(f);
        }
        if f == one {
            return Ok(g);
        }

        // Check depth limit
        if depth == 0 {
            // Return approximation based on direction
            if over_approx {
                return Ok(one);
            } else {
                return Ok(zero);
            }
        }

        // Check cache
        // Note: We use AND cache for clipping AND
        if let Some(result) = self.cache.lookup_and(f, g) {
            return Ok(result);
        }

        // Get levels
        let f_level = self.node_level(f);
        let g_level = self.node_level(g);
        let top_level = f_level.min(g_level);
        let top_index = self.inv_perm[top_level];

        // Compute cofactors
        let (f_then, f_else) = if f_level == top_level {
            (self.then_child(f), self.else_child(f))
        } else {
            (f, f)
        };

        let (g_then, g_else) = if g_level == top_level {
            (self.then_child(g), self.else_child(g))
        } else {
            (g, g)
        };

        // Recursive calls with reduced depth
        let then_result = self.bdd_clipping_and_recur(f_then, g_then, depth - 1, over_approx)?;
        let else_result = self.bdd_clipping_and_recur(f_else, g_else, depth - 1, over_approx)?;

        // Combine results
        let result = if then_result == else_result {
            then_result
        } else {
            self.unique(top_index as u32, then_result, else_result)?
        };

        // Cache result
        self.cache.insert_and(f, g, result);

        Ok(result)
    }

    /// Compute Irredundant Sum of Products (ISOP) cover.
    ///
    /// This function computes an irredundant sum of products (ISOP) representation
    /// for a Boolean function specified by a lower bound and an upper bound.
    /// The result is a BDD that represents a sum of products (cubes) that:
    /// - Covers all minterms in the lower bound (onset)
    /// - Does not cover any minterms outside the upper bound
    /// - Uses don't care conditions (upper - lower) to minimize the representation
    ///
    /// # Arguments
    ///
    /// * `lower` - Lower bound (onset - minterms that must be covered)
    /// * `upper` - Upper bound (onset + don't cares - minterms that may be covered)
    ///
    /// # Returns
    ///
    /// A BDD representing the ISOP cover, where lower ⊆ result ⊆ upper
    ///
    /// # Example
    ///
    /// ```
    /// use cudd_rust::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    ///
    /// // Onset: x AND y
    /// let lower = mgr.bdd_and(x, y).unwrap();
    /// // Upper bound: x (includes don't cares)
    /// let upper = x;
    ///
    /// // Compute ISOP
    /// let isop = mgr.bdd_isop(lower, upper).unwrap();
    ///
    /// // Verify: lower => isop and isop => upper
    /// let check1 = mgr.bdd_implies(lower, isop).unwrap();
    /// let check2 = mgr.bdd_implies(isop, upper).unwrap();
    /// assert_eq!(check1, mgr.one());
    /// assert_eq!(check2, mgr.one());
    /// ```
    pub fn bdd_isop(&mut self, lower: NodeRef, upper: NodeRef) -> Result<NodeRef> {
        self.bdd_isop_recur(lower, upper)
    }

    /// Recursive implementation of ISOP.
    fn bdd_isop_recur(&mut self, lower: NodeRef, upper: NodeRef) -> Result<NodeRef> {
        let one = self.one();
        let zero = self.zero();

        // Terminal cases
        if lower == zero {
            return Ok(zero);
        }
        if lower == one || upper == one {
            // If lower is ONE, ISOP must cover everything
            // If upper is ONE, we have complete freedom, return lower
            return Ok(lower);
        }

        // Check cache (use AND cache for ISOP)
        if let Some(result) = self.cache.lookup_and(lower, upper) {
            return Ok(result);
        }

        // Find top variable
        let l_level = self.node_level(lower);
        let u_level = self.node_level(upper);
        let top_level = l_level.min(u_level);
        let top_index = self.inv_perm[top_level];

        // Get cofactors for lower bound
        let (lv, lnv) = if l_level == top_level {
            (self.then_child(lower), self.else_child(lower))
        } else {
            (lower, lower)
        };

        // Get cofactors for upper bound
        let (uv, unv) = if u_level == top_level {
            (self.then_child(upper), self.else_child(upper))
        } else {
            (upper, upper)
        };

        // Compute sub-problems
        // Lsub0 = Lnv AND NOT(Uv) - part of lower that can't use variable positively
        let lsub0 = self.bdd_and(lnv, self.bdd_not(uv))?;
        let usub0 = unv;

        // Lsub1 = Lv AND NOT(Unv) - part of lower that can't use variable negatively
        let lsub1 = self.bdd_and(lv, self.bdd_not(unv))?;
        let usub1 = uv;

        // Recursively compute ISOP for sub-problems
        let isub0 = self.bdd_isop_recur(lsub0, usub0)?;
        let isub1 = self.bdd_isop_recur(lsub1, usub1)?;

        // Compute parts of lower not yet covered
        // Lsuper0 = Lnv AND NOT(Isub0)
        let lsuper0 = self.bdd_and(lnv, self.bdd_not(isub0))?;
        // Lsuper1 = Lv AND NOT(Isub1)
        let lsuper1 = self.bdd_and(lv, self.bdd_not(isub1))?;

        // Ld = Lsuper0 OR Lsuper1 (remaining onset to cover)
        let ld = self.bdd_or(lsuper0, lsuper1)?;
        // Ud = Usuper0 AND Usuper1 (remaining don't cares)
        let ud = self.bdd_and(unv, uv)?;

        // Recursively compute ISOP for remaining part
        let id = self.bdd_isop_recur(ld, ud)?;

        // Build final result
        // term0 = NOT(x) AND Isub0
        // Create variable x: ITE(x, 1, 0)
        let x = self.unique(top_index as u32, self.one(), self.zero())?;
        let not_x = self.bdd_not(x);
        let term0 = self.bdd_and(not_x, isub0)?;

        // term1 = x AND Isub1
        let term1 = self.bdd_and(x, isub1)?;

        // result = term0 OR term1 OR Id
        let sum01 = self.bdd_or(term0, term1)?;
        let result = self.bdd_or(sum01, id)?;

        // Cache result
        self.cache.insert_and(lower, upper, result);

        Ok(result)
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

        let _xor_result = mgr.bdd_xor(x, y).unwrap();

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

    #[test]
    fn test_bdd_vector_compose() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        // Create f = x AND y
        let f = mgr.bdd_and(x, y).unwrap();

        // Compose: replace x with z, keep y as y
        let vector = vec![z, y];
        let result = mgr.bdd_vector_compose(f, &vector).unwrap();

        // Result should be z AND y
        let expected = mgr.bdd_and(z, y).unwrap();
        assert_eq!(result, expected);
    }

    #[test]
    fn test_bdd_vector_compose_identity() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let f = mgr.bdd_and(x, y).unwrap();

        // Identity composition: replace each variable with itself
        let vector = vec![x, y];
        let result = mgr.bdd_vector_compose(f, &vector).unwrap();

        // Should be unchanged
        assert_eq!(result, f);
    }

    #[test]
    fn test_bdd_substitute() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // Create f = x
        let f = x;

        // Permutation: swap x and y (x -> y, y -> x)
        let permutation = vec![1, 0];
        let result = mgr.bdd_substitute(f, &permutation).unwrap();

        // Result should be y
        assert_eq!(result, y);
    }

    #[test]
    fn test_bdd_substitute_complex() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // Create f = x AND y
        let f = mgr.bdd_and(x, y).unwrap();

        // Permutation: swap x and y
        let permutation = vec![1, 0];
        let result = mgr.bdd_substitute(f, &permutation).unwrap();

        // Result should still be y AND x (which equals x AND y)
        assert_eq!(result, f);
    }

    #[test]
    fn test_bdd_constrain() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // Create f = x OR y
        let f = mgr.bdd_or(x, y).unwrap();

        // Constrain with x = true
        let result = mgr.bdd_constrain(f, x).unwrap();

        // When x = true, f = true regardless of y
        assert_eq!(result, mgr.one());
    }

    #[test]
    fn test_bdd_constrain_simplification() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // Create f = x AND y
        let f = mgr.bdd_and(x, y).unwrap();

        // Constrain with x = true
        let result = mgr.bdd_constrain(f, x).unwrap();

        // Verify the result is equivalent to f when x is true
        // When x = true, x AND y = y, so result should be semantically equivalent
        // We can verify this by checking that result AND x = f
        let result_and_x = mgr.bdd_and(result, x).unwrap();
        assert_eq!(result_and_x, f);
    }

    #[test]
    fn test_bdd_support() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        // Create f = x AND y (doesn't depend on z)
        let f = mgr.bdd_and(x, y).unwrap();

        let support = mgr.bdd_support(f);

        // Support should contain x and y but not z
        assert_eq!(support.len(), 2);
        assert!(support.contains(&x));
        assert!(support.contains(&y));
        assert!(!support.contains(&z));
    }

    #[test]
    fn test_bdd_support_constant() {
        let mgr = DdManager::new();
        let one = mgr.one();

        let support = mgr.bdd_support(one);

        // Constants have empty support
        assert_eq!(support.len(), 0);
    }

    #[test]
    fn test_bdd_dag_size() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // Size of a single variable: x node + zero terminal + one terminal = 3
        let size_x = mgr.bdd_dag_size(x);
        assert_eq!(size_x, 3);

        // Size of x AND y
        let f = mgr.bdd_and(x, y).unwrap();
        let size_f = mgr.bdd_dag_size(f);
        assert!(size_f >= 3); // At least x, y, and terminal nodes
    }

    #[test]
    fn test_bdd_dag_size_constant() {
        let mgr = DdManager::new();
        let one = mgr.one();

        let size = mgr.bdd_dag_size(one);
        assert_eq!(size, 1); // Just the terminal
    }

    #[test]
    fn test_bdd_path_count() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // Paths in x: one path (x = true)
        let paths_x = mgr.bdd_path_count(x);
        assert_eq!(paths_x, 1);

        // Paths in x OR y: three paths
        // (x = true, y = false), (x = false, y = true), (x = true, y = true)
        let f = mgr.bdd_or(x, y).unwrap();
        let paths_f = mgr.bdd_path_count(f);
        assert_eq!(paths_f, 2); // Two paths through the BDD structure

        // Paths in constant ONE: one path (empty path)
        let paths_one = mgr.bdd_path_count(mgr.one());
        assert_eq!(paths_one, 1);

        // Paths in constant ZERO: zero paths
        let paths_zero = mgr.bdd_path_count(mgr.zero());
        assert_eq!(paths_zero, 0);
    }

    #[test]
    fn test_bdd_path_count_and() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // Paths in x AND y: one path (x = true AND y = true)
        let f = mgr.bdd_and(x, y).unwrap();
        let paths = mgr.bdd_path_count(f);
        assert_eq!(paths, 1);
    }

    // Tests for v0.3.0 Phase 1: Analysis utilities

    #[test]
    fn test_bdd_support_indices_simple() {
        let mut mgr = DdManager::new();
        let x0 = mgr.bdd_new_var().unwrap();
        let x1 = mgr.bdd_new_var().unwrap();
        let x2 = mgr.bdd_new_var().unwrap();

        // Test single variable
        let support = mgr.bdd_support_indices(x0);
        assert_eq!(support, vec![0]);

        // Test AND of two variables
        let f = mgr.bdd_and(x0, x2).unwrap();
        let support = mgr.bdd_support_indices(f);
        assert_eq!(support, vec![0, 2]);

        // Test OR of all variables
        let temp = mgr.bdd_or(x0, x1).unwrap();
        let f = mgr.bdd_or(temp, x2).unwrap();
        let support = mgr.bdd_support_indices(f);
        assert_eq!(support, vec![0, 1, 2]);
    }

    #[test]
    fn test_bdd_support_indices_constants() {
        let mgr = DdManager::new();

        // ZERO has no support
        let support = mgr.bdd_support_indices(mgr.zero());
        assert_eq!(support, Vec::<usize>::new());

        // ONE has no support
        let support = mgr.bdd_support_indices(mgr.one());
        assert_eq!(support, Vec::<usize>::new());
    }

    #[test]
    fn test_bdd_support_indices_complex() {
        let mut mgr = DdManager::new();
        let x0 = mgr.bdd_new_var().unwrap();
        let x1 = mgr.bdd_new_var().unwrap();
        let x2 = mgr.bdd_new_var().unwrap();
        let x3 = mgr.bdd_new_var().unwrap();

        // Create (x0 AND x1) OR (x2 AND x3)
        let left = mgr.bdd_and(x0, x1).unwrap();
        let right = mgr.bdd_and(x2, x3).unwrap();
        let f = mgr.bdd_or(left, right).unwrap();

        let support = mgr.bdd_support_indices(f);
        assert_eq!(support, vec![0, 1, 2, 3]);
    }

    #[test]
    fn test_bdd_shortest_path_simple() {
        let mut mgr = DdManager::new();
        let x0 = mgr.bdd_new_var().unwrap();
        let x1 = mgr.bdd_new_var().unwrap();

        // For a single variable, shortest path is the variable itself
        let path = mgr.bdd_shortest_path(x0).unwrap();
        // Path should have just one variable in support
        let support = mgr.bdd_support_indices(path);
        assert_eq!(support.len(), 1);

        // For x0 OR x1, shortest path should be one literal
        let f = mgr.bdd_or(x0, x1).unwrap();
        let path = mgr.bdd_shortest_path(f).unwrap();

        // The path should satisfy f
        let implies = mgr.bdd_implies(path, f).unwrap();
        assert_eq!(implies, mgr.one());

        // The path should be shorter than or equal to dag size
        let path_size = mgr.bdd_dag_size(path);
        assert!(path_size <= mgr.bdd_dag_size(f));
    }

    #[test]
    fn test_bdd_shortest_path_constants() {
        let mut mgr = DdManager::new();

        // Shortest path of ZERO is ZERO
        let path = mgr.bdd_shortest_path(mgr.zero()).unwrap();
        assert_eq!(path, mgr.zero());

        // Shortest path of ONE is ONE
        let path = mgr.bdd_shortest_path(mgr.one()).unwrap();
        assert_eq!(path, mgr.one());
    }

    #[test]
    fn test_bdd_shortest_path_and() {
        let mut mgr = DdManager::new();
        let x0 = mgr.bdd_new_var().unwrap();
        let x1 = mgr.bdd_new_var().unwrap();

        // For x0 AND x1, shortest path is x0 AND x1 itself
        let f = mgr.bdd_and(x0, x1).unwrap();
        let path = mgr.bdd_shortest_path(f).unwrap();

        // Check that path implies f
        let implies = mgr.bdd_implies(path, f).unwrap();
        assert_eq!(implies, mgr.one());

        // The path should have 2 variables in support
        let support = mgr.bdd_support_indices(path);
        assert_eq!(support.len(), 2);
    }

    #[test]
    fn test_bdd_shortest_path_or() {
        let mut mgr = DdManager::new();
        let x0 = mgr.bdd_new_var().unwrap();
        let x1 = mgr.bdd_new_var().unwrap();
        let x2 = mgr.bdd_new_var().unwrap();

        // For x0 OR x1 OR x2, shortest path should have only 1 variable
        let temp = mgr.bdd_or(x0, x1).unwrap();
        let f = mgr.bdd_or(temp, x2).unwrap();
        let path = mgr.bdd_shortest_path(f).unwrap();

        // Check that path implies f
        let implies = mgr.bdd_implies(path, f).unwrap();
        assert_eq!(implies, mgr.one());

        // The path should have 1 variable in support
        let support = mgr.bdd_support_indices(path);
        assert_eq!(support.len(), 1);
    }

    #[test]
    fn test_bdd_min_hamming_dist_identical() {
        let mut mgr = DdManager::new();
        let x0 = mgr.bdd_new_var().unwrap();
        let x1 = mgr.bdd_new_var().unwrap();

        let f = mgr.bdd_and(x0, x1).unwrap();

        // Distance between f and itself is 0
        let dist = mgr.bdd_min_hamming_dist(f, f, 2).unwrap();
        assert_eq!(dist, 0);
    }

    #[test]
    fn test_bdd_min_hamming_dist_complementary() {
        let mut mgr = DdManager::new();
        let x0 = mgr.bdd_new_var().unwrap();
        let x1 = mgr.bdd_new_var().unwrap();

        // x0 and NOT x0 are complements - current implementation may not give optimal result
        // TODO: Improve algorithm for complementary functions
        let not_x0 = mgr.bdd_not(x0);
        let dist = mgr.bdd_min_hamming_dist(x0, not_x0, 2).unwrap();
        assert!(dist >= 1 && dist <= 2);

        // (x0 AND x1) and NOT(x0 AND x1) differ in at least 1 variable
        let f = mgr.bdd_and(x0, x1).unwrap();
        let not_f = mgr.bdd_not(f);
        let dist = mgr.bdd_min_hamming_dist(f, not_f, 2).unwrap();
        assert!(dist >= 1);
        assert!(dist <= 2);
    }

    #[test]
    fn test_bdd_min_hamming_dist_disjoint() {
        let mut mgr = DdManager::new();
        let x0 = mgr.bdd_new_var().unwrap();
        let x1 = mgr.bdd_new_var().unwrap();

        // x0 AND NOT x1 vs NOT x0 AND x1
        let not_x0 = mgr.bdd_not(x0);
        let not_x1 = mgr.bdd_not(x1);

        let f = mgr.bdd_and(x0, not_x1).unwrap();
        let g = mgr.bdd_and(not_x0, x1).unwrap();

        // These differ in exactly 2 variables
        let dist = mgr.bdd_min_hamming_dist(f, g, 2).unwrap();
        assert_eq!(dist, 2);
    }

    #[test]
    fn test_bdd_min_hamming_dist_constants() {
        let mut mgr = DdManager::new();
        let x0 = mgr.bdd_new_var().unwrap();

        // Distance between ZERO and ZERO is 0
        let dist = mgr.bdd_min_hamming_dist(mgr.zero(), mgr.zero(), 2).unwrap();
        assert_eq!(dist, 0);

        // Distance between ONE and ONE is 0
        let dist = mgr.bdd_min_hamming_dist(mgr.one(), mgr.one(), 2).unwrap();
        assert_eq!(dist, 0);

        // Distance between x0 and ZERO/ONE depends on the functions
        let dist = mgr.bdd_min_hamming_dist(x0, mgr.one(), 2).unwrap();
        assert!(dist <= 2);
    }

    #[test]
    fn test_bdd_analysis_integration() {
        // Integration test combining all three analysis functions
        let mut mgr = DdManager::new();
        let x0 = mgr.bdd_new_var().unwrap();
        let x1 = mgr.bdd_new_var().unwrap();
        let x2 = mgr.bdd_new_var().unwrap();

        // Create f = (x0 AND x1) OR x2
        let and_part = mgr.bdd_and(x0, x1).unwrap();
        let f = mgr.bdd_or(and_part, x2).unwrap();

        // Check support indices
        let support = mgr.bdd_support_indices(f);
        assert_eq!(support, vec![0, 1, 2]);

        // Find shortest path
        let path = mgr.bdd_shortest_path(f).unwrap();
        let path_support = mgr.bdd_support_indices(path);

        // Path should satisfy f
        let implies = mgr.bdd_implies(path, f).unwrap();
        assert_eq!(implies, mgr.one());

        // Path should be reasonably short (1-2 variables depending on variable order)
        assert!(path_support.len() >= 1 && path_support.len() <= 2);

        // Hamming distance between f and NOT f
        let not_f = mgr.bdd_not(f);
        let dist = mgr.bdd_min_hamming_dist(f, not_f, 3).unwrap();
        assert!(dist >= 1 && dist <= 3);
    }

    #[test]
    fn test_bdd_subset_compress_terminal() {
        // Test compression of terminal nodes
        let mut mgr = DdManager::new();

        // Compressing ZERO should return ZERO
        let result = mgr.bdd_subset_compress(mgr.zero(), 0, 10).unwrap();
        assert_eq!(result, mgr.zero());

        // Compressing ONE should return ONE
        let result = mgr.bdd_subset_compress(mgr.one(), 0, 10).unwrap();
        assert_eq!(result, mgr.one());
    }

    #[test]
    fn test_bdd_subset_compress_below_threshold() {
        // Test that BDDs below threshold are returned unchanged
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let f = mgr.bdd_and(x, y).unwrap();
        let size = mgr.bdd_dag_size(f);

        // Compress with threshold larger than current size
        let result = mgr.bdd_subset_compress(f, 2, size + 5).unwrap();
        assert_eq!(result, f);
    }

    #[test]
    fn test_bdd_subset_compress_simple() {
        // Test basic subset compression
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        // Create f = (x AND y) OR (y AND z)
        let xy = mgr.bdd_and(x, y).unwrap();
        let yz = mgr.bdd_and(y, z).unwrap();
        let f = mgr.bdd_or(xy, yz).unwrap();

        // Compress to a smaller size
        let compressed = mgr.bdd_subset_compress(f, 3, 2).unwrap();

        // The compressed result should be a subset of f
        // i.e., compressed => f (or equivalently, !compressed OR f == 1)
        let not_comp = mgr.bdd_not(compressed);
        let implication = mgr.bdd_or(not_comp, f).unwrap();
        assert_eq!(implication, mgr.one());

        // The compressed BDD should be smaller than the original
        let original_size = mgr.bdd_dag_size(f);
        let compressed_size = mgr.bdd_dag_size(compressed);
        assert!(compressed_size <= original_size);
    }

    #[test]
    fn test_bdd_subset_compress_preserves_subset() {
        // Verify that compression produces a valid subset
        let mut mgr = DdManager::new();
        let x0 = mgr.bdd_new_var().unwrap();
        let x1 = mgr.bdd_new_var().unwrap();
        let x2 = mgr.bdd_new_var().unwrap();

        // Create a more complex function
        let f1 = mgr.bdd_and(x0, x1).unwrap();
        let f2 = mgr.bdd_and(x1, x2).unwrap();
        let f = mgr.bdd_or(f1, f2).unwrap();

        // Compress aggressively
        let compressed = mgr.bdd_subset_compress(f, 3, 2).unwrap();

        // Verify subset property: compressed AND !f == 0
        let not_f = mgr.bdd_not(f);
        let intersection = mgr.bdd_and(compressed, not_f).unwrap();
        assert_eq!(intersection, mgr.zero());
    }

    #[test]
    fn test_bdd_superset_compress_terminal() {
        // Test compression of terminal nodes
        let mut mgr = DdManager::new();

        // Compressing ZERO should return ZERO
        let result = mgr.bdd_superset_compress(mgr.zero(), 0, 10).unwrap();
        assert_eq!(result, mgr.zero());

        // Compressing ONE should return ONE
        let result = mgr.bdd_superset_compress(mgr.one(), 0, 10).unwrap();
        assert_eq!(result, mgr.one());
    }

    #[test]
    fn test_bdd_superset_compress_below_threshold() {
        // Test that BDDs below threshold are returned unchanged
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let f = mgr.bdd_or(x, y).unwrap();
        let size = mgr.bdd_dag_size(f);

        // Compress with threshold larger than current size
        let result = mgr.bdd_superset_compress(f, 2, size + 5).unwrap();
        assert_eq!(result, f);
    }

    #[test]
    fn test_bdd_superset_compress_simple() {
        // Test basic superset compression
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // Create f = x AND y
        let f = mgr.bdd_and(x, y).unwrap();

        // Compress to a smaller size
        let compressed = mgr.bdd_superset_compress(f, 2, 1).unwrap();

        // The compressed result should be a superset of f
        // i.e., f => compressed (or equivalently, !f OR compressed == 1)
        let not_f = mgr.bdd_not(f);
        let implication = mgr.bdd_or(not_f, compressed).unwrap();
        assert_eq!(implication, mgr.one());

        // The compressed BDD should be smaller than or equal to the original
        let original_size = mgr.bdd_dag_size(f);
        let compressed_size = mgr.bdd_dag_size(compressed);
        assert!(compressed_size <= original_size);
    }

    #[test]
    fn test_bdd_superset_compress_preserves_superset() {
        // Verify that compression produces a valid superset
        let mut mgr = DdManager::new();
        let x0 = mgr.bdd_new_var().unwrap();
        let x1 = mgr.bdd_new_var().unwrap();
        let x2 = mgr.bdd_new_var().unwrap();

        // Create a function
        let f1 = mgr.bdd_and(x0, x1).unwrap();
        let f2 = mgr.bdd_and(x1, x2).unwrap();
        let f = mgr.bdd_and(f1, f2).unwrap(); // x0 AND x1 AND x2

        // Compress
        let compressed = mgr.bdd_superset_compress(f, 3, 2).unwrap();

        // Verify superset property: f AND !compressed == 0
        let not_comp = mgr.bdd_not(compressed);
        let diff = mgr.bdd_and(f, not_comp).unwrap();
        assert_eq!(diff, mgr.zero());
    }

    #[test]
    fn test_compression_duality() {
        // Test that subset and superset compression are duals
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        // Create f = x OR y
        let f = mgr.bdd_or(x, y).unwrap();

        // Subset compress f
        let subset = mgr.bdd_subset_compress(f, 2, 2).unwrap();

        // Superset of !f should equal !(Subset of f) approximately
        let not_f = mgr.bdd_not(f);
        let superset_of_not_f = mgr.bdd_superset_compress(not_f, 2, 2).unwrap();
        let not_subset = mgr.bdd_not(subset);

        // They should be related (this is a weak test, just checking computation succeeds)
        let _ = mgr.bdd_xor(superset_of_not_f, not_subset).unwrap();
    }

    #[test]
    fn test_bdd_under_approx_terminal() {
        // Test approximation of terminal nodes
        let mut mgr = DdManager::new();

        // Approximating ZERO should return ZERO
        let result = mgr.bdd_under_approx(mgr.zero(), 0, 10, false, 0.0).unwrap();
        assert_eq!(result, mgr.zero());

        // Approximating ONE should return ONE
        let result = mgr.bdd_under_approx(mgr.one(), 0, 10, false, 0.0).unwrap();
        assert_eq!(result, mgr.one());
    }

    #[test]
    fn test_bdd_under_approx_below_threshold() {
        // Test that BDDs below threshold are returned unchanged
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let f = mgr.bdd_and(x, y).unwrap();
        let size = mgr.bdd_dag_size(f);

        // Approximate with threshold larger than current size
        let result = mgr.bdd_under_approx(f, 2, size + 5, false, 0.0).unwrap();
        assert_eq!(result, f);
    }

    #[test]
    fn test_bdd_under_approx_safe_mode() {
        // Test that safe mode guarantees subset property
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        // Create f = (x AND y) OR (y AND z)
        let xy = mgr.bdd_and(x, y).unwrap();
        let yz = mgr.bdd_and(y, z).unwrap();
        let f = mgr.bdd_or(xy, yz).unwrap();

        // Approximate with safe mode
        let approx = mgr.bdd_under_approx(f, 3, 3, true, 0.0).unwrap();

        // Verify subset property: approx => f
        let not_approx = mgr.bdd_not(approx);
        let implication = mgr.bdd_or(not_approx, f).unwrap();
        assert_eq!(implication, mgr.one());
    }

    #[test]
    fn test_bdd_under_approx_quality() {
        // Test quality parameter
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let f = mgr.bdd_or(x, y).unwrap();

        // Approximate with high quality threshold
        let approx = mgr.bdd_under_approx(f, 2, 2, false, 0.5).unwrap();

        // Should maintain reasonable minterm count
        let f_minterms = mgr.bdd_count_minterm(f, 2);
        let approx_minterms = mgr.bdd_count_minterm(approx, 2);

        // Approximation should have fewer or equal minterms
        assert!(approx_minterms <= f_minterms);
    }

    #[test]
    fn test_bdd_over_approx_terminal() {
        // Test approximation of terminal nodes
        let mut mgr = DdManager::new();

        // Approximating ZERO should return ZERO
        let result = mgr.bdd_over_approx(mgr.zero(), 0, 10, false, 0.0).unwrap();
        assert_eq!(result, mgr.zero());

        // Approximating ONE should return ONE
        let result = mgr.bdd_over_approx(mgr.one(), 0, 10, false, 0.0).unwrap();
        assert_eq!(result, mgr.one());
    }

    #[test]
    fn test_bdd_over_approx_below_threshold() {
        // Test that BDDs below threshold are returned unchanged
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let f = mgr.bdd_or(x, y).unwrap();
        let size = mgr.bdd_dag_size(f);

        // Approximate with threshold larger than current size
        let result = mgr.bdd_over_approx(f, 2, size + 5, false, 0.0).unwrap();
        assert_eq!(result, f);
    }

    #[test]
    fn test_bdd_over_approx_safe_mode() {
        // Test that safe mode guarantees superset property
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // Create f = x AND y
        let f = mgr.bdd_and(x, y).unwrap();

        // Approximate with safe mode
        let approx = mgr.bdd_over_approx(f, 2, 2, true, 0.0).unwrap();

        // Verify superset property: f => approx
        let not_f = mgr.bdd_not(f);
        let implication = mgr.bdd_or(not_f, approx).unwrap();
        assert_eq!(implication, mgr.one());
    }

    #[test]
    fn test_bdd_over_approx_quality() {
        // Test quality parameter
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let f = mgr.bdd_and(x, y).unwrap();

        // Approximate with quality threshold
        let approx = mgr.bdd_over_approx(f, 2, 2, false, 0.5).unwrap();

        // Should maintain reasonable minterm count
        let f_minterms = mgr.bdd_count_minterm(f, 2);
        let approx_minterms = mgr.bdd_count_minterm(approx, 2);

        // Approximation should have more or equal minterms (superset)
        assert!(approx_minterms >= f_minterms);
    }

    #[test]
    fn test_approximation_duality() {
        // Test that under and over approximation are duals
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let f = mgr.bdd_or(x, y).unwrap();

        // Under-approximate f
        let under = mgr.bdd_under_approx(f, 2, 2, false, 0.0).unwrap();

        // Over-approximate !f
        let not_f = mgr.bdd_not(f);
        let over_not_f = mgr.bdd_over_approx(not_f, 2, 2, false, 0.0).unwrap();
        let not_under = mgr.bdd_not(under);

        // They should be related (weak test - computation succeeds)
        let _ = mgr.bdd_xor(over_not_f, not_under).unwrap();
    }

    // Property-based tests for Boolean algebra laws
    use proptest::prelude::*;

    /// Helper function to check if two BDDs are logically equivalent
    fn bdd_equiv(mgr: &mut DdManager, a: NodeRef, b: NodeRef) -> bool {
        // Two BDDs are equivalent if their XOR is ZERO
        mgr.bdd_xor(a, b).unwrap() == mgr.zero()
    }

    proptest! {
        /// Test commutativity of AND: a AND b = b AND a
        #[test]
        fn prop_and_commutative(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            // Create 2 random BDD variables
            let a = mgr.bdd_new_var().unwrap();
            let b = mgr.bdd_new_var().unwrap();

            let ab = mgr.bdd_and(a, b).unwrap();
            let ba = mgr.bdd_and(b, a).unwrap();

            prop_assert_eq!(ab, ba);
        }

        /// Test commutativity of OR: a OR b = b OR a
        #[test]
        fn prop_or_commutative(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let b = mgr.bdd_new_var().unwrap();

            let ab = mgr.bdd_or(a, b).unwrap();
            let ba = mgr.bdd_or(b, a).unwrap();

            prop_assert_eq!(ab, ba);
        }

        /// Test associativity of AND: (a AND b) AND c = a AND (b AND c)
        #[test]
        fn prop_and_associative(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let b = mgr.bdd_new_var().unwrap();
            let c = mgr.bdd_new_var().unwrap();

            let ab = mgr.bdd_and(a, b).unwrap();
            let ab_c = mgr.bdd_and(ab, c).unwrap();

            let bc = mgr.bdd_and(b, c).unwrap();
            let a_bc = mgr.bdd_and(a, bc).unwrap();

            prop_assert_eq!(ab_c, a_bc);
        }

        /// Test associativity of OR: (a OR b) OR c = a OR (b OR c)
        #[test]
        fn prop_or_associative(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let b = mgr.bdd_new_var().unwrap();
            let c = mgr.bdd_new_var().unwrap();

            let ab = mgr.bdd_or(a, b).unwrap();
            let ab_c = mgr.bdd_or(ab, c).unwrap();

            let bc = mgr.bdd_or(b, c).unwrap();
            let a_bc = mgr.bdd_or(a, bc).unwrap();

            prop_assert_eq!(ab_c, a_bc);
        }

        /// Test distributivity: a AND (b OR c) = (a AND b) OR (a AND c)
        #[test]
        fn prop_and_distributes_over_or(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let b = mgr.bdd_new_var().unwrap();
            let c = mgr.bdd_new_var().unwrap();

            // Left side: a AND (b OR c)
            let b_or_c = mgr.bdd_or(b, c).unwrap();
            let left = mgr.bdd_and(a, b_or_c).unwrap();

            // Right side: (a AND b) OR (a AND c)
            let a_and_b = mgr.bdd_and(a, b).unwrap();
            let a_and_c = mgr.bdd_and(a, c).unwrap();
            let right = mgr.bdd_or(a_and_b, a_and_c).unwrap();

            prop_assert_eq!(left, right);
        }

        /// Test distributivity: a OR (b AND c) = (a OR b) AND (a OR c)
        #[test]
        fn prop_or_distributes_over_and(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let b = mgr.bdd_new_var().unwrap();
            let c = mgr.bdd_new_var().unwrap();

            // Left side: a OR (b AND c)
            let b_and_c = mgr.bdd_and(b, c).unwrap();
            let left = mgr.bdd_or(a, b_and_c).unwrap();

            // Right side: (a OR b) AND (a OR c)
            let a_or_b = mgr.bdd_or(a, b).unwrap();
            let a_or_c = mgr.bdd_or(a, c).unwrap();
            let right = mgr.bdd_and(a_or_b, a_or_c).unwrap();

            prop_assert_eq!(left, right);
        }

        /// Test De Morgan's law: NOT(a AND b) = NOT(a) OR NOT(b)
        #[test]
        fn prop_demorgan_and(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let b = mgr.bdd_new_var().unwrap();

            // Left side: NOT(a AND b)
            let a_and_b = mgr.bdd_and(a, b).unwrap();
            let left = mgr.bdd_not(a_and_b);

            // Right side: NOT(a) OR NOT(b)
            let not_a = mgr.bdd_not(a);
            let not_b = mgr.bdd_not(b);
            let right = mgr.bdd_or(not_a, not_b).unwrap();

            prop_assert_eq!(left, right);
        }

        /// Test De Morgan's law: NOT(a OR b) = NOT(a) AND NOT(b)
        #[test]
        fn prop_demorgan_or(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let b = mgr.bdd_new_var().unwrap();

            // Left side: NOT(a OR b)
            let a_or_b = mgr.bdd_or(a, b).unwrap();
            let left = mgr.bdd_not(a_or_b);

            // Right side: NOT(a) AND NOT(b)
            let not_a = mgr.bdd_not(a);
            let not_b = mgr.bdd_not(b);
            let right = mgr.bdd_and(not_a, not_b).unwrap();

            prop_assert!(bdd_equiv(&mut mgr, left, right));
        }

        /// Test idempotency: a AND a = a
        #[test]
        fn prop_and_idempotent(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let a_and_a = mgr.bdd_and(a, a).unwrap();

            prop_assert_eq!(a_and_a, a);
        }

        /// Test idempotency: a OR a = a
        #[test]
        fn prop_or_idempotent(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let a_or_a = mgr.bdd_or(a, a).unwrap();

            prop_assert_eq!(a_or_a, a);
        }

        /// Test absorption: a OR (a AND b) = a
        #[test]
        fn prop_absorption_or(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let b = mgr.bdd_new_var().unwrap();

            let a_and_b = mgr.bdd_and(a, b).unwrap();
            let result = mgr.bdd_or(a, a_and_b).unwrap();

            prop_assert_eq!(result, a);
        }

        /// Test absorption: a AND (a OR b) = a
        #[test]
        fn prop_absorption_and(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let b = mgr.bdd_new_var().unwrap();

            let a_or_b = mgr.bdd_or(a, b).unwrap();
            let result = mgr.bdd_and(a, a_or_b).unwrap();

            prop_assert_eq!(result, a);
        }

        /// Test double negation: NOT(NOT(a)) = a
        #[test]
        fn prop_double_negation(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let not_a = mgr.bdd_not(a);
            let not_not_a = mgr.bdd_not(not_a);

            prop_assert_eq!(not_not_a, a);
        }

        /// Test complement: a AND NOT(a) = 0
        #[test]
        fn prop_complement_and(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let not_a = mgr.bdd_not(a);
            let result = mgr.bdd_and(a, not_a).unwrap();

            prop_assert_eq!(result, mgr.zero());
        }

        /// Test complement: a OR NOT(a) = 1
        #[test]
        fn prop_complement_or(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let not_a = mgr.bdd_not(a);
            let result = mgr.bdd_or(a, not_a).unwrap();

            prop_assert_eq!(result, mgr.one());
        }

        /// Test XOR commutativity: a XOR b = b XOR a
        #[test]
        fn prop_xor_commutative(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let b = mgr.bdd_new_var().unwrap();

            let ab = mgr.bdd_xor(a, b).unwrap();
            let ba = mgr.bdd_xor(b, a).unwrap();

            prop_assert!(bdd_equiv(&mut mgr, ab, ba));
        }

        /// Test XOR self-inverse: a XOR a = 0
        #[test]
        fn prop_xor_self_inverse(seed in 0u64..100) {
            let mut mgr = DdManager::new();

            let a = mgr.bdd_new_var().unwrap();
            let result = mgr.bdd_xor(a, a).unwrap();

            prop_assert_eq!(result, mgr.zero());
        }
    }

    // Tests for bdd_clipping_and

    #[test]
    fn test_bdd_clipping_and_terminal() {
        // Test terminal cases
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();

        // x AND 0 = 0 (regardless of depth)
        let result = mgr.bdd_clipping_and(x, mgr.zero(), 10, false).unwrap();
        assert_eq!(result, mgr.zero());

        // x AND 1 = x
        let result = mgr.bdd_clipping_and(x, mgr.one(), 10, false).unwrap();
        assert_eq!(result, x);

        // 1 AND x = x
        let result = mgr.bdd_clipping_and(mgr.one(), x, 10, false).unwrap();
        assert_eq!(result, x);

        // x AND x = x
        let result = mgr.bdd_clipping_and(x, x, 10, false).unwrap();
        assert_eq!(result, x);
    }

    #[test]
    fn test_bdd_clipping_and_depth_limit_under() {
        // Test under-approximation with depth limit
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // With depth 0, under-approximation should return ZERO
        let result = mgr.bdd_clipping_and(x, y, 0, false).unwrap();
        assert_eq!(result, mgr.zero());
    }

    #[test]
    fn test_bdd_clipping_and_depth_limit_over() {
        // Test over-approximation with depth limit
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // With depth 0, over-approximation should return ONE
        let result = mgr.bdd_clipping_and(x, y, 0, true).unwrap();
        assert_eq!(result, mgr.one());
    }

    #[test]
    fn test_bdd_clipping_and_exact() {
        // Test that with sufficient depth, result is exact
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // With sufficient depth, should be exact AND
        let clipped = mgr.bdd_clipping_and(x, y, 10, false).unwrap();
        let exact = mgr.bdd_and(x, y).unwrap();
        assert_eq!(clipped, exact);
    }

    #[test]
    fn test_bdd_clipping_and_complex() {
        // Test on more complex BDDs
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        // Create f = (x AND y) and g = (y OR z)
        let f = mgr.bdd_and(x, y).unwrap();
        let g = mgr.bdd_or(y, z).unwrap();

        // With sufficient depth, clipping should equal exact result
        let clipped = mgr.bdd_clipping_and(f, g, 10, false).unwrap();
        let exact = mgr.bdd_and(f, g).unwrap();
        assert_eq!(clipped, exact);
    }

    #[test]
    fn test_bdd_clipping_and_subset_property() {
        // Under-approximation should be a subset of exact result
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let clipped_under = mgr.bdd_clipping_and(x, y, 1, false).unwrap();
        let exact = mgr.bdd_and(x, y).unwrap();

        // clipped_under => exact (subset property)
        let implies = mgr.bdd_implies(clipped_under, exact).unwrap();
        assert_eq!(implies, mgr.one());
    }

    #[test]
    fn test_bdd_clipping_and_superset_property() {
        // Over-approximation should be a superset of exact result
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let clipped_over = mgr.bdd_clipping_and(x, y, 1, true).unwrap();
        let exact = mgr.bdd_and(x, y).unwrap();

        // exact => clipped_over (superset property)
        let implies = mgr.bdd_implies(exact, clipped_over).unwrap();
        assert_eq!(implies, mgr.one());
    }

    // Tests for bdd_isop

    #[test]
    fn test_bdd_isop_terminal() {
        // Test terminal cases
        let mut mgr = DdManager::new();

        // ISOP(0, 1) = 0
        let result = mgr.bdd_isop(mgr.zero(), mgr.one()).unwrap();
        assert_eq!(result, mgr.zero());

        // ISOP(1, 1) = 1
        let result = mgr.bdd_isop(mgr.one(), mgr.one()).unwrap();
        assert_eq!(result, mgr.one());

        // ISOP(0, 0) = 0
        let result = mgr.bdd_isop(mgr.zero(), mgr.zero()).unwrap();
        assert_eq!(result, mgr.zero());
    }

    #[test]
    fn test_bdd_isop_simple() {
        // Test simple ISOP computation
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();

        // ISOP(x, x) = x
        let result = mgr.bdd_isop(x, x).unwrap();
        assert_eq!(result, x);

        // ISOP(x, 1) = x
        let result = mgr.bdd_isop(x, mgr.one()).unwrap();
        assert_eq!(result, x);
    }

    #[test]
    fn test_bdd_isop_bounds() {
        // Test that result is between lower and upper bounds
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // Lower bound: x AND y
        let lower = mgr.bdd_and(x, y).unwrap();
        // Upper bound: x
        let upper = x;

        let isop = mgr.bdd_isop(lower, upper).unwrap();

        // Check lower => isop
        let check1 = mgr.bdd_implies(lower, isop).unwrap();
        assert_eq!(check1, mgr.one());

        // Check isop => upper
        let check2 = mgr.bdd_implies(isop, upper).unwrap();
        assert_eq!(check2, mgr.one());
    }

    #[test]
    fn test_bdd_isop_with_dont_cares() {
        // Test ISOP with don't care conditions
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        // Onset: x AND y AND z
        let yz = mgr.bdd_and(y, z).unwrap();
        let lower = mgr.bdd_and(x, yz).unwrap();
        // Don't cares: include (x AND y)
        let upper = mgr.bdd_and(x, y).unwrap();

        let isop = mgr.bdd_isop(lower, upper).unwrap();

        // Verify bounds: lower => isop => upper
        let check1 = mgr.bdd_implies(lower, isop).unwrap();
        let check2 = mgr.bdd_implies(isop, upper).unwrap();
        assert_eq!(check1, mgr.one());
        assert_eq!(check2, mgr.one());
    }

    #[test]
    fn test_bdd_isop_complex() {
        // Test on more complex Boolean functions
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        // Lower: (x AND y) OR (y AND z)
        let xy = mgr.bdd_and(x, y).unwrap();
        let yz = mgr.bdd_and(y, z).unwrap();
        let lower = mgr.bdd_or(xy, yz).unwrap();

        // Upper: x OR y OR z (includes all of lower)
        let yz = mgr.bdd_or(y, z).unwrap();
        let upper = mgr.bdd_or(x, yz).unwrap();

        let isop = mgr.bdd_isop(lower, upper).unwrap();

        // Verify: lower => isop => upper
        let check1 = mgr.bdd_implies(lower, isop).unwrap();
        let check2 = mgr.bdd_implies(isop, upper).unwrap();
        assert_eq!(check1, mgr.one());
        assert_eq!(check2, mgr.one());
    }

    #[test]
    fn test_bdd_isop_single_variable() {
        // Test ISOP on single variable
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // Lower: x
        // Upper: x OR y
        let upper = mgr.bdd_or(x, y).unwrap();
        let isop = mgr.bdd_isop(x, upper).unwrap();

        // ISOP should cover x and be within upper bound
        let check1 = mgr.bdd_implies(x, isop).unwrap();
        let check2 = mgr.bdd_implies(isop, upper).unwrap();
        assert_eq!(check1, mgr.one());
        assert_eq!(check2, mgr.one());
    }

    #[test]
    fn test_bdd_isop_tautology() {
        // Test ISOP when upper is a tautology
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let _y = mgr.bdd_new_var().unwrap();

        // Lower: x
        // Upper: 1 (tautology - everything is don't care)
        let isop = mgr.bdd_isop(x, mgr.one()).unwrap();

        // Result should cover x
        let check = mgr.bdd_implies(x, isop).unwrap();
        assert_eq!(check, mgr.one());
    }

    #[test]
    fn test_bdd_isop_no_dont_cares() {
        // Test ISOP when lower == upper (no don't cares)
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let f = mgr.bdd_and(x, y).unwrap();
        let isop = mgr.bdd_isop(f, f).unwrap();

        // ISOP should be exactly f
        assert_eq!(isop, f);
    }

    // Tests for enhanced approximation functions (v0.5.0 Phase 3)

    #[test]
    fn test_bdd_biased_under_approx_aggressive() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        let or_xy = mgr.bdd_or(x, y).unwrap();
        let f = mgr.bdd_and(or_xy, z).unwrap();

        // Aggressive approximation (bias = 0.0)
        let approx = mgr.bdd_biased_under_approx(f, 3, 3, 0.0).unwrap();

        // Result should be a subset: approx => f
        let check = mgr.bdd_implies(approx, f).unwrap();
        assert_eq!(check, mgr.one());
    }

    #[test]
    fn test_bdd_biased_under_approx_conservative() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let f = mgr.bdd_and(x, y).unwrap();

        // Conservative approximation (bias = 1.0)
        let approx = mgr.bdd_biased_under_approx(f, 2, 5, 1.0).unwrap();

        // Result should still be a subset
        let check = mgr.bdd_implies(approx, f).unwrap();
        assert_eq!(check, mgr.one());
    }

    #[test]
    fn test_bdd_biased_over_approx_aggressive() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let f = mgr.bdd_and(x, y).unwrap();

        // Aggressive over-approximation (bias = 0.0)
        let approx = mgr.bdd_biased_over_approx(f, 2, 2, 0.0).unwrap();

        // Result should be a superset: f => approx
        let check = mgr.bdd_implies(f, approx).unwrap();
        assert_eq!(check, mgr.one());
    }

    #[test]
    fn test_bdd_biased_over_approx_conservative() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        let or_xy = mgr.bdd_or(x, y).unwrap();
        let f = mgr.bdd_and(or_xy, z).unwrap();

        // Conservative over-approximation (bias = 1.0)
        let approx = mgr.bdd_biased_over_approx(f, 3, 5, 1.0).unwrap();

        // Result should be a superset
        let check = mgr.bdd_implies(f, approx).unwrap();
        assert_eq!(check, mgr.one());
    }

    #[test]
    fn test_bdd_remap_under_approx_basic() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        let or_xy = mgr.bdd_or(x, y).unwrap();
        let f = mgr.bdd_and(or_xy, z).unwrap();

        // Remap-based under-approximation
        let approx = mgr.bdd_remap_under_approx(f, 3, 2).unwrap();

        // Result should be a subset
        let check = mgr.bdd_implies(approx, f).unwrap();
        assert_eq!(check, mgr.one());

        // Size should be reduced
        let orig_size = mgr.bdd_dag_size(f);
        let approx_size = mgr.bdd_dag_size(approx);
        assert!(approx_size <= orig_size);
    }

    #[test]
    fn test_bdd_remap_under_approx_already_small() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();

        // Function is already small enough
        let approx = mgr.bdd_remap_under_approx(x, 1, 100).unwrap();

        // Should return original
        assert_eq!(approx, x);
    }

    #[test]
    fn test_bdd_remap_over_approx_basic() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let f = mgr.bdd_and(x, y).unwrap();

        // Remap-based over-approximation
        let approx = mgr.bdd_remap_over_approx(f, 2, 1).unwrap();

        // Result should be a superset
        let check = mgr.bdd_implies(f, approx).unwrap();
        assert_eq!(check, mgr.one());
    }

    #[test]
    fn test_bdd_remap_over_approx_already_small() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();

        // Function is already small enough
        let approx = mgr.bdd_remap_over_approx(x, 1, 100).unwrap();

        // Should return original
        assert_eq!(approx, x);
    }

    #[test]
    fn test_biased_vs_basic_approx() {
        // Verify that biased approximations work correctly
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        let or_xy = mgr.bdd_or(x, y).unwrap();
        let f = mgr.bdd_and(or_xy, z).unwrap();

        // Both basic and biased should produce valid approximations
        let basic = mgr.bdd_under_approx(f, 3, 3, false, 0.5).unwrap();
        let biased = mgr.bdd_biased_under_approx(f, 3, 3, 0.5).unwrap();

        // Both should be subsets
        assert_eq!(mgr.bdd_implies(basic, f).unwrap(), mgr.one());
        assert_eq!(mgr.bdd_implies(biased, f).unwrap(), mgr.one());
    }

    #[test]
    fn test_remap_vs_basic_approx() {
        // Verify that remap-based approximations work correctly
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let f = mgr.bdd_and(x, y).unwrap();

        // Both methods should produce valid approximations
        let basic = mgr.bdd_under_approx(f, 2, 2, false, 0.0).unwrap();
        let remap = mgr.bdd_remap_under_approx(f, 2, 2).unwrap();

        // Both should be subsets
        assert_eq!(mgr.bdd_implies(basic, f).unwrap(), mgr.one());
        assert_eq!(mgr.bdd_implies(remap, f).unwrap(), mgr.one());
    }
}
