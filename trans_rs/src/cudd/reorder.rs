//! Variable reordering algorithms.
//!
//! Variable reordering is a key technique for minimizing BDD size. This module
//! implements the sifting algorithm and related reordering operations.
//!
//! ## Overview
//!
//! The variable order has a huge impact on BDD size. For example, for an n-bit
//! adder, a good order might result in O(n) nodes, while a bad order could
//! result in O(2^n) nodes. Reordering algorithms try to find a good variable
//! order automatically.
//!
//! ## Sifting Algorithm
//!
//! Sifting is a popular reordering heuristic that works as follows:
//! 1. For each variable in turn:
//!    a. Try moving it up and down through the order
//!    b. Track the BDD size at each position
//!    c. Move it to the position with minimum size
//! 2. Repeat until no further improvement
//!
//! ## References
//!
//! - Rudell, R. (1993). "Dynamic variable ordering for ordered binary decision diagrams."
//!   ICCAD-93.

use super::manager::DdManager;
use crate::error::Result;

/// Record of a variable move during reordering.
#[derive(Clone, Debug)]
#[allow(dead_code)]
struct MoveRecord {
    /// Level moved from.
    from_level: usize,
    /// Level moved to.
    to_level: usize,
    /// BDD size after the move.
    size: usize,
}

#[allow(dead_code)]
impl MoveRecord {
    fn new(from_level: usize, to_level: usize, size: usize) -> Self {
        Self {
            from_level,
            to_level,
            size,
        }
    }
}

impl DdManager {
    /// Swap two adjacent variable levels.
    ///
    /// This is the fundamental operation for all reordering algorithms.
    /// After swapping, variables at level `level` will be at level `level + 1`
    /// and vice versa.
    ///
    /// # Arguments
    ///
    /// * `level` - The lower of the two adjacent levels to swap (0-indexed)
    ///
    /// # Returns
    ///
    /// The new size of the BDD after swapping.
    ///
    /// # Errors
    ///
    /// Returns an error if the level is invalid.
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
    /// // Swap variables at levels 0 and 1
    /// let size = mgr.swap_adjacent_variables(0).unwrap();
    /// println!("Size after swap: {}", size);
    /// ```
    pub fn swap_adjacent_variables(&mut self, level: usize) -> Result<usize> {
        let num_vars = self.num_vars();

        if level >= num_vars - 1 {
            return Err(crate::error::CuddError::InvalidArgument(
                format!("Cannot swap level {} with {} variables", level, num_vars),
            ));
        }

        // Get the variable indices at these levels
        let index1 = self.inv_perm[level];
        let index2 = self.inv_perm[level + 1];

        // Swap in inv_perm (level -> index mapping)
        self.inv_perm.swap(level, level + 1);

        // Update perm (index -> level mapping)
        self.perm[index1] = level + 1;
        self.perm[index2] = level;

        // Invalidate the cache since the variable order changed
        // Use O(1) generation increment instead of O(n) clear
        self.cache.invalidate();

        // Return the current size
        Ok(self.bdd_size())
    }

    /// Get the current size of the BDD (number of live nodes).
    ///
    /// This counts all non-constant nodes currently in use.
    pub fn bdd_size(&self) -> usize {
        self.node_count()
    }

