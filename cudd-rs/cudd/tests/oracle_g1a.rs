//! Truth-table oracle for work package G1a: cuddBddAbs.c, cuddAndAbs.c,
//! cuddCof.c, cuddCompose.c (BDD part) and cuddGenCof.c (BDD part).
//!
//! Every function is compared with its mathematical specification on all
//! assignments of small numbers of variables (exhaustively over all pairs of
//! 3-variable functions for the generalized cofactors and the combined
//! abstraction operators, randomly for 5, 6 and 8 variables, also with
//! shuffled variable orders). Canonicity is asserted by comparing every
//! result handle with the handle of a BDD built independently from the
//! expected truth table. `assert_invariants` runs after every test.

mod common;

use common::*;
use cudd::{CuddErrorType, DdManager, DdNode};

type Table = Vec<bool>;

/// A manager with `n` variables (index i is variable i) in a given order.
struct Ctx {
    dd: DdManager,
    vars: Vec<DdNode>,
    n: usize,
    /// `Cudd_ReadNodeCount` right after creating the variables.
    base: i64,
}

impl Ctx {
    /// Variables are created in index order; `levels[i]` is the level passed
    /// to `Cudd_bddNewVarAtLevel` when creating variable i (`None`: identity
    /// order).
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

    fn random_order(n: usize, rng: &mut Rng) -> Ctx {
        let levels: Vec<usize> = (0..n).map(|i| rng.below(i + 1)).collect();
        Ctx::new(n, Some(&levels))
    }

    /// Garbage collects and asserts that no node is left besides the
    /// variables (no reference leaks), then checks the invariants.
    fn assert_clean(&mut self, what: &str) {
        self.dd.garbage_collect();
        assert_eq!(self.dd.read_node_count(), self.base, "nodes leaked: {}", what);
        assert_invariants(&mut self.dd);
    }

