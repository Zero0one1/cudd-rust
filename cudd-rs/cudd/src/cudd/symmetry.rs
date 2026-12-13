//! Symmetric sifting (port of `cuddSymmetry.c`).
//!
//! Variables are sifted as in plain sifting, but adjacent variables found
//! to be symmetric are grouped and from then on moved together. Symmetry
//! groups are circular lists through the subtables' `next` fields, as in
//! group sifting.

use std::io::Write;

use super::cudd_int::*;
use super::reorder::{IndexKey, MoveList};
use crate::util::util_qsort;

/// `ddSymmUniqueCompare`: orders variables by decreasing number of keys.
#[doc(alias = "ddSymmUniqueCompare")]
fn dd_symm_unique_compare(p_x: &IndexKey, p_y: &IndexKey) -> i32 {
    p_y.keys.wrapping_sub(p_x.keys)
}

impl DdManager {
    /// Port of `Cudd_SymmProfile`: prints statistics on symmetric variables
    /// (to the manager's `out`).
    #[doc(alias = "Cudd_SymmProfile")]
    pub fn symm_profile(&mut self, lower: i32, upper: i32) {
        let mut total_symm = 0;
        let mut total_symm_groups = 0;

        let mut i = lower;
        while i <= upper {
            if self.subtables[i as usize].next != i as u32 {
                let mut x = i;
                let _ = write!(self.out, "Group:");
                let mut gbot;
                loop {
                    let _ = write!(self.out, "  {}", self.invperm[x as usize]);
                    total_symm += 1;
                    gbot = x;
                    x = self.subtables[x as usize].next as i32;
                    if x == i {
                        break;
                    }
                }
                total_symm_groups += 1;
                i = gbot;
                let _ = writeln!(self.out);
            }
            i += 1;
        }
        let _ = writeln!(self.out, "Total Symmetric = {}", total_symm);
        let _ = writeln!(self.out, "Total Groups = {}", total_symm_groups);
    }

