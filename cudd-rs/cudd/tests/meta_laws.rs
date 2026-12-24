//! Metamorphic (algebraic-law) tests: an oracle-free, C-independent check of
//! the port at sizes beyond truth tables (20 to 60 variables).
//!
//! The oracle is mathematics plus canonicity: two expressions of the same
//! function must give the same handle. Differential tests against C cannot
//! catch a bug that C shares; these laws can.
//!
//! Operands are random BDDs (formulas, cubes, sums of cubes, compose chains),
//! ADDs (weighted sums of BDDs) and ZDDs (families of random sets and ported
//! BDDs). Every law is checked under several configurations: no reordering,
//! automatic reordering with one of several methods, forced garbage
//! collections at random points, and explicit `Cudd_ReduceHeap` or
//! `Cudd_ShuffleHeap` calls in the middle of a law (between computing the
//! two sides).
//!
//! Environment: `META_SEED` (first seed, default 1), `META_SEEDS` (number of
//! seeds, default 20) and `META_SCALE` (operand size and laws per seed,
//! default 1), `META_SECONDS` (stop starting new seeds after this many seconds;
//! 0, the default, means no limit). A failure report names the seed, the configuration and the law;
//! `META_SEED=<s> META_SEEDS=1` reproduces it.

mod common;

use std::collections::BTreeMap;

use ::cudd::obj::{Add, Bdd, Cudd, Zdd};
use ::cudd::{
    CuddReorderingType, DdAop, CUDD_REORDER_ANNEALING, CUDD_REORDER_GENETIC, CUDD_REORDER_GROUP_SIFT,
    CUDD_REORDER_GROUP_SIFT_CONV, CUDD_REORDER_LAZY_SIFT, CUDD_REORDER_LINEAR, CUDD_REORDER_LINEAR_CONVERGE,
    CUDD_REORDER_RANDOM, CUDD_REORDER_RANDOM_PIVOT, CUDD_REORDER_SIFT, CUDD_REORDER_SIFT_CONVERGE,
    CUDD_REORDER_SYMM_SIFT, CUDD_REORDER_SYMM_SIFT_CONV, CUDD_REORDER_WINDOW2, CUDD_REORDER_WINDOW2_CONV,
    CUDD_REORDER_WINDOW3, CUDD_REORDER_WINDOW3_CONV, CUDD_REORDER_WINDOW4, CUDD_REORDER_WINDOW4_CONV,
};

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// splitmix64: a small deterministic generator, independent of `Cudd_Random`.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x6A09_E667_F3BC_C909)
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn range(&mut self, lo: usize, hi: usize) -> usize {
        lo + self.below(hi - lo + 1)
    }
    fn chance(&mut self, per_mille: u32) -> bool {
        (self.next() % 1000) < per_mille as u64
    }
    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i + 1);
            v.swap(i, j);
        }
    }
    /// `k` distinct values of `0..n`.
    fn distinct(&mut self, n: usize, k: usize) -> Vec<usize> {
        let mut v: Vec<usize> = (0..n).collect();
        self.shuffle(&mut v);
        v.truncate(k.min(n));
        v
    }
}

/// A random Boolean formula: kept so that truth can be sampled and the
/// function rebuilt in a fresh manager.
#[derive(Clone, Debug)]
enum F {
    Const(bool),
    Var(usize),
    Not(Box<F>),
    And(Box<F>, Box<F>),
    Or(Box<F>, Box<F>),
    Xor(Box<F>, Box<F>),
    Ite(Box<F>, Box<F>, Box<F>),
}

impl F {
    fn eval(&self, a: &[bool]) -> bool {
        match self {
            F::Const(b) => *b,
            F::Var(i) => a[*i],
            F::Not(f) => !f.eval(a),
            F::And(f, g) => f.eval(a) && g.eval(a),
            F::Or(f, g) => f.eval(a) || g.eval(a),
            F::Xor(f, g) => f.eval(a) ^ g.eval(a),
            F::Ite(f, g, h) => {
                if f.eval(a) {
                    g.eval(a)
                } else {
                    h.eval(a)
                }
            }
        }
    }
    fn build(&self, mgr: &Cudd, vars: &[Bdd]) -> Bdd {
        match self {
            F::Const(true) => mgr.bdd_one(),
            F::Const(false) => mgr.bdd_zero(),
            F::Var(i) => vars[*i].clone(),
            F::Not(f) => !&f.build(mgr, vars),
            F::And(f, g) => &f.build(mgr, vars) & &g.build(mgr, vars),
            F::Or(f, g) => &f.build(mgr, vars) | &g.build(mgr, vars),
            F::Xor(f, g) => &f.build(mgr, vars) ^ &g.build(mgr, vars),
            F::Ite(f, g, h) => f.build(mgr, vars).ite(&g.build(mgr, vars), &h.build(mgr, vars)).unwrap(),
        }
    }
}

/// Random formula with about `leaves` variable occurrences drawn from `pool`.
fn gen_formula(rng: &mut Rng, pool: &[usize], leaves: usize) -> F {
    if leaves <= 1 {
        if rng.chance(15) {
            return F::Const(rng.chance(500));
        }
        let v = F::Var(pool[rng.below(pool.len())]);
        return if rng.chance(300) { F::Not(Box::new(v)) } else { v };
    }
    let l = rng.range(1, leaves - 1);
    let a = Box::new(gen_formula(rng, pool, l));
    let b = Box::new(gen_formula(rng, pool, leaves - l));
    let r = match rng.below(10) {
        0..=2 => F::And(a, b),
        3..=5 => F::Or(a, b),
        6..=7 => F::Xor(a, b),
        _ => {
            let c = Box::new(gen_formula(rng, pool, (leaves / 2).max(1)));
            F::Ite(c, a, b)
        }
    };
    if rng.chance(150) {
        F::Not(Box::new(r))
    } else {
        r
    }
}

const AUTO_METHODS: &[CuddReorderingType] = &[
    CUDD_REORDER_SIFT,
    CUDD_REORDER_SYMM_SIFT,
    CUDD_REORDER_GROUP_SIFT,
    CUDD_REORDER_WINDOW3_CONV,
    CUDD_REORDER_SIFT_CONVERGE,
    CUDD_REORDER_RANDOM_PIVOT,
    CUDD_REORDER_LAZY_SIFT,
    CUDD_REORDER_LINEAR,
];

const ALL_METHODS: &[CuddReorderingType] = &[
    CUDD_REORDER_RANDOM,
    CUDD_REORDER_RANDOM_PIVOT,
    CUDD_REORDER_SIFT,
    CUDD_REORDER_SIFT_CONVERGE,
    CUDD_REORDER_SYMM_SIFT,
    CUDD_REORDER_SYMM_SIFT_CONV,
    CUDD_REORDER_WINDOW2,
    CUDD_REORDER_WINDOW3,
    CUDD_REORDER_WINDOW4,
    CUDD_REORDER_WINDOW2_CONV,
    CUDD_REORDER_WINDOW3_CONV,
    CUDD_REORDER_WINDOW4_CONV,
    CUDD_REORDER_GROUP_SIFT,
    CUDD_REORDER_GROUP_SIFT_CONV,
    CUDD_REORDER_ANNEALING,
    CUDD_REORDER_GENETIC,
    CUDD_REORDER_LINEAR,
    CUDD_REORDER_LINEAR_CONVERGE,
    CUDD_REORDER_LAZY_SIFT,
];

/// Methods that may apply linear transformations: after them a node labelled
/// `i` no longer stands for variable `i` alone (variable-based operations and
/// node counts of a rebuild are not comparable).
fn is_linear(m: CuddReorderingType) -> bool {
    m == CUDD_REORDER_LINEAR || m == CUDD_REORDER_LINEAR_CONVERGE
}

#[derive(Clone)]
struct Config {
    name: String,
    auto: Option<CuddReorderingType>,
    /// Per-mille chance of a forced garbage collection at each perturbation point.
    gc: u32,
    /// Per-mille chance of an explicit reorder/shuffle at each perturbation point.
    mid: u32,
}

#[derive(Default)]
struct Stats {
    checks: BTreeMap<&'static str, u64>,
    failures: Vec<String>,
    known: BTreeMap<&'static str, u64>,
    gcs: u64,
    mid_reorders: u64,
    auto_reorders: u64,
}

