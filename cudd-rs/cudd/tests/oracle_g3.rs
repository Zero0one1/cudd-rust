//! Semantic oracle for the G3-add package (ADDs and the BDD/ADD bridge).
//!
//! An ADD over n variables is represented by its value vector over all 2^n
//! assignments (`Vec<f64>`, entry `a` has variable `i` equal to bit `i` of
//! `a`). Every operator is checked pointwise against its specification, and
//! canonicity is asserted: the result handle must equal the ADD built
//! directly from the expected vector. Invariants (`Cudd_DebugCheck`,
//! `Cudd_CheckKeys`) are checked after each test, and every test releases
//! all its nodes and asserts `Cudd_CheckZeroRef == 0`.

mod common;

use common::*;
use cudd::{DdAop, DdMaop, DdManager, DdNode, DD_NON_CONSTANT};

type Vals = Vec<f64>;

/// Test context: a manager, the ADD projection functions of variables
/// `0..n` and the referenced nodes to release at the end.
struct Ctx {
    dd: DdManager,
    n: usize,
    avars: Vec<DdNode>,
    bvars: Vec<DdNode>,
    owned: Vec<DdNode>,
}

impl Ctx {
    fn new(n: usize) -> Ctx {
        let mut dd = DdManager::init(n as u32, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
        let mut avars = Vec::new();
        let mut bvars = Vec::new();
        for i in 0..n {
            let v = dd.add_ith_var(i as i32).unwrap();
            dd.ref_(v);
            avars.push(v);
            bvars.push(dd.bdd_ith_var(i as i32).unwrap());
        }
        Ctx { dd, n, avars, bvars, owned: Vec::new() }
    }

    fn rows(&self) -> usize {
        1 << self.n
    }

    fn inputs(&self, a: usize) -> Vec<i32> {
        let size = (self.dd.read_size() as usize).max(self.n);
        (0..size).map(|i| if i < self.n { ((a >> i) & 1) as i32 } else { 0 }).collect()
    }

    /// Value vector of an ADD (`Cudd_Eval` then `Cudd_V`).
    fn eval(&self, f: DdNode) -> Vals {
        (0..self.rows())
            .map(|a| {
                let c = self.dd.eval(f, &self.inputs(a));
                assert!(self.dd.is_constant(c) == 1);
                self.dd.v(c)
            })
            .collect()
    }

    /// Truth table of a BDD.
    fn eval_bdd(&self, f: DdNode) -> Vec<bool> {
        let one = self.dd.read_one();
        (0..self.rows())
            .map(|a| {
                let c = self.dd.eval(f, &self.inputs(a));
                assert!(c.regular() == one);
                c == one
            })
            .collect()
    }

    /// Keeps a referenced node for release at the end.
    fn keep(&mut self, f: DdNode) -> DdNode {
        self.owned.push(f);
        f
    }

    /// Builds the ADD with the given value vector by Shannon expansion with
    /// `Cudd_addIte` on the projection functions (referenced, kept).
    fn build(&mut self, vals: &[f64]) -> DdNode {
        let f = self.build_rec(vals, 0, 0);
        self.keep(f)
    }

    fn build_rec(&mut self, vals: &[f64], i: usize, a: usize) -> DdNode {
        if i == self.n {
            let c = self.dd.add_const(vals[a]).unwrap();
            self.dd.ref_(c);
            return c;
        }
        let hi = self.build_rec(vals, i + 1, a | (1 << i));
        let lo = self.build_rec(vals, i + 1, a);
        let r = self.dd.add_ite(self.avars[i], hi, lo).unwrap();
        self.dd.ref_(r);
        self.dd.recursive_deref(hi);
        self.dd.recursive_deref(lo);
        r
    }

    /// Builds the BDD with the given truth table (referenced, kept).
    fn build_bdd(&mut self, t: &[bool]) -> DdNode {
        let f = self.build_bdd_rec(t, 0, 0);
        self.keep(f)
    }

    fn build_bdd_rec(&mut self, t: &[bool], i: usize, a: usize) -> DdNode {
        if i == self.n {
            let one = self.dd.read_one();
            let r = if t[a] { one } else { one.not() };
            self.dd.ref_(r);
            return r;
        }
        let hi = self.build_bdd_rec(t, i + 1, a | (1 << i));
        let lo = self.build_bdd_rec(t, i + 1, a);
        let r = self.dd.bdd_ite(self.bvars[i], hi, lo).unwrap();
        self.dd.ref_(r);
        self.dd.recursive_deref(hi);
        self.dd.recursive_deref(lo);
        r
    }

    /// Checks an ADD result against the expected vector (pointwise) and
    /// canonicity; keeps the result.
    fn check(&mut self, what: &str, f: Option<DdNode>, expect: &[f64]) -> DdNode {
        let f = f.unwrap_or_else(|| panic!("{}: NULL result", what));
        self.dd.ref_(f);
        self.keep(f);
        let got = self.eval(f);
        for a in 0..self.rows() {
            assert!(same(got[a], expect[a]), "{}: row {} got {} expected {}", what, a, got[a], expect[a]);
        }
        let g = self.build(expect);
        assert_eq!(f, g, "{}: not canonical", what);
        f
    }

    /// Checks a BDD result against the expected truth table and canonicity.
    fn check_bdd(&mut self, what: &str, f: Option<DdNode>, expect: &[bool]) -> DdNode {
        let f = f.unwrap_or_else(|| panic!("{}: NULL result", what));
        self.dd.ref_(f);
        self.keep(f);
        assert_eq!(self.eval_bdd(f), expect, "{}: truth table", what);
        let g = self.build_bdd(expect);
        assert_eq!(f, g, "{}: not canonical", what);
        f
    }

    /// Releases everything and checks the manager.
    fn finish(mut self) {
        assert_invariants(&mut self.dd);
        for f in std::mem::take(&mut self.owned) {
            self.dd.recursive_deref(f);
        }
        for v in std::mem::take(&mut self.avars) {
            self.dd.recursive_deref(v);
        }
        assert_invariants(&mut self.dd);
        assert_eq!(self.dd.check_zero_ref(), 0, "non-zero reference counts left");
    }
}

/// Equality of values with the epsilon of `cuddUniqueConst`.
fn same(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() < 1e-12 || (a.is_nan() && b.is_nan())
}

/// A random value vector over n variables drawn from `dom`; with
/// probability 1/2 per variable the vector is made independent of it, so
/// that ADDs skip levels.
fn rand_vals(rng: &mut Rng, n: usize, dom: &[f64]) -> Vals {
    let mut v: Vals = (0..1usize << n).map(|_| dom[rng.below(dom.len())]).collect();
    for i in 0..n {
        if rng.below(2) == 0 {
            for a in 0..v.len() {
                if a & (1 << i) != 0 {
                    v[a] = v[a & !(1 << i)];
                }
            }
        }
    }
    v
}

const DOM: [f64; 7] = [0.0, 1.0, 2.0, 3.0, -1.0, 0.5, 4.0];
const DOM01: [f64; 2] = [0.0, 1.0];
const SEEDS: u64 = 25;
const N: usize = 5;

fn map2(a: &[f64], b: &[f64], f: impl Fn(f64, f64) -> f64) -> Vals {
    a.iter().zip(b).map(|(&x, &y)| f(x, y)).collect()
}

/// Pointwise specification of each `Cudd_addApply` operator.
fn spec(op: DdAop, f: f64, g: f64, background: f64) -> f64 {
    let b = |x: bool| if x { 1.0 } else { 0.0 };
    match op {
        DdAop::Plus => f + g,
        DdAop::Times => f * g,
        DdAop::Threshold => {
            if f >= g {
                f
            } else {
                0.0
            }
        }
        DdAop::SetNZ => {
            if g != 0.0 {
                g
            } else {
                f
            }
        }
        DdAop::Divide => {
            if f == 0.0 {
                0.0
            } else {
                f / g
            }
        }
        DdAop::Minus => f - g,
        DdAop::Minimum => f.min(g),
        DdAop::Maximum => f.max(g),
        DdAop::OneZeroMaximum => b(f > g),
        DdAop::Diff => {
            if f == g {
                f64::INFINITY
            } else {
                f.min(g)
            }
        }
        DdAop::Agreement => {
            if f == g {
                f
            } else {
                background
            }
        }
        DdAop::Or => b(f != 0.0 || g != 0.0),
        DdAop::Nand => b(!(f != 0.0 && g != 0.0)),
        DdAop::Nor => b(!(f != 0.0 || g != 0.0)),
        DdAop::Xor => b((f != 0.0) != (g != 0.0)),
        DdAop::Xnor => b((f != 0.0) == (g != 0.0)),
    }
}

fn is_boolean_op(op: DdAop) -> bool {
    matches!(op, DdAop::Or | DdAop::Nand | DdAop::Nor | DdAop::Xor | DdAop::Xnor)
}

#[test]
fn apply_all_operators() {
    for seed in 1..=SEEDS {
        let mut c = Ctx::new(N);
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(1));
        for op in DdAop::ALL {
            for _ in 0..4 {
                let dom: &[f64] = if is_boolean_op(op) { &DOM01 } else { &DOM };
                let mut fv = rand_vals(&mut rng, N, dom);
                let mut gv = rand_vals(&mut rng, N, dom);
                if op == DdAop::Divide {
                    for x in gv.iter_mut() {
                        if *x == 0.0 {
                            *x = 2.0;
                        }
                    }
                }
                if matches!(op, DdAop::Minimum | DdAop::Diff | DdAop::OneZeroMaximum | DdAop::Threshold)
                    && rng.below(3) == 0
                {
                    /* Exercise the plusinfinity terminal cases. */
                    let k = rng.below(fv.len());
                    fv[k] = f64::INFINITY;
                    let k2 = rng.below(gv.len());
                    gv[k2] = f64::INFINITY;
                }
                if op == DdAop::Maximum && rng.below(3) == 0 {
                    let k = rng.below(fv.len());
                    fv[k] = f64::NEG_INFINITY;
                }
                if rng.below(5) == 0 {
                    gv = fv.clone();
                }
                let f = c.build(&fv);
                let g = c.build(&gv);
                let bg = c.dd.v(c.dd.read_background());
                let expect = map2(&fv, &gv, |x, y| spec(op, x, y, bg));
                let r = c.dd.add_apply(op, f, g);
                c.check(&format!("seed {} {:?}", seed, op), r, &expect);
            }
            assert_invariants(&mut c.dd);
        }
        c.finish();
    }
}

