//! Adapters and checks for `spec::zdd`.

use std::os::raw::{c_char, c_int};

use spec::zdd as s;
use spec::{Family, Tt};

use crate::cimpl::{CImpl, CNode};
use crate::ffi::*;
use crate::gen::{self, Rng};
use crate::harness::{for_cases, Cfg, Check, Stats};
use crate::imp::DdImpl;

extern "C" {
    // Omitted from ffi.rs (string-producing); declared here as in cudd.h.
    fn Cudd_zddCoverPathToString(zdd: *mut DdManager, path: *mut c_int, str_: *mut c_char) -> *mut c_char;
}

/// Operations of `spec::zdd` that an implementation under test provides.
/// (`Cudd_zddChange`, `Cudd_zddUnion`, `Cudd_ReadOne`, `Cudd_ReadZero` are the `DdImpl`
/// primitives `zdd_change`, `zdd_union`, `zdd_base`, `zdd_empty`.)
pub trait ZddOps: DdImpl {
    /// `Cudd_zddIthVar`.
    fn zdd_ith_var(&mut self, i: usize) -> Option<Self::Zdd>;
    /// `Cudd_ReadZddOne`.
    fn read_zdd_one(&mut self, i: i32) -> Option<Self::Zdd>;
    /// `Cudd_zddVarsFromBddVars`; on success returns the new number of ZDD variables and the
    /// ZDD order (`order[level] = index`); `None` if the C function returns 0.
    fn zdd_vars_from_bdd_vars(&mut self, multiplicity: i32) -> Option<(usize, Vec<usize>)>;
    /// `Cudd_zddIte`.
    fn zdd_ite(&mut self, f: Self::Zdd, g: Self::Zdd, h: Self::Zdd) -> Option<Self::Zdd>;
    /// `Cudd_zddIntersect`.
    fn zdd_intersect(&mut self, p: Self::Zdd, q: Self::Zdd) -> Option<Self::Zdd>;
    /// `Cudd_zddDiff`.
    fn zdd_diff(&mut self, p: Self::Zdd, q: Self::Zdd) -> Option<Self::Zdd>;
    /// `Cudd_zddDiffConst`: `true` iff the returned pointer is the empty ZDD.
    fn zdd_diff_const(&mut self, p: Self::Zdd, q: Self::Zdd) -> bool;
    /// `Cudd_zddSubset1`.
    fn zdd_subset1(&mut self, p: Self::Zdd, var: usize) -> Option<Self::Zdd>;
    /// `Cudd_zddSubset0`.
    fn zdd_subset0(&mut self, p: Self::Zdd, var: usize) -> Option<Self::Zdd>;
    /// `Cudd_zddProduct`.
    fn zdd_product(&mut self, f: Self::Zdd, g: Self::Zdd) -> Option<Self::Zdd>;
    /// `Cudd_zddUnateProduct`.
    fn zdd_unate_product(&mut self, f: Self::Zdd, g: Self::Zdd) -> Option<Self::Zdd>;
    /// `Cudd_zddWeakDiv`.
    fn zdd_weak_div(&mut self, f: Self::Zdd, g: Self::Zdd) -> Option<Self::Zdd>;
    /// `Cudd_zddDivide`.
    fn zdd_divide(&mut self, f: Self::Zdd, g: Self::Zdd) -> Option<Self::Zdd>;
    /// `Cudd_zddWeakDivF`.
    fn zdd_weak_div_f(&mut self, f: Self::Zdd, g: Self::Zdd) -> Option<Self::Zdd>;
    /// `Cudd_zddDivideF`.
    fn zdd_divide_f(&mut self, f: Self::Zdd, g: Self::Zdd) -> Option<Self::Zdd>;
    /// `Cudd_zddComplement`.
    fn zdd_complement(&mut self, f: Self::Zdd) -> Option<Self::Zdd>;
    /// `Cudd_zddIsop`: (BDD result, ZDD cover returned in `zdd_I`).
    fn zdd_isop(&mut self, l: Self::Bdd, u: Self::Bdd) -> Option<(Self::Bdd, Self::Zdd)>;
    /// `Cudd_bddIsop`.
    fn bdd_isop(&mut self, l: Self::Bdd, u: Self::Bdd) -> Option<Self::Bdd>;
    /// `Cudd_MakeBddFromZddCover`.
    fn make_bdd_from_zdd_cover(&mut self, f: Self::Zdd) -> Option<Self::Bdd>;
    /// `Cudd_zddCount`.
    fn zdd_count(&mut self, p: Self::Zdd) -> i64;
    /// `Cudd_zddCountDouble`.
    fn zdd_count_double(&mut self, p: Self::Zdd) -> f64;
    /// `Cudd_zddCountMinterm`.
    fn zdd_count_minterm(&mut self, p: Self::Zdd, path: i32) -> f64;
    /// `Cudd_zddDagSize`.
    fn zdd_dag_size(&mut self, p: Self::Zdd) -> usize;
    /// `Cudd_zddPortFromBdd`.
    fn zdd_port_from_bdd(&mut self, b: Self::Bdd) -> Option<Self::Zdd>;
    /// `Cudd_zddPortToBdd`.
    fn zdd_port_to_bdd(&mut self, f: Self::Zdd) -> Option<Self::Bdd>;
    /// `Cudd_zddSupport`.
    fn zdd_support(&mut self, f: Self::Zdd) -> Option<Self::Bdd>;
    /// `Cudd_zddFirstPath` / `Cudd_zddNextPath`: all enumerated paths, in order.
    fn zdd_paths(&mut self, f: Self::Zdd) -> Option<Vec<Vec<u8>>>;
    /// `Cudd_zddCoverPathToString` (with a freshly allocated string).
    fn zdd_cover_path_to_string(&mut self, path: &[u8]) -> Option<String>;
}

