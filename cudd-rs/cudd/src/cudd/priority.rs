//! Priority functions (port of `cuddPriority.c`).
//!
//! `Cudd_addXeqy`, `Cudd_addHamming` and `Cudd_bddClosestCube` use the ADD
//! package (work package G3: `Cudd_addIte`, `Cudd_BddToAdd`,
//! `Cudd_addApply`, `cuddAddBddDoPattern`).

use super::add_apply::DdAop;
use super::util_add::c_double_to_int;
use super::cache::CacheOp;
use super::cudd_h::*;
use super::cudd_int::*;
use super::lcache::DdHashTable;

/// `DD_PRFP`: type of a priority function (`Cudd_Xgty`, `Cudd_Dxygtdxz`,
/// `Cudd_Dxygtdyz`), called by `Cudd_PrioritySelect` as
/// `Pifunc(dd, n, x, y, z)`.
pub type DdPrfp = fn(&mut DdManager, i32, &[DdNode], &[DdNode], &[DdNode]) -> Option<DdNode>;

impl DdManager {
    /// Calls `Cudd_bddIte(f, g, h)`; on failure dereferences `cleanup`
    /// (with `Cudd_RecursiveDeref`) and returns `None`.
    fn ite_or_deref(&mut self, f: DdNode, g: DdNode, h: DdNode, cleanup: &[DdNode]) -> Option<DdNode> {
        match self.bdd_ite(f, g, h) {
            Some(r) => Some(r),
            None => {
                for &c in cleanup {
                    self.recursive_deref(c);
                }
                None
            }
        }
    }

    /// Port of `Cudd_PrioritySelect`: selects pairs from R using a priority
    /// function.
    ///
    /// Selects pairs from a relation R(x,y) (given as a BDD) in such a way
    /// that a given x appears in one pair only. Uses a priority function to
    /// determine which y should be paired to a given x. x, y and z are
    /// vectors of BDD variables; z is optional (if `None`, the working
    /// variables are created on the fly as new variables). The priority
    /// function Pi can be passed as a BDD, or built by calling `pifunc` if
    /// `pi` is `None`. Returns a pointer to the selected function if
    /// successful; `None` otherwise.
    #[doc(alias = "Cudd_PrioritySelect")]
    #[allow(clippy::too_many_arguments)]
    pub fn priority_select(
        &mut self,
        r: DdNode,
        x: &[DdNode],
        y: &[DdNode],
        z: Option<&[DdNode]>,
        pi: Option<DdNode>,
        n: i32,
        pifunc: Option<DdPrfp>,
    ) -> Option<DdNode> {
        let mut res: Option<DdNode> = None;
        let mut zcube: Option<DdNode> = None;
        let mut created_pi = false;
        let mut pi = pi;
        let created_z: Vec<DdNode>;

        /* Create z variables if needed. */
        let z: &[DdNode] = match z {
            Some(z) => z,
            None => {
                if pi.is_some() {
                    return None;
                }
                let mut zz = Vec::with_capacity(n as usize);
                let mut ok = true;
                for _ in 0..n {
                    if self.size >= CUDD_MAXINDEX as i32 - 1 {
                        ok = false;
                        break;
                    }
                    let one = self.dd_one();
                    match self.cudd_unique_inter(self.size, one, one.not()) {
                        Some(v) => zz.push(v),
                        None => {
                            ok = false;
                            break;
                        }
                    }
                }
                if !ok {
                    return None;
                }
                created_z = zz;
                &created_z
            }
        };

        'endgame: {
            /* Create priority function BDD if needed. */
            let pi_node = match pi {
                Some(p) => p,
                None => {
                    let f = pifunc.expect("Cudd_PrioritySelect: Pi and Pifunc are both NULL");
                    let p = match f(self, n, x, y, z) {
                        Some(p) => p,
                        None => break 'endgame,
                    };
                    created_pi = true;
                    self.cudd_ref(p);
                    pi = Some(p);
                    p
                }
            };

            /* Initialize abstraction cube. */
            let mut zc = self.dd_one();
            self.cudd_ref(zc);
            zcube = Some(zc);
            let mut i = n - 1;
            while i >= 0 {
                let tmpp = match self.bdd_and(z[i as usize], zc) {
                    Some(t) => t,
                    None => break 'endgame,
                };
                self.cudd_ref(tmpp);
                self.recursive_deref(zc);
                zc = tmpp;
                zcube = Some(zc);
                i -= 1;
            }

            /* Compute subset of (x,y) pairs. */
            let rxz = match self.bdd_swap_variables(r, y, z, n) {
                Some(t) => t,
                None => break 'endgame,
            };
            self.cudd_ref(rxz);
            let q = match self.bdd_and_abstract(rxz, pi_node, zc) {
                Some(q) => q,
                None => {
                    self.recursive_deref(rxz);
                    break 'endgame;
                }
            };
            self.cudd_ref(q);
            self.recursive_deref(rxz);
            let rr = match self.bdd_and(r, q.not()) {
                Some(rr) => rr,
                None => {
                    self.recursive_deref(q);
                    break 'endgame;
                }
            };
            self.cudd_ref(rr);
            res = Some(rr);
            self.recursive_deref(q);
        }

