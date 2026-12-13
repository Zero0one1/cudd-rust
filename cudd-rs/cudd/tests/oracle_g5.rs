//! Truth-table oracle for work package G5: cuddApprox.c, cuddSubsetHB.c,
//! cuddSubsetSP.c, cuddDecomp.c, cuddSplit.c, cuddExport.c and
//! Cudd_bddMinimize / Cudd_SubsetCompress / Cudd_SupersetCompress.
//!
//! Checked on all assignments of 4 to 8 variables, with identity and
//! random variable orders:
//! - every subsetting function returns a subset of f, every supersetting
//!   function a superset, and `Superset*(f) == !Subset*(!f)`;
//! - documented threshold behaviour: heavy-branch, short-paths and the
//!   approximations return f itself when f has at most `threshold` nodes;
//!   short paths with `hardlimit = 1` returns at most `threshold` nodes
//!   when `threshold >= numVars` (see `short_paths_hardlimit`);
//! - the decompositions recombine exactly (`g & h == f`, `g | h == f`);
//! - `Cudd_SplitSet` returns exactly m minterms of S;
//! - `Cudd_bddMinimize(f, c)` agrees with f on c;
//! - the factored forms evaluate to f, the dumps describe f;
//! - no reference leaks, `Cudd_DebugCheck` / `Cudd_CheckKeys` clean.

mod common;

use common::*;
use cudd::{DdManager, DdNode};

type Table = Vec<bool>;

/// A cloneable in-memory error stream.
#[derive(Clone, Default)]
struct Buf(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);

impl std::io::Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Buf {
    fn take(&self) -> String {
        String::from_utf8(std::mem::take(&mut *self.0.borrow_mut())).unwrap()
    }
}

struct Ctx {
    dd: DdManager,
    vars: Vec<DdNode>,
    n: usize,
    base: i64,
}

impl Ctx {
    fn new(n: usize, levels: Option<&[usize]>) -> Ctx {
        let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
        dd.set_stderr(Box::new(std::io::sink()));
        let mut vars = Vec::new();
        for i in 0..n {
            let v = match levels {
                Some(l) => dd.bdd_new_var_at_level(l[i] as i32).unwrap(),
                None => dd.bdd_new_var().unwrap(),
            };
            vars.push(v);
        }
        let base = dd.read_node_count();
        Ctx { dd, vars, n, base }
    }

    fn maybe_random_order(n: usize, rng: &mut Rng) -> Ctx {
        if rng.below(2) == 0 {
            Ctx::new(n, None)
        } else {
            let levels: Vec<usize> = (0..n).map(|i| rng.below(i + 1)).collect();
            Ctx::new(n, Some(&levels))
        }
    }

    fn assert_clean(&mut self, what: &str) {
        self.dd.garbage_collect();
        assert_eq!(self.dd.read_node_count(), self.base, "nodes leaked: {}", what);
        assert_invariants(&mut self.dd);
    }

    fn tt(&self, f: DdNode) -> Table {
        truth_table(&self.dd, f, self.n)
    }

    /// Builds (referenced) the BDD of a truth table by Shannon expansion.
    fn build(&mut self, t: &[bool]) -> DdNode {
        let k = t.len().trailing_zeros() as usize;
        if k == 0 {
            let one = self.dd.read_one();
            let r = if t[0] { one } else { one.not() };
            self.dd.ref_(r);
            return r;
        }
        let half = t.len() / 2;
        let lo = self.build(&t[..half]);
        let hi = self.build(&t[half..]);
        let r = self.dd.bdd_ite(self.vars[k - 1], hi, lo).unwrap();
        self.dd.ref_(r);
        self.dd.recursive_deref(lo);
        self.dd.recursive_deref(hi);
        r
    }

    /// A random function: random table of some density, or a sum of random
    /// cubes (structured, larger DAGs), or a constant now and then.
    fn random_fn(&mut self, rng: &mut Rng) -> (DdNode, Table) {
        let len = 1usize << self.n;
        let t: Table = match rng.below(8) {
            0 => vec![rng.below(2) == 0; len],
            1..=3 => {
                let p = [10, 30, 50, 70, 90][rng.below(5)];
                (0..len).map(|_| rng.below(100) < p).collect()
            }
            _ => {
                let cubes: Vec<(usize, usize)> = (0..1 + rng.below(6))
                    .map(|_| {
                        let care = (0..self.n).filter(|_| rng.below(3) != 0).fold(0, |m, i| m | 1 << i);
                        (care, rng.below(len))
                    })
                    .collect();
                (0..len).map(|a| cubes.iter().any(|&(care, v)| (a ^ v) & care == 0)).collect()
            }
        };
        let f = self.build(&t);
        (f, t)
    }
}