#[test]
fn operator_functions_terminal_cases() {
    /* The operator functions return NULL for non-terminal cases and may
    ** swap their arguments (pointer-order normalisation). */
    let mut c = Ctx::new(3);
    let x0 = c.avars[0];
    let x1 = c.avars[1];
    let (mut f, mut g) = (x1, x0);
    assert_eq!(c.dd.add_plus(&mut f, &mut g), None);
    assert!(f <= g, "add_plus must order its operands");
    let zero = c.dd.read_zero();
    let one = c.dd.read_one();
    let (mut f, mut g) = (zero, x0);
    assert_eq!(c.dd.add_plus(&mut f, &mut g), Some(x0));
    let (mut f, mut g) = (one, x0);
    assert_eq!(c.dd.add_times(&mut f, &mut g), Some(x0));
    let (mut f, mut g) = (x0, x0);
    assert_eq!(c.dd.add_minus(&mut f, &mut g), Some(zero));
    let three = c.dd.add_const(3.0).unwrap();
    c.dd.ref_(three);
    c.keep(three);
    let two = c.dd.add_const(2.0).unwrap();
    c.dd.ref_(two);
    c.keep(two);
    let (mut f, mut g) = (three, two);
    let r = c.dd.add_divide(&mut f, &mut g).unwrap();
    c.dd.ref_(r);
    c.keep(r);
    assert_eq!(c.dd.v(r), 1.5);
    let (mut f, mut g) = (zero, x0);
    let r = c.dd.add_minus(&mut f, &mut g).unwrap();
    c.dd.ref_(r);
    c.keep(r);
    let e = c.eval(r);
    let x0v = c.eval(x0);
    assert_eq!(e, x0v.iter().map(|v| -v).collect::<Vals>());
    c.finish();
}

