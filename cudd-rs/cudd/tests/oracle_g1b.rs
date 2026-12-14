//! Oracle tests for work package G1b (BDD analysis and utility functions:
//! cuddSat.c rest, cuddLiteral.c, cuddEssent.c, cuddClip.c, cuddPriority.c,
//! cuddSign.c, cuddSolve.c, cuddBddCorr.c and the G1-bdd part of
//! cuddUtil.c).
//!
//! Every function is checked against its specification by brute force on
//! all assignments of a few variables; the manager invariants are asserted
//! after each test.

mod common;

use common::*;
use cudd::cudd::util_g1::LongDouble;
use cudd::{DdManager, DdNode};

type Table = Vec<bool>;

fn new_manager(n: usize) -> (DdManager, Vec<DdNode>) {
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let vars: Vec<DdNode> = (0..n).map(|_| dd.bdd_new_var().unwrap()).collect();
    (dd, vars)
}

/// Releases the given references, then checks the manager invariants and
/// that no node other than the projection functions is still referenced.
fn finish(dd: &mut DdManager, refs: Vec<DdNode>) {
    for f in refs {
        dd.recursive_deref(f);
    }
    assert_invariants(dd);
    assert_eq!(dd.check_zero_ref(), 0, "leaked references");
}

/// Builds the BDD of a truth table over `vars` (bit i of the row index is
/// the value of `vars[i]`). The result is referenced.
fn from_table(dd: &mut DdManager, vars: &[DdNode], t: &[bool]) -> DdNode {
    fn rec(dd: &mut DdManager, vars: &[DdNode], t: &[bool], k: usize, base: usize) -> DdNode {
        if k == 0 {
            let f = if t[base] { dd.read_one() } else { dd.read_logic_zero() };
            dd.ref_(f);
            return f;
        }
        let v = k - 1;
        let lo = rec(dd, vars, t, v, base);
        let hi = rec(dd, vars, t, v, base | (1 << v));
        let r = dd.bdd_ite(vars[v], hi, lo).unwrap();
        dd.ref_(r);
        dd.recursive_deref(lo);
        dd.recursive_deref(hi);
        r
    }
    assert_eq!(t.len(), 1 << vars.len());
    rec(dd, vars, t, vars.len(), 0)
}

/// Canonicity: rebuilding f from its truth table over `vars` must give the
/// same handle (DESIGN §5.3).
fn canon(dd: &mut DdManager, vars: &[DdNode], f: DdNode) {
    let t = truth_table(dd, f, vars.len());
    let g = from_table(dd, vars, &t);
    assert_eq!(g, f, "canonicity violated");
    dd.recursive_deref(g);
}

fn random_table(rng: &mut Rng, n: usize, density: usize) -> Table {
    (0..1usize << n).map(|_| rng.below(100) < density).collect()
}

/// Truth table of a cube given as a cube array (0, 1, 2).
fn cube_array_table(cube: &[i32], n: usize) -> Table {
    (0..1usize << n)
        .map(|a| (0..n).all(|i| cube[i] == 2 || cube[i] == ((a >> i) & 1) as i32))
        .collect()
}

fn leq(a: &Table, b: &Table) -> bool {
    a.iter().zip(b).all(|(&x, &y)| !x || y)
}

fn count(t: &Table) -> usize {
    t.iter().filter(|&&x| x).count()
}

/// Paths of a BDD as cube arrays (`Cudd_ForeachCube`).
fn cubes(dd: &DdManager, f: DdNode, n: usize) -> Vec<Vec<i32>> {
    let mut res = Vec::new();
    if let Some(mut gen) = dd.first_cube(f) {
        while gen.is_gen_empty() == 0 {
            res.push(gen.cube()[..n].to_vec());
            dd.next_cube(&mut gen);
        }
        dd_gen_free(gen);
    }
    res
}

fn dd_gen_free(_gen: cudd::DdGen) {}

/// Is the cube array an implicant of t?
fn is_implicant(cube: &[i32], t: &Table, n: usize) -> bool {
    leq(&cube_array_table(cube, n), t)
}

/// Is the cube array a prime implicant of t?
fn is_prime(cube: &[i32], t: &Table, n: usize) -> bool {
    if !is_implicant(cube, t, n) {
        return false;
    }
    (0..n).all(|i| {
        if cube[i] == 2 {
            return true;
        }
        let mut c = cube.to_vec();
        c[i] = 2;
        !is_implicant(&c, t, n)
    })
}

/// All cube arrays over n variables.
fn all_cube_arrays(n: usize) -> Vec<Vec<i32>> {
    let mut res = vec![vec![]];
    for _ in 0..n {
        let mut next = Vec::new();
        for c in res {
            for v in 0..3 {
                let mut d = c.clone();
                d.push(v);
                next.push(d);
            }
        }
        res = next;
    }
    res
}

fn cube_array_of(dd: &DdManager, f: DdNode, size: usize) -> Vec<i32> {
    let mut a = vec![0i32; size];
    assert_eq!(dd.bdd_to_cube_array(f, &mut a), 1, "not a cube");
    a
}

/// Builds the cube of a cube array (2 = absent); the result is referenced.
fn cube_of(dd: &mut DdManager, vars: &[DdNode], c: &[i32]) -> DdNode {
    let mut r = dd.read_one();
    dd.ref_(r);
    for i in (0..c.len()).rev() {
        if c[i] == 2 {
            continue;
        }
        let s = dd.bdd_and(r, vars[i].not_cond(c[i] == 0)).unwrap();
        dd.ref_(s);
        dd.recursive_deref(r);
        r = s;
    }
    r
}

#[test]
fn shortest_path_and_length() {
    const N: usize = 6;
    let (mut dd, vars) = new_manager(N);
    let mut rng = Rng(0x1234_5678_9abc);
    for round in 0..60 {
        let t = random_table(&mut rng, N, 10 + round % 70);
        let f = from_table(&mut dd, &vars, &t);
        let weight: Vec<i32> = (0..N).map(|_| 1 + rng.below(5) as i32).collect();
        for w in [None, Some(&weight[..])] {
            let mut support = vec![7i32; N];
            let (p, len) = dd.shortest_path(f, w, Some(&mut support));
            let p = p.unwrap();
            dd.ref_(p);
            canon(&mut dd, &vars, p);
            let slen = dd.shortest_length(f, w);
            if count(&t) == 0 {
                assert_eq!(p, dd.read_logic_zero());
                assert_eq!(len, cudd::cudd::sat_g1::DD_BIGGY);
                assert_eq!(slen, cudd::cudd::sat_g1::DD_BIGGY);
            } else {
                let paths = cubes(&dd, f, N);
                let wt = |c: &Vec<i32>| -> i32 {
                    (0..N).filter(|&i| c[i] == 1).map(|i| w.map_or(1, |w| w[i])).sum()
                };
                let best = paths.iter().map(wt).min().unwrap();
                assert_eq!(len, best, "shortest path length");
                assert_eq!(slen, best, "shortest length");
                let pc = cube_array_of(&dd, p, N);
                assert!(is_implicant(&pc, &t, N), "shortest path is not an implicant");
                assert_eq!(wt(&pc), best, "shortest path cube weight");
                assert!(paths.contains(&pc), "shortest path is a path of f");
            }
            let supp = dd.support_index(f);
            assert_eq!(support, supp[..N].to_vec(), "support of f");
            dd.recursive_deref(p);
        }
        /* Largest cube: shortest path with unit THEN and ELSE arcs. */
        let (c, len) = dd.largest_cube(f);
        let c = c.unwrap();
        dd.ref_(c);
        canon(&mut dd, &vars, c);
        if count(&t) == 0 {
            assert_eq!(c, dd.read_logic_zero());
            assert_eq!(len, cudd::cudd::sat_g1::DD_BIGGY);
        } else {
            let paths = cubes(&dd, f, N);
            let best = paths.iter().map(|c| c.iter().filter(|&&x| x != 2).count() as i32).min().unwrap();
            let cc = cube_array_of(&dd, c, N);
            assert_eq!(len, best, "largest cube length");
            assert_eq!(cc.iter().filter(|&&x| x != 2).count() as i32, best);
            assert!(paths.contains(&cc));
        }
        dd.recursive_deref(c);
        dd.recursive_deref(f);
    }
    finish(&mut dd, vec![]);
}