    /// Port of `cuddSymmCheck`: checks for symmetry of `x` and `x+1`.
    /// Returns 1 in case of symmetry; 0 otherwise.
    #[doc(alias = "cuddSymmCheck")]
    pub(crate) fn cudd_symm_check(&self, x: i32, y: i32) -> i32 {
        /* Checks that x and y are not the projection functions.
        ** For x it is sufficient to check whether there is only one
        ** node; indeed, if there is one node, it is the projection function
        ** and it cannot point to y. Hence, if y isn't just the projection
        ** function, it has one arc coming from a layer different from x.
        */
        if self.subtables[x as usize].keys == 1 {
            return 0;
        }
        let yindex = self.invperm[y as usize];
        if self.subtables[y as usize].keys == 1 && self.node(self.vars[yindex as usize]).ref_ == 1 {
            return 0;
        }

        let one = self.dd_one();
        let mut xsymmy = true;
        let mut xsymmyp = true;
        let mut arccount = 0i32;
        let slots = self.subtables[x as usize].slots as usize;
        for i in 0..slots {
            let mut f = self.subtables[x as usize].nodelist[i];
            while f != DdNode::NULL {
                /* Find f1, f0, f11, f10, f01, f00. */
                let f1 = self.cudd_t(f);
                let f0 = self.cudd_e(f).regular();
                let comple = self.cudd_e(f).is_complement();
                let (f11, f10);
                if self.index_of(f1) as i32 == yindex {
                    arccount += 1;
                    f11 = self.cudd_t(f1);
                    f10 = self.cudd_e(f1);
                } else {
                    if self.index_of(f0) as i32 != yindex {
                        /* If f is an isolated projection function it is
                        ** allowed to bypass layer y.
                        */
                        if f1 != one || f0 != one || self.node(f).ref_ != 1 {
                            return 0; /* f bypasses layer y */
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

                if f1 != one || f0 != one || self.node(f).ref_ != 1 {
                    xsymmy &= f01 == f10;
                    xsymmyp &= f11 == f00;
                    if !xsymmy && !xsymmyp {
                        return 0;
                    }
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

        (arccount == total_ref_count) as i32
    }

    /// Port of `cuddSymmSifting`: symmetric sifting algorithm.
    ///
    /// Returns 1 plus the number of symmetric variables if successful; 0
    /// otherwise.
    #[doc(alias = "cuddSymmSifting")]
    pub(crate) fn cudd_symm_sifting(&mut self, lower: i32, upper: i32) -> i32 {
        let size = self.size;

        /* Find order in which to sift variables. */
        let mut var: Vec<IndexKey> = (0..size)
            .map(|i| {
                let x = self.perm[i as usize];
                IndexKey { index: i, keys: self.subtables[x as usize].keys as i32 }
            })
            .collect();

        util_qsort(&mut var, dd_symm_unique_compare);

        /* Initialize the symmetry of each subtable to itself. */
        for i in lower..=upper {
            self.subtables[i as usize].next = i as u32;
        }

        for i in 0..std::cmp::min(self.sift_max_var, size) {
            if self.dd_total_number_swapping >= self.sift_max_swap {
                break;
            }
            if self.time_limit_expired() {
                self.auto_dyn = 0; /* prevent further reordering */
                break;
            }
            if self.termination_requested() {
                self.auto_dyn = 0; /* prevent further reordering */
                break;
            }
            let x = self.perm[var[i as usize].index as usize];
            if x < lower || x > upper {
                continue;
            }
            if self.subtables[x as usize].next == x as u32 {
                let result = self.dd_symm_sifting_aux(x, lower, upper);
                if result == 0 {
                    return 0;
                }
            }
        }

        drop(var);

        let (symvars, _symgroups) = self.dd_symm_summary(lower, upper);

        1 + symvars
    }

    /// Port of `cuddSymmSiftingConv`: symmetric sifting to convergence.
    ///
    /// Returns 1 plus the number of symmetric variables if successful; 0
    /// otherwise.
    #[doc(alias = "cuddSymmSiftingConv")]
    pub(crate) fn cudd_symm_sifting_conv(&mut self, lower: i32, upper: i32) -> i32 {
        let mut initial_size = self.keys.wrapping_sub(self.isolated) as i32;

        let size = self.size;

        /* Find order in which to sift variables. */
        let mut var: Vec<IndexKey> = (0..size)
            .map(|i| {
                let x = self.perm[i as usize];
                IndexKey { index: i, keys: self.subtables[x as usize].keys as i32 }
            })
            .collect();

        util_qsort(&mut var, dd_symm_unique_compare);

        /* Initialize the symmetry of each subtable to itself
        ** for first pass of converging symmetric sifting.
        */
        for i in lower..=upper {
            self.subtables[i as usize].next = i as u32;
        }

        for i in 0..std::cmp::min(self.sift_max_var, self.size) {
            if self.dd_total_number_swapping >= self.sift_max_swap {
                break;
            }
            if self.time_limit_expired() {
                self.auto_dyn = 0; /* prevent further reordering */
                break;
            }
            if self.termination_requested() {
                self.auto_dyn = 0; /* prevent further reordering */
                break;
            }
            let x = self.perm[var[i as usize].index as usize];
            if x < lower || x > upper {
                continue;
            }
            /* Only sift if not in symmetry group already. */
            if self.subtables[x as usize].next == x as u32 {
                let result = self.dd_symm_sifting_aux(x, lower, upper);
                if result == 0 {
                    return 0;
                }
            }
        }

        /* Sifting now until convergence. */
        while initial_size as u32 > self.keys.wrapping_sub(self.isolated) {
            initial_size = self.keys.wrapping_sub(self.isolated) as i32;
            /* Here we consider only one representative for each symmetry class. */
            let mut classes = 0usize;
            let mut x = lower;
            while x <= upper {
                while (x as u32) < self.subtables[x as usize].next {
                    x = self.subtables[x as usize].next as i32;
                }
                /* Here x is the largest index in a group.
                ** Groups consist of adjacent variables.
                ** Hence, the next increment of x will move it to a new group.
                */
                let i = self.invperm[x as usize];
                var[classes].keys = self.subtables[x as usize].keys as i32;
                var[classes].index = i;
                x += 1;
                classes += 1;
            }

            util_qsort(&mut var[..classes], dd_symm_unique_compare);

            /* Now sift. */
            for i in 0..std::cmp::min(self.sift_max_var, classes as i32) {
                if self.dd_total_number_swapping >= self.sift_max_swap {
                    break;
                }
                if self.time_limit_expired() {
                    self.auto_dyn = 0; /* prevent further reordering */
                    break;
                }
                if self.termination_requested() {
                    self.auto_dyn = 0; /* prevent further reordering */
                    break;
                }
                let x = self.perm[var[i as usize].index as usize];
                if x as u32 >= self.subtables[x as usize].next {
                    let result = self.dd_symm_sifting_conv_aux(x, lower, upper);
                    if result == 0 {
                        return 0;
                    }
                }
            } /* for */
        }

        let (symvars, _symgroups) = self.dd_symm_summary(lower, upper);

        drop(var);

        1 + symvars
    }

    /// Port of `ddSymmSiftingAux`: given `xLow <= x <= xHigh` moves `x` up
    /// and down between the boundaries. Finds the best position and does the
    /// required changes. Assumes that `x` is not part of a symmetry group.
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "ddSymmSiftingAux")]
    fn dd_symm_sifting_aux(&mut self, x: i32, x_low: i32, x_high: i32) -> i32 {
        let mut x = x;
        let mut initial_size = self.keys.wrapping_sub(self.isolated) as i32;

        let mut move_down: MoveList = Vec::new();
        let mut move_up: MoveList = Vec::new();

        if (x - x_low) > (x_high - x) {
            /* Will go down first, unless x == xHigh:
            ** Look for consecutive symmetries above x.
            */
            let mut i = x;
            while i > x_low {
                if self.cudd_symm_check(i - 1, i) == 0 {
                    break;
                }
                let topbot = self.subtables[(i - 1) as usize].next; /* find top of i-1's group */
                self.subtables[(i - 1) as usize].next = i as u32;
                self.subtables[x as usize].next = topbot; /* x is bottom of group so its */
                /* next is top of i-1's group */
                i = topbot as i32 + 1; /* add 1 for i--; new i is top of symm group */
                i -= 1;
            }
        } else {
            /* Will go up first unless x == xlow:
            ** Look for consecutive symmetries below x.
            */
            let mut i = x;
            while i < x_high {
                if self.cudd_symm_check(i, i + 1) == 0 {
                    break;
                }
                /* find bottom of i+1's symm group */
                let mut topbot = i + 1;
                while (topbot as u32) < self.subtables[topbot as usize].next {
                    topbot = self.subtables[topbot as usize].next as i32;
                }
                self.subtables[topbot as usize].next = self.subtables[i as usize].next;
                self.subtables[i as usize].next = (i + 1) as u32;
                i = topbot - 1; /* subtract 1 for i++; new i is bottom of group */
                i += 1;
            }
        }

        /* Now x may be in the middle of a symmetry group.
        ** Find bottom of x's symm group.
        */
        while (x as u32) < self.subtables[x as usize].next {
            x = self.subtables[x as usize].next as i32;
        }

        let result;
        if x == x_low {
            /* Sift down */
            if x == x_high {
                return 1; /* just one variable */
            }

            let init_group_size = 1;

            move_down = match self.dd_symm_sifting_down(x, x_high) {
                Some(m) => m,
                None => return 0,
            };
            /* after this point x --> xHigh, unless early term */
            if move_down.is_empty() {
                return 1;
            }

            x = move_down.last().unwrap().y;
            /* Find bottom of x's group */
            let mut i = x;
            while (i as u32) < self.subtables[i as usize].next {
                i = self.subtables[i as usize].next as i32;
            }
            let final_group_size = i - x + 1;

            if init_group_size == final_group_size {
                /* No new symmetry groups detected, return to best position */
                result = self.dd_symm_sifting_backward(&move_down, initial_size);
            } else {
                initial_size = self.keys.wrapping_sub(self.isolated) as i32;
                move_up = match self.dd_symm_sifting_up(x, x_low) {
                    Some(m) => m,
                    None => {
                        self.cudd_free_moves(move_down);
                        return 0;
                    }
                };
                result = self.dd_symm_sifting_backward(&move_up, initial_size);
            }
        } else if self.cudd_next_high(x) > x_high {
            /* Sift up */
            /* Find top of x's symm group */
            let i = x; /* bottom */
            x = self.subtables[x as usize].next as i32; /* top */

            if x == x_low {
                return 1; /* just one big group */
            }

            let init_group_size = i - x + 1;

            move_up = match self.dd_symm_sifting_up(x, x_low) {
                Some(m) => m,
                None => return 0,
            };
            /* after this point x --> xLow, unless early term */
            if move_up.is_empty() {
                return 1;
            }

            x = move_up.last().unwrap().x;
            /* Find top of x's group */
            let i = self.subtables[x as usize].next as i32;
            let final_group_size = x - i + 1;

            if init_group_size == final_group_size {
                /* No new symmetry groups detected, return to best position */
                result = self.dd_symm_sifting_backward(&move_up, initial_size);
            } else {
                initial_size = self.keys.wrapping_sub(self.isolated) as i32;
                move_down = match self.dd_symm_sifting_down(x, x_high) {
                    Some(m) => m,
                    None => {
                        self.cudd_free_moves(move_up);
                        return 0;
                    }
                };
                result = self.dd_symm_sifting_backward(&move_down, initial_size);
            }
        } else if (x - x_low) > (x_high - x) {
            /* must go down first: shorter */
            move_down = match self.dd_symm_sifting_down(x, x_high) {
                Some(m) => m,
                None => return 0,
            };
            /* at this point x == xHigh, unless early term */

            let mut i;
            if let Some(m) = move_down.last() {
                x = m.y; /* x is top here */
                i = x;
                while (i as u32) < self.subtables[i as usize].next {
                    i = self.subtables[i as usize].next as i32;
                }
            } else {
                i = x;
                while (i as u32) < self.subtables[i as usize].next {
                    i = self.subtables[i as usize].next as i32;
                }
                x = self.subtables[i as usize].next as i32;
            }
            let init_group_size = i - x + 1;

            move_up = match self.dd_symm_sifting_up(x, x_low) {
                Some(m) => m,
                None => {
                    self.cudd_free_moves(move_down);
                    return 0;
                }
            };

            if let Some(m) = move_up.last() {
                x = m.x;
                i = self.subtables[x as usize].next as i32;
            } else {
                i = x;
                while (x as u32) < self.subtables[x as usize].next {
                    x = self.subtables[x as usize].next as i32;
                }
            }
            let final_group_size = x - i + 1;

            if init_group_size == final_group_size {
                /* No new symmetry groups detected, return to best position */
                result = self.dd_symm_sifting_backward(&move_up, initial_size);
            } else {
                let md = std::mem::take(&mut move_down);
                self.cudd_free_moves(md);
                initial_size = self.keys.wrapping_sub(self.isolated) as i32;
                move_down = match self.dd_symm_sifting_down(x, x_high) {
                    Some(m) => m,
                    None => {
                        self.cudd_free_moves(move_up);
                        return 0;
                    }
                };
                result = self.dd_symm_sifting_backward(&move_down, initial_size);
            }
        } else {
            /* moving up first: shorter */
            /* Find top of x's symmetry group */
            x = self.subtables[x as usize].next as i32;

            move_up = match self.dd_symm_sifting_up(x, x_low) {
                Some(m) => m,
                None => return 0,
            };
            /* at this point x == xHigh, unless early term */

            let mut i;
            if let Some(m) = move_up.last() {
                x = m.x;
                i = self.subtables[x as usize].next as i32;
            } else {
                while (x as u32) < self.subtables[x as usize].next {
                    x = self.subtables[x as usize].next as i32;
                }
                i = self.subtables[x as usize].next as i32;
            }
            let init_group_size = x - i + 1;

            move_down = match self.dd_symm_sifting_down(x, x_high) {
                Some(m) => m,
                None => {
                    self.cudd_free_moves(move_up);
                    return 0;
                }
            };

            if let Some(m) = move_down.last() {
                x = m.y;
                i = x;
                while (i as u32) < self.subtables[i as usize].next {
                    i = self.subtables[i as usize].next as i32;
                }
            } else {
                i = x;
                x = self.subtables[x as usize].next as i32;
            }
            let final_group_size = i - x + 1;

            if init_group_size == final_group_size {
                /* No new symmetries detected, go back to best position */
                result = self.dd_symm_sifting_backward(&move_down, initial_size);
            } else {
                let mu = std::mem::take(&mut move_up);
                self.cudd_free_moves(mu);
                initial_size = self.keys.wrapping_sub(self.isolated) as i32;
                move_up = match self.dd_symm_sifting_up(x, x_low) {
                    Some(m) => m,
                    None => {
                        self.cudd_free_moves(move_down);
                        return 0;
                    }
                };
                result = self.dd_symm_sifting_backward(&move_up, initial_size);
            }
        }

        self.cudd_free_moves(move_down);
        self.cudd_free_moves(move_up);

        if result == 0 {
            return 0;
        }

        1
    }

    /// Port of `ddSymmSiftingConvAux`: as `ddSymmSiftingAux`, but `x` is
    /// either an isolated variable or the bottom of a symmetry group. All
    /// symmetries may not have been found, because of exceeded growth limit.
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "ddSymmSiftingConvAux")]
    fn dd_symm_sifting_conv_aux(&mut self, x: i32, x_low: i32, x_high: i32) -> i32 {
        let mut x = x;
        let mut initial_size = self.keys.wrapping_sub(self.isolated) as i32;

        let mut move_down: MoveList = Vec::new();
        let mut move_up: MoveList = Vec::new();

        let result;
        if x == x_low {
            /* Sift down */
            let i = self.subtables[x as usize].next as i32;
            let init_group_size = x - i + 1;

            move_down = match self.dd_symm_sifting_down(x, x_high) {
                Some(m) => m,
                None => return 0,
            };
            /* at this point x == xHigh, unless early term */
            if move_down.is_empty() {
                return 1;
            }

            x = move_down.last().unwrap().y;
            let mut i = x;
            while (i as u32) < self.subtables[i as usize].next {
                i = self.subtables[i as usize].next as i32;
            }
            let final_group_size = i - x + 1;

            if init_group_size == final_group_size {
                /* No new symmetries detected, go back to best position */
                result = self.dd_symm_sifting_backward(&move_down, initial_size);
            } else {
                initial_size = self.keys.wrapping_sub(self.isolated) as i32;
                move_up = match self.dd_symm_sifting_up(x, x_low) {
                    Some(m) => m,
                    None => {
                        self.cudd_free_moves(move_down);
                        return 0;
                    }
                };
                result = self.dd_symm_sifting_backward(&move_up, initial_size);
            }
        } else if self.cudd_next_high(x) > x_high {
            /* Sift up */
            /* Find top of x's symm group */
            while (x as u32) < self.subtables[x as usize].next {
                x = self.subtables[x as usize].next as i32;
            }
            let i = x; /* bottom */
            x = self.subtables[x as usize].next as i32; /* top */

            if x == x_low {
                return 1;
            }

            let init_group_size = i - x + 1;

            move_up = match self.dd_symm_sifting_up(x, x_low) {
                Some(m) => m,
                None => return 0,
            };
            /* at this point x == xLow, unless early term */
            if move_up.is_empty() {
                return 1;
            }

            x = move_up.last().unwrap().x;
            let i = self.subtables[x as usize].next as i32;
            let final_group_size = x - i + 1;

            if init_group_size == final_group_size {
                /* No new symmetry groups detected, return to best position */
                result = self.dd_symm_sifting_backward(&move_up, initial_size);
            } else {
                initial_size = self.keys.wrapping_sub(self.isolated) as i32;
                move_down = match self.dd_symm_sifting_down(x, x_high) {
                    Some(m) => m,
                    None => {
                        self.cudd_free_moves(move_up);
                        return 0;
                    }
                };
                result = self.dd_symm_sifting_backward(&move_down, initial_size);
            }
        } else if (x - x_low) > (x_high - x) {
            /* must go down first: shorter */
            move_down = match self.dd_symm_sifting_down(x, x_high) {
                Some(m) => m,
                None => return 0,
            };
            /* at this point x == xHigh, unless early term */

            let mut i;
            if let Some(m) = move_down.last() {
                x = m.y;
                i = x;
                while (i as u32) < self.subtables[i as usize].next {
                    i = self.subtables[i as usize].next as i32;
                }
            } else {
                while (x as u32) < self.subtables[x as usize].next {
                    x = self.subtables[x as usize].next as i32;
                }
                i = x;
                x = self.subtables[x as usize].next as i32;
            }
            let init_group_size = i - x + 1;

            move_up = match self.dd_symm_sifting_up(x, x_low) {
                Some(m) => m,
                None => {
                    self.cudd_free_moves(move_down);
                    return 0;
                }
            };

            if let Some(m) = move_up.last() {
                x = m.x;
                i = self.subtables[x as usize].next as i32;
            } else {
                i = x;
                while (x as u32) < self.subtables[x as usize].next {
                    x = self.subtables[x as usize].next as i32;
                }
            }
            let final_group_size = x - i + 1;

            if init_group_size == final_group_size {
                /* No new symmetry groups detected, return to best position */
                result = self.dd_symm_sifting_backward(&move_up, initial_size);
            } else {
                let md = std::mem::take(&mut move_down);
                self.cudd_free_moves(md);
                initial_size = self.keys.wrapping_sub(self.isolated) as i32;
                move_down = match self.dd_symm_sifting_down(x, x_high) {
                    Some(m) => m,
                    None => {
                        self.cudd_free_moves(move_up);
                        return 0;
                    }
                };
                result = self.dd_symm_sifting_backward(&move_down, initial_size);
            }
        } else {
            /* moving up first: shorter */
            /* Find top of x's symmetry group */
            x = self.subtables[x as usize].next as i32;

            move_up = match self.dd_symm_sifting_up(x, x_low) {
                Some(m) => m,
                None => return 0,
            };
            /* at this point x == xHigh, unless early term */

            let mut i;
            if let Some(m) = move_up.last() {
                x = m.x;
                i = self.subtables[x as usize].next as i32;
            } else {
                i = x;
                while (x as u32) < self.subtables[x as usize].next {
                    x = self.subtables[x as usize].next as i32;
                }
            }
            let init_group_size = x - i + 1;

            move_down = match self.dd_symm_sifting_down(x, x_high) {
                Some(m) => m,
                None => {
                    self.cudd_free_moves(move_up);
                    return 0;
                }
            };

            if let Some(m) = move_down.last() {
                x = m.y;
                i = x;
                while (i as u32) < self.subtables[i as usize].next {
                    i = self.subtables[i as usize].next as i32;
                }
            } else {
                i = x;
                x = self.subtables[x as usize].next as i32;
            }
            let final_group_size = i - x + 1;

            if init_group_size == final_group_size {
                /* No new symmetries detected, go back to best position */
                result = self.dd_symm_sifting_backward(&move_down, initial_size);
            } else {
                let mu = std::mem::take(&mut move_up);
                self.cudd_free_moves(mu);
                initial_size = self.keys.wrapping_sub(self.isolated) as i32;
                move_up = match self.dd_symm_sifting_up(x, x_low) {
                    Some(m) => m,
                    None => {
                        self.cudd_free_moves(move_down);
                        return 0;
                    }
                };
                result = self.dd_symm_sifting_backward(&move_up, initial_size);
            }
        }

        self.cudd_free_moves(move_down);
        self.cudd_free_moves(move_up);

        if result == 0 {
            return 0;
        }

        1
    }

    /// Port of `ddSymmSiftingUp`: moves `x` up until either it reaches the
    /// bound (`xLow`) or the size of the DD heap increases too much. Assumes
    /// that `x` is the top of a symmetry group. Checks `x` for symmetry to
    /// the adjacent variables; if symmetry is found, the symmetry group of
    /// `x` is merged with the symmetry group of the other variable. Returns
    /// the set of moves in case of success; `None` if memory is full.
    #[doc(alias = "ddSymmSiftingUp")]
    fn dd_symm_sifting_up(&mut self, y: i32, x_low: i32) -> Option<MoveList> {
        let mut y = y;
        let mut moves: MoveList = Vec::new();
        let yindex = self.invperm[y as usize];

        /* Initialize the lower bound.
        ** The part of the DD below the bottom of y' group will not change.
        ** The part of the DD above y that does not interact with y will not
        ** change. The rest may vanish in the best case, except for
        ** the nodes at level xLow, which will not vanish, regardless.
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
                let isolated = (self.node(self.vars[zindex as usize]).ref_ == 1) as i32;
                l -= self.subtables[z as usize].keys as i32 - isolated;
            }
        }

        let mut x = self.cudd_next_low(y);
        while x >= x_low && l <= limit_size {
            let gxtop = self.subtables[x as usize].next as i32;
            if self.cudd_symm_check(x, y) != 0 {
                /* Symmetry found, attach symm groups */
                self.subtables[x as usize].next = y as u32;
                let mut i = self.subtables[y as usize].next as i32;
                while self.subtables[i as usize].next != y as u32 {
                    i = self.subtables[i as usize].next as i32;
                }
                self.subtables[i as usize].next = gxtop as u32;
            } else if self.subtables[x as usize].next == x as u32 && self.subtables[y as usize].next == y as u32 {
                /* x and y have self symmetry */
                let xindex = self.invperm[x as usize];
                let size = self.cudd_swap_in_place(x, y);
                if size == 0 {
                    self.cudd_free_moves(moves);
                    return None;
                }
                /* Update the lower bound. */
                if self.cudd_test_interact(xindex, yindex) != 0 {
                    let isolated = (self.node(self.vars[xindex as usize]).ref_ == 1) as i32;
                    l += self.subtables[y as usize].keys as i32 - isolated;
                }
                match self.cudd_new_move(x, y, 0, size) {
                    Some(m) => moves.push(m),
                    None => {
                        self.cudd_free_moves(moves);
                        return None;
                    }
                }
                if size as f64 > limit_size as f64 * self.max_growth {
                    return Some(moves);
                }
                if size < limit_size {
                    limit_size = size;
                }
            } else {
                /* Group move */
                let size = self.dd_symm_group_move(x, y, &mut moves);
                if size == 0 {
                    self.cudd_free_moves(moves);
                    return None;
                }
                /* Update the lower bound. */
                let my = moves.last().unwrap().y;
                let mut z = my;
                loop {
                    let zindex = self.invperm[z as usize];
                    if self.cudd_test_interact(zindex, yindex) != 0 {
                        let isolated = (self.node(self.vars[zindex as usize]).ref_ == 1) as i32;
                        l += self.subtables[z as usize].keys as i32 - isolated;
                    }
                    z = self.subtables[z as usize].next as i32;
                    if z == my {
                        break;
                    }
                }
                if size as f64 > limit_size as f64 * self.max_growth {
                    return Some(moves);
                }
                if size < limit_size {
                    limit_size = size;
                }
            }
            y = gxtop;
            x = self.cudd_next_low(y);
        }

        Some(moves)
    }

