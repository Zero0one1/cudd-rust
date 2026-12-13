//! Exact variable reordering (port of `cuddExact.c`).
//!
//! Dynamic programming over subsets of variables (Friedman and Supowit, with
//! the lower bounds and symmetry pruning of Jeong, Kim and Somenzi). The
//! orders of the subsets are rows of `DdHalfWord` (`u32`) entries.

use super::cudd_h::*;
use super::cudd_int::*;

/// Port of `getMaxBinomial`: returns the maximum value of `binomial(n,k)`
/// for `0 <= k <= n`.
///
/// The maximum value occurs for `k = n/2` when `n` is even, or `k =
/// (n-1)/2` when `n` is odd. The algorithm avoids intermediate overflow
/// problems. It is based on the identity `binomial(n,k) = n/k *
/// binomial(n-1,k-1)`. Returns -1 for `n < 0` or `n > 33`.
#[doc(alias = "getMaxBinomial")]
fn get_max_binomial(n: i32) -> i32 {
    if !(0..=33).contains(&n) {
        return -1; /* error */
    }
    if n < 2 {
        return 1;
    }
    let mut result = ((n + 3) / 2) as f64;
    let mut i = result + 1.0;
    let mut j = 2.0;
    while i <= n as f64 {
        result *= i;
        result /= j;
        i += 1.0;
        j += 1.0;
    }
    result as i32
}

/// Port of `getMatrix`: allocates a two-dimensional matrix of
/// `DdHalfWord`s (as a vector of rows). Returns `None` if `rows * cols`
/// is 0.
/// `freeMatrix` has no counterpart: the matrix is dropped.
#[doc(alias = "getMatrix", alias = "freeMatrix")]
fn get_matrix(rows: i32, cols: i32) -> Option<Vec<Vec<u32>>> {
    if cols * rows == 0 {
        return None;
    }
    Some(vec![vec![0u32; cols as usize]; rows as usize])
}

/// Port of `pushDown`: pushes a variable in the order down to position
/// `level`.
#[doc(alias = "pushDown")]
fn push_down(order: &mut [u32], j: i32, level: i32) {
    let tmp = order[j as usize];
    for i in j..level {
        order[i as usize] = order[(i + 1) as usize];
    }
    order[level as usize] = tmp;
}

