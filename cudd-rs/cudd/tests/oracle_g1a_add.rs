//! Value-vector oracle for the ADD part of work package G1a (cuddCompose.c:
//! `Cudd_addCompose`, `Cudd_addPermute`, `Cudd_addSwapVariables`,
//! `Cudd_addVectorCompose`, `Cudd_addGeneralVectorCompose`,
//! `Cudd_addNonSimCompose`) and of cuddGenCof.c (`Cudd_addRestrict`).
//!
//! An ADD over n variables is represented by its value vector over all 2^n
//! assignments (entry `a` has variable `i` equal to bit `i` of `a`). Every
//! result is compared pointwise with its specification, and canonicity is
//! asserted by comparing the result handle with the handle of the ADD built
//! independently from the expected vector. Identity and random variable
//! orders are used. Every test releases all its nodes, checks that no node
//! leaked, `Cudd_DebugCheck`/`Cudd_CheckKeys`, and `Cudd_CheckZeroRef == 0`.

mod common;

use common::*;
use cudd::{DdManager, DdNode};

type Vals = Vec<f64>;

struct Ctx {
    dd: DdManager,
    n: usize,
    /// Referenced ADD projection functions of variables `0..n`.
    avars: Vec<DdNode>,
    /// `Cudd_ReadNodeCount` after creating the projection functions.
    base: i64,
}

impl Ctx {
    /// `levels[i]` is the level passed to `Cudd_bddNewVarAtLevel` when
    /// creating variable i (`None`: identity order).
    fn new(n: usize, levels: Option<&[usize]>) -> Ctx {
        let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
        dd.set_stderr(Box::new(std::io::sink()));
        for i in 0..n {
            match levels {
                Some(l) => dd.bdd_new_var_at_level(l[i] as i32).unwrap(),
                None => dd.bdd_new_var().unwrap(),
            };
        }
        let mut avars = Vec::new();
        for i in 0..n {
            let v = dd.add_ith_var(i as i32).unwrap();
            dd.ref_(v);
            avars.push(v);
        }
        let base = dd.read_node_count();
        Ctx { dd, n, avars, base }
    }

    fn random_order(n: usize, rng: &mut Rng) -> Ctx {
        let levels: Vec<usize> = (0..n).map(|i| rng.below(i + 1)).collect();
        Ctx::new(n, Some(&levels))
    }

    fn level(&self, i: usize) -> i32 {
        self.dd.read_perm(i as i32)
    }

    fn rows(&self) -> usize {
        1 << self.n
    }

    /// Value vector of an ADD (`Cudd_Eval` + `Cudd_V`).
    fn eval(&self, f: DdNode) -> Vals {
        let mut inputs = vec![0i32; self.dd.read_size() as usize];
        (0..self.rows())
            .map(|a| {
                for (i, x) in inputs.iter_mut().enumerate().take(self.n) {
                    *x = ((a >> i) & 1) as i32;
                }
                let c = self.dd.eval(f, &inputs);
                assert_eq!(self.dd.is_constant(c), 1);
                self.dd.v(c)
            })
            .collect()
    }

    /// Builds (referenced) the ADD of a value vector by Shannon expansion.
    fn build(&mut self, t: &[f64]) -> DdNode {
        let k = t.len().trailing_zeros() as usize;
        if k == 0 {
            let c = self.dd.add_const(t[0]).unwrap();
            self.dd.ref_(c);
            return c;
        }
        let half = t.len() / 2;
        let lo = self.build(&t[..half]);
        let hi = self.build(&t[half..]);
        let r = self.dd.add_ite(self.avars[k - 1], hi, lo).unwrap();
        self.dd.ref_(r);
        self.dd.recursive_deref(lo);
        self.dd.recursive_deref(hi);
        r
    }

