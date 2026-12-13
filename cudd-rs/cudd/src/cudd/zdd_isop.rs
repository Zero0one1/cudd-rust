//! Functions to find irredundant SOP covers as ZDDs from BDDs (port of
//! `cuddZddIsop.c`).

use super::cache::CacheOp;
use super::cudd_int::*;

impl DdManager {
    /*-----------------------------------------------------------------------*/
    /* Definition of exported functions                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `Cudd_zddIsop`: computes an ISOP in ZDD form from BDDs.
    ///
    /// The two BDDs L and U represent the lower bound and the upper bound,
    /// respectively, of the function. The ISOP uses two ZDD variables for
    /// each BDD variable: 2i for the positive literal and 2i+1 for the
    /// negative literal (see `Cudd_zddVarsFromBddVars` with multiplicity 2).
    /// Returns `(bdd, zdd_I)`: the BDD of the function computed by the cover
    /// and the ZDD cover (`*zdd_I` in C), or `None` on failure. Dynamic
    /// reordering of ZDDs is disabled during the computation.
    #[doc(alias = "Cudd_zddIsop")]
    pub fn zdd_isop(&mut self, l: DdNode, u: DdNode) -> Option<(DdNode, DdNode)> {
        let auto_dyn_z = self.auto_dyn_z;

        self.auto_dyn_z = 0;

        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_zdd_isop(l, u);
            if self.reordered != 1 {
                break;
            }
        }
        self.auto_dyn_z = auto_dyn_z;
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddIsop`: computes a BDD in the interval between L and
    /// U with a simple sum-of-product cover.
    ///
    /// This function is the same as `Cudd_zddIsop`, but it only returns a
    /// BDD for ISOP. Returns `None` if unsuccessful.
    #[doc(alias = "Cudd_bddIsop")]
    pub fn bdd_isop(&mut self, l: DdNode, u: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_isop(l, u);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_MakeBddFromZddCover`: converts a ZDD cover to a BDD.
    ///
    /// The ZDD cover uses two ZDD variables per BDD variable (see
    /// `Cudd_zddIsop`). Returns `None` on failure.
    #[doc(alias = "Cudd_MakeBddFromZddCover")]
    pub fn make_bdd_from_zdd_cover(&mut self, node: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_make_bdd_from_zdd_cover(node);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /*-----------------------------------------------------------------------*/
    /* Definition of internal functions                                      */
    /*-----------------------------------------------------------------------*/

    /// Cofactors of the ISOP recursion: `(index, Lv, Lnv, Uv, Unv)`, the
    /// "Compute cofactors" block shared verbatim by `cuddZddIsop` and
    /// `cuddBddIsop`.
    fn isop_cofactors(&self, l: DdNode, u: DdNode) -> (u32, DdNode, DdNode, DdNode, DdNode) {
        let top_l = self.perm[self.index_of(l) as usize];
        let top_u = self.perm[self.index_of(u) as usize];
        let v = std::cmp::min(top_l, top_u);

        /* Compute cofactors. */
        let index;
        let (mut lv, mut lnv);
        if top_l == v {
            index = self.index_of(l);
            lv = self.cudd_t(l.regular());
            lnv = self.cudd_e(l.regular());
            if l.is_complement() {
                lv = lv.not();
                lnv = lnv.not();
            }
        } else {
            index = self.index_of(u);
            lv = l;
            lnv = l;
        }

        let (mut uv, mut unv);
        if top_u == v {
            uv = self.cudd_t(u.regular());
            unv = self.cudd_e(u.regular());
            if u.is_complement() {
                uv = uv.not();
                unv = unv.not();
            }
        } else {
            uv = u;
            unv = u;
        }
        (index, lv, lnv, uv, unv)
    }

    /// `Cudd_RecursiveDeref` on each node of a list, in order.
    #[inline]
    fn bdd_deref_list(&mut self, list: &[DdNode]) {
        for &n in list {
            self.recursive_deref(n);
        }
    }

