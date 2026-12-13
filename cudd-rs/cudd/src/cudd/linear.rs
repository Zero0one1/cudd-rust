//! Combined sifting and linear transformations (port of `cuddLinear.c`).
//!
//! At each position of sifting, the linear transformation `x <- x XNOR y`
//! of the two adjacent variables is tried and kept if it reduces the size.
//! The matrix of the accumulated transformations is kept in
//! `DdManager::linear` (rows of `ptruint` words), and persists across
//! reorderings as in C.

use std::io::Write;

use super::cudd_int::*;
use super::reorder::{
    find_link, link_get, link_set, IndexKey, Link, MoveList, CUDD_INVERSE_TRANSFORM_MOVE, CUDD_LINEAR_TRANSFORM_MOVE,
    CUDD_SWAP_MOVE,
};
use crate::util::util_qsort;

/// `BPL`: bits per `ptruint` word.
const BPL: i32 = 64;
/// `LOGBPL`: log2 of `BPL`.
const LOGBPL: i32 = 6;

/// `ddLinearUniqueCompare`: orders variables by decreasing number of keys.
#[doc(alias = "ddLinearUniqueCompare")]
fn dd_linear_unique_compare(p_x: &IndexKey, p_y: &IndexKey) -> i32 {
    p_y.keys.wrapping_sub(p_x.keys)
}

impl DdManager {
    /// Port of `Cudd_PrintLinear`: prints the linear transform matrix (to
    /// the manager's `out`). Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "Cudd_PrintLinear")]
    pub fn print_linear(&mut self) -> i32 {
        let nvars = self.linear_size;
        let words_per_row = ((nvars - 1) >> LOGBPL) + 1;

        for i in 0..nvars {
            for j in 0..words_per_row {
                let mut word = self.linear[(i * words_per_row + j) as usize];
                for _k in 0..BPL {
                    if write!(self.out, "{}", word & 1).is_err() {
                        return 0;
                    }
                    word >>= 1;
                }
            }
            if writeln!(self.out).is_err() {
                return 0;
            }
        }
        1
    }

    /// Port of `Cudd_ReadLinear`: reads an entry of the linear transform
    /// matrix.
    #[doc(alias = "Cudd_ReadLinear")]
    pub fn read_linear(&self, x: i32, y: i32) -> i32 {
        let nvars = self.size;
        let words_per_row = (((nvars - 1) as u64) >> LOGBPL) + 1;

        debug_assert!(self.size == self.linear_size);

        let word = words_per_row.wrapping_mul(x as u64).wrapping_add((y as u64) >> LOGBPL);
        let bit = y & (BPL - 1);
        ((self.linear[word as usize] >> bit) & 1) as i32
    }

    /// Port of `cuddLinearAndSifting`: BDD reduction based on combination of
    /// sifting and linear transformations. Returns 1 if successful; 0
    /// otherwise.
    #[doc(alias = "cuddLinearAndSifting")]
    pub(crate) fn cudd_linear_and_sifting(&mut self, lower: i32, upper: i32) -> i32 {
        let size = self.size;

        if self.linear.is_empty() {
            let result = self.cudd_init_linear();
            if result == 0 {
                return 0;
            }
        } else if self.size != self.linear_size {
            let result = self.cudd_resize_linear();
            if result == 0 {
                return 0;
            }
        }

        /* Find order in which to sift variables. */
        let mut var: Vec<IndexKey> = (0..size)
            .map(|i| {
                let x = self.perm[i as usize];
                IndexKey { index: i, keys: self.subtables[x as usize].keys as i32 }
            })
            .collect();

        util_qsort(&mut var, dd_linear_unique_compare);

        /* Now sift. */
        for i in 0..std::cmp::min(self.sift_max_var, size) {
            let x = self.perm[var[i as usize].index as usize];
            if x < lower || x > upper {
                continue;
            }
            let result = self.dd_linear_and_sifting_aux(x, lower, upper);
            if result == 0 {
                return 0;
            }
        }

        1
    }

