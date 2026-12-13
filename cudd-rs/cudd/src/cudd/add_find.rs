//! Functions to find maximum and minimum in an ADD and to extract the i-th
//! bit (port of `cuddAddFind.c`).

use super::cache::CacheOp;
use super::cudd_int::*;
use super::util_add::c_double_to_int;

impl DdManager {
    /// Port of `Cudd_addFindMax`: finds the maximum discriminant of f.
    ///
    /// Returns the constant ADD of the maximum value. (C has no failure path
    /// apart from `checkWhetherToGiveUp`, which returns `NULL`; it is `None`
    /// here and is propagated.)
    #[doc(alias = "Cudd_addFindMax")]
    pub fn add_find_max(&mut self, f: DdNode) -> Option<DdNode> {
        if self.is_constant_int(f) {
            return Some(f);
        }

        if let Some(res) = self.cudd_cache_lookup1(CacheOp::AddFindMax, f) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let t = self.add_find_max(self.cudd_t(f))?;
        if t == self.plusinfinity {
            return Some(t);
        }

        let e = self.add_find_max(self.cudd_e(f))?;

        let res = if self.cudd_v(t) >= self.cudd_v(e) { t } else { e };

        self.cudd_cache_insert1(CacheOp::AddFindMax, f, res);

        Some(res)
    }

    /// Port of `Cudd_addFindMin`: finds the minimum discriminant of f.
    #[doc(alias = "Cudd_addFindMin")]
    pub fn add_find_min(&mut self, f: DdNode) -> Option<DdNode> {
        if self.is_constant_int(f) {
            return Some(f);
        }

        if let Some(res) = self.cudd_cache_lookup1(CacheOp::AddFindMin, f) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let t = self.add_find_min(self.cudd_t(f))?;
        if t == self.minusinfinity {
            return Some(t);
        }

        let e = self.add_find_min(self.cudd_e(f))?;

        let res = if self.cudd_v(t) <= self.cudd_v(e) { t } else { e };

        self.cudd_cache_insert1(CacheOp::AddFindMin, f, res);

        Some(res)
    }

    /// Port of `Cudd_addIthBit`: extracts the i-th bit from an ADD.
    ///
    /// Produces an ADD from another ADD by replacing all discriminants whose
    /// i-th bit is equal to 1 with 1, and all other discriminants with 0.
    /// The i-th bit refers to the integer representation of the leaf value.
    /// If the value has a fractional part, it is ignored.
    #[doc(alias = "Cudd_addIthBit")]
    pub fn add_ith_bit(&mut self, f: DdNode, bit: i32) -> Option<DdNode> {
        /* Use a constant node to remember the bit, so that we can use the
        ** global cache.
        */
        let index = self.cudd_unique_const(bit as f64)?;
        self.cudd_ref(index);

        let mut res;
        loop {
            self.reordered = 0;
            res = self.add_do_ith_bit(f, index);
            if self.reordered != 1 {
                break;
            }
        }

        let res = match res {
            Some(r) => r,
            None => {
                self.recursive_deref(index);
                self.timeout_handler_check();
                return None;
            }
        };
        self.cudd_ref(res);
        self.recursive_deref(index);
        self.cudd_deref(res);
        Some(res)
    }

    /// Port of `addDoIthBit` (static): performs the recursive step for
    /// `Cudd_addIthBit`.
    #[doc(alias = "addDoIthBit")]
    fn add_do_ith_bit(&mut self, f: DdNode, index: DdNode) -> Option<DdNode> {
        /* Check terminal case. */
        if self.is_constant_int(f) {
            /* mask = 1U << ((unsigned int) cuddV(index));
            ** value = (unsigned) (int) cuddV(f); (x86-64 conversions) */
            let mask: u32 = 1u32.wrapping_shl(self.cudd_v(index) as i64 as u32);
            let value: u32 = c_double_to_int(self.cudd_v(f)) as u32;
            return Some(if value & mask == 0 { self.dd_zero() } else { self.dd_one() });
        }

        /* Check cache. */
        if let Some(res) = self.cudd_cache_lookup2(CacheOp::AddDoIthBit, f, index) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Recursive step. */
        let v = self.index_of(f);
        let fv = self.cudd_t(f);
        let fvn = self.cudd_e(f);

        let t = self.add_do_ith_bit(fv, index)?;
        self.cudd_ref(t);

        let e = match self.add_do_ith_bit(fvn, index) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let res = if t == e { Some(t) } else { self.cudd_unique_inter(v as i32, t, e) };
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
        self.cudd_cache_insert2(CacheOp::AddDoIthBit, f, index, res);

        Some(res)
    }
}
