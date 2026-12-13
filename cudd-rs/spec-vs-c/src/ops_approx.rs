//! Adapters and checks for `spec::approx`.
//!
//! Each check records the documented relation under the spec item's name (e.g.
//! `under_approx`). Properties that are *not* promised by the documentation but are
//! interesting to measure are recorded under `<op>/informative:<what>`; they are never
//! counted as deviations (see `tests/approx.rs`).

use std::os::raw::c_int;

use spec::approx as s;
use spec::Tt;

use crate::cimpl::{CImpl, CNode};
use crate::ffi::*;
use crate::gen::{self, Rng};
use crate::harness::{for_cases, Cfg, Check, Stats};
use crate::imp::DdImpl;

/// Operations of `spec::approx` that an implementation under test provides.
///
/// Decompositions return the array of parts (`None` when the C function returns 0).
pub trait ApproxOps: DdImpl {
    /// `Cudd_UnderApprox`.
    fn under_approx(&mut self, f: Self::Bdd, num_vars: i32, threshold: i32, safe: bool, quality: f64) -> Option<Self::Bdd>;
    /// `Cudd_OverApprox`.
    fn over_approx(&mut self, f: Self::Bdd, num_vars: i32, threshold: i32, safe: bool, quality: f64) -> Option<Self::Bdd>;
    /// `Cudd_RemapUnderApprox`.
    fn remap_under_approx(&mut self, f: Self::Bdd, num_vars: i32, threshold: i32, quality: f64) -> Option<Self::Bdd>;
    /// `Cudd_RemapOverApprox`.
    fn remap_over_approx(&mut self, f: Self::Bdd, num_vars: i32, threshold: i32, quality: f64) -> Option<Self::Bdd>;
    /// `Cudd_BiasedUnderApprox`.
    #[allow(clippy::too_many_arguments)]
    fn biased_under_approx(
        &mut self,
        f: Self::Bdd,
        b: Self::Bdd,
        num_vars: i32,
        threshold: i32,
        quality1: f64,
        quality0: f64,
    ) -> Option<Self::Bdd>;
    /// `Cudd_BiasedOverApprox`.
    #[allow(clippy::too_many_arguments)]
    fn biased_over_approx(
        &mut self,
        f: Self::Bdd,
        b: Self::Bdd,
        num_vars: i32,
        threshold: i32,
        quality1: f64,
        quality0: f64,
    ) -> Option<Self::Bdd>;
    /// `Cudd_SubsetHeavyBranch`.
    fn subset_heavy_branch(&mut self, f: Self::Bdd, num_vars: i32, threshold: i32) -> Option<Self::Bdd>;
    /// `Cudd_SupersetHeavyBranch`.
    fn superset_heavy_branch(&mut self, f: Self::Bdd, num_vars: i32, threshold: i32) -> Option<Self::Bdd>;
    /// `Cudd_SubsetShortPaths`.
    fn subset_short_paths(&mut self, f: Self::Bdd, num_vars: i32, threshold: i32, hardlimit: bool) -> Option<Self::Bdd>;
    /// `Cudd_SupersetShortPaths`.
    fn superset_short_paths(&mut self, f: Self::Bdd, num_vars: i32, threshold: i32, hardlimit: bool) -> Option<Self::Bdd>;
    /// `Cudd_SubsetCompress`.
    fn subset_compress(&mut self, f: Self::Bdd, nvars: i32, threshold: i32) -> Option<Self::Bdd>;
    /// `Cudd_SupersetCompress`.
    fn superset_compress(&mut self, f: Self::Bdd, nvars: i32, threshold: i32) -> Option<Self::Bdd>;
    /// `Cudd_bddClippingAnd`.
    fn bdd_clipping_and(&mut self, f: Self::Bdd, g: Self::Bdd, max_depth: i32, direction: i32) -> Option<Self::Bdd>;
    /// `Cudd_bddClippingAndAbstract`.
    fn bdd_clipping_and_abstract(
        &mut self,
        f: Self::Bdd,
        g: Self::Bdd,
        cube: Self::Bdd,
        max_depth: i32,
        direction: i32,
    ) -> Option<Self::Bdd>;
    /// `Cudd_bddApproxConjDecomp`.
    fn bdd_approx_conj_decomp(&mut self, f: Self::Bdd) -> Option<Vec<Self::Bdd>>;
    /// `Cudd_bddApproxDisjDecomp`.
    fn bdd_approx_disj_decomp(&mut self, f: Self::Bdd) -> Option<Vec<Self::Bdd>>;
    /// `Cudd_bddIterConjDecomp`.
    fn bdd_iter_conj_decomp(&mut self, f: Self::Bdd) -> Option<Vec<Self::Bdd>>;
    /// `Cudd_bddIterDisjDecomp`.
    fn bdd_iter_disj_decomp(&mut self, f: Self::Bdd) -> Option<Vec<Self::Bdd>>;
    /// `Cudd_bddGenConjDecomp`.
    fn bdd_gen_conj_decomp(&mut self, f: Self::Bdd) -> Option<Vec<Self::Bdd>>;
    /// `Cudd_bddGenDisjDecomp`.
    fn bdd_gen_disj_decomp(&mut self, f: Self::Bdd) -> Option<Vec<Self::Bdd>>;
    /// `Cudd_bddVarConjDecomp`.
    fn bdd_var_conj_decomp(&mut self, f: Self::Bdd) -> Option<Vec<Self::Bdd>>;
    /// `Cudd_bddVarDisjDecomp`.
    fn bdd_var_disj_decomp(&mut self, f: Self::Bdd) -> Option<Vec<Self::Bdd>>;
}

