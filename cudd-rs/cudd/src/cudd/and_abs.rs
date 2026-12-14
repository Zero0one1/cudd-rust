//! Combined AND and existential abstraction of BDDs (port of
//! `cuddAndAbs.c`).

use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_bddAndAbstract`: takes the AND of two BDDs and
    /// simultaneously abstracts the variables in `cube` (existentially).
    ///
    /// Computes `∃cube. f ∧ g` (the relational product of image computation)
    /// without building `f ∧ g`. `cube` is the conjunction of the variables to
    /// quantify; unlike [`DdManager::bdd_exist_abstract`], it is not checked.
    ///
    /// Returns the result if successful; `None` otherwise
    /// ([`DdManager::read_error_code`] gives the reason). The result is not
    /// referenced.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    /// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    /// let x = dd.bdd_ith_var(0).unwrap(); // projection functions need no ref_
    /// let y = dd.bdd_ith_var(1).unwrap();
    /// let t = dd.bdd_xnor(x, y).unwrap(); // relation y = x
    /// dd.ref_(t);
    /// // Image of {x = 1} under t, quantifying x: y.
    /// assert_eq!(dd.bdd_and_abstract(x, t, x), Some(y));
    /// // Image of everything: some y is reachable for each x.
    /// let one = dd.read_one();
    /// assert_eq!(dd.bdd_and_abstract(one, t, x), Some(one));
    /// dd.recursive_deref(t);
    /// # assert_eq!(dd.check_zero_ref(), 0);
    /// ```
    #[doc(alias = "Cudd_bddAndAbstract")]
    pub fn bdd_and_abstract(&mut self, f: DdNode, g: DdNode, cube: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_and_abstract_recur(f, g, cube);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddAndAbstractLimit`: like [`DdManager::bdd_and_abstract`]
    /// but returns `None` if more than `limit` new nodes are required.
    #[doc(alias = "Cudd_bddAndAbstractLimit")]
    pub fn bdd_and_abstract_limit(&mut self, f: DdNode, g: DdNode, cube: DdNode, limit: u32) -> Option<DdNode> {
        let save_limit = self.max_live;

        self.max_live = (self.keys.wrapping_sub(self.dead))
            .wrapping_add(self.keys_z.wrapping_sub(self.dead_z))
            .wrapping_add(limit);
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_and_abstract_recur(f, g, cube);
            if self.reordered != 1 {
                break;
            }
        }
        self.max_live = save_limit;
        self.timeout_handler_check();
        res
    }

    /// Port of `cuddBddAndAbstractRecur`: takes the AND of two BDDs and
    /// simultaneously abstracts the variables in `cube`.
    #[doc(alias = "cuddBddAndAbstractRecur")]
    pub(crate) fn cudd_bdd_and_abstract_recur(&mut self, f: DdNode, g: DdNode, cube: DdNode) -> Option<DdNode> {
        let (mut f, mut g, mut cube) = (f, g, cube);
        let one = self.dd_one();
        let zero = one.not();

        /* Terminal cases. */
        if f == zero || g == zero || f == g.not() {
            return Some(zero);
        }
        if f == one && g == one {
            return Some(one);
        }

        if cube == one {
            return self.cudd_bdd_and_recur(f, g);
        }
        if f == one || f == g {
            return self.cudd_bdd_exist_abstract_recur(g, cube);
        }
        if g == one {
            return self.cudd_bdd_exist_abstract_recur(f, cube);
        }
        /* At this point f, g, and cube are not constant. */

        if f > g {
            /* Try to increase cache efficiency. */
            std::mem::swap(&mut f, &mut g);
        }

        /* Here we can skip the use of cuddI, because the operands are known
        ** to be non-constant.
        */
        let ff = f.regular();
        let gg = g.regular();
        let topf = self.perm[self.index_of(ff) as usize];
        let topg = self.perm[self.index_of(gg) as usize];
        let top = std::cmp::min(topf, topg);
        let mut topcube = self.perm[self.index_of(cube) as usize];

        while topcube < top {
            cube = self.cudd_t(cube);
            if cube == one {
                return self.cudd_bdd_and_recur(f, g);
            }
            topcube = self.perm[self.index_of(cube) as usize];
        }
        /* Now, topcube >= top. */

        /* Check cache. */
        if self.node(ff).ref_ != 1 || self.node(gg).ref_ != 1 {
            if let Some(r) = self.cudd_cache_lookup(DD_BDD_AND_ABSTRACT_TAG, f, g, cube) {
                return Some(r);
            }
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let index;
        let (mut ft, mut fe);
        if topf == top {
            index = self.index_of(ff);
            ft = self.cudd_t(ff);
            fe = self.cudd_e(ff);
            if f.is_complement() {
                ft = ft.not();
                fe = fe.not();
            }
        } else {
            index = self.index_of(gg);
            ft = f;
            fe = f;
        }

        let (mut gt, mut ge);
        if topg == top {
            gt = self.cudd_t(gg);
            ge = self.cudd_e(gg);
            if g.is_complement() {
                gt = gt.not();
                ge = ge.not();
            }
        } else {
            gt = g;
            ge = g;
        }

        let r;
        if topcube == top {
            /* quantify */
            let cube1 = self.cudd_t(cube);
            let t = self.cudd_bdd_and_abstract_recur(ft, gt, cube1)?;
            /* Special case: 1 OR anything = 1. Hence, no need to compute
            ** the else branch if t is 1. Likewise t + t * anything == t.
            ** Notice that t == fe implies that fe does not depend on the
            ** variables in Cube. Likewise for t == ge.
            */
            if t == one || t == fe || t == ge {
                if self.node(ff).ref_ != 1 || self.node(gg).ref_ != 1 {
                    self.cudd_cache_insert(DD_BDD_AND_ABSTRACT_TAG, f, g, cube, t);
                }
                return Some(t);
            }
            self.cudd_ref(t);
            /* Special case: t + !t * anything == t + anything. */
            let e = if t == fe.not() {
                self.cudd_bdd_exist_abstract_recur(ge, cube1)
            } else if t == ge.not() {
                self.cudd_bdd_exist_abstract_recur(fe, cube1)
            } else {
                self.cudd_bdd_and_abstract_recur(fe, ge, cube1)
            };
            let e = match e {
                Some(e) => e,
                None => {
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
            if t == e {
                r = t;
                self.cudd_deref(t);
            } else {
                self.cudd_ref(e);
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
                self.delayed_deref_bdd(t);
                self.delayed_deref_bdd(e);
                self.cudd_deref(r);
            }
        } else {
            let t = self.cudd_bdd_and_abstract_recur(ft, gt, cube)?;
            self.cudd_ref(t);
            let e = match self.cudd_bdd_and_abstract_recur(fe, ge, cube) {
                Some(e) => e,
                None => {
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
            if t == e {
                r = t;
                self.cudd_deref(t);
            } else {
                self.cudd_ref(e);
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
        }

        if self.node(ff).ref_ != 1 || self.node(gg).ref_ != 1 {
            self.cudd_cache_insert(DD_BDD_AND_ABSTRACT_TAG, f, g, cube, r);
        }
        Some(r)
    }
}
