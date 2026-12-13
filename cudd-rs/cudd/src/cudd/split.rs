//! Returns a subset of minterms from a boolean function (port of
//! `cuddSplit.c`).
//!
//! The minterm table is the ported [`StTable`] keyed by the node handle;
//! it is only looked up (and freed), never enumerated in a way that matters.
//! `statLine` (statistics only with `DD_STATS`) is not ported.

use super::cudd_h::*;
use super::cudd_int::*;
use crate::st::StTable;

/// `(2*(1U<<index))` with C's unsigned wrap-around (x86 masks the shift
/// count).
#[inline]
fn two_pow(index: i32) -> f64 {
    2u32.wrapping_mul(1u32.wrapping_shl(index as u32)) as f64
}

impl DdManager {
    /// Port of `Cudd_SplitSet`: returns `m` minterms from a BDD whose
    /// support has `n` variables at most.
    ///
    /// The procedure tries to create as few extra nodes as possible. The
    /// function represented by `s` depends on at most `n` of the variables
    /// in `x_vars`. Returns a BDD with `m` minterms of the on-set of `s` if
    /// successful; `None` otherwise.
    #[doc(alias = "Cudd_SplitSet")]
    pub fn split_set(&mut self, s: DdNode, x_vars: &[DdNode], n: i32, m: f64) -> Option<DdNode> {
        let size = self.size;
        let one = self.dd_one();
        let zero = one.not();

        /* Trivial cases. */
        if m == 0.0 {
            return Some(zero);
        }
        if s == zero {
            return None;
        }

        let max = 2.0f64.powf(n as f64);
        if m > max {
            return None;
        }

        let mut result;
        loop {
            self.reordered = 0;
            /* varSeen is used to mark the variables that are encountered
            ** while traversing the BDD S.
            */
            let mut var_seen = vec![-1i32; size.max(0) as usize];
            for xv in x_vars.iter().take(n.max(0) as usize) {
                let index = self.index_of(*xv);
                var_seen[self.invperm[index as usize] as usize] = 0;
            }

            if s == one {
                if m == max {
                    return Some(s);
                }
                result = self.select_minterms_from_universe(&var_seen, m);
                if let Some(r) = result {
                    self.cudd_ref(r);
                }
            } else {
                let mut mtable: StTable<DdNode, f64> = StTable::new_ptr();
                /* The nodes of BDD S are annotated by the number of minterms
                ** in their onset. The node and the number of minterms in its
                ** onset are stored in mtable.
                */
                let num = self.bdd_annotate_minterm_count(s, max, &mut mtable);
                if m == num {
                    return Some(s);
                }

                result = self.cudd_split_set_recur(&mtable, &mut var_seen, s, m, max, 0);
                if let Some(r) = result {
                    self.cudd_ref(r);
                }
            }
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        /* C dereferences the result without a NULL check. */
        let r = result?;
        self.cudd_deref(r);
        Some(r)
    }

    /// Port of `cuddSplitSetRecur`: implements the recursive step of
    /// `Cudd_SplitSet`.
    ///
    /// At any node X, n is compared to the number of minterms in the onset
    /// of X's children. If either of the child nodes have exactly n
    /// minterms, then that node is returned; else, if n is greater than the
    /// onset of one of the child nodes, that node is retained and the
    /// difference in the number of minterms is extracted from the other
    /// child. In case n minterms can be extracted from constant 1, the
    /// algorithm returns the result with at most log(n) nodes. `var_seen`
    /// is updated at every recursive call.
    #[doc(alias = "cuddSplitSetRecur")]
    pub(crate) fn cudd_split_set_recur(
        &mut self,
        mtable: &StTable<DdNode, f64>,
        var_seen: &mut [i32],
        p: DdNode,
        n: f64,
        max: f64,
        index: i32,
    ) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = one.not();

        /* If p is constant, extract n minterms from constant 1.  The procedure by
        ** construction guarantees that minterms will not be extracted from
        ** constant 0.
        */
        if self.is_constant_int(p) {
            return self.select_minterms_from_universe(var_seen, n);
        }

        let nn = p.regular();

        /* Set variable as seen. */
        let variable = self.index_of(nn);
        var_seen[self.invperm[variable as usize] as usize] = -1;

        let mut nv = self.cudd_t(nn);
        let mut nnv = self.cudd_e(nn);
        if p.is_complement() {
            nv = nv.not();
            nnv = nnv.not();
        }

        /* If both the children of 'p' are constants, extract n minterms from a
        ** constant node.
        */
        if self.is_constant_int(nv) && self.is_constant_int(nnv) {
            let q = self.select_minterms_from_universe(var_seen, n)?;
            self.cudd_ref(q);
            let r = match self.cudd_bdd_and_recur(p, q) {
                Some(r) => r,
                None => {
                    self.recursive_deref(q);
                    return None;
                }
            };
            self.cudd_ref(r);
            self.recursive_deref(q);
            self.cudd_deref(r);
            return Some(r);
        }

        /* Lookup the # of minterms in the onset of the node from the table. */
        let num_t = if !self.is_constant_int(nv) {
            match mtable.lookup(&nv) {
                Some(&d) => d / two_pow(index),
                None => return None,
            }
        } else if nv == one {
            max / two_pow(index)
        } else {
            0.0
        };
        let num_e = if !self.is_constant_int(nnv) {
            match mtable.lookup(&nnv) {
                Some(&d) => d / two_pow(index),
                None => return None,
            }
        } else if nnv == one {
            max / two_pow(index)
        } else {
            0.0
        };

        /* The projection function of `variable` exists, so this lookup
        ** never allocates (C does not check for NULL). */
        let v = self.cudd_unique_inter(variable as i32, one, zero).expect("cuddUniqueInter");
        self.cudd_ref(v);

        /* If perfect match. */
        if num_t == n {
            let q = match self.cudd_bdd_and_recur(v, nv) {
                Some(q) => q,
                None => {
                    self.recursive_deref(v);
                    return None;
                }
            };
            self.cudd_ref(q);
            self.recursive_deref(v);
            self.cudd_deref(q);
            return Some(q);
        }
        if num_e == n {
            let q = match self.cudd_bdd_and_recur(v.not(), nnv) {
                Some(q) => q,
                None => {
                    self.recursive_deref(v);
                    return None;
                }
            };
            self.cudd_ref(q);
            self.recursive_deref(v);
            self.cudd_deref(q);
            return Some(q);
        }

        /* If n is greater than numT, extract the difference from the ELSE child
        ** and retain the function represented by the THEN branch.
        */
        if num_t < n {
            let q = match self.cudd_split_set_recur(mtable, var_seen, nnv, n - num_t, max, index + 1) {
                Some(q) => q,
                None => {
                    self.recursive_deref(v);
                    return None;
                }
            };
            self.cudd_ref(q);
            let r = match self.cudd_bdd_ite_recur(v, nv, q) {
                Some(r) => r,
                None => {
                    self.recursive_deref(q);
                    self.recursive_deref(v);
                    return None;
                }
            };
            self.cudd_ref(r);
            self.recursive_deref(q);
            self.recursive_deref(v);
            self.cudd_deref(r);
            return Some(r);
        }

        /* If n is greater than numE, extract the difference from the THEN child
        ** and retain the function represented by the ELSE branch.
        */
        if num_e < n {
            let q = match self.cudd_split_set_recur(mtable, var_seen, nv, n - num_e, max, index + 1) {
                Some(q) => q,
                None => {
                    self.recursive_deref(v);
                    return None;
                }
            };
            self.cudd_ref(q);
            let r = match self.cudd_bdd_ite_recur(v, q, nnv) {
                Some(r) => r,
                None => {
                    self.recursive_deref(q);
                    self.recursive_deref(v);
                    return None;
                }
            };
            self.cudd_ref(r);
            self.recursive_deref(q);
            self.recursive_deref(v);
            self.cudd_deref(r);
            return Some(r);
        }

        /* None of the above cases; (n < numT and n < numE) and either of
        ** the Nv, Nnv or both are not constants. If possible extract the
        ** required minterms the constant branch.
        */
        let nv_const = self.is_constant_int(nv);
        let nnv_const = self.is_constant_int(nnv);
        if nv_const != nnv_const {
            let lit = if nv_const { v } else { v.not() };
            let q = match self.select_minterms_from_universe(var_seen, n) {
                Some(q) => q,
                None => {
                    self.recursive_deref(v);
                    return None;
                }
            };
            self.cudd_ref(q);
            let result = match self.cudd_bdd_and_recur(lit, q) {
                Some(r) => r,
                None => {
                    self.recursive_deref(q);
                    self.recursive_deref(v);
                    return None;
                }
            };
            self.cudd_ref(result);
            self.recursive_deref(q);
            self.recursive_deref(v);
            self.cudd_deref(result);
            return Some(result);
        }

        /* Both Nv and Nnv are not constants. So choose the one which
        ** has fewer minterms in its onset.
        */
        let mut positive = 0;
        let q = if num_t < num_e {
            positive = 1;
            self.cudd_split_set_recur(mtable, var_seen, nv, n, max, index + 1)
        } else {
            self.cudd_split_set_recur(mtable, var_seen, nnv, n, max, index + 1)
        };

        let q = match q {
            Some(q) => q,
            None => {
                self.recursive_deref(v);
                return None;
            }
        };
        self.cudd_ref(q);

        let result = if positive != 0 {
            self.cudd_bdd_and_recur(v, q)
        } else {
            self.cudd_bdd_and_recur(v.not(), q)
        };
        let result = match result {
            Some(r) => r,
            None => {
                self.recursive_deref(q);
                self.recursive_deref(v);
                return None;
            }
        };
        self.cudd_ref(result);
        self.recursive_deref(q);
        self.recursive_deref(v);
        self.cudd_deref(result);
        Some(result)
    }