type DecompFn = unsafe extern "C" fn(*mut DdManager, *mut DdNode, *mut *mut *mut DdNode) -> c_int;

impl CImpl {
    fn decomp(&mut self, op: DecompFn, f: CNode) -> Option<Vec<CNode>> {
        let mut arr: *mut *mut DdNode = std::ptr::null_mut();
        // SAFETY: live node; on a non-zero return the array holds `k` referenced nodes and
        // was allocated with malloc by CUDD.
        let k = unsafe { op(self.dd, f.0, &mut arr) };
        if k <= 0 || arr.is_null() {
            return None;
        }
        let parts = (0..k as usize)
            // SAFETY: index < k.
            .map(|i| self.adopt(unsafe { *arr.add(i) }).expect("NULL part in decomposition"))
            .collect();
        // SAFETY: allocated by CUDD's ALLOC (malloc).
        unsafe { free(arr as *mut std::os::raw::c_void) };
        Some(parts)
    }
}

impl ApproxOps for CImpl {
    fn under_approx(&mut self, f: CNode, nv: i32, th: i32, safe: bool, q: f64) -> Option<CNode> {
        // SAFETY: live node of this manager.
        let r = unsafe { Cudd_UnderApprox(self.dd, f.0, nv, th, safe as c_int, q) };
        self.keep(r)
    }
    fn over_approx(&mut self, f: CNode, nv: i32, th: i32, safe: bool, q: f64) -> Option<CNode> {
        // SAFETY: live node of this manager.
        let r = unsafe { Cudd_OverApprox(self.dd, f.0, nv, th, safe as c_int, q) };
        self.keep(r)
    }
    fn remap_under_approx(&mut self, f: CNode, nv: i32, th: i32, q: f64) -> Option<CNode> {
        // SAFETY: live node of this manager.
        let r = unsafe { Cudd_RemapUnderApprox(self.dd, f.0, nv, th, q) };
        self.keep(r)
    }
    fn remap_over_approx(&mut self, f: CNode, nv: i32, th: i32, q: f64) -> Option<CNode> {
        // SAFETY: live node of this manager.
        let r = unsafe { Cudd_RemapOverApprox(self.dd, f.0, nv, th, q) };
        self.keep(r)
    }
    fn biased_under_approx(&mut self, f: CNode, b: CNode, nv: i32, th: i32, q1: f64, q0: f64) -> Option<CNode> {
        // SAFETY: live nodes of this manager.
        let r = unsafe { Cudd_BiasedUnderApprox(self.dd, f.0, b.0, nv, th, q1, q0) };
        self.keep(r)
    }
    fn biased_over_approx(&mut self, f: CNode, b: CNode, nv: i32, th: i32, q1: f64, q0: f64) -> Option<CNode> {
        // SAFETY: live nodes of this manager.
        let r = unsafe { Cudd_BiasedOverApprox(self.dd, f.0, b.0, nv, th, q1, q0) };
        self.keep(r)
    }
    fn subset_heavy_branch(&mut self, f: CNode, nv: i32, th: i32) -> Option<CNode> {
        // SAFETY: live node of this manager.
        let r = unsafe { Cudd_SubsetHeavyBranch(self.dd, f.0, nv, th) };
        self.keep(r)
    }
    fn superset_heavy_branch(&mut self, f: CNode, nv: i32, th: i32) -> Option<CNode> {
        // SAFETY: live node of this manager.
        let r = unsafe { Cudd_SupersetHeavyBranch(self.dd, f.0, nv, th) };
        self.keep(r)
    }
    fn subset_short_paths(&mut self, f: CNode, nv: i32, th: i32, hard: bool) -> Option<CNode> {
        // SAFETY: live node of this manager.
        let r = unsafe { Cudd_SubsetShortPaths(self.dd, f.0, nv, th, hard as c_int) };
        self.keep(r)
    }
    fn superset_short_paths(&mut self, f: CNode, nv: i32, th: i32, hard: bool) -> Option<CNode> {
        // SAFETY: live node of this manager.
        let r = unsafe { Cudd_SupersetShortPaths(self.dd, f.0, nv, th, hard as c_int) };
        self.keep(r)
    }
    fn subset_compress(&mut self, f: CNode, nv: i32, th: i32) -> Option<CNode> {
        // SAFETY: live node of this manager.
        let r = unsafe { Cudd_SubsetCompress(self.dd, f.0, nv, th) };
        self.keep(r)
    }
    fn superset_compress(&mut self, f: CNode, nv: i32, th: i32) -> Option<CNode> {
        // SAFETY: live node of this manager.
        let r = unsafe { Cudd_SupersetCompress(self.dd, f.0, nv, th) };
        self.keep(r)
    }
    fn bdd_clipping_and(&mut self, f: CNode, g: CNode, max_depth: i32, direction: i32) -> Option<CNode> {
        // SAFETY: live nodes of this manager.
        let r = unsafe { Cudd_bddClippingAnd(self.dd, f.0, g.0, max_depth, direction) };
        self.keep(r)
    }
    fn bdd_clipping_and_abstract(&mut self, f: CNode, g: CNode, cube: CNode, max_depth: i32, direction: i32) -> Option<CNode> {
        // SAFETY: live nodes of this manager.
        let r = unsafe { Cudd_bddClippingAndAbstract(self.dd, f.0, g.0, cube.0, max_depth, direction) };
        self.keep(r)
    }
    fn bdd_approx_conj_decomp(&mut self, f: CNode) -> Option<Vec<CNode>> {
        self.decomp(Cudd_bddApproxConjDecomp, f)
    }
    fn bdd_approx_disj_decomp(&mut self, f: CNode) -> Option<Vec<CNode>> {
        self.decomp(Cudd_bddApproxDisjDecomp, f)
    }
    fn bdd_iter_conj_decomp(&mut self, f: CNode) -> Option<Vec<CNode>> {
        self.decomp(Cudd_bddIterConjDecomp, f)
    }
    fn bdd_iter_disj_decomp(&mut self, f: CNode) -> Option<Vec<CNode>> {
        self.decomp(Cudd_bddIterDisjDecomp, f)
    }
    fn bdd_gen_conj_decomp(&mut self, f: CNode) -> Option<Vec<CNode>> {
        self.decomp(Cudd_bddGenConjDecomp, f)
    }
    fn bdd_gen_disj_decomp(&mut self, f: CNode) -> Option<Vec<CNode>> {
        self.decomp(Cudd_bddGenDisjDecomp, f)
    }
    fn bdd_var_conj_decomp(&mut self, f: CNode) -> Option<Vec<CNode>> {
        self.decomp(Cudd_bddVarConjDecomp, f)
    }
    fn bdd_var_disj_decomp(&mut self, f: CNode) -> Option<Vec<CNode>> {
        self.decomp(Cudd_bddVarDisjDecomp, f)
    }
}

