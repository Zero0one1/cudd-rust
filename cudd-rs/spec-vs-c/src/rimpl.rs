//! [`DdImpl`] for the safe-Rust port (`cudd` crate of this workspace).
//!
//! Mirrors [`crate::cimpl::CImpl`]: every node handed out has been referenced once
//! (`ref_`) and is never dereferenced, so handles stay valid for the manager's lifetime.
//! The manager sits in a `RefCell` because the read-back primitives of [`DdImpl`] take
//! `&self` while some port functions (`dag_size`) take `&mut self`.


use std::cell::{RefCell, RefMut};
use std::collections::HashMap;

use cudd::{DdManager, DdNode};
use spec::{AddFn, Family, Tt};

use crate::imp::DdImpl;

/// A `DdManager` of the Rust port under test.
pub struct RustImpl {
    /// The manager.
    pub dd: RefCell<DdManager>,
    n: usize,
    nz: usize,
}

impl RustImpl {
    /// Mutable access to the manager.
    pub fn m(&self) -> RefMut<'_, DdManager> {
        self.dd.borrow_mut()
    }
    /// References a result and wraps it; `None` stays `None`.
    pub fn keep(&mut self, p: Option<DdNode>) -> Option<DdNode> {
        if let Some(p) = p {
            self.dd.get_mut().ref_(p);
        }
        p
    }
    /// The projection functions of the listed variable indices.
    pub fn vars_of(&mut self, xs: &[usize]) -> Vec<DdNode> {
        xs.iter().map(|&i| self.bdd_ith_var(i)).collect()
    }
    /// Updates the number of ZDD variables after the manager created some.
    pub fn set_nz(&mut self, nz: usize) {
        self.nz = nz;
    }
    /// Updates the number of BDD variables after the manager created some.
    pub fn set_n(&mut self, n: usize) {
        self.n = n;
    }
    /// `Cudd_ReadErrorCode` as an integer (0 = no error).
    pub fn error_code(&self) -> i32 {
        self.dd.borrow().read_error_code() as i32
    }

    fn tt_rec(&self, p: DdNode, memo: &mut HashMap<DdNode, Tt>) -> Tt {
        let reg = p.regular();
        let t = if let Some(t) = memo.get(&reg) {
            t.clone()
        } else {
            let dd = self.dd.borrow();
            let t = if dd.is_constant(reg) != 0 {
                assert!(reg == dd.read_one(), "malformed BDD: reaches a constant other than 1 (value {})", dd.v(reg));
                Tt::one(self.n)
            } else {
                let i = dd.node_read_index(reg) as usize;
                assert!(i < self.n, "BDD node with index {i} >= nvars {}", self.n);
                let (th, el) = (dd.t(reg), dd.e(reg));
                assert!(!th.is_complement(), "malformed BDD: complemented then-arc");
                drop(dd);
                let (a, b) = (self.tt_rec(th, memo), self.tt_rec(el, memo));
                Tt::var(self.n, i).ite(&a, &b)
            };
            memo.insert(reg, t.clone());
            t
        };
        if p.is_complement() {
            t.not()
        } else {
            t
        }
    }
}

