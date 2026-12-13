//! Functions for BDD decomposition (port of `cuddDecomp.c`).
//!
//! The public functions return `(count, factors)`: `count` is C's return
//! value (2 if successful, 1 if no meaningful decomposition was found, 0 on
//! failure) and `factors` holds the `count` referenced factors (C's
//! malloc'ed array).
//!
//! C allocates `Conjuncts` structs on the heap and marks the ones that are
//! not stored in the cache table by tagging the pointer
//! (`FactorsComplement`, `FactorsNotStored`, `FactorsUncomplement`). A stored
//! struct is never modified, so here a `Conjuncts` is a plain value and
//! `BuildConjuncts` returns it with a "not stored" flag. The `st_table`s are
//! the ported [`StTable`]; their iteration order only matters for freeing
//! (dereferencing is order-independent) and for a maximum, so it does not
//! affect results.

use std::io::Write;

use super::cudd_h::*;
use super::cudd_int::*;
use crate::st::StTable;

const DEPTH: i32 = 5;
#[allow(dead_code)]
const THRESHOLD: i32 = 10;
const NONE: i32 = 0;
const PAIR_ST: i32 = 1;
const PAIR_CR: i32 = 2;
const G_ST: i32 = 3;
const G_CR: i32 = 4;
const H_ST: i32 = 5;
const H_CR: i32 = 6;
const BOTH_G: i32 = 7;
const BOTH_H: i32 = 8;

/// Port of `Conjuncts`: a pair of conjoined BDDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Conjuncts {
    g: DdNode,
    h: DdNode,
}

/// Port of `NodeStat`: stats for one node.
#[derive(Clone, Copy, Debug)]
struct NodeStat {
    distance: i32,
    local_ref: i32,
}

/// Result of `BuildConjuncts`: the factors and C's `FactorsNotStored` tag.
#[doc(alias = "FactorsNotStored")]
#[doc(alias = "FactorsComplement")]
#[doc(alias = "FactorsUncomplement")]
type TaggedFactors = (Conjuncts, bool);

/// The tables of `cuddConjunctsAux`.
struct DecompTables {
    /// regular node -> index in `stats`
    distance_table: StTable<DdNode, usize>,
    stats: Vec<NodeStat>,
    cache_table: StTable<DdNode, Conjuncts>,
    gh_table: StTable<DdNode, i32>,
    minterm_table: StTable<DdNode, f64>,
}

/// `st_lookup_int`: returns the value if found.
fn st_lookup_int(t: &StTable<DdNode, i32>, k: DdNode) -> Option<i32> {
    t.lookup(&k).copied()
}

impl DdManager {
    /// Port of `Cudd_bddApproxConjDecomp`: performs two-way conjunctive
    /// decomposition of a BDD.
    ///
    /// This procedure owes its name to the use of supersetting to obtain an
    /// initial factor of the given function. The conjuncts produced by this
    /// procedure tend to be imbalanced. Returns `(2, [g, h])` if successful,
    /// `(1, [f])` if no meaningful decomposition was found, `(0, [])`
    /// otherwise. The factors are referenced.
    #[doc(alias = "Cudd_bddApproxConjDecomp")]
    pub fn bdd_approx_conj_decomp(&mut self, f: DdNode) -> (i32, Vec<DdNode>) {
        let nvars = self.support_size(f);

        /* Find a tentative first factor by overapproximation and minimization. */
        let superset1 = match self.remap_over_approx(f, nvars, 0, 1.0) {
            Some(s) => s,
            None => return (0, Vec::new()),
        };
        self.cudd_ref(superset1);
        let superset2 = match self.bdd_squeeze(f, superset1) {
            Some(s) => s,
            None => {
                self.recursive_deref(superset1);
                return (0, Vec::new());
            }
        };
        self.cudd_ref(superset2);
        self.recursive_deref(superset1);

        /* Compute the second factor by minimization. */
        let hlocal = match self.bdd_li_compaction(f, superset2) {
            Some(h) => h,
            None => {
                self.recursive_deref(superset2);
                return (0, Vec::new());
            }
        };
        self.cudd_ref(hlocal);

        /* Refine the first factor by minimization. If h turns out to be f, this
        ** step guarantees that g will be 1. */
        let glocal = match self.bdd_li_compaction(superset2, hlocal) {
            Some(g) => g,
            None => {
                self.recursive_deref(superset2);
                self.recursive_deref(hlocal);
                return (0, Vec::new());
            }
        };
        self.cudd_ref(glocal);
        self.recursive_deref(superset2);

        self.decomp_result(glocal, hlocal)
    }

    /// The common tail of the conjunctive decompositions: returns the two
    /// factors, or the one that is not the constant one.
    fn decomp_result(&mut self, glocal: DdNode, hlocal: DdNode) -> (i32, Vec<DdNode>) {
        let one = self.dd_one();
        if glocal != one {
            if hlocal != one {
                (2, vec![glocal, hlocal])
            } else {
                self.recursive_deref(hlocal);
                (1, vec![glocal])
            }
        } else {
            self.recursive_deref(glocal);
            (1, vec![hlocal])
        }
    }

    /// Complements the factors of a conjunctive decomposition of `!f` to
    /// get a disjunctive decomposition of `f`.
    fn disj_from_conj((result, mut v): (i32, Vec<DdNode>)) -> (i32, Vec<DdNode>) {
        for d in v.iter_mut().take(result.max(0) as usize) {
            *d = d.not();
        }
        (result, v)
    }