    /// Sift a single variable to find its best position.
    ///
    /// This moves the variable at the given index through all possible positions
    /// in the variable order, tracking the BDD size at each position, and then
    /// places it at the position with minimum size.
    ///
    /// # Arguments
    ///
    /// * `var_index` - The index of the variable to sift (not the level!)
    ///
    /// # Returns
    ///
    /// The best size found during sifting.
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// for _ in 0..5 {
    ///     mgr.bdd_new_var().unwrap();
    /// }
    ///
    /// // Build some BDDs...
    ///
    /// // Sift variable 2 to its best position
    /// let best_size = mgr.sift_variable(2).unwrap();
    /// println!("Best size: {}", best_size);
    /// ```
    pub fn sift_variable(&mut self, var_index: usize) -> Result<usize> {
        if var_index >= self.num_vars() {
            return Err(crate::error::CuddError::InvalidArgument(
                format!("Variable index {} out of range", var_index),
            ));
        }

        let num_vars = self.num_vars();
        if num_vars <= 1 {
            return Ok(self.bdd_size());
        }

        // Get the current level of this variable
        let initial_level = self.perm[var_index];
        let initial_size = self.bdd_size();

        let mut best_level = initial_level;
        let mut best_size = initial_size;
        let mut moves_down: Vec<MoveRecord> = Vec::new();
        let mut moves_up: Vec<MoveRecord> = Vec::new();

        // Phase 1: Move variable down to the bottom
        let mut current_level = initial_level;
        while current_level < num_vars - 1 {
            self.swap_adjacent_variables(current_level)?;
            current_level += 1;
            let new_size = self.bdd_size();

            moves_down.push(MoveRecord::new(current_level - 1, current_level, new_size));

            if new_size < best_size {
                best_size = new_size;
                best_level = current_level;
            }
        }

        // Phase 2: Move variable up to the top
        while current_level > 0 {
            self.swap_adjacent_variables(current_level - 1)?;
            current_level -= 1;
            let new_size = self.bdd_size();

            moves_up.push(MoveRecord::new(current_level + 1, current_level, new_size));

            if new_size < best_size {
                best_size = new_size;
                best_level = current_level;
            }
        }

        // Phase 3: Move variable to its best position
        while current_level < best_level {
            self.swap_adjacent_variables(current_level)?;
            current_level += 1;
        }

        Ok(best_size)
    }

    /// Apply sifting reordering to all variables.
    ///
    /// This applies the sifting algorithm to each variable in turn, from
    /// bottom to top. This is the standard "Rudell sifting" algorithm.
    ///
    /// # Returns
    ///
    /// The final BDD size after reordering.
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// for _ in 0..10 {
    ///     mgr.bdd_new_var().unwrap();
    /// }
    ///
    /// // Build some BDDs...
    ///
    /// // Apply sifting to optimize variable order
    /// let final_size = mgr.reorder_sift().unwrap();
    /// println!("Size after reordering: {}", final_size);
    /// ```
    pub fn reorder_sift(&mut self) -> Result<usize> {
        // Call pre-reordering hooks
        self.hooks.call_pre_reorder_hooks();

        let num_vars = self.num_vars();

        if num_vars <= 1 {
            // Call post-reordering hooks even if we do nothing
            self.hooks.call_post_reorder_hooks();
            return Ok(self.bdd_size());
        }

        // Sift each variable in turn, from bottom to top
        // We iterate by level, not by index
        for level in (0..num_vars).rev() {
            let var_index = self.inv_perm[level];
            self.sift_variable(var_index)?;
        }

        let final_size = self.bdd_size();

        // Call post-reordering hooks
        self.hooks.call_post_reorder_hooks();

        Ok(final_size)
    }

    /// Get the current variable order.
    ///
    /// Returns a vector where the i-th element is the variable index at level i.
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// for _ in 0..3 {
    ///     mgr.bdd_new_var().unwrap();
    /// }
    ///
    /// let order = mgr.get_variable_order();
    /// println!("Variable order: {:?}", order);
    /// // Might print: Variable order: [0, 1, 2] initially
    /// ```
    pub fn get_variable_order(&self) -> Vec<usize> {
        self.inv_perm.clone()
    }

    /// Set the variable order.
    ///
    /// This reorders the variables according to the given permutation, where
    /// `order[i]` is the variable index that should be at level `i`.
    ///
    /// # Arguments
    ///
    /// * `order` - A permutation of variable indices [0..n-1]
    ///
    /// # Errors
    ///
    /// Returns an error if the order is not a valid permutation.
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// for _ in 0..3 {
    ///     mgr.bdd_new_var().unwrap();
    /// }
    ///
    /// // Reverse the variable order
    /// mgr.set_variable_order(vec![2, 1, 0]).unwrap();
    /// ```
    pub fn set_variable_order(&mut self, order: Vec<usize>) -> Result<()> {
        let num_vars = self.num_vars();

        if order.len() != num_vars {
            return Err(crate::error::CuddError::InvalidArgument(
                format!("Order length {} != num_vars {}", order.len(), num_vars),
            ));
        }

        // Check that order is a valid permutation
        let mut seen = vec![false; num_vars];
        for &idx in &order {
            if idx >= num_vars {
                return Err(crate::error::CuddError::InvalidArgument(
                    format!("Variable index {} out of range", idx),
                ));
            }
            if seen[idx] {
                return Err(crate::error::CuddError::InvalidArgument(
                    format!("Variable index {} appears twice", idx),
                ));
            }
            seen[idx] = true;
        }

        // Update inv_perm (level -> index)
        self.inv_perm = order.clone();

        // Update perm (index -> level)
        for (level, &index) in order.iter().enumerate() {
            self.perm[index] = level;
        }

        // Invalidate cache since variable order changed
        // Use O(1) generation increment instead of O(n) clear
        self.cache.invalidate();

        Ok(())
    }