        /* endgame: */
        if let Some(zc) = zcube {
            self.recursive_deref(zc);
        }
        if created_pi {
            self.recursive_deref(pi.unwrap());
        }
        if let Some(r) = res {
            self.cudd_deref(r);
        }
        res
    }

    /// Port of `Cudd_Xgty`: generates a BDD for the function x &gt; y.
    ///
    /// Both x and y are N-bit numbers, x\[0\] x\[1\] ... x\[N-1\] and
    /// y\[0\] y\[1\] ... y\[N-1\], with 0 the most significant bit. The BDD
    /// is built bottom-up. It has 3*N-1 internal nodes, if the variables are
    /// ordered as follows: x\[0\] y\[0\] x\[1\] y\[1\] ... x\[N-1\]
    /// y\[N-1\]. Argument z is not used by `Cudd_Xgty`: it is included to
    /// make it call-compatible to `Cudd_Dxygtdxz` and `Cudd_Dxygtdyz`.
    #[doc(alias = "Cudd_Xgty")]
    pub fn xgty(&mut self, n: i32, z: &[DdNode], x: &[DdNode], y: &[DdNode]) -> Option<DdNode> {
        let _ = z; /* avoid warning */
        let nn = n as usize;

        /* Build bottom part of BDD outside loop. */
        let mut u = self.bdd_and(x[nn - 1], y[nn - 1].not())?;
        self.cudd_ref(u);

        /* Loop to build the rest of the BDD. */
        let mut i = n - 2;
        while i >= 0 {
            let iu = i as usize;
            let v = match self.bdd_and(y[iu], u.not()) {
                Some(v) => v,
                None => {
                    self.recursive_deref(u);
                    return None;
                }
            };
            self.cudd_ref(v);
            let w = match self.bdd_and(y[iu].not(), u) {
                Some(w) => w,
                None => {
                    self.recursive_deref(u);
                    self.recursive_deref(v);
                    return None;
                }
            };
            self.cudd_ref(w);
            self.recursive_deref(u);
            u = self.ite_or_deref(x[iu], v.not(), w, &[v, w])?;
            self.cudd_ref(u);
            self.recursive_deref(v);
            self.recursive_deref(w);
            i -= 1;
        }
        self.cudd_deref(u);
        Some(u)
    }

    /// Port of `Cudd_Xeqy`: generates a BDD for the function x==y.
    ///
    /// Both x and y are N-bit numbers, x\[0\] x\[1\] ... x\[N-1\] and
    /// y\[0\] y\[1\] ... y\[N-1\]. The BDD is built bottom-up. It has 3*N-1
    /// internal nodes, if the variables are ordered as follows: x\[0\]
    /// y\[0\] x\[1\] y\[1\] ... x\[N-1\] y\[N-1\].
    #[doc(alias = "Cudd_Xeqy")]
    pub fn xeqy(&mut self, n: i32, x: &[DdNode], y: &[DdNode]) -> Option<DdNode> {
        let nn = n as usize;

        /* Build bottom part of BDD outside loop. */
        let mut u = self.bdd_ite(x[nn - 1], y[nn - 1], y[nn - 1].not())?;
        self.cudd_ref(u);

        /* Loop to build the rest of the BDD. */
        let mut i = n - 2;
        while i >= 0 {
            let iu = i as usize;
            let v = match self.bdd_and(y[iu], u) {
                Some(v) => v,
                None => {
                    self.recursive_deref(u);
                    return None;
                }
            };
            self.cudd_ref(v);
            let w = match self.bdd_and(y[iu].not(), u) {
                Some(w) => w,
                None => {
                    self.recursive_deref(u);
                    self.recursive_deref(v);
                    return None;
                }
            };
            self.cudd_ref(w);
            self.recursive_deref(u);
            u = self.ite_or_deref(x[iu], v, w, &[v, w])?;
            self.cudd_ref(u);
            self.recursive_deref(v);
            self.recursive_deref(w);
            i -= 1;
        }
        self.cudd_deref(u);
        Some(u)
    }

    /// Port of `Cudd_Dxygtdxz`: generates a BDD for the function d(x,y)
    /// &gt; d(x,z).
    ///
    /// x, y, and z are N-bit numbers, x\[0\] x\[1\] ... x\[N-1\], y\[0\]
    /// y\[1\] ... y\[N-1\], and z\[0\] z\[1\] ... z\[N-1\], with 0 the most
    /// significant bit. The distance d(x,y) is defined as
    /// sum_{i=0}^{N-1}(|x_i - y_i| * 2^{N-i-1}). The BDD is built
    /// bottom-up. It has 7*N-3 internal nodes, if the variables are ordered
    /// as follows: x\[0\] y\[0\] z\[0\] x\[1\] y\[1\] z\[1\] ... x\[N-1\]
    /// y\[N-1\] z\[N-1\].
    #[doc(alias = "Cudd_Dxygtdxz")]
    pub fn dxygtdxz(&mut self, n: i32, x: &[DdNode], y: &[DdNode], z: &[DdNode]) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = one.not();
        let nn = n as usize;

        /* Build bottom part of BDD outside loop. */
        let y1_ = self.bdd_ite(y[nn - 1], one, z[nn - 1].not())?;
        self.cudd_ref(y1_);
        let y2 = self.ite_or_deref(y[nn - 1], z[nn - 1], one, &[y1_])?;
        self.cudd_ref(y2);
        let mut x1 = self.ite_or_deref(x[nn - 1], y1_, y2, &[y1_, y2])?;
        self.cudd_ref(x1);
        self.recursive_deref(y1_);
        self.recursive_deref(y2);

        /* Loop to build the rest of the BDD. */
        let mut i = n - 2;
        while i >= 0 {
            let iu = i as usize;
            let z1 = self.ite_or_deref(z[iu], one, x1.not(), &[x1])?;
            self.cudd_ref(z1);
            let z2 = self.ite_or_deref(z[iu], x1, one, &[x1, z1])?;
            self.cudd_ref(z2);
            let z3 = self.ite_or_deref(z[iu], one, x1, &[x1, z1, z2])?;
            self.cudd_ref(z3);
            let z4 = self.ite_or_deref(z[iu], x1, zero, &[x1, z1, z2, z3])?;
            self.cudd_ref(z4);
            self.recursive_deref(x1);
            let y1_ = self.ite_or_deref(y[iu], z2, z1.not(), &[z1, z2, z3, z4])?;
            self.cudd_ref(y1_);
            let y2 = self.ite_or_deref(y[iu], z4, z3, &[z1, z2, z3, z4, y1_])?;
            self.cudd_ref(y2);
            self.recursive_deref(z1);
            self.recursive_deref(z2);
            self.recursive_deref(z3);
            self.recursive_deref(z4);
            x1 = self.ite_or_deref(x[iu], y1_, y2, &[y1_, y2])?;
            self.cudd_ref(x1);
            self.recursive_deref(y1_);
            self.recursive_deref(y2);
            i -= 1;
        }
        self.cudd_deref(x1);
        Some(x1.not())
    }

    /// Port of `Cudd_Dxygtdyz`: generates a BDD for the function d(x,y)
    /// &gt; d(y,z).
    ///
    /// x, y, and z are N-bit numbers, x\[0\] x\[1\] ... x\[N-1\], y\[0\]
    /// y\[1\] ... y\[N-1\], and z\[0\] z\[1\] ... z\[N-1\], with 0 the most
    /// significant bit. The distance d(x,y) is defined as
    /// sum_{i=0}^{N-1}(|x_i - y_i| * 2^{N-i-1}). The BDD is built
    /// bottom-up. It has 7*N-3 internal nodes, if the variables are ordered
    /// as follows: x\[0\] y\[0\] z\[0\] x\[1\] y\[1\] z\[1\] ... x\[N-1\]
    /// y\[N-1\] z\[N-1\].
    #[doc(alias = "Cudd_Dxygtdyz")]
    pub fn dxygtdyz(&mut self, n: i32, x: &[DdNode], y: &[DdNode], z: &[DdNode]) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = one.not();
        let nn = n as usize;

        /* Build bottom part of BDD outside loop. */
        let y1_ = self.bdd_ite(y[nn - 1], one, z[nn - 1])?;
        self.cudd_ref(y1_);
        let y2 = self.ite_or_deref(y[nn - 1], z[nn - 1], zero, &[y1_])?;
        self.cudd_ref(y2);
        let mut x1 = self.ite_or_deref(x[nn - 1], y1_, y2.not(), &[y1_, y2])?;
        self.cudd_ref(x1);
        self.recursive_deref(y1_);
        self.recursive_deref(y2);

        /* Loop to build the rest of the BDD. */
        let mut i = n - 2;
        while i >= 0 {
            let iu = i as usize;
            let z1 = self.ite_or_deref(z[iu], x1, zero, &[x1])?;
            self.cudd_ref(z1);
            let z2 = self.ite_or_deref(z[iu], x1, one, &[x1, z1])?;
            self.cudd_ref(z2);
            let z3 = self.ite_or_deref(z[iu], one, x1, &[x1, z1, z2])?;
            self.cudd_ref(z3);
            let z4 = self.ite_or_deref(z[iu], one, x1.not(), &[x1, z1, z2, z3])?;
            self.cudd_ref(z4);
            self.recursive_deref(x1);
            let y1_ = self.ite_or_deref(y[iu], z2, z1, &[z1, z2, z3, z4])?;
            self.cudd_ref(y1_);
            let y2 = self.ite_or_deref(y[iu], z4, z3.not(), &[z1, z2, z3, z4, y1_])?;
            self.cudd_ref(y2);
            self.recursive_deref(z1);
            self.recursive_deref(z2);
            self.recursive_deref(z3);
            self.recursive_deref(z4);
            x1 = self.ite_or_deref(x[iu], y1_, y2.not(), &[y1_, y2])?;
            self.cudd_ref(x1);
            self.recursive_deref(y1_);
            self.recursive_deref(y2);
            i -= 1;
        }
        self.cudd_deref(x1);
        Some(x1.not())
    }

    /// Releases the partial maps of `Cudd_Inequality`/`Cudd_Disequality`
    /// after a failure (`Cudd_IterDerefBdd` of the valid entries).
    fn release_maps(&mut self, map: &[DdNode; 2], index: &[i32; 2], new_map: &[DdNode; 2], new_index: &[i32; 2], invalid: i32) {
        if index[0] != invalid {
            self.iter_deref_bdd(map[0]);
        }
        if index[1] != invalid {
            self.iter_deref_bdd(map[1]);
        }
        if new_index[0] != invalid {
            self.iter_deref_bdd(new_map[0]);
        }
        if new_index[1] != invalid {
            self.iter_deref_bdd(new_map[1]);
        }
    }

    /// Port of `Cudd_Inequality`: generates a BDD for the function x - y
    /// &ge; c.
    ///
    /// Both x and y are N-bit numbers, x\[0\] x\[1\] ... x\[N-1\] and
    /// y\[0\] y\[1\] ... y\[N-1\], with 0 the most significant bit. The BDD
    /// is built bottom-up. It has a linear number of nodes if the variables
    /// are ordered as follows: x\[0\] y\[0\] x\[1\] y\[1\] ... x\[N-1\]
    /// y\[N-1\].
    #[doc(alias = "Cudd_Inequality")]
    pub fn inequality(&mut self, n: i32, c: i32, x: &[DdNode], y: &[DdNode]) -> Option<DdNode> {
        /* The nodes at level i represent values of the difference that are
        ** multiples of 2^i.  We use variables with names starting with k
        ** to denote the multipliers of 2^i in such multiples. */
        let mut k_true = c;
        // Computed before the terminal-case return: C wraps for c = INT_MIN.
        let mut k_false = c.wrapping_sub(1);
        /* Mask used to compute the ceiling function.  Since we divide by 2^i,
        ** we want to know whether the dividend is a multiple of 2^i.  If it is,
        ** then ceiling and floor coincide; otherwise, they differ by one. */
        let mut mask: i32 = 1;
        let mut f: DdNode = DdNode::NULL; /* the eventual result */
        let one = self.dd_one();
        let zero = one.not();

        /* This should never happen. */
        if n < 0 {
            return None;
        }

        /* If there are no bits, both operands are 0.  The result depends on c. */
        if n == 0 {
            return Some(if c >= 0 { one } else { zero });
        }

        /* Two x-labeled nodes are created at most at each iteration.  They are
        ** stored, along with their k values, in these variables.  At each level,
        ** the old nodes are freed and the new nodes are copied into the old map.
        */
        let mut map: [DdNode; 2] = [DdNode::NULL, DdNode::NULL];
        let invalid_index: i32 = 1i32.wrapping_shl((n - 1) as u32);
        let mut index: [i32; 2] = [invalid_index, invalid_index];

        /* The maximum or the minimum difference comparing to c can generate the terminal case */
        if (1i32.wrapping_shl(n as u32)).wrapping_sub(1) < c {
            return Some(zero);
        } else if (1i32.wrapping_shl(n as u32)).wrapping_neg().wrapping_add(1) >= c {
            return Some(one);
        }

        /* Build the result bottom up. */
        for i in 1..=n {
            let mut new_map: [DdNode; 2] = [DdNode::NULL, DdNode::NULL];
            let mut new_index: [i32; 2] = [invalid_index, invalid_index];

            let k_true_lower = k_true;
            let k_false_lower = k_false;
            /* kTrue = ceiling((c-1)/2^i) + 1 */
            k_true = ((c - 1) >> i) + ((c & mask) != 1) as i32 + 1;
            mask = (mask << 1) | 1;
            /* kFalse = floor(c/2^i) - 1 */
            k_false = (c >> i) - 1;

            let mut j = k_false + 1;
            while j < k_true {
                /* Skip if node is not reachable from top of BDD. */
                let lim = 1i32.wrapping_shl((n - i) as u32);
                if j >= lim || j <= -lim {
                    j += 1;
                    continue;
                }

                let pick = |child: i32, map: &[DdNode; 2], index: &[i32; 2]| -> DdNode {
                    if child >= k_true_lower {
                        one
                    } else if child <= k_false_lower {
                        zero
                    } else {
                        assert!(child == index[0] || child == index[1]);
                        if child == index[0] {
                            map[0]
                        } else {
                            map[1]
                        }
                    }
                };
                /* Find f- */
                let fminus = pick((j << 1) - 1, &map, &index);
                /* Find f= */
                let fequal = pick(j << 1, &map, &index);
                /* Find f+ */
                let fplus = pick((j << 1) + 1, &map, &index);

                /* Build new nodes. */
                let yv = y[(n - i) as usize];
                let g1 = match self.bdd_ite(yv, fequal, fplus) {
                    Some(g) => g,
                    None => {
                        self.release_maps(&map, &index, &new_map, &new_index, invalid_index);
                        return None;
                    }
                };
                self.cudd_ref(g1);
                let g0 = match self.bdd_ite(yv, fminus, fequal) {
                    Some(g) => g,
                    None => {
                        self.iter_deref_bdd(g1);
                        self.release_maps(&map, &index, &new_map, &new_index, invalid_index);
                        return None;
                    }
                };
                self.cudd_ref(g0);
                f = match self.bdd_ite(x[(n - i) as usize], g1, g0) {
                    Some(f) => f,
                    None => {
                        self.iter_deref_bdd(g1);
                        self.iter_deref_bdd(g0);
                        self.release_maps(&map, &index, &new_map, &new_index, invalid_index);
                        return None;
                    }
                };
                self.cudd_ref(f);
                self.iter_deref_bdd(g1);
                self.iter_deref_bdd(g0);

                /* Save newly computed node in map. */
                assert!(new_index[0] == invalid_index || new_index[1] == invalid_index);
                if new_index[0] == invalid_index {
                    new_index[0] = j;
                    new_map[0] = f;
                } else {
                    new_index[1] = j;
                    new_map[1] = f;
                }
                j += 1;
            }

            /* Copy new map to map. */
            if index[0] != invalid_index {
                self.iter_deref_bdd(map[0]);
            }
            if index[1] != invalid_index {
                self.iter_deref_bdd(map[1]);
            }
            map = new_map;
            index = new_index;
        }

        self.cudd_deref(f);
        Some(f)
    }

    /// Port of `Cudd_Disequality`: generates a BDD for the function x - y
    /// != c.
    ///
    /// Both x and y are N-bit numbers, x\[0\] x\[1\] ... x\[N-1\] and
    /// y\[0\] y\[1\] ... y\[N-1\], with 0 the most significant bit. The BDD
    /// is built bottom-up. It has a linear number of nodes if the variables
    /// are ordered as follows: x\[0\] y\[0\] x\[1\] y\[1\] ... x\[N-1\]
    /// y\[N-1\].
    #[doc(alias = "Cudd_Disequality")]
    pub fn disequality(&mut self, n: i32, c: i32, x: &[DdNode], y: &[DdNode]) -> Option<DdNode> {
        /* The nodes at level i represent values of the difference that are
        ** multiples of 2^i.  We use variables with names starting with k
        ** to denote the multipliers of 2^i in such multiples. */
        // Computed before the terminal-case return: C wraps for c = INT_MAX
        // and c = INT_MIN.
        let mut k_true_lb = c.wrapping_add(1);
        let mut k_true_ub = c.wrapping_sub(1);
        let k_false = c;
        /* Mask used to compute the ceiling function.  Since we divide by 2^i,
        ** we want to know whether the dividend is a multiple of 2^i.  If it is,
        ** then ceiling and floor coincide; otherwise, they differ by one. */
        let mut mask: i32 = 1;
        let mut f: DdNode = DdNode::NULL; /* the eventual result */
        let one = self.dd_one();
        let zero = one.not();

        /* This should never happen. */
        if n < 0 {
            return None;
        }

        /* If there are no bits, both operands are 0.  The result depends on c. */
        if n == 0 {
            return Some(if c != 0 { one } else { zero });
        }

        /* Two x-labeled nodes are created at most at each iteration.  They are
        ** stored, along with their k values, in these variables.  At each level,
        ** the old nodes are freed and the new nodes are copied into the old map.
        */
        let mut map: [DdNode; 2] = [DdNode::NULL, DdNode::NULL];
        let invalid_index: i32 = 1i32.wrapping_shl((n - 1) as u32);
        let mut index: [i32; 2] = [invalid_index, invalid_index];

        /* The maximum or the minimum difference comparing to c can generate the terminal case */
        if (1i32.wrapping_shl(n as u32)).wrapping_sub(1) < c
            || (1i32.wrapping_shl(n as u32)).wrapping_neg().wrapping_add(1) > c
        {
            return Some(one);
        }

        /* Build the result bottom up. */
        for i in 1..=n {
            let mut new_map: [DdNode; 2] = [DdNode::NULL, DdNode::NULL];
            let mut new_index: [i32; 2] = [invalid_index, invalid_index];

            let k_true_lb_lower = k_true_lb;
            let k_true_ub_lower = k_true_ub;
            /* kTrueLb = floor((c-1)/2^i) + 2 */
            k_true_lb = ((c - 1) >> i) + 2;
            /* kTrueUb = ceiling((c+1)/2^i) - 2 */
            k_true_ub = ((c + 1) >> i) + (((c + 2) & mask) != 1) as i32 - 2;
            mask = (mask << 1) | 1;

            let mut j = k_true_ub + 1;
            while j < k_true_lb {
                /* Skip if node is not reachable from top of BDD. */
                let lim = 1i32.wrapping_shl((n - i) as u32);
                if j >= lim || j <= -lim {
                    j += 1;
                    continue;
                }

                let pick = |child: i32, map: &[DdNode; 2], index: &[i32; 2]| -> DdNode {
                    if child >= k_true_lb_lower || child <= k_true_ub_lower {
                        one
                    } else if i == 1 && child == k_false {
                        zero
                    } else {
                        assert!(child == index[0] || child == index[1]);
                        if child == index[0] {
                            map[0]
                        } else {
                            map[1]
                        }
                    }
                };
                /* Find f- */
                let fminus = pick((j << 1) - 1, &map, &index);
                /* Find f= */
                let fequal = pick(j << 1, &map, &index);
                /* Find f+ */
                let fplus = pick((j << 1) + 1, &map, &index);

                /* Build new nodes. */
                let yv = y[(n - i) as usize];
                let g1 = match self.bdd_ite(yv, fequal, fplus) {
                    Some(g) => g,
                    None => {
                        self.release_maps(&map, &index, &new_map, &new_index, invalid_index);
                        return None;
                    }
                };
                self.cudd_ref(g1);
                let g0 = match self.bdd_ite(yv, fminus, fequal) {
                    Some(g) => g,
                    None => {
                        self.iter_deref_bdd(g1);
                        self.release_maps(&map, &index, &new_map, &new_index, invalid_index);
                        return None;
                    }
                };
                self.cudd_ref(g0);
                f = match self.bdd_ite(x[(n - i) as usize], g1, g0) {
                    Some(f) => f,
                    None => {
                        self.iter_deref_bdd(g1);
                        self.iter_deref_bdd(g0);
                        self.release_maps(&map, &index, &new_map, &new_index, invalid_index);
                        return None;
                    }
                };
                self.cudd_ref(f);
                self.iter_deref_bdd(g1);
                self.iter_deref_bdd(g0);

                /* Save newly computed node in map. */
                assert!(new_index[0] == invalid_index || new_index[1] == invalid_index);
                if new_index[0] == invalid_index {
                    new_index[0] = j;
                    new_map[0] = f;
                } else {
                    new_index[1] = j;
                    new_map[1] = f;
                }
                j += 1;
            }

            /* Copy new map to map. */
            if index[0] != invalid_index {
                self.iter_deref_bdd(map[0]);
            }
            if index[1] != invalid_index {
                self.iter_deref_bdd(map[1]);
            }
            map = new_map;
            index = new_index;
        }

        self.cudd_deref(f);
        Some(f)
    }

    /// Port of `Cudd_bddInterval`: generates a BDD for the function lowerB
    /// &le; x &le; upperB.
    ///
    /// x is an N-bit number, x\[0\] x\[1\] ... x\[N-1\], with 0 the most
    /// significant bit (important!). The number of variables N should be
    /// sufficient to represent the bounds; otherwise, the bounds are
    /// truncated to their N least significant bits. Two BDDs are built
    /// bottom-up for lowerB &le; x and x &le; upperB, and they are finally
    /// conjoined.
    #[doc(alias = "Cudd_bddInterval")]
    pub fn bdd_interval(&mut self, n: i32, x: &[DdNode], lower_b: u32, upper_b: u32) -> Option<DdNode> {
        let (mut lower_b, mut upper_b) = (lower_b, upper_b);
        let one = self.dd_one();
        let zero = one.not();

        let mut rl = one;
        self.cudd_ref(rl);
        let mut ru = one;
        self.cudd_ref(ru);

        /* Loop to build the rest of the BDDs. */
        let mut i = n - 1;
        while i >= 0 {
            let xi = x[i as usize];
            let vl = match self.bdd_ite(
                xi,
                if lower_b & 1 != 0 { rl } else { one },
                if lower_b & 1 != 0 { zero } else { rl },
            ) {
                Some(v) => v,
                None => {
                    self.iter_deref_bdd(rl);
                    self.iter_deref_bdd(ru);
                    return None;
                }
            };
            self.cudd_ref(vl);
            self.iter_deref_bdd(rl);
            rl = vl;
            lower_b >>= 1;
            let vu = match self.bdd_ite(
                xi,
                if upper_b & 1 != 0 { ru } else { zero },
                if upper_b & 1 != 0 { one } else { ru },
            ) {
                Some(v) => v,
                None => {
                    self.iter_deref_bdd(rl);
                    self.iter_deref_bdd(ru);
                    return None;
                }
            };
            self.cudd_ref(vu);
            self.iter_deref_bdd(ru);
            ru = vu;
            upper_b >>= 1;
            i -= 1;
        }

        /* Conjoin the two bounds. */
        let r = match self.bdd_and(rl, ru) {
            Some(r) => r,
            None => {
                self.iter_deref_bdd(rl);
                self.iter_deref_bdd(ru);
                return None;
            }
        };
        self.cudd_ref(r);
        self.iter_deref_bdd(rl);
        self.iter_deref_bdd(ru);
        self.cudd_deref(r);
        Some(r)
    }

    /// Port of `Cudd_CProjection`: computes the compatible projection of R
    /// with respect to cube Y.
    ///
    /// Returns the projection if successful; `None` otherwise. For a
    /// comparison between `Cudd_CProjection` and `Cudd_PrioritySelect`, see
    /// the documentation of the latter.
    #[doc(alias = "Cudd_CProjection")]
    pub fn c_projection(&mut self, r: DdNode, y: DdNode) -> Option<DdNode> {
        if self.check_cube(y) == 0 {
            let _ = std::io::Write::write_all(
                &mut self.err,
                b"Error: The third argument of Cudd_CProjection should be a cube\n",
            );
            self.error_code = CuddErrorType::InvalidArg;
            return None;
        }

        /* Compute the support of Y, which is used by the abstraction step
        ** in cuddCProjectionRecur.
        */
        let support = self.support(y)?;
        self.cudd_ref(support);

        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_c_projection_recur(r, y, support);
            if self.reordered != 1 {
                break;
            }
        }

        let res = match res {
            Some(res) => res,
            None => {
                self.recursive_deref(support);
                self.timeout_handler_check();
                return None;
            }
        };
        self.cudd_ref(res);
        self.recursive_deref(support);
        self.cudd_deref(res);

        Some(res)
    }

    /// Port of `Cudd_MinHammingDist`: returns the minimum Hamming distance
    /// between f and minterm.
    ///
    /// The function is given as a BDD; the minterm is given as an array of
    /// integers, one for each variable in the manager. Returns the minimum
    /// distance if it is less than the upper bound; the upper bound if the
    /// minimum distance is at least as large; `CUDD_OUT_OF_MEM` in case of
    /// failure.
    #[doc(alias = "Cudd_MinHammingDist")]
    pub fn min_hamming_dist(&mut self, f: DdNode, minterm: &[i32], upper_bound: i32) -> i32 {
        let mut table = match DdHashTable::cudd_hash_table_init(self, 1, 2) {
            Some(t) => t,
            None => return CUDD_OUT_OF_MEM,
        };
        let epsilon = self.read_epsilon();
        self.set_epsilon(0.0);
        let res = self.cudd_min_hamming_dist_recur(f, minterm, &mut table, upper_bound);
        table.cudd_hash_table_quit(self);
        self.set_epsilon(epsilon);

        res
    }

    /*-----------------------------------------------------------------------*/
    /* Internal functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddCProjectionRecur`: performs the recursive step of
    /// `Cudd_CProjection`. Returns the projection if successful; `None`
    /// otherwise.
    #[doc(alias = "cuddCProjectionRecur")]
    pub(crate) fn cudd_c_projection_recur(&mut self, r: DdNode, y: DdNode, ysupp: DdNode) -> Option<DdNode> {
        let one = self.dd_one();

        if y == one {
            return Some(r);
        }

        if r == one.not() {
            return Some(r);
        }

        if let Some(res) = self.cudd_cache_lookup2(CacheOp::CProjection, r, y) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let rr = r.regular();
        let top_r = self.cudd_i(self.node(rr).index);
        let yr = y.regular();
        let top_y = self.cudd_i(self.node(yr).index);

        let top = std::cmp::min(top_r, top_y);

        /* Compute the cofactors of R */
        let mut index = self.node(rr).index;
        let (rt, re) = if top_r == top {
            let (mut rt, mut re) = (self.cudd_t(rr), self.cudd_e(rr));
            if rr != r {
                rt = rt.not();
                re = re.not();
            }
            (rt, re)
        } else {
            (r, r)
        };

        let res;
        if top_y > top {
            /* Y does not depend on the current top variable.
            ** We just need to compute the results on the two cofactors of R
            ** and make them the children of a node labeled r->index.
            */
            let res1 = self.cudd_c_projection_recur(rt, y, ysupp)?;
            self.cudd_ref(res1);
            let res2 = match self.cudd_c_projection_recur(re, y, ysupp) {
                Some(x) => x,
                None => {
                    self.recursive_deref(res1);
                    return None;
                }
            };
            self.cudd_ref(res2);
            let var = self.vars[index as usize];
            res = match self.cudd_bdd_ite_recur(var, res1, res2) {
                Some(x) => x,
                None => {
                    self.recursive_deref(res1);
                    self.recursive_deref(res2);
                    return None;
                }
            };
            /* If we have reached this point, res1 and res2 are now
            ** incorporated in res. cuddDeref is therefore sufficient.
            */
            self.cudd_deref(res1);
            self.cudd_deref(res2);
        } else {
            /* Compute the cofactors of Y */
            index = self.node(yr).index;
            let (mut yt, mut ye) = (self.cudd_t(yr), self.cudd_e(yr));
            if yr != y {
                yt = yt.not();
                ye = ye.not();
            }
            let (alpha, yrest, ra, ran);
            if yt == one.not() {
                alpha = self.vars[index as usize].not();
                yrest = ye;
                ra = re;
                ran = rt;
            } else {
                alpha = self.vars[index as usize];
                yrest = yt;
                ra = rt;
                ran = re;
            }
            let ysupp_t = self.cudd_t(ysupp);
            let gamma = self.cudd_bdd_exist_abstract_recur(ra, ysupp_t)?;
            if gamma == one {
                let res1 = self.cudd_c_projection_recur(ra, yrest, ysupp_t)?;
                self.cudd_ref(res1);
                res = match self.cudd_bdd_and_recur(alpha, res1) {
                    Some(x) => x,
                    None => {
                        self.recursive_deref(res1);
                        return None;
                    }
                };
                self.cudd_deref(res1);
            } else if gamma == one.not() {
                let res1 = self.cudd_c_projection_recur(ran, yrest, ysupp_t)?;
                self.cudd_ref(res1);
                res = match self.cudd_bdd_and_recur(alpha.not(), res1) {
                    Some(x) => x,
                    None => {
                        self.recursive_deref(res1);
                        return None;
                    }
                };
                self.cudd_deref(res1);
            } else {
                self.cudd_ref(gamma);
                let res_a = match self.cudd_c_projection_recur(ran, yrest, ysupp_t) {
                    Some(x) => x,
                    None => {
                        self.recursive_deref(gamma);
                        return None;
                    }
                };
                self.cudd_ref(res_a);
                let res2 = match self.cudd_bdd_and_recur(gamma.not(), res_a) {
                    Some(x) => x,
                    None => {
                        self.recursive_deref(gamma);
                        self.recursive_deref(res_a);
                        return None;
                    }
                };
                self.cudd_ref(res2);
                self.recursive_deref(gamma);
                self.recursive_deref(res_a);
                let res1 = match self.cudd_c_projection_recur(ra, yrest, ysupp_t) {
                    Some(x) => x,
                    None => {
                        self.recursive_deref(res2);
                        return None;
                    }
                };
                self.cudd_ref(res1);
                res = match self.cudd_bdd_ite_recur(alpha, res1, res2) {
                    Some(x) => x,
                    None => {
                        self.recursive_deref(res1);
                        self.recursive_deref(res2);
                        return None;
                    }
                };
                self.cudd_deref(res1);
                self.cudd_deref(res2);
            }
        }

        self.cudd_cache_insert2(CacheOp::CProjection, r, y, res);

        Some(res)
    }

    /// Port of `cuddBddClosestCube`: performs the recursive step of
    /// `Cudd_bddClosestCube`.
    ///
    /// Returns the cube if successful; `None` otherwise. The cube and the
    /// distance are combined into an ADD: the zero child of the top node of
    /// the cube is replaced with the negative of the distance. The
    /// degenerate cases (zero and one) are treated specially because the
    /// distance is known (0 for one, and infinity for zero).
    #[doc(alias = "cuddBddClosestCube")]
    pub(crate) fn cudd_bdd_closest_cube(&mut self, f: DdNode, g: DdNode, bound: CuddValueType) -> Option<DdNode> {
        let mut bound = bound;
        let one = self.dd_one();
        let lzero = one.not();
        let azero = self.dd_zero();
        let const_index = CUDD_CONST_INDEX as f64;

        if bound < (f == g.not()) as i32 as f64 {
            return Some(azero);
        }
        /* Terminal cases. */
        if g == lzero || f == lzero {
            return Some(azero);
        }
        if f == one && g == one {
            return Some(one);
        }

        /* Check cache. */
        let ff = f.regular();
        let gg = g.regular();
        if self.node(ff).ref_ != 1 || self.node(gg).ref_ != 1 {
            if let Some(res) = self.cudd_cache_lookup2(CacheOp::BddClosestCube, f, g) {
                return Some(res);
            }
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let topf = self.cudd_i(self.node(ff).index);
        let topg = self.cudd_i(self.node(gg).index);

        /* Compute cofactors. */
        let index;
        let (ft, fe) = if topf <= topg {
            index = self.node(ff).index;
            let (mut ft, mut fe) = (self.cudd_t(ff), self.cudd_e(ff));
            if f.is_complement() {
                ft = ft.not();
                fe = fe.not();
            }
            (ft, fe)
        } else {
            index = self.node(gg).index;
            (f, f)
        };

        let (gt, ge) = if topg <= topf {
            let (mut gt, mut ge) = (self.cudd_t(gg), self.cudd_e(gg));
            if g.is_complement() {
                gt = gt.not();
                ge = ge.not();
            }
            (gt, ge)
        } else {
            (g, g)
        };

        let tt = self.cudd_bdd_closest_cube(ft, gt, bound)?;
        self.cudd_ref(tt);
        let (ctt, dtt) = match self.separate_cube(tt) {
            Some(x) => x,
            None => {
                self.recursive_deref(tt);
                return None;
            }
        };
        self.cudd_ref(ctt);
        self.recursive_deref(tt);
        let mut min_d = dtt;
        bound = dd_min_f(bound, min_d);
        let ee = match self.cudd_bdd_closest_cube(fe, ge, bound) {
            Some(x) => x,
            None => {
                self.recursive_deref(ctt);
                return None;
            }
        };
        self.cudd_ref(ee);
        let (cee, dee) = match self.separate_cube(ee) {
            Some(x) => x,
            None => {
                self.recursive_deref(ctt);
                self.recursive_deref(ee);
                return None;
            }
        };
        self.cudd_ref(cee);
        self.recursive_deref(ee);
        min_d = dd_min_f(dtt, dee);
        if min_d <= const_index {
            bound = dd_min_f(bound, min_d - 1.0);
        }

        let (cte, dte);
        if min_d > 0.0 && topf == topg {
            let te = match self.cudd_bdd_closest_cube(ft, ge, bound - 1.0) {
                Some(x) => x,
                None => {
                    self.recursive_deref(ctt);
                    self.recursive_deref(cee);
                    return None;
                }
            };
            self.cudd_ref(te);
            let (c, d) = match self.separate_cube(te) {
                Some(x) => x,
                None => {
                    self.recursive_deref(ctt);
                    self.recursive_deref(cee);
                    self.recursive_deref(te);
                    return None;
                }
            };
            self.cudd_ref(c);
            self.recursive_deref(te);
            cte = c;
            dte = d + 1.0;
            min_d = dd_min_f(min_d, dte);
        } else {
            cte = azero;
            self.cudd_ref(cte);
            dte = const_index + 1.0;
        }
        if min_d <= const_index {
            bound = dd_min_f(bound, min_d - 1.0);
        }

        let (cet, det);
        if min_d > 0.0 && topf == topg {
            let et = match self.cudd_bdd_closest_cube(fe, gt, bound - 1.0) {
                Some(x) => x,
                None => {
                    self.recursive_deref(ctt);
                    self.recursive_deref(cee);
                    self.recursive_deref(cte);
                    return None;
                }
            };
            self.cudd_ref(et);
            let (c, d) = match self.separate_cube(et) {
                Some(x) => x,
                None => {
                    self.recursive_deref(ctt);
                    self.recursive_deref(cee);
                    self.recursive_deref(cte);
                    self.recursive_deref(et);
                    return None;
                }
            };
            self.cudd_ref(c);
            self.recursive_deref(et);
            cet = c;
            det = d + 1.0;
            min_d = dd_min_f(min_d, det);
        } else {
            cet = azero;
            self.cudd_ref(cet);
            det = const_index + 1.0;
        }

        let res = if min_d == dtt {
            if dtt == dee && ctt == cee {
                self.create_result(CUDD_CONST_INDEX, 1, ctt, dtt)
            } else {
                self.create_result(index, 1, ctt, dtt)
            }
        } else if min_d == dee {
            self.create_result(index, 0, cee, dee)
        } else if min_d == dte {
            self.create_result(index, 1, cte, dte)
        } else {
            self.create_result(index, 0, cet, det)
        };
        let res = match res {
            Some(r) => r,
            None => {
                self.recursive_deref(ctt);
                self.recursive_deref(cee);
                self.recursive_deref(cte);
                self.recursive_deref(cet);
                return None;
            }
        };
        self.cudd_ref(res);
        self.recursive_deref(ctt);
        self.recursive_deref(cee);
        self.recursive_deref(cte);
        self.recursive_deref(cet);

        /* Only cache results that are different from azero to avoid
        ** storing results that depend on the value of the bound. */
        if (self.node(ff).ref_ != 1 || self.node(gg).ref_ != 1) && res != azero {
            self.cudd_cache_insert2(CacheOp::BddClosestCube, f, g, res);
        }

        self.cudd_deref(res);
        Some(res)
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddMinHammingDistRecur`: performs the recursive step of
    /// `Cudd_MinHammingDist`.
    ///
    /// It is based on the following identity. Let H(f) be the minimum
    /// Hamming distance of the minterms of f from the reference minterm.
    /// Then: H(f) = min(H(f0)+h0,H(f1)+h1) where f0 and f1 are the two
    /// cofactors of f with respect to its top variable; h0 is 1 if the
    /// minterm assigns 1 to the top variable of f; h1 is 1 if the minterm
    /// assigns 0 to the top variable of f. The upper bound on the distance
    /// is used to bound the depth of the recursion. Returns the minimum
    /// distance unless it exceeds the upper bound or computation fails.
    #[doc(alias = "cuddMinHammingDistRecur")]
    fn cudd_min_hamming_dist_recur(
        &mut self,
        f: DdNode,
        minterm: &[i32],
        table: &mut DdHashTable,
        upper_bound: i32,
    ) -> i32 {
        if upper_bound == 0 {
            return 0;
        }

        let ff = f.regular();

        if self.is_constant_int(ff) {
            let zero = self.dd_one().not();
            if f == self.background || f == zero {
                return upper_bound;
            } else {
                return 0;
            }
        }
        if let Some(res) = table.cudd_hash_table_lookup1(self, f) {
            let h = self.cudd_v(res);
            if self.node(res).ref_ == 0 {
                self.dead = self.dead.wrapping_add(1);
                self.constants.dead = self.constants.dead.wrapping_add(1);
            }
            return h as i32;
        }

        let (mut ft, mut fe) = (self.cudd_t(ff), self.cudd_e(ff));
        if f.is_complement() {
            ft = ft.not();
            fe = fe.not();
        }
        if minterm[self.node(ff).index as usize] == 0 {
            std::mem::swap(&mut ft, &mut fe);
        }

        let h_t = self.cudd_min_hamming_dist_recur(ft, minterm, table, upper_bound) as f64;
        if h_t == CUDD_OUT_OF_MEM as f64 {
            return CUDD_OUT_OF_MEM;
        }
        let h_e = if h_t == 0.0 {
            upper_bound as f64
        } else {
            let h_e = self.cudd_min_hamming_dist_recur(fe, minterm, table, upper_bound - 1) as f64;
            if h_e == CUDD_OUT_OF_MEM as f64 {
                return CUDD_OUT_OF_MEM;
            }
            h_e
        };
        let h = dd_min_f(h_t, h_e + 1.0);

        let fref = self.node(ff).ref_;
        if fref != 1 {
            let fanout = (fref as isize).wrapping_sub(1); /* cuddSatDec */
            let res = match self.cudd_unique_const(h) {
                Some(r) => r,
                None => return CUDD_OUT_OF_MEM,
            };
            if table.cudd_hash_table_insert1(self, f, res, fanout) == 0 {
                self.cudd_ref(res);
                self.recursive_deref(res);
                return CUDD_OUT_OF_MEM;
            }
        }

        h as i32
    }

    /// Port of `separateCube`: separates cube from distance. Returns the
    /// cube and the distance if successful; `None` otherwise.
    #[doc(alias = "separateCube")]
    fn separate_cube(&mut self, f: DdNode) -> Option<(DdNode, CuddValueType)> {
        /* One and zero are special cases because the distance is implied. */
        if self.is_constant_int(f) {
            let distance = if f == self.dd_one() { 0.0 } else { 1.0 + CUDD_CONST_INDEX as CuddValueType };
            return Some((f, distance));
        }

        /* Find out which branch points to the distance and replace the top
        ** node with one pointing to zero instead. */
        let t = self.cudd_t(f);
        let index = self.node(f).index as i32;
        let azero = self.dd_zero();
        if self.is_constant_int(t) && self.cudd_v(t) <= 0.0 {
            let distance = -self.cudd_v(t);
            let e = self.cudd_e(f);
            let cube = self.cudd_unique_inter(index, azero, e)?;
            Some((cube, distance))
        } else {
            let e = self.cudd_e(f);
            let distance = -self.cudd_v(e);
            let cube = self.cudd_unique_inter(index, t, azero)?;
            Some((cube, distance))
        }
    }

    /// Port of `createResult`: builds a result for cache storage. Returns a
    /// pointer to the resulting ADD if successful; `None` otherwise.
    #[doc(alias = "createResult")]
    fn create_result(&mut self, index: u32, phase: u32, cube: DdNode, distance: CuddValueType) -> Option<DdNode> {
        /* Special case.  The cube is either one or zero, and we do not
        ** add any variables.  Hence, the result is also one or zero,
        ** and the distance remains implied by the value of the constant. */
        if index == CUDD_CONST_INDEX && self.is_constant_int(cube) {
            return Some(cube);
        }

        let constant = self.cudd_unique_const(-distance)?;
        self.cudd_ref(constant);

        let res = if index == CUDD_CONST_INDEX {
            /* Replace the top node. */
            let cindex = self.node(cube).index as i32;
            if self.cudd_t(cube) == self.dd_zero() {
                let e = self.cudd_e(cube);
                self.cudd_unique_inter(cindex, constant, e)
            } else {
                let t = self.cudd_t(cube);
                self.cudd_unique_inter(cindex, t, constant)
            }
        } else {
            /* Add a new top node. */
            if phase != 0 {
                self.cudd_unique_inter(index as i32, cube, constant)
            } else {
                self.cudd_unique_inter(index as i32, constant, cube)
            }
        };
        let res = match res {
            Some(r) => r,
            None => {
                self.recursive_deref(constant);
                return None;
            }
        };
        self.cudd_deref(constant); /* safe because constant is part of res */

        Some(res)
    }
}

/// `ddMin` on doubles.
#[inline]
fn dd_min_f(x: f64, y: f64) -> f64 {
    if y < x {
        y
    } else {
        x
    }
}

impl DdManager {
    /// Port of `Cudd_addXeqy`: generates an ADD for the function x==y.
    ///
    /// This function generates an ADD for the function x==y. Both x and y
    /// are N-bit numbers, x\[0\] x\[1\] ... x\[N-1\] and y\[0\]
    /// y\[1\] ... y\[N-1\]. The ADD is built bottom-up. It has 3*N-1
    /// internal nodes, if the variables are ordered as follows: x\[0\]
    /// y\[0\] x\[1\] y\[1\] ... x\[N-1\] y\[N-1\]. Returns the ADD
    /// if successful; `None` otherwise.
    ///
    /// C checks `w` instead of `u` after the last `Cudd_addIte` of the loop
    /// (and would then reference NULL); here a failure of that call is
    /// propagated as `None`.
    #[doc(alias = "Cudd_addXeqy")]
    pub fn add_xeqy(&mut self, n: i32, x: &[DdNode], y: &[DdNode]) -> Option<DdNode> {
        let one = self.dd_one();
        let zero = self.dd_zero();
        let n = n as usize;

        /* Build bottom part of ADD outside loop. */
        let v = self.add_ite(y[n - 1], one, zero)?;
        self.cudd_ref(v);
        let w = match self.add_ite(y[n - 1], zero, one) {
            Some(w) => w,
            None => {
                self.recursive_deref(v);
                return None;
            }
        };
        self.cudd_ref(w);
        let mut u = match self.add_ite(x[n - 1], v, w) {
            Some(u) => u,
            None => {
                self.recursive_deref(v);
                self.recursive_deref(w);
                return None;
            }
        };
        self.cudd_ref(u);
        self.recursive_deref(v);
        self.recursive_deref(w);

        /* Loop to build the rest of the ADD. */
        let mut i = n as i64 - 2;
        while i >= 0 {
            let iu = i as usize;
            let v = match self.add_ite(y[iu], u, zero) {
                Some(v) => v,
                None => {
                    self.recursive_deref(u);
                    return None;
                }
            };
            self.cudd_ref(v);
            let w = match self.add_ite(y[iu], zero, u) {
                Some(w) => w,
                None => {
                    self.recursive_deref(u);
                    self.recursive_deref(v);
                    return None;
                }
            };
            self.cudd_ref(w);
            self.recursive_deref(u);
            u = match self.add_ite(x[iu], v, w) {
                Some(u) => u,
                None => {
                    self.recursive_deref(v);
                    self.recursive_deref(w);
                    return None;
                }
            };
            self.cudd_ref(u);
            self.recursive_deref(v);
            self.recursive_deref(w);
            i -= 1;
        }
        self.cudd_deref(u);
        Some(u)
    }

    /// Port of `Cudd_addHamming`: computes the Hamming distance ADD.
    ///
    /// Returns an ADD that gives the Hamming distance between its two
    /// arguments if successful; `None` otherwise. The two vectors xVars and
    /// yVars identify the variables that form the two arguments.
    #[doc(alias = "Cudd_addHamming")]
    pub fn add_hamming(&mut self, x_vars: &[DdNode], y_vars: &[DdNode], n_vars: i32) -> Option<DdNode> {
        let mut result = self.dd_zero();
        self.cudd_ref(result);

        for i in 0..n_vars.max(0) as usize {
            let temp_bdd = match self.bdd_ite(x_vars[i], y_vars[i].not(), y_vars[i]) {
                Some(t) => t,
                None => {
                    self.recursive_deref(result);
                    return None;
                }
            };
            self.cudd_ref(temp_bdd);
            let temp_add = match self.bdd_to_add(temp_bdd) {
                Some(t) => t,
                None => {
                    self.recursive_deref(temp_bdd);
                    self.recursive_deref(result);
                    return None;
                }
            };
            self.cudd_ref(temp_add);
            self.recursive_deref(temp_bdd);
            let temp = match self.add_apply(DdAop::Plus, temp_add, result) {
                Some(t) => t,
                None => {
                    self.recursive_deref(temp_add);
                    self.recursive_deref(result);
                    return None;
                }
            };
            self.cudd_ref(temp);
            self.recursive_deref(temp_add);
            self.recursive_deref(result);
            result = temp;
        }
        self.cudd_deref(result);
        Some(result)
    }

    /// Port of `Cudd_bddClosestCube`: finds a cube of f at minimum Hamming
    /// distance from the minterms of g.
    ///
    /// All the minterms of the cube are at the minimum distance. If the
    /// distance is 0, the cube belongs to the intersection of f and g.
    /// Returns the cube and the minimum distance if successful; `None`
    /// otherwise.
    #[doc(alias = "Cudd_bddClosestCube")]
    pub fn bdd_closest_cube(&mut self, f: DdNode, g: DdNode) -> Option<(DdNode, i32)> {
        /* Compute the cube and distance as a single ADD. */
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_closest_cube(f, g, CUDD_CONST_INDEX as CuddValueType + 1.0);
            if self.reordered != 1 {
                break;
            }
        }
        let res = match res {
            Some(r) => r,
            None => {
                self.timeout_handler_check();
                return None;
            }
        };
        self.cudd_ref(res);

        /* Unpack distance and cube. */
        let mut sep;
        loop {
            self.reordered = 0;
            sep = self.separate_cube(res);
            if self.reordered != 1 {
                break;
            }
        }
        let (acube, rdist) = match sep {
            Some(x) => x,
            None => {
                self.recursive_deref(res);
                self.timeout_handler_check();
                return None;
            }
        };
        self.cudd_ref(acube);
        self.recursive_deref(res);

        /* Convert cube from ADD to BDD. */
        let mut r;
        loop {
            self.reordered = 0;
            r = self.cudd_add_bdd_do_pattern(acube);
            if self.reordered != 1 {
                break;
            }
        }
        let r = match r {
            Some(x) => x,
            None => {
                self.recursive_deref(acube);
                self.timeout_handler_check();
                return None;
            }
        };
        self.cudd_ref(r);
        self.recursive_deref(acube);
        /* (int) rdist: CUDD_CONST_INDEX + 1 (no pair of minterms) is out of
        ** the int range; x86-64 gives INT_MIN. */
        let distance = c_double_to_int(rdist);
        self.cudd_deref(r);
        Some((r, distance))
    }
}
