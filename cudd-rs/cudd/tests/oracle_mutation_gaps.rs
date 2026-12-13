//! Targeted tests added by the mutation study (`verif/MUTATION_REPORT.md`).
//! Each test closes a gap that let injected bugs survive the oracle,
//! difftest and golden suites:
//!
//! * `ops_retry_after_forced_reordering`: the public BDD entry points of
//!   cuddBddIte.c, cuddBddAbs.c, cuddAndAbs.c, cuddCompose.c, cuddGenCof.c
//!   and the `Cudd_addApply`/`Cudd_addMonadicApply`/`Cudd_addConstrain`/
//!   `Cudd_addGeneralVectorCompose` wrappers are each
//!   called right after `Cudd_SetNextReordering(0)`, so automatic
//!   reordering fires inside the operation and the C `do { reordered = 0;
//!   ... } while (reordered == 1)` retry loop must run. Without the retry
//!   the operation returns NULL. The other suites only reorder inside
//!   `Cudd_bddAnd`/`Cudd_bddIte`/`Cudd_bddXor`.
//! * `cache_grows_under_hits`: `cuddCacheLookup*` must resize a small
//!   cache when the hit rate is high (cache size is only a "soft" counter in
//!   the difftest, and the lockstep runs use the default cache size).

mod common;

use common::*;
use cudd::{CuddReorderingType as R, DdAop, DdMaop, DdManager, DdNode, DD_NON_CONSTANT};

const N: usize = 8;

type Table = Vec<bool>;

fn build(dd: &mut DdManager, vars: &[DdNode], t: &[bool]) -> DdNode {
    // Shannon expansion on variable `k` (bit k of the assignment index).
    fn rec(dd: &mut DdManager, vars: &[DdNode], t: &[bool], k: usize) -> DdNode {
        if t.len() == 1 {
            return if t[0] { dd.read_one() } else { dd.read_logic_zero() };
        }
        let lo: Vec<bool> = t.iter().step_by(2).copied().collect();
        let hi: Vec<bool> = t.iter().skip(1).step_by(2).copied().collect();
        let e = rec(dd, vars, &lo, k + 1);
        dd.ref_(e);
        let th = rec(dd, vars, &hi, k + 1);
        dd.ref_(th);
        let r = dd.bdd_ite(vars[k], th, e).unwrap();
        dd.ref_(r);
        dd.recursive_deref(th);
        dd.recursive_deref(e);
        dd.deref(r);
        r
    }
    rec(dd, vars, t, 0)
}

fn random_table(rng: &mut Rng) -> Table {
    (0..1usize << N).map(|_| rng.below(3) == 0).collect()
}

fn exists(t: &[bool], cube: &[usize]) -> Table {
    (0..t.len())
        .map(|a| {
            let mut m = a;
            for &v in cube {
                m &= !(1 << v);
            }
            // OR over all completions of the cube variables.
            (0..1usize << cube.len()).any(|c| {
                let mut x = m;
                for (j, &v) in cube.iter().enumerate() {
                    if (c >> j) & 1 == 1 {
                        x |= 1 << v;
                    }
                }
                t[x]
            })
        })
        .collect()
}

fn map2(a: &[bool], b: &[bool], f: impl Fn(bool, bool) -> bool) -> Table {
    a.iter().zip(b).map(|(&x, &y)| f(x, y)).collect()
}

fn implies(a: &[bool], b: &[bool]) -> bool {
    a.iter().zip(b).all(|(&x, &y)| !x || y)
}

