//! [`BddUtilOps`] for the Rust port: one-to-one with the C adapter in `ops_bdd_util.rs`.
//!
//! `Cudd_SplitSet` (cuddSplit.c, G5) and `Cudd_bddMinimize` (cuddGenCof.c, waits for G5)
//! are not ported yet; they are listed in `RustImpl::UNPORTED` and their checks are skipped.

use std::collections::HashMap;

use cudd::DdNode;
use spec::bdd_util::NodeDesc;

use crate::imp::DdImpl;
use crate::ops_bdd_util::BddUtilOps;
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

impl BddUtilOps for RustImpl {
    fn sharing_size(&mut self, fs: &[DdNode]) -> usize {
        self.dd.get_mut().sharing_size(fs) as usize
    }
    fn count_minterm(&mut self, f: DdNode, nvars: i32) -> f64 {
        self.dd.get_mut().count_minterm(f, nvars)
    }
    fn apa_count_minterm(&mut self, f: DdNode, nvars: i32) -> Option<u128> {
        let (ds, digits) = self.dd.get_mut().apa_count_minterm(f, nvars)?;
        let mut v: u128 = 0;
        for &d in &ds[..digits as usize] {
            v = v.checked_mul(1u128 << 32)?.checked_add(d as u128)?;
        }
        Some(v)
    }
    fn epd_count_minterm(&mut self, f: DdNode, nvars: i32) -> Option<f64> {
        let (r, e) = self.dd.get_mut().epd_count_minterm(f, nvars);
        if r != 0 {
            return None;
        }
        Some(e.value * 2f64.powi(e.exponent))
    }
    fn count_path(&mut self, f: DdNode) -> f64 {
        self.dd.get_mut().count_path(f)
    }
    fn count_paths_to_non_zero(&mut self, f: DdNode) -> f64 {
        self.dd.get_mut().count_paths_to_non_zero(f)
    }
    fn count_leaves(&mut self, f: DdNode) -> i32 {
        self.dd.get_mut().count_leaves(f)
    }
    fn density(&mut self, f: DdNode, nvars: i32) -> f64 {
        self.dd.get_mut().density(f, nvars)
    }
    fn cof_minterm(&mut self, f: DdNode) -> Option<Vec<f64>> {
        let n = self.nvars();
        let v = self.dd.get_mut().cof_minterm(f)?;
        Some(v.into_iter().take(n + 1).collect())
    }
    fn support(&mut self, f: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().support(f);
        self.keep(r)
    }
    fn support_index(&mut self, f: DdNode) -> Option<Vec<i32>> {
        let n = self.nvars();
        let v = self.dd.get_mut().support_index(f);
        Some(v.into_iter().take(n).collect())
    }
    fn support_indices(&mut self, f: DdNode) -> Option<Vec<usize>> {
        Some(self.dd.get_mut().support_indices(f).into_iter().map(|x| x as usize).collect())
    }
    fn support_size(&mut self, f: DdNode) -> usize {
        self.dd.get_mut().support_size(f) as usize
    }
    fn vector_support(&mut self, fs: &[DdNode]) -> Option<DdNode> {
        let r = self.dd.get_mut().vector_support(fs);
        self.keep(r)
    }
    fn vector_support_index(&mut self, fs: &[DdNode]) -> Option<Vec<i32>> {
        let n = self.nvars();
        let v = self.dd.get_mut().vector_support_index(fs);
        Some(v.into_iter().take(n).collect())
    }
    fn vector_support_indices(&mut self, fs: &[DdNode]) -> Option<Vec<usize>> {
        Some(self.dd.get_mut().vector_support_indices(fs).into_iter().map(|x| x as usize).collect())
    }
    fn vector_support_size(&mut self, fs: &[DdNode]) -> usize {
        self.dd.get_mut().vector_support_size(fs) as usize
    }
    fn classify_support(&mut self, f: DdNode, g: DdNode) -> Option<(DdNode, DdNode, DdNode)> {
        let (c, of, og) = self.dd.get_mut().classify_support(f, g)?;
        Some((self.keep(Some(c))?, self.keep(Some(of))?, self.keep(Some(og))?))
    }
    fn bdd_compute_cube(&mut self, vars: &[usize], phase: Option<&[i32]>) -> Option<DdNode> {
        let v = self.vars_of(vars);
        let r = self.dd.get_mut().bdd_compute_cube(&v, phase, v.len() as i32);
        self.keep(r)
    }
    fn cube_array_to_bdd(&mut self, array: &[i32]) -> Option<DdNode> {
        let r = self.dd.get_mut().cube_array_to_bdd(array);
        self.keep(r)
    }
    fn bdd_to_cube_array(&mut self, f: DdNode) -> Option<Vec<i32>> {
        let n = self.nvars();
        let mut a = vec![-1; n + 1];
        let r = self.dd.get_mut().bdd_to_cube_array(f, &mut a);
        a.truncate(n);
        (r != 0).then_some(a)
    }
    fn indices_to_cube(&mut self, indices: &[usize]) -> Option<DdNode> {
        let r = self.dd.get_mut().indices_to_cube(&ints(indices));
        self.keep(r)
    }
    fn eval(&mut self, f: DdNode, inputs: &[i32]) -> DdNode {
        self.dd.get_mut().eval(f, inputs)
    }
    fn bdd_pick_one_cube(&mut self, f: DdNode) -> Option<Vec<i32>> {
        let n = self.nvars();
        let mut s = vec![7i8; n + 1];
        let r = self.dd.get_mut().bdd_pick_one_cube(f, &mut s);
        self.dd.get_mut().clear_error_code();
        (r != 0).then(|| s[..n].iter().map(|&c| c as i32).collect())
    }
    fn bdd_pick_one_minterm(&mut self, f: DdNode, vars: &[usize]) -> Option<DdNode> {
        let v = self.vars_of(vars);
        let r = self.dd.get_mut().bdd_pick_one_minterm(f, &v, v.len() as i32);
        self.dd.get_mut().clear_error_code();
        self.keep(r)
    }
    fn bdd_pick_arbitrary_minterms(&mut self, f: DdNode, vars: &[usize], k: usize) -> Option<Vec<DdNode>> {
        let v = self.vars_of(vars);
        let ns = self.dd.get_mut().bdd_pick_arbitrary_minterms(f, &v, v.len() as i32, k as i32)?;
        ns.into_iter().take(k).map(|x| self.keep(Some(x))).collect()
    }
    fn subset_with_mask_vars(&mut self, f: DdNode, vars: &[usize], mask: &[usize]) -> Option<DdNode> {
        let (v, m) = (self.vars_of(vars), self.vars_of(mask));
        let r = self.dd.get_mut().subset_with_mask_vars(f, &v, v.len() as i32, &m, m.len() as i32);
        self.keep(r)
    }
    fn split_set(&mut self, _s: DdNode, _xvars: &[usize], _m: f64) -> Option<DdNode> {
        panic!("not ported: Cudd_SplitSet (cuddSplit.c, package G5)")
    }
    fn foreach_cube(&mut self, f: DdNode) -> Option<Vec<(Vec<i32>, f64)>> {
        let n = self.nvars();
        let dd = self.dd.get_mut();
        let mut g = dd.first_cube(f)?;
        let mut out = Vec::new();
        while g.is_gen_empty() == 0 {
            out.push((g.cube()[..n].to_vec(), g.value()));
            dd.next_cube(&mut g);
        }
        dd.gen_free(g);
        Some(out)
    }
    fn foreach_prime(&mut self, l: DdNode, u: DdNode) -> Option<Vec<Vec<i32>>> {
        let n = self.nvars();
        let dd = self.dd.get_mut();
        let mut g = dd.first_prime(l, u)?;
        let mut out = Vec::new();
        while g.is_gen_empty() == 0 {
            out.push(g.cube()[..n].to_vec());
            dd.next_prime(&mut g);
        }
        dd.gen_free(g);
        Some(out)
    }
    fn foreach_node(&mut self, f: DdNode) -> Option<((u64, bool), Vec<NodeDesc>)> {
        let dd = self.dd.get_mut();
        let mut ids: HashMap<DdNode, u64> = HashMap::new();
        let mut id_of = |n: DdNode| -> u64 {
            let k = ids.len() as u64 + 1;
            *ids.entry(n.regular()).or_insert(k)
        };
        let mut g = dd.first_node(f)?;
        let mut out = Vec::new();
        while g.is_gen_empty() == 0 {
            let node = g.node();
            let id = id_of(node);
            if dd.is_constant(node) != 0 {
                out.push(NodeDesc::Const { id, value: dd.v(node) != 0.0 });
            } else {
                let (t, e) = (dd.t(node), dd.e(node));
                out.push(NodeDesc::Inner {
                    id,
                    var: dd.node_read_index(node) as usize,
                    then_: (id_of(t), t.is_complement()),
                    else_: (id_of(e), e.is_complement()),
                });
            }
            dd.next_node(&mut g);
        }
        dd.gen_free(g);
        Some(((id_of(f), f.is_complement()), out))
    }
    fn shortest_path(&mut self, f: DdNode, weight: Option<&[i32]>) -> Option<(DdNode, Vec<i32>, i64)> {
        let n = self.nvars();
        let mut sup = vec![-1; n + 1];
        let (r, len) = self.dd.get_mut().shortest_path(f, weight, Some(&mut sup));
        sup.truncate(n);
        Some((self.keep(r)?, sup, len as i64))
    }
    fn largest_cube(&mut self, f: DdNode) -> Option<(DdNode, i64)> {
        let (r, len) = self.dd.get_mut().largest_cube(f);
        Some((self.keep(r)?, len as i64))
    }
    fn shortest_length(&mut self, f: DdNode, weight: Option<&[i32]>) -> i64 {
        self.dd.get_mut().shortest_length(f, weight) as i64
    }
    fn decreasing(&mut self, f: DdNode, i: usize) -> Option<DdNode> {
        let r = self.dd.get_mut().decreasing(f, i as i32);
        self.keep(r)
    }
    fn increasing(&mut self, f: DdNode, i: usize) -> Option<DdNode> {
        let r = self.dd.get_mut().increasing(f, i as i32);
        self.keep(r)
    }
    fn equiv_dc(&mut self, f: DdNode, g: DdNode, d: DdNode) -> bool {
        self.dd.get_mut().equiv_dc(f, g, d) != 0
    }
    fn bdd_leq_unless(&mut self, f: DdNode, g: DdNode, d: DdNode) -> bool {
        self.dd.get_mut().bdd_leq_unless(f, g, d) != 0
    }
    bin!(bdd_make_prime);
    fn bdd_maximally_expand(&mut self, lb: DdNode, ub: DdNode, f: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_maximally_expand(lb, ub, f);
        self.keep(r)
    }
    bin!(bdd_largest_prime_unate);
    bin!(bdd_constrain);
    bin!(bdd_restrict);
    bin!(bdd_np_and);
    fn bdd_constrain_decomp(&mut self, f: DdNode) -> Option<Vec<DdNode>> {
        // Components are returned referenced (as in C).
        self.dd.get_mut().bdd_constrain_decomp(f)
    }
    fn bdd_char_to_vect(&mut self, f: DdNode) -> Option<Vec<DdNode>> {
        self.dd.get_mut().bdd_char_to_vect(f)
    }
    bin!(bdd_li_compaction);
    bin!(bdd_squeeze);
    bin!(bdd_interpolate);
    fn bdd_minimize(&mut self, _f: DdNode, _c: DdNode) -> Option<DdNode> {
        panic!("not ported: Cudd_bddMinimize (cuddGenCof.c, waits for package G5)")
    }
}
