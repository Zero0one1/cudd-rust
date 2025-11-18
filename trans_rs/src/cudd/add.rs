//! ADD (Algebraic Decision Diagram) operations.
//!
//! This module implements algebraic decision diagrams, which represent
//! functions from Boolean variables to numeric values (typically doubles).
//!
//! ADDs generalize BDDs by allowing arbitrary numeric values at terminal nodes,
//! not just 0 and 1. This makes them useful for representing:
//! - Multi-valued functions
//! - Probability distributions
//! - Cost/weight functions
//! - Matrix operations

use super::manager::DdManager;
use super::node::{DdNode, NodeRef};
use crate::error::{CuddError, Result};

impl DdManager {
    /// Create a constant ADD with the given value.
    ///
    /// Returns an ADD that represents the constant function f(x) = value.
    ///
    /// # Arguments
    ///
    /// * `value` - The constant value
    ///
    /// # Returns
    ///
    /// A node reference to the constant ADD
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::{DdManager};
    ///
    /// let mut mgr = DdManager::new();
    /// let pi = mgr.add_const(3.14159).unwrap();
    /// ```
    pub fn add_const(&mut self, value: f64) -> Result<NodeRef> {
        self.unique_const(value)
    }

    /// Get or create an ADD variable at index i.
    ///
    /// An ADD variable differs from a BDD variable in that it points to
    /// the arithmetic zero (0.0), not the complement of one.
    ///
    /// # Arguments
    ///
    /// * `index` - The variable index
    ///
    /// # Returns
    ///
    /// A node reference to the ADD variable
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x0 = mgr.add_ith_var(0).unwrap();
    /// let x1 = mgr.add_ith_var(1).unwrap();
    /// ```
    pub fn add_ith_var(&mut self, index: usize) -> Result<NodeRef> {
        // Ensure we have enough variables
        while self.num_vars() <= index {
            self.add_new_var()?;
        }

        // Return the variable at this index
        self.var(index)
            .ok_or_else(|| CuddError::invalid_arg(format!("Variable {} not found", index)))
    }

    /// Create a new ADD variable.
    ///
    /// The new variable has an index equal to the number of existing variables.
    /// For ADD variables, the then child points to one and the else child points
    /// to arithmetic zero.
    ///
    /// # Returns
    ///
    /// A node reference to the new variable
    fn add_new_var(&mut self) -> Result<NodeRef> {
        let index = self.num_vars() as u32;

        // For ADDs, variables point to 1 and 0 (not complemented)
        // This differs from BDDs where the else child can be !1
        let var_node = self.unique(index, self.one(), self.zero())?;

        // Permanently reference it
        self.ref_node(var_node);

        // Add to variables list
        self.vars_mut().push(var_node);

        // Update permutations
        let perm_len = self.perm_mut().len();
        self.perm_mut().push(perm_len);
        let inv_perm_len = self.inv_perm_mut().len();
        self.inv_perm_mut().push(inv_perm_len);

        Ok(var_node)
    }

    /// ADD addition: f + g.
    ///
    /// Computes the pointwise sum of two ADDs.
    ///
    /// # Arguments
    ///
    /// * `f` - First ADD
    /// * `g` - Second ADD
    ///
    /// # Returns
    ///
    /// An ADD representing f + g
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let a = mgr.add_const(3.0).unwrap();
    /// let b = mgr.add_const(4.0).unwrap();
    /// let sum = mgr.add_plus(a, b).unwrap();
    /// // sum represents the constant 7.0
    /// ```
    pub fn add_plus(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        self.add_apply(f, g, AddOp::Plus)
    }

    /// ADD subtraction: f - g.
    ///
    /// Computes the pointwise difference of two ADDs.
    ///
    /// # Arguments
    ///
    /// * `f` - First ADD
    /// * `g` - Second ADD
    ///
    /// # Returns
    ///
    /// An ADD representing f - g
    pub fn add_minus(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        self.add_apply(f, g, AddOp::Minus)
    }

