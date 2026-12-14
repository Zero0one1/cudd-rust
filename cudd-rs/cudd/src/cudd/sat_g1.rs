//! Satisfiability-related functions: the rest of `cuddSat.c` (work package
//! G1-bdd). `Cudd_Eval` is in [`super::sat`].
//!
//! The C code keeps per-call memo tables (`st_table` keyed by node pointer)
//! for the path lengths; they are only looked up and inserted (the final
//! `st_foreach` merely frees the entries), so a `HashMap` keyed by handle
//! gives identical results.

use std::collections::HashMap;
use std::io::Write;

use super::cache::CacheOp;
use super::cudd_h::*;
use super::cudd_int::*;

/// `DD_BIGGY`: "infinite" path length.
pub const DD_BIGGY: i32 = 100000000;

/// `cuddPathPair`: lengths of the shortest paths to 1 and to 0.
#[derive(Clone, Copy, Debug)]
struct CuddPathPair {
    pos: i32,
    neg: i32,
}

/// `WEIGHT(weight, col)`.
#[inline]
fn weight_of(weight: Option<&[i32]>, col: u32) -> i32 {
    match weight {
        None => 1,
        Some(w) => w[col as usize],
    }
}

/// `cuddGetBranches`: children of g, complemented if g is.
#[inline]
fn branches(dd: &DdManager, g: DdNode) -> (DdNode, DdNode) {
    let nd = dd.node(g);
    (nd.t.not_cond(g.is_complement()), nd.e.not_cond(g.is_complement()))
}