    /// Port of `Cudd_bddApproxDisjDecomp`: performs two-way disjunctive
    /// decomposition of a BDD. The disjuncts produced by this procedure tend
    /// to be imbalanced.
    #[doc(alias = "Cudd_bddApproxDisjDecomp")]
    pub fn bdd_approx_disj_decomp(&mut self, f: DdNode) -> (i32, Vec<DdNode>) {
        let r = self.bdd_approx_conj_decomp(f.not());
        Self::disj_from_conj(r)
    }

    /// Port of `Cudd_bddIterConjDecomp`: performs two-way conjunctive
    /// decomposition of a BDD.
    ///
    /// This procedure owes its name to the iterated use of supersetting to
    /// obtain a factor of the given function. The conjuncts produced by
    /// this procedure tend to be imbalanced.
    #[doc(alias = "Cudd_bddIterConjDecomp")]
    pub fn bdd_iter_conj_decomp(&mut self, f: DdNode) -> (i32, Vec<DdNode>) {
        let nvars = self.support_size(f);

        let mut old = [self.dd_one(), f];
        self.cudd_ref(old[0]);
        self.cudd_ref(old[1]);
        let mut size_old = self.sharing_size(&old);

        loop {
            /* Find a tentative first factor by overapproximation and
            ** minimization. */
            let superset1 = match self.remap_over_approx(old[1], nvars, 0, 1.0) {
                Some(s) => s,
                None => {
                    self.recursive_deref(old[0]);
                    self.recursive_deref(old[1]);
                    return (0, Vec::new());
                }
            };
            self.cudd_ref(superset1);
            let superset2 = match self.bdd_squeeze(old[1], superset1) {
                Some(s) => s,
                None => {
                    self.recursive_deref(old[0]);
                    self.recursive_deref(old[1]);
                    self.recursive_deref(superset1);
                    return (0, Vec::new());
                }
            };
            self.cudd_ref(superset2);
            self.recursive_deref(superset1);
            let res0 = match self.bdd_and(old[0], superset2) {
                Some(r) => r,
                None => {
                    self.recursive_deref(superset2);
                    self.recursive_deref(old[0]);
                    self.recursive_deref(old[1]);
                    return (0, Vec::new());
                }
            };
            self.cudd_ref(res0);
            self.recursive_deref(superset2);
            if res0 == old[0] {
                self.recursive_deref(res0);
                break; /* avoid infinite loop */
            }

            /* Compute the second factor by minimization. */
            let res1 = match self.bdd_li_compaction(old[1], res0) {
                Some(r) => r,
                None => {
                    self.recursive_deref(old[0]);
                    self.recursive_deref(old[1]);
                    return (0, Vec::new());
                }
            };
            self.cudd_ref(res1);

            let res = [res0, res1];
            let size_new = self.sharing_size(&res);
            if size_new <= size_old {
                self.recursive_deref(old[0]);
                old[0] = res[0];
                self.recursive_deref(old[1]);
                old[1] = res[1];
                size_old = size_new;
            } else {
                self.recursive_deref(res[0]);
                self.recursive_deref(res[1]);
                break;
            }
        }

        /* Refine the first factor by minimization. If h turns out to
        ** be f, this step guarantees that g will be 1. */
        let superset1 = match self.bdd_li_compaction(old[0], old[1]) {
            Some(s) => s,
            None => {
                self.recursive_deref(old[0]);
                self.recursive_deref(old[1]);
                return (0, Vec::new());
            }
        };
        self.cudd_ref(superset1);
        self.recursive_deref(old[0]);
        old[0] = superset1;

        self.decomp_result(old[0], old[1])
    }

    /// Port of `Cudd_bddIterDisjDecomp`: performs two-way disjunctive
    /// decomposition of a BDD. The disjuncts produced by this procedure tend
    /// to be imbalanced.
    #[doc(alias = "Cudd_bddIterDisjDecomp")]
    pub fn bdd_iter_disj_decomp(&mut self, f: DdNode) -> (i32, Vec<DdNode>) {
        let r = self.bdd_iter_conj_decomp(f.not());
        Self::disj_from_conj(r)
    }

    /// Port of `Cudd_bddGenConjDecomp`: performs two-way conjunctive
    /// decomposition of a BDD.
    ///
    /// This procedure owes its name to the fact that it generalizes the
    /// decomposition based on the cofactors with respect to one variable.
    /// The conjuncts produced by this procedure tend to be balanced.
    #[doc(alias = "Cudd_bddGenConjDecomp")]
    pub fn bdd_gen_conj_decomp(&mut self, f: DdNode) -> (i32, Vec<DdNode>) {
        let mut result;
        let mut glocal;
        let mut hlocal;
        loop {
            self.reordered = 0;
            (result, glocal, hlocal) = self.cudd_conjuncts_aux(f);
            if self.reordered != 1 {
                break;
            }
        }

        if result == 0 {
            self.timeout_handler_check();
            return (0, Vec::new());
        }

        self.decomp_result(glocal, hlocal)
    }

    /// Port of `Cudd_bddGenDisjDecomp`: performs two-way disjunctive
    /// decomposition of a BDD. The disjuncts produced by this procedure tend
    /// to be balanced.
    #[doc(alias = "Cudd_bddGenDisjDecomp")]
    pub fn bdd_gen_disj_decomp(&mut self, f: DdNode) -> (i32, Vec<DdNode>) {
        let r = self.bdd_gen_conj_decomp(f.not());
        Self::disj_from_conj(r)
    }

