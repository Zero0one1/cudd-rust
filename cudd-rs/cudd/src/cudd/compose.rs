//! Functional composition and variable permutation of DDs (port of
//! `cuddCompose.c`).

use super::add_apply::DdAop;
use super::cache::CacheOp;
use super::cudd_h::*;
use super::cudd_int::*;
use super::lcache::DdHashTable;

impl DdManager {
    /// Port of `Cudd_bddCompose`: substitutes `g` for x_v in the BDD for
    /// `f`. `v` is the index of the variable to be substituted.
    ///
    /// Returns the composed BDD if successful; `None` otherwise.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    /// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    /// let x = dd.bdd_ith_var(0).unwrap(); // projection functions need no ref_
    /// let y = dd.bdd_ith_var(1).unwrap();
    /// let z = dd.bdd_ith_var(2).unwrap();
    /// let f = dd.bdd_and(x, y).unwrap();
    /// dd.ref_(f);
    /// // Substitute z for variable 0 (x): x & y becomes z & y.
    /// let g = dd.bdd_compose(f, z, 0).unwrap();
    /// dd.ref_(g);
    /// assert_eq!(dd.bdd_and(z, y), Some(g));
    /// dd.recursive_deref(f);
    /// dd.recursive_deref(g);
    /// # assert_eq!(dd.check_zero_ref(), 0);
    /// ```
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