impl CImpl {
    fn z2(&mut self, f: unsafe extern "C" fn(*mut DdManager, *mut DdNode, *mut DdNode) -> *mut DdNode, a: CNode, b: CNode) -> Option<CNode> {
        // SAFETY: live nodes of this manager.
        let r = unsafe { f(self.dd, a.0, b.0) };
        self.keep(r)
    }
}

impl ZddOps for CImpl {
    fn zdd_ith_var(&mut self, i: usize) -> Option<CNode> {
        // SAFETY: valid manager.
        let r = unsafe { Cudd_zddIthVar(self.dd, i as c_int) };
        self.keep(r)
    }
    fn read_zdd_one(&mut self, i: i32) -> Option<CNode> {
        // SAFETY: valid manager.
        let r = unsafe { Cudd_ReadZddOne(self.dd, i) };
        self.keep(r)
    }
    fn zdd_vars_from_bdd_vars(&mut self, multiplicity: i32) -> Option<(usize, Vec<usize>)> {
        // SAFETY: valid manager.
        let ok = unsafe { Cudd_zddVarsFromBddVars(self.dd, multiplicity) };
        if ok == 0 {
            return None;
        }
        // SAFETY: valid manager and levels.
        let nz = unsafe { Cudd_ReadZddSize(self.dd) } as usize;
        let order = (0..nz).map(|l| unsafe { Cudd_ReadInvPermZdd(self.dd, l as c_int) } as usize).collect();
        Some((nz, order))
    }
    fn zdd_ite(&mut self, f: CNode, g: CNode, h: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_zddIte(self.dd, f.0, g.0, h.0) };
        self.keep(r)
    }
    fn zdd_intersect(&mut self, p: CNode, q: CNode) -> Option<CNode> {
        self.z2(Cudd_zddIntersect, p, q)
    }
    fn zdd_diff(&mut self, p: CNode, q: CNode) -> Option<CNode> {
        self.z2(Cudd_zddDiff, p, q)
    }
    fn zdd_diff_const(&mut self, p: CNode, q: CNode) -> bool {
        // SAFETY: live nodes. The result may be DD_NON_CONSTANT ((DdNode *) 1): it is only
        // compared, never dereferenced or referenced.
        let r = unsafe { Cudd_zddDiffConst(self.dd, p.0, q.0) };
        r == unsafe { Cudd_ReadZero(self.dd) }
    }
    fn zdd_subset1(&mut self, p: CNode, var: usize) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_zddSubset1(self.dd, p.0, var as c_int) };
        self.keep(r)
    }
    fn zdd_subset0(&mut self, p: CNode, var: usize) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_zddSubset0(self.dd, p.0, var as c_int) };
        self.keep(r)
    }
    fn zdd_product(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.z2(Cudd_zddProduct, f, g)
    }
    fn zdd_unate_product(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.z2(Cudd_zddUnateProduct, f, g)
    }
    fn zdd_weak_div(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.z2(Cudd_zddWeakDiv, f, g)
    }
    fn zdd_divide(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.z2(Cudd_zddDivide, f, g)
    }
    fn zdd_weak_div_f(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.z2(Cudd_zddWeakDivF, f, g)
    }
    fn zdd_divide_f(&mut self, f: CNode, g: CNode) -> Option<CNode> {
        self.z2(Cudd_zddDivideF, f, g)
    }
    fn zdd_complement(&mut self, f: CNode) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_zddComplement(self.dd, f.0) };
        self.keep(r)
    }
    fn zdd_isop(&mut self, l: CNode, u: CNode) -> Option<(CNode, CNode)> {
        let mut zi: *mut DdNode = std::ptr::null_mut();
        // SAFETY: live nodes; zi is an out-parameter.
        let r = unsafe { Cudd_zddIsop(self.dd, l.0, u.0, &mut zi) };
        if r.is_null() || zi.is_null() {
            return None;
        }
        // Reference both before anything else can trigger garbage collection.
        let z = self.keep(zi)?;
        let b = self.keep(r)?;
        Some((b, z))
    }
    fn bdd_isop(&mut self, l: CNode, u: CNode) -> Option<CNode> {
        self.z2(Cudd_bddIsop, l, u)
    }
    fn make_bdd_from_zdd_cover(&mut self, f: CNode) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_MakeBddFromZddCover(self.dd, f.0) };
        self.keep(r)
    }
    fn zdd_count(&mut self, p: CNode) -> i64 {
        // SAFETY: live node.
        unsafe { Cudd_zddCount(self.dd, p.0) as i64 }
    }
    fn zdd_count_double(&mut self, p: CNode) -> f64 {
        // SAFETY: live node.
        unsafe { Cudd_zddCountDouble(self.dd, p.0) }
    }
    fn zdd_count_minterm(&mut self, p: CNode, path: i32) -> f64 {
        // SAFETY: live node.
        unsafe { Cudd_zddCountMinterm(self.dd, p.0, path) }
    }
    fn zdd_dag_size(&mut self, p: CNode) -> usize {
        // SAFETY: live node.
        unsafe { Cudd_zddDagSize(p.0) as usize }
    }
    fn zdd_port_from_bdd(&mut self, b: CNode) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_zddPortFromBdd(self.dd, b.0) };
        self.keep(r)
    }
    fn zdd_port_to_bdd(&mut self, f: CNode) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_zddPortToBdd(self.dd, f.0) };
        self.keep(r)
    }
    fn zdd_support(&mut self, f: CNode) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_zddSupport(self.dd, f.0) };
        self.keep(r)
    }
    fn zdd_paths(&mut self, f: CNode) -> Option<Vec<Vec<u8>>> {
        let nz = self.nzvars();
        let mut path: *mut c_int = std::ptr::null_mut();
        let mut out = Vec::new();
        // SAFETY: Cudd_zddForeachPath protocol; `path` points to `nz` ints owned by the
        // generator while the generator is not empty; the generator is freed once.
        unsafe {
            let gen = Cudd_zddFirstPath(self.dd, f.0, &mut path);
            if gen.is_null() {
                return None;
            }
            while Cudd_IsGenEmpty(gen) == 0 {
                out.push((0..nz).map(|i| *path.add(i) as u8).collect());
                Cudd_zddNextPath(gen, &mut path);
            }
            Cudd_GenFree(gen);
        }
        Some(out)
    }
    fn zdd_cover_path_to_string(&mut self, path: &[u8]) -> Option<String> {
        assert_eq!(path.len(), self.nzvars());
        let mut p: Vec<c_int> = path.iter().map(|&x| x as c_int).collect();
        // SAFETY: `p` has sizeZ entries; with str == NULL the result is malloc'ed by CUDD
        // and freed here.
        unsafe {
            let r = Cudd_zddCoverPathToString(self.dd, p.as_mut_ptr(), std::ptr::null_mut());
            if r.is_null() {
                return None;
            }
            let s = std::ffi::CStr::from_ptr(r).to_string_lossy().into_owned();
            free(r as *mut std::os::raw::c_void);
            Some(s)
        }
    }
}