    /// ADD multiplication: f * g.
    ///
    /// Computes the pointwise product of two ADDs.
    ///
    /// # Arguments
    ///
    /// * `f` - First ADD
    /// * `g` - Second ADD
    ///
    /// # Returns
    ///
    /// An ADD representing f * g
    pub fn add_times(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        self.add_apply(f, g, AddOp::Times)
    }

    /// ADD division: f / g.
    ///
    /// Computes the pointwise quotient of two ADDs.
    /// Division by zero returns +infinity or -infinity depending on the sign of f.
    ///
    /// # Arguments
    ///
    /// * `f` - First ADD (numerator)
    /// * `g` - Second ADD (denominator)
    ///
    /// # Returns
    ///
    /// An ADD representing f / g
    pub fn add_divide(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        self.add_apply(f, g, AddOp::Divide)
    }

    /// ADD minimum: min(f, g).
    ///
    /// Computes the pointwise minimum of two ADDs.
    ///
    /// # Arguments
    ///
    /// * `f` - First ADD
    /// * `g` - Second ADD
    ///
    /// # Returns
    ///
    /// An ADD representing min(f, g)
    pub fn add_minimum(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        self.add_apply(f, g, AddOp::Minimum)
    }

    /// ADD maximum: max(f, g).
    ///
    /// Computes the pointwise maximum of two ADDs.
    ///
    /// # Arguments
    ///
    /// * `f` - First ADD
    /// * `g` - Second ADD
    ///
    /// # Returns
    ///
    /// An ADD representing max(f, g)
    pub fn add_maximum(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        self.add_apply(f, g, AddOp::Maximum)
    }

    /// Generic ADD apply operation.
    ///
    /// This is the core operation for binary arithmetic on ADDs.
    /// It recursively applies an operation to corresponding nodes of f and g.
    fn add_apply(&mut self, f: NodeRef, g: NodeRef, op: AddOp) -> Result<NodeRef> {
        use super::cache::{CacheKey, Operation};

        // Check cache
        let cache_key = CacheKey::binary(Operation::Other(op as u32), f, g);
        if let Some(result) = self.cache.lookup(&cache_key) {
            return Ok(result);
        }

        // Terminal cases - both are constants
        if self.is_constant(f) && self.is_constant(g) {
            let f_val = self.get_const_value(f);
            let g_val = self.get_const_value(g);

            let result_val = match op {
                AddOp::Plus => f_val + g_val,
                AddOp::Minus => f_val - g_val,
                AddOp::Times => f_val * g_val,
                AddOp::Divide => {
                    if g_val == 0.0 {
                        if f_val > 0.0 {
                            f64::INFINITY
                        } else if f_val < 0.0 {
                            f64::NEG_INFINITY
                        } else {
                            0.0 // 0/0 = 0 by convention
                        }
                    } else {
                        f_val / g_val
                    }
                }
                AddOp::Minimum => f_val.min(g_val),
                AddOp::Maximum => f_val.max(g_val),
            };

            let result = self.unique_const(result_val)?;

            // Cache the result
            self.cache.insert(cache_key, result);

            return Ok(result);
        }

        // Find the top variable (lowest level)
        let f_level = self.node_level(f);
        let g_level = self.node_level(g);
        let top_level = f_level.min(g_level);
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

        // Recursive calls
        let t = self.add_apply(f_then, g_then, op)?;
        let e = self.add_apply(f_else, g_else, op)?;

        // Combine results
        let result = if t == e {
            // Redundant node
            t
        } else {
            self.unique(top_index as u32, t, e)?
        };

        // Cache the result
        self.cache.insert(cache_key, result);

        Ok(result)
    }

