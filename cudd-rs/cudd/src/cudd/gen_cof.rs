//! Generalized cofactors for BDDs and ADDs (port of `cuddGenCof.c`).
//!
//! `Cudd_bddMinimize`,
//! `Cudd_SubsetCompress` and `Cudd_SupersetCompress` were ported by G5
//! (they need the approximation package).

use std::collections::HashMap;

use super::add_apply::DdAop;
use super::cache::CacheOp;
use super::cudd_h::*;
use super::cudd_int::*;

/* Codes for edge markings in Cudd_bddLICompaction.  The codes are defined
** so that they can be bitwise ORed to implement the code priority scheme.
*/
const DD_LIC_DC: i32 = 0;
const DD_LIC_1: i32 = 1;
const DD_LIC_0: i32 = 2;
const DD_LIC_NL: i32 = 3;

/// Key for the cache used in the edge marking phase (`MarkCacheKey`).
///
/// C keeps this cache in an `st_table` with the hash `MarkCacheHash` and
/// the comparison `MarkCacheCompare`; the table is never enumerated except
/// to free the keys (`MarkCacheCleanUp`), so a `HashMap` keyed by the pair
/// behaves identically. The derived `Hash` and `Eq` replace `MarkCacheHash`
/// and `MarkCacheCompare`; dropping the map replaces `MarkCacheCleanUp`.
#[doc(alias = "MarkCacheHash")]
#[doc(alias = "MarkCacheCompare")]
#[doc(alias = "MarkCacheCleanUp")]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct MarkCacheKey {
    f: DdNode,
    c: DdNode,
}

