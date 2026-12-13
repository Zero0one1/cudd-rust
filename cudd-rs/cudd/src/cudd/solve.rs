//! Boolean equation solver and related functions (port of `cuddSolve.c`).

use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_SolveEqn`: implements the solution of F(x,y) = 0.
    ///
    /// The y variables are the unknowns and the remaining variables are the
    /// parameters. Returns the consistency condition of the equation if
    /// successful (`None` otherwise) and the array of indices of the
    /// unknowns (C's `yIndex`, used by [`DdManager::verify_sol`]). The
    /// solutions for the y variables are returned in `g` (one referenced
    /// BDD per unknown).
    #[doc(alias = "Cudd_SolveEqn")]
    pub fn solve_eqn(&mut self, f: DdNode, y: DdNode, g: &mut [DdNode], n: i32) -> (Option<DdNode>, Vec<i32>) {
        let mut temp = vec![0i32; n as usize];

        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_solve_eqn_recur(f, y, g, n, &mut temp, 0);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();

        (res, temp)
    }

    /// Port of `Cudd_VerifySol`: checks the solution of F(x,y) = 0.
    ///
    /// This procedure substitutes the solution components for the unknowns
    /// of F and returns the resulting BDD for F. `y_index` is consumed (C
    /// frees it).
    #[doc(alias = "Cudd_VerifySol")]
    pub fn verify_sol(&mut self, f: DdNode, g: &[DdNode], y_index: Vec<i32>, n: i32) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_verify_sol(f, g, &y_index, n);
            if self.reordered != 1 {
                break;
            }
        }
        drop(y_index);
        self.timeout_handler_check();
        res
    }

    /// Port of `cuddSolveEqnRecur`: implements the recursive step of
    /// `Cudd_SolveEqn`. Returns NULL if the intermediate solution blows up
    /// or reordering occurs. The parametric solutions are stored in the
    /// array G.
    #[doc(alias = "cuddSolveEqnRecur")]
    pub(crate) fn cudd_solve_eqn_recur(
        &mut self,
        f: DdNode,
        y: DdNode,
        g: &mut [DdNode],
        n: i32,
        y_index: &mut [i32],
        i: i32,
    ) -> Option<DdNode> {
        let one = self.dd_one();
        let iu = i as usize;

        /* Base condition. */
        if y == one {
            return Some(f);
        }

        /* Cofactor of Y. */
        y_index[iu] = self.node(y).index as i32;
        let next_y = self.t(y);

        /* Universal abstraction of F with respect to the top variable index. */
        let var = self.vars[y_index[iu] as usize];
        let fm1 = match self.cudd_bdd_exist_abstract_recur(f.not(), var) {
            Some(x) => {
                let x = x.not();
                self.cudd_ref(x);
                x
            }
            None => return None,
        };

        let fn_ = match self.cudd_solve_eqn_recur(fm1, next_y, g, n, y_index, i + 1) {
            Some(x) => {
                self.cudd_ref(x);
                x
            }
            None => {
                self.recursive_deref(fm1);
                return None;
            }
        };

        let var = self.vars[y_index[iu] as usize];
        let fv = match self.cudd_cofactor_recur(f, var) {
            Some(x) => {
                self.cudd_ref(x);
                x
            }
            None => {
                self.recursive_deref(fm1);
                self.recursive_deref(fn_);
                return None;
            }
        };

        let fvbar = match self.cudd_cofactor_recur(f, var.not()) {
            Some(x) => {
                self.cudd_ref(x);
                x
            }
            None => {
                self.recursive_deref(fm1);
                self.recursive_deref(fn_);
                self.recursive_deref(fv);
                return None;
            }
        };

        /* Build i-th component of the solution. */
        let w = match self.cudd_bdd_ite_recur(var, fv.not(), fvbar) {
            Some(x) => {
                self.cudd_ref(x);
                x
            }
            None => {
                self.recursive_deref(fm1);
                self.recursive_deref(fn_);
                self.recursive_deref(fv);
                self.recursive_deref(fvbar);
                return None;
            }
        };

        let mut t = match self.cudd_bdd_restrict_recur(w, fm1.not()) {
            Some(x) => {
                self.cudd_ref(x);
                x
            }
            None => {
                self.recursive_deref(fm1);
                self.recursive_deref(fn_);
                self.recursive_deref(fv);
                self.recursive_deref(fvbar);
                self.recursive_deref(w);
                return None;
            }
        };

        self.recursive_deref(fm1);
        self.recursive_deref(w);
        self.recursive_deref(fv);
        self.recursive_deref(fvbar);

        /* Substitute components of solution already found into solution. */
        let mut j = n - 1;
        while j > i {
            let proj = self.vars[y_index[j as usize] as usize];
            let w = match self.cudd_bdd_compose_recur(t, g[j as usize], proj) {
                Some(x) => {
                    self.cudd_ref(x);
                    x
                }
                None => {
                    self.recursive_deref(fn_);
                    self.recursive_deref(t);
                    return None;
                }
            };
            self.recursive_deref(t);
            t = w;
            j -= 1;
        }
        g[iu] = t;

        self.deref(fn_);

        Some(fn_)
    }

    /// Port of `cuddVerifySol`: implements the recursive step of
    /// `Cudd_VerifySol`.
    #[doc(alias = "cuddVerifySol")]
    pub(crate) fn cudd_verify_sol(&mut self, f: DdNode, g: &[DdNode], y_index: &[i32], n: i32) -> Option<DdNode> {
        let mut r = f;
        self.cudd_ref(r);
        let mut j = n - 1;
        while j >= 0 {
            let w = match self.bdd_compose(r, g[j as usize], y_index[j as usize]) {
                Some(x) => {
                    self.cudd_ref(x);
                    x
                }
                None => return None,
            };
            self.recursive_deref(r);
            r = w;
            j -= 1;
        }

        self.cudd_deref(r);

        Some(r)
    }
}