#[test]
fn monadic_log_negate_roundoff_inverse() {
    for seed in 1..=SEEDS {
        let mut c = Ctx::new(N);
        let mut rng = Rng(seed.wrapping_mul(7919).wrapping_add(3));
        let pos = [0.5, 1.0, 2.0, 3.0, 10.0, 0.25];
        let fv = rand_vals(&mut rng, N, &pos);
        let f = c.build(&fv);
        let r = c.dd.add_monadic_apply(DdMaop::Log, f);
        c.check("log", r, &fv.iter().map(|v| v.ln()).collect::<Vals>());
        let gv = rand_vals(&mut rng, N, &DOM);
        let g = c.build(&gv);
        let r = c.dd.add_negate(g);
        c.check("negate", r, &gv.iter().map(|v| -v).collect::<Vals>());
        /* RoundOff: one N per manager (the C cache key ignores N). */
        let rv = rand_vals(&mut rng, N, &[0.123, 1.257, -2.5, 3.0, 0.0, -0.011]);
        let rf = c.build(&rv);
        let nd = (seed % 3) as i32;
        let r = c.dd.add_round_off(rf, nd);
        let t = 10f64.powf(nd as f64);
        c.check("roundoff", r, &rv.iter().map(|v| (v * t).ceil() / t).collect::<Vals>());
        /* Scalar inverse: fails iff some |value| < epsilon. */
        let eps = c.dd.add_const(0.1).unwrap();
        c.dd.ref_(eps);
        c.keep(eps);
        let r = c.dd.add_scalar_inverse(f, eps);
        c.check("inverse", r, &fv.iter().map(|v| 1.0 / v).collect::<Vals>());
        let r = c.dd.add_scalar_inverse(g, eps);
        if gv.iter().any(|v| v.abs() < 0.1) {
            assert_eq!(r, None, "inverse of an ADD with zeros must fail");
        } else {
            c.check("inverse2", r, &gv.iter().map(|v| 1.0 / v).collect::<Vals>());
        }
        /* A non-constant epsilon is rejected. */
        let old = c.dd.set_stderr(Box::new(std::io::sink()));
        assert_eq!(c.dd.add_scalar_inverse(f, c.avars[0]), None);
        c.dd.set_stderr(old);
        c.finish();
    }
}

