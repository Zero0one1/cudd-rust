//! G3-add regression test: automatic reordering forced inside every
//! `Cudd_addApply` operator and inside `Cudd_addMonadicApply(Cudd_addLog)`.
//!
//! `Cudd_SetNextReordering(0)` right before the call makes sifting fire in
//! the first `cuddUniqueInter` of the operation. The aborted recursion must
//! return NULL all the way up so that the `reordered` retry loop recomputes
//! the result in the new order. In C, `Cudd_addMinus` returns
//! `cuddAddNegateRecur(dd, G)` when F is the zero constant; when a
//! reordering aborts that call, `cuddAddApplyRecur` reads the NULL as "not a
//! terminal case" and keeps recursing with the old levels (C crashes; the
//! port used to return ADDs with wrong values). Every result is checked
//! against the pointwise specification over all 2^N assignments.
//!
//! `CUDD_DIFFTEST_SALT` changes the random tables, `CUDD_DIFFTEST_SCALE`
//! multiplies the number of rounds.

mod common;

use common::*;
use cudd::{CuddReorderingType as R, DdAop, DdMaop, DdManager, DdNode};

const N: usize = 8;

type Vals = Vec<f64>;

fn env_u64(name: &str, default: u64) -> u64 {
    match std::env::var(name) {
        Err(_) => default,
        Ok(v) => v.trim().parse().unwrap_or_else(|_| panic!("environment variable {}={v:?} does not parse", name)),
    }
}

/// ADD with the given leaf values (Shannon expansion on variable k = bit k
/// of the assignment index).
fn build(dd: &mut DdManager, vars: &[DdNode], t: &[f64]) -> DdNode {
    fn rec(dd: &mut DdManager, vars: &[DdNode], t: &[f64], k: usize) -> DdNode {
        if t.len() == 1 {
            let c = dd.add_const(t[0]).unwrap();
            dd.ref_(c);
            return c;
        }
        let lo: Vec<f64> = t.iter().step_by(2).copied().collect();
        let hi: Vec<f64> = t.iter().skip(1).step_by(2).copied().collect();
        let e = rec(dd, vars, &lo, k + 1);
        let th = rec(dd, vars, &hi, k + 1);
        let r = dd.add_ite(vars[k], th, e).unwrap();
        dd.ref_(r);
        dd.recursive_deref(th);
        dd.recursive_deref(e);
        r
    }
    rec(dd, vars, t, 0)
}

fn values(dd: &DdManager, f: DdNode) -> Vals {
    (0..1usize << N)
        .map(|m| {
            let inputs: Vec<i32> = (0..N).map(|i| ((m >> i) & 1) as i32).collect();
            dd.v(dd.eval(f, &inputs))
        })
        .collect()
}

fn random_vals(rng: &mut Rng, leaves: &[f64]) -> Vals {
    (0..1usize << N).map(|_| leaves[rng.below(leaves.len())]).collect()
}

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

/// Runs `call` with reordering forced inside it and returns the result and
/// the number of reorderings that happened during the call.
fn forced(dd: &mut DdManager, call: impl FnOnce(&mut DdManager) -> Option<DdNode>) -> (Option<DdNode>, u32) {
    let before = dd.read_reorderings();
    dd.autodyn_enable(R::Sift);
    dd.set_next_reordering(0);
    let r = call(dd);
    dd.autodyn_disable();
    (r, dd.read_reorderings() - before)
}

#[test]
fn add_apply_operators_retry_after_forced_reordering() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1);
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let vars: Vec<DdNode> = (0..N)
        .map(|i| {
            let v = dd.add_ith_var(i as i32).unwrap();
            dd.ref_(v);
            v
        })
        .collect();
    let mut rng = Rng(0x6733_0dd5 ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let mut reorderings = std::collections::BTreeMap::<String, u32>::new();
    let mut checked = 0usize;
    for _round in 0..(8 * scale) {
        let background = dd.v(dd.read_background());
        /* Operand pairs: integer-valued with many zeros, a non-zero divisor,
        ** 0-1 ADDs for the Boolean operators, positive values for Log. */
        let ints = [0.0, 0.0, 1.0, 2.0, 3.0];
        let (tf, tg) = (random_vals(&mut rng, &ints), random_vals(&mut rng, &ints));
        let tdiv = random_vals(&mut rng, &[1.0, 2.0, 4.0, 3.0]);
        let (tb1, tb2) = (random_vals(&mut rng, &[0.0, 1.0]), random_vals(&mut rng, &[0.0, 1.0]));
        let tpos = random_vals(&mut rng, &[1.0, 2.0, 3.0, 0.5]);
        let tzero = vec![0.0; 1 << N];
        let mut cases: Vec<(DdAop, &Vals, &Vals)> = Vec::new();
        for &op in DdAop::ALL.iter() {
            match op {
                DdAop::Divide => cases.push((op, &tf, &tdiv)),
                DdAop::Or | DdAop::Nand | DdAop::Nor | DdAop::Xor | DdAop::Xnor => cases.push((op, &tb1, &tb2)),
                DdAop::Minus => {
                    /* F == 0 at the top: the terminal case is
                    ** cuddAddNegateRecur(G) itself. */
                    cases.push((op, &tzero, &tg));
                    cases.push((op, &tf, &tg));
                }
                _ => cases.push((op, &tf, &tg)),
            }
        }
        for (op, ta, tb) in cases {
            let a = build(&mut dd, &vars, ta);
            let b = build(&mut dd, &vars, tb);
            let (r, n) = forced(&mut dd, |dd| dd.add_apply(op, a, b));
            let r = r.unwrap_or_else(|| panic!("{:?} returned NULL after a reordering", op));
            dd.ref_(r);
            *reorderings.entry(format!("{:?}", op)).or_default() += n;
            let expected: Vals = ta.iter().zip(tb.iter()).map(|(&x, &y)| spec(op, x, y, background)).collect();
            assert_eq!(values(&dd, r), expected, "{:?} after a forced reordering", op);
            /* Canonicity: the same operation without reordering gives the
            ** same node. */
            let r2 = dd.add_apply(op, a, b).unwrap();
            assert_eq!(r, r2, "{:?}: non-canonical result", op);
            for n in [r, a, b] {
                dd.recursive_deref(n);
            }
            checked += 1;
        }
        let p = build(&mut dd, &vars, &tpos);
        let (r, n) = forced(&mut dd, |dd| dd.add_monadic_apply(DdMaop::Log, p));
        let r = r.expect("Log returned NULL after a reordering");
        dd.ref_(r);
        *reorderings.entry("Log".to_string()).or_default() += n;
        let expected: Vals = tpos.iter().map(|x| x.ln()).collect();
        assert_eq!(values(&dd, r), expected, "Log after a forced reordering");
        dd.recursive_deref(r);
        dd.recursive_deref(p);
        checked += 1;
        assert_invariants(&mut dd);
    }
    /* Every operator must actually have reordered inside the call. */
    for (name, n) in &reorderings {
        assert!(*n > 0, "no reordering happened inside {}", name);
    }
    assert_eq!(reorderings.len(), 17);
    for v in vars {
        dd.recursive_deref(v);
    }
    assert_invariants(&mut dd);
    assert_eq!(dd.check_zero_ref(), 0);
    eprintln!("oracle_g3_reorder: {} results checked, reorderings per operator {:?}", checked, reorderings);
}