impl DdImpl for RustImpl {
    type Bdd = DdNode;
    type Add = DdNode;
    type Zdd = DdNode;
    const NAME: &'static str = "Rust port (cudd crate)";
    const UNPORTED: &'static [&'static str] = &[];

    fn new(nvars: usize, nzvars: usize) -> Self {
        let mut dd = DdManager::init(nvars as u32, nzvars as u32, cudd::CUDD_UNIQUE_SLOTS, 1 << 12, 0)
            .expect("DdManager::init failed");
        // Cudd_CheckKeys prints statistics on the manager's stdout: silence it.
        dd.set_stdout(Box::new(std::io::sink()));
        RustImpl { dd: RefCell::new(dd), n: nvars, nz: nzvars }
    }
    fn nvars(&self) -> usize {
        self.n
    }
    fn nzvars(&self) -> usize {
        self.nz
    }
    fn order(&self) -> Vec<usize> {
        let dd = self.dd.borrow();
        (0..self.n).map(|l| dd.read_inv_perm(l as i32) as usize).collect()
    }
    fn zdd_order(&self) -> Vec<usize> {
        let dd = self.dd.borrow();
        (0..self.nz).map(|l| dd.read_inv_perm_zdd(l as i32) as usize).collect()
    }
    fn check_invariants(&mut self) -> Result<(), String> {
        let dd = self.dd.get_mut();
        let (d, k) = (dd.debug_check(), dd.check_keys());
        if d == 0 && k == 0 {
            Ok(())
        } else {
            Err(format!("debug_check = {d}, check_keys = {k}"))
        }
    }

    fn bdd_one(&mut self) -> DdNode {
        self.dd.get_mut().read_one()
    }
    fn bdd_zero(&mut self) -> DdNode {
        self.dd.get_mut().read_logic_zero()
    }
    fn bdd_ith_var(&mut self, i: usize) -> DdNode {
        let p = self.dd.get_mut().bdd_ith_var(i as i32);
        self.keep(p).expect("bdd_ith_var returned None")
    }
    fn bdd_not(&mut self, f: DdNode) -> DdNode {
        f.not()
    }
    fn bdd_ite(&mut self, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
        let p = self.dd.get_mut().bdd_ite(f, g, h);
        self.keep(p)
    }
    fn bdd_to_tt(&self, f: DdNode) -> Tt {
        self.tt_rec(f, &mut HashMap::new())
    }
    fn bdd_dag_size(&self, f: DdNode) -> usize {
        self.m().dag_size(f) as usize
    }

    fn add_const(&mut self, c: f64) -> DdNode {
        let p = self.dd.get_mut().add_const(c);
        self.keep(p).expect("add_const returned None")
    }
    fn add_ith_var(&mut self, i: usize) -> DdNode {
        let p = self.dd.get_mut().add_ith_var(i as i32);
        self.keep(p).expect("add_ith_var returned None")
    }
    fn add_ite(&mut self, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
        let p = self.dd.get_mut().add_ite(f, g, h);
        self.keep(p)
    }
    fn add_to_fn(&self, f: DdNode) -> AddFn {
        fn rec(d: &RustImpl, p: DdNode, memo: &mut HashMap<DdNode, AddFn>) -> AddFn {
            assert!(!p.is_complement(), "malformed ADD: complemented arc");
            if let Some(a) = memo.get(&p) {
                return a.clone();
            }
            let dd = d.dd.borrow();
            let n = d.n;
            let a = if dd.is_constant(p) != 0 {
                AddFn::constant(n, dd.v(p))
            } else {
                let i = dd.node_read_index(p) as usize;
                assert!(i < n, "ADD node with index {i} >= nvars {n}");
                let (th, el) = (dd.t(p), dd.e(p));
                drop(dd);
                let (a, b) = (rec(d, th, memo), rec(d, el, memo));
                AddFn::from_fn(n, |m| if m >> i & 1 == 1 { a.get(m) } else { b.get(m) })
            };
            memo.insert(p, a.clone());
            a
        }
        rec(self, f, &mut HashMap::new())
    }
    fn add_dag_size(&self, f: DdNode) -> usize {
        self.m().dag_size(f) as usize
    }

    fn zdd_empty(&mut self) -> DdNode {
        self.dd.get_mut().read_zero()
    }
    fn zdd_base(&mut self) -> DdNode {
        self.dd.get_mut().read_one()
    }
    fn zdd_change(&mut self, p: DdNode, var: usize) -> Option<DdNode> {
        let r = self.dd.get_mut().zdd_change(p, var as i32);
        self.keep(r)
    }
    fn zdd_union(&mut self, p: DdNode, q: DdNode) -> Option<DdNode> {
        let r = self.dd.get_mut().zdd_union(p, q);
        self.keep(r)
    }
    fn zdd_to_family(&self, z: DdNode) -> Family {
        fn rec(d: &RustImpl, p: DdNode, memo: &mut HashMap<DdNode, Family>) -> Family {
            assert!(!p.is_complement(), "malformed ZDD: complemented arc");
            if let Some(f) = memo.get(&p) {
                return f.clone();
            }
            let dd = d.dd.borrow();
            let (one, zero) = (dd.read_one(), dd.read_zero());
            let f = if p == one {
                Family::base(d.nz)
            } else if p == zero {
                Family::empty(d.nz)
            } else {
                assert!(dd.is_constant(p) == 0, "malformed ZDD: constant other than 0/1");
                let i = dd.node_read_index(p) as usize;
                assert!(i < d.nz, "ZDD node with index {i} >= nzvars {}", d.nz);
                let (th, el) = (dd.t(p), dd.e(p));
                drop(dd);
                let t = rec(d, th, memo);
                assert!(t.sets().iter().all(|s| s >> i & 1 == 0), "malformed ZDD: variable repeated on a path");
                assert!(!t.is_empty(), "malformed ZDD: then-child is the empty family");
                rec(d, el, memo).union(&t.map(|s| s | (1 << i)))
            };
            memo.insert(p, f.clone());
            f
        }
        rec(self, z, &mut HashMap::new())
    }
    fn zdd_dag_size(&self, z: DdNode) -> usize {
        self.m().dag_size(z) as usize
    }
}