    /// Port of `cuddLinearInPlace`: linearly combines two adjacent
    /// variables.
    ///
    /// Specifically, replaces the top variable with the exclusive nor of the
    /// two variables. It assumes that no dead nodes are present on entry to
    /// this procedure. The procedure then guarantees that no dead nodes will
    /// be present when it terminates. Assumes that `x < y`. Returns the
    /// number of keys in the table if successful; 0 otherwise.
    #[doc(alias = "cuddLinearInPlace")]
    pub(crate) fn cudd_linear_in_place(&mut self, x: i32, y: i32) -> i32 {
        debug_assert!(x < y);
        debug_assert!(self.cudd_next_high(x) == y);
        debug_assert!(self.subtables[x as usize].keys != 0);
        debug_assert!(self.subtables[y as usize].keys != 0);
        debug_assert!(self.subtables[x as usize].dead == 0);
        debug_assert!(self.subtables[y as usize].dead == 0);

        let (xu, yu) = (x as usize, y as usize);
        let xindex = self.invperm[xu];
        let yindex = self.invperm[yu];

        if self.cudd_test_interact(xindex, yindex) != 0 {
            /* Get parameters of x subtable. */
            let mut xlist = std::mem::take(&mut self.subtables[xu].nodelist);
            let xslots = self.subtables[xu].slots as usize;
            let xshift = self.subtables[xu].shift;

            /* Get parameters of y subtable. */
            let mut ylist = std::mem::take(&mut self.subtables[yu].nodelist);
            let oldykeys = self.subtables[yu].keys as i32;
            let yslots = self.subtables[yu].slots as usize;
            let yshift = self.subtables[yu].shift;

            let mut newxkeys = 0i32;
            let mut newykeys = oldykeys;

            /* Check whether the two projection functions involved in this
            ** swap are isolated. At the end, we'll be able to tell how many
            ** isolated projection functions are there by checking only these
            ** two functions again. This is done to eliminate the isolated
            ** projection functions from the node count.
            */
            let mut isolated = -(((self.node(self.vars[xindex as usize]).ref_ == 1) as i32)
                + ((self.node(self.vars[yindex as usize]).ref_ == 1) as i32));

            /* The nodes in the x layer are put in a chain.
            ** The chain is handled as a FIFO; g points to the beginning and
            ** last points to the end.
            */
            let mut g = DdNode::NULL;
            let mut last = DdNode::NULL;
            for i in 0..xslots {
                let mut f = xlist[i];
                if f == DdNode::NULL {
                    continue;
                }
                xlist[i] = DdNode::NULL;
                if g == DdNode::NULL {
                    g = f;
                } else {
                    self.nodes[last.idx()].next = f;
                }
                loop {
                    let next = self.nodes[f.idx()].next;
                    if next == DdNode::NULL {
                        break;
                    }
                    f = next;
                } /* while there are elements in the collision chain */
                last = f;
            } /* for each slot of the x subtable */
            /* last is always assigned in the for loop because there is at
            ** least one key */
            self.nodes[last.idx()].next = DdNode::NULL;

            /* Take care of the x nodes that must be re-expressed.
            ** They form a linked list pointed by g.
            */
            let yidx = yindex as u32;
            let mut f = g;
            while f != DdNode::NULL {
                let next = self.nodes[f.idx()].next;
                /* Find f1, f0, f11, f10, f01, f00. */
                let f1 = self.nodes[f.idx()].t;
                debug_assert!(!f1.is_complement());
                let (f11, mut f10);
                if self.nodes[f1.idx()].index == yidx {
                    f11 = self.nodes[f1.idx()].t;
                    f10 = self.nodes[f1.idx()].e;
                } else {
                    f11 = f1;
                    f10 = f1;
                }
                debug_assert!(!f11.is_complement());
                let f0r = self.nodes[f.idx()].e;
                let comple = f0r.is_complement();
                let f0 = f0r.regular();
                let (mut f01, mut f00);
                if self.nodes[f0.idx()].index == yidx {
                    f01 = self.nodes[f0.idx()].t;
                    f00 = self.nodes[f0.idx()].e;
                } else {
                    f01 = f0;
                    f00 = f0;
                }
                if comple {
                    f01 = f01.not();
                    f00 = f00.not();
                }
                /* Decrease ref count of f1. */
                self.cudd_deref(f1);
                /* Create the new T child. */
                let newf1;
                if f11 == f00 {
                    newf1 = f11;
                    self.cudd_ref(newf1);
                } else {
                    /* Check ylist for triple (yindex,f11,f00). */
                    let posn = dd_hash(uptr(f11.ptr()), uptr(f00.ptr()), yshift) as usize;
                    /* For each element newf1 in collision list ylist[posn]. */
                    let (previous_p, cand) = find_link(&ylist, &self.nodes, posn, f11, f00);
                    if self.nodes[cand.idx()].t == f11 && self.nodes[cand.idx()].e == f00 {
                        newf1 = cand;
                        self.cudd_ref(newf1);
                    } else {
                        /* no match */
                        newf1 = match self.cudd_dynamic_alloc_node() {
                            Some(n) => n,
                            None => return self.linear_out_of_mem(xu, yu, xlist, ylist),
                        };
                        {
                            let n = &mut self.nodes[newf1.idx()];
                            n.index = yidx;
                            n.ref_ = 1;
                            n.t = f11;
                            n.e = f00;
                        }
                        /* Insert newf1 in the collision list ylist[posn];
                        ** increase the ref counts of f11 and f00.
                        */
                        newykeys += 1;
                        let head = link_get(&ylist, &self.nodes, previous_p);
                        self.nodes[newf1.idx()].next = head;
                        link_set(&mut ylist, &mut self.nodes, previous_p, newf1);
                        self.cudd_ref(f11);
                        self.cudd_ref(f00.regular());
                    }
                }
                self.nodes[f.idx()].t = newf1;
                debug_assert!(!newf1.is_complement());

                /* Do the same for f0, keeping complement dots into account. */
                /* decrease ref count of f0 */
                self.cudd_deref(f0);
                /* create the new E child */
                let mut newf0;
                if f01 == f10 {
                    newf0 = f01;
                    self.cudd_ref(newf0.regular());
                } else {
                    /* make sure f01 is regular */
                    let newcomplement = f01.is_complement();
                    if newcomplement {
                        f01 = f01.not();
                        f10 = f10.not();
                    }
                    /* Check ylist for triple (yindex,f01,f10). */
                    let posn = dd_hash(uptr(f01.ptr()), uptr(f10.ptr()), yshift) as usize;
                    /* For each element newf0 in collision list ylist[posn]. */
                    let (previous_p, cand) = find_link(&ylist, &self.nodes, posn, f01, f10);
                    if self.nodes[cand.idx()].t == f01 && self.nodes[cand.idx()].e == f10 {
                        newf0 = cand;
                        self.cudd_ref(newf0);
                    } else {
                        /* no match */
                        newf0 = match self.cudd_dynamic_alloc_node() {
                            Some(n) => n,
                            None => return self.linear_out_of_mem(xu, yu, xlist, ylist),
                        };
                        {
                            let n = &mut self.nodes[newf0.idx()];
                            n.index = yidx;
                            n.ref_ = 1;
                            n.t = f01;
                            n.e = f10;
                        }
                        /* Insert newf0 in the collision list ylist[posn];
                        ** increase the ref counts of f01 and f10.
                        */
                        newykeys += 1;
                        let head = link_get(&ylist, &self.nodes, previous_p);
                        self.nodes[newf0.idx()].next = head;
                        link_set(&mut ylist, &mut self.nodes, previous_p, newf0);
                        self.cudd_ref(f01);
                        self.cudd_ref(f10.regular());
                    }
                    if newcomplement {
                        newf0 = newf0.not();
                    }
                }
                self.nodes[f.idx()].e = newf0;

                /* Re-insert the modified f in xlist.
                ** The modified f does not already exists in xlist.
                ** (Because of the uniqueness of the cofactors.)
                */
                let posn = dd_hash(uptr(newf1.ptr()), uptr(newf0.ptr()), xshift) as usize;
                newxkeys += 1;
                let (previous_p, _tmp) = find_link(&xlist, &self.nodes, posn, newf1, newf0);
                let head = link_get(&xlist, &self.nodes, previous_p);
                self.nodes[f.idx()].next = head;
                link_set(&mut xlist, &mut self.nodes, previous_p, f);
                f = next;
            } /* while f != NULL */
            let _ = newxkeys;

            /* GC the y layer. */

            /* For each node f in ylist. */
            for i in 0..yslots {
                let mut previous_p = Link::Slot(i);
                let mut f = ylist[i];
                while f != DdNode::NULL {
                    let next = self.nodes[f.idx()].next;
                    if self.nodes[f.idx()].ref_ == 0 {
                        let t = self.nodes[f.idx()].t;
                        self.cudd_deref(t);
                        let e = self.nodes[f.idx()].e.regular();
                        self.cudd_deref(e);
                        self.cudd_dealloc_node(f);
                        newykeys -= 1;
                    } else {
                        link_set(&mut ylist, &mut self.nodes, previous_p, f);
                        previous_p = Link::Node(f);
                    }
                    f = next;
                } /* while f */
                link_set(&mut ylist, &mut self.nodes, previous_p, DdNode::NULL);
            } /* for every collision list */

            isolated += ((self.node(self.vars[xindex as usize]).ref_ == 1) as i32)
                + ((self.node(self.vars[yindex as usize]).ref_ == 1) as i32);
            self.isolated = self.isolated.wrapping_add(isolated as u32);

            self.subtables[xu].nodelist = xlist;
            self.subtables[yu].nodelist = ylist;

            /* Set the appropriate fields in table. */
            self.subtables[yu].keys = newykeys as u32;

            /* Here we should update the linear combination table
            ** to record that x <- x EXNOR y. This is done by complementing
            ** the (x,y) entry of the table.
            */

            self.keys = self.keys.wrapping_add((newykeys - oldykeys) as u32);

            self.cudd_xor_linear(xindex, yindex);
        }

        self.keys.wrapping_sub(self.isolated) as i32
    }