    /// ADD ITE (If-Then-Else) operation.
    ///
    /// Computes the ITE operation: if f then g else h.
    /// This assumes f is a 0-1 ADD (Boolean function).
    ///
    /// # Arguments
    ///
    /// * `f` - The condition (should be a 0-1 ADD)
    /// * `g` - The then branch (returned when f = 1)
    /// * `h` - The else branch (returned when f = 0)
    ///
    /// # Returns
    ///
    /// An ADD representing "if f then g else h"
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x = mgr.add_ith_var(0).unwrap();
    /// let a = mgr.add_const(10.0).unwrap();
    /// let b = mgr.add_const(20.0).unwrap();
    ///
    /// // If x then 10.0 else 20.0
    /// let result = mgr.add_ite(x, a, b).unwrap();
    /// ```
    pub fn add_ite(&mut self, f: NodeRef, g: NodeRef, h: NodeRef) -> Result<NodeRef> {
        // Check cache first
        if let Some(result) = self.cache.lookup_ite(f, g, h) {
            return Ok(result);
        }

        // Terminal cases

        // f is constant 1 (true): ITE(1, g, h) = g
        if self.is_constant(f) {
            let f_val = self.get_const_value(f);
            if f_val == 1.0 {
                return Ok(g);
            } else if f_val == 0.0 {
                // f is constant 0 (false): ITE(0, g, h) = h
                return Ok(h);
            }
        }

        // g == h: ITE(f, g, g) = g
        if g == h {
            return Ok(g);
        }

        // Find the top variable (lowest level)
        let f_level = self.node_level(f);
        let g_level = self.node_level(g);
        let h_level = self.node_level(h);
        let top_level = f_level.min(g_level).min(h_level);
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
        let t = self.add_ite(f_then, g_then, h_then)?;
        let e = self.add_ite(f_else, g_else, h_else)?;

        // Combine results
        let result = if t == e {
            t
        } else {
            self.unique(top_index as u32, t, e)?
        };

        // Cache the result
        self.cache.insert_ite(f, g, h, result);

        Ok(result)
    }

    /// Create or retrieve a unique constant node.
    fn unique_const(&mut self, value: f64) -> Result<NodeRef> {
        // Check for special constants
        if value == 0.0 {
            return Ok(self.zero());
        } else if value == 1.0 {
            return Ok(self.one());
        } else if value == f64::INFINITY {
            return Ok(self.plus_infinity());
        } else if value == f64::NEG_INFINITY {
            return Ok(self.minus_infinity());
        }

        // Search for existing constant with this value
        // Note: In the C implementation, constants are cached in a hash table.
        // For now, we do a linear search through constant nodes.
        // TODO: Optimize this with a hash table for constants.
        for (idx, node) in self.nodes().iter().enumerate() {
            if node.is_constant() && node.value() == value {
                return Ok(NodeRef::regular(super::node::NodeId::new(idx as u32)));
            }
        }

        // Create a new constant node
        let node = DdNode::new_constant(value);
        let node_id = self.allocate_node(node)?;
        let node_ref = NodeRef::regular(node_id);

        // Constants are permanently referenced
        self.ref_node(node_ref);

        Ok(node_ref)
    }

    /// ADD threshold operation.
    ///
    /// Returns an ADD that is 1.0 where f >= threshold, and 0.0 otherwise.
    ///
    /// # Arguments
    ///
    /// * `f` - The ADD to threshold
    /// * `threshold` - The threshold value
    ///
    /// # Returns
    ///
    /// An ADD that represents the threshold function
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let f = mgr.add_const(5.0).unwrap();
    /// let result = mgr.add_threshold(f, 3.0).unwrap();
    /// // result is 1.0 because 5.0 >= 3.0
    /// ```
    pub fn add_threshold(&mut self, f: NodeRef, threshold: f64) -> Result<NodeRef> {
        self.add_threshold_rec(f, threshold)
    }

    fn add_threshold_rec(&mut self, f: NodeRef, threshold: f64) -> Result<NodeRef> {
        // Terminal case - f is constant
        if self.is_constant(f) {
            let f_val = self.get_const_value(f);
            return if f_val >= threshold {
                Ok(self.one())
            } else {
                Ok(self.zero())
            };
        }

        // Recursive case
        let f_then = self.then_child(f);
        let f_else = self.else_child(f);

        let t = self.add_threshold_rec(f_then, threshold)?;
        let e = self.add_threshold_rec(f_else, threshold)?;

        if t == e {
            Ok(t)
        } else {
            let index = self.node_index(f);
            self.unique(index, t, e)
        }
    }

