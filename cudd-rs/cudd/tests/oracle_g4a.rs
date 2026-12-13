//! Semantic oracle for the ZDD algebra (package G4a): cuddZddSetop.c,
//! cuddZddFuncs.c, cuddZddCount.c, cuddZddIsop.c, cuddZddPort.c,
//! cuddZddMisc.c, cuddZddUtil.c and `cuddZddGetNodeIVO`.
//!
//! A ZDD over n <= 8 variables is modelled as a family of sets (a
//! `BTreeSet` of bitmasks: bit i set means ZDD variable i is in the set).
//! Every operation is checked against its set-theoretic specification,
//! canonicity is asserted (equal families give equal handles), and
//! `Cudd_DebugCheck` / `Cudd_CheckKeys` run after each test.

mod common;

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::rc::Rc;

use common::*;
use cudd::{DdManager, DdNode, DD_NON_CONSTANT};

type Fam = BTreeSet<u32>;

/// Family of sets represented by a ZDD (variables are ZDD indices).
fn family(dd: &DdManager, f: DdNode) -> Fam {
    fn rec(dd: &DdManager, f: DdNode, memo: &mut HashMap<DdNode, Fam>) -> Fam {
        if f == dd.read_zero() {
            return Fam::new();
        }
        if f == dd.read_one() {
            return [0u32].into_iter().collect();
        }
        if let Some(r) = memo.get(&f) {
            return r.clone();
        }
        assert!(!f.is_complement(), "complemented ZDD edge");
        let v = dd.node_read_index(f);
        let mut r = rec(dd, dd.e(f), memo);
        for s in rec(dd, dd.t(f), memo) {
            assert_eq!(s & (1 << v), 0, "variable repeated on a path");
            r.insert(s | (1 << v));
        }
        memo.insert(f, r.clone());
        r
    }
    rec(dd, f, &mut HashMap::new())
}

/// Number of distinct internal nodes, computed from the structure.
fn struct_dag_size(dd: &DdManager, f: DdNode) -> i32 {
    fn rec(dd: &DdManager, f: DdNode, seen: &mut BTreeSet<DdNode>) {
        if dd.is_constant(f) == 1 || !seen.insert(f) {
            return;
        }
        rec(dd, dd.t(f), seen);
        rec(dd, dd.e(f), seen);
    }
    let mut seen = BTreeSet::new();
    rec(dd, f, &mut seen);
    seen.len() as i32
}

/// Builds a ZDD for a family (referenced) from the base with `Cudd_zddChange`
/// and `Cudd_zddUnion`; the result is checked against the family.
fn build(dd: &mut DdManager, fam: &Fam) -> DdNode {
    let mut acc = dd.read_zero();
    dd.ref_(acc);
    for &s in fam {
        let mut c = dd.read_one();
        dd.ref_(c);
        for v in 0..32 {
            if s & (1 << v) != 0 {
                let t = dd.zdd_change(c, v).unwrap();
                dd.ref_(t);
                dd.recursive_deref_zdd(c);
                c = t;
            }
        }
        let u = dd.zdd_union(acc, c).unwrap();
        dd.ref_(u);
        dd.recursive_deref_zdd(acc);
        dd.recursive_deref_zdd(c);
        acc = u;
    }
    assert_eq!(&family(dd, acc), fam, "build");
    acc
}

fn rand_fam(rng: &mut Rng, n: usize, pct: usize) -> Fam {
    (0..1u32 << n).filter(|_| rng.below(100) < pct).collect()
}

fn universe(n: usize) -> Fam {
    (0..1u32 << n).collect()
}