#[test]
fn unateness_equiv_dc_leq_unless() {
    const N: usize = 5;
    let (mut dd, vars) = new_manager(N);
    let mut rng = Rng(0xfeed_beef);
    let one = dd.read_one();
    let zero = dd.read_logic_zero();
    for round in 0..80 {
        let t = if round % 4 == 0 {
            /* Monotone (positive unate) function. */
            let mut t = vec![false; 1 << N];
            for a in 0..1usize << N {
                t[a] = rng.below(100) < 30 || (0..N).any(|i| (a >> i) & 1 == 1 && t[a & !(1 << i)]);
            }
            t
        } else {
            random_table(&mut rng, N, 50)
        };
        let f = from_table(&mut dd, &vars, &t);
        for i in 0..N {
            let dec = (0..1usize << N).all(|a| a >> i & 1 == 1 || !t[a | 1 << i] || t[a]);
            let inc = (0..1usize << N).all(|a| a >> i & 1 == 1 || !t[a] || t[a | 1 << i]);
            let rd = dd.decreasing(f, i as i32).unwrap();
            let ri = dd.increasing(f, i as i32).unwrap();
            assert_eq!(rd, if dec { one } else { zero }, "Decreasing var {}", i);
            assert_eq!(ri, if inc { one } else { zero }, "Increasing var {}", i);
        }
        let tg = random_table(&mut rng, N, 50);
        let td = random_table(&mut rng, N, 30 + round % 50);
        /* Make g agree with f outside d half of the time. */
        let tg: Table = if round % 2 == 0 {
            (0..1 << N).map(|a| if td[a] { tg[a] } else { t[a] }).collect()
        } else {
            tg
        };
        let g = from_table(&mut dd, &vars, &tg);
        let d = from_table(&mut dd, &vars, &td);
        let equiv = (0..1 << N).all(|a| td[a] || t[a] == tg[a]);
        assert_eq!(dd.equiv_dc(f, g, d), equiv as i32, "EquivDC");
        let lu = (0..1 << N).all(|a| !t[a] || tg[a] || td[a]);
        assert_eq!(dd.bdd_leq_unless(f, g, d), lu as i32, "bddLeqUnless");
        /* Also with complemented arguments. */
        let lu2 = (0..1 << N).all(|a| t[a] || !tg[a] || !td[a]);
        assert_eq!(dd.bdd_leq_unless(f.not(), g.not(), d.not()), lu2 as i32, "bddLeqUnless (compl)");
        for x in [f, g, d] {
            dd.recursive_deref(x);
        }
    }
    finish(&mut dd, vec![]);
}

#[test]
fn equal_sup_norm_on_adds() {
    let (mut dd, _vars) = new_manager(3);
    let a = dd.add_const(1.0).unwrap();
    dd.ref_(a);
    let b = dd.add_const(1.05).unwrap();
    dd.ref_(b);
    let x = dd.add_ith_var(1).unwrap();
    dd.ref_(x);
    let old = dd.set_stdout(Box::new(std::io::sink()));
    assert_eq!(dd.equal_sup_norm(a, b, 0.1, 0), 1);
    assert_eq!(dd.equal_sup_norm(a, b, 0.01, 1), 0);
    assert_eq!(dd.equal_sup_norm(x, x, 0.0, 0), 1);
    assert_eq!(dd.equal_sup_norm(x, a, 0.5, 0), 0);
    dd.set_stdout(old);
    finish(&mut dd, vec![a, b, x]);
}

#[test]
fn make_prime_expand_and_unate_prime() {
    const N: usize = 5;
    let (mut dd, vars) = new_manager(N);
    let mut rng = Rng(0x5151_7777);
    let all = all_cube_arrays(N);
    for round in 0..40 {
        let t = random_table(&mut rng, N, 30 + round);
        let f = from_table(&mut dd, &vars, &t);
        if count(&t) > 0 {
            /* MakePrime of each minterm-ish path cube. */
            for c in cubes(&dd, f, N).into_iter().take(4) {
                let cube = cube_of(&mut dd, &vars, &c);
                let p = dd.bdd_make_prime(cube, f).unwrap();
                dd.ref_(p);
                canon(&mut dd, &vars, p);
                let pc = cube_array_of(&dd, p, N);
                assert!(is_prime(&pc, &t, N), "MakePrime result is not a prime");
                assert_eq!(dd.bdd_leq(cube, p), 1, "prime does not contain the cube");
                dd.recursive_deref(p);

                /* MaximallyExpand(lb=cube, ub, f) with ub a cube containing
                ** lb: disjunction of the primes of (f and ub) containing
                ** lb. */
                let ubc: Vec<i32> = c.iter().map(|&x| if x != 2 && rng.below(3) == 0 { x } else { 2 }).collect();
                let ub = cube_of(&mut dd, &vars, &ubc);
                let tfu: Table = t.iter().zip(cube_array_table(&ubc, N)).map(|(&a, b)| a && b).collect();
                let me = dd.bdd_maximally_expand(cube, ub, f).unwrap();
                dd.ref_(me);
                canon(&mut dd, &vars, me);
                let ccube = cube_array_table(&c, N);
                let mut expect = vec![false; 1 << N];
                for q in all.iter() {
                    if is_prime(q, &tfu, N) && leq(&ccube, &cube_array_table(q, N)) {
                        for (e, x) in expect.iter_mut().zip(cube_array_table(q, N)) {
                            *e |= x;
                        }
                    }
                }
                assert_eq!(truth_table(&dd, me, N), expect, "MaximallyExpand");
                dd.recursive_deref(me);
                dd.recursive_deref(ub);
                dd.recursive_deref(cube);
            }
        }
        dd.recursive_deref(f);
    }
    /* LargestPrimeUnate on unate functions with random polarity. */
    for _ in 0..40 {
        let pol: Vec<i32> = (0..N).map(|_| rng.below(2) as i32).collect();
        let mut t = vec![false; 1 << N];
        for b in 0..1usize << N {
            t[b] = rng.below(100) < 20 || (0..N).any(|i| (b >> i) & 1 == 1 && t[b & !(1 << i)]);
        }
        /* Map: polarity 0 means negative unate in variable i. */
        let t: Table = (0..1usize << N)
            .map(|a| {
                let b = (0..N).fold(0, |acc, i| acc | ((((a >> i) & 1) as i32 ^ (1 - pol[i])) as usize) << i);
                t[b]
            })
            .collect();
        let f = from_table(&mut dd, &vars, &t);
        let phase = dd.bdd_compute_cube(&vars, Some(&pol), N as i32).unwrap();
        dd.ref_(phase);
        let p = dd.bdd_largest_prime_unate(f, phase).unwrap();
        dd.ref_(p);
        canon(&mut dd, &vars, p);
        if count(&t) == 0 {
            assert_eq!(p, dd.read_logic_zero());
        } else {
            let pc = cube_array_of(&dd, p, N);
            assert!(is_prime(&pc, &t, N), "LargestPrimeUnate is not a prime");
            let best = all
                .iter()
                .filter(|q| is_prime(q, &t, N))
                .map(|q| q.iter().filter(|&&x| x != 2).count())
                .min()
                .unwrap();
            assert_eq!(pc.iter().filter(|&&x| x != 2).count(), best, "LargestPrimeUnate is not largest");
        }
        for x in [p, phase, f] {
            dd.recursive_deref(x);
        }
    }
    finish(&mut dd, vec![]);
}