    /// Port of `Cudd_bddVarConjDecomp`: performs two-way conjunctive
    /// decomposition of a BDD according to a variable.
    ///
    /// If `f` is the function of the BDD and `x` is the variable, the
    /// decomposition is `(f+x)(f+x')`. The variable is chosen so as to
    /// balance the sizes of the two conjuncts and to keep them small.
    #[doc(alias = "Cudd_bddVarConjDecomp")]
    pub fn bdd_var_conj_decomp(&mut self, f: DdNode) -> (i32, Vec<DdNode>) {
        /* Find best cofactoring variable. */
        let support = match self.support(f) {
            Some(s) => s,
            None => return (0, Vec::new()),
        };
        if self.is_constant_int(support) {
            self.cudd_ref(f);
            return (1, vec![f]);
        }
        self.cudd_ref(support);
        let mut min = 1000000000;
        let mut best = -1;
        let mut scan = support;
        while !self.is_constant_int(scan) {
            let i = self.index_of(scan) as i32;
            let est1 = self.estimate_cofactor(f, i, 1);
            if est1 == CUDD_OUT_OF_MEM {
                return (0, Vec::new());
            }
            let est0 = self.estimate_cofactor(f, i, 0);
            if est0 == CUDD_OUT_OF_MEM {
                return (0, Vec::new());
            }
            /* Minimize the size of the larger of the two cofactors. */
            let est = if est1 > est0 { est1 } else { est0 };
            if est < min {
                min = est;
                best = i;
            }
            scan = self.cudd_t(scan);
        }
        self.recursive_deref(support);

        let var = self.bdd_ith_var(best).expect("Cudd_bddIthVar");
        let glocal = match self.bdd_or(f, var) {
            Some(g) => g,
            None => return (0, Vec::new()),
        };
        self.cudd_ref(glocal);
        let hlocal = match self.bdd_or(f, var.not()) {
            Some(h) => h,
            None => {
                self.recursive_deref(glocal);
                return (0, Vec::new());
            }
        };
        self.cudd_ref(hlocal);

        self.decomp_result(glocal, hlocal)
    }

    /// Port of `Cudd_bddVarDisjDecomp`: performs two-way disjunctive
    /// decomposition of a BDD according to a variable (`f*x + f*x'`).
    #[doc(alias = "Cudd_bddVarDisjDecomp")]
    pub fn bdd_var_disj_decomp(&mut self, f: DdNode) -> (i32, Vec<DdNode>) {
        let r = self.bdd_var_conj_decomp(f.not());
        Self::disj_from_conj(r)
    }

    /// Port of `CreateBotDist` (cuddDecomp.c): gets the longest distance of
    /// a node from the constant. Returns the index of the node's stats.
    #[doc(alias = "CreateBotDist")]
    fn decomp_create_bot_dist(&self, node: DdNode, t: &mut DecompTables) -> Option<usize> {
        /* Return the entry in the table if found. */
        let n = node.regular();
        if let Some(&ns) = t.distance_table.lookup(&n) {
            t.stats[ns].local_ref += 1;
            return Some(ns);
        }

        let nv = self.cudd_t(n).not_cond(node.is_complement());
        let nnv = self.cudd_e(n).not_cond(node.is_complement());

        /* Recur on the children. */
        let ns_nv = self.decomp_create_bot_dist(nv, t)?;
        let distance_nv = t.stats[ns_nv].distance;

        let ns_nnv = self.decomp_create_bot_dist(nnv, t)?;
        let distance_nnv = t.stats[ns_nnv].distance;
        /* Store max distance from constant; note sometimes this distance
        ** may be to 0.
        */
        let distance = if distance_nv > distance_nnv { distance_nv + 1 } else { distance_nnv + 1 };

        t.stats.push(NodeStat { distance, local_ref: 1 });
        let ns = t.stats.len() - 1;
        t.distance_table.insert(n, ns);
        Some(ns)
    }

    /// Port of `CountMinterms` (cuddDecomp.c): counts the number of
    /// minterms of each node in a BDD and stores it in a hash table.
    #[doc(alias = "CountMinterms")]
    fn decomp_count_minterms(&self, node: DdNode, max: f64, minterm_table: &mut StTable<DdNode, f64>) -> f64 {
        let n = node.regular();

        if self.is_constant_int(n) {
            if node == self.dd_one().not() {
                return 0.0;
            } else {
                return max;
            }
        }

        /* Return the entry in the table if found. */
        if let Some(&m) = minterm_table.lookup(&node) {
            return m;
        }

        let nv = self.cudd_t(n).not_cond(node.is_complement());
        let nnv = self.cudd_e(n).not_cond(node.is_complement());

        /* Recur on the children. */
        let min_nv = self.decomp_count_minterms(nv, max, minterm_table);
        if min_nv == -1.0 {
            return -1.0;
        }
        let min_nnv = self.decomp_count_minterms(nnv, max, minterm_table);
        if min_nnv == -1.0 {
            return -1.0;
        }
        let min = min_nv / 2.0 + min_nnv / 2.0;
        /* store
         */
        minterm_table.insert(node, min);
        min
    }

    /// Port of `ConjunctsFree`: frees a factors structure.
    #[doc(alias = "ConjunctsFree")]
    fn conjuncts_free(&mut self, factors: Conjuncts) {
        self.recursive_deref(factors.g);
        self.recursive_deref(factors.h);
    }