fn new_zdd_manager(nz: u32) -> DdManager {
    DdManager::init(0, nz, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap()
}

/// Canonicity witness: family -> handle (rebuilt when handles may be reused).
#[derive(Default)]
struct Canon(HashMap<Fam, DdNode>);

impl Canon {
    fn check(&mut self, fam: &Fam, f: DdNode, what: &str) {
        if let Some(&h) = self.0.get(fam) {
            assert_eq!(h, f, "{}: canonicity violated", what);
        } else {
            self.0.insert(fam.clone(), f);
        }
    }
}

/// Checks a ZDD result against its specification and canonicity, then
/// dereferences it (the caller referenced it).
fn check_result(dd: &mut DdManager, canon: &mut Canon, r: Option<DdNode>, expect: &Fam, what: &str) {
    let r = r.unwrap_or_else(|| panic!("{}: NULL result", what));
    dd.ref_(r);
    assert_eq!(&family(dd, r), expect, "{}: wrong family", what);
    canon.check(expect, r, what);
    assert_eq!(dd.zdd_dag_size(r), struct_dag_size(dd, r), "{}: zddDagSize", what);
    dd.recursive_deref_zdd(r);
    if std::env::var("G4A_DEBUG").is_ok() {
        eprintln!("check after {}", what);
        assert_invariants(dd);
    }
}

#[test]
fn setops_against_family_oracle() {
    const N: usize = 6;
    let mut dd = new_zdd_manager(N as u32);
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    let uni = universe(N);
    let mut pool: Vec<(DdNode, Fam)> = Vec::new();
    for k in 0..12 {
        let fam = rand_fam(&mut rng, N, [5, 20, 50, 80, 95][k % 5]);
        let f = build(&mut dd, &fam);
        pool.push((f, fam));
    }
    // A few special families.
    for fam in [Fam::new(), [0].into_iter().collect(), uni.clone()] {
        let f = build(&mut dd, &fam);
        pool.push((f, fam));
    }
    assert_eq!(pool.last().unwrap().0, dd.read_zdd_one(0).unwrap(), "universe is univ[0]");
    let mut canon = Canon::default();
    for (f, fam) in &pool {
        canon.check(fam, *f, "pool");
    }

    for iter in 0..400 {
        let (p, pf) = pool[rng.below(pool.len())].clone();
        let (q, qf) = pool[rng.below(pool.len())].clone();
        let (h, hf) = pool[rng.below(pool.len())].clone();
        let v = rng.below(N) as i32;

        let r = dd.zdd_union(p, q);
        check_result(&mut dd, &mut canon, r, &pf.union(&qf).cloned().collect(), "union");
        let r = dd.zdd_intersect(p, q);
        check_result(&mut dd, &mut canon, r, &pf.intersection(&qf).cloned().collect(), "intersect");
        let r = dd.zdd_diff(p, q);
        let diff: Fam = pf.difference(&qf).cloned().collect();
        check_result(&mut dd, &mut canon, r, &diff, "diff");
        // ITE on characteristic functions over the universe of N variables.
        let not_p: Fam = uni.difference(&pf).cloned().collect();
        let ite: Fam = pf
            .intersection(&qf)
            .cloned()
            .collect::<Fam>()
            .union(&not_p.intersection(&hf).cloned().collect())
            .cloned()
            .collect();
        let r = dd.zdd_ite(p, q, h);
        check_result(&mut dd, &mut canon, r, &ite, "ite");

        let dc = dd.zdd_diff_const(p, q);
        if diff.is_empty() {
            assert_eq!(dc, dd.read_zero(), "diffConst: P <= Q must give empty");
        } else {
            assert_ne!(dc, dd.read_zero(), "diffConst: P not <= Q must not give empty");
            if dc != DD_NON_CONSTANT {
                // A node found in the cache may have been reclaimed: as for
                // any CUDD result, reference it before letting it go.
                dd.ref_(dc);
                assert!(!family(&dd, dc).is_empty());
                dd.recursive_deref_zdd(dc);
            }
        }

        let bit = 1u32 << v;
        let s1: Fam = pf.iter().filter(|&&s| s & bit != 0).map(|&s| s & !bit).collect();
        let r = dd.zdd_subset1(p, v);
        check_result(&mut dd, &mut canon, r, &s1, "subset1");
        let s0: Fam = pf.iter().filter(|&&s| s & bit == 0).cloned().collect();
        let r = dd.zdd_subset0(p, v);
        check_result(&mut dd, &mut canon, r, &s0, "subset0");
        let ch: Fam = pf.iter().map(|&s| s ^ bit).collect();
        let r = dd.zdd_change(p, v);
        check_result(&mut dd, &mut canon, r, &ch, "change");

        assert_eq!(dd.zdd_count(p), pf.len() as i32, "zddCount");
        assert_eq!(dd.zdd_count_double(p), pf.len() as f64, "zddCountDouble");
        let path = rng.below(N + 1) as i32;
        let cm = dd.zdd_count_minterm(p, path);
        assert_eq!(cm, pf.len() as f64 / 2f64.powi(N as i32 - path), "zddCountMinterm");
        assert_eq!(dd.zdd_dag_size(p), struct_dag_size(&dd, p), "zddDagSize");

        if iter % 50 == 49 {
            dd.garbage_collect();
            // Handles of dead results may be reused after GC.
            canon = Canon::default();
            for (f, fam) in &pool {
                canon.check(fam, *f, "pool");
            }
            assert_invariants(&mut dd);
        }
    }
    // Error path of Cudd_zddChange.
    assert!(dd.zdd_change(pool[0].0, cudd::CUDD_MAXINDEX as i32).is_none());
    for (f, _) in pool {
        dd.recursive_deref_zdd(f);
    }
    assert_invariants(&mut dd);
    assert_eq!(dd.check_zero_ref(), 0);
}

#[test]
fn diff_const_repeated_non_constant_lookup() {
    // C crashes here (NULL dereference in cuddCacheLookup2Zdd when the cached
    // result is DD_NON_CONSTANT); the port must return the same value again.
    let mut dd = new_zdd_manager(4);
    let a = dd.zdd_ith_var(0).unwrap();
    dd.ref_(a);
    let b = dd.zdd_ith_var(1).unwrap();
    dd.ref_(b);
    let u = dd.zdd_union(a, b).unwrap();
    dd.ref_(u);
    assert_eq!(dd.zdd_diff_const(u, b), DD_NON_CONSTANT);
    assert_eq!(dd.zdd_diff_const(u, b), DD_NON_CONSTANT);
    let d = dd.zdd_diff(u, b).unwrap();
    dd.ref_(d);
    assert_eq!(family(&dd, d), family(&dd, u).difference(&family(&dd, b)).cloned().collect());
    for x in [a, b, u, d] {
        dd.recursive_deref_zdd(x);
    }
    assert_invariants(&mut dd);
}

/* ---------------------------------------------------------------------- */
/* Covers: two ZDD variables (2i positive, 2i+1 negative literal) per BDD  */
/* variable.                                                               */
/* ---------------------------------------------------------------------- */

/// Truth table (bit a = assignment a, bit i of a = BDD variable i) of a
/// cover given as a family of literal sets.
fn cover_table(fam: &Fam, nb: usize) -> Vec<bool> {
    (0..1usize << nb)
        .map(|a| {
            fam.iter().any(|&c| {
                (0..nb).all(|i| {
                    let x = (a >> i) & 1 == 1;
                    let pos = c & (1 << (2 * i)) != 0;
                    let neg = c & (1 << (2 * i + 1)) != 0;
                    !(pos && !x) && !(neg && x)
                })
            })
        })
        .collect()
}

fn proper(c: u32, nb: usize) -> bool {
    (0..nb).all(|i| (c >> (2 * i)) & 3 != 3)
}

/// Random cover with only non-contradictory cubes.
fn rand_cover(rng: &mut Rng, nb: usize, cubes: usize) -> Fam {
    (0..cubes)
        .map(|_| {
            let mut c = 0u32;
            for i in 0..nb {
                match rng.below(3) {
                    0 => c |= 1 << (2 * i),
                    1 => c |= 1 << (2 * i + 1),
                    _ => {}
                }
            }
            c
        })
        .collect()
}

/// BDD from a truth table over the first nb BDD variables (referenced).
fn bdd_from_table(dd: &mut DdManager, tt: &[bool], nb: usize) -> DdNode {
    let mut acc = dd.read_logic_zero();
    dd.ref_(acc);
    for (a, &bit) in tt.iter().enumerate() {
        if !bit {
            continue;
        }
        let mut cube = dd.read_one();
        dd.ref_(cube);
        for i in 0..nb {
            let v = dd.bdd_ith_var(i as i32).unwrap();
            let lit = if (a >> i) & 1 == 1 { v } else { v.not() };
            let t = dd.bdd_and(cube, lit).unwrap();
            dd.ref_(t);
            dd.recursive_deref(cube);
            cube = t;
        }
        let t = dd.bdd_or(acc, cube).unwrap();
        dd.ref_(t);
        dd.recursive_deref(acc);
        dd.recursive_deref(cube);
        acc = t;
    }
    acc
}

/// Generalised quotient: intersection over b in G of {a \ b : a in F, b <= a}.
fn quotient(f: &Fam, g: &Fam) -> Fam {
    let mut res: Option<Fam> = None;
    for &b in g {
        let q: Fam = f.iter().filter(|&&a| a & b == b).map(|&a| a & !b).collect();
        res = Some(match res {
            None => q,
            Some(r) => r.intersection(&q).cloned().collect(),
        });
    }
    res.unwrap_or_default()
}

/// Cover manager: nb BDD variables, created at random levels so that the
/// order is not the identity, and 2*nb ZDD variables from
/// `Cudd_zddVarsFromBddVars(dd, 2)`.
fn new_cover_manager(nb: usize, rng: &mut Rng, shuffle: bool) -> DdManager {
    let mut dd = new_zdd_manager(0);
    for k in 0..nb {
        let lvl = if shuffle { rng.below(k + 1) as i32 } else { k as i32 };
        dd.bdd_new_var_at_level(lvl).unwrap();
    }
    assert_eq!(dd.zdd_vars_from_bdd_vars(2), 1);
    assert_eq!(dd.read_zdd_size(), 2 * nb as i32);
    // Cudd_zddIthVar on the (possibly permuted) order: all sets containing i.
    let nz = 2 * nb;
    for i in 0..nz as i32 {
        let v = dd.zdd_ith_var(i).unwrap();
        dd.ref_(v);
        let li = dd.read_perm_zdd(i);
        let want: Fam = if i == nz as i32 - 1 && li < nz as i32 - 1 {
            // C defect kept: the last index at a higher level gets DD_ONE
            // below its node, so only variables above its level may join.
            universe(nz)
                .into_iter()
                .filter(|s| {
                    s & (1 << i) != 0 && (0..nz as i32).all(|j| j == i || s & (1 << j) == 0 || dd.read_perm_zdd(j) < li)
                })
                .collect()
        } else {
            universe(nz).into_iter().filter(|s| s & (1 << i) != 0).collect()
        };
        assert_eq!(family(&dd, v), want, "zddIthVar({})", i);
        dd.recursive_deref_zdd(v);
    }
    for i in 0..nb as i32 {
        for j in 0..2 {
            assert_eq!(dd.read_perm_zdd(2 * i + j), 2 * dd.read_perm(i) + j, "permZ");
        }
    }
    dd
}

fn check_isop(dd: &mut DdManager, l: DdNode, u: DdNode, nb: usize, canon_bdd: &mut HashMap<Vec<bool>, DdNode>) {
    let lt = truth_table(dd, l, nb);
    let ut = truth_table(dd, u, nb);
    let (b, z) = dd.zdd_isop(l, u).expect("zddIsop");
    dd.ref_(b);
    dd.ref_(z);
    let bt = truth_table(dd, b, nb);
    for a in 0..1 << nb {
        assert!(!lt[a] || bt[a], "isop below L");
        assert!(!bt[a] || ut[a], "isop above U");
    }
    let cover = family(dd, z);
    assert!(cover.iter().all(|&c| proper(c, nb)), "contradictory cube in ISOP");
    assert_eq!(cover_table(&cover, nb), bt, "cover function != returned BDD");
    // Irredundant: no cube can be dropped while still covering L.
    for &c in &cover {
        let rest: Fam = cover.iter().filter(|&&d| d != c).cloned().collect();
        let rt = cover_table(&rest, nb);
        assert!((0..1 << nb).any(|a| lt[a] && !rt[a]), "redundant cube in ISOP");
    }
    if let Some(&h) = canon_bdd.get(&bt) {
        assert_eq!(h, b, "BDD canonicity");
    }
    // Cudd_bddIsop computes the same BDD.
    let b2 = dd.bdd_isop(l, u).unwrap();
    assert_eq!(b2, b, "bddIsop != zddIsop BDD");
    // MakeBddFromZddCover gives back the function of the cover.
    let m = dd.make_bdd_from_zdd_cover(z).unwrap();
    assert_eq!(m, b, "MakeBddFromZddCover");
    // Complement cover.
    let c = dd.zdd_complement(z).unwrap();
    dd.ref_(c);
    let ct = cover_table(&family(dd, c), nb);
    assert_eq!(ct, bt.iter().map(|x| !x).collect::<Vec<_>>(), "zddComplement");
    dd.recursive_deref_zdd(c);
    dd.recursive_deref(b);
    dd.recursive_deref_zdd(z);
}

#[test]
fn isop_and_cover_functions() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for round in 0..6 {
        let nb = 3 + round % 2; // 6 or 8 ZDD variables
        let mut dd = new_cover_manager(nb, &mut rng, round >= 2);
        let mut canon_bdd = HashMap::new();
        for _ in 0..40 {
            let t1: Vec<bool> = (0..1 << nb).map(|_| rng.below(2) == 1).collect();
            let t2: Vec<bool> = (0..1 << nb).map(|_| rng.below(3) == 0).collect();
            let f = bdd_from_table(&mut dd, &t1, nb);
            let g = bdd_from_table(&mut dd, &t2, nb);
            let l = dd.bdd_and(f, g.not()).unwrap();
            dd.ref_(l);
            let u = dd.bdd_or(f, g).unwrap();
            dd.ref_(u);
            check_isop(&mut dd, l, u, nb, &mut canon_bdd);
            check_isop(&mut dd, f, f, nb, &mut canon_bdd);
            let lz = dd.read_logic_zero();
            check_isop(&mut dd, lz, u, nb, &mut canon_bdd);
            let one = dd.read_one();
            check_isop(&mut dd, l, one, nb, &mut canon_bdd);
            for x in [f, g, l, u] {
                dd.recursive_deref(x);
            }
        }
        assert_invariants(&mut dd);

        // Cover algebra on random proper covers.
        let mut canon = Canon::default();
        for _ in 0..60 {
            let k = 1 + rng.below(6);
            let ff = rand_cover(&mut rng, nb, k);
            let k = 1 + rng.below(3);
            let gf = rand_cover(&mut rng, nb, k);
            let f = build(&mut dd, &ff);
            let g = build(&mut dd, &gf);

            // Product of covers: unions of cube pairs without contradiction.
            let prod: Fam = ff
                .iter()
                .flat_map(|&a| gf.iter().map(move |&b| a | b))
                .filter(|&c| proper(c, nb))
                .collect();
            let r = dd.zdd_product(f, g);
            check_result(&mut dd, &mut canon, r, &prod, "zddProduct");
            // Unate product: all unions.
            let uprod: Fam = ff.iter().flat_map(|&a| gf.iter().map(move |&b| a | b)).collect();
            let r = dd.zdd_unate_product(f, g);
            check_result(&mut dd, &mut canon, r, &uprod, "zddUnateProduct");

            // Divisions: f * g + rest divided by g.
            let fg = dd.zdd_product(f, g).unwrap();
            dd.ref_(fg);
            let k = rng.below(3);
            let extra = rand_cover(&mut rng, nb, k);
            let ef = build(&mut dd, &extra);
            let dividend = dd.zdd_union(fg, ef).unwrap();
            dd.ref_(dividend);
            let df = family(&dd, dividend);
            if std::env::var("G4A_DEBUG").is_ok() {
                eprintln!("nb {} ff {:?} gf {:?} df {:?}", nb, ff, gf, df);
            }
            let q = quotient(&df, &gf);
            let r = dd.zdd_weak_div(dividend, g);
            check_result(&mut dd, &mut canon, r, &q, "zddWeakDiv");
            let r = dd.zdd_weak_div_f(dividend, g);
            check_result(&mut dd, &mut canon, r, &q, "zddWeakDivF");
            let r = dd.zdd_divide(dividend, g);
            check_result(&mut dd, &mut canon, r, &q, "zddDivide");
            let r = dd.zdd_divide_f(dividend, g);
            check_result(&mut dd, &mut canon, r, &q, "zddDivideF");
            let r = dd.zdd_weak_div(f, g);
            check_result(&mut dd, &mut canon, r, &quotient(&ff, &gf), "zddWeakDiv(f,g)");
            let r = dd.zdd_divide(f, g);
            check_result(&mut dd, &mut canon, r, &quotient(&ff, &gf), "zddDivide(f,g)");

            // Complement of a cover (cuddZddComplement and the public one).
            let c = dd.zdd_complement(f).unwrap();
            dd.ref_(c);
            let want: Vec<bool> = cover_table(&ff, nb).iter().map(|x| !x).collect();
            assert_eq!(cover_table(&family(&dd, c), nb), want, "zddComplement");
            dd.recursive_deref_zdd(c);

            // Cover printing helper: path strings.
            let mut gen = dd.zdd_first_path(f).unwrap();
            let mut strings = Vec::new();
            while gen.is_gen_empty() == 0 {
                strings.push(dd.zdd_cover_path_to_string(gen.cube()).unwrap());
                if dd.zdd_next_path(&mut gen) == 0 {
                    break;
                }
            }
            let mut want_s: Vec<String> = ff
                .iter()
                .map(|&c| {
                    (0..nb)
                        .map(|i| match (c >> (2 * i)) & 3 {
                            1 => '1',
                            2 => '0',
                            _ => '-',
                        })
                        .collect()
                })
                .collect();
            want_s.sort();
            strings.sort();
            assert_eq!(strings, want_s, "zddCoverPathToString over zddForeachPath");

            for x in [f, g, fg, ef, dividend] {
                dd.recursive_deref_zdd(x);
            }
        }
        dd.garbage_collect();
        assert_invariants(&mut dd);
        assert_eq!(dd.check_zero_ref(), 0);
    }
}