    /// Checks values and canonicity of an (unreferenced) result, then
    /// releases it.
    fn check(&mut self, f: DdNode, expect: &Vals, what: &str) {
        self.dd.ref_(f);
        assert_eq!(&self.eval(f), expect, "{}: wrong values", what);
        let b = self.build(expect);
        assert_eq!(b, f, "{}: canonicity violated", what);
        self.dd.recursive_deref(b);
        self.dd.recursive_deref(f);
    }

    fn release(&mut self, fs: &[DdNode]) {
        for &f in fs {
            self.dd.recursive_deref(f);
        }
    }

    /// Asserts that only the projection functions are left, checks the
    /// invariants, then releases the projection functions and checks that
    /// no reference is left.
    fn finish(mut self, what: &str) {
        self.dd.garbage_collect();
        assert_eq!(self.dd.read_node_count(), self.base, "nodes leaked: {}", what);
        assert_invariants(&mut self.dd);
        let vs = std::mem::take(&mut self.avars);
        self.release(&vs);
        assert_eq!(self.dd.check_zero_ref(), 0, "references left: {}", what);
        assert_invariants(&mut self.dd);
    }

    /// Index of the top (lowest level) variable in the support, if any.
    fn top(&self, t: &Vals) -> Option<usize> {
        (0..self.n).filter(|&i| depends(t, i)).min_by_key(|&i| self.level(i))
    }
}

/* Specifications on value vectors. */

fn cof(t: &Vals, i: usize, v: bool) -> Vals {
    (0..t.len()).map(|a| t[if v { a | 1 << i } else { a & !(1 << i) }]).collect()
}

fn depends(t: &Vals, i: usize) -> bool {
    (0..t.len()).any(|a| t[a] != t[a ^ 1 << i])
}

fn set_bit(a: usize, i: usize, v: bool) -> usize {
    if v {
        a | 1 << i
    } else {
        a & !(1 << i)
    }
}

/// `out[a] = f[b]` with `b_i = a_{p[i]}`.
fn permuted(f: &Vals, p: &[usize]) -> Vals {
    (0..f.len()).map(|a| f[(0..p.len()).fold(0, |b, i| b | (a >> p[i] & 1) << i)]).collect()
}

fn random_vals(rng: &mut Rng, rows: usize, dom: &[f64]) -> Vals {
    // Mix fully random vectors with vectors that depend on few variables.
    let mask = if rng.below(3) == 0 { rng.below(rows) } else { rows - 1 };
    let base: Vals = (0..rows).map(|_| dom[rng.below(dom.len())]).collect();
    (0..rows).map(|a| base[a & mask]).collect()
}

const DOM: [f64; 6] = [0.0, 1.0, 2.0, 3.0, -1.0, 5.0];
const DOM01: [f64; 2] = [0.0, 1.0];

/// Contexts used by every test: identity and random orders over 3..=6
/// variables.
fn contexts(seed: u64) -> Vec<(Ctx, Rng)> {
    let mut out = Vec::new();
    let mut rng = Rng(seed);
    for n in 3..=6 {
        out.push((Ctx::new(n, None), Rng(rng.next() | 1)));
        for _ in 0..2 {
            let ctx = Ctx::random_order(n, &mut rng);
            out.push((ctx, Rng(rng.next() | 1)));
        }
    }
    out
}

#[test]
fn add_compose_oracle() {
    for (mut ctx, mut rng) in contexts(0x6A1A_0001) {
        let rows = ctx.rows();
        for it in 0..60 {
            let fv = random_vals(&mut rng, rows, &DOM);
            let gv = random_vals(&mut rng, rows, &DOM01);
            let v = rng.below(ctx.n);
            let f = ctx.build(&fv);
            let g = ctx.build(&gv);
            let r = ctx.dd.add_compose(f, g, v as i32).unwrap();
            let spec: Vals = (0..rows).map(|a| fv[set_bit(a, v, gv[a] != 0.0)]).collect();
            ctx.check(r, &spec, &format!("addCompose it {} v {}", it, v));
            ctx.release(&[f, g]);
        }
        ctx.finish("addCompose");
    }
}

