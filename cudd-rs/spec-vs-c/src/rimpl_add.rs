//! [`AddOps`] for the Rust port: one-to-one with the C adapter in `ops_add.rs`.
//!
//! `Cudd_addRestrict` is not ported yet (listed in `RustImpl::UNPORTED`).

use std::collections::HashMap;

use cudd::{DdAop, DdMaop, DdManager, DdNode, DD_NON_CONSTANT};
use spec::AddFn;

use crate::imp::DdImpl;
use crate::ops_add::{AddMonadicOp, AddOp, AddOps, MaybeConst};
use crate::rimpl::RustImpl;

fn rs_op(op: AddOp) -> DdAop {
    match op {
        AddOp::Plus => DdAop::Plus,
        AddOp::Times => DdAop::Times,
        AddOp::Threshold => DdAop::Threshold,
        AddOp::SetNZ => DdAop::SetNZ,
        AddOp::Divide => DdAop::Divide,
        AddOp::Minus => DdAop::Minus,
        AddOp::Minimum => DdAop::Minimum,
        AddOp::Maximum => DdAop::Maximum,
        AddOp::OneZeroMaximum => DdAop::OneZeroMaximum,
        AddOp::Diff => DdAop::Diff,
        AddOp::Agreement => DdAop::Agreement,
        AddOp::Or => DdAop::Or,
        AddOp::Nand => DdAop::Nand,
        AddOp::Nor => DdAop::Nor,
        AddOp::Xor => DdAop::Xor,
        AddOp::Xnor => DdAop::Xnor,
    }
}

/// Reads an ADD structurally over `n` variables (for managers that grew).
fn read_add_n(dd: &DdManager, p: DdNode, n: usize, memo: &mut HashMap<DdNode, AddFn>) -> AddFn {
    if let Some(a) = memo.get(&p) {
        return a.clone();
    }
    let a = if dd.is_constant(p) != 0 {
        AddFn::constant(n, dd.v(p))
    } else {
        let i = dd.node_read_index(p) as usize;
        let (t, e) = (read_add_n(dd, dd.t(p), n, memo), read_add_n(dd, dd.e(p), n, memo));
        AddFn::from_fn(n, |m| if m >> i & 1 == 1 { t.get(m) } else { e.get(m) })
    };
    memo.insert(p, a.clone());
    a
}

impl RustImpl {
    fn add_vars_of(&mut self, idx: &[usize]) -> Vec<DdNode> {
        idx.iter().map(|&i| self.add_ith_var(i)).collect()
    }
    fn maybe_const(&mut self, r: DdNode, what: &str) -> MaybeConst<DdNode> {
        if r == DD_NON_CONSTANT {
            MaybeConst::NonConstant
        } else {
            MaybeConst::Dd(self.keep(Some(r)).unwrap_or_else(|| panic!("{what} returned NULL")))
        }
    }
}

macro_rules! un {
    ($name:ident) => {
        fn $name(&mut self, f: DdNode) -> Option<DdNode> {
            let r = self.dd.get_mut().$name(f);
            self.keep(r)
        }
    };
}
macro_rules! bin {
    ($name:ident) => {
        fn $name(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
            let r = self.dd.get_mut().$name(f, g);
            self.keep(r)
        }
    };
}