    /// Port of `cuddZddIsop`: performs the recursive step of `Cudd_zddIsop`.
    ///
    /// Returns `(bdd, zdd_I)`. As in C, `U < L` (`U == 0` or `L == 1` at a
    /// terminal) is a fatal error: C prints a message and calls `exit(1)`;
    /// this port prints the same message and panics.
    #[doc(alias = "cuddZddIsop")]
    pub(crate) fn cudd_zdd_isop(&mut self, l: DdNode, u: DdNode) -> Option<(DdNode, DdNode)> {
        let one = self.dd_one();
        let zero = one.not();
        let zdd_one = self.dd_one();
        let zdd_zero = self.dd_zero();

        if l == zero {
            return Some((zero, zdd_zero));
        }
        if u == one {
            return Some((one, zdd_one));
        }

        if u == zero || l == one {
            print!("*** ERROR : illegal condition for ISOP (U < L).\n");
            panic!("*** ERROR : illegal condition for ISOP (U < L).");
        }

        /* Check the cache. We store two results for each recursive call.
        ** One is the BDD, and the other is the ZDD. Both are needed.
        ** Hence we need a double hit in the cache to terminate the
        ** recursion. Clearly, collisions may evict only one of the two
        ** results. */
        let cache_op = CacheOp::CuddZddIsop;
        if let Some(r) = self.cudd_cache_lookup2(CacheOp::CuddBddIsop, l, u) {
            if let Some(zdd_i) = self.cudd_cache_lookup2_zdd(cache_op, l, u) {
                return Some((r, zdd_i));
            } else {
                /* The BDD result may have been dead. In that case
                ** cuddCacheLookup2 would have called cuddReclaim,
                ** whose effects we now have to undo. */
                self.cudd_ref(r);
                self.recursive_deref(r);
            }
        }

        let (index, lv, lnv, uv, unv) = self.isop_cofactors(l, u);

        let lsub0 = self.cudd_bdd_and_recur(lnv, uv.not())?;
        self.ref_(lsub0);
        let usub0 = unv;
        let lsub1 = match self.cudd_bdd_and_recur(lv, unv.not()) {
            Some(x) => x,
            None => {
                self.recursive_deref(lsub0);
                return None;
            }
        };
        self.ref_(lsub1);
        let usub1 = uv;

        let (isub0, zdd_isub0) = match self.cudd_zdd_isop(lsub0, usub0) {
            Some(x) => x,
            None => {
                self.bdd_deref_list(&[lsub0, lsub1]);
                return None;
            }
        };
        self.ref_(isub0);
        self.ref_(zdd_isub0);
        let (isub1, zdd_isub1) = match self.cudd_zdd_isop(lsub1, usub1) {
            Some(x) => x,
            None => {
                self.bdd_deref_list(&[lsub0, lsub1, isub0]);
                self.recursive_deref_zdd(zdd_isub0);
                return None;
            }
        };
        self.ref_(isub1);
        self.ref_(zdd_isub1);
        self.bdd_deref_list(&[lsub0, lsub1]);

        let lsuper0 = match self.cudd_bdd_and_recur(lnv, isub0.not()) {
            Some(x) => x,
            None => {
                self.recursive_deref(isub0);
                self.recursive_deref_zdd(zdd_isub0);
                self.recursive_deref(isub1);
                self.recursive_deref_zdd(zdd_isub1);
                return None;
            }
        };
        self.ref_(lsuper0);
        let lsuper1 = match self.cudd_bdd_and_recur(lv, isub1.not()) {
            Some(x) => x,
            None => {
                self.recursive_deref(isub0);
                self.recursive_deref_zdd(zdd_isub0);
                self.recursive_deref(isub1);
                self.recursive_deref_zdd(zdd_isub1);
                self.recursive_deref(lsuper0);
                return None;
            }
        };
        self.ref_(lsuper1);
        let usuper0 = unv;
        let usuper1 = uv;

        /* Ld = Lsuper0 + Lsuper1 */
        let ld = match self.cudd_bdd_and_recur(lsuper0.not(), lsuper1.not()) {
            Some(x) => x,
            None => {
                self.recursive_deref(isub0);
                self.recursive_deref_zdd(zdd_isub0);
                self.recursive_deref(isub1);
                self.recursive_deref_zdd(zdd_isub1);
                self.bdd_deref_list(&[lsuper0, lsuper1]);
                return None;
            }
        };
        let ld = ld.not();
        self.ref_(ld);
        /* Ud = Usuper0 * Usuper1 */
        let ud = match self.cudd_bdd_and_recur(usuper0, usuper1) {
            Some(x) => x,
            None => {
                self.recursive_deref(isub0);
                self.recursive_deref_zdd(zdd_isub0);
                self.recursive_deref(isub1);
                self.recursive_deref_zdd(zdd_isub1);
                self.bdd_deref_list(&[lsuper0, lsuper1, ld]);
                return None;
            }
        };
        self.ref_(ud);
        self.bdd_deref_list(&[lsuper0, lsuper1]);

        let (id, zdd_id) = match self.cudd_zdd_isop(ld, ud) {
            Some(x) => x,
            None => {
                self.recursive_deref(isub0);
                self.recursive_deref_zdd(zdd_isub0);
                self.recursive_deref(isub1);
                self.recursive_deref_zdd(zdd_isub1);
                self.bdd_deref_list(&[ld, ud]);
                return None;
            }
        };
        self.ref_(id);
        self.ref_(zdd_id);
        self.bdd_deref_list(&[ld, ud]);

        let x = match self.cudd_unique_inter(index as i32, one, zero) {
            Some(x) => x,
            None => {
                self.recursive_deref(isub0);
                self.recursive_deref_zdd(zdd_isub0);
                self.recursive_deref(isub1);
                self.recursive_deref_zdd(zdd_isub1);
                self.recursive_deref(id);
                self.recursive_deref_zdd(zdd_id);
                return None;
            }
        };
        self.ref_(x);
        /* term0 = x * Isub0 */
        let term0 = match self.cudd_bdd_and_recur(x.not(), isub0) {
            Some(t) => t,
            None => {
                self.recursive_deref(isub0);
                self.recursive_deref_zdd(zdd_isub0);
                self.recursive_deref(isub1);
                self.recursive_deref_zdd(zdd_isub1);
                self.recursive_deref(id);
                self.recursive_deref_zdd(zdd_id);
                self.recursive_deref(x);
                return None;
            }
        };
        self.ref_(term0);
        self.recursive_deref(isub0);
        /* term1 = x * Isub1 */
        let term1 = match self.cudd_bdd_and_recur(x, isub1) {
            Some(t) => t,
            None => {
                self.recursive_deref_zdd(zdd_isub0);
                self.recursive_deref(isub1);
                self.recursive_deref_zdd(zdd_isub1);
                self.recursive_deref(id);
                self.recursive_deref_zdd(zdd_id);
                self.bdd_deref_list(&[x, term0]);
                return None;
            }
        };
        self.ref_(term1);
        self.bdd_deref_list(&[x, isub1]);
        /* sum = term0 + term1 */
        let sum = match self.cudd_bdd_and_recur(term0.not(), term1.not()) {
            Some(s) => s,
            None => {
                self.recursive_deref_zdd(zdd_isub0);
                self.recursive_deref_zdd(zdd_isub1);
                self.recursive_deref(id);
                self.recursive_deref_zdd(zdd_id);
                self.bdd_deref_list(&[term0, term1]);
                return None;
            }
        };
        let sum = sum.not();
        self.ref_(sum);
        self.bdd_deref_list(&[term0, term1]);
        /* r = sum + Id */
        let r = match self.cudd_bdd_and_recur(sum.not(), id.not()) {
            Some(r) => r.not(),
            None => {
                self.recursive_deref_zdd(zdd_isub0);
                self.recursive_deref_zdd(zdd_isub1);
                self.recursive_deref(id);
                self.recursive_deref_zdd(zdd_id);
                self.recursive_deref(sum);
                return None;
            }
        };
        self.ref_(r);
        self.bdd_deref_list(&[sum, id]);

        let z = if zdd_isub0 != zdd_zero {
            match self.cudd_zdd_get_node_ivo(index as i32 * 2 + 1, zdd_isub0, zdd_id) {
                Some(z) => z,
                None => {
                    self.zdd_deref_list(&[zdd_isub0, zdd_isub1, zdd_id]);
                    self.recursive_deref(r);
                    return None;
                }
            }
        } else {
            zdd_id
        };
        self.ref_(z);
        let y = if zdd_isub1 != zdd_zero {
            match self.cudd_zdd_get_node_ivo(index as i32 * 2, zdd_isub1, z) {
                Some(y) => y,
                None => {
                    self.zdd_deref_list(&[zdd_isub0, zdd_isub1, zdd_id]);
                    self.recursive_deref(r);
                    self.recursive_deref_zdd(z);
                    return None;
                }
            }
        } else {
            z
        };
        self.ref_(y);

        self.zdd_deref_list(&[zdd_isub0, zdd_isub1, zdd_id, z]);

        self.cudd_cache_insert2(CacheOp::CuddBddIsop, l, u, r);
        self.cudd_cache_insert2(cache_op, l, u, y);

        self.deref(r);
        self.deref(y);
        Some((r, y))
    }