struct Ctx {
    mgr: Cudd,
    n: usize,
    vars: Vec<Bdd>,
    rng: Rng,
    cfg: Config,
    seed: u64,
    scale: usize,
    /// True once a linear transformation may have been applied.
    linear: bool,
    /// True once a linear method has run (explicitly or automatically).
    linear_used: bool,
    st: Stats,
}

impl Ctx {
    fn new(seed: u64, n: usize, cfg: Config, scale: usize) -> Ctx {
        let mgr = Cudd::with_vars(n, 0);
        let vars: Vec<Bdd> = (0..n).map(|i| mgr.bdd_var(i).unwrap()).collect();
        if let Some(m) = cfg.auto {
            mgr.autodyn_enable(m);
            mgr.set_next_reordering(200);
        }
        let linear = cfg.auto.is_some_and(is_linear);
        Ctx {
            mgr,
            n,
            vars,
            rng: Rng::new(seed.wrapping_mul(1_000_003) ^ cfg.name.len() as u64 ^ (cfg.gc as u64) << 20),
            cfg,
            seed,
            scale,
            linear,
            linear_used: linear,
            st: Stats::default(),
        }
    }

    /// A point where garbage collection or reordering may happen.
    fn perturb(&mut self) {
        if self.rng.chance(self.cfg.gc) {
            self.st.gcs += 1;
            self.mgr.manager().garbage_collect();
        }
        if self.rng.chance(self.cfg.mid) {
            self.st.mid_reorders += 1;
            if self.rng.chance(500) {
                let mut perm: Vec<usize> = (0..self.n).collect();
                self.rng.shuffle(&mut perm);
                self.mgr.shuffle_heap(&perm).unwrap();
            } else {
                // Linear methods are only used where `self.linear` allows.
                let m = loop {
                    let m = ALL_METHODS[self.rng.below(ALL_METHODS.len())];
                    if !is_linear(m) || self.linear {
                        break m;
                    }
                };
                if m == CUDD_REORDER_GENETIC || m == CUDD_REORDER_ANNEALING {
                    if self.mgr.read_keys() > 3000 {
                        return;
                    }
                }
                self.linear_used |= is_linear(m);
                self.mgr.reduce_heap(m, 1).unwrap();
            }
        }
        if self.cfg.auto.is_some() && self.rng.chance(50) {
            let keys = self.mgr.read_keys();
            self.mgr.set_next_reordering(keys + 64);
        }
    }

    fn record(&mut self, law: &'static str, ok: bool, detail: impl FnOnce() -> String) {
        *self.st.checks.entry(law).or_insert(0) += 1;
        if std::env::var_os("META_PARANOID").is_some() {
            let mut dd = self.mgr.manager();
            let old = dd.set_stdout(Box::new(std::io::sink()));
            let olde = dd.set_stderr(Box::new(std::io::sink()));
            let bad = dd.debug_check() != 0 || dd.check_keys() != 0;
            dd.set_stdout(old);
            dd.set_stderr(olde);
            assert!(!bad, "META_PARANOID: invariants broken before law {law} (seed {} cfg {})", self.seed, self.cfg.name);
        }
        if !ok {
            let msg = format!("seed {} cfg {} law {}: {}", self.seed, self.cfg.name, law, detail());
            eprintln!("META FAILURE: {msg}");
            self.st.failures.push(msg);
        }
    }

    /// A law that C itself breaks (a catalogued C defect): counted, not failed.
    fn known(&mut self, law: &'static str, cd: &'static str, ok: bool) {
        *self.st.checks.entry(law).or_insert(0) += 1;
        if !ok {
            *self.st.known.entry(cd).or_insert(0) += 1;
        }
    }

    fn eq<T: PartialEq>(&mut self, law: &'static str, a: &T, b: &T) {
        self.record(law, a == b, || "handles differ".to_string());
    }

    fn pool(&mut self) -> Vec<usize> {
        // A window of the variables (locality gives structure) plus a few others.
        let w = self.rng.range(6, 16.min(self.n));
        let start = self.rng.below(self.n - w + 1);
        let mut p: Vec<usize> = (start..start + w).collect();
        for _ in 0..self.rng.below(4) {
            p.push(self.rng.below(self.n));
        }
        p
    }

    fn leaves(&mut self) -> usize {
        self.rng.range(4, 8 + 5 * self.scale.min(4))
    }

    fn formula(&mut self) -> (F, Bdd) {
        let pool = self.pool();
        let l = self.leaves();
        let f = gen_formula(&mut self.rng, &pool, l);
        let b = f.build(&self.mgr, &self.vars);
        (f, b)
    }

    fn cube(&mut self, k: usize) -> Bdd {
        let vs = self.rng.distinct(self.n, k);
        let mut c = self.mgr.bdd_one();
        for v in vs {
            let lit = if self.rng.chance(500) { self.vars[v].clone() } else { !&self.vars[v] };
            c = &c & &lit;
        }
        c
    }

    /// Positive cube of `k` random variables, and the variables.
    fn pos_cube(&mut self, k: usize) -> (Bdd, Vec<usize>) {
        let vs = self.rng.distinct(self.n, k);
        let mut c = self.mgr.bdd_one();
        for &v in &vs {
            c = &c & &self.vars[v];
        }
        (c, vs)
    }

    /// A random BDD operand.
    fn bdd(&mut self) -> Bdd {
        let r = match self.rng.below(10) {
            0..=4 => self.formula().1,
            5 => {
                let k = self.rng.range(1, 12);
                self.cube(k)
            }
            6..=7 => {
                let mut s = self.mgr.bdd_zero();
                for _ in 0..self.rng.range(2, 8 + 4 * self.scale.min(4)) {
                    let k = self.rng.range(2, 10);
                    s = &s | &self.cube(k);
                }
                s
            }
            _ => {
                // A compose chain.
                let mut f = self.formula().1;
                for _ in 0..self.rng.range(1, 3) {
                    let pool = self.pool();
                    let g = gen_formula(&mut self.rng, &pool, 4).build(&self.mgr, &self.vars);
                    let v = self.rng.below(self.n);
                    f = match f.compose(&g, v) {
                        // After a linear transformation the object layer refuses.
                        Err(e) => {
                            assert!(self.linear, "compose: {e:?}");
                            break;
                        }
                        Ok(f) => f,
                    };
                    if f.node_count() > 3000 * self.scale {
                        break;
                    }
                }
                f
            }
        };
        if r.node_count() > 6000 * self.scale {
            return self.formula().1;
        }
        r
    }

    fn var(&mut self) -> usize {
        self.rng.below(self.n)
    }
}

// ---------------------------------------------------------------- BDD laws

