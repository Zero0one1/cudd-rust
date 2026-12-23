//! Object-layer usability, round 4 (`USABILITY.md`): the `usize`/`bool` types
//! and their conversion to C's `int`, the error code of the last operation,
//! the exact counts, the ADD constructors and the n-ary `and`/`or`.
//!
//! The helpers are checked against brute force on random functions. The
//! error paths are followed by `Cudd_CheckZeroRef`, `Cudd_DebugCheck` and
//! `Cudd_CheckKeys` ([`assert_clean`]).
//!
//! Environment: `CUDD_DIFFTEST_SALT` (fresh seeds).
mod common;

use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};

use common::Rng;
use cudd::obj::{Add, Bdd, Cudd, CuddError, CuddErrorType, DddmpError, LoadOptions, StoreOptions, Zdd};
use cudd::CUDD_REORDER_SIFT;

fn rng(seed: u64) -> Rng {
    let salt: u64 = std::env::var("CUDD_DIFFTEST_SALT").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    Rng((seed + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ salt.wrapping_mul(0x2545_f491_4f6c_dd1d) | 1)
}

/// All DDs of `mgr` are dropped: no reference left, invariants intact.
fn assert_clean(mgr: &Cudd) {
    let mut dd = mgr.manager();
    dd.garbage_collect(); // a cache hit can revive a dead node (as in C)
    let old = dd.set_stdout(Box::new(std::io::sink()));
    let r = (dd.check_zero_ref(), dd.debug_check(), dd.check_keys());
    dd.set_stdout(old);
    assert_eq!(r, (0, 0, 0), "check_zero_ref, debug_check, check_keys");
}

/// The invariants only, for a manager with live DDs.
fn assert_healthy(mgr: &Cudd) {
    mgr.debug_check().unwrap();
    mgr.check_keys().unwrap();
}

fn vars(mgr: &Cudd, n: usize) -> Vec<Bdd> {
    (0..n).map(|i| mgr.bdd_var(i).unwrap()).collect()
}

fn add_vars(mgr: &Cudd, n: usize) -> Vec<Add> {
    (0..n).map(|i| mgr.add_var(i).unwrap()).collect()
}

fn shuffled(rng: &mut Rng, n: usize) -> Vec<usize> {
    let mut p: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        p.swap(i, rng.below(i + 1));
    }
    p
}

fn random_bdd(rng: &mut Rng, v: &[Bdd]) -> Bdd {
    let mut f = v[rng.below(v.len())].clone();
    for _ in 0..rng.below(12) {
        let g = &v[rng.below(v.len())];
        f = match rng.below(4) {
            0 => &f & g,
            1 => &f | g,
            2 => &f ^ g,
            _ => !(&f & !g),
        };
    }
    f
}

/// The value of `f` where exactly the variables of the set bits of `a` are 1.
fn value(f: &Bdd, indices: &[usize], a: usize) -> bool {
    let mut inputs = vec![false; f.cudd().read_size()];
    for (k, &i) in indices.iter().enumerate() {
        inputs[i] = a >> k & 1 == 1;
    }
    f.eval(&inputs).unwrap().is_one()
}

thread_local! {
    static CALLS: Cell<usize> = const { Cell::new(0) };
}
fn count_calls(_: &str) {
    CALLS.with(|c| c.set(c.get() + 1));
}
fn calls() -> usize {
    CALLS.with(|c| c.replace(0))
}

/// The panic message of `f`, which must panic.
fn panic_message<R>(f: impl FnOnce() -> R) -> String {
    let Err(e) = catch_unwind(AssertUnwindSafe(f)) else { panic!("no panic") };
    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
}

// ----------------------------------------------------------------------
// Counting
// ----------------------------------------------------------------------

#[test]
fn counts_match_brute_force() {
    const N: usize = 9;
    for seed in 0..60 {
        let mut rng = rng(seed);
        let mgr = Cudd::new();
        let v = vars(&mgr, N);
        mgr.shuffle_heap(&shuffled(&mut rng, N)).unwrap();
        for _ in 0..10 {
            let f = random_bdd(&mut rng, &v);
            let all: Vec<usize> = (0..N).collect();
            let minterms = (0..1 << N).filter(|&a| value(&f, &all, a)).count() as u64;
            assert_eq!(f.count_u64(N), Some(minterms));
            assert_eq!(f.count_u128(N), Some(minterms as u128));
            // Fewer or more variables: exactly down to the support size.
            let k = f.support_size().unwrap();
            for n in 0..N + 3 {
                let expect = (n >= k).then(|| (minterms << 3) >> (N + 3 - n));
                assert_eq!(f.count_u64(n), expect, "over {n} variables, support {k}");
            }
            // The complement.
            assert_eq!((!&f).count_u64(N), Some((1 << N) - minterms));

            // Over a random set of variables, in any order, with repetitions.
            let picked: Vec<usize> = (0..rng.below(2 * N)).map(|_| rng.below(N)).collect();
            let over: Vec<Bdd> = picked.iter().map(|&i| v[i].clone()).collect();
            let mut distinct = picked.clone();
            distinct.sort();
            distinct.dedup();
            let r = f.count_minterm_over(&over);
            if f.support_indices().iter().all(|i| distinct.contains(i)) {
                let expect = (0..1 << distinct.len()).filter(|&a| value(&f, &distinct, a)).count();
                assert_eq!(r, Ok(expect as f64));
            } else {
                assert_eq!(r, Err(CuddError::InvalidArg));
            }
            assert_eq!(f.count_minterm_over(&v).unwrap(), minterms as f64);
        }
        drop(v);
        assert_clean(&mgr);
    }
}