    /// Port of `PairInTables`: checks whether the given pair is in the
    /// tables.
    ///
    /// gTable and hTable are combined: absence in both is indicated by 0,
    /// presence in gTable by 1, presence in hTable by 2 and presence in both
    /// by 3. Returns `PAIR_ST`, `PAIR_CR`, `G_ST`, `G_CR`, `H_ST`, `H_CR`,
    /// `BOTH_G`, `BOTH_H` or `NONE`.
    #[doc(alias = "PairInTables")]
    fn pair_in_tables(g: DdNode, h: DdNode, gh_table: &StTable<DdNode, i32>) -> i32 {
        let vg = st_lookup_int(gh_table, g.regular());
        let vh = st_lookup_int(gh_table, h.regular());
        let g_present = vg.is_some();
        let h_present = vh.is_some();
        let value_g = vg.unwrap_or(0);
        let value_h = vh.unwrap_or(0);

        if !g_present && !h_present {
            return NONE;
        }

        if !h_present {
            if value_g & 1 != 0 {
                return G_ST;
            }
            if value_g & 2 != 0 {
                return G_CR;
            }
        }
        if !g_present {
            if value_h & 1 != 0 {
                return H_CR;
            }
            if value_h & 2 != 0 {
                return H_ST;
            }
        }
        /* both in tables */
        if (value_g & 1 != 0) && (value_h & 2 != 0) {
            return PAIR_ST;
        }
        if (value_g & 2 != 0) && (value_h & 1 != 0) {
            return PAIR_CR;
        }

        if value_g & 1 != 0 {
            BOTH_G
        } else {
            BOTH_H
        }
    }

    /// Port of `CheckTablesCacheAndReturn`: checks the tables for the
    /// existence of the pair and returns one combination, caching the
    /// result. The assumption is that one of the conjuncts is already in the
    /// tables.
    #[doc(alias = "CheckTablesCacheAndReturn")]
    fn check_tables_cache_and_return(
        &self,
        node: DdNode,
        g: DdNode,
        h: DdNode,
        t: &mut DecompTables,
    ) -> Option<Conjuncts> {
        let one = self.dd_one();
        /* check tables */
        let pair_value = Self::pair_in_tables(g, h, &t.gh_table);
        assert!(pair_value != NONE);
        /* if both dont exist in table, we know one exists(either g or h).
         * Therefore store the other and proceed
         */
        let mut factors = Conjuncts { g: DdNode::NULL, h: DdNode::NULL };
        if pair_value == BOTH_H || pair_value == H_ST {
            if g != one {
                let value = match st_lookup_int(&t.gh_table, g.regular()) {
                    Some(v) => v | 1,
                    None => 1,
                };
                t.gh_table.insert(g.regular(), value);
            }
            factors.g = g;
            factors.h = h;
        } else if pair_value == BOTH_G || pair_value == G_ST {
            if h != one {
                let value = match st_lookup_int(&t.gh_table, h.regular()) {
                    Some(v) => v | 2,
                    None => 2,
                };
                t.gh_table.insert(h.regular(), value);
            }
            factors.g = g;
            factors.h = h;
        } else if pair_value == H_CR {
            if g != one {
                t.gh_table.insert(g.regular(), 2);
            }
            factors.g = h;
            factors.h = g;
        } else if pair_value == G_CR {
            if h != one {
                t.gh_table.insert(h.regular(), 1);
            }
            factors.g = h;
            factors.h = g;
        } else if pair_value == PAIR_CR {
            /* pair exists in table */
            factors.g = h;
            factors.h = g;
        } else if pair_value == PAIR_ST {
            factors.g = g;
            factors.h = h;
        }

        /* cache the result for this node */
        t.cache_table.insert(node, factors);
        Some(factors)
    }

    /// Port of `PickOnePair`: checks the tables for the existence of pair
    /// and returns one combination, stored in the cache.
    ///
    /// The pair that has more pointers to it is picked. An approximation
    /// of the number of local pointers is made by taking the reference
    /// count of the pairs sent.
    #[doc(alias = "PickOnePair")]
    #[allow(clippy::too_many_arguments)]
    fn pick_one_pair(
        &self,
        node: DdNode,
        g1: DdNode,
        h1: DdNode,
        g2: DdNode,
        h2: DdNode,
        t: &mut DecompTables,
    ) -> Option<Conjuncts> {
        let one = self.dd_one();
        let rf = |n: DdNode| self.node(n.regular()).ref_;

        /* count the number of pointers to pair 2 */
        let two_ref = if h2 == one {
            rf(g2) as i32
        } else if g2 == one {
            rf(h2) as i32
        } else {
            (rf(g2).wrapping_add(rf(h2)) / 2) as i32
        };

        /* count the number of pointers to pair 1 */
        let one_ref = if h1 == one {
            rf(g1) as i32
        } else if g1 == one {
            rf(h1) as i32
        } else {
            (rf(g1).wrapping_add(rf(h1)) / 2) as i32
        };

        /* pick the pair with higher reference count */
        let factors = if one_ref >= two_ref { Conjuncts { g: g1, h: h1 } } else { Conjuncts { g: g2, h: h2 } };

        /*
         * Store computed factors in respective tables to encourage
         * recombination.
         */
        if factors.g != one {
            /* insert g in htable */
            match st_lookup_int(&t.gh_table, factors.g.regular()) {
                Some(value) => {
                    if value == 2 {
                        t.gh_table.insert(factors.g.regular(), value | 1);
                    }
                }
                None => {
                    t.gh_table.insert(factors.g.regular(), 1);
                }
            }
        }

        if factors.h != one {
            /* insert h in htable */
            match st_lookup_int(&t.gh_table, factors.h.regular()) {
                Some(value) => {
                    if value == 1 {
                        t.gh_table.insert(factors.h.regular(), value | 2);
                    }
                }
                None => {
                    t.gh_table.insert(factors.h.regular(), 2);
                }
            }
        }

        /* Store factors in cache table for later use. */
        t.cache_table.insert(node, factors);
        Some(factors)
    }

