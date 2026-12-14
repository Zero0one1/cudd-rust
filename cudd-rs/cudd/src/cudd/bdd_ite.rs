//! BDD ITE function and satellites (port of `cuddBddIte.c`).

use super::cache::CacheOp;
use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_bddIte`: implements ITE(f,g,h), the function
    /// `(f ∧ g) ∨ (¬f ∧ h)`.
    ///
    /// Returns the result if successful; `None` if the intermediate result
    /// blows up ([`DdManager::read_error_code`] gives the reason). The result
    /// is not referenced.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    /// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    /// let x = dd.bdd_ith_var(0).unwrap(); // projection functions need no ref_
    /// let y = dd.bdd_ith_var(1).unwrap();
    /// let z = dd.bdd_ith_var(2).unwrap();
    /// let f = dd.bdd_ite(x, y, z).unwrap(); // x ? y : z
    /// dd.ref_(f); // keep f alive across later calls
    /// assert_eq!(dd.eval(f, &[1, 1, 0]), dd.read_one());
    /// assert_eq!(dd.eval(f, &[0, 1, 0]), dd.read_logic_zero());
    /// // ITE(x, 1, 0) = x.
    /// let (one, zero) = (dd.read_one(), dd.read_logic_zero());
    /// assert_eq!(dd.bdd_ite(x, one, zero), Some(x));
    /// dd.recursive_deref(f);
    /// # assert_eq!(dd.check_zero_ref(), 0);
    /// ```
    #[doc(alias = "Cudd_bddIte")]
    pub fn bdd_ite(&mut self, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_ite_recur(f, g, h);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddIteLimit`: implements ITE(f,g,h) unless too many nodes
    /// are required (more than `limit` new nodes).
    #[doc(alias = "Cudd_bddIteLimit")]
    pub fn bdd_ite_limit(&mut self, f: DdNode, g: DdNode, h: DdNode, limit: u32) -> Option<DdNode> {
        let save_limit = self.max_live;
        self.max_live = (self.keys.wrapping_sub(self.dead))
            .wrapping_add(self.keys_z.wrapping_sub(self.dead_z))
            .wrapping_add(limit);
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_ite_recur(f, g, h);
            if self.reordered != 1 {
                break;
            }
        }
        self.max_live = save_limit;
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddIteConstant`: implements ITEconstant(f,g,h).
    ///
    /// Returns a pointer to the resulting BDD (which may or may not be
    /// constant) or [`DD_NON_CONSTANT`]. No new nodes are created.
    #[doc(alias = "Cudd_bddIteConstant")]
    pub fn bdd_ite_constant(&mut self, f: DdNode, g: DdNode, h: DdNode) -> DdNode {
        let one = self.dd_one();
        let zero = one.not();
        let (mut f, mut g, mut h) = (f, g, h);

        /* Trivial cases. */
        if f == one {
            /* ITE(1,G,H) => G */
            return g;
        }

        if f == zero {
            /* ITE(0,G,H) => H */
            return h;
        }

        /* f now not a constant. */
        bdd_var_to_const(f, &mut g, &mut h, one); /* possibly convert g or h */
        /* to constants */

        if g == h {
            /* ITE(F,G,G) => G */
            return g;
        }

        if self.is_constant_int(g) && self.is_constant_int(h) {
            return DD_NON_CONSTANT; /* ITE(F,1,0) or ITE(F,0,1) */
        }
        /* => DD_NON_CONSTANT */

        if g == h.not() {
            return DD_NON_CONSTANT; /* ITE(F,G,G') => DD_NON_CONSTANT */
        }
        /* if F != G and F != G' */

        let (comple, topf, topg, toph) = self.bdd_var_to_canonical(&mut f, &mut g, &mut h);

        /* Cache lookup. */
        if let Some(r) = self.cudd_constant_lookup(DD_BDD_ITE_CONSTANT_TAG, f, g, h) {
            return r.not_cond(comple && r != DD_NON_CONSTANT);
        }

        let mut v = std::cmp::min(topg, toph);

        /* ITE(F,G,H) = (v,G,H) (non constant) if F = (v,1,0), v < top(G,H). */
        if topf < v && self.cudd_t(f) == one && self.cudd_e(f) == zero {
            return DD_NON_CONSTANT;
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

        let (mut hv, mut hnv);
        if toph == v {
            let hr = h.regular();
            hv = self.cudd_t(hr);
            hnv = self.cudd_e(hr);
            if h.is_complement() {
                hv = hv.not();
                hnv = hnv.not();
            }
        } else {
            hv = h;
            hnv = h;
        }

        /* Recursion. */
        let t = self.bdd_ite_constant(fv, gv, hv);
        if t == DD_NON_CONSTANT || !self.is_constant_int(t) {
            self.cudd_cache_insert(DD_BDD_ITE_CONSTANT_TAG, f, g, h, DD_NON_CONSTANT);
            return DD_NON_CONSTANT;
        }
        let e = self.bdd_ite_constant(fnv, gnv, hnv);
        if e == DD_NON_CONSTANT || !self.is_constant_int(e) || t != e {
            self.cudd_cache_insert(DD_BDD_ITE_CONSTANT_TAG, f, g, h, DD_NON_CONSTANT);
            return DD_NON_CONSTANT;
        }
        self.cudd_cache_insert(DD_BDD_ITE_CONSTANT_TAG, f, g, h, t);
        t.not_cond(comple)
    }

    /// Port of `Cudd_bddIntersect`: returns a function included in the
    /// intersection of f and g.
    ///
    /// The function computed (if not zero) is a witness that the intersection
    /// is not empty. `Cudd_bddIntersect` tries to build as few new nodes as
    /// possible.
    #[doc(alias = "Cudd_bddIntersect")]
    pub fn bdd_intersect(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_intersect_recur(f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddAnd`: computes the conjunction of two BDDs f and g.
    ///
    /// Returns `None` (C's `NULL`) on failure; [`DdManager::read_error_code`]
    /// gives the reason (out of memory, node or memory limit, time limit,
    /// termination callback). The result is not referenced: call
    /// [`DdManager::ref_`] on it before the next operation that can create
    /// nodes.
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
    /// assert_eq!(dd.count_minterm(f, 2), 1.0);
    /// // De Morgan: x & y == !(!x | !y). Negation is free (complement edges).
    /// let g = dd.bdd_or(x.not(), y.not()).unwrap();
    /// assert_eq!(f, g.not());
    /// dd.recursive_deref(f);
    /// # assert_eq!(dd.check_zero_ref(), 0);
    /// ```
    #[doc(alias = "Cudd_bddAnd")]
    pub fn bdd_and(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_and_recur(f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddAndLimit`: computes the conjunction of two BDDs f and
    /// g unless too many (more than `limit`) new nodes are required.
    ///
    /// Returns `None` with error code `CUDD_TOO_MANY_NODES` when the limit is
    /// exceeded; as in C, the limit is checked only when a node is taken from
    /// an empty free list, so it is approximate. The result is not
    /// referenced.
    #[doc(alias = "Cudd_bddAndLimit")]
    pub fn bdd_and_limit(&mut self, f: DdNode, g: DdNode, limit: u32) -> Option<DdNode> {
        let save_limit = self.max_live;
        self.max_live = (self.keys.wrapping_sub(self.dead))
            .wrapping_add(self.keys_z.wrapping_sub(self.dead_z))
            .wrapping_add(limit);
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_and_recur(f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.max_live = save_limit;
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddOr`: computes the disjunction of two BDDs f and g.
    ///
    /// Returns `None` (C's `NULL`) on failure; [`DdManager::read_error_code`]
    /// gives the reason (out of memory, node or memory limit, time limit,
    /// termination callback). The result is not referenced: call
    /// [`DdManager::ref_`] on it before the next operation that can create
    /// nodes.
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
    /// assert_eq!(dd.count_minterm(f, 2), 3.0);
    /// assert_eq!(dd.bdd_or(x, x.not()), Some(dd.read_one()));
    /// dd.recursive_deref(f);
    /// # assert_eq!(dd.check_zero_ref(), 0);
    /// ```
    #[doc(alias = "Cudd_bddOr")]
    pub fn bdd_or(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_and_recur(f.not(), g.not());
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res.map(|r| r.not())
    }

    /// Port of `Cudd_bddOrLimit`: computes the disjunction of two BDDs f and g
    /// unless too many (more than `limit`) new nodes are required.
    #[doc(alias = "Cudd_bddOrLimit")]
    pub fn bdd_or_limit(&mut self, f: DdNode, g: DdNode, limit: u32) -> Option<DdNode> {
        let save_limit = self.max_live;
        self.max_live = (self.keys.wrapping_sub(self.dead))
            .wrapping_add(self.keys_z.wrapping_sub(self.dead_z))
            .wrapping_add(limit);
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_and_recur(f.not(), g.not());
            if self.reordered != 1 {
                break;
            }
        }
        self.max_live = save_limit;
        self.timeout_handler_check();
        res.map(|r| r.not())
    }

    /// Port of `Cudd_bddNand`: computes the NAND of two BDDs f and g,
    /// `¬(f ∧ g)`.
    ///
    /// Returns `None` (C's `NULL`) on failure; [`DdManager::read_error_code`]
    /// gives the reason (out of memory, node or memory limit, time limit,
    /// termination callback). The result is not referenced: call
    /// [`DdManager::ref_`] on it before the next operation that can create
    /// nodes.
    #[doc(alias = "Cudd_bddNand")]
    pub fn bdd_nand(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_and_recur(f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res.map(|r| r.not())
    }

    /// Port of `Cudd_bddNor`: computes the NOR of two BDDs f and g,
    /// `¬(f ∨ g)`.
    ///
    /// Returns `None` (C's `NULL`) on failure; [`DdManager::read_error_code`]
    /// gives the reason (out of memory, node or memory limit, time limit,
    /// termination callback). The result is not referenced: call
    /// [`DdManager::ref_`] on it before the next operation that can create
    /// nodes.
    #[doc(alias = "Cudd_bddNor")]
    pub fn bdd_nor(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_and_recur(f.not(), g.not());
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddXor`: computes the exclusive OR of two BDDs f and g.
    ///
    /// Returns `None` (C's `NULL`) on failure; [`DdManager::read_error_code`]
    /// gives the reason (out of memory, node or memory limit, time limit,
    /// termination callback). The result is not referenced: call
    /// [`DdManager::ref_`] on it before the next operation that can create
    /// nodes.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    /// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    /// let x = dd.bdd_ith_var(0).unwrap(); // projection functions need no ref_
    /// let y = dd.bdd_ith_var(1).unwrap();
    /// let f = dd.bdd_xor(x, y).unwrap();
    /// dd.ref_(f);
    /// assert_eq!(dd.count_minterm(f, 2), 2.0);
    /// assert_eq!(dd.bdd_xnor(x, y), Some(f.not()));
    /// assert_eq!(dd.bdd_xor(x, x), Some(dd.read_logic_zero()));
    /// dd.recursive_deref(f);
    /// # assert_eq!(dd.check_zero_ref(), 0);
    /// ```
    #[doc(alias = "Cudd_bddXor")]
    pub fn bdd_xor(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_xor_recur(f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddXnor`: computes the exclusive NOR of two BDDs f and g,
    /// `f ↔ g`.
    ///
    /// Returns `None` (C's `NULL`) on failure; [`DdManager::read_error_code`]
    /// gives the reason (out of memory, node or memory limit, time limit,
    /// termination callback). The result is not referenced: call
    /// [`DdManager::ref_`] on it before the next operation that can create
    /// nodes.
    #[doc(alias = "Cudd_bddXnor")]
    pub fn bdd_xnor(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_xor_recur(f, g.not());
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddXnorLimit`: computes the exclusive NOR of two BDDs f
    /// and g unless too many (more than `limit`) new nodes are required.
    #[doc(alias = "Cudd_bddXnorLimit")]
    pub fn bdd_xnor_limit(&mut self, f: DdNode, g: DdNode, limit: u32) -> Option<DdNode> {
        let save_limit = self.max_live;
        self.max_live = (self.keys.wrapping_sub(self.dead))
            .wrapping_add(self.keys_z.wrapping_sub(self.dead_z))
            .wrapping_add(limit);
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_xor_recur(f, g.not());
            if self.reordered != 1 {
                break;
            }
        }
        self.max_live = save_limit;
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddLeq`: checks whether f is less than or equal to g.
    ///
    /// Returns 1 if f is less than or equal to g (f implies g, i.e.
    /// `f ∧ ¬g = 0`); 0 otherwise. No new nodes are created, so the call
    /// cannot fail and does not invalidate unreferenced nodes.
    #[doc(alias = "Cudd_bddLeq")]
    pub fn bdd_leq(&mut self, f: DdNode, g: DdNode) -> i32 {
        let (mut f, mut g) = (f, g);

        /* Terminal cases and normalization. */
        if f == g {
            return 1;
        }

        if g.is_complement() {
            /* Special case: if f is regular and g is complemented,
            ** f(1,...,1) = 1 > 0 = g(1,...,1).
            */
            if !f.is_complement() {
                return 0;
            }
            /* Both are complemented: Swap and complement because
            ** f <= g <=> g' <= f' and we want the second argument to be regular.
            */
            let tmp = g;
            g = f.not();
            f = tmp.not();
        } else if f.is_complement() && g < f {
            let tmp = g;
            g = f.not();
            f = tmp.not();
        }

        /* Now g is regular. */
        let one = self.dd_one();
        if g == one {
            return 1; /* no need to test against zero */
        }
        if f == one {
            return 0; /* since at this point g != one */
        }
        if f.not() == g {
            return 0; /* because neither is constant */
        }
        let zero = one.not();
        if f == zero {
            return 1;
        }

        /* Here neither f nor g is constant. */

        /* Check cache. */
        let ff = f.regular();
        if self.node(ff).ref_ != 1 || self.node(g).ref_ != 1 {
            if let Some(tmp) = self.cudd_cache_lookup2(CacheOp::BddLeq, f, g) {
                return (tmp == one) as i32;
            }
        }

        /* Compute cofactors. */
        let topf = self.perm[self.index_of(ff) as usize];
        let topg = self.perm[self.index_of(g) as usize];
        let (mut fv, mut fvn);
        if topf <= topg {
            fv = self.cudd_t(ff);
            fvn = self.cudd_e(ff);
            if f != ff {
                fv = fv.not();
                fvn = fvn.not();
            }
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

        /* Recursive calls. Since we want to maximize the probability of
        ** the special case f(1,...,1) > g(1,...,1), we consider the negative
        ** cofactors first. Indeed, the complementation parity of the positive
        ** cofactors is the same as the one of the parent functions.
        */
        let res = (self.bdd_leq(fvn, gvn) != 0 && self.bdd_leq(fv, gv) != 0) as i32;

        /* Store result in cache and return. */
        if self.node(ff).ref_ != 1 || self.node(g).ref_ != 1 {
            self.cudd_cache_insert2(CacheOp::BddLeq, f, g, if res != 0 { one } else { zero });
        }
        res
    }

    /*-----------------------------------------------------------------------*/
    /* Internal functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddBddIteRecur`: implements the recursive step of
    /// `Cudd_bddIte`.
    ///
    /// Returns the result if successful; `None` if the intermediate result
    /// blows up or if reordering occurs.
    #[doc(alias = "cuddBddIteRecur")]
    pub(crate) fn cudd_bdd_ite_recur(&mut self, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
        let (mut f, mut g, mut h) = (f, g, h);

        /* Terminal cases. */

        /* One variable cases. */
        let one = self.dd_one();
        if f == one {
            /* ITE(1,G,H) = G */
            return Some(g);
        }

        let zero = one.not();
        if f == zero {
            /* ITE(0,G,H) = H */
            return Some(h);
        }

        /* From now on, f is known not to be a constant. */
        if g == one || f == g {
            /* ITE(F,F,H) = ITE(F,1,H) = F + H */
            if h == zero {
                /* ITE(F,1,0) = F */
                return Some(f);
            } else {
                let res = self.cudd_bdd_and_recur(f.not(), h.not());
                return res.map(|r| r.not());
            }
        } else if g == zero || f == g.not() {
            /* ITE(F,!F,H) = ITE(F,0,H) = !F * H */
            if h == one {
                /* ITE(F,0,1) = !F */
                return Some(f.not());
            } else {
                return self.cudd_bdd_and_recur(f.not(), h);
            }
        }
        if h == zero || f == h {
            /* ITE(F,G,F) = ITE(F,G,0) = F * G */
            return self.cudd_bdd_and_recur(f, g);
        } else if h == one || f == h.not() {
            /* ITE(F,G,!F) = ITE(F,G,1) = !F + G */
            let res = self.cudd_bdd_and_recur(f, g.not());
            return res.map(|r| r.not());
        }

        /* Check remaining one variable case. */
        if g == h {
            /* ITE(F,G,G) = G */
            return Some(g);
        } else if g == h.not() {
            /* ITE(F,G,!G) = F <-> G */
            return self.cudd_bdd_xor_recur(f, h);
        }

        /* From here, there are no constants. */
        let (comple, topf, topg, toph) = self.bdd_var_to_canonical_simple(&mut f, &mut g, &mut h);

        /* f & g are now regular pointers */

        let mut v = std::cmp::min(topg, toph);

        /* A shortcut: ITE(F,G,H) = (v,G,H) if F = (v,1,0), v < top(G,H). */
        if topf < v && self.cudd_t(f) == one && self.cudd_e(f) == zero {
            let r = self.cudd_unique_inter(self.index_of(f) as i32, g, h);
            return r.map(|r| r.not_cond(comple));
        }

        /* Check cache. */
        if let Some(r) = self.cudd_cache_lookup(DD_BDD_ITE_TAG, f, g, h) {
            return Some(r.not_cond(comple));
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
        let (mut hv, mut hnv);
        if toph == v {
            let hr = h.regular();
            index = self.index_of(hr);
            hv = self.cudd_t(hr);
            hnv = self.cudd_e(hr);
            if h.is_complement() {
                hv = hv.not();
                hnv = hnv.not();
            }
        } else {
            hv = h;
            hnv = h;
        }

        /* Recursive step. */
        let t = self.cudd_bdd_ite_recur(fv, gv, hv)?;
        self.cudd_ref(t);

        let e = match self.cudd_bdd_ite_recur(fnv, gnv, hnv) {
            Some(e) => e,
            None => {
                self.iter_deref_bdd(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let r = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
        let r = match r {
            Some(r) => r,
            None => {
                self.iter_deref_bdd(t);
                self.iter_deref_bdd(e);
                return None;
            }
        };
        self.cudd_deref(t);
        self.cudd_deref(e);

        self.cudd_cache_insert(DD_BDD_ITE_TAG, f, g, h, r);
        Some(r.not_cond(comple))
    }

    /// Port of `cuddBddIntersectRecur`: implements the recursive step of
    /// `Cudd_bddIntersect`.
    #[doc(alias = "cuddBddIntersectRecur")]
    pub(crate) fn cudd_bdd_intersect_recur(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let (mut f, mut g) = (f, g);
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

        /* At this point f and g are not constant. */
        if f > g {
            std::mem::swap(&mut f, &mut g);
        }
        if let Some(res) = self.cudd_cache_lookup2(CacheOp::BddIntersect, f, g) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Find splitting variable. Here we can skip the use of cuddI,
        ** because the operands are known to be non-constant.
        */
        let ff = f.regular();
        let topf = self.perm[self.index_of(ff) as usize];
        let gg = g.regular();
        let topg = self.perm[self.index_of(gg) as usize];

        /* Compute cofactors. */
        let index;
        let (mut fv, mut fnv);
        if topf <= topg {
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
        if topg <= topf {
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

        /* Compute partial results. */
        let t = self.cudd_bdd_intersect_recur(fv, gv)?;
        self.cudd_ref(t);
        let e;
        if t != zero {
            e = zero;
        } else {
            e = match self.cudd_bdd_intersect_recur(fnv, gnv) {
                Some(e) => e,
                None => {
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
        }
        self.cudd_ref(e);

        let res;
        if t == e {
            /* both equal zero */
            res = t;
        } else if t.is_complement() {
            res = match self.cudd_unique_inter(index as i32, t.not(), e.not()) {
                Some(r) => r.not(),
                None => {
                    self.iter_deref_bdd(t);
                    self.iter_deref_bdd(e);
                    return None;
                }
            };
        } else {
            res = match self.cudd_unique_inter(index as i32, t, e) {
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

        self.cudd_cache_insert2(CacheOp::BddIntersect, f, g, res);

        Some(res)
    }

    /// Port of `cuddBddAndRecur`: implements the recursive step of
    /// `Cudd_bddAnd`.
    ///
    /// Takes the conjunction of two BDDs. Returns the result if successful;
    /// `None` if the intermediate result blows up or if reordering occurs.
    #[doc(alias = "cuddBddAndRecur")]
    pub(crate) fn cudd_bdd_and_recur(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let (mut f, mut g) = (f, g);
        let one = self.dd_one();

        /* Terminal cases. */
        let mut ff = f.regular();
        let mut gg = g.regular();
        if ff == gg {
            if f == g {
                return Some(f);
            } else {
                return Some(one.not());
            }
        }
        if ff == one {
            if f == one {
                return Some(g);
            } else {
                return Some(f);
            }
        }
        if gg == one {
            if g == one {
                return Some(f);
            } else {
                return Some(g);
            }
        }

        /* At this point f and g are not constant. */
        if f > g {
            /* Try to increase cache efficiency. */
            std::mem::swap(&mut f, &mut g);
            ff = f.regular();
            gg = g.regular();
        }

        /* Check cache. */
        if self.node(ff).ref_ != 1 || self.node(gg).ref_ != 1 {
            if let Some(r) = self.cudd_cache_lookup2(CacheOp::BddAnd, f, g) {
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

        /* Compute cofactors. */
        let index;
        let (mut fv, mut fnv);
        if topf <= topg {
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
        if topg <= topf {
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

        let t = self.cudd_bdd_and_recur(fv, gv)?;
        self.cudd_ref(t);

        let e = match self.cudd_bdd_and_recur(fnv, gnv) {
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
            self.cudd_cache_insert2(CacheOp::BddAnd, f, g, r);
        }
        Some(r)
    }

    /// Port of `cuddBddXorRecur`: implements the recursive step of
    /// `Cudd_bddXor`.
    #[doc(alias = "cuddBddXorRecur")]
    pub(crate) fn cudd_bdd_xor_recur(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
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
        if f > g {
            /* Try to increase cache efficiency and simplify tests. */
            std::mem::swap(&mut f, &mut g);
        }
        if g == zero {
            return Some(f);
        }
        if g == one {
            return Some(f.not());
        }
        if f.is_complement() {
            f = f.not();
            g = g.not();
        }
        /* Now the first argument is regular. */
        if f == one {
            return Some(g.not());
        }

        /* At this point f and g are not constant. */

        /* Check cache. */
        if let Some(r) = self.cudd_cache_lookup2(CacheOp::BddXor, f, g) {
            return Some(r);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Here we can skip the use of cuddI, because the operands are known
        ** to be non-constant.
        */
        let topf = self.perm[self.index_of(f) as usize];
        let gg = g.regular();
        let topg = self.perm[self.index_of(gg) as usize];

        /* Compute cofactors. */
        let index;
        let (fv, fnv);
        if topf <= topg {
            index = self.index_of(f);
            fv = self.cudd_t(f);
            fnv = self.cudd_e(f);
        } else {
            index = self.index_of(gg);
            fv = f;
            fnv = f;
        }

        let (mut gv, mut gnv);
        if topg <= topf {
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

        let t = self.cudd_bdd_xor_recur(fv, gv)?;
        self.cudd_ref(t);

        let e = match self.cudd_bdd_xor_recur(fnv, gnv) {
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
        self.cudd_cache_insert2(CacheOp::BddXor, f, g, r);
        Some(r)
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `bddVarToCanonical`: picks unique member from equiv
    /// expressions.
    ///
    /// Reduces 2 variable expressions to canonical form. Returns
    /// `(comple, topf, topg, toph)`.
    #[doc(alias = "bddVarToCanonical")]
    fn bdd_var_to_canonical(
        &self,
        fp: &mut DdNode,
        gp: &mut DdNode,
        hp: &mut DdNode,
    ) -> (bool, i32, i32, i32) {
        let one = self.one;
        let mut f = *fp;
        let mut g = *gp;
        let mut h = *hp;
        let ff = f.regular();
        let gg = g.regular();
        let hh = h.regular();
        let topf = self.cudd_i(self.index_of(ff));
        let topg = self.cudd_i(self.index_of(gg));
        let toph = self.cudd_i(self.index_of(hh));

        let mut change = false;

        if gg == one {
            /* ITE(F,c,H) */
            if (topf > toph) || (topf == toph && f > h) {
                let r = h;
                h = f;
                f = r; /* ITE(F,1,H) = ITE(H,1,F) */
                if g != one {
                    /* g == zero */
                    f = f.not(); /* ITE(F,0,H) = ITE(!H,0,!F) */
                    h = h.not();
                }
                change = true;
            }
        } else if hh == one {
            /* ITE(F,G,c) */
            if (topf > topg) || (topf == topg && f > g) {
                let r = g;
                g = f;
                f = r; /* ITE(F,G,0) = ITE(G,F,0) */
                if h == one {
                    f = f.not(); /* ITE(F,G,1) = ITE(!G,!F,1) */
                    g = g.not();
                }
                change = true;
            }
        } else if g == h.not() {
            /* ITE(F,G,!G) = ITE(G,F,!F) */
            if (topf > topg) || (topf == topg && f > g) {
                let r = f;
                f = g;
                g = r;
                h = r.not();
                change = true;
            }
        }
        /* adjust pointers so that the first 2 arguments to ITE are regular */
        if f.is_complement() {
            /* ITE(!F,G,H) = ITE(F,H,G) */
            f = f.not();
            std::mem::swap(&mut g, &mut h);
            change = true;
        }
        let mut comple = false;
        if g.is_complement() {
            /* ITE(F,!G,H) = !ITE(F,G,!H) */
            g = g.not();
            h = h.not();
            change = true;
            comple = true;
        }
        if change {
            *fp = f;
            *gp = g;
            *hp = h;
        }
        let topf = self.cudd_i(self.index_of(f));
        let topg = self.cudd_i(self.index_of(g));
        let toph = self.cudd_i(self.index_of(h.regular()));

        (comple, topf, topg, toph)
    }

    /// Port of `bddVarToCanonicalSimple`: picks unique member from equiv
    /// expressions. Assumes that no two arguments are the same or
    /// complementary, and no argument is constant. Returns
    /// `(comple, topf, topg, toph)`.
    #[doc(alias = "bddVarToCanonicalSimple")]
    #[inline(always)]
    fn bdd_var_to_canonical_simple(
        &self,
        fp: &mut DdNode,
        gp: &mut DdNode,
        hp: &mut DdNode,
    ) -> (bool, i32, i32, i32) {
        let mut f = *fp;
        let mut g = *gp;
        let mut h = *hp;

        let mut change = false;

        /* adjust pointers so that the first 2 arguments to ITE are regular */
        if f.is_complement() {
            /* ITE(!F,G,H) = ITE(F,H,G) */
            f = f.not();
            std::mem::swap(&mut g, &mut h);
            change = true;
        }
        let mut comple = false;
        if g.is_complement() {
            /* ITE(F,!G,H) = !ITE(F,G,!H) */
            g = g.not();
            h = h.not();
            change = true;
            comple = true;
        }
        if change {
            *fp = f;
            *gp = g;
            *hp = h;
        }

        /* Here we can skip the use of cuddI, because the operands are known
        ** to be non-constant.
        */
        let topf = self.perm[self.index_of(f) as usize];
        let topg = self.perm[self.index_of(g) as usize];
        let toph = self.perm[self.index_of(h.regular()) as usize];

        (comple, topf, topg, toph)
    }
}

/// Port of `bddVarToConst`: replaces variables with constants if possible.
#[doc(alias = "bddVarToConst")]
fn bdd_var_to_const(f: DdNode, gp: &mut DdNode, hp: &mut DdNode, one: DdNode) {
    let g = *gp;
    let h = *hp;

    if f == g {
        /* ITE(F,F,H) = ITE(F,1,H) = F + H */
        *gp = one;
    } else if f == g.not() {
        /* ITE(F,!F,H) = ITE(F,0,H) = !F * H */
        *gp = one.not();
    }
    if f == h {
        /* ITE(F,G,F) = ITE(F,G,0) = F * G */
        *hp = one.not();
    } else if f == h.not() {
        /* ITE(F,G,!F) = ITE(F,G,1) = !F + G */
        *hp = one;
    }
}