// ---------------------------------------------------------------------------
// Generators and helpers
// ---------------------------------------------------------------------------

/// A random consistent cover over `2n` ZDD variables (no set has both literals).
pub fn consistent_cover(r: &mut Rng, n: usize) -> Family {
    let k = match r.below(6) {
        0 => 0,
        1 => 1,
        _ => r.range(1, 6) as usize,
    };
    let p = *r.pick(&[0.2, 0.5, 0.8]);
    Family::from_sets(
        2 * n,
        (0..k).map(|_| {
            let mut s = 0u32;
            for i in 0..n {
                if r.chance(p) {
                    s |= 1 << (2 * i + r.below(2) as usize);
                }
            }
            s
        }),
    )
}

/// `gen::family` plus edge cases: full powersets `Family::powerset_from(nz, lo)` and
/// single-variable families.
fn family_e(r: &mut Rng, nz: usize) -> Family {
    match r.below(10) {
        0 => Family::powerset_from(nz, r.below(nz as u64 + 1) as usize),
        1 if nz > 0 => Family::from_sets(nz, [1u32 << var_index(r, nz)]),
        _ => gen::family(r, nz),
    }
}

/// A random non-empty family.
fn nonempty_family(r: &mut Rng, nz: usize) -> Family {
    let f = family_e(r, nz);
    if f.is_empty() {
        Family::base(nz)
    } else {
        f
    }
}