    /// Port of `CheckInTables`: checks if the two pairs exist in the table.
    /// If any of the conjuncts do exist, stores in the cache and returns the
    /// corresponding pair. Returns `(factors, outOfMem)`.
    #[doc(alias = "CheckInTables")]
    #[allow(clippy::too_many_arguments)]
    fn check_in_tables(
        &self,
        node: DdNode,
        g1: DdNode,
        h1: DdNode,
        g2: DdNode,
        h2: DdNode,
        t: &mut DecompTables,
    ) -> (Option<Conjuncts>, i32) {
        let one = self.dd_one();
        let out_of_mem = 0;

        /* check existence of pair in table */
        let pair_value1 = Self::pair_in_tables(g1, h1, &t.gh_table);
        let pair_value2 = Self::pair_in_tables(g2, h2, &t.gh_table);

        /* if none of the 4 exist in the gh tables, return NULL */
        if pair_value1 == NONE && pair_value2 == NONE {
            return (None, out_of_mem);
        }

        let mut factors = Conjuncts { g: DdNode::NULL, h: DdNode::NULL };
        let gh = &mut t.gh_table;
        /* pairs that already exist in the table get preference. */
        if pair_value1 == PAIR_ST {
            factors = Conjuncts { g: g1, h: h1 };
        } else if pair_value2 == PAIR_ST {
            factors = Conjuncts { g: g2, h: h2 };
        } else if pair_value1 == PAIR_CR {
            factors = Conjuncts { g: h1, h: g1 };
        } else if pair_value2 == PAIR_CR {
            factors = Conjuncts { g: h2, h: g2 };
        } else if pair_value1 == G_ST {
            /* g exists in the table, h is not found in either table */
            factors = Conjuncts { g: g1, h: h1 };
            if h1 != one {
                gh.insert(h1.regular(), 2);
            }
        } else if pair_value1 == BOTH_G {
            /* g and h are  found in the g table */
            factors = Conjuncts { g: g1, h: h1 };
            if h1 != one {
                gh.insert(h1.regular(), 3);
            }
        } else if pair_value1 == H_ST {
            /* h exists in the table, g is not found in either table */
            factors = Conjuncts { g: g1, h: h1 };
            if g1 != one {
                gh.insert(g1.regular(), 1);
            }
        } else if pair_value1 == BOTH_H {
            /* g and h are  found in the h table */
            factors = Conjuncts { g: g1, h: h1 };
            if g1 != one {
                gh.insert(g1.regular(), 3);
            }
        } else if pair_value2 == G_ST {
            /* g exists in the table, h is not found in either table */
            factors = Conjuncts { g: g2, h: h2 };
            if h2 != one {
                gh.insert(h2.regular(), 2);
            }
        } else if pair_value2 == BOTH_G {
            /* g and h are  found in the g table */
            factors = Conjuncts { g: g2, h: h2 };
            if h2 != one {
                gh.insert(h2.regular(), 3);
            }
        } else if pair_value2 == H_ST {
            /* h exists in the table, g is not found in either table */
            factors = Conjuncts { g: g2, h: h2 };
            if g2 != one {
                gh.insert(g2.regular(), 1);
            }
        } else if pair_value2 == BOTH_H {
            /* g and h are  found in the h table */
            factors = Conjuncts { g: g2, h: h2 };
            if g2 != one {
                gh.insert(g2.regular(), 3);
            }
        } else if pair_value1 == G_CR {
            /* g found in h table and h in none */
            factors = Conjuncts { g: h1, h: g1 };
            if h1 != one {
                gh.insert(h1.regular(), 1);
            }
        } else if pair_value1 == H_CR {
            /* h found in g table and g in none */
            factors = Conjuncts { g: h1, h: g1 };
            if g1 != one {
                gh.insert(g1.regular(), 2);
            }
        } else if pair_value2 == G_CR {
            /* g found in h table and h in none */
            factors = Conjuncts { g: h2, h: g2 };
            if h2 != one {
                gh.insert(h2.regular(), 1);
            }
        } else if pair_value2 == H_CR {
            /* h found in g table and g in none */
            factors = Conjuncts { g: h2, h: g2 };
            if g2 != one {
                gh.insert(g2.regular(), 2);
            }
        }

        /* Store factors in cache table for later use. */
        t.cache_table.insert(node, factors);
        (Some(factors), out_of_mem)
    }

