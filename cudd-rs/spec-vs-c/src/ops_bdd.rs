//! Adapters and checks for `spec::bdd`.

use spec::bdd as s;

use crate::cimpl::{CImpl, CNode};
use crate::ffi::*;
use crate::gen::{self, Rng};
use crate::harness::{for_cases, Cfg, Check, Stats};
use crate::imp::DdImpl;

/// Operations of `spec::bdd` that an implementation under test provides.
pub trait BddOps: DdImpl {
    /// `Cudd_bddAnd`.
    fn bdd_and(&mut self, f: Self::Bdd, g: Self::Bdd) -> Option<Self::Bdd>;
}

impl BddOps for CImpl {
    fn bdd_and(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        // SAFETY: live nodes of this manager.
        let r = unsafe { Cudd_bddAnd(self.dd, f.0, g.0) };
        self.keep(r)
    }
}

/// All checks of this category, instantiated for implementation `I`.
pub fn checks<I: BddOps>() -> Vec<Check> {
    vec![("dag_size", check_dag_sizes::<I>), ("bdd_ite", check_bdd_ite::<I>), ("bdd_and", check_bdd_and::<I>)]
}

/// Validates the spec's size models (`Tt::dag_size`, `AddFn::dag_size`,
/// `Family::dag_size`) and the harness round trip (build, read back) against the
/// implementation's `Cudd_DagSize`. Recorded as `dag_size`, `add_dag_size`, `zdd_dag_size`.
fn check_dag_sizes<I: DdImpl>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "dag_size", 0, cfg.nmax, |n| n, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let order = d.order();
        let f = gen::tt(r, n);
        let b = d.bdd_from_tt(&f);
        let back = d.bdd_to_tt(b);
        let (got, want) = (d.bdd_dag_size(b), f.dag_size(&order));
        st.record("dag_size", back == f && got == want, || format!("{tag} f={f:?} back={back:?} size got={got} want={want}"));
        let a = gen::add(r, n);
        let ba = d.add_from_fn(&a);
        let aback = d.add_to_fn(ba);
        let (got, want) = (d.add_dag_size(ba), a.dag_size(&order));
        st.record("add_dag_size", aback == a && got == want, || format!("{tag} a={a:?} back={aback:?} size got={got} want={want}"));
        let z = gen::family(r, d.nzvars());
        let bz = d.zdd_from_family(&z);
        let zback = d.zdd_to_family(bz);
        let (got, want) = (d.zdd_dag_size(bz), z.dag_size(&d.zdd_order()));
        st.record("zdd_dag_size", zback == z && got == want, || format!("{tag} z={z:?} back={zback:?} size got={got} want={want}"));
    });
}

fn check_bdd_ite<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_ite", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g, h) = (gen::tt(r, n), gen::tt(r, n), gen::tt(r, n));
        let (bf, bg, bh) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g), d.bdd_from_tt(&h));
        let res = d.bdd_ite(bf, bg, bh).map(|x| d.bdd_to_tt(x));
        let want = s::bdd_ite(&f, &g, &h);
        st.record("bdd_ite", res.as_ref() == Some(&want), || format!("{tag} f={f:?} g={g:?} h={h:?} got={res:?} want={want:?}"));
    });
}

fn check_bdd_and<I: BddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_and", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g) = (gen::tt(r, n), gen::tt(r, n));
        let (bf, bg) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g));
        let res = d.bdd_and(bf, bg).map(|x| d.bdd_to_tt(x));
        let want = s::bdd_and(&f, &g);
        st.record("bdd_and", res.as_ref() == Some(&want), || format!("{tag} f={f:?} g={g:?} got={res:?} want={want:?}"));
    });
}