#[test]
fn add_permute_and_swap_oracle() {
    for (mut ctx, mut rng) in contexts(0x6A1A_0002) {
        let (rows, n) = (ctx.rows(), ctx.n);
        for it in 0..60 {
            let fv = random_vals(&mut rng, rows, &DOM);
            let f = ctx.build(&fv);

            let mut p: Vec<usize> = (0..n).collect();
            for i in (1..n).rev() {
                let j = rng.below(i + 1);
                p.swap(i, j);
            }
            let permut: Vec<i32> = p.iter().map(|&x| x as i32).collect();
            let r = ctx.dd.add_permute(f, &permut).unwrap();
            ctx.check(r, &permuted(&fv, &p), &format!("addPermute it {} {:?}", it, p));

            /* Swap two disjoint sets of k variables. */
            let mut idx: Vec<usize> = (0..n).collect();
            for i in (1..n).rev() {
                let j = rng.below(i + 1);
                idx.swap(i, j);
            }
            let k = rng.below(n / 2 + 1);
            let (xs, ys) = (&idx[..k], &idx[k..2 * k]);
            let mut q: Vec<usize> = (0..n).collect();
            for j in 0..k {
                q[xs[j]] = ys[j];
                q[ys[j]] = xs[j];
            }
            let x: Vec<DdNode> = xs.iter().map(|&i| ctx.avars[i]).collect();
            let y: Vec<DdNode> = ys.iter().map(|&i| ctx.avars[i]).collect();
            let r = ctx.dd.add_swap_variables(f, &x, &y, k as i32).unwrap();
            ctx.check(r, &permuted(&fv, &q), &format!("addSwapVariables it {} {:?} {:?}", it, xs, ys));
            ctx.release(&[f]);
        }
        ctx.finish("addPermute/addSwapVariables");
    }
}

/// Random vector of 0-1 ADDs: each entry is the projection function (no
/// substitution) or a random 0-1 ADD. Returns referenced nodes and values.
fn random_vector01(ctx: &mut Ctx, rng: &mut Rng, p_sub: usize) -> (Vec<DdNode>, Vec<Vals>) {
    let rows = ctx.rows();
    let mut nodes = Vec::new();
    let mut vals = Vec::new();
    for i in 0..ctx.n {
        let gv = if rng.below(100) < p_sub {
            random_vals(rng, rows, &DOM01)
        } else {
            (0..rows).map(|a| (a >> i & 1) as f64).collect()
        };
        nodes.push(ctx.build(&gv));
        vals.push(gv);
    }
    (nodes, vals)
}

#[test]
fn add_vector_compose_oracle() {
    for (mut ctx, mut rng) in contexts(0x6A1A_0003) {
        let rows = ctx.rows();
        for it in 0..60 {
            let fv = random_vals(&mut rng, rows, &DOM);
            let f = ctx.build(&fv);
            let p_sub = [0, 30, 60, 100][it % 4];
            let (vect, gv) = random_vector01(&mut ctx, &mut rng, p_sub);
            let r = ctx.dd.add_vector_compose(f, &vect).unwrap();
            let spec: Vals =
                (0..rows).map(|a| fv[(0..ctx.n).fold(0, |b, i| b | ((gv[i][a] != 0.0) as usize) << i)]).collect();
            if p_sub == 0 {
                assert_eq!(r, f, "identity vector must return f");
            }
            ctx.check(r, &spec, &format!("addVectorCompose it {}", it));
            ctx.release(&[f]);
            ctx.release(&vect);
        }
        ctx.finish("addVectorCompose");
    }
}