#[test]
fn find_max_min_ith_bit_cmpl() {
    for seed in 1..=SEEDS {
        let mut c = Ctx::new(N);
        let mut rng = Rng(seed.wrapping_mul(104729).wrapping_add(5));
        let mut fv = rand_vals(&mut rng, N, &[0.0, 1.0, 2.0, 5.0, 6.0, 7.0, 12.0, 3.0]);
        if seed % 5 == 0 {
            let k = rng.below(fv.len());
            fv[k] = f64::INFINITY;
        }
        if seed % 7 == 0 {
            let k = rng.below(fv.len());
            fv[k] = f64::NEG_INFINITY;
        }
        let f = c.build(&fv);
        let mx = c.dd.add_find_max(f).unwrap();
        let mn = c.dd.add_find_min(f).unwrap();
        let emx = fv.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let emn = fv.iter().cloned().fold(f64::INFINITY, f64::min);
        assert_eq!(c.dd.v(mx), emx);
        assert_eq!(c.dd.v(mn), emn);
        if !fv.iter().any(|v| v.is_infinite()) {
            for bit in 0..4 {
                let r = c.dd.add_ith_bit(f, bit);
                let e: Vals = fv.iter().map(|&v| (((v as i32) >> bit) & 1) as f64).collect();
                c.check("ithbit", r, &e);
                let r = c.dd.add_bdd_ith_bit(f, bit);
                let e: Vec<bool> = fv.iter().map(|&v| ((v as i32) >> bit) & 1 == 1).collect();
                c.check_bdd("bdd ithbit", r, &e);
            }
        }
        let r = c.dd.add_cmpl(f);
        c.check("cmpl", r, &fv.iter().map(|&v| if v == 0.0 { 1.0 } else { 0.0 }).collect::<Vals>());
        c.finish();
    }
}

#[test]
fn ite_iteconstant_evalconst_leq() {
    for seed in 1..=SEEDS {
        let mut c = Ctx::new(N);
        let mut rng = Rng(seed.wrapping_mul(31337).wrapping_add(11));
        for _ in 0..10 {
            let fv = rand_vals(&mut rng, N, &DOM01);
            let small = [1.0, 2.0];
            let gdom: &[f64] = if rng.below(2) == 0 { &small } else { &DOM };
            let gv = rand_vals(&mut rng, N, gdom);
            let hv = rand_vals(&mut rng, N, &DOM);
            let f = c.build(&fv);
            let g = c.build(&gv);
            let h = c.build(&hv);
            let ev: Vals = (0..fv.len()).map(|a| if fv[a] != 0.0 { gv[a] } else { hv[a] }).collect();
            let r = c.dd.add_ite(f, g, h);
            c.check("ite", r, &ev);
            /* ITE with f in the then/else positions (addVarToConst). */
            let r = c.dd.add_ite(f, f, h);
            let e2: Vals = (0..fv.len()).map(|a| if fv[a] != 0.0 { 1.0 } else { hv[a] }).collect();
            c.check("ite f f h", r, &e2);
            /* IteConstant: the constant result, or DD_NON_CONSTANT. */
            /* (When f is the constant 1 or g == h, C returns g itself,
            ** which need not be constant.) */
            let rc = c.dd.add_ite_constant(f, g, h);
            if ev.iter().all(|&v| v == ev[0]) {
                assert!(c.dd.is_constant(rc) == 1 && rc != DD_NON_CONSTANT, "iteconstant");
                assert_eq!(c.dd.v(rc), ev[0]);
            } else if fv.iter().all(|&v| v == 1.0) || g == h {
                assert_eq!(rc, g, "iteconstant trivial case");
            } else if fv.iter().all(|&v| v == 0.0) {
                assert_eq!(rc, h, "iteconstant trivial case");
            } else {
                assert_eq!(rc, DD_NON_CONSTANT, "iteconstant non-constant");
            }
            /* EvalConst: value of g on the onset of f. */
            let on: Vec<f64> = (0..fv.len()).filter(|&a| fv[a] != 0.0).map(|a| gv[a]).collect();
            let rc = c.dd.add_eval_const(f, g);
            if c.dd.is_constant(g) == 1 {
                assert_eq!(rc, g, "evalconst with constant g");
            } else if on.is_empty() {
                assert_eq!(rc, c.dd.read_background());
            } else if on.iter().all(|&v| v == on[0]) {
                assert!(rc != DD_NON_CONSTANT && c.dd.is_constant(rc) == 1, "evalconst");
                assert_eq!(c.dd.v(rc), on[0]);
            } else if rc != DD_NON_CONSTANT {
                /* C returns a cofactor of g (not a constant) when the onset
                ** of f is a whole cofactor (f == 1 below that point). */
                assert!(c.dd.is_constant(rc) == 0, "evalconst: wrong constant");
                let rv = c.eval(rc);
                for a in 0..fv.len() {
                    if fv[a] != 0.0 {
                        assert_eq!(rv[a], gv[a], "evalconst: returned cofactor differs from g on f");
                    }
                }
            }
            /* Leq. */
            let el = (0..gv.len()).all(|a| gv[a] <= hv[a]) as i32;
            assert_eq!(c.dd.add_leq(g, h), el, "leq");
            let mn = c.dd.add_apply(DdAop::Minimum, g, h).unwrap();
            c.dd.ref_(mn);
            c.keep(mn);
            assert_eq!(c.dd.add_leq(mn, h), 1);
            assert_eq!(c.dd.add_leq(mn, g), 1);
        }
        c.finish();
    }
}

