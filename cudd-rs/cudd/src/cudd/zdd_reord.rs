//! Procedures for dynamic variable ordering of ZDDs (port of
//! `cuddZddReord.c`).
//!
//! The core of all ZDD methods is [`DdManager::cudd_zdd_swap_in_place`],
//! which swaps two adjacent ZDD variables. The dispatch to the methods
//! (`cuddZddTreeSifting`) lives in `zdd_group.rs`, linear sifting in
//! `zdd_lin.rs`, symmetric sifting in `zdd_symm.rs`.
//!
//! Move lists follow the convention of `reorder.rs` ([`MoveList`]: a `Vec`
//! whose last element is the C list head, each record taking a node from the
//! free list as in C). The ZDD sifting procedures of this file return `NULL`
//! both for "no move" and for "out of memory"; the port returns
//! `Some(empty)` / `None` and the callers treat an empty list as C treats
//! `NULL` (as a failure where C does).
//!
//! Code compiled only with `DD_STATS`, `DD_DEBUG` or `DD_VERBOSE` in C is not
//! ported (the reference build does not define these macros).

use super::cudd_h::*;
use super::cudd_int::*;
use super::port_util::util_cpu_time;
use super::reorder::{link_set, IndexKey, Link, MoveList, CUDD_SWAP_MOVE};
use crate::mtr::MtrNode;
use crate::util::util_qsort;

/// `DD_MAX_SUBTABLE_SPARSITY`.
const DD_MAX_SUBTABLE_SPARSITY: u32 = 8;

/// Port of `cuddZddUniqueCompare`: comparison function used by qsort to
/// order the variables according to the number of keys in the subtables.
/// Returns the difference in number of keys between the two variables
/// being compared.
#[doc(alias = "cuddZddUniqueCompare")]
pub(crate) fn cudd_zdd_unique_compare(p_x: &IndexKey, p_y: &IndexKey) -> i32 {
    p_y.keys.wrapping_sub(p_x.keys)
}

impl DdManager {
    /*-----------------------------------------------------------------------*/
    /* Exported functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `Cudd_zddReduceHeap`: main dynamic reordering routine for
    /// ZDDs.
    ///
    /// Calls one of the possible reordering procedures (swapping, sifting,
    /// symmetric sifting, linear sifting; sifting and symmetric sifting can
    /// be run to convergence). Returns 1 in case of success; 0 otherwise.
    /// In the case of symmetric sifting (with and without convergence)
    /// returns 1 plus the number of symmetric variables, in case of
    /// success.
    #[doc(alias = "Cudd_zddReduceHeap")]
    pub fn zdd_reduce_heap(&mut self, heuristic: CuddReorderingType, minsize: i32) -> i32 {
        let mut heuristic = heuristic;

        /* Don't reorder if there are too many dead nodes. */
        if self.keys_z.wrapping_sub(self.dead_z) < minsize as u32 {
            return 1;
        }

        if heuristic == CuddReorderingType::Same {
            heuristic = self.auto_method_z;
        }
        if heuristic == CuddReorderingType::None {
            return 1;
        }

        /* This call to Cudd_zddReduceHeap does initiate reordering. Therefore
        ** we count it.
        */
        self.reorderings = self.reorderings.wrapping_add(1);

        let local_time = util_cpu_time();

        /* Run the hook functions. */
        let hooks = self.pre_reordering_hook.clone();
        for hook in hooks {
            let res = hook(self, "ZDD", heuristic as usize);
            if res == 0 {
                return 0;
            }
        }

        /* Clear the cache and collect garbage. */
        self.zdd_reorder_preprocess();
        self.zdd_total_number_swapping = 0;

        let result = self.cudd_zdd_tree_sifting(heuristic);

        if result == 0 {
            return 0;
        }

        if self.zdd_reorder_postprocess() == 0 {
            return 0;
        }

        if self.realign_z != 0 && self.cudd_bdd_align_to_zdd() == 0 {
            return 0;
        }

        let next_dyn = self.keys_z.wrapping_mul(DD_DYN_RATIO);
        if self.reorderings < 20 || next_dyn > self.next_dyn {
            self.next_dyn = next_dyn;
        } else {
            self.next_dyn = self.next_dyn.wrapping_add(20);
        }