/// Every operation is run with `nextDyn = 0`: automatic sifting happens
/// inside it and its retry loop must deliver the full result.
#[test]
fn ops_retry_after_forced_reordering() {
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let vars: Vec<DdNode> = (0..N).map(|_| dd.bdd_new_var().unwrap()).collect();
    let mut rng = Rng(0x5eed_1234);
    let big = 1_000_000u32;
    let mut reordered_in: std::collections::BTreeMap<&'static str, u32> = Default::default();
    dd.autodyn_enable(R::Sift);
    for _round in 0..12 {
        let (ta, tb, tc) = (random_table(&mut rng), random_table(&mut rng), random_table(&mut rng));
        let a = build(&mut dd, &vars, &ta);
        dd.ref_(a);
        let b = build(&mut dd, &vars, &tb);
        dd.ref_(b);
        let c = build(&mut dd, &vars, &tc);
        dd.ref_(c);
        let cube_vars: Vec<usize> = (0..N).filter(|_| rng.below(2) == 0).collect();
        let cv: Vec<DdNode> = cube_vars.iter().map(|&i| vars[i]).collect();
        let cube = dd.bdd_compute_cube(&cv, None, cv.len() as i32).unwrap();
        dd.ref_(cube);
        let x = rng.below(N);
        let y = (x + 1 + rng.below(N - 1)) % N;
        // permutation swapping x and y
        let mut perm: Vec<i32> = (0..N as i32).collect();
        perm.swap(x, y);
        let swap_tab = |t: &Table| -> Table {
            (0..t.len())
                .map(|m| {
                    let (bx, by) = ((m >> x) & 1, (m >> y) & 1);
                    t[(m & !(1 << x) & !(1 << y)) | (by << x) | (bx << y)]
                })
                .collect()
        };
        let and_ab = map2(&ta, &tb, |p, q| p && q);
        let ex_a = exists(&ta, &cube_vars);
        let compose_ab = (0..ta.len())
            .map(|m| {
                let bit = tb[m] as usize;
                ta[(m & !(1 << x)) | (bit << x)]
            })
            .collect::<Table>();

        type Check = Box<dyn Fn(&Table) -> bool>;
        let exact = |t: Table| -> Check { Box::new(move |r: &Table| *r == t) };
        let cases: Vec<(&'static str, Check)> = vec![
            ("bdd_ite", exact((0..ta.len()).map(|i| if ta[i] { tb[i] } else { tc[i] }).collect())),
            ("bdd_ite_limit", exact((0..ta.len()).map(|i| if tb[i] { tc[i] } else { ta[i] }).collect())),
            ("bdd_and", exact(and_ab.clone())),
            ("bdd_and_limit", exact(map2(&tb, &tc, |p, q| p && q))),
            ("bdd_or", exact(map2(&ta, &tb, |p, q| p || q))),
            ("bdd_or_limit", exact(map2(&tb, &tc, |p, q| p || q))),
            ("bdd_nand", exact(map2(&ta, &tb, |p, q| !(p && q)))),
            ("bdd_nor", exact(map2(&ta, &tb, |p, q| !(p || q)))),
            ("bdd_xor", exact(map2(&ta, &tb, |p, q| p != q))),
            ("bdd_xnor", exact(map2(&ta, &tc, |p, q| p == q))),
            ("bdd_xnor_limit", exact(map2(&tb, &tc, |p, q| p == q))),
            ("bdd_intersect", {
                let ab = and_ab.clone();
                Box::new(move |r: &Table| implies(r, &ab) && (r.iter().any(|&v| v) == ab.iter().any(|&v| v)))
            }),
            ("bdd_exist_abstract", exact(ex_a.clone())),
            ("bdd_exist_abstract_limit", exact(exists(&tb, &cube_vars))),
            ("bdd_univ_abstract", exact({
                let na: Table = ta.iter().map(|&v| !v).collect();
                exists(&na, &cube_vars).iter().map(|&v| !v).collect()
            })),
            ("bdd_xor_exist_abstract", exact(exists(&map2(&ta, &tb, |p, q| p != q), &cube_vars))),
            ("bdd_and_abstract", exact(exists(&and_ab, &cube_vars))),
            ("bdd_and_abstract_limit", exact(exists(&map2(&tb, &tc, |p, q| p && q), &cube_vars))),
            ("bdd_boolean_diff", exact((0..ta.len()).map(|m| ta[m | (1 << x)] != ta[m & !(1 << x)]).collect())),
            ("bdd_compose", exact(compose_ab.clone())),
            ("bdd_vector_compose", exact(compose_ab.clone())),
            ("bdd_permute", exact(swap_tab(&ta))),
            ("bdd_swap_variables", exact(swap_tab(&tb))),
            ("bdd_constrain", {
                let (ta2, tb2) = (ta.clone(), tb.clone());
                Box::new(move |r: &Table| (0..r.len()).all(|m| !tb2[m] || r[m] == ta2[m]))
            }),
            ("bdd_restrict", {
                let (ta2, tb2) = (ta.clone(), tb.clone());
                Box::new(move |r: &Table| (0..r.len()).all(|m| !tb2[m] || r[m] == ta2[m]))
            }),
            ("bdd_li_compaction", {
                let (ta2, tb2) = (ta.clone(), tb.clone());
                Box::new(move |r: &Table| (0..r.len()).all(|m| !tb2[m] || r[m] == ta2[m]))
            }),
            ("bdd_minimize", {
                let (ta2, tb2) = (ta.clone(), tb.clone());
                Box::new(move |r: &Table| (0..r.len()).all(|m| !tb2[m] || r[m] == ta2[m]))
            }),
            ("bdd_np_and", {
                let (ab, ta2) = (and_ab.clone(), ta.clone());
                Box::new(move |r: &Table| implies(&ab, r) && implies(r, &ta2))
            }),
            ("bdd_var_map", exact(swap_tab(&tc))),
            ("bdd_squeeze", {
                let (l, u) = (and_ab.clone(), ta.clone());
                Box::new(move |r: &Table| implies(&l, r) && implies(r, &u))
            }),
            ("bdd_interpolate", {
                let (l, u) = (and_ab.clone(), ta.clone());
                Box::new(move |r: &Table| implies(&l, r) && implies(r, &u))
            }),
        ];
        for (name, check) in cases {
            assert_invariants(&mut dd);
            let before = dd.read_reorderings();
            dd.set_next_reordering(0);
            let r = match name {
                "bdd_ite" => dd.bdd_ite(a, b, c),
                "bdd_ite_limit" => dd.bdd_ite_limit(b, c, a, big),
                "bdd_and" => dd.bdd_and(a, b),
                "bdd_and_limit" => dd.bdd_and_limit(b, c, big),
                "bdd_or" => dd.bdd_or(a, b),
                "bdd_or_limit" => dd.bdd_or_limit(b, c, big),
                "bdd_nand" => dd.bdd_nand(a, b),
                "bdd_nor" => dd.bdd_nor(a, b),
                "bdd_xor" => dd.bdd_xor(a, b),
                "bdd_xnor" => dd.bdd_xnor(a, c),
                "bdd_xnor_limit" => dd.bdd_xnor_limit(b, c, big),
                "bdd_intersect" => dd.bdd_intersect(a, b),
                "bdd_exist_abstract" => dd.bdd_exist_abstract(a, cube),
                "bdd_exist_abstract_limit" => dd.bdd_exist_abstract_limit(b, cube, big),
                "bdd_univ_abstract" => dd.bdd_univ_abstract(a, cube),
                "bdd_xor_exist_abstract" => dd.bdd_xor_exist_abstract(a, b, cube),
                "bdd_and_abstract" => dd.bdd_and_abstract(a, b, cube),
                "bdd_and_abstract_limit" => dd.bdd_and_abstract_limit(b, c, cube, big),
                "bdd_boolean_diff" => dd.bdd_boolean_diff(a, x as i32),
                "bdd_compose" => dd.bdd_compose(a, b, x as i32),
                "bdd_vector_compose" => {
                    let mut vec: Vec<DdNode> = (0..N).map(|i| vars[i]).collect();
                    vec[x] = b;
                    dd.bdd_vector_compose(a, &vec)
                }
                "bdd_permute" => dd.bdd_permute(a, &perm),
                "bdd_swap_variables" => dd.bdd_swap_variables(b, &[vars[x]], &[vars[y]], 1),
                "bdd_constrain" => dd.bdd_constrain(a, b),
                "bdd_restrict" => dd.bdd_restrict(a, b),
                "bdd_li_compaction" => dd.bdd_li_compaction(a, b),
                "bdd_minimize" => dd.bdd_minimize(a, b),
                "bdd_np_and" => dd.bdd_np_and(a, b),
                "bdd_var_map" => {
                    let mut xs: Vec<DdNode> = vars.clone();
                    let ys: Vec<DdNode> = vars.clone();
                    xs.swap(x, y);
                    dd.set_var_map(&xs, &ys, N as i32);
                    let before = dd.read_reorderings();
                    dd.set_next_reordering(0);
                    let r = dd.bdd_var_map(c);
                    *reordered_in.entry(name).or_default() += dd.read_reorderings() - before;
                    let r = r.unwrap_or_else(|| panic!("{} returned NULL after a reordering", name));
                    dd.ref_(r);
                    assert!(check(&truth_table(&dd, r, N)), "{}: wrong result", name);
                    dd.recursive_deref(r);
                    continue;
                }
                "bdd_squeeze" => {
                    let l = dd.bdd_and(a, b).unwrap();
                    dd.ref_(l);
                    let before = dd.read_reorderings();
                    dd.set_next_reordering(0);
                    let r = dd.bdd_squeeze(l, a);
                    *reordered_in.entry(name).or_default() += dd.read_reorderings() - before;
                    let r = r.unwrap_or_else(|| panic!("{} returned NULL after a reordering", name));
                    dd.ref_(r);
                    assert!(check(&truth_table(&dd, r, N)), "{}: wrong result", name);
                    dd.recursive_deref(r);
                    dd.recursive_deref(l);
                    continue;
                }
                "bdd_interpolate" => {
                    let l = dd.bdd_and(a, b).unwrap();
                    dd.ref_(l);
                    let before = dd.read_reorderings();
                    dd.set_next_reordering(0);
                    let r = dd.bdd_interpolate(l, a);
                    *reordered_in.entry(name).or_default() += dd.read_reorderings() - before;
                    let r = r.unwrap_or_else(|| panic!("{} returned NULL after a reordering", name));
                    dd.ref_(r);
                    assert!(check(&truth_table(&dd, r, N)), "{}: wrong result", name);
                    dd.recursive_deref(r);
                    dd.recursive_deref(l);
                    continue;
                }
                _ => unreachable!(),
            };
            *reordered_in.entry(name).or_default() += dd.read_reorderings() - before;
            let r = r.unwrap_or_else(|| panic!("{} returned NULL after a reordering", name));
            dd.ref_(r);
            assert!(check(&truth_table(&dd, r, N)), "{}: wrong result", name);
            dd.recursive_deref(r);
        }
        // ADD entry points with a retry loop (cuddAddApply.c, cuddGenCof.c).
        let fa = dd.bdd_to_add(a).unwrap();
        dd.ref_(fa);
        let fb = dd.bdd_to_add(b).unwrap();
        dd.ref_(fb);
        let fc = dd.bdd_to_add(c).unwrap();
        dd.ref_(fc);
        // 2a and b, so that the results have leaves other than 0 and 1.
        // `Cudd_addMinus` is left out on purpose: its terminal case calls
        // `cuddAddNegateRecur`, and when a reordering makes that call return
        // NULL, `cuddAddApplyRecur` takes the NULL for "no terminal case" and
        // goes on recursing with stale levels. C crashes there (SIGSEGV) and
        // the faithful port returns wrong values; see
        // `verif/MUTATION_REPORT.md` and `verif/minus_reorder.c`.
        let two = dd.add_const(2.0).unwrap();
        dd.ref_(two);
        let fa2 = dd.add_apply(DdAop::Times, two, fa).unwrap();
        dd.ref_(fa2);
        let num = |t: &Table, m: usize| if t[m] { 1.0 } else { 0.0 };
        let add_cases: Vec<(&'static str, DdAop, Box<dyn Fn(f64, f64) -> f64>)> = vec![
            ("add_apply(Plus)", DdAop::Plus, Box::new(|p, q| p + q)),
            ("add_apply(Times)", DdAop::Times, Box::new(|p, q| p * q)),
            ("add_apply(Maximum)", DdAop::Maximum, Box::new(|p: f64, q: f64| p.max(q))),
            ("add_apply(Minimum)", DdAop::Minimum, Box::new(|p: f64, q: f64| p.min(q))),
        ];
        let mut inputs = vec![0i32; dd.read_size() as usize];
        let mut eval = |dd: &DdManager, f: DdNode, m: usize| -> f64 {
            for (i, v) in inputs.iter_mut().enumerate().take(N) {
                *v = ((m >> i) & 1) as i32;
            }
            dd.v(dd.eval(f, &inputs))
        };
        for (name, op, spec) in &add_cases {
            let before = dd.read_reorderings();
            dd.set_next_reordering(0);
            let r = dd.add_apply(*op, fa2, fb);
            *reordered_in.entry(name).or_default() += dd.read_reorderings() - before;
            let r = r.unwrap_or_else(|| panic!("{} returned NULL after a reordering", name));
            dd.ref_(r);
            for m in 0..1usize << N {
                assert_eq!(eval(&dd, r, m), spec(2.0 * num(&ta, m), num(&tb, m)), "{}: wrong value", name);
            }
            dd.recursive_deref(r);
        }
        {
            // Cudd_addMonadicApply(Cudd_addLog) on 2a + 1 + b (positive leaves).
            let name = "add_monadic_apply(Log)";
            let one_add = dd.add_const(1.0).unwrap();
            dd.ref_(one_add);
            let s1 = dd.add_apply(DdAop::Plus, fa2, one_add).unwrap();
            dd.ref_(s1);
            let pos = dd.add_apply(DdAop::Plus, s1, fb).unwrap();
            dd.ref_(pos);
            let before = dd.read_reorderings();
            dd.set_next_reordering(0);
            let r = dd.add_monadic_apply(DdMaop::Log, pos);
            *reordered_in.entry(name).or_default() += dd.read_reorderings() - before;
            let r = r.unwrap_or_else(|| panic!("{} returned NULL after a reordering", name));
            dd.ref_(r);
            for m in 0..1usize << N {
                let want = (2.0 * num(&ta, m) + 1.0 + num(&tb, m)).ln();
                assert_eq!(eval(&dd, r, m), want, "{}: wrong value", name);
            }
            for f in [r, pos, s1, one_add] {
                dd.recursive_deref(f);
            }
        }
        {
            let name = "add_constrain";
            let before = dd.read_reorderings();
            dd.set_next_reordering(0);
            let r = dd.add_constrain(fa2, fc);
            *reordered_in.entry(name).or_default() += dd.read_reorderings() - before;
            let r = r.unwrap_or_else(|| panic!("{} returned NULL after a reordering", name));
            dd.ref_(r);
            for m in 0..1usize << N {
                if tc[m] {
                    assert_eq!(eval(&dd, r, m), 2.0 * num(&ta, m), "{}: wrong value on the care set", name);
                }
            }
            dd.recursive_deref(r);
        }
        {
            // Cudd_addGeneralVectorCompose: compare with the result computed
            // without reordering (ADDs are canonical, so equal functions give
            // equal handles in any order).
            let name = "add_general_vector_compose";
            let mut on: Vec<DdNode> = (0..N).map(|i| dd.add_ith_var(i as i32).unwrap()).collect();
            let mut off: Vec<DdNode> = Vec::new();
            for i in 0..N {
                dd.ref_(on[i]);
                let z = dd.add_cmpl(on[i]).unwrap();
                dd.ref_(z);
                off.push(z);
            }
            // substitute variable x by b (on) / not b (off)
            dd.recursive_deref(on[x]);
            dd.recursive_deref(off[x]);
            on[x] = fb;
            dd.ref_(fb);
            off[x] = dd.add_cmpl(fb).unwrap();
            dd.ref_(off[x]);
            let before = dd.read_reorderings();
            dd.set_next_reordering(0);
            let r = dd.add_general_vector_compose(fa2, &on, &off);
            *reordered_in.entry(name).or_default() += dd.read_reorderings() - before;
            let r = r.unwrap_or_else(|| panic!("{} returned NULL after a reordering", name));
            dd.ref_(r);
            dd.autodyn_disable();
            let expect = dd.add_vector_compose(fa2, &on).unwrap();
            dd.autodyn_enable(R::Sift);
            assert_eq!(r, expect, "{}: wrong result", name);
            dd.recursive_deref(r);
            for f in on.into_iter().chain(off) {
                dd.recursive_deref(f);
            }
        }
        for f in [fa, fb, fc, two, fa2] {
            dd.recursive_deref(f);
        }
        for f in [a, b, c, cube] {
            dd.recursive_deref(f);
        }
    }
    dd.autodyn_disable();
    assert_invariants(&mut dd);
    assert_eq!(dd.check_zero_ref(), 0, "references leaked");
    eprintln!("reorderings per operation: {:?}", reordered_in);
    for (name, k) in &reordered_in {
        assert!(*k > 0, "{}: automatic reordering never happened inside the call", name);
    }
}