fn laws_boolean(c: &mut Ctx) {
    let f = c.bdd();
    let g = c.bdd();
    let h = c.bdd();
    c.perturb();
    let a = &f & &g;
    c.perturb();
    let b = &g & &f;
    c.eq("bool.and.comm", &a, &b);
    let a = &f | &g;
    c.perturb();
    let b = &g | &f;
    c.eq("bool.or.comm", &a, &b);
    let a = &f ^ &g;
    c.perturb();
    let b = &g ^ &f;
    c.eq("bool.xor.comm", &a, &b);

    let a = &(&f & &g) & &h;
    c.perturb();
    let b = &f & &(&g & &h);
    c.eq("bool.and.assoc", &a, &b);
    let a = &(&f | &g) | &h;
    c.perturb();
    let b = &f | &(&g | &h);
    c.eq("bool.or.assoc", &a, &b);
    let a = &(&f ^ &g) ^ &h;
    c.perturb();
    let b = &f ^ &(&g ^ &h);
    c.eq("bool.xor.assoc", &a, &b);

    let a = &f & &(&g | &h);
    c.perturb();
    let b = &(&f & &g) | &(&f & &h);
    c.eq("bool.and_or.distrib", &a, &b);
    let a = &f | &(&g & &h);
    c.perturb();
    let b = &(&f | &g) & &(&f | &h);
    c.eq("bool.or_and.distrib", &a, &b);
    let a = &f & &(&g ^ &h);
    c.perturb();
    let b = &(&f & &g) ^ &(&f & &h);
    c.eq("bool.and_xor.distrib", &a, &b);

    let a = !&(&f & &g);
    c.perturb();
    let b = &!&f | &!&g;
    c.eq("bool.demorgan.and", &a, &b);
    let a = !&(&f | &g);
    c.perturb();
    let b = &!&f & &!&g;
    c.eq("bool.demorgan.or", &a, &b);
    let a = f.nand(&g).unwrap();
    c.eq("bool.nand", &a, &!&(&f & &g));
    let a = f.nor(&g).unwrap();
    c.eq("bool.nor", &a, &!&(&f | &g));
    let a = f.and_not(&g).unwrap();
    c.eq("bool.and_not", &a, &(&f & &!&g));

    let a = &f & &(&f | &g);
    c.eq("bool.absorb.and", &a, &f);
    let a = &f | &(&f & &g);
    c.eq("bool.absorb.or", &a, &f);

    let a = f.ite(&g, &h).unwrap();
    c.perturb();
    let b = &(&f & &g) | &(&!&f & &h);
    c.eq("bool.ite", &a, &b);
    let a = f.xnor(&g).unwrap();
    c.perturb();
    let b = !&(&f ^ &g);
    c.eq("bool.xnor", &a, &b);

    let l = f.leq(&g);
    let z = (&f & &!&g).is_zero();
    c.record("bool.leq", l == z, || format!("leq {l} but f&!g zero {z}"));
    let fg = &f & &g;
    c.record("bool.leq.and", fg.leq(&f) && f.leq(&(&f | &h)), || "f&g <= f <= f|h fails".into());

    // IteConstant: Some(r) means ite == r; None means ite is not constant.
    // Use a constant-prone triple too: g ⊇ f-part.
    for (x, y, z2) in [(f.clone(), g.clone(), h.clone()), (fg.clone(), f.clone(), c.mgr.bdd_zero()), (f.clone(), c.mgr.bdd_one(), g.clone())] {
        let ite = x.ite(&y, &z2).unwrap();
        let ic = x.ite_constant(&y, &z2);
        let ok = match &ic {
            Some(r) => *r == ite,
            None => !(ite.is_one() || ite.is_zero()),
        };
        c.record("bool.ite_constant", ok, || format!("ite_constant {:?} vs ite const {}", ic.is_some(), ite.is_one() || ite.is_zero()));
    }
    let lu = f.leq_unless(&g, &h);
    let lu2 = (&(&f & &!&g) & &!&h).is_zero();
    c.record("bool.leq_unless", lu == lu2, || "leq_unless".into());

    // Intersect: a witness of f∧g, zero iff f∧g is zero.
    let i = f.intersect(&g).unwrap();
    c.record("bool.intersect", i.leq(&fg) && (i.is_zero() == fg.is_zero()), || "intersect".into());
}

fn laws_quant(c: &mut Ctx) {
    if c.linear {
        return;
    }
    let f = c.bdd();
    let g = c.bdd();
    let x = c.var();
    let xv = c.vars[x].clone();
    let e = f.exist_abstract(&xv).unwrap();
    c.perturb();
    let b = &f.cofactor(&xv).unwrap() | &f.cofactor(&!&xv).unwrap();
    c.eq("quant.exist.shannon", &e, &b);
    let alt = &f.compose(&c.mgr.bdd_one(), x).unwrap() | &f.compose(&c.mgr.bdd_zero(), x).unwrap();
    c.eq("quant.exist.compose", &e, &alt);

    let k = c.rng.range(1, 8);
    let (cube, vs) = c.pos_cube(k);
    let e = f.exist_abstract(&cube).unwrap();
    c.perturb();
    let mut s = f.clone();
    for &v in &vs {
        s = s.exist_abstract(&c.vars[v]).unwrap();
    }
    c.eq("quant.exist.seq", &e, &s);
    let u = f.univ_abstract(&cube).unwrap();
    c.perturb();
    let b = !&(!&f).exist_abstract(&cube).unwrap();
    c.eq("quant.forall.dual", &u, &b);
    let mut s = f.clone();
    for &v in vs.iter().rev() {
        s = s.univ_abstract(&c.vars[v]).unwrap();
    }
    c.eq("quant.forall.seq", &u, &s);

    let a = f.and_abstract(&g, &cube).unwrap();
    c.perturb();
    let b = (&f & &g).exist_abstract(&cube).unwrap();
    c.eq("quant.and_abstract", &a, &b);
    let a = f.xor_exist_abstract(&g, &cube).unwrap();
    c.perturb();
    let b = (&f ^ &g).exist_abstract(&cube).unwrap();
    c.eq("quant.xor_exist_abstract", &a, &b);

    let y = c.var();
    let yv = c.vars[y].clone();
    let a = f.exist_abstract(&xv).unwrap().exist_abstract(&yv).unwrap();
    c.perturb();
    let b = f.exist_abstract(&yv).unwrap().exist_abstract(&xv).unwrap();
    c.eq("quant.exist.comm", &a, &b);
    let a = f.univ_abstract(&xv).unwrap().univ_abstract(&yv).unwrap();
    let b = f.univ_abstract(&yv).unwrap().univ_abstract(&xv).unwrap();
    c.eq("quant.forall.comm", &a, &b);
    // ∃x∀y f ⇒ ∀y∃x f.
    let a = f.univ_abstract(&yv).unwrap().exist_abstract(&xv).unwrap();
    let b = f.exist_abstract(&xv).unwrap().univ_abstract(&yv).unwrap();
    c.record("quant.exist_forall.leq", a.leq(&b), || "exists forall <= forall exists".into());

    let d = f.boolean_diff(x).unwrap();
    c.perturb();
    let b = &f.cofactor(&xv).unwrap() ^ &f.cofactor(&!&xv).unwrap();
    c.eq("quant.boolean_diff", &d, &b);
}

fn laws_subst(c: &mut Ctx) {
    if c.linear {
        return;
    }
    let f = c.bdd();
    let g = c.bdd();
    let x = c.var();
    let xv = c.vars[x].clone();
    let a = f.compose(&g, x).unwrap();
    c.perturb();
    let b = g.ite(&f.cofactor(&xv).unwrap(), &f.cofactor(&!&xv).unwrap()).unwrap();
    c.eq("subst.compose.shannon", &a, &b);
    let mut allowed: Vec<usize> = f.support_indices();
    allowed.retain(|&v| v != x);
    allowed.extend(g.support_indices());
    let sa = a.support_indices();
    c.record("count.support.compose", sa.iter().all(|v| allowed.contains(v)), || "support of compose not in union".into());
    let fg = &f & &g;
    let sf = f.support_indices();
    let sg = g.support_indices();
    c.record("count.support.and", fg.support_indices().iter().all(|v| sf.contains(v) || sg.contains(v)), || "support of and".into());
    let su = f.support().unwrap();
    let sb = c.mgr.indices_to_cube(&sf).unwrap();
    c.eq("count.support.cube", &su, &sb);
    c.record("count.support.size", f.support_size().unwrap() == sf.len(), || "support_size".into());

    // Independent substitution: vector compose = sequential compose.
    let k = c.rng.range(1, 6);
    let s = c.rng.distinct(c.n, k);
    let others: Vec<usize> = (0..c.n).filter(|v| !s.contains(v)).collect();
    let mut vector: Vec<Bdd> = c.vars.clone();
    for &v in &s {
        let l = c.rng.range(2, 6);
        let fo = gen_formula(&mut c.rng, &others, l);
        vector[v] = fo.build(&c.mgr, &c.vars);
    }
    let a = f.vector_compose(&vector).unwrap();
    c.perturb();
    let mut b = f.clone();
    for &v in &s {
        b = b.compose(&vector[v], v).unwrap();
    }
    c.eq("subst.vector_compose.seq", &a, &b);

    // Permute and inverse.
    let mut perm: Vec<usize> = (0..c.n).collect();
    c.rng.shuffle(&mut perm);
    let mut inv = vec![0; c.n];
    for (i, &p) in perm.iter().enumerate() {
        inv[p] = i;
    }
    let p = f.permute(&perm).unwrap();
    c.perturb();
    let back = p.permute(&inv).unwrap();
    c.eq("subst.permute.inverse", &back, &f);
    let pv: Vec<Bdd> = perm.iter().map(|&j| c.vars[j].clone()).collect();
    let pc = f.vector_compose(&pv).unwrap();
    c.eq("subst.permute.vector_compose", &p, &pc);
    let cnt = f.count_minterm(c.n).unwrap();
    let pcnt = p.count_minterm(c.n).unwrap();
    c.record("subst.permute.count", cnt == pcnt, || format!("{cnt} vs {pcnt}"));

    // SwapVariables twice.
    let k = c.rng.range(1, (c.n / 2).min(10));
    let vs = c.rng.distinct(c.n, 2 * k);
    let xs: Vec<Bdd> = vs[..k].iter().map(|&v| c.vars[v].clone()).collect();
    let ys: Vec<Bdd> = vs[k..].iter().map(|&v| c.vars[v].clone()).collect();
    let sw = f.swap_variables(&xs, &ys).unwrap();
    c.perturb();
    let back = sw.swap_variables(&xs, &ys).unwrap();
    c.eq("subst.swap.twice", &back, &f);
    let back2 = sw.swap_variables(&ys, &xs).unwrap();
    c.eq("subst.swap.reverse", &back2, &f);
    let mut sp: Vec<usize> = (0..c.n).collect();
    for i in 0..k {
        sp.swap(vs[i], vs[k + i]);
    }
    let sp2 = f.permute(&sp).unwrap();
    c.eq("subst.swap.permute", &sw, &sp2);
}