/// Sets of variables used for abstraction: the cube of their projection
/// functions.
fn cube_of(c: &mut Ctx, vars: &[usize]) -> DdNode {
    let vs: Vec<DdNode> = vars.iter().map(|&i| c.avars[i]).collect();
    let cube = c.dd.add_compute_cube(&vs, None, vs.len() as i32).unwrap();
    c.dd.ref_(cube);
    c.keep(cube)
}

/// Pointwise abstraction of `vars` from `fv` with the binary operation `op`.
fn abstract_vals(fv: &[f64], vars: &[usize], op: impl Fn(f64, f64) -> f64) -> Vals {
    let mask: usize = vars.iter().map(|&i| 1usize << i).sum();
    (0..fv.len())
        .map(|a| {
            let base = a & !mask;
            let mut acc: Option<f64> = None;
            for b in 0..fv.len() {
                if b & !mask == base {
                    acc = Some(match acc {
                        None => fv[b],
                        Some(x) => op(x, fv[b]),
                    });
                }
            }
            acc.unwrap()
        })
        .collect()
}

#[test]
fn abstraction_and_compute_cube() {
    for seed in 1..=SEEDS {
        let mut c = Ctx::new(N);
        let mut rng = Rng(seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407));
        /* ComputeCube with phases. */
        let phase: Vec<i32> = (0..N).map(|_| rng.below(2) as i32).collect();
        let vs = c.avars.clone();
        let cube = c.dd.add_compute_cube(&vs, Some(&phase), N as i32);
        let ecube: Vals = (0..1usize << N)
            .map(|a| (0..N).all(|i| ((a >> i) & 1) as i32 == phase[i]) as i32 as f64)
            .collect();
        c.check("compute cube", cube, &ecube);
        for _ in 0..6 {
            let vars: Vec<usize> = (0..N).filter(|_| rng.below(2) == 0).collect();
            let cube = cube_of(&mut c, &vars);
            let fv = rand_vals(&mut rng, N, &[0.0, 1.0, 2.0, -1.0, 3.0]);
            let f = c.build(&fv);
            let r = c.dd.add_exist_abstract(f, cube);
            c.check("exist", r, &abstract_vals(&fv, &vars, |x, y| x + y));
            let r = c.dd.add_univ_abstract(f, cube);
            c.check("univ", r, &abstract_vals(&fv, &vars, |x, y| x * y));
            let bv = rand_vals(&mut rng, N, &DOM01);
            let b = c.build(&bv);
            let r = c.dd.add_or_abstract(b, cube);
            c.check("or", r, &abstract_vals(&bv, &vars, |x, y| if x != 0.0 || y != 0.0 { 1.0 } else { 0.0 }));
            /* A non-cube is rejected. */
            let (zero, one) = (c.dd.read_zero(), c.dd.read_one());
            let nc = c.dd.add_ite(c.avars[0], zero, one).unwrap();
            c.dd.ref_(nc);
            c.keep(nc);
            let old = c.dd.set_stderr(Box::new(std::io::sink()));
            assert_eq!(c.dd.add_exist_abstract(f, nc), None);
            assert_eq!(c.dd.add_univ_abstract(f, nc), None);
            assert_eq!(c.dd.add_or_abstract(b, nc), None);
            c.dd.set_stderr(old);
        }
        c.finish();
    }
}

#[test]
fn walsh_and_residue() {
    for n in 1..=3usize {
        let mut c = Ctx::new(2 * n);
        let x: Vec<DdNode> = (0..n).map(|i| c.avars[2 * i]).collect();
        let y: Vec<DdNode> = (0..n).map(|i| c.avars[2 * i + 1]).collect();
        let w = c.dd.add_walsh(&x, &y, n as i32);
        let e: Vals = (0..1usize << (2 * n))
            .map(|a| {
                let k = (0..n).filter(|&i| (a >> (2 * i)) & 1 == 1 && (a >> (2 * i + 1)) & 1 == 1).count();
                if k % 2 == 0 {
                    1.0
                } else {
                    -1.0
                }
            })
            .collect();
        c.check("walsh", w, &e);
        c.finish();
    }
    for nbits in 1..=5i32 {
        for m in 2..=5i32 {
            for options in 0..4 {
                for top in 0..2i32 {
                    let nv = (nbits + top) as usize;
                    let mut c = Ctx::new(nv);
                    let r = c.dd.add_residue(nbits, m, options, top);
                    let msb = options & cudd::CUDD_RESIDUE_MSB != 0;
                    let tc = options & cudd::CUDD_RESIDUE_TC != 0;
                    let e: Vals = (0..1usize << nv)
                        .map(|a| {
                            let mut val: i64 = 0;
                            for k in 0..nbits {
                                let idx = if msb { top + nbits - k - 1 } else { top + k };
                                if (a >> idx) & 1 == 1 {
                                    /* C applies the two's complement
                                    ** adjustment after the last use of the
                                    ** residue, so CUDD_RESIDUE_TC has no
                                    ** effect (checked against the C
                                    ** library); the port is faithful. */
                                    let _ = tc;
                                    val += 1i64 << k;
                                }
                            }
                            val.rem_euclid(m as i64) as f64
                        })
                        .collect();
                    c.check(&format!("residue n{} m{} o{} t{}", nbits, m, options, top), r, &e);
                    c.finish();
                }
            }
        }
    }
}