#[test]
fn literal_set_intersection() {
    const N: usize = 6;
    let (mut dd, vars) = new_manager(N);
    let mut rng = Rng(0xabcdef);
    for _ in 0..100 {
        let c1: Vec<i32> = (0..N).map(|_| rng.below(3) as i32).collect();
        let c2: Vec<i32> = (0..N).map(|_| rng.below(3) as i32).collect();
        let f = dd.bdd_compute_cube(&vars, Some(&c1), N as i32).unwrap();
        dd.ref_(f);
        let g = dd.bdd_compute_cube(&vars, Some(&c2), N as i32).unwrap();
        dd.ref_(g);
        /* bdd_compute_cube treats phase 2 as positive; build real cubes. */
        let mk = |dd: &mut DdManager, c: &[i32]| -> DdNode {
            let mut r = dd.read_one();
            dd.ref_(r);
            for i in (0..N).rev() {
                if c[i] == 2 {
                    continue;
                }
                let l = vars[i].not_cond(c[i] == 0);
                let s = dd.bdd_and(r, l).unwrap();
                dd.ref_(s);
                dd.recursive_deref(r);
                r = s;
            }
            r
        };
        dd.recursive_deref(f);
        dd.recursive_deref(g);
        let f = mk(&mut dd, &c1);
        let g = mk(&mut dd, &c2);
        let r = dd.bdd_literal_set_intersection(f, g).unwrap();
        dd.ref_(r);
        canon(&mut dd, &vars, r);
        let rc = cube_array_of(&dd, r, N);
        let expect: Vec<i32> = (0..N).map(|i| if c1[i] == c2[i] { c1[i] } else { 2 }).collect();
        assert_eq!(rc, expect);
        for x in [r, f, g] {
            dd.recursive_deref(x);
        }
    }
    finish(&mut dd, vec![]);
}

/// Checks FindEssential, bddIsVarEssential and FindTwoLiteralClauses on the
/// functions of a manager whose variables are `vars` (indices 0..n).
///
/// Completeness of the two-literal clauses (every implied clause with at
/// most two literals over the support follows from the returned ones) is
/// only checked when `complete` is set: the C algorithm merges clause lists
/// sorted by variable index and assumes that index order and level order
/// agree.
fn check_essential(dd: &mut DdManager, vars: &[DdNode], rng: &mut Rng, rounds: usize, complete: bool) {
    let n = vars.len();
    for round in 0..rounds {
        let mut t = random_table(rng, n, 40 + round % 60);
        /* Force some essential literals and some two-literal clauses. */
        let i = rng.below(n);
        let j = rng.below(n);
        let pi = rng.below(2);
        let pj = rng.below(2);
        for (a, x) in t.iter_mut().enumerate() {
            if round % 3 == 0 && (a >> i) & 1 != pi {
                *x = false;
            }
            if round % 3 == 1 && (a >> i) & 1 != pi && (a >> j) & 1 != pj {
                *x = false;
            }
        }
        let f = from_table(dd, vars, &t);
        /* Essential literals. */
        let e = dd.find_essential(f).unwrap();
        dd.ref_(e);
        canon(dd, vars, e);
        let ec = cube_array_of(dd, e, n);
        for v in 0..n {
            let pos = (0..1usize << n).all(|a| !t[a] || (a >> v) & 1 == 1);
            let neg = (0..1usize << n).all(|a| !t[a] || (a >> v) & 1 == 0);
            let expect = if count(&t) == 0 {
                2
            } else if pos {
                1
            } else if neg {
                0
            } else {
                2
            };
            assert_eq!(ec[v], expect, "FindEssential var {}", v);
            assert_eq!(dd.bdd_is_var_essential(f, v as i32, 1), pos as i32, "IsVarEssential +{}", v);
            assert_eq!(dd.bdd_is_var_essential(f, v as i32, 0), neg as i32, "IsVarEssential -{}", v);
        }
        dd.recursive_deref(e);

        /* Two-literal clauses: sound and complete (w.r.t. implication). */
        let tlc = dd.find_two_literal_clauses(f).unwrap();
        let lit = |v: u32, ph: i32, a: usize| -> bool {
            if v == cudd::CUDD_MAXINDEX {
                return false;
            }
            ((a >> v) & 1 == 1) != (ph == 1)
        };
        let mut conj = vec![true; 1 << n];
        let mut k = 0;
        while let Some((v1, v2, p1, p2)) = tlc.read_ith_clause(k) {
            assert!((v1 as usize) < n);
            assert!(v2 == cudd::CUDD_MAXINDEX || (v2 as usize) < n);
            let clause: Table = (0..1usize << n).map(|a| lit(v1, p1, a) || lit(v2, p2, a)).collect();
            assert!(leq(&t, &clause), "clause {} not implied by f", k);
            for (c, x) in conj.iter_mut().zip(clause) {
                *c &= x;
            }
            k += 1;
        }
        assert_eq!(k as u32, tlc.count());
        assert!(tlc.read_ith_clause(k).is_none());
        let supp = dd.support_index(f);
        if complete && count(&t) > 0 {
            for v1 in 0..n {
                for v2 in v1..n {
                    if supp[v1] == 0 || supp[v2] == 0 {
                        continue;
                    }
                    for p1 in 0..2 {
                        for p2 in 0..2 {
                            let clause: Table = (0..1usize << n)
                                .map(|a| lit(v1 as u32, p1, a) || lit(v2 as u32, p2, a))
                                .collect();
                            if leq(&t, &clause) {
                                assert!(
                                    leq(&conj, &clause),
                                    "implied clause ({}{} | {}{}) not covered",
                                    p1,
                                    v1,
                                    p2,
                                    v2
                                );
                            }
                        }
                    }
                }
            }
        }
        tlc.tlc_info_free();
        let mut buf: Vec<u8> = Vec::new();
        assert_eq!(dd.print_two_literal_clauses(f, None, Some(&mut buf)), 1);
        let lines = String::from_utf8(buf).unwrap().lines().count();
        assert_eq!(lines as i32, k);
        dd.recursive_deref(f);
    }
}