/// A random variable index in `0..nz` biased towards both ends.
fn var_index(r: &mut Rng, nz: usize) -> usize {
    match r.below(4) {
        0 => 0,
        1 => nz - 1,
        _ => r.below(nz as u64) as usize,
    }
}

/// A random interval `L <= U` of Boolean functions of `n` variables.
fn interval(r: &mut Rng, n: usize) -> (Tt, Tt) {
    let u = gen::tt(r, n);
    let l = match r.below(5) {
        0 => u.clone(),
        1 => Tt::zero(n),
        _ => u.and(&gen::tt(r, n)),
    };
    (l, u)
}

/// Like `harness::for_cases`, but with a fresh manager per case (for operations whose
/// state carry-over between calls must not influence the result, or that change the
/// manager's variable set).
fn for_fresh_cases<I: DdImpl>(
    cfg: &Cfg,
    st: &mut Stats,
    op: &str,
    nmin: usize,
    nmax: usize,
    nz: impl Fn(usize) -> usize,
    mut body: impl FnMut(&mut I, &mut Rng, &mut Stats, &str),
) {
    for n in nmin..=nmax {
        for case in 0..cfg.cases {
            let mut d = I::new(n, nz(n));
            let mut r = Rng::derive(cfg.seed, op, n as u64, case as u64);
            let tag = format!("[{op} n={n} case={case}]");
            body(&mut d, &mut r, st, &tag);
            let inv = d.check_invariants();
            st.record(op, inv.is_ok(), || format!("{tag} invariants: {}", inv.unwrap_err()));
        }
    }
}

// ---------------------------------------------------------------------------
// Checks
// ---------------------------------------------------------------------------

/// All checks of this category, instantiated for implementation `I`.
pub fn checks<I: ZddOps>() -> Vec<Check> {
    vec![
        ("zdd::read_one", check_constants::<I>),
        ("read_zdd_one", check_read_zdd_one::<I>),
        ("zdd_ith_var", check_ith_var::<I>),
        ("zdd_vars_from_bdd_vars", check_vars_from_bdd_vars::<I>),
        ("zdd_ite", check_ite::<I>),
        ("zdd_union", check_setops::<I>),
        ("zdd_diff_const", check_diff_const::<I>),
        ("zdd_subset1", check_subset_change::<I>),
        ("zdd_product", check_product::<I>),
        ("zdd_unate_product", check_unate_product::<I>),
        ("zdd_weak_div", check_weak_div::<I>),
        ("zdd_divide", check_divide::<I>),
        ("zdd_complement", check_complement::<I>),
        ("zdd_isop", check_isop::<I>),
        ("make_bdd_from_zdd_cover", check_make_bdd_from_cover::<I>),
        ("zdd_count", check_counts::<I>),
        ("zdd_dag_size", check_zdd_dag_size::<I>),
        ("zdd_port_from_bdd", check_ports::<I>),
        ("zdd_support", check_support::<I>),
        ("zdd_foreach_path", check_paths::<I>),
        ("zdd_cover_path_to_string", check_cover_path_to_string::<I>),
    ]
}

fn check_constants<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd::read_one", 0, cfg.nmax, |n| n, |d, _r, st, tag| {
        let nz = d.nzvars();
        let one = d.zdd_base();
        let got = d.zdd_to_family(one);
        st.record("zdd::read_one", got == s::read_one(nz), || format!("{tag} got={got:?}"));
        let zero = d.zdd_empty();
        let got = d.zdd_to_family(zero);
        st.record("zdd::read_zero", got == s::read_zero(nz), || format!("{tag} got={got:?}"));
    });
}

fn check_read_zdd_one<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "read_zdd_one", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let nz = d.nzvars();
        let i = r.range(-1, nz as i64 + 1) as i32;
        let got = d.read_zdd_one(i).map(|z| d.zdd_to_family(z));
        let want = s::read_zdd_one(nz, &d.zdd_order(), i);
        st.record("read_zdd_one", got == want, || format!("{tag} i={i} got={got:?} want={want:?}"));
    });
}

fn check_ith_var<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_ith_var", 1, cfg.nmax, |n| n, |d, r, st, tag| {
        let nz = d.nzvars();
        let i = var_index(r, nz);
        let got = d.zdd_ith_var(i).map(|z| d.zdd_to_family(z));
        let want = s::zdd_ith_var(nz, i);
        st.record("zdd_ith_var", got.as_ref() == Some(&want), || format!("{tag} i={i} got={got:?} want={want:?}"));
    });
}

