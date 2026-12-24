//! Linear sifting for ZDDs (port of `cuddZddLin.c`).
//!
//! `cuddZddLinearInPlace` combines two adjacent ZDD variables in place.
//! Unlike the BDD linear sifting of `cuddLinear.c`, no transformation
//! matrix is kept: as in C, the sets represented by the ZDDs are changed
//! by the transformations that remain in effect.
//!
//! Move lists: `None` plays C's `CUDD_OUT_OF_MEM`, `Some(list)` a (possibly
//! `NULL`, i.e. empty) list.

use super::cudd_int::*;
use super::reorder::{IndexKey, MoveList, CUDD_INVERSE_TRANSFORM_MOVE, CUDD_LINEAR_TRANSFORM_MOVE, CUDD_SWAP_MOVE};
use super::zdd_reord::cudd_zdd_unique_compare;
use crate::util::util_qsort;

impl DdManager {
    /// Port of `cuddZddLinearSifting`: implementation of the linear sifting
    /// algorithm for ZDDs.
    ///
    /// Assumes that no dead nodes are present. Sifts each variable up and
    /// down applying the XOR transformation, remembering each time the total
    /// size of the DD heap, and selects the best permutation. Returns 1 if
    /// successful; 0 otherwise.
    #[doc(alias = "cuddZddLinearSifting")]
    pub(crate) fn cudd_zdd_linear_sifting(&mut self, lower: i32, upper: i32) -> i32 {
        let size = self.size_z;

        /* Find order in which to sift variables. */
        let mut var: Vec<IndexKey> = (0..size)
            .map(|i| {
                let x = self.perm_z[i as usize];
                IndexKey { index: i, keys: self.subtable_z[x as usize].keys as i32 }
            })
            .collect();

        util_qsort(&mut var, cudd_zdd_unique_compare);

        /* Now sift. */
        for i in 0..std::cmp::min(self.sift_max_var, size) {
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
            let result = self.cudd_zdd_linear_aux(x, lower, upper);
            if result == 0 {
                return 0;
            }
        }

        1
    }

