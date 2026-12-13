//! [`BddOps`] for the Rust port: one-to-one with the C adapter in `ops_bdd.rs`.

use cudd::{DdManager, DdNode, DD_NON_CONSTANT};
use spec::bdd::Clause;
use spec::Tt;

use crate::imp::DdImpl;
use crate::ops_bdd::BddOps;
use crate::rimpl::RustImpl;

fn ints(xs: &[usize]) -> Vec<i32> {
    xs.iter().map(|&x| x as i32).collect()
}

macro_rules! bin {
    ($name:ident) => {
        fn $name(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
            let r = self.dd.get_mut().$name(f, g);
            self.keep(r)
        }
    };
}
macro_rules! bin_limit {
    ($name:ident) => {
        fn $name(&mut self, f: DdNode, g: DdNode, limit: u32) -> Option<DdNode> {
            let r = self.dd.get_mut().$name(f, g, limit);
            self.keep(r)
        }
    };
}

impl BddOps for RustImpl {
    fn bdd_new_var(&mut self) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_new_var();
        self.keep(r)
    }
    fn bdd_top_index(&self, f: DdNode) -> usize {
        self.dd.borrow().node_read_index(f.regular()) as usize
    }
    fn bdd_is_var(&mut self, f: DdNode) -> bool {
        self.dd.get_mut().bdd_is_var(f) != 0
    }
    fn bdd_transfer(&mut self, f: DdNode, dest_order: &[usize]) -> Option<Tt> {
        let mut dest = RustImpl::new(self.nvars(), 0);
        let ok = dest.dd.get_mut().shuffle_heap(&ints(dest_order));
        assert_eq!(ok, 1, "shuffle_heap failed");
        assert_eq!(dest.order(), dest_order);
        let r = self.dd.get_mut().bdd_transfer(dest.dd.get_mut(), f);
        let r = dest.keep(r)?;
        let t = dest.bdd_to_tt(r);
        if let Err(e) = dest.check_invariants() {
            panic!("destination manager invariants after bdd_transfer: {e}");
        }
        Some(t)
    }

    fn bdd_ite_limit(&mut self, f: DdNode, g: DdNode, h: DdNode, limit: u32) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_ite_limit(f, g, h, limit);
        self.keep(r)
    }
    fn bdd_ite_constant(&mut self, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_ite_constant(f, g, h);
        if r == DD_NON_CONSTANT {
            None
        } else {
            self.keep(Some(r))
        }
    }
    bin!(bdd_intersect);
    bin!(bdd_and);
    bin_limit!(bdd_and_limit);
    bin!(bdd_or);
    bin_limit!(bdd_or_limit);
    bin!(bdd_nand);
    bin!(bdd_nor);
    bin!(bdd_xor);
    bin!(bdd_xnor);
    bin_limit!(bdd_xnor_limit);
    fn bdd_leq(&mut self, f: DdNode, g: DdNode) -> bool {
        self.dd.get_mut().bdd_leq(f, g) != 0
    }

    bin!(bdd_exist_abstract);
    bin_limit!(bdd_exist_abstract_limit);
    fn bdd_xor_exist_abstract(&mut self, f: DdNode, g: DdNode, cube: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_xor_exist_abstract(f, g, cube);
        self.keep(r)
    }
    bin!(bdd_univ_abstract);
    fn bdd_boolean_diff(&mut self, f: DdNode, x: usize) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_boolean_diff(f, x as i32);
        self.keep(r)
    }
    fn bdd_var_is_dependent(&mut self, f: DdNode, var: DdNode) -> bool {
        self.dd.get_mut().bdd_var_is_dependent(f, var) != 0
    }
    fn bdd_and_abstract(&mut self, f: DdNode, g: DdNode, cube: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_and_abstract(f, g, cube);
        self.keep(r)
    }
    fn bdd_and_abstract_limit(&mut self, f: DdNode, g: DdNode, cube: DdNode, limit: u32) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_and_abstract_limit(f, g, cube, limit);
        self.keep(r)
    }

    bin!(cofactor);
    fn check_cube(&mut self, g: DdNode) -> bool {
        self.dd.get_mut().check_cube(g) != 0
    }
    fn vars_are_symmetric(&mut self, f: DdNode, i: usize, j: usize) -> bool {
        self.dd.get_mut().vars_are_symmetric(f, i as i32, j as i32) != 0
    }

    fn bdd_compose(&mut self, f: DdNode, g: DdNode, v: usize) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_compose(f, g, v as i32);
        self.keep(r)
    }
    fn bdd_permute(&mut self, f: DdNode, permut: &[usize]) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_permute(f, &ints(permut));
        self.keep(r)
    }
    fn set_var_map(&mut self, x: &[usize], y: &[usize]) -> bool {
        let (xv, yv) = (self.vars_of(x), self.vars_of(y));
        self.dd.get_mut().set_var_map(&xv, &yv, x.len() as i32) != 0
    }
    fn bdd_var_map(&mut self, f: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_var_map(f);
        self.keep(r)
    }
    fn bdd_swap_variables(&mut self, f: DdNode, x: &[usize], y: &[usize]) -> Option<DdNode> {
        let (xv, yv) = (self.vars_of(x), self.vars_of(y));
        let r = self.dd.get_mut().bdd_swap_variables(f, &xv, &yv, x.len() as i32);
        self.keep(r)
    }
    fn bdd_adj_permute_x(&mut self, f: DdNode, x: &[usize]) -> Option<DdNode> {
        let xv = self.vars_of(x);
        let r = self.dd.get_mut().bdd_adj_permute_x(f, &xv, x.len() as i32);
        self.keep(r)
    }
    fn bdd_vector_compose(&mut self, f: DdNode, vector: &[DdNode]) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_vector_compose(f, vector);
        self.keep(r)
    }

    bin!(bdd_literal_set_intersection);
    fn find_essential(&mut self, f: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().find_essential(f);
        self.keep(r)
    }
    fn bdd_is_var_essential(&mut self, f: DdNode, id: usize, phase: bool) -> bool {
        self.dd.get_mut().bdd_is_var_essential(f, id as i32, phase as i32) != 0
    }
    fn find_two_literal_clauses(&mut self, f: DdNode) -> Option<Vec<Clause>> {
        let t = self.dd.get_mut().find_two_literal_clauses(f)?;
        let n = self.nvars();
        let mut out = Vec::new();
        let mut i = 0;
        while let Some((v1, v2, p1, p2)) = t.read_ith_clause(i) {
            // phase 1 = complemented literal; var2 = CUDD_MAXINDEX for one-literal clauses.
            let a = (v1 as usize, p1 == 0);
            let b = if (v2 as usize) < n { Some((v2 as usize, p2 == 0)) } else { None };
            out.push(Clause { a, b });
            i += 1;
        }
        Some(out)
    }

    fn bdd_correlation(&mut self, f: DdNode, g: DdNode) -> f64 {
        self.dd.get_mut().bdd_correlation(f, g)
    }
    fn bdd_correlation_weights(&mut self, f: DdNode, g: DdNode, prob: &[f64]) -> f64 {
        self.dd.get_mut().bdd_correlation_weights(f, g, prob)
    }

    fn xgty(&mut self, x: &[usize], y: &[usize]) -> Option<DdNode> {
        let (xv, yv) = (self.vars_of(x), self.vars_of(y));
        let zv = yv.clone();
        let r = self.dd.get_mut().xgty(x.len() as i32, &zv, &xv, &yv);
        self.keep(r)
    }
    fn xeqy(&mut self, x: &[usize], y: &[usize]) -> Option<DdNode> {
        let (xv, yv) = (self.vars_of(x), self.vars_of(y));
        let r = self.dd.get_mut().xeqy(x.len() as i32, &xv, &yv);
        self.keep(r)
    }
    fn dxygtdxz(&mut self, x: &[usize], y: &[usize], z: &[usize]) -> Option<DdNode> {
        let (xv, yv, zv) = (self.vars_of(x), self.vars_of(y), self.vars_of(z));
        let r = self.dd.get_mut().dxygtdxz(x.len() as i32, &xv, &yv, &zv);
        self.keep(r)
    }
    fn dxygtdyz(&mut self, x: &[usize], y: &[usize], z: &[usize]) -> Option<DdNode> {
        let (xv, yv, zv) = (self.vars_of(x), self.vars_of(y), self.vars_of(z));
        let r = self.dd.get_mut().dxygtdyz(x.len() as i32, &xv, &yv, &zv);
        self.keep(r)
    }
    fn inequality(&mut self, c: i32, x: &[usize], y: &[usize]) -> Option<DdNode> {
        let (xv, yv) = (self.vars_of(x), self.vars_of(y));
        let r = self.dd.get_mut().inequality(x.len() as i32, c, &xv, &yv);
        self.keep(r)
    }
    fn disequality(&mut self, c: i32, x: &[usize], y: &[usize]) -> Option<DdNode> {
        let (xv, yv) = (self.vars_of(x), self.vars_of(y));
        let r = self.dd.get_mut().disequality(x.len() as i32, c, &xv, &yv);
        self.keep(r)
    }
    fn bdd_interval(&mut self, x: &[usize], lower: u32, upper: u32) -> Option<DdNode> {
        let xv = self.vars_of(x);
        let r = self.dd.get_mut().bdd_interval(x.len() as i32, &xv, lower, upper);
        self.keep(r)
    }
    bin!(c_projection);
    fn priority_select_xgty(&mut self, r: DdNode, x: &[usize], y: &[usize], z: &[usize]) -> Option<DdNode> {
        let (xv, yv, zv) = (self.vars_of(x), self.vars_of(y), self.vars_of(z));
        let res = self.dd.get_mut().priority_select(r, &xv, &yv, Some(&zv), None, x.len() as i32, Some(DdManager::xgty));
        self.keep(res)
    }
    fn min_hamming_dist(&mut self, f: DdNode, minterm: &[i32], upper: i32) -> i32 {
        self.dd.get_mut().min_hamming_dist(f, minterm, upper)
    }
    fn bdd_closest_cube(&mut self, f: DdNode, g: DdNode) -> Option<(DdNode, i32)> {
        let r = self.dd.get_mut().bdd_closest_cube(f, g)?;
        self.keep(Some(r.0)).map(|c| (c, r.1))
    }

    fn solve_eqn(&mut self, f: DdNode, y: DdNode, n: usize) -> Option<(DdNode, Vec<DdNode>, Vec<usize>)> {
        let mut g = vec![DdNode::default(); n.max(1)];
        let (r, yidx) = self.dd.get_mut().solve_eqn(f, y, &mut g, n as i32);
        let r = self.keep(r)?;
        // The components of G are returned already referenced (as in C).
        let idx = yidx.iter().take(n).map(|&i| i as usize).collect();
        Some((r, g[..n].to_vec(), idx))
    }
    fn verify_sol(&mut self, f: DdNode, g: &[DdNode], y_index: &[usize]) -> Option<DdNode> {
        let r = self.dd.get_mut().verify_sol(f, g, ints(y_index), g.len() as i32);
        self.keep(r)
    }
}
