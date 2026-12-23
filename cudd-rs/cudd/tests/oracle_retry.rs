//! Retry after reordering, for the operations whose retry loop no other test ran.
//!
//! When automatic reordering starts inside an operation, the recursion gives up and the public
//! function must call it again (`do { ... } while (dd->reordered == 1)` in C). A mutation study that
//! removed one such loop at a time (`verif/MUTATION_REPORT.md`, R2.8) found 25 loops that no test
//! needed. Here every one of these operations runs in a fresh manager with reordering set to start
//! at the k-th new node, for growing k until the operation finishes without reordering. The result is
//! compared with a run without reordering, or, if it may depend on the variable order, with the
//! specification of the operation.

mod common;

use common::*;
use cudd::{CuddReorderingType, DdAop, DdManager, DdNode};
use std::panic::{catch_unwind, AssertUnwindSafe};

const N: usize = 6;
const ROWS: usize = 1 << N;

/// Values of the BDD or ADD `f` on all assignments (bit i of the row = variable i).
fn table(dd: &DdManager, f: DdNode) -> Vec<f64> {
    let size = dd.read_size() as usize;
    (0..ROWS)
        .map(|m| {
            let inputs: Vec<i32> = (0..size).map(|i| ((m >> i) & 1) as i32).collect();
            let r = dd.eval(f, &inputs);
            if r == dd.read_logic_zero() {
                0.0
            } else {
                dd.v(r)
            }
        })
        .collect()
}

struct Inp {
    x: Vec<DdNode>,
    a: Vec<DdNode>,
    /// BDDs and their tables.
    f: DdNode,
    g: DdNode,
    /// ADDs and their tables.
    p: DdNode,
    q: DdNode,
    /// 0-1 ADD.
    c: DdNode,
    tf: Vec<f64>,
    tg: Vec<f64>,
    tp: Vec<f64>,
    tc: Vec<f64>,
    /// Everything that is referenced.
    refs: Vec<DdNode>,
}

/// ADD with the values `t` (referenced).
fn build(dd: &mut DdManager, a: &[DdNode], t: &[f64]) -> DdNode {
    if t.len() == 1 {
        let r = dd.add_const(t[0]).unwrap();
        dd.ref_(r);
        return r;
    }
    let lo: Vec<f64> = t.iter().step_by(2).copied().collect();
    let hi: Vec<f64> = t.iter().skip(1).step_by(2).copied().collect();
    let e = build(dd, &a[1..], &lo);
    let h = build(dd, &a[1..], &hi);
    let r = dd.add_ite(a[0], h, e).unwrap();
    dd.ref_(r);
    dd.recursive_deref(h);
    dd.recursive_deref(e);
    r
}

fn inputs(dd: &mut DdManager, seed: u64) -> Inp {
    let mut rng = Rng(seed);
    let x: Vec<DdNode> = (0..N).map(|_| dd.bdd_new_var().unwrap()).collect();
    let mut refs = Vec::new();
    let a: Vec<DdNode> = (0..N as i32)
        .map(|i| {
            let v = dd.add_ith_var(i).unwrap();
            dd.ref_(v);
            refs.push(v);
            v
        })
        .collect();
    let mut tables: Vec<Vec<f64>> = Vec::new();
    for k in 0..5 {
        // 0, 1, 4: truth tables; 2, 3: ADDs with non-integer values.
        let t: Vec<f64> = (0..ROWS)
            .map(|_| {
                if k == 2 || k == 3 {
                    rng.below(12) as f64 * 0.375
                } else {
                    (rng.below(3) > 0) as u8 as f64
                }
            })
            .collect();
        tables.push(t);
    }
    let mut n: Vec<DdNode> = tables.iter().map(|t| build(dd, &a, t)).collect();
    for k in [0, 1] {
        let b = dd.add_bdd_pattern(n[k]).unwrap();
        dd.ref_(b);
        dd.recursive_deref(n[k]);
        n[k] = b;
    }
    refs.extend(&n);
    // refs[N + 5 + k]: 1 - a[k]; refs[2 * N + 5]: 1 - c
    for &v in a.iter().chain([&n[4]]) {
        let c = dd.add_cmpl(v).unwrap();
        dd.ref_(c);
        refs.push(c);
    }
    let mut t = tables.into_iter();
    let mut next = || t.next().unwrap();
    let (tf, tg, tp, _, tc) = (next(), next(), next(), next(), next());
    Inp {
        x,
        a,
        f: n[0],
        g: n[1],
        p: n[2],
        q: n[3],
        c: n[4],
        tf,
        tg,
        tp,
        tc,
        refs,
    }
}

