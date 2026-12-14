//! Group sifting for ZDDs and the ZDD reordering dispatch (port of
//! `cuddZddGroup.c`).
//!
//! `cuddZddTreeSifting` is the entry point of every ZDD reordering method:
//! it visits the ZDD variable group tree and calls `zddReorderChildren`,
//! which dispatches to the method requested (swapping, sifting, symmetric
//! sifting, group sifting, linear sifting).
//!
//! As in C, groups of adjacent levels are circular lists through the `next`
//! field of the ZDD subtables: the bottom of a group points to its top,
//! every other member to the level below it.

use super::cudd_h::*;
use super::cudd_int::*;
use super::reorder::{IndexKey, MoveList};
use crate::mtr::{MtrNode, MTR_DEFAULT, MTR_FIXED, MTR_MAXHIGH};
use crate::util::util_qsort;

/// Port of `zddUniqueCompareGroup`: comparison function used by qsort to
/// order the variables according to the number of keys in the subtables.
#[doc(alias = "zddUniqueCompareGroup")]
fn zdd_unique_compare_group(p_x: &IndexKey, p_y: &IndexKey) -> i32 {
    p_y.keys.wrapping_sub(p_x.keys)
}

impl DdManager {
    /*-----------------------------------------------------------------------*/
    /* Exported functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `Cudd_MakeZddTreeNode`: creates a new ZDD variable group.
    ///
    /// The group starts at variable index `low` and contains `size`
    /// variables. If the variable already exists, its current position in
    /// the order is known to the manager. If the variable does not exist
    /// yet, the position is assumed to be the same as the index. The group
    /// tree is created if it does not exist yet. Returns the group, or
    /// `None` on failure.
    #[doc(alias = "Cudd_MakeZddTreeNode")]
    pub fn make_zdd_tree_node(&mut self, low: u32, size: u32, type_: u32) -> Option<MtrNode> {
        /* If the variable does not exist yet, the position is assumed to be
        ** the same as the index. Therefore, applications that rely on
        ** Cudd_bddNewVarAtLevel or Cudd_addNewVarAtLevel to create new
        ** variables have to create the variables before they group them.
        */
        let level = if low < self.size_z as u32 { self.perm_z[low as usize] as u32 } else { low };

        /* Unsigned comparison, as in C. */
        if level.wrapping_add(size).wrapping_sub(1) > MTR_MAXHIGH as u32 {
            return None;
        }

        /* If the tree does not exist yet, create it. */
        let tree = match self.tree_z {
            Some(t) => t,
            None => {
                let t = self.mtr.init_group_tree(0, self.size_z);
                self.tree_z = Some(t);
                // C reads invpermZ[0] even when sizeZ == 0.
                self.mtr[t].index = self.invperm_z.first().copied().unwrap_or(0) as u32;
                t
            }
        };

        /* Extend the upper bound of the tree if necessary. This allows the
        ** application to create groups even before the variables are created.
        */
        self.mtr[tree].size = std::cmp::max(self.mtr[tree].size, level.wrapping_add(size));

        /* Create the group. */
        let group = self.mtr.make_group(tree, level, size, type_)?;

        /* Initialize the index field to the index of the variable currently
        ** in position low. This field will be updated by the reordering
        ** procedure to provide a handle to the group once it has been moved.
        */
        self.mtr[group].index = low;