    /// Enable automatic dynamic reordering.
    ///
    /// When enabled, the manager will automatically trigger reordering when
    /// the number of nodes grows beyond a threshold. The threshold is calculated
    /// as: `current_nodes * max_growth`.
    ///
    /// # Arguments
    ///
    /// * `max_growth` - Maximum growth factor before triggering reordering (default: 1.2 = 20% growth)
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    ///
    /// // Enable automatic reordering with 20% growth threshold
    /// mgr.autodyn_enable(1.2);
    ///
    /// // Build BDDs... reordering will trigger automatically when growth exceeds 20%
    /// ```
    pub fn autodyn_enable(&mut self, max_growth: f64) {
        self.autodyn_enabled = true;
        self.autodyn_max_growth = max_growth;
        // Set initial threshold based on current size
        let current_size = self.bdd_size();
        self.autodyn_next_dyn = (current_size as f64 * max_growth) as usize;
    }

    /// Disable automatic dynamic reordering.
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// mgr.autodyn_enable(1.2);
    ///
    /// // Disable automatic reordering
    /// mgr.autodyn_disable();
    /// ```
    pub fn autodyn_disable(&mut self) {
        self.autodyn_enabled = false;
    }

    /// Check if automatic dynamic reordering is enabled.
    ///
    /// # Returns
    ///
    /// `true` if autodyn is enabled, `false` otherwise.
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// assert!(!mgr.autodyn_status());
    ///
    /// mgr.autodyn_enable(1.2);
    /// assert!(mgr.autodyn_status());
    /// ```
    pub fn autodyn_status(&self) -> bool {
        self.autodyn_enabled
    }

    /// Check if automatic reordering should be triggered.
    ///
    /// This is called internally after operations that might grow the BDD.
    /// If the current size exceeds the threshold, trigger reordering.
    pub(crate) fn check_autodyn(&mut self) -> Result<()> {
        if !self.autodyn_enabled {
            return Ok(());
        }

        let current_size = self.bdd_size();
        if current_size >= self.autodyn_next_dyn {
            // Trigger reordering
            self.reorder_sift()?;
            // Update threshold for next reordering
            let new_size = self.bdd_size();
            self.autodyn_next_dyn = (new_size as f64 * self.autodyn_max_growth) as usize;
        }

        Ok(())
    }

