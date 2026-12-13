//! Cofactoring functions (port of `cuddCof.c`).

use std::io::Write;

use super::cache::CacheOp;
use super::cudd_h::*;
use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_Cofactor`: computes the cofactor of `f` with respect to
    /// `g`. `g` must be the BDD or the ADD of a cube.
    ///
    /// Returns the cofactor if successful; `None` otherwise.
    #[doc(alias = "Cudd_Cofactor")]
    pub fn cofactor(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let zero = self.dd_one().not();
        if g == zero || g == self.dd_zero() {
            let _ = writeln!(self.err, "Cudd_Cofactor: Invalid restriction 1");
            self.error_code = CUDD_INVALID_ARG;
            return None;
        }
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_cofactor_recur(f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_CheckCube`: checks whether `g` is the BDD of a cube.
    ///
    /// The constant 1 is a valid cube, but all other constant functions
    /// cause it to return 0. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "Cudd_CheckCube")]
    pub fn check_cube(&self, g: DdNode) -> i32 {
        let one = self.dd_one();
        if g == one {
            return 1;
        }
        if g.not() == one {
            return 0;
        }

        let zero = one.not();
        let (g1, g0) = self.cudd_get_branches(g);
        if g0 == zero {
            return self.check_cube(g1);
        }
        if g1 == zero {
            return self.check_cube(g0);
        }
        0
    }

    /// Port of `Cudd_VarsAreSymmetric`: checks whether two variables are
    /// symmetric in a BDD.
    ///
    /// Returns 1 if the variables are symmetric; 0 if they are not. No nodes
    /// are built during the check.
    #[doc(alias = "Cudd_VarsAreSymmetric")]
    pub fn vars_are_symmetric(&mut self, f: DdNode, index1: i32, index2: i32) -> i32 {
        if index1 == index2 {
            /* trivial case: symmetry is reflexive */
            return 1;
        }
        if index1 >= self.size {
            if index2 >= self.size {
                return 1; /* f depends on neither variable */
            } else {
                /* f does not depend on var1; check whether it depends on var2 */
                let var2 = self.vars[index2 as usize];
                return self.dd_vars_are_symmetric_between(f, f, var2);
            }
        } else if index2 >= self.size {
            /* f does not depend on var2; check whether it depends on var1 */
            let var1 = self.vars[index1 as usize];
            return self.dd_vars_are_symmetric_between(f, f, var1);
        }

        /* Make sure index1 denotes the variable currently closer to the root. */
        let (var1, var2) = if self.perm[index1 as usize] < self.perm[index2 as usize] {
            (self.vars[index1 as usize], self.vars[index2 as usize])
        } else {
            (self.vars[index2 as usize], self.vars[index1 as usize])
        };

        self.dd_vars_are_symmetric_before(f, var1, var2)
    }

    /*-----------------------------------------------------------------------*/
    /* Internal functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddGetBranches`: computes the children of `g`, returned as
    /// `(g1, g0)`.
    #[doc(alias = "cuddGetBranches")]
    pub(crate) fn cudd_get_branches(&self, g: DdNode) -> (DdNode, DdNode) {
        let gg = g.regular();
        let mut g1 = self.cudd_t(gg);
        let mut g0 = self.cudd_e(gg);
        if g.is_complement() {
            g1 = g1.not();
            g0 = g0.not();
        }
        (g1, g0)
    }

    /// Port of `cuddCofactorRecur`: performs the recursive step of
    /// `Cudd_Cofactor`.
    #[doc(alias = "cuddCofactorRecur")]
    pub(crate) fn cudd_cofactor_recur(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let ff = f.regular();
        if self.is_constant_int(ff) {
            return Some(f);
        }

        let one = self.dd_one();

        /* The invariant g != 0 is true on entry to this procedure and is
        ** recursively maintained by it. Therefore it suffices to test g
        ** against one to make sure it is not constant.
        */
        if g == one {
            return Some(f);
        }
        /* From now on, f and g are known not to be constants. */

        let comple = f != ff;
        if let Some(r) = self.cudd_cache_lookup2(CacheOp::Cofactor, ff, g) {
            return Some(r.not_cond(comple));
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let topf = self.perm[self.index_of(ff) as usize];
        let gg = g.regular();
        let topg = self.perm[self.index_of(gg) as usize];

        /* We take the cofactors of F because we are going to rely on
        ** the fact that the cofactors of the complement are the complements
        ** of the cofactors to better utilize the cache. Variable comple
        ** remembers whether we have to complement the result or not.
        */
        let (f1, f0) = if topf <= topg { (self.cudd_t(ff), self.cudd_e(ff)) } else { (ff, ff) };
        let (g1, g0) = if topg <= topf {
            let (mut g1, mut g0) = (self.cudd_t(gg), self.cudd_e(gg));
            if g != gg {
                g1 = g1.not();
                g0 = g0.not();
            }
            (g1, g0)
        } else {
            (g, g)
        };

        let zero = one.not();
        let r;
        if topf >= topg {
            if g0 == zero || g0 == self.dd_zero() {
                r = self.cudd_cofactor_recur(f1, g1);
            } else if g1 == zero || g1 == self.dd_zero() {
                r = self.cudd_cofactor_recur(f0, g0);
            } else {
                let _ = writeln!(self.err, "Cudd_Cofactor: Invalid restriction 2");
                self.error_code = CUDD_INVALID_ARG;
                return None;
            }
            r?;
        } else {
            /* if (topf < topg) */
            let t = self.cudd_cofactor_recur(f1, g)?;
            self.cudd_ref(t);
            let e = match self.cudd_cofactor_recur(f0, g) {
                Some(e) => e,
                None => {
                    self.recursive_deref(t);
                    return None;
                }
            };
            self.cudd_ref(e);

            let index = self.index_of(ff) as i32;
            r = if t == e {
                Some(t)
            } else if t.is_complement() {
                self.cudd_unique_inter(index, t.not(), e.not()).map(|r| r.not())
            } else {
                self.cudd_unique_inter(index, t, e)
            };
            if r.is_none() {
                self.recursive_deref(e);
                self.recursive_deref(t);
                return None;
            }
            self.cudd_deref(t);
            self.cudd_deref(e);
        }
        let r = r?;

        self.cudd_cache_insert2(CacheOp::Cofactor, ff, g, r);

        Some(r.not_cond(comple))
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `ddVarsAreSymmetricBefore`: implements the upper recursive
    /// step of `Cudd_VarsAreSymmetric`. Assumes that the level of `var1` is
    /// less than the level of `var2`.
    #[doc(alias = "ddVarsAreSymmetricBefore")]
    fn dd_vars_are_symmetric_before(&mut self, f: DdNode, var1: DdNode, var2: DdNode) -> i32 {
        let ff = f.regular();
        if self.is_constant_int(ff) {
            /* f depends on neither variable */
            return 1;
        }
        let top = self.perm[self.index_of(ff) as usize];
        if top > self.perm[self.index_of(var2) as usize] {
            return 1; /* f depends on neither variable */
        }
        /* Cache lookup.  We take advantage of the observation that
         * var1 and var2 are symmetric in f iff they are symmetric in
         * the complement of f. */
        if let Some(r) = self.cudd_cache_lookup(DD_VARS_SYMM_BEFORE_TAG, ff, var1, var2) {
            return if r == self.dd_one() { 1 } else { 0 };
        }
        let level1 = self.perm[self.index_of(var1) as usize];
        if top > level1 {
            /* Check whether f1 depends on the variable currently at level2. */
            return self.dd_vars_are_symmetric_between(f, f, var2);
        }
        let mut ft = self.cudd_t(ff);
        let mut fe = self.cudd_e(ff);
        if ff != f {
            ft = ft.not();
            fe = fe.not();
        }
        let res;
        if top < level1 {
            let mut r = self.dd_vars_are_symmetric_before(ft, var1, var2);
            if r != 0 {
                r = self.dd_vars_are_symmetric_before(fe, var1, var2);
            }
            res = r;
        } else {
            res = self.dd_vars_are_symmetric_between(ft, fe, var2);
        }
        /* Cache insertion. */
        let one = self.dd_one();
        self.cudd_cache_insert(DD_VARS_SYMM_BEFORE_TAG, ff, var1, var2, if res != 0 { one } else { one.not() });
        res
    }

    /// Port of `ddVarsAreSymmetricBetween`: implements the lower recursive
    /// step of `Cudd_VarsAreSymmetric`.
    ///
    /// Returns 1 if the negative cofactor of `f1` with respect to the
    /// variable currently at level2 is the same as the positive cofactor of
    /// `f0`; 0 otherwise.
    #[doc(alias = "ddVarsAreSymmetricBetween")]
    fn dd_vars_are_symmetric_between(&mut self, f1: DdNode, f0: DdNode, var2: DdNode) -> i32 {
        let level2 = self.perm[self.index_of(var2) as usize];

        let ff1 = f1.regular();
        let ff0 = f0.regular();
        if self.is_constant_int(ff1) && self.is_constant_int(ff0) {
            return (f1 == f0) as i32;
        }
        /* Here we know that one of f1 and f0 is not constant.  Hence the
         * least index is that of a variable. */
        let topf1 =
            if self.is_constant_int(ff1) { CUDD_CONST_INDEX as i32 } else { self.perm[self.index_of(ff1) as usize] };
        let topf0 =
            if self.is_constant_int(ff0) { CUDD_CONST_INDEX as i32 } else { self.perm[self.index_of(ff0) as usize] };
        if topf0 > level2 && topf1 > level2 {
            return (f1 == f0) as i32;
        }
        /* Cache lookup. */
        if let Some(r) = self.cudd_cache_lookup(DD_VARS_SYMM_BETWEEN_TAG, f1, f0, var2) {
            return if r == self.dd_one() { 1 } else { 0 };
        }
        /* Compute cofactors and find top level. */
        let top;
        let (f1t, f1e);
        if topf1 <= topf0 {
            top = topf1;
            let (mut t, mut e) = (self.cudd_t(ff1), self.cudd_e(ff1));
            if ff1 != f1 {
                t = t.not();
                e = e.not();
            }
            f1t = t;
            f1e = e;
        } else {
            top = topf0;
            f1t = f1;
            f1e = f1;
        }
        let (f0t, f0e);
        if topf0 <= topf1 {
            let (mut t, mut e) = (self.cudd_t(ff0), self.cudd_e(ff0));
            if ff0 != f0 {
                t = t.not();
                e = e.not();
            }
            f0t = t;
            f0e = e;
        } else {
            f0t = f0;
            f0e = f0;
        }
        let res;
        if top < level2 {
            let mut r = self.dd_vars_are_symmetric_between(f1t, f0t, var2);
            if r != 0 {
                r = self.dd_vars_are_symmetric_between(f1e, f0e, var2);
            }
            res = r;
        } else {
            debug_assert!(top == level2);
            res = (f1e == f0t) as i32;
        }
        /* Cache insertion. */
        let one = self.dd_one();
        self.cudd_cache_insert(DD_VARS_SYMM_BETWEEN_TAG, f1, f0, var2, if res != 0 { one } else { one.not() });
        res
    }
}