/// `Cudd_bddCharToVect` with a reordering inside the call: the retry loop
/// must deliver the full vector. Reference counts are not checked here: after
/// a reordering, C's clean-up loop releases `vect[dd->invperm[j]]` with the
/// NEW `invperm`, i.e. not the slots it filled before the reordering (C reads
/// uninitialised memory there; the faithful port releases placeholder slots
/// and leaks the filled ones). See `verif/MUTATION_REPORT.md`.
#[test]
fn char_to_vect_retry_after_forced_reordering() {
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let vars: Vec<DdNode> = (0..N).map(|_| dd.bdd_new_var().unwrap()).collect();
    let mut rng = Rng(31337);
    dd.autodyn_enable(R::Sift);
    let mut reorderings = 0;
    for _round in 0..12 {
        let t = random_table(&mut rng);
        let f = build(&mut dd, &vars, &t);
        dd.ref_(f);
        let before = dd.read_reorderings();
        dd.set_next_reordering(0);
        let r = dd.bdd_char_to_vect(f);
        reorderings += dd.read_reorderings() - before;
        let r = r.expect("Cudd_bddCharToVect returned NULL after a reordering");
        assert_eq!(r.len(), N);
        // The image of the vector is f: every minterm of f is the image of
        // itself (Cudd_bddCharToVect is the identity on f's minterms).
        let mut inputs = vec![0i32; dd.read_size() as usize];
        for m in 0..1usize << N {
            if !t[m] {
                continue;
            }
            for (i, v) in inputs.iter_mut().enumerate().take(N) {
                *v = ((m >> i) & 1) as i32;
            }
            for (i, &g) in r.iter().enumerate() {
                assert_eq!(dd.eval(g, &inputs) == dd.read_one(), (m >> i) & 1 == 1, "vector is not the identity on f");
            }
        }
        for g in r {
            dd.recursive_deref(g);
        }
        dd.recursive_deref(f);
    }
    assert!(reorderings > 0, "no reordering happened inside Cudd_bddCharToVect");
}