    /// Port of `cuddZddLinearInPlace`: linearly combines two adjacent
    /// variables.
    ///
    /// It assumes that no dead nodes are present on entry to this procedure.
    /// The procedure then guarantees that no dead nodes will be present when
    /// it terminates. Assumes that `x < y`. Returns the number of keys in the
    /// table if successful; 0 otherwise.
    #[doc(alias = "cuddZddLinearInPlace")]
    fn cudd_zdd_linear_in_place(&mut self, x: i32, y: i32) -> i32 {
        debug_assert!(x < y);
        debug_assert!(self.cudd_zdd_next_high(x) == y);

        let (xu, yu) = (x as usize, y as usize);
        let empty = self.zero;

        /* Get parameters of x subtable. */
        let xindex = self.invperm_z[xu];
        let mut xlist = std::mem::take(&mut self.tables.subtable_z[xu].nodelist);
        let oldxkeys = self.subtable_z[xu].keys as i32;
        let xslots = self.subtable_z[xu].slots;
        let xshift = self.subtable_z[xu].shift;
        let mut newxkeys: i32 = 0;

        /* Get parameters of y subtable. */
        let yindex = self.invperm_z[yu];
        let mut ylist = std::mem::take(&mut self.tables.subtable_z[yu].nodelist);
        let oldykeys = self.subtable_z[yu].keys as i32;
        let yslots = self.subtable_z[yu].slots;
        let yshift = self.subtable_z[yu].shift;
        let mut newykeys = oldykeys;

        let (xidx, yidx) = (xindex as u32, yindex as u32);

        /* The nodes in the x layer are put in two chains.  The chain
        ** pointed by g holds the normal nodes. When re-expressed they stay
        ** in the x list. The chain pointed by special holds the elements
        ** that will move to the y list.
        */
        let mut g = DdNode::NULL;
        let mut special = DdNode::NULL;
        for i in 0..xslots as usize {
            let mut f = xlist[i];
            if f.is_null() {
                continue;
            }
            xlist[i] = DdNode::NULL;
            while !f.is_null() {
                let next = self.nodes[f.idx()].next;
                let f1 = self.nodes[f.idx()].t;
                /* if (f1->index == yindex) */
                self.cudd_deref(f1);
                let f0 = self.nodes[f.idx()].e;
                /* if (f0->index == yindex) */
                self.cudd_deref(f0);
                if self.nodes[f1.idx()].index == yidx
                    && self.nodes[f1.idx()].e == empty
                    && self.nodes[f0.idx()].index != yidx
                {
                    self.tables.nodes[f.idx()].next = special;
                    special = f;
                } else {
                    self.tables.nodes[f.idx()].next = g;
                    g = f;
                }
                f = next;
            } /* while there are elements in the collision chain */
        } /* for each slot of the x subtable */

        /* Mark y nodes with pointers from above x. We mark them by
        **  changing their index to x.
        */
        for i in 0..yslots as usize {
            let mut f = ylist[i];
            while !f.is_null() {
                if self.nodes[f.idx()].ref_ != 0 {
                    self.tables.nodes[f.idx()].index = xidx;
                }
                f = self.nodes[f.idx()].next;
            } /* while there are elements in the collision chain */
        } /* for each slot of the y subtable */

        /* Move special nodes to the y list. */
        let mut f = special;
        while !f.is_null() {
            let next = self.nodes[f.idx()].next;
            let f1 = self.nodes[f.idx()].t;
            let f11 = self.nodes[f1.idx()].t;
            self.tables.nodes[f.idx()].t = f11;
            self.cudd_ref(f11);
            let f0 = self.nodes[f.idx()].e;
            self.cudd_ref(f0);
            self.tables.nodes[f.idx()].index = yidx;
            /* Insert at the beginning of the list so that it will be
            ** found first if there is a duplicate. The duplicate will
            ** eventually be moved or garbage collected. No node
            ** re-expression will add a pointer to it.
            */
            let posn = dd_hash(uptr(f11.ptr()), uptr(f0.ptr()), yshift) as usize;
            self.tables.nodes[f.idx()].next = ylist[posn];
            ylist[posn] = f;
            newykeys += 1;
            f = next;
        }

        /* Take care of the remaining x nodes that must be re-expressed.
        ** They form a linked list pointed by g.
        */
        let mut f = g;
        while !f.is_null() {
            let next = self.nodes[f.idx()].next;
            /* Find f1, f0, f11, f10, f01, f00. */
            let f1 = self.nodes[f.idx()].t;
            let (f11, f10);
            if self.nodes[f1.idx()].index == yidx || self.nodes[f1.idx()].index == xidx {
                f11 = self.nodes[f1.idx()].t;
                f10 = self.nodes[f1.idx()].e;
            } else {
                f11 = empty;
                f10 = f1;
            }
            let f0 = self.nodes[f.idx()].e;
            let (f01, f00);
            if self.nodes[f0.idx()].index == yidx || self.nodes[f0.idx()].index == xidx {
                f01 = self.nodes[f0.idx()].t;
                f00 = self.nodes[f0.idx()].e;
            } else {
                f01 = empty;
                f00 = f0;
            }

            /* Create the new T child. */
            let mut newf1;
            if f01 == empty {
                newf1 = f10;
                self.cudd_ref(newf1);
            } else {
                /* Check ylist for triple (yindex, f01, f10). */
                let posn = dd_hash(uptr(f01.ptr()), uptr(f10.ptr()), yshift) as usize;
                /* For each element newf1 in collision list ylist[posn]. */
                newf1 = ylist[posn];
                /* Search the collision chain skipping the marked nodes. */
                while !newf1.is_null() {
                    let n = &self.nodes[newf1.idx()];
                    if n.t == f01 && n.e == f10 && n.index == yidx {
                        self.cudd_ref(newf1);
                        break; /* match */
                    }
                    newf1 = n.next;
                } /* while newf1 */
                if newf1.is_null() {
                    /* no match */
                    newf1 = match self.cudd_dynamic_alloc_node() {
                        Some(n) => n,
                        None => return self.zdd_linear_out_of_mem(xu, yu, xlist, ylist),
                    };
                    {
                        let n = &mut self.tables.nodes[newf1.idx()];
                        n.index = yidx;
                        n.ref_ = 1;
                        n.t = f01;
                        n.e = f10;
                    }
                    /* Insert newf1 in the collision list ylist[pos];
                    ** increase the ref counts of f01 and f10
                    */
                    newykeys += 1;
                    self.tables.nodes[newf1.idx()].next = ylist[posn];
                    ylist[posn] = newf1;
                    self.cudd_ref(f01);
                    self.cudd_ref(f10);
                }
            }
            self.tables.nodes[f.idx()].t = newf1;

            /* Do the same for f0. */
            /* Create the new E child. */
            let mut newf0;
            if f11 == empty {
                newf0 = f00;
                self.cudd_ref(newf0);
            } else {
                /* Check ylist for triple (yindex, f11, f00). */
                let posn = dd_hash(uptr(f11.ptr()), uptr(f00.ptr()), yshift) as usize;
                /* For each element newf0 in collision list ylist[posn]. */
                newf0 = ylist[posn];
                while !newf0.is_null() {
                    let n = &self.nodes[newf0.idx()];
                    if n.t == f11 && n.e == f00 && n.index == yidx {
                        self.cudd_ref(newf0);
                        break; /* match */
                    }
                    newf0 = n.next;
                } /* while newf0 */
                if newf0.is_null() {
                    /* no match */
                    newf0 = match self.cudd_dynamic_alloc_node() {
                        Some(n) => n,
                        None => return self.zdd_linear_out_of_mem(xu, yu, xlist, ylist),
                    };
                    {
                        let n = &mut self.tables.nodes[newf0.idx()];
                        n.index = yidx;
                        n.ref_ = 1;
                        n.t = f11;
                        n.e = f00;
                    }
                    /* Insert newf0 in the collision list ylist[posn];
                    ** increase the ref counts of f11 and f00.
                    */
                    newykeys += 1;
                    self.tables.nodes[newf0.idx()].next = ylist[posn];
                    ylist[posn] = newf0;
                    self.cudd_ref(f11);
                    self.cudd_ref(f00);
                }
            }
            self.tables.nodes[f.idx()].e = newf0;

            /* Re-insert the modified f in xlist.
            ** The modified f does not already exists in xlist.
            ** (Because of the uniqueness of the cofactors.)
            */
            let posn = dd_hash(uptr(newf1.ptr()), uptr(newf0.ptr()), xshift) as usize;
            newxkeys += 1;
            self.tables.nodes[f.idx()].next = xlist[posn];
            xlist[posn] = f;
            f = next;
        } /* while f != NULL */

        /* GC the y layer and move the marked nodes to the x list. */

        /* For each node f in ylist. */
        for i in 0..yslots as usize {
            let mut previous = DdNode::NULL;
            let mut f = ylist[i];
            while !f.is_null() {
                let next = self.nodes[f.idx()].next;
                if self.nodes[f.idx()].ref_ == 0 {
                    let (t, e) = (self.nodes[f.idx()].t, self.nodes[f.idx()].e);
                    self.cudd_deref(t);
                    self.cudd_deref(e);
                    self.cudd_dealloc_node(f);
                    newykeys -= 1;
                    if previous.is_null() {
                        ylist[i] = next;
                    } else {
                        self.tables.nodes[previous.idx()].next = next;
                    }
                } else if self.nodes[f.idx()].index == xidx {
                    /* move marked node */
                    if previous.is_null() {
                        ylist[i] = next;
                    } else {
                        self.tables.nodes[previous.idx()].next = next;
                    }
                    let f1 = self.nodes[f.idx()].t;
                    self.cudd_deref(f1);
                    /* Check ylist for triple (yindex, f1, empty). */
                    let posn = dd_hash(uptr(f1.ptr()), uptr(empty.ptr()), yshift) as usize;
                    /* For each element newf1 in collision list ylist[posn]. */
                    let mut newf1 = ylist[posn];
                    while !newf1.is_null() {
                        let n = &self.nodes[newf1.idx()];
                        if n.t == f1 && n.e == empty && n.index == yidx {
                            self.cudd_ref(newf1);
                            break; /* match */
                        }
                        newf1 = n.next;
                    } /* while newf1 */
                    if newf1.is_null() {
                        /* no match */
                        newf1 = match self.cudd_dynamic_alloc_node() {
                            Some(n) => n,
                            None => return self.zdd_linear_out_of_mem(xu, yu, xlist, ylist),
                        };
                        {
                            let n = &mut self.tables.nodes[newf1.idx()];
                            n.index = yidx;
                            n.ref_ = 1;
                            n.t = f1;
                            n.e = empty;
                        }
                        /* Insert newf1 in the collision list ylist[posn];
                        ** increase the ref counts of f1 and empty.
                        */
                        newykeys += 1;
                        self.tables.nodes[newf1.idx()].next = ylist[posn];
                        ylist[posn] = newf1;
                        if posn == i && previous.is_null() {
                            previous = newf1;
                        }
                        self.cudd_ref(f1);
                        self.cudd_ref(empty);
                    }
                    self.tables.nodes[f.idx()].t = newf1;
                    let f0 = self.nodes[f.idx()].e;
                    /* Insert f in x list. */
                    let posn = dd_hash(uptr(newf1.ptr()), uptr(f0.ptr()), xshift) as usize;
                    newxkeys += 1;
                    newykeys -= 1;
                    self.tables.nodes[f.idx()].next = xlist[posn];
                    xlist[posn] = f;
                } else {
                    previous = f;
                }
                f = next;
            } /* while f */
        } /* for i */

        /* Set the appropriate fields in table. */
        self.tables.subtable_z[xu].nodelist = xlist;
        self.tables.subtable_z[yu].nodelist = ylist;
        self.tables.subtable_z[xu].keys = newxkeys as u32;
        self.tables.subtable_z[yu].keys = newykeys as u32;

        self.tables.keys_z = self
            .keys_z
            .wrapping_add((newxkeys + newykeys - oldxkeys - oldykeys) as u32);

        /* Update univ section; univ[x] remains the same. */
        let ux = self.univ.as_ref().expect("univ")[xu];
        let t = self.nodes[ux.idx()].t;
        self.tables.univ.as_mut().expect("univ")[yu] = t;

        self.keys_z as i32
    }