    /// Port of `ZeroCase`: if one child is zero, does explicitly what
    /// Restrict does or better.
    ///
    /// First separates a variable and its child in the base case. In case
    /// of a cube times a function, separates the cube and function. As a
    /// last resort, looks in tables. Frees the BDDs in `factors_nv`.
    #[doc(alias = "ZeroCase")]
    fn zero_case(
        &mut self,
        node: DdNode,
        factors_nv: Conjuncts,
        t: &mut DecompTables,
        switched: i32,
    ) -> Option<Conjuncts> {
        let one = self.dd_one();
        let zero = one.not();
        /* get var at this node */
        let n = node.regular();
        let topid = self.index_of(n);
        let mut x = self.vars[topid as usize];
        x = if switched != 0 { x.not() } else { x };
        self.cudd_ref(x);

        /* Seprate variable and child */
        if factors_nv.g == one {
            self.recursive_deref(factors_nv.g);
            let factors = Conjuncts { g: x, h: factors_nv.h };
            /* cache the result*/
            t.cache_table.insert(node, factors);

            /* store  x in g table, the other node is already in the table */
            let value = match st_lookup_int(&t.gh_table, x.regular()) {
                Some(v) => v | 1,
                None => 1,
            };
            t.gh_table.insert(x.regular(), value);
            return Some(factors);
        }

        /* Seprate variable and child */
        if factors_nv.h == one {
            self.recursive_deref(factors_nv.h);
            let factors = Conjuncts { g: factors_nv.g, h: x };
            /* cache the result. */
            t.cache_table.insert(node, factors);
            /* store x in h table,  the other node is already in the table */
            let value = match st_lookup_int(&t.gh_table, x.regular()) {
                Some(v) => v | 2,
                None => 2,
            };
            t.gh_table.insert(x.regular(), value);
            return Some(factors);
        }

        let gg = factors_nv.g.regular();
        let gv = self.cudd_t(gg).not_cond(node.is_complement());
        let gnv = self.cudd_e(gg).not_cond(node.is_complement());
        /* if the child below is a variable */
        if gv == zero || gnv == zero {
            let h = factors_nv.h;
            let g = self.cudd_bdd_and_recur(x, factors_nv.g);
            if let Some(g) = g {
                self.cudd_ref(g);
            }
            self.recursive_deref(factors_nv.g);
            self.recursive_deref(x);
            let g = match g {
                Some(g) => g,
                None => {
                    self.recursive_deref(factors_nv.h);
                    return None;
                }
            };
            /* CheckTablesCacheAndReturn responsible for allocating
             * factors structure., g,h referenced for cache store  the
             */
            let factors = self.check_tables_cache_and_return(node, g, h, t);
            if factors.is_none() {
                self.error_code = CUDD_MEMORY_OUT;
                self.recursive_deref(g);
                self.recursive_deref(h);
            }
            return factors;
        }

        let hh = factors_nv.h.regular();
        let hv = self.cudd_t(hh).not_cond(node.is_complement());
        let hnv = self.cudd_e(hh).not_cond(node.is_complement());
        /* if the child below is a variable */
        if hv == zero || hnv == zero {
            let g = factors_nv.g;
            let h = self.cudd_bdd_and_recur(x, factors_nv.h);
            if let Some(h) = h {
                self.cudd_ref(h);
            }
            self.recursive_deref(factors_nv.h);
            self.recursive_deref(x);
            let h = match h {
                Some(h) => h,
                None => {
                    self.recursive_deref(factors_nv.g);
                    return None;
                }
            };
            /* CheckTablesCacheAndReturn responsible for allocating
             * factors structure.g,h referenced for table store
             */
            let factors = self.check_tables_cache_and_return(node, g, h, t);
            if factors.is_none() {
                self.error_code = CUDD_MEMORY_OUT;
                self.recursive_deref(g);
                self.recursive_deref(h);
            }
            return factors;
        }

        /* build g1 = x*g; h1 = h */
        /* build g2 = g; h2 = x*h */
        self.recursive_deref(x);
        let h1 = factors_nv.h;
        let g1 = match self.cudd_bdd_and_recur(x, factors_nv.g) {
            Some(g1) => {
                self.cudd_ref(g1);
                g1
            }
            None => {
                self.recursive_deref(factors_nv.g);
                self.recursive_deref(factors_nv.h);
                return None;
            }
        };

        let g2 = factors_nv.g;
        let h2 = match self.cudd_bdd_and_recur(x, factors_nv.h) {
            Some(h2) => {
                self.cudd_ref(h2);
                h2
            }
            None => {
                self.recursive_deref(factors_nv.h);
                self.recursive_deref(factors_nv.g);
                return None;
            }
        };

        self.choose_pair(node, g1, h1, g2, h2, t)
    }

    /// The common tail of `ZeroCase` and `BuildConjuncts`: checks whether
    /// any pair is in the tables (`CheckInTables`), else picks one
    /// (`PickOnePair`), and frees the pair that was not used.
    #[allow(clippy::too_many_arguments)]
    fn choose_pair(
        &mut self,
        node: DdNode,
        g1: DdNode,
        h1: DdNode,
        g2: DdNode,
        h2: DdNode,
        t: &mut DecompTables,
    ) -> Option<Conjuncts> {
        /* check whether any pair is in tables */
        let (factors, out_of_mem) = self.check_in_tables(node, g1, h1, g2, h2, t);
        if out_of_mem != 0 {
            self.error_code = CUDD_MEMORY_OUT;
            self.recursive_deref(g1);
            self.recursive_deref(h1);
            self.recursive_deref(g2);
            self.recursive_deref(h2);
            return None;
        }
        if let Some(f) = factors {
            if f.g == g1 || f.g == h1 {
                self.recursive_deref(g2);
                self.recursive_deref(h2);
            } else {
                self.recursive_deref(g1);
                self.recursive_deref(h1);
            }
            return Some(f);
        }

        /* check for each pair in tables and choose one */
        let factors = self.pick_one_pair(node, g1, h1, g2, h2, t);
        match factors {
            None => {
                self.error_code = CUDD_MEMORY_OUT;
                self.recursive_deref(g1);
                self.recursive_deref(h1);
                self.recursive_deref(g2);
                self.recursive_deref(h2);
            }
            Some(f) => {
                /* now free what was created and not used */
                if f.g == g1 || f.g == h1 {
                    self.recursive_deref(g2);
                    self.recursive_deref(h2);
                } else {
                    self.recursive_deref(g1);
                    self.recursive_deref(h1);
                }
            }
        }
        factors
    }