#[test]
fn essential_and_two_literal_clauses() {
    let (mut dd, vars) = new_manager(6);
    let mut rng = Rng(0x2222_3333);
    check_essential(&mut dd, &vars, &mut rng, 150, true);
    finish(&mut dd, vec![]);
}

#[test]
fn essential_and_two_literal_clauses_permuted_order() {
    /* Non-identity variable order: variable i is created at level 0, so
    ** the order is the reverse of the index order. */
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let vars: Vec<DdNode> = (0..6).map(|_| dd.bdd_new_var_at_level(0).unwrap()).collect();
    assert_eq!(dd.read_perm(0), 5);
    let mut rng = Rng(0x4444_5555);
    check_essential(&mut dd, &vars, &mut rng, 150, false);
    finish(&mut dd, vec![]);
}

#[test]
fn clipping_and() {
    const N: usize = 7;
    let (mut dd, vars) = new_manager(N);
    let mut rng = Rng(0x7777_1111);
    for round in 0..80 {
        let tf = random_table(&mut rng, N, 40 + round % 40);
        let tg = random_table(&mut rng, N, 40 + round % 30);
        let f = from_table(&mut dd, &vars, &tf);
        let g = from_table(&mut dd, &vars, &tg);
        let fg: Table = tf.iter().zip(&tg).map(|(&a, &b)| a && b).collect();
        /* Cube of a random subset of variables. */
        let qv: Vec<usize> = (0..N).filter(|_| rng.below(2) == 1).collect();
        let mut cube = dd.read_one();
        dd.ref_(cube);
        for &i in qv.iter().rev() {
            let c = dd.bdd_and(vars[i], cube).unwrap();
            dd.ref_(c);
            dd.recursive_deref(cube);
            cube = c;
        }
        let ex: Table = (0..1usize << N)
            .map(|a| {
                let mask = qv.iter().fold(0usize, |m, &i| m | 1 << i);
                (0..1usize << N).filter(|b| b & !mask == 0).any(|b| fg[(a & !mask) | b])
            })
            .collect();
        for depth in [0, 1, 2, 3, 100] {
            for dir in [0, 1] {
                // V-gaps: every call must leave the reference counts as it
                // found them (a missing deref in the recursion is a leak).
                let z0 = dd.check_zero_ref();
                let r = dd.bdd_clipping_and(f, g, depth, dir).unwrap();
                dd.ref_(r);
                canon(&mut dd, &vars, r);
                let tr = truth_table(&dd, r, N);
                if dir == 1 {
                    assert!(leq(&fg, &tr), "ClippingAnd over-approximation");
                } else {
                    assert!(leq(&tr, &fg), "ClippingAnd under-approximation");
                }
                if depth == 100 {
                    assert_eq!(tr, fg, "ClippingAnd exact at large depth");
                }
                dd.recursive_deref(r);
                assert_eq!(dd.check_zero_ref(), z0, "ClippingAnd leaks references");
                let r = dd.bdd_clipping_and_abstract(f, g, cube, depth, dir).unwrap();
                dd.ref_(r);
                canon(&mut dd, &vars, r);
                let tr = truth_table(&dd, r, N);
                if dir == 1 {
                    assert!(leq(&ex, &tr), "ClippingAndAbstract over-approximation");
                } else {
                    assert!(leq(&tr, &ex), "ClippingAndAbstract under-approximation");
                }
                if depth == 100 {
                    assert_eq!(tr, ex, "ClippingAndAbstract exact at large depth");
                }
                dd.recursive_deref(r);
                assert_eq!(dd.check_zero_ref(), z0, "ClippingAndAbstract leaks references");
            }
        }
        for x in [f, g, cube] {
            dd.recursive_deref(x);
        }
    }
    finish(&mut dd, vec![]);
}

/// Value of the n-bit number held by variables `v` (v[0] most significant)
/// in assignment a, where variable index k is bit k of a.
fn num(a: usize, v: &[usize]) -> i64 {
    v.iter().fold(0i64, |acc, &i| acc * 2 + ((a >> i) & 1) as i64)
}

