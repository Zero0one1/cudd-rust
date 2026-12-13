//! The interface an implementation under test must provide.
//!
//! [`DdImpl`] holds the primitives the harness needs to move between the spec models
//! ([`Tt`], [`AddFn`], [`Family`]) and an implementation's handles. Operations under test
//! live in the per-category traits (`ops_bdd::BddOps`, `ops_add::AddOps`, ...), all of which
//! extend `DdImpl`. To check another implementation (e.g. the Rust port), implement these
//! traits for it and call the same `checks::<YourImpl>()` lists.
//!
//! Conventions:
//! * Every handle returned by the implementation stays valid for the lifetime of the
//!   manager value (the C adapter references every result and never dereferences).
//! * Operations return `Option`: `None` is C's `NULL`.
//! * A manager is created per (check, n) batch with `n` BDD/ADD variables and `nz` ZDD
//!   variables, no automatic reordering, identity variable order.

use std::collections::HashMap;
use std::fmt::Debug;

use spec::{AddFn, Cube, Family, Tt};

/// Primitives of a decision-diagram implementation under test.
pub trait DdImpl: Sized {
    /// BDD handle.
    type Bdd: Copy + Eq + Debug;
    /// ADD handle.
    type Add: Copy + Eq + Debug;
    /// ZDD handle.
    type Zdd: Copy + Eq + Debug;
    /// Name of the implementation (for reports).
    const NAME: &'static str;
    /// Whether the ZDD primitives are available (checks skip their ZDD parts otherwise).
    const HAS_ZDD: bool = true;
    /// Operations (spec item names) the implementation does not provide yet; their checks
    /// are skipped and reported as "not ported".
    const UNPORTED: &'static [&'static str] = &[];

    /// A fresh manager with `nvars` BDD/ADD variables and `nzvars` ZDD variables.
    fn new(nvars: usize, nzvars: usize) -> Self;
    /// Number of BDD/ADD variables.
    fn nvars(&self) -> usize;
    /// Number of ZDD variables.
    fn nzvars(&self) -> usize;
    /// Current BDD variable order: `order[level] = index`.
    fn order(&self) -> Vec<usize>;
    /// Current ZDD variable order.
    fn zdd_order(&self) -> Vec<usize>;
    /// Runs the implementation's internal consistency checks.
    fn check_invariants(&mut self) -> Result<(), String>;

    // ---------------- BDD primitives ----------------
    /// The constant 1.
    fn bdd_one(&mut self) -> Self::Bdd;
    /// The logical constant 0.
    fn bdd_zero(&mut self) -> Self::Bdd;
    /// Projection function of variable index `i`.
    fn bdd_ith_var(&mut self, i: usize) -> Self::Bdd;
    /// Complement.
    fn bdd_not(&mut self, f: Self::Bdd) -> Self::Bdd;
    /// If-then-else.
    fn bdd_ite(&mut self, f: Self::Bdd, g: Self::Bdd, h: Self::Bdd) -> Option<Self::Bdd>;
    /// Reads back the function denoted by a BDD (structurally, without using operations).
    fn bdd_to_tt(&self, f: Self::Bdd) -> Tt;
    /// Number of nodes (`Cudd_DagSize`).
    fn bdd_dag_size(&self, f: Self::Bdd) -> usize;

    /// Builds the BDD of a truth table by Shannon expansion along the current order.
    fn bdd_from_tt(&mut self, t: &Tt) -> Self::Bdd {
        assert_eq!(t.n(), self.nvars(), "truth table has wrong number of variables");
        let order = self.order();
        let mut memo: HashMap<Tt, Self::Bdd> = HashMap::new();
        build_bdd(self, t, 0, &order, &mut memo)
    }
    /// Builds the BDD of a cube.
    fn bdd_cube(&mut self, c: &Cube) -> Self::Bdd {
        let t = c.to_tt(self.nvars());
        self.bdd_from_tt(&t)
    }
    /// The positive cube of a set of variables.
    fn bdd_vars_cube(&mut self, vars: u32) -> Self::Bdd {
        self.bdd_cube(&Cube::positive(vars))
    }

    // ---------------- ADD primitives ----------------
    /// The constant `c`.
    fn add_const(&mut self, c: f64) -> Self::Add;
    /// ADD projection function of variable index `i`.
    fn add_ith_var(&mut self, i: usize) -> Self::Add;
    /// ADD if-then-else (`f` a 0-1 ADD).
    fn add_ite(&mut self, f: Self::Add, g: Self::Add, h: Self::Add) -> Option<Self::Add>;
    /// Reads back the function denoted by an ADD.
    fn add_to_fn(&self, f: Self::Add) -> AddFn;
    /// Number of nodes (`Cudd_DagSize`).
    fn add_dag_size(&self, f: Self::Add) -> usize;
    /// Builds the ADD of a function by Shannon expansion along the current order.
    fn add_from_fn(&mut self, a: &AddFn) -> Self::Add {
        assert_eq!(a.n(), self.nvars());
        let order = self.order();
        build_add(self, a, 0, &order)
    }

    // ---------------- ZDD primitives ----------------
    /// The empty family (ZDD constant 0).
    fn zdd_empty(&mut self) -> Self::Zdd;
    /// The family `{∅}` (ZDD constant 1).
    fn zdd_base(&mut self) -> Self::Zdd;
    /// `Cudd_zddChange`: toggles `var` in every set.
    fn zdd_change(&mut self, p: Self::Zdd, var: usize) -> Option<Self::Zdd>;
    /// `Cudd_zddUnion`.
    fn zdd_union(&mut self, p: Self::Zdd, q: Self::Zdd) -> Option<Self::Zdd>;
    /// Reads back the family denoted by a ZDD.
    fn zdd_to_family(&self, z: Self::Zdd) -> Family;
    /// Number of nodes (`Cudd_DagSize`, terminals included).
    fn zdd_dag_size(&self, z: Self::Zdd) -> usize;
    /// Builds the ZDD of a family as a union of `zdd_change` chains.
    fn zdd_from_family(&mut self, f: &Family) -> Self::Zdd {
        assert_eq!(f.nz(), self.nzvars());
        let mut acc = self.zdd_empty();
        for &s in f.sets() {
            let mut z = self.zdd_base();
            for i in 0..f.nz() {
                if s >> i & 1 == 1 {
                    z = self.zdd_change(z, i).expect("zdd_change returned NULL while building a ZDD");
                }
            }
            acc = self.zdd_union(acc, z).expect("zdd_union returned NULL while building a ZDD");
        }
        acc
    }
}