/// Specification of `Cudd_addGeneralVectorCompose`: expansion on the top
/// variable (by level) of the support, `on_t * R(f|t=1) + off_t * R(f|t=0)`.
fn general_spec(ctx: &Ctx, f: &Vals, on: &[Vals], off: &[Vals]) -> Vals {
    match ctx.top(f) {
        None => f.clone(),
        Some(t) => {
            let r1 = general_spec(ctx, &cof(f, t, true), on, off);
            let r0 = general_spec(ctx, &cof(f, t, false), on, off);
            (0..f.len()).map(|a| on[t][a] * r1[a] + off[t][a] * r0[a]).collect()
        }
    }
}

#[test]
fn add_general_vector_compose_oracle() {
    for (mut ctx, mut rng) in contexts(0x6A1A_0004) {
        let (rows, n) = (ctx.rows(), ctx.n);
        for it in 0..60 {
            let fv = random_vals(&mut rng, rows, &DOM);
            let f = ctx.build(&fv);
            let p_sub = [0, 30, 60, 100][it % 4];
            let mut on_v = Vec::new();
            let mut off_v = Vec::new();
            for i in 0..n {
                if rng.below(100) < p_sub {
                    on_v.push(random_vals(&mut rng, rows, &DOM));
                    off_v.push(random_vals(&mut rng, rows, &DOM));
                } else {
                    /* Identity pair: x_i and its complement. */
                    on_v.push((0..rows).map(|a| (a >> i & 1) as f64).collect::<Vals>());
                    off_v.push((0..rows).map(|a| (1 - (a >> i & 1)) as f64).collect::<Vals>());
                }
            }
            let on: Vec<DdNode> = on_v.iter().map(|v| ctx.build(v)).collect();
            let off: Vec<DdNode> = off_v.iter().map(|v| ctx.build(v)).collect();
            let r = ctx.dd.add_general_vector_compose(f, &on, &off).unwrap();
            if p_sub == 0 {
                assert_eq!(r, f, "identity vectors must return f");
            }
            let spec = general_spec(&ctx, &fv, &on_v, &off_v);
            ctx.check(r, &spec, &format!("addGeneralVectorCompose it {}", it));
            ctx.release(&[f]);
            ctx.release(&on);
            ctx.release(&off);
        }
        ctx.finish("addGeneralVectorCompose");
    }
}

/// Documented specification of `Cudd_addNonSimCompose`: the substituted
/// variables are replaced one at a time, from the deepest level up
/// (equivalently, along the order from the top: `b_x = g_x(b)` with the
/// values of the variables above x already replaced), and `f` is evaluated
/// at the final `b`.
///
/// The C implementation only meets it when no substituted function depends
/// on a substituted variable (see `add_non_sim_compose_c_cache_defect`), so
/// the oracle below generates such vectors only.
fn non_sim_spec(ctx: &Ctx, f: &Vals, g: &[Vals]) -> Vals {
    let n = ctx.n;
    let mut subst: Vec<usize> =
        (0..n).filter(|&i| (0..f.len()).any(|a| g[i][a] != (a >> i & 1) as f64)).collect();
    subst.sort_by_key(|&i| ctx.level(i));
    (0..f.len())
        .map(|a| {
            let mut b = a;
            for &x in &subst {
                b = set_bit(b, x, g[x][b] != 0.0);
            }
            f[b]
        })
        .collect()
}