    /// Port of `BuildConjuncts`: builds the conjuncts recursively, bottom
    /// up.
    ///
    /// Constants are returned as (f, f). The cache is checked for
    /// previously computed result. The decomposition points are determined
    /// by the local reference count of this node and the longest distance
    /// from the constant. At the decomposition point, the factors returned
    /// are (f, 1). Recur on the two children. The order is determined by
    /// the heavier branch. Combine the factors of the two children and pick
    /// the one that already occurs in the gh table. Occurrence in g is
    /// indicated by value 1, occurrence in h by 2, occurrence in both by 3.
    #[doc(alias = "BuildConjuncts")]
    fn build_conjuncts(
        &mut self,
        node: DdNode,
        t: &mut DecompTables,
        approx_distance: i32,
        max_local_ref: i32,
        last_time_g: &mut i32,
    ) -> Option<TaggedFactors> {
        let one = self.dd_one();
        let zero = one.not();

        /* if f is constant, return (f,f) */
        if self.is_constant_int(node) {
            return Some((Conjuncts { g: node, h: node }, true));
        }

        /* If result (a pair of conjuncts) in cache, return the factors. */
        if let Some(&factors) = t.cache_table.lookup(&node) {
            return Some((factors, false));
        }

        /* check distance and local reference count of this node */
        let n = node.regular();
        let node_stat = match t.distance_table.lookup(&n) {
            Some(&ns) => t.stats[ns],
            None => {
                let _ = writeln!(self.err, "Not in table, Something wrong");
                self.error_code = CUDD_INTERNAL_ERROR;
                return None;
            }
        };
        let distance = node_stat.distance;

        /* at or below decomposition point, return (f, 1) */
        if (node_stat.local_ref > max_local_ref * 2 / 3 && distance < approx_distance * 2 / 3)
            || distance <= approx_distance / 4
        {
            let factors;
            /* alternate assigning (f,1) */
            if let Some(value) = st_lookup_int(&t.gh_table, node.regular()) {
                if value == 3 {
                    if *last_time_g == 0 {
                        factors = Conjuncts { g: node, h: one };
                        *last_time_g = 1;
                    } else {
                        factors = Conjuncts { g: one, h: node };
                        *last_time_g = 0;
                    }
                } else if value == 1 {
                    factors = Conjuncts { g: node, h: one };
                } else {
                    factors = Conjuncts { g: one, h: node };
                }
            } else if *last_time_g == 0 {
                factors = Conjuncts { g: node, h: one };
                *last_time_g = 1;
                t.gh_table.insert(node.regular(), 1);
            } else {
                factors = Conjuncts { g: one, h: node };
                *last_time_g = 0;
                t.gh_table.insert(node.regular(), 2);
            }
            return Some((factors, true));
        }

        /* get the children and recur */
        let mut nv = self.cudd_t(n).not_cond(node.is_complement());
        let mut nnv = self.cudd_e(n).not_cond(node.is_complement());

        /* Choose which subproblem to solve first based on the number of
         * minterms. We go first where there are more minterms.
         */
        let mut min_nv = 0.0;
        let mut min_nnv = 0.0;
        if !self.is_constant_int(nv) {
            match t.minterm_table.lookup(&nv) {
                Some(&m) => min_nv = m,
                None => {
                    let _ = writeln!(self.err, "Not in table: Something wrong");
                    self.error_code = CUDD_INTERNAL_ERROR;
                    return None;
                }
            }
        }

        if !self.is_constant_int(nnv) {
            match t.minterm_table.lookup(&nnv) {
                Some(&m) => min_nnv = m,
                None => {
                    let _ = writeln!(self.err, "Not in table: Something wrong");
                    self.error_code = CUDD_INTERNAL_ERROR;
                    return None;
                }
            }
        }

        let mut switched = 0;
        if min_nv < min_nnv {
            std::mem::swap(&mut nv, &mut nnv);
            switched = 1;
        }

        /* build gt, ht recursively */
        let mut factors_nv: Option<Conjuncts> = None;
        let mut factors_nnv: Option<Conjuncts> = None;
        if nv != zero {
            let (fnv, _free_nv) = self.build_conjuncts(nv, t, approx_distance, max_local_ref, last_time_g)?;
            self.cudd_ref(fnv.g);
            self.cudd_ref(fnv.h);
            factors_nv = Some(fnv);

            /* Deal with the zero case */
            if nnv == zero {
                /* is responsible for freeing factorsNv */
                let factors = self.zero_case(node, fnv, t, switched);
                return factors.map(|f| (f, false));
            }
        }

        /* build ge, he recursively */
        if nnv != zero {
            let fnnv = match self.build_conjuncts(nnv, t, approx_distance, max_local_ref, last_time_g) {
                Some((f, _)) => f,
                None => {
                    if let Some(fnv) = factors_nv {
                        self.recursive_deref(fnv.g);
                        self.recursive_deref(fnv.h);
                    }
                    return None;
                }
            };
            self.cudd_ref(fnnv.g);
            self.cudd_ref(fnnv.h);
            factors_nnv = Some(fnnv);

            /* Deal with the zero case */
            if nv == zero {
                /* is responsible for freeing factorsNv */
                let factors = self.zero_case(node, fnnv, t, switched);
                return factors.map(|f| (f, false));
            }
        }

        /* construct the 2 pairs */
        /* g1 = x*gt + x'*ge; h1 = x*ht + x'*he; */
        /* g2 = x*gt + x'*he; h2 = x*ht + x'*ge */
        let mut fnv = factors_nv.expect("factorsNv");
        let mut fnnv = factors_nnv.expect("factorsNnv");
        if switched != 0 {
            std::mem::swap(&mut fnv, &mut fnnv);
        }

        /* Build the factors for this node. */
        let topid = self.index_of(n);
        let topv = self.vars[topid as usize];

        let g1 = match self.cudd_bdd_ite_recur(topv, fnv.g, fnnv.g) {
            Some(g1) => g1,
            None => {
                self.recursive_deref(fnv.g);
                self.recursive_deref(fnv.h);
                self.recursive_deref(fnnv.g);
                self.recursive_deref(fnnv.h);
                return None;
            }
        };
        self.cudd_ref(g1);

        let h1 = match self.cudd_bdd_ite_recur(topv, fnv.h, fnnv.h) {
            Some(h1) => h1,
            None => {
                self.recursive_deref(fnv.g);
                self.recursive_deref(fnv.h);
                self.recursive_deref(fnnv.g);
                self.recursive_deref(fnnv.h);
                self.recursive_deref(g1);
                return None;
            }
        };
        self.cudd_ref(h1);

        let g2 = match self.cudd_bdd_ite_recur(topv, fnv.g, fnnv.h) {
            Some(g2) => g2,
            None => {
                self.recursive_deref(fnv.h);
                self.recursive_deref(fnv.g);
                self.recursive_deref(fnnv.g);
                self.recursive_deref(fnnv.h);
                self.recursive_deref(g1);
                self.recursive_deref(h1);
                return None;
            }
        };
        self.cudd_ref(g2);
        self.recursive_deref(fnv.g);
        self.recursive_deref(fnnv.h);

        let h2 = match self.cudd_bdd_ite_recur(topv, fnv.h, fnnv.g) {
            Some(h2) => h2,
            None => {
                /* C dereferences factorsNv->g and factorsNnv->h a second
                ** time here (they were already released above). */
                self.recursive_deref(fnv.g);
                self.recursive_deref(fnv.h);
                self.recursive_deref(fnnv.g);
                self.recursive_deref(fnnv.h);
                self.recursive_deref(g1);
                self.recursive_deref(h1);
                self.recursive_deref(g2);
                return None;
            }
        };
        self.cudd_ref(h2);
        self.recursive_deref(fnv.h);
        self.recursive_deref(fnnv.g);

        /* check for each pair in tables and choose one */
        self.choose_pair(node, g1, h1, g2, h2, t).map(|f| (f, false))
    }

