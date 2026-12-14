//! Group sifting and the reordering dispatch (port of `cuddGroup.c`).
//!
//! `cuddTreeSifting` is the entry point of every BDD reordering method: it
//! visits the variable group tree and calls `ddReorderChildren`, which
//! dispatches to the method requested (sifting, window, symmetric sifting,
//! group sifting, annealing, genetic, linear sifting, exact, lazy sifting).
//!
//! Groups of adjacent variables are kept, as in C, as circular lists through
//! the `next` field of the subtables: the bottom of a group points to its
//! top, every other member to the level below it.

use super::cudd_h::*;
use super::cudd_int::*;
use super::reorder::{IndexKey, MoveList};
use crate::mtr::{MtrNode, MTR_DEFAULT, MTR_FIXED, MTR_NEWNODE};
use crate::util::util_qsort;

/// `DD_CHKFP`: function that checks two adjacent levels for aggregation.
pub(crate) type DdChkFp = fn(&mut DdManager, i32, i32) -> i32;

/// `DD_NORMAL_SIFT` / `DD_LAZY_SIFT`.
const DD_NORMAL_SIFT: i32 = 0;
const DD_LAZY_SIFT: i32 = 1;
/// `DD_SIFT_DOWN` / `DD_SIFT_UP`.
const DD_SIFT_DOWN: i32 = 0;
const DD_SIFT_UP: i32 = 1;

/// `ddUniqueCompareGroup`: orders variables by decreasing number of keys.
#[doc(alias = "ddUniqueCompareGroup")]
fn dd_unique_compare_group(p_x: &IndexKey, p_y: &IndexKey) -> i32 {
    p_y.keys.wrapping_sub(p_x.keys)
}

/// Port of `ddNoCheck`: pretends to check two variables for aggregation.
/// Always returns 0.
#[doc(alias = "ddNoCheck")]
fn dd_no_check(_table: &mut DdManager, _x: i32, _y: i32) -> i32 {
    0
}

/// Port of `ddExtSymmCheck` as a `DD_CHKFP`.
#[doc(alias = "ddExtSymmCheck")]
fn dd_ext_symm_check_fp(table: &mut DdManager, x: i32, y: i32) -> i32 {
    table.dd_ext_symm_check(x, y)
}

/// Port of `ddVarGroupCheck` as a `DD_CHKFP`.
#[doc(alias = "ddVarGroupCheck")]
fn dd_var_group_check_fp(table: &mut DdManager, x: i32, y: i32) -> i32 {
    table.dd_var_group_check(x, y)
}

impl DdManager {
    /// Port of `Cudd_MakeTreeNode`: creates a new variable group.
    ///
    /// The group starts at variable index `low` and contains `size`
    /// variables. The group can be either fixed (`MTR_FIXED`) or not
    /// (`MTR_DEFAULT`). Returns the new group node, or `None` on failure.
    #[doc(alias = "Cudd_MakeTreeNode")]
    pub fn make_tree_node(&mut self, low: u32, size: u32, type_: u32) -> Option<MtrNode> {
        /* If the variable does not exist yet, the position is assumed to be
        ** the same as the index. Therefore, applications that rely on
        ** Cudd_bddNewVarAtLevel or Cudd_addNewVarAtLevel to create new
        ** variables have to create the variables before they group them.
        */
        let level = if low < self.size as u32 { self.perm[low as usize] as u32 } else { low };

        // C: `level + size - 1 > (int) MTR_MAXHIGH` is an unsigned
        // comparison (`size == 0` wraps to UINT_MAX and is rejected).
        if level.wrapping_add(size).wrapping_sub(1) > crate::mtr::MTR_MAXHIGH {
            return None;
        }

        /* If the tree does not exist yet, create it. */
        let tree = match self.tree {
            Some(t) => t,
            None => {
                let t = self.mtr.init_group_tree(0, self.size);
                self.tree = Some(t);
                self.mtr[t].index = if self.size == 0 { 0 } else { self.invperm[0] as u32 };
                t
            }
        };

        /* Extend the upper bound of the tree if necessary. This allows the
        ** application to create groups even before the variables are created.
        */
        self.mtr[tree].size = std::cmp::max(
            self.mtr[tree].size,
            std::cmp::max(level.wrapping_add(size), self.size as u32),
        );

        /* Create the group. */
        let group = self.mtr.make_group(tree, level, size, type_)?;

        /* Initialize the index field to the index of the variable currently
        ** in position low. This field will be updated by the reordering
        ** procedure to provide a handle to the group once it has been moved.
        */
        self.mtr[group].index = low;

        Some(group)
    }

    /// Port of `cuddTreeSifting`: tree sifting algorithm.
    ///
    /// Reorders each group of the group tree in postorder fashion by calling
    /// `ddTreeSiftingAux`. If no tree is present, a temporary one with all
    /// variables in a single group is used. Assumes that no dead nodes are
    /// present. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "cuddTreeSifting")]
    pub(crate) fn cudd_tree_sifting(&mut self, method: CuddReorderingType) -> i32 {
        /* If no tree is provided we create a temporary one in which all
        ** variables are in a single group. After reordering this tree is
        ** destroyed.
        */
        let temp_tree = self.tree.is_none();
        if temp_tree {
            let t = self.mtr.init_group_tree(0, self.size);
            self.tree = Some(t);
            // C reads invperm[0] even when size == 0 (it then reads the
            // first slot of an allocated, uninitialized array).
            self.mtr[t].index = self.invperm.first().copied().unwrap_or(0) as u32;
        }
        let nvars = self.size;

        /* Initialize the group of each subtable to itself. Initially
        ** there are no groups. Groups are created according to the tree
        ** structure in postorder fashion.
        */
        for i in 0..nvars {
            self.subtables[i as usize].next = i as u32;
        }

        /* Reorder. */
        let tree = self.tree;
        let result = self.dd_tree_sifting_aux(tree, method);

        if temp_tree {
            self.free_tree();
        } else {
            let t = self.tree.unwrap();
            // Mtr_ReorderGroups(table->tree, table->perm). Groups may contain
            // variables that do not exist yet; C then reads `perm` past the
            // variables in use (uninitialized entries, or past the end of
            // the array). The port uses the convention of Cudd_MakeTreeNode
            // for such variables: their position equals their index. See
            // PROGRESS.md, deviations.
            let mut perm: Vec<i32> = self.perm[..self.size as usize].to_vec();
            let max_index = self.max_tree_index(Some(t));
            for i in self.size..=max_index {
                perm.push(i);
            }
            self.mtr.reorder_groups(t, &perm);
        }

        result
    }