#[test]
fn add_non_sim_compose_oracle() {
    // Substituted set S; each g_i (i in S) depends only on variables outside
    // S. Then the composition is also equal to Cudd_addVectorCompose.
    for (mut ctx, mut rng) in contexts(0x6A1A_0005) {
        let (rows, n) = (ctx.rows(), ctx.n);
        for it in 0..60 {
            let fv = random_vals(&mut rng, rows, &DOM);
            let f = ctx.build(&fv);
            let sub = if it % 4 == 0 { 0 } else { rng.below(1 << n) };
            let keep_mask = (rows - 1) & !sub;
            let mut gv = Vec::new();
            for i in 0..n {
                gv.push(if sub >> i & 1 == 1 {
                    let base = random_vals(&mut rng, rows, &DOM01);
                    (0..rows).map(|a| base[a & keep_mask]).collect::<Vals>()
                } else {
                    (0..rows).map(|a| (a >> i & 1) as f64).collect::<Vals>()
                });
            }
            let vect: Vec<DdNode> = gv.iter().map(|v| ctx.build(v)).collect();
            let r1 = ctx.dd.add_non_sim_compose(f, &vect).unwrap();
            ctx.dd.ref_(r1);
            if sub == 0 {
                assert_eq!(r1, f, "identity vector must return f");
            }
            let r2 = ctx.dd.add_vector_compose(f, &vect).unwrap();
            assert_eq!(r1, r2, "it {}: NonSim != VectorCompose", it);
            let spec = non_sim_spec(&ctx, &fv, &gv);
            ctx.check(r1, &spec, &format!("addNonSimCompose it {} sub {:#b}", it, sub));
            ctx.release(&[r1, f]);
            ctx.release(&vect);
        }
        ctx.finish("addNonSimCompose");
    }
}

#[test]
fn add_non_sim_compose_c_cache_defect() {
    // f = x1, x1 := x0, x0 := x2 (deepest first): the documented result is
    // x2. C returns the constant 1 (checked against the C library): in
    // cuddAddNonSimComposeRecur the key of both cofactors w.r.t. a
    // substituted variable is the existential abstraction of the
    // replacement relation, which does not distinguish the two cofactored
    // vectors, so the else branch hits the cache entry of the then branch
    // when f does not depend on that variable. The port keeps this.
    let mut ctx = Ctx::new(3, None);
    let x = |i: usize| (0..8).map(|a| (a >> i & 1) as f64).collect::<Vals>();
    let f = ctx.build(&x(1));
    let vect: Vec<DdNode> = [x(2), x(0), x(2)].iter().map(|v| ctx.build(v)).collect();
    let r = ctx.dd.add_non_sim_compose(f, &vect).unwrap();
    assert_eq!(r, ctx.dd.read_one(), "C returns the constant 1 here");
    let gv = [x(2), x(0), x(2)];
    assert_eq!(non_sim_spec(&ctx, &x(1), &gv), x(2));
    ctx.release(&[f]);
    ctx.release(&vect);
    ctx.finish("defect");
}

#[test]
fn add_compose_constants_and_errors() {
    let mut ctx = Ctx::new(4, None);
    let mut rng = Rng(0x6A1A_0007);
    let rows = ctx.rows();
    for _ in 0..20 {
        let fv = random_vals(&mut rng, rows, &DOM);
        let f = ctx.build(&fv);
        for v in 0..4 {
            /* Composing with a constant is cofactoring. */
            for (c, b) in [(1.0, true), (0.0, false)] {
                let k = ctx.dd.add_const(c).unwrap();
                ctx.dd.ref_(k);
                let r = ctx.dd.add_compose(f, k, v as i32).unwrap();
                ctx.check(r, &cof(&fv, v, b), "compose with constant");
                ctx.release(&[k]);
            }
        }
        /* Out-of-range variable index: NULL. */
        let one = ctx.dd.read_one();
        assert!(ctx.dd.add_compose(f, one, 4).is_none());
        assert!(ctx.dd.add_compose(f, one, -1).is_none());
        ctx.release(&[f]);
    }
    ctx.finish("constants");
}