impl DdManager {
    /// Port of `cuddExact`: exact variable ordering algorithm.
    ///
    /// Finds an optimum order for the variables between `lower` and
    /// `upper`. Returns 1 if successful; 0 otherwise.
    ///
    /// Deviation (C undefined behavior): the "skip unused variables" test
    /// looks at level `j+lower-1`, not at the variable being moved. When the
    /// range contains unused variables, more subsets than
    /// `getMaxBinomial(size-unused)` can be stored and C writes past the end
    /// of its subset matrices; the port grows them instead (`updateEntry`).
    /// For `j == 0` and `lower == 0` the test reads `subtables[-1]`; see
    /// [`Self::exact_level_unused`].
    #[doc(alias = "cuddExact")]
    pub(crate) fn cudd_exact(&mut self, lower: i32, upper: i32) -> i32 {
        let mut lower = lower;
        let mut upper = upper;

        /* Restrict the range to be reordered by excluding unused variables
        ** at the two ends. */
        while self.subtables[lower as usize].keys == 1
            && self.nodes[self.vars[self.invperm[lower as usize] as usize].idx()].ref_ == 1
            && lower < upper
        {
            lower += 1;
        }
        while self.subtables[upper as usize].keys == 1
            && self.nodes[self.vars[self.invperm[upper as usize] as usize].idx()].ref_ == 1
            && lower < upper
        {
            upper -= 1;
        }
        if lower == upper {
            return 1; /* trivial problem */
        }

        /* Apply symmetric sifting to get a good upper bound and to extract
        ** symmetry information. */
        let result = self.cudd_symm_sifting_conv(lower, upper);
        if result == 0 {
            self.error_code = CUDD_MEMORY_OUT;
            return 0;
        }

        /* Initialization. */
        let nvars = self.size;
        let size = upper - lower + 1; /* number of variables to be reordered */

        /* Count unused variable among those to be reordered.  This is only
        ** used to compute maxBinomial. */
        let mut unused = 0;
        for i in (lower + 1)..upper {
            if self.subtables[i as usize].keys == 1
                && self.nodes[self.vars[self.invperm[i as usize] as usize].idx()].ref_ == 1
            {
                unused += 1;
            }
        }

        /* Find the maximum number of subsets we may have to store. */
        let max_binomial = get_max_binomial(size - unused);
        if max_binomial == -1 {
            self.error_code = CUDD_MEMORY_OUT;
            return 0;
        }
        let (mut new_order, mut old_order) = match (get_matrix(max_binomial, size), get_matrix(max_binomial, size)) {
            (Some(n), Some(o)) => (n, o),
            _ => {
                self.error_code = CUDD_MEMORY_OUT;
                return 0;
            }
        };
        let mut new_cost = vec![0i32; max_binomial as usize];
        let mut old_cost = vec![0i32; max_binomial as usize];
        let mut best_order = vec![0u32; size as usize];
        let mut mask = vec![0u8; nvars as usize];
        let symm_info = self.init_symm_info(lower, upper);

        let roots = self.dd_count_roots(lower, upper);

        /* Initialize the old order matrix for the empty subset and the best
        ** order to the current order. The cost for the empty subset includes
        ** the cost of the levels between upper and the constants. These levels
        ** are not going to change. Hence, we count them only once.
        */
        let mut old_subsets = 1;
        for i in 0..size {
            best_order[i as usize] = self.invperm[(i + lower) as usize] as u32;
            old_order[0][i as usize] = best_order[i as usize];
        }
        let mut subset_cost = self.constants.keys as i32;
        for i in (upper + 1)..nvars {
            subset_cost += self.get_level_keys(i);
        }
        old_cost[0] = subset_cost;

        /* The upper bound is initialized to the current size of the BDDs. */
        let mut upper_bound = self.keys.wrapping_sub(self.isolated) as i32;

        /* Now consider subsets of increasing size. */
        for k in 1..=size {
            let mut new_subsets = 0;
            let level = size - k; /* offset of first bottom variable */

            for i in 0..old_subsets {
                /* for each subset of size k-1 */
                let order = &mut old_order[i as usize];
                let cost = old_cost[i as usize];
                let lower_bound = self.compute_lb(order, roots, cost, lower, upper, level);
                if lower_bound >= upper_bound {
                    continue;
                }
                /* Impose new order. */
                let result = self.exact_dd_shuffle(order, lower, upper);
                if result == 0 {
                    self.error_code = CUDD_MEMORY_OUT;
                    return 0;
                }
                upper_bound = self.update_ub(upper_bound, &mut best_order, lower, upper);
                /* For each top bottom variable. */
                let mut j = level;
                while j >= 0 {
                    /* Skip unused variables. */
                    if self.exact_level_unused(j + lower - 1) {
                        j -= 1;
                        continue;
                    }
                    /* Find cost under this order. */
                    subset_cost = cost + self.get_level_keys(lower + level);
                    new_subsets = self.update_entry(
                        order,
                        level,
                        subset_cost,
                        &mut new_order,
                        &mut new_cost,
                        new_subsets,
                        &mut mask,
                        lower,
                        upper,
                    );
                    if j == 0 {
                        break;
                    }
                    if self.check_symm_info(&symm_info, order[(j - 1) as usize] as i32, level) == 0 {
                        j -= 1;
                        continue;
                    }
                    push_down(order, j - 1, level);
                    /* Impose new order. */
                    let result = self.exact_dd_shuffle(order, lower, upper);
                    if result == 0 {
                        self.error_code = CUDD_MEMORY_OUT;
                        return 0;
                    }
                    upper_bound = self.update_ub(upper_bound, &mut best_order, lower, upper);
                    j -= 1;
                } /* for each bottom variable */
            } /* for each subset of size k */

            /* New orders become old orders in preparation for next iteration. */
            std::mem::swap(&mut old_order, &mut new_order);
            std::mem::swap(&mut old_cost, &mut new_cost);
            old_subsets = new_subsets;
        }
        let result = self.exact_dd_shuffle(&best_order, lower, upper);
        if result == 0 {
            self.error_code = CUDD_MEMORY_OUT;
            return 0;
        }

        1
    }

