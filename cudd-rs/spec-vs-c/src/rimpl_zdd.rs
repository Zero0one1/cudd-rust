//! [`ZddOps`] for the Rust port: one-to-one with the C adapter in `ops_zdd.rs`.

use cudd::DdNode;

use crate::imp::DdImpl;
use crate::ops_zdd::ZddOps;
use crate::rimpl::RustImpl;

macro_rules! z2 {
    ($name:ident) => {
        fn $name(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
            let r = self.dd.get_mut().$name(f, g);
            self.keep(r)
        }
    };
}

impl ZddOps for RustImpl {
    fn zdd_ith_var(&mut self, i: usize) -> Option<DdNode> {
        let r = self.dd.get_mut().zdd_ith_var(i as i32);
        self.keep(r)
    }
    fn read_zdd_one(&mut self, i: i32) -> Option<DdNode> {
        let r = self.dd.get_mut().read_zdd_one(i);
        self.keep(r)
    }
    fn zdd_vars_from_bdd_vars(&mut self, multiplicity: i32) -> Option<(usize, Vec<usize>)> {
        let dd = self.dd.get_mut();
        if dd.zdd_vars_from_bdd_vars(multiplicity) == 0 {
            return None;
        }
        let nz = dd.read_zdd_size() as usize;
        let order = (0..nz).map(|l| dd.read_inv_perm_zdd(l as i32) as usize).collect();
        Some((nz, order))
    }
    fn zdd_ite(&mut self, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().zdd_ite(f, g, h);
        self.keep(r)
    }
    z2!(zdd_intersect);
    z2!(zdd_diff);
    fn zdd_diff_const(&mut self, p: DdNode, q: DdNode) -> bool {
        // The result may be DD_NON_CONSTANT: only compared, never referenced.
        let dd = self.dd.get_mut();
        dd.zdd_diff_const(p, q) == dd.read_zero()
    }
    fn zdd_subset1(&mut self, p: DdNode, var: usize) -> Option<DdNode> {
        let r = self.dd.get_mut().zdd_subset1(p, var as i32);
        self.keep(r)
    }
    fn zdd_subset0(&mut self, p: DdNode, var: usize) -> Option<DdNode> {
        let r = self.dd.get_mut().zdd_subset0(p, var as i32);
        self.keep(r)
    }
    z2!(zdd_product);
    z2!(zdd_unate_product);
    z2!(zdd_weak_div);
    z2!(zdd_divide);
    z2!(zdd_weak_div_f);
    z2!(zdd_divide_f);
    fn zdd_complement(&mut self, f: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().zdd_complement(f);
        self.keep(r)
    }
    fn zdd_isop(&mut self, l: DdNode, u: DdNode) -> Option<(DdNode, DdNode)> {
        let (b, z) = self.dd.get_mut().zdd_isop(l, u)?;
        let z = self.keep(Some(z))?;
        let b = self.keep(Some(b))?;
        Some((b, z))
    }
    z2!(bdd_isop);
    fn make_bdd_from_zdd_cover(&mut self, f: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().make_bdd_from_zdd_cover(f);
        self.keep(r)
    }
    fn zdd_count(&mut self, p: DdNode) -> i64 {
        self.dd.get_mut().zdd_count(p) as i64
    }
    fn zdd_count_double(&mut self, p: DdNode) -> f64 {
        self.dd.get_mut().zdd_count_double(p)
    }
    fn zdd_count_minterm(&mut self, p: DdNode, path: i32) -> f64 {
        self.dd.get_mut().zdd_count_minterm(p, path)
    }
    fn zdd_dag_size(&mut self, p: DdNode) -> usize {
        self.dd.get_mut().zdd_dag_size(p) as usize
    }
    fn zdd_port_from_bdd(&mut self, b: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().zdd_port_from_bdd(b);
        self.keep(r)
    }
    fn zdd_port_to_bdd(&mut self, f: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().zdd_port_to_bdd(f);
        self.keep(r)
    }
    fn zdd_support(&mut self, f: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().zdd_support(f);
        self.keep(r)
    }
    fn zdd_paths(&mut self, f: DdNode) -> Option<Vec<Vec<u8>>> {
        let nz = self.nzvars();
        let dd = self.dd.get_mut();
        let mut g = dd.zdd_first_path(f)?;
        let mut out = Vec::new();
        while g.is_gen_empty() == 0 {
            out.push(g.cube()[..nz].iter().map(|&x| x as u8).collect());
            dd.zdd_next_path(&mut g);
        }
        dd.gen_free(g);
        Some(out)
    }
    fn zdd_cover_path_to_string(&mut self, path: &[u8]) -> Option<String> {
        assert_eq!(path.len(), self.nzvars());
        let p: Vec<i32> = path.iter().map(|&x| x as i32).collect();
        self.dd.get_mut().zdd_cover_path_to_string(&p)
    }
}
