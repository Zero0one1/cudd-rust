//! Procedures to count the number of minterms of a ZDD (port of
//! `cuddZddCount.c`).
//!
//! The C `st_table` keyed by node address (with `ALLOC`ed values freed by
//! `st_zdd_countfree` / `st_zdd_count_dbl_free`) becomes a `HashMap`; it is
//! only used as a memo table, so its iteration order does not matter.

use std::collections::HashMap;

use super::cudd_h::*;
use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_zddCount`: counts the number of minterms in a ZDD.
    ///
    /// Returns the number of minterms in the ZDD rooted at P if successful;
    /// `CUDD_OUT_OF_MEM` otherwise. The C memo table (`st_table` plus the
    /// freeing callback `st_zdd_countfree`) is a `HashMap` dropped at the
    /// end.
    #[doc(alias = "Cudd_zddCount")]
    #[doc(alias = "st_zdd_countfree")]
    pub fn zdd_count(&mut self, p: DdNode) -> i32 {
        let base = self.dd_one();
        let empty = self.dd_zero();
        let mut table: HashMap<DdNode, i32> = HashMap::new();
        let res = self.cudd_zdd_count_step(p, &mut table, base, empty);
        if res == CUDD_OUT_OF_MEM {
            self.error_code = CuddErrorType::MemoryOut;
        }
        res
    }

    /// Port of `Cudd_zddCountDouble`: counts the number of minterms of a ZDD
    /// as a double (it cannot overflow like `Cudd_zddCount`).
    #[doc(alias = "Cudd_zddCountDouble")]
    #[doc(alias = "st_zdd_count_dbl_free")]
    pub fn zdd_count_double(&mut self, p: DdNode) -> f64 {
        let base = self.dd_one();
        let empty = self.dd_zero();
        let mut table: HashMap<DdNode, f64> = HashMap::new();
        let res = self.cudd_zdd_count_double_step(p, &mut table, base, empty);
        if res == CUDD_OUT_OF_MEM as f64 {
            self.error_code = CuddErrorType::MemoryOut;
        }
        res
    }

    /// Port of `cuddZddCountStep`: performs the recursive step of
    /// `Cudd_zddCount`. The sum wraps like the C `int` addition does on the
    /// targets CUDD supports.
    #[doc(alias = "cuddZddCountStep")]
    fn cudd_zdd_count_step(&self, p: DdNode, table: &mut HashMap<DdNode, i32>, base: DdNode, empty: DdNode) -> i32 {
        if p == empty {
            return 0;
        }
        if p == base {
            return 1;
        }

        /* Check cache. */
        if let Some(&res) = table.get(&p) {
            return res;
        }

        let res = self
            .cudd_zdd_count_step(self.cudd_e(p), table, base, empty)
            .wrapping_add(self.cudd_zdd_count_step(self.cudd_t(p), table, base, empty));

        table.insert(p, res);

        res
    }

    /// Port of `cuddZddCountDoubleStep`: performs the recursive step of
    /// `Cudd_zddCountDouble`.
    #[doc(alias = "cuddZddCountDoubleStep")]
    fn cudd_zdd_count_double_step(
        &self,
        p: DdNode,
        table: &mut HashMap<DdNode, f64>,
        base: DdNode,
        empty: DdNode,
    ) -> f64 {
        if p == empty {
            return 0.0;
        }
        if p == base {
            return 1.0;
        }

        /* Check cache */
        if let Some(&res) = table.get(&p) {
            return res;
        }

        let res = self.cudd_zdd_count_double_step(self.cudd_e(p), table, base, empty)
            + self.cudd_zdd_count_double_step(self.cudd_t(p), table, base, empty);

        table.insert(p, res);

        res
    }
}