/// Functional model of `cuddAddRestrictRecur` on value vectors (`c` a 0-1
/// vector).
fn restrict_model(ctx: &Ctx, f: &Vals, c: &Vals) -> Vals {
    let is_const = |t: &Vals| t.iter().all(|&v| v == t[0]);
    let ones: Vals = vec![1.0; f.len()];
    if c.iter().all(|&v| v == 1.0) {
        return f.clone();
    }
    if c.iter().all(|&v| v == 0.0) {
        return vec![0.0; f.len()];
    }
    if is_const(f) {
        return f.clone();
    }
    if f == c {
        return ones;
    }
    let x = ctx.top(f).unwrap();
    let y = ctx.top(c).unwrap();
    if ctx.level(y) < ctx.level(x) {
        let (s1, s2) = (cof(c, y, true), cof(c, y, false));
        let d: Vals = s1.iter().zip(&s2).map(|(a, b)| if *a == 1.0 || *b == 1.0 { 1.0 } else { 0.0 }).collect();
        return restrict_model(ctx, f, &d);
    }
    let (fv, fnv) = (cof(f, x, true), cof(f, x, false));
    let (cv, cnv) = if x == y { (cof(c, x, true), cof(c, x, false)) } else { (c.clone(), c.clone()) };
    let t = if !is_const(&cv) {
        restrict_model(ctx, &fv, &cv)
    } else if cv[0] == 1.0 {
        fv
    } else {
        return if cnv == ones { fnv } else { restrict_model(ctx, &fnv, &cnv) };
    };
    let e = if !is_const(&cnv) {
        restrict_model(ctx, &fnv, &cnv)
    } else if cnv[0] == 1.0 {
        fnv
    } else {
        return t;
    };
    (0..f.len()).map(|a| if a >> x & 1 == 1 { t[a] } else { e[a] }).collect()
}

#[test]
fn add_restrict_oracle() {
    // Documented properties: the result agrees with f wherever c = 1, is
    // never larger than f (f itself otherwise), and f is returned when the
    // supports of f and c are disjoint. Also: support within f's support,
    // and exact agreement with a functional model of the C recursion.
    let mut shrunk = 0;
    for (mut ctx, mut rng) in contexts(0x6A1A_0008) {
        let (rows, n) = (ctx.rows(), ctx.n);
        for it in 0..150 {
            let fv = random_vals(&mut rng, rows, &DOM);
            let cv = match it % 5 {
                0 => (0..rows).map(|_| if rng.below(4) == 0 { 0.0 } else { 1.0 }).collect(),
                1 => {
                    /* A cube. */
                    let (m, p) = (rng.below(rows), rng.below(rows));
                    (0..rows).map(|a| if (a ^ p) & m == 0 { 1.0 } else { 0.0 }).collect()
                }
                _ => random_vals(&mut rng, rows, &DOM01),
            };
            let f = ctx.build(&fv);
            let c = ctx.build(&cv);
            let r = ctx.dd.add_restrict(f, c).unwrap();
            ctx.dd.ref_(r);
            let rv = ctx.eval(r);
            let what = format!("addRestrict it {} f {:?} c {:?}", it, fv, cv);
            for a in 0..rows {
                if cv[a] == 1.0 {
                    assert_eq!(rv[a], fv[a], "{}: disagrees with f on the care set", what);
                }
            }
            let (sf, sr) = (ctx.dd.dag_size(f), ctx.dd.dag_size(r));
            assert!(r == f || sr < sf, "{}: result not smaller ({} vs {})", what, sr, sf);
            for i in 0..n {
                assert!(!depends(&rv, i) || depends(&fv, i), "{}: new support variable {}", what, i);
            }
            let disjoint = (0..n).all(|i| !(depends(&fv, i) && depends(&cv, i)));
            if disjoint {
                assert_eq!(r, f, "{}: disjoint supports must return f", what);
            } else {
                let m = restrict_model(&ctx, &fv, &cv);
                let mn = ctx.build(&m);
                let expect = if sf <= ctx.dd.dag_size(mn) { fv.clone() } else { m };
                ctx.release(&[mn]);
                if r != f {
                    shrunk += 1;
                }
                ctx.check(r, &expect, &what);
            }
            ctx.release(&[r, f, c]);
        }
        ctx.finish("addRestrict");
    }
    assert!(shrunk > 300, "only {} proper restrictions", shrunk);
}