    /// The `cuddLinearOutOfMem` exit of `cuddLinearInPlace`. Unreachable in
    /// safe Rust (allocation cannot fail); it puts the lists back and
    /// returns 0.
    fn linear_out_of_mem(&mut self, xu: usize, yu: usize, xlist: Vec<DdNode>, ylist: Vec<DdNode>) -> i32 {
        let _ = writeln!(self.err, "Error: cuddLinearInPlace out of memory");
        self.subtables[xu].nodelist = xlist;
        self.subtables[yu].nodelist = ylist;
        0
    }

    /// Port of `cuddUpdateInteractionMatrix`: updates the interaction matrix
    /// after the linear transformation of `xindex` by `yindex`.
    #[doc(alias = "cuddUpdateInteractionMatrix")]
    pub(crate) fn cudd_update_interaction_matrix(&mut self, xindex: i32, yindex: i32) {
        for i in 0..yindex {
            if i != xindex && self.cudd_test_interact(i, yindex) != 0 {
                if i < xindex {
                    self.cudd_set_interact(i, xindex);
                } else {
                    self.cudd_set_interact(xindex, i);
                }
            }
        }
        for i in (yindex + 1)..self.size {
            if i != xindex && self.cudd_test_interact(yindex, i) != 0 {
                if i < xindex {
                    self.cudd_set_interact(i, xindex);
                } else {
                    self.cudd_set_interact(xindex, i);
                }
            }
        }
    }