#[test]
fn priority_functions() {
    const B: usize = 3;
    /* Interleaved order x0 y0 z0 x1 y1 z1 x2 y2 z2. */
    let (mut dd, vars) = new_manager(3 * B);
    let xi: Vec<usize> = (0..B).map(|k| 3 * k).collect();
    let yi: Vec<usize> = (0..B).map(|k| 3 * k + 1).collect();
    let zi: Vec<usize> = (0..B).map(|k| 3 * k + 2).collect();
    let x: Vec<DdNode> = xi.iter().map(|&i| vars[i]).collect();
    let y: Vec<DdNode> = yi.iter().map(|&i| vars[i]).collect();
    let z: Vec<DdNode> = zi.iter().map(|&i| vars[i]).collect();
    let nv = 3 * B;
    let n = B as i32;
    let rows = 0..1usize << nv;

    let check = |dd: &mut DdManager, r: DdNode, spec: &dyn Fn(usize) -> bool, what: &str| {
        dd.ref_(r);
        canon(dd, &vars, r);
        let tt = truth_table(dd, r, nv);
        let expect: Table = (0..1usize << nv).map(spec).collect();
        assert_eq!(tt, expect, "{}", what);
        dd.recursive_deref(r);
        assert_invariants(dd);
    };

    let r = dd.xgty(n, &z, &x, &y).unwrap();
    check(&mut dd, r, &|a| num(a, &xi) > num(a, &yi), "Xgty");
    let r = dd.xeqy(n, &x, &y).unwrap();
    check(&mut dd, r, &|a| num(a, &xi) == num(a, &yi), "Xeqy");
    let dist = |a: usize, p: &[usize], q: &[usize]| num(a, p) ^ num(a, q);
    let r = dd.dxygtdxz(n, &x, &y, &z).unwrap();
    check(&mut dd, r, &|a| dist(a, &xi, &yi) > dist(a, &xi, &zi), "Dxygtdxz");
    let r = dd.dxygtdyz(n, &x, &y, &z).unwrap();
    check(&mut dd, r, &|a| dist(a, &xi, &yi) > dist(a, &yi, &zi), "Dxygtdyz");
    for c in -9..=9 {
        let r = dd.inequality(n, c, &x, &y).unwrap();
        check(&mut dd, r, &|a| num(a, &xi) - num(a, &yi) >= c as i64, &format!("Inequality c={}", c));
        let r = dd.disequality(n, c, &x, &y).unwrap();
        check(&mut dd, r, &|a| num(a, &xi) - num(a, &yi) != c as i64, &format!("Disequality c={}", c));
    }
    for lo in 0..8u32 {
        for hi in 0..8u32 {
            let r = dd.bdd_interval(n, &x, lo, hi).unwrap();
            check(
                &mut dd,
                r,
                &|a| (lo as i64) <= num(a, &xi) && num(a, &xi) <= hi as i64,
                &format!("Interval [{},{}]", lo, hi),
            );
        }
    }

    /* PrioritySelect and CProjection on random relations R(x,y). */
    let mut rng = Rng(0x9999_0001);
    /* CProjection prefers, for each y variable, the phase it has in the
    ** cube Y: the all-negative cube selects the smallest y, the positive
    ** cube the largest. */
    let mut ycube_neg = vec![2i32; nv];
    let mut ycube_pos = vec![2i32; nv];
    for &i in yi.iter() {
        ycube_neg[i] = 0;
        ycube_pos[i] = 1;
    }
    let yneg = cube_of(&mut dd, &vars, &ycube_neg);
    let ypos = cube_of(&mut dd, &vars, &ycube_pos);
    for round in 0..40 {
        /* R depends on x and y only. */
        let base = random_table(&mut rng, 2 * B, 15 + round * 2);
        let tr: Table = rows
            .clone()
            .map(|a| base[(num(a, &xi) as usize) << B | num(a, &yi) as usize])
            .collect();
        let r = from_table(&mut dd, &vars, &tr);
        let projx = |t: &Table, a: usize| -> bool {
            /* exists y. t(x, y) for the x of assignment a (z ignored) */
            (0..1usize << nv).any(|b| num(b, &xi) == num(a, &xi) && t[b])
        };
        let check_select = |dd: &mut DdManager, s: DdNode, what: &str| {
            dd.ref_(s);
            canon(dd, &vars, s);
            let ts = truth_table(dd, s, nv);
            assert!(leq(&ts, &tr), "{}: not contained in R", what);
            for a in 0..1usize << nv {
                assert_eq!(projx(&ts, a), projx(&tr, a), "{}: lost an x", what);
            }
            for xv in 0..1i64 << B {
                let ys: std::collections::HashSet<i64> =
                    (0..1usize << nv).filter(|&b| ts[b] && num(b, &xi) == xv).map(|b| num(b, &yi)).collect();
                assert!(ys.len() <= 1, "{}: more than one y for x={}", what, xv);
            }
            dd.recursive_deref(s);
            assert_invariants(dd);
        };
        let p = dd.priority_select(r, &x, &y, Some(&z), None, n, Some(DdManager::dxygtdxz)).unwrap();
        check_select(&mut dd, p, "PrioritySelect(Dxygtdxz)");
        let p = dd.priority_select(r, &x, &y, Some(&z), None, n, Some(DdManager::xgty)).unwrap();
        dd.ref_(p);
        check_select(&mut dd, p, "PrioritySelect(Xgty)");
        /* With Xgty as priority, PrioritySelect selects the smallest y. */
        let ts = truth_table(&dd, p, nv);
        for a in 0..1usize << nv {
            if ts[a] {
                let ymin = (0..1usize << nv)
                    .filter(|&b| tr[b] && num(b, &xi) == num(a, &xi))
                    .map(|b| num(b, &yi))
                    .min()
                    .unwrap();
                assert_eq!(num(a, &yi), ymin, "PrioritySelect(Xgty) picks smallest y");
            }
        }
        /* CProjection with the all-negative cube gives the same result. */
        let c = dd.c_projection(r, yneg).unwrap();
        assert_eq!(c, p, "CProjection(y') == PrioritySelect(Xgty)");
        check_select(&mut dd, c, "CProjection(y')");
        dd.recursive_deref(p);
        let c = dd.c_projection(r, ypos).unwrap();
        dd.ref_(c);
        let tc = truth_table(&dd, c, nv);
        for a in 0..1usize << nv {
            if tc[a] {
                let ymax = (0..1usize << nv)
                    .filter(|&b| tr[b] && num(b, &xi) == num(a, &xi))
                    .map(|b| num(b, &yi))
                    .max()
                    .unwrap();
                assert_eq!(num(a, &yi), ymax, "CProjection(y) picks largest y");
            }
        }
        check_select(&mut dd, c, "CProjection(y)");
        dd.recursive_deref(c);
        dd.recursive_deref(r);
    }
    finish(&mut dd, vec![yneg, ypos]);
}

#[test]
fn min_hamming_dist() {
    const N: usize = 7;
    let (mut dd, vars) = new_manager(N);
    let mut rng = Rng(0x3141_5926);
    for round in 0..80 {
        let t = random_table(&mut rng, N, 1 + round % 20);
        let f = from_table(&mut dd, &vars, &t);
        for _ in 0..5 {
            let m = rng.below(1 << N);
            let minterm: Vec<i32> = (0..N).map(|i| ((m >> i) & 1) as i32).collect();
            let best = (0..1usize << N).filter(|&a| t[a]).map(|a| (a ^ m).count_ones() as i32).min();
            /* C quirk (reproduced): the memo table is keyed by node only,
            ** so a distance truncated by a smaller residual bound may be
            ** reused; the result is then a lower bound of the true
            ** (capped) distance. With ub > 2N no truncation happens. */
            for ub in [1, 2, 3, N as i32 + 1] {
                let d = dd.min_hamming_dist(f, &minterm, ub);
                let expect = best.map_or(ub, |b| b.min(ub));
                assert!(d <= expect && d >= 0, "MinHammingDist ub={}", ub);
                if ub == 1 {
                    assert_eq!(d, expect, "MinHammingDist ub=1");
                }
            }
            let ub = 2 * N as i32 + 1;
            let d = dd.min_hamming_dist(f, &minterm, ub);
            assert_eq!(d, best.unwrap_or(ub), "MinHammingDist exact");
        }
        dd.recursive_deref(f);
    }
    finish(&mut dd, vec![]);
}

#[test]
fn cof_minterm_and_correlation() {
    const N: usize = 6;
    let (mut dd, vars) = new_manager(N);
    let mut rng = Rng(0x2718_2818);
    let prob: Vec<f64> = (0..N).map(|_| (1 + rng.below(9)) as f64 / 10.0).collect();
    for round in 0..60 {
        let tf = random_table(&mut rng, N, 5 + round);
        let tg = random_table(&mut rng, N, 50);
        let f = from_table(&mut dd, &vars, &tf);
        let g = from_table(&mut dd, &vars, &tg);
        for h in [f, f.not()] {
            let th: Table = if h == f { tf.clone() } else { tf.iter().map(|x| !x).collect() };
            let sig = dd.cof_minterm(h).unwrap();
            assert_eq!(sig.len(), N + 1);
            let total = (1usize << N) as f64;
            assert!((sig[N] - count(&th) as f64 / total).abs() < 1e-12, "CofMinterm fraction");
            for i in 0..N {
                let pc = (0..1usize << N).filter(|&a| th[a | 1 << i]).count() as f64 / total;
                assert!((sig[i] - pc).abs() < 1e-12, "CofMinterm signature var {}", i);
            }
        }
        let agree = (0..1usize << N).filter(|&a| tf[a] == tg[a]).count() as f64 / (1usize << N) as f64;
        assert!((dd.bdd_correlation(f, g) - agree).abs() < 1e-12, "bddCorrelation");
        let wagree: f64 = (0..1usize << N)
            .filter(|&a| tf[a] == tg[a])
            .map(|a| (0..N).map(|i| if (a >> i) & 1 == 1 { prob[i] } else { 1.0 - prob[i] }).product::<f64>())
            .sum();
        assert!((dd.bdd_correlation_weights(f, g, &prob) - wagree).abs() < 1e-12, "bddCorrelationWeights");
        dd.recursive_deref(f);
        dd.recursive_deref(g);
    }
    finish(&mut dd, vec![]);
}

