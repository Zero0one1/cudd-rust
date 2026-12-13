//! Function to compute the negation of an ADD and to round off its
//! discriminants (port of `cuddAddNeg.c`).

use super::cache::CacheOp;
use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_addNegate`: computes the additive inverse of an ADD.
    #[doc(alias = "Cudd_addNegate")]
    pub fn add_negate(&mut self, f: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_add_negate_recur(f);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_addRoundOff`: rounds off the discriminants of an ADD.
    ///
    /// The discriminants are rounded off to N digits after the decimal.
    ///
    /// As in C, the computed-table key does not include N, so results for
    /// different N may be served from the cache.
    #[doc(alias = "Cudd_addRoundOff")]
    pub fn add_round_off(&mut self, f: DdNode, n: i32) -> Option<DdNode> {
        let trunc = 10.0f64.powf(n as f64);
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_add_round_off_recur(f, trunc);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `cuddAddNegateRecur`: implements the recursive step of
    /// `Cudd_addNegate`.
    #[doc(alias = "cuddAddNegateRecur")]
    pub(crate) fn cudd_add_negate_recur(&mut self, f: DdNode) -> Option<DdNode> {
        /* Check terminal cases. */
        if self.is_constant_int(f) {
            return self.cudd_unique_const(-self.cudd_v(f));
        }

        /* Check cache */
        if let Some(res) = self.cudd_cache_lookup1(CacheOp::AddNegate, f) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Recursive Step */
        let fv = self.cudd_t(f);
        let fvn = self.cudd_e(f);
        let t = self.cudd_add_negate_recur(fv)?;
        self.cudd_ref(t);

        let e = match self.cudd_add_negate_recur(fvn) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);
        let res = if t == e { Some(t) } else { self.cudd_unique_inter(self.index_of(f) as i32, t, e) };
        let res = match res {
            Some(r) => r,
            None => {
                self.recursive_deref(t);
                self.recursive_deref(e);
                return None;
            }
        };
        self.cudd_deref(t);
        self.cudd_deref(e);

        /* Store result. */
        self.cudd_cache_insert1(CacheOp::AddNegate, f, res);

        Some(res)
    }

    /// Port of `cuddAddRoundOffRecur`: implements the recursive step of
    /// `Cudd_addRoundOff`.
    #[doc(alias = "cuddAddRoundOffRecur")]
    pub(crate) fn cudd_add_round_off_recur(&mut self, f: DdNode, trunc: f64) -> Option<DdNode> {
        if self.is_constant_int(f) {
            let n = (self.cudd_v(f) * trunc).ceil() / trunc;
            return self.cudd_unique_const(n);
        }
        let cache_op = CacheOp::AddRoundOff;
        if let Some(res) = self.cudd_cache_lookup1(cache_op, f) {
            return Some(res);
        }
        if self.check_whether_to_give_up() {
            return None;
        }
        /* Recursive Step */
        let fv = self.cudd_t(f);
        let fvn = self.cudd_e(f);
        let t = self.cudd_add_round_off_recur(fv, trunc)?;
        self.cudd_ref(t);
        let e = match self.cudd_add_round_off_recur(fvn, trunc) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);
        let res = if t == e { Some(t) } else { self.cudd_unique_inter(self.index_of(f) as i32, t, e) };
        let res = match res {
            Some(r) => r,
            None => {
                self.recursive_deref(t);
                self.recursive_deref(e);
                return None;
            }
        };
        self.cudd_deref(t);
        self.cudd_deref(e);

        /* Store result. */
        self.cudd_cache_insert1(cache_op, f, res);
        Some(res)
    }
}
