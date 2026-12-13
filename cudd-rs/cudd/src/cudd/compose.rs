//! Functional composition and variable permutation of DDs (port of
//! `cuddCompose.c`).
//!
//! The ADD functions of this file (`Cudd_addCompose`, `Cudd_addPermute`,
//! `Cudd_addSwapVariables`, `Cudd_addVectorCompose`,
//! `Cudd_addGeneralVectorCompose`, `Cudd_addNonSimCompose` and their
//! recursive steps) need `cuddAddIteRecur`, `cuddAddApplyRecur` and
//! `cuddAddExistAbstractRecur` from G3 and are not ported yet.

use super::cache::CacheOp;
use super::cudd_int::*;
use super::lcache::DdHashTable;

impl DdManager {
    /// Port of `Cudd_bddCompose`: substitutes `g` for x_v in the BDD for
    /// `f`. `v` is the index of the variable to be substituted.
    ///
    /// Returns the composed BDD if successful; `None` otherwise.
    #[doc(alias = "Cudd_bddCompose")]
    pub fn bdd_compose(&mut self, f: DdNode, g: DdNode, v: i32) -> Option<DdNode> {
        /* Sanity check. */
        if v < 0 || v >= self.size {
            return None;
        }

        let proj = self.vars[v as usize];
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_compose_recur(f, g, proj);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddPermute`: permutes the variables of a BDD.
    ///
    /// The i-th entry of `permut` holds the index of the variable that is to
    /// substitute the i-th variable. There must be an entry for each
    /// variable in the manager.
    #[doc(alias = "Cudd_bddPermute")]
    pub fn bdd_permute(&mut self, node: DdNode, permut: &[i32]) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            let mut table = DdHashTable::cudd_hash_table_init(self, 1, 2)?;
            res = self.cudd_bdd_permute_recur(&mut table, node, permut);
            if let Some(r) = res {
                self.cudd_ref(r);
            }
            /* Dispose of local cache. */
            table.cudd_hash_table_quit(self);
            if self.reordered != 1 {
                break;
            }
        }
        if let Some(r) = res {
            self.cudd_deref(r);
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddVarMap`: remaps the variables of a BDD using the
    /// default variable map registered with [`DdManager::set_var_map`].
    #[doc(alias = "Cudd_bddVarMap")]
    pub fn bdd_var_map(&mut self, f: DdNode) -> Option<DdNode> {
        self.map.as_ref()?;
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_var_map_recur(f);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_SetVarMap`: registers with the manager a variable
    /// mapping described by two sets of variables `x` and `y` (of the same
    /// length). Changing an existing map clears the cache.
    ///
    /// Returns 1 if the mapping is successfully registered; 0 otherwise.
    #[doc(alias = "Cudd_SetVarMap")]
    pub fn set_var_map(&mut self, x: &[DdNode], y: &[DdNode], n: i32) -> i32 {
        if self.map.is_some() {
            self.cudd_cache_flush();
        } else {
            self.map = Some(vec![0; self.max_size as usize]);
            self.memused += SIZEOF_INT * self.max_size as usize;
        }
        let size = self.size as usize;
        let idx: Vec<(u32, u32)> =
            (0..n as usize).map(|i| (self.index_of(x[i]), self.index_of(y[i]))).collect();
        let map = self.map.as_mut().unwrap();
        /* Initialize the map to the identity. */
        for (i, m) in map.iter_mut().enumerate().take(size) {
            *m = i as i32;
        }
        /* Create the map. */
        for (xi, yi) in idx {
            map[xi as usize] = yi as i32;
            map[yi as usize] = xi as i32;
        }
        1
    }

    /// Port of `Cudd_bddSwapVariables`: swaps two sets of variables of the
    /// same size (`x` and `y`) in the BDD `f`. The two sets are assumed to be
    /// disjoint.
    #[doc(alias = "Cudd_bddSwapVariables")]
    pub fn bdd_swap_variables(&mut self, f: DdNode, x: &[DdNode], y: &[DdNode], n: i32) -> Option<DdNode> {
        let mut permut: Vec<i32> = (0..self.size).collect();
        for i in 0..n as usize {
            let j = self.index_of(x[i]) as usize;
            let k = self.index_of(y[i]) as usize;
            permut[j] = k as i32;
            permut[k] = j as i32;
        }

        self.bdd_permute(f, &permut)
    }

    /// Port of `Cudd_bddAdjPermuteX`: rearranges a set of variables in the
    /// BDD `b` (swaps `x[i]` and `x[i+1]` for i = 0, 3, 6, ...).
    #[doc(alias = "Cudd_bddAdjPermuteX")]
    pub fn bdd_adj_permute_x(&mut self, b: DdNode, x: &[DdNode], n: i32) -> Option<DdNode> {
        let mut permut: Vec<i32> = (0..self.size).collect();
        let mut i = 0;
        while i < n - 2 {
            let j = self.index_of(x[i as usize]) as usize;
            let k = self.index_of(x[i as usize + 1]) as usize;
            permut[j] = k as i32;
            permut[k] = j as i32;
            i += 3;
        }

        self.bdd_permute(b, &permut)
    }

    /// Port of `Cudd_bddVectorCompose`: composes a BDD with a vector of
    /// BDDs (simultaneous composition). There must be an entry in `vector`
    /// for each variable in the manager; variables that are not substituted
    /// get their projection function.
    #[doc(alias = "Cudd_bddVectorCompose")]
    pub fn bdd_vector_compose(&mut self, f: DdNode, vector: &[DdNode]) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            /* Initialize local cache. */
            let mut table = DdHashTable::cudd_hash_table_init(self, 1, 2)?;

            /* Find deepest real substitution. */
            let mut deepest = self.size - 1;
            while deepest >= 0 {
                let i = self.invperm[deepest as usize] as usize;
                if vector[i] != self.vars[i] {
                    break;
                }
                deepest -= 1;
            }

            /* Recursively solve the problem. */
            res = self.cudd_bdd_vector_compose_recur(&mut table, f, vector, deepest);
            if let Some(r) = res {
                self.cudd_ref(r);
            }

            /* Dispose of local cache. */
            table.cudd_hash_table_quit(self);
            if self.reordered != 1 {
                break;
            }
        }

        if let Some(r) = res {
            self.cudd_deref(r);
        }
        self.timeout_handler_check();
        res
    }

    /*-----------------------------------------------------------------------*/
    /* Internal functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddBddComposeRecur`: performs the recursive step of
    /// `Cudd_bddCompose`. Exploits the fact that the composition of f' with
    /// g produces the complement of the composition of f with g.
    #[doc(alias = "cuddBddComposeRecur")]
    pub(crate) fn cudd_bdd_compose_recur(&mut self, f: DdNode, g: DdNode, proj: DdNode) -> Option<DdNode> {
        let v = self.perm[self.index_of(proj) as usize];
        let ff = f.regular();
        let topf = self.cudd_i(self.index_of(ff));

        /* Terminal case. Subsumes the test for constant f. */
        if topf > v {
            return Some(f);
        }

        /* We solve the problem for a regular pointer, and then complement
        ** the result if the pointer was originally complemented.
        */
        let comple = f.is_complement();

        /* Check cache. */
        if let Some(r) = self.cudd_cache_lookup(DD_BDD_COMPOSE_RECUR_TAG, ff, g, proj) {
            return Some(r.not_cond(comple));
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let r;
        if topf == v {
            /* Compose. */
            let f1 = self.cudd_t(ff);
            let f0 = self.cudd_e(ff);
            r = self.cudd_bdd_ite_recur(g, f1, f0)?;
        } else {
            /* Compute cofactors of f and g. Remember the index of the top
            ** variable.
            */
            let gg = g.regular();
            let topg = self.cudd_i(self.index_of(gg));
            let topindex;
            let (f1, f0);
            if topf > topg {
                topindex = self.index_of(gg);
                f1 = ff;
                f0 = ff;
            } else {
                topindex = self.index_of(ff);
                f1 = self.cudd_t(ff);
                f0 = self.cudd_e(ff);
            }
            let (g1, g0);
            if topg > topf {
                g1 = g;
                g0 = g;
            } else {
                let (mut a, mut b) = (self.cudd_t(gg), self.cudd_e(gg));
                if g != gg {
                    a = a.not();
                    b = b.not();
                }
                g1 = a;
                g0 = b;
            }
            /* Recursive step. */
            let t = self.cudd_bdd_compose_recur(f1, g1, proj)?;
            self.cudd_ref(t);
            let e = match self.cudd_bdd_compose_recur(f0, g0, proj) {
                Some(e) => e,
                None => {
                    self.iter_deref_bdd(t);
                    return None;
                }
            };
            self.cudd_ref(e);

            let var = self.vars[topindex as usize];
            r = match self.cudd_bdd_ite_recur(var, t, e) {
                Some(r) => r,
                None => {
                    self.iter_deref_bdd(t);
                    self.iter_deref_bdd(e);
                    return None;
                }
            };
            self.cudd_ref(r);
            self.iter_deref_bdd(t); /* t & e not necessarily part of r */
            self.iter_deref_bdd(e);
            self.cudd_deref(r);
        }

        self.cudd_cache_insert(DD_BDD_COMPOSE_RECUR_TAG, ff, g, proj, r);

        Some(r.not_cond(comple))
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddBddPermuteRecur`: implements the recursive step of
    /// `Cudd_bddPermute`.
    ///
    /// Recursively puts the BDD in the order given in the array `permut`.
    /// The node being visited is not put in its proper place by this
    /// instance, but rather is switched when its proper position is reached
    /// in the recursion tree.
    #[doc(alias = "cuddBddPermuteRecur")]
    fn cudd_bdd_permute_recur(&mut self, table: &mut DdHashTable, node: DdNode, permut: &[i32]) -> Option<DdNode> {
        let n = node.regular();

        /* Check for terminal case of constant node. */
        if self.is_constant_int(n) {
            return Some(node);
        }

        /* If problem already solved, look up answer and return. */
        if self.node(n).ref_ != 1 {
            if let Some(res) = table.cudd_hash_table_lookup1(self, n) {
                return Some(res.not_cond(n != node));
            }
        }

        /* Split and recur on children of this node. */
        let t = self.cudd_bdd_permute_recur(table, self.cudd_t(n), permut)?;
        self.cudd_ref(t);
        let e = match self.cudd_bdd_permute_recur(table, self.cudd_e(n), permut) {
            Some(e) => e,
            None => {
                self.iter_deref_bdd(t);
                return None;
            }
        };
        self.cudd_ref(e);

        /* Move variable that should be in this position to this position
        ** by retrieving the single var BDD for that variable, and calling
        ** cuddBddIteRecur with the T and E we just created.
        */
        let index = permut[self.index_of(n) as usize];
        let var = self.vars[index as usize];
        let res = match self.cudd_bdd_ite_recur(var, t, e) {
            Some(r) => r,
            None => {
                self.iter_deref_bdd(t);
                self.iter_deref_bdd(e);
                return None;
            }
        };
        self.cudd_ref(res);
        self.iter_deref_bdd(t);
        self.iter_deref_bdd(e);

        /* Do not keep the result if the reference count is only 1, since
        ** it will not be visited again.
        */
        if self.node(n).ref_ != 1 {
            let fanout = (self.node(n).ref_ as isize) - 1; /* cuddSatDec */
            if table.cudd_hash_table_insert1(self, n, res, fanout) == 0 {
                self.iter_deref_bdd(res);
                return None;
            }
        }
        self.cudd_deref(res);
        Some(res.not_cond(n != node))
    }

    /// Port of `cuddBddVarMapRecur`: implements the recursive step of
    /// `Cudd_bddVarMap`.
    #[doc(alias = "cuddBddVarMapRecur")]
    fn cudd_bdd_var_map_recur(&mut self, f: DdNode) -> Option<DdNode> {
        let ff = f.regular();

        /* Check for terminal case of constant node. */
        if self.is_constant_int(ff) {
            return Some(f);
        }

        /* If problem already solved, look up answer and return. */
        if self.node(ff).ref_ != 1 {
            if let Some(res) = self.cudd_cache_lookup1(CacheOp::BddVarMap, ff) {
                return Some(res.not_cond(ff != f));
            }
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Split and recur on children of this node. */
        let t = self.cudd_bdd_var_map_recur(self.cudd_t(ff))?;
        self.cudd_ref(t);
        let e = match self.cudd_bdd_var_map_recur(self.cudd_e(ff)) {
            Some(e) => e,
            None => {
                self.iter_deref_bdd(t);
                return None;
            }
        };
        self.cudd_ref(e);

        /* Move variable that should be in this position to this position
        ** by retrieving the single var BDD for that variable, and calling
        ** cuddBddIteRecur with the T and E we just created.
        */
        let index = self.map.as_ref().unwrap()[self.index_of(ff) as usize];
        let var = self.vars[index as usize];
        let res = match self.cudd_bdd_ite_recur(var, t, e) {
            Some(r) => r,
            None => {
                self.iter_deref_bdd(t);
                self.iter_deref_bdd(e);
                return None;
            }
        };
        self.cudd_ref(res);
        self.iter_deref_bdd(t);
        self.iter_deref_bdd(e);

        /* Do not keep the result if the reference count is only 1, since
        ** it will not be visited again.
        */
        if self.node(ff).ref_ != 1 {
            self.cudd_cache_insert1(CacheOp::BddVarMap, ff, res);
        }
        self.cudd_deref(res);
        Some(res.not_cond(ff != f))
    }

    /// Port of `cuddBddVectorComposeRecur`: performs the recursive step of
    /// `Cudd_bddVectorCompose`.
    #[doc(alias = "cuddBddVectorComposeRecur")]
    fn cudd_bdd_vector_compose_recur(
        &mut self,
        table: &mut DdHashTable,
        f: DdNode,
        vector: &[DdNode],
        deepest: i32,
    ) -> Option<DdNode> {
        let ff = f.regular();

        /* If we are past the deepest substitution, return f. */
        if self.cudd_i(self.index_of(ff)) > deepest {
            return Some(f);
        }

        /* If problem already solved, look up answer and return. */
        if let Some(res) = table.cudd_hash_table_lookup1(self, ff) {
            return Some(res.not_cond(ff != f));
        }

        /* Split and recur on children of this node. */
        let t = self.cudd_bdd_vector_compose_recur(table, self.cudd_t(ff), vector, deepest)?;
        self.cudd_ref(t);
        let e = match self.cudd_bdd_vector_compose_recur(table, self.cudd_e(ff), vector, deepest) {
            Some(e) => e,
            None => {
                self.iter_deref_bdd(t);
                return None;
            }
        };
        self.cudd_ref(e);

        /* Call cuddBddIteRecur with the BDD that replaces the current top
        ** variable and the T and E we just created.
        */
        let v = vector[self.index_of(ff) as usize];
        let res = match self.cudd_bdd_ite_recur(v, t, e) {
            Some(r) => r,
            None => {
                self.iter_deref_bdd(t);
                self.iter_deref_bdd(e);
                return None;
            }
        };
        self.cudd_ref(res);
        self.iter_deref_bdd(t);
        self.iter_deref_bdd(e);

        /* Do not keep the result if the reference count is only 1, since
        ** it will not be visited again.
        */
        if self.node(ff).ref_ != 1 {
            let fanout = (self.node(ff).ref_ as isize) - 1; /* cuddSatDec */
            if table.cudd_hash_table_insert1(self, ff, res, fanout) == 0 {
                self.iter_deref_bdd(res);
                return None;
            }
        }
        self.cudd_deref(res);
        Some(res.not_cond(ff != f))
    }

    /// Port of `ddIsIthAddVar`: returns true if `f` is the i-th ADD
    /// variable.
    #[doc(alias = "ddIsIthAddVar")]
    pub(crate) fn dd_is_ith_add_var(&self, f: DdNode, i: u32) -> bool {
        self.index_of(f) == i && self.cudd_t(f) == self.dd_one() && self.cudd_e(f) == self.dd_zero()
    }

    /// Port of `ddIsIthAddVarPair`: returns true if `f` and `g` are the i-th
    /// ADD variable and its complement.
    #[doc(alias = "ddIsIthAddVarPair")]
    pub(crate) fn dd_is_ith_add_var_pair(&self, f: DdNode, g: DdNode, i: u32) -> bool {
        self.index_of(f) == i
            && self.index_of(g) == i
            && self.cudd_t(f) == self.dd_one()
            && self.cudd_e(f) == self.dd_zero()
            && self.cudd_t(g) == self.dd_zero()
            && self.cudd_e(g) == self.dd_one()
    }
}