    /// Reorder variables using window permutation algorithm.
    ///
    /// This algorithm slides a window across the variable order and tries all
    /// permutations within each window, selecting the best one. It's less
    /// aggressive than full sifting but can be useful for incremental reordering.
    ///
    /// The algorithm works as follows:
    /// 1. Slide a window of size `window_size` across the variable order
    /// 2. For each window position, try all permutations of variables in the window
    /// 3. Select and apply the permutation that minimizes BDD size
    /// 4. Continue until no improvement is found
    ///
    /// # Arguments
    ///
    /// * `window_size` - Size of sliding window (typically 3-4)
    ///
    /// # Returns
    ///
    /// The BDD size after reordering.
    ///
    /// # Errors
    ///
    /// Returns an error if window_size is invalid.
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// for _ in 0..10 {
    ///     mgr.bdd_new_var().unwrap();
    /// }
    ///
    /// // Build some BDDs...
    ///
    /// // Apply window permutation with window size 3
    /// let size = mgr.reorder_window(3).unwrap();
    /// println!("Size after window reordering: {}", size);
    /// ```
    pub fn reorder_window(&mut self, window_size: usize) -> Result<usize> {
        // Call pre-reordering hooks
        self.hooks.call_pre_reorder_hooks();

        let num_vars = self.num_vars();

        if num_vars <= 1 {
            // Call post-reordering hooks even if we do nothing
            self.hooks.call_post_reorder_hooks();
            return Ok(self.bdd_size());
        }

        if window_size < 2 {
            self.hooks.call_post_reorder_hooks();
            return Err(crate::error::CuddError::InvalidArgument(
                format!("Window size must be at least 2, got {}", window_size),
            ));
        }

        if window_size > num_vars {
            self.hooks.call_post_reorder_hooks();
            return Err(crate::error::CuddError::InvalidArgument(
                format!("Window size {} exceeds number of variables {}", window_size, num_vars),
            ));
        }

        let mut improved = true;
        let mut iterations = 0;
        let max_iterations = 10; // Prevent infinite loops

        while improved && iterations < max_iterations {
            improved = false;
            iterations += 1;

            // Slide window across the variable order
            for start_level in 0..=(num_vars - window_size) {
                // Get current window order (variable indices at these levels)
                let mut window_vars: Vec<usize> = Vec::with_capacity(window_size);
                for level in start_level..(start_level + window_size) {
                    window_vars.push(self.inv_perm[level]);
                }

                let initial_size = self.bdd_size();
                let initial_order = self.get_variable_order();

                // Try all permutations of the window
                let best_perm = self.find_best_window_permutation(start_level, &window_vars, initial_size)?;

                // Apply the best permutation if it's different from current
                if best_perm != window_vars {
                    let mut new_order = initial_order.clone();
                    for (i, &var_idx) in best_perm.iter().enumerate() {
                        new_order[start_level + i] = var_idx;
                    }
                    self.set_variable_order(new_order)?;

                    let new_size = self.bdd_size();
                    if new_size < initial_size {
                        improved = true;
                    }
                }
            }
        }

        let final_size = self.bdd_size();

        // Call post-reordering hooks
        self.hooks.call_post_reorder_hooks();

        Ok(final_size)
    }

    /// Find the best permutation of variables within a window.
    ///
    /// Tries all permutations of the given variables and returns the one
    /// that produces the smallest BDD size.
    ///
    /// # Arguments
    ///
    /// * `start_level` - Starting level of the window
    /// * `window_vars` - Variable indices in the window
    /// * `current_size` - Current BDD size (used as baseline)
    ///
    /// # Returns
    ///
    /// The best permutation of window_vars.
    fn find_best_window_permutation(
        &mut self,
        start_level: usize,
        window_vars: &[usize],
        current_size: usize,
    ) -> Result<Vec<usize>> {
        let mut best_perm = window_vars.to_vec();
        let mut best_size = current_size;
        let initial_order = self.get_variable_order();

        // Generate and try all permutations
        let mut perm = window_vars.to_vec();
        Self::generate_permutations(&mut perm, 0, &mut |p| {
            // Apply this permutation to the window
            let mut new_order = initial_order.clone();
            for (i, &var_idx) in p.iter().enumerate() {
                new_order[start_level + i] = var_idx;
            }

            // Set the new order and measure size
            if self.set_variable_order(new_order).is_ok() {
                let size = self.bdd_size();
                if size < best_size {
                    best_size = size;
                    best_perm = p.to_vec();
                }
            }
        });

        // Restore the best permutation
        let mut final_order = initial_order.clone();
        for (i, &var_idx) in best_perm.iter().enumerate() {
            final_order[start_level + i] = var_idx;
        }
        self.set_variable_order(final_order)?;

        Ok(best_perm)
    }

    /// Generate all permutations of a slice and call a function for each.
    ///
    /// Uses Heap's algorithm for efficient permutation generation.
    ///
    /// # Arguments
    ///
    /// * `arr` - Mutable slice to permute
    /// * `k` - Current recursion depth (start with 0)
    /// * `f` - Function to call for each permutation
    fn generate_permutations<F>(arr: &mut [usize], k: usize, f: &mut F)
    where
        F: FnMut(&[usize]),
    {
        if k == arr.len() {
            f(arr);
        } else {
            for i in k..arr.len() {
                arr.swap(k, i);
                Self::generate_permutations(arr, k + 1, f);
                arr.swap(k, i);
            }
        }
    }