/// The result and a number that belongs to it (0 if there is none).
type Op = fn(&mut DdManager, &mut Inp) -> Option<(DdNode, f64)>;

enum Check {
    /// The table and the number are those of the run without reordering.
    Same,
    /// The number is that of the run without reordering, and the table fits the specification.
    Spec(fn(&Inp, &[f64]) -> bool),
}
use Check::{Same, Spec};

/// The positive cube of some ADD or BDD variables, referenced and recorded in `refs`.
fn cube(dd: &mut DdManager, inp: &mut Inp, add: bool, vars: &[usize]) {
    let v: Vec<DdNode> = vars.iter().map(|&i| if add { inp.a[i] } else { inp.x[i] }).collect();
    let c = if add {
        dd.add_compute_cube(&v, None, v.len() as i32)
    } else {
        dd.bdd_compute_cube(&v, None, v.len() as i32)
    }
    .unwrap();
    dd.ref_(c);
    inp.refs.push(c);
}

/// The BDD cube of some literals, referenced and recorded in `refs`.
fn literals(dd: &mut DdManager, inp: &mut Inp, lits: &[(usize, bool)]) {
    let v: Vec<DdNode> = lits.iter().map(|&(i, _)| inp.x[i]).collect();
    let phase: Vec<i32> = lits.iter().map(|&(_, p)| p as i32).collect();
    let c = dd.bdd_compute_cube(&v, Some(&phase), v.len() as i32).unwrap();
    dd.ref_(c);
    inp.refs.push(c);
}

fn leq(a: &[f64], b: impl Fn(usize) -> f64) -> bool {
    a.iter().enumerate().all(|(m, &v)| v <= b(m))
}

fn exists(i: &Inp, m: usize) -> f64 {
    // over variables 1 and 4
    let mm = m & !0b010010;
    [0, 0b10, 0b10000, 0b10010]
        .iter()
        .map(|k| i.tf[mm | k] * i.tg[mm | k])
        .fold(0.0, f64::max)
}