/// All checks of this category, instantiated for implementation `I`.
pub fn checks<I: ApproxOps>() -> Vec<Check> {
    vec![
        ("under_approx", check_under_over::<I>),
        ("remap_under_approx", check_remap::<I>),
        ("biased_under_approx", check_biased::<I>),
        ("subset_heavy_branch", check_heavy_branch::<I>),
        ("subset_short_paths", check_short_paths::<I>),
        ("subset_compress", check_compress::<I>),
        ("bdd_clipping_and", check_clipping_and::<I>),
        ("bdd_clipping_and_abstract", check_clipping_and_abstract::<I>),
        ("bdd_approx_conj_decomp", check_decomps::<I>),
    ]
}

// ---------------------------------------------------------------------------
// Parameter generators
// ---------------------------------------------------------------------------

/// `numVars`: 0 (default), the number of manager variables, the support size, and more.
fn num_vars(r: &mut Rng, n: usize, f: &Tt) -> i32 {
    let supp = f.support().count_ones() as i32;
    *r.pick(&[0, n as i32, supp, n as i32 + 2])
}

/// `threshold`: 0, 1, 2, around the size of `f`, and large.
fn threshold(r: &mut Rng, n: usize, size_f: usize) -> i32 {
    let s = size_f as i32;
    *r.pick(&[0, 1, 2, s / 2, s - 1, s, s + 1, s + n as i32, 1000])
}

