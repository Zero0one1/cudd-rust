//! Correlation between BDDs (port of `cuddBddCorr.c`).
//!
//! C memoises results in an `st_table` keyed by the pair `(f, g)`
//! (`CorrelCompare`/`CorrelHash`); the table is only looked up and inserted
//! (the final `st_foreach` frees the entries), so a `HashMap` keyed by the
//! pair of handles gives identical results.

use std::collections::HashMap;

use super::cudd_h::*;
use super::cudd_int::*;

/// Type of hash-table key (`HashEntry`): the normalised pair `(f, g)`.
type HashEntry = (DdNode, DdNode);

impl DdManager {
    /// Port of `Cudd_bddCorrelation`: computes the correlation of f and g.
    ///
    /// If f == g, their correlation is 1. If f == g', their correlation is
    /// 0. Returns the fraction of minterms in the ON-set of the EXNOR of f
    /// and g.
    #[doc(alias = "Cudd_bddCorrelation")]
    pub fn bdd_correlation(&mut self, f: DdNode, g: DdNode) -> f64 {
        let mut table: HashMap<HashEntry, f64> = HashMap::new();
        self.bdd_correlation_aux(f, g, &mut table)
    }

    /// Port of `Cudd_bddCorrelationWeights`: computes the correlation of f
    /// and g for given input probabilities.
    ///
    /// On input, `prob[i]` is supposed to contain the probability of the
    /// i-th input variable to be 1. If f == g, their correlation is 1. If
    /// f == g', their correlation is 0. The correlation of f and the
    /// constant one gives the probability of f.
    #[doc(alias = "Cudd_bddCorrelationWeights")]
    pub fn bdd_correlation_weights(&mut self, f: DdNode, g: DdNode, prob: &[f64]) -> f64 {
        let mut table: HashMap<HashEntry, f64> = HashMap::new();
        self.bdd_correlation_weights_aux(f, g, prob, &mut table)
    }

    /// Port of `bddCorrelationAux`: performs the recursive step of
    /// `Cudd_bddCorrelation`. Returns the fraction of minterms in the ON-set
    /// of the EXNOR of f and g.
    #[doc(alias = "bddCorrelationAux")]
    fn bdd_correlation_aux(&self, f: DdNode, g: DdNode, table: &mut HashMap<HashEntry, f64>) -> f64 {
        let (mut f, mut g) = (f, g);

        /* Terminal cases: only work for BDDs. */
        if f == g {
            return 1.0;
        }
        if f == g.not() {
            return 0.0;
        }

        /* Standardize call using the following properties:
        **     (f EXNOR g)   = (g EXNOR f)
        **     (f' EXNOR g') = (f EXNOR g).
        */
        if f > g {
            std::mem::swap(&mut f, &mut g);
        }
        if f.is_complement() {
            f = f.not();
            g = g.not();
        }
        /* From now on, f is regular. */

        let entry = (f, g);

        /* We do not use the fact that
        ** correlation(f,g') = 1 - correlation(f,g)
        ** to minimize the risk of cancellation.
        */
        if let Some(&min) = table.get(&entry) {
            return min;
        }

        let gg = g.regular();
        let top_f = self.cudd_i(self.node(f).index);
        let top_g = self.cudd_i(self.node(gg).index);
        let (fv, fnv) = if top_f <= top_g { (self.cudd_t(f), self.cudd_e(f)) } else { (f, f) };
        let (mut gv, mut gnv) = if top_g <= top_f { (self.cudd_t(gg), self.cudd_e(gg)) } else { (gg, gg) };

        if g != gg {
            gv = gv.not();
            gnv = gnv.not();
        }

        let min1 = self.bdd_correlation_aux(fv, gv, table) / 2.0;
        if min1 == CUDD_OUT_OF_MEM as f64 {
            return CUDD_OUT_OF_MEM as f64;
        }
        let min2 = self.bdd_correlation_aux(fnv, gnv, table) / 2.0;
        if min2 == CUDD_OUT_OF_MEM as f64 {
            return CUDD_OUT_OF_MEM as f64;
        }
        let min = min1 + min2;

        table.insert(entry, min);

        min
    }

    /// Port of `bddCorrelationWeightsAux`: performs the recursive step of
    /// `Cudd_bddCorrelationWeights`.
    #[doc(alias = "bddCorrelationWeightsAux")]
    fn bdd_correlation_weights_aux(
        &self,
        f: DdNode,
        g: DdNode,
        prob: &[f64],
        table: &mut HashMap<HashEntry, f64>,
    ) -> f64 {
        let (mut f, mut g) = (f, g);

        /* Terminal cases: only work for BDDs. */
        if f == g {
            return 1.0;
        }
        if f == g.not() {
            return 0.0;
        }

        /* Standardize call using the following properties:
        **     (f EXNOR g)   = (g EXNOR f)
        **     (f' EXNOR g') = (f EXNOR g).
        */
        if f > g {
            std::mem::swap(&mut f, &mut g);
        }
        if f.is_complement() {
            f = f.not();
            g = g.not();
        }
        /* From now on, f is regular. */

        let entry = (f, g);

        /* We do not use the fact that
        ** correlation(f,g') = 1 - correlation(f,g)
        ** to minimize the risk of cancellation.
        */
        if let Some(&min) = table.get(&entry) {
            return min;
        }

        let gg = g.regular();
        let top_f = self.cudd_i(self.node(f).index);
        let top_g = self.cudd_i(self.node(gg).index);
        let index;
        let (fv, fnv) = if top_f <= top_g {
            index = self.node(f).index;
            (self.cudd_t(f), self.cudd_e(f))
        } else {
            index = self.node(gg).index;
            (f, f)
        };
        let (mut gv, mut gnv) = if top_g <= top_f { (self.cudd_t(gg), self.cudd_e(gg)) } else { (gg, gg) };

        if g != gg {
            gv = gv.not();
            gnv = gnv.not();
        }

        let min1 = self.bdd_correlation_weights_aux(fv, gv, prob, table) * prob[index as usize];
        if min1 == CUDD_OUT_OF_MEM as f64 {
            return CUDD_OUT_OF_MEM as f64;
        }
        let min2 = self.bdd_correlation_weights_aux(fnv, gnv, prob, table) * (1.0 - prob[index as usize]);
        if min2 == CUDD_OUT_OF_MEM as f64 {
            return CUDD_OUT_OF_MEM as f64;
        }
        let min = min1 + min2;

        table.insert(entry, min);

        min
    }
}
