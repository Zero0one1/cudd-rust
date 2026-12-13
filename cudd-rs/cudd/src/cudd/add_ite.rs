//! ADD ITE function and satellites (port of `cuddAddIte.c`).

use super::cache::CacheOp;
use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_addIte`: implements ITE(f,g,h).
    ///
    /// This procedure assumes that f is a 0-1 ADD. Returns the result if
    /// successful; `None` otherwise.
    #[doc(alias = "Cudd_addIte")]
    pub fn add_ite(&mut self, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_add_ite_recur(f, g, h);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_addIteConstant`: implements ITEconstant for ADDs.
    ///
    /// f must be a 0-1 ADD. Returns a pointer to the resulting ADD (which
    /// may or may not be constant) or [`DD_NON_CONSTANT`]. No new nodes are
    /// created.
    #[doc(alias = "Cudd_addIteConstant")]
    pub fn add_ite_constant(&mut self, f: DdNode, g: DdNode, h: DdNode) -> DdNode {
        let (mut g, mut h) = (g, h);

        /* Trivial cases. */
        let one = self.dd_one();
        if f == one {
            /* ITE(1,G,H) = G */
            return g;
        }
        let zero = self.dd_zero();
        if f == zero {
            /* ITE(0,G,H) = H */
            return h;
        }

        /* From now on, f is known not to be a constant. */
        add_var_to_const(f, &mut g, &mut h, one, zero);

        /* Check remaining one variable cases. */
        if g == h {
            /* ITE(F,G,G) = G */
            return g;
        }
        if self.is_constant_int(g) && self.is_constant_int(h) {
            return DD_NON_CONSTANT;
        }

        let topf = self.cudd_i(self.index_of(f));
        let topg = self.cudd_i(self.index_of(g));
        let toph = self.cudd_i(self.index_of(h));
        let mut v = std::cmp::min(topg, toph);

        /* ITE(F,G,H) = (x,G,H) (non constant) if F = (x,1,0), x < top(G,H). */
        if topf < v && self.is_constant_int(self.cudd_t(f)) && self.is_constant_int(self.cudd_e(f)) {
            return DD_NON_CONSTANT;
        }

        /* Check cache. */
        if let Some(r) = self.cudd_constant_lookup(DD_ADD_ITE_CONSTANT_TAG, f, g, h) {
            return r;
        }

        /* Compute cofactors. */
        let (fv, fnv);
        if topf <= v {
            v = std::cmp::min(topf, v); /* v = top_var(F,G,H) */
            fv = self.cudd_t(f);
            fnv = self.cudd_e(f);
        } else {
            fv = f;
            fnv = f;
        }
        let (gv, gnv);
        if topg == v {
            gv = self.cudd_t(g);
            gnv = self.cudd_e(g);
        } else {
            gv = g;
            gnv = g;
        }
        let (hv, hnv);
        if toph == v {
            hv = self.cudd_t(h);
            hnv = self.cudd_e(h);
        } else {
            hv = h;
            hnv = h;
        }

        /* Recursive step. */
        let t = self.add_ite_constant(fv, gv, hv);
        if t == DD_NON_CONSTANT || !self.is_constant_int(t) {
            self.cudd_cache_insert(DD_ADD_ITE_CONSTANT_TAG, f, g, h, DD_NON_CONSTANT);
            return DD_NON_CONSTANT;
        }
        let e = self.add_ite_constant(fnv, gnv, hnv);
        if e == DD_NON_CONSTANT || !self.is_constant_int(e) || t != e {
            self.cudd_cache_insert(DD_ADD_ITE_CONSTANT_TAG, f, g, h, DD_NON_CONSTANT);
            return DD_NON_CONSTANT;
        }
        self.cudd_cache_insert(DD_ADD_ITE_CONSTANT_TAG, f, g, h, t);
        t
    }

    /// Port of `Cudd_addEvalConst`: checks whether ADD g is constant
    /// whenever ADD f is 1.
    ///
    /// f must be a 0-1 ADD. Returns either a constant or
    /// [`DD_NON_CONSTANT`]. If f is identically 0, the check is assumed to
    /// be successful, and the background value is returned. No new nodes are
    /// created.
    ///
    /// As in C, the lookup uses `cuddConstantLookup` with
    /// `DD_ADD_EVAL_CONST_TAG` while the insertions use `cuddCacheInsert2`
    /// keyed by `Cudd_addEvalConst`.
    #[doc(alias = "Cudd_addEvalConst")]
    pub fn add_eval_const(&mut self, f: DdNode, g: DdNode) -> DdNode {
        /* Terminal cases. */
        if f == self.dd_one() || self.is_constant_int(g) {
            return g;
        }
        let zero = self.dd_zero();
        if f == zero {
            return self.background;
        }

        /* From now on, f and g are known not to be constants. */
        let topf = self.cudd_i(self.index_of(f));
        let topg = self.cudd_i(self.index_of(g));

        /* Check cache. */
        if let Some(r) = self.cudd_constant_lookup(DD_ADD_EVAL_CONST_TAG, f, g, g) {
            return r;
        }

        /* Compute cofactors. */
        let (fv, fnv);
        if topf <= topg {
            fv = self.cudd_t(f);
            fnv = self.cudd_e(f);
        } else {
            fv = f;
            fnv = f;
        }
        let (gv, gnv);
        if topg <= topf {
            gv = self.cudd_t(g);
            gnv = self.cudd_e(g);
        } else {
            gv = g;
            gnv = g;
        }

        /* Recursive step. */
        if fv != zero {
            let t = self.add_eval_const(fv, gv);
            if t == DD_NON_CONSTANT || !self.is_constant_int(t) {
                self.cudd_cache_insert2(CacheOp::AddEvalConst, f, g, DD_NON_CONSTANT);
                return DD_NON_CONSTANT;
            }
            if fnv != zero {
                let e = self.add_eval_const(fnv, gnv);
                if e == DD_NON_CONSTANT || !self.is_constant_int(e) || t != e {
                    self.cudd_cache_insert2(CacheOp::AddEvalConst, f, g, DD_NON_CONSTANT);
                    return DD_NON_CONSTANT;
                }
            }
            self.cudd_cache_insert2(CacheOp::AddEvalConst, f, g, t);
            t
        } else {
            /* Fnv must be != zero */
            let e = self.add_eval_const(fnv, gnv);
            self.cudd_cache_insert2(CacheOp::AddEvalConst, f, g, e);
            e
        }
    }

    /// Port of `Cudd_addCmpl`: computes the complement of an ADD a la C
    /// language.
    ///
    /// The complement of 0 is 1 and the complement of everything else is 0.
    #[doc(alias = "Cudd_addCmpl")]
    pub fn add_cmpl(&mut self, f: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_add_cmpl_recur(f);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_addLeq`: determines whether f is less than or equal
    /// to g.
    ///
    /// Returns 1 if f is less than or equal to g; 0 otherwise. No new nodes
    /// are created. This procedure works for arbitrary ADDs. For 0-1 ADDs
    /// `Cudd_addEvalConst` is more efficient.
    #[doc(alias = "Cudd_addLeq")]
    pub fn add_leq(&mut self, f: DdNode, g: DdNode) -> i32 {
        /* Terminal cases. */
        if f == g {
            return 1;
        }

        if self.is_constant_int(f) {
            if self.is_constant_int(g) {
                return (self.cudd_v(f) <= self.cudd_v(g)) as i32;
            }
            if f == self.minusinfinity {
                return 1;
            }
            if f == self.plusinfinity {
                return 0; /* since f != g */
            }
        }
        if g == self.plusinfinity {
            return 1;
        }
        if g == self.minusinfinity {
            return 0; /* since f != g */
        }

        /* Check cache. */
        if let Some(tmp) = self.cudd_cache_lookup2(CacheOp::AddLeq, f, g) {
            return (tmp == self.dd_one()) as i32;
        }

        /* Compute cofactors. One of f and g is not constant. */
        let topf = self.cudd_i(self.index_of(f));
        let topg = self.cudd_i(self.index_of(g));
        let (fv, fvn);
        if topf <= topg {
            fv = self.cudd_t(f);
            fvn = self.cudd_e(f);
        } else {
            fv = f;
            fvn = f;
        }
        let (gv, gvn);
        if topg <= topf {
            gv = self.cudd_t(g);
            gvn = self.cudd_e(g);
        } else {
            gv = g;
            gvn = g;
        }

        let res = (self.add_leq(fvn, gvn) != 0 && self.add_leq(fv, gv) != 0) as i32;

        /* Store result in cache and return. */
        let one = self.dd_one();
        self.cudd_cache_insert2(CacheOp::AddLeq, f, g, one.not_cond(res == 0));
        res
    }

    /// Port of `cuddAddIteRecur`: implements the recursive step of
    /// `Cudd_addIte(f,g,h)`.
    #[doc(alias = "cuddAddIteRecur")]
    pub(crate) fn cudd_add_ite_recur(&mut self, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
        let (mut g, mut h) = (g, h);

        /* Trivial cases. */

        /* One variable cases. */
        let one = self.dd_one();
        if f == one {
            /* ITE(1,G,H) = G */
            return Some(g);
        }
        let zero = self.dd_zero();
        if f == zero {
            /* ITE(0,G,H) = H */
            return Some(h);
        }

        /* From now on, f is known to not be a constant. */
        add_var_to_const(f, &mut g, &mut h, one, zero);

        /* Check remaining one variable cases. */
        if g == h {
            /* ITE(F,G,G) = G */
            return Some(g);
        }

        if g == one {
            /* ITE(F,1,0) = F */
            if h == zero {
                return Some(f);
            }
        }

        let topf = self.cudd_i(self.index_of(f));
        let topg = self.cudd_i(self.index_of(g));
        let toph = self.cudd_i(self.index_of(h));
        let mut v = std::cmp::min(topg, toph);

        /* A shortcut: ITE(F,G,H) = (x,G,H) if F=(x,1,0), x < top(G,H). */
        if topf < v && self.cudd_t(f) == one && self.cudd_e(f) == zero {
            return self.cudd_unique_inter(self.index_of(f) as i32, g, h);
        }
        if topf < v && self.cudd_t(f) == zero && self.cudd_e(f) == one {
            return self.cudd_unique_inter(self.index_of(f) as i32, h, g);
        }

        /* Check cache. */
        if let Some(r) = self.cudd_cache_lookup(DD_ADD_ITE_TAG, f, g, h) {
            return Some(r);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Compute cofactors. */
        let mut index = self.index_of(f);
        let (fv, fnv);
        if topf <= v {
            v = std::cmp::min(topf, v); /* v = top_var(F,G,H) */
            fv = self.cudd_t(f);
            fnv = self.cudd_e(f);
        } else {
            fv = f;
            fnv = f;
        }
        let (gv, gnv);
        if topg == v {
            index = self.index_of(g);
            gv = self.cudd_t(g);
            gnv = self.cudd_e(g);
        } else {
            gv = g;
            gnv = g;
        }
        let (hv, hnv);
        if toph == v {
            index = self.index_of(h);
            hv = self.cudd_t(h);
            hnv = self.cudd_e(h);
        } else {
            hv = h;
            hnv = h;
        }

        /* Recursive step. */
        let t = self.cudd_add_ite_recur(fv, gv, hv)?;
        self.cudd_ref(t);

        let e = match self.cudd_add_ite_recur(fnv, gnv, hnv) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let r = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
        let r = match r {
            Some(r) => r,
            None => {
                self.recursive_deref(t);
                self.recursive_deref(e);
                return None;
            }
        };
        self.cudd_deref(t);
        self.cudd_deref(e);

        self.cudd_cache_insert(DD_ADD_ITE_TAG, f, g, h, r);

        Some(r)
    }

    /// Port of `cuddAddCmplRecur`: performs the recursive step of
    /// `Cudd_addCmpl`.
    #[doc(alias = "cuddAddCmplRecur")]
    pub(crate) fn cudd_add_cmpl_recur(&mut self, f: DdNode) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = self.dd_zero();

        if self.is_constant_int(f) {
            if f == zero {
                return Some(one);
            } else {
                return Some(zero);
            }
        }
        if let Some(r) = self.cudd_cache_lookup1(CacheOp::AddCmpl, f) {
            return Some(r);
        }
        if self.check_whether_to_give_up() {
            return None;
        }
        let fv = self.cudd_t(f);
        let fnv = self.cudd_e(f);
        let t = self.cudd_add_cmpl_recur(fv)?;
        self.cudd_ref(t);
        let e = match self.cudd_add_cmpl_recur(fnv) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);
        let r = if t == e { Some(t) } else { self.cudd_unique_inter(self.index_of(f) as i32, t, e) };
        let r = match r {
            Some(r) => r,
            None => {
                self.recursive_deref(t);
                self.recursive_deref(e);
                return None;
            }
        };
        self.cudd_deref(t);
        self.cudd_deref(e);
        self.cudd_cache_insert1(CacheOp::AddCmpl, f, r);
        Some(r)
    }
}

/// Port of `addVarToConst` (static): replaces variables with constants if
/// possible (part of canonical form).
#[doc(alias = "addVarToConst")]
fn add_var_to_const(f: DdNode, gp: &mut DdNode, hp: &mut DdNode, one: DdNode, zero: DdNode) {
    let g = *gp;
    let h = *hp;

    if f == g {
        /* ITE(F,F,H) = ITE(F,1,H) = F + H */
        *gp = one;
    }

    if f == h {
        /* ITE(F,G,F) = ITE(F,G,0) = F * G */
        *hp = zero;
    }
}