/// Number of internal nodes on a shortest root-to-1 path of the BDD of `f` under `order`
/// (`usize::MAX` for the constant 0).
fn shortest_path_nodes(f: &Tt, level: usize, order: &[usize]) -> usize {
    match f.as_const() {
        Some(true) => return 0,
        Some(false) => return usize::MAX,
        None => {}
    }
    let v = order[level];
    if !f.depends_on(v) {
        return shortest_path_nodes(f, level + 1, order);
    }
    let a = shortest_path_nodes(&f.cofactor(v, true), level + 1, order);
    let b = shortest_path_nodes(&f.cofactor(v, false), level + 1, order);
    a.min(b).saturating_add(1)
}

fn quality(r: &mut Rng) -> f64 {
    *r.pick(&[0.0, 0.5, 1.0, 1.5, 3.0])
}

fn fmt_opt(t: &Option<Tt>) -> String {
    match t {
        Some(t) => format!("{t:?}"),
        None => "NULL".into(),
    }
}

/// Records the duality "over(f) == not(under(not f))" under `op`.
fn record_dual(st: &mut Stats, op: &str, tag: &str, over: &Option<Tt>, under_not: &Option<Tt>, dual: fn(&Tt) -> Tt) {
    // Both NULL is consistent with the duality; a NULL result is reported by the main relation.
    let want = under_not.as_ref().map(dual);
    st.record(op, *over == want, || {
        format!("{tag} duality: over(f) = {} but not(under(not f)) = {}", fmt_opt(over), fmt_opt(&want))
    });
}

fn informative_not_larger(st: &mut Stats, op: &str, tag: &str, f: &Tt, r: &Option<Tt>, order: &[usize]) {
    if let Some(r) = r {
        let (sf, sr) = (f.dag_size(order), r.dag_size(order));
        st.record(&format!("{op}/informative:size<=size(f)"), sr <= sf, || format!("{tag} f={f:?} size(f)={sf} size(r)={sr}"));
    }
}

// ---------------------------------------------------------------------------
// cuddApprox.c
// ---------------------------------------------------------------------------