fn check_vars_from_bdd_vars<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    // Fresh manager per case: the operation changes the manager's ZDD variable set.
    for_fresh_cases::<I>(
        cfg,
        st,
        "zdd_vars_from_bdd_vars",
        0,
        cfg.nmax_slow,
        // `n` here only selects the BDD variable count; the initial ZDD count is varied below
        // through the case index (0 ZDD variables for most cases).
        |_| 0,
        |d, r, st, tag| {
            let order = d.order();
            // n = 0 with multiplicity > 1 is undefined behaviour in C (see
            // `check_zdd_vars_from_bdd_vars_no_bdd_vars`); it is checked in a child process.
            let m = if order.is_empty() { r.range(0, 1) } else { r.range(0, 3) } as i32;
            let got = d.zdd_vars_from_bdd_vars(m);
            let want = s::zdd_vars_from_bdd_vars(&order, d.nzvars(), m);
            st.record("zdd_vars_from_bdd_vars", got == want, || format!("{tag} m={m} got={got:?} want={want:?}"));
        },
    );
    // Some ZDD variables already exist.
    for_fresh_cases::<I>(cfg, st, "zdd_vars_from_bdd_vars", 1, cfg.nmax_slow, |n| n + 1, |d, r, st, tag| {
        let order = d.order();
        let m = r.range(1, 3) as i32;
        let got = d.zdd_vars_from_bdd_vars(m);
        let want = s::zdd_vars_from_bdd_vars(&order, d.nzvars(), m);
        st.record("zdd_vars_from_bdd_vars", got == want, || format!("{tag} nz_old={} m={m} got={got:?} want={want:?}", d.nzvars()));
    });
}

/// Strict check, not in `checks()` because C has undefined behaviour on it (REPORT, Z-6):
/// `Cudd_zddVarsFromBddVars(dd, m)` with `m > 1` in a manager without BDD variables
/// reads uninitialised memory (cuddAPI.c:474, 4751) and may crash.
pub fn check_zdd_vars_from_bdd_vars_no_bdd_vars<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_fresh_cases::<I>(cfg, st, "zdd_vars_from_bdd_vars", 0, 0, |_| 0, |d, r, st, tag| {
        let m = r.range(2, 4) as i32;
        let got = d.zdd_vars_from_bdd_vars(m);
        let want = s::zdd_vars_from_bdd_vars(&[], 0, m);
        st.record("zdd_vars_from_bdd_vars", got == want, || format!("{tag} m={m} got={got:?} want={want:?}"));
    });
}

/// Strict checks that crash the C library; run them in a child process only.
pub fn crashing_checks<I: ZddOps>() -> Vec<Check> {
    vec![
        ("zdd_diff_const_repeat", check_zdd_diff_const_repeat::<I>),
        ("zdd_vars_from_bdd_vars_no_bdd_vars", check_zdd_vars_from_bdd_vars_no_bdd_vars::<I>),
    ]
}

fn check_ite<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_ite", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let nz = d.nzvars();
        let (f, g, h) = (family_e(r, nz), family_e(r, nz), family_e(r, nz));
        let (zf, zg, zh) = (d.zdd_from_family(&f), d.zdd_from_family(&g), d.zdd_from_family(&h));
        let got = d.zdd_ite(zf, zg, zh).map(|z| d.zdd_to_family(z));
        let want = s::zdd_ite(&f, &g, &h);
        st.record("zdd_ite", got.as_ref() == Some(&want), || format!("{tag} f={f:?} g={g:?} h={h:?} got={got:?} want={want:?}"));
    });
}

fn check_setops<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_union", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let nz = d.nzvars();
        let p = family_e(r, nz);
        let q = if r.chance(0.2) { p.clone() } else { family_e(r, nz) };
        let (zp, zq) = (d.zdd_from_family(&p), d.zdd_from_family(&q));
        let got = d.zdd_union(zp, zq).map(|z| d.zdd_to_family(z));
        let want = s::zdd_union(&p, &q);
        st.record("zdd_union", got.as_ref() == Some(&want), || format!("{tag} p={p:?} q={q:?} got={got:?}"));
        let got = d.zdd_intersect(zp, zq).map(|z| d.zdd_to_family(z));
        let want = s::zdd_intersect(&p, &q);
        st.record("zdd_intersect", got.as_ref() == Some(&want), || format!("{tag} p={p:?} q={q:?} got={got:?}"));
        let got = d.zdd_diff(zp, zq).map(|z| d.zdd_to_family(z));
        let want = s::zdd_diff(&p, &q);
        st.record("zdd_diff", got.as_ref() == Some(&want), || format!("{tag} p={p:?} q={q:?} got={got:?}"));
    });
}

