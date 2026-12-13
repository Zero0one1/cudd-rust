//! Functions that translate BDDs to ZDDs and back (port of
//! `cuddZddPort.c`).

use super::cache::CacheOp;
use super::cudd_int::*;

impl DdManager {
    /*-----------------------------------------------------------------------*/
    /* Definition of exported functions                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `Cudd_zddPortFromBdd`: converts a BDD into a ZDD.
    ///
    /// This function assumes that there is a one-to-one correspondence
    /// between the BDD variables and the ZDD variables, and that the
    /// variable order is the same for both types of variables. These
    /// conditions are established if the ZDD variables are created by one
    /// call to `Cudd_zddVarsFromBddVars` with multiplicity = 1. Returns
    /// `None` in case of failure.
    #[doc(alias = "Cudd_zddPortFromBdd")]
    pub fn zdd_port_from_bdd(&mut self, b: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.zdd_port_from_bdd_step(b, 0);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_zddPortToBdd`: converts a ZDD into a BDD.
    ///
    /// Returns `None` in case of failure.
    #[doc(alias = "Cudd_zddPortToBdd")]
    pub fn zdd_port_to_bdd(&mut self, f: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.zdd_port_to_bdd_step(f, 0);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /*-----------------------------------------------------------------------*/
    /* Definition of static functions                                        */
    /*-----------------------------------------------------------------------*/

    /// Port of `zddPortFromBddStep`: performs the recursive step of
    /// `Cudd_zddPortFromBdd`.
    #[doc(alias = "zddPortFromBddStep")]
    fn zdd_port_from_bdd_step(&mut self, b: DdNode, expected: i32) -> Option<DdNode> {
        /* Terminal cases. */
        if b == self.dd_one().not() {
            return Some(self.dd_zero());
        }
        if b == self.dd_one() {
            if expected >= self.size_z {
                return Some(self.dd_one());
            } else {
                return Some(self.univ.as_ref().unwrap()[expected as usize]);
            }
        }

        let breg = b.regular();

        /* Computed table look-up. */
        if let Some(mut res) = self.cudd_cache_lookup1_zdd(CacheOp::ZddPortFromBdd, b) {
            let mut level = self.cudd_i(self.index_of(breg));
            /* Adding DC vars. */
            if expected < level {
                /* Add suppressed variables. */
                self.cudd_ref(res);
                level -= 1;
                while level >= expected {
                    let prev_zdd = res;
                    let id = self.invperm[level as usize];
                    res = match self.cudd_zdd_get_node(id, prev_zdd, prev_zdd) {
                        Some(r) => r,
                        None => {
                            self.recursive_deref_zdd(prev_zdd);
                            return None;
                        }
                    };
                    self.cudd_ref(res);
                    self.recursive_deref_zdd(prev_zdd);
                    level -= 1;
                }
                self.cudd_deref(res);
            }
            return Some(res);
        } /* end of cache look-up */

        let (bt, be) = if b.is_complement() {
            (self.cudd_t(breg).not(), self.cudd_e(breg).not())
        } else {
            (self.cudd_t(breg), self.cudd_e(breg))
        };

        let mut id = self.index_of(breg) as i32;
        let mut level = self.cudd_i(id as u32);
        let t = self.zdd_port_from_bdd_step(bt, level + 1)?;
        self.cudd_ref(t);
        let e = match self.zdd_port_from_bdd_step(be, level + 1) {
            Some(e) => e,
            None => {
                self.recursive_deref_zdd(t);
                return None;
            }
        };
        self.cudd_ref(e);
        let mut res = match self.cudd_zdd_get_node(id, t, e) {
            Some(r) => r,
            None => {
                self.recursive_deref_zdd(t);
                self.recursive_deref_zdd(e);
                return None;
            }
        };
        self.cudd_ref(res);
        self.recursive_deref_zdd(t);
        self.recursive_deref_zdd(e);

        self.cudd_cache_insert1(CacheOp::ZddPortFromBdd, b, res);

        level -= 1;
        while level >= expected {
            let prev_zdd = res;
            id = self.invperm[level as usize];
            res = match self.cudd_zdd_get_node(id, prev_zdd, prev_zdd) {
                Some(r) => r,
                None => {
                    self.recursive_deref_zdd(prev_zdd);
                    return None;
                }
            };
            self.cudd_ref(res);
            self.recursive_deref_zdd(prev_zdd);
            level -= 1;
        }

        self.cudd_deref(res);
        Some(res)
    }

    /// Port of `zddPortToBddStep`: performs the recursive step of
    /// `Cudd_zddPortToBdd`.
    #[doc(alias = "zddPortToBddStep")]
    fn zdd_port_to_bdd_step(&mut self, f: DdNode, depth: i32) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = self.dd_zero();
        if f == zero {
            return Some(one.not());
        }

        if depth == self.size_z {
            return Some(one);
        }

        let index = self.invperm_z[depth as usize];
        let level = self.cudd_iz(self.index_of(f));
        let var = self.cudd_unique_inter(index, one, one.not())?;
        self.cudd_ref(var);

        if level > depth {
            let e = match self.zdd_port_to_bdd_step(f, depth + 1) {
                Some(e) => e,
                None => {
                    self.recursive_deref(var);
                    return None;
                }
            };
            self.cudd_ref(e);
            let res = match self.cudd_bdd_ite_recur(var, one.not(), e) {
                Some(r) => r,
                None => {
                    self.recursive_deref(var);
                    self.recursive_deref(e);
                    return None;
                }
            };
            self.cudd_ref(res);
            self.recursive_deref(var);
            self.recursive_deref(e);
            self.cudd_deref(res);
            return Some(res);
        }

        if let Some(res) = self.cudd_cache_lookup1(CacheOp::ZddPortToBdd, f) {
            self.recursive_deref(var);
            return Some(res);
        }

        let ft = self.cudd_t(f);
        let t = match self.zdd_port_to_bdd_step(ft, depth + 1) {
            Some(t) => t,
            None => {
                self.recursive_deref(var);
                return None;
            }
        };
        self.cudd_ref(t);
        let fe = self.cudd_e(f);
        let e = match self.zdd_port_to_bdd_step(fe, depth + 1) {
            Some(e) => e,
            None => {
                self.recursive_deref(var);
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);
        let res = match self.cudd_bdd_ite_recur(var, t, e) {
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
        self.cudd_deref(res);

        self.cudd_cache_insert1(CacheOp::ZddPortToBdd, f, res);

        Some(res)
    }
}