#[test]
fn solve_eqn_and_verify_sol() {
    /* Parameters x0..x2 (indices 0..2), unknowns y (indices 3..5). */
    const N: usize = 6;
    let (mut dd, vars) = new_manager(N);
    let mut rng = Rng(0x1618_0339);
    let ny = 3usize;
    for round in 0..60 {
        let t = random_table(&mut rng, N, 40 + round);
        let fnode = from_table(&mut dd, &vars, &t);
        let mut ycube = dd.read_one();
        dd.ref_(ycube);
        for &v in vars[3..].iter().rev() {
            let c = dd.bdd_and(v, ycube).unwrap();
            dd.ref_(c);
            dd.recursive_deref(ycube);
            ycube = c;
        }
        let mut g = vec![vars[0]; ny];
        let (consist, y_index) = dd.solve_eqn(fnode, ycube, &mut g, ny as i32);
        let consist = consist.unwrap();
        dd.ref_(consist);
        canon(&mut dd, &vars, consist);
        assert_eq!(y_index, vec![3, 4, 5]);
        /* Consistency condition (the equation is consistent where it is
        ** 0): forall y . F(x,y). */
        let tc = truth_table(&dd, consist, N);
        for a in 0..1usize << N {
            let incons = (0..8usize).all(|yv| t[(a & 7) | yv << 3]);
            assert_eq!(tc[a], incons, "consistency condition");
        }
        /* The solutions solve F = 0 wherever it is consistent. */
        let gt: Vec<Table> = g.iter().map(|&gi| truth_table(&dd, gi, N)).collect();
        for a in 0..1usize << N {
            if tc[a] {
                continue;
            }
            let yv = (0..ny).fold(0usize, |acc, k| acc | (gt[k][a] as usize) << k);
            assert!(!t[(a & 7) | yv << 3], "solution does not satisfy F = 0");
        }
        let v = dd.verify_sol(fnode, &g, y_index, ny as i32).unwrap();
        dd.ref_(v);
        canon(&mut dd, &vars, v);
        for &gi in g.iter() {
            canon(&mut dd, &vars, gi);
        }
        let tv = truth_table(&dd, v, N);
        for a in 0..1usize << N {
            let yv = (0..ny).fold(0usize, |acc, k| acc | (gt[k][a] as usize) << k);
            assert_eq!(tv[a], t[(a & 7) | yv << 3], "VerifySol");
        }
        /* F(x, G(x)) = 0 exactly where the equation is consistent. */
        assert_eq!(tv, tc);
        for gi in g {
            dd.recursive_deref(gi);
        }
        for x in [v, consist, ycube, fnode] {
            dd.recursive_deref(x);
        }
    }
    finish(&mut dd, vec![]);
}

#[test]
fn count_minterm_variants() {
    const N: usize = 7;
    let (mut dd, vars) = new_manager(N);
    let mut rng = Rng(0xdead_0001);
    for round in 0..40 {
        let t = random_table(&mut rng, N, round * 2 + 1);
        let f = from_table(&mut dd, &vars, &t);
        for h in [f, f.not()] {
            for nv in [N as i32, N as i32 + 3, 40] {
                let c = dd.count_minterm(h, nv);
                let (r, e) = dd.epd_count_minterm(h, nv);
                assert_eq!(r, 0);
                let ev = e.value * 2f64.powi(e.exponent);
                assert_eq!(ev, c, "EpdCountMinterm");
                let l = dd.ldbl_count_minterm(h, nv);
                assert_eq!(l.to_f64(), c, "LdblCountMinterm");
            }
        }
        /* With many variables: double overflows, extended formats do not. */
        let k = count(&t);
        let nv = 2000;
        let (_, e) = dd.epd_count_minterm(f, nv);
        let l = dd.ldbl_count_minterm(f, nv);
        if k == 0 {
            assert_eq!(e.value, 0.0);
            assert_eq!(l, LongDouble::ZERO);
        } else {
            /* count = k * 2^(nv - N) */
            let expect = LongDouble::pow2(nv - N as i32);
            let mut acc = LongDouble::ZERO;
            for _ in 0..k {
                acc = acc.add(expect);
            }
            assert_eq!(l, acc, "LdblCountMinterm (2000 vars)");
            assert!(l.to_f64().is_infinite());
            let ve = e.value * 2f64.powi(e.exponent - (nv - N as i32));
            assert_eq!(ve, k as f64, "EpdCountMinterm (2000 vars)");
        }
        let old = dd.set_stdout(Box::new(std::io::sink()));
        assert_eq!(dd.epd_print_minterm(f, N as i32), 1);
        dd.set_stdout(old);
        dd.recursive_deref(f);
    }
    /* Beyond the long double range, HUGE_VALL is returned; if even the
    ** scaled maximum overflows, CUDD_OUT_OF_MEM. */
    let l = dd.ldbl_count_minterm(dd.read_one(), 20000);
    assert!(l.is_inf());
    let l = dd.ldbl_count_minterm(dd.read_one(), 32765);
    assert_eq!(l, LongDouble::OUT_OF_MEM);
    assert_eq!(l.to_f64(), -1.0);
    assert_eq!(l.to_x87_bits(), (1 << 63, 0xbfff));
    assert_eq!(LongDouble::pow2(0).to_x87_bits(), (1 << 63, 0x3fff));
    assert_eq!(LongDouble::pow2(-16445).to_x87_bits(), (1, 0));
    finish(&mut dd, vec![]);
}

#[test]
fn long_double_arithmetic() {
    let one = LongDouble::pow2(0);
    /* 64-bit significand: 2^63 + 1 is exact, 2^64 + 1 is not. */
    let a = LongDouble::pow2(63).add(one);
    assert_eq!(a.sub(LongDouble::pow2(63)), one);
    let b = LongDouble::pow2(64).add(one);
    assert_eq!(b, LongDouble::pow2(64));
    /* Ties round to even: 2^64 + 2 + 1 -> 2^64 + 4. */
    let c = LongDouble::pow2(64).add(LongDouble::pow2(1)).add(one);
    assert_eq!(c, LongDouble::pow2(64).add(LongDouble::pow2(2)));
    /* 2^64 - 1 needs 64 bits: exact. */
    let d = LongDouble::pow2(64).sub(one);
    assert_eq!(d.add(one), LongDouble::pow2(64));
    /* 2^65 - 1 rounds to 2^65. */
    assert_eq!(LongDouble::pow2(65).sub(one), LongDouble::pow2(65));
    /* Denormals and range limits. */
    assert_eq!(LongDouble::pow2(-16445).mul_pow2(-1), LongDouble::ZERO);
    assert!(LongDouble::pow2(-16445) != LongDouble::ZERO);
    assert!(LongDouble::pow2(16384).is_inf());
    assert!(!LongDouble::pow2(16383).is_inf());
    assert_eq!(LongDouble::pow2(-3).to_f64(), 0.125);
    assert_eq!(LongDouble::pow2(-1074).to_f64(), f64::from_bits(1));
    assert_eq!(LongDouble::pow2(-1075).to_f64(), 0.0);
    assert_eq!(LongDouble::pow2(-1075).add(LongDouble::pow2(-1100)).to_f64(), f64::from_bits(1));
    assert_eq!(LongDouble::pow2(-1076).to_f64(), 0.0);
    assert_eq!(LongDouble::pow2(1023).to_f64(), 2f64.powi(1023));
    assert!(LongDouble::pow2(1024).to_f64().is_infinite());
    assert!(LongDouble::pow2(10).ge(LongDouble::pow2(10)));
    assert!(!LongDouble::pow2(9).ge(LongDouble::pow2(10)));
    /* Conversion to double rounds to nearest even: 1 + 2^-53 -> 1. */
    let e = one.add(LongDouble::pow2(-53));
    assert_eq!(e.to_f64(), 1.0);
    let e = one.add(LongDouble::pow2(-53)).add(LongDouble::pow2(-60));
    assert_eq!(e.to_f64(), 1.0 + 2f64.powi(-52));
}