fn check_diff_const<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    // Fresh manager per case: one call per (P, Q) pair (see `check_zdd_diff_const_repeat`).
    for_fresh_cases::<I>(cfg, st, "zdd_diff_const", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let nz = d.nzvars();
        let p = family_e(r, nz);
        let q = match r.below(3) {
            0 => p.union(&family_e(r, nz)),
            _ => family_e(r, nz),
        };
        let (zp, zq) = (d.zdd_from_family(&p), d.zdd_from_family(&q));
        let got = d.zdd_diff_const(zp, zq);
        st.record("zdd_diff_const", s::zdd_diff_const_ok(&p, &q, got), || format!("{tag} p={p:?} q={q:?} got_empty={got}"));
    });
}

/// Strict check, not in `checks()` because the C library crashes on it (REPORT, Z-8):
/// `Cudd_zddDiffConst` called twice on the same arguments, then `Cudd_zddDiff`, in one
/// manager. Run in a child process by the ignored test in `tests/zdd.rs`.
pub fn check_zdd_diff_const_repeat<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_diff_const_repeat", 1, cfg.nmax, |n| n, |d, r, st, tag| {
        let nz = d.nzvars();
        let p = nonempty_family(r, nz);
        let q = family_e(r, nz);
        let (zp, zq) = (d.zdd_from_family(&p), d.zdd_from_family(&q));
        let a = d.zdd_diff_const(zp, zq);
        let b = d.zdd_diff_const(zp, zq);
        let diff = d.zdd_diff(zp, zq).map(|z| d.zdd_to_family(z));
        let ok = s::zdd_diff_const_ok(&p, &q, a) && s::zdd_diff_const_ok(&p, &q, b) && diff == Some(p.diff(&q));
        st.record("zdd_diff_const_repeat", ok, || format!("{tag} p={p:?} q={q:?} first={a} second={b} diff={diff:?}"));
    });
}

fn check_subset_change<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_subset1", 1, cfg.nmax, |n| n, |d, r, st, tag| {
        let nz = d.nzvars();
        let p = family_e(r, nz);
        let v = var_index(r, nz);
        let zp = d.zdd_from_family(&p);
        let got = d.zdd_subset1(zp, v).map(|z| d.zdd_to_family(z));
        let want = s::zdd_subset1(&p, v);
        st.record("zdd_subset1", got.as_ref() == Some(&want), || format!("{tag} p={p:?} v={v} got={got:?} want={want:?}"));
        let got = d.zdd_subset0(zp, v).map(|z| d.zdd_to_family(z));
        let want = s::zdd_subset0(&p, v);
        st.record("zdd_subset0", got.as_ref() == Some(&want), || format!("{tag} p={p:?} v={v} got={got:?} want={want:?}"));
        let got = d.zdd_change(zp, v).map(|z| d.zdd_to_family(z));
        let want = s::zdd_change(&p, v);
        st.record("zdd_change", got.as_ref() == Some(&want), || format!("{tag} p={p:?} v={v} got={got:?} want={want:?}"));
    });
}

fn check_product<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_product", 0, 5, |n| 2 * n, |d, r, st, tag| {
        let n = d.nvars();
        let (f, g) = (consistent_cover(r, n), consistent_cover(r, n));
        let (zf, zg) = (d.zdd_from_family(&f), d.zdd_from_family(&g));
        let got = d.zdd_product(zf, zg).map(|z| d.zdd_to_family(z));
        let want = s::zdd_product(&f, &g);
        st.record("zdd_product", got.as_ref() == Some(&want), || format!("{tag} f={f:?} g={g:?} got={got:?} want={want:?}"));
    });
}

fn check_unate_product<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_unate_product", 0, cfg.nmax_slow, |n| n, |d, r, st, tag| {
        let nz = d.nzvars();
        let (f, g) = (small_family(r, nz), small_family(r, nz));
        let (zf, zg) = (d.zdd_from_family(&f), d.zdd_from_family(&g));
        let got = d.zdd_unate_product(zf, zg).map(|z| d.zdd_to_family(z));
        let want = s::zdd_unate_product(&f, &g);
        st.record("zdd_unate_product", got.as_ref() == Some(&want), || format!("{tag} f={f:?} g={g:?} got={got:?} want={want:?}"));
    });
}

/// A random family with few sets (products of large families are slow to specify).
fn small_family(r: &mut Rng, nz: usize) -> Family {
    if r.chance(0.3) {
        family_e(r, nz)
    } else {
        let k = r.range(0, 5);
        Family::from_sets(nz, (0..k).map(|_| r.mask(nz, 0.4)))
    }
}