/// `Cudd_addPermute` with a reordering inside the call: the retry must give
/// the permuted ADD. Reference counts are not checked: when
/// `cuddUniqueInter` for the projection variable returns NULL (here because
/// of the reordering), C's `cuddAddPermuteRecur` returns without releasing
/// `T` and `E` (`if (var == NULL) return(NULL);`), and the faithful port leaks
/// them too. See `verif/MUTATION_REPORT.md`.
#[test]
fn add_permute_retry_after_forced_reordering() {
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let vars: Vec<DdNode> = (0..N).map(|_| dd.bdd_new_var().unwrap()).collect();
    let mut rng = Rng(2718);
    dd.autodyn_enable(R::Sift);
    let mut reorderings = 0;
    for _round in 0..12 {
        let t = random_table(&mut rng);
        let f = build(&mut dd, &vars, &t);
        dd.ref_(f);
        let fa = dd.bdd_to_add(f).unwrap();
        dd.ref_(fa);
        let x = rng.below(N);
        let y = (x + 1 + rng.below(N - 1)) % N;
        let mut perm: Vec<i32> = (0..N as i32).collect();
        perm.swap(x, y);
        let before = dd.read_reorderings();
        dd.set_next_reordering(0);
        let r = dd.add_permute(fa, &perm);
        reorderings += dd.read_reorderings() - before;
        let r = r.expect("Cudd_addPermute returned NULL after a reordering");
        dd.ref_(r);
        let mut inputs = vec![0i32; dd.read_size() as usize];
        for m in 0..1usize << N {
            for (i, v) in inputs.iter_mut().enumerate().take(N) {
                *v = ((m >> i) & 1) as i32;
            }
            let (bx, by) = ((m >> x) & 1, (m >> y) & 1);
            let src = (m & !(1 << x) & !(1 << y)) | (by << x) | (bx << y);
            let want = if t[src] { 1.0 } else { 0.0 };
            assert_eq!(dd.v(dd.eval(r, &inputs)), want, "Cudd_addPermute: wrong value");
        }
        dd.recursive_deref(r);
        dd.recursive_deref(fa);
        dd.recursive_deref(f);
    }
    assert!(reorderings > 0, "no reordering happened inside Cudd_addPermute");
}