#[test]
fn pick_minterms_and_subset_with_mask() {
    const N: usize = 6;
    let (mut dd, vars) = new_manager(N);
    let mut rng = Rng(0x0bad_cafe);
    for round in 0..60 {
        let t = random_table(&mut rng, N, 5 + round);
        let f = from_table(&mut dd, &vars, &t);
        let k = count(&t);
        /* PickOneMinterm. */
        let m = dd.bdd_pick_one_minterm(f, &vars, N as i32);
        if k == 0 {
            assert!(m.is_none());
        } else {
            let m = m.unwrap();
            dd.ref_(m);
            canon(&mut dd, &vars, m);
            assert_eq!(count(&truth_table(&dd, m, N)), 1, "PickOneMinterm returns a minterm");
            assert_eq!(dd.bdd_leq(m, f), 1);
            dd.recursive_deref(m);
        }
        /* PickArbitraryMinterms. */
        for want in [1usize, 2, 5, 64] {
            let r = dd.bdd_pick_arbitrary_minterms(f, &vars, N as i32, want as i32);
            if want > k || k == 0 {
                assert!(r.is_none());
                continue;
            }
            let r = r.unwrap();
            assert_eq!(r.len(), want);
            for &m in r.iter() {
                dd.ref_(m);
            }
            let mut seen = std::collections::HashSet::new();
            for &m in r.iter() {
                assert_eq!(count(&truth_table(&dd, m, N)), 1, "PickArbitraryMinterms returns minterms");
                assert_eq!(dd.bdd_leq(m, f), 1);
                seen.insert(m);
            }
            if want == k {
                assert_eq!(seen.len(), k, "all minterms picked when k == |f|");
            }
            for m in r {
                dd.recursive_deref(m);
            }
        }
        /* SubsetWithMaskVars. */
        let mvars: Vec<DdNode> = vars.iter().copied().filter(|_| rng.below(2) == 1).collect();
        let s = dd.subset_with_mask_vars(f, &vars, N as i32, &mvars, mvars.len() as i32);
        if k == 0 {
            assert!(s.is_none());
        } else {
            let s = s.unwrap();
            dd.ref_(s);
            canon(&mut dd, &vars, s);
            let ts = truth_table(&dd, s, N);
            assert!(leq(&ts, &t), "SubsetWithMaskVars is a subset");
            assert!(count(&ts) > 0, "SubsetWithMaskVars is not empty");
            dd.recursive_deref(s);
        }
        dd.recursive_deref(f);
    }
    finish(&mut dd, vec![]);
}