    /// The `zddSwapOutOfMem` exit of `cuddZddLinearInPlace` (unreachable in
    /// safe Rust). Puts the node lists back.
    fn zdd_linear_out_of_mem(&mut self, xu: usize, yu: usize, xlist: Vec<DdNode>, ylist: Vec<DdNode>) -> i32 {
        use std::io::Write;
        let _ = write!(self.err, "Error: cuddZddSwapInPlace out of memory\n");
        self.tables.subtable_z[xu].nodelist = xlist;
        self.tables.subtable_z[yu].nodelist = ylist;
        0
    }

    /// Port of `cuddZddLinearAux`: given `x_low <= x <= x_high` moves x up
    /// and down between the boundaries. Finds the best position and does the
    /// required changes. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "cuddZddLinearAux")]
    fn cudd_zdd_linear_aux(&mut self, x: i32, x_low: i32, x_high: i32) -> i32 {
        let initial_size = self.keys_z as i32;

        let mut move_down: Option<MoveList> = Some(Vec::new());
        let mut move_up: Option<MoveList> = Some(Vec::new());

        let ok;
        if x == x_low {
            move_down = self.cudd_zdd_linear_down(x, x_high, Vec::new());
            /* At this point x --> xHigh. */
            ok = match &move_down {
                None => false,
                /* Move backward and stop at best position. */
                Some(m) => self.cudd_zdd_linear_backward(initial_size, m) != 0,
            };
        } else if x == x_high {
            move_up = self.cudd_zdd_linear_up(x, x_low, Vec::new());
            /* At this point x --> xLow. */
            ok = match &move_up {
                None => false,
                /* Move backward and stop at best position. */
                Some(m) => self.cudd_zdd_linear_backward(initial_size, m) != 0,
            };
        } else if (x - x_low) > (x_high - x) {
            /* must go down first: shorter */
            move_down = self.cudd_zdd_linear_down(x, x_high, Vec::new());
            /* At this point x --> xHigh. */
            match &move_down {
                None => ok = false,
                Some(md) => {
                    // C does not check cuddZddUndoMoves for CUDD_OUT_OF_MEM
                    // (unreachable here: allocation cannot fail).
                    let undo = self.cudd_zdd_undo_moves(md).unwrap_or_default();
                    move_up = self.cudd_zdd_linear_up(x, x_low, undo);
                    ok = match &move_up {
                        None => false,
                        /* Move backward and stop at best position. */
                        Some(m) => self.cudd_zdd_linear_backward(initial_size, m) != 0,
                    };
                }
            }
        } else {
            move_up = self.cudd_zdd_linear_up(x, x_low, Vec::new());
            /* At this point x --> xHigh. */
            match &move_up {
                None => ok = false,
                Some(mu) => {
                    /* Then move up. */
                    let undo = self.cudd_zdd_undo_moves(mu).unwrap_or_default();
                    move_down = self.cudd_zdd_linear_down(x, x_high, undo);
                    ok = match &move_down {
                        None => false,
                        /* Move backward and stop at best position. */
                        Some(m) => self.cudd_zdd_linear_backward(initial_size, m) != 0,
                    };
                }
            }
        }

        if let Some(m) = move_down {
            self.cudd_free_moves(m);
        }
        if let Some(m) = move_up {
            self.cudd_free_moves(m);
        }

        if ok {
            1
        } else {
            0
        }
    }