    /// Port of `selectMintermsFromUniverse`: prepares an array of variables
    /// which have not been encountered so far when traversing the procedure
    /// `cuddSplitSetRecur`, and extracts the required number of minterms
    /// from a constant 1. The BDD has at most log(n) nodes.
    ///
    /// As in C, `varSeen` is indexed by `invperm[index]` and entry `i` is
    /// turned back into the variable of index `perm[i]`; the two maps
    /// cancel, so the variables are exactly those not yet seen.
    ///
    /// The result is returned referenced and the callers reference it again,
    /// so `Cudd_SplitSet` leaks one reference per call of this function
    /// (C behaviour, kept: the difftest compares the node counters).
    #[doc(alias = "selectMintermsFromUniverse")]
    fn select_minterms_from_universe(&mut self, var_seen: &[i32], n: f64) -> Option<DdNode> {
        let size = self.size;
        let one = self.dd_one();
        let zero = one.not();

        /* Count the number of variables not encountered so far in procedure
        ** cuddSplitSetRecur.
        */
        let mut num_vars = 0;
        for i in (0..size).rev() {
            if var_seen[i as usize] == 0 {
                num_vars += 1;
            }
        }
        let mut vars: Vec<DdNode> = Vec::with_capacity(num_vars as usize);
        for i in (0..size).rev() {
            if var_seen[i as usize] == 0 {
                let v = self.cudd_unique_inter(self.perm[i as usize], one, zero).expect("cuddUniqueInter");
                self.cudd_ref(v);
                vars.push(v);
            }
        }

        /* Compute a function which has n minterms and depends on at most
        ** numVars variables.
        */
        let result = self.minterms_from_universe(&vars, num_vars, n, 0);
        if let Some(r) = result {
            self.cudd_ref(r);
        }

        for &v in vars.iter() {
            self.recursive_deref(v);
        }

        result
    }