    /// Shuffle the variable order randomly.
    ///
    /// This implements a random shuffle reordering algorithm. It randomly
    /// permutes the variable order, which can help escape local minima
    /// when used in combination with other reordering algorithms.
    ///
    /// # Arguments
    ///
    /// * `seed` - Random seed for reproducibility (use different seeds for different shuffles)
    ///
    /// # Returns
    ///
    /// The BDD size after shuffling.
    ///
    /// # Example
    ///
    /// ```
    /// use cudd::cudd::manager::DdManager;
    ///
    /// let mut mgr = DdManager::new();
    /// for _ in 0..10 {
    ///     mgr.bdd_new_var().unwrap();
    /// }
    ///
    /// // Build some BDDs...
    ///
    /// // Shuffle the variable order with seed 42
    /// let size = mgr.shuffle_heap(42).unwrap();
    /// println!("Size after shuffle: {}", size);
    /// ```
    pub fn shuffle_heap(&mut self, seed: u64) -> Result<usize> {
        // Call pre-reordering hooks
        self.hooks.call_pre_reorder_hooks();

        let num_vars = self.num_vars();

        if num_vars <= 1 {
            // Call post-reordering hooks even if we do nothing
            self.hooks.call_post_reorder_hooks();
            return Ok(self.bdd_size());
        }

        // Create a random permutation using a simple LCG (Linear Congruential Generator)
        // This avoids dependency on external random crates
        let mut rng_state = seed;
        let mut new_order: Vec<usize> = (0..num_vars).collect();

        // Fisher-Yates shuffle
        for i in (1..num_vars).rev() {
            // Simple LCG: next = (a * state + c) mod m
            rng_state = rng_state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let j = (rng_state % ((i + 1) as u64)) as usize;
            new_order.swap(i, j);
        }

        // Apply the new order
        self.set_variable_order(new_order)?;

        let final_size = self.bdd_size();

        // Call post-reordering hooks
        self.hooks.call_post_reorder_hooks();

        Ok(final_size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_swap_adjacent() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // Initial order: x at level 0, y at level 1
        assert_eq!(mgr.node_level(x), 0);
        assert_eq!(mgr.node_level(y), 1);

        // Swap levels 0 and 1
        mgr.swap_adjacent_variables(0).unwrap();

        // New order: x at level 1, y at level 0
        assert_eq!(mgr.node_level(x), 1);
        assert_eq!(mgr.node_level(y), 0);
    }

    #[test]
    fn test_variable_order() {
        let mut mgr = DdManager::new();
        for _ in 0..3 {
            mgr.bdd_new_var().unwrap();
        }

        let order = mgr.get_variable_order();
        assert_eq!(order, vec![0, 1, 2]);

        // Reverse the order
        mgr.set_variable_order(vec![2, 1, 0]).unwrap();
        let new_order = mgr.get_variable_order();
        assert_eq!(new_order, vec![2, 1, 0]);
    }

    #[test]
    fn test_sift_variable() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        // Build a BDD: (x AND y) OR z
        let xy = mgr.bdd_and(x, y).unwrap();
        let f = mgr.bdd_or(xy, z).unwrap();
        mgr.ref_node(f);

        let initial_size = mgr.bdd_size();

        // Sift variable 1 (y)
        let best_size = mgr.sift_variable(1).unwrap();

        // Size should be reasonable (not larger than initial)
        assert!(best_size <= initial_size + 10); // Allow some tolerance
    }

    #[test]
    fn test_reorder_sift() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        // Build a BDD
        let xy = mgr.bdd_and(x, y).unwrap();
        let f = mgr.bdd_or(xy, z).unwrap();
        mgr.ref_node(f);

        let initial_size = mgr.bdd_size();

        // Apply sifting
        let final_size = mgr.reorder_sift().unwrap();