    /// The "skip unused variables" test of `cuddExact`:
    /// `table->subtables[l].keys == 1 && table->vars[table->invperm[l]]->ref
    /// == 1` with `l = j+lower-1`.
    ///
    /// For `j == 0` and `lower == 0`, C reads `subtables[-1]` (out of
    /// bounds, undefined behavior). The port treats that level as used
    /// (the test is false), so the subset is entered and the loop ends.
    fn exact_level_unused(&self, l: i32) -> bool {
        if l < 0 {
            return false;
        }
        self.subtables[l as usize].keys == 1 && self.nodes[self.vars[self.invperm[l as usize] as usize].idx()].ref_ == 1
    }

    /// Port of `getLevelKeys`: returns the number of nodes at one level of
    /// a unique table, discounting an isolated projection function.
    #[doc(alias = "getLevelKeys")]
    fn get_level_keys(&self, l: i32) -> i32 {
        let x = self.invperm[l as usize]; /* x is an index */
        let isolated = (self.nodes[self.vars[x as usize].idx()].ref_ == 1) as i32;
        self.subtables[l as usize].keys as i32 - isolated
    }

    /// Port of `ddShuffle` (cuddExact.c): reorders variables according to
    /// a given permutation of the levels `lower..=upper`.
    ///
    /// The i-th entry of the permutation array contains the index of the
    /// variable that should be brought to the i-th level. Assumes that no
    /// dead nodes are present and that the interaction matrix is properly
    /// initialized. The reordering is achieved by a series of upward sifts.
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "ddShuffle")]
    fn exact_dd_shuffle(&mut self, permutation: &[u32], lower: i32, upper: i32) -> i32 {
        for level in 0..=(upper - lower) {
            let index = permutation[level as usize];
            let position = self.perm[index as usize];
            let result = self.exact_dd_sift_up(position, level + lower);
            if result == 0 {
                return 0;
            }
        }
        1
    }

    /// Port of `ddSiftUp` (cuddExact.c): moves one variable up from position
    /// `x` to position `x_low` (`x_low <= x`). Returns 1 if successful; 0
    /// otherwise.
    #[doc(alias = "ddSiftUp")]
    fn exact_dd_sift_up(&mut self, x: i32, x_low: i32) -> i32 {
        let mut x = x;
        let mut y = self.cudd_next_low(x);
        while y >= x_low {
            let size = self.cudd_swap_in_place(y, x);
            if size == 0 {
                return 0;
            }
            x = y;
            y = self.cudd_next_low(x);
        }
        1
    }

    /// Port of `updateUB`: updates the upper bound and saves the best order
    /// seen so far. Returns the current value of the upper bound.
    #[doc(alias = "updateUB")]
    fn update_ub(&self, old_bound: i32, best_order: &mut [u32], lower: i32, upper: i32) -> i32 {
        let new_bound = self.keys.wrapping_sub(self.isolated) as i32;

        if new_bound < old_bound {
            for i in lower..=upper {
                best_order[(i - lower) as usize] = self.invperm[i as usize] as u32;
            }
            new_bound
        } else {
            old_bound
        }
    }

    /// Port of `ddCountRoots`: counts the number of roots at the levels
    /// between `lower` and `upper`.
    ///
    /// The computation is based on breadth-first search. A node is a root
    /// if it is not reachable from any previously visited node. (All the
    /// nodes at level `lower` are therefore considered roots.) The roots
    /// that are constant nodes are always ignored. The visited flag uses the
    /// LSB of the next pointer.
    #[doc(alias = "ddCountRoots")]
    fn dd_count_roots(&mut self, lower: i32, upper: i32) -> i32 {
        let mut roots = 0;
        let mut maxlevel = lower;

        for i in lower..=upper {
            let slots = self.subtables[i as usize].slots as usize;
            for j in 0..slots {
                let mut f = self.subtables[i as usize].nodelist[j];
                while f != DdNode::NULL {
                    /* A node is a root of the DAG if it cannot be
                    ** reached by nodes above it. If a node was never
                    ** reached during the previous depth-first searches,
                    ** then it is a root, and we start a new depth-first
                    ** search from it.
                    */
                    let fd = self.nodes[f.idx()];
                    if !fd.next.is_complement() && f != self.vars[fd.index as usize] {
                        roots += 1;
                    }
                    let t = fd.t;
                    if !self.is_constant_int(t) {
                        let n = &mut self.nodes[t.idx()];
                        n.next = n.next.complement();
                        if self.perm[self.nodes[t.idx()].index as usize] > maxlevel {
                            maxlevel = self.perm[self.nodes[t.idx()].index as usize];
                        }
                    }
                    let e = fd.e;
                    if !self.is_constant_int(e) {
                        let er = e.regular();
                        let n = &mut self.nodes[er.idx()];
                        n.next = n.next.complement();
                        if self.perm[self.nodes[er.idx()].index as usize] > maxlevel {
                            maxlevel = self.perm[self.nodes[er.idx()].index as usize];
                        }
                    }
                    f = self.nodes[f.idx()].next.regular();
                }
            }
        }
        self.exact_dd_clear_global(lower, maxlevel);

        roots
    }

    /// Port of `ddClearGlobal` (cuddExact.c): scans the DD and clears the
    /// LSB of the next pointers at levels `lower..=maxlevel`.
    ///
    /// The LSB of the next pointers are used as markers to tell whether a
    /// node was reached. Once the roots are counted, these flags are reset.
    #[doc(alias = "ddClearGlobal")]
    fn exact_dd_clear_global(&mut self, lower: i32, maxlevel: i32) {
        for i in lower..=maxlevel {
            let slots = self.subtables[i as usize].slots as usize;
            for j in 0..slots {
                let mut f = self.subtables[i as usize].nodelist[j];
                while f != DdNode::NULL {
                    let next = self.nodes[f.idx()].next.regular();
                    self.nodes[f.idx()].next = next;
                    f = next;
                }
            }
        }
    }

    /// Port of `computeLB`: computes a lower bound on the size of a BDD.
    ///
    /// The lower bound is the sum of: the size of the lower part of it; the
    /// size of the part of the upper part not subjected to reordering; the
    /// number of roots in the part of the BDD subjected to reordering; the
    /// variables in the support of the roots in the upper part of the BDD
    /// subjected to reordering.
    #[doc(alias = "computeLB")]
    fn compute_lb(&self, order: &[u32], roots: i32, cost: i32, lower: i32, upper: i32, level: i32) -> i32 {
        let mut lb = cost;
        let mut lb1 = 0;

        /* The levels not involved in reordering are not going to change.
        ** Add their sizes to the lower bound.
        */
        for i in 0..lower {
            lb += self.get_level_keys(i);
        }
        /* If a variable is in the support, then there is going
        ** to be at least one node labeled by that variable.
        */
        for i in lower..=(lower + level) {
            let support = self.subtables[i as usize].keys > 1
                || self.nodes[self.vars[order[(i - lower) as usize] as usize].idx()].ref_ > 1;
            lb1 += support as i32;
        }

        /* Estimate the number of nodes required to connect the roots to
        ** the nodes in the bottom part. */
        let lb2 = if lower + level + 1 < self.size {
            let ref_ = if lower + level < upper {
                self.nodes[self.vars[order[(level + 1) as usize] as usize].idx()].ref_
            } else {
                self.nodes[self.vars[self.invperm[(upper + 1) as usize] as usize].idx()].ref_
            };
            self.subtables[(lower + level + 1) as usize].keys as i32 - (ref_ > 1) as i32 - roots
        } else {
            0
        };

        lb += if lb1 > lb2 { lb1 } else { lb2 };

        lb
    }

    /// Port of `updateEntry`: updates entry for a subset.
    ///
    /// Finds the subset, if it exists. If the new order for the subset has
    /// lower cost, or if the subset did not exist, it stores the new order
    /// and cost. Returns the number of subsets.
    #[doc(alias = "updateEntry")]
    #[allow(clippy::too_many_arguments)]
    fn update_entry(
        &self,
        order: &[u32],
        level: i32,
        cost: i32,
        orders: &mut Vec<Vec<u32>>,
        costs: &mut Vec<i32>,
        subsets: i32,
        mask: &mut [u8],
        lower: i32,
        upper: i32,
    ) -> i32 {
        let mut subsets = subsets;
        let size = upper - lower + 1;

        /* Build a mask that says what variables are in this subset. */
        for i in lower..=upper {
            mask[self.invperm[i as usize] as usize] = 0;
        }
        for i in level..size {
            mask[order[i as usize] as usize] = 1;
        }

        /* Check each subset until a match is found or all subsets are examined. */
        let mut i = 0;
        while i < subsets {
            let subset = &orders[i as usize];
            let mut j = level;
            while j < size {
                if mask[subset[j as usize] as usize] == 0 {
                    break;
                }
                j += 1;
            }
            if j == size {
                /* no mismatches: success */
                break;
            }
            i += 1;
        }
        if i == subsets || cost < costs[i as usize] {
            /* add or replace */
            if i as usize == orders.len() {
                /* C writes past the end of the matrix here (heap overflow):
                ** see the note on `cudd_exact`. The port grows the table. */
                orders.push(vec![0u32; size as usize]);
                costs.push(0);
            }
            orders[i as usize][..size as usize].copy_from_slice(&order[..size as usize]);
            costs[i as usize] = cost;
            subsets += (i == subsets) as i32;
        }
        subsets
    }

    /// Port of `initSymmInfo`: gathers symmetry information.
    ///
    /// Translates the symmetry information stored in the next field of each
    /// subtable from level to indices. This procedure is called immediately
    /// after symmetric sifting, so that the next fields are correct. By
    /// translating this information in terms of indices, we make it
    /// independent of subsequent reorderings. The format used is that of the
    /// next fields: a circular list where each variable points to the next
    /// variable in the same symmetry group. Only the entries between `lower`
    /// and `upper` are considered.
    #[doc(alias = "initSymmInfo")]
    fn init_symm_info(&self, lower: i32, upper: i32) -> Vec<u32> {
        let mut symm_info = vec![0u32; self.size as usize];
        for level in lower..=upper {
            let index = self.invperm[level as usize];
            let next = self.subtables[level as usize].next as i32;
            let nextindex = self.invperm[next as usize];
            symm_info[index as usize] = nextindex as u32;
        }
        symm_info
    }

    /// Port of `checkSymmInfo`: checks whether `index` is the first
    /// variable among those belonging to a symmetry group that are in the
    /// top part of the BDD. The top part is given by `level`.
    #[doc(alias = "checkSymmInfo")]
    fn check_symm_info(&self, symm_info: &[u32], index: i32, level: i32) -> i32 {
        let mut i = symm_info[index as usize] as i32;
        while i != index {
            if index < i && self.perm[i as usize] <= level {
                return 0;
            }
            i = symm_info[i as usize] as i32;
        }
        1
    }
}