impl DdManager {
    /// Port of `Cudd_bddConstrain`: computes f constrain c (f @ c).
    ///
    /// Uses a canonical form: (f' @ c) = (f @ c)'. (Note: this is not true
    /// for c.) Special cases: f @ 0 = 0, f @ 1 = f, 0 @ c = 0, 1 @ c = 1,
    /// f @ f = 1, f @ f' = 0.
    #[doc(alias = "Cudd_bddConstrain")]
    pub fn bdd_constrain(&mut self, f: DdNode, c: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_constrain_recur(f, c);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddRestrict`: BDD restrict according to Coudert and
    /// Madre's algorithm (ICCAD90). If the result is larger than the input
    /// BDD, the input BDD is returned.
    #[doc(alias = "Cudd_bddRestrict")]
    pub fn bdd_restrict(&mut self, f: DdNode, c: DdNode) -> Option<DdNode> {
        let one = self.dd_one();
        /* Check terminal cases here to avoid computing supports in trivial cases.
        ** This also allows us notto check later for the case c == 0, in which
        ** there is no common support. */
        if c == one.not() {
            return Some(one.not());
        }
        if self.is_constant_int(f) {
            return Some(f);
        }
        if f == c {
            return Some(one);
        }
        if f == c.not() {
            return Some(one.not());
        }

        /* Check if supports intersect. */
        let (common_support, supp_f, supp_c) = self.classify_support(f, c)?;
        self.cudd_ref(common_support);
        self.cudd_ref(supp_f);
        self.cudd_ref(supp_c);
        self.iter_deref_bdd(supp_f);

        if common_support == one {
            self.iter_deref_bdd(common_support);
            self.iter_deref_bdd(supp_c);
            return Some(f);
        }
        self.iter_deref_bdd(common_support);

        /* Abstract from c the variables that do not appear in f. */
        let cplus = match self.bdd_exist_abstract(c, supp_c) {
            Some(r) => r,
            None => {
                self.iter_deref_bdd(supp_c);
                return None;
            }
        };
        self.cudd_ref(cplus);
        self.iter_deref_bdd(supp_c);

        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_restrict_recur(f, cplus);
            if self.reordered != 1 {
                break;
            }
        }
        let res = match res {
            Some(r) => r,
            None => {
                self.iter_deref_bdd(cplus);
                self.timeout_handler_check();
                return None;
            }
        };
        self.cudd_ref(res);
        self.iter_deref_bdd(cplus);
        /* Make restric safe by returning the smaller of the input and the
        ** result. */
        let size_f = self.dag_size(f);
        let size_res = self.dag_size(res);
        if size_f <= size_res {
            self.iter_deref_bdd(res);
            Some(f)
        } else {
            self.cudd_deref(res);
            Some(res)
        }
    }

    /// Port of `Cudd_bddNPAnd`: computes f non-polluting-and g.
    ///
    /// The non-polluting AND existentially quantifies the top variable of
    /// the second operand if it does not appear in the first, so that the
    /// variables of the result also appear in `f`. Not commutative.
    #[doc(alias = "Cudd_bddNPAnd")]
    pub fn bdd_np_and(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_np_and_recur(f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_addConstrain`: computes f constrain c for ADDs (`f` an
    /// ADD and `c` a 0-1 ADD).
    #[doc(alias = "Cudd_addConstrain")]
    pub fn add_constrain(&mut self, f: DdNode, c: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_add_constrain_recur(f, c);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_addRestrict`: ADD restrict according to Coudert and
    /// Madre's algorithm (ICCAD90). `c` must be a 0-1 ADD. If the result is
    /// not smaller than the input ADD, or if the computation fails, the
    /// input ADD is returned (as in C; a failure leaves the error code set).
    #[doc(alias = "Cudd_addRestrict")]
    pub fn add_restrict(&mut self, f: DdNode, c: DdNode) -> Option<DdNode> {
        /* Check if supports intersect. */
        let supp_f = self.support(f)?;
        self.cudd_ref(supp_f);
        let supp_c = match self.support(c) {
            Some(s) => s,
            None => {
                self.recursive_deref(supp_f);
                return None;
            }
        };
        self.cudd_ref(supp_c);
        let common_support = match self.bdd_literal_set_intersection(supp_f, supp_c) {
            Some(s) => s,
            None => {
                self.recursive_deref(supp_f);
                self.recursive_deref(supp_c);
                return None;
            }
        };
        self.cudd_ref(common_support);
        self.recursive_deref(supp_f);
        self.recursive_deref(supp_c);
        let intersection = common_support != self.dd_one();
        self.recursive_deref(common_support);

        if intersection {
            let mut res;
            loop {
                self.reordered = 0;
                res = self.cudd_add_restrict_recur(f, c);
                if self.reordered != 1 {
                    break;
                }
            }
            let res = match res {
                Some(r) => r,
                None => {
                    self.timeout_handler_check();
                    return Some(f);
                }
            };
            let size_f = self.dag_size(f);
            let size_res = self.dag_size(res);
            if size_f <= size_res {
                self.cudd_ref(res);
                self.recursive_deref(res);
                Some(f)
            } else {
                Some(res)
            }
        } else {
            Some(f)
        }
    }

    /// Port of `Cudd_bddConstrainDecomp`: BDD conjunctive decomposition as
    /// in McMillan's CAV96 paper.
    ///
    /// Returns a vector with one entry for each BDD variable in the manager
    /// if successful; `None` otherwise. The components have their reference
    /// counts already incremented.
    #[doc(alias = "Cudd_bddConstrainDecomp")]
    pub fn bdd_constrain_decomp(&mut self, f: DdNode) -> Option<Vec<DdNode>> {
        /* Create an initialize decomposition array. */
        let mut decomp: Vec<DdNode> = vec![DdNode::NULL; self.size as usize];
        let mut res;
        loop {
            self.reordered = 0;
            /* Clean up the decomposition array in case reordering took place. */
            for i in 0..self.size as usize {
                if !decomp[i].is_null() {
                    self.iter_deref_bdd(decomp[i]);
                    decomp[i] = DdNode::NULL;
                }
            }
            res = self.cudd_bdd_constrain_decomp(f, &mut decomp);
            if self.reordered != 1 {
                break;
            }
        }
        if res == 0 {
            self.timeout_handler_check();
            return None;
        }
        /* Missing components are constant ones. */
        for d in decomp.iter_mut().take(self.size as usize) {
            if d.is_null() {
                *d = self.one;
                let one = self.one;
                self.cudd_ref(one);
            }
        }
        Some(decomp)
    }

    /// Port of `Cudd_bddCharToVect`: computes a vector of BDDs whose image
    /// equals a non-zero function.
    ///
    /// The i-th component depends only on the first i variables in the
    /// order. Returns a vector with one entry per variable (with reference
    /// counts already incremented) if successful; `None` otherwise.
    #[doc(alias = "Cudd_bddCharToVect")]
    pub fn bdd_char_to_vect(&mut self, f: DdNode) -> Option<Vec<DdNode>> {
        if f == self.dd_one().not() {
            return None;
        }

        let mut vect: Vec<DdNode> = vec![DdNode::NULL; self.size as usize];
        let mut res = None;
        loop {
            self.reordered = 0;
            for i in 0..self.size as usize {
                let x = self.vars[self.invperm[i] as usize];
                res = self.cudd_bdd_char_to_vect(f, x);
                match res {
                    None => {
                        /* Clean up the vector array in case reordering took place. */
                        for j in 0..i {
                            let v = vect[self.invperm[j] as usize];
                            self.iter_deref_bdd(v);
                        }
                        break;
                    }
                    Some(r) => {
                        self.cudd_ref(r);
                        vect[self.invperm[i] as usize] = r;
                    }
                }
            }
            if self.reordered != 1 {
                break;
            }
        }
        if res.is_none() {
            self.timeout_handler_check();
            return None;
        }
        Some(vect)
    }

    /// Port of `Cudd_bddLICompaction`: performs safe minimization of a BDD.
    ///
    /// Produces a function that agrees with `f` wherever `c` is 1 and whose
    /// BDD is not larger than that of `f` (Hong et al., DAC97).
    #[doc(alias = "Cudd_bddLICompaction")]
    pub fn bdd_li_compaction(&mut self, f: DdNode, c: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_li_compaction(f, c);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddSqueeze`: finds a small BDD in the function interval
    /// [`l`, `u`].
    #[doc(alias = "Cudd_bddSqueeze")]
    pub fn bdd_squeeze(&mut self, l: DdNode, u: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_squeeze(l, u);
            if self.reordered != 1 {
                break;
            }
        }
        let mut res = match res {
            Some(r) => r,
            None => {
                self.timeout_handler_check();
                return None;
            }
        };
        /* We now compare the result with the bounds and return the smallest.
        ** We first compare to u, so that in case l == 0 and u == 1, we return
        ** 0 as in other minimization algorithms. */
        let mut size_res = self.dag_size(res);
        let size_u = self.dag_size(u);
        if size_u <= size_res {
            self.cudd_ref(res);
            self.iter_deref_bdd(res);
            res = u;
            size_res = size_u;
        }
        let size_l = self.dag_size(l);
        if size_l <= size_res {
            self.cudd_ref(res);
            self.iter_deref_bdd(res);
            res = l;
        }
        Some(res)
    }

    /// Port of `Cudd_bddInterpolate`: finds an interpolant of two functions,
    /// i.e., a function in the interval [`l`, `u`] that only depends on the
    /// variables common to `l` and `u`. Assumes (without checking) that `l`
    /// implies `u`.
    #[doc(alias = "Cudd_bddInterpolate")]
    pub fn bdd_interpolate(&mut self, l: DdNode, u: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_interpolate(l, u);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /*-----------------------------------------------------------------------*/
    /* Internal functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddBddConstrainRecur`: performs the recursive step of
    /// `Cudd_bddConstrain`.
    #[doc(alias = "cuddBddConstrainRecur")]
    pub(crate) fn cudd_bdd_constrain_recur(&mut self, f: DdNode, c: DdNode) -> Option<DdNode> {
        let mut f = f;
        let mut comple = false;
        let one = self.dd_one();
        let zero = one.not();

        /* Trivial cases. */
        if c == one {
            return Some(f);
        }
        if c == zero {
            return Some(zero);
        }
        if self.is_constant_int(f) {
            return Some(f);
        }
        if f == c {
            return Some(one);
        }
        if f == c.not() {
            return Some(zero);
        }

        /* Make canonical to increase the utilization of the cache. */
        if f.is_complement() {
            f = f.not();
            comple = true;
        }
        /* Now f is a regular pointer to a non-constant node; c is also
        ** non-constant, but may be complemented.
        */

        /* Check the cache. */
        if let Some(r) = self.cudd_cache_lookup2(CacheOp::BddConstrain, f, c) {
            return Some(r.not_cond(comple));
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Recursive step. */
        let cr = c.regular();
        let topf = self.perm[self.index_of(f) as usize];
        let topc = self.perm[self.index_of(cr) as usize];
        let index;
        let (fv, fnv);
        if topf <= topc {
            index = self.index_of(f);
            fv = self.cudd_t(f);
            fnv = self.cudd_e(f);
        } else {
            index = self.index_of(cr);
            fv = f;
            fnv = f;
        }
        let (cv, cnv);
        if topc <= topf {
            let (mut a, mut b) = (self.cudd_t(cr), self.cudd_e(cr));
            if c.is_complement() {
                a = a.not();
                b = b.not();
            }
            cv = a;
            cnv = b;
        } else {
            cv = c;
            cnv = c;
        }

        let mut t;
        if !self.is_constant_int(cv) {
            t = self.cudd_bdd_constrain_recur(fv, cv)?;
        } else if cv == one {
            t = fv;
        } else {
            /* Cv == zero: return Fnv @ Cnv */
            let r = if cnv == one { fnv } else { self.cudd_bdd_constrain_recur(fnv, cnv)? };
            return Some(r.not_cond(comple));
        }
        self.cudd_ref(t);

        let mut e;
        if !self.is_constant_int(cnv) {
            e = match self.cudd_bdd_constrain_recur(fnv, cnv) {
                Some(e) => e,
                None => {
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
        } else if cnv == one {
            e = fnv;
        } else {
            /* Cnv == zero: return Fv @ Cv previously computed */
            self.cudd_deref(t);
            return Some(t.not_cond(comple));
        }
        self.cudd_ref(e);

        let r;
        if t.is_complement() {
            t = t.not();
            e = e.not();
            let r0 = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
            r = match r0 {
                Some(r) => r.not(),
                None => {
                    self.iter_deref_bdd(e);
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
        } else {
            let r0 = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
            r = match r0 {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(e);
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
        }
        self.cudd_deref(t);
        self.cudd_deref(e);

        self.cudd_cache_insert2(CacheOp::BddConstrain, f, c, r);
        Some(r.not_cond(comple))
    }

    /// Port of `cuddBddRestrictRecur`: performs the recursive step of
    /// `Cudd_bddRestrict`.
    #[doc(alias = "cuddBddRestrictRecur")]
    pub(crate) fn cudd_bdd_restrict_recur(&mut self, f: DdNode, c: DdNode) -> Option<DdNode> {
        let mut f = f;
        let mut comple = false;
        let one = self.dd_one();
        let zero = one.not();

        /* Trivial cases */
        if c == one {
            return Some(f);
        }
        if c == zero {
            return Some(zero);
        }
        if self.is_constant_int(f) {
            return Some(f);
        }
        if f == c {
            return Some(one);
        }
        if f == c.not() {
            return Some(zero);
        }

        /* Make canonical to increase the utilization of the cache. */
        if f.is_complement() {
            f = f.not();
            comple = true;
        }
        /* Now f is a regular pointer to a non-constant node; c is also
        ** non-constant, but may be complemented.
        */

        /* Check the cache. */
        if let Some(r) = self.cudd_cache_lookup2(CacheOp::BddRestrict, f, c) {
            return Some(r.not_cond(comple));
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let cr = c.regular();
        let topf = self.perm[self.index_of(f) as usize];
        let topc = self.perm[self.index_of(cr) as usize];

        if topc < topf {
            /* abstract top variable from c */
            /* Find complements of cofactors of c. */
            let (s1, s2) = if c.is_complement() {
                (self.cudd_t(cr), self.cudd_e(cr))
            } else {
                (self.cudd_t(c).not(), self.cudd_e(c).not())
            };
            /* Take the OR by applying DeMorgan. */
            let d = self.cudd_bdd_and_recur(s1, s2)?;
            let d = d.not();
            self.cudd_ref(d);
            let r = match self.cudd_bdd_restrict_recur(f, d) {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(d);
                    return None;
                }
            };
            self.cudd_ref(r);
            self.iter_deref_bdd(d);
            self.cudd_cache_insert2(CacheOp::BddRestrict, f, c, r);
            self.cudd_deref(r);
            return Some(r.not_cond(comple));
        }

        /* Recursive step. Here topf <= topc. */
        let index = self.index_of(f);
        let fv = self.cudd_t(f);
        let fnv = self.cudd_e(f);
        let (cv, cnv);
        if topc == topf {
            let (mut a, mut b) = (self.cudd_t(cr), self.cudd_e(cr));
            if c.is_complement() {
                a = a.not();
                b = b.not();
            }
            cv = a;
            cnv = b;
        } else {
            cv = c;
            cnv = c;
        }

        let mut t;
        if !self.is_constant_int(cv) {
            t = self.cudd_bdd_restrict_recur(fv, cv)?;
        } else if cv == one {
            t = fv;
        } else {
            /* Cv == zero: return(Fnv @ Cnv) */
            let r = if cnv == one { fnv } else { self.cudd_bdd_restrict_recur(fnv, cnv)? };
            return Some(r.not_cond(comple));
        }
        self.cudd_ref(t);

        let mut e;
        if !self.is_constant_int(cnv) {
            e = match self.cudd_bdd_restrict_recur(fnv, cnv) {
                Some(e) => e,
                None => {
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
        } else if cnv == one {
            e = fnv;
        } else {
            /* Cnv == zero: return (Fv @ Cv) previously computed */
            self.cudd_deref(t);
            return Some(t.not_cond(comple));
        }
        self.cudd_ref(e);

        let r;
        if t.is_complement() {
            t = t.not();
            e = e.not();
            let r0 = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
            r = match r0 {
                Some(r) => r.not(),
                None => {
                    self.iter_deref_bdd(e);
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
        } else {
            let r0 = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
            r = match r0 {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(e);
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
        }
        self.cudd_deref(t);
        self.cudd_deref(e);

        self.cudd_cache_insert2(CacheOp::BddRestrict, f, c, r);
        Some(r.not_cond(comple))
    }

    /// Port of `cuddBddNPAndRecur`: implements the recursive step of
    /// `Cudd_bddNPAnd`.
    #[doc(alias = "cuddBddNPAndRecur")]
    pub(crate) fn cudd_bdd_np_and_recur(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let one = self.dd_one();

        /* Terminal cases. */
        let ff = f.regular();
        let gg = g.regular();
        if ff == gg {
            if f == g {
                return Some(one);
            } else {
                return Some(one.not());
            }
        }
        if gg == one {
            if g == one {
                return Some(f);
            } else {
                return Some(g);
            }
        }
        if ff == one {
            return Some(f);
        }

        /* At this point f and g are not constant. */
        /* Check cache. */
        if self.node(ff).ref_ != 1 || self.node(gg).ref_ != 1 {
            if let Some(r) = self.cudd_cache_lookup2(CacheOp::BddNPAnd, f, g) {
                return Some(r);
            }
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Here we can skip the use of cuddI, because the operands are known
        ** to be non-constant.
        */
        let topf = self.perm[self.index_of(ff) as usize];
        let topg = self.perm[self.index_of(gg) as usize];

        if topg < topf {
            /* abstract top variable from g */
            /* Find complements of cofactors of g. */
            let (gt, ge) = if g.is_complement() {
                (self.cudd_t(gg), self.cudd_e(gg))
            } else {
                (self.cudd_t(g).not(), self.cudd_e(g).not())
            };
            /* Take the OR by applying DeMorgan. */
            let d = self.cudd_bdd_and_recur(gt, ge)?;
            let d = d.not();
            self.cudd_ref(d);
            let r = match self.cudd_bdd_np_and_recur(f, d) {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(d);
                    return None;
                }
            };
            self.cudd_ref(r);
            self.iter_deref_bdd(d);
            self.cudd_cache_insert2(CacheOp::BddNPAnd, f, g, r);
            self.cudd_deref(r);
            return Some(r);
        }

        /* Compute cofactors. */
        let index = self.index_of(ff);
        let (mut ft, mut fe) = (self.cudd_t(ff), self.cudd_e(ff));
        if f.is_complement() {
            ft = ft.not();
            fe = fe.not();
        }

        let (gt, ge);
        if topg == topf {
            let (mut a, mut b) = (self.cudd_t(gg), self.cudd_e(gg));
            if g.is_complement() {
                a = a.not();
                b = b.not();
            }
            gt = a;
            ge = b;
        } else {
            gt = g;
            ge = g;
        }

        let t = self.cudd_bdd_and_recur(ft, gt)?;
        self.cudd_ref(t);

        let e = match self.cudd_bdd_and_recur(fe, ge) {
            Some(e) => e,
            None => {
                self.iter_deref_bdd(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let r;
        if t == e {
            r = t;
        } else if t.is_complement() {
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
        if self.node(ff).ref_ != 1 || self.node(gg).ref_ != 1 {
            self.cudd_cache_insert2(CacheOp::BddNPAnd, f, g, r);
        }
        Some(r)
    }

    /// Port of `cuddAddConstrainRecur`: performs the recursive step of
    /// `Cudd_addConstrain`.
    #[doc(alias = "cuddAddConstrainRecur")]
    pub(crate) fn cudd_add_constrain_recur(&mut self, f: DdNode, c: DdNode) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = self.dd_zero();

        /* Trivial cases. */
        if c == one {
            return Some(f);
        }
        if c == zero {
            return Some(zero);
        }
        if self.is_constant_int(f) {
            return Some(f);
        }
        if f == c {
            return Some(one);
        }
        /* Now f and c are non-constant. */

        /* Check the cache. */
        if let Some(r) = self.cudd_cache_lookup2(CacheOp::AddConstrain, f, c) {
            return Some(r);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Recursive step. */
        let topf = self.perm[self.index_of(f) as usize];
        let topc = self.perm[self.index_of(c) as usize];
        let index;
        let (fv, fnv);
        if topf <= topc {
            index = self.index_of(f);
            fv = self.cudd_t(f);
            fnv = self.cudd_e(f);
        } else {
            index = self.index_of(c);
            fv = f;
            fnv = f;
        }
        let (cv, cnv) = if topc <= topf { (self.cudd_t(c), self.cudd_e(c)) } else { (c, c) };

        let t;
        if !self.is_constant_int(cv) {
            t = self.cudd_add_constrain_recur(fv, cv)?;
        } else if cv == one {
            t = fv;
        } else {
            /* Cv == zero: return Fnv @ Cnv */
            let r = if cnv == one { fnv } else { self.cudd_add_constrain_recur(fnv, cnv)? };
            return Some(r);
        }
        self.cudd_ref(t);

        let e;
        if !self.is_constant_int(cnv) {
            e = match self.cudd_add_constrain_recur(fnv, cnv) {
                Some(e) => e,
                None => {
                    self.recursive_deref(t);
                    return None;
                }
            };
        } else if cnv == one {
            e = fnv;
        } else {
            /* Cnv == zero: return Fv @ Cv previously computed */
            self.cudd_deref(t);
            return Some(t);
        }
        self.cudd_ref(e);

        let r = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
        let r = match r {
            Some(r) => r,
            None => {
                self.recursive_deref(e);
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_deref(t);
        self.cudd_deref(e);

        self.cudd_cache_insert2(CacheOp::AddConstrain, f, c, r);
        Some(r)
    }

    /// Port of `cuddAddRestrictRecur`: performs the recursive step of
    /// `Cudd_addRestrict`.
    #[doc(alias = "cuddAddRestrictRecur")]
    pub(crate) fn cudd_add_restrict_recur(&mut self, f: DdNode, c: DdNode) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = self.dd_zero();

        /* Trivial cases */
        if c == one {
            return Some(f);
        }
        if c == zero {
            return Some(zero);
        }
        if self.is_constant_int(f) {
            return Some(f);
        }
        if f == c {
            return Some(one);
        }

        /* Now f and c are non-constant. */

        /* Check the cache. */
        if let Some(r) = self.cudd_cache_lookup2(CacheOp::AddRestrict, f, c) {
            return Some(r);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let topf = self.perm[self.index_of(f) as usize];
        let topc = self.perm[self.index_of(c) as usize];

        if topc < topf {
            /* abstract top variable from c */
            /* Find cofactors of c. */
            let s1 = self.cudd_t(c);
            let s2 = self.cudd_e(c);
            /* Take the OR by applying DeMorgan. */
            let d = self.cudd_add_apply_recur(DdAop::Or, s1, s2)?;
            self.cudd_ref(d);
            let r = match self.cudd_add_restrict_recur(f, d) {
                Some(r) => r,
                None => {
                    self.recursive_deref(d);
                    return None;
                }
            };
            self.cudd_ref(r);
            self.recursive_deref(d);
            self.cudd_cache_insert2(CacheOp::AddRestrict, f, c, r);
            self.cudd_deref(r);
            return Some(r);
        }

        /* Recursive step. Here topf <= topc. */
        let index = self.index_of(f);
        let fv = self.cudd_t(f);
        let fnv = self.cudd_e(f);
        let (cv, cnv) = if topc == topf { (self.cudd_t(c), self.cudd_e(c)) } else { (c, c) };

        let t;
        if !self.is_constant_int(cv) {
            t = self.cudd_add_restrict_recur(fv, cv)?;
        } else if cv == one {
            t = fv;
        } else {
            /* Cv == zero: return(Fnv @ Cnv) */
            if cnv == one {
                return Some(fnv);
            }
            return self.cudd_add_restrict_recur(fnv, cnv);
        }
        self.cudd_ref(t);

        let e;
        if !self.is_constant_int(cnv) {
            e = match self.cudd_add_restrict_recur(fnv, cnv) {
                Some(e) => e,
                None => {
                    self.recursive_deref(t);
                    return None;
                }
            };
        } else if cnv == one {
            e = fnv;
        } else {
            /* Cnv == zero: return (Fv @ Cv) previously computed */
            self.cudd_deref(t);
            return Some(t);
        }
        self.cudd_ref(e);

        let r = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
        let r = match r {
            Some(r) => r,
            None => {
                self.recursive_deref(e);
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_deref(t);
        self.cudd_deref(e);

        self.cudd_cache_insert2(CacheOp::AddRestrict, f, c, r);
        Some(r)
    }

    /// Port of `cuddBddLICompaction`: performs safe minimization of a BDD
    /// (the body of `Cudd_bddLICompaction`).
    #[doc(alias = "cuddBddLICompaction")]
    pub(crate) fn cudd_bdd_li_compaction(&mut self, f: DdNode, c: DdNode) -> Option<DdNode> {
        let zero = self.dd_one().not();
        if c == zero {
            return Some(zero);
        }

        /* We need to use local caches for both steps of this operation.
        ** The results of the edge marking step are only valid as long as the
        ** edge markings themselves are available. However, the edge markings
        ** are lost at the end of one invocation of Cudd_bddLICompaction.
        ** Hence, the cache entries for the edge marking step must be
        ** invalidated at the end of this function.
        ** For the result of the building step we argue as follows. The result
        ** for a node and a given constrain depends on the BDD in which the node
        ** appears. Hence, the same node and constrain may give different results
        ** in successive invocations.
        */
        let mut marktable: HashMap<DdNode, i32> = HashMap::new();
        let mut markcache: HashMap<MarkCacheKey, i32> = HashMap::new();
        if self.cudd_bdd_lic_mark_edges(f, c, &mut marktable, &mut markcache) == CUDD_OUT_OF_MEM {
            return None;
        }
        drop(markcache);
        let mut buildcache: HashMap<DdNode, DdNode> = HashMap::new();
        self.cudd_bdd_lic_build_result(f, &mut buildcache, &marktable)
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddBddConstrainDecomp`: performs the recursive step of
    /// `Cudd_bddConstrainDecomp`. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "cuddBddConstrainDecomp")]
    fn cudd_bdd_constrain_decomp(&mut self, f: DdNode, decomp: &mut [DdNode]) -> i32 {
        if self.is_constant_int(f) {
            return 1;
        }
        /* Compute complements of cofactors. */
        let ff = f.regular();
        let mut fv = self.cudd_t(ff);
        let mut fvn = self.cudd_e(ff);
        if ff == f {
            fv = fv.not();
            fvn = fvn.not();
        }
        /* Compute abstraction of top variable. */
        let f_abs = match self.cudd_bdd_and_recur(fv, fvn) {
            Some(r) => r,
            None => return 0,
        };
        self.cudd_ref(f_abs);
        let f_abs = f_abs.not();
        /* Recursively find the next abstraction and the components of the
        ** decomposition. */
        let ok = self.cudd_bdd_constrain_decomp(f_abs, decomp);
        if ok == 0 {
            self.iter_deref_bdd(f_abs);
            return 0;
        }
        /* Compute the component of the decomposition corresponding to the
        ** top variable and store it in the decomposition array. */
        let result = match self.cudd_bdd_constrain_recur(f, f_abs) {
            Some(r) => r,
            None => {
                self.iter_deref_bdd(f_abs);
                return 0;
            }
        };
        self.cudd_ref(result);
        decomp[self.index_of(ff) as usize] = result;
        self.iter_deref_bdd(f_abs);
        1
    }

    /// Port of `cuddBddCharToVect`: performs the recursive step of
    /// `Cudd_bddCharToVect`. Maintains the invariant that `f` is non-zero.
    ///
    /// Returns the i-th component of the vector if successful; `None`
    /// otherwise.
    #[doc(alias = "cuddBddCharToVect")]
    fn cudd_bdd_char_to_vect(&mut self, f: DdNode, x: DdNode) -> Option<DdNode> {
        /* Check the cache. */
        if let Some(res) = self.cudd_cache_lookup2(CacheOp::BddCharToVect, f, x) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let ff = f.regular();

        let topf = self.cudd_i(self.index_of(ff));
        let level = self.perm[self.index_of(x) as usize];

        if topf > level {
            return Some(x);
        }

        let one = self.dd_one();
        let zero = one.not();

        let comple = ff != f;
        let ft = self.cudd_t(ff).not_cond(comple);
        let fe = self.cudd_e(ff).not_cond(comple);

        if topf == level {
            if ft == zero {
                return Some(zero);
            }
            if fe == zero {
                return Some(one);
            }
            return Some(x);
        }

        /* Here topf < level. */
        if ft == zero {
            return self.cudd_bdd_char_to_vect(fe, x);
        }
        if fe == zero {
            return self.cudd_bdd_char_to_vect(ft, x);
        }

        let t = self.cudd_bdd_char_to_vect(ft, x)?;
        self.cudd_ref(t);
        let e = match self.cudd_bdd_char_to_vect(fe, x) {
            Some(e) => e,
            None => {
                self.iter_deref_bdd(t);
                return None;
            }
        };
        self.cudd_ref(e);
        let var = self.vars[self.index_of(ff) as usize];
        let res = match self.cudd_bdd_ite_recur(var, t, e) {
            Some(r) => r,
            None => {
                self.iter_deref_bdd(t);
                self.iter_deref_bdd(e);
                return None;
            }
        };
        self.cudd_deref(t);
        self.cudd_deref(e);
        self.cudd_cache_insert2(CacheOp::BddCharToVect, f, x, res);
        Some(res)
    }

    /// Port of `cuddBddLICMarkEdges`: performs the edge marking step of
    /// `Cudd_bddLICompaction`.
    ///
    /// Returns the LUB of the markings of the two outgoing edges of `f` if
    /// successful; `CUDD_OUT_OF_MEM` otherwise.
    #[doc(alias = "cuddBddLICMarkEdges")]
    fn cudd_bdd_lic_mark_edges(
        &mut self,
        f: DdNode,
        c: DdNode,
        table: &mut HashMap<DdNode, i32>,
        cache: &mut HashMap<MarkCacheKey, i32>,
    ) -> i32 {
        let one = self.dd_one();
        let zero = one.not();

        /* Terminal cases. */
        if c == zero {
            return DD_LIC_DC;
        }
        if f == one {
            return DD_LIC_1;
        }
        if f == zero {
            return DD_LIC_0;
        }

        /* Make canonical to increase the utilization of the cache. */
        let comple = f.is_complement();
        let f = f.regular();
        /* Now f is a regular pointer to a non-constant node; c may be
        ** constant, or it may be complemented.
        */

        /* Check the cache. */
        let key = MarkCacheKey { f, c };
        if let Some(&r) = cache.get(&key) {
            let mut res = r;
            if comple {
                if res == DD_LIC_0 {
                    res = DD_LIC_1;
                } else if res == DD_LIC_1 {
                    res = DD_LIC_0;
                }
            }
            return res;
        }

        /* Recursive step. */
        let cr = c.regular();
        let topf = self.perm[self.index_of(f) as usize];
        let topc = self.cudd_i(self.index_of(cr));
        let (fv, fnv) = if topf <= topc { (self.cudd_t(f), self.cudd_e(f)) } else { (f, f) };
        let (cv, cnv);
        if topc <= topf {
            /* We know that c is not constant because f is not. */
            let (mut a, mut b) = (self.cudd_t(cr), self.cudd_e(cr));
            if c.is_complement() {
                a = a.not();
                b = b.not();
            }
            cv = a;
            cnv = b;
        } else {
            cv = c;
            cnv = c;
        }

        let res_t = self.cudd_bdd_lic_mark_edges(fv, cv, table, cache);
        if res_t == CUDD_OUT_OF_MEM {
            return CUDD_OUT_OF_MEM;
        }
        let res_e = self.cudd_bdd_lic_mark_edges(fnv, cnv, table, cache);
        if res_e == CUDD_OUT_OF_MEM {
            return CUDD_OUT_OF_MEM;
        }

        /* Update edge markings. */
        if topf <= topc {
            let slot = table.entry(f).or_insert(0);
            *slot |= (res_t << 2) | res_e;
        }

        /* Cache result. */
        let mut res = res_t | res_e;
        cache.insert(key, res);

        /* Take into account possible complementation. */
        if comple {
            if res == DD_LIC_0 {
                res = DD_LIC_1;
            } else if res == DD_LIC_1 {
                res = DD_LIC_0;
            }
        }
        res
    }

    /// Port of `cuddBddLICBuildResult`: builds the result of
    /// `Cudd_bddLICompaction`.
    #[doc(alias = "cuddBddLICBuildResult")]
    fn cudd_bdd_lic_build_result(
        &mut self,
        f: DdNode,
        cache: &mut HashMap<DdNode, DdNode>,
        table: &HashMap<DdNode, i32>,
    ) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = one.not();

        if self.is_constant_int(f) {
            return Some(f);
        }
        /* Make canonical to increase the utilization of the cache. */
        let comple = f.is_complement();
        let f = f.regular();

        /* Check the cache. */
        if let Some(&r) = cache.get(&f) {
            return Some(r.not_cond(comple));
        }

        /* Retrieve the edge markings. */
        let markings = *table.get(&f)?;
        let mark_t = markings >> 2;
        let mark_e = markings & 3;

        let index = self.index_of(f);
        let fv = self.cudd_t(f);
        let fnv = self.cudd_e(f);

        let mut t = if mark_t == DD_LIC_NL {
            self.cudd_bdd_lic_build_result(fv, cache, table)?
        } else if mark_t == DD_LIC_1 {
            one
        } else {
            zero
        };
        self.cudd_ref(t);

        let mut e = if mark_e == DD_LIC_NL {
            match self.cudd_bdd_lic_build_result(fnv, cache, table) {
                Some(e) => e,
                None => {
                    self.iter_deref_bdd(t);
                    return None;
                }
            }
        } else if mark_e == DD_LIC_1 {
            one
        } else {
            zero
        };
        self.cudd_ref(e);

        let r;
        if mark_t == DD_LIC_DC && mark_e != DD_LIC_DC {
            r = e;
        } else if mark_t != DD_LIC_DC && mark_e == DD_LIC_DC {
            r = t;
        } else if t.is_complement() {
            t = t.not();
            e = e.not();
            let r0 = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
            r = match r0 {
                Some(r) => r.not(),
                None => {
                    self.iter_deref_bdd(e);
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
        } else {
            let r0 = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
            r = match r0 {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(e);
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
        }
        self.cudd_deref(t);
        self.cudd_deref(e);

        cache.insert(f, r);
        Some(r.not_cond(comple))
    }

    /// Port of `cuddBddSqueeze`: performs the recursive step of
    /// `Cudd_bddSqueeze`.
    ///
    /// Complementing and swapping the bounds gives the complement of the
    /// solution, so the upper bound is always made regular.
    #[doc(alias = "cuddBddSqueeze")]
    fn cudd_bdd_squeeze(&mut self, l: DdNode, u: DdNode) -> Option<DdNode> {
        let (mut l, mut u) = (l, u);
        let mut comple = false;

        if l == u {
            return Some(l);
        }
        let one = self.dd_one();
        let zero = one.not();
        /* The only case when l == zero && u == one is at the top level,
        ** where returning either one or zero is OK. In all other cases
        ** the procedure will detect such a case and will perform
        ** remapping. Therefore the order in which we test l and u at this
        ** point is immaterial. */
        if l == zero {
            return Some(l);
        }
        if u == one {
            return Some(u);
        }

        /* Make canonical to increase the utilization of the cache. */
        if u.is_complement() {
            let temp = l.not();
            l = u.not();
            u = temp;
            comple = true;
        }
        /* At this point u is regular and non-constant; l is non-constant, but
        ** may be complemented. */

        /* Here we could check the relative sizes. */

        /* Check the cache. */
        if let Some(r) = self.cudd_cache_lookup2(CacheOp::BddSqueeze, l, u) {
            return Some(r.not_cond(comple));
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Recursive step. */
        let lr = l.regular();
        let topu = self.perm[self.index_of(u) as usize];
        let topl = self.perm[self.index_of(lr) as usize];
        let index;
        let (ut, ue);
        if topu <= topl {
            index = self.index_of(u);
            ut = self.cudd_t(u);
            ue = self.cudd_e(u);
        } else {
            index = self.index_of(lr);
            ut = u;
            ue = u;
        }
        let (lt, le);
        if topl <= topu {
            let (mut a, mut b) = (self.cudd_t(lr), self.cudd_e(lr));
            if l.is_complement() {
                a = a.not();
                b = b.not();
            }
            lt = a;
            le = b;
        } else {
            lt = l;
            le = l;
        }

        /* If one interval is contained in the other, use the smaller
        ** interval. This corresponds to one-sided matching. */
        if (lt == zero || self.bdd_leq(lt, le) != 0) && (ut == one || self.bdd_leq(ue, ut) != 0) {
            /* remap */
            let r = self.cudd_bdd_squeeze(le, ue)?;
            return Some(r.not_cond(comple));
        } else if (le == zero || self.bdd_leq(le, lt) != 0) && (ue == one || self.bdd_leq(ut, ue) != 0) {
            /* remap */
            let r = self.cudd_bdd_squeeze(lt, ut)?;
            return Some(r.not_cond(comple));
        } else if (le == zero || self.bdd_leq(le, ut.not()) != 0) && (ue == one || self.bdd_leq(lt.not(), ue) != 0) {
            /* c-remap */
            // C does not check this result for NULL (it would crash in
            // cuddRef); returning NULL is the only safe behaviour.
            let t = self.cudd_bdd_squeeze(lt, ut)?;
            self.cudd_ref(t);
            let r;
            if t.is_complement() {
                r = match self.cudd_unique_inter(index as i32, t.not(), t) {
                    Some(r) => r.not(),
                    None => {
                        self.iter_deref_bdd(t);
                        return None;
                    }
                };
            } else {
                r = match self.cudd_unique_inter(index as i32, t, t.not()) {
                    Some(r) => r,
                    None => {
                        self.iter_deref_bdd(t);
                        return None;
                    }
                };
            }
            self.cudd_deref(t);
            self.cudd_cache_insert2(CacheOp::BddSqueeze, l, u, r);
            return Some(r.not_cond(comple));
        } else if (lt == zero || self.bdd_leq(lt, ue.not()) != 0) && (ut == one || self.bdd_leq(le.not(), ut) != 0) {
            /* c-remap */
            // See above: C does not check this result for NULL.
            let e = self.cudd_bdd_squeeze(le, ue)?;
            self.cudd_ref(e);
            let r;
            if e.is_complement() {
                r = match self.cudd_unique_inter(index as i32, e.not(), e) {
                    Some(r) => r,
                    None => {
                        self.iter_deref_bdd(e);
                        return None;
                    }
                };
            } else {
                r = match self.cudd_unique_inter(index as i32, e, e.not()) {
                    Some(r) => r.not(),
                    None => {
                        self.iter_deref_bdd(e);
                        return None;
                    }
                };
            }
            self.cudd_deref(e);
            self.cudd_cache_insert2(CacheOp::BddSqueeze, l, u, r);
            return Some(r.not_cond(comple));
        }

        /* (The two-sided matching code of C is disabled with #if 0.) */

        let mut t = self.cudd_bdd_squeeze(lt, ut)?;
        self.cudd_ref(t);
        let mut e = match self.cudd_bdd_squeeze(le, ue) {
            Some(e) => e,
            None => {
                self.iter_deref_bdd(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let r;
        if t.is_complement() {
            t = t.not();
            e = e.not();
            let r0 = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
            r = match r0 {
                Some(r) => r.not(),
                None => {
                    self.iter_deref_bdd(e);
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
        } else {
            let r0 = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
            r = match r0 {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(e);
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
        }
        self.cudd_deref(t);
        self.cudd_deref(e);

        self.cudd_cache_insert2(CacheOp::BddSqueeze, l, u, r);
        Some(r.not_cond(comple))
    }

    /// Port of `cuddBddInterpolate`: performs the recursive step of
    /// `Cudd_bddInterpolate`.
    #[doc(alias = "cuddBddInterpolate")]
    fn cudd_bdd_interpolate(&mut self, l: DdNode, u: DdNode) -> Option<DdNode> {
        let (mut l, mut u) = (l, u);
        let mut comple = false;

        if l == u {
            return Some(l);
        }
        let one = self.dd_one();
        let zero = one.not();
        if l == zero {
            return Some(l);
        }
        if u == one {
            return Some(u);
        }

        /* Make canonical to increase the utilization of the cache. */
        if u.is_complement() {
            let temp = l.not();
            l = u.not();
            u = temp;
            comple = true;
        }
        /* At this point u is regular and non-constant; l is non-constant, but
        ** may be complemented. */

        /* Check the cache. */
        if let Some(r) = self.cudd_cache_lookup2(CacheOp::BddInterpolate, l, u) {
            return Some(r.not_cond(comple));
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Recursive step. */
        let lr = l.regular();
        let topu = self.perm[self.index_of(u) as usize];
        let topl = self.perm[self.index_of(lr) as usize];

        if topu < topl {
            /* Universally quantify top variable from upper bound. */
            let ut = self.cudd_t(u);
            let ue = self.cudd_e(u);
            let qu = self.cudd_bdd_and_recur(ut, ue)?;
            self.cudd_ref(qu);
            let r = match self.cudd_bdd_interpolate(l, qu) {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(qu);
                    return None;
                }
            };
            self.cudd_ref(r);
            self.iter_deref_bdd(qu);
            self.cudd_cache_insert2(CacheOp::BddInterpolate, l, u, r);
            self.cudd_deref(r);
            return Some(r.not_cond(comple));
        } else if topl < topu {
            /* Existentially quantify top variable from lower bound. */
            /* Find complements of cofactors of c. */
            let (lt, le) = if l.is_complement() {
                (self.cudd_t(lr), self.cudd_e(lr))
            } else {
                (self.cudd_t(l).not(), self.cudd_e(l).not())
            };
            /* Disjoin cofactors by applying DeMorgan. */
            let ql = self.cudd_bdd_and_recur(lt, le)?;
            self.cudd_ref(ql);
            let ql = ql.not();
            let r = match self.cudd_bdd_interpolate(ql, u) {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(ql);
                    return None;
                }
            };
            self.cudd_ref(r);
            self.iter_deref_bdd(ql);
            self.cudd_cache_insert2(CacheOp::BddInterpolate, l, u, r);
            self.cudd_deref(r);
            return Some(r.not_cond(comple));
        }

        /* Both bounds depend on the top variable: split and recur. */
        let index = self.index_of(u);
        let ut = self.cudd_t(u);
        let ue = self.cudd_e(u);
        let (mut lt, mut le) = (self.cudd_t(lr), self.cudd_e(lr));
        if l.is_complement() {
            lt = lt.not();
            le = le.not();
        }

        let mut t = self.cudd_bdd_interpolate(lt, ut)?;
        self.cudd_ref(t);
        let mut e = match self.cudd_bdd_interpolate(le, ue) {
            Some(e) => e,
            None => {
                self.iter_deref_bdd(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let r;
        if t.is_complement() {
            t = t.not();
            e = e.not();
            let r0 = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
            r = match r0 {
                Some(r) => r.not(),
                None => {
                    self.iter_deref_bdd(e);
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
        } else {
            let r0 = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
            r = match r0 {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(e);
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
        }
        self.cudd_deref(t);
        self.cudd_deref(e);

        self.cudd_cache_insert2(CacheOp::BddInterpolate, l, u, r);
        Some(r.not_cond(comple))
    }
}

/* G5: the functions of cuddGenCof.c that need the approximation package. */
impl DdManager {
    /// Port of `Cudd_bddMinimize`: finds a small BDD that agrees with `f`
    /// over `c`. Returns the result if successful; `None` otherwise.
    #[doc(alias = "Cudd_bddMinimize")]
    pub fn bdd_minimize(&mut self, f: DdNode, c: DdNode) -> Option<DdNode> {
        let one = self.dd_one();
        if c == one.not() {
            return Some(c);
        }
        if self.is_constant_int(f) {
            return Some(f);
        }
        if f == c {
            return Some(one);
        }
        if f == c.not() {
            return Some(one.not());
        }

        let cplus = self.remap_over_approx(c, 0, 0, 1.0)?;
        self.cudd_ref(cplus);
        let res = match self.bdd_li_compaction(f, cplus) {
            Some(r) => r,
            None => {
                self.iter_deref_bdd(cplus);
                return None;
            }
        };
        self.cudd_ref(res);
        self.iter_deref_bdd(cplus);
        self.cudd_deref(res);
        Some(res)
    }

    /// Port of `Cudd_SubsetCompress`: finds a dense subset of BDD `f`.
    ///
    /// Density is the ratio of number of minterms to number of nodes. Uses
    /// several techniques in series (short paths, remapping, squeezing). See
    /// `Cudd_SubsetShortPaths` for the threshold and nvars parameters.
    #[doc(alias = "Cudd_SubsetCompress")]
    pub fn subset_compress(&mut self, f: DdNode, nvars: i32, threshold: i32) -> Option<DdNode> {
        let tmp1 = self.subset_short_paths(f, nvars, threshold, 0)?;
        self.cudd_ref(tmp1);
        let tmp2 = match self.remap_under_approx(tmp1, nvars, 0, 0.95) {
            Some(t) => t,
            None => {
                self.iter_deref_bdd(tmp1);
                return None;
            }
        };
        self.cudd_ref(tmp2);
        self.iter_deref_bdd(tmp1);
        let res = match self.bdd_squeeze(tmp2, f) {
            Some(r) => r,
            None => {
                self.iter_deref_bdd(tmp2);
                return None;
            }
        };
        self.cudd_ref(res);
        self.iter_deref_bdd(tmp2);
        self.cudd_deref(res);
        Some(res)
    }

    /// Port of `Cudd_SupersetCompress`: finds a dense superset of BDD `f`
    /// (the complement of a dense subset of the complement).
    #[doc(alias = "Cudd_SupersetCompress")]
    pub fn superset_compress(&mut self, f: DdNode, nvars: i32, threshold: i32) -> Option<DdNode> {
        let subset = self.subset_compress(f.not(), nvars, threshold);
        subset.map(|s| s.not())
    }
}

#[cfg(test)]
mod tests {
    //! Truth-table oracle for `Cudd_addConstrain` (ADDs cannot be built
    //! outside the crate until the ADD operators of G3 exist, so the ADDs
    //! are built here directly with `cuddUniqueInter`).

    use super::*;

    /// Builds (referenced) the ADD of a table over variables `vars` (whose
    /// levels increase), splitting on the lowest bit first.
    fn build_add(dd: &mut DdManager, t: &[f64], var: u32) -> DdNode {
        if t.len() == 1 {
            let r = dd.cudd_unique_const(t[0]).unwrap();
            dd.cudd_ref(r);
            return r;
        }
        let hi: Vec<f64> = t.iter().skip(1).step_by(2).copied().collect();
        let lo: Vec<f64> = t.iter().step_by(2).copied().collect();
        let h = build_add(dd, &hi, var + 1);
        let l = build_add(dd, &lo, var + 1);
        let r = if h == l {
            h
        } else {
            let r = dd.cudd_unique_inter(var as i32, h, l).unwrap();
            dd.cudd_ref(r);
            dd.recursive_deref(h);
            dd.recursive_deref(l);
            r
        };
        if h == l {
            dd.recursive_deref(l);
        }
        r
    }

    fn eval_add(dd: &DdManager, f: DdNode, a: usize, n: usize) -> f64 {
        let inputs: Vec<i32> = (0..n).map(|i| (a >> i & 1) as i32).collect();
        dd.cudd_v(dd.eval(f, &inputs))
    }

    #[test]
    fn add_constrain_oracle() {
        let n = 4;
        let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
        for _ in 0..n {
            dd.bdd_new_var().unwrap();
        }
        let mut seed: u64 = 0x1234_5678_9abc_def1;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for step in 0..400 {
            let tf: Vec<f64> = (0..1usize << n)
                .map(|_| {
                    let x = next();
                    if x % 3 == 0 {
                        0.0
                    } else {
                        (x % 5) as f64
                    }
                })
                .collect();
            let density = next() % 4;
            let tc: Vec<f64> = (0..1usize << n).map(|_| if next() % 4 >= density { 1.0 } else { 0.0 }).collect();
            let f = build_add(&mut dd, &tf, 0);
            let c = build_add(&mut dd, &tc, 0);
            let r = dd.add_constrain(f, c).unwrap();
            dd.cudd_ref(r);
            // Spec: f evaluated at the closest point of c (variable i has
            // weight 2^(n-1-i) in the identity order); F @ 0 = 0.
            let expect: Vec<f64> = (0..1usize << n)
                .map(|x| {
                    let best = (0..1usize << n)
                        .filter(|&y| tc[y] != 0.0)
                        .min_by_key(|&y| (0..n).filter(|&i| (x ^ y) >> i & 1 == 1).map(|i| 1u32 << (n - 1 - i)).sum::<u32>());
                    match best {
                        Some(y) => tf[y],
                        None => 0.0,
                    }
                })
                .collect();
            for (x, &e) in expect.iter().enumerate() {
                assert_eq!(eval_add(&dd, r, x, n), e, "addConstrain step {} point {}", step, x);
            }
            // Canonicity.
            let b = build_add(&mut dd, &expect, 0);
            assert_eq!(b, r, "addConstrain canonicity at step {}", step);
            // Special cases from the C documentation.
            let one = dd.dd_one();
            let zero = dd.dd_zero();
            assert_eq!(dd.add_constrain(f, one), Some(f));
            assert_eq!(dd.add_constrain(f, zero), Some(zero));
            assert_eq!(dd.add_constrain(zero, c), Some(zero));
            if tc.iter().any(|&v| v != 0.0) {
                assert_eq!(dd.add_constrain(one, c), Some(one));
            }
            for x in [b, r, f, c] {
                dd.recursive_deref(x);
            }
        }
        dd.garbage_collect();
        assert_eq!(dd.debug_check(), 0);
        assert_eq!(dd.check_keys(), 0);
    }
}
