//! Quantification functions for ADDs (port of `cuddAddAbs.c`).

use std::io::Write;

use super::add_apply::DdAop;
use super::cache::CacheOp;
use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_addExistAbstract`: existentially abstracts all the
    /// variables in cube from f.
    ///
    /// Abstracts all the variables in cube from f by summing over all
    /// possible values taken by the variables. Returns the abstracted ADD.
    #[doc(alias = "Cudd_addExistAbstract")]
    pub fn add_exist_abstract(&mut self, f: DdNode, cube: DdNode) -> Option<DdNode> {
        if self.add_check_positive_cube(cube) == 0 {
            let _ = write!(self.err, "Error: Can only abstract cubes");
            return None;
        }

        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_add_exist_abstract_recur(f, cube);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_addUnivAbstract`: universally abstracts all the
    /// variables in cube from f.
    ///
    /// Abstracts all the variables in cube from f by taking the product over
    /// all possible values taken by the variable.
    #[doc(alias = "Cudd_addUnivAbstract")]
    pub fn add_univ_abstract(&mut self, f: DdNode, cube: DdNode) -> Option<DdNode> {
        if self.add_check_positive_cube(cube) == 0 {
            let _ = write!(self.err, "Error:  Can only abstract cubes");
            return None;
        }

        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_add_univ_abstract_recur(f, cube);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_addOrAbstract`: disjunctively abstracts all the
    /// variables in cube from the 0-1 ADD f.
    #[doc(alias = "Cudd_addOrAbstract")]
    pub fn add_or_abstract(&mut self, f: DdNode, cube: DdNode) -> Option<DdNode> {
        if self.add_check_positive_cube(cube) == 0 {
            let _ = write!(self.err, "Error: Can only abstract cubes");
            return None;
        }

        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_add_or_abstract_recur(f, cube);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `cuddAddExistAbstractRecur`: performs the recursive step of
    /// `Cudd_addExistAbstract`.
    #[doc(alias = "cuddAddExistAbstractRecur")]
    pub(crate) fn cudd_add_exist_abstract_recur(&mut self, f: DdNode, cube: DdNode) -> Option<DdNode> {
        let zero = self.dd_zero();

        /* Cube is guaranteed to be a cube at this point. */
        if f == zero || self.is_constant_int(cube) {
            return Some(f);
        }

        /* Abstract a variable that does not appear in f => multiply by 2. */
        if self.cudd_i(self.index_of(f)) > self.cudd_i(self.index_of(cube)) {
            let res1 = self.cudd_add_exist_abstract_recur(f, self.cudd_t(cube))?;
            self.cudd_ref(res1);
            /* Use the "internal" procedure to be alerted in case of
            ** dynamic reordering. If dynamic reordering occurs, we
            ** have to abort the entire abstraction.
            */
            let res = match self.cudd_add_apply_recur(DdAop::Plus, res1, res1) {
                Some(r) => r,
                None => {
                    self.recursive_deref(res1);
                    return None;
                }
            };
            self.cudd_ref(res);
            self.recursive_deref(res1);
            self.cudd_deref(res);
            return Some(res);
        }

        if let Some(res) = self.cudd_cache_lookup2(CacheOp::AddExistAbstract, f, cube) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let t = self.cudd_t(f);
        let e = self.cudd_e(f);

        /* If the two indices are the same, so are their levels. */
        if self.index_of(f) == self.index_of(cube) {
            let res1 = self.cudd_add_exist_abstract_recur(t, self.cudd_t(cube))?;
            self.cudd_ref(res1);
            let res2 = match self.cudd_add_exist_abstract_recur(e, self.cudd_t(cube)) {
                Some(r) => r,
                None => {
                    self.recursive_deref(res1);
                    return None;
                }
            };
            self.cudd_ref(res2);
            let res = match self.cudd_add_apply_recur(DdAop::Plus, res1, res2) {
                Some(r) => r,
                None => {
                    self.recursive_deref(res1);
                    self.recursive_deref(res2);
                    return None;
                }
            };
            self.cudd_ref(res);
            self.recursive_deref(res1);
            self.recursive_deref(res2);
            self.cudd_cache_insert2(CacheOp::AddExistAbstract, f, cube, res);
            self.cudd_deref(res);
            Some(res)
        } else {
            /* if (cuddI(manager,f->index) < cuddI(manager,cube->index)) */
            let res1 = self.cudd_add_exist_abstract_recur(t, cube)?;
            self.cudd_ref(res1);
            let res2 = match self.cudd_add_exist_abstract_recur(e, cube) {
                Some(r) => r,
                None => {
                    self.recursive_deref(res1);
                    return None;
                }
            };
            self.cudd_ref(res2);
            let res = if res1 == res2 {
                Some(res1)
            } else {
                self.cudd_unique_inter(self.index_of(f) as i32, res1, res2)
            };
            let res = match res {
                Some(r) => r,
                None => {
                    self.recursive_deref(res1);
                    self.recursive_deref(res2);
                    return None;
                }
            };
            self.cudd_deref(res1);
            self.cudd_deref(res2);
            self.cudd_cache_insert2(CacheOp::AddExistAbstract, f, cube, res);
            Some(res)
        }
    }

    /// Port of `cuddAddUnivAbstractRecur`: performs the recursive step of
    /// `Cudd_addUnivAbstract`.
    #[doc(alias = "cuddAddUnivAbstractRecur")]
    pub(crate) fn cudd_add_univ_abstract_recur(&mut self, f: DdNode, cube: DdNode) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = self.dd_zero();

        /* Cube is guaranteed to be a cube at this point.
        ** zero and one are the only constatnts c such that c*c=c.
        */
        if f == zero || f == one || cube == one {
            return Some(f);
        }

        /* Abstract a variable that does not appear in f. */
        if self.cudd_i(self.index_of(f)) > self.cudd_i(self.index_of(cube)) {
            let res1 = self.cudd_add_univ_abstract_recur(f, self.cudd_t(cube))?;
            self.cudd_ref(res1);
            /* Use the "internal" procedure to be alerted in case of
            ** dynamic reordering. If dynamic reordering occurs, we
            ** have to abort the entire abstraction.
            */
            let res = match self.cudd_add_apply_recur(DdAop::Times, res1, res1) {
                Some(r) => r,
                None => {
                    self.recursive_deref(res1);
                    return None;
                }
            };
            self.cudd_ref(res);
            self.recursive_deref(res1);
            self.cudd_deref(res);
            return Some(res);
        }

        if let Some(res) = self.cudd_cache_lookup2(CacheOp::AddUnivAbstract, f, cube) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let t = self.cudd_t(f);
        let e = self.cudd_e(f);

        /* If the two indices are the same, so are their levels. */
        if self.index_of(f) == self.index_of(cube) {
            let res1 = self.cudd_add_univ_abstract_recur(t, self.cudd_t(cube))?;
            self.cudd_ref(res1);
            let res2 = match self.cudd_add_univ_abstract_recur(e, self.cudd_t(cube)) {
                Some(r) => r,
                None => {
                    self.recursive_deref(res1);
                    return None;
                }
            };
            self.cudd_ref(res2);
            let res = match self.cudd_add_apply_recur(DdAop::Times, res1, res2) {
                Some(r) => r,
                None => {
                    self.recursive_deref(res1);
                    self.recursive_deref(res2);
                    return None;
                }
            };
            self.cudd_ref(res);
            self.recursive_deref(res1);
            self.recursive_deref(res2);
            self.cudd_cache_insert2(CacheOp::AddUnivAbstract, f, cube, res);
            self.cudd_deref(res);
            Some(res)
        } else {
            /* if (cuddI(manager,f->index) < cuddI(manager,cube->index)) */
            let res1 = self.cudd_add_univ_abstract_recur(t, cube)?;
            self.cudd_ref(res1);
            let res2 = match self.cudd_add_univ_abstract_recur(e, cube) {
                Some(r) => r,
                None => {
                    self.recursive_deref(res1);
                    return None;
                }
            };
            self.cudd_ref(res2);
            let res = if res1 == res2 {
                Some(res1)
            } else {
                self.cudd_unique_inter(self.index_of(f) as i32, res1, res2)
            };
            let res = match res {
                Some(r) => r,
                None => {
                    self.recursive_deref(res1);
                    self.recursive_deref(res2);
                    return None;
                }
            };
            self.cudd_deref(res1);
            self.cudd_deref(res2);
            self.cudd_cache_insert2(CacheOp::AddUnivAbstract, f, cube, res);
            Some(res)
        }
    }

    /// Port of `cuddAddOrAbstractRecur`: performs the recursive step of
    /// `Cudd_addOrAbstract`.
    #[doc(alias = "cuddAddOrAbstractRecur")]
    pub(crate) fn cudd_add_or_abstract_recur(&mut self, f: DdNode, cube: DdNode) -> Option<DdNode> {
        let one = self.dd_one();

        /* Cube is guaranteed to be a cube at this point. */
        if self.is_constant_int(f) || cube == one {
            return Some(f);
        }

        /* Abstract a variable that does not appear in f. */
        if self.cudd_i(self.index_of(f)) > self.cudd_i(self.index_of(cube)) {
            return self.cudd_add_or_abstract_recur(f, self.cudd_t(cube));
        }

        if let Some(res) = self.cudd_cache_lookup2(CacheOp::AddOrAbstract, f, cube) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let t = self.cudd_t(f);
        let e = self.cudd_e(f);

        /* If the two indices are the same, so are their levels. */
        if self.index_of(f) == self.index_of(cube) {
            let res1 = self.cudd_add_or_abstract_recur(t, self.cudd_t(cube))?;
            self.cudd_ref(res1);
            let res;
            if res1 != one {
                let res2 = match self.cudd_add_or_abstract_recur(e, self.cudd_t(cube)) {
                    Some(r) => r,
                    None => {
                        self.recursive_deref(res1);
                        return None;
                    }
                };
                self.cudd_ref(res2);
                res = match self.cudd_add_apply_recur(DdAop::Or, res1, res2) {
                    Some(r) => r,
                    None => {
                        self.recursive_deref(res1);
                        self.recursive_deref(res2);
                        return None;
                    }
                };
                self.cudd_ref(res);
                self.recursive_deref(res1);
                self.recursive_deref(res2);
            } else {
                res = res1;
            }
            self.cudd_cache_insert2(CacheOp::AddOrAbstract, f, cube, res);
            self.cudd_deref(res);
            Some(res)
        } else {
            /* if (cuddI(manager,f->index) < cuddI(manager,cube->index)) */
            let res1 = self.cudd_add_or_abstract_recur(t, cube)?;
            self.cudd_ref(res1);
            let res2 = match self.cudd_add_or_abstract_recur(e, cube) {
                Some(r) => r,
                None => {
                    self.recursive_deref(res1);
                    return None;
                }
            };
            self.cudd_ref(res2);
            let res = if res1 == res2 {
                Some(res1)
            } else {
                self.cudd_unique_inter(self.index_of(f) as i32, res1, res2)
            };
            let res = match res {
                Some(r) => r,
                None => {
                    self.recursive_deref(res1);
                    self.recursive_deref(res2);
                    return None;
                }
            };
            self.cudd_deref(res1);
            self.cudd_deref(res2);
            self.cudd_cache_insert2(CacheOp::AddOrAbstract, f, cube, res);
            Some(res)
        }
    }

    /// Port of `addCheckPositiveCube` (static): checks whether cube is an
    /// ADD representing the product of positive literals.
    ///
    /// Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "addCheckPositiveCube")]
    fn add_check_positive_cube(&self, cube: DdNode) -> i32 {
        if cube.is_complement() {
            return 0;
        }
        if cube == self.dd_one() {
            return 1;
        }
        if self.is_constant_int(cube) {
            return 0;
        }
        if self.cudd_e(cube) == self.dd_zero() {
            return self.add_check_positive_cube(self.cudd_t(cube));
        }
        0
    }
}