    fn level(&self, i: usize) -> i32 {
        self.dd.read_perm(i as i32)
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

    /// Checks truth table and canonicity of an (unreferenced) result.
    fn check(&mut self, f: DdNode, expect: &Table, what: &str) {
        assert_eq!(&self.tt(f), expect, "{}: wrong truth table", what);
        self.dd.ref_(f);
        let b = self.build(expect);
        assert_eq!(b, f, "{}: canonicity violated", what);
        self.dd.recursive_deref(b);
        self.dd.recursive_deref(f);
    }

    fn positive_cube(&mut self, mask: usize) -> DdNode {
        let vs: Vec<DdNode> = (0..self.n).filter(|i| mask >> i & 1 == 1).map(|i| self.vars[i]).collect();
        let c = self.dd.bdd_compute_cube(&vs, None, vs.len() as i32).unwrap();
        self.dd.ref_(c);
        c
    }

    fn support(&self, t: &Table) -> usize {
        (0..self.n).filter(|&i| depends(t, i)).fold(0, |m, i| m | 1 << i)
    }

    /// Index of the top (lowest level) variable in the support, if any.
    fn top(&self, t: &Table) -> Option<usize> {
        (0..self.n).filter(|&i| depends(t, i)).min_by_key(|&i| self.level(i))
    }
}

/* Specifications on truth tables. */

fn cof(t: &Table, i: usize, v: bool) -> Table {
    (0..t.len()).map(|a| t[if v { a | 1 << i } else { a & !(1 << i) }]).collect()
}

fn depends(t: &Table, i: usize) -> bool {
    (0..t.len()).any(|a| t[a] != t[a ^ 1 << i])
}

fn exist(t: &Table, mask: usize) -> Table {
    (0..t.len()).map(|a| (0..t.len()).any(|b| b & !mask == a & !mask && t[b])).collect()
}

fn not(t: &Table) -> Table {
    t.iter().map(|x| !x).collect()
}

fn and(a: &Table, b: &Table) -> Table {
    a.iter().zip(b).map(|(x, y)| *x && *y).collect()
}

fn xor(a: &Table, b: &Table) -> Table {
    a.iter().zip(b).map(|(x, y)| x != y).collect()
}

fn leq(a: &Table, b: &Table) -> bool {
    a.iter().zip(b).all(|(x, y)| !x || *y)
}

fn is_zero(t: &Table) -> bool {
    t.iter().all(|x| !x)
}

/// Generalized cofactor (Coudert-Madre constrain): f evaluated at the point
/// of c closest to x, where the distance weighs variable i with
/// 2^(n-1-level(i)).
fn constrain_spec(ctx: &Ctx, f: &Table, c: &Table) -> Table {
    let n = ctx.n;
    let w: Vec<u64> = (0..n).map(|i| 1u64 << (n as i32 - 1 - ctx.level(i))).collect();
    (0..f.len())
        .map(|x| {
            let mut best: Option<(u64, usize)> = None;
            for (y, &cy) in c.iter().enumerate() {
                if !cy {
                    continue;
                }
                let d: u64 = (0..n).filter(|&i| (x ^ y) >> i & 1 == 1).map(|i| w[i]).sum();
                if best.map_or(true, |(bd, _)| d < bd) {
                    best = Some((d, y));
                }
            }
            f[best.unwrap().1]
        })
        .collect()
}

/// Cudd_bddNPAnd, defined on functions (follows the C terminal cases).
fn np_and_spec(ctx: &Ctx, f: &Table, g: &Table) -> Table {
    let ones = vec![true; f.len()];
    let zeros = vec![false; f.len()];
    if f == g {
        return ones;
    }
    if *f == not(g) {
        return zeros;
    }
    if *g == ones {
        return f.clone();
    }
    if *g == zeros {
        return zeros;
    }
    let tf = ctx.top(f);
    if tf.is_none() {
        return f.clone();
    }
    let tg = ctx.top(g).unwrap();
    if ctx.level(tg) < ctx.level(tf.unwrap()) {
        return np_and_spec(ctx, f, &exist(g, 1 << tg));
    }
    and(f, g)
}

fn random_table(rng: &mut Rng, n: usize) -> Table {
    // Mix dense random functions with sparse/structured ones.
    match rng.below(4) {
        0 => (0..1usize << n).map(|_| rng.below(8) == 0).collect(),
        1 => (0..1usize << n).map(|_| rng.below(8) != 0).collect(),
        2 => {
            // A random cube-like function or its complement.
            let mask = rng.below(1 << n);
            let val = rng.below(1 << n);
            let neg = rng.below(2) == 0;
            (0..1usize << n).map(|a| ((a ^ val) & mask == 0) != neg).collect()
        }
        _ => (0..1usize << n).map(|_| rng.below(2) == 0).collect(),
    }
}

fn swap_bits(a: usize, i: usize, j: usize) -> usize {
    let bi = a >> i & 1;
    let bj = a >> j & 1;
    if bi == bj {
        a
    } else {
        a ^ (1 << i) ^ (1 << j)
    }
}

/* ----------------------------------------------------------------------- */
/* Exhaustive tests over all pairs of 3-variable functions                  */
/* ----------------------------------------------------------------------- */

/// All 256 functions of 3 variables, referenced, indexed by truth table.
fn all3(ctx: &mut Ctx) -> Vec<DdNode> {
    (0..256usize)
        .map(|k| {
            let t: Table = (0..8).map(|a| k >> a & 1 == 1).collect();
            ctx.build(&t)
        })
        .collect()
}

fn table3(k: usize) -> Table {
    (0..8).map(|a| k >> a & 1 == 1).collect()
}

fn code3(t: &Table) -> usize {
    t.iter().enumerate().fold(0, |m, (a, &b)| m | (b as usize) << a)
}

fn exhaustive3(levels: Option<&[usize]>) {
    let mut ctx = Ctx::new(3, levels);
    let h = all3(&mut ctx);
    let cubes: Vec<DdNode> = (0..8).map(|m| ctx.positive_cube(m)).collect();
    for fi in 0..256 {
        let tf = table3(fi);
        for ci in 0..256 {
            let tc = table3(ci);
            let (f, c) = (h[fi], h[ci]);
            let what = format!("f={:#x} c={:#x}", fi, ci);
            let dd = &mut ctx.dd;

            /* Constrain: closest-point spec and C doc properties. */
            let r = dd.bdd_constrain(f, c).unwrap();
            let tr = if is_zero(&tc) { vec![false; 8] } else { constrain_spec(&ctx, &tf, &tc) };
            assert_eq!(ctx.tt(r), tr, "constrain {}", what);
            assert_eq!(r, h[code3(&tr)], "constrain canonicity {}", what);
            assert_eq!(and(&tr, &tc), and(&tf, &tc), "constrain must agree with f on c {}", what);
            let rn = ctx.dd.bdd_constrain(f.not(), c).unwrap();
            if !is_zero(&tc) {
                assert_eq!(rn, r.not(), "(f' @ c) = (f @ c)' {}", what);
            }

            /* Restrict: agrees with f on c, never larger, support within f. */
            let r = ctx.dd.bdd_restrict(f, c).unwrap();
            let tr = ctx.tt(r);
            assert_eq!(r, h[code3(&tr)], "restrict canonicity {}", what);
            assert_eq!(and(&tr, &tc), and(&tf, &tc), "restrict must agree with f on c {}", what);
            assert!(ctx.dd.dag_size(r) <= ctx.dd.dag_size(f), "restrict larger than f {}", what);
            assert_eq!(ctx.support(&tr) & !ctx.support(&tf), 0, "restrict support {}", what);

            /* LICompaction: same contract. */
            let r = ctx.dd.bdd_li_compaction(f, c).unwrap();
            let tr = ctx.tt(r);
            assert_eq!(r, h[code3(&tr)], "LICompaction canonicity {}", what);
            assert_eq!(and(&tr, &tc), and(&tf, &tc), "LICompaction must agree with f on c {}", what);
            assert!(ctx.dd.dag_size(r) <= ctx.dd.dag_size(f), "LICompaction larger than f {}", what);

            /* NPAnd. */
            let r = ctx.dd.bdd_np_and(f, c).unwrap();
            let tr = np_and_spec(&ctx, &tf, &tc);
            assert_eq!(ctx.tt(r), tr, "NPAnd {}", what);
            assert_eq!(r, h[code3(&tr)], "NPAnd canonicity {}", what);

            /* Squeeze and Interpolate on the interval [f & c, f | c]. */
            let l = and(&tf, &tc);
            let u = not(&and(&not(&tf), &not(&tc)));
            let (hl, hu) = (h[code3(&l)], h[code3(&u)]);
            let r = ctx.dd.bdd_squeeze(hl, hu).unwrap();
            let tr = ctx.tt(r);
            assert_eq!(r, h[code3(&tr)], "squeeze canonicity {}", what);
            assert!(leq(&l, &tr) && leq(&tr, &u), "squeeze outside interval {}", what);
            let sz = ctx.dd.dag_size(r);
            assert!(sz <= ctx.dd.dag_size(hl) && sz <= ctx.dd.dag_size(hu), "squeeze not smallest {}", what);
            let r = ctx.dd.bdd_interpolate(hl, hu).unwrap();
            let tr = ctx.tt(r);
            assert_eq!(r, h[code3(&tr)], "interpolate canonicity {}", what);
            assert!(leq(&l, &tr) && leq(&tr, &u), "interpolate outside interval {}", what);
            assert_eq!(ctx.support(&tr) & !(ctx.support(&l) & ctx.support(&u)), 0, "interpolate support {}", what);

            /* AndAbstract and XorExistAbstract with every cube. */
            let m = (fi + 3 * ci) % 8;
            let cube = cubes[m];
            let r = ctx.dd.bdd_and_abstract(f, c, cube).unwrap();
            let tr = exist(&and(&tf, &tc), m);
            assert_eq!(ctx.tt(r), tr, "andAbstract {} cube {}", what, m);
            assert_eq!(r, h[code3(&tr)], "andAbstract canonicity {}", what);
            let r = ctx.dd.bdd_xor_exist_abstract(f, c, cube).unwrap();
            let tr = exist(&xor(&tf, &tc), m);
            assert_eq!(ctx.tt(r), tr, "xorExistAbstract {} cube {}", what, m);
            assert_eq!(r, h[code3(&tr)], "xorExistAbstract canonicity {}", what);
        }
    }
    for c in cubes {
        ctx.dd.recursive_deref(c);
    }
    for f in h {
        ctx.dd.recursive_deref(f);
    }
    assert_invariants(&mut ctx.dd);
    ctx.assert_clean("exhaustive3");
}

#[test]
fn exhaustive3_identity_order() {
    exhaustive3(None);
}

#[test]
fn exhaustive3_reversed_order() {
    exhaustive3(Some(&[0, 0, 0]));
}

#[test]
fn exhaustive3_mixed_order() {
    exhaustive3(Some(&[0, 0, 1]));
}

/* ----------------------------------------------------------------------- */
/* Random tests on 5, 6 and 8 variables                                     */
/* ----------------------------------------------------------------------- */

fn random_battery(n: usize, seed: u64, steps: usize, shuffle: bool) {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut ctx = if shuffle { Ctx::random_order(n, &mut rng) } else { Ctx::new(n, None) };
    let full = (1usize << n) - 1;
    for step in 0..steps {
        let what = format!("n={} seed={} step={}", n, seed, step);
        let tf = random_table(&mut rng, n);
        let tg = random_table(&mut rng, n);
        let f = ctx.build(&tf);
        let g = ctx.build(&tg);
        let mask = rng.below(full + 1);
        let cube = ctx.positive_cube(mask);
        let op = rng.below(22);
        match op {
            0 => {
                let r = ctx.dd.bdd_exist_abstract(f, cube).unwrap();
                ctx.check(r, &exist(&tf, mask), &format!("existAbstract {}", what));
                let r = ctx.dd.bdd_exist_abstract_limit(f, cube, 1 << 30).unwrap();
                ctx.check(r, &exist(&tf, mask), &format!("existAbstractLimit {}", what));
            }
            1 => {
                let r = ctx.dd.bdd_univ_abstract(f, cube).unwrap();
                ctx.check(r, &not(&exist(&not(&tf), mask)), &format!("univAbstract {}", what));
            }
            2 => {
                let r = ctx.dd.bdd_xor_exist_abstract(f, g, cube).unwrap();
                ctx.check(r, &exist(&xor(&tf, &tg), mask), &format!("xorExistAbstract {}", what));
            }
            3 => {
                let r = ctx.dd.bdd_and_abstract(f, g, cube).unwrap();
                ctx.check(r, &exist(&and(&tf, &tg), mask), &format!("andAbstract {}", what));
                let r = ctx.dd.bdd_and_abstract_limit(f, g, cube, 1 << 30).unwrap();
                ctx.check(r, &exist(&and(&tf, &tg), mask), &format!("andAbstractLimit {}", what));
                // A zero limit may fail, but a result must still be right.
                if let Some(r) = ctx.dd.bdd_and_abstract_limit(f, g, cube, 0) {
                    ctx.check(r, &exist(&and(&tf, &tg), mask), &format!("andAbstractLimit0 {}", what));
                }
                ctx.dd.clear_error_code();
            }
            4 => {
                let x = rng.below(n);
                let r = ctx.dd.bdd_boolean_diff(f, x as i32).unwrap();
                ctx.check(r, &xor(&cof(&tf, x, true), &cof(&tf, x, false)), &format!("booleanDiff {}", what));
                // A variable that is not in the manager.
                let r = ctx.dd.bdd_boolean_diff(f, n as i32 + 3).unwrap();
                assert_eq!(r, ctx.dd.read_logic_zero());
            }
            5 => {
                let x = rng.below(n);
                let r = ctx.dd.bdd_var_is_dependent(f, ctx.vars[x]);
                let spec = is_zero(&and(&cof(&tf, x, true), &cof(&tf, x, false)));
                assert_eq!(r, spec as i32, "varIsDependent {}", what);
            }
            6 => {
                // Cofactor with respect to a cube with random phases.
                let phase: Vec<i32> = (0..n).map(|_| rng.below(2) as i32).collect();
                let vs: Vec<DdNode> = (0..n).filter(|i| mask >> i & 1 == 1).map(|i| ctx.vars[i]).collect();
                let ph: Vec<i32> = (0..n).filter(|i| mask >> i & 1 == 1).map(|i| phase[i]).collect();
                let lc = ctx.dd.bdd_compute_cube(&vs, Some(&ph), vs.len() as i32).unwrap();
                ctx.dd.ref_(lc);
                assert_eq!(ctx.dd.check_cube(lc), 1);
                let r = ctx.dd.cofactor(f, lc).unwrap();
                let fix = |a: usize| (0..n).fold(a, |a, i| if mask >> i & 1 == 1 { (a & !(1 << i)) | (phase[i] as usize) << i } else { a });
                let spec: Table = (0..1usize << n).map(|a| tf[fix(a)]).collect();
                ctx.check(r, &spec, &format!("cofactor {}", what));
                ctx.dd.recursive_deref(lc);
            }
            7 => {
                // CheckCube on random functions.
                let spec = {
                    let on: Vec<usize> = (0..1usize << n).filter(|&a| tg[a]).collect();
                    if on.is_empty() {
                        false
                    } else {
                        let fixed: Vec<usize> =
                            (0..n).filter(|&i| on.iter().all(|&a| a >> i & 1 == on[0] >> i & 1)).collect();
                        on.len() == 1 << (n - fixed.len())
                    }
                };
                assert_eq!(ctx.dd.check_cube(g), spec as i32, "checkCube {}", what);
            }
            8 => {
                let i = rng.below(n);
                let j = rng.below(n);
                let r = ctx.dd.vars_are_symmetric(f, i as i32, j as i32);
                let spec = (0..1usize << n).all(|a| tf[a] == tf[swap_bits(a, i, j)]);
                assert_eq!(r, spec as i32, "varsAreSymmetric({},{}) {}", i, j, what);
                // Out-of-range indices.
                let r = ctx.dd.vars_are_symmetric(f, i as i32, n as i32 + 1);
                assert_eq!(r, !depends(&tf, i) as i32, "varsAreSymmetric out of range {}", what);
            }
            9 => {
                let v = rng.below(n);
                let r = ctx.dd.bdd_compose(f, g, v as i32).unwrap();
                let spec: Table =
                    (0..1usize << n).map(|a| tf[(a & !(1 << v)) | (tg[a] as usize) << v]).collect();
                ctx.check(r, &spec, &format!("compose {}", what));
                assert!(ctx.dd.bdd_compose(f, g, n as i32).is_none());
                assert!(ctx.dd.bdd_compose(f, g, -1).is_none());
            }
            10 => {
                // Random permutation.
                let mut permut: Vec<i32> = (0..n as i32).collect();
                for i in (1..n).rev() {
                    let j = rng.below(i + 1);
                    permut.swap(i, j);
                }
                let r = ctx.dd.bdd_permute(f, &permut).unwrap();
                let spec: Table = (0..1usize << n)
                    .map(|a| tf[(0..n).fold(0, |b, i| b | (a >> permut[i] & 1) << i)])
                    .collect();
                ctx.check(r, &spec, &format!("permute {:?} {}", permut, what));
            }
            11 | 12 => {
                // SwapVariables / SetVarMap + VarMap on disjoint sets.
                let mut idx: Vec<usize> = (0..n).collect();
                for i in (1..n).rev() {
                    let j = rng.below(i + 1);
                    idx.swap(i, j);
                }
                let k = rng.below(n / 2 + 1);
                let x: Vec<DdNode> = idx[..k].iter().map(|&i| ctx.vars[i]).collect();
                let y: Vec<DdNode> = idx[k..2 * k].iter().map(|&i| ctx.vars[i]).collect();
                let mut perm: Vec<usize> = (0..n).collect();
                for i in 0..k {
                    perm[idx[i]] = idx[k + i];
                    perm[idx[k + i]] = idx[i];
                }
                let spec: Table =
                    (0..1usize << n).map(|a| tf[(0..n).fold(0, |b, i| b | (a >> perm[i] & 1) << i)]).collect();
                let r = if op == 11 {
                    ctx.dd.bdd_swap_variables(f, &x, &y, k as i32).unwrap()
                } else {
                    assert_eq!(ctx.dd.set_var_map(&x, &y, k as i32), 1);
                    ctx.dd.bdd_var_map(f).unwrap()
                };
                ctx.check(r, &spec, &format!("swap/varMap {}", what));
            }
            13 => {
                let mut idx: Vec<usize> = (0..n).collect();
                for i in (1..n).rev() {
                    let j = rng.below(i + 1);
                    idx.swap(i, j);
                }
                let x: Vec<DdNode> = idx.iter().map(|&i| ctx.vars[i]).collect();
                let mut perm: Vec<usize> = (0..n).collect();
                let mut i = 0;
                while i + 2 < n {
                    perm[idx[i]] = idx[i + 1];
                    perm[idx[i + 1]] = idx[i];
                    i += 3;
                }
                let spec: Table =
                    (0..1usize << n).map(|a| tf[(0..n).fold(0, |b, i| b | (a >> perm[i] & 1) << i)]).collect();
                let r = ctx.dd.bdd_adj_permute_x(f, &x, n as i32).unwrap();
                ctx.check(r, &spec, &format!("adjPermuteX {}", what));
            }
            14 => {
                // Vector compose: substitute random functions for a random
                // subset of variables, projections for the others.
                let mut tabs: Vec<Table> = Vec::new();
                let mut vect: Vec<DdNode> = Vec::new();
                for i in 0..n {
                    if mask >> i & 1 == 1 {
                        let t = random_table(&mut rng, n);
                        let b = ctx.build(&t);
                        tabs.push(t);
                        vect.push(b);
                    } else {
                        tabs.push(var_table(i, n));
                        vect.push(ctx.vars[i]);
                    }
                }
                let r = ctx.dd.bdd_vector_compose(f, &vect).unwrap();
                let spec: Table =
                    (0..1usize << n).map(|a| tf[(0..n).fold(0, |b, i| b | (tabs[i][a] as usize) << i)]).collect();
                ctx.check(r, &spec, &format!("vectorCompose {}", what));
                for i in 0..n {
                    if mask >> i & 1 == 1 {
                        ctx.dd.recursive_deref(vect[i]);
                    }
                }
            }
            15 => {
                let r = ctx.dd.bdd_constrain(f, g).unwrap();
                let spec = if is_zero(&tg) { vec![false; 1 << n] } else { constrain_spec(&ctx, &tf, &tg) };
                ctx.check(r, &spec, &format!("constrain {}", what));
            }
            16 => {
                let r = ctx.dd.bdd_restrict(f, g).unwrap();
                let tr = ctx.tt(r);
                assert_eq!(and(&tr, &tg), and(&tf, &tg), "restrict {}", what);
                assert!(ctx.dd.dag_size(r) <= ctx.dd.dag_size(f));
                ctx.check(r, &tr, &format!("restrict {}", what));
                let r = ctx.dd.bdd_li_compaction(f, g).unwrap();
                let tr = ctx.tt(r);
                assert_eq!(and(&tr, &tg), and(&tf, &tg), "LICompaction {}", what);
                assert!(ctx.dd.dag_size(r) <= ctx.dd.dag_size(f));
                ctx.check(r, &tr, &format!("LICompaction {}", what));
            }
            17 => {
                let r = ctx.dd.bdd_np_and(f, g).unwrap();
                let spec = np_and_spec(&ctx, &tf, &tg);
                ctx.check(r, &spec, &format!("NPAnd {}", what));
            }
            18 => {
                let l = and(&tf, &tg);
                let u = not(&and(&not(&tf), &not(&tg)));
                let hl = ctx.build(&l);
                let hu = ctx.build(&u);
                let r = ctx.dd.bdd_squeeze(hl, hu).unwrap();
                let tr = ctx.tt(r);
                assert!(leq(&l, &tr) && leq(&tr, &u), "squeeze {}", what);
                let sz = ctx.dd.dag_size(r);
                assert!(sz <= ctx.dd.dag_size(hl) && sz <= ctx.dd.dag_size(hu), "squeeze size {}", what);
                ctx.check(r, &tr, &format!("squeeze {}", what));
                let r = ctx.dd.bdd_interpolate(hl, hu).unwrap();
                let tr = ctx.tt(r);
                assert!(leq(&l, &tr) && leq(&tr, &u), "interpolate {}", what);
                assert_eq!(ctx.support(&tr) & !(ctx.support(&l) & ctx.support(&u)), 0, "interpolate support {}", what);
                ctx.check(r, &tr, &format!("interpolate {}", what));
                ctx.dd.recursive_deref(hl);
                ctx.dd.recursive_deref(hu);
            }
            19 => {
                let d = ctx.dd.bdd_constrain_decomp(f).unwrap();
                assert_eq!(d.len(), n);
                let mut prod = vec![true; 1 << n];
                for (i, &di) in d.iter().enumerate() {
                    let t = ctx.tt(di);
                    let s = ctx.support(&t);
                    for j in 0..n {
                        if s >> j & 1 == 1 {
                            // Component i is f_i @ (exists x_i f_i), where f_i
                            // only depends on the variables at or below x_i.
                            assert!(ctx.level(j) >= ctx.level(i), "constrainDecomp component support {}", what);
                        }
                    }
                    prod = and(&prod, &t);
                }
                // C returns all-one components for f = 0 (constant f is a
                // terminal case of cuddBddConstrainDecomp).
                let expect = if is_zero(&tf) { vec![true; 1 << n] } else { tf.clone() };
                assert_eq!(prod, expect, "constrainDecomp product {}", what);
                for di in d {
                    ctx.dd.recursive_deref(di);
                }
            }
            20 => {
                let v = ctx.dd.bdd_char_to_vect(f);
                if is_zero(&tf) {
                    assert!(v.is_none());
                } else {
                    let v = v.unwrap();
                    assert_eq!(v.len(), n);
                    let tabs: Vec<Table> = v.iter().map(|&x| ctx.tt(x)).collect();
                    for (i, t) in tabs.iter().enumerate() {
                        let s = ctx.support(t);
                        for j in 0..n {
                            if s >> j & 1 == 1 {
                                assert!(ctx.level(j) <= ctx.level(i), "charToVect component support {}", what);
                            }
                        }
                    }
                    let mut image = vec![false; 1 << n];
                    for a in 0..1usize << n {
                        let b = (0..n).fold(0, |b, i| b | (tabs[i][a] as usize) << i);
                        image[b] = true;
                        if tf[a] {
                            assert_eq!(b, a, "charToVect is not the identity on f {}", what);
                        }
                    }
                    assert_eq!(image, tf, "charToVect image {}", what);
                    for x in v {
                        ctx.dd.recursive_deref(x);
                    }
                }
            }
            _ => {
                // Error paths.
                if mask != 0 {
                    let i = mask.trailing_zeros() as usize;
                    let bad = ctx.vars[i].not();
                    assert!(ctx.dd.bdd_exist_abstract(f, bad).is_none());
                    assert_eq!(ctx.dd.read_error_code(), CuddErrorType::InvalidArg);
                    ctx.dd.clear_error_code();
                    assert!(ctx.dd.bdd_univ_abstract(f, bad).is_none());
                    assert!(ctx.dd.bdd_xor_exist_abstract(f, g, bad).is_none());
                    assert!(ctx.dd.bdd_exist_abstract_limit(f, bad, 100).is_none());
                    ctx.dd.clear_error_code();
                }
                let zero = ctx.dd.read_logic_zero();
                assert!(ctx.dd.cofactor(f, zero).is_none());
                assert_eq!(ctx.dd.read_error_code(), CuddErrorType::InvalidArg);
                ctx.dd.clear_error_code();
                // A non-cube restriction may be rejected (C: "Invalid
                // restriction 2"); if not rejected the result is unchecked.
                if let Some(r) = ctx.dd.cofactor(f, g) {
                    ctx.dd.ref_(r);
                    ctx.dd.recursive_deref(r);
                }
                ctx.dd.clear_error_code();
            }
        }
        ctx.dd.recursive_deref(cube);
        ctx.dd.recursive_deref(f);
        ctx.dd.recursive_deref(g);
        if step % 37 == 36 {
            ctx.dd.garbage_collect();
            assert_invariants(&mut ctx.dd);
        }
    }
    assert_invariants(&mut ctx.dd);
    ctx.assert_clean(&format!("n={} seed={}", n, seed));
}

#[test]
fn random5() {
    for seed in 1..=6 {
        random_battery(5, seed, 400, seed % 2 == 0);
    }
}

#[test]
fn random6() {
    for seed in 11..=14 {
        random_battery(6, seed, 300, seed % 2 == 1);
    }
}

#[test]
fn random8() {
    for seed in 21..=22 {
        random_battery(8, seed, 150, seed % 2 == 0);
    }
}

/* ----------------------------------------------------------------------- */
/* Specific regression tests for the functions that hung in the 2025 port   */
/* ----------------------------------------------------------------------- */

/// Constrain, restrict, AndAbstract and XorExistAbstract on structured
/// 5-variable inputs (adders, parities, majority, chains) in several
/// orders. Each call must terminate (the whole test runs in well under a
/// second) and satisfy the specification.
#[test]
fn hang_regression_5vars() {
    let n = 5;
    let funcs: Vec<(&str, Box<dyn Fn(usize) -> bool>)> = vec![
        ("parity", Box::new(|a: usize| a.count_ones() % 2 == 1)),
        ("majority", Box::new(|a: usize| a.count_ones() >= 3)),
        ("chain", Box::new(|a: usize| (a & 1 == 1 && a >> 1 & 1 == 1) || (a >> 2 & 1 == 1 && a >> 3 & 1 == 0) || a >> 4 & 1 == 1)),
        ("sum2", Box::new(|a: usize| ((a & 3) + (a >> 2 & 3) + (a >> 4)) & 2 == 2)),
        ("cmp", Box::new(|a: usize| (a & 3) > (a >> 2 & 3))),
        ("x0", Box::new(|a: usize| a & 1 == 1)),
        ("nx4", Box::new(|a: usize| a >> 4 & 1 == 0)),
        ("one", Box::new(|_| true)),
        ("zero", Box::new(|_| false)),
    ];
    for levels in [None, Some(vec![0, 0, 0, 0, 0]), Some(vec![0, 1, 0, 2, 1])] {
        let mut ctx = Ctx::new(n, levels.as_deref());
        let tabs: Vec<Table> = funcs.iter().map(|(_, f)| (0..1usize << n).map(f).collect()).collect();
        let hs: Vec<DdNode> = tabs.iter().map(|t| ctx.build(t)).collect();
        for (i, tf) in tabs.iter().enumerate() {
            for (j, tg) in tabs.iter().enumerate() {
                for neg in 0..4 {
                    let (f, tf) = if neg & 1 == 1 { (hs[i].not(), not(tf)) } else { (hs[i], tf.clone()) };
                    let (g, tg) = if neg & 2 == 2 { (hs[j].not(), not(tg)) } else { (hs[j], tg.clone()) };
                    let what = format!("{} {} neg={}", funcs[i].0, funcs[j].0, neg);
                    let r = ctx.dd.bdd_constrain(f, g).unwrap();
                    let spec = if is_zero(&tg) { vec![false; 1 << n] } else { constrain_spec(&ctx, &tf, &tg) };
                    ctx.check(r, &spec, &format!("constrain {}", what));
                    let r = ctx.dd.bdd_restrict(f, g).unwrap();
                    let tr = ctx.tt(r);
                    assert_eq!(and(&tr, &tg), and(&tf, &tg), "restrict {}", what);
                    ctx.check(r, &tr, &format!("restrict {}", what));
                    for mask in [0usize, 1, 5, 10, 31, 16] {
                        let cube = ctx.positive_cube(mask);
                        let r = ctx.dd.bdd_and_abstract(f, g, cube).unwrap();
                        ctx.check(r, &exist(&and(&tf, &tg), mask), &format!("andAbstract {} {}", what, mask));
                        let r = ctx.dd.bdd_xor_exist_abstract(f, g, cube).unwrap();
                        ctx.check(r, &exist(&xor(&tf, &tg), mask), &format!("xorExistAbstract {} {}", what, mask));
                        ctx.dd.recursive_deref(cube);
                    }
                }
            }
        }
        for h in hs {
            ctx.dd.recursive_deref(h);
        }
        ctx.assert_clean("hang_regression_5vars");
    }
}

/// Constrain properties listed in the C documentation, plus the image
/// restriction property Img(F, c) = Img(F @ c) for a vector F (without
/// reordering), on random 5-variable inputs. (Results are referenced at
/// once, as C callers must do: a cache hit on an unreferenced, never-dead
/// result would corrupt the dead count in C as well.)
#[test]
fn constrain_doc_properties() {
    let n = 5;
    let mut rng = Rng(0xC0FFEE);
    let mut ctx = Ctx::new(n, None);
    let one = ctx.dd.read_one();
    let zero = one.not();
    fn con(ctx: &mut Ctx, f: DdNode, c: DdNode) -> DdNode {
        let r = ctx.dd.bdd_constrain(f, c).unwrap();
        ctx.dd.ref_(r);
        ctx.dd.recursive_deref(r); // r stays valid (no GC in between)
        r
    }
    for step in 0..200 {
        let tf = random_table(&mut rng, n);
        let tc = random_table(&mut rng, n);
        let f = ctx.build(&tf);
        let c = ctx.build(&tc);
        assert_eq!(con(&mut ctx, f, zero), zero, "f @ 0 = 0");
        assert_eq!(con(&mut ctx, f, one), f, "f @ 1 = f");
        assert_eq!(con(&mut ctx, zero, c), zero, "0 @ c = 0");
        assert_eq!(con(&mut ctx, one, c), one, "1 @ c = 1");
        if !is_zero(&tf) {
            assert_eq!(con(&mut ctx, f, f), one, "f @ f = 1");
        }
        assert_eq!(con(&mut ctx, f, f.not()), zero, "f @ f' = 0");
        if !is_zero(&tc) {
            let r = con(&mut ctx, f, c);
            let rn = con(&mut ctx, f.not(), c);
            assert_eq!(rn, r.not(), "(f' @ c) = (f @ c)' at step {}", step);
            // Image restriction for F = (f, g, h): the image of F over c
            // equals the image of F @ c over all points.
            let th = random_table(&mut rng, n);
            let tg = random_table(&mut rng, n);
            let g = ctx.build(&tg);
            let h = ctx.build(&th);
            let fs = [f, g, h];
            let ts = [&tf, &tg, &th];
            let mut img_c = [false; 8];
            for a in 0..1usize << n {
                if tc[a] {
                    img_c[(0..3).fold(0, |m, k| m | (ts[k][a] as usize) << k)] = true;
                }
            }
            let rs: Vec<Table> = fs
                .iter()
                .map(|&x| {
                    let r = con(&mut ctx, x, c);
                    ctx.tt(r)
                })
                .collect();
            let mut img_r = [false; 8];
            for a in 0..1usize << n {
                img_r[(0..3).fold(0, |m, k| m | (rs[k][a] as usize) << k)] = true;
            }
            assert_eq!(img_c, img_r, "image restriction at step {}", step);
            ctx.dd.recursive_deref(g);
            ctx.dd.recursive_deref(h);
        }
        ctx.dd.recursive_deref(f);
        ctx.dd.recursive_deref(c);
    }
    ctx.assert_clean("constrain_doc_properties");
}

/// `Cudd_bddVarMap` without a registered map returns NULL; re-registering a
/// map clears the cache and takes effect.
#[test]
fn var_map_registration() {
    let mut ctx = Ctx::new(4, None);
    let (a, b, c, d) = (ctx.vars[0], ctx.vars[1], ctx.vars[2], ctx.vars[3]);
    fn keep(ctx: &mut Ctx, r: Option<DdNode>) -> DdNode {
        let r = r.unwrap();
        ctx.dd.ref_(r);
        r
    }
    let f = ctx.dd.bdd_and(a, c.not());
    let f = keep(&mut ctx, f);
    assert!(ctx.dd.bdd_var_map(f).is_none());
    assert_eq!(ctx.dd.set_var_map(&[a], &[b], 1), 1);
    let r1 = ctx.dd.bdd_var_map(f);
    let r1 = keep(&mut ctx, r1);
    let e1 = ctx.dd.bdd_and(b, c.not());
    let e1 = keep(&mut ctx, e1);
    assert_eq!(r1, e1);
    assert_eq!(ctx.dd.set_var_map(&[c], &[d], 1), 1);
    let r2 = ctx.dd.bdd_var_map(f);
    let r2 = keep(&mut ctx, r2);
    let e2 = ctx.dd.bdd_and(a, d.not());
    let e2 = keep(&mut ctx, e2);
    assert_eq!(r2, e2);
    // New variables map to themselves.
    let v4 = ctx.dd.bdd_new_var().unwrap();
    let g = ctx.dd.bdd_and(f, v4);
    let g = keep(&mut ctx, g);
    let r3 = ctx.dd.bdd_var_map(g);
    let r3 = keep(&mut ctx, r3);
    let e3 = ctx.dd.bdd_and(e2, v4);
    let e3 = keep(&mut ctx, e3);
    assert_eq!(r3, e3);
    for x in [f, r1, e1, r2, e2, g, r3, e3] {
        ctx.dd.recursive_deref(x);
    }
    assert_invariants(&mut ctx.dd);
    // (Cudd_ReadNodeCount does not count the isolated projection function v4.)
    ctx.assert_clean("var_map_registration");
}

/// Port of `testXor` from testcudd.c: builds the boolean difference with
/// respect to the middle variable in three ways (ITE of the cofactors, XOR
/// of the cofactors, `Cudd_bddBooleanDiff`) and checks that the results are
/// the same node. Applied to random functions of 7 variables.
#[test]
fn testcudd_test_xor() {
    fn test_xor(dd: &mut DdManager, f: DdNode, nvars: i32) -> i32 {
        /* Extract cofactors w.r.t. mid variable. */
        let x = nvars / 2;
        let vx = dd.read_vars(x).unwrap();
        let Some(f1) = dd.cofactor(f, vx) else { return 0 };
        dd.ref_(f1);
        let Some(f0) = dd.cofactor(f, vx.not()) else {
            dd.recursive_deref(f1);
            return 0;
        };
        dd.ref_(f0);
        /* Compute XOR of cofactors with ITE. */
        let Some(res1) = dd.bdd_ite(f1, f0.not(), f0) else { return 0 };
        dd.ref_(res1);
        /* Compute XOR of cofactors with XOR. */
        let Some(res2) = dd.bdd_xor(f1, f0) else {
            dd.recursive_deref(res1);
            return 0;
        };
        dd.ref_(res2);
        if res1 != res2 {
            dd.recursive_deref(res1);
            dd.recursive_deref(res2);
            return 0;
        }
        dd.recursive_deref(res1);
        dd.recursive_deref(f1);
        dd.recursive_deref(f0);
        /* Compute boolean difference directly. */
        let Some(res1) = dd.bdd_boolean_diff(f, x) else {
            dd.recursive_deref(res2);
            return 0;
        };
        dd.ref_(res1);
        let ok = (res1 == res2) as i32;
        dd.recursive_deref(res1);
        dd.recursive_deref(res2);
        ok
    }
    let n = 7;
    let mut rng = Rng(77);
    let mut ctx = Ctx::new(n, None);
    for _ in 0..200 {
        let t = random_table(&mut rng, n);
        let f = ctx.build(&t);
        assert_eq!(test_xor(&mut ctx.dd, f, n as i32), 1);
        assert_eq!(test_xor(&mut ctx.dd, f.not(), n as i32), 1);
        ctx.dd.recursive_deref(f);
    }
    ctx.assert_clean("testcudd_test_xor");
}

/// The `Limit` variants return NULL with `CUDD_TOO_MANY_NODES` when the
/// result needs more new nodes than allowed (C checks `maxLive` when a new
/// block of nodes is allocated), and succeed with a large limit.
#[test]
fn limit_variants_fail_and_recover() {
    let n = 14;
    let mut rng = Rng(4242);
    let mut ctx = Ctx::new(n, None);
    let tf: Table = (0..1usize << n).map(|_| rng.below(2) == 0).collect();
    let tg: Table = (0..1usize << n).map(|_| rng.below(2) == 0).collect();
    let f = ctx.build(&tf);
    let g = ctx.build(&tg);
    let cube = ctx.positive_cube(1 << 13);
    let mut failures = 0;
    for _ in 0..2 {
        match ctx.dd.bdd_and_abstract_limit(f, g, cube, 0) {
            None => {
                assert_eq!(ctx.dd.read_error_code(), CuddErrorType::TooManyNodes);
                failures += 1;
            }
            Some(r) => ctx.check(r, &exist(&and(&tf, &tg), 1 << 13), "andAbstractLimit 0"),
        }
        ctx.dd.clear_error_code();
        let h = ctx.dd.bdd_xor(f, g).unwrap();
        ctx.dd.ref_(h);
        match ctx.dd.bdd_exist_abstract_limit(h, cube, 0) {
            None => {
                assert_eq!(ctx.dd.read_error_code(), CuddErrorType::TooManyNodes);
                failures += 1;
            }
            Some(r) => ctx.check(r, &exist(&xor(&tf, &tg), 1 << 13), "existAbstractLimit 0"),
        }
        ctx.dd.clear_error_code();
        ctx.dd.recursive_deref(h);
    }
    assert!(failures > 0, "the node limit was never hit");
    let r = ctx.dd.bdd_and_abstract_limit(f, g, cube, 1 << 30).unwrap();
    ctx.check(r, &exist(&and(&tf, &tg), 1 << 13), "andAbstractLimit large");
    for x in [f, g, cube] {
        ctx.dd.recursive_deref(x);
    }
    ctx.assert_clean("limit_variants_fail_and_recover");
}
