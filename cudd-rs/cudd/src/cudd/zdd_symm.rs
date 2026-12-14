//! Symmetric sifting for ZDDs (port of `cuddZddSymm.c`).
//!
//! Symmetry groups of adjacent levels are circular lists through the `next`
//! field of the ZDD subtables, as in C. Move lists: `None` plays C's
//! `ZDD_MV_OOM`, `Some(list)` a (possibly `NULL`, i.e. empty) list; the
//! last element of a `MoveList` is the C list head.

use std::io::Write;

use super::cudd_h::CuddErrorType;
use super::cudd_int::*;
use super::reorder::{IndexKey, MoveList, CUDD_SWAP_MOVE};
use super::zdd_reord::cudd_zdd_unique_compare;
use crate::util::util_qsort;

impl DdManager {
    /// Port of `Cudd_zddSymmProfile`: prints statistics on symmetric ZDD
    /// variables (to the manager's `out`).
    #[doc(alias = "Cudd_zddSymmProfile")]
    pub fn zdd_symm_profile(&mut self, lower: i32, upper: i32) {
        let mut total_symm = 0;
        let mut total_symm_groups = 0;

        let mut i = lower;
        while i < upper {
            if self.subtable_z[i as usize].next != i as u32 {
                let mut x = i;
                let _ = write!(self.out, "Group:");
                let mut gbot;
                loop {
                    let _ = write!(self.out, "  {}", self.invperm_z[x as usize]);
                    total_symm += 1;
                    gbot = x;
                    x = self.subtable_z[x as usize].next as i32;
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

    /// Port of `cuddZddSymmCheck`: checks for symmetry of `x` and `y`.
    /// Ignores projection functions, unless they are isolated. Returns 1 in
    /// case of symmetry; 0 otherwise.
    #[doc(alias = "cuddZddSymmCheck")]
    pub(crate) fn cudd_zdd_symm_check(&self, x: i32, y: i32) -> i32 {
        let mut xsymmy = 1;
        let mut xsymmyp = 1;
        let mut arccount: i32 = 0;
        let mut total_ref_count: i32 = 0;
        let empty = self.zero;

        let yindex = self.invperm_z[y as usize] as u32;
        let sx = &self.subtable_z[x as usize];
        for i in (0..sx.slots as usize).rev() {
            let mut f = sx.nodelist[i];
            while !f.is_null() {
                /* Find f1, f0, f11, f10, f01, f00 */
                let f1 = self.nodes[f.idx()].t;
                let f0 = self.nodes[f.idx()].e;
                let (f11, f10);
                if self.nodes[f1.idx()].index == yindex {
                    f11 = self.nodes[f1.idx()].t;
                    f10 = self.nodes[f1.idx()].e;
                    if f10 != empty {
                        arccount += 1;
                    }
                } else {
                    if self.nodes[f0.idx()].index != yindex {
                        return 0; /* f bypasses layer y */
                    }
                    f11 = empty;
                    f10 = f1;
                }
                let (f01, f00);
                if self.nodes[f0.idx()].index == yindex {
                    f01 = self.nodes[f0.idx()].t;
                    f00 = self.nodes[f0.idx()].e;
                    if f00 != empty {
                        arccount += 1;
                    }
                } else {
                    f01 = empty;
                    f00 = f0;
                }
                if f01 != f10 {
                    xsymmy = 0;
                }
                if f11 != f00 {
                    xsymmyp = 0;
                }
                if xsymmy == 0 && xsymmyp == 0 {
                    return 0;
                }

                f = self.nodes[f.idx()].next;
            } /* for each element of the collision list */
        } /* for each slot of the subtable */

        /* Calculate the total reference counts of y
        ** whose else arc is not empty.
        */
        let sy = &self.subtable_z[y as usize];
        for i in (0..sy.slots as usize).rev() {
            let mut f = sy.nodelist[i];
            while !f.is_null() {
                if self.nodes[f.idx()].e != empty {
                    total_ref_count = total_ref_count.wrapping_add(self.nodes[f.idx()].ref_ as i32);
                }
                f = self.nodes[f.idx()].next;
            }
        }

        (arccount == total_ref_count) as i32
    }

    /// Port of `cuddZddSymmSifting`: symmetric sifting algorithm for ZDDs.
    ///
    /// Assumes that no dead nodes are present. Returns 1 plus the number of
    /// symmetric variables if successful; 0 otherwise.
    #[doc(alias = "cuddZddSymmSifting")]
    pub(crate) fn cudd_zdd_symm_sifting(&mut self, lower: i32, upper: i32) -> i32 {
        let nvars = self.size_z;

        /* Find order in which to sift variables. */
        let mut var: Vec<IndexKey> = (0..nvars)
            .map(|i| {
                let x = self.perm_z[i as usize];
                IndexKey { index: i, keys: self.subtable_z[x as usize].keys as i32 }
            })
            .collect();

        util_qsort(&mut var, cudd_zdd_unique_compare);

        /* Initialize the symmetry of each subtable to itself. */
        for i in lower..=upper {
            self.subtable_z[i as usize].next = i as u32;
        }

        let iteration = std::cmp::min(self.sift_max_var, nvars);
        for i in 0..iteration {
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
            let x = self.perm_z[var[i as usize].index as usize];
            if x < lower || x > upper {
                continue;
            }
            if self.subtable_z[x as usize].next == x as u32 {
                let result = self.cudd_zdd_symm_sifting_aux(x, lower, upper);
                if result == 0 {
                    return 0;
                }
            }
        }

        drop(var);

        let Some((symvars, _symgroups)) = self.cudd_zdd_symm_summary(lower, upper) else {
            return 0; /* C loops forever (CD-085) */
        };

        1 + symvars
    }

    /// Port of `cuddZddSymmSiftingConv`: symmetric sifting to convergence
    /// algorithm for ZDDs.
    ///
    /// Assumes that no dead nodes are present. Returns 1 plus the number of
    /// symmetric variables if successful; 0 otherwise.
    #[doc(alias = "cuddZddSymmSiftingConv")]
    pub(crate) fn cudd_zdd_symm_sifting_conv(&mut self, lower: i32, upper: i32) -> i32 {
        let mut initial_size = self.keys_z as i32;

        let nvars = self.size_z;

        /* Find order in which to sift variables. */
        let mut var: Vec<IndexKey> = (0..nvars)
            .map(|i| {
                let x = self.perm_z[i as usize];
                IndexKey { index: i, keys: self.subtable_z[x as usize].keys as i32 }
            })
            .collect();

        util_qsort(&mut var, cudd_zdd_unique_compare);

        /* Initialize the symmetry of each subtable to itself
        ** for first pass of converging symmetric sifting.
        */
        for i in lower..=upper {
            self.subtable_z[i as usize].next = i as u32;
        }

        let iteration = std::cmp::min(self.sift_max_var, self.size_z);
        for i in 0..iteration {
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
            let x = self.perm_z[var[i as usize].index as usize];
            if x < lower || x > upper {
                continue;
            }
            /* Only sift if not in symmetry group already. */
            if self.subtable_z[x as usize].next == x as u32 {
                let result = self.cudd_zdd_symm_sifting_aux(x, lower, upper);
                if result == 0 {
                    return 0;
                }
            }
        }

        /* Sifting now until convergence. */
        while initial_size as u32 > self.keys_z {
            initial_size = self.keys_z as i32;

            /* Here we consider only one representative for each symmetry class. */
            let mut classes = 0usize;
            let mut x = lower;
            while x <= upper {
                while (x as u32) < self.subtable_z[x as usize].next {
                    x = self.subtable_z[x as usize].next as i32;
                }
                /* Here x is the largest index in a group.
                ** Groups consists of adjacent variables.
                ** Hence, the next increment of x will move it to a new group.
                */
                let i = self.invperm_z[x as usize];
                var[classes].index = i;
                var[classes].keys = self.subtable_z[x as usize].keys as i32;
                x += 1;
                classes += 1;
            }

            util_qsort(&mut var[..classes], cudd_zdd_unique_compare);

            /* Now sift. The entries of var past `classes` are those of the
            ** previous passes, as in C. */
            let iteration = std::cmp::min(self.sift_max_var, nvars);
            for i in 0..iteration {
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
                let x = self.perm_z[var[i as usize].index as usize];
                if x as u32 >= self.subtable_z[x as usize].next {
                    let result = self.cudd_zdd_symm_sifting_conv_aux(x, lower, upper);
                    if result == 0 {
                        return 0;
                    }
                }
            } /* for */
        }

        let Some((symvars, _symgroups)) = self.cudd_zdd_symm_summary(lower, upper) else {
            return 0; /* C loops forever (CD-085) */
        };

        drop(var);

        1 + symvars
    }

    /// Bottom of the symmetry group of `x` (`while (x < next) x = next;`).
    fn zdd_symm_bottom(&self, x: i32) -> i32 {
        let mut x = x;
        while (x as u32) < self.subtable_z[x as usize].next {
            x = self.subtable_z[x as usize].next as i32;
        }
        x
    }

    /// Port of `cuddZddSymmSiftingAux`: given `x_low <= x <= x_high` moves x
    /// up and down between the boundaries. Finds the best position and does
    /// the required changes. Assumes that x is not part of a symmetry group.
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "cuddZddSymmSiftingAux")]
    fn cudd_zdd_symm_sifting_aux(&mut self, x: i32, x_low: i32, x_high: i32) -> i32 {
        let mut x = x;
        let mut initial_size = self.keys_z as i32;

        let mut move_down: Option<MoveList> = Some(Vec::new());
        let mut move_up: Option<MoveList> = Some(Vec::new());

        /* Look for consecutive symmetries above x. */
        let mut i = x;
        while i > x_low {
            if self.cudd_zdd_symm_check(i - 1, i) == 0 {
                break;
            }
            /* find top of i-1's symmetry */
            let topbot = self.subtable_z[(i - 1) as usize].next;
            self.subtable_z[(i - 1) as usize].next = i as u32;
            self.subtable_z[x as usize].next = topbot;
            /* x is bottom of group so its symmetry is top of i-1's
            group */
            i = topbot as i32 + 1; /* add 1 for i--, new i is top of symm group */
            i -= 1;
        }
        /* Look for consecutive symmetries below x. */
        let mut i = x;
        while i < x_high {
            if self.cudd_zdd_symm_check(i, i + 1) == 0 {
                break;
            }
            /* find bottom of i+1's symm group */
            let topbot = self.zdd_symm_bottom(i + 1);
            self.subtable_z[topbot as usize].next = self.subtable_z[i as usize].next;
            self.subtable_z[i as usize].next = (i + 1) as u32;
            i = topbot - 1; /* add 1 for i++,
                            new i is bottom of symm group */
            i += 1;
        }

        /* Now x maybe in the middle of a symmetry group. */
        let result;
        if x == x_low {
            /* Sift down */
            /* Find bottom of x's symm group */
            x = self.zdd_symm_bottom(x);
            let i = self.subtable_z[x as usize].next as i32;
            let init_group_size = x - i + 1;

            move_down = self.cudd_zdd_symm_sifting_down(x, x_high, initial_size);
            /* after that point x --> x_high, unless early term */
            let Some(md) = &move_down else {
                return self.zdd_symm_aux_out_of_mem(move_down, move_up);
            };
            if md.is_empty() || {
                let y = md.last().unwrap().y;
                self.subtable_z[y as usize].next != y as u32
            } {
                /* symmetry detected may have to make another complete
                pass */
                if let Some(m) = md.last() {
                    x = m.y;
                } else {
                    x = self.subtable_z[x as usize].next as i32;
                }
                let i = self.zdd_symm_bottom(x);
                let final_group_size = i - x + 1;

                if init_group_size == final_group_size {
                    /* No new symmetry groups detected,
                    return to best position */
                    result = self.cudd_zdd_symm_sifting_backward(md, initial_size);
                } else {
                    initial_size = self.keys_z as i32;
                    move_up = self.cudd_zdd_symm_sifting_up(x, x_low, initial_size);
                    let mu = move_up.clone().unwrap_or_default();
                    result = self.cudd_zdd_symm_sifting_backward(&mu, initial_size);
                }
            } else {
                result = self.cudd_zdd_symm_sifting_backward(md, initial_size);
                /* move backward and stop at best position */
            }
        } else if x == x_high {
            /* Sift up */
            /* Find top of x's symm group */
            x = self.zdd_symm_bottom(x);
            x = self.subtable_z[x as usize].next as i32;
            let i = self.zdd_symm_bottom(x);
            let init_group_size = i - x + 1;

            move_up = self.cudd_zdd_symm_sifting_up(x, x_low, initial_size);
            /* after that point x --> x_low, unless early term */
            let Some(mu) = &move_up else {
                return self.zdd_symm_aux_out_of_mem(move_down, move_up);
            };
            if mu.is_empty() || {
                let mx = mu.last().unwrap().x;
                self.subtable_z[mx as usize].next != mx as u32
            } {
                /* symmetry detected may have to make another complete
                pass */
                if let Some(m) = mu.last() {
                    x = m.x;
                } else {
                    x = self.zdd_symm_bottom(x);
                }
                let i = self.subtable_z[x as usize].next as i32;
                let final_group_size = x - i + 1;

                if init_group_size == final_group_size {
                    /* No new symmetry groups detected,
                    return to best position */
                    result = self.cudd_zdd_symm_sifting_backward(mu, initial_size);
                } else {
                    initial_size = self.keys_z as i32;
                    move_down = self.cudd_zdd_symm_sifting_down(x, x_high, initial_size);
                    let md = move_down.clone().unwrap_or_default();
                    result = self.cudd_zdd_symm_sifting_backward(&md, initial_size);
                }
            } else {
                result = self.cudd_zdd_symm_sifting_backward(mu, initial_size);
                /* move backward and stop at best position */
            }
        } else if (x - x_low) > (x_high - x) {
            /* must go down first: shorter */
            /* Find bottom of x's symm group */
            x = self.zdd_symm_bottom(x);

            move_down = self.cudd_zdd_symm_sifting_down(x, x_high, initial_size);
            /* after that point x --> x_high, unless early term */
            let Some(md) = &move_down else {
                return self.zdd_symm_aux_out_of_mem(move_down, move_up);
            };

            if let Some(m) = md.last() {
                x = m.y;
            } else {
                x = self.subtable_z[x as usize].next as i32;
            }
            let i = self.zdd_symm_bottom(x);
            let init_group_size = i - x + 1;

            move_up = self.cudd_zdd_symm_sifting_up(x, x_low, initial_size);
            let Some(mu) = &move_up else {
                return self.zdd_symm_aux_out_of_mem(move_down, move_up);
            };

            if mu.is_empty() || {
                let mx = mu.last().unwrap().x;
                self.subtable_z[mx as usize].next != mx as u32
            } {
                /* symmetry detected may have to make another complete
                pass */
                if let Some(m) = mu.last() {
                    x = m.x;
                } else {
                    x = self.zdd_symm_bottom(x);
                }
                let i = self.subtable_z[x as usize].next as i32;
                let final_group_size = x - i + 1;

                if init_group_size == final_group_size {
                    /* No new symmetry groups detected,
                    return to best position */
                    let mu = mu.clone();
                    result = self.cudd_zdd_symm_sifting_backward(&mu, initial_size);
                } else {
                    let md = move_down.take().unwrap_or_default();
                    self.cudd_free_moves(md);
                    initial_size = self.keys_z as i32;
                    move_down = self.cudd_zdd_symm_sifting_down(x, x_high, initial_size);
                    let md = move_down.clone().unwrap_or_default();
                    result = self.cudd_zdd_symm_sifting_backward(&md, initial_size);
                }
            } else {
                let mu = mu.clone();
                result = self.cudd_zdd_symm_sifting_backward(&mu, initial_size);
                /* move backward and stop at best position */
            }
        } else {
            /* moving up first:shorter */
            /* Find top of x's symmetry group */
            x = self.zdd_symm_bottom(x);
            x = self.subtable_z[x as usize].next as i32;

            move_up = self.cudd_zdd_symm_sifting_up(x, x_low, initial_size);
            /* after that point x --> x_high, unless early term */
            let Some(mu) = &move_up else {
                return self.zdd_symm_aux_out_of_mem(move_down, move_up);
            };

            if let Some(m) = mu.last() {
                x = m.x;
            } else {
                x = self.zdd_symm_bottom(x);
            }
            let i = self.subtable_z[x as usize].next as i32;
            let init_group_size = x - i + 1;

            move_down = self.cudd_zdd_symm_sifting_down(x, x_high, initial_size);
            let Some(md) = &move_down else {
                return self.zdd_symm_aux_out_of_mem(move_down, move_up);
            };

            if md.is_empty() || {
                let y = md.last().unwrap().y;
                self.subtable_z[y as usize].next != y as u32
            } {
                /* symmetry detected may have to make another complete
                pass */
                if let Some(m) = md.last() {
                    x = m.y;
                } else {
                    x = self.subtable_z[x as usize].next as i32;
                }
                let i = self.zdd_symm_bottom(x);
                let final_group_size = i - x + 1;

                if init_group_size == final_group_size {
                    /* No new symmetries detected,
                    go back to best position */
                    let md = md.clone();
                    result = self.cudd_zdd_symm_sifting_backward(&md, initial_size);
                } else {
                    let mu = move_up.take().unwrap_or_default();
                    self.cudd_free_moves(mu);
                    initial_size = self.keys_z as i32;
                    move_up = self.cudd_zdd_symm_sifting_up(x, x_low, initial_size);
                    let mu = move_up.clone().unwrap_or_default();
                    result = self.cudd_zdd_symm_sifting_backward(&mu, initial_size);
                }
            } else {
                let md = md.clone();
                result = self.cudd_zdd_symm_sifting_backward(&md, initial_size);
                /* move backward and stop at best position */
            }
        }

        if result == 0 {
            return self.zdd_symm_aux_out_of_mem(move_down, move_up);
        }

        if let Some(m) = move_down {
            self.cudd_free_moves(m);
        }
        if let Some(m) = move_up {
            self.cudd_free_moves(m);
        }

        1
    }

    /// The `OutOfMem` exit of the symmetric sifting auxiliaries: frees the
    /// lists that are not `ZDD_MV_OOM` (down first, as in C) and returns 0.
    fn zdd_symm_aux_out_of_mem(&mut self, move_down: Option<MoveList>, move_up: Option<MoveList>) -> i32 {
        if let Some(m) = move_down {
            self.cudd_free_moves(m);
        }
        if let Some(m) = move_up {
            self.cudd_free_moves(m);
        }
        0
    }

    /// Port of `cuddZddSymmSiftingConvAux`: given `x_low <= x <= x_high`
    /// moves x up and down between the boundaries. Assumes that x is either
    /// an isolated variable, or it is the bottom of a symmetry group. All
    /// symmetries may not have been found, because of exceeded growth
    /// limit. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "cuddZddSymmSiftingConvAux")]
    fn cudd_zdd_symm_sifting_conv_aux(&mut self, x: i32, x_low: i32, x_high: i32) -> i32 {
        let mut x = x;
        let mut initial_size = self.keys_z as i32;

        let mut move_down: Option<MoveList> = Some(Vec::new());
        let mut move_up: Option<MoveList> = Some(Vec::new());

        let result;
        if x == x_low {
            /* Sift down */
            let i = self.subtable_z[x as usize].next as i32;
            let init_group_size = x - i + 1;

            move_down = self.cudd_zdd_symm_sifting_down(x, x_high, initial_size);
            /* after that point x --> x_high, unless early term */
            let Some(md) = &move_down else {
                return self.zdd_symm_aux_out_of_mem(move_down, move_up);
            };
            if md.is_empty() || {
                let y = md.last().unwrap().y;
                self.subtable_z[y as usize].next != y as u32
            } {
                /* symmetry detected may have to make another complete
                pass */
                if let Some(m) = md.last() {
                    x = m.y;
                } else {
                    x = self.zdd_symm_bottom(x);
                    x = self.subtable_z[x as usize].next as i32;
                }
                let i = self.zdd_symm_bottom(x);
                let final_group_size = i - x + 1;

                if init_group_size == final_group_size {
                    /* No new symmetries detected,
                    go back to best position */
                    let md = md.clone();
                    result = self.cudd_zdd_symm_sifting_backward(&md, initial_size);
                } else {
                    initial_size = self.keys_z as i32;
                    move_up = self.cudd_zdd_symm_sifting_up(x, x_low, initial_size);
                    let mu = move_up.clone().unwrap_or_default();
                    result = self.cudd_zdd_symm_sifting_backward(&mu, initial_size);
                }
            } else {
                let md = md.clone();
                result = self.cudd_zdd_symm_sifting_backward(&md, initial_size);
                /* move backward and stop at best position */
            }
        } else if x == x_high {
            /* Sift up */
            /* Find top of x's symm group */
            x = self.zdd_symm_bottom(x);
            x = self.subtable_z[x as usize].next as i32;
            let i = self.zdd_symm_bottom(x);
            let init_group_size = i - x + 1;

            move_up = self.cudd_zdd_symm_sifting_up(x, x_low, initial_size);
            /* after that point x --> x_low, unless early term */
            let Some(mu) = &move_up else {
                return self.zdd_symm_aux_out_of_mem(move_down, move_up);
            };
            if mu.is_empty() || {
                let mx = mu.last().unwrap().x;
                self.subtable_z[mx as usize].next != mx as u32
            } {
                /* symmetry detected may have to make another complete
                pass */
                if let Some(m) = mu.last() {
                    x = m.x;
                } else {
                    x = self.zdd_symm_bottom(x);
                }
                let i = self.subtable_z[x as usize].next as i32;
                let final_group_size = x - i + 1;

                if init_group_size == final_group_size {
                    /* No new symmetry groups detected,
                    return to best position */
                    let mu = mu.clone();
                    result = self.cudd_zdd_symm_sifting_backward(&mu, initial_size);
                } else {
                    initial_size = self.keys_z as i32;
                    move_down = self.cudd_zdd_symm_sifting_down(x, x_high, initial_size);
                    let md = move_down.clone().unwrap_or_default();
                    result = self.cudd_zdd_symm_sifting_backward(&md, initial_size);
                }
            } else {
                let mu = mu.clone();
                result = self.cudd_zdd_symm_sifting_backward(&mu, initial_size);
                /* move backward and stop at best position */
            }
        } else if (x - x_low) > (x_high - x) {
            /* must go down first: shorter */
            move_down = self.cudd_zdd_symm_sifting_down(x, x_high, initial_size);
            /* after that point x --> x_high */
            let Some(md) = &move_down else {
                return self.zdd_symm_aux_out_of_mem(move_down, move_up);
            };

            if let Some(m) = md.last() {
                x = m.y;
            } else {
                x = self.zdd_symm_bottom(x);
                x = self.subtable_z[x as usize].next as i32;
            }
            let i = self.zdd_symm_bottom(x);
            let init_group_size = i - x + 1;

            move_up = self.cudd_zdd_symm_sifting_up(x, x_low, initial_size);
            let Some(mu) = &move_up else {
                return self.zdd_symm_aux_out_of_mem(move_down, move_up);
            };

            if mu.is_empty() || {
                let mx = mu.last().unwrap().x;
                self.subtable_z[mx as usize].next != mx as u32
            } {
                /* symmetry detected may have to make another complete
                pass */
                if let Some(m) = mu.last() {
                    x = m.x;
                } else {
                    x = self.zdd_symm_bottom(x);
                }
                let i = self.subtable_z[x as usize].next as i32;
                let final_group_size = x - i + 1;

                if init_group_size == final_group_size {
                    /* No new symmetry groups detected,
                    return to best position */
                    let mu = mu.clone();
                    result = self.cudd_zdd_symm_sifting_backward(&mu, initial_size);
                } else {
                    let md = move_down.take().unwrap_or_default();
                    self.cudd_free_moves(md);
                    initial_size = self.keys_z as i32;
                    move_down = self.cudd_zdd_symm_sifting_down(x, x_high, initial_size);
                    let md = move_down.clone().unwrap_or_default();
                    result = self.cudd_zdd_symm_sifting_backward(&md, initial_size);
                }
            } else {
                let mu = mu.clone();
                result = self.cudd_zdd_symm_sifting_backward(&mu, initial_size);
                /* move backward and stop at best position */
            }
        } else {
            /* moving up first:shorter */
            /* Find top of x's symmetry group */
            x = self.subtable_z[x as usize].next as i32;

            move_up = self.cudd_zdd_symm_sifting_up(x, x_low, initial_size);
            /* after that point x --> x_high, unless early term */
            let Some(mu) = &move_up else {
                return self.zdd_symm_aux_out_of_mem(move_down, move_up);
            };

            if let Some(m) = mu.last() {
                x = m.x;
            } else {
                x = self.zdd_symm_bottom(x);
            }
            let i = self.subtable_z[x as usize].next as i32;
            let init_group_size = x - i + 1;

            move_down = self.cudd_zdd_symm_sifting_down(x, x_high, initial_size);
            let Some(md) = &move_down else {
                return self.zdd_symm_aux_out_of_mem(move_down, move_up);
            };

            if md.is_empty() || {
                let y = md.last().unwrap().y;
                self.subtable_z[y as usize].next != y as u32
            } {
                /* symmetry detected may have to make another complete
                pass */
                if let Some(m) = md.last() {
                    x = m.y;
                } else {
                    x = self.zdd_symm_bottom(x);
                    x = self.subtable_z[x as usize].next as i32;
                }
                let i = self.zdd_symm_bottom(x);
                let final_group_size = i - x + 1;

                if init_group_size == final_group_size {
                    /* No new symmetries detected,
                    go back to best position */
                    let md = md.clone();
                    result = self.cudd_zdd_symm_sifting_backward(&md, initial_size);
                } else {
                    let mu = move_up.take().unwrap_or_default();
                    self.cudd_free_moves(mu);
                    initial_size = self.keys_z as i32;
                    move_up = self.cudd_zdd_symm_sifting_up(x, x_low, initial_size);
                    let mu = move_up.clone().unwrap_or_default();
                    result = self.cudd_zdd_symm_sifting_backward(&mu, initial_size);
                }
            } else {
                let md = md.clone();
                result = self.cudd_zdd_symm_sifting_backward(&md, initial_size);
                /* move backward and stop at best position */
            }
        }

        if result == 0 {
            return self.zdd_symm_aux_out_of_mem(move_down, move_up);
        }

        if let Some(m) = move_down {
            self.cudd_free_moves(m);
        }
        if let Some(m) = move_up {
            self.cudd_free_moves(m);
        }

        1
    }

    /// Port of `cuddZddSymmSifting_up`: moves x up until either it reaches
    /// the bound (`x_low`) or the size of the ZDD heap increases too much.
    /// Assumes that x is the top of a symmetry group. Checks x for symmetry
    /// to the adjacent variables. If symmetry is found, the symmetry group of
    /// x is merged with the symmetry group of the other variable. Returns
    /// the set of moves (`None` for `ZDD_MV_OOM`).
    #[doc(alias = "cuddZddSymmSifting_up")]
    fn cudd_zdd_symm_sifting_up(&mut self, x: i32, x_low: i32, initial_size: i32) -> Option<MoveList> {
        let mut x = x;
        let mut limit_size = initial_size;
        let mut moves: MoveList = Vec::new();

        let mut y = self.cudd_zdd_next_low(x);
        let mut stuck = None;
        while y >= x_low {
            let head = (x, y, limit_size, self.zdd_total_number_swapping);
            let gytop = self.subtable_z[y as usize].next;
            if self.cudd_zdd_symm_check(y, x) != 0 {
                /* Symmetry found, attach symm groups */
                self.subtable_z[y as usize].next = x as u32;
                /* C loops forever if the ring misses x (CD-085). */
                let Some(i) = self.zdd_ring_bottom(x) else {
                    self.cudd_free_moves(moves);
                    return None;
                };
                self.subtable_z[i as usize].next = gytop;
            } else if self.subtable_z[x as usize].next == x as u32 && self.subtable_z[y as usize].next == y as u32 {
                /* x and y have self symmetry */
                let size = self.cudd_zdd_swap_in_place(y, x);
                if size == 0 || !self.zdd_record_move(&mut moves, y, x, CUDD_SWAP_MOVE, size) {
                    self.cudd_free_moves(moves);
                    return None;
                }
                if size as f64 > limit_size as f64 * self.max_growth {
                    return Some(moves);
                }
                if size < limit_size {
                    limit_size = size;
                }
            } else {
                /* Group move */
                let size = self.zdd_symm_group_move(y, x, &mut moves);
                if size as f64 > limit_size as f64 * self.max_growth {
                    return Some(moves);
                }
                if size < limit_size {
                    limit_size = size;
                }
            }
            x = gytop as i32;
            y = self.cudd_zdd_next_low(x);
            let same = head == (x, y, limit_size, self.zdd_total_number_swapping);
            if self.zdd_sift_loop_stuck(same, &mut stuck) {
                self.cudd_free_moves(moves);
                return None;
            }
        }

        Some(moves)
    }

    /// Port of `cuddZddSymmSifting_down`: moves x down until either it
    /// reaches the bound (`x_high`) or the size of the ZDD heap increases
    /// too much. Assumes that x is the bottom of a symmetry group. Checks x
    /// for symmetry to the adjacent variables. If symmetry is found, the
    /// symmetry group of x is merged with the symmetry group of the other
    /// variable. Returns the set of moves (`None` for `ZDD_MV_OOM`).
    #[doc(alias = "cuddZddSymmSifting_down")]
    fn cudd_zdd_symm_sifting_down(&mut self, x: i32, x_high: i32, initial_size: i32) -> Option<MoveList> {
        let mut x = x;
        let mut limit_size = initial_size;
        let mut moves: MoveList = Vec::new();

        let mut y = self.cudd_zdd_next_high(x);
        let mut stuck = None;
        while y <= x_high {
            let head = (x, y, limit_size, self.zdd_total_number_swapping);
            /* C loops forever if the ring misses y (CD-085). */
            let Some(gybot) = self.zdd_ring_bottom(y) else {
                self.cudd_free_moves(moves);
                return None;
            };
            let gybot = gybot as u32;
            if self.cudd_zdd_symm_check(x, y) != 0 {
                /* Symmetry found, attach symm groups */
                let gxtop = self.subtable_z[x as usize].next;
                self.subtable_z[x as usize].next = y as u32;
                let Some(i) = self.zdd_ring_bottom(y) else {
                    self.cudd_free_moves(moves);
                    return None;
                };
                self.subtable_z[i as usize].next = gxtop;
            } else if self.subtable_z[x as usize].next == x as u32 && self.subtable_z[y as usize].next == y as u32 {
                /* x and y have self symmetry */
                let size = self.cudd_zdd_swap_in_place(x, y);
                if size == 0 || !self.zdd_record_move(&mut moves, x, y, CUDD_SWAP_MOVE, size) {
                    self.cudd_free_moves(moves);
                    return None;
                }
                if size as f64 > limit_size as f64 * self.max_growth {
                    return Some(moves);
                }
                if size < limit_size {
                    limit_size = size;
                }
            } else {
                /* Group move */
                let size = self.zdd_symm_group_move(x, y, &mut moves);
                if size as f64 > limit_size as f64 * self.max_growth {
                    return Some(moves);
                }
                if size < limit_size {
                    limit_size = size;
                }
            }
            x = gybot as i32;
            y = self.cudd_zdd_next_high(x);
            let same = head == (x, y, limit_size, self.zdd_total_number_swapping);
            if self.zdd_sift_loop_stuck(same, &mut stuck) {
                self.cudd_free_moves(moves);
                return None;
            }
        }

        Some(moves)
    }

    /// Port of `cuddZddSymmSiftingBackward`: given a set of moves, returns
    /// the ZDD heap to the position giving the minimum size. In case of
    /// ties, returns to the closest position giving the minimum size.
    /// Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "cuddZddSymmSiftingBackward")]
    fn cudd_zdd_symm_sifting_backward(&mut self, moves: &MoveList, size: i32) -> i32 {
        let mut size = size;
        let mut i_best: i32 = -1;
        for (i, m) in moves.iter().rev().enumerate() {
            if m.size < size {
                i_best = i as i32;
                size = m.size;
            }
        }

        for (i, m) in moves.iter().rev().enumerate() {
            if i as i32 == i_best {
                break;
            }
            let res;
            if self.subtable_z[m.x as usize].next == m.x as u32 && self.subtable_z[m.y as usize].next == m.y as u32 {
                res = self.cudd_zdd_swap_in_place(m.x, m.y);
                if res == 0 {
                    return 0;
                }
            } else {
                /* Group move necessary */
                res = self.zdd_symm_group_move_backward(m.x, m.y);
            }
            if i_best == -1 && res == size {
                break;
            }
        }

        1
    }

    /// Port of `zdd_group_move` (cuddZddSymm.c): swaps two groups. `x` is
    /// assumed to be the bottom variable of the first group, `y` the top
    /// variable of the second group. Updates the list of moves. Returns the
    /// number of keys in the table if successful; 0 otherwise.
    #[doc(alias = "zdd_group_move")]
    fn zdd_symm_group_move(&mut self, x: i32, y: i32, moves: &mut MoveList) -> i32 {
        let (mut x, mut y) = (x, y);
        let (mut swapx, mut swapy) = (0, 0);
        debug_assert!(x < y);

        /* Find top and bottom for the two groups. */
        let mut gxtop = self.subtable_z[x as usize].next as i32;
        let mut gxbot = x;
        let mut gybot = self.subtable_z[y as usize].next as i32;
        while self.subtable_z[gybot as usize].next != y as u32 {
            gybot = self.subtable_z[gybot as usize].next as i32;
        }
        let mut yprev = gybot;

        while x <= y {
            while y > gxtop {
                /* Set correct symmetries. */
                let mut temp = self.subtable_z[x as usize].next as i32;
                if temp == x {
                    temp = y;
                }
                let mut i = gxtop;
                loop {
                    if self.subtable_z[i as usize].next == x as u32 {
                        self.subtable_z[i as usize].next = y as u32;
                        break;
                    } else {
                        i = self.subtable_z[i as usize].next as i32;
                    }
                }
                if self.subtable_z[y as usize].next != y as u32 {
                    self.subtable_z[x as usize].next = self.subtable_z[y as usize].next;
                } else {
                    self.subtable_z[x as usize].next = x as u32;
                }

                if yprev != y {
                    self.subtable_z[yprev as usize].next = x as u32;
                } else {
                    yprev = x;
                }
                self.subtable_z[y as usize].next = temp as u32;

                let size = self.cudd_zdd_swap_in_place(x, y);
                if size == 0 {
                    let m = std::mem::take(moves);
                    self.cudd_free_moves(m);
                    return 0;
                }
                swapx = x;
                swapy = y;
                y = x;
                x -= 1;
            } /* while y > gxtop */

            /* Trying to find the next y. */
            if self.subtable_z[y as usize].next > y as u32 {
                y = self.subtable_z[y as usize].next as i32;
            }

            yprev = gxtop;
            gxtop += 1;
            gxbot += 1;
            x = gxbot;
        } /* while x <= y, end of group movement */

        let keys = self.keys_z as i32;
        if !self.zdd_record_move(moves, swapx, swapy, CUDD_SWAP_MOVE, keys) {
            let m = std::mem::take(moves);
            self.cudd_free_moves(m);
            return 0;
        }

        self.keys_z as i32
    }

    /// Port of `zdd_group_move_backward` (cuddZddSymm.c): undoes the swap of
    /// two groups. `x` is assumed to be the bottom variable of the first
    /// group, `y` the top variable of the second group. Returns the number
    /// of keys in the table (C's `size`) if successful; 0 otherwise.
    #[doc(alias = "zdd_group_move_backward")]
    fn zdd_symm_group_move_backward(&mut self, x: i32, y: i32) -> i32 {
        let (mut x, mut y) = (x, y);
        let mut size = self.keys_z as i32;
        debug_assert!(x < y);

        /* Find top and bottom of the two groups. */
        let mut gxtop = self.subtable_z[x as usize].next as i32;
        let mut gxbot = x;
        let mut gybot = self.subtable_z[y as usize].next as i32;
        while self.subtable_z[gybot as usize].next != y as u32 {
            gybot = self.subtable_z[gybot as usize].next as i32;
        }
        let mut yprev = gybot;

        while x <= y {
            while y > gxtop {
                /* Set correct symmetries. */
                let mut temp = self.subtable_z[x as usize].next as i32;
                if temp == x {
                    temp = y;
                }
                let mut i = gxtop;
                loop {
                    if self.subtable_z[i as usize].next == x as u32 {
                        self.subtable_z[i as usize].next = y as u32;
                        break;
                    } else {
                        i = self.subtable_z[i as usize].next as i32;
                    }
                }
                if self.subtable_z[y as usize].next != y as u32 {
                    self.subtable_z[x as usize].next = self.subtable_z[y as usize].next;
                } else {
                    self.subtable_z[x as usize].next = x as u32;
                }

                if yprev != y {
                    self.subtable_z[yprev as usize].next = x as u32;
                } else {
                    yprev = x;
                }
                self.subtable_z[y as usize].next = temp as u32;

                size = self.cudd_zdd_swap_in_place(x, y);
                if size == 0 {
                    return 0;
                }
                y = x;
                x -= 1;
            } /* while y > gxtop */

            /* Trying to find the next y. */
            if self.subtable_z[y as usize].next > y as u32 {
                y = self.subtable_z[y as usize].next as i32;
            }

            yprev = gxtop;
            gxtop += 1;
            gxbot += 1;
            x = gxbot;
        } /* while x <= y, end of group movement backward */

        size
    }

    /// Port of `cuddZddSymmSummary`: counts numbers of symmetric variables
    /// and symmetry groups. Returns `Some((symvars, symgroups))`.
    ///
    /// Deviation (C infinite loop, C_DEFECTS CD-085): after
    /// `cuddZddSymmSiftingConv` has sifted stale `var[]` entries the `next`
    /// rings may no longer close, and C's loops never end. The walk is
    /// read-only and deterministic, so C loops forever exactly when the ring
    /// walk does not return to `i` within `size_z` steps (a ring has at most
    /// `size_z` members) or when the outer loop runs more than `size_z`
    /// times (its only state is `i`, which is always in `0..size_z`, so it
    /// has revisited a state). The port returns `None` in those two cases
    /// only (error code `CUDD_INTERNAL_ERROR`; the callers then fail the
    /// reordering instead of going on with broken rings), so whenever C
    /// returns, the result is C's.
    #[doc(alias = "cuddZddSymmSummary")]
    fn cudd_zdd_symm_summary(&mut self, lower: i32, upper: i32) -> Option<(i32, i32)> {
        let mut total_symm = 0;
        let mut total_symm_groups = 0;
        let bound = self.size_z.max(0) as usize;
        let mut outer = 0usize;

        let mut i = lower;
        while i <= upper {
            outer += 1;
            if outer > bound {
                self.error_code = CuddErrorType::InternalError;
                return None; /* C: infinite loop */
            }
            if self.subtable_z[i as usize].next != i as u32 {
                total_symm_groups += 1;
                let mut x = i;
                let mut gbot;
                let mut steps = 0usize;
                loop {
                    total_symm += 1;
                    gbot = x;
                    x = self.subtable_z[x as usize].next as i32;
                    if x == i {
                        break;
                    }
                    steps += 1;
                    if steps >= bound {
                        self.error_code = CuddErrorType::InternalError;
                        return None; /* C: infinite loop */
                    }
                }
                i = gbot;
            }
            i += 1;
        }

        Some((total_symm, total_symm_groups))
    }
}