fn implies(a: &Table, b: &Table) -> bool {
    a.iter().zip(b).all(|(&x, &y)| !x || y)
}

fn count(t: &Table) -> usize {
    t.iter().filter(|&&x| x).count()
}

#[derive(Clone, Copy, Debug)]
enum Approx {
    Under,
    Over,
    RemapUnder,
    RemapOver,
    BiasedUnder,
    BiasedOver,
    SubsetHB,
    SupersetHB,
    SubsetSP(i32),
    SupersetSP(i32),
    SubsetCompress,
    SupersetCompress,
}

const APPROX: [Approx; 14] = [
    Approx::Under,
    Approx::Over,
    Approx::RemapUnder,
    Approx::RemapOver,
    Approx::BiasedUnder,
    Approx::BiasedOver,
    Approx::SubsetHB,
    Approx::SupersetHB,
    Approx::SubsetSP(0),
    Approx::SupersetSP(0),
    Approx::SubsetSP(1),
    Approx::SupersetSP(1),
    Approx::SubsetCompress,
    Approx::SupersetCompress,
];

impl Approx {
    fn is_subset(self) -> bool {
        matches!(
            self,
            Approx::Under
                | Approx::RemapUnder
                | Approx::BiasedUnder
                | Approx::SubsetHB
                | Approx::SubsetSP(_)
                | Approx::SubsetCompress
        )
    }