fn check_under_over<I: ApproxOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "under_approx", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let order = d.order();
        let f = gen::tt(r, n);
        let (nv, th, safe, q) = (num_vars(r, n, &f), threshold(r, n, f.dag_size(&order)), r.chance(0.5), quality(r));
        let bf = d.bdd_from_tt(&f);
        let bnf = d.bdd_not(bf);
        let u = d.under_approx(bf, nv, th, safe, q).map(|x| d.bdd_to_tt(x));
        st.record("under_approx", u.as_ref().is_some_and(|u| s::under_approx_ok(&f, nv, th, safe, q, &order, u)), || {
            format!("{tag} f={f:?} numVars={nv} threshold={th} safe={safe} quality={q} got={}", fmt_opt(&u))
        });
        informative_not_larger(st, "under_approx", tag, &f, &u, &order);
        let o = d.over_approx(bf, nv, th, safe, q).map(|x| d.bdd_to_tt(x));
        st.record("over_approx", o.as_ref().is_some_and(|o| s::over_approx_ok(&f, nv, th, safe, q, &order, o)), || {
            format!("{tag} f={f:?} numVars={nv} threshold={th} safe={safe} quality={q} got={}", fmt_opt(&o))
        });
        let un = d.under_approx(bnf, nv, th, safe, q).map(|x| d.bdd_to_tt(x));
        record_dual(st, "over_approx", tag, &o, &un, s::over_approx);
    });
}

fn check_remap<I: ApproxOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "remap_under_approx", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let order = d.order();
        let f = gen::tt(r, n);
        let (nv, th, q) = (num_vars(r, n, &f), threshold(r, n, f.dag_size(&order)), quality(r));
        let bf = d.bdd_from_tt(&f);
        let bnf = d.bdd_not(bf);
        let u = d.remap_under_approx(bf, nv, th, q).map(|x| d.bdd_to_tt(x));
        st.record("remap_under_approx", u.as_ref().is_some_and(|u| s::remap_under_approx_ok(&f, nv, th, q, &order, u)), || {
            format!("{tag} f={f:?} numVars={nv} threshold={th} quality={q} got={}", fmt_opt(&u))
        });
        informative_not_larger(st, "remap_under_approx", tag, &f, &u, &order);
        let o = d.remap_over_approx(bf, nv, th, q).map(|x| d.bdd_to_tt(x));
        st.record("remap_over_approx", o.as_ref().is_some_and(|o| s::remap_over_approx_ok(&f, nv, th, q, &order, o)), || {
            format!("{tag} f={f:?} numVars={nv} threshold={th} quality={q} got={}", fmt_opt(&o))
        });
        let un = d.remap_under_approx(bnf, nv, th, q).map(|x| d.bdd_to_tt(x));
        record_dual(st, "remap_over_approx", tag, &o, &un, s::remap_over_approx);
    });
}

fn check_biased<I: ApproxOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "biased_under_approx", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let order = d.order();
        let f = gen::tt(r, n);
        let b = gen::tt(r, n);
        let (nv, th, q1, q0) = (num_vars(r, n, &f), threshold(r, n, f.dag_size(&order)), quality(r), quality(r));
        let bf = d.bdd_from_tt(&f);
        let bb = d.bdd_from_tt(&b);
        let bnf = d.bdd_not(bf);
        let u = d.biased_under_approx(bf, bb, nv, th, q1, q0).map(|x| d.bdd_to_tt(x));
        st.record(
            "biased_under_approx",
            u.as_ref().is_some_and(|u| s::biased_under_approx_ok(&f, &b, nv, th, q1, q0, &order, u)),
            || format!("{tag} f={f:?} b={b:?} numVars={nv} threshold={th} q1={q1} q0={q0} got={}", fmt_opt(&u)),
        );
        if let Some(u) = &u {
            // "tries to [...] preserve the given function where the bias is 1": a goal only.
            st.record("biased_under_approx/informative:preserves-f-on-b", f.and(&b) == u.and(&b), || {
                format!("{tag} f={f:?} b={b:?} q1={q1} q0={q0} th={th} got={u:?}")
            });
        }
        let o = d.biased_over_approx(bf, bb, nv, th, q1, q0).map(|x| d.bdd_to_tt(x));
        st.record(
            "biased_over_approx",
            o.as_ref().is_some_and(|o| s::biased_over_approx_ok(&f, &b, nv, th, q1, q0, &order, o)),
            || format!("{tag} f={f:?} b={b:?} numVars={nv} threshold={th} q1={q1} q0={q0} got={}", fmt_opt(&o)),
        );
        let un = d.biased_under_approx(bnf, bb, nv, th, q1, q0).map(|x| d.bdd_to_tt(x));
        record_dual(st, "biased_over_approx", tag, &o, &un, s::biased_over_approx);
    });
}