/// Counts of 1 to 200 variables against `Cudd_ApaCountMinterm`, across the
/// limits of `u64` and `u128`.
#[test]
fn counts_match_the_arbitrary_precision_count() {
    let mgr = Cudd::new();
    let v = vars(&mgr, 100);
    let mut rng = rng(1000);
    let (mut some64, mut some128, mut none) = (0, 0, 0);
    for round in 0..200 {
        let start = rng.below(80);
        let mut f = random_bdd(&mut rng, &v[start..start + 20]);
        if round % 3 == 0 {
            // A few minterms over many variables: small counts of deep BDDs.
            f = v.iter().step_by(1 + rng.below(3)).fold(f, |acc, x| acc & x);
        }
        if round % 5 == 0 {
            f = !f;
        }
        let n = f.support_size().unwrap() + rng.below(180);
        let (number, digits) = f.apa_count_minterm(n).unwrap();
        let text = mgr.apa_string_decimal(digits, &number);
        assert_eq!(f.count_u128(n), text.parse::<u128>().ok(), "{text}");
        assert_eq!(f.count_u64(n), text.parse::<u64>().ok(), "{text}");
        match (f.count_u64(n), f.count_u128(n)) {
            (Some(_), _) => some64 += 1,
            (_, Some(_)) => some128 += 1,
            _ => none += 1,
        }
    }
    assert!(some64 > 10 && some128 > 10 && none > 10, "{some64} {some128} {none}");
    assert_healthy(&mgr);
}

#[test]
fn counts_of_constants_and_limits() {
    let mgr = Cudd::new();
    let (one, zero) = (mgr.bdd_one(), mgr.bdd_zero());
    assert_eq!((one.count_u64(0), one.count_u64(63), one.count_u64(64)), (Some(1), Some(1 << 63), None));
    assert_eq!((one.count_u128(64), one.count_u128(127), one.count_u128(128)), (Some(1 << 64), Some(1 << 127), None));
    assert_eq!(one.count_u128(usize::MAX), None);
    for n in [0, 1, 64, 128, 1000, usize::MAX] {
        assert_eq!((zero.count_u64(n), zero.count_u128(n)), (Some(0), Some(0)));
    }
    assert_eq!((one.count_minterm_over(&[]), zero.count_minterm_over(&[])), (Ok(1.0), Ok(0.0)));
    // The largest counts that fit: all assignments but one.
    let v = vars(&mgr, 129);
    for n in [64, 65, 128, 129] {
        let most = !mgr.bdd_and_all(&v[..n]).unwrap();
        assert_eq!(most.count_u64(n), (n == 64).then_some(u64::MAX));
        assert_eq!(most.count_u128(n), (n <= 128).then(|| u128::MAX >> (128 - n)));
    }
    let x = &v[0];
    assert_eq!((x.count_u64(0), x.count_u64(1), x.count_u64(64), x.count_u64(65)), (None, Some(1), Some(1 << 63), None));
    assert_eq!((x.count_u128(usize::MAX), (!x).count_u128(128)), (None, Some(1 << 127)));
}