fn check_weak_div<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_weak_div", 0, 5, |n| 2 * n, |d, r, st, tag| {
        let n = d.nvars();
        let mut g = consistent_cover(r, n);
        if g.is_empty() {
            g = Family::base(2 * n);
        }
        // Make non-trivial quotients likely: f = q*g + rest.
        let f = if r.chance(0.6) {
            s::zdd_product(&consistent_cover(r, n), &g).union(&consistent_cover(r, n))
        } else {
            consistent_cover(r, n)
        };
        let (zf, zg) = (d.zdd_from_family(&f), d.zdd_from_family(&g));
        let want = s::zdd_weak_div(&f, &g);
        let got = d.zdd_weak_div(zf, zg).map(|z| d.zdd_to_family(z));
        st.record("zdd_weak_div", got.as_ref() == Some(&want), || format!("{tag} f={f:?} g={g:?} got={got:?} want={want:?}"));
        let got = d.zdd_weak_div_f(zf, zg).map(|z| d.zdd_to_family(z));
        let want = s::zdd_weak_div_f(&f, &g);
        st.record("zdd_weak_div_f", got.as_ref() == Some(&want), || format!("{tag} f={f:?} g={g:?} got={got:?} want={want:?}"));
    });
}

/// `Cudd_zddDivide` and `Cudd_zddDivideF` (separate managers). Known deviation: both leave
/// the ZDD dead-node counters inconsistent (`Cudd_DebugCheck` fails), see Z-26.
pub fn check_divide<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    // Separate managers so that invariant violations are attributed to the right function.
    divide_cases::<I>(cfg, st, "zdd_divide", |d, f, g| d.zdd_divide(f, g), s::zdd_divide);
    divide_cases::<I>(cfg, st, "zdd_divide_f", |d, f, g| d.zdd_divide_f(f, g), s::zdd_divide_f);
}

fn divide_cases<I: ZddOps>(
    cfg: &Cfg,
    st: &mut Stats,
    op: &str,
    imp: impl Fn(&mut I, I::Zdd, I::Zdd) -> Option<I::Zdd>,
    spec_fn: fn(&Family, &Family) -> Family,
) {
    for_cases::<I>(cfg, st, op, 0, cfg.nmax_slow, |n| n, |d, r, st, tag| {
        let nz = d.nzvars();
        let g = {
            let g = small_family(r, nz);
            if g.is_empty() {
                Family::base(nz)
            } else {
                g
            }
        };
        let f = if r.chance(0.6) {
            s::zdd_unate_product(&small_family(r, nz), &g).union(&small_family(r, nz))
        } else {
            family_e(r, nz)
        };
        let (zf, zg) = (d.zdd_from_family(&f), d.zdd_from_family(&g));
        let want = spec_fn(&f, &g);
        let got = imp(d, zf, zg).map(|z| d.zdd_to_family(z));
        st.record(op, got.as_ref() == Some(&want), || format!("{tag} f={f:?} g={g:?} got={got:?} want={want:?}"));
    });
}

fn check_complement<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_complement", 0, 5, |n| 2 * n, |d, r, st, tag| {
        let n = d.nvars();
        let f = if r.chance(0.7) { consistent_cover(r, n) } else { family_e(r, 2 * n) };
        let zf = d.zdd_from_family(&f);
        let got = d.zdd_complement(zf).map(|z| d.zdd_to_family(z));
        let ok = got.as_ref().is_some_and(|c| s::zdd_complement_ok(&f, n, c));
        st.record("zdd_complement", ok, || format!("{tag} f={f:?} got={got:?} want function {:?}", s::cover_fn(&f, n).not()));
    });
}

fn check_isop<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_isop", 0, cfg.nmax_slow.min(6), |n| 2 * n, |d, r, st, tag| {
        let n = d.nvars();
        let (l, u) = interval(r, n);
        let (bl, bu) = (d.bdd_from_tt(&l), d.bdd_from_tt(&u));
        let z = d.zdd_isop(bl, bu);
        let got = z.map(|(b, c)| (d.bdd_to_tt(b), d.zdd_to_family(c)));
        let ok = got.as_ref().is_some_and(|(b, c)| s::zdd_isop_ok(&l, &u, b, c));
        st.record("zdd_isop", ok, || format!("{tag} l={l:?} u={u:?} got={got:?}"));
        // Not documented (Z-9): every cube is a prime implicant of U.
        let prime = got.as_ref().is_some_and(|(_, c)| s::is_prime_cover(c, n, &u));
        st.record("zdd_isop (undocumented: prime cubes)", prime, || format!("{tag} l={l:?} u={u:?} got={got:?}"));
        let bi = d.bdd_isop(bl, bu).map(|b| d.bdd_to_tt(b));
        let ok = bi.as_ref().is_some_and(|b| s::bdd_isop_ok(&l, &u, b));
        st.record("bdd_isop", ok, || format!("{tag} l={l:?} u={u:?} got={bi:?}"));
        // Z-18: "similar to Cudd_zddIsop, but it does not return the ZDD": same BDD.
        let same = bi.is_some() && bi.as_ref() == got.as_ref().map(|(b, _)| b);
        st.record("bdd_isop", same, || format!("{tag} bddIsop={bi:?} differs from zddIsop's BDD {:?}", got.map(|g| g.0)));
    });
}