    /// Largest variable index named by an `index` field of the tree
    /// (helper for the `Mtr_ReorderGroups` call; not in C).
    fn max_tree_index(&self, treenode: Option<MtrNode>) -> i32 {
        let mut m = -1;
        let mut aux = treenode;
        while let Some(a) = aux {
            m = std::cmp::max(m, self.mtr[a].index as i32);
            if self.mtr[a].child.is_some() {
                m = std::cmp::max(m, self.max_tree_index(self.mtr[a].child));
            }
            aux = self.mtr[a].younger;
        }
        m
    }

    /// Port of `ddTreeSiftingAux`: visits the group tree and reorders each
    /// group in postorder fashion. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "ddTreeSiftingAux")]
    fn dd_tree_sifting_aux(&mut self, treenode: Option<MtrNode>, method: CuddReorderingType) -> i32 {
        let mut auxnode = treenode;
        while let Some(a) = auxnode {
            if self.mtr[a].child.is_some() {
                let child = self.mtr[a].child;
                if self.dd_tree_sifting_aux(child, method) == 0 {
                    return 0;
                }
                let save_check = self.groupcheck;
                self.groupcheck = CuddAggregationType::NoCheck;
                let res = if method != CuddReorderingType::LazySift {
                    self.dd_reorder_children(a, CuddReorderingType::GroupSift)
                } else {
                    self.dd_reorder_children(a, CuddReorderingType::LazySift)
                };
                self.groupcheck = save_check;

                if res == 0 {
                    return 0;
                }
            } else if self.mtr[a].size > 1 && self.dd_reorder_children(a, method) == 0 {
                return 0;
            }
            auxnode = self.mtr[a].younger;
        }

        1
    }

    /// Runs `ddGroupSifting` with the check function selected by
    /// `groupcheck`, as in the `CUDD_REORDER_GROUP_SIFT` cases of
    /// `ddReorderChildren`. Returns `None` for an unknown method (after
    /// printing the C message).
    fn dd_group_sifting_by_check(&mut self, lower: i32, upper: i32) -> Option<i32> {
        match self.groupcheck {
            CuddAggregationType::NoCheck => Some(self.dd_group_sifting(lower, upper, dd_no_check, DD_NORMAL_SIFT)),
            CuddAggregationType::GroupCheck5 | CuddAggregationType::GroupCheck7 => {
                Some(self.dd_group_sifting(lower, upper, dd_ext_symm_check_fp, DD_NORMAL_SIFT))
            }
            _ => {
                use std::io::Write;
                let _ = writeln!(self.err, "Unknown group ckecking method");
                None
            }
        }
    }

    /// Port of `ddReorderChildren`: reorders the children of a group tree
    /// node according to the options.
    ///
    /// After reordering puts all the variables in the group and/or its
    /// descendents in a single group. If the variables in the group do not
    /// exist yet, simply does nothing. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "ddReorderChildren")]
    fn dd_reorder_children(&mut self, treenode: MtrNode, method: CuddReorderingType) -> i32 {
        let (lower, upper) = self.dd_find_node_hi_lo(treenode);
        /* If upper == -1 these variables do not exist yet. */
        if upper == -1 {
            return 1;
        }

        let mut result;
        if self.mtr[treenode].flags == MTR_FIXED {
            result = 1;
        } else {
            use CuddReorderingType as R;
            match method {
                R::Random | R::RandomPivot => {
                    result = self.cudd_swapping(lower, upper, method);
                }
                R::Sift => {
                    result = self.cudd_sifting(lower, upper);
                }
                R::SiftConverge => loop {
                    let initial_size = self.keys.wrapping_sub(self.isolated);
                    result = self.cudd_sifting(lower, upper);
                    if initial_size <= self.keys.wrapping_sub(self.isolated) {
                        break;
                    }
                    if result == 0 {
                        break;
                    }
                },
                R::SymmSift => {
                    result = self.cudd_symm_sifting(lower, upper);
                }
                R::SymmSiftConv => {
                    result = self.cudd_symm_sifting_conv(lower, upper);
                }
                R::GroupSift => {
                    result = self.dd_group_sifting_by_check(lower, upper).unwrap_or(0);
                }
                R::GroupSiftConv => loop {
                    let initial_size = self.keys.wrapping_sub(self.isolated);
                    let _ = self.dd_group_sifting_by_check(lower, upper);
                    result = self.cudd_window_reorder(lower, upper, R::Window4);
                    if initial_size <= self.keys.wrapping_sub(self.isolated) {
                        break;
                    }
                    if result == 0 {
                        break;
                    }
                },
                R::Window2 | R::Window3 | R::Window4 | R::Window2Conv | R::Window3Conv | R::Window4Conv => {
                    result = self.cudd_window_reorder(lower, upper, method);
                }
                R::Annealing => {
                    result = self.cudd_annealing(lower, upper);
                }
                R::Genetic => {
                    result = self.cudd_ga(lower, upper);
                }
                R::Linear => {
                    result = self.cudd_linear_and_sifting(lower, upper);
                }
                R::LinearConverge => loop {
                    let initial_size = self.keys.wrapping_sub(self.isolated);
                    result = self.cudd_linear_and_sifting(lower, upper);
                    if initial_size <= self.keys.wrapping_sub(self.isolated) {
                        break;
                    }
                    if result == 0 {
                        break;
                    }
                },
                R::Exact => {
                    result = self.cudd_exact(lower, upper);
                }
                R::LazySift => {
                    result = self.dd_group_sifting(lower, upper, dd_var_group_check_fp, DD_LAZY_SIFT);
                }
                _ => return 0,
            }
        }

        /* Create a single group for all the variables that were sifted,
        ** so that they will be treated as a single block by successive
        ** invocations of ddGroupSifting.
        */
        self.dd_merge_groups(treenode, lower, upper);

        result
    }