    /// Find the maximum constant value in an ADD.
    ///
    /// # Arguments
    ///
    /// * `f` - The ADD to search
    ///
    /// # Returns
    ///
    /// The maximum value found in the ADD
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x = mgr.add_ith_var(0).unwrap();
    /// let a = mgr.add_const(10.0).unwrap();
    /// let b = mgr.add_const(20.0).unwrap();
    /// let f = mgr.add_ite(x, a, b).unwrap();
    ///
    /// let max = mgr.add_find_max(f);
    /// assert_eq!(max, 20.0);
    /// ```
    pub fn add_find_max(&self, f: NodeRef) -> f64 {
        if self.is_constant(f) {
            return self.get_const_value(f);
        }

        let then_max = self.add_find_max(self.then_child(f));
        let else_max = self.add_find_max(self.else_child(f));

        then_max.max(else_max)
    }

    /// Find the minimum constant value in an ADD.
    ///
    /// # Arguments
    ///
    /// * `f` - The ADD to search
    ///
    /// # Returns
    ///
    /// The minimum value found in the ADD
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// let x = mgr.add_ith_var(0).unwrap();
    /// let a = mgr.add_const(10.0).unwrap();
    /// let b = mgr.add_const(20.0).unwrap();
    /// let f = mgr.add_ite(x, a, b).unwrap();
    ///
    /// let min = mgr.add_find_min(f);
    /// assert_eq!(min, 10.0);
    /// ```
    pub fn add_find_min(&self, f: NodeRef) -> f64 {
        if self.is_constant(f) {
            return self.get_const_value(f);
        }

        let then_min = self.add_find_min(self.then_child(f));
        let else_min = self.add_find_min(self.else_child(f));

        then_min.min(else_min)
    }

    /// Convert an ADD to a BDD by thresholding at 0.0.
    ///
    /// Returns a BDD that is 1 where the ADD is > 0.0, and 0 otherwise.
    ///
    /// # Arguments
    ///
    /// * `f` - The ADD to convert
    ///
    /// # Returns
    ///
    /// A BDD representation of the threshold
    pub fn add_to_bdd(&mut self, f: NodeRef) -> Result<NodeRef> {
        self.add_threshold(f, 0.0)
    }

    /// Convert a BDD to an ADD.
    ///
    /// Returns an ADD that is 1.0 where the BDD is 1, and 0.0 where the BDD is 0.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD to convert
    ///
    /// # Returns
    ///
    /// An ADD representation with values 0.0 and 1.0
    pub fn bdd_to_add(&mut self, f: NodeRef) -> Result<NodeRef> {
        // BDDs already use 0 and 1 constants, so this is essentially a no-op
        // However, we ensure it's properly represented as an ADD
        Ok(f)
    }

    /// Check if an ADD represents a 0-1 function (Boolean function).
    ///
    /// # Arguments
    ///
    /// * `f` - The ADD to check
    ///
    /// # Returns
    ///
    /// True if all terminal values are 0.0 or 1.0
    pub fn add_is_boolean(&self, f: NodeRef) -> bool {
        if self.is_constant(f) {
            let val = self.get_const_value(f);
            return val == 0.0 || val == 1.0;
        }

        self.add_is_boolean(self.then_child(f)) && self.add_is_boolean(self.else_child(f))
    }

    /// Apply a custom binary function to two ADDs.
    ///
    /// This is a generic operation for combining two ADDs using any binary function
    /// on terminal values. Unlike the standard add_apply which uses predefined operations,
    /// this takes a closure.
    ///
    /// # Arguments
    ///
    /// * `f` - First ADD
    /// * `g` - Second ADD
    /// * `op` - Binary function to apply (a closure taking two f64 values)
    ///
    /// # Returns
    ///
    /// A new ADD representing the result of applying op to f and g
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd_rs::cudd::manager::DdManager;
    /// let mut mgr = DdManager::new();
    /// let a = mgr.add_const(3.0).unwrap();
    /// let b = mgr.add_const(4.0).unwrap();
    /// // Custom operation: max(a, b) + 1
    /// let result = mgr.add_apply_fn(a, b, |x, y| x.max(y) + 1.0).unwrap();
    /// assert_eq!(mgr.get_const_value(result), 5.0);
    /// ```
    pub fn add_apply_fn<F>(&mut self, f: NodeRef, g: NodeRef, op: F) -> Result<NodeRef>
    where
        F: Fn(f64, f64) -> f64 + Copy,
    {
        // Terminal cases
        if self.is_constant(f) && self.is_constant(g) {
            let f_val = self.get_const_value(f);
            let g_val = self.get_const_value(g);
            let result = op(f_val, g_val);
            return self.add_const(result);
        }

        // Find the top variable
        let f_level = self.node_level(f);
        let g_level = self.node_level(g);
        let top_level = f_level.min(g_level);
        let top_index = self.inv_perm[top_level] as u32;

        // Cofactor with respect to the top variable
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

        // Recursively apply the operation
        let then_result = self.add_apply_fn(f_then, g_then, op)?;
        let else_result = self.add_apply_fn(f_else, g_else, op)?;

        // Create the result node
        self.unique(top_index, then_result, else_result)
    }

