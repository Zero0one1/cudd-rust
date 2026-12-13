//! Quantification functions for BDDs (port of `cuddBddAbs.c`).

use std::io::Write;

use super::cache::CacheOp;
use super::cudd_h::*;
use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_bddExistAbstract`: existentially abstracts all the
    /// variables in `cube` from `f`.
    ///
    /// Returns the abstracted BDD if successful; `None` otherwise.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    /// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    /// let x = dd.bdd_ith_var(0).unwrap(); // projection functions need no ref_
    /// let y = dd.bdd_ith_var(1).unwrap();
    /// let f = dd.bdd_and(x, y).unwrap();
    /// dd.ref_(f);
    /// // A single variable is a cube: (exists x. x & y) = y.
    /// assert_eq!(dd.bdd_exist_abstract(f, x), Some(y));
    /// // Quantify both: the cube x & y.
    /// let cube = dd.bdd_and(x, y).unwrap(); // same node as f
    /// assert_eq!(dd.bdd_exist_abstract(f, cube), Some(dd.read_one()));
    /// dd.recursive_deref(f);
    /// # assert_eq!(dd.check_zero_ref(), 0);
    /// ```
    #[doc(alias = "Cudd_bddExistAbstract")]
    pub fn bdd_exist_abstract(&mut self, f: DdNode, cube: DdNode) -> Option<DdNode> {
        if self.bdd_check_positive_cube(cube) == 0 {
            let _ = writeln!(self.err, "Error: Can only abstract positive cubes");
            self.error_code = CUDD_INVALID_ARG;
            return None;
        }

        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_exist_abstract_recur(f, cube);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddExistAbstractLimit`: existentially abstracts all the
    /// variables in `cube` from `f`, unless more than `limit` new nodes are
    /// required.
    #[doc(alias = "Cudd_bddExistAbstractLimit")]
    pub fn bdd_exist_abstract_limit(&mut self, f: DdNode, cube: DdNode, limit: u32) -> Option<DdNode> {
        let save_limit = self.max_live;

        if self.bdd_check_positive_cube(cube) == 0 {
            let _ = writeln!(self.err, "Error: Can only abstract positive cubes");
            self.error_code = CUDD_INVALID_ARG;
            return None;
        }

        self.max_live = (self.keys.wrapping_sub(self.dead))
            .wrapping_add(self.keys_z.wrapping_sub(self.dead_z))
            .wrapping_add(limit);
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_exist_abstract_recur(f, cube);
            if self.reordered != 1 {
                break;
            }
        }
        self.max_live = save_limit;
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddXorExistAbstract`: takes the exclusive OR of two
    /// BDDs and simultaneously abstracts the variables in `cube`
    /// (existentially).
    #[doc(alias = "Cudd_bddXorExistAbstract")]
    pub fn bdd_xor_exist_abstract(&mut self, f: DdNode, g: DdNode, cube: DdNode) -> Option<DdNode> {
        if self.bdd_check_positive_cube(cube) == 0 {
            let _ = writeln!(self.err, "Error: Can only abstract positive cubes");
            self.error_code = CUDD_INVALID_ARG;
            return None;
        }

        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_xor_exist_abstract_recur(f, g, cube);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddUnivAbstract`: universally abstracts all the
    /// variables in `cube` from `f`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    /// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    /// let x = dd.bdd_ith_var(0).unwrap(); // projection functions need no ref_
    /// let y = dd.bdd_ith_var(1).unwrap();
    /// let f = dd.bdd_or(x, y).unwrap();
    /// dd.ref_(f);
    /// // (forall x. x | y) = y, (forall y. x | y) = x.
    /// assert_eq!(dd.bdd_univ_abstract(f, x), Some(y));
    /// assert_eq!(dd.bdd_univ_abstract(f, y), Some(x));
    /// dd.recursive_deref(f);
    /// # assert_eq!(dd.check_zero_ref(), 0);
    /// ```
    #[doc(alias = "Cudd_bddUnivAbstract")]
    pub fn bdd_univ_abstract(&mut self, f: DdNode, cube: DdNode) -> Option<DdNode> {
        if self.bdd_check_positive_cube(cube) == 0 {
            let _ = writeln!(self.err, "Error: Can only abstract positive cubes");
            self.error_code = CUDD_INVALID_ARG;
            return None;
        }

        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_exist_abstract_recur(f.not(), cube);
            if self.reordered != 1 {
                break;
            }
        }
        let res = res.map(|r| r.not());
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddBooleanDiff`: computes the boolean difference of `f`
    /// with respect to the variable with index `x`.
    #[doc(alias = "Cudd_bddBooleanDiff")]
    pub fn bdd_boolean_diff(&mut self, f: DdNode, x: i32) -> Option<DdNode> {
        /* If the variable is not currently in the manager, f cannot
        ** depend on it.
        */
        if x >= self.size {
            return Some(self.dd_one().not());
        }
        let var = self.vars[x as usize];

        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_boolean_diff_recur(f.regular(), var);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddVarIsDependent`: checks whether a variable is
    /// dependent on others in a function.
    ///
    /// Returns 1 if the variable is dependent; 0 otherwise. No new nodes are
    /// created.
    #[doc(alias = "Cudd_bddVarIsDependent")]
    pub fn bdd_var_is_dependent(&mut self, f: DdNode, var: DdNode) -> i32 {
        let zero = self.dd_one().not();
        let ff = f.regular();
        if self.is_constant_int(ff) {
            return (f == zero) as i32;
        }

        /* From now on f is not constant. */
        let topf = self.perm[self.index_of(ff) as usize] as u32;
        let level = self.perm[self.index_of(var) as usize] as u32;

        /* Check terminal case. If topf > index of var, f does not depend on var.
        ** Therefore, var is not dependent in f. */
        if topf > level {
            return 0;
        }

        if let Some(res) = self.cudd_cache_lookup2(CacheOp::BddVarIsDependent, f, var) {
            return (res != zero) as i32;
        }

        /* Compute cofactors. */
        let ft = self.cudd_t(ff).not_cond(f != ff);
        let fe = self.cudd_e(ff).not_cond(f != ff);

        let retval = if topf == level {
            self.bdd_leq(ft, fe.not())
        } else {
            (self.bdd_var_is_dependent(ft, var) != 0 && self.bdd_var_is_dependent(fe, var) != 0) as i32
        };

        self.cudd_cache_insert2(CacheOp::BddVarIsDependent, f, var, zero.not_cond(retval != 0));

        retval
    }

    /*-----------------------------------------------------------------------*/
    /* Internal functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddBddExistAbstractRecur`: performs the recursive steps of
    /// `Cudd_bddExistAbstract` (also used by `Cudd_bddUnivAbstract`).
    #[doc(alias = "cuddBddExistAbstractRecur")]
    pub(crate) fn cudd_bdd_exist_abstract_recur(&mut self, f: DdNode, cube: DdNode) -> Option<DdNode> {
        let mut cube = cube;
        let one = self.dd_one();
        let ff = f.regular();

        /* Cube is guaranteed to be a cube at this point. */
        if cube == one || ff == one {
            return Some(f);
        }
        /* From now on, f and cube are non-constant. */

        /* Abstract a variable that does not appear in f. */
        while self.perm[self.index_of(ff) as usize] > self.perm[self.index_of(cube) as usize] {
            cube = self.cudd_t(cube);
            if cube == one {
                return Some(f);
            }
        }

        /* Check the cache. */
        if self.node(ff).ref_ != 1 {
            if let Some(res) = self.cudd_cache_lookup2(CacheOp::BddExistAbstract, f, cube) {
                return Some(res);
            }
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Compute the cofactors of f. */
        let mut t = self.cudd_t(ff);
        let mut e = self.cudd_e(ff);
        if f != ff {
            t = t.not();
            e = e.not();
        }

        /* If the two indices are the same, so are their levels. */
        if self.index_of(ff) == self.index_of(cube) {
            if t == one || e == one || t == e.not() {
                return Some(one);
            }
            let cube_t = self.cudd_t(cube);
            let res1 = self.cudd_bdd_exist_abstract_recur(t, cube_t)?;
            if res1 == one {
                if self.node(ff).ref_ != 1 {
                    self.cudd_cache_insert2(CacheOp::BddExistAbstract, f, cube, one);
                }
                return Some(one);
            }
            self.cudd_ref(res1);
            let res2 = match self.cudd_bdd_exist_abstract_recur(e, cube_t) {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(res1);
                    return None;
                }
            };
            self.cudd_ref(res2);
            let res = match self.cudd_bdd_and_recur(res1.not(), res2.not()) {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(res1);
                    self.iter_deref_bdd(res2);
                    return None;
                }
            };
            let res = res.not();
            self.cudd_ref(res);
            self.iter_deref_bdd(res1);
            self.iter_deref_bdd(res2);
            if self.node(ff).ref_ != 1 {
                self.cudd_cache_insert2(CacheOp::BddExistAbstract, f, cube, res);
            }
            self.cudd_deref(res);
            Some(res)
        } else {
            /* if (cuddI(manager,F->index) < cuddI(manager,cube->index)) */
            let res1 = self.cudd_bdd_exist_abstract_recur(t, cube)?;
            self.cudd_ref(res1);
            let res2 = match self.cudd_bdd_exist_abstract_recur(e, cube) {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(res1);
                    return None;
                }
            };
            self.cudd_ref(res2);
            /* ITE takes care of possible complementation of res1 and of the
            ** case in which res1 == res2. */
            let var = self.vars[self.index_of(ff) as usize];
            let res = match self.cudd_bdd_ite_recur(var, res1, res2) {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(res1);
                    self.iter_deref_bdd(res2);
                    return None;
                }
            };
            self.cudd_deref(res1);
            self.cudd_deref(res2);
            if self.node(ff).ref_ != 1 {
                self.cudd_cache_insert2(CacheOp::BddExistAbstract, f, cube, res);
            }
            Some(res)
        }
    }

    /// Port of `cuddBddXorExistAbstractRecur`: takes the exclusive OR of two
    /// BDDs and simultaneously abstracts the variables in `cube`.
    #[doc(alias = "cuddBddXorExistAbstractRecur")]
    pub(crate) fn cudd_bdd_xor_exist_abstract_recur(
        &mut self,
        f: DdNode,
        g: DdNode,
        cube: DdNode,
    ) -> Option<DdNode> {
        let (mut f, mut g) = (f, g);
        let one = self.dd_one();
        let zero = one.not();

        /* Terminal cases. */
        if f == g {
            return Some(zero);
        }
        if f == g.not() {
            return Some(one);
        }
        if cube == one {
            return self.cudd_bdd_xor_recur(f, g);
        }
        if f == one {
            return self.cudd_bdd_exist_abstract_recur(g.not(), cube);
        }
        if g == one {
            return self.cudd_bdd_exist_abstract_recur(f.not(), cube);
        }
        if f == zero {
            return self.cudd_bdd_exist_abstract_recur(g, cube);
        }
        if g == zero {
            return self.cudd_bdd_exist_abstract_recur(f, cube);
        }

        /* At this point f, g, and cube are not constant. */

        if f > g {
            /* Try to increase cache efficiency. */
            std::mem::swap(&mut f, &mut g);
        }

        /* Check cache. */
        if let Some(r) = self.cudd_cache_lookup(DD_BDD_XOR_EXIST_ABSTRACT_TAG, f, g, cube) {
            return Some(r);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Here we can skip the use of cuddI, because the operands are known
        ** to be non-constant.
        */
        let ff = f.regular();
        let topf = self.perm[self.index_of(ff) as usize];
        let gg = g.regular();
        let topg = self.perm[self.index_of(gg) as usize];
        let top = std::cmp::min(topf, topg);
        let topcube = self.perm[self.index_of(cube) as usize];

        if topcube < top {
            let cube_t = self.cudd_t(cube);
            return self.cudd_bdd_xor_exist_abstract_recur(f, g, cube_t);
        }
        /* Now, topcube >= top. */

        let index;
        let (mut fv, mut fnv);
        if topf == top {
            index = self.index_of(ff);
            fv = self.cudd_t(ff);
            fnv = self.cudd_e(ff);
            if f.is_complement() {
                fv = fv.not();
                fnv = fnv.not();
            }
        } else {
            index = self.index_of(gg);
            fv = f;
            fnv = f;
        }

        let (mut gv, mut gnv);
        if topg == top {
            gv = self.cudd_t(gg);
            gnv = self.cudd_e(gg);
            if g.is_complement() {
                gv = gv.not();
                gnv = gnv.not();
            }
        } else {
            gv = g;
            gnv = g;
        }

        let cube2 = if topcube == top { self.cudd_t(cube) } else { cube };

        let t = self.cudd_bdd_xor_exist_abstract_recur(fv, gv, cube2)?;

        /* Special case: 1 OR anything = 1. Hence, no need to compute
        ** the else branch if t is 1.
        */
        if t == one && topcube == top {
            self.cudd_cache_insert(DD_BDD_XOR_EXIST_ABSTRACT_TAG, f, g, cube, one);
            return Some(one);
        }
        self.cudd_ref(t);

        let e = match self.cudd_bdd_xor_exist_abstract_recur(fnv, gnv, cube2) {
            Some(e) => e,
            None => {
                self.iter_deref_bdd(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let r;
        if topcube == top {
            /* abstract */
            let r0 = match self.cudd_bdd_and_recur(t.not(), e.not()) {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(t);
                    self.iter_deref_bdd(e);
                    return None;
                }
            };
            r = r0.not();
            self.cudd_ref(r);
            self.iter_deref_bdd(t);
            self.iter_deref_bdd(e);
            self.cudd_deref(r);
        } else if t == e {
            r = t;
            self.cudd_deref(t);
            self.cudd_deref(e);
        } else {
            if t.is_complement() {
                r = match self.cudd_unique_inter(index as i32, t.not(), e.not()) {
                    Some(r) => r.not(),
                    None => {
                        self.iter_deref_bdd(t);
                        self.iter_deref_bdd(e);
                        return None;
                    }
                };
            } else {
                r = match self.cudd_unique_inter(index as i32, t, e) {
                    Some(r) => r,
                    None => {
                        self.iter_deref_bdd(t);
                        self.iter_deref_bdd(e);
                        return None;
                    }
                };
            }
            self.cudd_deref(e);
            self.cudd_deref(t);
        }
        self.cudd_cache_insert(DD_BDD_XOR_EXIST_ABSTRACT_TAG, f, g, cube, r);
        Some(r)
    }

    /// Port of `cuddBddBooleanDiffRecur`: performs the recursive steps of
    /// `Cudd_bddBooleanDiff`. Exploits the fact that dF/dx = dF'/dx.
    ///
    /// `f` must be a regular pointer.
    #[doc(alias = "cuddBddBooleanDiffRecur")]
    pub(crate) fn cudd_bdd_boolean_diff_recur(&mut self, f: DdNode, var: DdNode) -> Option<DdNode> {
        if self.cudd_i(self.index_of(f)) > self.perm[self.index_of(var) as usize] {
            /* f does not depend on var. */
            return Some(self.dd_one().not());
        }

        /* From now on, f is non-constant. */

        /* If the two indices are the same, so are their levels. */
        if self.index_of(f) == self.index_of(var) {
            let (ft, fe) = (self.cudd_t(f), self.cudd_e(f));
            return self.cudd_bdd_xor_recur(ft, fe);
        }

        /* From now on, cuddI(manager,f->index) < cuddI(manager,cube->index). */

        /* Check the cache. */
        if let Some(res) = self.cudd_cache_lookup2(CacheOp::BddBooleanDiffRecur, f, var) {
            return Some(res);
        }

        /* Compute the cofactors of f. */
        let t = self.cudd_t(f);
        let e = self.cudd_e(f);

        let res1 = self.cudd_bdd_boolean_diff_recur(t, var)?;
        self.cudd_ref(res1);
        let res2 = match self.cudd_bdd_boolean_diff_recur(e.regular(), var) {
            Some(r) => r,
            None => {
                self.iter_deref_bdd(res1);
                return None;
            }
        };
        self.cudd_ref(res2);
        /* ITE takes care of possible complementation of res1 and of the
        ** case in which res1 == res2. */
        let v = self.vars[self.index_of(f) as usize];
        let res = match self.cudd_bdd_ite_recur(v, res1, res2) {
            Some(r) => r,
            None => {
                self.iter_deref_bdd(res1);
                self.iter_deref_bdd(res2);
                return None;
            }
        };
        self.cudd_deref(res1);
        self.cudd_deref(res2);
        self.cudd_cache_insert2(CacheOp::BddBooleanDiffRecur, f, var, res);
        Some(res)
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `bddCheckPositiveCube`: checks whether `cube` is a BDD
    /// representing the product of positive literals. Returns 1 in case of
    /// success; 0 otherwise.
    #[doc(alias = "bddCheckPositiveCube")]
    pub(crate) fn bdd_check_positive_cube(&self, cube: DdNode) -> i32 {
        if cube.is_complement() {
            return 0;
        }
        if cube == self.dd_one() {
            return 1;
        }
        if self.is_constant_int(cube) {
            return 0;
        }
        if self.cudd_e(cube) == self.dd_one().not() {
            return self.bdd_check_positive_cube(self.cudd_t(cube));
        }
        0
    }
}