/// Matrix tests: rows on variables `xs`, summation variables `zs`, columns
/// on variables `ys`.
fn matrix_spec(
    n: usize,
    av: &[f64],
    bv: &[f64],
    zs: &[usize],
    plus: impl Fn(f64, f64) -> f64,
    times: impl Fn(f64, f64) -> f64,
) -> Vals {
    let zmask: usize = zs.iter().map(|&i| 1usize << i).sum();
    (0..1usize << n)
        .map(|a| {
            let base = a & !zmask;
            let mut acc: Option<f64> = None;
            for b in 0..1usize << n {
                if b & !zmask == base {
                    let p = times(av[b], bv[b]);
                    acc = Some(match acc {
                        None => p,
                        Some(x) => plus(x, p),
                    });
                }
            }
            acc.unwrap()
        })
        .collect()
}

/// A random matrix depending only on the variables in `deps`.
fn rand_matrix(rng: &mut Rng, n: usize, deps: &[usize], dom: &[f64]) -> Vals {
    let mut v: Vals = (0..1usize << n).map(|_| dom[rng.below(dom.len())]).collect();
    for i in 0..n {
        if !deps.contains(&i) {
            for a in 0..v.len() {
                if a & (1 << i) != 0 {
                    v[a] = v[a & !(1 << i)];
                }
            }
        }
    }
    v
}

#[test]
fn matrix_multiply_times_plus_triangle() {
    let n = 6;
    /* Two variable layouts: interleaved and blocked. */
    let layouts: [([usize; 2], [usize; 2], [usize; 2]); 2] = [([0, 3], [1, 4], [2, 5]), ([0, 1], [2, 3], [4, 5])];
    for seed in 1..=SEEDS {
        for (xs, zs, ys) in layouts.iter() {
            let mut c = Ctx::new(n);
            let mut rng = Rng(seed.wrapping_mul(2862933555777941757).wrapping_add(3037000493));
            let adeps: Vec<usize> = xs.iter().chain(zs.iter()).cloned().collect();
            let bdeps: Vec<usize> = zs.iter().chain(ys.iter()).cloned().collect();
            let av = rand_matrix(&mut rng, n, &adeps, &[0.0, 1.0, 2.0, 3.0, 0.0]);
            let bv = rand_matrix(&mut rng, n, &bdeps, &[0.0, 1.0, -1.0, 2.0, 0.0]);
            let a = c.build(&av);
            let b = c.build(&bv);
            let z: Vec<DdNode> = zs.iter().map(|&i| c.avars[i]).collect();
            let e = matrix_spec(n, &av, &bv, zs, |x, y| x + y, |x, y| x * y);
            let r = c.dd.add_matrix_multiply(a, b, &z, 2);
            c.check("matrix multiply", r, &e);
            let r = c.dd.add_times_plus(a, b, &z, 2);
            c.check("times plus", r, &e);
            /* Triangle: min over z of f + g. */
            let fv = rand_matrix(&mut rng, n, &adeps, &[0.0, 1.0, 2.0, 5.0, f64::INFINITY]);
            let gv = rand_matrix(&mut rng, n, &bdeps, &[0.0, 1.0, 3.0, f64::INFINITY]);
            let f = c.build(&fv);
            let g = c.build(&gv);
            let e = matrix_spec(n, &fv, &gv, zs, f64::min, |x, y| x + y);
            let r = c.dd.add_triangle(f, g, &z, 2);
            c.check("triangle", r, &e);
            /* OuterSum: min(M, r + c), r on rows, c on columns. */
            let mv = rand_vals(&mut rng, n, &[0.0, 1.0, 4.0, 9.0, f64::INFINITY]);
            let rv = rand_matrix(&mut rng, n, xs, &[0.0, 1.0, 2.0, f64::INFINITY]);
            let cv = rand_matrix(&mut rng, n, ys, &[0.0, 1.0, 3.0]);
            let m = c.build(&mv);
            let rr = c.build(&rv);
            let cc = c.build(&cv);
            let e: Vals = (0..mv.len()).map(|k| mv[k].min(rv[k] + cv[k])).collect();
            let r = c.dd.add_outer_sum(m, rr, cc);
            c.check("outer sum", r, &e);
            c.finish();
        }
    }
}

