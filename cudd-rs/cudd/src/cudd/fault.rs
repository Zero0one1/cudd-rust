//! Test-only fault injection (feature `fault-injection`; no C counterpart).
//!
//! `cuddAllocNode` checks its limits (`Cudd_SetMaxLive`, `Cudd_SetMaxMemory`,
//! termination, time) only when the free list is empty. Cutting the free
//! list after `keep` nodes and setting `Cudd_SetMaxLive(dd, 0)` therefore
//! makes allocation number `keep + 1` fail with `CUDD_TOO_MANY_NODES`, which
//! drives the `if (r == NULL) { Cudd_RecursiveDeref(t); ... }` clean-up
//! paths of every recursive operation at a chosen depth. The differential
//! test crate does the same on the C side (`difftest/csrc/fault_shim.c`,
//! through `cuddInt.h`), so the two libraries fail at the same allocation.
//!
//! A garbage collection rebuilds the free list from all unreferenced nodes
//! (C and Rust alike), which restores the cut-off nodes: the fault point is
//! exact only until the next collection, but it is the same in C and Rust.
//!
//! Nothing here is compiled without the feature (or `cfg(test)`).

use super::cudd_int::*;

impl DdManager {
    /// Number of nodes on the free list (`unique->nextFree` chain).
    pub fn fault_free_list_len(&self) -> usize {
        let mut n = 0;
        let mut p = self.next_free;
        while !p.is_null() {
            n += 1;
            p = self.nodes[p.idx()].next;
        }
        n
    }

    /// Cuts the free list after its first `keep` nodes. The cut-off nodes
    /// stay in the arena with reference count 0 (the next garbage collection
    /// puts them back on the free list). Returns the length of the free list
    /// afterwards, `min(keep, old length)`.
    pub fn fault_truncate_free_list(&mut self, keep: usize) -> usize {
        self.fault_cut = true;
        if keep == 0 {
            self.tables.next_free = DdNode::NULL;
            return 0;
        }
        let mut p = self.next_free;
        let mut k = 0;
        while !p.is_null() {
            k += 1;
            if k == keep {
                self.tables.nodes[p.idx()].next = DdNode::NULL;
                break;
            }
            p = self.nodes[p.idx()].next;
        }
        k
    }

    /// Values of all nodes in the constant table (live or dead), in table
    /// order. Tests use it to find the constants an operation creates.
    pub fn fault_constant_values(&self) -> Vec<f64> {
        let mut v = Vec::new();
        for &head in &self.constants.nodelist {
            let mut p = head;
            while !p.is_null() {
                v.push(self.nodes[p.idx()].value());
                p = self.nodes[p.idx()].next;
            }
        }
        v
    }

