//! Functions to manipulate the variable interaction matrix (port of
//! `cuddInteract.c`).
//!
//! The interaction matrix tells whether two variables are both in the support
//! of some function of the DD. It is used to speed up sifting: two variables
//! that do not interact can be swapped in constant time. The upper triangle
//! of the symmetric matrix is stored as a bit vector of `ptruint` words
//! (`u64`) in `DdManager::interact`.
//!
//! The DFS helpers use the same visited flags as C: the local flag is the
//! complement bit of the then pointer, the global flag is the complement bit
//! of the `next` pointer.

use super::cudd_h::CuddErrorType;
use super::cudd_int::*;

/// `BPL`: bits per `ptruint` word.
const BPL: u64 = 64;
/// `LOGBPL`: log2 of `BPL`.
const LOGBPL: u32 = 6;

impl DdManager {
    /// Port of `cuddSetInteract`: sets interaction matrix entries (`x < y`).
    #[doc(alias = "cuddSetInteract")]
    pub(crate) fn cudd_set_interact(&mut self, x: i32, y: i32) {
        debug_assert!(x < y && y < self.size && x >= 0);
        let (x, y) = (x as u64, y as u64);
        let posn = ((((self.size as u64) << 1).wrapping_sub(x).wrapping_sub(3).wrapping_mul(x)) >> 1)
            .wrapping_add(y)
            .wrapping_sub(1);
        let word = (posn >> LOGBPL) as usize;
        let bit = posn & (BPL - 1);
        self.tables.interact[word] |= 1u64 << bit;
    }

    /// Port of `cuddTestInteract`: tests whether variables `x` and `y`
    /// interact. Returns the value of the bit (0 or 1).
    #[doc(alias = "cuddTestInteract")]
    pub(crate) fn cudd_test_interact(&self, x: i32, y: i32) -> i32 {
        let (mut x, mut y) = (x, y);
        if x > y {
            std::mem::swap(&mut x, &mut y);
        }
        debug_assert!(x < y && y < self.size && x >= 0);
        let (x, y) = (x as u64, y as u64);
        let posn = ((((self.size as u64) << 1).wrapping_sub(x).wrapping_sub(3).wrapping_mul(x)) >> 1)
            .wrapping_add(y)
            .wrapping_sub(1);
        let word = (posn >> LOGBPL) as usize;
        let bit = posn & (BPL - 1);
        ((self.interact[word] >> bit) & 1) as i32
    }

    /// Port of `cuddInitInteract`: initializes the interaction matrix.
    ///
    /// The computation is based on a series of depth-first searches, one for
    /// each root of the DAG. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "cuddInitInteract")]
    pub(crate) fn cudd_init_interact(&mut self) -> i32 {
        let n = self.size as u64;

        let words = ((n.wrapping_mul(n.wrapping_sub(1))) >> (1 + LOGBPL)) + 1;
        /* C fails with CUDD_MEMORY_OUT when this ALLOC fails (hundreds of
        ** thousands of variables need tens of gigabytes); an infallible
        ** allocation would abort the process. */
        let mut interact = Vec::new();
        if interact.try_reserve_exact(words as usize).is_err() {
            super::api::mm_alloc_failed((words as usize).saturating_mul(8));
            self.error_code = CuddErrorType::MemoryOut;
            return 0;
        }
        interact.resize(words as usize, 0u64);
        self.tables.interact = interact;

        let mut support = vec![0u8; n as usize];

        for i in 0..n as usize {
            let slots = self.subtables[i].slots as usize;
            for j in 0..slots {
                let mut f = self.subtables[i].nodelist[j];
                while f != DdNode::NULL {
                    /* A node is a root of the DAG if it cannot be
                    ** reached by nodes above it. If a node was never
                    ** reached during the previous depth-first searches,
                    ** then it is a root, and we start a new depth-first
                    ** search from it.
                    */
                    if !self.nodes[f.idx()].next.is_complement() {
                        self.dd_supp_interact(f, &mut support);
                        self.dd_clear_local(f);
                        self.dd_update_interact(&mut support);
                    }
                    f = self.nodes[f.idx()].next.regular();
                }
            }
        }
        self.dd_clear_global_interact();

        1
    }

    /// Port of `ddSuppInteract`: finds the support of `f`, using the
    /// complement bit of the then pointer as visited flag.
    #[doc(alias = "ddSuppInteract")]
    fn dd_supp_interact(&mut self, f: DdNode, support: &mut [u8]) {
        if self.is_constant_int(f) || self.nodes[f.idx()].t.is_complement() {
            return;
        }

        support[self.nodes[f.idx()].index as usize] = 1;
        let t = self.nodes[f.idx()].t;
        self.dd_supp_interact(t, support);
        let e = self.nodes[f.idx()].e.regular();
        self.dd_supp_interact(e, support);
        /* mark as visited */
        let n = &mut self.tables.nodes[f.idx()];
        n.t = n.t.complement();
        n.next = n.next.complement();
    }

    /// Port of `ddClearLocal`: performs a DFS from `f`, clearing the LSB of
    /// the then pointers.
    #[doc(alias = "ddClearLocal")]
    fn dd_clear_local(&mut self, f: DdNode) {
        if self.is_constant_int(f) || !self.nodes[f.idx()].t.is_complement() {
            return;
        }
        /* clear visited flag */
        let t = self.nodes[f.idx()].t.regular();
        self.tables.nodes[f.idx()].t = t;
        self.dd_clear_local(t);
        let e = self.nodes[f.idx()].e.regular();
        self.dd_clear_local(e);
    }

    /// Port of `ddUpdateInteract`: marks as interacting all pairs of
    /// variables that appear in `support`, and clears `support`.
    #[doc(alias = "ddUpdateInteract")]
    fn dd_update_interact(&mut self, support: &mut [u8]) {
        let n = self.size;

        for i in 0..(n - 1).max(0) {
            if support[i as usize] == 1 {
                support[i as usize] = 0;
                for j in (i + 1)..n {
                    if support[j as usize] == 1 {
                        self.cudd_set_interact(i, j);
                    }
                }
            }
        }
        support[(n - 1) as usize] = 0;
    }

    /// Port of `ddClearGlobal` (cuddInteract.c): scans the DD and clears the
    /// LSB of the next pointers.
    #[doc(alias = "ddClearGlobal")]
    fn dd_clear_global_interact(&mut self) {
        for i in 0..self.size as usize {
            let slots = self.subtables[i].slots as usize;
            for j in 0..slots {
                let mut f = self.subtables[i].nodelist[j];
                while f != DdNode::NULL {
                    let next = self.nodes[f.idx()].next.regular();
                    self.tables.nodes[f.idx()].next = next;
                    f = next;
                }
            }
        }
    }
}