fn ops() -> Vec<(&'static str, Op, Check)> {
    vec![
        ("addCmpl", |d, i| d.add_cmpl(i.p).map(|r| (r, 0.0)), Same),
        ("addIthBit", |d, i| d.add_ith_bit(i.p, 1).map(|r| (r, 0.0)), Same),
        ("addRoundOff", |d, i| d.add_round_off(i.p, 1).map(|r| (r, 0.0)), Same),
        (
            "addWalsh",
            |d, i| d.add_walsh(&i.a[..3], &i.a[3..], 3).map(|r| (r, 0.0)),
            Same,
        ),
        (
            "addBddThreshold",
            |d, i| d.add_bdd_threshold(i.p, 2.0).map(|r| (r, 0.0)),
            Same,
        ),
        (
            "addBddInterval",
            |d, i| d.add_bdd_interval(i.p, 1.0, 3.0).map(|r| (r, 0.0)),
            Same,
        ),
        ("addBddPattern", |d, i| d.add_bdd_pattern(i.p).map(|r| (r, 0.0)), Same),
        // CD-165: the result itself can be wrong, in C too; difftest/tests/retry_lockstep.rs compares it with C.
        (
            "addOuterSum",
            |d, i| d.add_outer_sum(i.p, i.q, i.c).map(|r| (r, 0.0)),
            Spec(|_, _| true),
        ),
        (
            "addMatrixMultiply",
            |d, i| d.add_matrix_multiply(i.p, i.q, &i.a[2..4], 2).map(|r| (r, 0.0)),
            Same,
        ),
        (
            "addTriangle",
            |d, i| d.add_triangle(i.p, i.q, &i.a[2..4], 2).map(|r| (r, 0.0)),
            Same,
        ),
        (
            "addVectorCompose",
            |d, i| {
                let v: Vec<DdNode> = (0..N).map(|k| if k % 2 == 0 { i.c } else { i.a[N - 1 - k] }).collect();
                d.add_vector_compose(i.p, &v).map(|r| (r, 0.0))
            },
            Same,
        ),
        (
            "addRestrict",
            |d, i| d.add_restrict(i.p, i.c).map(|r| (r, 0.0)),
            Spec(|i, r| (0..ROWS).all(|m| i.tc[m] == 0.0 || r[m] == i.tp[m])),
        ),
        (
            "bddRestrict",
            |d, i| d.bdd_restrict(i.f, i.g).map(|r| (r, 0.0)),
            Spec(|i, r| (0..ROWS).all(|m| i.tg[m] == 0.0 || r[m] == i.tf[m])),
        ),
        (
            "bddClippingAnd",
            |d, i| d.bdd_clipping_and(i.f, i.g, 4, 0).map(|r| (r, 0.0)),
            Spec(|i, r| leq(r, |m| i.tf[m] * i.tg[m])),
        ),
        (
            "BiasedUnderApprox",
            |d, i| d.biased_under_approx(i.f, i.g, N as i32, 0, 1.0, 1.0).map(|r| (r, 0.0)),
            Spec(|i, r| leq(r, |m| i.tf[m])),
        ),
        (
            "ShortestPath",
            |d, i| {
                let (r, l) = d.shortest_path(i.f, None, None);
                r.map(|r| (r, l as f64))
            },
            Spec(|i, r| leq(r, |m| i.tf[m]) && r.contains(&1.0)),
        ),
        // Operations whose loop other tests already need, but only for the first new node.
        ("bddAnd", |d, i| d.bdd_and(i.f, i.g).map(|r| (r, 0.0)), Same),
        ("bddXor", |d, i| d.bdd_xor(i.f, i.g).map(|r| (r, 0.0)), Same),
        ("bddIte", |d, i| d.bdd_ite(i.x[2], i.f, i.g).map(|r| (r, 0.0)), Same),
        (
            "bddIntersect",
            |d, i| d.bdd_intersect(i.f, i.g).map(|r| (r, 0.0)),
            Spec(|i, r| leq(r, |m| i.tf[m] * i.tg[m]) && r.contains(&1.0)),
        ),
        (
            "bddBooleanDiff",
            |d, i| d.bdd_boolean_diff(i.f, 3).map(|r| (r, 0.0)),
            Same,
        ),
        ("bddCompose", |d, i| d.bdd_compose(i.f, i.g, 3).map(|r| (r, 0.0)), Same),
        (
            "bddVectorCompose",
            |d, i| {
                let v: Vec<DdNode> = (0..N).map(|k| if k % 2 == 0 { i.g } else { i.x[N - 1 - k] }).collect();
                d.bdd_vector_compose(i.f, &v).map(|r| (r, 0.0))
            },
            Same,
        ),
        (
            "bddPermute",
            |d, i| d.bdd_permute(i.f, &[3, 1, 4, 0, 5, 2]).map(|r| (r, 0.0)),
            Same,
        ),
        (
            "bddSwapVariables",
            |d, i| d.bdd_swap_variables(i.f, &i.x[..3], &i.x[3..], 3).map(|r| (r, 0.0)),
            Same,
        ),
        (
            "bddAdjPermuteX",
            |d, i| {
                d.bdd_adj_permute_x(i.f, &[i.x[0], i.x[1], i.x[4], i.x[5]], 4)
                    .map(|r| (r, 0.0))
            },
            Same,
        ),
        (
            "bddConstrain",
            |d, i| d.bdd_constrain(i.f, i.g).map(|r| (r, 0.0)),
            Spec(|i, r| (0..ROWS).all(|m| i.tg[m] == 0.0 || r[m] == i.tf[m])),
        ),
        (
            "bddNPAnd",
            |d, i| d.bdd_np_and(i.f, i.g).map(|r| (r, 0.0)),
            Spec(|i, r| (0..ROWS).all(|m| i.tg[m] == 0.0 || r[m] == i.tf[m])),
        ),
        (
            "bddLICompaction",
            |d, i| d.bdd_li_compaction(i.f, i.g).map(|r| (r, 0.0)),
            Spec(|i, r| (0..ROWS).all(|m| i.tg[m] == 0.0 || r[m] == i.tf[m])),
        ),
        (
            "bddMinimize",
            |d, i| d.bdd_minimize(i.f, i.g).map(|r| (r, 0.0)),
            Spec(|i, r| (0..ROWS).all(|m| i.tg[m] == 0.0 || r[m] == i.tf[m])),
        ),
        ("bddToAdd", |d, i| d.bdd_to_add(i.f).map(|r| (r, 0.0)), Same),
        ("bddIsop", |d, i| d.bdd_isop(i.f, i.f).map(|r| (r, 0.0)), Same),
        ("Cofactor", |d, i| d.cofactor(i.f, i.x[2].not()).map(|r| (r, 0.0)), Same),
        (
            "SubsetHeavyBranch",
            |d, i| d.subset_heavy_branch(i.f, 0, 4).map(|r| (r, 0.0)),
            Spec(|i, r| leq(r, |m| i.tf[m])),
        ),
        (
            "SubsetShortPaths",
            |d, i| d.subset_short_paths(i.f, 0, 4, 0).map(|r| (r, 0.0)),
            Spec(|i, r| leq(r, |m| i.tf[m])),
        ),
        (
            "RemapUnderApprox",
            |d, i| d.remap_under_approx(i.f, N as i32, 0, 1.0).map(|r| (r, 0.0)),
            Spec(|i, r| leq(r, |m| i.tf[m])),
        ),
        (
            "UnderApprox",
            |d, i| d.under_approx(i.f, N as i32, 0, 0, 1.0).map(|r| (r, 0.0)),
            Spec(|i, r| leq(r, |m| i.tf[m])),
        ),
        // The length may depend on the order: the cube is the largest one among the paths of the BDD.
        (
            "LargestCube",
            |d, i| d.largest_cube(i.f).0.map(|r| (r, 0.0)),
            Spec(|i, r| leq(r, |m| i.tf[m]) && r.contains(&1.0)),
        ),
        (
            "SplitSet",
            |d, i| {
                let x = i.x.clone();
                d.split_set(i.f, &x, N as i32, 9.0).map(|r| (r, 0.0))
            },
            Spec(|i, r| leq(r, |m| i.tf[m]) && r.iter().sum::<f64>() == 9.0),
        ),
        (
            "addPlus",
            |d, i| d.add_apply(DdAop::Plus, i.p, i.q).map(|r| (r, 0.0)),
            Same,
        ),
        ("addIte", |d, i| d.add_ite(i.c, i.p, i.q).map(|r| (r, 0.0)), Same),
        ("addNegate", |d, i| d.add_negate(i.p).map(|r| (r, 0.0)), Same),
        ("addCompose", |d, i| d.add_compose(i.p, i.c, 3).map(|r| (r, 0.0)), Same),
        (
            "addPermute",
            |d, i| d.add_permute(i.p, &[3, 1, 4, 0, 5, 2]).map(|r| (r, 0.0)),
            Same,
        ),
        (
            "addSwapVariables",
            |d, i| d.add_swap_variables(i.p, &i.a[..3], &i.a[3..], 3).map(|r| (r, 0.0)),
            Same,
        ),
        (
            "addConstrain",
            |d, i| d.add_constrain(i.p, i.c).map(|r| (r, 0.0)),
            Spec(|i, r| (0..ROWS).all(|m| i.tc[m] == 0.0 || r[m] == i.tp[m])),
        ),
        (
            "addTimesPlus",
            |d, i| d.add_times_plus(i.p, i.q, &i.a[2..4], 2).map(|r| (r, 0.0)),
            Same,
        ),
        (
            "addBddStrictThreshold",
            |d, i| d.add_bdd_strict_threshold(i.p, 2.0).map(|r| (r, 0.0)),
            Same,
        ),
        // The vectors for x and x' must add up to 1: otherwise the result depends on the order.
        (
            "addGeneralVectorCompose",
            |d, i| {
                let on: Vec<DdNode> = (0..N).map(|k| if k % 2 == 0 { i.c } else { i.a[k] }).collect();
                let off: Vec<DdNode> = (0..N)
                    .map(|k| i.refs[if k % 2 == 0 { 2 * N + 5 } else { N + 5 + k }])
                    .collect();
                d.add_general_vector_compose(i.p, &on, &off).map(|r| (r, 0.0))
            },
            Same,
        ),
        (
            "addNonSimCompose",
            |d, i| {
                let v: Vec<DdNode> = (0..N).map(|k| if k == 1 { i.c } else { i.a[k] }).collect();
                d.add_non_sim_compose(i.p, &v).map(|r| (r, 0.0))
            },
            Same,
        ),
        (
            "addNewVar",
            |d, _| d.add_new_var().map(|r| (r, 0.0)),
            Spec(|_, r| r.iter().all(|&v| v == 0.0)),
        ),
        (
            "addNewVarAtLevel",
            |d, _| d.add_new_var_at_level(2).map(|r| (r, 0.0)),
            Same,
        ),
    ]
}