    /// Port of `cuddInitLinear`: initializes the linear transform matrix to
    /// the identity. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "cuddInitLinear")]
    pub(crate) fn cudd_init_linear(&mut self) -> i32 {
        let nvars = self.size;
        let words_per_row = ((nvars - 1) >> LOGBPL) + 1;
        let words = words_per_row * nvars;
        self.linear = vec![0u64; words as usize];
        self.memused = self.memused.wrapping_add((words as isize as usize).wrapping_mul(SIZEOF_PTR));
        self.linear_size = nvars;
        for i in 0..nvars {
            let word = words_per_row * i + (i >> LOGBPL);
            let bit = i & (BPL - 1);
            self.linear[word as usize] = 1u64 << bit;
        }
        1
    }

    /// Port of `cuddResizeLinear`: resizes the linear transform matrix
    /// after new variables were created. Returns 1 if successful; 0
    /// otherwise.
    #[doc(alias = "cuddResizeLinear")]
    pub(crate) fn cudd_resize_linear(&mut self) -> i32 {
        let old_nvars = self.linear_size;
        let old_words_per_row = ((old_nvars - 1) >> LOGBPL) + 1;
        let old_words = old_words_per_row * old_nvars;
        let old_linear = std::mem::take(&mut self.linear);

        let nvars = self.size;
        let words_per_row = ((nvars - 1) >> LOGBPL) + 1;
        let words = words_per_row * nvars;
        let mut linear = vec![0u64; words as usize];
        self.memused = self
            .memused
            .wrapping_add(((words - old_words) as isize as usize).wrapping_mul(SIZEOF_PTR));

        /* Copy old matrix. */
        for i in 0..old_nvars {
            for j in 0..old_words_per_row {
                let old_word = old_words_per_row * i + j;
                let word = words_per_row * i + j;
                linear[word as usize] = old_linear[old_word as usize];
            }
        }
        drop(old_linear);

        /* Add elements to the diagonal. */
        for i in old_nvars..nvars {
            let word = words_per_row * i + (i >> LOGBPL);
            let bit = i & (BPL - 1);
            linear[word as usize] = 1u64 << bit;
        }
        self.linear = linear;
        self.linear_size = nvars;

        1
    }