    /// Port of `Cudd_addCompose`: substitutes `g` for x_v in the ADD for
    /// `f`. `g` must be a 0-1 ADD.
    ///
    /// Returns the composed ADD if successful; `None` otherwise.
    #[doc(alias = "Cudd_addCompose")]
    pub fn add_compose(&mut self, f: DdNode, g: DdNode, v: i32) -> Option<DdNode> {
        /* Sanity check. */
        if v < 0 || v >= self.size {
            return None;
        }

        let proj = self.vars[v as usize];
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_add_compose_recur(f, g, proj);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_addPermute`: permutes the variables of an ADD.
    ///
    /// The i-th entry of `permut` holds the index of the variable that is to
    /// substitute the i-th variable.
    #[doc(alias = "Cudd_addPermute")]
    pub fn add_permute(&mut self, node: DdNode, permut: &[i32]) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            let mut table = DdHashTable::cudd_hash_table_init(self, 1, 2)?;
            /* Recursively solve the problem. */
            res = self.cudd_add_permute_recur(&mut table, node, permut);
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

    /// Port of `Cudd_addSwapVariables`: swaps two sets of variables of the
    /// same size (`x` and `y`) in the ADD `f`. The two sets are assumed to be
    /// disjoint.
    ///
    /// As in C, `n <= 0` swaps nothing (C's `for (i = 0; i < n; i++)` does not
    /// run), and `n` larger than `x` or `y` is out of bounds (a panic here).
    #[doc(alias = "Cudd_addSwapVariables")]
    pub fn add_swap_variables(&mut self, f: DdNode, x: &[DdNode], y: &[DdNode], n: i32) -> Option<DdNode> {
        let mut permut: Vec<i32> = (0..self.size).collect();
        // core-fix (V-panic): `n as usize` turned a negative n into a huge loop.
        for i in 0..n.max(0) as usize {
            let j = self.index_of(x[i]) as usize;
            let k = self.index_of(y[i]) as usize;
            permut[j] = k as i32;
            permut[k] = j as i32;
        }

        self.add_permute(f, &permut)
    }

    /// Port of `Cudd_bddPermute`: permutes the variables of a BDD.
    ///
    /// The i-th entry of `permut` holds the index of the variable that is to
    /// substitute the i-th variable. There must be an entry for each
    /// variable in the manager.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    /// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    /// let x = dd.bdd_ith_var(0).unwrap(); // projection functions need no ref_
    /// let y = dd.bdd_ith_var(1).unwrap();
    /// let f = dd.bdd_and(x, y.not()).unwrap(); // x & !y
    /// dd.ref_(f);
    /// // permut[i] is the new index of variable i: swap 0 and 1.
    /// let g = dd.bdd_permute(f, &[1, 0]).unwrap(); // y & !x
    /// dd.ref_(g);
    /// assert_eq!(dd.bdd_and(y, x.not()), Some(g));
    /// dd.recursive_deref(f);
    /// dd.recursive_deref(g);
    /// # assert_eq!(dd.check_zero_ref(), 0);
    /// ```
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
        // core-fix (V-panic): C's `for (i = 0; i < n; i++)` does not run for
        // n <= 0 (the map is the identity); `n as usize` made that a huge
        // allocation. n larger than x or y is out of bounds, as in C.
        let n = n.max(0) as usize;
        let (x, y) = (&x[..n], &y[..n]);
        let idx: Vec<(u32, u32)> = x.iter().zip(y).map(|(&xi, &yi)| (self.index_of(xi), self.index_of(yi))).collect();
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
    ///
    /// As in C, `n <= 0` swaps nothing (C's `for (i = 0; i < n; i++)` does not
    /// run), and `n` larger than `x` or `y` is out of bounds (a panic here).
    #[doc(alias = "Cudd_bddSwapVariables")]
    pub fn bdd_swap_variables(&mut self, f: DdNode, x: &[DdNode], y: &[DdNode], n: i32) -> Option<DdNode> {
        let mut permut: Vec<i32> = (0..self.size).collect();
        // core-fix (V-panic): `n as usize` turned a negative n into a huge loop.
        for i in 0..n.max(0) as usize {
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

    /// Port of `Cudd_addVectorCompose`: composes an ADD with a vector of 0-1
    /// ADDs (simultaneous composition). There must be an entry in `vector`
    /// for each variable in the manager; variables that are not substituted
    /// get their ADD projection function.
    #[doc(alias = "Cudd_addVectorCompose")]
    pub fn add_vector_compose(&mut self, f: DdNode, vector: &[DdNode]) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            /* Initialize local cache. */
            let mut table = DdHashTable::cudd_hash_table_init(self, 1, 2)?;

            /* Find deepest real substitution. */
            let mut deepest = self.size - 1;
            while deepest >= 0 {
                let i = self.invperm[deepest as usize];
                if !self.dd_is_ith_add_var(vector[i as usize], i as u32) {
                    break;
                }
                deepest -= 1;
            }

            /* Recursively solve the problem. */
            res = self.cudd_add_vector_compose_recur(&mut table, f, vector, deepest);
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

    /// Port of `Cudd_addGeneralVectorCompose`: composes an ADD with a vector
    /// of ADDs: `vector_on[i]` is substituted for x_i and `vector_off[i]` for
    /// x_i' (simultaneous composition).
    #[doc(alias = "Cudd_addGeneralVectorCompose")]
    pub fn add_general_vector_compose(
        &mut self,
        f: DdNode,
        vector_on: &[DdNode],
        vector_off: &[DdNode],
    ) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            /* Initialize local cache. */
            let mut table = DdHashTable::cudd_hash_table_init(self, 1, 2)?;

            /* Find deepest real substitution. */
            let mut deepest = self.size - 1;
            while deepest >= 0 {
                let i = self.invperm[deepest as usize] as usize;
                if !self.dd_is_ith_add_var_pair(vector_on[i], vector_off[i], i as u32) {
                    break;
                }
                deepest -= 1;
            }

            /* Recursively solve the problem. */
            res = self.cudd_add_general_vector_compose_recur(&mut table, f, vector_on, vector_off, deepest);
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

    /// Port of `Cudd_addNonSimCompose`: composes an ADD with a vector of 0-1
    /// ADDs (non-simultaneous composition: the variables farther from the
    /// roots in the order are substituted first).
    #[doc(alias = "Cudd_addNonSimCompose")]
    pub fn add_non_sim_compose(&mut self, f: DdNode, vector: &[DdNode]) -> Option<DdNode> {
        /* The cache entry for this function is composed of three parts:
        ** f itself, the replacement relation, and the cube of the
        ** variables being substituted.
        ** The replacement relation is the product of the terms (yi EXNOR gi).
        ** This apporach allows us to use the global cache for this function,
        ** with great savings in memory with respect to using arrays for the
        ** cache entries.
        ** First we build replacement relation and cube of substituted
        ** variables from the vector specifying the desired composition.
        */
        let mut key = self.dd_one();
        self.cudd_ref(key);
        let mut cube = self.dd_one();
        self.cudd_ref(cube);
        let mut i = self.size - 1;
        while i >= 0 {
            if self.dd_is_ith_add_var(vector[i as usize], i as u32) {
                i -= 1;
                continue;
            }
            let var = match self.add_ith_var(i) {
                Some(v) => v,
                None => {
                    self.recursive_deref(key);
                    self.recursive_deref(cube);
                    return None;
                }
            };
            self.cudd_ref(var);
            /* Update cube. */
            let tmp = match self.add_apply(DdAop::Times, var, cube) {
                Some(t) => t,
                None => {
                    self.recursive_deref(key);
                    self.recursive_deref(cube);
                    self.recursive_deref(var);
                    return None;
                }
            };
            self.cudd_ref(tmp);
            self.recursive_deref(cube);
            cube = tmp;
            /* Update replacement relation. */
            let piece = match self.add_apply(DdAop::Xnor, var, vector[i as usize]) {
                Some(p) => p,
                None => {
                    self.recursive_deref(key);
                    self.recursive_deref(var);
                    return None;
                }
            };
            self.cudd_ref(piece);
            self.recursive_deref(var);
            let tmp = match self.add_apply(DdAop::Times, key, piece) {
                Some(t) => t,
                None => {
                    self.recursive_deref(key);
                    self.recursive_deref(piece);
                    return None;
                }
            };
            self.cudd_ref(tmp);
            self.recursive_deref(key);
            self.recursive_deref(piece);
            key = tmp;
            i -= 1;
        }

        /* Now try composition, until no reordering occurs. */
        let mut res;
        loop {
            /* Find real substitution with largest index. */
            let mut lastsub = self.size - 1;
            while lastsub >= 0 {
                if !self.dd_is_ith_add_var(vector[lastsub as usize], lastsub as u32) {
                    break;
                }
                lastsub -= 1;
            }

            /* Recursively solve the problem. */
            self.reordered = 0;
            res = self.cudd_add_non_sim_compose_recur(f, vector, key, cube, lastsub + 1);
            if let Some(r) = res {
                self.cudd_ref(r);
            }
            if self.reordered != 1 {
                break;
            }
        }

        self.recursive_deref(key);
        self.recursive_deref(cube);
        if let Some(r) = res {
            self.cudd_deref(r);
        }
        self.timeout_handler_check();
        res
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

    /// Port of `cuddAddComposeRecur`: performs the recursive step of
    /// `Cudd_addCompose`.
    #[doc(alias = "cuddAddComposeRecur")]
    pub(crate) fn cudd_add_compose_recur(&mut self, f: DdNode, g: DdNode, proj: DdNode) -> Option<DdNode> {
        let v = self.perm[self.index_of(proj) as usize];
        let topf = self.cudd_i(self.index_of(f));

        /* Terminal case. Subsumes the test for constant f. */
        if topf > v {
            return Some(f);
        }

        /* Check cache. */
        if let Some(r) = self.cudd_cache_lookup(DD_ADD_COMPOSE_RECUR_TAG, f, g, proj) {
            return Some(r);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let r;
        if topf == v {
            /* Compose. */
            let f1 = self.cudd_t(f);
            let f0 = self.cudd_e(f);
            r = self.cudd_add_ite_recur(g, f1, f0)?;
        } else {
            /* Compute cofactors of f and g. Remember the index of the top
            ** variable.
            */
            let topg = self.cudd_i(self.index_of(g));
            let topindex;
            let (f1, f0);
            if topf > topg {
                topindex = self.index_of(g);
                f1 = f;
                f0 = f;
            } else {
                topindex = self.index_of(f);
                f1 = self.cudd_t(f);
                f0 = self.cudd_e(f);
            }
            let (g1, g0) = if topg > topf { (g, g) } else { (self.cudd_t(g), self.cudd_e(g)) };
            /* Recursive step. */
            let t = self.cudd_add_compose_recur(f1, g1, proj)?;
            self.cudd_ref(t);
            let e = match self.cudd_add_compose_recur(f0, g0, proj) {
                Some(e) => e,
                None => {
                    self.recursive_deref(t);
                    return None;
                }
            };
            self.cudd_ref(e);

            if t == e {
                r = t;
            } else {
                r = match self.cudd_unique_inter(topindex as i32, t, e) {
                    Some(r) => r,
                    None => {
                        self.recursive_deref(t);
                        self.recursive_deref(e);
                        return None;
                    }
                };
            }
            self.cudd_deref(t);
            self.cudd_deref(e);
        }

        self.cudd_cache_insert(DD_ADD_COMPOSE_RECUR_TAG, f, g, proj, r);

        Some(r)
    }

    /// Port of `cuddAddPermuteRecur`: implements the recursive step of
    /// `Cudd_addPermute`.
    ///
    /// C returns NULL without dereferencing `T` and `E` when building the
    /// projection variable fails; the port keeps that.
    #[doc(alias = "cuddAddPermuteRecur")]
    fn cudd_add_permute_recur(&mut self, table: &mut DdHashTable, node: DdNode, permut: &[i32]) -> Option<DdNode> {
        /* Check for terminal case of constant node. */
        if self.is_constant_int(node) {
            return Some(node);
        }

        /* If problem already solved, look up answer and return. */
        if self.node(node).ref_ != 1 {
            if let Some(res) = table.cudd_hash_table_lookup1(self, node) {
                return Some(res);
            }
        }

        /* Split and recur on children of this node. */
        let t = self.cudd_add_permute_recur(table, self.cudd_t(node), permut)?;
        self.cudd_ref(t);
        let e = match self.cudd_add_permute_recur(table, self.cudd_e(node), permut) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);

        /* Move variable that should be in this position to this position
        ** by creating a single var ADD for that variable, and calling
        ** cuddAddIteRecur with the T and E we just created.
        */
        let index = permut[self.index_of(node) as usize];
        let (one, zero) = (self.dd_one(), self.dd_zero());
        let var = self.cudd_unique_inter(index, one, zero)?;
        self.cudd_ref(var);
        let res = match self.cudd_add_ite_recur(var, t, e) {
            Some(r) => r,
            None => {
                self.recursive_deref(var);
                self.recursive_deref(t);
                self.recursive_deref(e);
                return None;
            }
        };
        self.cudd_ref(res);
        self.recursive_deref(var);
        self.recursive_deref(t);
        self.recursive_deref(e);

        /* Do not keep the result if the reference count is only 1, since
        ** it will not be visited again.
        */
        if self.node(node).ref_ != 1 {
            let fanout = (self.node(node).ref_ as isize) - 1; /* cuddSatDec */
            if table.cudd_hash_table_insert1(self, node, res, fanout) == 0 {
                self.recursive_deref(res);
                return None;
            }
        }
        self.cudd_deref(res);
        Some(res)
    }

    /// Port of `cuddAddVectorComposeRecur`: performs the recursive step of
    /// `Cudd_addVectorCompose`.
    #[doc(alias = "cuddAddVectorComposeRecur")]
    fn cudd_add_vector_compose_recur(
        &mut self,
        table: &mut DdHashTable,
        f: DdNode,
        vector: &[DdNode],
        deepest: i32,
    ) -> Option<DdNode> {
        /* If we are past the deepest substitution, return f. */
        if self.cudd_i(self.index_of(f)) > deepest {
            return Some(f);
        }

        if let Some(res) = table.cudd_hash_table_lookup1(self, f) {
            return Some(res);
        }

        /* Split and recur on children of this node. */
        let t = self.cudd_add_vector_compose_recur(table, self.cudd_t(f), vector, deepest)?;
        self.cudd_ref(t);
        let e = match self.cudd_add_vector_compose_recur(table, self.cudd_e(f), vector, deepest) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);

        /* Retrieve the 0-1 ADD for the current top variable and call
        ** cuddAddIteRecur with the T and E we just created.
        */
        let v = vector[self.index_of(f) as usize];
        let res = match self.cudd_add_ite_recur(v, t, e) {
            Some(r) => r,
            None => {
                self.recursive_deref(t);
                self.recursive_deref(e);
                return None;
            }
        };
        self.cudd_ref(res);
        self.recursive_deref(t);
        self.recursive_deref(e);

        /* Do not keep the result if the reference count is only 1, since
        ** it will not be visited again
        */
        if self.node(f).ref_ != 1 {
            let fanout = (self.node(f).ref_ as isize) - 1; /* cuddSatDec */
            if table.cudd_hash_table_insert1(self, f, res, fanout) == 0 {
                self.recursive_deref(res);
                return None;
            }
        }
        self.cudd_deref(res);
        Some(res)
    }

    /// Port of `cuddAddGeneralVectorComposeRecur`: performs the recursive
    /// step of `Cudd_addGeneralVectorCompose`.
    #[doc(alias = "cuddAddGeneralVectorComposeRecur")]
    fn cudd_add_general_vector_compose_recur(
        &mut self,
        table: &mut DdHashTable,
        f: DdNode,
        vector_on: &[DdNode],
        vector_off: &[DdNode],
        deepest: i32,
    ) -> Option<DdNode> {
        /* If we are past the deepest substitution, return f. */
        if self.cudd_i(self.index_of(f)) > deepest {
            return Some(f);
        }

        if let Some(res) = table.cudd_hash_table_lookup1(self, f) {
            return Some(res);
        }

        /* Split and recur on children of this node. */
        let t_ = self.cudd_add_general_vector_compose_recur(table, self.cudd_t(f), vector_on, vector_off, deepest)?;
        self.cudd_ref(t_);
        let e_ = match self.cudd_add_general_vector_compose_recur(table, self.cudd_e(f), vector_on, vector_off, deepest)
        {
            Some(e) => e,
            None => {
                self.recursive_deref(t_);
                return None;
            }
        };
        self.cudd_ref(e_);

        /* Retrieve the compose ADDs for the current top variable and call
        ** cuddAddApplyRecur with the T and E we just created.
        */
        let idx = self.index_of(f) as usize;
        let t = match self.cudd_add_apply_recur(DdAop::Times, vector_on[idx], t_) {
            Some(t) => t,
            None => {
                self.recursive_deref(t_);
                self.recursive_deref(e_);
                return None;
            }
        };
        self.cudd_ref(t);
        let e = match self.cudd_add_apply_recur(DdAop::Times, vector_off[idx], e_) {
            Some(e) => e,
            None => {
                self.recursive_deref(t_);
                self.recursive_deref(e_);
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);
        let res = match self.cudd_add_apply_recur(DdAop::Plus, t, e) {
            Some(r) => r,
            None => {
                self.recursive_deref(t_);
                self.recursive_deref(e_);
                self.recursive_deref(t);
                self.recursive_deref(e);
                return None;
            }
        };
        self.cudd_ref(res);
        self.recursive_deref(t_);
        self.recursive_deref(e_);
        self.recursive_deref(t);
        self.recursive_deref(e);

        /* Do not keep the result if the reference count is only 1, since
        ** it will not be visited again
        */
        if self.node(f).ref_ != 1 {
            let fanout = (self.node(f).ref_ as isize) - 1; /* cuddSatDec */
            if table.cudd_hash_table_insert1(self, f, res, fanout) == 0 {
                self.recursive_deref(res);
                return None;
            }
        }
        self.cudd_deref(res);
        Some(res)
    }

    /// Port of `cuddAddNonSimComposeRecur`: performs the recursive step of
    /// `Cudd_addNonSimCompose`.
    ///
    /// `vector` has `DdNode::NULL` entries where C has `NULL`. In C the
    /// cofactor arrays have `lastsub` entries but are indexed with the index
    /// of the top variable, which can be `>= lastsub` when a variable that is
    /// not substituted lies above a substituted one in the order (a heap
    /// overflow in C, whose behaviour is undefined for these inputs). The
    /// port sizes the arrays to cover that index and, since a variable with
    /// index `>= lastsub` is never substituted, uses its projection function
    /// there (what `vector[index]` holds at the top level call).
    #[doc(alias = "cuddAddNonSimComposeRecur")]
    fn cudd_add_non_sim_compose_recur(
        &mut self,
        f: DdNode,
        vector: &[DdNode],
        key: DdNode,
        cube: DdNode,
        lastsub: i32,
    ) -> Option<DdNode> {
        /* If we are past the deepest substitution, return f. */
        if cube == self.dd_one() || self.is_constant_int(f) {
            return Some(f);
        }

        /* If problem already solved, look up answer and return. */
        if let Some(r) = self.cudd_cache_lookup(DD_ADD_NON_SIM_COMPOSE_TAG, f, key, cube) {
            return Some(r);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Find top variable. we just need to look at f, key, and cube,
        ** because all the varibles in the gi are in key.
        */
        let topf = self.cudd_i(self.index_of(f));
        let topk = self.cudd_i(self.index_of(key));
        let mut top = std::cmp::min(topf, topk);
        let topc = self.cudd_i(self.index_of(cube));
        top = std::cmp::min(top, topc);
        let index = self.invperm[top as usize] as u32;

        /* Compute the cofactors. */
        let (f1, f0) = if topf == top { (self.cudd_t(f), self.cudd_e(f)) } else { (f, f) };
        let cube1;
        let (key1, key0);
        if topc == top {
            cube1 = self.cudd_t(cube);
            /* We want to eliminate vector[index] from key. Otherwise
            ** cache performance is severely affected. Hence we
            ** existentially quantify the variable with index "index" from key.
            */
            let var = self.add_ith_var(index as i32)?;
            self.cudd_ref(var);
            let k1 = match self.cudd_add_exist_abstract_recur(key, var) {
                Some(k) => k,
                None => {
                    self.recursive_deref(var);
                    return None;
                }
            };
            self.cudd_ref(k1);
            self.recursive_deref(var);
            key1 = k1;
            key0 = k1;
        } else {
            cube1 = cube;
            if topk == top {
                key1 = self.cudd_t(key);
                key0 = self.cudd_e(key);
            } else {
                key1 = key;
                key0 = key;
            }
            self.cudd_ref(key1);
        }

        /* Allocate two new vectors for the cofactors of vector. */
        let len = std::cmp::max(lastsub as usize, index as usize + 1);
        let mut vect1 = vec![DdNode::NULL; len];
        let mut vect0 = vec![DdNode::NULL; len];

        /* Cofactor the gi. Eliminate vect1[index] and vect0[index], because
        ** we do not need them.
        */
        for i in 0..lastsub as usize {
            let gi = vector.get(i).copied().unwrap_or(DdNode::NULL);
            if gi.is_null() {
                vect1[i] = DdNode::NULL;
                vect0[i] = DdNode::NULL;
            } else if self.index_of(gi) == index {
                vect1[i] = self.cudd_t(gi);
                vect0[i] = self.cudd_e(gi);
            } else {
                vect1[i] = gi;
                vect0[i] = gi;
            }
        }
        vect1[index as usize] = DdNode::NULL;
        vect0[index as usize] = DdNode::NULL;

        /* Recur on children. */
        let t = match self.cudd_add_non_sim_compose_recur(f1, &vect1, key1, cube1, lastsub) {
            Some(t) => t,
            None => {
                self.recursive_deref(key1);
                return None;
            }
        };
        drop(vect1);
        self.cudd_ref(t);
        let e = match self.cudd_add_non_sim_compose_recur(f0, &vect0, key0, cube1, lastsub) {
            Some(e) => e,
            None => {
                self.recursive_deref(key1);
                self.recursive_deref(t);
                return None;
            }
        };
        drop(vect0);
        self.cudd_ref(e);
        self.recursive_deref(key1);

        /* Retrieve the 0-1 ADD for the current top variable from vector,
        ** and call cuddAddIteRecur with the T and E we just created.
        */
        let mut vi = vector.get(index as usize).copied().unwrap_or(DdNode::NULL);
        let mut proj = DdNode::NULL;
        if vi.is_null() {
            if (index as i32) < lastsub {
                // Unreachable: only the processed index is cleared.
                self.recursive_deref(t);
                self.recursive_deref(e);
                self.error_code = CuddErrorType::InternalError;
                return None;
            }
            // Deviation (C reads out of bounds here): the variable is not
            // substituted, so its entry is the projection function.
            let (one, zero) = (self.dd_one(), self.dd_zero());
            match self.cudd_unique_inter(index as i32, one, zero) {
                Some(p) => {
                    self.cudd_ref(p);
                    proj = p;
                    vi = p;
                }
                None => {
                    self.recursive_deref(t);
                    self.recursive_deref(e);
                    return None;
                }
            }
        }
        let r = match self.cudd_add_ite_recur(vi, t, e) {
            Some(r) => r,
            None => {
                if !proj.is_null() {
                    self.recursive_deref(proj);
                }
                self.recursive_deref(t);
                self.recursive_deref(e);
                return None;
            }
        };
        self.cudd_ref(r);
        if !proj.is_null() {
            self.recursive_deref(proj);
        }
        self.recursive_deref(t);
        self.recursive_deref(e);
        self.cudd_deref(r);

        /* Store answer to trim recursion. */
        self.cudd_cache_insert(DD_ADD_NON_SIM_COMPOSE_TAG, f, key, cube, r);

        Some(r)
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