    /// Port of `cuddBddIsop`: performs the recursive step of `Cudd_bddIsop`.
    #[doc(alias = "cuddBddIsop")]
    pub(crate) fn cudd_bdd_isop(&mut self, l: DdNode, u: DdNode) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = one.not();

        if l == zero {
            return Some(zero);
        }
        if u == one {
            return Some(one);
        }

        /* Check cache */
        if let Some(r) = self.cudd_cache_lookup2(CacheOp::CuddBddIsop, l, u) {
            return Some(r);
        }

        let (index, lv, lnv, uv, unv) = self.isop_cofactors(l, u);

        let lsub0 = self.cudd_bdd_and_recur(lnv, uv.not())?;
        self.ref_(lsub0);
        let usub0 = unv;
        let lsub1 = match self.cudd_bdd_and_recur(lv, unv.not()) {
            Some(x) => x,
            None => {
                self.recursive_deref(lsub0);
                return None;
            }
        };
        self.ref_(lsub1);
        let usub1 = uv;

        let isub0 = match self.cudd_bdd_isop(lsub0, usub0) {
            Some(x) => x,
            None => {
                self.bdd_deref_list(&[lsub0, lsub1]);
                return None;
            }
        };
        self.ref_(isub0);
        let isub1 = match self.cudd_bdd_isop(lsub1, usub1) {
            Some(x) => x,
            None => {
                self.bdd_deref_list(&[lsub0, lsub1, isub0]);
                return None;
            }
        };
        self.ref_(isub1);
        self.bdd_deref_list(&[lsub0, lsub1]);