impl AddOps for RustImpl {
    fn add_background(&mut self) -> f64 {
        let dd = self.dd.get_mut();
        dd.v(dd.read_background())
    }
    fn add_new_var_read(&mut self) -> Option<(usize, AddFn)> {
        let p = self.dd.get_mut().add_new_var();
        let p = self.keep(p)?;
        let dd = self.dd.get_mut();
        let (size, idx) = (dd.read_size() as usize, dd.node_read_index(p) as usize);
        Some((idx, read_add_n(dd, p, size, &mut HashMap::new())))
    }
    fn add_new_var_at_level_read(&mut self, level: usize) -> Option<(usize, AddFn, usize)> {
        let p = self.dd.get_mut().add_new_var_at_level(level as i32);
        let p = self.keep(p)?;
        let dd = self.dd.get_mut();
        let (size, idx) = (dd.read_size() as usize, dd.node_read_index(p) as usize);
        let lvl = dd.read_perm(idx as i32) as usize;
        Some((idx, read_add_n(dd, p, size, &mut HashMap::new()), lvl))
    }
    bin!(add_exist_abstract);
    bin!(add_univ_abstract);
    bin!(add_or_abstract);
    fn add_apply(&mut self, op: AddOp, f: DdNode, g: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().add_apply(rs_op(op), f, g);
        self.keep(r)
    }
    fn add_monadic_apply(&mut self, op: AddMonadicOp, f: DdNode) -> Option<DdNode> {
        let o = match op {
            AddMonadicOp::Log => DdMaop::Log,
        };
        let r = self.dd.get_mut().add_monadic_apply(o, f);
        self.keep(r)
    }
    un!(add_find_max);
    un!(add_find_min);
    fn add_ith_bit(&mut self, f: DdNode, bit: u32) -> Option<DdNode> {
        let r = self.dd.get_mut().add_ith_bit(f, bit as i32);
        self.keep(r)
    }
    bin!(add_scalar_inverse);
    fn add_ite_constant(&mut self, f: DdNode, g: DdNode, h: DdNode) -> MaybeConst<DdNode> {
        let r = self.dd.get_mut().add_ite_constant(f, g, h);
        self.maybe_const(r, "add_ite_constant")
    }
    fn add_eval_const(&mut self, f: DdNode, g: DdNode) -> MaybeConst<DdNode> {
        let r = self.dd.get_mut().add_eval_const(f, g);
        self.maybe_const(r, "add_eval_const")
    }
    un!(add_cmpl);
    fn add_leq(&mut self, f: DdNode, g: DdNode) -> bool {
        self.dd.get_mut().add_leq(f, g) != 0
    }
    un!(add_negate);
    fn add_round_off(&mut self, f: DdNode, n: i32) -> Option<DdNode> {
        let r = self.dd.get_mut().add_round_off(f, n);
        self.keep(r)
    }
    fn add_walsh(&mut self, x: &[usize], y: &[usize]) -> Option<DdNode> {
        let (xs, ys) = (self.add_vars_of(x), self.add_vars_of(y));
        let r = self.dd.get_mut().add_walsh(&xs, &ys, x.len() as i32);
        self.keep(r)
    }
    fn add_residue(&mut self, bits: usize, modulus: u32, options: i32, top: usize) -> Option<DdNode> {
        let r = self.dd.get_mut().add_residue(bits as i32, modulus as i32, options, top as i32);
        self.keep(r)
    }
    fn add_matrix_multiply(&mut self, a: DdNode, b: DdNode, z: &[usize]) -> Option<DdNode> {
        let zs = self.add_vars_of(z);
        let r = self.dd.get_mut().add_matrix_multiply(a, b, &zs, z.len() as i32);
        self.keep(r)
    }
    fn add_times_plus(&mut self, a: DdNode, b: DdNode, z: &[usize]) -> Option<DdNode> {
        let zs = self.add_vars_of(z);
        let r = self.dd.get_mut().add_times_plus(a, b, &zs, z.len() as i32);
        self.keep(r)
    }
    fn add_triangle(&mut self, f: DdNode, g: DdNode, z: &[usize]) -> Option<DdNode> {
        let zs = self.add_vars_of(z);
        let r = self.dd.get_mut().add_triangle(f, g, &zs, z.len() as i32);
        self.keep(r)
    }
    fn add_outer_sum(&mut self, m: DdNode, r: DdNode, c: DdNode) -> Option<DdNode> {
        let p = self.dd.get_mut().add_outer_sum(m, r, c);
        self.keep(p)
    }
    fn add_bdd_threshold(&mut self, f: DdNode, value: f64) -> Option<DdNode> {
        let r = self.dd.get_mut().add_bdd_threshold(f, value);
        self.keep(r)
    }
    fn add_bdd_strict_threshold(&mut self, f: DdNode, value: f64) -> Option<DdNode> {
        let r = self.dd.get_mut().add_bdd_strict_threshold(f, value);
        self.keep(r)
    }
    fn add_bdd_interval(&mut self, f: DdNode, lower: f64, upper: f64) -> Option<DdNode> {
        let r = self.dd.get_mut().add_bdd_interval(f, lower, upper);
        self.keep(r)
    }
    fn add_bdd_ith_bit(&mut self, f: DdNode, bit: u32) -> Option<DdNode> {
        let r = self.dd.get_mut().add_bdd_ith_bit(f, bit as i32);
        self.keep(r)
    }
    un!(bdd_to_add);
    un!(add_bdd_pattern);
    fn add_compose(&mut self, f: DdNode, g: DdNode, v: usize) -> Option<DdNode> {
        let r = self.dd.get_mut().add_compose(f, g, v as i32);
        self.keep(r)
    }
    fn add_permute(&mut self, f: DdNode, permut: &[usize]) -> Option<DdNode> {
        let p: Vec<i32> = permut.iter().map(|&x| x as i32).collect();
        let r = self.dd.get_mut().add_permute(f, &p);
        self.keep(r)
    }
    fn add_swap_variables(&mut self, f: DdNode, x: &[usize], y: &[usize]) -> Option<DdNode> {
        let (xs, ys) = (self.add_vars_of(x), self.add_vars_of(y));
        let r = self.dd.get_mut().add_swap_variables(f, &xs, &ys, x.len() as i32);
        self.keep(r)
    }
    fn add_vector_compose(&mut self, f: DdNode, vector: &[DdNode]) -> Option<DdNode> {
        let r = self.dd.get_mut().add_vector_compose(f, vector);
        self.keep(r)
    }
    fn add_general_vector_compose(&mut self, f: DdNode, on: &[DdNode], off: &[DdNode]) -> Option<DdNode> {
        let r = self.dd.get_mut().add_general_vector_compose(f, on, off);
        self.keep(r)
    }
    fn add_non_sim_compose(&mut self, f: DdNode, vector: &[DdNode]) -> Option<DdNode> {
        let r = self.dd.get_mut().add_non_sim_compose(f, vector);
        self.keep(r)
    }
    bin!(add_constrain);
    fn add_restrict(&mut self, _f: DdNode, _c: DdNode) -> Option<DdNode> {
        panic!("not ported: Cudd_addRestrict")
    }
    fn add_xeqy(&mut self, x: &[usize], y: &[usize]) -> Option<DdNode> {
        let (xs, ys) = (self.add_vars_of(x), self.add_vars_of(y));
        let r = self.dd.get_mut().add_xeqy(x.len() as i32, &xs, &ys);
        self.keep(r)
    }
    fn add_hamming(&mut self, x: &[usize], y: &[usize]) -> Option<DdNode> {
        let (xs, ys) = (self.vars_of(x), self.vars_of(y));
        let r = self.dd.get_mut().add_hamming(&xs, &ys, x.len() as i32);
        self.keep(r)
    }
    fn equal_sup_norm(&mut self, f: DdNode, g: DdNode, tolerance: f64) -> bool {
        self.dd.get_mut().equal_sup_norm(f, g, tolerance, 0) != 0
    }
    fn add_compute_cube(&mut self, vars: &[usize], phase: Option<&[bool]>) -> Option<DdNode> {
        let vs = self.add_vars_of(vars);
        let ph: Option<Vec<i32>> = phase.map(|p| p.iter().map(|&b| b as i32).collect());
        let r = self.dd.get_mut().add_compute_cube(&vs, ph.as_deref(), vars.len() as i32);
        self.keep(r)
    }
    fn eval_add(&mut self, f: DdNode, m: u32) -> f64 {
        let inp: Vec<i32> = (0..self.nvars().max(1)).map(|i| (m >> i & 1) as i32).collect();
        let dd = self.dd.get_mut();
        let r = dd.eval(f, &inp);
        dd.v(r)
    }
    fn count_minterm_add(&mut self, f: DdNode, nvars: usize) -> f64 {
        self.dd.get_mut().count_minterm(f, nvars as i32)
    }
    fn count_path_add(&mut self, f: DdNode) -> f64 {
        self.dd.get_mut().count_path(f)
    }
    fn count_paths_to_non_zero_add(&mut self, f: DdNode) -> f64 {
        self.dd.get_mut().count_paths_to_non_zero(f)
    }
    fn count_leaves_add(&mut self, f: DdNode) -> usize {
        self.dd.get_mut().count_leaves(f) as usize
    }
}
