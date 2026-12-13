//! [`ApproxOps`] for the Rust port: one-to-one with the C adapter in `ops_approx.rs`.

use cudd::DdNode;

use crate::ops_approx::ApproxOps;
use crate::rimpl::RustImpl;

macro_rules! approx {
    ($name:ident) => {
        fn $name(&mut self, f: DdNode, nv: i32, th: i32, q: f64) -> Option<DdNode> {
            let r = self.dd.get_mut().$name(f, nv, th, q);
            self.keep(r)
        }
    };
}
macro_rules! subset {
    ($name:ident) => {
        fn $name(&mut self, f: DdNode, nv: i32, th: i32) -> Option<DdNode> {
            let r = self.dd.get_mut().$name(f, nv, th);
            self.keep(r)
        }
    };
}
macro_rules! decomp {
    ($name:ident) => {
        fn $name(&mut self, f: DdNode) -> Option<Vec<DdNode>> {
            // Parts come back referenced (as in C); k <= 0 is C's failure return.
            let (k, parts) = self.dd.get_mut().$name(f);
            if k <= 0 {
                return None;
            }
            Some(parts.into_iter().take(k as usize).collect())
        }
    };
}

impl ApproxOps for RustImpl {
    fn under_approx(&mut self, f: DdNode, nv: i32, th: i32, safe: bool, q: f64) -> Option<DdNode> {
        let r = self.dd.get_mut().under_approx(f, nv, th, safe as i32, q);
        self.keep(r)
    }
    fn over_approx(&mut self, f: DdNode, nv: i32, th: i32, safe: bool, q: f64) -> Option<DdNode> {
        let r = self.dd.get_mut().over_approx(f, nv, th, safe as i32, q);
        self.keep(r)
    }
    approx!(remap_under_approx);
    approx!(remap_over_approx);
    fn biased_under_approx(&mut self, f: DdNode, b: DdNode, nv: i32, th: i32, q1: f64, q0: f64) -> Option<DdNode> {
        let r = self.dd.get_mut().biased_under_approx(f, b, nv, th, q1, q0);
        self.keep(r)
    }
    fn biased_over_approx(&mut self, f: DdNode, b: DdNode, nv: i32, th: i32, q1: f64, q0: f64) -> Option<DdNode> {
        let r = self.dd.get_mut().biased_over_approx(f, b, nv, th, q1, q0);
        self.keep(r)
    }
    subset!(subset_heavy_branch);
    subset!(superset_heavy_branch);
    fn subset_short_paths(&mut self, f: DdNode, nv: i32, th: i32, hard: bool) -> Option<DdNode> {
        let r = self.dd.get_mut().subset_short_paths(f, nv, th, hard as i32);
        self.keep(r)
    }
    fn superset_short_paths(&mut self, f: DdNode, nv: i32, th: i32, hard: bool) -> Option<DdNode> {
        let r = self.dd.get_mut().superset_short_paths(f, nv, th, hard as i32);
        self.keep(r)
    }
    subset!(subset_compress);
    subset!(superset_compress);
    fn bdd_clipping_and(&mut self, f: DdNode, g: DdNode, max_depth: i32, direction: i32) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_clipping_and(f, g, max_depth, direction);
        self.keep(r)
    }
    fn bdd_clipping_and_abstract(&mut self, f: DdNode, g: DdNode, cube: DdNode, max_depth: i32, direction: i32) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_clipping_and_abstract(f, g, cube, max_depth, direction);
        self.keep(r)
    }
    decomp!(bdd_approx_conj_decomp);
    decomp!(bdd_approx_disj_decomp);
    decomp!(bdd_iter_conj_decomp);
    decomp!(bdd_iter_disj_decomp);
    decomp!(bdd_gen_conj_decomp);
    decomp!(bdd_gen_disj_decomp);
    decomp!(bdd_var_conj_decomp);
    decomp!(bdd_var_disj_decomp);
}
