//! Matrix multiplication functions in ADD form (port of `cuddMatMult.c`).

use super::add_apply::DdAop;
use super::cache::CacheOp;
use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_addMatrixMultiply`: calculates the product of two
    /// matrices represented as ADDs.
    ///
    /// This procedure implements the quasiring multiplication algorithm. A
    /// is assumed to depend on variables x (rows) and z (columns). B is
    /// assumed to depend on variables z (rows) and y (columns). The product
    /// of A and B then depends on x (rows) and y (columns). Only the z
    /// variables have to be explicitly identified; they are the "summation"
    /// variables.
    #[doc(alias = "Cudd_addMatrixMultiply")]
    pub fn add_matrix_multiply(&mut self, a: DdNode, b: DdNode, z: &[DdNode], nz: i32) -> Option<DdNode> {
        /* Array vars says what variables are "summation" variables. */
        let nvars = self.size as usize;
        let mut vars = vec![0i32; nvars];
        for zi in z.iter().take(nz.max(0) as usize) {
            vars[self.index_of(*zi) as usize] = 1;
        }

        let mut res;
        loop {
            self.reordered = 0;
            res = self.add_mm_recur(a, b, -1, &vars);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_addTimesPlus`: calculates the product of two matrices
    /// represented as ADDs, using the CMU matrix by matrix multiplication
    /// procedure by Clarke et al.
    #[doc(alias = "Cudd_addTimesPlus")]
    pub fn add_times_plus(&mut self, a: DdNode, b: DdNode, z: &[DdNode], nz: i32) -> Option<DdNode> {
        let tmp = self.add_apply(DdAop::Times, a, b)?;
        self.ref_(tmp);
        let mut cube = self.dd_one();
        self.ref_(cube);
        let mut i = nz - 1;
        while i >= 0 {
            let zero = self.dd_zero();
            let w = match self.add_ite(z[i as usize], cube, zero) {
                Some(w) => w,
                None => {
                    self.recursive_deref(tmp);
                    return None;
                }
            };
            self.ref_(w);
            self.recursive_deref(cube);
            cube = w;
            i -= 1;
        }
        let res = match self.add_exist_abstract(tmp, cube) {
            Some(r) => r,
            None => {
                self.recursive_deref(tmp);
                self.recursive_deref(cube);
                return None;
            }
        };
        self.ref_(res);
        self.recursive_deref(cube);
        self.recursive_deref(tmp);
        self.deref(res);
        Some(res)
    }

    /// Port of `Cudd_addTriangle`: performs the triangulation step for the
    /// shortest path computation.
    ///
    /// f is assumed to depend on variables x (rows) and z (columns). g is
    /// assumed to depend on variables z (rows) and y (columns). The product
    /// of f and g then depends on x (rows) and y (columns). Only the z
    /// variables have to be explicitly identified; they are the
    /// "abstraction" variables.
    #[doc(alias = "Cudd_addTriangle")]
    pub fn add_triangle(&mut self, f: DdNode, g: DdNode, z: &[DdNode], nz: i32) -> Option<DdNode> {
        let nvars = self.size as usize;
        let mut vars = vec![-1i32; nvars];
        for i in 0..nz.max(0) {
            vars[self.index_of(z[i as usize]) as usize] = i;
        }
        let cube = self.add_compute_cube(z, None, nz)?;
        self.cudd_ref(cube);

        let mut res;
        loop {
            self.reordered = 0;
            res = self.add_triangle_recur(f, g, &vars, cube);
            if self.reordered != 1 {
                break;
            }
        }
        if let Some(r) = res {
            self.cudd_ref(r);
        }
        self.recursive_deref(cube);
        if let Some(r) = res {
            self.cudd_deref(r);
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_addOuterSum`: takes the minimum of a matrix and the
    /// outer sum of two vectors.
    ///
    /// This procedure is used in the Floyd-Warshall all-pair shortest path
    /// algorithm.
    #[doc(alias = "Cudd_addOuterSum")]
    pub fn add_outer_sum(&mut self, m: DdNode, r: DdNode, c: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_add_outer_sum_recur(m, r, c);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// The scaling factor of `addMMRecur`: 2^k, where k is the number of
    /// summation variables strictly between levels `top_p` and `top_v`.
    fn add_mm_scale(&self, top_p: i32, top_v: i32, vars: &[i32]) -> f64 {
        let mut scale = 1.0;
        for i in 0..self.size as usize {
            if vars[i] != 0 && self.perm[i] > top_p && self.perm[i] < top_v {
                scale *= 2.0;
            }
        }
        scale
    }

    /// Port of `addMMRecur` (static): performs the recursive step of
    /// `Cudd_addMatrixMultiply`.
    #[doc(alias = "addMMRecur")]
    fn add_mm_recur(&mut self, a: DdNode, b: DdNode, top_p: i32, vars: &[i32]) -> Option<DdNode> {
        let (mut a, mut b) = (a, b);
        let zero = self.dd_zero();

        if a == zero || b == zero {
            return Some(zero);
        }

        if self.is_constant_int(a) && self.is_constant_int(b) {
            /* Compute the scaling factor. It is 2^k, where k is the
            ** number of summation variables below the current variable.
            ** Indeed, these constants represent blocks of 2^k identical
            ** constant values in both A and B.
            */
            let mut value = self.cudd_v(a) * self.cudd_v(b);
            for i in 0..self.size as usize {
                if vars[i] != 0 && self.perm[i] > top_p {
                    value *= 2.0;
                }
            }
            return self.cudd_unique_const(value);
        }

        /* Standardize to increase cache efficiency. Clearly, A*B != B*A
        ** in matrix multiplication. However, which matrix is which is
        ** determined by the variables appearing in the ADDs and not by
        ** which one is passed as first argument.
        */
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }

        let top_a = self.cudd_i(self.index_of(a));
        let top_b = self.cudd_i(self.index_of(b));
        let top_v = std::cmp::min(top_a, top_b);

        let cache_op = CacheOp::AddMMRecur;
        if let Some(mut res) = self.cudd_cache_lookup2(cache_op, a, b) {
            /* If the result is 0, there is no need to normalize.
            ** Otherwise we count the number of z variables between
            ** the current depth and the top of the ADDs. These are
            ** the missing variables that determine the size of the
            ** constant blocks.
            */
            if res == zero {
                return Some(res);
            }
            let scale = self.add_mm_scale(top_p, top_v, vars);
            if scale > 1.0 {
                self.cudd_ref(res);
                let add_scale = match self.cudd_unique_const(scale) {
                    Some(s) => s,
                    None => {
                        self.recursive_deref(res);
                        return None;
                    }
                };
                self.cudd_ref(add_scale);
                let scaled = match self.cudd_add_apply_recur(DdAop::Times, res, add_scale) {
                    Some(s) => s,
                    None => {
                        self.recursive_deref(add_scale);
                        self.recursive_deref(res);
                        return None;
                    }
                };
                self.cudd_ref(scaled);
                self.recursive_deref(add_scale);
                self.recursive_deref(res);
                res = scaled;
                self.cudd_deref(res);
            }
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* compute the cofactors */
        let (at, ae);
        if top_v == top_a {
            at = self.cudd_t(a);
            ae = self.cudd_e(a);
        } else {
            at = a;
            ae = a;
        }
        let (bt, be);
        if top_v == top_b {
            bt = self.cudd_t(b);
            be = self.cudd_e(b);
        } else {
            bt = b;
            be = b;
        }

        let t = self.add_mm_recur(at, bt, top_v, vars)?;
        self.cudd_ref(t);
        let e = match self.add_mm_recur(ae, be, top_v, vars) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let index = self.invperm[top_v as usize];
        let mut res;
        if vars[index as usize] == 0 {
            /* We have split on either the rows of A or the columns
            ** of B. We just need to connect the two subresults,
            ** which correspond to two submatrices of the result.
            */
            let r = if t == e { Some(t) } else { self.cudd_unique_inter(index, t, e) };
            res = match r {
                Some(r) => r,
                None => {
                    self.recursive_deref(t);
                    self.recursive_deref(e);
                    return None;
                }
            };
            self.cudd_ref(res);
            self.cudd_deref(t);
            self.cudd_deref(e);
        } else {
            /* we have simultaneously split on the columns of A and
            ** the rows of B. The two subresults must be added.
            */
            res = match self.cudd_add_apply_recur(DdAop::Plus, t, e) {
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
        }

        self.cudd_cache_insert2(cache_op, a, b, res);

        /* We have computed (and stored in the computed table) a minimal
        ** result; that is, a result that assumes no summation variables
        ** between the current depth of the recursion and its top
        ** variable. We now take into account the z variables by properly
        ** scaling the result.
        */
        if res != zero {
            let scale = self.add_mm_scale(top_p, top_v, vars);
            if scale > 1.0 {
                let add_scale = match self.cudd_unique_const(scale) {
                    Some(s) => s,
                    None => {
                        self.recursive_deref(res);
                        return None;
                    }
                };
                self.cudd_ref(add_scale);
                let scaled = match self.cudd_add_apply_recur(DdAop::Times, res, add_scale) {
                    Some(s) => s,
                    None => {
                        self.recursive_deref(res);
                        self.recursive_deref(add_scale);
                        return None;
                    }
                };
                self.cudd_ref(scaled);
                self.recursive_deref(add_scale);
                self.recursive_deref(res);
                res = scaled;
            }
        }
        self.cudd_deref(res);
        Some(res)
    }

    /// Port of `addTriangleRecur` (static): performs the recursive step of
    /// `Cudd_addTriangle`.
    #[doc(alias = "addTriangleRecur")]
    fn add_triangle_recur(&mut self, f: DdNode, g: DdNode, vars: &[i32], cube: DdNode) -> Option<DdNode> {
        let (mut f, mut g) = (f, g);

        if f == self.plusinfinity || g == self.plusinfinity {
            return Some(self.plusinfinity);
        }

        if self.is_constant_int(f) && self.is_constant_int(g) {
            let value = self.cudd_v(f) + self.cudd_v(g);
            return self.cudd_unique_const(value);
        }
        if f < g {
            std::mem::swap(&mut f, &mut g);
        }

        if self.node(f).ref_ != 1 || self.node(g).ref_ != 1 {
            if let Some(res) = self.cudd_cache_lookup(DD_ADD_TRIANGLE_TAG, f, g, cube) {
                return Some(res);
            }
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let topf = self.cudd_i(self.index_of(f));
        let topg = self.cudd_i(self.index_of(g));
        let top = std::cmp::min(topf, topg);

        let (fv, fvn) = if top == topf { (self.cudd_t(f), self.cudd_e(f)) } else { (f, f) };
        let (gv, gvn) = if top == topg { (self.cudd_t(g), self.cudd_e(g)) } else { (g, g) };

        let t = self.add_triangle_recur(fv, gv, vars, cube)?;
        self.cudd_ref(t);
        let e = match self.add_triangle_recur(fvn, gvn, vars, cube) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let index = self.invperm[top as usize];
        let res;
        if vars[index as usize] < 0 {
            let r = if t == e { Some(t) } else { self.cudd_unique_inter(index, t, e) };
            res = match r {
                Some(r) => r,
                None => {
                    self.recursive_deref(t);
                    self.recursive_deref(e);
                    return None;
                }
            };
            self.cudd_deref(t);
            self.cudd_deref(e);
        } else {
            res = match self.cudd_add_apply_recur(DdAop::Minimum, t, e) {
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
            self.cudd_deref(res);
        }

        if self.node(f).ref_ != 1 || self.node(g).ref_ != 1 {
            self.cudd_cache_insert(DD_ADD_TRIANGLE_TAG, f, g, cube, res);
        }

        Some(res)
    }

    /// Port of `cuddAddOuterSumRecur` (static): performs the recursive step
    /// of `Cudd_addOuterSum`.
    ///
    /// Deviation: C does not check the results of `cuddUniqueConst` and
    /// `Cudd_addApply` in the constant case before referencing them (a
    /// failure would dereference `NULL`); the port returns `None` instead,
    /// after releasing the intermediate result.
    #[doc(alias = "cuddAddOuterSumRecur")]
    fn cudd_add_outer_sum_recur(&mut self, m: DdNode, r: DdNode, c: DdNode) -> Option<DdNode> {
        /* Check special cases. */
        if r == self.plusinfinity || c == self.plusinfinity {
            return Some(m);
        }

        if self.is_constant_int(c) && self.is_constant_int(r) {
            let rr = self.cudd_unique_const(self.v(c) + self.v(r))?;
            self.cudd_ref(rr);
            if self.is_constant_int(m) {
                if self.cudd_v(rr) <= self.cudd_v(m) {
                    self.cudd_deref(rr);
                    return Some(rr);
                } else {
                    self.recursive_deref(rr);
                    return Some(m);
                }
            } else {
                let p = match self.add_apply(DdAop::Minimum, rr, m) {
                    Some(p) => p,
                    None => {
                        self.recursive_deref(rr);
                        return None;
                    }
                };
                self.cudd_ref(p);
                self.recursive_deref(rr);
                self.cudd_deref(p);
                return Some(p);
            }
        }

        /* Check the cache. */
        if let Some(rr) = self.cudd_cache_lookup(DD_ADD_OUT_SUM_TAG, m, r, c) {
            return Some(rr);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let top_m = self.cudd_i(self.index_of(m));
        let topr = self.cudd_i(self.index_of(r));
        let topc = self.cudd_i(self.index_of(c));
        let v = std::cmp::min(top_m, std::cmp::min(topr, topc));

        /* Compute cofactors. */
        let (mt, me) = if top_m == v { (self.cudd_t(m), self.cudd_e(m)) } else { (m, m) };
        let (rt, re) = if topr == v { (self.cudd_t(r), self.cudd_e(r)) } else { (r, r) };
        let (ct, ce) = if topc == v { (self.cudd_t(c), self.cudd_e(c)) } else { (c, c) };

        /* Recursively solve. */
        let rt_ = self.cudd_add_outer_sum_recur(mt, rt, ct)?;
        self.cudd_ref(rt_);
        let re_ = match self.cudd_add_outer_sum_recur(me, re, ce) {
            Some(x) => x,
            None => {
                self.recursive_deref(rt_);
                return None;
            }
        };
        self.cudd_ref(re_);
        let index = self.invperm[v as usize];
        let rr = if rt_ == re_ { Some(rt_) } else { self.cudd_unique_inter(index, rt_, re_) };
        let rr = match rr {
            Some(x) => x,
            None => {
                self.recursive_deref(rt_);
                self.recursive_deref(re_);
                return None;
            }
        };
        self.cudd_deref(rt_);
        self.cudd_deref(re_);

        /* Store the result in the cache. */
        self.cudd_cache_insert(DD_ADD_OUT_SUM_TAG, m, r, c, rr);

        Some(rr)
    }
}