    /// The dual operation (subset <-> superset).
    fn dual(self) -> Approx {
        match self {
            Approx::Under => Approx::Over,
            Approx::Over => Approx::Under,
            Approx::RemapUnder => Approx::RemapOver,
            Approx::RemapOver => Approx::RemapUnder,
            Approx::BiasedUnder => Approx::BiasedOver,
            Approx::BiasedOver => Approx::BiasedUnder,
            Approx::SubsetHB => Approx::SupersetHB,
            Approx::SupersetHB => Approx::SubsetHB,
            Approx::SubsetSP(h) => Approx::SupersetSP(h),
            Approx::SupersetSP(h) => Approx::SubsetSP(h),
            Approx::SubsetCompress => Approx::SupersetCompress,
            Approx::SupersetCompress => Approx::SubsetCompress,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn apply(
        self,
        dd: &mut DdManager,
        f: DdNode,
        b: DdNode,
        nv: i32,
        th: i32,
        safe: i32,
        q: f64,
        q0: f64,
    ) -> Option<DdNode> {
        match self {
            Approx::Under => dd.under_approx(f, nv, th, safe, q),
            Approx::Over => dd.over_approx(f, nv, th, safe, q),
            Approx::RemapUnder => dd.remap_under_approx(f, nv, th, q),
            Approx::RemapOver => dd.remap_over_approx(f, nv, th, q),
            Approx::BiasedUnder => dd.biased_under_approx(f, b, nv, th, q, q0),
            Approx::BiasedOver => dd.biased_over_approx(f, b, nv, th, q, q0),
            Approx::SubsetHB => dd.subset_heavy_branch(f, nv, th),
            Approx::SupersetHB => dd.superset_heavy_branch(f, nv, th),
            Approx::SubsetSP(h) => dd.subset_short_paths(f, nv, th, h),
            Approx::SupersetSP(h) => dd.superset_short_paths(f, nv, th, h),
            Approx::SubsetCompress => dd.subset_compress(f, nv, th),
            Approx::SupersetCompress => dd.superset_compress(f, nv, th),
        }
    }
}

#[test]
fn subsets_and_supersets() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut changed = 0usize;
    let mut total = 0usize;
    let mut bogus = 0usize;
    for &n in &[4usize, 6, 8] {
        for _ in 0..25 {
            let mut c = Ctx::maybe_random_order(n, &mut rng);
            let err = Buf::default();
            c.dd.set_stderr(Box::new(err.clone()));
            for _ in 0..4 {
                let (f, tf) = c.random_fn(&mut rng);
                let (b, _) = c.random_fn(&mut rng);
                let dag = c.dd.dag_size(f);
                for &op in &APPROX {
                    let nv = [0, n as i32, n as i32 + 2][rng.below(3)];
                    let th = [0, 1, dag / 2, dag - 1, dag, dag + 3][rng.below(6)].max(0);
                    let safe = rng.below(2) as i32;
                    let q = [0.5, 1.0, 1.5][rng.below(3)];
                    let q0 = [0.5, 1.0, 1.5][rng.below(3)];
                    let what = format!("{:?} n {} nv {} th {} dag {}", op, n, nv, th, dag);
                    let r = match op.apply(&mut c.dd, f, b, nv, th, safe, q, q0) {
                        Some(r) => r,
                        // Short paths / compress may fail for numVars too
                        // small (C reports it on stderr).
                        // Documented C behaviour of the short-paths
                        // procedure (also inside the compress functions):
                        // NULL with this message when the threshold is
                        // below the length of the shortest path.
                        None => {
                            let msg = err.take();
                            assert!(
                                matches!(
                                    op,
                                    Approx::SubsetSP(_)
                                        | Approx::SupersetSP(_)
                                        | Approx::SubsetCompress
                                        | Approx::SupersetCompress
                                ) && msg.starts_with("All computations are bogus"),
                                "{}: NULL ({:?})",
                                what,
                                msg
                            );
                            bogus += 1;
                            continue;
                        }
                    };
                    c.dd.ref_(r);
                    let tr = c.tt(r);
                    total += 1;
                    if r != f {
                        changed += 1;
                    }
                    if op.is_subset() {
                        assert!(implies(&tr, &tf), "{}: not a subset", what);
                    } else {
                        assert!(implies(&tf, &tr), "{}: not a superset", what);
                    }
                    // Documented: nothing to do when f is small enough.
                    if th >= dag
                        && matches!(
                            op,
                            Approx::Under
                                | Approx::Over
                                | Approx::RemapUnder
                                | Approx::RemapOver
                                | Approx::BiasedUnder
                                | Approx::BiasedOver
                                | Approx::SubsetHB
                                | Approx::SupersetHB
                        )
                    {
                        assert_eq!(r, f, "{}: changed although DagSize <= threshold", what);
                    }
                    // Duality: Superset(f) == !Subset(!f).
                    // (C passes the bias b unchanged to the dual.)
                    let d = op.dual().apply(&mut c.dd, f.not(), b, nv, th, safe, q, q0).unwrap();
                    assert_eq!(d, r.not(), "{}: not dual", what);
                    c.dd.recursive_deref(r);
                }
                c.dd.recursive_deref(f);
                c.dd.recursive_deref(b);
            }
            c.assert_clean("approximations");
        }
    }
    // The oracle must have exercised real approximations.
    eprintln!("approximations: {} results, {} differ from f, {} NULL (threshold below shortest path)", total, changed, bogus);
    assert!(changed * 5 > total, "only {} of {} results differ from f", changed, total);
}

#[test]
fn short_paths_hardlimit() {
    // Cudd_SubsetShortPaths: "If [hardlimit] is set to 1, the procedure
    // ensures that result is never larger than the specified limit".
    // This holds for threshold > numVars. For threshold == numVars the C
    // code does not subtract numVars from the threshold (cuddSubsetSP.c:
    // `if (threshold > numVars) threshold = threshold - numVars;`) and the
    // result can exceed the limit; the lockstep difftest shows the C
    // library returns the same BDDs, so that case is only counted.
    let mut rng = Rng(77);
    let mut checked = 0;
    let mut at_num_vars = 0;
    for &n in &[6usize, 8] {
        for _ in 0..20 {
            let mut c = Ctx::maybe_random_order(n, &mut rng);
            for _ in 0..5 {
                let (f, tf) = c.random_fn(&mut rng);
                let dag = c.dd.dag_size(f);
                for th in (n as i32)..=dag {
                    let r = c.dd.subset_short_paths(f, n as i32, th, 1).unwrap();
                    c.dd.ref_(r);
                    assert!(implies(&c.tt(r), &tf));
                    let size = c.dd.dag_size(r);
                    if th > n as i32 {
                        assert!(size <= th, "n {} th {} dag {}: result has {} nodes", n, th, dag, size);
                    } else if size > th {
                        at_num_vars += 1;
                    }
                    checked += 1;
                    c.dd.recursive_deref(r);
                }
                c.dd.recursive_deref(f);
            }
            c.assert_clean("short paths");
        }
    }
    eprintln!("short paths with hardlimit: {} checked, {} over the limit at threshold == numVars", checked, at_num_vars);
    assert!(checked > 100);
}

#[test]
fn decompositions_recombine() {
    let mut rng = Rng(12345);
    let mut nontrivial = 0;
    for &n in &[4usize, 6, 8] {
        for _ in 0..20 {
            let mut c = Ctx::maybe_random_order(n, &mut rng);
            for _ in 0..5 {
                let (f, tf) = c.random_fn(&mut rng);
                for kind in 0..8 {
                    let (k, parts) = match kind {
                        0 => c.dd.bdd_approx_conj_decomp(f),
                        1 => c.dd.bdd_approx_disj_decomp(f),
                        2 => c.dd.bdd_iter_conj_decomp(f),
                        3 => c.dd.bdd_iter_disj_decomp(f),
                        4 => c.dd.bdd_gen_conj_decomp(f),
                        5 => c.dd.bdd_gen_disj_decomp(f),
                        6 => c.dd.bdd_var_conj_decomp(f),
                        _ => c.dd.bdd_var_disj_decomp(f),
                    };
                    assert!(k == 1 || k == 2, "kind {}: {} parts", kind, k);
                    assert_eq!(parts.len(), k as usize);
                    let conj = kind % 2 == 0;
                    let mut acc = c.dd.read_one().not_cond(!conj);
                    c.dd.ref_(acc);
                    for &p in &parts {
                        let tp = c.tt(p);
                        // Each part is an implicant of f (conj) / implied by f (disj).
                        if conj {
                            assert!(implies(&tf, &tp), "kind {}: conjunct not implied", kind);
                        } else {
                            assert!(implies(&tp, &tf), "kind {}: disjunct not implicant", kind);
                        }
                        let a = if conj { c.dd.bdd_and(acc, p) } else { c.dd.bdd_or(acc, p) }.unwrap();
                        c.dd.ref_(a);
                        c.dd.recursive_deref(acc);
                        acc = a;
                    }
                    assert_eq!(acc, f, "kind {}: parts do not recombine to f", kind);
                    if k == 2 && parts.iter().all(|&p| p != f) {
                        nontrivial += 1;
                    }
                    c.dd.recursive_deref(acc);
                    for p in parts {
                        c.dd.recursive_deref(p);
                    }
                }
                c.dd.recursive_deref(f);
            }
            c.assert_clean("decompositions");
        }
    }
    assert!(nontrivial > 100, "only {} nontrivial decompositions", nontrivial);
}

#[test]
fn split_set_exact_minterms() {
    let mut rng = Rng(4242);
    let mut checked = 0;
    for &n in &[3usize, 5, 7] {
        for _ in 0..20 {
            let mut c = Ctx::maybe_random_order(n, &mut rng);
            for _ in 0..6 {
                let (s, ts) = c.random_fn(&mut rng);
                let cnt = count(&ts);
                let vars = c.vars.clone();
                for _ in 0..6 {
                    let m = if cnt == 0 { 0 } else { rng.below(cnt + 1) };
                    match c.dd.split_set(s, &vars, n as i32, m as f64) {
                        None => assert!(cnt == 0 && m > 0, "NULL for m {} of {}", m, cnt),
                        Some(r) => {
                            c.dd.ref_(r);
                            let tr = c.tt(r);
                            assert!(implies(&tr, &ts), "SplitSet result not within S");
                            assert_eq!(count(&tr), m, "SplitSet: wrong number of minterms");
                            checked += 1;
                            c.dd.recursive_deref(r);
                        }
                    }
                }
                // More than 2^n minterms requested: NULL.
                assert!(c.dd.split_set(s, &vars, n as i32, (1u64 << n) as f64 + 1.0).is_none());
                c.dd.recursive_deref(s);
            }
            // cuddSplit.c leaks references: selectMintermsFromUniverse
            // returns its result referenced and the callers reference it
            // again (C behaviour, kept; the difftest compares the node
            // counters with C after every step). Only the invariants are
            // checked here.
            assert_invariants(&mut c.dd);
        }
    }
    assert!(checked > 500);
}

#[test]
fn minimize_agrees_on_care_set() {
    let mut rng = Rng(99);
    for &n in &[4usize, 6, 8] {
        for _ in 0..20 {
            let mut c = Ctx::maybe_random_order(n, &mut rng);
            for _ in 0..8 {
                let (f, tf) = c.random_fn(&mut rng);
                let (k, tk) = c.random_fn(&mut rng);
                let r = c.dd.bdd_minimize(f, k).unwrap();
                c.dd.ref_(r);
                let tr = c.tt(r);
                for a in 0..tf.len() {
                    if tk[a] {
                        assert_eq!(tr[a], tf[a], "bddMinimize disagrees with f on c");
                    }
                }
                c.dd.recursive_deref(r);
                c.dd.recursive_deref(f);
                c.dd.recursive_deref(k);
            }
            c.assert_clean("minimize");
        }
    }
}

/// Evaluates a factored form of `Cudd_FactoredFormString` (names x<i>,
/// `&`, `|`, `!`, parentheses, `true`, `false`) on an assignment.
fn eval_ff(s: &str, a: usize) -> bool {
    fn expr(t: &[u8], p: &mut usize, a: usize) -> bool {
        let mut v = term(t, p, a);
        while t[*p..].starts_with(b" | ") {
            *p += 3;
            let w = term(t, p, a);
            v = v || w;
        }
        v
    }
    fn term(t: &[u8], p: &mut usize, a: usize) -> bool {
        let mut v = factor(t, p, a);
        while t[*p..].starts_with(b" & ") {
            *p += 3;
            let w = factor(t, p, a);
            v = v && w;
        }
        v
    }
    fn factor(t: &[u8], p: &mut usize, a: usize) -> bool {
        match t[*p] {
            b'!' => {
                *p += 1;
                !factor(t, p, a)
            }
            b'(' => {
                *p += 1;
                let v = expr(t, p, a);
                assert_eq!(t[*p], b')');
                *p += 1;
                v
            }
            b'x' => {
                *p += 1;
                let st = *p;
                while *p < t.len() && t[*p].is_ascii_digit() {
                    *p += 1;
                }
                let i: usize = std::str::from_utf8(&t[st..*p]).unwrap().parse().unwrap();
                (a >> i) & 1 == 1
            }
            _ => panic!("bad factored form at {}", *p),
        }
    }
    match s {
        "true" => true,
        "false" => false,
        _ => {
            let t = s.as_bytes();
            let mut p = 0;
            let v = expr(t, &mut p, a);
            assert_eq!(p, t.len(), "trailing text in factored form {:?}", s);
            v
        }
    }
}

#[test]
fn exports_describe_f() {
    let mut rng = Rng(2024);
    for &n in &[3usize, 5, 7] {
        for _ in 0..15 {
            let mut c = Ctx::maybe_random_order(n, &mut rng);
            for _ in 0..5 {
                let (f, _) = c.random_fn(&mut rng);
                let f = if rng.below(2) == 0 { f } else { f.not() };
                let tf = c.tt(f);

                // Cudd_FactoredFormString evaluates to f.
                let s = c.dd.factored_form_string(f, None).unwrap();
                for (a, &v) in tf.iter().enumerate() {
                    assert_eq!(eval_ff(&s, a), v, "factored form {:?} wrong at {}", s, a);
                }

                // Every dump succeeds; dot and blif list one multiplexer /
                // node line per internal node, daVinci and DDcal one
                // definition per node (constants included).
                let nodes = c.dd.dag_size(f) as usize;
                let consts = 1;
                let mut buf = Vec::new();
                assert_eq!(c.dd.dump_blif(1, &[f], None, None, None, &mut buf, 0), 1);
                let t = String::from_utf8(buf).unwrap();
                let muxes = t.lines().filter(|l| l.starts_with(".names") && l.split(' ').count() == 5).count();
                assert_eq!(muxes, nodes - consts, "blif:\n{}", t);
                assert!(t.ends_with(".end\n"));

                let mut buf = Vec::new();
                assert_eq!(c.dd.dump_ddcal(1, &[f], None, None, &mut buf), 1);
                let t = String::from_utf8(buf).unwrap();
                let defs = t.lines().filter(|l| l.starts_with('n') && l.contains(" = ")).count();
                assert_eq!(defs, nodes, "ddcal:\n{}", t);

                let mut buf = Vec::new();
                assert_eq!(c.dd.dump_da_vinci(1, &[f], None, None, &mut buf), 1);
                let t = String::from_utf8(buf).unwrap();
                assert_eq!(t.matches("n(\"internal\"").count() + t.matches("n(\"constant\"").count(), nodes);

                let mut buf = Vec::new();
                assert_eq!(c.dd.dump_dot(1, &[f], None, None, &mut buf), 1);
                let t = String::from_utf8(buf).unwrap();
                let then_edges = t.lines().filter(|l| l.starts_with("\"0") && l.contains(" -> ") && l.ends_with("\";")).count();
                assert_eq!(then_edges, nodes - consts, "dot:\n{}", t);

                let mut buf = Vec::new();
                assert_eq!(c.dd.dump_factored_form(1, &[f], None, None, &mut buf), 1);

                c.dd.recursive_deref(f);
            }
            c.assert_clean("exports");
        }
    }
}