/// Operations with a cube argument: the cube is made before the reordering is armed.
fn cube_ops() -> Vec<(&'static str, bool, Op, Check)> {
    vec![
        (
            "addOrAbstract",
            true,
            |d, i| {
                let c = *i.refs.last().unwrap();
                d.add_or_abstract(i.c, c).map(|r| (r, 0.0))
            },
            Same,
        ),
        (
            "bddClippingAndAbstract",
            false,
            |d, i| {
                let c = *i.refs.last().unwrap();
                d.bdd_clipping_and_abstract(i.f, i.g, c, 5, 0).map(|r| (r, 0.0))
            },
            Spec(|i, r| leq(r, |m| exists(i, m))),
        ),
        (
            "bddClosestCube",
            false,
            |d, i| {
                let c = *i.refs.last().unwrap();
                d.bdd_closest_cube(i.f, c).map(|(r, l)| (r, l as f64))
            },
            Spec(|i, r| leq(r, |m| i.tf[m]) && r.contains(&1.0)),
        ),
        (
            "addExistAbstract",
            true,
            |d, i| {
                let c = *i.refs.last().unwrap();
                d.add_exist_abstract(i.p, c).map(|r| (r, 0.0))
            },
            Same,
        ),
        (
            "addUnivAbstract",
            true,
            |d, i| {
                let c = *i.refs.last().unwrap();
                d.add_univ_abstract(i.p, c).map(|r| (r, 0.0))
            },
            Same,
        ),
        (
            "bddExistAbstract",
            false,
            |d, i| {
                let c = *i.refs.last().unwrap();
                d.bdd_exist_abstract(i.f, c).map(|r| (r, 0.0))
            },
            Same,
        ),
        (
            "bddAndAbstract",
            false,
            |d, i| {
                let c = *i.refs.last().unwrap();
                d.bdd_and_abstract(i.f, i.g, c).map(|r| (r, 0.0))
            },
            Same,
        ),
        (
            "bddXorExistAbstract",
            false,
            |d, i| {
                let c = *i.refs.last().unwrap();
                d.bdd_xor_exist_abstract(i.f, i.g, c).map(|r| (r, 0.0))
            },
            Same,
        ),
        (
            "CProjection",
            false,
            |d, i| {
                let c = *i.refs.last().unwrap();
                d.c_projection(i.f, c).map(|r| (r, 0.0))
            },
            Spec(|i, r| leq(r, |m| i.tf[m])),
        ),
        (
            "bddLiteralSetIntersection",
            false,
            |d, i| {
                let (a, b) = (i.refs[i.refs.len() - 2], i.refs[i.refs.len() - 1]);
                d.bdd_literal_set_intersection(a, b).map(|r| (r, 0.0))
            },
            Same,
        ),
        // f = (x2 | x5) & x0 & x1 & !x3 has three essential literals
        (
            "FindEssential",
            false,
            |d, i| {
                let f = *i.refs.last().unwrap();
                d.find_essential(f).map(|r| (r, 0.0))
            },
            Same,
        ),
    ]
}