    /// Shared body of `cuddZddLinearUp`/`cuddZddLinearDown` after the swap:
    /// applies the transformation, records the move and undoes the
    /// transformation if it does not help. Returns the size, or `None` on
    /// failure. `report` selects the error message that C prints only in
    /// `cuddZddLinearDown`.
    fn zdd_linear_step(&mut self, x: i32, y: i32, moves: &mut MoveList, report: bool) -> Option<i32> {
        let mut size = self.cudd_zdd_swap_in_place(x, y);
        if size == 0 {
            return None;
        }
        let mut newsize = self.cudd_zdd_linear_in_place(x, y);
        if newsize == 0 {
            return None;
        }
        if !self.zdd_record_move(moves, x, y, CUDD_SWAP_MOVE, 0) {
            return None;
        }
        let last = moves.len() - 1;
        if newsize > size {
            /* Undo transformation. The transformation we apply is
            ** its own inverse. Hence, we just apply the transformation
            ** again.
            */
            newsize = self.cudd_zdd_linear_in_place(x, y);
            if newsize == 0 {
                return None;
            }
            if report && newsize != size {
                use std::io::Write;
                let _ = writeln!(
                    self.err,
                    "Change in size after identity transformation! From {} to {}",
                    size, newsize
                );
            }
        } else {
            size = newsize;
            moves[last].flags = CUDD_LINEAR_TRANSFORM_MOVE;
        }
        moves[last].size = size;
        Some(size)
    }

