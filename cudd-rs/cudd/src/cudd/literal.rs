//! Functions for manipulation of literal sets represented by BDDs (port of
//! `cuddLiteral.c`).

use super::cache::CacheOp;
use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_bddLiteralSetIntersection`: computes the intersection
    /// of two sets of literals represented as BDDs.
    ///
    /// Each set is represented as a cube of the literals in the set. The
    /// empty set is represented by the constant 1. No variable can be
    /// simultaneously present in both phases in a set. Returns the cube
    /// representing the intersection if successful; `None` otherwise.
    #[doc(alias = "Cudd_bddLiteralSetIntersection")]
    pub fn bdd_literal_set_intersection(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_bdd_literal_set_intersection_recur(f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `cuddBddLiteralSetIntersectionRecur`: performs the recursive
    /// step of `Cudd_bddLiteralSetIntersection`.
    ///
    /// Scans the cubes for common variables, and checks whether they agree
    /// in phase. Returns the resulting cube if successful; `None` otherwise.
    #[doc(alias = "cuddBddLiteralSetIntersectionRecur")]
    pub(crate) fn cudd_bdd_literal_set_intersection_recur(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let (mut f, mut g) = (f, g);
        if f == g {
            return Some(f);
        }

        let mut ff = f.regular();
        let mut gg = g.regular();
        let one = self.dd_one();

        /* Here f != g. If F == G, then f and g are complementary.
        ** Since they are two cubes, this case only occurs when f == v,
        ** g == v', and v is a variable or its complement.
        */
        if ff == gg {
            return Some(one);
        }

        let zero = one.not();
        let mut topf = self.cudd_i(self.node(ff).index);
        let mut topg = self.cudd_i(self.node(gg).index);
        /* Look for a variable common to both cubes. If there are none, this
        ** loop will stop when the constant node is reached in both cubes.
        */
        while topf != topg {
            if topf < topg {
                /* move down on f */
                let comple = f != ff;
                f = self.cudd_t(ff);
                if comple {
                    f = f.not();
                }
                if f == zero {
                    f = self.cudd_e(ff);
                    if comple {
                        f = f.not();
                    }
                }
                ff = f.regular();
                topf = self.cudd_i(self.node(ff).index);
            } else if topg < topf {
                let comple = g != gg;
                g = self.cudd_t(gg);
                if comple {
                    g = g.not();
                }
                if g == zero {
                    g = self.cudd_e(gg);
                    if comple {
                        g = g.not();
                    }
                }
                gg = g.regular();
                topg = self.cudd_i(self.node(gg).index);
            }
        }

        /* At this point, f == one <=> g == 1. It suffices to test one of them. */
        if f == one {
            return Some(one);
        }

        if let Some(res) = self.cudd_cache_lookup2(CacheOp::BddLiteralSetIntersection, f, g) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Here f and g are both non constant and have the same top variable. */
        let comple = f != ff;
        let mut fc = self.cudd_t(ff);
        let mut phasef = 1;
        if comple {
            fc = fc.not();
        }
        if fc == zero {
            fc = self.cudd_e(ff);
            phasef = 0;
            if comple {
                fc = fc.not();
            }
        }
        let comple = g != gg;
        let mut gc = self.cudd_t(gg);
        let mut phaseg = 1;
        if comple {
            gc = gc.not();
        }
        if gc == zero {
            gc = self.cudd_e(gg);
            phaseg = 0;
            if comple {
                gc = gc.not();
            }
        }

        let tmp = self.cudd_bdd_literal_set_intersection_recur(fc, gc)?;
        let res;
        if phasef != phaseg {
            res = tmp;
        } else {
            self.cudd_ref(tmp);
            let var = self.vars[self.node(ff).index as usize];
            let r = if phasef == 0 {
                self.cudd_bdd_and_recur(var.not(), tmp)
            } else {
                self.cudd_bdd_and_recur(var, tmp)
            };
            res = match r {
                Some(r) => r,
                None => {
                    self.recursive_deref(tmp);
                    return None;
                }
            };
            self.cudd_deref(tmp); /* Just cuddDeref, because it is included in result */
        }

        self.cudd_cache_insert2(CacheOp::BddLiteralSetIntersection, f, g, res);

        Some(res)
    }
}