#[test]
fn port_round_trip() {
    let mut rng = Rng(0x1234_5678_9abc_def1);
    for round in 0..4 {
        let nb = 5 + round % 2;
        let mut dd = new_zdd_manager(0);
        for k in 0..nb {
            let lvl = if round >= 2 { rng.below(k + 1) as i32 } else { k as i32 };
            dd.bdd_new_var_at_level(lvl).unwrap();
        }
        assert_eq!(dd.zdd_vars_from_bdd_vars(1), 1);
        let mut canon = Canon::default();
        for _ in 0..60 {
            let pct = [0, 10, 50, 90, 100][rng.below(5)];
            let tt: Vec<bool> = (0..1 << nb).map(|_| rng.below(100) < pct).collect();
            let f = bdd_from_table(&mut dd, &tt, nb);
            let z = dd.zdd_port_from_bdd(f).unwrap();
            dd.ref_(z);
            let want: Fam = (0..1u32 << nb).filter(|&a| tt[a as usize]).collect();
            assert_eq!(family(&dd, z), want, "zddPortFromBdd");
            canon.check(&want, z, "PortFromBdd");
            let b = dd.zdd_port_to_bdd(z).unwrap();
            assert_eq!(b, f, "zddPortToBdd round trip");
            // Support: union of the sets, as a BDD cube.
            let s = dd.zdd_support(z).unwrap();
            dd.ref_(s);
            let vars: u32 = want.iter().fold(0, |a, &x| a | x);
            let mut cube = dd.read_one();
            dd.ref_(cube);
            for i in 0..nb {
                if vars & (1 << i) != 0 {
                    let v = dd.bdd_ith_var(i as i32).unwrap();
                    let t = dd.bdd_and(cube, v).unwrap();
                    dd.ref_(t);
                    dd.recursive_deref(cube);
                    cube = t;
                }
            }
            assert_eq!(s, cube, "zddSupport");
            dd.recursive_deref(s);
            dd.recursive_deref(cube);
            // Paths enumerate exactly the family.
            let mut gen = dd.zdd_first_path(z).unwrap();
            let mut got = Fam::new();
            let mut npaths = 0;
            while gen.is_gen_empty() == 0 {
                let p = gen.cube();
                let s: u32 = (0..nb).filter(|&i| p[i] == 1).map(|i| 1 << i).sum();
                assert!(got.insert(s), "path repeated");
                npaths += 1;
                if dd.zdd_next_path(&mut gen) == 0 {
                    break;
                }
            }
            assert_eq!(got, want, "zddFirstPath/NextPath");
            assert_eq!(npaths, dd.zdd_count(z));
            dd.recursive_deref_zdd(z);
            dd.recursive_deref(f);
        }
        assert_invariants(&mut dd);
        assert_eq!(dd.check_zero_ref(), 0);
    }
}