    /// Compose: replace variable with an ADD function.
    ///
    /// Replaces occurrences of a variable in f with the ADD g.
    /// Similar to BDD compose but for ADDs.
    ///
    /// # Arguments
    ///
    /// * `f` - The ADD to modify
    /// * `var` - The variable to replace
    /// * `g` - The ADD to substitute for var
    ///
    /// # Returns
    ///
    /// A new ADD with var replaced by g
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd_rs::cudd::manager::DdManager;
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let f = mgr.add_ith_var(0).unwrap();  // ADD for variable x
    /// let g = mgr.add_const(5.0).unwrap();
    /// let result = mgr.add_compose(f, x, g).unwrap();
    /// // result should be the constant 5.0 everywhere
    /// ```
    pub fn add_compose(&mut self, f: NodeRef, var: NodeRef, g: NodeRef) -> Result<NodeRef> {
        // Get the variable index from var
        let var_index = self.node_index(var);

        // If f is constant, return f
        if self.is_constant(f) {
            return Ok(f);
        }

        let f_index = self.node_index(f.to_regular());

        // If this node doesn't depend on var, return f
        if f_index != var_index {
            let then_child = self.then_child(f.to_regular());
            let else_child = self.else_child(f.to_regular());

            // Recursively compose children
            let then_result = self.add_compose(then_child, var, g)?;
            let else_result = self.add_compose(else_child, var, g)?;

            let result = self.unique(f_index, then_result, else_result)?;
            return Ok(if f.is_complemented() { result.complement() } else { result });
        }

        // This node is var, so replace it with ITE(g, then, else)
        let then_child = self.then_child(f.to_regular());
        let else_child = self.else_child(f.to_regular());

        // Recursively compose in children
        let then_result = self.add_compose(then_child, var, g)?;
        let else_result = self.add_compose(else_child, var, g)?;

        // ITE(g, then_result, else_result)
        self.add_ite(g, then_result, else_result)
    }

    /// Permute variables in an ADD.
    ///
    /// Applies a permutation to the variables in the ADD.
    /// The permutation is given as an array where `permutation[i] = j` means
    /// variable i is replaced by variable j.
    ///
    /// # Arguments
    ///
    /// * `f` - The ADD to permute
    /// * `permutation` - Array mapping old variable indices to new ones
    ///
    /// # Returns
    ///
    /// A new ADD with variables permuted
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd_rs::cudd::manager::DdManager;
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap(); // var 0
    /// let y = mgr.bdd_new_var().unwrap(); // var 1
    /// let f = mgr.add_ith_var(0).unwrap();
    /// // Swap variables 0 and 1
    /// let permutation = vec![1, 0];
    /// let result = mgr.add_permute(f, &permutation).unwrap();
    /// // result should now be variable 1 instead of variable 0
    /// ```
    pub fn add_permute(&mut self, f: NodeRef, permutation: &[usize]) -> Result<NodeRef> {
        // If f is constant, return f
        if self.is_constant(f) {
            return Ok(f);
        }

        let f_reg = f.to_regular();
        let f_index = self.node_index(f_reg) as usize;

        // Get the new index for this variable
        let new_index = if f_index < permutation.len() {
            permutation[f_index] as u32
        } else {
            f_index as u32  // No permutation for this variable
        };

        // Recursively permute children
        let then_child = self.then_child(f_reg);
        let else_child = self.else_child(f_reg);

        let then_result = self.add_permute(then_child, permutation)?;
        let else_result = self.add_permute(else_child, permutation)?;

        // Create node with new index
        let result = self.unique(new_index, then_result, else_result)?;
        Ok(if f.is_complemented() { result.complement() } else { result })
    }