// ---------------------------------------------------------------------------
// cuddSubsetHB.c, cuddSubsetSP.c, cuddGenCof.c (compress)
// ---------------------------------------------------------------------------

fn check_heavy_branch<I: ApproxOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "subset_heavy_branch", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let order = d.order();
        let f = gen::tt(r, n);
        let (nv, th) = (num_vars(r, n, &f), threshold(r, n, f.dag_size(&order)));
        let bf = d.bdd_from_tt(&f);
        let bnf = d.bdd_not(bf);
        let u = d.subset_heavy_branch(bf, nv, th).map(|x| d.bdd_to_tt(x));
        st.record("subset_heavy_branch", u.as_ref().is_some_and(|u| s::subset_heavy_branch_ok(&f, nv, th, &order, u)), || {
            format!("{tag} f={f:?} numVars={nv} threshold={th} got={}", fmt_opt(&u))
        });
        if let Some(u) = &u {
            let su = u.dag_size(&order);
            st.record("subset_heavy_branch/informative:internal-nodes<=threshold", su as i64 - 1 <= th as i64, || {
                format!("{tag} f={f:?} numVars={nv} threshold={th} size(r)={su} r={u:?}")
            });
            if th as usize > n {
                st.record("subset_heavy_branch/informative:internal-nodes<=threshold-if-threshold>n", su - 1 <= th as usize, || {
                    format!("{tag} f={f:?} numVars={nv} threshold={th} size(r)={su} r={u:?}")
                });
            }
        }
        let o = d.superset_heavy_branch(bf, nv, th).map(|x| d.bdd_to_tt(x));
        st.record("superset_heavy_branch", o.as_ref().is_some_and(|o| s::superset_heavy_branch_ok(&f, nv, th, &order, o)), || {
            format!("{tag} f={f:?} numVars={nv} threshold={th} got={}", fmt_opt(&o))
        });
        let un = d.subset_heavy_branch(bnf, nv, th).map(|x| d.bdd_to_tt(x));
        record_dual(st, "superset_heavy_branch", tag, &o, &un, s::superset_heavy_branch);
    });
}