struct Out {
    table: Vec<f64>,
    num: f64,
    reorderings: u32,
}

/// Runs `op` in a fresh manager; `trigger = Some(k)` starts reordering at the k-th new node.
fn run(name: &str, op: Op, check: &Check, pre: Option<bool>, seed: u64, trigger: Option<u32>) -> Out {
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let mut inp = inputs(&mut dd, seed);
    if let Some(add) = pre {
        cube(&mut dd, &mut inp, add, &[1, 4]);
        if name == "bddClosestCube" {
            // A minterm outside f: at distance 0 the second of the three loops would create no node.
            let m = inp.tf.iter().position(|&v| v == 0.0).unwrap();
            literals(
                &mut dd,
                &mut inp,
                &std::array::from_fn::<_, N, _>(|v| (v, (m >> v) & 1 == 1)),
            );
        }
        if name == "bddLiteralSetIntersection" {
            literals(
                &mut dd,
                &mut inp,
                &[(0, true), (1, false), (2, true), (4, false), (5, true)],
            );
            literals(
                &mut dd,
                &mut inp,
                &[(0, true), (1, true), (3, true), (4, false), (5, true)],
            );
        }
        if name == "FindEssential" {
            // No node of the result may exist before the call.
            let x = &inp.x;
            let parts = [(x[2], x[5]), (x[0], x[0]), (x[1], x[1]), (x[3].not(), x[3].not())];
            let g = parts.iter().fold(dd.read_one(), |g, &(a, b)| {
                let o = dd.bdd_or(a, b).unwrap();
                dd.ref_(o);
                let h = dd.bdd_and(g, o).unwrap();
                dd.ref_(h);
                dd.recursive_deref(o);
                if g != dd.read_one() {
                    dd.recursive_deref(g);
                }
                h
            });
            inp.refs.push(g);
        }
    }
    // No results of the preparation in the unique table or the computed table.
    dd.reduce_heap(CuddReorderingType::Sift, 0);
    if let Some(k) = trigger {
        dd.autodyn_enable(CuddReorderingType::Sift);
        // Dead nodes count too: then the number only grows, and every new node is reached.
        dd.turn_on_count_dead();
        dd.set_next_reordering(dd.read_keys() + k);
    }
    let before = dd.read_reorderings();
    let (r, num) = op(&mut dd, &mut inp).unwrap_or_else(|| panic!("{name}: no result, trigger {trigger:?}"));
    dd.ref_(r);
    dd.autodyn_disable();
    let reorderings = dd.read_reorderings() - before;
    let t = table(&dd, r);
    if let Spec(ok) = check {
        assert!(ok(&inp, &t), "{name}: wrong result, trigger {trigger:?}");
    }
    dd.recursive_deref(r);
    for n in inp.refs {
        dd.recursive_deref(n);
    }
    // CD-040: Cudd_SplitSet leaks references. CD-165: addOuterSum can break the order of the nodes.
    if name != "SplitSet" {
        assert_eq!(dd.check_zero_ref(), 0, "{name}: references, trigger {trigger:?}");
    }
    if name != "addOuterSum" {
        assert_invariants(&mut dd);
    }
    Out {
        table: t,
        num,
        reorderings,
    }
}