    /// Port of `ddSymmSiftingDown`: moves `x` down until either it reaches
    /// the bound (`xHigh`) or the size of the DD heap increases too much.
    /// Assumes that `x` is the bottom of a symmetry group. Returns the set
    /// of moves in case of success; `None` if memory is full.
    #[doc(alias = "ddSymmSiftingDown")]
    fn dd_symm_sifting_down(&mut self, x: i32, x_high: i32) -> Option<MoveList> {
        let mut x = x;
        let mut moves: MoveList = Vec::new();
        /* Initialize R */
        let xindex = self.invperm[x as usize];
        let mut gxtop = self.subtables[x as usize].next as i32;
        let mut size = self.keys.wrapping_sub(self.isolated) as i32;
        let mut limit_size = size;
        let mut r = 0i32;
        let mut z = x_high;
        while z > gxtop {
            let zindex = self.invperm[z as usize];
            if zindex == xindex || self.cudd_test_interact(xindex, zindex) != 0 {
                let isolated = (self.node(self.vars[zindex as usize]).ref_ == 1) as i32;
                r += self.subtables[z as usize].keys as i32 - isolated;
            }
            z -= 1;
        }

        let mut y = self.cudd_next_high(x);
        while y <= x_high && size - r < limit_size {
            let mut gybot = self.subtables[y as usize].next as i32;
            while self.subtables[gybot as usize].next != y as u32 {
                gybot = self.subtables[gybot as usize].next as i32;
            }
            if self.cudd_symm_check(x, y) != 0 {
                /* Symmetry found, attach symm groups */
                gxtop = self.subtables[x as usize].next as i32;
                self.subtables[x as usize].next = y as u32;
                self.subtables[gybot as usize].next = gxtop as u32;
            } else if self.subtables[x as usize].next == x as u32 && self.subtables[y as usize].next == y as u32 {
                /* x and y have self symmetry */
                /* Update upper bound on node decrease. */
                let yindex = self.invperm[y as usize];
                if self.cudd_test_interact(xindex, yindex) != 0 {
                    let isolated = (self.node(self.vars[yindex as usize]).ref_ == 1) as i32;
                    r -= self.subtables[y as usize].keys as i32 - isolated;
                }
                size = self.cudd_swap_in_place(x, y);
                if size == 0 {
                    self.cudd_free_moves(moves);
                    return None;
                }
                match self.cudd_new_move(x, y, 0, size) {
                    Some(m) => moves.push(m),
                    None => {
                        self.cudd_free_moves(moves);
                        return None;
                    }
                }
                if size as f64 > limit_size as f64 * self.max_growth {
                    return Some(moves);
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
                        let isolated = (self.node(self.vars[zindex as usize]).ref_ == 1) as i32;
                        r -= self.subtables[z as usize].keys as i32 - isolated;
                    }
                    z += 1;
                    if z > gybot {
                        break;
                    }
                }
                size = self.dd_symm_group_move(x, y, &mut moves);
                if size == 0 {
                    self.cudd_free_moves(moves);
                    return None;
                }
                if size as f64 > limit_size as f64 * self.max_growth {
                    return Some(moves);
                }
                if size < limit_size {
                    limit_size = size;
                }
                /* Update upper bound on node decrease: second phase. */
                gxtop = self.subtables[gybot as usize].next as i32;
                for z in (gxtop + 1)..=gybot {
                    let zindex = self.invperm[z as usize];
                    if zindex == xindex || self.cudd_test_interact(xindex, zindex) != 0 {
                        let isolated = (self.node(self.vars[zindex as usize]).ref_ == 1) as i32;
                        r += self.subtables[z as usize].keys as i32 - isolated;
                    }
                }
            }
            x = gybot;
            y = self.cudd_next_high(x);
        }

