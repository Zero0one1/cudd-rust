//! Clipping functions (port of `cuddClip.c`).
//!
//! The clipping functions return approximations whose value can depend on
//! the contents of the computed table (the recursion depth at which a cached
//! result was computed is not part of the key), exactly as in C.

use super::cache::CacheOp;
use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_bddClippingAnd`: approximates the conjunction of two
    /// BDDs f and g.
    ///
    /// `direction` is 0 for an under-approximation and 1 for an
    /// over-approximation; `max_depth` is the maximum recursion depth.
    /// Returns the approximation if successful; `None` if the intermediate
    /// result blows up.
    #[doc(alias = "Cudd_bddClippingAnd")]
    pub fn bdd_clipping_and(&mut self, f: DdNode, g: DdNode, max_depth: i32, direction: i32) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_clipping_and(f, g, max_depth, direction);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddClippingAndAbstract`: approximates the conjunction
    /// of two BDDs f and g and simultaneously abstracts the variables in
    /// cube. Returns the approximation if successful; `None` if the
    /// intermediate result blows up.
    #[doc(alias = "Cudd_bddClippingAndAbstract")]
    pub fn bdd_clipping_and_abstract(
        &mut self,
        f: DdNode,
        g: DdNode,
        cube: DdNode,
        max_depth: i32,
        direction: i32,
    ) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_clipping_and_abstract(f, g, cube, max_depth, direction);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `cuddBddClippingAnd`: approximates the conjunction of two
    /// BDDs f and g.
    #[doc(alias = "cuddBddClippingAnd")]
    pub(crate) fn cudd_bdd_clipping_and(
        &mut self,
        f: DdNode,
        g: DdNode,
        max_depth: i32,
        direction: i32,
    ) -> Option<DdNode> {
        self.cudd_bdd_clipping_and_recur(f, g, max_depth, direction)
    }

    /// Port of `cuddBddClippingAndAbstract`: approximates the conjunction of
    /// two BDDs f and g and simultaneously abstracts the variables in cube.
    #[doc(alias = "cuddBddClippingAndAbstract")]
    pub(crate) fn cudd_bdd_clipping_and_abstract(
        &mut self,
        f: DdNode,
        g: DdNode,
        cube: DdNode,
        max_depth: i32,
        direction: i32,
    ) -> Option<DdNode> {
        self.cudd_bdd_clip_and_abs_recur(f, g, cube, max_depth, direction)
    }

    /// Port of `cuddBddClippingAndRecur`: implements the recursive step of
    /// `Cudd_bddClippingAnd` by taking the conjunction of two BDDs.
    #[doc(alias = "cuddBddClippingAndRecur")]
    fn cudd_bdd_clipping_and_recur(
        &mut self,
        f: DdNode,
        g: DdNode,
        distance: i32,
        direction: i32,
    ) -> Option<DdNode> {
        let (mut f, mut g, mut distance) = (f, g, distance);
        let one = self.dd_one();
        let zero = one.not();

        /* Terminal cases. */
        if f == zero || g == zero || f == g.not() {
            return Some(zero);
        }
        if f == g || g == one {
            return Some(f);
        }
        if f == one {
            return Some(g);
        }
        if distance == 0 {
            /* One last attempt at returning the right result. We sort of
            ** cheat by calling Cudd_bddLeq. */
            if self.bdd_leq(f, g) != 0 {
                return Some(f);
            }
            if self.bdd_leq(g, f) != 0 {
                return Some(g);
            }
            if direction == 1 && (self.bdd_leq(f, g.not()) != 0 || self.bdd_leq(g, f.not()) != 0) {
                return Some(zero);
            }
            return Some(one.not_cond(direction == 0));
        }

        /* At this point f and g are not constant. */
        distance -= 1;

        /* Check cache. Try to increase cache efficiency by sorting the
        ** pointers. */
        if f > g {
            std::mem::swap(&mut f, &mut g);
        }
        let ff = f.regular();
        let gg = g.regular();
        let cache_op = if direction != 0 { CacheOp::BddClippingAnd } else { CacheOp::CuddBddClippingAnd };
        if self.node(ff).ref_ != 1 || self.node(gg).ref_ != 1 {
            if let Some(r) = self.cudd_cache_lookup2(cache_op, f, g) {
                return Some(r);
            }
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Here we can skip the use of cuddI, because the operands are known
        ** to be non-constant.
        */
        let topf = self.perm[self.node(ff).index as usize];
        let topg = self.perm[self.node(gg).index as usize];

        /* Compute cofactors. */
        let index;
        let (ft, fe) = if topf <= topg {
            index = self.node(ff).index;
            let (mut ft, mut fe) = (self.cudd_t(ff), self.cudd_e(ff));
            if f.is_complement() {
                ft = ft.not();
                fe = fe.not();
            }
            (ft, fe)
        } else {
            index = self.node(gg).index;
            (f, f)
        };

        let (gt, ge) = if topg <= topf {
            let (mut gt, mut ge) = (self.cudd_t(gg), self.cudd_e(gg));
            if g.is_complement() {
                gt = gt.not();
                ge = ge.not();
            }
            (gt, ge)
        } else {
            (g, g)
        };

        let t = self.cudd_bdd_clipping_and_recur(ft, gt, distance, direction)?;
        self.cudd_ref(t);
        let e = match self.cudd_bdd_clipping_and_recur(fe, ge, distance, direction) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let r = if t == e {
            t
        } else if t.is_complement() {
            match self.cudd_unique_inter(index as i32, t.not(), e.not()) {
                Some(r) => r.not(),
                None => {
                    self.recursive_deref(t);
                    self.recursive_deref(e);
                    return None;
                }
            }
        } else {
            match self.cudd_unique_inter(index as i32, t, e) {
                Some(r) => r,
                None => {
                    self.recursive_deref(t);
                    self.recursive_deref(e);
                    return None;
                }
            }
        };
        self.cudd_deref(e);
        self.cudd_deref(t);
        if self.node(ff).ref_ != 1 || self.node(gg).ref_ != 1 {
            self.cudd_cache_insert2(cache_op, f, g, r);
        }
        Some(r)
    }

    /// Port of `cuddBddClipAndAbsRecur`: approximates the AND of two BDDs
    /// and simultaneously abstracts the variables in cube. The variables are
    /// existentially abstracted.
    #[doc(alias = "cuddBddClipAndAbsRecur")]
    fn cudd_bdd_clip_and_abs_recur(
        &mut self,
        f: DdNode,
        g: DdNode,
        cube: DdNode,
        distance: i32,
        direction: i32,
    ) -> Option<DdNode> {
        let (mut f, mut g, mut distance) = (f, g, distance);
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
            return self.cudd_bdd_clipping_and_recur(f, g, distance, direction);
        }
        if f == one || f == g {
            return self.cudd_bdd_exist_abstract_recur(g, cube);
        }
        if g == one {
            return self.cudd_bdd_exist_abstract_recur(f, cube);
        }
        if distance == 0 {
            return Some(one.not_cond(direction == 0));
        }

        /* At this point f, g, and cube are not constant. */
        distance -= 1;

        /* Check cache. */
        if f > g {
            /* Try to increase cache efficiency. */
            std::mem::swap(&mut f, &mut g);
        }
        let ff = f.regular();
        let gg = g.regular();
        let cache_tag =
            if direction != 0 { DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG } else { DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG };
        if self.node(ff).ref_ != 1 || self.node(gg).ref_ != 1 {
            if let Some(r) = self.cudd_cache_lookup(cache_tag, f, g, cube) {
                return Some(r);
            }
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Here we can skip the use of cuddI, because the operands are known
        ** to be non-constant.
        */
        let topf = self.perm[self.node(ff).index as usize];
        let topg = self.perm[self.node(gg).index as usize];
        let top = std::cmp::min(topf, topg);
        let topcube = self.perm[self.node(cube).index as usize];

        if topcube < top {
            let ct = self.cudd_t(cube);
            return self.cudd_bdd_clip_and_abs_recur(f, g, ct, distance, direction);
        }
        /* Now, topcube >= top. */

        let index;
        let (ft, fe) = if topf == top {
            index = self.node(ff).index;
            let (mut ft, mut fe) = (self.cudd_t(ff), self.cudd_e(ff));
            if f.is_complement() {
                ft = ft.not();
                fe = fe.not();
            }
            (ft, fe)
        } else {
            index = self.node(gg).index;
            (f, f)
        };

        let (gt, ge) = if topg == top {
            let (mut gt, mut ge) = (self.cudd_t(gg), self.cudd_e(gg));
            if g.is_complement() {
                gt = gt.not();
                ge = ge.not();
            }
            (gt, ge)
        } else {
            (g, g)
        };

        let cube2 = if topcube == top { self.cudd_t(cube) } else { cube };

        let t = self.cudd_bdd_clip_and_abs_recur(ft, gt, cube2, distance, direction)?;

        /* Special case: 1 OR anything = 1. Hence, no need to compute
        ** the else branch if t is 1.
        */
        if t == one && topcube == top {
            if self.node(ff).ref_ != 1 || self.node(gg).ref_ != 1 {
                self.cudd_cache_insert(cache_tag, f, g, cube, one);
            }
            return Some(one);
        }
        self.cudd_ref(t);

        let e = match self.cudd_bdd_clip_and_abs_recur(fe, ge, cube2, distance, direction) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let r;
        if topcube == top {
            /* abstract */
            let rr = match self.cudd_bdd_clipping_and_recur(t.not(), e.not(), distance, (direction == 0) as i32) {
                Some(rr) => rr,
                None => {
                    self.recursive_deref(t);
                    self.recursive_deref(e);
                    return None;
                }
            };
            r = rr.not();
            self.cudd_ref(r);
            self.recursive_deref(t);
            self.recursive_deref(e);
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
                        self.recursive_deref(t);
                        self.recursive_deref(e);
                        return None;
                    }
                };
            } else {
                r = match self.cudd_unique_inter(index as i32, t, e) {
                    Some(r) => r,
                    None => {
                        self.recursive_deref(t);
                        self.recursive_deref(e);
                        return None;
                    }
                };
            }
            self.cudd_deref(e);
            self.cudd_deref(t);
        }
        if self.node(ff).ref_ != 1 || self.node(gg).ref_ != 1 {
            self.cudd_cache_insert(cache_tag, f, g, cube, r);
        }
        Some(r)
    }
}