        Some(group)
    }

    /*-----------------------------------------------------------------------*/
    /* Internal functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddZddTreeSifting`: tree sifting algorithm for ZDDs.
    ///
    /// Assumes that a tree representing a group hierarchy is passed as a
    /// parameter. It then reorders each group in postorder fashion by
    /// calling `zddTreeSiftingAux`. Assumes that no dead nodes are present.
    /// Returns 1 if successful; 0 otherwise (symmetric sifting returns 1
    /// plus the number of symmetric variables).
    #[doc(alias = "cuddZddTreeSifting")]
    pub(crate) fn cudd_zdd_tree_sifting(&mut self, method: CuddReorderingType) -> i32 {
        /* If no tree is provided we create a temporary one in which all
        ** variables are in a single group. After reordering this tree is
        ** destroyed.
        */
        let temp_tree = self.tree_z.is_none();
        if temp_tree {
            let t = self.mtr.init_group_tree(0, self.size_z);
            self.tree_z = Some(t);
            // C reads invpermZ[0] even when sizeZ == 0.
            self.mtr[t].index = self.invperm_z.first().copied().unwrap_or(0) as u32;
        }
        let nvars = self.size_z;

        /* Initialize the group of each subtable to itself. Initially
        ** there are no groups. Groups are created according to the tree
        ** structure in postorder fashion.
        */
        for i in 0..nvars {
            self.subtable_z[i as usize].next = i as u32;
        }

        /* Reorder. */
        let tree = self.tree_z;
        let result = self.zdd_tree_sifting_aux(tree, method);

        if temp_tree {
            self.free_zdd_tree();
        }
        result
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `zddTreeSiftingAux`: visits the group tree and reorders each
    /// group in postorder fashion. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "zddTreeSiftingAux")]
    fn zdd_tree_sifting_aux(&mut self, treenode: Option<MtrNode>, method: CuddReorderingType) -> i32 {
        let mut auxnode = treenode;
        while let Some(a) = auxnode {
            if self.mtr[a].child.is_some() {
                let child = self.mtr[a].child;
                if self.zdd_tree_sifting_aux(child, method) == 0 {
                    return 0;
                }
                let res = self.zdd_reorder_children(a, CuddReorderingType::GroupSift);
                if res == 0 {
                    return 0;
                }
            } else if self.mtr[a].size > 1 && self.zdd_reorder_children(a, method) == 0 {
                return 0;
            }
            auxnode = self.mtr[a].younger;
        }

        1
    }

    /// Port of `zddReorderChildren`: reorders the children of a group tree
    /// node according to the options.
    ///
    /// After reordering puts all the variables in the group and/or its
    /// descendents in a single group. This allows hierarchical reordering.
    /// If the variables in the group do not exist yet, simply does nothing.
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "zddReorderChildren")]
    fn zdd_reorder_children(&mut self, treenode: MtrNode, method: CuddReorderingType) -> i32 {
        let (lower, upper) = self.zdd_find_node_hi_lo(treenode);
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
                    result = self.cudd_zdd_swapping(lower, upper, method);
                }
                R::Sift => {
                    result = self.cudd_zdd_sifting(lower, upper);
                }
                R::SiftConverge => loop {
                    let initial_size = self.keys_z;
                    result = self.cudd_zdd_sifting(lower, upper);
                    if initial_size <= self.keys_z {
                        break;
                    }
                    if result == 0 {
                        break;
                    }
                },
                R::SymmSift => {
                    result = self.cudd_zdd_symm_sifting(lower, upper);
                }
                R::SymmSiftConv => {
                    result = self.cudd_zdd_symm_sifting_conv(lower, upper);
                }
                R::GroupSift => {
                    result = self.zdd_group_sifting(lower, upper);
                }
                R::GroupSiftConv => loop {
                    let initial_size = self.keys_z;
                    result = self.zdd_group_sifting(lower, upper);
                    if initial_size <= self.keys_z {
                        break;
                    }
                    if result == 0 {
                        break;
                    }
                },
                R::Linear => {
                    result = self.cudd_zdd_linear_sifting(lower, upper);
                }
                R::LinearConverge => loop {
                    let initial_size = self.keys_z;
                    result = self.cudd_zdd_linear_sifting(lower, upper);
                    if initial_size <= self.keys_z {
                        break;
                    }
                    if result == 0 {
                        break;
                    }
                },
                _ => return 0,
            }
        }

        /* Create a single group for all the variables that were sifted,
        ** so that they will be treated as a single block by successive
        ** invocations of zddGroupSifting.
        */
        self.zdd_merge_groups(treenode, lower, upper);

        result
    }

    /// Port of `zddFindNodeHiLo`: finds the lower and upper bounds of the
    /// group represented by `treenode`. Returns `(lower, upper)`; `upper ==
    /// -1` means that the variables do not exist yet.
    #[doc(alias = "zddFindNodeHiLo")]
    fn zdd_find_node_hi_lo(&self, treenode: MtrNode) -> (i32, i32) {
        let tn = &self.mtr[treenode];
        /* Check whether no variables in this group already exist.
        ** If so, return immediately. The calling procedure will know from
        ** the values of upper that no reordering is needed.
        */
        if tn.low as i32 >= self.size_z {
            return (self.size_z, -1);
        }

        let low = self.perm_z[tn.index as usize];
        let lower = low;
        let high = (low as u32).wrapping_add(tn.size).wrapping_sub(1) as i32;
        let mut upper = 0;

        if high >= self.size_z {
            /* This is the case of a partially existing group. The aim is to
            ** reorder as many variables as safely possible.  If the tree
            ** node is terminal, we just reorder the subset of the group
            ** that is currently in existence.  If the group has
            ** subgroups, then we only reorder those subgroups that are
            ** fully instantiated.  This way we avoid breaking up a group.
            */
            let mut auxnode = tn.child;
            if auxnode.is_none() {
                upper = self.size_z - 1;
            } else {
                /* Search the subgroup that strands the table->sizeZ line.
                ** If the first group starts at 0 and goes past table->sizeZ
                ** upper will get -1, thus correctly signaling that no reordering
                ** should take place.
                */
                while let Some(a) = auxnode {
                    if self.mtr[a].low as i32 >= self.size_z {
                        // C reads `permZ[auxnode->low]` past the variables
                        // in use: an uninitialized entry of the array
                        // (indeterminate value). Such a subgroup cannot
                        // straddle the `sizeZ` line, so it is skipped (as in
                        // the BDD port, see PROGRESS.md, deviations).
                        auxnode = self.mtr[a].younger;
                        continue;
                    }
                    let this_lower = self.perm_z[self.mtr[a].low as usize];
                    let this_upper = this_lower + self.mtr[a].size as i32 - 1;
                    if this_upper >= self.size_z && this_lower < self.size_z {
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

    /// Port of `zddGroupSifting`: sifts from `lower` to `upper`. After
    /// sifting one variable, the group that contains it is marked as
    /// sifted. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "zddGroupSifting")]
    fn zdd_group_sifting(&mut self, lower: i32, upper: i32) -> i32 {
        let nvars = self.size_z;

        /* Order variables to sift. */
        let mut var: Vec<IndexKey> = Vec::with_capacity(nvars as usize);
        let mut sifted = vec![0i32; nvars as usize];

        /* Here we consider only one representative for each group. */
        for i in 0..nvars {
            let x = self.perm_z[i as usize];
            if x as u32 >= self.subtable_z[x as usize].next {
                var.push(IndexKey { index: i, keys: self.subtable_z[x as usize].keys as i32 });
            }
        }
        let classes = var.len() as i32;

        util_qsort(&mut var, zdd_unique_compare_group);

        /* Now sift. */
        for i in 0..std::cmp::min(self.sift_max_var, classes) {
            if self.zdd_total_number_swapping >= self.sift_max_swap {
                break;
            }
            if self.time_limit_expired() {
                self.auto_dyn_z = 0; /* prevent further reordering */
                break;
            }
            if self.termination_requested() {
                self.auto_dyn_z = 0; /* prevent further reordering */
                break;
            }
            let xindex = var[i as usize].index;
            if sifted[xindex as usize] == 1 {
                /* variable already sifted as part of group */
                continue;
            }
            let x = self.perm_z[xindex as usize]; /* find current level of this variable */
            if x < lower || x > upper {
                continue;
            }
            let result = self.zdd_group_sifting_aux(x, lower, upper);
            if result == 0 {
                return 0;
            }

            /* Mark variables in the group just sifted. */
            let mut x = self.perm_z[xindex as usize];
            if x as u32 != self.subtable_z[x as usize].next {
                let x_init = x;
                let mut steps = 0;
                loop {
                    let j = self.invperm_z[x as usize];
                    sifted[j as usize] = 1;
                    x = self.subtable_z[x as usize].next as i32;
                    if x == x_init {
                        break;
                    }
                    /* C loops forever when the ring does not come back to
                    ** x_init within sizeZ steps (CD-085, see zdd_ring_bottom). */
                    steps += 1;
                    if steps >= nvars {
                        return 0;
                    }
                }
            }
        } /* for */

        1
    }

    /// Port of `zddGroupSiftingAux`: sifts one variable up and down until it
    /// has taken all positions. Assumes that `x` is either an isolated
    /// variable, or it is the bottom of a group. The variable being moved is
    /// returned to the best position seen during sifting. Returns 1 in case
    /// of success; 0 otherwise.
    #[doc(alias = "zddGroupSiftingAux")]
    fn zdd_group_sifting_aux(&mut self, x: i32, x_low: i32, x_high: i32) -> i32 {
        let mut x = x;
        let initial_size = self.keys_z as i32;
        let mut moves: MoveList = Vec::new();

        let ok;
        if x == x_low {
            /* Sift down */
            if x == x_high {
                return 1; /* just one variable */
            }
            ok = self.zdd_group_sifting_down(x, x_high, &mut moves) != 0
                /* at this point x == xHigh, unless early term */
                /* move backward and stop at best position */
                && self.zdd_group_sifting_backward(&moves, initial_size) != 0;
        } else if self.cudd_zdd_next_high(x) > x_high {
            /* Sift up */
            /* Find top of x's group */
            x = self.subtable_z[x as usize].next as i32;
            ok = self.zdd_group_sifting_up(x, x_low, &mut moves) != 0
                /* at this point x == xLow, unless early term */
                /* move backward and stop at best position */
                && self.zdd_group_sifting_backward(&moves, initial_size) != 0;
        } else if x - x_low > x_high - x {
            /* must go down first: shorter */
            if self.zdd_group_sifting_down(x, x_high, &mut moves) == 0 {
                ok = false;
            } else {
                /* at this point x == xHigh, unless early term */
                /* Find top of group */
                if let Some(m) = moves.last() {
                    x = m.y;
                }
                while (x as u32) < self.subtable_z[x as usize].next {
                    x = self.subtable_z[x as usize].next as i32;
                }
                x = self.subtable_z[x as usize].next as i32;

                ok = self.zdd_group_sifting_up(x, x_low, &mut moves) != 0
                    /* move backward and stop at best position */
                    && self.zdd_group_sifting_backward(&moves, initial_size) != 0;
            }
        } else {
            /* moving up first: shorter */
            /* Find top of x's group */
            x = self.subtable_z[x as usize].next as i32;
            if self.zdd_group_sifting_up(x, x_low, &mut moves) == 0 {
                ok = false;
            } else {
                /* at this point x == xHigh, unless early term */
                if let Some(m) = moves.last() {
                    x = m.x;
                }
                while (x as u32) < self.subtable_z[x as usize].next {
                    x = self.subtable_z[x as usize].next as i32;
                }

                ok = self.zdd_group_sifting_down(x, x_high, &mut moves) != 0
                    /* move backward and stop at best position */
                    && self.zdd_group_sifting_backward(&moves, initial_size) != 0;
            }
        }

        self.cudd_free_moves(moves);
        if ok {
            1
        } else {
            0
        }
    }

    /// Out-of-memory exit of the group sifting helpers: frees all the moves
    /// and leaves an empty list (`*moves = NULL`).
    fn zdd_group_moves_out_of_mem(&mut self, moves: &mut MoveList) -> i32 {
        let m = std::mem::take(moves);
        self.cudd_free_moves(m);
        0
    }

    /// Port of `zddGroupSiftingUp`: sifts up a variable until either it
    /// reaches position `x_low` or the size of the DD heap increases too
    /// much. Assumes that `y` is the top of a group (or a singleton). Records
    /// all the moves that are appended to the list of moves received as
    /// input. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "zddGroupSiftingUp")]
    fn zdd_group_sifting_up(&mut self, y: i32, x_low: i32, moves: &mut MoveList) -> i32 {
        let mut y = y;
        let mut limit_size = self.keys_z as i32;

        let mut x = self.cudd_zdd_next_low(y);
        let mut stuck = None;
        while x >= x_low {
            let head = (x, y, limit_size, self.zdd_total_number_swapping);
            let gxtop = self.subtable_z[x as usize].next as i32;
            if self.subtable_z[x as usize].next == x as u32 && self.subtable_z[y as usize].next == y as u32 {
                /* x and y are self groups */
                let size = self.cudd_zdd_swap_in_place(x, y);
                if size == 0 || !self.zdd_record_move(moves, x, y, MTR_DEFAULT, size) {
                    return self.zdd_group_moves_out_of_mem(moves);
                }
                if size as f64 > limit_size as f64 * self.max_growth {
                    return 1;
                }
                if size < limit_size {
                    limit_size = size;
                }
            } else {
                /* group move */
                let size = self.zdd_group_move(x, y, moves);
                if size == 0 {
                    return self.zdd_group_moves_out_of_mem(moves);
                }
                if size as f64 > limit_size as f64 * self.max_growth {
                    return 1;
                }
                if size < limit_size {
                    limit_size = size;
                }
            }
            y = gxtop;
            x = self.cudd_zdd_next_low(y);
            let same = head == (x, y, limit_size, self.zdd_total_number_swapping);
            if self.zdd_sift_loop_stuck(same, &mut stuck) {
                return self.zdd_group_moves_out_of_mem(moves);
            }
        }

        1
    }

    /// The ring walk `gybot = next[y]; while (next[gybot] != y) gybot =
    /// next[gybot];` of `zddGroupSiftingDown`: the last member of `y`'s
    /// group ring (the bottom of the group when `y` is its top).
    ///
    /// Deviation (C infinite loop, C_DEFECTS CD-085): converging ZDD
    /// symmetric sifting inside a group tree can leave `next` rings that no
    /// longer pass through `y`; C's walk then never ends. The walk is
    /// read-only and deterministic and a ring has at most `size_z` members,
    /// so it returns to `y` within `size_z` steps or never. Returns `None`
    /// only in the second case, where C does not return at all (the error
    /// code is then `CUDD_INTERNAL_ERROR`); otherwise the result is C's.
    pub(crate) fn zdd_ring_bottom(&mut self, y: i32) -> Option<i32> {
        let mut gybot = self.subtable_z[y as usize].next as i32;
        let mut steps = 0;
        while self.subtable_z[gybot as usize].next != y as u32 {
            gybot = self.subtable_z[gybot as usize].next as i32;
            steps += 1;
            if steps >= self.size_z {
                self.error_code = CuddErrorType::InternalError;
                return None;
            }
        }
        Some(gybot)
    }

    /// No-progress test of the ZDD sifting loops (`zddGroupSiftingUp/Down`,
    /// `cuddZddSymmSifting_up/_down`), called at the end of each iteration
    /// with `same_head` = "no swap was made and `x`, `y`, `limitSize` are
    /// those of the start of the iteration".
    ///
    /// Deviation (C infinite loop, C_DEFECTS CD-085): with the broken `next`
    /// rings left by converging ZDD symmetric sifting, `x`'s group can look
    /// empty (`next[x] > x`); the group move then swaps nothing and the loop
    /// comes back to the same `x` and `y`. The loop body reads only `x`,
    /// `y`, `limitSize`, the `next` array and the unique table (unchanged
    /// without swaps, and so is `keysZ`). When two consecutive iterations
    /// both qualify and leave the same `next` array, the state at the head
    /// of the loop repeats, so C repeats that iteration forever. Its only
    /// lasting effect is at most one more move record per iteration: C
    /// then ends only when `cuddDynamicAllocNode` fails, through the
    /// out-of-memory exit with `CUDD_MEMORY_OUT` (or never, for symmetry
    /// attach rounds that record nothing). The port takes the out-of-memory
    /// exit at once (returns true, error code `CUDD_MEMORY_OUT`). Otherwise
    /// nothing changes, so wherever C ends without exhausting memory the
    /// result is C's. `stuck` carries the `next` array of the previous
    /// qualifying iteration.
    pub(crate) fn zdd_sift_loop_stuck(&mut self, same_head: bool, stuck: &mut Option<Vec<u32>>) -> bool {
        if !same_head {
            *stuck = None;
            return false;
        }
        let next: Vec<u32> = self.subtable_z[..self.size_z as usize].iter().map(|s| s.next).collect();
        if stuck.as_ref() == Some(&next) {
            self.error_code = CuddErrorType::MemoryOut;
            return true;
        }
        *stuck = Some(next);
        false
    }

    /// Port of `zddGroupSiftingDown`: sifts down a variable until it reaches
    /// position `x_high`. Assumes that `x` is the bottom of a group (or a
    /// singleton). Records all the moves. Returns 1 in case of success; 0
    /// otherwise.
    #[doc(alias = "zddGroupSiftingDown")]
    fn zdd_group_sifting_down(&mut self, x: i32, x_high: i32, moves: &mut MoveList) -> i32 {
        let mut x = x;
        /* Initialize R */
        let mut limit_size = self.keys_z as i32;
        let mut y = self.cudd_zdd_next_high(x);
        let mut stuck = None;
        while y <= x_high {
            let head = (x, y, limit_size, self.zdd_total_number_swapping);
            /* Find bottom of y group. */
            let Some(gybot) = self.zdd_ring_bottom(y) else {
                /* C loops forever here (CD-085, see zdd_ring_bottom). */
                return self.zdd_group_moves_out_of_mem(moves);
            };

            if self.subtable_z[x as usize].next == x as u32 && self.subtable_z[y as usize].next == y as u32 {
                /* x and y are self groups */
                let size = self.cudd_zdd_swap_in_place(x, y);
                if size == 0 || !self.zdd_record_move(moves, x, y, MTR_DEFAULT, size) {
                    return self.zdd_group_moves_out_of_mem(moves);
                }
                if size as f64 > limit_size as f64 * self.max_growth {
                    return 1;
                }
                if size < limit_size {
                    limit_size = size;
                }
            } else {
                /* Group move */
                let size = self.zdd_group_move(x, y, moves);
                if size == 0 {
                    return self.zdd_group_moves_out_of_mem(moves);
                }
                if size as f64 > limit_size as f64 * self.max_growth {
                    return 1;
                }
                if size < limit_size {
                    limit_size = size;
                }
            }
            x = gybot;
            y = self.cudd_zdd_next_high(x);
            let same = head == (x, y, limit_size, self.zdd_total_number_swapping);
            if self.zdd_sift_loop_stuck(same, &mut stuck) {
                return self.zdd_group_moves_out_of_mem(moves);
            }
        }

        1
    }

    /// Port of `zddGroupMove`: swaps two groups and records the move.
    /// Returns the number of keys in the DD table in case of success; 0
    /// otherwise.
    #[doc(alias = "zddGroupMove")]
    fn zdd_group_move(&mut self, x: i32, y: i32, moves: &mut MoveList) -> i32 {
        let (mut x, mut y) = (x, y);
        let (mut swapx, mut swapy) = (0, 0);
        debug_assert!(x < y);

        /* Find top, bottom, and size for the two groups. */
        let xbot = x;
        let xtop = self.subtable_z[x as usize].next as i32;
        let xsize = xbot - xtop + 1;
        let mut ybot = y;
        while (ybot as u32) < self.subtable_z[ybot as usize].next {
            ybot = self.subtable_z[ybot as usize].next as i32;
        }
        let ytop = y;
        let ysize = ybot - ytop + 1;

        /* Sift the variables of the second group up through the first group */
        for i in 1..=ysize {
            for _j in 1..=xsize {
                let size = self.cudd_zdd_swap_in_place(x, y);
                if size == 0 {
                    return self.zdd_group_moves_out_of_mem(moves);
                }
                swapx = x;
                swapy = y;
                y = x;
                x = self.cudd_zdd_next_low(y);
            }
            y = ytop + i;
            x = self.cudd_zdd_next_low(y);
        }

        /* fix groups */
        y = xtop; /* ytop is now where xtop used to be */
        for _i in 0..ysize - 1 {
            self.subtable_z[y as usize].next = self.cudd_zdd_next_high(y) as u32;
            y = self.cudd_zdd_next_high(y);
        }
        self.subtable_z[y as usize].next = xtop as u32; /* y is bottom of its group, join */
        /* it to top of its group */
        x = self.cudd_zdd_next_high(y);
        let newxtop = x;
        for _i in 0..xsize - 1 {
            self.subtable_z[x as usize].next = self.cudd_zdd_next_high(x) as u32;
            x = self.cudd_zdd_next_high(x);
        }
        self.subtable_z[x as usize].next = newxtop as u32; /* x is bottom of its group, join */
        /* it to top of its group */

        /* Store group move */
        let keys = self.keys_z as i32;
        if !self.zdd_record_move(moves, swapx, swapy, MTR_DEFAULT, keys) {
            return self.zdd_group_moves_out_of_mem(moves);
        }

        self.keys_z as i32
    }

    /// Port of `zddGroupMoveBackward`: undoes the swap of two groups.
    /// Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "zddGroupMoveBackward")]
    fn zdd_group_move_backward(&mut self, x: i32, y: i32) -> i32 {
        let (mut x, mut y) = (x, y);
        debug_assert!(x < y);

        /* Find top, bottom, and size for the two groups. */
        let xbot = x;
        let xtop = self.subtable_z[x as usize].next as i32;
        let xsize = xbot - xtop + 1;
        let mut ybot = y;
        while (ybot as u32) < self.subtable_z[ybot as usize].next {
            ybot = self.subtable_z[ybot as usize].next as i32;
        }
        let ytop = y;
        let ysize = ybot - ytop + 1;

        /* Sift the variables of the second group up through the first group */
        for i in 1..=ysize {
            for _j in 1..=xsize {
                let size = self.cudd_zdd_swap_in_place(x, y);
                if size == 0 {
                    return 0;
                }
                y = x;
                x = self.cudd_zdd_next_low(y);
            }
            y = ytop + i;
            x = self.cudd_zdd_next_low(y);
        }

        /* fix groups */
        y = xtop;
        for _i in 0..ysize - 1 {
            self.subtable_z[y as usize].next = self.cudd_zdd_next_high(y) as u32;
            y = self.cudd_zdd_next_high(y);
        }
        self.subtable_z[y as usize].next = xtop as u32; /* y is bottom of its group, join */
        /* to its top */
        x = self.cudd_zdd_next_high(y);
        let newxtop = x;
        for _i in 0..xsize - 1 {
            self.subtable_z[x as usize].next = self.cudd_zdd_next_high(x) as u32;
            x = self.cudd_zdd_next_high(x);
        }
        self.subtable_z[x as usize].next = newxtop as u32; /* x is bottom of its group, join */
        /* to its top */

        1
    }

    /// Port of `zddGroupSiftingBackward`: determines the best position for a
    /// variable and returns it there. Returns 1 in case of success; 0
    /// otherwise.
    #[doc(alias = "zddGroupSiftingBackward")]
    fn zdd_group_sifting_backward(&mut self, moves: &MoveList, size: i32) -> i32 {
        let mut size = size;
        for m in moves.iter().rev() {
            if m.size < size {
                size = m.size;
            }
        }

        for m in moves.iter().rev() {
            if m.size == size {
                return 1;
            }
            if self.subtable_z[m.x as usize].next == m.x as u32 && self.subtable_z[m.y as usize].next == m.y as u32 {
                let res = self.cudd_zdd_swap_in_place(m.x, m.y);
                if res == 0 {
                    return 0;
                }
            } else {
                /* Group move necessary */
                let res = self.zdd_group_move_backward(m.x, m.y);
                if res == 0 {
                    return 0;
                }
            }
        }

        1
    }

    /// Port of `zddMergeGroups`: creates a single group from `low` to `high`
    /// and adjusts the index field of the tree node.
    #[doc(alias = "zddMergeGroups")]
    fn zdd_merge_groups(&mut self, treenode: MtrNode, low: i32, high: i32) {
        /* Merge all variables from low to high in one group, unless
        ** this is the topmost group. In such a case we do not merge lest
        ** we lose the symmetry information. */
        if Some(treenode) != self.tree_z {
            for i in low..high {
                self.subtable_z[i as usize].next = (i + 1) as u32;
            }
            self.subtable_z[high as usize].next = low as u32;
        }

        /* Adjust the index fields of the tree nodes. If a node is the
        ** first child of its parent, then the parent may also need adjustment. */
        let saveindex = self.mtr[treenode].index;
        let newindex = self.invperm_z[low as usize] as u32;
        let mut auxnode = treenode;
        loop {
            self.mtr[auxnode].index = newindex;
            match self.mtr[auxnode].parent {
                Some(p) if self.mtr[p].index == saveindex => auxnode = p,
                _ => break,
            }
        }
    }
}