    /// Port of `mintermsFromUniverse`: recursive procedure to extract n
    /// minterms from constant 1.
    #[doc(alias = "mintermsFromUniverse")]
    fn minterms_from_universe(&mut self, vars: &[DdNode], num_vars: i32, n: f64, index: i32) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = one.not();

        let max = 2.0f64.powf(num_vars as f64);
        let max2 = max / 2.0;

        if n == max {
            return Some(one);
        }
        if n == 0.0 {
            return Some(zero);
        }
        /* if n == 2^(numVars-1), return a single variable */
        if n == max2 {
            return Some(vars[index as usize]);
        }
        let q;
        let result;
        if n > max2 {
            /* When n > 2^(numVars-1), a single variable vars[index]
            ** contains 2^(numVars-1) minterms. The rest are extracted
            ** from a constant with 1 less variable.
            */
            q = self.minterms_from_universe(vars, num_vars - 1, n - max2, index + 1)?;
            self.cudd_ref(q);
            result = self.cudd_bdd_ite_recur(vars[index as usize], one, q);
        } else {
            /* When n < 2^(numVars-1), a literal of variable vars[index]
            ** is selected. The required n minterms are extracted from a
            ** constant with 1 less variable.
            */
            q = self.minterms_from_universe(vars, num_vars - 1, n, index + 1)?;
            self.cudd_ref(q);
            result = self.cudd_bdd_and_recur(vars[index as usize], q);
        }

        let result = match result {
            Some(r) => r,
            None => {
                self.recursive_deref(q);
                return None;
            }
        };
        self.cudd_ref(result);
        self.recursive_deref(q);
        self.cudd_deref(result);
        Some(result)
    }

    /// Port of `bddAnnotateMintermCount`: annotates every node in the BDD
    /// with its minterm count (stored in `table`).
    #[doc(alias = "bddAnnotateMintermCount")]
    fn bdd_annotate_minterm_count(&mut self, node: DdNode, max: f64, table: &mut StTable<DdNode, f64>) -> f64 {
        let n = node.regular();
        if self.is_constant_int(n) {
            if node == self.dd_one() {
                return max;
            } else {
                return 0.0;
            }
        }

        if let Some(&d) = table.lookup(&node) {
            return d;
        }

        let mut nv = self.cudd_t(n);
        let mut nnv = self.cudd_e(n);
        if n != node {
            nv = nv.not();
            nnv = nnv.not();
        }

        /* Recur on the two branches. */
        let min_v = self.bdd_annotate_minterm_count(nv, max, table) / 2.0;
        if min_v == CUDD_OUT_OF_MEM as f64 {
            return CUDD_OUT_OF_MEM as f64;
        }
        let min_nv = self.bdd_annotate_minterm_count(nnv, max, table) / 2.0;
        if min_nv == CUDD_OUT_OF_MEM as f64 {
            return CUDD_OUT_OF_MEM as f64;
        }
        let min_n = min_v + min_nv;

        table.insert(node, min_n);
        min_n
    }
}