    /// Limits the node arena to its current size plus `extra_chunks` blocks
    /// of `DD_MEM_CHUNK` nodes, so that the next block allocation beyond that
    /// takes C's failed-`ALLOC` path (in `cuddAllocNode` and in
    /// `cuddDynamicAllocNode`, which reordering uses). `None` restores the
    /// default limit.
    pub fn fault_limit_arena(&mut self, extra_chunks: Option<usize>) {
        self.max_arena_nodes = match extra_chunks {
            Some(c) => self.nodes.len() + c * DD_MEM_CHUNK,
            None => DD_MAX_ARENA_NODES,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::super::cudd_h::CuddErrorType;
    use super::*;

    #[test]
    fn truncated_free_list_fails_the_next_allocation() {
        let mut dd = DdManager::init(4, 0, 256, 1024, 0).unwrap();
        let len = dd.fault_free_list_len();
        assert!(len > 3);
        assert_eq!(dd.fault_truncate_free_list(2), 2);
        assert_eq!(dd.fault_free_list_len(), 2);
        dd.set_max_live(0);
        assert!(dd.cudd_alloc_node().is_some());
        assert!(dd.cudd_alloc_node().is_some());
        assert!(dd.cudd_alloc_node().is_none());
        assert_eq!(dd.read_error_code(), CuddErrorType::TooManyNodes);
        assert_eq!(dd.fault_truncate_free_list(usize::MAX), 0);
    }

    /// `cuddIsInDeathRow`/`cuddTimesInDeathRow` have no callers (debugging
    /// aids in C as well); pins them (mutation study survivor M060).
    #[test]
    fn death_row_queries() {
        let mut dd = DdManager::init(4, 0, 256, 1024, 0).unwrap();
        let (a, b) = (dd.bdd_ith_var(0).unwrap(), dd.bdd_ith_var(1).unwrap());
        let f = dd.bdd_and(a, b).unwrap();
        dd.ref_(f);
        let g = dd.bdd_or(a, b).unwrap();
        dd.ref_(g);
        assert_eq!(dd.cudd_times_in_death_row(f), 0);
        assert_eq!(dd.cudd_is_in_death_row(f), -1);
        dd.delayed_deref_bdd(f);
        assert_eq!(dd.cudd_times_in_death_row(f), 1);
        assert!(dd.cudd_is_in_death_row(f) >= 0);
        assert_eq!(dd.cudd_times_in_death_row(g), 0);
        assert_eq!(dd.cudd_is_in_death_row(g), -1);
        dd.recursive_deref(g);
        dd.cudd_clear_death_row();
        assert_eq!(dd.cudd_times_in_death_row(f), 0);
        assert_eq!(dd.check_zero_ref(), 0);
    }

    /// `cuddFindParent` runs only for a projection function whose reference
    /// count is exactly `DD_MAXREF`; the test sets that count directly.
    /// `x0 XNOR x1` is a node with children `x1` and `!x1`, so
    /// `cuddDestroySubtables` must refuse to remove `x1` (mutation study
    /// round 2, N027).
    #[test]
    fn saturated_projection_function_with_a_parent_is_not_destroyed() {
        let mut dd = DdManager::init(2, 0, 256, 1024, 0).unwrap();
        let (a, b) = (dd.bdd_ith_var(0).unwrap(), dd.bdd_ith_var(1).unwrap());
        let f = dd.bdd_xnor(a, b).unwrap();
        dd.ref_(f);
        let old = dd.nodes[b.idx()].ref_;
        dd.tables.nodes[b.idx()].ref_ = DD_MAXREF;
        assert_eq!(dd.cudd_destroy_subtables(1), 0);
        assert_eq!(dd.read_size(), 2);
        dd.tables.nodes[b.idx()].ref_ = old;
        dd.recursive_deref(f);
        assert_eq!(dd.debug_check(), 0);
        assert_eq!(dd.check_zero_ref(), 0);
        // Without a parent the variable goes away, saturated or not.
        dd.cudd_garbage_collect(1);
        dd.tables.nodes[b.idx()].ref_ = DD_MAXREF;
        assert_eq!(dd.cudd_destroy_subtables(1), 1);
        assert_eq!(dd.read_size(), 1);
        assert_eq!(dd.debug_check(), 0);
    }

    /// `cuddZddComplement` has no callers (in C as well; `Cudd_zddComplement`
    /// has its own copy of the code). Pins its result, its reference counts
    /// and its clean-up at every allocation failure (mutation study round 2,
    /// N208 and N209).
    #[test]
    fn internal_zdd_complement() {
        let setup = || {
            let mut dd = DdManager::init(3, 0, 256, 1024, 0).unwrap();
            assert_eq!(dd.zdd_vars_from_bdd_vars(2), 1);
            let v: Vec<DdNode> = (0..3).map(|i| dd.bdd_ith_var(i).unwrap()).collect();
            let x = dd.bdd_xor(v[0], v[1]).unwrap();
            dd.ref_(x);
            let f = dd.bdd_or(x, v[2]).unwrap();
            dd.ref_(f);
            let (b, z) = dd.zdd_isop(f, f).unwrap();
            dd.ref_(b);
            dd.ref_(z);
            for n in [b, f, x] {
                dd.recursive_deref(n);
            }
            (dd, z)
        };
        let (mut dd, z) = setup();
        let c = dd.cudd_zdd_complement(z).unwrap();
        dd.ref_(c);
        assert_eq!(dd.debug_check(), 0);
        dd.cudd_cache_flush();
        assert_eq!(dd.zdd_complement(z), Some(c));
        dd.recursive_deref_zdd(c);
        dd.recursive_deref_zdd(z);
        assert_eq!(dd.check_zero_ref(), 0);

        let mut failures = 0;
        for keep in 0.. {
            let (mut dd, z) = setup();
            dd.cudd_cache_flush();
            dd.cudd_garbage_collect(1);
            dd.fault_truncate_free_list(keep);
            let max = dd.read_max_live();
            dd.set_max_live(0);
            let r = dd.cudd_zdd_complement(z);
            dd.set_max_live(max);
            dd.recursive_deref_zdd(z);
            if r.is_some() {
                break;
            }
            failures += 1;
            assert_eq!(dd.check_zero_ref(), 0, "references leaked, {} nodes free", keep);
        }
        assert!(failures > 5, "only {} failure points", failures);
    }
}
