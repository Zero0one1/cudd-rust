//! V-gaps: tests for the verification gaps left by the mutation study
//! (`verif/MUTATION_REPORT.md`, §4).
//!
//! * `cache_contract_more_ops`: the cache contract of
//!   `oracle_mutation_gaps::repeated_call_is_a_cache_hit` for the cached
//!   operations it did not cover (ADD, ZDD, ISOP, squeeze, var map, ...) and
//!   for the two rare insert sites it missed (the `topl < topu` branch of
//!   `cuddBddInterpolate`, the "t == one" early exit of
//!   `cuddBddAndAbstractRecur`): repeating the call with the same shared
//!   operands must return the same handle without a cache miss.
//! * `zdd_set_family_oracle`: ZDD operations against set-family truth
//!   tables, with ZDD variables created on demand (`cuddResizeTableZdd`), a
//!   small cache (collisions in `cuddCacheLookup*Zdd`) and garbage
//!   collection of dead ZDD nodes (`cuddReclaimZdd`).
//! * `add_times_infinite_leaves`: `Cudd_addTimes` with ±infinity leaves.
//!   C's terminal case returns 0 as soon as one operand is the constant 0,
//!   so 0 * inf is 0, never NaN (pinned against the C library in
//!   `difftest/tests/add_inf_leaves.rs`).

mod common;

use common::*;
use cudd::{DdAop, DdManager, DdNode};

const N: usize = 6;

fn build(dd: &mut DdManager, vars: &[DdNode], t: &[bool]) -> DdNode {
    fn rec(dd: &mut DdManager, vars: &[DdNode], t: &[bool], k: usize) -> DdNode {
        if t.len() == 1 {
            let r = if t[0] { dd.read_one() } else { dd.read_logic_zero() };
            dd.ref_(r);
            return r;
        }
        let lo: Vec<bool> = t.iter().step_by(2).copied().collect();
        let hi: Vec<bool> = t.iter().skip(1).step_by(2).copied().collect();
        let e = rec(dd, vars, &lo, k + 1);
        let th = rec(dd, vars, &hi, k + 1);
        let r = dd.bdd_ite(vars[k], th, e).unwrap();
        dd.ref_(r);
        dd.recursive_deref(th);
        dd.recursive_deref(e);
        r
    }
    let r = rec(dd, vars, t, 0);
    dd.deref(r);
    r
}

fn random_table(rng: &mut Rng, n: usize) -> Vec<bool> {
    (0..1usize << n).map(|_| rng.below(3) == 0).collect()
}