fn check_make_bdd_from_cover<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "make_bdd_from_zdd_cover", 0, 5, |n| 2 * n, |d, r, st, tag| {
        let n = d.nvars();
        let f = if r.chance(0.6) { consistent_cover(r, n) } else { family_e(r, 2 * n) };
        let zf = d.zdd_from_family(&f);
        let got = d.make_bdd_from_zdd_cover(zf).map(|b| d.bdd_to_tt(b));
        let want = s::make_bdd_from_zdd_cover(&f, n);
        st.record("make_bdd_from_zdd_cover", got.as_ref() == Some(&want), || format!("{tag} f={f:?} got={got:?} want={want:?}"));
    });
}

fn check_counts<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_count", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let nz = d.nzvars();
        let p = family_e(r, nz);
        let zp = d.zdd_from_family(&p);
        let got = d.zdd_count(zp);
        st.record("zdd_count", got == s::zdd_count(&p), || format!("{tag} p={p:?} got={got}"));
        let got = d.zdd_count_double(zp);
        st.record("zdd_count_double", got == s::zdd_count_double(&p), || format!("{tag} p={p:?} got={got}"));
        let path = r.range(0, nz as i64) as i32;
        let got = d.zdd_count_minterm(zp, path);
        let want = s::zdd_count_minterm(&p, path);
        st.record("zdd_count_minterm", got == want, || format!("{tag} p={p:?} path={path} got={got} want={want}"));
    });
}

/// `Cudd_zddDagSize` against its documentation (= `Cudd_DagSize`). Known deviation Z-21:
/// C does not count the terminal nodes. The extra record `zdd_dag_size (C semantics)`
/// pins down what C actually computes.
pub fn check_zdd_dag_size<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_dag_size", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let nz = d.nzvars();
        let order = d.zdd_order();
        let p = family_e(r, nz);
        let zp = d.zdd_from_family(&p);
        let got = ZddOps::zdd_dag_size(d, zp);
        let want = s::zdd_dag_size(&p, &order);
        st.record("zdd_dag_size", got == want, || format!("{tag} p={p:?} got={got} want={want} (Cudd_DagSize={})", DdImpl::zdd_dag_size(d, zp)));
        let c = s::zdd_internal_node_count(&p, &order);
        st.record("zdd_dag_size (C semantics: internal nodes)", got == c, || format!("{tag} p={p:?} got={got} internal={c}"));
    });
}

fn check_ports<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_port_from_bdd", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let b = d.bdd_from_tt(&f);
        let got = d.zdd_port_from_bdd(b).map(|z| d.zdd_to_family(z));
        let want = s::zdd_port_from_bdd(&f);
        st.record("zdd_port_from_bdd", got.as_ref() == Some(&want), || format!("{tag} f={f:?} got={got:?} want={want:?}"));
        let p = family_e(r, n);
        let zp = d.zdd_from_family(&p);
        let got = d.zdd_port_to_bdd(zp).map(|b| d.bdd_to_tt(b));
        let want = s::zdd_port_to_bdd(&p);
        st.record("zdd_port_to_bdd", got.as_ref() == Some(&want), || format!("{tag} p={p:?} got={got:?} want={want:?}"));
    });
}

fn check_support<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_support", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let n = d.nvars();
        let p = family_e(r, n);
        let zp = d.zdd_from_family(&p);
        let got = d.zdd_support(zp).map(|b| d.bdd_to_tt(b));
        let want = s::zdd_support(&p, n);
        st.record("zdd_support", got.as_ref() == Some(&want), || format!("{tag} p={p:?} got={got:?} want={want:?}"));
    });
}

fn check_paths<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_foreach_path", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let nz = d.nzvars();
        let order = d.zdd_order();
        let p = family_e(r, nz);
        let zp = d.zdd_from_family(&p);
        let got = d.zdd_paths(zp);
        let ok = got.as_ref().is_some_and(|paths| s::zdd_foreach_path_ok(&p, &order, paths));
        st.record("zdd_foreach_path", ok, || format!("{tag} p={p:?} got={got:?}"));
    });
}

fn check_cover_path_to_string<I: ZddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_cover_path_to_string", 0, 5, |n| 2 * n + usize::from(n % 3 == 2), |d, r, st, tag| {
        let nz = d.nzvars();
        let path: Vec<u8> = (0..nz).map(|_| r.below(3) as u8).collect();
        let got = d.zdd_cover_path_to_string(&path);
        let want = s::zdd_cover_path_to_string(&path);
        st.record("zdd_cover_path_to_string", got == want, || format!("{tag} path={path:?} got={got:?} want={want:?}"));
    });
}