        Some(moves)
    }

    /// Port of `ddSymmGroupMove`: swaps two groups. `x` is assumed to be the
    /// bottom variable of the first group, `y` the top variable of the
    /// second group. Updates the list of moves. Returns the number of keys
    /// in the table if successful; 0 otherwise.
    #[doc(alias = "ddSymmGroupMove")]
    fn dd_symm_group_move(&mut self, x: i32, y: i32, moves: &mut MoveList) -> i32 {
        let (mut x, mut y) = (x, y);
        let mut size = 0;
        let mut swapx = 0;
        let mut swapy = 0;

        debug_assert!(x < y); /* we assume that x < y */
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

        /* Sift the variables of the second group up through the first group. */
        for i in 1..=ysize {
            for _j in 1..=xsize {
                size = self.cudd_swap_in_place(x, y);
                if size == 0 {
                    return 0;
                }
                swapx = x;
                swapy = y;
                y = x;
                x = y - 1;
            }
            y = ytop + i;
            x = y - 1;
        }

        /* fix symmetries */
        y = xtop; /* ytop is now where xtop used to be */
        for _i in 0..(ysize - 1) {
            self.subtables[y as usize].next = (y + 1) as u32;
            y += 1;
        }
        self.subtables[y as usize].next = xtop as u32; /* y is bottom of its group, join */
        /* its symmetry to top of its group */
        x = y + 1;
        let newxtop = x;
        for _i in 0..(xsize - 1) {
            self.subtables[x as usize].next = (x + 1) as u32;
            x += 1;
        }
        self.subtables[x as usize].next = newxtop as u32; /* x is bottom of its group, join */
        /* its symmetry to top of its group */
        /* Store group move */
        match self.cudd_new_move(swapx, swapy, 0, size) {
            Some(m) => moves.push(m),
            None => return 0,
        }

        size
    }

    /// Port of `ddSymmGroupMoveBackward`: undoes the swap of two groups.
    /// Returns the number of keys in the table if successful; 0 otherwise.
    #[doc(alias = "ddSymmGroupMoveBackward")]
    fn dd_symm_group_move_backward(&mut self, x: i32, y: i32) -> i32 {
        let (mut x, mut y) = (x, y);
        let mut size = self.keys.wrapping_sub(self.isolated) as i32;

        debug_assert!(x < y); /* We assume that x < y */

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

        /* Sift the variables of the second group up through the first group. */
        for i in 1..=ysize {
            for _j in 1..=xsize {
                size = self.cudd_swap_in_place(x, y);
                if size == 0 {
                    return 0;
                }
                y = x;
                x = self.cudd_next_low(y);
            }
            y = ytop + i;
            x = y - 1;
        }

        /* Fix symmetries. */
        y = xtop;
        for _i in 0..(ysize - 1) {
            self.subtables[y as usize].next = (y + 1) as u32;
            y += 1;
        }
        self.subtables[y as usize].next = xtop as u32; /* y is bottom of its group, join */
        /* its symmetry to top of its group */
        x = y + 1;
        let newxtop = x;
        for _i in 0..(xsize - 1) {
            self.subtables[x as usize].next = (x + 1) as u32;
            x += 1;
        }
        self.subtables[x as usize].next = newxtop as u32; /* x is bottom of its group, join */
        /* its symmetry to top of its group */

        size
    }

    /// Port of `ddSymmSiftingBackward`: given a set of moves, returns the DD
    /// heap to the position giving the minimum size. In case of ties,
    /// returns to the closest position giving the minimum size. Returns 1
    /// in case of success; 0 otherwise.
    #[doc(alias = "ddSymmSiftingBackward")]
    fn dd_symm_sifting_backward(&mut self, moves: &MoveList, size: i32) -> i32 {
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
            let res = if self.subtables[m.x as usize].next == m.x as u32
                && self.subtables[m.y as usize].next == m.y as u32
            {
                self.cudd_swap_in_place(m.x, m.y)
            } else {
                /* Group move necessary */
                self.dd_symm_group_move_backward(m.x, m.y)
            };
            if res == 0 {
                return 0;
            }
        }

        1
    }

    /// Port of `ddSymmSummary`: counts numbers of symmetric variables and
    /// symmetry groups. Returns `(symvars, symgroups)`.
    #[doc(alias = "ddSymmSummary")]
    fn dd_symm_summary(&self, lower: i32, upper: i32) -> (i32, i32) {
        let mut total_symm = 0;
        let mut total_symm_groups = 0;

        let mut i = lower;
        while i <= upper {
            if self.subtables[i as usize].next != i as u32 {
                total_symm_groups += 1;
                let mut x = i;
                let mut gbot;
                loop {
                    total_symm += 1;
                    gbot = x;
                    x = self.subtables[x as usize].next as i32;
                    if x == i {
                        break;
                    }
                }
                i = gbot;
            }
            i += 1;
        }

        (total_symm, total_symm_groups)
    }
}