/// A ZDD family from a list of sets (ZDD variable indices).
fn family(dd: &mut DdManager, sets: &[Vec<usize>]) -> DdNode {
    let mut acc = dd.read_zero();
    dd.ref_(acc);
    for set in sets {
        let mut s = dd.read_one(); // {{}}
        dd.ref_(s);
        for &v in set {
            let t = dd.zdd_change(s, v as i32).unwrap();
            dd.ref_(t);
            dd.recursive_deref_zdd(s);
            s = t;
        }
        let u = dd.zdd_union(acc, s).unwrap();
        dd.ref_(u);
        dd.recursive_deref_zdd(acc);
        dd.recursive_deref_zdd(s);
        acc = u;
    }
    dd.deref(acc);
    acc
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum K {
    Bdd,
    Zdd,
}

/// Cache contract for the cached operations not covered by
/// `oracle_mutation_gaps::repeated_call_is_a_cache_hit`.
#[test]
fn cache_contract_more_ops() {
    let mut dd = DdManager::init(N as u32, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    assert_eq!(dd.zdd_vars_from_bdd_vars(2), 1);
    let x: Vec<DdNode> = (0..N).map(|i| dd.bdd_ith_var(i as i32).unwrap()).collect();
    // Variable map x_i <-> x_{N-1-i} for Cudd_bddVarMap.
    let rev: Vec<DdNode> = x.iter().rev().copied().collect();
    assert_eq!(dd.set_var_map(&x, &rev, N as i32), 1);
    let mut rng = Rng(0xcafe_f00d);
    let mut worst: std::collections::BTreeMap<&'static str, f64> = Default::default();
    for _round in 0..8 {
        let mut held: Vec<(DdNode, K)> = Vec::new();
        fn keep(dd: &mut DdManager, n: DdNode, k: K, held: &mut Vec<(DdNode, K)>) -> DdNode {
            dd.ref_(n);
            held.push((n, k));
            n
        }
        let ta = random_table(&mut rng, N);
        let tb = random_table(&mut rng, N);
        let a = build(&mut dd, &x, &ta);
        let a = keep(&mut dd, a, K::Bdd, &mut held);
        let b = build(&mut dd, &x, &tb);
        let b = keep(&mut dd, b, K::Bdd, &mut held);
        let l = dd.bdd_and(a, b).unwrap();
        let l = keep(&mut dd, l, K::Bdd, &mut held);
        let u = dd.bdd_or(a, b).unwrap();
        let u = keep(&mut dd, u, K::Bdd, &mut held);
        // Interpolation with the lower bound's top variable above the upper
        // bound's: l2 = x0 & x1 & x2 <= u2 = x1 & x2 (u2 regular).
        let x12 = dd.bdd_and(x[1], x[2]).unwrap();
        let u2 = keep(&mut dd, x12, K::Bdd, &mut held);
        let l2 = dd.bdd_and(x[0], u2).unwrap();
        let l2 = keep(&mut dd, l2, K::Bdd, &mut held);
        // And-abstract whose first quantified cofactor is 1:
        // f3 = x0 | a, g3 = x0 | b, cube x0: (f3 & g3)|x0=1 = 1.
        let f3 = dd.bdd_or(x[0], a).unwrap();
        let f3 = keep(&mut dd, f3, K::Bdd, &mut held);
        let g3 = dd.bdd_or(x[0], b).unwrap();
        let g3 = keep(&mut dd, g3, K::Bdd, &mut held);
        let cube: Vec<DdNode> = (0..N).filter(|_| rng.below(2) == 0).map(|i| x[i]).collect();
        let cube = dd.bdd_compute_cube(&cube, None, cube.len() as i32).unwrap();
        let cube = keep(&mut dd, cube, K::Bdd, &mut held);
        let fa = dd.bdd_to_add(a).unwrap();
        let fa = keep(&mut dd, fa, K::Bdd, &mut held);
        let fb = dd.bdd_to_add(b).unwrap();
        let fb = keep(&mut dd, fb, K::Bdd, &mut held);
        let three = dd.add_const(3.0).unwrap();
        let three = keep(&mut dd, three, K::Bdd, &mut held);
        let fv0 = dd.add_apply(DdAop::Times, fb, three).unwrap();
        let fv0 = keep(&mut dd, fv0, K::Bdd, &mut held);
        let fv = dd.add_apply(DdAop::Plus, fa, fv0).unwrap(); // leaves 0, 1, 3, 4
        let fv = keep(&mut dd, fv, K::Bdd, &mut held);
        let one_c = dd.read_one();
        let fpos = dd.add_apply(DdAop::Plus, fv, one_c).unwrap(); // leaves 1, 2, 4, 5
        let fpos = keep(&mut dd, fpos, K::Bdd, &mut held);
        let acube = dd.bdd_to_add(cube).unwrap();
        let acube = keep(&mut dd, acube, K::Bdd, &mut held);
        let eps = dd.add_const(0.5).unwrap();
        let eps = keep(&mut dd, eps, K::Bdd, &mut held);
        let az: Vec<DdNode> = (0..2).map(|i| dd.add_ith_var(i).unwrap()).collect();
        for &z in &az {
            keep(&mut dd, z, K::Bdd, &mut held);
        }
        let sets = |rng: &mut Rng, k: usize| -> Vec<Vec<usize>> {
            (0..k).map(|_| (0..2 * N).filter(|_| rng.below(3) == 0).collect()).collect()
        };
        let ps = sets(&mut rng, 6);
        let mut qs = sets(&mut rng, 3);
        qs.extend(ps[1..4].iter().cloned());
        let zp = family(&mut dd, &ps);
        let zp = keep(&mut dd, zp, K::Zdd, &mut held);
        let zq = family(&mut dd, &qs);
        let zq = keep(&mut dd, zq, K::Zdd, &mut held);
        let zr = family(&mut dd, &sets(&mut rng, 4));
        let zr = keep(&mut dd, zr, K::Zdd, &mut held);
        let zd = family(&mut dd, &[ps[0].iter().rev().take(1).copied().collect()]);
        let zd = keep(&mut dd, zd, K::Zdd, &mut held);
        let v = rng.below(2 * N) as i32;
        // C caches some results only for shared operands (ref != 1).
        for &(n, _) in &held {
            dd.ref_(n);
        }
        type Op<'a> = Box<dyn Fn(&mut DdManager) -> Option<DdNode> + 'a>;
        let ops: Vec<(&'static str, K, Op)> = vec![
            ("bdd_interpolate(topl < topu)", K::Bdd, Box::new(|dd| dd.bdd_interpolate(l2, u2))),
            ("bdd_and_abstract(t == 1)", K::Bdd, Box::new(|dd| dd.bdd_and_abstract(f3, g3, x[0]))),
            ("bdd_squeeze", K::Bdd, Box::new(|dd| dd.bdd_squeeze(l, u))),
            ("bdd_isop", K::Bdd, Box::new(|dd| dd.bdd_isop(l, u))),
            ("bdd_var_map", K::Bdd, Box::new(|dd| dd.bdd_var_map(a))),
            ("bdd_literal_set_intersection", K::Bdd, Box::new(|dd| dd.bdd_literal_set_intersection(l, u2))),
            ("bdd_to_add", K::Bdd, Box::new(|dd| dd.bdd_to_add(u))),
            ("add_bdd_pattern", K::Bdd, Box::new(|dd| dd.add_bdd_pattern(fv))),
            ("add_bdd_threshold", K::Bdd, Box::new(|dd| dd.add_bdd_threshold(fv, 3.0))),
            ("add_ite", K::Bdd, Box::new(|dd| dd.add_ite(fa, fv, fb))),
            ("add_cmpl", K::Bdd, Box::new(|dd| dd.add_cmpl(fv))),
            ("add_negate", K::Bdd, Box::new(|dd| dd.add_negate(fv))),
            ("add_exist_abstract", K::Bdd, Box::new(|dd| dd.add_exist_abstract(fv, acube))),
            ("add_univ_abstract", K::Bdd, Box::new(|dd| dd.add_univ_abstract(fv, acube))),
            ("add_or_abstract", K::Bdd, Box::new(|dd| dd.add_or_abstract(fa, acube))),
            ("add_compose", K::Bdd, Box::new(|dd| dd.add_compose(fv, fb, 1))),
            ("add_restrict", K::Bdd, Box::new(|dd| dd.add_restrict(fv, fa))),
            ("add_scalar_inverse", K::Bdd, Box::new(|dd| dd.add_scalar_inverse(fpos, eps))),
            ("add_apply(Minus)", K::Bdd, Box::new(|dd| dd.add_apply(DdAop::Minus, fv, fb))),
            ("add_apply(Divide)", K::Bdd, Box::new(|dd| dd.add_apply(DdAop::Divide, fv, fa))),
            ("add_apply(Minimum)", K::Bdd, Box::new(|dd| dd.add_apply(DdAop::Minimum, fv, fb))),
            ("add_apply(Agreement)", K::Bdd, Box::new(|dd| dd.add_apply(DdAop::Agreement, fa, fb))),
            ("add_apply(Xor)", K::Bdd, Box::new(|dd| dd.add_apply(DdAop::Xor, fa, fb))),
            ("add_matrix_multiply", K::Bdd, Box::new(|dd| dd.add_matrix_multiply(fv, fb, &az, 2))),
            ("add_triangle", K::Bdd, Box::new(|dd| dd.add_triangle(fv, fb, &az, 2))),
            ("zdd_union", K::Zdd, Box::new(|dd| dd.zdd_union(zp, zq))),
            ("zdd_intersect", K::Zdd, Box::new(|dd| dd.zdd_intersect(zp, zq))),
            ("zdd_diff", K::Zdd, Box::new(|dd| dd.zdd_diff(zp, zq))),
            ("zdd_ite", K::Zdd, Box::new(|dd| dd.zdd_ite(zp, zq, zr))),
            ("zdd_product", K::Zdd, Box::new(|dd| dd.zdd_product(zp, zq))),
            ("zdd_unate_product", K::Zdd, Box::new(|dd| dd.zdd_unate_product(zp, zr))),
            ("zdd_weak_div", K::Zdd, Box::new(|dd| dd.zdd_weak_div(zp, zd))),
            ("zdd_weak_div_f", K::Zdd, Box::new(|dd| dd.zdd_weak_div_f(zp, zd))),
            ("zdd_divide", K::Zdd, Box::new(|dd| dd.zdd_divide(zp, zd))),
            ("zdd_divide_f", K::Zdd, Box::new(|dd| dd.zdd_divide_f(zp, zd))),
            ("zdd_change", K::Zdd, Box::new(|dd| dd.zdd_change(zp, v))),
            ("zdd_subset0", K::Zdd, Box::new(|dd| dd.zdd_subset0(zq, v))),
            ("zdd_subset1", K::Zdd, Box::new(|dd| dd.zdd_subset1(zq, v))),
        ];
        for (name, k, op) in &ops {
            let r1 = op(&mut dd).unwrap_or_else(|| panic!("{}: NULL", name));
            dd.ref_(r1);
            let (l0, h0) = (dd.read_cache_look_ups(), dd.read_cache_hits());
            let r2 = op(&mut dd).unwrap();
            let (dl, dh) = (dd.read_cache_look_ups() - l0, dd.read_cache_hits() - h0);
            assert_eq!(r1, r2, "{}: different results", name);
            assert!(dl >= 1.0, "{}: the repeated call made no cache lookup", name);
            assert_eq!(dl - dh, 0.0, "{}: the repeated call missed the cache ({} lookups)", name, dl);
            // Answered at the top (Cudd_addRestrict first abstracts the care
            // set: several lookups, all hits).
            if *name != "add_restrict" {
                assert_eq!(dl, 1.0, "{}: the repeated call made {} cache lookups", name, dl);
            }
            let w = worst.entry(name).or_default();
            *w = w.max(dl);
            if *k == K::Zdd {
                dd.recursive_deref_zdd(r1);
            } else {
                dd.recursive_deref(r1);
            }
        }
        // Cudd_zddIsop: two results (BDD and ZDD cover).
        let (b1, z1) = dd.zdd_isop(l, u).unwrap();
        dd.ref_(b1);
        dd.ref_(z1);
        let (l0, h0) = (dd.read_cache_look_ups(), dd.read_cache_hits());
        let (b2, z2) = dd.zdd_isop(l, u).unwrap();
        let (dl, dh) = (dd.read_cache_look_ups() - l0, dd.read_cache_hits() - h0);
        assert_eq!((b1, z1), (b2, z2), "zdd_isop: different results");
        assert!(dl >= 1.0 && dl == dh, "zdd_isop: {} lookups, {} hits", dl, dh);
        dd.recursive_deref(b1);
        dd.recursive_deref_zdd(z1);
        for _ in 0..2 {
            for &(n, k) in &held {
                if k == K::Zdd {
                    dd.recursive_deref_zdd(n);
                } else {
                    dd.recursive_deref(n);
                }
            }
        }
    }
    assert_eq!(dd.check_zero_ref(), 0);
    assert_invariants(&mut dd);
    eprintln!("second call: worst number of lookups per operation: {:?}", worst);
}

/*---------------------------------------------------------------------------*/
/* ZDD set-family oracle                                                     */
/*---------------------------------------------------------------------------*/

/// A set family over `V` variables as a membership table over the 2^V
/// subsets (bit i of the subset index = variable i).
type Fam = Vec<bool>;
const V: usize = 6;

fn fam_of(dd: &DdManager, f: DdNode) -> Fam {
    // Enumerate the paths (a variable skipped on a path is absent from the
    // set).
    fn walk(dd: &DdManager, f: DdNode, set: usize, out: &mut Fam) {
        let zero = dd.read_zero();
        let one = dd.read_one();
        if f == zero {
            return;
        }
        if f == one {
            out[set] = true;
            return;
        }
        let i = dd.node_read_index(f) as usize;
        walk(dd, dd.t(f), set | (1 << i), out);
        walk(dd, dd.e(f), set, out);
    }
    let mut out = vec![false; 1 << V];
    walk(dd, f, 0, &mut out);
    out
}

fn sets_of(t: &Fam) -> Vec<Vec<usize>> {
    (0..t.len()).filter(|&s| t[s]).map(|s| (0..V).filter(|&i| (s >> i) & 1 == 1).collect()).collect()
}

fn random_fam(rng: &mut Rng, density: usize) -> Fam {
    (0..1usize << V).map(|_| rng.below(density) == 0).collect()
}

/// ZDD operations against set-family truth tables. The manager starts with
/// no ZDD variables: `Cudd_zddIthVar`/`Cudd_zddChange` create them
/// (`cuddResizeTableZdd`). A 64-slot cache makes `cuddCacheLookup*Zdd`
/// resolve many collisions, and the families are released and rebuilt every
/// round so that dead ZDD nodes are reclaimed and collected.
#[test]
fn zdd_set_family_oracle() {
    let mut dd = DdManager::init(0, 0, 8, 64, 0).unwrap();
    let mut rng = Rng(0x2dd_f00d);
    let full = (1usize << V) - 1;
    for round in 0..30 {
        let density = 2 + round % 4;
        let (tp, tq, tr) = (random_fam(&mut rng, density), random_fam(&mut rng, density), random_fam(&mut rng, density));
        let p = family(&mut dd, &sets_of(&tp));
        dd.ref_(p);
        let q = family(&mut dd, &sets_of(&tq));
        dd.ref_(q);
        let r = family(&mut dd, &sets_of(&tr));
        dd.ref_(r);
        assert_eq!(dd.read_zdd_size(), V as i32, "ZDD variables created on demand");
        assert_eq!(fam_of(&dd, p), tp, "family construction");
        assert_eq!(dd.zdd_count(p) as usize, tp.iter().filter(|&&b| b).count(), "Cudd_zddCount");
        // A small divisor: one set of q with at most two elements.
        let dsets: Vec<Vec<usize>> = sets_of(&tq).into_iter().filter(|s| !s.is_empty()).take(1).map(|s| s.into_iter().take(2).collect()).collect();
        let tdiv: Fam = {
            let mut t = vec![false; 1 << V];
            for s in &dsets {
                t[s.iter().map(|&i| 1usize << i).sum::<usize>()] = true;
            }
            t
        };
        let div = family(&mut dd, &dsets);
        dd.ref_(div);
        let v = rng.below(V);
        let bit = 1usize << v;
        let map = |f: &dyn Fn(usize) -> bool| -> Fam { (0..1usize << V).map(f).collect() };
        type Zop = Box<dyn Fn(&mut DdManager) -> Option<DdNode>>;
        let checks: Vec<(&str, Zop, Fam)> = vec![
            ("union", Box::new(move |dd| dd.zdd_union(p, q)), map(&|s| tp[s] || tq[s])),
            ("intersect", Box::new(move |dd| dd.zdd_intersect(p, q)), map(&|s| tp[s] && tq[s])),
            ("diff", Box::new(move |dd| dd.zdd_diff(p, q)), map(&|s| tp[s] && !tq[s])),
            ("ite", Box::new(move |dd| dd.zdd_ite(p, q, r)), map(&|s| if tp[s] { tq[s] } else { tr[s] })),
            ("change", Box::new(move |dd| dd.zdd_change(p, v as i32)), map(&|s| tp[s ^ bit])),
            ("subset1", Box::new(move |dd| dd.zdd_subset1(p, v as i32)), map(&|s| s & bit == 0 && tp[s | bit])),
            ("subset0", Box::new(move |dd| dd.zdd_subset0(p, v as i32)), map(&|s| s & bit == 0 && tp[s])),
            (
                "unate_product",
                Box::new(move |dd| dd.zdd_unate_product(p, q)),
                map(&|s| (0..=full).any(|a| tp[a] && a & !s == 0 && (0..=full).any(|b| tq[b] && b & !s == 0 && a | b == s))),
            ),
            (
                "divide",
                Box::new(move |dd| dd.zdd_divide(p, div)),
                // q = { s : for all c in div: s & c = {} and s | c in p }
                map(&|s| (0..=full).filter(|&c| tdiv[c]).all(|c| s & c == 0 && tp[s | c])),
            ),
        ];
        for (name, op, want) in checks {
            let res = op(&mut dd).unwrap_or_else(|| panic!("zdd {}: NULL", name));
            dd.ref_(res);
            assert_eq!(fam_of(&dd, res), want, "round {}: zdd {}", round, name);
            dd.recursive_deref_zdd(res);
        }
        for f in [p, q, r, div] {
            dd.recursive_deref_zdd(f);
        }
    }
    eprintln!(
        "zdd oracle: {} garbage collections, {} ZDD variables, {} cache slots",
        dd.read_garbage_collections(),
        dd.read_zdd_size(),
        dd.read_cache_slots()
    );
    assert!(dd.read_garbage_collections() > 0, "no garbage collection");
    assert_eq!(dd.check_zero_ref(), 0);
    assert_invariants(&mut dd);
}

/// `Cudd_zddPortFromBdd`/`Cudd_zddPortToBdd` and `Cudd_zddIsop` against
/// BDD truth tables.
#[test]
fn zdd_port_and_isop_oracle() {
    let mut dd = DdManager::init(V as u32, 0, 16, 256, 0).unwrap();
    let x: Vec<DdNode> = (0..V).map(|i| dd.bdd_ith_var(i as i32).unwrap()).collect();
    let mut rng = Rng(77_001);
    // One ZDD variable per BDD variable: ports.
    assert_eq!(dd.zdd_vars_from_bdd_vars(1), 1);
    for _ in 0..10 {
        let t = random_table(&mut rng, V);
        let f = build(&mut dd, &x, &t);
        dd.ref_(f);
        let z = dd.zdd_port_from_bdd(f).unwrap();
        dd.ref_(z);
        // The family of the minterms of f (BDD variable i = ZDD variable i).
        assert_eq!(fam_of(&dd, z), t, "zddPortFromBdd");
        let b = dd.zdd_port_to_bdd(z).unwrap();
        dd.ref_(b);
        assert_eq!(b, f, "zddPortToBdd(zddPortFromBdd(f)) != f");
        dd.recursive_deref(b);
        dd.recursive_deref_zdd(z);
        dd.recursive_deref(f);
    }
    assert_eq!(dd.check_zero_ref(), 0);
    assert_invariants(&mut dd);

    // Two ZDD variables per BDD variable: covers.
    let mut dd = DdManager::init(V as u32, 0, 16, 256, 0).unwrap();
    let x: Vec<DdNode> = (0..V).map(|i| dd.bdd_ith_var(i as i32).unwrap()).collect();
    assert_eq!(dd.zdd_vars_from_bdd_vars(2), 1);
    for _ in 0..10 {
        let (t1, t2) = (random_table(&mut rng, V), random_table(&mut rng, V));
        let lo: Vec<bool> = t1.iter().zip(&t2).map(|(&a, &b)| a && b).collect();
        let hi: Vec<bool> = t1.iter().zip(&t2).map(|(&a, &b)| a || b).collect();
        let l = build(&mut dd, &x, &lo);
        dd.ref_(l);
        let u = build(&mut dd, &x, &hi);
        dd.ref_(u);
        let (b, z) = dd.zdd_isop(l, u).unwrap();
        dd.ref_(b);
        dd.ref_(z);
        let tb = truth_table(&dd, b, V);
        for m in 0..1usize << V {
            assert!(!lo[m] || tb[m], "zddIsop: below the lower bound");
            assert!(!tb[m] || hi[m], "zddIsop: above the upper bound");
        }
        // Each set of the cover is a cube (2i: x_i, 2i+1: !x_i) implying b.
        let cover = dd.make_bdd_from_zdd_cover(z).unwrap();
        dd.ref_(cover);
        assert_eq!(cover, b, "zddIsop: the ZDD cover is not the BDD result");
        let bi = dd.bdd_isop(l, u).unwrap();
        assert_eq!(bi, b, "bddIsop and zddIsop differ");
        dd.recursive_deref(cover);
        dd.recursive_deref(b);
        dd.recursive_deref_zdd(z);
        dd.recursive_deref(l);
        dd.recursive_deref(u);
    }
    assert_eq!(dd.check_zero_ref(), 0);
    assert_invariants(&mut dd);
}

/*---------------------------------------------------------------------------*/
/* Cudd_addTimes with infinite leaves                                        */
/*---------------------------------------------------------------------------*/

/// Leaf value of an ADD under an assignment.
fn leaf(dd: &DdManager, f: DdNode, m: usize, n: usize) -> f64 {
    let inputs: Vec<i32> = (0..dd.read_size().max(n as i32) as usize).map(|i| ((m >> i) & 1) as i32).collect();
    dd.v(dd.eval(f, &inputs))
}

/// `Cudd_addTimes`: the terminal case returns the constant 0 as soon as one
/// operand is 0, before any arithmetic, so 0 * (+-inf) = 0 everywhere (IEEE
/// would give NaN). No NaN leaf ever appears.
#[test]
fn add_times_infinite_leaves() {
    let mut dd = DdManager::init(3, 0, 16, 256, 0).unwrap();
    let x: Vec<DdNode> = (0..3).map(|i| dd.add_ith_var(i).unwrap()).collect();
    for &v in &x {
        dd.ref_(v);
    }
    let pinf = dd.read_plus_infinity();
    let minf = dd.read_minus_infinity();
    let zero = dd.read_zero();
    let one = dd.read_one();
    let two = dd.add_const(2.0).unwrap();
    dd.ref_(two);
    // f = x0 ? +inf : (x1 ? -inf : 2)
    let g1 = dd.add_ite(x[1], minf, two).unwrap();
    dd.ref_(g1);
    let f = dd.add_ite(x[0], pinf, g1).unwrap();
    dd.ref_(f);
    // z = x2 ? 0 : 1 (0 where f is infinite for half of the assignments)
    let z = dd.add_ite(x[2], zero, one).unwrap();
    dd.ref_(z);
    let fv = |m: usize| -> f64 {
        if m & 1 == 1 {
            f64::INFINITY
        } else if m & 2 == 2 {
            f64::NEG_INFINITY
        } else {
            2.0
        }
    };
    for (lhs, rhs) in [(zero, f), (f, zero)] {
        let r = dd.add_apply(DdAop::Times, lhs, rhs).unwrap();
        assert_eq!(r, zero, "Times with the constant 0 must be the constant 0");
    }
    for (lhs, rhs) in [(z, f), (f, z)] {
        let r = dd.add_apply(DdAop::Times, lhs, rhs).unwrap();
        dd.ref_(r);
        for m in 0..8usize {
            let want = if m & 4 == 4 { 0.0 } else { fv(m) };
            let got = leaf(&dd, r, m, 3);
            assert!(!got.is_nan(), "NaN leaf at {}", m);
            assert_eq!(got, want, "Times(z, f) at assignment {}", m);
        }
        dd.recursive_deref(r);
    }
    // inf * -inf = -inf; inf * 2 = inf (ordinary IEEE products).
    let r = dd.add_apply(DdAop::Times, pinf, minf).unwrap();
    assert_eq!(r, minf);
    let r = dd.add_apply(DdAop::Times, pinf, two).unwrap();
    assert_eq!(r, pinf);
    for n in [f, g1, z, two, x[0], x[1], x[2]] {
        dd.recursive_deref(n);
    }
    assert_eq!(dd.check_zero_ref(), 0);
    assert_invariants(&mut dd);
}

fn hook_ok(_dd: &mut DdManager, _s: &str, _p: usize) -> i32 {
    1
}

/// A pre-GC hook returning 1 lets the collection run (cuddGarbageCollect;
/// mutation survivor M066). The collection is forced by the preprocessing
/// of Cudd_ReduceHeap.
#[test]
fn pre_gc_hook_returning_one_lets_collection_run() {
    use cudd::{CuddHookType, CuddReorderingType};
    let mut dd = DdManager::init(N as u32, 0, 256, 1024, 0).unwrap();
    let x: Vec<DdNode> = (0..N).map(|i| dd.bdd_ith_var(i as i32).unwrap()).collect();
    assert_eq!(dd.add_hook(hook_ok, CuddHookType::PreGcHook), 1);
    let f = dd.bdd_and(x[0], x[3]).unwrap();
    dd.ref_(f);
    let g = dd.bdd_xor(f, x[5]).unwrap();
    dd.ref_(g);
    dd.recursive_deref(g);
    assert!(dd.read_dead() > 0);
    let gcs = dd.read_garbage_collections();
    assert_eq!(dd.reduce_heap(CuddReorderingType::Sift, 0), 1);
    assert_eq!(dd.read_garbage_collections(), gcs + 1);
    assert_eq!(dd.read_dead(), 0);
    assert_eq!(truth_table(&dd, f, N), {
        let (a, b) = (var_table(0, N), var_table(3, N));
        a.iter().zip(&b).map(|(p, q)| *p && *q).collect::<Vec<_>>()
    });
    assert_eq!(dd.remove_hook(hook_ok, CuddHookType::PreGcHook), 1);
    dd.recursive_deref(f);
    assert_eq!(dd.check_zero_ref(), 0);
    assert_invariants(&mut dd);
}

/// cuddDestroySubtables (public for testcudd.c): destroying the most recent
/// variables releases their projection functions (mutation survivor M041)
/// and is refused while the first of them is still used. (A refusal at a
/// later variable leaves the earlier projection functions dereferenced, as
/// in C: pinned in `difftest/tests/destroy_subtables.rs`.)
#[test]
fn destroy_subtables_releases_projection_functions() {
    let mut dd = DdManager::init(N as u32, 0, 256, 1024, 0).unwrap();
    let keys = dd.read_keys();
    let a = dd.bdd_ith_var(0).unwrap();
    let v = dd.bdd_ith_var(N as i32 - 2).unwrap();
    let f = dd.bdd_and(a, v).unwrap();
    dd.ref_(f);
    // Variable N-2 is still in use by f.
    assert_eq!(dd.cudd_destroy_subtables(2), 0);
    assert_eq!(dd.read_size(), N as i32);
    let w = dd.bdd_ith_var(N as i32 - 1).unwrap();
    assert_eq!((dd.node_ref_count(v), dd.node_ref_count(w)), (2, 1));
    dd.recursive_deref(f);
    assert_eq!(dd.cudd_destroy_subtables(2), 1);
    assert_eq!(dd.read_size(), N as i32 - 2);
    assert_eq!(dd.read_keys(), keys - 2);
    assert_eq!(dd.read_dead(), 0);
    assert_eq!(dd.check_zero_ref(), 0);
    assert_invariants(&mut dd);
    // The variables can be created again.
    let w = dd.bdd_ith_var(N as i32 - 1).unwrap();
    assert_eq!(dd.read_size(), N as i32);
    assert_eq!(dd.dag_size(w), 2);
    assert_invariants(&mut dd);
}

/// Calls `op` twice; the second call must return the same handle with at
/// least one cache lookup and no miss.
fn assert_second_call_hits(dd: &mut DdManager, name: &str, op: &dyn Fn(&mut DdManager) -> Option<DdNode>) {
    let r1 = op(dd).unwrap();
    dd.ref_(r1);
    let (l0, h0) = (dd.read_cache_look_ups(), dd.read_cache_hits());
    let r2 = op(dd).unwrap();
    let (dl, dh) = (dd.read_cache_look_ups() - l0, dd.read_cache_hits() - h0);
    assert_eq!(r1, r2, "{}: different results", name);
    assert!(dl >= 1.0, "{}: the repeated call made no cache lookup", name);
    assert_eq!(dl, dh, "{}: the repeated call missed the cache ({} lookups)", name, dl);
    dd.recursive_deref(r1);
}

/// Second part of the cache contract: the operand normalisations that only
/// serve cache efficiency, the "cache only shared operands" rule, and the
/// cache resize (perf-only survivors of the mutation study: M018, M038,
/// M086, M103, M112, M129). C behaves the same way: these are the
/// conditions under which `cuddCacheLookup*` sees the key `cuddCacheInsert*`
/// stored. (`bddVarToCanonical` is used by `Cudd_bddIteConstant`; the ITE
/// recursion uses `bddVarToCanonicalSimple`.)
#[test]
fn cache_normalisation_contract() {
    let mut dd = DdManager::init(N as u32, 0, cudd::CUDD_UNIQUE_SLOTS, 64, 0).unwrap();
    let x: Vec<DdNode> = (0..N).map(|i| dd.bdd_ith_var(i as i32).unwrap()).collect();
    let mut rng = Rng(0x5eed_cafe);
    let mut fresh = |dd: &mut DdManager| {
        let t = random_table(&mut rng, N);
        build(dd, &x, &t)
    };
    let (a, b, c, d) = (fresh(&mut dd), fresh(&mut dd), fresh(&mut dd), fresh(&mut dd));
    for n in [a, b, c, d] {
        dd.ref_(n);
    }
    let cube = x[N - 1];

    // (1) Commutative operands are ordered before the cache is used:
    // and_abstract(g, f) finds and_abstract(f, g) (M086).
    dd.ref_(a);
    dd.ref_(b); // shared: ref 2
    let r1 = dd.bdd_and_abstract(a, b, cube).unwrap();
    dd.ref_(r1);
    let (l0, h0) = (dd.read_cache_look_ups(), dd.read_cache_hits());
    let r2 = dd.bdd_and_abstract(b, a, cube).unwrap();
    let (dl, dh) = (dd.read_cache_look_ups() - l0, dd.read_cache_hits() - h0);
    assert_eq!(r1, r2);
    assert!(dl >= 1.0 && dl == dh, "and_abstract(g, f): {} lookups, {} hits", dl, dh);
    dd.recursive_deref(r1);

    // (2) and_abstract and NPAnd use the cache when at least one operand is
    // shared (ref != 1), whichever it is (M103, M112, M129): c has ref 1,
    // d has ref 2, then the other way round.
    dd.ref_(d);
    for round in 0..2 {
        assert_eq!(dd.node_ref_count(c), 1 + round);
        assert_eq!(dd.node_ref_count(d), 2 - round);
        assert_second_call_hits(&mut dd, "and_abstract", &|dd| dd.bdd_and_abstract(c, d, cube));
        assert_second_call_hits(&mut dd, "np_and", &|dd| dd.bdd_np_and(c, d));
        if round == 0 {
            dd.ref_(c);
            dd.deref(d);
        }
    }

    // (3) ITE(F, 1, H) is normalised to put the higher variable first, so
    // ite(h, 1, f) finds ite(f, 1, h) (bddVarToCanonical, M018).
    let f = {
        let t = dd.bdd_and(x[2], x[4]).unwrap();
        dd.ref_(t);
        let f = dd.bdd_or(t, x[5]).unwrap();
        dd.ref_(f);
        dd.recursive_deref(t);
        f
    };
    let h = dd.bdd_and(x[0], x[3]).unwrap();
    dd.ref_(h);
    assert!(!h.is_complement());
    let one = dd.read_one();
    let r1 = dd.bdd_ite(f, one, h).unwrap();
    dd.ref_(r1);
    let (l0, h0) = (dd.read_cache_look_ups(), dd.read_cache_hits());
    let r2 = dd.bdd_ite(h, one, f).unwrap();
    let (dl, dh) = (dd.read_cache_look_ups() - l0, dd.read_cache_hits() - h0);
    assert_eq!(r1, r2);
    assert!(dl >= 1.0 && dl == dh, "ite(h, 1, f): {} lookups, {} hits", dl, dh);
    dd.recursive_deref(r1);
    // Cudd_bddIteConstant normalises with the full bddVarToCanonical
    // (ITE(F, 1, H) = ITE(H, 1, F) with the higher variable first, M018).
    let r1 = dd.bdd_ite_constant(f, one, h);
    let (l0, h0) = (dd.read_cache_look_ups(), dd.read_cache_hits());
    let r2 = dd.bdd_ite_constant(h, one, f);
    let (dl, dh) = (dd.read_cache_look_ups() - l0, dd.read_cache_hits() - h0);
    assert_eq!(r1, r2);
    assert_eq!(r1, cudd::DD_NON_CONSTANT);
    assert!(dl >= 1.0 && dl == dh, "ite_constant(h, 1, f): {} lookups, {} hits", dl, dh);

    // (4) A cache resize keeps the cached results (cuddCacheResize, M038):
    // cache X, make the cache grow with a hit-heavy workload whose misses
    // insert one entry each, then X must still hit.
    let rx = dd.bdd_xor(a, b).unwrap();
    dd.ref_(rx);
    let slots = dd.read_cache_slots();
    let pairs: Vec<(usize, usize)> = (0..N).flat_map(|i| (i + 1..N).map(move |j| (i, j))).collect();
    let mut k = 0;
    while dd.read_cache_slots() == slots {
        for _ in 0..8 {
            let r = dd.bdd_and_abstract(a, b, cube).unwrap(); // hit
            dd.ref_(r);
            dd.recursive_deref(r);
        }
        // One miss: a new conjunction of two literals (one insert).
        let (i, j) = pairs[k % pairs.len()];
        let (p, q) = (x[i].not_cond(k / pairs.len() % 2 == 1), x[j].not_cond(k / pairs.len() / 2 % 2 == 1));
        let r = dd.bdd_and(p, q).unwrap();
        dd.ref_(r);
        dd.recursive_deref(r);
        k += 1;
        assert!(k < 4 * pairs.len(), "the cache never grew");
    }
    let (l0, h0) = (dd.read_cache_look_ups(), dd.read_cache_hits());
    let r2 = dd.bdd_xor(a, b).unwrap();
    let (dl, dh) = (dd.read_cache_look_ups() - l0, dd.read_cache_hits() - h0);
    assert_eq!(rx, r2);
    assert!(dl >= 1.0 && dl == dh, "xor after the cache resize: {} lookups, {} hits", dl, dh);
    dd.recursive_deref(rx);

    for n in [a, a, b, b, c, c, d, f, h] {
        dd.recursive_deref(n);
    }
    assert_eq!(dd.check_zero_ref(), 0);
    assert_invariants(&mut dd);
}