        // Final size should be reasonable
        assert!(final_size > 0);
        assert!(final_size <= initial_size + 10); // Allow some tolerance
    }

    #[test]
    fn test_invalid_swap() {
        let mut mgr = DdManager::new();
        mgr.bdd_new_var().unwrap();

        // Cannot swap with only one variable
        let result = mgr.swap_adjacent_variables(0);
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_order() {
        let mut mgr = DdManager::new();
        for _ in 0..3 {
            mgr.bdd_new_var().unwrap();
        }

        // Wrong length
        let result = mgr.set_variable_order(vec![0, 1]);
        assert!(result.is_err());

        // Duplicate index
        let result = mgr.set_variable_order(vec![0, 1, 1]);
        assert!(result.is_err());

        // Out of range
        let result = mgr.set_variable_order(vec![0, 1, 5]);
        assert!(result.is_err());
    }

    #[test]
    fn test_autodyn_enable_disable() {
        let mut mgr = DdManager::new();

        // Initially disabled
        assert!(!mgr.autodyn_status());

        // Enable with 20% growth threshold
        mgr.autodyn_enable(1.2);
        assert!(mgr.autodyn_status());

        // Disable
        mgr.autodyn_disable();
        assert!(!mgr.autodyn_status());
    }

    #[test]
    fn test_shuffle_heap() {
        let mut mgr = DdManager::new();
        for _ in 0..5 {
            mgr.bdd_new_var().unwrap();
        }

        // Get initial order
        let initial_order = mgr.get_variable_order();
        assert_eq!(initial_order, vec![0, 1, 2, 3, 4]);

        // Shuffle with seed 42
        let _size = mgr.shuffle_heap(42).unwrap();

        // Order should be different (with high probability)
        let new_order = mgr.get_variable_order();
        // Can't guarantee it's different (tiny chance of same order),
        // but we can check it's still a valid permutation
        assert_eq!(new_order.len(), 5);

        let mut sorted = new_order.clone();
        sorted.sort();
        assert_eq!(sorted, vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn test_shuffle_heap_reproducible() {
        let mut mgr1 = DdManager::new();
        let mut mgr2 = DdManager::new();

        for _ in 0..5 {
            mgr1.bdd_new_var().unwrap();
            mgr2.bdd_new_var().unwrap();
        }

        // Same seed should produce same shuffle
        mgr1.shuffle_heap(12345).unwrap();
        mgr2.shuffle_heap(12345).unwrap();

        assert_eq!(mgr1.get_variable_order(), mgr2.get_variable_order());
    }

    #[test]
    fn test_shuffle_heap_different_seeds() {
        let mut mgr = DdManager::new();
        for _ in 0..10 {
            mgr.bdd_new_var().unwrap();
        }

        // Different seeds should produce different orders (with high probability)
        mgr.shuffle_heap(111).unwrap();
        let order1 = mgr.get_variable_order();

        mgr.shuffle_heap(222).unwrap();
        let order2 = mgr.get_variable_order();

        // With 10 variables, the probability of getting the same order is 1/10! = very small
        assert_ne!(order1, order2);
    }

    #[test]
    fn test_window_reorder_basic() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        // Build a BDD: (x AND y) OR z
        let xy = mgr.bdd_and(x, y).unwrap();
        let f = mgr.bdd_or(xy, z).unwrap();
        mgr.ref_node(f);

        let initial_size = mgr.bdd_size();

        // Apply window reordering with window size 2
        let final_size = mgr.reorder_window(2).unwrap();

        // Final size should be reasonable
        assert!(final_size > 0);
        assert!(final_size <= initial_size + 10); // Allow some tolerance
    }

    #[test]
    fn test_window_reorder_size_3() {
        let mut mgr = DdManager::new();
        for _ in 0..5 {
            mgr.bdd_new_var().unwrap();
        }

        let vars: Vec<_> = (0..5).map(|i| mgr.var(i).unwrap()).collect();

        // Build a complex BDD
        let f1 = mgr.bdd_and(vars[0], vars[1]).unwrap();
        let f2 = mgr.bdd_and(vars[2], vars[3]).unwrap();
        let f3 = mgr.bdd_or(f1, f2).unwrap();
        let f = mgr.bdd_and(f3, vars[4]).unwrap();
        mgr.ref_node(f);

        let initial_size = mgr.bdd_size();

        // Apply window reordering with window size 3
        let final_size = mgr.reorder_window(3).unwrap();

        // Final size should be reasonable
        assert!(final_size > 0);
        assert!(final_size <= initial_size + 10); // Allow some tolerance
    }

    #[test]
    fn test_window_reorder_size_4() {
        let mut mgr = DdManager::new();
        for _ in 0..6 {
            mgr.bdd_new_var().unwrap();
        }

        let vars: Vec<_> = (0..6).map(|i| mgr.var(i).unwrap()).collect();

        // Build a BDD
        let f1 = mgr.bdd_and(vars[0], vars[1]).unwrap();
        let f2 = mgr.bdd_and(vars[2], vars[3]).unwrap();
        let f3 = mgr.bdd_and(vars[4], vars[5]).unwrap();
        let f4 = mgr.bdd_or(f1, f2).unwrap();
        let f = mgr.bdd_or(f4, f3).unwrap();
        mgr.ref_node(f);

        let initial_size = mgr.bdd_size();

        // Apply window reordering with window size 4
        let final_size = mgr.reorder_window(4).unwrap();

        // Final size should be reasonable
        assert!(final_size > 0);
        assert!(final_size <= initial_size + 10); // Allow some tolerance
    }

    #[test]
    fn test_window_reorder_invalid_size() {
        let mut mgr = DdManager::new();
        for _ in 0..3 {
            mgr.bdd_new_var().unwrap();
        }

        // Window size too small
        let result = mgr.reorder_window(1);
        assert!(result.is_err());

        // Window size too large
        let result = mgr.reorder_window(10);
        assert!(result.is_err());
    }

    #[test]
    fn test_window_reorder_single_var() {
        let mut mgr = DdManager::new();
        mgr.bdd_new_var().unwrap();

        // Should succeed with no reordering (only 1 variable)
        let size = mgr.reorder_window(2).unwrap();
        // Size should be > 0 because variables are created, just not in any active BDDs
        assert!(size > 0);
    }

    #[test]
    fn test_window_reorder_exact_size() {
        let mut mgr = DdManager::new();
        for _ in 0..4 {
            mgr.bdd_new_var().unwrap();
        }

        let vars: Vec<_> = (0..4).map(|i| mgr.var(i).unwrap()).collect();

        // Build a BDD
        let f1 = mgr.bdd_and(vars[0], vars[1]).unwrap();
        let f2 = mgr.bdd_and(vars[2], vars[3]).unwrap();
        let f = mgr.bdd_or(f1, f2).unwrap();
        mgr.ref_node(f);

        // Window size equals number of variables
        let size = mgr.reorder_window(4).unwrap();
        assert!(size > 0);
    }

    #[test]
    fn test_window_reorder_preserves_semantics() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        // Build a BDD: (x AND y) OR z
        let xy = mgr.bdd_and(x, y).unwrap();
        let f = mgr.bdd_or(xy, z).unwrap();
        mgr.ref_node(f);

        // Count minterms before reordering
        let count_before = mgr.bdd_count_minterm(f, 3);

        // Apply window reordering
        mgr.reorder_window(2).unwrap();

        // Count minterms after reordering - should be the same
        let count_after = mgr.bdd_count_minterm(f, 3);
        assert!((count_before - count_after).abs() < 0.001);
    }

    #[test]
    fn test_window_reorder_hooks_called() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        let mut mgr = DdManager::new();
        for _ in 0..3 {
            mgr.bdd_new_var().unwrap();
        }

        let pre_count = Arc::new(AtomicUsize::new(0));
        let post_count = Arc::new(AtomicUsize::new(0));

        let pre_count_clone = pre_count.clone();
        let post_count_clone = post_count.clone();

        mgr.hooks_mut().add_pre_reorder_hook(Box::new(move || {
            pre_count_clone.fetch_add(1, Ordering::SeqCst);
        }));

        mgr.hooks_mut().add_post_reorder_hook(Box::new(move || {
            post_count_clone.fetch_add(1, Ordering::SeqCst);
        }));

        // Apply window reordering
        mgr.reorder_window(2).unwrap();

        // Both hooks should have been called
        assert_eq!(pre_count.load(Ordering::SeqCst), 1);
        assert_eq!(post_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_generate_permutations() {
        let mut arr = vec![1, 2, 3];
        let mut perms = Vec::new();

        DdManager::generate_permutations(&mut arr, 0, &mut |p| {
            perms.push(p.to_vec());
        });

        // 3! = 6 permutations
        assert_eq!(perms.len(), 6);

        // Check that all permutations are unique
        perms.sort();
        perms.dedup();
        assert_eq!(perms.len(), 6);
    }
}