        self.reordered = 1;

        /* Run hook functions. */
        let hooks = self.post_reordering_hook.clone();
        for hook in hooks {
            let res = hook(self, "ZDD", local_time as usize);
            if res == 0 {
                return 0;
            }
        }
        /* Update cumulative reordering time. */
        self.reord_time = self.reord_time.wrapping_add(util_cpu_time().wrapping_sub(local_time));

        result
    }

    /// Port of `Cudd_zddShuffleHeap`: reorders ZDD variables according to
    /// the given permutation.
    ///
    /// The i-th entry of the permutation array contains the index of the
    /// variable that should be brought to the i-th level. The size of the
    /// array should be equal or greater to the number of variables currently
    /// in use. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "Cudd_zddShuffleHeap")]
    pub fn zdd_shuffle_heap(&mut self, permutation: &[i32]) -> i32 {
        self.zdd_reorder_preprocess();

        let result = self.zdd_shuffle(permutation);

        if self.zdd_reorder_postprocess() == 0 {
            return 0;
        }

        result
    }

    /*-----------------------------------------------------------------------*/
    /* Internal functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddZddAlignToBdd`: reorders ZDD variables according to the
    /// order of the BDD variables.
    ///
    /// The number of ZDD variables must be a multiple of the number of BDD
    /// variables. Let `M` be the ratio of the two numbers; the ZDD
    /// variables from `M*i` to `(M+1)*i-1` are considered as corresponding
    /// to BDD variable `i`. Normally called from `Cudd_ReduceHeap`, which
    /// clears the cache. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "cuddZddAlignToBdd")]
    pub(crate) fn cudd_zdd_align_to_bdd(&mut self) -> i32 {
        /* We assume that a ratio of 0 is OK. */
        if self.size_z == 0 {
            return 1;
        }

        let m = self.size_z / self.size;
        /* Check whether the number of ZDD variables is a multiple of the
        ** number of BDD variables.
        */
        if m * self.size != self.size_z {
            return 0;
        }
        /* Create and initialize the inverse permutation array. */
        let mut invperm_z = vec![0i32; self.size_z as usize];
        for i in 0..self.size {
            let index = self.invperm[i as usize];
            let index_z = index * m;
            let mut level_z = self.perm_z[index_z as usize];
            level_z = (level_z / m) * m;
            for j in 0..m {
                invperm_z[(m * i + j) as usize] = self.invperm_z[(level_z + j) as usize];
            }
        }
        /* Eliminate dead nodes. Do not scan the cache again, because we
        ** assume that Cudd_ReduceHeap has already cleared it.
        */
        self.cudd_garbage_collect(0);

        let result = self.zdd_shuffle(&invperm_z);
        drop(invperm_z);
        /* Fix the ZDD variable group tree. */
        let tree_z = self.tree_z;
        self.zdd_fix_tree(tree_z);
        result
    }

    /// Port of `cuddZddNextHigh`: finds the next subtable with a larger
    /// index.
    #[doc(alias = "cuddZddNextHigh")]
    #[inline(always)]
    pub(crate) fn cudd_zdd_next_high(&self, x: i32) -> i32 {
        x + 1
    }

    /// Port of `cuddZddNextLow`: finds the next subtable with a smaller
    /// index.
    #[doc(alias = "cuddZddNextLow")]
    #[inline(always)]
    pub(crate) fn cudd_zdd_next_low(&self, x: i32) -> i32 {
        x - 1
    }

    /// Port of `cuddZddSwapInPlace`: swaps two adjacent ZDD variables.
    ///
    /// It assumes that no dead nodes are present on entry to this procedure.
    /// The procedure then guarantees that no dead nodes will be present when
    /// it terminates. Assumes that `x < y`. Returns the number of keys in the
    /// table if successful; 0 otherwise.
    #[doc(alias = "cuddZddSwapInPlace")]
    pub(crate) fn cudd_zdd_swap_in_place(&mut self, x: i32, y: i32) -> i32 {
        debug_assert!(x < y);
        debug_assert!(self.cudd_zdd_next_high(x) == y);

        let (xu, yu) = (x as usize, y as usize);
        let empty = self.zero;

        self.zdd_total_number_swapping += 1;

        /* Get parameters of x subtable. */
        let xindex = self.invperm_z[xu];
        let mut xlist = std::mem::take(&mut self.subtable_z[xu].nodelist);
        let oldxkeys = self.subtable_z[xu].keys as i32;
        let xslots = self.subtable_z[xu].slots;
        let xshift = self.subtable_z[xu].shift;
        let mut newxkeys: i32 = 0;

        let yindex = self.invperm_z[yu];
        let mut ylist = std::mem::take(&mut self.subtable_z[yu].nodelist);
        let oldykeys = self.subtable_z[yu].keys as i32;
        let yslots = self.subtable_z[yu].slots;
        let yshift = self.subtable_z[yu].shift;
        let mut newykeys = oldykeys;

        let yidx = yindex as u32;

        /* The nodes in the x layer that don't depend on y directly
        ** will stay there; the others are put in a chain.
        ** The chain is handled as a FIFO; g points to the beginning and
        ** last points to the end.
        */
        let mut g = DdNode::NULL;
        let mut last: Option<DdNode> = None; /* lastP = &g */
        {
            let nodes = &mut self.nodes;
            for i in 0..xslots as usize {
                let mut previous_p = Link::Slot(i);
                let mut f = xlist[i];
                while !f.is_null() {
                    let next = nodes[f.idx()].next;
                    let f1 = nodes[f.idx()].t;
                    let f0 = nodes[f.idx()].e;
                    if nodes[f1.idx()].index != yidx && nodes[f0.idx()].index != yidx {
                        /* stays */
                        newxkeys += 1;
                        link_set(&mut xlist, nodes, previous_p, f);
                        previous_p = Link::Node(f);
                    } else {
                        nodes[f.idx()].index = yidx;
                        match last {
                            None => g = f,
                            Some(l) => nodes[l.idx()].next = f,
                        }
                        last = Some(f);
                    }
                    f = next;
                } /* while there are elements in the collision chain */
                link_set(&mut xlist, nodes, previous_p, DdNode::NULL);
            } /* for each slot of the x subtable */
            match last {
                None => g = DdNode::NULL,
                Some(l) => nodes[l.idx()].next = DdNode::NULL,
            }
        }

        /* Take care of the x nodes that must be re-expressed.
        ** They form a linked list pointed by g. Their index has been
        ** changed to yindex already.
        */
        let mut newf1 = DdNode::NULL;
        let mut f = g;
        while !f.is_null() {
            let next = self.nodes[f.idx()].next;
            /* Find f1, f0, f11, f10, f01, f00. */
            let f1 = self.nodes[f.idx()].t;
            let (f11, f10);
            if self.nodes[f1.idx()].index == yidx {
                f11 = self.nodes[f1.idx()].t;
                f10 = self.nodes[f1.idx()].e;
            } else {
                f11 = empty;
                f10 = f1;
            }
            let f0 = self.nodes[f.idx()].e;
            let (f01, f00);
            if self.nodes[f0.idx()].index == yidx {
                f01 = self.nodes[f0.idx()].t;
                f00 = self.nodes[f0.idx()].e;
            } else {
                f01 = empty;
                f00 = f0;
            }

            /* Decrease ref count of f1. */
            self.cudd_deref(f1);
            /* Create the new T child. */
            if f11 == empty {
                if f01 != empty {
                    newf1 = f01;
                    self.cudd_ref(newf1);
                }
                /* else case was already handled when finding nodes
                ** with both children below level y
                */
            } else {
                /* Check xlist for triple (xindex, f11, f01). */
                let posn = dd_hash(uptr(f11.ptr()), uptr(f01.ptr()), xshift) as usize;
                /* For each element newf1 in collision list xlist[posn]. */
                newf1 = xlist[posn];
                while !newf1.is_null() {
                    if self.nodes[newf1.idx()].t == f11 && self.nodes[newf1.idx()].e == f01 {
                        self.cudd_ref(newf1);
                        break; /* match */
                    }
                    newf1 = self.nodes[newf1.idx()].next;
                } /* while newf1 */
                if newf1.is_null() {
                    /* no match */
                    newf1 = match self.cudd_dynamic_alloc_node() {
                        Some(n) => n,
                        None => return self.zdd_swap_out_of_mem(xu, yu, xlist, ylist),
                    };
                    {
                        let n = &mut self.nodes[newf1.idx()];
                        n.index = xindex as u32;
                        n.ref_ = 1;
                        n.t = f11;
                        n.e = f01;
                    }
                    /* Insert newf1 in the collision list xlist[pos];
                    ** increase the ref counts of f11 and f01
                    */
                    newxkeys += 1;
                    self.nodes[newf1.idx()].next = xlist[posn];
                    xlist[posn] = newf1;
                    self.cudd_ref(f11);
                    self.cudd_ref(f01);
                }
            }
            self.nodes[f.idx()].t = newf1;

            /* Do the same for f0. */
            /* Decrease ref count of f0. */
            self.cudd_deref(f0);
            /* Create the new E child. */
            let mut newf0;
            if f10 == empty {
                newf0 = f00;
                self.cudd_ref(newf0);
            } else {
                /* Check xlist for triple (xindex, f10, f00). */
                let posn = dd_hash(uptr(f10.ptr()), uptr(f00.ptr()), xshift) as usize;
                /* For each element newf0 in collision list xlist[posn]. */
                newf0 = xlist[posn];
                while !newf0.is_null() {
                    if self.nodes[newf0.idx()].t == f10 && self.nodes[newf0.idx()].e == f00 {
                        self.cudd_ref(newf0);
                        break; /* match */
                    }
                    newf0 = self.nodes[newf0.idx()].next;
                } /* while newf0 */
                if newf0.is_null() {
                    /* no match */
                    newf0 = match self.cudd_dynamic_alloc_node() {
                        Some(n) => n,
                        None => return self.zdd_swap_out_of_mem(xu, yu, xlist, ylist),
                    };
                    {
                        let n = &mut self.nodes[newf0.idx()];
                        n.index = xindex as u32;
                        n.ref_ = 1;
                        n.t = f10;
                        n.e = f00;
                    }
                    /* Insert newf0 in the collision list xlist[posn];
                    ** increase the ref counts of f10 and f00.
                    */
                    newxkeys += 1;
                    self.nodes[newf0.idx()].next = xlist[posn];
                    xlist[posn] = newf0;
                    self.cudd_ref(f10);
                    self.cudd_ref(f00);
                }
            }
            self.nodes[f.idx()].e = newf0;

            /* Insert the modified f in ylist.
            ** The modified f does not already exists in ylist.
            ** (Because of the uniqueness of the cofactors.)
            */
            let posn = dd_hash(uptr(newf1.ptr()), uptr(newf0.ptr()), yshift) as usize;
            newykeys += 1;
            self.nodes[f.idx()].next = ylist[posn];
            ylist[posn] = f;
            f = next;
        } /* while f != NULL */

        /* GC the y layer. */

        /* For each node f in ylist. */
        for i in 0..yslots as usize {
            let mut previous_p = Link::Slot(i);
            let mut f = ylist[i];
            while !f.is_null() {
                let next = self.nodes[f.idx()].next;
                if self.nodes[f.idx()].ref_ == 0 {
                    let (t, e) = (self.nodes[f.idx()].t, self.nodes[f.idx()].e);
                    self.cudd_deref(t);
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
        } /* for i */

        /* Set the appropriate fields in table. */
        {
            let sx = &mut self.subtable_z[xu];
            sx.nodelist = ylist;
            sx.slots = yslots;
            sx.shift = yshift;
            sx.keys = newykeys as u32;
            sx.max_keys = yslots.wrapping_mul(DD_MAX_SUBTABLE_DENSITY);
        }
        {
            let sy = &mut self.subtable_z[yu];
            sy.nodelist = xlist;
            sy.slots = xslots;
            sy.shift = xshift;
            sy.keys = newxkeys as u32;
            sy.max_keys = xslots.wrapping_mul(DD_MAX_SUBTABLE_DENSITY);
        }

        self.perm_z[xindex as usize] = y;
        self.perm_z[yindex as usize] = x;
        self.invperm_z[xu] = yindex;
        self.invperm_z[yu] = xindex;

        self.keys_z = self
            .keys_z
            .wrapping_add((newxkeys + newykeys - oldxkeys - oldykeys) as u32);

        /* Update univ section; univ[x] remains the same. */
        let univ = self.univ.as_mut().expect("univ");
        let ux = univ[xu];
        let t = self.nodes[ux.idx()].t;
        self.univ.as_mut().expect("univ")[yu] = t;

        self.keys_z as i32
    }

    /// The `zddSwapOutOfMem` exit of `cuddZddSwapInPlace` (unreachable in
    /// safe Rust: allocation aborts instead of failing). The node lists are
    /// put back where they came from.
    fn zdd_swap_out_of_mem(&mut self, xu: usize, yu: usize, xlist: Vec<DdNode>, ylist: Vec<DdNode>) -> i32 {
        use std::io::Write;
        let _ = write!(self.err, "Error: cuddZddSwapInPlace out of memory\n");
        self.subtable_z[xu].nodelist = xlist;
        self.subtable_z[yu].nodelist = ylist;
        0
    }

    /// Port of `cuddZddSwapping`: reorders variables by a sequence of
    /// (non-adjacent) swaps (Plessier's algorithm).
    ///
    /// Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "cuddZddSwapping")]
    pub(crate) fn cudd_zdd_swapping(&mut self, lower: i32, upper: i32, heuristic: CuddReorderingType) -> i32 {
        let nvars = upper - lower + 1;
        let iterate = nvars;
        let mut pivot = 0;

        for _i in 0..iterate {
            let x;
            let mut y;
            if heuristic == CuddReorderingType::RandomPivot {
                /* Find pivot <= id with maximum keys. */
                let mut max = -1;
                for j in lower..=upper {
                    let keys = self.subtable_z[j as usize].keys as i32;
                    if keys > max {
                        max = keys;
                        pivot = j;
                    }
                }

                let mut modulo = upper - pivot;
                if modulo == 0 {
                    y = pivot; /* y = nvars-1 */
                } else {
                    /* y = random # from {pivot+1 .. nvars-1} */
                    y = pivot + 1 + (self.random() % modulo);
                }

                modulo = pivot - lower - 1;
                if modulo < 1 {
                    /* if pivot = 1 or 0 */
                    x = lower;
                } else {
                    let mut xx;
                    loop {
                        /* x = random # from {0 .. pivot-2} */
                        xx = self.random() % modulo;
                        if xx != y {
                            break;
                        }
                    }
                    x = xx;
                }
            } else {
                x = (self.random() % nvars) + lower;
                loop {
                    y = (self.random() % nvars) + lower;
                    if x != y {
                        break;
                    }
                }
            }

            let previous_size = self.keys_z as i32;
            let moves = match self.zdd_swap_any(x, y) {
                Some(m) if !m.is_empty() => m,
                _ => return 0,
            };

            let result = self.cudd_zdd_sifting_backward(&moves, previous_size);
            self.cudd_free_moves(moves);
            if result == 0 {
                return 0;
            }
        }

        1
    }

    /// Port of `cuddZddSifting`: implementation of Rudell's sifting
    /// algorithm for ZDDs.
    ///
    /// Assumes that no dead nodes are present. Returns 1 if successful; 0
    /// otherwise.
    #[doc(alias = "cuddZddSifting")]
    pub(crate) fn cudd_zdd_sifting(&mut self, lower: i32, upper: i32) -> i32 {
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
            let result = self.cudd_zdd_sifting_aux(x, lower, upper);
            if result == 0 {
                return 0;
            }
        }

        1
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Records a swap move (`move = cuddDynamicAllocNode(table); move->x =
    /// x; ...; move->next = moves; moves = move;`). Returns false if the
    /// allocation failed (unreachable).
    pub(crate) fn zdd_record_move(&mut self, moves: &mut MoveList, x: i32, y: i32, flags: u32, size: i32) -> bool {
        match self.cudd_new_move(x, y, flags, size) {
            Some(m) => {
                moves.push(m);
                true
            }
            None => false,
        }
    }

    /// Port of `zddSwapAny`: swaps any two variables. Returns the set of
    /// moves (`None` on failure).
    #[doc(alias = "zddSwapAny")]
    fn zdd_swap_any(&mut self, x: i32, y: i32) -> Option<MoveList> {
        let (mut x, mut y) = (x, y);
        if x > y {
            /* make x precede y */
            std::mem::swap(&mut x, &mut y);
        }

        let x_ref = x;
        let y_ref = y;

        let mut x_next = self.cudd_zdd_next_high(x);
        let mut y_next = self.cudd_zdd_next_low(y);
        let mut moves: MoveList = Vec::new();
        let mut limit_size = self.keys_z as i32;
        let mut size;

        macro_rules! swap_rec {
            ($a:expr, $b:expr) => {{
                let (a, b) = ($a, $b);
                size = self.cudd_zdd_swap_in_place(a, b);
                if size == 0 || !self.zdd_record_move(&mut moves, a, b, CUDD_SWAP_MOVE, size) {
                    self.cudd_free_moves(moves);
                    return None;
                }
            }};
        }

        loop {
            if x_next == y_next {
                /* x < x_next = y_next < y */
                swap_rec!(x, x_next);
                swap_rec!(y_next, y);
                swap_rec!(x, x_next);

                std::mem::swap(&mut x, &mut y);
            } else if x == y_next {
                /* x = y_next < y = x_next */
                swap_rec!(x, x_next);

                std::mem::swap(&mut x, &mut y);
            } else {
                swap_rec!(x, x_next);
                swap_rec!(y_next, y);

                x = x_next;
                y = y_next;
            }

            x_next = self.cudd_zdd_next_high(x);
            y_next = self.cudd_zdd_next_low(y);
            if x_next > y_ref {
                break; /* if x == y_ref */
            }

            if size as f64 > self.max_growth * limit_size as f64 {
                break;
            }
            if size < limit_size {
                limit_size = size;
            }
        }
        if y_next >= x_ref {
            swap_rec!(y_next, y);
        }

        Some(moves)
    }

    /// Port of `cuddZddSiftingAux`: given `x_low <= x <= x_high` moves x up
    /// and down between the boundaries. Finds the best position and does the
    /// required changes. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "cuddZddSiftingAux")]
    fn cudd_zdd_sifting_aux(&mut self, x: i32, x_low: i32, x_high: i32) -> i32 {
        let initial_size = self.keys_z as i32;

        let mut move_down: MoveList = Vec::new();
        let mut move_up: MoveList = Vec::new();

        /* A NULL move list is a failure in C, also when no move was made. */
        let ok;
        if x == x_low {
            move_down = self.cudd_zdd_sifting_down(x, x_high, initial_size).unwrap_or_default();
            /* after that point x --> x_high */
            ok = !move_down.is_empty() && self.cudd_zdd_sifting_backward(&move_down, initial_size) != 0;
            /* move backward and stop at best position */
        } else if x == x_high {
            move_up = self.cudd_zdd_sifting_up(x, x_low, initial_size).unwrap_or_default();
            /* after that point x --> x_low */
            ok = !move_up.is_empty() && self.cudd_zdd_sifting_backward(&move_up, initial_size) != 0;
            /* move backward and stop at best position */
        } else if (x - x_low) > (x_high - x) {
            /* must go down first:shorter */
            move_down = self.cudd_zdd_sifting_down(x, x_high, initial_size).unwrap_or_default();
            /* after that point x --> x_high */
            if move_down.is_empty() {
                ok = false;
            } else {
                let y = move_down.last().unwrap().y;
                move_up = self.cudd_zdd_sifting_up(y, x_low, initial_size).unwrap_or_default();
                ok = !move_up.is_empty() && self.cudd_zdd_sifting_backward(&move_up, initial_size) != 0;
                /* move backward and stop at best position */
            }
        } else {
            move_up = self.cudd_zdd_sifting_up(x, x_low, initial_size).unwrap_or_default();
            /* after that point x --> x_high */
            if move_up.is_empty() {
                ok = false;
            } else {
                let ux = move_up.last().unwrap().x;
                move_down = self.cudd_zdd_sifting_down(ux, x_high, initial_size).unwrap_or_default();
                /* then move up */
                ok = !move_down.is_empty() && self.cudd_zdd_sifting_backward(&move_down, initial_size) != 0;
                /* move backward and stop at best position */
            }
        }

        self.cudd_free_moves(move_down);
        self.cudd_free_moves(move_up);

        if ok {
            1
        } else {
            0
        }
    }

    /// Port of `cuddZddSiftingUp`: sifts a variable up until either it
    /// reaches the bound (`x_low`) or the size of the ZDD heap increases
    /// too much. Returns the set of moves (`None` if memory is full).
    #[doc(alias = "cuddZddSiftingUp")]
    fn cudd_zdd_sifting_up(&mut self, x: i32, x_low: i32, initial_size: i32) -> Option<MoveList> {
        let mut x = x;
        let mut limit_size = initial_size;
        let mut moves: MoveList = Vec::new();
        let mut y = self.cudd_zdd_next_low(x);
        while y >= x_low {
            let size = self.cudd_zdd_swap_in_place(y, x);
            if size == 0 || !self.zdd_record_move(&mut moves, y, x, CUDD_SWAP_MOVE, size) {
                self.cudd_free_moves(moves);
                return None;
            }

            if size as f64 > limit_size as f64 * self.max_growth {
                break;
            }
            if size < limit_size {
                limit_size = size;
            }

            x = y;
            y = self.cudd_zdd_next_low(x);
        }
        Some(moves)
    }

    /// Port of `cuddZddSiftingDown`: sifts a variable down until either it
    /// reaches the bound (`x_high`) or the size of the ZDD heap increases
    /// too much. Returns the set of moves (`None` if memory is full).
    #[doc(alias = "cuddZddSiftingDown")]
    fn cudd_zdd_sifting_down(&mut self, x: i32, x_high: i32, initial_size: i32) -> Option<MoveList> {
        let mut x = x;
        let mut limit_size = initial_size;
        let mut moves: MoveList = Vec::new();
        let mut y = self.cudd_zdd_next_high(x);
        while y <= x_high {
            let size = self.cudd_zdd_swap_in_place(x, y);
            if size == 0 || !self.zdd_record_move(&mut moves, x, y, CUDD_SWAP_MOVE, size) {
                self.cudd_free_moves(moves);
                return None;
            }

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

    /// Port of `cuddZddSiftingBackward`: given a set of moves, returns the
    /// ZDD heap to the position giving the minimum size. In case of ties,
    /// returns to the closest position giving the minimum size. Returns 1 in
    /// case of success; 0 otherwise.
    #[doc(alias = "cuddZddSiftingBackward")]
    fn cudd_zdd_sifting_backward(&mut self, moves: &MoveList, size: i32) -> i32 {
        let mut size = size;

        /* Find the minimum size among moves. */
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
            let res = self.cudd_zdd_swap_in_place(m.x, m.y);
            if res == 0 {
                return 0;
            }
            if i_best == -1 && res == size {
                break;
            }
        }

        1
    }

    /// Port of `zddReorderPreprocess`: prepares the ZDD heap for dynamic
    /// reordering (clears the cache and collects garbage).
    #[doc(alias = "zddReorderPreprocess")]
    fn zdd_reorder_preprocess(&mut self) {
        /* Clear the cache. */
        self.cudd_cache_flush();

        /* Eliminate dead nodes. Do not scan the cache again. */
        self.cudd_garbage_collect(0);
    }

    /// Port of `zddReorderPostprocess`: shrinks almost empty ZDD subtables at
    /// the end of reordering to guarantee that they have a reasonable load
    /// factor. However, if there many nodes are being reclaimed, then no
    /// resizing occurs. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "zddReorderPostprocess")]
    fn zdd_reorder_postprocess(&mut self) -> i32 {
        /* If we have very many reclaimed nodes, we do not want to shrink
        ** the subtables, because this will lead to more garbage
        ** collections. More garbage collections mean shorter mean life for
        ** nodes with zero reference count; hence lower probability of finding
        ** a result in the cache.
        */
        if self.reclaimed > self.allocated * 0.5 {
            return 1;
        }

        /* Resize subtables. */
        for i in 0..self.size_z as usize {
            let oldslots = self.subtable_z[i].slots;
            if oldslots < self.subtable_z[i].keys.wrapping_mul(DD_MAX_SUBTABLE_SPARSITY)
                || oldslots <= self.init_slots
            {
                continue;
            }
            let slots = oldslots >> 1;
            let oldnodelist = std::mem::replace(&mut self.subtable_z[i].nodelist, vec![DdNode::NULL; slots as usize]);
            self.subtable_z[i].slots = slots;
            self.subtable_z[i].shift += 1;
            self.subtable_z[i].max_keys = slots.wrapping_mul(DD_MAX_SUBTABLE_DENSITY);

            let shift = self.subtable_z[i].shift;
            for &head in oldnodelist.iter() {
                let mut node = head;
                while !node.is_null() {
                    let next = self.node(node).next;
                    let posn = dd_hash(uptr(self.cudd_t(node).ptr()), uptr(self.cudd_e(node).ptr()), shift) as usize;
                    self.nodes[node.idx()].next = self.subtable_z[i].nodelist[posn];
                    self.subtable_z[i].nodelist[posn] = node;
                    node = next;
                }
            }
            drop(oldnodelist);

            /* C: table->memused += (slots - oldslots) * sizeof(DdNode *);
            ** with unsigned int slots: the difference wraps to 2^32 - d
            ** before the conversion to size_t, so memused grows by
            ** (2^32 - d) * 8. Reproduced as in C. */
            self.memused = self
                .memused
                .wrapping_add((slots.wrapping_sub(oldslots) as usize).wrapping_mul(SIZEOF_PTR));
            self.slots = self.slots.wrapping_add(slots.wrapping_sub(oldslots));
            self.min_dead = (self.gc_frac * self.slots as f64) as u32;
            self.cache_slack = std::cmp::min(self.max_cache_hard, DD_MAX_CACHE_TO_SLOTS_RATIO.wrapping_mul(self.slots))
                as i32
                - 2 * self.cache_slots as i32;
        }
        /* We don't look at the constant subtable, because it is not
        ** affected by reordering.
        */

        1
    }

    /// Port of `zddShuffle`: reorders ZDD variables according to a given
    /// permutation.
    ///
    /// The i-th permutation array contains the index of the variable that
    /// should be brought to the i-th level. Assumes that no dead nodes are
    /// present. The reordering is achieved by a series of upward sifts.
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "zddShuffle")]
    pub(crate) fn zdd_shuffle(&mut self, permutation: &[i32]) -> i32 {
        self.zdd_total_number_swapping = 0;

        let numvars = self.size_z;

        for level in 0..numvars {
            let index = permutation[level as usize];
            let position = self.perm_z[index as usize];
            let result = self.zdd_sift_up(position, level);
            if result == 0 {
                return 0;
            }
        }

        1
    }

    /// Port of `zddSiftUp`: takes a ZDD variable from position `x` and sifts
    /// it up to position `x_low`; `x_low` should be less than or equal to
    /// `x`. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "zddSiftUp")]
    fn zdd_sift_up(&mut self, x: i32, x_low: i32) -> i32 {
        let mut x = x;
        let mut y = self.cudd_zdd_next_low(x);
        while y >= x_low {
            let size = self.cudd_zdd_swap_in_place(y, x);
            if size == 0 {
                return 0;
            }
            x = y;
            y = self.cudd_zdd_next_low(x);
        }
        1
    }

    /// Port of `zddFixTree`: fixes the ZDD variable group tree after a
    /// shuffle. Assumes that the order of the variables in a terminal node
    /// has not been changed.
    #[doc(alias = "zddFixTree")]
    fn zdd_fix_tree(&mut self, treenode: Option<MtrNode>) {
        let Some(t) = treenode else { return };
        let index = self.mtr[t].index;
        self.mtr[t].low = if (index as i32) < self.size_z { self.perm_z[index as usize] as u32 } else { index };
        if self.mtr[t].child.is_some() {
            let c = self.mtr[t].child;
            self.zdd_fix_tree(c);
        }
        if self.mtr[t].younger.is_some() {
            let y = self.mtr[t].younger;
            self.zdd_fix_tree(y);
        }
        if let Some(p) = self.mtr[t].parent {
            if self.mtr[t].low < self.mtr[p].low {
                self.mtr[p].low = self.mtr[t].low;
                self.mtr[p].index = self.mtr[t].index;
            }
        }
    }
}