#[test]
fn bridge_conversions() {
    for seed in 1..=SEEDS {
        let mut c = Ctx::new(N);
        let mut rng = Rng(seed.wrapping_mul(1000003).wrapping_add(17));
        for _ in 0..5 {
            let fv = rand_vals(&mut rng, N, &DOM);
            let f = c.build(&fv);
            let t = DOM[rng.below(DOM.len())];
            let r = c.dd.add_bdd_threshold(f, t);
            c.check_bdd("threshold", r, &fv.iter().map(|&v| v >= t).collect::<Vec<_>>());
            let r = c.dd.add_bdd_strict_threshold(f, t);
            c.check_bdd("strict threshold", r, &fv.iter().map(|&v| v > t).collect::<Vec<_>>());
            let (lo, hi) = (DOM[rng.below(DOM.len())], DOM[rng.below(DOM.len())]);
            let r = c.dd.add_bdd_interval(f, lo, hi);
            c.check_bdd("interval", r, &fv.iter().map(|&v| v >= lo && v <= hi).collect::<Vec<_>>());
            let r = c.dd.add_bdd_pattern(f);
            let pat: Vec<bool> = fv.iter().map(|&v| v != 0.0).collect();
            let p = c.check_bdd("pattern", r, &pat);
            /* BddToAdd, on both phases of the pattern. */
            let r = c.dd.bdd_to_add(p);
            c.check("bdd to add", r, &pat.iter().map(|&b| b as i32 as f64).collect::<Vals>());
            let r = c.dd.bdd_to_add(p.not());
            c.check("bdd to add (not)", r, &pat.iter().map(|&b| !b as i32 as f64).collect::<Vals>());
        }
        c.finish();
    }
}

#[test]
fn bdd_transfer_between_managers() {
    for seed in 1..=SEEDS {
        let mut c = Ctx::new(N);
        let mut rng = Rng(seed.wrapping_mul(48271).wrapping_add(7));
        /* The destination has a different variable order. */
        let mut d = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
        for _ in 0..N {
            d.bdd_new_var_at_level(0).unwrap();
        }
        for _ in 0..5 {
            let t: Vec<bool> = (0..1usize << N).map(|_| rng.below(2) == 1).collect();
            let f = c.build_bdd(&t);
            for g in [f, f.not()] {
                let r = c.dd.bdd_transfer(&mut d, g).unwrap();
                d.ref_(r);
                let one = d.read_one();
                for a in 0..1usize << N {
                    let inputs: Vec<i32> = (0..N).map(|i| ((a >> i) & 1) as i32).collect();
                    let expect = if g == f { t[a] } else { !t[a] };
                    assert_eq!(d.eval(r, &inputs) == one, expect, "transfer row {}", a);
                }
                d.recursive_deref(r);
            }
        }
        assert_invariants(&mut d);
        assert_eq!(d.check_zero_ref(), 0);
        c.finish();
    }
}

#[test]
fn add_read_and_bdd_read() {
    let text = "5 6\n0 0 1.5\n0 5 2\n3 2 -1\n4 4 7\n4 4 8\n";
    let mut c = Ctx::new(0);
    let mut x = Vec::new();
    let mut y = Vec::new();
    let mut xn = Vec::new();
    let mut yn = Vec::new();
    let (mut nx, mut ny, mut m, mut n) = (0, 0, 0, 0);
    let mut e = DdNode::default();
    let mut r = text.as_bytes();
    let mut fp = cudd::cudd::read::CFile::new(&mut r);
    let ok = c.dd.add_read(&mut fp, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2);
    assert_eq!(ok, 1);
    assert_eq!((nx, ny, m, n), (3, 3, 5, 6));
    /* x[i] has index 2i, y[i] index 2i+1; x[0], y[0] are the MSBs. */
    let size = c.dd.read_size() as usize;
    let mut entries = std::collections::HashMap::new();
    entries.insert((0, 0), 1.5);
    entries.insert((0, 5), 2.0);
    entries.insert((3, 2), -1.0);
    entries.insert((4, 4), 8.0);
    for row in 0..8usize {
        for col in 0..8usize {
            let mut inputs = vec![0i32; size];
            for i in 0..3 {
                inputs[2 * i] = ((row >> (2 - i)) & 1) as i32;
                inputs[2 * i + 1] = ((col >> (2 - i)) & 1) as i32;
            }
            let v = c.dd.v(c.dd.eval(e, &inputs));
            assert_eq!(v, *entries.get(&(row, col)).unwrap_or(&0.0), "entry {} {}", row, col);
        }
    }
    c.owned.push(e);
    c.owned.extend(x.iter().chain(y.iter()).chain(xn.iter()).chain(yn.iter()));

    /* Cudd_bddRead on the same arcs (values ignored). */
    let text = "5 6\n0 0\n0 5\n3 2\n4 4\n";
    let mut bx = Vec::new();
    let mut by = Vec::new();
    let (mut nx, mut ny) = (0, 0);
    let mut be = DdNode::default();
    let mut r = text.as_bytes();
    let mut fp = cudd::cudd::read::CFile::new(&mut r);
    let ok = c.dd.bdd_read(&mut fp, &mut be, &mut bx, &mut by, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2);
    assert_eq!(ok, 1);
    let one = c.dd.read_one();
    for row in 0..8usize {
        for col in 0..8usize {
            let mut inputs = vec![0i32; size];
            for i in 0..3 {
                inputs[2 * i] = ((row >> (2 - i)) & 1) as i32;
                inputs[2 * i + 1] = ((col >> (2 - i)) & 1) as i32;
            }
            assert_eq!(c.dd.eval(be, &inputs) == one, entries.contains_key(&(row, col)));
        }
    }
    c.owned.push(be);
    c.owned.extend(bx.iter().chain(by.iter()));

    /* Errors: out-of-range entry, bad header. */
    let mut r = "2 2\n0 3 1\n".as_bytes();
    let mut fp = cudd::cudd::read::CFile::new(&mut r);
    let (mut x2, mut y2, mut xn2, mut yn2) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut nx, mut ny) = (0, 0);
    let mut e2 = DdNode::default();
    let ok = c.dd.add_read(&mut fp, &mut e2, &mut x2, &mut y2, &mut xn2, &mut yn2, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2);
    assert_eq!(ok, 0);
    c.owned.push(e2);
    c.owned.extend(x2.iter().chain(y2.iter()).chain(xn2.iter()).chain(yn2.iter()));
    let mut r = "x".as_bytes();
    let mut fp = cudd::cudd::read::CFile::new(&mut r);
    let ok = c.dd.add_read(&mut fp, &mut e2, &mut x2, &mut y2, &mut xn2, &mut yn2, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2);
    assert_eq!(ok, 0);
    c.finish();
}