fn laws_cof(c: &mut Ctx) {
    if c.linear {
        return;
    }
    let f = c.bdd();
    let mut care = c.bdd();
    if care.is_zero() {
        care = c.mgr.bdd_one();
    }
    let fc = &f & &care;
    let a = f.constrain(&care).unwrap();
    c.perturb();
    c.eq("cof.constrain", &(&a & &care), &fc);
    let a = f.restrict(&care).unwrap();
    c.perturb();
    c.eq("cof.restrict", &(&a & &care), &fc);
    let a = f.li_compaction(&care).unwrap();
    c.perturb();
    c.eq("cof.li_compaction", &(&a & &care), &fc);
    let a = f.minimize(&care).unwrap();
    c.eq("cof.minimize", &(&a & &care), &fc);
    // Non-polluting and agrees with f on the care set (its terminal cases are
    // Restrict's: NPAnd(f, f) = 1). The documented support property does not
    // hold in C (CD-032): counted, not failed.
    let a = f.np_and(&care).unwrap();
    c.eq("cof.np_and", &(&a & &care), &fc);
    let sf = f.support_indices();
    c.known("cof.np_and.support", "CD-032", a.support_indices().iter().all(|v| sf.contains(v)));
    // Constrain distributes over and: (f∧g)↓c = f↓c ∧ g↓c.
    // The constrain image depends on the variable order: only compare when no
    // reordering happened in between.
    let g = c.bdd();
    let r0 = c.mgr.read_reorderings();
    let a = (&f & &g).constrain(&care).unwrap();
    let b = &f.constrain(&care).unwrap() & &g.constrain(&care).unwrap();
    if c.mgr.read_reorderings() == r0 {
        c.eq("cof.constrain.and", &a, &b);
    }
    // Squeeze between bounds.
    let l = &f & &g;
    let u = &f | &g;
    let s = l.squeeze(&u).unwrap();
    c.record("cof.squeeze", l.leq(&s) && s.leq(&u), || "squeeze outside [l,u]".into());

    let k = c.rng.range(1, 8);
    let vs = c.rng.distinct(c.n, k);
    let mut cube = c.mgr.bdd_one();
    let mut lits = Vec::new();
    for &v in &vs {
        let lit = if c.rng.chance(500) { c.vars[v].clone() } else { !&c.vars[v] };
        cube = &cube & &lit;
        lits.push(lit);
    }
    let a = f.cofactor(&cube).unwrap();
    c.perturb();
    let mut b = f.clone();
    for lit in &lits {
        b = b.cofactor(lit).unwrap();
    }
    c.eq("cof.cube.seq", &a, &b);
    // Cofactor by a cube equals constrain by it.
    let cc = f.constrain(&cube).unwrap();
    c.eq("cof.cube.constrain", &a, &cc);
}

fn apa_eq_sum(c: &mut Ctx, law: &'static str, a: &[&Bdd], b: &[&Bdd]) {
    let n = c.n as i32;
    let digits = c.mgr.apa_number_of_digits(n + 1);
    let sum = |c: &mut Ctx, xs: &[&Bdd]| {
        let mut acc = c.mgr.new_apa_number(digits);
        for x in xs {
            let (v, d) = x.apa_count_minterm(c.n).unwrap();
            assert_eq!(d, digits);
            let mut t = c.mgr.new_apa_number(digits);
            c.mgr.apa_add(digits, &acc, &v, &mut t);
            acc = t;
        }
        acc
    };
    let sa = sum(c, a);
    let sb = sum(c, b);
    let msg = format!("{} vs {}", c.mgr.apa_string_decimal(digits, &sa), c.mgr.apa_string_decimal(digits, &sb));
    c.record(law, sa == sb, || msg);
}

fn laws_count(c: &mut Ctx) {
    let f = c.bdd();
    let g = c.bdd();
    let n = c.n as i32;
    let nf = !&f;
    let fo = &f | &g;
    let fa = &f & &g;
    c.perturb();
    if c.n <= 50 {
        let a = f.count_minterm(c.n).unwrap() + nf.count_minterm(c.n).unwrap();
        c.record("count.minterm.complement", a == (2f64).powi(n), || format!("{a} != 2^{n}"));
        let l = fo.count_minterm(c.n).unwrap() + fa.count_minterm(c.n).unwrap();
        let r = f.count_minterm(c.n).unwrap() + g.count_minterm(c.n).unwrap();
        c.record("count.minterm.incl_excl", l == r, || format!("{l} != {r}"));
    }
    // Exact counts for any n.
    let digits = c.mgr.apa_number_of_digits(n + 1);
    let mut p2 = c.mgr.new_apa_number(digits);
    c.mgr.apa_power_of_two(digits, &mut p2, n);
    let (cf, _) = f.apa_count_minterm(c.n).unwrap();
    let (cn, _) = nf.apa_count_minterm(c.n).unwrap();
    let mut s = c.mgr.new_apa_number(digits);
    c.mgr.apa_add(digits, &cf, &cn, &mut s);
    c.record("count.apa.complement", s == p2, || "apa f + !f != 2^n".into());
    apa_eq_sum(c, "count.apa.incl_excl", &[&fo, &fa], &[&f, &g]);
    // Double count agrees with the exact one (rounded) and with Epd and long double.
    let d = f.count_minterm(c.n).unwrap();
    let dec = c.mgr.apa_string_decimal(digits, &cf);
    let apa_f: f64 = dec.parse().unwrap();
    c.record("count.double_vs_apa", d == apa_f || ((d - apa_f).abs() / apa_f.max(1.0)) < 1e-12, || format!("{d} vs {dec}"));
    let (st, epd) = c.mgr.manager().epd_count_minterm(f.node(), n);
    let ev = epd.value * (2f64).powi(epd.exponent);
    c.record("count.epd.status", st == 0, || format!("status {st}"));
    c.record("count.epd_vs_apa", ev == apa_f || ((ev - apa_f).abs() / apa_f.max(1.0)) < 1e-12, || format!("{ev} vs {dec}"));

    let p = f.count_path().unwrap();
    let p1 = c.mgr.manager().count_paths_to_non_zero(f.node());
    let p0 = c.mgr.manager().count_paths_to_non_zero(nf.node());
    c.record("count.path.split", p == p1 + p0 || ((p - p1 - p0).abs() / p.max(1.0)) < 1e-12, || format!("{p} != {p1} + {p0}"));
    let pn = nf.count_path().unwrap();
    c.record("count.path.complement", p == pn, || format!("{p} != {pn}"));
    // Density and node counts of complement.
    c.record("count.nodes.complement", f.node_count() == nf.node_count(), || "dag size of !f".into());
    let nc = c.mgr.node_count(&[f.clone(), g.clone()]).unwrap();
    c.record("count.shared_size", nc <= f.node_count() + g.node_count() && nc >= f.node_count().max(g.node_count()), || "shared size".into());
}

