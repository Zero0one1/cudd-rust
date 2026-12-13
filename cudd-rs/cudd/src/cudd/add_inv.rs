//! Function to compute the scalar inverse of an ADD (port of
//! `cuddAddInv.c`).

use std::io::Write;

use super::cache::CacheOp;
use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_addScalarInverse`: computes the scalar inverse of an
    /// ADD.
    ///
    /// Computes an n ADD where the discriminants are the multiplicative
    /// inverses of the corresponding discriminants of the argument ADD.
    /// Returns `None` if any discriminant smaller than epsilon is
    /// encountered.
    #[doc(alias = "Cudd_addScalarInverse")]
    pub fn add_scalar_inverse(&mut self, f: DdNode, epsilon: DdNode) -> Option<DdNode> {
        if !self.is_constant_int(epsilon) {
            let _ = writeln!(self.err, "Invalid epsilon");
            return None;
        }
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_add_scalar_inverse_recur(f, epsilon);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `cuddAddScalarInverseRecur`: performs the recursive step of
    /// `Cudd_addScalarInverse`.
    #[doc(alias = "cuddAddScalarInverseRecur")]
    pub(crate) fn cudd_add_scalar_inverse_recur(&mut self, f: DdNode, epsilon: DdNode) -> Option<DdNode> {
        if self.is_constant_int(f) {
            if self.cudd_v(f).abs() < self.cudd_v(epsilon) {
                return None;
            }
            let value = 1.0 / self.cudd_v(f);
            return self.cudd_unique_const(value);
        }

        if let Some(res) = self.cudd_cache_lookup2(CacheOp::AddScalarInverse, f, epsilon) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let t = self.cudd_add_scalar_inverse_recur(self.cudd_t(f), epsilon)?;
        self.cudd_ref(t);

        let e = match self.cudd_add_scalar_inverse_recur(self.cudd_e(f), epsilon) {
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

        self.cudd_cache_insert2(CacheOp::AddScalarInverse, f, epsilon, res);

        Some(res)
    }
}