    /// Port of `ddLinearAndSiftingAux`: given `xLow <= x <= xHigh` moves `x`
    /// up and down between the boundaries, trying linear transformations at
    /// each step. Finds the best position and does the required changes.
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "ddLinearAndSiftingAux")]
    fn dd_linear_and_sifting_aux(&mut self, x: i32, x_low: i32, x_high: i32) -> i32 {
        let initial_size = self.keys.wrapping_sub(self.isolated) as i32;

        let mut move_down: MoveList = Vec::new();
        let mut move_up: MoveList = Vec::new();

        macro_rules! out_of_mem {
            () => {{
                self.cudd_free_moves(move_down);
                self.cudd_free_moves(move_up);
                return 0;
            }};
        }

        if x == x_low {
            move_down = match self.dd_linear_and_sifting_down(x, x_high, Vec::new()) {
                Some(m) => m,
                None => out_of_mem!(),
            };
            /* At this point x --> xHigh unless bounding occurred. */
            /* Move backward and stop at best position. */
            let result = self.dd_linear_and_sifting_backward(initial_size, &move_down);
            if result == 0 {
                out_of_mem!();
            }
        } else if x == x_high {
            move_up = match self.dd_linear_and_sifting_up(x, x_low, Vec::new()) {
                Some(m) => m,
                None => out_of_mem!(),
            };
            /* At this point x --> xLow unless bounding occurred. */
            /* Move backward and stop at best position. */
            let result = self.dd_linear_and_sifting_backward(initial_size, &move_up);
            if result == 0 {
                out_of_mem!();
            }
        } else if (x - x_low) > (x_high - x) {
            /* must go down first: shorter */
            move_down = match self.dd_linear_and_sifting_down(x, x_high, Vec::new()) {
                Some(m) => m,
                None => out_of_mem!(),
            };
            /* At this point x --> xHigh unless bounding occurred. */
            let undo = match self.dd_undo_moves(&move_down) {
                Some(m) => m,
                None => out_of_mem!(),
            };
            debug_assert!(undo.last().is_none_or(|m| m.x == x));
            move_up = match self.dd_linear_and_sifting_up(x, x_low, undo) {
                Some(m) => m,
                None => out_of_mem!(),
            };
            /* Move backward and stop at best position. */
            let result = self.dd_linear_and_sifting_backward(initial_size, &move_up);
            if result == 0 {
                out_of_mem!();
            }
        } else {
            /* must go up first: shorter */
            move_up = match self.dd_linear_and_sifting_up(x, x_low, Vec::new()) {
                Some(m) => m,
                None => out_of_mem!(),
            };
            /* At this point x --> xLow unless bounding occurred. */
            let undo = match self.dd_undo_moves(&move_up) {
                Some(m) => m,
                None => out_of_mem!(),
            };
            debug_assert!(undo.last().is_none_or(|m| m.y == x));
            move_down = match self.dd_linear_and_sifting_down(x, x_high, undo) {
                Some(m) => m,
                None => out_of_mem!(),
            };
            /* Move backward and stop at best position. */
            let result = self.dd_linear_and_sifting_backward(initial_size, &move_down);
            if result == 0 {
                out_of_mem!();
            }
        }

        self.cudd_free_moves(move_down);
        self.cudd_free_moves(move_up);

        1
    }

    /// Port of `ddLinearAndSiftingUp`: sifts a variable up and applies
    /// linear transformations. Moves `y` up until either it reaches the bound
    /// (`xLow`) or the size of the DD heap increases too much. The new moves
    /// are prepended to `prev_moves`. Returns the set of moves in case of
    /// success; `None` if memory is full.
    #[doc(alias = "ddLinearAndSiftingUp")]
    fn dd_linear_and_sifting_up(&mut self, y: i32, x_low: i32, prev_moves: MoveList) -> Option<MoveList> {
        let mut y = y;
        let mut moves = prev_moves;
        let yindex = self.invperm[y as usize];

        /* Initialize the lower bound.
        ** The part of the DD below y will not change.
        ** The part of the DD above y that does not interact with y will not
        ** change. The rest may vanish in the best case, except for
        ** the nodes at level xLow, which will not vanish, regardless.
        */
        let mut l = self.keys.wrapping_sub(self.isolated) as i32;
        let mut limit_size = l;
        for x in (x_low + 1)..y {
            let xindex = self.invperm[x as usize];
            if self.cudd_test_interact(xindex, yindex) != 0 {
                let isolated = (self.node(self.vars[xindex as usize]).ref_ == 1) as i32;
                l -= self.subtables[x as usize].keys as i32 - isolated;
            }
        }
        let isolated = (self.node(self.vars[yindex as usize]).ref_ == 1) as i32;
        l -= self.subtables[y as usize].keys as i32 - isolated;

        let mut x = self.cudd_next_low(y);
        while x >= x_low && l <= limit_size {
            let xindex = self.invperm[x as usize];
            let mut size = self.cudd_swap_in_place(x, y);
            if size == 0 {
                self.cudd_free_moves(moves);
                return None;
            }
            let mut newsize = self.cudd_linear_in_place(x, y);
            if newsize == 0 {
                self.cudd_free_moves(moves);
                return None;
            }
            let mut mv = match self.cudd_new_move(x, y, CUDD_SWAP_MOVE, 0) {
                Some(m) => m,
                None => {
                    self.cudd_free_moves(moves);
                    return None;
                }
            };
            if newsize >= size {
                /* Undo transformation. The transformation we apply is
                ** its own inverse. Hence, we just apply the transformation
                ** again.
                */
                newsize = self.cudd_linear_in_place(x, y);
                if newsize == 0 {
                    moves.push(mv);
                    self.cudd_free_moves(moves);
                    return None;
                }
            } else if self.cudd_test_interact(xindex, yindex) != 0 {
                size = newsize;
                mv.flags = CUDD_LINEAR_TRANSFORM_MOVE;
                self.cudd_update_interaction_matrix(xindex, yindex);
            }
            mv.size = size;
            moves.push(mv);
            /* Update the lower bound. */
            if self.cudd_test_interact(xindex, yindex) != 0 {
                let isolated = (self.node(self.vars[xindex as usize]).ref_ == 1) as i32;
                l += self.subtables[y as usize].keys as i32 - isolated;
            }
            if size as f64 > limit_size as f64 * self.max_growth {
                break;
            }
            if size < limit_size {
                limit_size = size;
            }
            y = x;
            x = self.cudd_next_low(y);
        }
        Some(moves)
    }

    /// Port of `ddLinearAndSiftingDown`: sifts a variable down and applies
    /// linear transformations. Moves `x` down until either it reaches the
    /// bound (`xHigh`) or the size of the DD heap increases too much. The
    /// new moves are prepended to `prev_moves`. Returns the set of moves in
    /// case of success; `None` if memory is full.
    #[doc(alias = "ddLinearAndSiftingDown")]
    fn dd_linear_and_sifting_down(&mut self, x: i32, x_high: i32, prev_moves: MoveList) -> Option<MoveList> {
        let mut x = x;
        let mut moves = prev_moves;
        /* Initialize R */
        let xindex = self.invperm[x as usize];
        let mut size = self.keys.wrapping_sub(self.isolated) as i32;
        let mut limit_size = size;
        let mut r = 0i32;
        let mut y = x_high;
        while y > x {
            let yindex = self.invperm[y as usize];
            if self.cudd_test_interact(xindex, yindex) != 0 {
                let isolated = (self.node(self.vars[yindex as usize]).ref_ == 1) as u32;
                r = r.wrapping_add(self.subtables[y as usize].keys.wrapping_sub(isolated) as i32);
            }
            y -= 1;
        }

        y = self.cudd_next_high(x);
        while y <= x_high && size - r < limit_size {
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
            let mut newsize = self.cudd_linear_in_place(x, y);
            if newsize == 0 {
                self.cudd_free_moves(moves);
                return None;
            }
            let mut mv = match self.cudd_new_move(x, y, CUDD_SWAP_MOVE, 0) {
                Some(m) => m,
                None => {
                    self.cudd_free_moves(moves);
                    return None;
                }
            };
            if newsize >= size {
                /* Undo transformation. The transformation we apply is
                ** its own inverse. Hence, we just apply the transformation
                ** again.
                */
                newsize = self.cudd_linear_in_place(x, y);
                if newsize == 0 {
                    moves.push(mv);
                    self.cudd_free_moves(moves);
                    return None;
                }
                if newsize != size {
                    let _ = writeln!(
                        self.out,
                        "Change in size after identity transformation! From {} to {}",
                        size, newsize
                    );
                }
            } else if self.cudd_test_interact(xindex, yindex) != 0 {
                size = newsize;
                mv.flags = CUDD_LINEAR_TRANSFORM_MOVE;
                self.cudd_update_interaction_matrix(xindex, yindex);
            }
            mv.size = size;
            moves.push(mv);
            if size as f64 > limit_size as f64 * self.max_growth {
                break;
            }
            if size < limit_size {
                limit_size = size;
            }
            x = y;
            y = self.cudd_next_high(x);
        }
        Some(moves)
    }

    /// Port of `ddLinearAndSiftingBackward`: given a set of moves, returns
    /// the DD heap to the order giving the minimum size. In case of ties,
    /// returns to the closest position giving the minimum size. Returns 1
    /// in case of success; 0 otherwise.
    #[doc(alias = "ddLinearAndSiftingBackward")]
    fn dd_linear_and_sifting_backward(&mut self, size: i32, moves: &MoveList) -> i32 {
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
            if m.flags == CUDD_LINEAR_TRANSFORM_MOVE {
                let res = self.cudd_linear_in_place(m.x, m.y);
                if res == 0 {
                    return 0;
                }
            }
            let res = self.cudd_swap_in_place(m.x, m.y);
            if res == 0 {
                return 0;
            }
            if m.flags == CUDD_INVERSE_TRANSFORM_MOVE {
                let res = self.cudd_linear_in_place(m.x, m.y);
                if res == 0 {
                    return 0;
                }
            }
        }

        1
    }

    /// Port of `ddUndoMoves`: given a set of moves, returns the DD heap to
    /// the order in effect before the moves. Returns a list of the inverse
    /// moves (in the order in which they were applied) if successful;
    /// `None` otherwise.
    #[doc(alias = "ddUndoMoves")]
    fn dd_undo_moves(&mut self, moves: &MoveList) -> Option<MoveList> {
        let mut invmoves: MoveList = Vec::new();

        for m in moves.iter().rev() {
            let mut invmove = match self.cudd_new_move(m.x, m.y, 0, 0) {
                Some(im) => im,
                None => {
                    self.cudd_free_moves(invmoves);
                    return None;
                }
            };
            let size;
            if m.flags == CUDD_SWAP_MOVE {
                invmove.flags = CUDD_SWAP_MOVE;
                size = self.cudd_swap_in_place(m.x, m.y);
                if size == 0 {
                    invmoves.push(invmove);
                    self.cudd_free_moves(invmoves);
                    return None;
                }
            } else if m.flags == CUDD_LINEAR_TRANSFORM_MOVE {
                invmove.flags = CUDD_INVERSE_TRANSFORM_MOVE;
                let s = self.cudd_linear_in_place(m.x, m.y);
                if s == 0 {
                    invmoves.push(invmove);
                    self.cudd_free_moves(invmoves);
                    return None;
                }
                size = self.cudd_swap_in_place(m.x, m.y);
                if size == 0 {
                    invmoves.push(invmove);
                    self.cudd_free_moves(invmoves);
                    return None;
                }
            } else {
                /* must be CUDD_INVERSE_TRANSFORM_MOVE */
                invmove.flags = CUDD_LINEAR_TRANSFORM_MOVE;
                let s = self.cudd_swap_in_place(m.x, m.y);
                if s == 0 {
                    invmoves.push(invmove);
                    self.cudd_free_moves(invmoves);
                    return None;
                }
                size = self.cudd_linear_in_place(m.x, m.y);
                if size == 0 {
                    invmoves.push(invmove);
                    self.cudd_free_moves(invmoves);
                    return None;
                }
            }
            invmove.size = size;
            invmoves.push(invmove);
        }

        Some(invmoves)
    }

    /// Port of `cuddXorLinear`: XORs two rows of the linear transform
    /// matrix and replaces the first row with the result.
    #[doc(alias = "cuddXorLinear")]
    fn cudd_xor_linear(&mut self, x: i32, y: i32) {
        let nvars = self.size;
        let words_per_row = ((nvars - 1) >> LOGBPL) + 1;
        let xstart = words_per_row * x;
        let ystart = words_per_row * y;

        for i in 0..words_per_row {
            let v = self.linear[(ystart + i) as usize];
            self.linear[(xstart + i) as usize] ^= v;
        }
    }
}