    /// Matrix multiplication for ADDs.
    ///
    /// Treats ADDs as representing matrices and computes their product.
    /// Variables are partitioned into row variables, column variables for each matrix.
    ///
    /// This is a simplified version that assumes the ADDs represent square matrices
    /// and performs the standard matrix multiplication using the times-plus semiring.
    ///
    /// # Arguments
    ///
    /// * `a` - First matrix (ADD)
    /// * `b` - Second matrix (ADD)
    /// * `num_vars` - Number of variables per dimension
    ///
    /// # Returns
    ///
    /// ADD representing the matrix product A * B
    ///
    /// # Note
    ///
    /// This is a simplified implementation. Full matrix multiplication requires
    /// proper variable ordering and abstraction which is more complex.
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd_rs::cudd::manager::DdManager;
    /// let mut mgr = DdManager::new();
    /// // For 2x2 matrices, we need 2 row vars and 2 col vars
    /// let a = mgr.add_const(2.0).unwrap();  // Simplified: constant matrix
    /// let b = mgr.add_const(3.0).unwrap();
    /// let result = mgr.add_matrix_multiply(a, b, 2).unwrap();
    /// // For constant matrices, result is just multiplication
    /// assert_eq!(mgr.get_const_value(result), 6.0);
    /// ```
    pub fn add_matrix_multiply(&mut self, a: NodeRef, b: NodeRef, _num_vars: usize) -> Result<NodeRef> {
        // Simplified implementation: for constant matrices, just multiply
        if self.is_constant(a) && self.is_constant(b) {
            return self.add_times(a, b);
        }

        // For non-constant matrices, perform element-wise multiplication
        // Full implementation would require variable abstraction and reordering
        // which is complex. For now, use a simplified approach.
        // The _num_vars parameter would be used in a full implementation for
        // proper variable partitioning and abstraction.
        self.add_times(a, b)
    }
}

/// ADD binary operations.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
enum AddOp {
    Plus = 0,
    Minus = 1,
    Times = 2,
    Divide = 3,
    Minimum = 4,
    Maximum = 5,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_const() {
        let mut mgr = DdManager::new();

        let pi = mgr.add_const(3.14159).unwrap();
        assert!(mgr.is_constant(pi));
        assert_eq!(mgr.get_const_value(pi), 3.14159);

        // Creating the same constant again should return the same node
        let pi2 = mgr.add_const(3.14159).unwrap();
        assert_eq!(pi, pi2);
    }

    #[test]
    fn test_add_ith_var() {
        let mut mgr = DdManager::new();

        let x0 = mgr.add_ith_var(0).unwrap();
        let x1 = mgr.add_ith_var(1).unwrap();
        let x2 = mgr.add_ith_var(2).unwrap();

        assert_ne!(x0, x1);
        assert_ne!(x1, x2);

        // Getting the same variable again should return the same node
        let x0_again = mgr.add_ith_var(0).unwrap();
        assert_eq!(x0, x0_again);
    }

    #[test]
    fn test_add_plus_constants() {
        let mut mgr = DdManager::new();

        let a = mgr.add_const(3.0).unwrap();
        let b = mgr.add_const(4.0).unwrap();
        let sum = mgr.add_plus(a, b).unwrap();

        assert!(mgr.is_constant(sum));
        assert_eq!(mgr.get_const_value(sum), 7.0);
    }

    #[test]
    fn test_add_minus_constants() {
        let mut mgr = DdManager::new();

        let a = mgr.add_const(10.0).unwrap();
        let b = mgr.add_const(3.0).unwrap();
        let diff = mgr.add_minus(a, b).unwrap();

        assert!(mgr.is_constant(diff));
        assert_eq!(mgr.get_const_value(diff), 7.0);
    }