fn check_short_paths<I: ApproxOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "subset_short_paths", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let order = d.order();
        let f = gen::tt(r, n);
        let sf = f.dag_size(&order);
        let (nv, th, hard) = (num_vars(r, n, &f), threshold(r, n, sf), r.chance(0.5));
        let bf = d.bdd_from_tt(&f);
        let bnf = d.bdd_not(bf);
        let u = d.subset_short_paths(bf, nv, th, hard).map(|x| d.bdd_to_tt(x));
        st.record("subset_short_paths", u.as_ref().is_some_and(|u| s::subset_short_paths_ok(&f, nv, th, hard, &order, u)), || {
            format!(
                "{tag} f={f:?} size(f)={sf} numVars={nv} threshold={th} hardlimit={hard} got={} size(got)={:?}",
                fmt_opt(&u),
                u.as_ref().map(|u| u.dag_size(&order))
            )
        });
        match &u {
            None => st.record("subset_short_paths/informative:non-NULL", false, || {
                format!("{tag} f={f:?} size(f)={sf} numVars={nv} threshold={th} hardlimit={hard} -> NULL")
            }),
            Some(u) => {
                st.record("subset_short_paths/informative:non-NULL", true, String::new);
                let sp = shortest_path_nodes(&f, 0, &order);
                if hard && th >= 0 && th as usize >= sp {
                    let su = u.dag_size(&order);
                    st.record("subset_short_paths/informative:hardlimit-if-threshold>=shortest-path", su - 1 <= th as usize, || {
                        format!("{tag} f={f:?} size(f)={sf} numVars={nv} threshold={th} shortest={sp} got={u:?} size(got)={su}")
                    });
                }
            }
        }
        if let Some(u) = &u {
            if sf as i64 <= th as i64 {
                st.record("subset_short_paths/informative:unchanged-if-size<=threshold", *u == f, || {
                    format!("{tag} f={f:?} size(f)={sf} numVars={nv} threshold={th} hardlimit={hard} got={u:?}")
                });
            }
        }
        let o = d.superset_short_paths(bf, nv, th, hard).map(|x| d.bdd_to_tt(x));
        st.record("superset_short_paths", o.as_ref().is_some_and(|o| s::superset_short_paths_ok(&f, nv, th, hard, &order, o)), || {
            format!("{tag} f={f:?} numVars={nv} threshold={th} hardlimit={hard} got={}", fmt_opt(&o))
        });
        let un = d.subset_short_paths(bnf, nv, th, hard).map(|x| d.bdd_to_tt(x));
        record_dual(st, "superset_short_paths", tag, &o, &un, s::superset_short_paths);
    });
}

fn check_compress<I: ApproxOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "subset_compress", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let order = d.order();
        let f = gen::tt(r, n);
        let (nv, th) = (num_vars(r, n, &f), threshold(r, n, f.dag_size(&order)));
        let bf = d.bdd_from_tt(&f);
        let bnf = d.bdd_not(bf);
        let u = d.subset_compress(bf, nv, th).map(|x| d.bdd_to_tt(x));
        st.record("subset_compress", u.as_ref().is_some_and(|u| s::subset_compress_ok(&f, nv, th, &order, u)), || {
            format!("{tag} f={f:?} nvars={nv} threshold={th} got={}", fmt_opt(&u))
        });
        let o = d.superset_compress(bf, nv, th).map(|x| d.bdd_to_tt(x));
        st.record("superset_compress", o.as_ref().is_some_and(|o| s::superset_compress_ok(&f, nv, th, &order, o)), || {
            format!("{tag} f={f:?} nvars={nv} threshold={th} got={}", fmt_opt(&o))
        });
        let un = d.subset_compress(bnf, nv, th).map(|x| d.bdd_to_tt(x));
        record_dual(st, "superset_compress/informative:duality", tag, &o, &un, s::superset_compress);
    });
}

// ---------------------------------------------------------------------------
// cuddClip.c
// ---------------------------------------------------------------------------

fn max_depth(r: &mut Rng, n: usize) -> i32 {
    *r.pick(&[0, 1, 2, n as i32 / 2, n as i32, n as i32 + 1, 100])
}

fn check_clipping_and<I: ApproxOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_clipping_and", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g) = (gen::tt(r, n), gen::tt(r, n));
        let (md, dir) = (max_depth(r, n), r.below(2) as i32);
        let (bf, bg) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g));
        let res = d.bdd_clipping_and(bf, bg, md, dir).map(|x| d.bdd_to_tt(x));
        st.record("bdd_clipping_and", res.as_ref().is_some_and(|x| s::bdd_clipping_and_ok(&f, &g, md, dir, x)), || {
            format!("{tag} f={f:?} g={g:?} maxDepth={md} direction={dir} got={}", fmt_opt(&res))
        });
        if let Some(x) = &res {
            if md as usize >= n {
                st.record("bdd_clipping_and/informative:exact-if-maxDepth>=n", *x == f.and(&g), || {
                    format!("{tag} f={f:?} g={g:?} maxDepth={md} direction={dir} got={x:?}")
                });
            }
        }
    });
}