#[test]
fn harwell_reader() {
    /* A 3x4 RUA matrix with one dense right-hand side. */
    let text = format!("{:<72}{:<8}\n", "Test matrix", "KEY12345")
        + "\
             8             1             2             4             1
RUA                        3             4             5             0
(10I8)          (10I8)          (3E26.16)           (3E26.16)
F                          1             0
1 2 4 5 6
1 3 2 1 3
1.0 2.0 3.0 4.0 5.0
7.0 0.0 9.0
";
    let mut c = Ctx::new(0);
    let (mut x, mut y, mut xn, mut yn) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut nx, mut ny, mut m, mut n) = (0, 0, 0, 0);
    let mut e = DdNode::default();
    let mut r = text.as_bytes();
    let mut fp = cudd::cudd::read::CFile::new(&mut r);
    let out = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let old = c.dd.set_stdout(Box::new(SharedBuf(out.clone())));
    let ok = c.dd.add_harwell(&mut fp, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2, 2);
    c.dd.set_stdout(old);
    assert_eq!(ok, 1);
    let printed = String::from_utf8(out.borrow().clone()).unwrap();
    assert_eq!(
        printed,
        "KEY12345: type RUA, 3 rows, 4 columns, 5 entries\nTest matrix                                                             \n1 right-hand side(s)\n"
    );
    /* nrow = 3 -> 2 row bits; nrhs = 1 -> v = 2*(4-1) = 6 -> 3 column bits. */
    assert_eq!((nx, ny, m, n), (2, 3, 3, (1 << 2) + 1));
    /* colptr = 0 1 3 4 5, rowind = 0 2 1 0 2: column j holds rows
    ** rowind[colptr[j]..colptr[j+1]]: (0,0)=1, (2,1)=2, (1,1)=3, (0,2)=4,
    ** (2,3)=5. The RHS is column 4 (= 1 << (lny-1)): rows 0,1,2 = 7, 0, 9. */
    let mut entries = std::collections::HashMap::new();
    for (k, v) in [((0, 0), 1.0), ((2, 1), 2.0), ((1, 1), 3.0), ((0, 2), 4.0), ((2, 3), 5.0), ((0, 4), 7.0), ((2, 4), 9.0)] {
        entries.insert(k, v);
    }
    let size = c.dd.read_size() as usize;
    for row in 0..4usize {
        for col in 0..8usize {
            let mut inputs = vec![0i32; size];
            for i in 0..2 {
                inputs[2 * i] = ((row >> (1 - i)) & 1) as i32;
            }
            for i in 0..3 {
                inputs[2 * i + 1] = ((col >> (2 - i)) & 1) as i32;
            }
            let v = c.dd.v(c.dd.eval(e, &inputs));
            assert_eq!(v, *entries.get(&(row, col)).unwrap_or(&0.0), "entry {} {}", row, col);
        }
    }
    c.owned.push(e);
    c.owned.extend(x.iter().chain(y.iter()).chain(xn.iter()).chain(yn.iter()));
    c.finish();
}

/// A `Write` sink shared with the test.
struct SharedBuf(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);

impl std::io::Write for SharedBuf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