    /// Port of `ddFindNodeHiLo`: finds the lower and upper bounds of the
    /// group represented by `treenode`. Returns `(lower, upper)`; `upper ==
    /// -1` means that the variables do not exist yet.
    #[doc(alias = "ddFindNodeHiLo")]
    fn dd_find_node_hi_lo(&self, treenode: MtrNode) -> (i32, i32) {
        let tn = &self.mtr[treenode];
        /* Check whether no variables in this group already exist.
        ** If so, return immediately. The calling procedure will know from
        ** the values of upper that no reordering is needed.
        */
        if tn.low as i32 >= self.size {
            return (self.size, -1);
        }

        let low = self.perm[tn.index as usize];
        let lower = low;
        let high = (low as u32).wrapping_add(tn.size).wrapping_sub(1) as i32;
        let mut upper = 0;

        if high >= self.size {
            /* This is the case of a partially existing group. The aim is to
            ** reorder as many variables as safely possible.  If the tree
            ** node is terminal, we just reorder the subset of the group
            ** that is currently in existence.  If the group has
            ** subgroups, then we only reorder those subgroups that are
            ** fully instantiated.  This way we avoid breaking up a group.
            */
            let mut auxnode = tn.child;
            if auxnode.is_none() {
                upper = self.size - 1;
            } else {
                /* Search the subgroup that strands the table->size line.
                ** If the first group starts at 0 and goes past table->size
                ** upper will get -1, thus correctly signaling that no reordering
                ** should take place.
                */
                while let Some(a) = auxnode {
                    if self.mtr[a].low as i32 >= self.size {
                        // C reads `perm[auxnode->low]` past the variables
                        // in use: an uninitialized entry of the array
                        // (indeterminate value). Such a subgroup cannot
                        // straddle the `size` line, so it is skipped. See
                        // PROGRESS.md, deviations.
                        auxnode = self.mtr[a].younger;
                        continue;
                    }
                    let this_lower = self.perm[self.mtr[a].low as usize];
                    let this_upper = this_lower + self.mtr[a].size as i32 - 1;
                    if this_upper >= self.size && this_lower < self.size {
                        upper = this_lower - 1;
                    }
                    auxnode = self.mtr[a].younger;
                }
            }
        } else {
            /* Normal case: All the variables of the group exist. */
            upper = high;
        }

        (lower, upper)
    }

    /// Port of `ddGroupSifting`: sifts from `lower` to `upper`.
    ///
    /// If `groupcheck == CUDD_GROUP_CHECK7`, it checks for group creation at
    /// the end of the initial sifting. If a group is created, it is then
    /// sifted again. After sifting one variable, the group that contains it
    /// is dissolved. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "ddGroupSifting")]
    fn dd_group_sifting(&mut self, lower: i32, upper: i32, check_function: DdChkFp, lazy_flag: i32) -> i32 {
        let nvars = self.size;

        /* Order variables to sift. */
        let mut var: Vec<IndexKey> = Vec::with_capacity(nvars as usize);
        let mut sifted = vec![0i32; nvars as usize];

        /* Here we consider only one representative for each group. */
        for i in 0..nvars {
            let x = self.perm[i as usize];
            if x as u32 >= self.subtables[x as usize].next {
                var.push(IndexKey { index: i, keys: self.subtables[x as usize].keys as i32 });
            }
        }
        let classes = var.len() as i32;

        util_qsort(&mut var, dd_unique_compare_group);

        if lazy_flag != 0 {
            for i in 0..nvars {
                self.dd_reset_var_handled(i);
            }
        }

        /* Now sift. */
        for i in 0..std::cmp::min(self.sift_max_var, classes) {
            if self.dd_total_number_swapping >= self.sift_max_swap {
                break;
            }
            if self.reordering_time_exceeded() {
                self.auto_dyn = 0; /* prevent further reordering */
                break;
            }
            if self.termination_requested() {
                self.auto_dyn = 0; /* prevent further reordering */
                break;
            }
            let xindex = var[i as usize].index;
            if sifted[xindex as usize] == 1 {
                /* variable already sifted as part of group */
                continue;
            }
            let mut x = self.perm[xindex as usize]; /* find current level of this variable */

            if x < lower || x > upper || self.subtables[x as usize].bind_var == 1 {
                continue;
            }
            let dissolve;
            let result = if x as u32 == self.subtables[x as usize].next {
                dissolve = true;
                self.dd_group_sifting_aux(x, lower, upper, check_function, lazy_flag)
            } else {
                dissolve = false;
                self.dd_group_sifting_aux(x, lower, upper, dd_no_check, lazy_flag)
            };
            if result == 0 {
                return 0;
            }

            /* check for aggregation */
            let mut merged = false;
            if lazy_flag == 0 && self.groupcheck == CuddAggregationType::GroupCheck7 {
                x = self.perm[xindex as usize]; /* find current level */
                if x as u32 == self.subtables[x as usize].next {
                    /* not part of a group */
                    if x != upper
                        && sifted[self.invperm[(x + 1) as usize] as usize] == 0
                        && (x + 1) as u32 == self.subtables[(x + 1) as usize].next
                        && self.dd_sec_diff_check(x, x + 1) != 0
                    {
                        merged = true;
                        self.dd_create_group(x, x + 1);
                    }
                    if x != lower
                        && sifted[self.invperm[(x - 1) as usize] as usize] == 0
                        && (x - 1) as u32 == self.subtables[(x - 1) as usize].next
                        && self.dd_sec_diff_check(x - 1, x) != 0
                    {
                        merged = true;
                        self.dd_create_group(x - 1, x);
                    }
                }
            }

            if merged {
                /* a group was created */
                /* move x to bottom of group */
                while (x as u32) < self.subtables[x as usize].next {
                    x = self.subtables[x as usize].next as i32;
                }
                /* sift */
                let result = self.dd_group_sifting_aux(x, lower, upper, dd_no_check, lazy_flag);
                if result == 0 {
                    return 0;
                }
            }

            /* Mark variables in the group just sifted. */
            x = self.perm[xindex as usize];
            if x as u32 != self.subtables[x as usize].next {
                let x_init = x;
                loop {
                    let j = self.invperm[x as usize];
                    sifted[j as usize] = 1;
                    x = self.subtables[x as usize].next as i32;
                    if x == x_init {
                        break;
                    }
                }

                /* Dissolve the group if it was created. */
                if lazy_flag == 0 && dissolve {
                    loop {
                        let j = self.subtables[x as usize].next as i32;
                        self.subtables[x as usize].next = x as u32;
                        x = j;
                        if x == x_init {
                            break;
                        }
                    }
                }
            }

            if lazy_flag != 0 {
                self.dd_set_var_handled(xindex);
            }
        }

        1
    }