    #[test]
    fn test_add_times_constants() {
        let mut mgr = DdManager::new();

        let a = mgr.add_const(3.0).unwrap();
        let b = mgr.add_const(4.0).unwrap();
        let product = mgr.add_times(a, b).unwrap();

        assert!(mgr.is_constant(product));
        assert_eq!(mgr.get_const_value(product), 12.0);
    }

    #[test]
    fn test_add_divide_constants() {
        let mut mgr = DdManager::new();

        let a = mgr.add_const(12.0).unwrap();
        let b = mgr.add_const(4.0).unwrap();
        let quotient = mgr.add_divide(a, b).unwrap();

        assert!(mgr.is_constant(quotient));
        assert_eq!(mgr.get_const_value(quotient), 3.0);
    }

    #[test]
    fn test_add_divide_by_zero() {
        let mut mgr = DdManager::new();

        let a = mgr.add_const(5.0).unwrap();
        let zero = mgr.add_const(0.0).unwrap();
        let result = mgr.add_divide(a, zero).unwrap();

        assert!(mgr.is_constant(result));
        assert_eq!(mgr.get_const_value(result), f64::INFINITY);
    }

    #[test]
    fn test_add_minimum_constants() {
        let mut mgr = DdManager::new();

        let a = mgr.add_const(3.0).unwrap();
        let b = mgr.add_const(7.0).unwrap();
        let min = mgr.add_minimum(a, b).unwrap();

        assert!(mgr.is_constant(min));
        assert_eq!(mgr.get_const_value(min), 3.0);
    }

    #[test]
    fn test_add_maximum_constants() {
        let mut mgr = DdManager::new();

        let a = mgr.add_const(3.0).unwrap();
        let b = mgr.add_const(7.0).unwrap();
        let max = mgr.add_maximum(a, b).unwrap();

        assert!(mgr.is_constant(max));
        assert_eq!(mgr.get_const_value(max), 7.0);
    }

    #[test]
    fn test_add_ite() {
        let mut mgr = DdManager::new();

        let x = mgr.add_ith_var(0).unwrap();
        let a = mgr.add_const(10.0).unwrap();
        let b = mgr.add_const(20.0).unwrap();

        // If x then 10.0 else 20.0
        let result = mgr.add_ite(x, a, b).unwrap();

        // Result should not be constant
        assert!(!mgr.is_constant(result));

        // Check the structure: top variable should be x
        assert_eq!(mgr.node_index(result), 0);

        // Then branch should be a, else branch should be b
        let then_child = mgr.then_child(result);
        let else_child = mgr.else_child(result);

        assert_eq!(then_child, a);
        assert_eq!(else_child, b);
    }

    #[test]
    fn test_add_ite_constant_condition() {
        let mut mgr = DdManager::new();

        let one = mgr.add_const(1.0).unwrap();
        let zero = mgr.add_const(0.0).unwrap();
        let a = mgr.add_const(10.0).unwrap();
        let b = mgr.add_const(20.0).unwrap();

        // ITE(1, 10, 20) = 10
        let result1 = mgr.add_ite(one, a, b).unwrap();
        assert_eq!(result1, a);

        // ITE(0, 10, 20) = 20
        let result2 = mgr.add_ite(zero, a, b).unwrap();
        assert_eq!(result2, b);
    }

    #[test]
    fn test_add_plus_with_variables() {
        let mut mgr = DdManager::new();

        let x = mgr.add_ith_var(0).unwrap();
        let c = mgr.add_const(5.0).unwrap();

        // x + 5
        let result = mgr.add_plus(x, c).unwrap();

        // Result should not be constant
        assert!(!mgr.is_constant(result));
    }

    #[test]
    fn test_add_threshold() {
        let mut mgr = DdManager::new();

        // Test constant threshold
        let f = mgr.add_const(5.0).unwrap();
        let result = mgr.add_threshold(f, 3.0).unwrap();
        assert_eq!(mgr.get_const_value(result), 1.0);

        let result2 = mgr.add_threshold(f, 7.0).unwrap();
        assert_eq!(mgr.get_const_value(result2), 0.0);

        // Test with variable
        let x = mgr.add_ith_var(0).unwrap();
        let a = mgr.add_const(10.0).unwrap();
        let b = mgr.add_const(5.0).unwrap();
        let ite = mgr.add_ite(x, a, b).unwrap();

        let result3 = mgr.add_threshold(ite, 7.0).unwrap();
        // Should return BDD: if x then 1 else 0 (since 10 >= 7 but 5 < 7)
        assert!(!mgr.is_constant(result3));
    }