impl DdManager {
    /// Port of `Cudd_ShortestPath`: finds a shortest path in a DD.
    ///
    /// f is the DD we want to get the shortest path for; `weight[i]` is the
    /// weight of the THEN arc coming from the node whose index is i. If
    /// weight is `None`, then unit weights are assumed for all THEN arcs.
    /// All ELSE arcs have 0 weight. If `support` is given, it receives the
    /// true support of f (one entry per variable). Returns the shortest path
    /// as the BDD of a cube (or `None` on failure) and the length of the
    /// path.
    #[doc(alias = "Cudd_ShortestPath")]
    pub fn shortest_path(
        &mut self,
        f: DdNode,
        weight: Option<&[i32]>,
        mut support: Option<&mut [i32]>,
    ) -> (Option<DdNode>, i32) {
        let one = self.dd_one();
        let zero = self.dd_zero();

        /* Initialize support. Support does not depend on variable order.
        ** Hence, it does not need to be reinitialized if reordering occurs.
        */
        if let Some(s) = support.as_deref_mut() {
            for x in s[..self.size as usize].iter_mut() {
                *x = 0;
            }
        }

        if f == one.not() || f == zero {
            return (Some(one.not()), DD_BIGGY);
        }
        /* From this point on, a path exists. */

        let mut sol;
        let mut cost;
        loop {
            self.reordered = 0;

            /* Initialize visited table. */
            let mut visited: HashMap<DdNode, CuddPathPair> = HashMap::new();

            /* Now get the length of the shortest path(s) from f to 1. */
            let _ = self.get_shortest(f, weight, support.as_deref_mut(), &mut visited);

            let complement = f.is_complement();

            let ff = f.regular();

            let root_pair = match visited.get(&ff) {
                Some(p) => *p,
                None => return (None, 0),
            };

            cost = if complement { root_pair.neg } else { root_pair.pos };

            /* Recover an actual shortest path. */
            sol = self.get_path(&visited, f, weight, cost);

            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();

        (sol, cost)
    }

    /// Port of `Cudd_LargestCube`: finds a largest cube in a DD.
    ///
    /// f is the DD we want to get the largest cube for. The problem is
    /// translated into the one of finding a shortest path in f, when both
    /// THEN and ELSE arcs are assumed to have unit length. This yields a
    /// largest cube in the disjoint cover corresponding to the DD.
    /// Therefore, it is not necessarily the largest implicant of f. Returns
    /// the largest cube as a BDD and the number of literals of the cube.
    #[doc(alias = "Cudd_LargestCube")]
    pub fn largest_cube(&mut self, f: DdNode) -> (Option<DdNode>, i32) {
        let one = self.dd_one();
        let zero = self.dd_zero();

        if f == one.not() || f == zero {
            return (Some(one.not()), DD_BIGGY);
        }
        /* From this point on, a path exists. */

        let mut sol;
        let mut cost;
        loop {
            self.reordered = 0;

            /* Initialize visited table. */
            let mut visited: HashMap<DdNode, CuddPathPair> = HashMap::new();

            /* Now get the length of the shortest path(s) from f to 1. */
            let _ = self.get_largest(f, &mut visited);

            let complement = f.is_complement();

            let ff = f.regular();

            let root_pair = match visited.get(&ff) {
                Some(p) => *p,
                None => return (None, 0),
            };

            cost = if complement { root_pair.neg } else { root_pair.pos };

            /* Recover an actual shortest path. */
            sol = self.get_cube(&visited, f, cost);

            if self.reordered != 1 {
                break;
            }
        }

        self.timeout_handler_check();
        (sol, cost)
    }

    /// Port of `Cudd_ShortestLength`: finds the length of the shortest
    /// path(s) in a DD.
    ///
    /// `weight[i]` is the weight of the THEN edge coming from the node whose
    /// index is i. All ELSE edges have 0 weight. Returns the length of the
    /// shortest path(s) if such a path is found; a large number
    /// (`DD_BIGGY`) if the function is identically 0, and `CUDD_OUT_OF_MEM`
    /// in case of failure.
    #[doc(alias = "Cudd_ShortestLength")]
    pub fn shortest_length(&mut self, f: DdNode, weight: Option<&[i32]>) -> i32 {
        let one = self.dd_one();
        let zero = self.dd_zero();

        if f == one.not() || f == zero {
            return DD_BIGGY;
        }

        /* From this point on, a path exists. */
        /* Initialize visited table and support. */
        let mut visited: HashMap<DdNode, CuddPathPair> = HashMap::new();

        /* Now get the length of the shortest path(s) from f to 1. */
        let _ = self.get_shortest(f, weight, None, &mut visited);

        let complement = f.is_complement();

        let ff = f.regular();

        let my_pair = match visited.get(&ff) {
            Some(p) => *p,
            None => return CUDD_OUT_OF_MEM,
        };

        if complement {
            my_pair.neg
        } else {
            my_pair.pos
        }
    }

    /// Port of `Cudd_Decreasing`: checks whether a BDD is negative unate in
    /// a variable.
    ///
    /// Determines whether the function represented by BDD f is negative
    /// unate (monotonic decreasing) in variable i. This function does not
    /// generate any new nodes. Returns the constant one if f is unate and
    /// the (logical) constant zero if it is not; `None` if the computation
    /// was interrupted (time limit or termination callback).
    #[doc(alias = "Cudd_Decreasing")]
    pub fn decreasing(&mut self, f: DdNode, i: i32) -> Option<DdNode> {
        let ff = f.regular();
        let topf = self.cudd_i(self.node(ff).index);

        /* Check terminal case. If topf > i, f does not depend on var.
        ** Therefore, f is unate in i.
        */
        let level = self.perm[i as usize];
        if topf > level {
            return Some(self.dd_one());
        }

        /* From now on, f is not constant. */

        /* Check cache. */
        let var_i = self.vars[i as usize];
        if let Some(res) = self.cudd_cache_lookup2(CacheOp::Decreasing, f, var_i) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Compute cofactors. */
        let mut fv = self.cudd_t(ff);
        let mut fvn = self.cudd_e(ff);
        if ff != f {
            fv = fv.not();
            fvn = fvn.not();
        }

        let one = self.dd_one();
        let res;
        if topf == level {
            /* Special case: if fv is regular, fv(1,...,1) = 1;
            ** If in addition fvn is complemented, fvn(1,...,1) = 0.
            ** But then f(1,1,...,1) > f(0,1,...,1). Hence f is not
            ** monotonic decreasing in i.
            */
            if !fv.is_complement() && fvn.is_complement() {
                return Some(one.not());
            }
            res = Some(if self.bdd_leq(fv, fvn) != 0 { one } else { one.not() });
        } else {
            res = match self.decreasing(fv, i) {
                Some(r) if r == one => self.decreasing(fvn, i),
                r => r,
            };
        }

        /* As in C, an interrupted recursion (NULL) is inserted too: the
        ** entry is overwritten with data NULL, which later lookups treat as
        ** a miss, and the insertion (and collision) counters advance. */
        self.cudd_cache_insert2(CacheOp::Decreasing, f, var_i, res.unwrap_or(DdNode::NULL));
        res
    }

    /// Port of `Cudd_Increasing`: checks whether a BDD is positive unate in
    /// a variable.
    ///
    /// It is based on `Cudd_Decreasing` and the fact that f is monotonic
    /// increasing in i if and only if its complement is monotonic decreasing
    /// in i.
    #[doc(alias = "Cudd_Increasing")]
    pub fn increasing(&mut self, f: DdNode, i: i32) -> Option<DdNode> {
        self.decreasing(f.not(), i)
    }

    /// Port of `Cudd_EquivDC`: tells whether F and G are identical wherever
    /// D is 0.
    ///
    /// F and G are either two ADDs or two BDDs. D is either a 0-1 ADD or a
    /// BDD. No new nodes are created. Returns 1 if F and G are equivalent,
    /// and 0 otherwise.
    #[doc(alias = "Cudd_EquivDC")]
    pub fn equiv_dc(&mut self, f: DdNode, g: DdNode, d: DdNode) -> i32 {
        let (mut f, mut g) = (f, g);
        let one = self.dd_one();

        /* Check terminal cases. */
        if d == one || f == g {
            return 1;
        }
        if d == one.not() || d == self.dd_zero() || f == g.not() {
            return 0;
        }

        /* From now on, D is non-constant. */

        /* Normalize call to increase cache efficiency. */
        if f > g {
            std::mem::swap(&mut f, &mut g);
        }
        if f.is_complement() {
            f = f.not();
            g = g.not();
        }

        /* From now on, F is regular. */

        /* Check cache. */
        if let Some(tmp) = self.cudd_cache_lookup(DD_EQUIV_DC_TAG, f, g, d) {
            return (tmp == one) as i32;
        }

        /* Find splitting variable. */
        let flevel = self.cudd_i(self.node(f).index);
        let gr = g.regular();
        let glevel = self.cudd_i(self.node(gr).index);
        let mut top = std::cmp::min(flevel, glevel);
        let dr = d.regular();
        let dlevel = self.perm[self.node(dr).index as usize];
        top = std::cmp::min(top, dlevel);

        /* Compute cofactors. */
        let (fv, fvn) = if top == flevel { (self.cudd_t(f), self.cudd_e(f)) } else { (f, f) };
        let (gv, gvn) = if top == glevel {
            let (mut gv, mut gvn) = (self.cudd_t(gr), self.cudd_e(gr));
            if g != gr {
                gv = gv.not();
                gvn = gvn.not();
            }
            (gv, gvn)
        } else {
            (g, g)
        };
        let (dv, dvn) = if top == dlevel {
            let (mut dv, mut dvn) = (self.cudd_t(dr), self.cudd_e(dr));
            if d != dr {
                dv = dv.not();
                dvn = dvn.not();
            }
            (dv, dvn)
        } else {
            (d, d)
        };

        /* Solve recursively. */
        let mut res = self.equiv_dc(fv, gv, dv);
        if res != 0 {
            res = self.equiv_dc(fvn, gvn, dvn);
        }
        self.cudd_cache_insert(DD_EQUIV_DC_TAG, f, g, d, if res != 0 { one } else { one.not() });

        res
    }

    /// Port of `Cudd_bddLeqUnless`: tells whether f is less than or equal
    /// to g unless D is 1.
    ///
    /// f, g, and D are BDDs. No new nodes are created. Returns 1 if f is
    /// less than or equal to g, and 0 otherwise.
    #[doc(alias = "Cudd_bddLeqUnless")]
    pub fn bdd_leq_unless(&mut self, f: DdNode, g: DdNode, d: DdNode) -> i32 {
        let (mut f, mut g, mut d) = (f, g, d);

        let one = self.dd_one();

        /* Check terminal cases. */
        if f == g || g == one || f == one.not() || d == one || d == f || d == g.not() {
            return 1;
        }
        /* Check for two-operand cases. */
        if d == one.not() || d == g || d == f.not() {
            return self.bdd_leq(f, g);
        }
        if g == one.not() || g == f.not() {
            return self.bdd_leq(f, d);
        }
        if f == one {
            return self.bdd_leq(g.not(), d);
        }

        /* From now on, f, g, and D are non-constant, distinct, and
        ** non-complementary. */

        /* Normalize call to increase cache efficiency.  We rely on the
        ** fact that f <= g unless D is equivalent to not(g) <= not(f)
        ** unless D and to f <= D unless g.  We make sure that D is
        ** regular, and that at most one of f and g is complemented.  We also
        ** ensure that when two operands can be swapped, the one with the
        ** lowest address comes first. */

        if d.is_complement() {
            if g.is_complement() {
                /* Special case: if f is regular and g is complemented,
                ** f(1,...,1) = 1 > 0 = g(1,...,1).  If D(1,...,1) = 0, return 0.
                */
                if !f.is_complement() {
                    return 0;
                }
                /* !g <= D unless !f  or  !D <= g unless !f */
                let tmp = d;
                d = f.not();
                if g < tmp {
                    f = g.not();
                    g = tmp;
                } else {
                    f = tmp.not();
                }
            } else if f.is_complement() {
                /* !D <= !f unless g  or  !D <= g unless !f */
                let tmp = f;
                f = d.not();
                if tmp < g {
                    d = g;
                    g = tmp.not();
                } else {
                    d = tmp.not();
                }
            } else {
                /* f <= D unless g  or  !D <= !f unless g */
                let tmp = d;
                d = g;
                if tmp < f {
                    g = f.not();
                    f = tmp.not();
                } else {
                    g = tmp;
                }
            }
        } else if g.is_complement() {
            if f.is_complement() {
                /* !g <= !f unless D  or  !g <= D unless !f */
                let tmp = f;
                f = g.not();
                if d < tmp {
                    g = d;
                    d = tmp.not();
                } else {
                    g = tmp.not();
                }
            } else {
                /* f <= g unless D  or  !g <= !f unless D */
                if g < f {
                    let tmp = g;
                    g = f.not();
                    f = tmp.not();
                }
            }
        } else {
            /* f <= g unless D  or  f <= D unless g */
            if d < g {
                std::mem::swap(&mut d, &mut g);
            }
        }

        /* From now on, D is regular. */

        /* Check cache. */
        if let Some(tmp) = self.cudd_cache_lookup(DD_BDD_LEQ_UNLESS_TAG, f, g, d) {
            return (tmp == one) as i32;
        }

        /* Find splitting variable. */
        let ff = f.regular();
        let flevel = self.perm[self.node(ff).index as usize];
        let gg = g.regular();
        let glevel = self.perm[self.node(gg).index as usize];
        let mut top = std::cmp::min(flevel, glevel);
        let dlevel = self.perm[self.node(d).index as usize];
        top = std::cmp::min(top, dlevel);

        /* Compute cofactors. */
        let (ft, fe) = if top == flevel {
            let (mut ft, mut fe) = (self.cudd_t(ff), self.cudd_e(ff));
            if ff != f {
                ft = ft.not();
                fe = fe.not();
            }
            (ft, fe)
        } else {
            (f, f)
        };
        let (gt, ge) = if top == glevel {
            let (mut gt, mut ge) = (self.cudd_t(gg), self.cudd_e(gg));
            if gg != g {
                gt = gt.not();
                ge = ge.not();
            }
            (gt, ge)
        } else {
            (g, g)
        };
        let (dt, de) = if top == dlevel { (self.cudd_t(d), self.cudd_e(d)) } else { (d, d) };

        /* Solve recursively. */
        let mut res = self.bdd_leq_unless(ft, gt, dt);
        if res != 0 {
            res = self.bdd_leq_unless(fe, ge, de);
        }
        self.cudd_cache_insert(DD_BDD_LEQ_UNLESS_TAG, f, g, d, one.not_cond(res == 0));

        res
    }

    /// Port of `Cudd_EqualSupNorm`: compares two ADDs for equality within
    /// tolerance.
    ///
    /// Two ADDs are reported to be equal if the maximum difference between
    /// them (the sup norm of their difference) is less than or equal to the
    /// tolerance parameter. If parameter `pr` is positive the first failure
    /// is reported to the standard output (node "addresses" are the port's
    /// pseudo addresses). Returns 1 if the two ADDs are equal (within
    /// tolerance); 0 otherwise.
    #[doc(alias = "Cudd_EqualSupNorm")]
    pub fn equal_sup_norm(&mut self, f: DdNode, g: DdNode, tolerance: CuddValueType, pr: i32) -> i32 {
        /* Check terminal cases. */
        if f == g {
            return 1;
        }
        if self.is_constant_int(f) && self.is_constant_int(g) {
            if dd_equal_val(self.cudd_v(f), self.cudd_v(g), tolerance) {
                return 1;
            } else {
                if pr > 0 {
                    let (vf, vg) = (self.cudd_v(f), self.cudd_v(g));
                    let _ = writeln!(self.out, "Offending nodes:");
                    let _ = writeln!(
                        self.out,
                        "f: address = 0x{:x}\t value = {:>40}",
                        f.ptr(),
                        crate::util::cfmt::fmt_f(vf, 30)
                    );
                    let _ = writeln!(
                        self.out,
                        "g: address = 0x{:x}\t value = {:>40}",
                        g.ptr(),
                        crate::util::cfmt::fmt_f(vg, 30)
                    );
                }
                return 0;
            }
        }

        /* We only insert the result in the cache if the comparison is
        ** successful. Therefore, if we hit we return 1. */
        if self.cudd_cache_lookup2(CacheOp::EqualSupNorm, f, g).is_some() {
            return 1;
        }

        /* Compute the cofactors and solve the recursive subproblems. */
        let topf = self.cudd_i(self.node(f).index);
        let topg = self.cudd_i(self.node(g).index);

        let (fv, fvn) = if topf <= topg { (self.cudd_t(f), self.cudd_e(f)) } else { (f, f) };
        let (gv, gvn) = if topg <= topf { (self.cudd_t(g), self.cudd_e(g)) } else { (g, g) };

        if self.equal_sup_norm(fv, gv, tolerance, pr) == 0 {
            return 0;
        }
        if self.equal_sup_norm(fvn, gvn, tolerance, pr) == 0 {
            return 0;
        }

        let one = self.dd_one();
        self.cudd_cache_insert2(CacheOp::EqualSupNorm, f, g, one);

        1
    }

    /// Port of `Cudd_bddMakePrime`: expands cube to a prime implicant of f.
    ///
    /// Returns the prime if successful; `None` otherwise. In particular,
    /// `None` is returned if cube is not a real cube or is not an implicant
    /// of f.
    #[doc(alias = "Cudd_bddMakePrime")]
    pub fn bdd_make_prime(&mut self, cube: DdNode, f: DdNode) -> Option<DdNode> {
        if self.bdd_leq(cube, f) == 0 {
            return None;
        }

        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_make_prime(cube, f);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `cuddBddMakePrime`: performs the recursive step of
    /// `Cudd_bddMakePrime`. Returns the prime if successful; `None`
    /// otherwise.
    #[doc(alias = "cuddBddMakePrime")]
    pub(crate) fn cudd_bdd_make_prime(&mut self, cube: DdNode, f: DdNode) -> Option<DdNode> {
        let mut res = cube;
        let lzero = self.dd_one().not();

        self.ref_(res);
        let mut scan = cube;
        while !self.is_constant_int(scan) {
            let reg = scan.regular();
            let var = self.vars[self.node(reg).index as usize];
            let expanded = match self.bdd_exist_abstract(res, var) {
                Some(x) => x,
                None => {
                    self.recursive_deref(res);
                    return None;
                }
            };
            self.ref_(expanded);
            if self.bdd_leq(expanded, f) != 0 {
                self.recursive_deref(res);
                res = expanded;
            } else {
                self.recursive_deref(expanded);
            }
            let (t, e) = branches(self, scan);
            if t == lzero {
                scan = e;
            } else if e == lzero {
                scan = t;
            } else {
                self.recursive_deref(res);
                return None; /* cube is not a cube */
            }
        }

        if scan == self.dd_one() {
            self.deref(res);
            Some(res)
        } else {
            self.recursive_deref(res);
            None
        }
    }

    /// Port of `Cudd_bddMaximallyExpand`: expands lb to prime implicants of
    /// (f and ub).
    ///
    /// Expands lb to all prime implicants of (f and ub) that contain lb.
    /// Assumes that lb is contained in ub. Returns the disjunction of the
    /// primes if lb is contained in f; returns the zero BDD if lb is not
    /// contained in f; returns `None` in case of failure. In particular,
    /// `None` is returned if cube is not a real cube or is not an implicant
    /// of f.
    #[doc(alias = "Cudd_bddMaximallyExpand")]
    pub fn bdd_maximally_expand(&mut self, lb: DdNode, ub: DdNode, f: DdNode) -> Option<DdNode> {
        if self.bdd_leq(lb, ub) == 0 {
            return None;
        }

        let mut res;
        loop {
            self.reordered = 0;
            res = self.dd_bdd_maximally_expand(lb, ub, f);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddLargestPrimeUnate`: finds a largest prime implicant
    /// of a unate function.
    ///
    /// The behavior is undefined if f is not unate. The third argument is
    /// used to determine whether f is unate positive (increasing) or
    /// negative (decreasing) in each of the variables in its support.
    /// Returns the BDD for the prime if successful; `None` otherwise.
    #[doc(alias = "Cudd_bddLargestPrimeUnate")]
    pub fn bdd_largest_prime_unate(&mut self, f: DdNode, phase_bdd: DdNode) -> Option<DdNode> {
        /* Extract phase vector for quick access. */
        let mut phases = vec![0i32; self.size as usize];
        let retval = self.bdd_to_cube_array(phase_bdd, &mut phases);
        if retval == 0 {
            return None;
        }
        let mut res;
        loop {
            self.reordered = 0;
            let mut table: HashMap<DdNode, i32> = HashMap::new();
            let _ = self.dd_bdd_shortest_path_unate(f, &phases, &mut table);
            res = self.dd_get_largest_cube_unate(f, &phases, &table);
            if self.reordered != 1 {
                break;
            }
        }

        self.timeout_handler_check();
        res
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `getShortest`: finds the length of the shortest path(s) in a
    /// DD.
    ///
    /// Uses a local table to store the lengths for each node. Only the
    /// lengths for the regular nodes are entered in the table, because those
    /// for the complement nodes are simply obtained by swapping the two
    /// lengths. Returns a pair of lengths: the length of the shortest path
    /// to 1; and the length of the shortest path to 0. Accumulates the
    /// support of the DD in support.
    #[doc(alias = "getShortest")]
    fn get_shortest(
        &self,
        root: DdNode,
        cost: Option<&[i32]>,
        mut support: Option<&mut [i32]>,
        visited: &mut HashMap<DdNode, CuddPathPair>,
    ) -> CuddPathPair {
        let zero = self.dd_zero();

        let my_root = root.regular();

        if let Some(my_pair) = visited.get(&my_root) {
            return if root.is_complement() {
                CuddPathPair { pos: my_pair.neg, neg: my_pair.pos }
            } else {
                *my_pair
            };
        }

        /* In the case of a BDD the following test is equivalent to
        ** testing whether the BDD is the constant 1. This formulation,
        ** however, works for ADDs as well, by assuming the usual
        ** dichotomy of 0 and != 0.
        */
        let res_pair = if self.is_constant_int(my_root) {
            if my_root != zero {
                CuddPathPair { pos: 0, neg: DD_BIGGY }
            } else {
                CuddPathPair { pos: DD_BIGGY, neg: 0 }
            }
        } else {
            let t = self.cudd_t(my_root);
            let e = self.cudd_e(my_root);

            let pair_t = self.get_shortest(t, cost, support.as_deref_mut(), visited);
            let pair_e = self.get_shortest(e, cost, support.as_deref_mut(), visited);
            let index = self.node(my_root).index;
            let weight = weight_of(cost, index);
            let rp = CuddPathPair {
                pos: std::cmp::min(pair_t.pos + weight, pair_e.pos),
                neg: std::cmp::min(pair_t.neg + weight, pair_e.neg),
            };

            /* Update support. */
            if let Some(s) = support {
                s[index as usize] = 1;
            }
            rp
        };

        visited.insert(my_root, res_pair);
        if root.is_complement() {
            CuddPathPair { pos: res_pair.neg, neg: res_pair.pos }
        } else {
            res_pair
        }
    }

    /// Port of `getPath`: builds a BDD for a shortest path of f.
    ///
    /// Given the minimum length from the root, and the minimum lengths for
    /// each node (in visited), apply triangulation at each node. Of the two
    /// children of each node on a shortest path, at least one is on a
    /// shortest path. In case of ties the procedure chooses the THEN
    /// children. Returns the cube BDD representing the path if successful;
    /// `None` otherwise.
    #[doc(alias = "getPath")]
    fn get_path(
        &mut self,
        visited: &HashMap<DdNode, CuddPathPair>,
        f: DdNode,
        weight: Option<&[i32]>,
        cost: i32,
    ) -> Option<DdNode> {
        let mut cost = cost;
        let mut my_dd = f.regular();
        let mut complement = f.is_complement();

        let mut sol = self.dd_one();
        self.cudd_ref(sol);

        while !self.is_constant_int(my_dd) {
            let index = self.node(my_dd).index;
            let tcost = cost - weight_of(weight, index);
            let ecost = cost;

            let mut t = self.cudd_t(my_dd);
            let mut e = self.cudd_e(my_dd);

            if complement {
                t = t.not();
                e = e.not();
            }

            let t_pair = visited[&t.regular()];
            if (t.is_complement() && t_pair.neg == tcost) || (!t.is_complement() && t_pair.pos == tcost) {
                let var = self.vars[index as usize];
                let tmp = match self.cudd_bdd_and_recur(var, sol) {
                    Some(x) => x,
                    None => {
                        self.recursive_deref(sol);
                        return None;
                    }
                };
                self.cudd_ref(tmp);
                self.recursive_deref(sol);
                sol = tmp;

                complement = t.is_complement();
                my_dd = t.regular();
                cost = tcost;
                continue;
            }
            let e_pair = visited[&e.regular()];
            if (e.is_complement() && e_pair.neg == ecost) || (!e.is_complement() && e_pair.pos == ecost) {
                let var = self.vars[index as usize];
                let tmp = match self.cudd_bdd_and_recur(var.not(), sol) {
                    Some(x) => x,
                    None => {
                        self.recursive_deref(sol);
                        return None;
                    }
                };
                self.cudd_ref(tmp);
                self.recursive_deref(sol);
                sol = tmp;
                complement = e.is_complement();
                my_dd = e.regular();
                cost = ecost;
                continue;
            }
            let _ = writeln!(self.err, "We shouldn't be here!!");
            self.error_code = CuddErrorType::InternalError;
            return None;
        }

        self.cudd_deref(sol);
        Some(sol)
    }

    /// Port of `getLargest`: finds the size of the largest cube(s) in a DD.
    ///
    /// This problem is translated into finding the shortest paths from a
    /// node when both THEN and ELSE arcs have unit lengths. Returns a pair
    /// of lengths: the length of the shortest path to 1; and the length of
    /// the shortest path to 0.
    #[doc(alias = "getLargest")]
    fn get_largest(&self, root: DdNode, visited: &mut HashMap<DdNode, CuddPathPair>) -> CuddPathPair {
        let zero = self.dd_zero();

        let my_root = root.regular();

        if let Some(my_pair) = visited.get(&my_root) {
            return if root.is_complement() {
                CuddPathPair { pos: my_pair.neg, neg: my_pair.pos }
            } else {
                *my_pair
            };
        }

        /* In the case of a BDD the following test is equivalent to
        ** testing whether the BDD is the constant 1. This formulation,
        ** however, works for ADDs as well, by assuming the usual
        ** dichotomy of 0 and != 0.
        */
        let res_pair = if self.is_constant_int(my_root) {
            if my_root != zero {
                CuddPathPair { pos: 0, neg: DD_BIGGY }
            } else {
                CuddPathPair { pos: DD_BIGGY, neg: 0 }
            }
        } else {
            let t = self.cudd_t(my_root);
            let e = self.cudd_e(my_root);

            let pair_t = self.get_largest(t, visited);
            let pair_e = self.get_largest(e, visited);
            CuddPathPair {
                pos: std::cmp::min(pair_t.pos, pair_e.pos) + 1,
                neg: std::cmp::min(pair_t.neg, pair_e.neg) + 1,
            }
        };

        /* Caching may fail without affecting correctness. */
        visited.insert(my_root, res_pair);
        if root.is_complement() {
            CuddPathPair { pos: res_pair.neg, neg: res_pair.pos }
        } else {
            res_pair
        }
    }

    /// Port of `getCube`: builds a BDD for a largest cube of f.
    ///
    /// Given the minimum length from the root, and the minimum lengths for
    /// each node (in visited), apply triangulation at each node. In case of
    /// ties the procedure chooses the THEN children. Returns the cube BDD
    /// representing the path if successful; `None` otherwise.
    #[doc(alias = "getCube")]
    fn get_cube(&mut self, visited: &HashMap<DdNode, CuddPathPair>, f: DdNode, cost: i32) -> Option<DdNode> {
        let mut cost = cost;
        let mut my_dd = f.regular();
        let mut complement = f.is_complement();

        let mut sol = self.dd_one();
        self.cudd_ref(sol);

        while !self.is_constant_int(my_dd) {
            let tcost = cost - 1;
            let ecost = cost - 1;

            let mut t = self.cudd_t(my_dd);
            let mut e = self.cudd_e(my_dd);

            if complement {
                t = t.not();
                e = e.not();
            }

            let index = self.node(my_dd).index;
            let t_pair = *visited.get(&t.regular())?;
            if (t.is_complement() && t_pair.neg == tcost) || (!t.is_complement() && t_pair.pos == tcost) {
                let var = self.vars[index as usize];
                let tmp = match self.cudd_bdd_and_recur(var, sol) {
                    Some(x) => x,
                    None => {
                        self.recursive_deref(sol);
                        return None;
                    }
                };
                self.cudd_ref(tmp);
                self.recursive_deref(sol);
                sol = tmp;

                complement = t.is_complement();
                my_dd = t.regular();
                cost = tcost;
                continue;
            }
            let e_pair = *visited.get(&e.regular())?;
            if (e.is_complement() && e_pair.neg == ecost) || (!e.is_complement() && e_pair.pos == ecost) {
                let var = self.vars[index as usize];
                let tmp = match self.cudd_bdd_and_recur(var.not(), sol) {
                    Some(x) => x,
                    None => {
                        self.recursive_deref(sol);
                        return None;
                    }
                };
                self.cudd_ref(tmp);
                self.recursive_deref(sol);
                sol = tmp;
                complement = e.is_complement();
                my_dd = e.regular();
                cost = ecost;
                continue;
            }
            let _ = writeln!(self.err, "We shouldn't be here!");
            self.error_code = CuddErrorType::InternalError;
            return None;
        }

        self.cudd_deref(sol);
        Some(sol)
    }

    /// Port of `ddBddMaximallyExpand`: performs the recursive step of
    /// `Cudd_bddMaximallyExpand`.
    ///
    /// On entry to this function, ub and lb should be different from the
    /// zero BDD. The function then maintains this invariant. Returns set of
    /// primes or zero BDD if successful; `None` otherwise.
    #[doc(alias = "ddBddMaximallyExpand")]
    fn dd_bdd_maximally_expand(&mut self, lb: DdNode, ub: DdNode, f: DdNode) -> Option<DdNode> {
        /* Terminal cases. */
        let lone = self.dd_one();
        let lzero = lone.not();
        assert!(ub != lzero && lb != lzero);
        /* There are three major terminal cases in theory:
        **   ub -> f     : return ub
        **   lb == f     : return lb
        **   not(lb -> f): return zero
        ** Only the second case can be checked exactly in constant time.
        ** For the others, we check for sufficient conditions.
        */
        if ub == f || f == lone {
            return Some(ub);
        }
        if lb == f {
            return Some(lb);
        }
        if f == lzero || ub == f.not() || lb == lone || lb == f.not() {
            return Some(lzero);
        }
        if !lb.is_complement() && f.is_complement() {
            return Some(lzero);
        }

        /* Here lb and f are not constant. */

        /* Check cache.  Since lb and ub are cubes, their local reference counts
        ** are always 1.  Hence, we only check the reference count of f.
        */
        let ff = f.regular();
        if self.node(ff).ref_ != 1 {
            if let Some(tmp) = self.cudd_cache_lookup(DD_BDD_MAX_EXP_TAG, lb, ub, f) {
                return Some(tmp);
            }
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Compute cofactors.  For lb we use the non-zero one in
        ** both branches of the recursion.
        */
        let lbr = lb.regular();
        let ubr = ub.regular();
        let topf = self.perm[self.node(ff).index as usize] as i64;
        let toplb = self.perm[self.node(lbr).index as usize] as i64;
        let topub: i64 =
            if ub == lone { CUDD_CONST_INDEX as i64 } else { self.perm[self.node(ubr).index as usize] as i64 };
        assert!(toplb <= topub);
        let top = std::cmp::min(topf, toplb);
        let index;
        let (lbv, lbvn, lbnx);
        if toplb == top {
            index = self.node(lbr).index;
            let (mut v, mut vn) = (self.cudd_t(lbr), self.cudd_e(lbr));
            if lb != lbr {
                v = v.not();
                vn = vn.not();
            }
            lbv = v;
            lbvn = vn;
            lbnx = if lbv == lzero { lbvn } else { lbv };
        } else {
            index = self.node(ff).index;
            lbv = lb;
            lbvn = lb;
            lbnx = lb;
        }
        let (ubv, ubvn) = if topub == top {
            let (mut v, mut vn) = (self.cudd_t(ubr), self.cudd_e(ubr));
            if ub != ubr {
                v = v.not();
                vn = vn.not();
            }
            (v, vn)
        } else {
            (ub, ub)
        };
        let (fv, fvn) = if topf == top {
            let (mut v, mut vn) = (self.cudd_t(ff), self.cudd_e(ff));
            if f != ff {
                v = v.not();
                vn = vn.not();
            }
            (v, vn)
        } else {
            (f, f)
        };

        /* Recursive calls. */
        let mut t;
        if ubv != lzero {
            t = self.dd_bdd_maximally_expand(lbnx, ubv, fv)?;
        } else {
            assert!(topub == toplb && topub == top && lbv == lzero);
            t = lzero;
        }
        self.cudd_ref(t);

        /* If the top variable appears only in lb, the positive and negative
        ** cofactors of each operand are the same.  We want to avoid a
        ** needless recursive call, which would force us to give up the
        ** cache optimization trick based on reference counts.
        */
        let res;
        if ubv == ubvn && fv == fvn {
            res = t;
        } else {
            let mut e;
            if ubvn != lzero {
                e = match self.dd_bdd_maximally_expand(lbnx, ubvn, fvn) {
                    Some(x) => x,
                    None => {
                        self.iter_deref_bdd(t);
                        return None;
                    }
                };
            } else {
                assert!(topub == toplb && topub == top && lbvn == lzero);
                e = lzero;
            }

            if t == e {
                res = t;
            } else {
                self.cudd_ref(e);

                if toplb == top {
                    if lbv == lzero {
                        /* Top variable appears in negative phase. */
                        if t != lone {
                            let new_t;
                            if t.is_complement() {
                                match self.cudd_unique_inter(index as i32, t.not(), lzero) {
                                    Some(x) => new_t = x.not(),
                                    None => {
                                        self.iter_deref_bdd(t);
                                        self.iter_deref_bdd(e);
                                        return None;
                                    }
                                }
                            } else {
                                match self.cudd_unique_inter(index as i32, t, lone) {
                                    Some(x) => new_t = x,
                                    None => {
                                        self.iter_deref_bdd(t);
                                        self.iter_deref_bdd(e);
                                        return None;
                                    }
                                }
                            }
                            self.cudd_ref(new_t);
                            self.cudd_deref(t);
                            t = new_t;
                        }
                    } else if lbvn == lzero {
                        /* Top variable appears in positive phase. */
                        if e != lone {
                            let new_e = match self.cudd_unique_inter(index as i32, lone, e) {
                                Some(x) => x,
                                None => {
                                    self.iter_deref_bdd(t);
                                    self.iter_deref_bdd(e);
                                    return None;
                                }
                            };
                            self.cudd_ref(new_e);
                            self.cudd_deref(e);
                            e = new_e;
                        }
                    } else {
                        /* Not a cube. */
                        self.iter_deref_bdd(t);
                        self.iter_deref_bdd(e);
                        return None;
                    }
                }

                /* Combine results. */
                let r = match self.cudd_bdd_and_recur(t, e) {
                    Some(x) => x,
                    None => {
                        self.iter_deref_bdd(t);
                        self.iter_deref_bdd(e);
                        return None;
                    }
                };
                self.cudd_ref(r);
                self.iter_deref_bdd(t);
                self.iter_deref_bdd(e);
                res = r;
            }
        }

        /* Cache result and return. */
        if self.node(ff).ref_ != 1 {
            self.cudd_cache_insert(DD_BDD_MAX_EXP_TAG, lb, ub, f, res);
        }
        self.cudd_deref(res);
        Some(res)
    }

    /// Port of `ddBddShortestPathUnate`: performs shortest path computation
    /// on a unate function.
    ///
    /// This function is based on the observation that in the BDD of a unate
    /// function no node except the constant is reachable from the root via
    /// paths of different parity. Returns the length of the shortest path
    /// to one.
    #[doc(alias = "ddBddShortestPathUnate")]
    fn dd_bdd_shortest_path_unate(&self, f: DdNode, phases: &[i32], table: &mut HashMap<DdNode, i32>) -> i32 {
        let lone = self.dd_one();
        let lzero = lone.not();

        if let Some(&l) = table.get(&f) {
            return l;
        }
        let l = if f == lone {
            0
        } else if f == lzero {
            DD_BIGGY
        } else {
            let (fv, fvn) = branches(self, f);
            let l_t = self.dd_bdd_shortest_path_unate(fv, phases, table);
            let l_e = self.dd_bdd_shortest_path_unate(fvn, phases, table);
            let positive = phases[self.node(f).index as usize];
            if positive != 0 {
                std::cmp::min(l_t + 1, l_e)
            } else {
                std::cmp::min(l_t, l_e + 1)
            }
        };
        table.insert(f, l);
        l
    }

    /// Port of `ddGetLargestCubeUnate`: extracts largest prime of a unate
    /// function. Returns the BDD of the prime if successful; `None`
    /// otherwise.
    #[doc(alias = "ddGetLargestCubeUnate")]
    fn dd_get_largest_cube_unate(
        &mut self,
        f: DdNode,
        phases: &[i32],
        table: &HashMap<DdNode, i32>,
    ) -> Option<DdNode> {
        let mut res = self.dd_one();
        self.cudd_ref(res);
        let mut scan = f;
        let mut cost = table.get(&scan).copied().unwrap_or(0);

        while !self.is_constant_int(scan) {
            let rscan = scan.regular();
            let index = self.node(rscan).index;
            assert!(phases[index as usize] == 0 || phases[index as usize] == 1);
            let positive = phases[index as usize] == 1;
            let pcost = if positive { cost - 1 } else { cost };
            let ncost = if positive { cost } else { cost - 1 };
            let (t, e) = branches(self, scan);
            let mut tmp = Some(res);
            /* C leaves Tcost unchanged when T is not in the table; every
            ** child of a visited node is in the table. */
            let tcost = table.get(&t).copied().unwrap_or(0);
            if tcost == pcost {
                cost = pcost;
                scan = t;
                if positive {
                    let var = self.vars[index as usize];
                    tmp = self.cudd_bdd_and_recur(var, res);
                }
            } else {
                cost = ncost;
                scan = e;
                if !positive {
                    let var = self.vars[index as usize];
                    tmp = self.cudd_bdd_and_recur(var.not(), res);
                }
            }
            let tmp = match tmp {
                Some(x) => x,
                None => {
                    self.iter_deref_bdd(res);
                    return None;
                }
            };
            self.cudd_ref(tmp);
            self.iter_deref_bdd(res);
            res = tmp;
        }

        self.cudd_deref(res);
        Some(res)
    }
}