fn build_bdd<I: DdImpl>(d: &mut I, t: &Tt, level: usize, order: &[usize], memo: &mut HashMap<Tt, I::Bdd>) -> I::Bdd {
    if let Some(b) = t.as_const() {
        return if b { d.bdd_one() } else { d.bdd_zero() };
    }
    if let Some(&h) = memo.get(t) {
        return h;
    }
    let v = order[level];
    let hi = build_bdd(d, &t.cofactor(v, true), level + 1, order, memo);
    let lo = build_bdd(d, &t.cofactor(v, false), level + 1, order, memo);
    let x = d.bdd_ith_var(v);
    let r = d.bdd_ite(x, hi, lo).expect("bdd_ite returned NULL while building a BDD");
    memo.insert(t.clone(), r);
    r
}

fn build_add<I: DdImpl>(d: &mut I, a: &AddFn, level: usize, order: &[usize]) -> I::Add {
    if let Some(c) = a.as_const() {
        return d.add_const(c);
    }
    let v = order[level];
    let hi = build_add(d, &a.cofactor(v, true), level + 1, order);
    let lo = build_add(d, &a.cofactor(v, false), level + 1, order);
    let x = d.add_ith_var(v);
    d.add_ite(x, hi, lo).expect("add_ite returned NULL while building an ADD")
}
