//! Functions that generate Walsh matrices and residue functions in ADD form
//! (port of `cuddAddWalsh.c`).

use super::cudd_h::{CuddErrorType, CUDD_RESIDUE_MSB, CUDD_RESIDUE_TC};
use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_addWalsh`: generates a Walsh matrix in ADD form.
    ///
    /// Returns the matrix if successful; `None` otherwise.
    #[doc(alias = "Cudd_addWalsh")]
    pub fn add_walsh(&mut self, x: &[DdNode], y: &[DdNode], n: i32) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.add_walsh_int(x, y, n);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_addResidue`: builds an ADD for the residue modulo m of
    /// an n-bit number.
    ///
    /// The modulus must be at least 2, and the number of bits at least 1.
    /// Parameter options specifies whether the MSB should be on top or the
    /// LSB; and whether the number whose residue is computed is in two's
    /// complement notation or not. The macro `CUDD_RESIDUE_DEFAULT`
    /// specifies LSB on top and unsigned number. The macro
    /// `CUDD_RESIDUE_MSB` specifies MSB on top, and the macro
    /// `CUDD_RESIDUE_TC` specifies two's complement residue. To request MSB
    /// on top and two's complement residue simultaneously, one can OR the
    /// two macros: `CUDD_RESIDUE_MSB | CUDD_RESIDUE_TC`.
    ///
    /// Returns the ADD if successful; `None` otherwise.
    #[doc(alias = "Cudd_addResidue")]
    pub fn add_residue(&mut self, n: i32, m: i32, options: i32, top: i32) -> Option<DdNode> {
        /* Sanity check. (Faithful to C, which tests `n < 1 && m < 2`.) */
        if n < 1 && m < 2 {
            return None;
        }

        let msb_lsb = options & CUDD_RESIDUE_MSB; /* MSB on top (1) or LSB on top (0) */
        let tc = options & CUDD_RESIDUE_TC; /* two's complement (1) or unsigned (0) */

        /* Allocate and initialize working arrays. A negative m makes the C
        ** ALLOC fail (the size wraps around), which C reports as an
        ** out-of-memory condition. */
        if m < 0 {
            self.error_code = CuddErrorType::MemoryOut;
            return None;
        }
        let mu = m as usize;
        let mut array: [Vec<DdNode>; 2] = [vec![DdNode::NULL; mu], vec![DdNode::NULL; mu]];

        /* Initialize residues. */
        for i in 0..mu {
            let tmp = match self.cudd_unique_const(i as f64) {
                Some(t) => t,
                None => {
                    for j in 0..i {
                        let a = array[1][j];
                        self.recursive_deref(a);
                    }
                    return None;
                }
            };
            self.cudd_ref(tmp);
            array[1][i] = tmp;
        }

        /* Main iteration. */
        let mut residue: i32 = 1; /* residue of 2**0 */
        for k in 0..n {
            /* Choose current and previous arrays. */
            let this_one = (k & 1) as usize;
            let previous = this_one ^ 1;

            /* Build an ADD projection function. */
            let index = if msb_lsb != 0 { top + n - k - 1 } else { top + k };
            let (one, zero) = (self.dd_one(), self.dd_zero());
            let var = match self.cudd_unique_inter(index, one, zero) {
                Some(v) => v,
                None => {
                    for j in 0..mu {
                        let a = array[previous][j];
                        self.recursive_deref(a);
                    }
                    return None;
                }
            };
            self.cudd_ref(var);
            for i in 0..mu {
                let t = ((i as i32 + residue) % m) as usize;
                let (a, b) = (array[previous][t], array[previous][i]);
                let tmp = match self.add_ite(var, a, b) {
                    Some(t) => t,
                    None => {
                        for j in 0..i {
                            let a = array[this_one][j];
                            self.recursive_deref(a);
                        }
                        for j in 0..mu {
                            let a = array[previous][j];
                            self.recursive_deref(a);
                        }
                        return None;
                    }
                };
                self.cudd_ref(tmp);
                array[this_one][i] = tmp;
            }

            /* One layer completed. Free the other array for the next iteration. */
            for i in 0..mu {
                let a = array[previous][i];
                self.recursive_deref(a);
            }
            self.recursive_deref(var);

            /* Update residue of 2**k. */
            residue = (2 * residue) % m;
            /* Adjust residue for MSB, if this is a two's complement number. */
            if tc != 0 && (k == n - 1) {
                residue = (m - residue) % m;
            }
        }

        /* We are only interested in the 0-residue node of the top layer. */
        let last = ((n - 1) & 1) as usize;
        for i in 1..mu {
            let a = array[last][i];
            self.recursive_deref(a);
        }
        let res = array[last][0];

        self.cudd_deref(res);

        Some(res)
    }

    /// Port of `addWalshInt` (static): implements the recursive step of
    /// `Cudd_addWalsh`.
    ///
    /// Deviation: C tests `u == NULL` (instead of `t == NULL`) after the
    /// second `Cudd_addIte` in the loop, so a failure there makes C
    /// dereference `NULL`; the port tests the result it just computed and
    /// cleans up as the C failure branch does.
    #[doc(alias = "addWalshInt")]
    fn add_walsh_int(&mut self, x: &[DdNode], y: &[DdNode], n: i32) -> Option<DdNode> {
        let one = self.dd_one();
        if n == 0 {
            return Some(one);
        }
        let nu = n as usize;

        /* Build bottom part of ADD outside loop */
        let minusone = self.cudd_unique_const(-1.0)?;
        self.cudd_ref(minusone);
        let v = match self.add_ite(y[nu - 1], minusone, one) {
            Some(v) => v,
            None => {
                self.recursive_deref(minusone);
                return None;
            }
        };
        self.cudd_ref(v);
        let mut u = match self.add_ite(x[nu - 1], v, one) {
            Some(u) => u,
            None => {
                self.recursive_deref(minusone);
                self.recursive_deref(v);
                return None;
            }
        };
        self.cudd_ref(u);
        self.recursive_deref(v);
        let mut t = DdNode::NULL;
        if n > 1 {
            let w = match self.add_ite(y[nu - 1], one, minusone) {
                Some(w) => w,
                None => {
                    self.recursive_deref(minusone);
                    self.recursive_deref(u);
                    return None;
                }
            };
            self.cudd_ref(w);
            t = match self.add_ite(x[nu - 1], w, minusone) {
                Some(t) => t,
                None => {
                    self.recursive_deref(minusone);
                    self.recursive_deref(u);
                    self.recursive_deref(w);
                    return None;
                }
            };
            self.cudd_ref(t);
            self.recursive_deref(w);
        }
        self.cudd_deref(minusone); /* minusone is in the result; it won't die */

        /* Loop to build the rest of the ADD */
        let mut i = n - 2;
        while i >= 0 {
            let iu = i as usize;
            let t1 = t;
            let u1 = u;
            let v = match self.add_ite(y[iu], t1, u1) {
                Some(v) => v,
                None => {
                    self.recursive_deref(u1);
                    self.recursive_deref(t1);
                    return None;
                }
            };
            self.cudd_ref(v);
            u = match self.add_ite(x[iu], v, u1) {
                Some(u) => u,
                None => {
                    self.recursive_deref(u1);
                    self.recursive_deref(t1);
                    self.recursive_deref(v);
                    return None;
                }
            };
            self.cudd_ref(u);
            self.recursive_deref(v);
            if i > 0 {
                let w = match self.add_ite(y[iu], u1, t1) {
                    Some(w) => w,
                    None => {
                        self.recursive_deref(u1);
                        self.recursive_deref(t1);
                        self.recursive_deref(u);
                        return None;
                    }
                };
                self.cudd_ref(w);
                t = match self.add_ite(x[iu], w, t1) {
                    Some(t) => t,
                    None => {
                        self.recursive_deref(u1);
                        self.recursive_deref(t1);
                        self.recursive_deref(u);
                        self.recursive_deref(w);
                        return None;
                    }
                };
                self.cudd_ref(t);
                self.recursive_deref(w);
            }
            self.recursive_deref(u1);
            self.recursive_deref(t1);
            i -= 1;
        }

        self.cudd_deref(u);
        Some(u)
    }
}