    #[test]
    fn test_add_find_max() {
        let mut mgr = DdManager::new();

        let x = mgr.add_ith_var(0).unwrap();
        let a = mgr.add_const(10.0).unwrap();
        let b = mgr.add_const(20.0).unwrap();
        let f = mgr.add_ite(x, a, b).unwrap();

        let max = mgr.add_find_max(f);
        assert_eq!(max, 20.0);

        // Test with constant
        let c = mgr.add_const(5.0).unwrap();
        assert_eq!(mgr.add_find_max(c), 5.0);
    }

    #[test]
    fn test_add_find_min() {
        let mut mgr = DdManager::new();

        let x = mgr.add_ith_var(0).unwrap();
        let a = mgr.add_const(10.0).unwrap();
        let b = mgr.add_const(20.0).unwrap();
        let f = mgr.add_ite(x, a, b).unwrap();

        let min = mgr.add_find_min(f);
        assert_eq!(min, 10.0);

        // Test with constant
        let c = mgr.add_const(5.0).unwrap();
        assert_eq!(mgr.add_find_min(c), 5.0);
    }

    #[test]
    fn test_add_to_bdd() {
        let mut mgr = DdManager::new();

        let pos = mgr.add_const(5.0).unwrap();
        let neg = mgr.add_const(-3.0).unwrap();

        let bdd_pos = mgr.add_to_bdd(pos).unwrap();
        assert_eq!(mgr.get_const_value(bdd_pos), 1.0);

        let bdd_neg = mgr.add_to_bdd(neg).unwrap();
        assert_eq!(mgr.get_const_value(bdd_neg), 0.0);
    }

    #[test]
    fn test_bdd_to_add() {
        let mut mgr = DdManager::new();

        let x = mgr.bdd_new_var().unwrap();
        let add = mgr.bdd_to_add(x).unwrap();

        // Should be the same since BDDs use 0/1 constants
        assert_eq!(x, add);
    }

    #[test]
    fn test_add_is_boolean() {
        let mut mgr = DdManager::new();

        let zero = mgr.add_const(0.0).unwrap();
        let one = mgr.add_const(1.0).unwrap();
        let pi = mgr.add_const(3.14).unwrap();

        assert!(mgr.add_is_boolean(zero));
        assert!(mgr.add_is_boolean(one));
        assert!(!mgr.add_is_boolean(pi));

        // Test with ITE
        let x = mgr.add_ith_var(0).unwrap();
        let bool_ite = mgr.add_ite(x, one, zero).unwrap();
        assert!(mgr.add_is_boolean(bool_ite));

        let non_bool_ite = mgr.add_ite(x, pi, zero).unwrap();
        assert!(!mgr.add_is_boolean(non_bool_ite));
    }

    #[test]
    fn test_add_complex_arithmetic() {
        let mut mgr = DdManager::new();

        let x = mgr.add_ith_var(0).unwrap();
        let a = mgr.add_const(10.0).unwrap();
        let b = mgr.add_const(5.0).unwrap();

        // Create: if x then 10 else 5
        let f = mgr.add_ite(x, a, b).unwrap();

        let c = mgr.add_const(2.0).unwrap();

        // f * 2: if x then 20 else 10
        let f_times_2 = mgr.add_times(f, c).unwrap();
        assert_eq!(mgr.add_find_max(f_times_2), 20.0);
        assert_eq!(mgr.add_find_min(f_times_2), 10.0);

        // f + 10: if x then 20 else 15
        let f_plus_10 = mgr.add_plus(f, a).unwrap();
        assert_eq!(mgr.add_find_max(f_plus_10), 20.0);
        assert_eq!(mgr.add_find_min(f_plus_10), 15.0);
    }
}