    /// Port of `ddCreateGroup`: creates a group encompassing variables from
    /// `x` to `y` in the DD table (`y == x + 1`).
    #[doc(alias = "ddCreateGroup")]
    fn dd_create_group(&mut self, x: i32, y: i32) {
        debug_assert!(y == x + 1);

        /* Find bottom of second group. */
        let mut gybot = y;
        while (gybot as u32) < self.subtables[gybot as usize].next {
            gybot = self.subtables[gybot as usize].next as i32;
        }

        /* Link groups. */
        self.subtables[x as usize].next = y as u32;
        self.subtables[gybot as usize].next = x as u32;
    }

    /// Port of `ddGroupSiftingAux`: sifts one variable up and down until it
    /// has taken all possible positions. Groups are dealt with as a unit.
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "ddGroupSiftingAux")]
    fn dd_group_sifting_aux(
        &mut self,
        x: i32,
        x_low: i32,
        x_high: i32,
        check_function: DdChkFp,
        lazy_flag: i32,
    ) -> i32 {
        let mut x = x;
        self.original_size = self.keys.wrapping_sub(self.isolated);
        let initial_size = self.original_size as i32;
        let mut moves: MoveList = Vec::new();

        /* If we have a singleton, we check for aggregation in both
        ** directions before we sift.
        */
        if x as u32 == self.subtables[x as usize].next {
            /* Will go down first, unless x == xHigh:
            ** Look for aggregation above x.
            */
            let mut y = x;
            while y > x_low {
                if check_function(self, y - 1, y) == 0 {
                    break;
                }
                let topbot = self.subtables[(y - 1) as usize].next; /* find top of y-1's group */
                self.subtables[(y - 1) as usize].next = y as u32;
                self.subtables[x as usize].next = topbot; /* x is bottom of group so its */
                /* next is top of y-1's group */
                y = topbot as i32 + 1; /* add 1 for y--; new y is top of group */
                y -= 1;
            }
            /* Will go up first unless x == xlow:
            ** Look for aggregation below x.
            */
            let mut y = x;
            while y < x_high {
                if check_function(self, y, y + 1) == 0 {
                    break;
                }
                /* find bottom of y+1's group */
                let mut topbot = y + 1;
                while (topbot as u32) < self.subtables[topbot as usize].next {
                    topbot = self.subtables[topbot as usize].next as i32;
                }
                self.subtables[topbot as usize].next = self.subtables[y as usize].next;
                self.subtables[y as usize].next = (y + 1) as u32;
                y = topbot - 1; /* subtract 1 for y++; new y is bottom of group */
                y += 1;
            }
        }

        /* Now x may be in the middle of a group.
        ** Find bottom of x's group.
        */
        while (x as u32) < self.subtables[x as usize].next {
            x = self.subtables[x as usize].next as i32;
        }

        if x == x_low {
            /* Sift down */
            if x == x_high {
                return 1; /* just one variable */
            }

            if self.dd_group_sifting_down(x, x_high, check_function, &mut moves) == 0 {
                self.cudd_free_moves(moves);
                return 0;
            }
            /* at this point x == xHigh, unless early term */

            /* move backward and stop at best position */
            let result = self.dd_group_sifting_backward(&moves, initial_size, DD_SIFT_DOWN, lazy_flag);
            if result == 0 {
                self.cudd_free_moves(moves);
                return 0;
            }
        } else if self.cudd_next_high(x) > x_high {
            /* Sift up */
            /* Find top of x's group */
            x = self.subtables[x as usize].next as i32;

            if self.dd_group_sifting_up(x, x_low, check_function, &mut moves) == 0 {
                self.cudd_free_moves(moves);
                return 0;
            }
            /* at this point x == xLow, unless early term */

            /* move backward and stop at best position */
            let result = self.dd_group_sifting_backward(&moves, initial_size, DD_SIFT_UP, lazy_flag);
            if result == 0 {
                self.cudd_free_moves(moves);
                return 0;
            }
        } else if x - x_low > x_high - x {
            /* must go down first: shorter */
            if self.dd_group_sifting_down(x, x_high, check_function, &mut moves) == 0 {
                self.cudd_free_moves(moves);
                return 0;
            }
            /* at this point x == xHigh, unless early term */

            /* Find top of group */
            if let Some(m) = moves.last() {
                x = m.y;
            }
            while (x as u32) < self.subtables[x as usize].next {
                x = self.subtables[x as usize].next as i32;
            }
            x = self.subtables[x as usize].next as i32;

            if self.dd_group_sifting_up(x, x_low, check_function, &mut moves) == 0 {
                self.cudd_free_moves(moves);
                return 0;
            }

            /* move backward and stop at best position */
            let result = self.dd_group_sifting_backward(&moves, initial_size, DD_SIFT_UP, lazy_flag);
            if result == 0 {
                self.cudd_free_moves(moves);
                return 0;
            }
        } else {
            /* moving up first: shorter */
            /* Find top of x's group */
            x = self.subtables[x as usize].next as i32;

            if self.dd_group_sifting_up(x, x_low, check_function, &mut moves) == 0 {
                self.cudd_free_moves(moves);
                return 0;
            }
            /* at this point x == xHigh, unless early term */

            if let Some(m) = moves.last() {
                x = m.x;
            }
            while (x as u32) < self.subtables[x as usize].next {
                x = self.subtables[x as usize].next as i32;
            }

            if self.dd_group_sifting_down(x, x_high, check_function, &mut moves) == 0 {
                self.cudd_free_moves(moves);
                return 0;
            }

            /* move backward and stop at best position */
            let result = self.dd_group_sifting_backward(&moves, initial_size, DD_SIFT_DOWN, lazy_flag);
            if result == 0 {
                self.cudd_free_moves(moves);
                return 0;
            }
        }

        self.cudd_free_moves(moves);

        1
    }

    /// Records a move at the head of `moves` (C: `move =
    /// cuddDynamicAllocNode(table); ...; move->next = *moves; *moves =
    /// move;`). Returns false if memory is exhausted.
    fn group_record_move(&mut self, moves: &mut MoveList, x: i32, y: i32, flags: u32, size: i32) -> bool {
        match self.cudd_new_move(x, y, flags, size) {
            Some(m) => {
                moves.push(m);
                true
            }
            None => false,
        }
    }

    /// The out-of-memory exit of the group sifting helpers: frees all the
    /// moves and leaves an empty list.
    fn group_moves_out_of_mem(&mut self, moves: &mut MoveList) -> i32 {
        let m = std::mem::take(moves);
        self.cudd_free_moves(m);
        0
    }

    /// Port of `ddGroupSiftingUp`: sifts up a variable until either it
    /// reaches position `xLow` or the size of the DD heap increases too much.
    ///
    /// Assumes that `y` is the top of a group (or a singleton). Checks `y`
    /// for aggregation to the adjacent variables. Records all the moves that
    /// are appended to the list of moves received as input. Returns 1 in
    /// case of success; 0 otherwise.
    #[doc(alias = "ddGroupSiftingUp")]
    fn dd_group_sifting_up(&mut self, y: i32, x_low: i32, check_function: DdChkFp, moves: &mut MoveList) -> i32 {
        let mut y = y;
        let yindex = self.invperm[y as usize];

        /* Initialize the lower bound.
        ** The part of the DD below the bottom of y's group will not change.
        ** The part of the DD above y that does not interact with any
        ** variable of y's group will not change.
        ** The rest may vanish in the best case, except for
        ** the nodes at level xLow, which will not vanish, regardless.
        ** What we use here is not really a lower bound, because we ignore
        ** the interactions with all variables except y.
        */
        let mut l = self.keys.wrapping_sub(self.isolated) as i32;
        let mut limit_size = l;
        let mut gybot = y;
        while (gybot as u32) < self.subtables[gybot as usize].next {
            gybot = self.subtables[gybot as usize].next as i32;
        }
        for z in (x_low + 1)..=gybot {
            let zindex = self.invperm[z as usize];
            if zindex == yindex || self.cudd_test_interact(zindex, yindex) != 0 {
                let isolated = (self.node(self.vars[zindex as usize]).ref_ == 1) as u32;
                l = l.wrapping_sub(self.subtables[z as usize].keys.wrapping_sub(isolated) as i32);
            }
        }

        let mut x = self.cudd_next_low(y);
        while x >= x_low && l <= limit_size {
            let gxtop = self.subtables[x as usize].next as i32;
            if check_function(self, x, y) != 0 {
                /* Group found, attach groups */
                self.subtables[x as usize].next = y as u32;
                let mut i = self.subtables[y as usize].next as i32;
                while self.subtables[i as usize].next != y as u32 {
                    i = self.subtables[i as usize].next as i32;
                }
                self.subtables[i as usize].next = gxtop as u32;
                let size = self.keys.wrapping_sub(self.isolated) as i32;
                if !self.group_record_move(moves, x, y, MTR_NEWNODE, size) {
                    return self.group_moves_out_of_mem(moves);
                }
            } else if self.subtables[x as usize].next == x as u32 && self.subtables[y as usize].next == y as u32 {
                /* x and y are self groups */
                let xindex = self.invperm[x as usize];
                let size = self.cudd_swap_in_place(x, y);
                if size == 0 {
                    return self.group_moves_out_of_mem(moves);
                }
                /* Update the lower bound. */
                if self.cudd_test_interact(xindex, yindex) != 0 {
                    let isolated = (self.node(self.vars[xindex as usize]).ref_ == 1) as u32;
                    l = l.wrapping_add(self.subtables[y as usize].keys.wrapping_sub(isolated) as i32);
                }
                if !self.group_record_move(moves, x, y, MTR_DEFAULT, size) {
                    return self.group_moves_out_of_mem(moves);
                }

                if size as f64 > limit_size as f64 * self.max_growth {
                    return 1;
                }
                if size < limit_size {
                    limit_size = size;
                }
            } else {
                /* Group move */
                let size = self.dd_group_move(x, y, moves);
                if size == 0 {
                    return self.group_moves_out_of_mem(moves);
                }
                /* Update the lower bound. */
                let my = moves.last().unwrap().y;
                let mut z = my;
                loop {
                    let zindex = self.invperm[z as usize];
                    if self.cudd_test_interact(zindex, yindex) != 0 {
                        let isolated = (self.node(self.vars[zindex as usize]).ref_ == 1) as u32;
                        l = l.wrapping_add(self.subtables[z as usize].keys.wrapping_sub(isolated) as i32);
                    }
                    z = self.subtables[z as usize].next as i32;
                    if z == my {
                        break;
                    }
                }
                if size as f64 > limit_size as f64 * self.max_growth {
                    return 1;
                }
                if size < limit_size {
                    limit_size = size;
                }
            }
            y = gxtop;
            x = self.cudd_next_low(y);
        }

        1
    }

    /// Port of `ddGroupSiftingDown`: sifts down a variable until it reaches
    /// position `xHigh`.
    ///
    /// Assumes that `x` is the bottom of a group (or a singleton). Records
    /// all the moves. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "ddGroupSiftingDown")]
    fn dd_group_sifting_down(&mut self, x: i32, x_high: i32, check_function: DdChkFp, moves: &mut MoveList) -> i32 {
        let mut x = x;

        /* If the group consists of simple variables, there is no point in
        ** sifting it down. This check is redundant if the projection functions
        ** do not have external references, because the computation of the
        ** lower bound takes care of the problem.  It is necessary otherwise to
        ** prevent the sifting down of simple variables. */
        let mut y = x;
        let mut all_vars = true;
        loop {
            if self.subtables[y as usize].keys != 1 {
                all_vars = false;
                break;
            }
            y = self.subtables[y as usize].next as i32;
            if self.subtables[y as usize].next == x as u32 {
                break;
            }
        }
        if all_vars {
            return 1;
        }

        /* Initialize R. */
        let xindex = self.invperm[x as usize];
        let mut gxtop = self.subtables[x as usize].next as i32;
        let mut size = self.keys.wrapping_sub(self.isolated) as i32;
        let mut limit_size = size;
        let mut r = 0i32;
        let mut z = x_high;
        while z > gxtop {
            let zindex = self.invperm[z as usize];
            if zindex == xindex || self.cudd_test_interact(xindex, zindex) != 0 {
                let isolated = (self.node(self.vars[zindex as usize]).ref_ == 1) as u32;
                r = r.wrapping_add(self.subtables[z as usize].keys.wrapping_sub(isolated) as i32);
            }
            z -= 1;
        }

        y = self.cudd_next_high(x);
        while y <= x_high && size - r < limit_size {
            /* Find bottom of y group. */
            let mut gybot = self.subtables[y as usize].next as i32;
            while self.subtables[gybot as usize].next != y as u32 {
                gybot = self.subtables[gybot as usize].next as i32;
            }

            if check_function(self, x, y) != 0 {
                /* Group found: attach groups and record move. */
                gxtop = self.subtables[x as usize].next as i32;
                self.subtables[x as usize].next = y as u32;
                self.subtables[gybot as usize].next = gxtop as u32;
                let sz = self.keys.wrapping_sub(self.isolated) as i32;
                if !self.group_record_move(moves, x, y, MTR_NEWNODE, sz) {
                    return self.group_moves_out_of_mem(moves);
                }
            } else if self.subtables[x as usize].next == x as u32 && self.subtables[y as usize].next == y as u32 {
                /* x and y are self groups */
                /* Update upper bound on node decrease. */
                let yindex = self.invperm[y as usize];
                if self.cudd_test_interact(xindex, yindex) != 0 {
                    let isolated = (self.node(self.vars[yindex as usize]).ref_ == 1) as u32;
                    r = r.wrapping_sub(self.subtables[y as usize].keys.wrapping_sub(isolated) as i32);
                }
                size = self.cudd_swap_in_place(x, y);
                if size == 0 {
                    return self.group_moves_out_of_mem(moves);
                }

                /* Record move. */
                if !self.group_record_move(moves, x, y, MTR_DEFAULT, size) {
                    return self.group_moves_out_of_mem(moves);
                }

                if size as f64 > limit_size as f64 * self.max_growth {
                    return 1;
                }
                if size < limit_size {
                    limit_size = size;
                }
            } else {
                /* Group move */
                /* Update upper bound on node decrease: first phase. */
                gxtop = self.subtables[x as usize].next as i32;
                let mut z = gxtop + 1;
                loop {
                    let zindex = self.invperm[z as usize];
                    if zindex == xindex || self.cudd_test_interact(xindex, zindex) != 0 {
                        let isolated = (self.node(self.vars[zindex as usize]).ref_ == 1) as u32;
                        r = r.wrapping_sub(self.subtables[z as usize].keys.wrapping_sub(isolated) as i32);
                    }
                    z += 1;
                    if z > gybot {
                        break;
                    }
                }
                size = self.dd_group_move(x, y, moves);
                if size == 0 {
                    return self.group_moves_out_of_mem(moves);
                }
                if size as f64 > limit_size as f64 * self.max_growth {
                    return 1;
                }
                if size < limit_size {
                    limit_size = size;
                }

                /* Update upper bound on node decrease: second phase. */
                gxtop = self.subtables[gybot as usize].next as i32;
                for z in (gxtop + 1)..=gybot {
                    let zindex = self.invperm[z as usize];
                    if zindex == xindex || self.cudd_test_interact(xindex, zindex) != 0 {
                        let isolated = (self.node(self.vars[zindex as usize]).ref_ == 1) as u32;
                        r = r.wrapping_add(self.subtables[z as usize].keys.wrapping_sub(isolated) as i32);
                    }
                }
            }
            x = gybot;
            y = self.cudd_next_high(x);
        }

        1
    }

    /// Port of `ddGroupMove`: swaps two groups and records the move.
    /// Returns the number of keys in the DD table in case of success; 0
    /// otherwise.
    #[doc(alias = "ddGroupMove")]
    fn dd_group_move(&mut self, x: i32, y: i32, moves: &mut MoveList) -> i32 {
        let (mut x, mut y) = (x, y);
        let mut swapx = 0;
        let mut swapy = 0;

        debug_assert!(x < y);
        /* Find top, bottom, and size for the two groups. */
        let xbot = x;
        let xtop = self.subtables[x as usize].next as i32;
        let xsize = xbot - xtop + 1;
        let mut ybot = y;
        while (ybot as u32) < self.subtables[ybot as usize].next {
            ybot = self.subtables[ybot as usize].next as i32;
        }
        let ytop = y;
        let ysize = ybot - ytop + 1;

        /* Sift the variables of the second group up through the first group */
        for i in 1..=ysize {
            for _j in 1..=xsize {
                let size = self.cudd_swap_in_place(x, y);
                if size == 0 {
                    return self.group_moves_out_of_mem(moves);
                }
                swapx = x;
                swapy = y;
                y = x;
                x = self.cudd_next_low(y);
            }
            y = ytop + i;
            x = self.cudd_next_low(y);
        }

        /* fix groups */
        y = xtop; /* ytop is now where xtop used to be */
        for _i in 0..(ysize - 1) {
            self.subtables[y as usize].next = self.cudd_next_high(y) as u32;
            y = self.cudd_next_high(y);
        }
        self.subtables[y as usize].next = xtop as u32; /* y is bottom of its group, join */
        /* it to top of its group */
        x = self.cudd_next_high(y);
        let newxtop = x;
        for _i in 0..(xsize - 1) {
            self.subtables[x as usize].next = self.cudd_next_high(x) as u32;
            x = self.cudd_next_high(x);
        }
        self.subtables[x as usize].next = newxtop as u32; /* x is bottom of its group, join */
        /* it to top of its group */

        /* Store group move */
        let size = self.keys.wrapping_sub(self.isolated) as i32;
        if !self.group_record_move(moves, swapx, swapy, MTR_DEFAULT, size) {
            return self.group_moves_out_of_mem(moves);
        }

        self.keys.wrapping_sub(self.isolated) as i32
    }

    /// Port of `ddGroupMoveBackward`: undoes the swap of two groups. Returns
    /// 1 in case of success; 0 otherwise.
    #[doc(alias = "ddGroupMoveBackward")]
    fn dd_group_move_backward(&mut self, x: i32, y: i32) -> i32 {
        let (mut x, mut y) = (x, y);
        debug_assert!(x < y);

        /* Find top, bottom, and size for the two groups. */
        let xbot = x;
        let xtop = self.subtables[x as usize].next as i32;
        let xsize = xbot - xtop + 1;
        let mut ybot = y;
        while (ybot as u32) < self.subtables[ybot as usize].next {
            ybot = self.subtables[ybot as usize].next as i32;
        }
        let ytop = y;
        let ysize = ybot - ytop + 1;

        /* Sift the variables of the second group up through the first group */
        for i in 1..=ysize {
            for _j in 1..=xsize {
                let size = self.cudd_swap_in_place(x, y);
                if size == 0 {
                    return 0;
                }
                y = x;
                x = self.cudd_next_low(y);
            }
            y = ytop + i;
            x = self.cudd_next_low(y);
        }

        /* fix groups */
        y = xtop;
        for _i in 0..(ysize - 1) {
            self.subtables[y as usize].next = self.cudd_next_high(y) as u32;
            y = self.cudd_next_high(y);
        }
        self.subtables[y as usize].next = xtop as u32; /* y is bottom of its group, join */
        /* to its top */
        x = self.cudd_next_high(y);
        let newxtop = x;
        for _i in 0..(xsize - 1) {
            self.subtables[x as usize].next = self.cudd_next_high(x) as u32;
            x = self.cudd_next_high(x);
        }
        self.subtables[x as usize].next = newxtop as u32; /* x is bottom of its group, join */
        /* to its top */

        1
    }

    /// Port of `ddGroupSiftingBackward`: determines the best position for a
    /// variable and returns it there. Returns 1 in case of success; 0
    /// otherwise.
    #[doc(alias = "ddGroupSiftingBackward")]
    fn dd_group_sifting_backward(&mut self, moves: &MoveList, size: i32, up_flag: i32, lazy_flag: i32) -> i32 {
        let mut size = size;
        /* Position (in `moves`) of the C `end_move`; None is NULL. */
        let mut end_move: Option<usize> = None;

        if lazy_flag != 0 {
            /* Find the minimum size, and the earliest position at which it
            ** was achieved. */
            for (k, m) in moves.iter().enumerate().rev() {
                if m.size < size {
                    size = m.size;
                    end_move = Some(k);
                } else if m.size == size && end_move.is_none() {
                    end_move = Some(k);
                }
            }

            /* Find among the moves that give minimum size the one that
            ** minimizes the distance from the corresponding variable. */
            if let Some(head) = moves.last() {
                let mut diff = self.read_size() + 1;
                let index = if up_flag == 1 { self.invperm[head.x as usize] } else { self.invperm[head.y as usize] };
                let pairlev = self.perm[self.bdd_read_pair_index(index) as usize] as u32;

                for (k, m) in moves.iter().enumerate().rev() {
                    if m.size == size {
                        let tmp_diff = if up_flag == 1 {
                            let mx = m.x as u32;
                            if mx > pairlev {
                                mx - pairlev
                            } else {
                                pairlev.wrapping_sub(mx)
                            }
                        } else {
                            let my = m.y as u32;
                            if my > pairlev {
                                my - pairlev
                            } else {
                                pairlev.wrapping_sub(my)
                            }
                        } as i32;
                        if tmp_diff < diff {
                            diff = tmp_diff;
                            end_move = Some(k);
                        }
                    }
                }
            }
        } else {
            /* Find the minimum size. */
            for m in moves.iter().rev() {
                if m.size < size {
                    size = m.size;
                }
            }
        }

        /* In case of lazy sifting, end_move identifies the position at
        ** which we want to stop.  Otherwise, we stop as soon as we meet
        ** the minimum size. */
        for (k, m) in moves.iter().enumerate().rev() {
            if lazy_flag != 0 {
                if Some(k) == end_move {
                    return 1;
                }
            } else if m.size == size {
                return 1;
            }
            if self.subtables[m.x as usize].next == m.x as u32 && self.subtables[m.y as usize].next == m.y as u32 {
                let res = self.cudd_swap_in_place(m.x, m.y);
                if res == 0 {
                    return 0;
                }
            } else {
                /* Group move necessary */
                if m.flags == MTR_NEWNODE {
                    self.dd_dissolve_group(m.x, m.y);
                } else {
                    let res = self.dd_group_move_backward(m.x, m.y);
                    if res == 0 {
                        return 0;
                    }
                }
            }
        }

        1
    }

    /// Port of `ddMergeGroups`: creates a single group from `low` to `high`
    /// and adjusts the index field of the tree node.
    #[doc(alias = "ddMergeGroups")]
    fn dd_merge_groups(&mut self, treenode: MtrNode, low: i32, high: i32) {
        /* Merge all variables from low to high in one group, unless
        ** this is the topmost group. In such a case we do not merge lest
        ** we lose the symmetry information. */
        if Some(treenode) != self.tree {
            for i in low..high {
                self.subtables[i as usize].next = (i + 1) as u32;
            }
            self.subtables[high as usize].next = low as u32;
        }

        /* Adjust the index fields of the tree nodes. If a node is the
        ** first child of its parent, then the parent may also need adjustment. */
        let saveindex = self.mtr[treenode].index;
        let newindex = self.invperm[low as usize] as u32;
        let mut auxnode = treenode;
        loop {
            self.mtr[auxnode].index = newindex;
            match self.mtr[auxnode].parent {
                Some(p) if self.mtr[p].index == saveindex => auxnode = p,
                _ => break,
            }
        }
    }

    /// Port of `ddDissolveGroup`: dissolves a group in the DD table. `x` and
    /// `y` are variables in a group to be cut in two; the cut passes between
    /// them.
    #[doc(alias = "ddDissolveGroup")]
    fn dd_dissolve_group(&mut self, x: i32, y: i32) {
        /* find top and bottom of the two groups */
        let mut boty = y;
        while (boty as u32) < self.subtables[boty as usize].next {
            boty = self.subtables[boty as usize].next as i32;
        }

        let topx = self.subtables[boty as usize].next;

        self.subtables[boty as usize].next = y as u32;
        self.subtables[x as usize].next = topx;
    }

    /// Port of `ddSecDiffCheck`: checks two variables for aggregation, based
    /// on the second difference of the number of nodes as a function of the
    /// layer. Returns 1 if the two variables pass the test; 0 otherwise.
    #[doc(alias = "ddSecDiffCheck")]
    fn dd_sec_diff_check(&mut self, x: i32, y: i32) -> i32 {
        if x == 0 {
            return 0;
        }

        let nx = self.subtables[x as usize].keys as f64;
        let nx_1 = self.subtables[(x - 1) as usize].keys as f64;
        let sx = (self.subtables[y as usize].keys as f64 / nx) - (nx / nx_1);

        let threshold = self.recomb as f64 / 100.0;
        if sx < threshold {
            let xindex = self.invperm[x as usize];
            let yindex = self.invperm[y as usize];
            if self.cudd_test_interact(xindex, yindex) != 0 {
                return 1;
            } else {
                return 0;
            }
        }
        0
    }

    /// Port of `ddExtSymmCheck`: checks for extended symmetry of `x` and
    /// `y`. Returns 1 in case of extended symmetry; 0 otherwise.
    #[doc(alias = "ddExtSymmCheck")]
    fn dd_ext_symm_check(&mut self, x: i32, y: i32) -> i32 {
        let xindex = self.invperm[x as usize];
        let yindex = self.invperm[y as usize];

        /* If the two variables do not interact, we do not want to merge them. */
        if self.cudd_test_interact(xindex, yindex) == 0 {
            return 0;
        }

        let mut arccount = 0i32;
        let mut counter = (self.subtables[x as usize].keys as f64 * (self.symmviolation as f64 / 100.0) + 0.5) as i32;
        let one = self.dd_one();

        let slots = self.subtables[x as usize].slots as usize;
        for i in 0..slots {
            let mut f = self.subtables[x as usize].nodelist[i];
            while f != DdNode::NULL {
                /* Find f1, f0, f11, f10, f01, f00. */
                let f1 = self.cudd_t(f);
                let f0 = self.cudd_e(f).regular();
                let comple = self.cudd_e(f).is_complement();
                let notproj = f1 != one || f0 != one || self.node(f).ref_ != 1;
                let (f11, f10);
                if self.index_of(f1) == yindex as u32 {
                    arccount += 1;
                    f11 = self.cudd_t(f1);
                    f10 = self.cudd_e(f1);
                } else {
                    if self.index_of(f0) as i32 != yindex {
                        /* If f is an isolated projection function it is
                        ** allowed to bypass layer y.
                        */
                        if notproj {
                            if counter == 0 {
                                return 0;
                            }
                            counter -= 1; /* f bypasses layer y */
                        }
                    }
                    f11 = f1;
                    f10 = f1;
                }
                let (mut f01, mut f00);
                if self.index_of(f0) as i32 == yindex {
                    arccount += 1;
                    f01 = self.cudd_t(f0);
                    f00 = self.cudd_e(f0);
                } else {
                    f01 = f0;
                    f00 = f0;
                }
                if comple {
                    f01 = f01.not();
                    f00 = f00.not();
                }

                /* Unless we are looking at a projection function
                ** without external references except the one from the
                ** table, we insist that f01 == f10 or f11 == f00
                */
                if notproj && f01 != f10 && f11 != f00 {
                    if counter == 0 {
                        return 0;
                    }
                    counter -= 1;
                }

                f = self.node(f).next;
            } /* while */
        } /* for */

        /* Calculate the total reference counts of y */
        let mut total_ref_count: i32 = -1; /* -1 for projection function */
        let slots = self.subtables[y as usize].slots as usize;
        for i in 0..slots {
            let mut f = self.subtables[y as usize].nodelist[i];
            while f != DdNode::NULL {
                total_ref_count = total_ref_count.wrapping_add(self.node(f).ref_ as i32);
                f = self.node(f).next;
            }
        }

        let arccounter = (self.subtables[y as usize].keys as f64 * (self.arcviolation as f64 / 100.0) + 0.5) as i32;
        (arccount >= total_ref_count - arccounter) as i32
    }

    /// Port of `ddVarGroupCheck`: checks for grouping of `x` and `y` (lazy
    /// sifting). Returns 1 in case of grouping; 0 otherwise.
    #[doc(alias = "ddVarGroupCheck")]
    fn dd_var_group_check(&mut self, x: i32, y: i32) -> i32 {
        let xindex = self.invperm[x as usize];
        let yindex = self.invperm[y as usize];

        if self.bdd_is_var_to_be_ungrouped(xindex) != 0 {
            return 0;
        }

        if self.bdd_read_pair_index(xindex) == yindex
            && (self.dd_is_var_handled(xindex) != 0 || self.dd_is_var_handled(yindex) != 0)
            && (self.bdd_is_var_to_be_grouped(xindex) != 0 || self.bdd_is_var_to_be_grouped(yindex) != 0)
            && self.keys.wrapping_sub(self.isolated) <= self.original_size
        {
            return 1;
        }

        0
    }

    /// Port of `ddSetVarHandled`: sets a variable to already handled (lazy
    /// sifting).
    #[doc(alias = "ddSetVarHandled")]
    fn dd_set_var_handled(&mut self, index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return 0;
        }
        let p = self.perm[index as usize] as usize;
        self.subtables[p].var_handled = 1;
        1
    }

    /// Port of `ddResetVarHandled`: resets a variable to be processed (lazy
    /// sifting).
    #[doc(alias = "ddResetVarHandled")]
    fn dd_reset_var_handled(&mut self, index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return 0;
        }
        let p = self.perm[index as usize] as usize;
        self.subtables[p].var_handled = 0;
        1
    }

    /// Port of `ddIsVarHandled`: checks whether a variable is already
    /// handled (lazy sifting).
    #[doc(alias = "ddIsVarHandled")]
    fn dd_is_var_handled(&self, index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return -1;
        }
        self.subtables[self.perm[index as usize] as usize].var_handled
    }
}