fn sweep(name: &str, op: Op, check: Check, pre: Option<bool>, failed: &mut Vec<String>) {
    let mut runs = 0;
    // One seed for the operation that creates by far the most nodes.
    let seeds = if name == "addGeneralVectorCompose" { 1 } else { 3 };
    for seed in (0x5eed_0001u64..).take(seeds) {
        let want = run(name, op, &check, pre, seed, None);
        assert_eq!(want.reorderings, 0);
        // Every new node up to the 64th, then in growing steps.
        for k in std::iter::successors(Some(0u32), |k| Some(k + 1 + k / 64)) {
            let got = catch_unwind(AssertUnwindSafe(|| run(name, op, &check, pre, seed, Some(k))));
            let Ok(got) = got else {
                failed.push(format!("{name} seed {seed:x} trigger {k}"));
                runs += 1;
                continue;
            };
            if got.reorderings == 0 {
                break;
            }
            runs += 1;
            if got.num != want.num || matches!(check, Same) && got.table != want.table {
                failed.push(format!("{name} seed {seed:x} trigger {k}: differs"));
            }
            // Cudd_addRestrict returns its argument when the recursion fails (as C does), and that
            // also fits the specification.
            if name == "addRestrict" && got.table == run_input_p(seed) {
                failed.push(format!("{name} seed {seed:x} trigger {k}: returned its argument"));
            }
        }
    }
    println!("{name}: {runs} runs with reordering inside the call");
    if runs == 0 {
        failed.push(format!("{name}: never reordered inside the call"));
    }
}