#[test]
fn primes_and_print_cover() {
    const N: usize = 5;
    let (mut dd, vars) = new_manager(N);
    let mut rng = Rng(0x600d_f00d);
    for round in 0..60 {
        let tu = random_table(&mut rng, N, 20 + round);
        let tl: Table = tu.iter().map(|&x| x && rng.below(100) < 70).collect();
        let u = from_table(&mut dd, &vars, &tu);
        let l = from_table(&mut dd, &vars, &tl);
        /* Prime enumeration: primes of u, covering l. */
        let mut covered = vec![false; 1 << N];
        let mut nprimes = 0;
        let mut gen = dd.first_prime(l, u).unwrap();
        while gen.is_gen_empty() == 0 {
            let c = gen.cube()[..N].to_vec();
            assert!(is_prime(&c, &tu, N), "enumerated cube is not a prime of u");
            let ct = cube_array_table(&c, N);
            assert!((0..1 << N).any(|a| ct[a] && tl[a] && !covered[a]), "prime covers nothing new");
            for (cv, x) in covered.iter_mut().zip(ct) {
                *cv |= x;
            }
            nprimes += 1;
            dd.next_prime(&mut gen);
        }
        dd.gen_free(gen);
        assert!(leq(&tl, &covered), "primes do not cover l");
        assert!(leq(&covered, &tu));
        /* PrintCover produces the same primes, one per line. */
        let buf = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        struct W(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);
        impl std::io::Write for W {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.0.borrow_mut().extend_from_slice(b);
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let old = dd.set_stdout(Box::new(W(buf.clone())));
        assert_eq!(dd.bdd_print_cover(l, u), 1);
        dd.set_stdout(old);
        let text = String::from_utf8(buf.borrow().clone()).unwrap();
        let lines: Vec<&str> = text.lines().filter(|s| !s.is_empty()).collect();
        assert_eq!(lines.len(), nprimes);
        let mut cov2 = vec![false; 1 << N];
        for line in lines {
            let (cube, one) = line.split_at(N);
            assert_eq!(one, " 1");
            let c: Vec<i32> = cube
                .chars()
                .map(|ch| match ch {
                    '0' => 0,
                    '1' => 1,
                    _ => 2,
                })
                .collect();
            assert!(is_prime(&c, &tu, N));
            for (cv, x) in cov2.iter_mut().zip(cube_array_table(&c, N)) {
                *cv |= x;
            }
        }
        assert_eq!(cov2, covered);
        dd.recursive_deref(u);
        dd.recursive_deref(l);
    }
    finish(&mut dd, vec![]);
}

#[test]
fn estimate_cofactor() {
    const N: usize = 7;
    let (mut dd, vars) = new_manager(N);
    let mut rng = Rng(0x00e5_7e57);
    for round in 0..50 {
        let t = random_table(&mut rng, N, 20 + round);
        let f = from_table(&mut dd, &vars, &t);
        let size = dd.dag_size(f);
        for i in 0..N as i32 {
            for phase in [0, 1] {
                let lit = vars[i as usize].not_cond(phase == 0);
                let c = dd.cofactor(f, lit).unwrap();
                dd.ref_(c);
                let real = dd.dag_size(c);
                let est = dd.estimate_cofactor(f, i, phase);
                assert!(est >= 1 && est <= size, "EstimateCofactor in range");
                /* The estimate is exact when the variable is not in the
                ** support. */
                if c == f {
                    assert_eq!(est, real);
                }
                dd.recursive_deref(c);
            }
            let simple = dd.estimate_cofactor_simple(f, i);
            assert!(simple >= 1 && simple <= size);
            assert_invariants(&mut dd);
        }
        dd.recursive_deref(f);
    }
    finish(&mut dd, vec![]);
}

#[test]
fn maximally_expand_regression() {
    /* Case found by the random test; C returns {18, 26}. */
    const N: usize = 5;
    let (mut dd, vars) = new_manager(N);
    let on = [0usize, 1, 3, 13, 14, 15, 18, 19, 20, 24, 26];
    let t: Table = (0..1usize << N).map(|a| on.contains(&a)).collect();
    let f = from_table(&mut dd, &vars, &t);
    let lb = cube_of(&mut dd, &vars, &[0, 1, 0, 2, 1]);
    let ub = cube_of(&mut dd, &vars, &[0, 2, 2, 2, 2]);
    let r = dd.bdd_maximally_expand(lb, ub, f).unwrap();
    dd.ref_(r);
    let got: Vec<usize> = truth_table(&dd, r, N).iter().enumerate().filter(|x| *x.1).map(|x| x.0).collect();
    assert_eq!(got, vec![18, 26]);
    finish(&mut dd, vec![r, lb, ub, f]);
}

/// Values of an ADD over variables `0..n` (Cudd_Eval + Cudd_V).
fn add_values(dd: &DdManager, f: DdNode, n: usize) -> Vec<f64> {
    let size = std::cmp::max(dd.read_size() as usize, n);
    let mut inputs = vec![0i32; size];
    (0..1usize << n)
        .map(|a| {
            for (i, x) in inputs.iter_mut().enumerate().take(n) {
                *x = ((a >> i) & 1) as i32;
            }
            let r = dd.eval(f, &inputs);
            dd.v(r)
        })
        .collect()
}

#[test]
fn add_xeqy_hamming_and_closest_cube() {
    const B: usize = 3;
    let (mut dd, vars) = new_manager(2 * B);
    let xi: Vec<usize> = (0..B).map(|k| 2 * k).collect();
    let yi: Vec<usize> = (0..B).map(|k| 2 * k + 1).collect();
    let x: Vec<DdNode> = xi.iter().map(|&i| vars[i]).collect();
    let y: Vec<DdNode> = yi.iter().map(|&i| vars[i]).collect();
    let nv = 2 * B;
    /* Cudd_addXeqy takes ADD variables, Cudd_addHamming BDD variables. */
    let ax: Vec<DdNode> = xi.iter().map(|&i| dd.add_ith_var(i as i32).unwrap()).collect();
    let ay: Vec<DdNode> = yi.iter().map(|&i| dd.add_ith_var(i as i32).unwrap()).collect();
    for &v in ax.iter().chain(&ay) {
        dd.ref_(v);
    }
    for n in 1..=B {
        let a = dd.add_xeqy(n as i32, &ax[..n], &ay[..n]).unwrap();
        dd.ref_(a);
        let vals = add_values(&dd, a, nv);
        for (r, &v) in vals.iter().enumerate() {
            let eq = (0..n).all(|k| (r >> xi[k]) & 1 == (r >> yi[k]) & 1);
            assert_eq!(v, if eq { 1.0 } else { 0.0 }, "addXeqy n={}", n);
        }
        dd.recursive_deref(a);
        let h = dd.add_hamming(&x[..n], &y[..n], n as i32).unwrap();
        dd.ref_(h);
        let vals = add_values(&dd, h, nv);
        for (r, &v) in vals.iter().enumerate() {
            let d = (0..n).filter(|&k| (r >> xi[k]) & 1 != (r >> yi[k]) & 1).count();
            assert_eq!(v, d as f64, "addHamming n={}", n);
        }
        dd.recursive_deref(h);
    }
    for &v in ax.iter().chain(&ay) {
        dd.recursive_deref(v);
    }
    assert_invariants(&mut dd);

    /* ClosestCube: a cube of f whose minterms are all at the minimum
    ** distance from g. */
    let mut rng = Rng(0xc105_e57c);
    for round in 0..80 {
        let tf = random_table(&mut rng, nv, 3 + round % 30);
        let tg = random_table(&mut rng, nv, 3 + round % 20);
        let f = from_table(&mut dd, &vars, &tf);
        let g = from_table(&mut dd, &vars, &tg);
        let r = dd.bdd_closest_cube(f, g);
        if count(&tf) == 0 || count(&tg) == 0 {
            /* The distance is CUDD_CONST_INDEX + 1 ("infinite"). */
            if let Some((c, d)) = r {
                dd.ref_(c);
                /* C: (int) (CUDD_CONST_INDEX + 1.0) is INT_MIN on x86-64. */
                assert_eq!(d, i32::MIN, "no minterm pair: distance {}", d);
                dd.recursive_deref(c);
            }
        } else {
            let (c, d) = r.unwrap();
            dd.ref_(c);
            canon(&mut dd, &vars, c);
            let best = (0..1usize << nv)
                .filter(|&a| tf[a])
                .flat_map(|a| (0..1usize << nv).filter(|&b| tg[b]).map(move |b| (a ^ b).count_ones()))
                .min()
                .unwrap();
            assert_eq!(d as u32, best, "ClosestCube distance");
            let cc = cube_array_of(&dd, c, nv);
            let ct = cube_array_table(&cc, nv);
            assert!(leq(&ct, &tf), "ClosestCube is not contained in f");
            for a in (0..1usize << nv).filter(|&a| ct[a]) {
                let da = (0..1usize << nv).filter(|&b| tg[b]).map(|b| (a ^ b).count_ones()).min().unwrap();
                assert_eq!(da, best, "a minterm of the cube is not at minimum distance");
            }
            dd.recursive_deref(c);
        }
        dd.recursive_deref(f);
        dd.recursive_deref(g);
    }
    finish(&mut dd, vec![]);
}

#[test]
fn print_summary_text() {
    const N: usize = 4;
    let (mut dd, vars) = new_manager(N);
    let f = dd.bdd_and(vars[0], vars[2]).unwrap();
    dd.ref_(f);
    let buf = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    struct W(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);
    impl std::io::Write for W {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let old = dd.set_stdout(Box::new(W(buf.clone())));
    assert_eq!(dd.print_summary(Some(f), N as i32, 0), 1);
    assert_eq!(dd.print_summary(Some(f.not()), 100, 1), 1);
    assert_eq!(dd.print_summary(Some(dd.read_logic_zero()), N as i32, 0), 1);
    assert_eq!(dd.print_summary(None, N as i32, 0), 0);
    dd.set_stdout(old);
    let text = String::from_utf8(buf.borrow().clone()).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], ": 3 nodes 1 leaves 4 minterms");
    assert_eq!(lines[1], ": 3 nodes 1 leaves 9.50738e+29 minterms");
    assert_eq!(lines[2], ": is the zero DD");
    assert_eq!(lines[3], ": is the NULL DD");
    assert_eq!(dd.read_error_code(), cudd::CuddErrorType::InvalidArg);
    dd.clear_error_code();
    finish(&mut dd, vec![f]);
}