/// Shared in-memory writer so that the manager output can be inspected.
#[derive(Clone, Default)]
struct Buf(Rc<RefCell<Vec<u8>>>);

impl Write for Buf {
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

/// Port of `testZdd` from testextra.c; the printed minterms must equal the
/// corresponding lines of `extra.out`.
#[test]
fn testextra_test_zdd() {
    let mut manager = DdManager::init(0, 4, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let buf = Buf::default();
    manager.set_stdout(Box::new(buf.clone()));
    let mut tmp = manager.read_zdd_one(0).unwrap();
    manager.ref_(tmp);
    for i in (0..4).rev() {
        let var = manager.zdd_ith_var(i).unwrap();
        manager.ref_(var);
        let f = manager.zdd_intersect(var, tmp).unwrap();
        manager.ref_(f);
        manager.recursive_deref_zdd(tmp);
        manager.recursive_deref_zdd(var);
        tmp = f;
    }
    let one = manager.read_zdd_one(0).unwrap();
    let f = manager.zdd_diff(one, tmp).unwrap();
    manager.ref_(f);
    manager.recursive_deref_zdd(tmp);
    manager.zdd_print_minterm(f);
    write!(buf.clone(), "\n").unwrap();
    manager.recursive_deref_zdd(f);
    assert_eq!(manager.check_zero_ref(), 0);
    let out = buf.take();
    let expected = "1110 1\n110- 1\n10-- 1\n0--- 1\n\n";
    assert_eq!(out, expected);
    // Cross-check with the C golden file.
    let golden = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src_c/cudd/extra.out")).unwrap();
    assert!(golden.contains(expected), "extra.out does not contain the testZdd block");
    assert_invariants(&mut manager);
}

#[test]
fn print_functions_format() {
    let mut dd = new_zdd_manager(4);
    let buf = Buf::default();
    dd.set_stdout(Box::new(buf.clone()));
    let fam: Fam = [0b0001, 0b0110, 0b1111, 0].into_iter().collect();
    let f = build(&mut dd, &fam);
    let nodes = dd.zdd_dag_size(f);
    assert_eq!(dd.zdd_print_debug(f, 4, 1), 1);
    assert_eq!(buf.take(), format!(": {} nodes 4 minterms\n", nodes));
    assert_eq!(dd.zdd_print_debug(dd.read_zero(), 4, 1), 1);
    assert_eq!(buf.take(), ": is the empty ZDD\n");
    assert_eq!(dd.zdd_print_debug(f, 4, 2), 1);
    let out = buf.take();
    let mut lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.remove(0), format!(": {} nodes 4 minterms", nodes));
    assert_eq!(lines.pop(), Some(""));
    let mut got: Vec<&str> = lines;
    got.sort();
    assert_eq!(got, vec!["0000 1", "0110 1", "1000 1", "1111 1"]);
    // pr = 3 prints the node list: one line per internal node plus constants.
    assert_eq!(dd.zdd_print_debug(f, 4, 3), 1);
    let out = buf.take();
    let id_lines = out.lines().filter(|l| l.starts_with("ID = 0x")).count();
    assert_eq!(id_lines as i32, nodes);
    dd.recursive_deref_zdd(f);
    // Cover printing needs an even number of variables.
    let c = build(&mut dd, &[0b0001, 0b1000].into_iter().collect());
    assert_eq!(dd.zdd_print_cover(c), 1);
    let out = buf.take();
    let mut got: Vec<&str> = out.lines().collect();
    got.sort();
    assert_eq!(got, vec!["-0 1", "1- 1"]);
    dd.recursive_deref_zdd(c);
    // Cudd_zddPrintSubtable: one line per node of the ZDD unique table (the
    // "subtable[i]:" headers go to the process stdout, as in C).
    let keep = build(&mut dd, &[0b0011, 0b0101].into_iter().collect());
    dd.zdd_print_subtable();
    let out = buf.take();
    let nlines = out.lines().filter(|l| l.starts_with("ID = 0x") && l.contains("\tindex = ")).count();
    let mut info = Vec::new();
    dd.print_info(&mut info);
    let info = String::from_utf8(info).unwrap();
    let keys_z: usize = info
        .lines()
        .find_map(|l| l.strip_prefix("Number of ZDD nodes:").map(|r| r.trim().parse().unwrap()))
        .unwrap();
    assert_eq!(nlines, keys_z, "zddPrintSubtable prints every ZDD node");
    dd.recursive_deref_zdd(keep);
    assert_invariants(&mut dd);
}

#[test]
fn dump_dot_structure() {
    let mut dd = new_zdd_manager(0);
    for _ in 0..3 {
        dd.bdd_new_var().unwrap();
    }
    assert_eq!(dd.zdd_vars_from_bdd_vars(1), 1);
    let fam: Fam = [0b001, 0b110].into_iter().collect();
    let f = build(&mut dd, &fam);
    let mut out = Vec::new();
    assert_eq!(dd.zdd_dump_dot(1, &[f], None, Some(&["f"]), &mut out), 1);
    let s = String::from_utf8(out).unwrap();
    assert!(s.starts_with("digraph \"ZDD\" {\nsize = \"7.5,10\"\ncenter = true;\nedge [dir = none];\n"));
    assert!(s.contains("\"  f  \" -> \""));
    let solid = s.lines().filter(|l| l.contains("->") && !l.contains("style") && !l.contains("CONST")).count();
    assert_eq!(solid as i32, dd.zdd_dag_size(f), "one then-edge per node");
    assert!(s.ends_with("}\n"));
    dd.recursive_deref_zdd(f);
    assert_invariants(&mut dd);
}

/// Regression for the cuddZddGetCofactors2 deviation: in C this sequence
/// leaves a wrong ZDD dead count (C `Cudd_DebugCheck` fails, the next GC
/// aborts); the port must stay consistent through a garbage collection.
#[test]
fn divide_cofactors2_dead_counts() {
    let mut rng = Rng(1);
    let mut dd = new_cover_manager(4, &mut rng, false);
    let df: Fam = [20, 22, 84, 86, 133, 153].into_iter().collect();
    let gf: Fam = [20, 84, 133].into_iter().collect();
    let d = build(&mut dd, &df);
    let g = build(&mut dd, &gf);
    assert_invariants(&mut dd);
    for k in 0..3 {
        let r = match k {
            0 => dd.zdd_divide(d, g),
            1 => dd.zdd_divide_f(d, g),
            _ => dd.zdd_unate_product(d, g),
        }
        .unwrap();
        dd.ref_(r);
        if k < 2 {
            assert_eq!(family(&dd, r), quotient(&df, &gf));
        }
        dd.recursive_deref_zdd(r);
        assert_invariants(&mut dd);
        dd.garbage_collect();
        assert_invariants(&mut dd);
    }
    dd.recursive_deref_zdd(d);
    dd.recursive_deref_zdd(g);
    assert_eq!(dd.check_zero_ref(), 0);
}
