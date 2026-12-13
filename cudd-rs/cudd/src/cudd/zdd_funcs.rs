//! Functions to manipulate covers represented as ZDDs (port of
//! `cuddZddFuncs.c`).
//!
//! A cover over n binary variables uses 2n ZDD variables: variable `2i`
//! (`yi`) is the positive literal of BDD variable `i` and `2i+1` (`zi`) its
//! negative literal.

use super::cache::CacheOp;
use super::cudd_int::*;

impl DdManager {
    /// `Cudd_RecursiveDerefZdd` on each node of a list (the C error paths
    /// spell these out one call per line, in this order).
    #[inline]
    pub(crate) fn zdd_deref_list(&mut self, list: &[DdNode]) {
        for &n in list {
            self.recursive_deref_zdd(n);
        }
    }

    /*-----------------------------------------------------------------------*/
    /* Definition of exported functions                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `Cudd_zddProduct`: computes the product of two covers
    /// represented by ZDDs. The result is also a ZDD.
    ///
    /// The covers on which this function operates use two ZDD variables for
    /// each function variable (one ZDD variable for each literal of the
    /// variable). Those two ZDD variables should be adjacent in the order.
    #[doc(alias = "Cudd_zddProduct")]
    pub fn zdd_product(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_zdd_product(f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_zddUnateProduct`: computes the product of two unate
    /// covers represented as ZDDs (one ZDD variable per function variable).
    #[doc(alias = "Cudd_zddUnateProduct")]
    pub fn zdd_unate_product(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_zdd_unate_product(f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_zddWeakDiv`: applies weak division to two covers.
    ///
    /// Computes the quotient of f by g using weak division (f/g). The covers
    /// use two ZDD variables per function variable.
    #[doc(alias = "Cudd_zddWeakDiv")]
    pub fn zdd_weak_div(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_zdd_weak_div(f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_zddDivide`: computes the quotient of two unate covers.
    #[doc(alias = "Cudd_zddDivide")]
    pub fn zdd_divide(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_zdd_divide(f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_zddWeakDivF`: modified version of `Cudd_zddWeakDiv`.
    #[doc(alias = "Cudd_zddWeakDivF")]
    pub fn zdd_weak_div_f(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_zdd_weak_div_f(f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_zddDivideF`: modified version of `Cudd_zddDivide`.
    #[doc(alias = "Cudd_zddDivideF")]
    pub fn zdd_divide_f(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_zdd_divide_f(f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_zddComplement`: computes a complement cover for a ZDD
    /// node.
    ///
    /// For lack of a better method, it first converts the ZDD cover to a BDD
    /// and then computes the ZDD cover for the complement of the BDD. If the
    /// BDD and ZDD variable orders are not consistent (`Cudd_zddVarsFromBddVars`
    /// with multiplicity 2), the result may be wrong.
    #[doc(alias = "Cudd_zddComplement")]
    pub fn zdd_complement(&mut self, node: DdNode) -> Option<DdNode> {
        /* Check cache */
        if let Some(zdd_i) = self.cudd_cache_lookup1_zdd(CacheOp::CuddZddComplement, node) {
            return Some(zdd_i);
        }

        let b = self.make_bdd_from_zdd_cover(node)?;
        self.ref_(b);
        let (isop, zdd_i) = match self.zdd_isop(b.not(), b.not()) {
            Some(x) => x,
            None => {
                self.recursive_deref(b);
                return None;
            }
        };
        self.ref_(isop);
        self.ref_(zdd_i);
        self.recursive_deref(b);
        self.recursive_deref(isop);