    /// Port of `cuddZddLinearUp`: sifts a variable up applying the XOR
    /// transformation. Moves `y` up until either it reaches the bound
    /// (`x_low`) or the size of the ZDD heap increases too much. Returns the
    /// set of moves (`None` for `CUDD_OUT_OF_MEM`).
    #[doc(alias = "cuddZddLinearUp")]
    fn cudd_zdd_linear_up(&mut self, y: i32, x_low: i32, prev_moves: MoveList) -> Option<MoveList> {
        let mut y = y;
        let mut moves = prev_moves;
        let mut limit_size = self.keys_z as i32;
        let mut x = self.cudd_zdd_next_low(y);
        while x >= x_low {
            let size = match self.zdd_linear_step(x, y, &mut moves, false) {
                Some(s) => s,
                None => {
                    self.cudd_free_moves(moves);
                    return None;
                }
            };
            if size as f64 > limit_size as f64 * self.max_growth {
                break;
            }
            if size < limit_size {
                limit_size = size;
            }
            y = x;
            x = self.cudd_zdd_next_low(y);
        }
        Some(moves)
    }

    /// Port of `cuddZddLinearDown`: sifts a variable down and applies the
    /// XOR transformation. Moves `x` down until either it reaches the bound
    /// (`x_high`) or the size of the ZDD heap increases too much. Returns the
    /// set of moves (`None` for `CUDD_OUT_OF_MEM`).
    #[doc(alias = "cuddZddLinearDown")]
    fn cudd_zdd_linear_down(&mut self, x: i32, x_high: i32, prev_moves: MoveList) -> Option<MoveList> {
        let mut x = x;
        let mut moves = prev_moves;
        let mut limit_size = self.keys_z as i32;
        let mut y = self.cudd_zdd_next_high(x);
        while y <= x_high {
            let size = match self.zdd_linear_step(x, y, &mut moves, true) {
                Some(s) => s,
                None => {
                    self.cudd_free_moves(moves);
                    return None;
                }
            };
            if size as f64 > limit_size as f64 * self.max_growth {
                break;
            }
            if size < limit_size {
                limit_size = size;
            }
            x = y;
            y = self.cudd_zdd_next_high(x);
        }
        Some(moves)
    }