        let lsuper0 = match self.cudd_bdd_and_recur(lnv, isub0.not()) {
            Some(x) => x,
            None => {
                self.bdd_deref_list(&[isub0, isub1]);
                return None;
            }
        };
        self.ref_(lsuper0);
        let lsuper1 = match self.cudd_bdd_and_recur(lv, isub1.not()) {
            Some(x) => x,
            None => {
                self.bdd_deref_list(&[isub0, isub1, lsuper0]);
                return None;
            }
        };
        self.ref_(lsuper1);
        let usuper0 = unv;
        let usuper1 = uv;

        /* Ld = Lsuper0 + Lsuper1 */
        let ld = match self.cudd_bdd_and_recur(lsuper0.not(), lsuper1.not()) {
            Some(x) => x.not(),
            None => {
                self.bdd_deref_list(&[isub0, isub1, lsuper0, lsuper1]);
                return None;
            }
        };
        self.ref_(ld);
        let ud = match self.cudd_bdd_and_recur(usuper0, usuper1) {
            Some(x) => x,
            None => {
                self.bdd_deref_list(&[isub0, isub1, lsuper0, lsuper1, ld]);
                return None;
            }
        };
        self.ref_(ud);
        self.bdd_deref_list(&[lsuper0, lsuper1]);

        let id = match self.cudd_bdd_isop(ld, ud) {
            Some(x) => x,
            None => {
                self.bdd_deref_list(&[isub0, isub1, ld, ud]);
                return None;
            }
        };
        self.ref_(id);
        self.bdd_deref_list(&[ld, ud]);

        let x = match self.cudd_unique_inter(index as i32, one, zero) {
            Some(x) => x,
            None => {
                self.bdd_deref_list(&[isub0, isub1, id]);
                return None;
            }
        };
        self.ref_(x);
        let term0 = match self.cudd_bdd_and_recur(x.not(), isub0) {
            Some(t) => t,
            None => {
                self.bdd_deref_list(&[isub0, isub1, id, x]);
                return None;
            }
        };
        self.ref_(term0);
        self.recursive_deref(isub0);
        let term1 = match self.cudd_bdd_and_recur(x, isub1) {
            Some(t) => t,
            None => {
                self.bdd_deref_list(&[isub1, id, x, term0]);
                return None;
            }
        };
        self.ref_(term1);
        self.bdd_deref_list(&[x, isub1]);
        /* sum = term0 + term1 */
        let sum = match self.cudd_bdd_and_recur(term0.not(), term1.not()) {
            Some(s) => s.not(),
            None => {
                self.bdd_deref_list(&[id, term0, term1]);
                return None;
            }
        };
        self.ref_(sum);
        self.bdd_deref_list(&[term0, term1]);
        /* r = sum + Id */
        let r = match self.cudd_bdd_and_recur(sum.not(), id.not()) {
            Some(r) => r.not(),
            None => {
                self.bdd_deref_list(&[id, sum]);
                return None;
            }
        };
        self.ref_(r);
        self.bdd_deref_list(&[sum, id]);