        self.cudd_cache_insert1(CacheOp::CuddZddComplement, node, zdd_i);
        self.deref(zdd_i);
        Some(zdd_i)
    }

    /*-----------------------------------------------------------------------*/
    /* Definition of internal functions                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddZddProduct`: performs the recursive step of
    /// `Cudd_zddProduct`.
    #[doc(alias = "cuddZddProduct")]
    pub(crate) fn cudd_zdd_product(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = self.dd_zero();

        if f == zero || g == zero {
            return Some(zero);
        }
        if f == one {
            return Some(g);
        }
        if g == one {
            return Some(f);
        }

        let top_f = self.perm_z[self.index_of(f) as usize];
        let top_g = self.perm_z[self.index_of(g) as usize];

        if top_f > top_g {
            return self.cudd_zdd_product(g, f);
        }

        /* Check cache */
        if let Some(r) = self.cudd_cache_lookup2_zdd(CacheOp::CuddZddProduct, f, g) {
            return Some(r);
        }

        let v = self.index_of(f) as i32; /* either yi or zi */
        let (f1, f0, fd) = self.cudd_zdd_get_cofactors3(f, v)?;
        self.ref_(f1);
        self.ref_(f0);
        self.ref_(fd);
        let (g1, g0, gd) = match self.cudd_zdd_get_cofactors3(g, v) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, f0, fd]);
                return None;
            }
        };
        self.ref_(g1);
        self.ref_(g0);
        self.ref_(gd);
        let pv = self.cudd_zdd_get_pos_var_index(v);
        let nv = self.cudd_zdd_get_neg_var_index(v);

        let rd = match self.cudd_zdd_product(fd, gd) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, f0, fd, g1, g0, gd]);
                return None;
            }
        };
        self.ref_(rd);

        let term1 = match self.cudd_zdd_product(f0, g0) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, f0, fd, g1, g0, gd, rd]);
                return None;
            }
        };
        self.ref_(term1);
        let term2 = match self.cudd_zdd_product(f0, gd) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, f0, fd, g1, g0, gd, rd, term1]);
                return None;
            }
        };
        self.ref_(term2);
        let term3 = match self.cudd_zdd_product(fd, g0) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, f0, fd, g1, g0, gd, rd, term1, term2]);
                return None;
            }
        };
        self.ref_(term3);
        self.recursive_deref_zdd(f0);
        self.recursive_deref_zdd(g0);
        let tmp = match self.cudd_zdd_union(term1, term2) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, fd, g1, gd, rd, term1, term2, term3]);
                return None;
            }
        };
        self.ref_(tmp);
        self.recursive_deref_zdd(term1);
        self.recursive_deref_zdd(term2);
        let r0 = match self.cudd_zdd_union(tmp, term3) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, fd, g1, gd, rd, term3, tmp]);
                return None;
            }
        };
        self.ref_(r0);
        self.recursive_deref_zdd(tmp);
        self.recursive_deref_zdd(term3);
        let n0 = match self.cudd_zdd_get_node(nv, r0, rd) {
            /* nv = zi */
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, fd, g1, gd, rd, r0]);
                return None;
            }
        };
        self.ref_(n0);
        self.recursive_deref_zdd(r0);
        self.recursive_deref_zdd(rd);

        let term1 = match self.cudd_zdd_product(f1, g1) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, fd, g1, gd, n0]);
                return None;
            }
        };
        self.ref_(term1);
        let term2 = match self.cudd_zdd_product(f1, gd) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, fd, g1, gd, n0, term1]);
                return None;
            }
        };
        self.ref_(term2);
        let term3 = match self.cudd_zdd_product(fd, g1) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, fd, g1, gd, n0, term1, term2]);
                return None;
            }
        };
        self.ref_(term3);
        self.recursive_deref_zdd(f1);
        self.recursive_deref_zdd(g1);
        self.recursive_deref_zdd(fd);
        self.recursive_deref_zdd(gd);
        let tmp = match self.cudd_zdd_union(term1, term2) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[n0, term1, term2, term3]);
                return None;
            }
        };
        self.ref_(tmp);
        self.recursive_deref_zdd(term1);
        self.recursive_deref_zdd(term2);
        let r1 = match self.cudd_zdd_union(tmp, term3) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[n0, term3, tmp]);
                return None;
            }
        };
        self.ref_(r1);
        self.recursive_deref_zdd(tmp);
        self.recursive_deref_zdd(term3);
        let n1 = match self.cudd_zdd_get_node(pv, r1, n0) {
            /* pv = yi */
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[n0, r1]);
                return None;
            }
        };
        self.ref_(n1);
        self.recursive_deref_zdd(r1);
        self.recursive_deref_zdd(n0);

        self.cudd_cache_insert2(CacheOp::CuddZddProduct, f, g, n1);
        self.deref(n1);
        Some(n1)
    }

    /// Port of `cuddZddUnateProduct`: performs the recursive step of
    /// `Cudd_zddUnateProduct`.
    #[doc(alias = "cuddZddUnateProduct")]
    pub(crate) fn cudd_zdd_unate_product(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = self.dd_zero();

        if f == zero || g == zero {
            return Some(zero);
        }
        if f == one {
            return Some(g);
        }
        if g == one {
            return Some(f);
        }

        let top_f = self.perm_z[self.index_of(f) as usize];
        let top_g = self.perm_z[self.index_of(g) as usize];

        if top_f > top_g {
            return self.cudd_zdd_unate_product(g, f);
        }

        /* Check cache */
        if let Some(r) = self.cudd_cache_lookup2_zdd(CacheOp::CuddZddUnateProduct, f, g) {
            return Some(r);
        }

        let v = self.index_of(f) as i32; /* either yi or zi */
        let (f1, f0) = self.cudd_zdd_get_cofactors2(f, v)?;
        self.ref_(f1);
        self.ref_(f0);
        let (g1, g0) = match self.cudd_zdd_get_cofactors2(g, v) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, f0]);
                return None;
            }
        };
        self.ref_(g1);
        self.ref_(g0);

        let term1 = match self.cudd_zdd_unate_product(f1, g1) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, f0, g1, g0]);
                return None;
            }
        };
        self.ref_(term1);
        let term2 = match self.cudd_zdd_unate_product(f1, g0) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, f0, g1, g0, term1]);
                return None;
            }
        };
        self.ref_(term2);
        let term3 = match self.cudd_zdd_unate_product(f0, g1) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, f0, g1, g0, term1, term2]);
                return None;
            }
        };
        self.ref_(term3);
        let term4 = match self.cudd_zdd_unate_product(f0, g0) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, f0, g1, g0, term1, term2, term3]);
                return None;
            }
        };
        self.ref_(term4);
        self.recursive_deref_zdd(f1);
        self.recursive_deref_zdd(f0);
        self.recursive_deref_zdd(g1);
        self.recursive_deref_zdd(g0);
        let sum1 = match self.cudd_zdd_union(term1, term2) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[term1, term2, term3, term4]);
                return None;
            }
        };
        self.ref_(sum1);
        self.recursive_deref_zdd(term1);
        self.recursive_deref_zdd(term2);
        let sum2 = match self.cudd_zdd_union(sum1, term3) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[term3, term4, sum1]);
                return None;
            }
        };
        self.ref_(sum2);
        self.recursive_deref_zdd(sum1);
        self.recursive_deref_zdd(term3);
        let r = match self.cudd_zdd_get_node(v, sum2, term4) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[term4, sum2]);
                return None;
            }
        };
        self.ref_(r);
        self.recursive_deref_zdd(sum2);
        self.recursive_deref_zdd(term4);

        self.cudd_cache_insert2(CacheOp::CuddZddUnateProduct, f, g, r);
        self.deref(r);
        Some(r)
    }

    /// Port of `cuddZddWeakDiv`: performs the recursive step of
    /// `Cudd_zddWeakDiv`.
    #[doc(alias = "cuddZddWeakDiv")]
    pub(crate) fn cudd_zdd_weak_div(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = self.dd_zero();

        if g == one {
            return Some(f);
        }
        if f == zero || f == one {
            return Some(zero);
        }
        if f == g {
            return Some(one);
        }

        /* Check cache. */
        if let Some(r) = self.cudd_cache_lookup2_zdd(CacheOp::CuddZddWeakDiv, f, g) {
            return Some(r);
        }

        let v = self.index_of(g) as i32;

        let (f1, f0, fd) = self.cudd_zdd_get_cofactors3(f, v)?;
        self.ref_(f1);
        self.ref_(f0);
        self.ref_(fd);
        let (g1, g0, gd) = match self.cudd_zdd_get_cofactors3(g, v) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, f0, fd]);
                return None;
            }
        };
        self.ref_(g1);
        self.ref_(g0);
        self.ref_(gd);

        let mut q = g;

        if g0 != zero {
            q = match self.cudd_zdd_weak_div(f0, g0) {
                Some(x) => x,
                None => {
                    self.zdd_deref_list(&[f1, f0, fd, g1, g0, gd]);
                    return None;
                }
            };
            self.ref_(q);
        } else {
            self.ref_(q);
        }
        self.recursive_deref_zdd(f0);
        self.recursive_deref_zdd(g0);

        if q == zero {
            self.zdd_deref_list(&[f1, g1, fd, gd]);
            self.cudd_cache_insert2(CacheOp::CuddZddWeakDiv, f, g, zero);
            self.deref(q);
            return Some(zero);
        }

        if g1 != zero {
            self.recursive_deref_zdd(q);
            let tmp = match self.cudd_zdd_weak_div(f1, g1) {
                Some(x) => x,
                None => {
                    self.zdd_deref_list(&[f1, g1, fd, gd]);
                    return None;
                }
            };
            self.ref_(tmp);
            self.recursive_deref_zdd(f1);
            self.recursive_deref_zdd(g1);
            if q == g {
                q = tmp;
            } else {
                q = match self.cudd_zdd_intersect(q, tmp) {
                    Some(x) => x,
                    None => {
                        self.zdd_deref_list(&[fd, gd]);
                        return None;
                    }
                };
                self.ref_(q);
                self.recursive_deref_zdd(tmp);
            }
        } else {
            self.recursive_deref_zdd(f1);
            self.recursive_deref_zdd(g1);
        }

        if q == zero {
            self.zdd_deref_list(&[fd, gd]);
            self.cudd_cache_insert2(CacheOp::CuddZddWeakDiv, f, g, zero);
            self.deref(q);
            return Some(zero);
        }

        if gd != zero {
            self.recursive_deref_zdd(q);
            let tmp = match self.cudd_zdd_weak_div(fd, gd) {
                Some(x) => x,
                None => {
                    self.zdd_deref_list(&[fd, gd]);
                    return None;
                }
            };
            self.ref_(tmp);
            self.recursive_deref_zdd(fd);
            self.recursive_deref_zdd(gd);
            if q == g {
                q = tmp;
            } else {
                q = match self.cudd_zdd_intersect(q, tmp) {
                    Some(x) => x,
                    None => {
                        self.recursive_deref_zdd(tmp);
                        return None;
                    }
                };
                self.ref_(q);
                self.recursive_deref_zdd(tmp);
            }
        } else {
            self.recursive_deref_zdd(fd);
            self.recursive_deref_zdd(gd);
        }

        self.cudd_cache_insert2(CacheOp::CuddZddWeakDiv, f, g, q);
        self.deref(q);
        Some(q)
    }

    /// Port of `cuddZddWeakDivF`: performs the recursive step of
    /// `Cudd_zddWeakDivF`.
    #[doc(alias = "cuddZddWeakDivF")]
    pub(crate) fn cudd_zdd_weak_div_f(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = self.dd_zero();

        if g == one {
            return Some(f);
        }
        if f == zero || f == one {
            return Some(zero);
        }
        if f == g {
            return Some(one);
        }

        /* Check cache. */
        if let Some(r) = self.cudd_cache_lookup2_zdd(CacheOp::CuddZddWeakDivF, f, g) {
            return Some(r);
        }

        let top_f = self.perm_z[self.index_of(f) as usize];
        let top_g = self.perm_z[self.index_of(g) as usize];
        let vf = top_f >> 1;
        let vg = top_g >> 1;
        let mut v = std::cmp::min(top_f, top_g);

        if v == top_f && vf < vg {
            v = self.index_of(f) as i32;
            let (f1, f0, fd) = self.cudd_zdd_get_cofactors3(f, v)?;
            self.ref_(f1);
            self.ref_(f0);
            self.ref_(fd);

            let pv = self.cudd_zdd_get_pos_var_index(v);
            let nv = self.cudd_zdd_get_neg_var_index(v);

            let term1 = match self.cudd_zdd_weak_div_f(f1, g) {
                Some(x) => x,
                None => {
                    self.zdd_deref_list(&[f1, f0, fd]);
                    return None;
                }
            };
            self.ref_(term1);
            self.recursive_deref_zdd(f1);
            let term0 = match self.cudd_zdd_weak_div_f(f0, g) {
                Some(x) => x,
                None => {
                    self.zdd_deref_list(&[f0, fd, term1]);
                    return None;
                }
            };
            self.ref_(term0);
            self.recursive_deref_zdd(f0);
            let termd = match self.cudd_zdd_weak_div_f(fd, g) {
                Some(x) => x,
                None => {
                    self.zdd_deref_list(&[fd, term1, term0]);
                    return None;
                }
            };
            self.ref_(termd);
            self.recursive_deref_zdd(fd);

            let tmp = match self.cudd_zdd_get_node(nv, term0, termd) {
                /* nv = zi */
                Some(x) => x,
                None => {
                    self.zdd_deref_list(&[term1, term0, termd]);
                    return None;
                }
            };
            self.ref_(tmp);
            self.recursive_deref_zdd(term0);
            self.recursive_deref_zdd(termd);
            let q = match self.cudd_zdd_get_node(pv, term1, tmp) {
                /* pv = yi */
                Some(x) => x,
                None => {
                    self.zdd_deref_list(&[term1, tmp]);
                    return None;
                }
            };
            self.ref_(q);
            self.recursive_deref_zdd(term1);
            self.recursive_deref_zdd(tmp);

            self.cudd_cache_insert2(CacheOp::CuddZddWeakDivF, f, g, q);
            self.deref(q);
            return Some(q);
        }

        if v == top_f {
            v = self.index_of(f) as i32;
        } else {
            v = self.index_of(g) as i32;
        }

        let (f1, f0, fd) = self.cudd_zdd_get_cofactors3(f, v)?;
        self.ref_(f1);
        self.ref_(f0);
        self.ref_(fd);
        let (g1, g0, gd) = match self.cudd_zdd_get_cofactors3(g, v) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, f0, fd]);
                return None;
            }
        };
        self.ref_(g1);
        self.ref_(g0);
        self.ref_(gd);

        let mut q = g;

        if g0 != zero {
            q = match self.cudd_zdd_weak_div_f(f0, g0) {
                Some(x) => x,
                None => {
                    self.zdd_deref_list(&[f1, f0, fd, g1, g0, gd]);
                    return None;
                }
            };
            self.ref_(q);
        } else {
            self.ref_(q);
        }
        self.recursive_deref_zdd(f0);
        self.recursive_deref_zdd(g0);

        if q == zero {
            self.zdd_deref_list(&[f1, g1, fd, gd]);
            self.cudd_cache_insert2(CacheOp::CuddZddWeakDivF, f, g, zero);
            self.deref(q);
            return Some(zero);
        }

        if g1 != zero {
            self.recursive_deref_zdd(q);
            let tmp = match self.cudd_zdd_weak_div_f(f1, g1) {
                Some(x) => x,
                None => {
                    self.zdd_deref_list(&[f1, g1, fd, gd]);
                    return None;
                }
            };
            self.ref_(tmp);
            self.recursive_deref_zdd(f1);
            self.recursive_deref_zdd(g1);
            if q == g {
                q = tmp;
            } else {
                q = match self.cudd_zdd_intersect(q, tmp) {
                    Some(x) => x,
                    None => {
                        self.zdd_deref_list(&[fd, gd]);
                        return None;
                    }
                };
                self.ref_(q);
                self.recursive_deref_zdd(tmp);
            }
        } else {
            self.recursive_deref_zdd(f1);
            self.recursive_deref_zdd(g1);
        }

        if q == zero {
            self.zdd_deref_list(&[fd, gd]);
            self.cudd_cache_insert2(CacheOp::CuddZddWeakDivF, f, g, zero);
            self.deref(q);
            return Some(zero);
        }

        if gd != zero {
            self.recursive_deref_zdd(q);
            let tmp = match self.cudd_zdd_weak_div_f(fd, gd) {
                Some(x) => x,
                None => {
                    self.zdd_deref_list(&[fd, gd]);
                    return None;
                }
            };
            self.ref_(tmp);
            self.recursive_deref_zdd(fd);
            self.recursive_deref_zdd(gd);
            if q == g {
                q = tmp;
            } else {
                q = match self.cudd_zdd_intersect(q, tmp) {
                    Some(x) => x,
                    None => {
                        self.recursive_deref_zdd(tmp);
                        return None;
                    }
                };
                self.ref_(q);
                self.recursive_deref_zdd(tmp);
            }
        } else {
            self.recursive_deref_zdd(fd);
            self.recursive_deref_zdd(gd);
        }

        self.cudd_cache_insert2(CacheOp::CuddZddWeakDivF, f, g, q);
        self.deref(q);
        Some(q)
    }

    /// Port of `cuddZddDivide`: performs the recursive step of
    /// `Cudd_zddDivide`.
    #[doc(alias = "cuddZddDivide")]
    pub(crate) fn cudd_zdd_divide(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        self.zdd_divide_step(f, g, CacheOp::CuddZddDivide)
    }

    /// Port of `cuddZddDivideF`: performs the recursive step of
    /// `Cudd_zddDivideF`.
    #[doc(alias = "cuddZddDivideF")]
    pub(crate) fn cudd_zdd_divide_f(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        self.zdd_divide_step(f, g, CacheOp::CuddZddDivideF)
    }

    /// Body shared by `cuddZddDivide` and `cuddZddDivideF`. The two C
    /// functions are textually identical except for the cache tag and the
    /// recursive calls, which here recurse on the same tag.
    fn zdd_divide_step(&mut self, f: DdNode, g: DdNode, op: CacheOp) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = self.dd_zero();

        if g == one {
            return Some(f);
        }
        if f == zero || f == one {
            return Some(zero);
        }
        if f == g {
            return Some(one);
        }

        /* Check cache. */
        if let Some(r) = self.cudd_cache_lookup2_zdd(op, f, g) {
            return Some(r);
        }

        let v = self.index_of(g) as i32;

        let (f1, f0) = self.cudd_zdd_get_cofactors2(f, v)?;
        self.ref_(f1);
        self.ref_(f0);
        let (g1, g0) = match self.cudd_zdd_get_cofactors2(g, v) {
            /* g1 != zero */
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, f0]);
                return None;
            }
        };
        self.ref_(g1);
        self.ref_(g0);

        let mut r = match self.zdd_divide_step(f1, g1, op) {
            Some(x) => x,
            None => {
                self.zdd_deref_list(&[f1, f0, g1, g0]);
                return None;
            }
        };
        self.ref_(r);

        if r != zero && g0 != zero {
            let tmp = r;
            let q = match self.zdd_divide_step(f0, g0, op) {
                Some(x) => x,
                None => {
                    self.zdd_deref_list(&[f1, f0, g1, g0]);
                    return None;
                }
            };
            self.ref_(q);
            r = match self.cudd_zdd_intersect(r, q) {
                Some(x) => x,
                None => {
                    self.zdd_deref_list(&[f1, f0, g1, g0, q]);
                    return None;
                }
            };
            self.ref_(r);
            self.recursive_deref_zdd(q);
            self.recursive_deref_zdd(tmp);
        }

        self.zdd_deref_list(&[f1, f0, g1, g0]);

        self.cudd_cache_insert2(op, f, g, r);
        self.deref(r);
        Some(r)
    }

    /// Port of `cuddZddGetCofactors3`: computes the three-way decomposition
    /// of f w.r.t. v.
    ///
    /// Computes the three-way decomposition of function f (represented by a
    /// ZDD) with respect to variable v: `f = v*f1 + v'*f0 + fd`. Returns
    /// `(f1, f0, fd)` (unreferenced) if successful; `None` otherwise (C
    /// returns 1 for failure).
    #[doc(alias = "cuddZddGetCofactors3")]
    pub(crate) fn cudd_zdd_get_cofactors3(&mut self, f: DdNode, v: i32) -> Option<(DdNode, DdNode, DdNode)> {
        let zero = self.dd_zero();

        let top = self.perm_z[self.index_of(f) as usize];
        let level = self.perm_z[v as usize];
        let hv = level >> 1;
        let ht = top >> 1;

        let (f1, f0, fd);
        if hv < ht {
            f1 = zero;
            f0 = zero;
            fd = f;
        } else {
            let pv = self.cudd_zdd_get_pos_var_index(v);
            let nv = self.cudd_zdd_get_neg_var_index(v);

            /* not to create intermediate ZDD node */
            let pc;
            let nc;
            if self.cudd_zdd_get_pos_var_level(v) < self.cudd_zdd_get_neg_var_level(v) {
                pc = self.cudd_zdd_subset1(f, pv)?;
                self.ref_(pc);
                nc = match self.cudd_zdd_subset0(f, pv) {
                    Some(x) => x,
                    None => {
                        self.recursive_deref_zdd(pc);
                        return None;
                    }
                };
                self.ref_(nc);

                f1 = match self.cudd_zdd_subset0(pc, nv) {
                    Some(x) => x,
                    None => {
                        self.zdd_deref_list(&[pc, nc]);
                        return None;
                    }
                };
                self.ref_(f1);
                f0 = match self.cudd_zdd_subset1(nc, nv) {
                    Some(x) => x,
                    None => {
                        self.zdd_deref_list(&[pc, nc, f1]);
                        return None;
                    }
                };
                self.ref_(f0);

                fd = match self.cudd_zdd_subset0(nc, nv) {
                    Some(x) => x,
                    None => {
                        self.zdd_deref_list(&[pc, nc, f1, f0]);
                        return None;
                    }
                };
                self.ref_(fd);
            } else {
                pc = self.cudd_zdd_subset1(f, nv)?;
                self.ref_(pc);
                nc = match self.cudd_zdd_subset0(f, nv) {
                    Some(x) => x,
                    None => {
                        self.recursive_deref_zdd(pc);
                        return None;
                    }
                };
                self.ref_(nc);

                f0 = match self.cudd_zdd_subset0(pc, pv) {
                    Some(x) => x,
                    None => {
                        self.zdd_deref_list(&[pc, nc]);
                        return None;
                    }
                };
                self.ref_(f0);
                f1 = match self.cudd_zdd_subset1(nc, pv) {
                    Some(x) => x,
                    None => {
                        self.zdd_deref_list(&[pc, nc, f0]);
                        return None;
                    }
                };
                self.ref_(f1);

                fd = match self.cudd_zdd_subset0(nc, pv) {
                    Some(x) => x,
                    None => {
                        self.zdd_deref_list(&[pc, nc, f1, f0]);
                        return None;
                    }
                };
                self.ref_(fd);
            }

            self.recursive_deref_zdd(pc);
            self.recursive_deref_zdd(nc);
            self.deref(f1);
            self.deref(f0);
            self.deref(fd);
        }
        Some((f1, f0, fd))
    }

    /// Port of `cuddZddGetCofactors2`: computes the two-way decomposition of
    /// f w.r.t. v: `f = v*f1 + v'*f0`. Returns `(f1, f0)` (unreferenced) if
    /// successful; `None` otherwise.
    ///
    /// Deviation (C bug fix): C does not reference `*f1` while it computes
    /// `*f0`. When `*f1` is a new node (reference count 0) and the second
    /// subset reaches the same node, `cuddUniqueInterZdd` "reclaims" it as if
    /// it were dead, and the dead counts become wrong: `Cudd_DebugCheck`
    /// reports "wrong number of dead nodes in ZDD" and the next garbage
    /// collection aborts ("dead count != deleted"). Reproduced with the C
    /// library on `Cudd_zddDivide`. Here `*f1` is referenced across the
    /// second call (as `cuddZddGetCofactors3` does), which also makes the
    /// error path's `Cudd_RecursiveDerefZdd(*f1)` correct.
    #[doc(alias = "cuddZddGetCofactors2")]
    pub(crate) fn cudd_zdd_get_cofactors2(&mut self, f: DdNode, v: i32) -> Option<(DdNode, DdNode)> {
        let f1 = self.cudd_zdd_subset1(f, v)?;
        self.cudd_ref(f1); /* not in C, see above */
        let f0 = match self.cudd_zdd_subset0(f, v) {
            Some(x) => x,
            None => {
                self.recursive_deref_zdd(f1);
                return None;
            }
        };
        self.cudd_deref(f1); /* not in C, see above */
        Some((f1, f0))
    }

    /// Port of `cuddZddComplement`: computes a complement of a ZDD node.
    ///
    /// Computes the complement of a ZDD node. So far, since we couldn't find
    /// a direct way to get the complement of a ZDD cover, we first convert a
    /// ZDD cover to a BDD, then make the complement of the ZDD cover from the
    /// complement of the BDD node by using ISOP.
    #[doc(alias = "cuddZddComplement")]
    pub(crate) fn cudd_zdd_complement(&mut self, node: DdNode) -> Option<DdNode> {
        /* Check cache */
        if let Some(zdd_i) = self.cudd_cache_lookup1_zdd(CacheOp::CuddZddComplement, node) {
            return Some(zdd_i);
        }

        let b = self.cudd_make_bdd_from_zdd_cover(node)?;
        self.cudd_ref(b);
        let (isop, zdd_i) = match self.cudd_zdd_isop(b.not(), b.not()) {
            Some(x) => x,
            None => {
                self.recursive_deref(b);
                return None;
            }
        };
        self.cudd_ref(isop);
        self.cudd_ref(zdd_i);
        self.recursive_deref(b);
        self.recursive_deref(isop);

        self.cudd_cache_insert1(CacheOp::CuddZddComplement, node, zdd_i);
        self.cudd_deref(zdd_i);
        Some(zdd_i)
    }

    /// Port of `cuddZddGetPosVarIndex`: returns the index of positive ZDD
    /// variable.
    #[doc(alias = "cuddZddGetPosVarIndex")]
    pub(crate) fn cudd_zdd_get_pos_var_index(&self, index: i32) -> i32 {
        index & !0x1
    }

    /// Port of `cuddZddGetNegVarIndex`: returns the index of negative ZDD
    /// variable.
    #[doc(alias = "cuddZddGetNegVarIndex")]
    pub(crate) fn cudd_zdd_get_neg_var_index(&self, index: i32) -> i32 {
        index | 0x1
    }

    /// Port of `cuddZddGetPosVarLevel`: returns the level of positive ZDD
    /// variable.
    #[doc(alias = "cuddZddGetPosVarLevel")]
    pub(crate) fn cudd_zdd_get_pos_var_level(&self, index: i32) -> i32 {
        let pv = self.cudd_zdd_get_pos_var_index(index);
        self.perm_z[pv as usize]
    }

    /// Port of `cuddZddGetNegVarLevel`: returns the level of negative ZDD
    /// variable.
    #[doc(alias = "cuddZddGetNegVarLevel")]
    pub(crate) fn cudd_zdd_get_neg_var_level(&self, index: i32) -> i32 {
        let nv = self.cudd_zdd_get_neg_var_index(index);
        self.perm_z[nv as usize]
    }
}