    /// Port of `cuddZddLinearBackward`: given a set of moves, returns the ZDD
    /// heap to the position giving the minimum size. In case of ties,
    /// returns to the closest position giving the minimum size. Returns 1 in
    /// case of success; 0 otherwise.
    #[doc(alias = "cuddZddLinearBackward")]
    fn cudd_zdd_linear_backward(&mut self, size: i32, moves: &MoveList) -> i32 {
        let mut size = size;
        /* Find the minimum size among moves. */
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
                let res = self.cudd_zdd_linear_in_place(m.x, m.y);
                if res == 0 {
                    return 0;
                }
            }
            let res = self.cudd_zdd_swap_in_place(m.x, m.y);
            if res == 0 {
                return 0;
            }
            if m.flags == CUDD_INVERSE_TRANSFORM_MOVE {
                let res = self.cudd_zdd_linear_in_place(m.x, m.y);
                if res == 0 {
                    return 0;
                }
            }
        }

        1
    }

    /// Port of `cuddZddUndoMoves`: given a set of moves, returns the ZDD heap
    /// to the order in effect before the moves. Returns the list of inverse
    /// moves (`None` for `CUDD_OUT_OF_MEM`).
    #[doc(alias = "cuddZddUndoMoves")]
    fn cudd_zdd_undo_moves(&mut self, moves: &MoveList) -> Option<MoveList> {
        let mut invmoves: MoveList = Vec::new();

        for m in moves.iter().rev() {
            let Some(invmove) = self.cudd_new_move(m.x, m.y, 0, 0) else {
                self.cudd_free_moves(invmoves);
                return None;
            };
            invmoves.push(invmove);
            let last = invmoves.len() - 1;
            let mut size;
            if m.flags == CUDD_SWAP_MOVE {
                invmoves[last].flags = CUDD_SWAP_MOVE;
                size = self.cudd_zdd_swap_in_place(m.x, m.y);
                if size == 0 {
                    self.cudd_free_moves(invmoves);
                    return None;
                }
            } else if m.flags == CUDD_LINEAR_TRANSFORM_MOVE {
                invmoves[last].flags = CUDD_INVERSE_TRANSFORM_MOVE;
                size = self.cudd_zdd_linear_in_place(m.x, m.y);
                if size == 0 {
                    self.cudd_free_moves(invmoves);
                    return None;
                }
                size = self.cudd_zdd_swap_in_place(m.x, m.y);
                if size == 0 {
                    self.cudd_free_moves(invmoves);
                    return None;
                }
            } else {
                /* must be CUDD_INVERSE_TRANSFORM_MOVE */
                invmoves[last].flags = CUDD_LINEAR_TRANSFORM_MOVE;
                size = self.cudd_zdd_swap_in_place(m.x, m.y);
                if size == 0 {
                    self.cudd_free_moves(invmoves);
                    return None;
                }
                size = self.cudd_zdd_linear_in_place(m.x, m.y);
                if size == 0 {
                    self.cudd_free_moves(invmoves);
                    return None;
                }
            }
            invmoves[last].size = size;
        }

        Some(invmoves)
    }
}