/// A small cache with a hit-heavy workload must grow (`cuddCacheResize`
/// called from the lookup miss path), and stay consistent.
#[test]
fn cache_grows_under_hits() {
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, 64, 0).unwrap();
    let vars: Vec<DdNode> = (0..N).map(|_| dd.bdd_new_var().unwrap()).collect();
    let initial = dd.read_cache_slots();
    let mut rng = Rng(99);
    let mut pool = Vec::new();
    for _ in 0..12 {
        let t = random_table(&mut rng);
        let f = build(&mut dd, &vars, &t);
        dd.ref_(f);
        pool.push((f, t));
    }
    // The same conjunctions repeatedly: almost every lookup hits.
    for _ in 0..40 {
        for i in 0..pool.len() {
            let j = (i + 1) % pool.len();
            let r = dd.bdd_and(pool[i].0, pool[j].0).unwrap();
            dd.ref_(r);
            assert_eq!(truth_table(&dd, r, N), map2(&pool[i].1, &pool[j].1, |p, q| p && q));
            dd.recursive_deref(r);
        }
    }
    assert!(
        dd.read_cache_slots() > initial,
        "cache never resized: {} slots, {} hits of {} lookups",
        dd.read_cache_slots(),
        dd.read_cache_hits(),
        dd.read_cache_look_ups()
    );
    for (f, _) in pool {
        dd.recursive_deref(f);
    }
    assert_invariants(&mut dd);
}