fn check_clipping_and_abstract<I: ApproxOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_clipping_and_abstract", 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
        let n = d.nvars();
        let (f, g) = (gen::tt(r, n), gen::tt(r, n));
        let vars = gen::var_set(r, n);
        let (md, dir) = (max_depth(r, n), r.below(2) as i32);
        let (bf, bg) = (d.bdd_from_tt(&f), d.bdd_from_tt(&g));
        let cube = d.bdd_vars_cube(vars);
        let res = d.bdd_clipping_and_abstract(bf, bg, cube, md, dir).map(|x| d.bdd_to_tt(x));
        st.record(
            "bdd_clipping_and_abstract",
            res.as_ref().is_some_and(|x| s::bdd_clipping_and_abstract_ok(&f, &g, vars, md, dir, x)),
            || format!("{tag} f={f:?} g={g:?} vars={vars:#b} maxDepth={md} direction={dir} got={}", fmt_opt(&res)),
        );
        if let Some(x) = &res {
            if md as usize >= n {
                st.record("bdd_clipping_and_abstract/informative:exact-if-maxDepth>=n", *x == f.and(&g).exists(vars), || {
                    format!("{tag} f={f:?} g={g:?} vars={vars:#b} maxDepth={md} direction={dir} got={x:?}")
                });
            }
        }
    });
}

// ---------------------------------------------------------------------------
// cuddDecomp.c
// ---------------------------------------------------------------------------

type DecompOp<I> = fn(&mut I, <I as DdImpl>::Bdd) -> Option<Vec<<I as DdImpl>::Bdd>>;
type DecompRel = fn(&Tt, &[Tt]) -> bool;

fn check_decomps<I: ApproxOps>(cfg: &Cfg, st: &mut Stats) {
    let ops: Vec<(&str, DecompOp<I>, DecompRel)> = vec![
        ("bdd_approx_conj_decomp", I::bdd_approx_conj_decomp, s::bdd_approx_conj_decomp_ok),
        ("bdd_approx_disj_decomp", I::bdd_approx_disj_decomp, s::bdd_approx_disj_decomp_ok),
        ("bdd_iter_conj_decomp", I::bdd_iter_conj_decomp, s::bdd_iter_conj_decomp_ok),
        ("bdd_iter_disj_decomp", I::bdd_iter_disj_decomp, s::bdd_iter_disj_decomp_ok),
        ("bdd_gen_conj_decomp", I::bdd_gen_conj_decomp, s::bdd_gen_conj_decomp_ok),
        ("bdd_gen_disj_decomp", I::bdd_gen_disj_decomp, s::bdd_gen_disj_decomp_ok),
        ("bdd_var_conj_decomp", I::bdd_var_conj_decomp, s::bdd_var_conj_decomp_ok),
        ("bdd_var_disj_decomp", I::bdd_var_disj_decomp, s::bdd_var_disj_decomp_ok),
    ];
    for (name, op, rel) in ops {
        for_cases::<I>(cfg, st, name, 0, cfg.nmax, |_| 0, |d, r: &mut Rng, st, tag| {
            let n = d.nvars();
            let f = gen::tt(r, n);
            let bf = d.bdd_from_tt(&f);
            let parts = op(d, bf).map(|ps| ps.into_iter().map(|p| d.bdd_to_tt(p)).collect::<Vec<Tt>>());
            st.record(name, parts.as_ref().is_some_and(|ps| rel(&f, ps)), || format!("{tag} f={f:?} got={parts:?}"));
            if let Some(ps) = &parts {
                if ps.len() == 2 && name.starts_with("bdd_var_") {
                    // the variable is one of f's support ("chosen so as to balance ...")
                    let supp = f.support();
                    let in_supp = (0..n).filter(|&x| supp >> x & 1 == 1).any(|x| {
                        let v = Tt::var(n, x);
                        let (a, b) = if name.contains("conj") { (f.or(&v), f.or(&v.not())) } else { (f.and(&v), f.and(&v.not())) };
                        (ps[0] == a && ps[1] == b) || (ps[0] == b && ps[1] == a)
                    });
                    st.record(&format!("{name}/informative:var-in-support"), in_supp, || format!("{tag} f={f:?} got={ps:?}"));
                }
            }
        });
    }
}