fn laws_approx(c: &mut Ctx) {
    if c.linear {
        return;
    }
    let f = c.bdd();
    let n = c.n;
    let sz = f.node_count();
    let th = c.rng.range(1, sz.max(2));
    c.perturb();
    let q = 0.5 + c.rng.below(100) as f64 / 100.0;
    let under = f.under_approx(n, th, c.rng.chance(500), q).unwrap();
    c.record("approx.under_approx", under.leq(&f), || "under_approx not <= f".into());
    let over = f.over_approx(n, th, c.rng.chance(500), q).unwrap();
    c.record("approx.over_approx", f.leq(&over), || "f not <= over_approx".into());
    let ru = f.remap_under_approx(n, th, q).unwrap();
    c.record("approx.remap_under", ru.leq(&f), || "remap_under".into());
    let ro = f.remap_over_approx(n, th, q).unwrap();
    c.record("approx.remap_over", f.leq(&ro), || "remap_over".into());
    let hb = f.subset_heavy_branch(n, th).unwrap();
    c.record("approx.subset_hb", hb.leq(&f), || "subset_heavy_branch".into());
    let shb = f.superset_heavy_branch(n, th).unwrap();
    c.record("approx.superset_hb", f.leq(&shb), || "superset_heavy_branch".into());
    let hard = c.rng.chance(500);
    // CD-091: thresholds below the shortest path fail with CUDD_INTERNAL_ERROR (as in C).
    let sp = match f.subset_short_paths(n, th, hard) {
        Ok(sp) => sp,
        Err(_) => {
            c.known("approx.short_paths.internal_error", "CD-091", false);
            f.clone()
        }
    };
    c.record("approx.subset_sp", sp.leq(&f), || "subset_short_paths".into());
    if hard {
        // CD-090: C does not keep this promise either; counted, not failed.
        c.known("approx.subset_sp.hardlimit", "CD-090", sp.node_count() <= th.max(1));
    }
    if let Ok(ssp) = f.superset_short_paths(n, th, hard) {
        c.record("approx.superset_sp", f.leq(&ssp), || "superset_short_paths".into());
    }
    if let Ok(sc) = f.subset_compress(n, th) {
        c.record("approx.subset_compress", sc.leq(&f), || "subset_compress".into());
    }
    if let Ok(spc) = f.superset_compress(n, th) {
        c.record("approx.superset_compress", f.leq(&spc), || "superset_compress".into());
    }
    c.perturb();
    // Decompositions: f = g ∧ h (conjunctive), f = g ∨ h (disjunctive).
    type Dec = fn(&Bdd) -> ::cudd::obj::Result<(Bdd, Bdd)>;
    let conj: [(&'static str, Dec); 4] = [
        ("approx.decomp.approx_conj", Bdd::approx_conj_decomp),
        ("approx.decomp.iter_conj", Bdd::iter_conj_decomp),
        ("approx.decomp.gen_conj", Bdd::gen_conj_decomp),
        ("approx.decomp.var_conj", Bdd::var_conj_decomp),
    ];
    let k = c.rng.below(4);
    let (name, d) = conj[k];
    let auto = c.cfg.auto;
    if auto.is_some() && k == 2 {
        c.mgr.autodyn_disable(); // CD-044, see below
    }
    let (a, b) = d(&f).unwrap();
    if let Some(m) = auto {
        c.mgr.autodyn_enable(m);
    }
    c.eq(name, &(&a & &b), &f);
    let disj: [(&'static str, Dec); 4] = [
        ("approx.decomp.approx_disj", Bdd::approx_disj_decomp),
        ("approx.decomp.iter_disj", Bdd::iter_disj_decomp),
        ("approx.decomp.gen_disj", Bdd::gen_disj_decomp),
        ("approx.decomp.var_disj", Bdd::var_disj_decomp),
    ];
    let k = c.rng.below(4);
    let (name, d) = disj[k];
    // CD-044: cuddConjunctsAux (GenConj/GenDisj) dereferences two nodes twice
    // when the last ITE returns NULL, which automatic reordering causes (C
    // shares it; the next GC then reports a reference-count error). These two
    // run with automatic reordering off.
    let auto = c.cfg.auto;
    if auto.is_some() && k == 2 {
        c.mgr.autodyn_disable();
    }
    let (a, b) = d(&f).unwrap();
    if let Some(m) = auto {
        c.mgr.autodyn_enable(m);
    }
    c.eq(name, &(&a | &b), &f);
    // ISOP cover between the bounds.
    let g = c.bdd();
    let l = &f & &g;
    let u = &f | &g;
    let i = l.isop(&u).unwrap();
    c.record("approx.isop.bounds", l.leq(&i) && i.leq(&u), || "isop outside [l,u]".into());
    // Prime expansion.
    if !f.is_zero() {
        let cube2 = f.pick_one_minterm(&c.vars).unwrap();
        let pr = cube2.make_prime(&f).unwrap();
        c.record("approx.make_prime", cube2.leq(&pr) && pr.leq(&f) && pr.is_cube(), || "make_prime".into());
    }
}

// ---------------------------------------------------------------- reordering invariance

/// Structural diagnosis of a BDD: order violations, redundant and duplicate nodes.
fn dag_diag(mgr: &Cudd, f: &Bdd) -> String {
    let dd = mgr.manager();
    let mut seen = std::collections::HashSet::new();
    let mut keys = std::collections::HashMap::new();
    let mut stack = vec![f.node().regular()];
    let mut out = Vec::new();
    while let Some(n) = stack.pop() {
        if !seen.insert(n) {
            continue;
        }
        if dd.is_constant(n) != 0 {
            if n != dd.read_one() {
                out.push(format!("constant {n:?} (one is {:?})", dd.read_one()));
            }
            continue;
        }
        let (t, e) = (dd.t(n), dd.e(n));
        let lv = dd.read_perm(dd.node_read_index(n) as i32);
        for ch in [t, e] {
            let r = ch.regular();
            if dd.is_constant(r) == 0 {
                let lc = dd.read_perm(dd.node_read_index(r) as i32);
                if lc <= lv {
                    out.push(format!("order: node idx {} lvl {lv} child idx {} lvl {lc}", dd.node_read_index(n), dd.node_read_index(r)));
                }
            }
            stack.push(r);
        }
        if t == e {
            out.push(format!("redundant node idx {}", dd.node_read_index(n)));
        }
        if t.is_complement() {
            out.push(format!("complemented then-edge at idx {}", dd.node_read_index(n)));
        }
        if let Some(o) = keys.insert((dd.node_read_index(n), t, e), n) {
            out.push(format!("duplicate nodes {o:?} {n:?} idx {}", dd.node_read_index(n)));
        }
    }
    let perm: Vec<i32> = (0..dd.read_size()).map(|i| dd.read_perm(i)).collect();
    let inv: Vec<i32> = (0..dd.read_size()).map(|l| dd.read_inv_perm(l)).collect();
    for (l, &i) in inv.iter().enumerate() {
        if perm[i as usize] != l as i32 {
            out.push(format!("perm/invperm inconsistent at level {l}: invperm {i}, perm {}", perm[i as usize]));
        }
    }
    let mut idx_at: Vec<String> = Vec::new();
    for &n in &seen {
        if dd.is_constant(n) == 0 {
            idx_at.push(format!("{}@{}", dd.node_read_index(n), dd.read_perm(dd.node_read_index(n) as i32)));
        }
    }
    idx_at.sort();
    out.push(format!("nodes idx@lvl {idx_at:?}"));
    format!("{} nodes seen, {} problems: {:?}; perm {:?}", seen.len(), out.len(), &out[..out.len().min(6)], perm)
}

fn rebuild_size(n: usize, inv_perm: &[usize], f: &F, orig: &Bdd) -> (usize, String) {
    let m = Cudd::with_vars(n, 0);
    let vars: Vec<Bdd> = (0..n).map(|i| m.bdd_var(i).unwrap()).collect();
    m.shuffle_heap(inv_perm).unwrap();
    let b = f.build(&m, &vars);
    if b.node_count() == orig.node_count() {
        return (b.node_count(), String::new());
    }
    let inv2: Vec<usize> = (0..n).map(|l| m.read_inv_perm(l).unwrap()).collect();
    let tr = orig.transfer(&m).unwrap();
    let info = format!(
        "fresh order ok {}, transfer == rebuild {}, transfer size {}; fresh: {}",
        inv2 == inv_perm,
        tr == b,
        tr.node_count(),
        dag_diag(&m, &b)
    );
    (b.node_count(), info)
}

fn laws_reorder(c: &mut Ctx) {
    let k = c.rng.range(2, 5);
    let fs: Vec<(F, Bdd)> = (0..k).map(|_| c.formula()).collect();
    let m = loop {
        let m = ALL_METHODS[c.rng.below(ALL_METHODS.len())];
        if (m != CUDD_REORDER_GENETIC && m != CUDD_REORDER_ANNEALING) || c.mgr.read_keys() < 3000 {
            break m;
        }
    };
    c.mgr.reduce_heap(m, 1).unwrap();
    if is_linear(m) {
        c.linear = true;
        c.linear_used = true;
    }
    let lin = c.linear;
    let inv: Vec<usize> = (0..c.n).map(|l| c.mgr.read_inv_perm(l).unwrap()).collect();
    let mut sorted = inv.clone();
    sorted.sort();
    c.record("reorder.perm.valid", sorted == (0..c.n).collect::<Vec<_>>(), || "inv_perm not a permutation".into());
    for (fa, fb) in &fs {
        let mut ok = true;
        for _ in 0..16 {
            let pt: Vec<bool> = (0..c.n).map(|_| c.rng.chance(500)).collect();
            // The object layer refuses after a linear transformation; the
            // C-style layer answers as C does.
            let refused = fb.eval(&pt).map(|v| v.is_one());
            if let Ok(v) = refused {
                c.record("reorder.truth.obj", v == fa.eval(&pt), || format!("method {m:?}"));
            } else {
                assert!(lin, "eval failed: {refused:?}");
            }
            let inputs: Vec<i32> = pt.iter().map(|&b| b as i32).collect();
            let one = fb.manager().bdd_one().node();
            if (c.mgr.manager().eval(fb.node(), &inputs) == one) != fa.eval(&pt) {
                ok = false;
            }
        }
        if lin {
            // Linear sifting changes what Cudd_Eval sees, in C too
            // (difftest/tests/meta_linear_c.rs): counted, not failed.
            c.known("reorder.truth.linear", "linear-eval (new)", ok);
            // Inside the manager the transformed world is consistent: rebuilding
            // from the projection functions gives the same handle.
            let again = fa.build(&c.mgr, &c.vars);
            c.eq("reorder.rebuild_handle.linear", &again, fb);
        } else {
            c.record("reorder.truth", ok, || format!("method {m:?}"));
        }
        if !lin {
            // Rebuilding the previous formula in this manager can trigger an
            // automatic reordering: read the order again for each function.
            let inv: Vec<usize> = (0..c.n).map(|l| c.mgr.read_inv_perm(l).unwrap()).collect();
            let (r, info) = rebuild_size(c.n, &inv, fa, fb);
            let s = fb.node_count();
            let diag = if r != s { format!("{info}; {}", dag_diag(&c.mgr, fb)) } else { String::new() };
            c.record("reorder.size_vs_rebuild", r == s, || format!("method {m:?}: {s} vs rebuild {r}; {diag}"));
            // Canonicity after reorder: rebuilding in place gives the same handle.
            let again = fa.build(&c.mgr, &c.vars);
            c.eq("reorder.rebuild_handle", &again, fb);
        }
    }
}

// ---------------------------------------------------------------- ADD laws

fn add_operand(c: &mut Ctx) -> Add {
    let mut a = c.mgr.add_zero();
    for _ in 0..c.rng.range(1, 3) {
        let pool = c.pool();
        let l = c.rng.range(2, 8);
        let b = gen_formula(&mut c.rng, &pool, l).build(&c.mgr, &c.vars).to_add().unwrap();
        let k = c.mgr.constant(c.rng.range(1, 5) as f64).unwrap();
        a = a.plus(&b.times(&k).unwrap()).unwrap();
    }
    a
}

/// ADD handle equality; on failure, the detail gives a differing point.
fn add_eq(c: &mut Ctx, law: &'static str, a: &Add, b: &Add) {
    if a == b {
        c.record(law, true, String::new);
        return;
    }
    let mut detail = format!("sizes {} vs {}, leaves {} vs {}", a.node_count(), b.node_count(), a.count_leaves(), b.count_leaves());
    for _ in 0..2000 {
        let pt: Vec<bool> = (0..c.n).map(|_| c.rng.chance(500)).collect();
        let (va, vb) = (a.eval(&pt).unwrap().value(), b.eval(&pt).unwrap().value());
        if va != vb {
            detail = format!("{detail}; at {pt:?}: {va:?} vs {vb:?}");
            break;
        }
    }
    c.record(law, false, || detail);
}

fn laws_add(c: &mut Ctx) {
    if c.linear {
        return;
    }
    let f = c.formula().1;
    let g = c.formula().1;
    let af = f.to_add().unwrap();
    c.perturb();
    let back = af.bdd_pattern().unwrap();
    c.eq("add.bdd_roundtrip", &back, &f);
    let th = af.bdd_threshold(0.5).unwrap();
    c.eq("add.bdd_threshold", &th, &f);
    let ag = g.to_add().unwrap();
    c.eq("add.and_is_times", &(&f & &g).to_add().unwrap(), &af.times(&ag).unwrap());
    c.eq("add.or_is_or", &(&f | &g).to_add().unwrap(), &af.or(&ag).unwrap());
    c.eq("add.xor_is_xor", &(&f ^ &g).to_add().unwrap(), &af.xor(&ag).unwrap());
    c.eq("add.not_is_cmpl", &(!&f).to_add().unwrap(), &af.cmpl().unwrap());

    let x = add_operand(c);
    let y = add_operand(c);
    let z = add_operand(c);
    c.perturb();
    c.eq("add.plus.comm", &x.plus(&y).unwrap(), &y.plus(&x).unwrap());
    c.eq("add.times.comm", &x.times(&y).unwrap(), &y.times(&x).unwrap());
    let a = x.plus(&y).unwrap().plus(&z).unwrap();
    c.perturb();
    let b = x.plus(&y.plus(&z).unwrap()).unwrap();
    c.eq("add.plus.assoc", &a, &b);
    let a = x.times(&y.plus(&z).unwrap()).unwrap();
    let b = x.times(&y).unwrap().plus(&x.times(&z).unwrap()).unwrap();
    c.eq("add.times_plus.distrib", &a, &b);
    let a = x.minus(&y).unwrap().plus(&y).unwrap();
    add_eq(c, "add.minus_plus", &a, &x);
    add_eq(c, "add.negate", &x.negate().unwrap().negate().unwrap(), &x);

    // addIte with a 0/1 selector.
    let a = af.ite(&x, &y).unwrap();
    c.perturb();
    let one_minus = c.mgr.add_one().minus(&af).unwrap();
    let b = af.times(&x).unwrap().plus(&one_minus.times(&y).unwrap()).unwrap();
    c.eq("add.ite", &a, &b);
    let a2 = f.ite(&g, &(!&g)).unwrap().to_add().unwrap();
    c.eq("add.ite.bdd", &a2, &af.ite(&ag, &ag.cmpl().unwrap()).unwrap());

    // addApply Max/Min.
    let mx = Add::from_raw(&c.mgr, { let r = c.mgr.manager().add_apply(DdAop::Maximum, x.node(), y.node()); r }).unwrap();
    let mn = Add::from_raw(&c.mgr, { let r = c.mgr.manager().add_apply(DdAop::Minimum, y.node(), x.node()); r }).unwrap();
    c.eq("add.apply.max_method", &mx, &x.maximum(&y).unwrap());
    c.eq("add.apply.max_comm", &mx, &y.maximum(&x).unwrap());
    c.eq("add.apply.min_comm", &mn, &x.minimum(&y).unwrap());
    c.perturb();
    c.eq("add.max_plus_min", &mx.plus(&mn).unwrap(), &x.plus(&y).unwrap());
    c.record("add.leq.min_max", mn.leq(&x) && x.leq(&mx), || "min <= x <= max".into());
    let fm = mx.find_max().unwrap();
    let fx = x.find_max().unwrap().maximum(&y.find_max().unwrap()).unwrap();
    c.eq("add.find_max", &fm, &fx);

    // ExistAbstract on ADDs is a sum over the cofactors.
    let v = c.var();
    let xa = c.mgr.add_var(v).unwrap();
    let xn = c.mgr.add_compute_cube(&[xa.clone()], Some(&[false])).unwrap();
    let a = x.exist_abstract(&xa).unwrap();
    c.perturb();
    let b = x.cofactor(&xa).unwrap().plus(&x.cofactor(&xn).unwrap()).unwrap();
    c.eq("add.exist_abstract.sum", &a, &b);
    let a = x.univ_abstract(&xa).unwrap();
    let b = x.cofactor(&xa).unwrap().times(&x.cofactor(&xn).unwrap()).unwrap();
    c.eq("add.univ_abstract.product", &a, &b);
    // Two variables: the cube abstracts sequentially.
    let w = c.var();
    if w != v {
        let wa = c.mgr.add_var(w).unwrap();
        let cube = xa.times(&wa).unwrap();
        let a = x.exist_abstract(&cube).unwrap();
        let b = x.exist_abstract(&xa).unwrap().exist_abstract(&wa).unwrap();
        c.eq("add.exist_abstract.seq", &a, &b);
    }
    // ADD compose agrees with BDD compose on 0/1 ADDs.
    let gv = c.var();
    let a = af.compose(&ag, gv).unwrap();
    let b = f.compose(&g, gv).unwrap().to_add().unwrap();
    c.eq("add.compose.bdd", &a, &b);
}

// ---------------------------------------------------------------- ZDD laws

struct ZCtx {
    mgr: Cudd,
    n: usize,
    vars: Vec<Bdd>,
}

fn zdd_set(z: &ZCtx, rng: &mut Rng) -> Zdd {
    let mut s = z.mgr.zdd_one(z.n).unwrap();
    let k = rng.range(0, 8);
    for v in rng.distinct(z.n, k) {
        s = s.change(v).unwrap();
    }
    s
}

fn zdd_family(c: &mut Ctx, z: &ZCtx) -> Zdd {
    match c.rng.below(4) {
        0 => {
            // Minterms of a random function on a window of variables.
            let w = c.rng.range(2, 14.min(z.n));
            let st = c.rng.below(z.n - w + 1);
            let pool: Vec<usize> = (st..st + w).collect();
            let l = c.leaves();
            let f = gen_formula(&mut c.rng, &pool, l).build(&z.mgr, &z.vars);
            f.port_to_zdd().unwrap()
        }
        1 => {
            let u = z.mgr.zdd_one(c.rng.range(z.n.saturating_sub(10), z.n)).unwrap();
            let mut s = u;
            for _ in 0..c.rng.below(4) {
                s = s.diff(&zdd_set(z, &mut c.rng)).unwrap();
            }
            s
        }
        _ => {
            let mut s = z.mgr.zdd_zero();
            for _ in 0..c.rng.range(1, 30) {
                s = s.union(&zdd_set(z, &mut c.rng)).unwrap();
            }
            s
        }
    }
}

fn laws_zdd(c: &mut Ctx, z: &ZCtx) {
    let p = zdd_family(c, z);
    let q = zdd_family(c, z);
    let r = zdd_family(c, z);
    let zp = |c: &mut Ctx| {
        if c.rng.chance(c.cfg.gc) {
            c.st.gcs += 1;
            z.mgr.manager().garbage_collect();
        }
    };
    zp(c);
    c.eq("zdd.union.comm", &p.union(&q).unwrap(), &q.union(&p).unwrap());
    c.eq("zdd.intersect.comm", &p.intersect(&q).unwrap(), &q.intersect(&p).unwrap());
    let a = p.union(&q).unwrap().union(&r).unwrap();
    zp(c);
    c.eq("zdd.union.assoc", &a, &p.union(&q.union(&r).unwrap()).unwrap());
    let a = p.intersect(&q).unwrap().intersect(&r).unwrap();
    c.eq("zdd.intersect.assoc", &a, &p.intersect(&q.intersect(&r).unwrap()).unwrap());
    let a = p.intersect(&q.union(&r).unwrap()).unwrap();
    zp(c);
    let b = p.intersect(&q).unwrap().union(&p.intersect(&r).unwrap()).unwrap();
    c.eq("zdd.intersect_union.distrib", &a, &b);
    let a = p.diff(&q).unwrap().union(&p.intersect(&q).unwrap()).unwrap();
    c.eq("zdd.diff.partition", &a, &p);
    let a = p.diff(&q).unwrap().intersect(&q).unwrap();
    c.eq("zdd.diff.disjoint", &a, &z.mgr.zdd_zero());
    let a = p.diff(&q.union(&r).unwrap()).unwrap();
    let b = p.diff(&q).unwrap().diff(&r).unwrap();
    c.eq("zdd.diff.union", &a, &b);
    c.eq("zdd.union.absorb", &p.union(&p.intersect(&q).unwrap()).unwrap(), &p);
    let pi = p.intersect(&q).unwrap();
    c.record("zdd.leq", pi.leq(&p) && p.leq(&p.union(&r).unwrap()), || "zdd leq".into());
    // ITE on families: ite(P,Q,R) over all vars = (P∩Q) ∪ (U∖P ∩ R) with U = zdd_one(0).
    let u = z.mgr.zdd_one(0).unwrap();
    let a = p.ite(&q, &r).unwrap();
    let b = p.intersect(&q).unwrap().union(&u.diff(&p).unwrap().intersect(&r).unwrap()).unwrap();
    c.eq("zdd.ite", &a, &b);

    let cnt = |x: &Zdd| x.count_double().unwrap();
    let l = cnt(&p.union(&q).unwrap()) + cnt(&p.intersect(&q).unwrap());
    let rr = cnt(&p) + cnt(&q);
    if l < 9.0e15 {
        // Exact in double only below 2^53.
        c.record("zdd.count.incl_excl", l == rr, || format!("{l} != {rr}"));
    }

    let v = c.rng.below(z.n);
    c.eq("zdd.change.twice", &p.change(v).unwrap().change(v).unwrap(), &p);
    let s0 = p.subset0(v).unwrap();
    let s1 = p.subset1(v).unwrap();
    zp(c);
    let s1c = s1.change(v).unwrap();
    c.eq("zdd.subset.partition", &s0.union(&s1c).unwrap(), &p);
    c.eq("zdd.subset.disjoint", &s0.intersect(&s1c).unwrap(), &z.mgr.zdd_zero());
    let c0 = cnt(&s0) + cnt(&s1);
    let cp = cnt(&p);
    c.record("zdd.subset.count", c0 == cp, || format!("{c0} != {cp}"));
    let vset = z.mgr.zdd_one(z.n).unwrap().change(v).unwrap();
    c.eq("zdd.subset1.product", &s1c, &p.intersect(&s1.unate_product(&vset).unwrap()).unwrap());

    // Ports.
    let pb = p.port_to_bdd().unwrap();
    let back = pb.port_to_zdd().unwrap();
    c.eq("zdd.port.roundtrip_zdd", &back, &p);
    let w = c.rng.range(2, 14.min(z.n));
    let st = c.rng.below(z.n - w + 1);
    let pool: Vec<usize> = (st..st + w).collect();
    let lv = c.leaves();
    let f = gen_formula(&mut c.rng, &pool, lv).build(&z.mgr, &z.vars);
    let back = f.port_to_zdd().unwrap().port_to_bdd().unwrap();
    c.eq("zdd.port.roundtrip_bdd", &back, &f);
    let qb = q.port_to_bdd().unwrap();
    c.eq("zdd.port.union_is_or", &p.union(&q).unwrap().port_to_bdd().unwrap(), &(&pb | &qb));
    c.eq("zdd.port.intersect_is_and", &p.intersect(&q).unwrap().port_to_bdd().unwrap(), &(&pb & &qb));
    c.eq("zdd.port.diff_is_and_not", &p.diff(&q).unwrap().port_to_bdd().unwrap(), &(&pb & &!&qb));
    if z.n <= 50 {
        let a = pb.count_minterm(z.n).unwrap();
        c.record("zdd.port.count", a == cnt(&p), || format!("{a} != {}", cnt(&p)));
    }
}

fn laws_isop(c: &mut Ctx) {
    if c.linear {
        return;
    }
    let f = c.bdd();
    let g = c.bdd();
    let (b, zc) = f.zdd_isop(&f).unwrap();
    c.perturb();
    c.eq("zdd.isop.exact", &b, &f);
    let r = c.mgr.manager().make_bdd_from_zdd_cover(zc.node());
    let mb = Bdd::from_raw(&c.mgr, r).unwrap();
    c.eq("zdd.isop.cover", &mb, &f);
    let l = &f & &g;
    let u = &f | &g;
    let (b, zc) = l.zdd_isop(&u).unwrap();
    c.record("zdd.isop.bounds", l.leq(&b) && b.leq(&u), || "isop outside [l,u]".into());
    let r = c.mgr.manager().make_bdd_from_zdd_cover(zc.node());
    let mb = Bdd::from_raw(&c.mgr, r).unwrap();
    c.eq("zdd.isop.cover_bounds", &mb, &b);
    let r0 = c.mgr.read_reorderings();
    let (b, _) = l.zdd_isop(&u).unwrap();
    let i = l.isop(&u).unwrap();
    if c.mgr.read_reorderings() == r0 {
        // The cover depends on the order.
        c.eq("zdd.isop.bdd_isop", &i, &b);
    }
}

// ---------------------------------------------------------------- driver

fn configs(seed: u64) -> Vec<Config> {
    let mut v = vec![
        Config { name: "plain".into(), auto: None, gc: 0, mid: 0 },
        Config { name: "gc".into(), auto: None, gc: 300, mid: 0 },
        Config { name: "mid-reorder".into(), auto: None, gc: 100, mid: 120 },
    ];
    // Two automatic-reordering methods per seed, rotating through the list.
    for k in 0..2 {
        let m = AUTO_METHODS[(seed as usize * 2 + k) % AUTO_METHODS.len()];
        v.push(Config { name: format!("auto-{m:?}"), auto: Some(m), gc: 100, mid: 40 });
    }
    v
}

struct Totals {
    checks: BTreeMap<String, u64>,
    known: BTreeMap<&'static str, u64>,
    failures: Vec<String>,
    gcs: u64,
    mid: u64,
    auto: u64,
}

fn run_seed(seed: u64, scale: usize, t: &mut Totals) {
    let mut rng = Rng::new(seed);
    let n = rng.range(20, 60);
    for cfg in configs(seed) {
        let cfg_name = cfg.name.clone();
        let mut c = Ctx::new(seed, n, cfg, scale);
        // A second manager for ISOP (2n ZDD variables) shares the BDD context.
        c.mgr.zdd_vars_from_bdd_vars(2).unwrap();
        let zm = Cudd::with_vars(n, n);
        let z = ZCtx { vars: (0..n).map(|i| zm.bdd_var(i).unwrap()).collect(), mgr: zm, n };
        // CD-004: Cudd_CountMinterm leaves tiny constants (made with epsilon 0) in the
        // constant table, which later lookups of 0.0 match within epsilon, so
        // ADD canonicity breaks after any CountMinterm in the same manager (C
        // does the same). ADD laws therefore get their own manager.
        let mut ca = Ctx::new(seed ^ 0xADD, n, c.cfg.clone(), scale);
        let rounds = scale;
        for _ in 0..rounds {
            let trace = std::env::var_os("META_TRACE").is_some();
            let fams: [(&str, fn(&mut Ctx, &ZCtx)); 9] = [
                ("boolean", |c, _| laws_boolean(c)),
                ("quant", |c, _| laws_quant(c)),
                ("subst", |c, _| laws_subst(c)),
                ("cof", |c, _| laws_cof(c)),
                ("count", |c, _| laws_count(c)),
                ("isop", |c, _| laws_isop(c)),
                ("approx", |c, _| laws_approx(c)),
                ("zdd", laws_zdd),
                ("reorder", |c, _| {
                    if c.rng.chance(500) {
                        laws_reorder(c)
                    }
                }),
            ];
            let t0 = std::time::Instant::now();
            laws_add(&mut ca);
            if trace {
                eprintln!("seed {seed} n {n} cfg {cfg_name} add: {:.3} s, keys {}", t0.elapsed().as_secs_f64(), ca.mgr.read_keys());
            }
            let only = std::env::var("META_ONLY").ok();
            for (name, law) in fams {
                if only.as_deref().is_some_and(|o| !o.split(',').any(|x| x == name)) {
                    continue;
                }
                let t0 = std::time::Instant::now();
                law(&mut c, &z);
                if trace {
                    eprintln!("seed {seed} n {n} cfg {cfg_name} {name}: {:.3} s, keys {}", t0.elapsed().as_secs_f64(), c.mgr.read_keys());
                }
            }
        }
        laws_reorder(&mut c);
        c.st.auto_reorders = c.mgr.read_reorderings() as u64;
        common::assert_invariants(&mut c.mgr.manager());
        common::assert_invariants(&mut ca.mgr.manager());
        let sta = std::mem::take(&mut ca.st);
        let amgr = ca.mgr.clone();
        let alin = ca.linear_used;
        drop(ca);
        let za = amgr.manager().check_zero_ref();
        if za != 0 {
            if alin {
                *t.known.entry("CD-086").or_insert(0) += 1;
            } else {
                t.failures.push(format!("seed {seed} cfg {cfg_name}: ADD manager check_zero_ref {za}"));
            }
        }
        for (k, v) in sta.checks {
            *t.checks.entry(k.to_string()).or_insert(0) += v;
        }
        t.failures.extend(sta.failures);
        t.gcs += sta.gcs;
        t.mid += sta.mid_reorders;
        t.auto += amgr.read_reorderings() as u64;
        common::assert_invariants(&mut z.mgr.manager());
        // Drop all DDs: no reference may remain.
        let st = std::mem::take(&mut c.st);
        let mgr = c.mgr.clone();
        let lin = c.linear_used;
        drop(c);
        let zm = z.mgr.clone();
        drop(z);
        let zr = mgr.manager().check_zero_ref();
        let zz = zm.manager().check_zero_ref();
        for (k, v) in st.checks {
            *t.checks.entry(k.to_string()).or_insert(0) += v;
        }
        t.failures.extend(st.failures);
        for (k, v) in st.known {
            *t.known.entry(k).or_insert(0) += v;
        }
        if zr != 0 && lin && zz == 0 {
            // CD-086: Cudd_CheckZeroRef miscounts after linear sifting (C too).
            *t.known.entry("CD-086").or_insert(0) += 1;
        } else if zr != 0 || zz != 0 {
            t.failures.push(format!("seed {seed} cfg {cfg_name}: check_zero_ref {zr} / zdd {zz}"));
        }
        t.gcs += st.gcs;
        t.mid += st.mid_reorders;
        t.auto += st.auto_reorders;
    }
}

#[test]
fn meta_laws() {
    let first = env_u64("META_SEED", 1);
    let seeds = env_u64("META_SEEDS", 20);
    let scale = env_u64("META_SCALE", 1).max(1) as usize;
    let mut t = Totals { checks: BTreeMap::new(), known: BTreeMap::new(), failures: Vec::new(), gcs: 0, mid: 0, auto: 0 };
    let budget = env_u64("META_SECONDS", 0);
    let start = std::time::Instant::now();
    let mut last = first;
    for s in first..first + seeds {
        if budget > 0 && start.elapsed().as_secs() >= budget {
            break;
        }
        run_seed(s, scale, &mut t);
        last = s + 1;
    }
    let seeds = last - first;
    let total: u64 = t.checks.values().sum();
    eprintln!(
        "meta_laws: seeds {first}..{} scale {scale}: {} laws, {total} checks, {} failures, {} forced GCs, {} mid-law reorders, {} reorderings in total, {:.1} s",
        first + seeds,
        t.checks.len(),
        t.failures.len(),
        t.gcs,
        t.mid,
        t.auto,
        start.elapsed().as_secs_f64()
    );
    eprintln!("meta_laws: catalogued C defects hit (not failures): {:?}", t.known);
    if std::env::var_os("META_VERBOSE").is_some() {
        for (k, v) in &t.checks {
            eprintln!("  {k:40} {v}");
        }
    }
    assert!(t.failures.is_empty(), "{} law failures, first: {:?}", t.failures.len(), &t.failures[..t.failures.len().min(10)]);
}