/// Cache contract: repeating an operation with the same operands must be
/// answered from the computed table, i.e. the second call has no cache miss
/// and performs at most two lookups (C stores the top-level result of every
/// operation below; skipping a `cuddCacheInsert*` or ignoring a lookup hit
/// makes the second call recompute, which the truth-table and lockstep
/// comparisons cannot see).
#[test]
fn repeated_call_is_a_cache_hit() {
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let vars: Vec<DdNode> = (0..N).map(|_| dd.bdd_new_var().unwrap()).collect();
    let mut rng = Rng(4711);
    let mut worst: std::collections::BTreeMap<&'static str, (f64, f64)> = Default::default();
    for _round in 0..10 {
        let mut fs = Vec::new();
        for _ in 0..3 {
            let t = random_table(&mut rng);
            let f = build(&mut dd, &vars, &t);
            dd.ref_(f);
            fs.push(f);
        }
        let (a, b, c) = (fs[0], fs[1], fs[2]);
        let cube_vars: Vec<DdNode> = (0..N).filter(|_| rng.below(2) == 0).map(|i| vars[i]).collect();
        let cube = dd.bdd_compute_cube(&cube_vars, None, cube_vars.len() as i32).unwrap();
        dd.ref_(cube);
        let x = rng.below(N) as i32;
        let fa = dd.bdd_to_add(a).unwrap();
        dd.ref_(fa);
        let fb = dd.bdd_to_add(b).unwrap();
        dd.ref_(fb);
        let l = dd.bdd_and(a, b).unwrap();
        dd.ref_(l);
        let fc = dd.bdd_to_add(c).unwrap();
        dd.ref_(fc);
        // g = a | b and h = !a | c make ITE(a, g, h) the constant 1;
        // ITE(x0, x0 | b, c) has a constant then-branch at the top.
        let g1 = dd.bdd_or(a, b).unwrap();
        dd.ref_(g1);
        let h1 = dd.bdd_or(a.not(), c).unwrap();
        dd.ref_(h1);
        let g2 = dd.bdd_or(vars[0], b).unwrap();
        dd.ref_(g2);
        let operands = [a, b, c, cube, fa, fb, l, fc, g1, h1, vars[0], g2];
        // C caches some results only when an operand is shared (ref != 1).
        for f in operands {
            dd.ref_(f);
        }
        type Op = fn(&mut DdManager, [DdNode; 12], i32) -> Option<DdNode>;
        let ops: Vec<(&'static str, Op)> = vec![
            ("bdd_and", |dd, o, _| dd.bdd_and(o[0], o[1])),
            ("bdd_xor", |dd, o, _| dd.bdd_xor(o[0], o[1])),
            ("bdd_ite", |dd, o, _| dd.bdd_ite(o[0], o[1], o[2])),
            ("bdd_ite_constant", |dd, o, _| Some(dd.bdd_ite_constant(o[0], o[1], o[2]))),
            ("bdd_ite_constant(tautology)", |dd, o, _| Some(dd.bdd_ite_constant(o[0], o[8], o[9]))),
            ("bdd_ite_constant(split)", |dd, o, _| Some(dd.bdd_ite_constant(o[10], o[11], o[2]))),
            ("bdd_leq", |dd, o, _| {
                let r = dd.bdd_leq(o[6].regular(), o[1].regular());
                Some(if r != 0 { dd.read_one() } else { dd.read_logic_zero() })
            }),
            ("bdd_intersect", |dd, o, _| dd.bdd_intersect(o[0], o[1])),
            ("bdd_exist_abstract", |dd, o, _| dd.bdd_exist_abstract(o[0], o[3])),
            ("bdd_xor_exist_abstract", |dd, o, _| dd.bdd_xor_exist_abstract(o[0], o[1], o[3])),
            ("bdd_and_abstract", |dd, o, _| dd.bdd_and_abstract(o[0], o[1], o[3])),
            ("bdd_boolean_diff", |dd, o, x| dd.bdd_boolean_diff(o[0], x)),
            ("bdd_compose", |dd, o, x| dd.bdd_compose(o[0], o[1], x)),
            ("bdd_constrain", |dd, o, _| dd.bdd_constrain(o[0], o[1])),
            ("bdd_restrict", |dd, o, _| dd.bdd_restrict(o[0], o[1])),
            ("bdd_np_and", |dd, o, _| dd.bdd_np_and(o[0], o[1])),
            ("bdd_interpolate", |dd, o, _| dd.bdd_interpolate(o[6], o[0])),
            ("add_apply(Plus)", |dd, o, _| dd.add_apply(DdAop::Plus, o[4], o[5])),
            ("add_apply(Times)", |dd, o, _| dd.add_apply(DdAop::Times, o[4], o[5])),
            ("add_apply(Maximum)", |dd, o, _| dd.add_apply(DdAop::Maximum, o[4], o[5])),
            ("add_constrain", |dd, o, _| dd.add_constrain(o[4], o[7])),
            ("add_monadic_apply(Log)", |dd, o, _| dd.add_monadic_apply(DdMaop::Log, o[4])),
        ];
        for (name, op) in ops {
            let r1 = op(&mut dd, operands, x).unwrap();
            let counted = r1 != DD_NON_CONSTANT;
            if counted {
                dd.ref_(r1);
            }
            let (l0, h0) = (dd.read_cache_look_ups(), dd.read_cache_hits());
            let r2 = op(&mut dd, operands, x).unwrap();
            let (dl, dh) = (dd.read_cache_look_ups() - l0, dd.read_cache_hits() - h0);
            assert_eq!(r1, r2, "{}: different results", name);
            let w = worst.entry(name).or_default();
            w.0 = w.0.max(dl - dh);
            w.1 = w.1.max(dl);
            assert_eq!(dl - dh, 0.0, "{}: the repeated call missed the cache", name);
            // One lookup, answered at the top. (Cudd_bddRestrict first
            // abstracts the care set: several lookups, all hits.)
            if name != "bdd_restrict" {
                assert_eq!(dl, 1.0, "{}: the repeated call made {} cache lookups", name, dl);
            }
            if counted {
                dd.recursive_deref(r1);
            }
        }
        for f in operands {
            dd.recursive_deref(f);
        }
        for f in [a, b, c, cube, fa, fb, l, fc, g1, h1, g2] {
            dd.recursive_deref(f);
        }
    }
    eprintln!("second call: worst (misses, lookups) per operation: {:?}", worst);
}