    /// Port of `cuddConjunctsAux`: computes two conjunctive factors of f.
    ///
    /// Sets up the required data - table of distances from the constant and
    /// local reference count. Also minterm table. Returns `(1, c1, c2)` if
    /// successful (factors referenced); `(0, NULL, NULL)` otherwise.
    #[doc(alias = "cuddConjunctsAux")]
    fn cudd_conjuncts_aux(&mut self, f: DdNode) -> (i32, DdNode, DdNode) {
        let one = self.dd_one();

        /* initialize distances table */
        let mut t = DecompTables {
            distance_table: StTable::new_ptr(),
            stats: Vec::new(),
            cache_table: StTable::new_ptr(),
            gh_table: StTable::new_ptr(),
            minterm_table: StTable::new_ptr(),
        };

        /* make the entry for the constant */
        t.stats.push(NodeStat { distance: 0, local_ref: 1 });
        t.distance_table.insert(one, 0);

        /* Count node distances from constant. */
        let ns = match self.decomp_create_bot_dist(f, &mut t) {
            Some(ns) => ns,
            None => return self.conjuncts_aux_out_of_mem(t),
        };
        let node_stat = t.stats[ns];

        /* set the distance for the decomposition points */
        let approx_distance = if DEPTH < node_stat.distance { node_stat.distance } else { DEPTH };
        let distance = node_stat.distance;

        if distance < approx_distance {
            /* Too small to bother. */
            self.cudd_ref(f);
            self.cudd_ref(one);
            return (1, f, one);
        }

        /* record the maximum local reference count */
        let mut max_local_ref = 0;
        for (_, &v) in t.distance_table.iter() {
            let s = t.stats[v];
            max_local_ref = if s.local_ref > max_local_ref { s.local_ref } else { max_local_ref };
        }

        /* Count minterms for each node. */
        let max = 2.0f64.powf(self.support_size(f) as f64); /* potential overflow */
        let minterms = self.decomp_count_minterms(f, max, &mut t.minterm_table);
        if minterms == -1.0 {
            return self.conjuncts_aux_out_of_mem(t);
        }

        let mut last_time_g = self.random() & 1;

        /* Build conjuncts. */
        let factors = match self.build_conjuncts(f, &mut t, approx_distance, max_local_ref, &mut last_time_g) {
            Some(fc) => fc,
            None => return self.conjuncts_aux_out_of_mem(t),
        };

        /* free up tables */
        let (factors, _free_factors) = factors;
        let c1 = factors.g;
        let c2 = factors.h;
        self.cudd_ref(c1);
        self.cudd_ref(c2);

        let values: Vec<Conjuncts> = t.cache_table.iter().map(|(_, &v)| v).collect();
        for v in values {
            self.conjuncts_free(v);
        }

        (1, c1, c2)
    }

    /// The `outOfMem` exit of `cuddConjunctsAux`.
    fn conjuncts_aux_out_of_mem(&mut self, t: DecompTables) -> (i32, DdNode, DdNode) {
        let values: Vec<Conjuncts> = t.cache_table.iter().map(|(_, &v)| v).collect();
        for v in values {
            self.conjuncts_free(v);
        }
        self.error_code = CUDD_MEMORY_OUT;
        (0, DdNode::NULL, DdNode::NULL)
    }
}