        self.cudd_cache_insert2(CacheOp::CuddBddIsop, l, u, r);

        self.deref(r);
        Some(r)
    }

    /// Port of `cuddMakeBddFromZddCover`: converts a ZDD cover to a BDD.
    ///
    /// If the variable orders of the BDD and the ZDD are consistent (ZDD
    /// variables 2i and 2i+1 adjacent and corresponding to BDD variable i),
    /// the BDD is built bottom-up with `cuddUniqueInterIVO`.
    #[doc(alias = "cuddMakeBddFromZddCover")]
    pub(crate) fn cudd_make_bdd_from_zdd_cover(&mut self, node: DdNode) -> Option<DdNode> {
        if node == self.one {
            return Some(self.one);
        }
        if node == self.zero {
            return Some(self.one.not());
        }

        /* Check cache */
        if let Some(new) = self.cudd_cache_lookup1(CacheOp::CuddMakeBddFromZddCover, node) {
            return Some(new);
        }

        let v = self.index_of(node); /* either yi or zi */
        let (f1, f0, fd) = self.cudd_zdd_get_cofactors3(node, v as i32)?;
        self.ref_(f1);
        self.ref_(f0);
        self.ref_(fd);

        let b1 = match self.cudd_make_bdd_from_zdd_cover(f1) {
            Some(b) => b,
            None => {
                self.zdd_deref_list(&[f1, f0, fd]);
                return None;
            }
        };
        self.ref_(b1);
        let b0 = match self.cudd_make_bdd_from_zdd_cover(f0) {
            Some(b) => b,
            None => {
                self.zdd_deref_list(&[f1, f0, fd]);
                self.recursive_deref(b1);
                return None;
            }
        };
        self.ref_(b0);
        self.recursive_deref_zdd(f1);
        self.recursive_deref_zdd(f0);
        let (t, e);
        if fd != self.zero {
            let bd = match self.cudd_make_bdd_from_zdd_cover(fd) {
                Some(b) => b,
                None => {
                    self.recursive_deref_zdd(fd);
                    self.bdd_deref_list(&[b1, b0]);
                    return None;
                }
            };
            self.ref_(bd);
            self.recursive_deref_zdd(fd);

            t = match self.cudd_bdd_and_recur(b1.not(), bd.not()) {
                Some(t) => t.not(),
                None => {
                    self.bdd_deref_list(&[b1, b0, bd]);
                    return None;
                }
            };
            self.ref_(t);
            self.recursive_deref(b1);
            e = match self.cudd_bdd_and_recur(b0.not(), bd.not()) {
                Some(e) => e.not(),
                None => {
                    self.bdd_deref_list(&[b0, bd, t]);
                    return None;
                }
            };
            self.ref_(e);
            self.bdd_deref_list(&[b0, bd]);
        } else {
            self.recursive_deref_zdd(fd);
            t = b1;
            e = b0;
        }

        let new = if t.is_complement() {
            match self.cudd_unique_inter_ivo((v / 2) as i32, t.not(), e.not()) {
                Some(n) => n.not(),
                None => {
                    self.bdd_deref_list(&[t, e]);
                    return None;
                }
            }
        } else {
            match self.cudd_unique_inter_ivo((v / 2) as i32, t, e) {
                Some(n) => n,
                None => {
                    self.bdd_deref_list(&[t, e]);
                    return None;
                }
            }
        };
        self.ref_(new);
        self.bdd_deref_list(&[t, e]);

        self.cudd_cache_insert1(CacheOp::CuddMakeBddFromZddCover, node, new);
        self.deref(new);
        Some(new)
    }
}