/// The table of `p` for `seed`.
fn run_input_p(seed: u64) -> Vec<f64> {
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    inputs(&mut dd, seed).tp
}

#[test]
fn ops_retry_after_reordering_at_every_node() {
    sweep_ops(0);
}

#[test]
fn ops_retry_after_reordering_at_every_node_2() {
    sweep_ops(1);
}

#[test]
fn ops_retry_after_reordering_at_every_node_3() {
    sweep_ops(2);
}

#[test]
fn ops_retry_after_reordering_at_every_node_4() {
    sweep_ops(3);
}

/// A quarter of the operations, so that the parts run in parallel.
fn sweep_ops(part: usize) {
    let mut failed = Vec::new();
    for (name, op, check) in ops().into_iter().skip(part).step_by(4) {
        sweep(name, op, check, None, &mut failed);
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn cube_ops_retry_after_reordering_at_every_node() {
    let mut failed = Vec::new();
    for (name, add, op, check) in cube_ops() {
        sweep(name, op, check, Some(add), &mut failed);
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// `Cudd_zddPortFromBdd` and `Cudd_zddPortToBdd` need the same order for BDD and ZDD variables, so a
/// fixed group keeps the order while the ZDD reordering starts at every new ZDD node.
#[test]
fn zdd_port_retries_after_reordering_at_every_node() {
    let mut runs = 0;
    for seed in [0x5eed_0011u64, 0x5eed_0012, 0x5eed_0013] {
        for k in 0..200 {
            let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
            let inp = inputs(&mut dd, seed);
            assert_eq!(dd.zdd_vars_from_bdd_vars(1), 1);
            dd.make_zdd_tree_node(0, N as u32, cudd::mtr::MTR_FIXED).unwrap();
            // Reordering fewer than 10 ZDD nodes fails (CD-012): keep another ZDD.
            let other = dd.zdd_port_from_bdd(inp.g).unwrap();
            dd.ref_(other);
            dd.autodyn_enable_zdd(CuddReorderingType::Sift);
            let live = dd.zdd_read_node_count() as u32 - 2;
            dd.set_next_reordering(live + k);
            let before = dd.read_reorderings();
            let z = dd.zdd_port_from_bdd(inp.f).expect("Cudd_zddPortFromBdd");
            dd.ref_(z);
            dd.autodyn_disable_zdd();
            let n = dd.read_reorderings() - before;
            assert_eq!(dd.zdd_port_to_bdd(z), Some(inp.f), "seed {seed:x} trigger {k}");
            assert_eq!(dd.zdd_port_to_bdd(other), Some(inp.g), "seed {seed:x} trigger {k}");
            dd.recursive_deref_zdd(z);
            dd.recursive_deref_zdd(other);
            for n in inp.refs {
                dd.recursive_deref(n);
            }
            assert_eq!(dd.check_zero_ref(), 0);
            assert_invariants(&mut dd);
            if n == 0 {
                break;
            }
            runs += 1;
        }
    }
    println!("zddPortFromBdd: {runs} runs with reordering inside the call");
    assert!(runs > 0);
}