/// 60000 variables on a stack of 256 KiB: no recursion.
#[test]
fn counts_do_not_recurse() {
    std::thread::Builder::new()
        .stack_size(256 << 10)
        .spawn(|| {
            const N: usize = 60_000;
            let mgr = Cudd::new();
            let cube = mgr.indices_to_cube(&(0..N).collect::<Vec<_>>()).unwrap();
            assert_eq!(cube.node_count(), N + 1);
            assert_eq!((cube.count_u64(N), cube.count_u64(N - 1)), (Some(1), None));
            assert_eq!(cube.count_u64(N + 63), Some(1 << 63));
            assert_eq!((!&cube).count_u128(N), None);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn count_minterm_over_rejects_wrong_variables() {
    let mgr = Cudd::new();
    mgr.set_handler(count_calls);
    let v = vars(&mgr, 4);
    let f = &v[0] ^ &v[2];
    let inv = Err(CuddError::InvalidArg);
    assert_eq!(f.count_minterm_over(&v[..2]), inv); // no x2
    assert_eq!(f.count_minterm_over(&[]), inv);
    assert_eq!(f.count_minterm_over(&[v[0].clone(), v[2].clone(), !&v[1]]), inv);
    assert_eq!(f.count_minterm_over(&[v[0].clone(), v[2].clone(), mgr.bdd_one()]), inv);
    assert_eq!(f.count_minterm_over(&[v[0].clone(), v[2].clone(), &v[1] & &v[3]]), inv);
    assert_eq!(calls(), 5);
    let other = Cudd::with_vars(4, 0);
    assert_eq!(f.count_minterm_over(&[v[0].clone(), other.bdd_var(2).unwrap()]), Err(CuddError::DifferentManager));
    assert_eq!(f.count_minterm_over(&[v[2].clone(), v[0].clone(), v[2].clone()]), Ok(2.0));
    drop((f, v));
    assert_clean(&mgr);
}

// ----------------------------------------------------------------------
// ADDs from functions and matrices
// ----------------------------------------------------------------------

#[test]
fn add_from_fn_matches_the_function() {
    for seed in 0..60 {
        let mut rng = rng(2000 + seed);
        const N: usize = 8;
        let mgr = Cudd::new();
        let v = add_vars(&mgr, N);
        mgr.shuffle_heap(&shuffled(&mut rng, N)).unwrap();
        if seed % 4 == 0 {
            mgr.autodyn_enable(CUDD_REORDER_SIFT);
            mgr.set_next_reordering(5);
        }
        // Some of the variables in random order, and a table of few values.
        let k = rng.below(7);
        let indices = shuffled(&mut rng, N)[..k].to_vec();
        let x: Vec<Add> = indices.iter().map(|&i| v[i].clone()).collect();
        let table: Vec<f64> =
            (0..1 << k).map(|_| [0.0, 1.0, -2.5, f64::INFINITY, f64::NEG_INFINITY, 7.0][rng.below(6)]).collect();
        let number = |a: &[bool]| a.iter().enumerate().map(|(i, &b)| (b as usize) << i).sum::<usize>();
        let mut seen = vec![0; 1 << k];
        let f = mgr
            .add_from_fn(&x, |a| {
                assert_eq!(a.len(), k);
                seen[number(a)] += 1;
                table[number(a)]
            })
            .unwrap();
        assert!(seen.iter().all(|&n| n == 1), "one call per assignment");
        for (a, &expect) in table.iter().enumerate() {
            let mut inputs = vec![false; N];
            for (i, &index) in indices.iter().enumerate() {
                inputs[index] = a >> i & 1 == 1;
            }
            assert_eq!(f.eval(&inputs).unwrap().value(), Some(expect));
        }
        // Canonical: the same handle as the sum of the minterms by hand.
        let mut g = mgr.add_zero();
        for (a, &w) in table.iter().enumerate() {
            let phase: Vec<bool> = (0..k).map(|i| a >> i & 1 == 1).collect();
            let point = if k == 0 { mgr.add_one() } else { mgr.add_compute_cube(&x, Some(&phase)).unwrap() };
            g = point.ite(&mgr.constant(w).unwrap(), &g).unwrap();
        }
        assert!(f == g);
        drop((v, x, f, g));
        assert_clean(&mgr);
    }
}

#[test]
fn add_from_fn_may_use_the_manager() {
    let mgr = Cudd::new();
    let v = add_vars(&mgr, 3);
    let g = &v[0] * &v[1];
    // Reads, builds DDs, reorders and creates variables between the calls.
    let mut k = 0;
    let f = mgr
        .add_from_fn(&v, |a| {
            k += 1;
            mgr.add_new_var().unwrap();
            mgr.reduce_heap(cudd::CuddReorderingType::Random, 0).unwrap();
            let mut inputs = a.to_vec();
            inputs.resize(mgr.read_size(), false);
            (&g + &v[2]).eval(&inputs).unwrap().value().unwrap()
        })
        .unwrap();
    assert_eq!(k, 8);
    assert!(f == &g + &v[2]);
    drop((v, f, g));
    assert_clean(&mgr);
}

#[test]
fn add_constructors_reject_bad_arguments() {
    let mgr = Cudd::new();
    mgr.set_handler(count_calls);
    let v = add_vars(&mgr, 31);
    let inv = Err(CuddError::InvalidArg);
    let never = |_: &[bool]| -> f64 { panic!("called for rejected arguments") };
    // Too many, repeated, not variables.
    assert_eq!(mgr.add_from_fn(&v, never), inv);
    assert_eq!(mgr.add_from_fn(&[v[1].clone(), v[2].clone(), v[1].clone()], never), inv);
    assert_eq!(mgr.add_from_fn(&[mgr.add_one()], never), inv);
    assert_eq!(mgr.add_from_fn(&[v[0].cmpl().unwrap()], never), inv);
    assert_eq!(mgr.add_from_fn(&[&v[0] * &v[1]], never), inv);
    // The BDD variable in an ADD handle is not an ADD variable.
    let b = mgr.bdd_var(0).unwrap();
    assert_eq!(mgr.add_from_fn(&[Add::from_node(&mgr, b.node())], never), inv);
    assert_eq!(calls(), 6);
    let other = Cudd::new();
    assert_eq!(mgr.add_from_fn(&[other.add_var(0).unwrap()], never), Err(CuddError::DifferentManager));
    calls();
    // NaN at any assignment, for a function with many values.
    for bad in 0..16 {
        let mut k = 0;
        let r = mgr.add_from_fn(&v[..4], |_| {
            k += 1;
            if k == bad + 1 { f64::NAN } else { k as f64 }
        });
        assert_eq!((r, k), (inv.clone(), bad + 1));
    }
    assert_eq!(calls(), 16);

    // Shapes: 1 row variable, 2 column variables, so 2 x 4.
    let (r, c) = (&v[..1], &v[1..3]);
    let row = [1.0, 2.0, 3.0, 4.0];
    assert!(mgr.add_from_matrix(r, c, &[row, row]).is_ok());
    assert_eq!(mgr.add_from_matrix(r, c, &[row]), inv);
    assert_eq!(mgr.add_from_matrix(r, c, &[row, row, row]), inv);
    assert_eq!(mgr.add_from_matrix::<[f64; 4]>(r, c, &[]), inv);
    assert_eq!(mgr.add_from_matrix(r, c, &[&row[..], &row[..3]]), inv);
    assert_eq!(mgr.add_from_matrix(r, c, &[vec![0.0; 4], vec![0.0; 5]]), inv);
    assert_eq!(mgr.add_from_matrix(c, r, &[row, row]), inv);
    // A variable that is a row and a column variable, too many, NaN.
    assert_eq!(mgr.add_from_matrix(&v[..1], &v[..2], &[row, row]), inv);
    assert_eq!(mgr.add_from_matrix(&v[..20], &v[20..], &[row]), inv);
    assert_eq!(mgr.add_from_matrix(r, c, &[row, [1.0, 2.0, f64::NAN, 4.0]]), inv);
    assert_eq!(calls(), 9);
    drop((v, b));
    assert_clean(&mgr);
}

/// A panic of the closure, and a failure of the manager, at every step.
#[test]
fn add_from_fn_releases_everything_on_failure() {
    let mgr = Cudd::new();
    let v = add_vars(&mgr, 4);
    for stop in 0..16 {
        let mut k = 0;
        let m = panic_message(|| {
            mgr.add_from_fn(&v, |_| {
                if k == stop {
                    panic!("closure gives up");
                }
                k += 1;
                k as f64
            })
        });
        assert_eq!(m, "closure gives up");
        assert_healthy(&mgr);
    }
    drop(v);
    assert_clean(&mgr);

    // The manager fails: a termination callback stops the `stop`-th
    // reordering, and a reordering is due after every new node.
    let mut failed = 0;
    for stop in 0..12 {
        let mgr = Cudd::new();
        let v = add_vars(&mgr, 6);
        mgr.autodyn_enable(CUDD_REORDER_SIFT);
        let left = Cell::new(stop);
        mgr.register_termination_callback(Box::new(move || {
            left.set(left.get() - 1);
            left.get() < 0
        }));
        let mut k = 0;
        let r = mgr.add_from_fn(&v, |_| {
            mgr.set_next_reordering(1);
            k += 1;
            (k * k % 23) as f64
        });
        mgr.unregister_termination_callback();
        if let Err(e) = r {
            assert_eq!(e, CuddError::Termination);
            assert_eq!(mgr.read_error_code(), CuddErrorType::Termination);
            failed += 1;
        }
        drop(v);
        assert_clean(&mgr);
    }
    assert!(failed > 3, "{failed}");
}

#[test]
fn add_from_matrix_agrees_with_matrix_multiply() {
    for seed in 0..40 {
        let mut rng = rng(3000 + seed);
        let mgr = Cudd::new();
        // A is 2^r x 2^k, B is 2^k x 2^c, on shuffled variables.
        let (r, k, c) = (rng.below(4), rng.below(4), rng.below(4));
        let v = add_vars(&mgr, 9);
        let order = shuffled(&mut rng, 9);
        let pick = |from: usize, n: usize| order[from..from + n].iter().map(|&i| v[i].clone()).collect::<Vec<Add>>();
        let (x, z, y) = (pick(0, r), pick(3, k), pick(6, c));
        let mut matrix = |r: usize, c: usize| -> Vec<Vec<f64>> {
            (0..1 << r).map(|_| (0..1 << c).map(|_| rng.below(5) as f64 - 1.0).collect()).collect()
        };
        let (a, b) = (matrix(r, k), matrix(k, c));
        let product: Vec<Vec<f64>> = (0..1 << r)
            .map(|i| (0..1 << c).map(|j| (0..1 << k).map(|l| a[i][l] * b[l][j]).sum()).collect())
            .collect();
        let fa = mgr.add_from_matrix(&x, &z, &a).unwrap();
        let fb = mgr.add_from_matrix(&z, &y, &b).unwrap();
        let fc = mgr.add_from_matrix(&x, &y, &product).unwrap();
        assert!(fa.matrix_multiply(&fb, &z).unwrap() == fc);
        // Bit i of a number is variable i of its slice.
        for (i, row) in product.iter().enumerate() {
            for (j, &expect) in row.iter().enumerate() {
                let mut inputs = vec![false; mgr.read_size()];
                x.iter().enumerate().for_each(|(b, v)| inputs[v.node_read_index().unwrap()] = i >> b & 1 == 1);
                y.iter().enumerate().for_each(|(b, v)| inputs[v.node_read_index().unwrap()] = j >> b & 1 == 1);
                assert_eq!(fc.eval(&inputs).unwrap().value(), Some(expect), "({i}, {j})");
            }
        }
        drop((v, x, y, z, fa, fb, fc));
        assert_clean(&mgr);
    }
}

// ----------------------------------------------------------------------
// n-ary and, or
// ----------------------------------------------------------------------

#[test]
fn and_all_or_all() {
    let mgr = Cudd::new();
    let v = vars(&mgr, 6);
    let mut rng = rng(4000);
    for n in 0..10 {
        let fs: Vec<Bdd> = (0..n).map(|_| random_bdd(&mut rng, &v)).collect();
        let and = fs.iter().fold(mgr.bdd_one(), |a, f| a & f);
        let or = fs.iter().fold(mgr.bdd_zero(), |a, f| a | f);
        assert!(mgr.bdd_and_all(&fs).unwrap() == and); // &Vec
        assert!(mgr.bdd_or_all(fs.iter()).unwrap() == or); // &Bdd items
        assert!(mgr.bdd_and_all(fs.clone()).unwrap() == and); // Bdd items
        assert!(mgr.bdd_or_all(fs.into_iter().rev()).unwrap() == or);
    }
    assert!(mgr.bdd_and_all(Vec::<Bdd>::new()).unwrap().is_one());
    assert!(mgr.bdd_or_all(Vec::<Bdd>::new()).unwrap().is_zero());
    // Another manager is an error, also after the result is fixed.
    let other = Cudd::with_vars(1, 0);
    let foreign = [mgr.bdd_zero(), other.bdd_var(0).unwrap()];
    assert_eq!(mgr.bdd_and_all(&foreign), Err(CuddError::DifferentManager));
    assert_eq!(other.bdd_or_all(&foreign[..1]), Err(CuddError::DifferentManager));
    drop((v, foreign));
    assert_clean(&mgr);
}

// ----------------------------------------------------------------------
// usize to C int
// ----------------------------------------------------------------------

/// Numbers that do not fit C's `int`. Truncated they would be -1, INT_MIN, 0
/// and 1, two of them valid.
const TOO_LARGE: [usize; 4] = [usize::MAX, 1 << 31, 1 << 32, (1 << 32) + 1];

#[test]
fn numbers_beyond_int_are_invalid_arguments() {
    let mgr = Cudd::with_vars(3, 4);
    mgr.set_handler(count_calls);
    mgr.set_stdout(Box::new(std::io::sink()));
    let v = vars(&mgr, 3);
    let f = (&v[0] & &v[1]) | &v[2];
    let a = f.to_add().unwrap();
    let z = mgr.zdd_one(2).unwrap();
    let cube = &v[1] & &v[2];
    let sizes = (mgr.read_size(), mgr.read_zdd_size());
    for n in TOO_LARGE {
        // (name, result): each is InvalidArg, with one call of the handler.
        macro_rules! check {
            ($($e:expr),* $(,)?) => {$(
                assert_eq!($e.map(|_| ()).map_err(CuddError::from), Err(CuddError::InvalidArg), "{} with {n}", stringify!($e));
                assert_eq!(calls(), 1, "handler calls of {}", stringify!($e));
            )*};
        }
        let sink = &mut std::io::sink();
        check!(
            // Cudd
            mgr.bdd_var(n),
            mgr.add_var(n),
            mgr.zdd_var(n),
            mgr.zdd_one(n),
            mgr.read_vars(n),
            mgr.bdd_new_var_at_level(n),
            mgr.add_new_var_at_level(n),
            mgr.reduce_heap(CUDD_REORDER_SIFT, n),
            mgr.zdd_reduce_heap(CUDD_REORDER_SIFT, n),
            mgr.shuffle_heap(&[0, n, 2]),
            mgr.zdd_shuffle_heap(&[0, n, 2, 3]),
            mgr.reserve(n),
            mgr.indices_to_cube(&[0, n]),
            mgr.zdd_vars_from_bdd_vars(n),
            mgr.add_residue(n, 3, 0, 0),
            mgr.add_residue(2, 3, 0, n),
            mgr.add_read(&mut &b"1 1\n"[..], &mut vec![], &mut vec![], &mut vec![], &mut vec![], n, 2, 1, 2),
            mgr.add_read(&mut &b"1 1\n"[..], &mut vec![], &mut vec![], &mut vec![], &mut vec![], 0, n, 1, 2),
            mgr.bdd_read(&mut &b"1 1\n"[..], &mut vec![], &mut vec![], 0, 2, n, 2),
            mgr.bdd_read(&mut &b"1 1\n"[..], &mut vec![], &mut vec![], 0, 2, 1, n),
            mgr.harwell(&mut &b""[..], &mut vec![], &mut vec![], &mut vec![], &mut vec![], 0, 2, 1, n, 0),
            // Bdd and Add
            f.count_minterm(n),
            f.density(n),
            f.ldbl_count_minterm(n),
            f.epd_print_minterm_to(n, sink),
            f.apa_print_minterm(n),
            f.apa_print_minterm_to(n, sink),
            f.apa_print_minterm_exp(n, 6),
            f.apa_print_minterm_exp_to(n, 6, sink),
            f.print(n, 1),
            f.summary(n, false),
            f.boolean_diff(n),
            f.compose(&v[0], n),
            f.permute(&[0, 1, n]),
            f.decreasing(n),
            f.increasing(n),
            f.estimate_cofactor(n, true),
            f.clipping_and(&v[0], n, true),
            f.clipping_and_abstract(&v[0], &v[1], n, false),
            f.solve_eqn(&cube, n),
            f.verify_sol(&v[..2], &[1, n]),
            f.under_approx(n, 1, false, 1.0),
            f.over_approx(3, n, false, 1.0),
            f.remap_under_approx(3, n, 1.0),
            f.remap_over_approx(n, 1, 1.0),
            f.biased_under_approx(&v[0], n, 1, 1.0, 1.0),
            f.biased_over_approx(&v[0], 3, n, 1.0, 1.0),
            f.subset_heavy_branch(n, 3),
            f.superset_heavy_branch(3, n),
            f.subset_short_paths(3, n, false),
            f.superset_short_paths(n, 3, false),
            f.subset_compress(3, n),
            f.superset_compress(n, 3),
            a.compose(&a, n),
            a.permute(&[0, n, 1]),
            a.ith_bit(n),
            a.bdd_ith_bit(n),
            // Zdd
            z.subset0(n),
            z.subset1(n),
            z.change(n),
            z.count_minterm(n),
            z.print(n, 1),
        );
        // Options and plain bools: nothing there.
        assert_eq!((mgr.read_perm(n), mgr.read_inv_perm(n)), (None, None));
        assert_eq!((mgr.read_perm_zdd(n), mgr.read_inv_perm_zdd(n)), (None, None));
        assert!(!mgr.bdd_bind_var(n) && !mgr.bdd_unbind_var(n) && !mgr.bdd_var_is_bound(n));
        assert!(mgr.make_tree_node(n, 1, 0).is_none() && mgr.make_tree_node(0, n, 0).is_none());
        assert!(mgr.make_zdd_tree_node(n, 1, 0).is_none() && mgr.make_zdd_tree_node(0, n, 0).is_none());
        assert!(f.apa_count_minterm(n).is_none());
        assert_eq!(calls(), 0);
        // Methods that cannot say so panic.
        for m in [
            panic_message(|| Cudd::with_vars(n, 0)),
            panic_message(|| Cudd::with_vars(0, n)),
            panic_message(|| mgr.set_sift_max_var(n)),
            panic_message(|| mgr.set_sift_max_swap(n)),
            panic_message(|| mgr.set_population_size(n)),
            panic_message(|| mgr.set_number_xovers(n)),
            panic_message(|| mgr.symm_profile(0, n)),
            panic_message(|| mgr.zdd_symm_profile(0, n)),
            panic_message(|| mgr.read_linear(n, 0)),
            panic_message(|| f.var_are_symmetric(0, n)),
            panic_message(|| f.is_var_essential(n, true)),
            panic_message(|| f.estimate_cofactor_simple(n)),
        ] {
            assert!(m.starts_with("Invalid argument:"), "{m}");
        }
    }
    // Nothing ran: same variables, no error code, clean.
    assert_eq!((mgr.read_size(), mgr.read_zdd_size()), sizes);
    assert_eq!(mgr.read_error_code(), CuddErrorType::NoError);
    drop((v, f, a, z, cube));
    assert_clean(&mgr);
}

/// The checks of the matrix readers that C lacks.
#[test]
fn matrix_readers_check_their_vectors() {
    let mgr = Cudd::new();
    let mut text = &b"2 2\n0 0 1\n"[..];
    // `xn` shorter than `x`.
    let r = mgr.add_read(&mut text, &mut vec![mgr.add_var(0).unwrap()], &mut vec![], &mut vec![], &mut vec![], 0, 2, 1, 2);
    assert_eq!(r.map(|_| ()), Err(CuddError::InvalidArg));
    // The 32nd new variable would not fit C's int.
    let r = mgr.bdd_read(&mut text, &mut vec![], &mut vec![], 0, 1 << 27, 1, 2);
    assert_eq!(r.map(|_| ()), Err(CuddError::InvalidArg));
    assert_clean(&mgr);
}

/// Every index that is read can be passed back unchanged, and C's sentinels
/// are `None`.
#[test]
fn indices_round_trip() {
    let mgr = Cudd::with_vars(5, 3);
    mgr.shuffle_heap(&[3, 1, 4, 0, 2]).unwrap();
    mgr.zdd_shuffle_heap(&[2, 0, 1]).unwrap();
    let v = vars(&mgr, 5);
    for i in 0..mgr.read_size() {
        assert_eq!(mgr.read_perm(i).and_then(|l| mgr.read_inv_perm(l)), Some(i));
        assert_eq!(v[i].node_read_index(), Some(i));
    }
    for i in 0..mgr.read_zdd_size() {
        assert_eq!(mgr.read_perm_zdd(i).and_then(|l| mgr.read_inv_perm_zdd(l)), Some(i));
    }
    let none = [mgr.read_perm(5), mgr.read_inv_perm(5), mgr.read_perm_zdd(3), mgr.read_inv_perm_zdd(3)];
    assert_eq!(none, [None; 4]); // C: -1
    // C: CUDD_CONST_INDEX for itself.
    let c = i32::MAX as usize;
    assert_eq!(mgr.manager().read_perm(i32::MAX), i32::MAX);
    assert_eq!([mgr.read_perm(c), mgr.read_inv_perm(c), mgr.read_perm_zdd(c), mgr.read_inv_perm_zdd(c)], [None; 4]);
    assert_eq!((mgr.bdd_zero().node_read_index(), mgr.add_zero().node_read_index()), (None, None));

    let f = (&v[3] & &v[1]) | &v[4];
    assert_eq!(mgr.indices_to_cube(&f.support_indices()).unwrap(), f.support().unwrap());
    let family = mgr.zdd_var(1).unwrap();
    let mut rebuilt = mgr.zdd_zero();
    for set in family.sets() {
        // The iterator borrows the manager: collect outside of it.
        let _: &Vec<usize> = &set;
    }
    for set in family.sets().collect::<Vec<_>>() {
        rebuilt |= set.iter().fold(mgr.zdd_empty_set_family(), |z: Zdd, &e| z.change(e).unwrap());
    }
    assert!(rebuilt == family);
    // The zero function has no path (C: 100000000).
    let zero = mgr.bdd_zero();
    assert_eq!(zero.shortest_length(None), Ok(None));
    assert_eq!(zero.shortest_path(None, None).map(|(p, l)| (p.is_zero(), l)), Ok((true, None)));
    assert_eq!(zero.largest_cube().map(|(p, l)| (p.is_zero(), l)), Ok((true, None)));
    assert_eq!(mgr.add_zero().shortest_length(None), Ok(None));
    assert_eq!(mgr.bdd_one().shortest_length(None), Ok(Some(0)));
    // pick_one_cube: a cube of f, `None` for the variables it leaves open.
    let cube = f.pick_one_cube().unwrap();
    assert_eq!(cube.len(), 5);
    let lits = cube.iter().enumerate().filter_map(|(i, l)| l.map(|p| if p { v[i].clone() } else { !&v[i] }));
    assert!(mgr.bdd_and_all(lits).unwrap() <= f);
}

// ----------------------------------------------------------------------
// The error code
// ----------------------------------------------------------------------

/// Two functions whose conjunction is not cached and needs many nodes.
fn large_operands(mgr: &Cudd) -> (Bdd, Bdd) {
    let v = vars(mgr, 20);
    let f = (0..10).fold(mgr.bdd_zero(), |acc, i| acc | (&v[i] & &v[i + 10]));
    let parity = v.iter().fold(mgr.bdd_zero(), |acc, x| acc ^ x);
    (f, parity)
}

/// A manager whose last operation failed with `TooManyNodes`.
fn after_too_many_nodes() -> (Cudd, Bdd, Bdd) {
    let mgr = Cudd::new();
    let (f, g) = large_operands(&mgr);
    assert_eq!(f.and_limit(&g, 10), Err(CuddError::TooManyNodes));
    assert_eq!(mgr.read_error_code(), CuddErrorType::TooManyNodes);
    (mgr, f, g)
}

/// F3: the code of a failure is not reported by a later one.
#[test]
fn a_failure_does_not_report_an_earlier_code() {
    // C returns failure without a code for each of these.
    let (mgr, f, _g) = after_too_many_nodes();
    assert_eq!(mgr.node_count(&[]), Err(CuddError::Unexpected));
    let (mgr2, _f, _g) = after_too_many_nodes();
    assert_eq!(mgr2.read_vars(99).map(|_| ()), Err(CuddError::Unexpected));
    assert_eq!(mgr2.read_error_code(), CuddErrorType::NoError);
    // An error with its own code replaces the old one.
    assert_eq!(f.and_limit(&mgr.bdd_one(), 10).map(|_| ()), Ok(()));
    assert_eq!(f.cofactor(&f), Err(CuddError::InvalidArg));
    assert_eq!(mgr.read_error_code(), CuddErrorType::InvalidArg);
    // dddmp fails without a manager code.
    let (mgr, _f, _g) = after_too_many_nodes();
    let garbage = mgr.bdd_load_from(&mut &b"not a dddmp file"[..], &LoadOptions::default());
    assert!(matches!(garbage, Err(DddmpError::Failed(_))), "{garbage:?}");
    // The first root of a store that cannot be written.
    struct Full;
    impl std::io::Write for Full {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("full"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let (_mgr, f, _g) = after_too_many_nodes();
    let r = f.store_to(&mut Full, &StoreOptions::default());
    assert!(!matches!(r, Ok(()) | Err(DddmpError::Cudd(_))), "{r:?}");
}

#[test]
fn a_successful_operation_leaves_no_code() {
    let (mgr, f, _) = after_too_many_nodes();
    let _ = &f & &f;
    assert_eq!(mgr.read_error_code(), CuddErrorType::NoError);
    let (mgr, ..) = after_too_many_nodes();
    mgr.reduce_heap(CUDD_REORDER_SIFT, 0).unwrap();
    assert_eq!(mgr.read_error_code(), CuddErrorType::NoError);
    let (mgr, f, _) = after_too_many_nodes();
    f.store_to(&mut Vec::new(), &StoreOptions::default()).unwrap();
    assert_eq!(mgr.read_error_code(), CuddErrorType::NoError);
}

#[test]
fn reads_settings_clones_drops_and_rejections_keep_the_code() {
    let (mgr, f, g) = after_too_many_nodes();
    let kept = |what: &str| assert_eq!(mgr.read_error_code(), CuddErrorType::TooManyNodes, "{what}");
    let _ = (mgr.read_size(), mgr.read_node_count(), mgr.read_perm(0), mgr.read_keys(), mgr.order_string());
    kept("reads of the manager");
    let _ = (f.node_count(), f.support_indices(), f.node_read_index(), f.count_u64(20), f.count_leaves());
    kept("reads of a DD");
    let _ = (f == g, f <= g, f.leq(&g), f.is_cube(), f.eval(&[false; 20]).unwrap());
    kept("comparisons");
    drop(f.clone());
    drop(mgr.bdd_one());
    kept("clones, drops and constants");
    mgr.autodyn_enable(CUDD_REORDER_SIFT);
    mgr.set_max_growth(1.5);
    kept("settings");
    assert_eq!(f.cubes().count(), f.cubes().count());
    kept("iterators");
    let _ = mgr.manager().read_size();
    kept("a borrow of the manager");
    // Rejected before anything ran.
    assert_eq!(f.compose(&g, usize::MAX), Err(CuddError::InvalidArg));
    assert_eq!(f.permute(&[0]), Err(CuddError::InvalidArg));
    let other = Cudd::with_vars(1, 0);
    assert_eq!(f.and(&other.bdd_var(0).unwrap()), Err(CuddError::DifferentManager));
    kept("rejected arguments");
    // An operation in another manager.
    let _ = f.transfer(&other).unwrap();
    kept("the source of a transfer");
    mgr.clear_error_code();
    assert_eq!(mgr.read_error_code(), CuddErrorType::NoError);
}

#[test]
fn a_code_of_a_c_style_call_is_visible_until_the_next_operation() {
    let mgr = Cudd::new();
    let v = vars(&mgr, 3);
    let f = &v[0] | &v[1];
    // Cudd_Cofactor by a non-cube: CUDD_INVALID_ARG.
    assert!(mgr.manager().cofactor(v[2].node(), f.node()).is_none());
    assert_eq!(mgr.read_error_code(), CuddErrorType::InvalidArg);
    // `from_raw` reports it for the caller's result.
    let r = mgr.manager().cofactor(v[2].node(), f.node());
    assert_eq!(Bdd::from_raw(&mgr, r), Err(CuddError::InvalidArg));
    assert_eq!(mgr.read_error_code(), CuddErrorType::InvalidArg);
    let _ = &f & &v[2];
    assert_eq!(mgr.read_error_code(), CuddErrorType::NoError);
}

/// A manager error during a dddmp load is still reported as such.
#[test]
fn a_manager_error_in_a_load_is_reported() {
    let src = Cudd::new();
    let (f, g) = large_operands(&src);
    let mut buf = Vec::new();
    (&f ^ &g).store_to(&mut buf, &StoreOptions::default()).unwrap();
    let dst = Cudd::with_vars(20, 0);
    dst.autodyn_enable(CUDD_REORDER_SIFT);
    dst.set_next_reordering(50);
    dst.register_termination_callback(Box::new(|| true));
    let r = dst.bdd_load_from(&mut &buf[..], &LoadOptions::default());
    dst.unregister_termination_callback();
    assert!(matches!(r, Err(DddmpError::Cudd(CuddError::Termination))), "{r:?}");
    assert_eq!(dst.read_error_code(), CuddErrorType::Termination);
    // And it does not linger.
    let garbage = dst.bdd_load_from(&mut &b"not a dddmp file"[..], &LoadOptions::default());
    assert!(matches!(garbage, Err(DddmpError::Failed(_))), "{garbage:?}");
    // Not `assert_clean`: C's loader does not release the nodes that it built
    // before it failed (kept by the port, see cudd/src/dddmp/load.rs).
    assert_healthy(&dst);
}

/// The panic of a termination callback is resumed, and the `Termination`
/// code that its wrapper caused does not stay.
#[test]
fn a_callback_panic_leaves_no_code() {
    let mgr = Cudd::new();
    let (f, g) = large_operands(&mgr);
    mgr.autodyn_enable(CUDD_REORDER_SIFT);
    mgr.set_next_reordering(1);
    mgr.register_termination_callback(Box::new(|| panic!("callback gives up")));
    assert_eq!(panic_message(|| f.and(&g)), "callback gives up");
    mgr.unregister_termination_callback();
    assert_eq!(mgr.read_error_code(), CuddErrorType::NoError);
    drop((f, g));
    assert_clean(&mgr);
}
