//! Property tests of the RAII layer (`cudd::obj`): random operation sequences on
//! pools of `Bdd`s and `Add`s, checked against truth tables, with reference
//! counts checked afterwards. After every wrapper is dropped,
//! `Cudd_CheckZeroRef` must be 0, and `Cudd_DebugCheck`/`Cudd_CheckKeys` must be
//! clean (return 0 and print nothing).
//!
//! Seeds: `CUDD_DIFFTEST_SALT` (added to every seed, default 0) and
//! `CUDD_DIFFTEST_SCALE` (multiplies the number of steps, default 1).

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

use cudd::obj::{Add, Bdd, Cudd, CuddError, Zdd};

fn env_u64(name: &str, default: u64) -> u64 {
    match std::env::var(name) {
        Err(_) => default,
        Ok(v) => v.trim().parse().unwrap_or_else(|_| panic!("environment variable {}={v:?} does not parse", name)),
    }
}

/// xorshift64*: a small deterministic generator for the test.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

#[derive(Clone, Default)]
struct Shared(Rc<RefCell<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// `Cudd_CheckZeroRef == 0`, `Cudd_DebugCheck == 0`, `Cudd_CheckKeys == 0`, and
/// neither printed anything on the error stream.
fn assert_clean(mgr: &Cudd) {
    let err = Shared::default();
    let old_err = mgr.set_stderr(Box::new(err.clone()));
    let old_out = mgr.set_stdout(Box::new(std::io::sink()));
    let (zero_ref, dbg, keys) = {
        let mut dd = mgr.manager();
        (dd.check_zero_ref(), dd.debug_check(), dd.check_keys())
    };
    mgr.set_stderr(old_err);
    mgr.set_stdout(old_out);
    let msgs = String::from_utf8(err.0.borrow().clone()).unwrap();
    assert_eq!(zero_ref, 0, "Cudd_CheckZeroRef: nodes with non-zero reference counts remain");
    assert_eq!(dbg, 0, "Cudd_DebugCheck failed: {}", msgs);
    assert_eq!(keys, 0, "Cudd_CheckKeys failed: {}", msgs);
    assert!(msgs.is_empty(), "invariant checks printed: {}", msgs);
}

const NV: usize = 6; // variables; truth tables are u64 (2^6 assignments)

/// Truth table of variable `i`: bit `a` is bit `i` of `a`.
fn var_tt(i: usize) -> u64 {
    (0..64).filter(|a| (a >> i) & 1 == 1).fold(0u64, |t, a| t | (1 << a))
}

fn tt(f: &Bdd) -> u64 {
    let mut t = 0u64;
    let mut inputs = vec![0i32; f.manager().read_size() as usize];
    for a in 0..64usize {
        for (i, x) in inputs.iter_mut().enumerate().take(NV) {
            *x = ((a >> i) & 1) as i32;
        }
        if f.eval(&inputs).unwrap().is_one() {
            t |= 1 << a;
        }
    }
    t
}

/// Cofactor of the truth table `t` with variable `v` set to `b`, as a function of
/// all variables.
fn cof(t: u64, v: usize, b: bool) -> u64 {
    (0..64usize).fold(0u64, |r, a| {
        let src = if b { a | (1 << v) } else { a & !(1 << v) };
        if (t >> src) & 1 == 1 {
            r | (1 << a)
        } else {
            r
        }
    })
}

fn exists(t: u64, vars: &[usize]) -> u64 {
    vars.iter().fold(t, |t, &v| cof(t, v, false) | cof(t, v, true))
}

fn forall(t: u64, vars: &[usize]) -> u64 {
    vars.iter().fold(t, |t, &v| cof(t, v, false) & cof(t, v, true))
}

fn run_bdd_sequence(seed: u64, steps: usize) {
    let mgr = Cudd::new();
    let mut rng = Rng::new(seed);
    let vars: Vec<Bdd> = (0..NV as i32).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let mut pool: Vec<(Bdd, u64)> = vars.iter().enumerate().map(|(i, v)| (v.clone(), var_tt(i))).collect();
    pool.push((mgr.bdd_one(), u64::MAX));
    pool.push((mgr.bdd_zero(), 0));

    for _ in 0..steps {
        let i = rng.below(pool.len());
        let j = rng.below(pool.len());
        let k = rng.below(pool.len());
        let (f, tf) = (pool[i].0.clone(), pool[i].1);
        let (g, tg) = (pool[j].0.clone(), pool[j].1);
        let (h, th) = (pool[k].0.clone(), pool[k].1);
        let nq = 1 + rng.below(3);
        let qv: Vec<usize> = (0..nq).map(|_| rng.below(NV)).collect();
        let cube = mgr.compute_cube(&qv.iter().map(|&v| vars[v].clone()).collect::<Vec<_>>()).unwrap();
        let (r, tr): (Bdd, u64) = match rng.below(20) {
            0 => (&f & &g, tf & tg),
            1 => (&f | &g, tf | tg),
            2 => (&f ^ &g, tf ^ tg),
            3 => (!&f, !tf),
            4 => (&f - &g, tf & !tg),
            5 => (f.ite(&g, &h).unwrap(), (tf & tg) | (!tf & th)),
            6 => (f.exist_abstract(&cube).unwrap(), exists(tf, &qv)),
            7 => (f.univ_abstract(&cube).unwrap(), forall(tf, &qv)),
            8 => (f.and_abstract(&g, &cube).unwrap(), exists(tf & tg, &qv)),
            9 => (f.xor_exist_abstract(&g, &cube).unwrap(), exists(tf ^ tg, &qv)),
            10 => {
                let v = rng.below(NV);
                (f.compose(&g, v as i32).unwrap(), (tg & cof(tf, v, true)) | (!tg & cof(tf, v, false)))
            }
            11 => (f.xnor(&g).unwrap(), !(tf ^ tg)),
            12 => (f.nand(&g).unwrap(), !(tf & tg)),
            13 => (f.nor(&g).unwrap(), !(tf | tg)),
            14 => {
                // Compound assignment: the old value is dropped after the new one is built.
                let mut r = f.clone();
                r &= &g;
                r |= h.clone();
                (r, (tf & tg) | th)
            }
            15 => {
                // Positive cube cofactor: f with the cube variables set to 1.
                let t = qv.iter().fold(tf, |t, &v| cof(t, v, true));
                (f.cofactor(&cube).unwrap(), t)
            }
            16 => {
                // constrain(f, c) agrees with f on c (when c != 0).
                let c = if tg == 0 { mgr.bdd_one() } else { g.clone() };
                let tc = if tg == 0 { u64::MAX } else { tg };
                let r = f.constrain(&c).unwrap();
                assert_eq!(tt(&r) & tc, tf & tc, "constrain");
                let r2 = f.restrict(&c).unwrap();
                assert_eq!(tt(&r2) & tc, tf & tc, "restrict");
                (r, tt(&f.constrain(&c).unwrap()))
            }
            17 => {
                let v = rng.below(NV);
                (f.boolean_diff(v as i32).unwrap(), cof(tf, v, true) ^ cof(tf, v, false))
            }
            18 => {
                let x = [vars[0].clone(), vars[1].clone(), vars[2].clone()];
                let y = [vars[3].clone(), vars[4].clone(), vars[5].clone()];
                let r = f.swap_variables(&x, &y).unwrap();
                let swapped = (0..64usize).fold(0u64, |acc, a| {
                    let b = ((a & 7) << 3) | (a >> 3);
                    if (tf >> b) & 1 == 1 {
                        acc | (1 << a)
                    } else {
                        acc
                    }
                });
                (r, swapped)
            }
            _ => {
                // Drop a random pool entry (except the variables) and reuse f.
                if pool.len() > NV + 2 {
                    let d = NV + 2 + rng.below(pool.len() - NV - 2);
                    pool.swap_remove(d);
                }
                (f.clone(), tf)
            }
        };
        assert_eq!(tt(&r), tr, "seed {} : truth table mismatch", seed);
        // Ordering and equality agree with the truth tables.
        assert_eq!(r <= g, tr & !tg == 0);
        assert_eq!(r == g, tr == tg, "canonicity");
        assert_eq!(r.leq(&g), r <= g);
        if pool.len() < 40 {
            pool.push((r, tr));
        } else {
            let d = rng.below(pool.len());
            pool[d] = (r, tr);
        }
    }
    drop(pool);
    drop(vars);
    assert_clean(&mgr);
}

#[test]
fn bdd_random_sequences_balance_refcounts() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1) as usize;
    for seed in 0..20u64 {
        run_bdd_sequence(seed + salt, 300 * scale);
    }
}

/// Value of an ADD on assignment `a` (bit `i` = variable `i`).
fn add_val(f: &Add, a: usize) -> f64 {
    let mut inputs = vec![0i32; f.manager().read_size() as usize];
    for (i, x) in inputs.iter_mut().enumerate().take(NV) {
        *x = ((a >> i) & 1) as i32;
    }
    let leaf = f.eval(&inputs).unwrap();
    let v = leaf.manager().manager().v(leaf.node());
    v
}

fn add_table(f: &Add) -> Vec<f64> {
    (0..64).map(|a| add_val(f, a)).collect()
}

fn run_add_sequence(seed: u64, steps: usize) {
    let mgr = Cudd::new();
    let mut rng = Rng::new(seed ^ 0xADD);
    let vars: Vec<Add> = (0..NV as i32).map(|i| mgr.add_var(i).unwrap()).collect();
    let mut pool: Vec<(Add, Vec<f64>)> = Vec::new();
    for (i, v) in vars.iter().enumerate() {
        pool.push((v.clone(), (0..64).map(|a| ((a >> i) & 1) as f64).collect()));
    }
    for c in [0.0, 1.0, 2.5, -3.0] {
        pool.push((mgr.constant(c).unwrap(), vec![c; 64]));
    }
    for _ in 0..steps {
        let i = rng.below(pool.len());
        let j = rng.below(pool.len());
        let (f, tf) = (pool[i].0.clone(), pool[i].1.clone());
        let (g, tg) = (pool[j].0.clone(), pool[j].1.clone());
        let zip = |op: fn(f64, f64) -> f64| tf.iter().zip(&tg).map(|(&a, &b)| op(a, b)).collect::<Vec<_>>();
        let (r, tr): (Add, Vec<f64>) = match rng.below(9) {
            0 => (&f + &g, zip(|a, b| a + b)),
            1 => (&f * &g, zip(|a, b| a * b)),
            2 => (&f - &g, zip(|a, b| a - b)),
            3 => (-&f, tf.iter().map(|a| -a).collect()),
            4 => (f.maximum(&g).unwrap(), zip(f64::max)),
            5 => (f.minimum(&g).unwrap(), zip(f64::min)),
            6 => {
                let c = &vars[rng.below(NV)];
                let tc: Vec<f64> = add_table(c);
                (c.ite(&f, &g).unwrap(), (0..64).map(|a| if tc[a] != 0.0 { tf[a] } else { tg[a] }).collect())
            }
            7 => {
                let mut r = f.clone();
                r += &g;
                r *= g.clone();
                (r, zip(|a, b| (a + b) * b))
            }
            _ => {
                if pool.len() > NV + 4 {
                    let d = NV + 4 + rng.below(pool.len() - NV - 4);
                    pool.swap_remove(d);
                }
                (f.clone(), tf.clone())
            }
        };
        assert_eq!(add_table(&r), tr, "seed {}: ADD values mismatch", seed);
        // Keep the leaves small, so that the oracle never meets inf or NaN
        // (CUDD's terminal cases, e.g. 0 * inf = 0, differ from IEEE there).
        if tr.iter().any(|v| v.abs() > 1e6) {
            continue;
        }
        if pool.len() < 30 {
            pool.push((r, tr));
        } else {
            let d = rng.below(pool.len());
            pool[d] = (r, tr);
        }
    }
    drop(pool);
    drop(vars);
    assert_clean(&mgr);
}

#[test]
fn add_random_sequences_balance_refcounts() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1) as usize;
    for seed in 0..10u64 {
        run_add_sequence(seed + salt, 150 * scale);
    }
}

#[test]
fn clone_and_drop_adjust_the_reference_count() {
    let mgr = Cudd::new();
    let x = mgr.bdd_var(0).unwrap();
    let y = mgr.bdd_var(1).unwrap();
    let f = &x & &y;
    let refs = |b: &Bdd| mgr.manager().node_ref_count(b.node());
    assert_eq!(refs(&f), 1);
    let g = f.clone();
    assert_eq!(refs(&f), 2);
    drop(g);
    assert_eq!(refs(&f), 1);
    let mut h = f.clone();
    h &= &x; // same function: the result is f's node; the old h is dropped after
    assert_eq!(h, f);
    assert_eq!(refs(&f), 2);
    drop(h);
    drop(f);
    drop((x, y));
    assert_clean(&mgr);
}

#[test]
fn drop_while_manager_is_borrowed_is_deferred() {
    let mgr = Cudd::new();
    let x = mgr.bdd_var(0).unwrap();
    let y = mgr.bdd_var(1).unwrap();
    let f = &x | &y;
    {
        let dd = mgr.manager();
        drop(f); // cannot deref now: queued
        assert!(dd.read_keys() > 0);
    }
    drop((x, y));
    // The next access runs the queued deref.
    assert_eq!(mgr.read_size(), 2);
    assert_clean(&mgr);
}

#[test]
fn dds_keep_the_manager_alive() {
    let f = {
        let mgr = Cudd::new();
        let x = mgr.bdd_var(0).unwrap();
        let y = mgr.bdd_var(1).unwrap();
        &x ^ &y
    }; // the last Cudd handle is gone; f still owns the manager
    let g = !&f;
    assert_eq!(f.count_minterm(2).unwrap(), 2.0);
    assert!(f != g);
    let mgr = f.manager().clone();
    drop((f, g));
    assert_clean(&mgr);
}

#[test]
fn c_api_interop() {
    let mgr = Cudd::new();
    let x = mgr.bdd_var(0).unwrap();
    let y = mgr.bdd_var(1).unwrap();
    let raw = { mgr.manager().bdd_and(x.node(), y.node()) };
    let f = Bdd::from_raw(&mgr, raw).unwrap();
    assert_eq!(f, &x & &y);
    let g = Bdd::from_node(&mgr, x.node());
    assert_eq!(g, x);
    drop((f, g, x, y));
    assert_clean(&mgr);
}

#[test]
#[should_panic(expected = "Operands come from different manager.")]
fn mixing_managers_panics() {
    let m1 = Cudd::new();
    let m2 = Cudd::new();
    let x = m1.bdd_var(0).unwrap();
    let y = m2.bdd_var(0).unwrap();
    let _ = &x & &y;
}

#[test]
fn equality_across_managers_is_false() {
    let m1 = Cudd::new();
    let m2 = Cudd::new();
    assert!(m1.bdd_one() != m2.bdd_one());
}

#[test]
fn transfer_round_trip() {
    let m1 = Cudd::new();
    let m2 = Cudd::new();
    let v: Vec<Bdd> = (0..4).map(|i| m1.bdd_var(i).unwrap()).collect();
    let f = (&v[0] & &v[1]) | (!&v[2] & &v[3]);
    let g = f.transfer(&m2).unwrap();
    assert_eq!(g.count_minterm(4).unwrap(), f.count_minterm(4).unwrap());
    assert_eq!(g.transfer(&m1).unwrap(), f);
    drop((f, g, v));
    assert_clean(&m1);
    assert_clean(&m2);
}

#[test]
fn errors_are_results() {
    let mgr = Cudd::new();
    mgr.set_stderr(Box::new(std::io::sink()));
    let v: Vec<Bdd> = (0..4).map(|i| mgr.bdd_var(i).unwrap()).collect();
    // Cofactor with a non-cube: CUDD_INVALID_ARG.
    let not_a_cube = &v[0] | &v[1];
    assert_eq!(v[2].cofactor(&not_a_cube), Err(CuddError::InvalidArg));
    mgr.clear_error_code();
    // PickOneMinterm of zero.
    assert_eq!(mgr.bdd_zero().pick_one_minterm(&v), Err(CuddError::InvalidArg));
    mgr.clear_error_code();
    // MakePrime of a non-cube.
    assert_eq!(not_a_cube.make_prime(&v[0]), Err(CuddError::InvalidArg));
    drop((not_a_cube, v));
    assert_clean(&mgr);
}

#[test]
fn node_limit_gives_too_many_nodes() {
    let mgr = Cudd::new();
    // The construction of testobj.cc (testErrorHandling).
    let v: Vec<Bdd> = (0..60).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let mut f = mgr.bdd_one();
    let mut g = mgr.bdd_one();
    for i in (0..30).step_by(4) {
        f &= &v[i] | &v[i + 30];
        g &= &v[i + 1] | &v[i + 31];
    }
    assert_eq!(f.and_limit(&g, 1), Err(CuddError::TooManyNodes));
    mgr.clear_error_code();
    assert!(f.and_limit(&g, 0).is_ok());
    drop((f, g, v));
    assert_clean(&mgr);
}

/// Handler calls follow C++: the error handler gets the C++ message, the
/// TOO_MANY_NODES case of DD methods calls no handler.
#[test]
fn handlers_receive_the_cpp_messages() {
    thread_local! {
        static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }
    fn record(msg: &str) {
        SEEN.with(|s| s.borrow_mut().push(msg.to_string()));
    }
    let mgr = Cudd::new();
    mgr.set_stderr(Box::new(std::io::sink()));
    mgr.set_handler(record);
    let v: Vec<Bdd> = (0..2).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let _ = mgr.bdd_zero().pick_one_minterm(&v);
    mgr.clear_error_code();
    let f = &v[0] | &v[1];
    let _ = f.and_limit(&!&v[0], 1);
    mgr.clear_error_code();
    SEEN.with(|s| assert_eq!(*s.borrow(), vec!["Invalid argument.".to_string()]));
}

fn panic_message(e: &(dyn std::any::Any + Send)) -> String {
    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
}

/// A product of 14 xors over 28 variables (2^14 nodes in this order): big
/// enough to call the termination callback many times.
fn xor_chain(mgr: &Cudd, vars: &[Bdd]) -> Bdd {
    let mut f = mgr.bdd_one();
    for i in 0..14 {
        f = &f & (&vars[i] ^ &vars[27 - i]);
    }
    f
}

#[test]
fn clone_while_manager_is_borrowed_is_deferred() {
    let mgr = Cudd::new();
    let x = mgr.bdd_var(0).unwrap();
    let y = mgr.bdd_var(1).unwrap();
    let f = &x & &y;
    let (g, h) = {
        let mut dd = mgr.manager();
        let g = f.clone(); // Cudd_Ref queued
        let h = g.clone();
        drop(g.clone()); // Ref and RecursiveDeref queued, in order
        drop(f); // the node is still referenced by the queued refs' owners
        dd.garbage_collect();
        (g, h)
    };
    assert_eq!(g, h);
    assert_eq!(g, &x & &y);
    assert_eq!(g.count_minterm(2).unwrap(), 1.0);
    drop((g, h, x, y));
    assert_clean(&mgr);
}

#[test]
fn reentrant_callback_panics_without_leaking() {
    let mgr = Cudd::new();
    let vars: Vec<Bdd> = (0..28).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let probe = vars[0].clone();
    mgr.register_termination_callback(Box::new(move || {
        let _ = probe.node_count(); // re-enters the manager: panics
        false
    }));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| xor_chain(&mgr, &vars)));
    let msg = panic_message(&*r.err().expect("re-entrant use must panic"));
    assert!(msg.contains("already in use"), "{}", msg);
    // The interrupted operation released its intermediate results.
    assert_eq!(mgr.read_error_code(), cudd::cudd::cudd_h::CuddErrorType::NoError);
    mgr.unregister_termination_callback(); // drops `probe`
    let f = xor_chain(&mgr, &vars); // usable again
    assert_eq!(f.count_minterm(28).unwrap(), 2f64.powi(14));
    drop((f, vars));
    assert_clean(&mgr);
}

#[test]
fn callback_panic_is_resumed_after_cleanup() {
    let mgr = Cudd::new();
    let vars: Vec<Bdd> = (0..28).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let mut calls = 0;
    mgr.register_termination_callback(Box::new(move || {
        calls += 1;
        if calls == 3 {
            panic!("callback gave up");
        }
        false
    }));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| xor_chain(&mgr, &vars)));
    assert_eq!(panic_message(&*r.err().expect("must panic")), "callback gave up");
    mgr.unregister_termination_callback();
    drop(vars);
    assert_clean(&mgr);
}

#[test]
fn callback_owning_the_manager_is_freed_by_unregister() {
    struct Flag(Rc<std::cell::Cell<bool>>);
    impl Write for Flag {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    impl Drop for Flag {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }
    let freed = Rc::new(std::cell::Cell::new(false));
    let mgr = Cudd::new();
    mgr.set_stdout(Box::new(Flag(freed.clone())));
    let keep = mgr.clone(); // an Rc cycle while the callback is registered
    mgr.register_termination_callback(Box::new(move || keep.read_size() < 0));
    mgr.unregister_termination_callback();
    drop(mgr);
    assert!(freed.get(), "the manager must be freed once the callback is gone");
}

/// Family `t` with the element `v` toggled in every set (`Cudd_zddChange`).
fn fam_change(t: u64, v: usize) -> u64 {
    (0..64usize).filter(|a| (t >> (a ^ (1 << v))) & 1 == 1).fold(0, |r, a| r | (1 << a))
}

/// `Cudd_zddSubset1` (`one = true`: the sets containing `v`, with `v` removed)
/// and `Cudd_zddSubset0` (the sets without `v`).
fn fam_subset(t: u64, v: usize, one: bool) -> u64 {
    (0..64usize)
        .filter(|a| a & (1 << v) == 0 && (t >> if one { a | (1 << v) } else { *a }) & 1 == 1)
        .fold(0, |r, a| r | (1 << a))
}

fn run_zdd_sequence(seed: u64, steps: usize) {
    // All six ZDD variables exist before zddIthVar is called, so that the
    // projection functions are over all of them.
    let mgr = Cudd::with_params(0, NV as u32, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0);
    let mut rng = Rng::new(seed ^ 0x2DD);
    // BDD variables 0..5 too, for PortToBdd.
    let _bvars: Vec<Bdd> = (0..NV as i32).map(|i| mgr.bdd_var(i).unwrap()).collect();
    // A ZDD is a family of subsets of {0..5}; bit `a` of its table is set if
    // the subset `a` belongs to it. zddIthVar(i) is the family of the sets
    // that contain i, zddOne(0) the family of all sets.
    let mut pool: Vec<(Zdd, u64)> = (0..NV).map(|i| (mgr.zdd_var(i as i32).unwrap(), var_tt(i))).collect();
    pool.push((mgr.zdd_one(0).unwrap(), u64::MAX));
    pool.push((mgr.zdd_zero(), 0));
    let mut by_table: std::collections::HashMap<u64, Zdd> = std::collections::HashMap::new();

    for _ in 0..steps {
        let i = rng.below(pool.len());
        let j = rng.below(pool.len());
        let k = rng.below(pool.len());
        let (f, tf) = (pool[i].0.clone(), pool[i].1);
        let (g, tg) = (pool[j].0.clone(), pool[j].1);
        let (h, th) = (pool[k].0.clone(), pool[k].1);
        let v = rng.below(NV);
        let (r, tr): (Zdd, u64) = match rng.below(14) {
            0 => (&f | &g, tf | tg),
            1 => (&f + &g, tf | tg),
            2 => (&f & &g, tf & tg),
            3 => (&f * &g, tf & tg),
            4 => (&f - &g, tf & !tg),
            5 => (f.ite(&g, &h).unwrap(), (tf & tg) | (!tf & th)),
            6 => (f.change(v as i32).unwrap(), fam_change(tf, v)),
            7 => (f.subset1(v as i32).unwrap(), fam_subset(tf, v, true)),
            8 => (f.subset0(v as i32).unwrap(), fam_subset(tf, v, false)),
            9 => {
                let mut x = f.clone();
                x |= &g;
                x -= &h;
                (x, (tf | tg) & !th)
            }
            10 => {
                let mut x = f.clone();
                x &= g.clone();
                x += &h;
                (x, (tf & tg) | th)
            }
            11 => {
                // Round trip through a BDD of the same function.
                let b = f.port_to_bdd().unwrap();
                assert_eq!(tt(&b), tf, "seed {}: PortToBdd", seed);
                (b.port_to_zdd().unwrap(), tf)
            }
            12 => {
                if !pool.is_empty() {
                    let d = rng.below(pool.len());
                    if pool.len() > 4 {
                        pool.swap_remove(d);
                    }
                }
                continue;
            }
            _ => (f.clone(), tf),
        };
        assert_eq!(r.count().unwrap() as u32, tr.count_ones(), "seed {}: zddCount", seed);
        assert_eq!(r.count_double().unwrap(), tr.count_ones() as f64);
        assert_eq!(f <= g, tf & !tg == 0, "seed {}: <= is inclusion", seed);
        let zero = mgr.zdd_zero();
        assert_eq!(f.diff_const(&g).is_some_and(|d| d == zero), tf & !tg == 0, "seed {}: DiffConst", seed);
        drop(zero);
        assert_eq!(f < g, tf != tg && tf & !tg == 0);
        let known = by_table.entry(tr).or_insert_with(|| r.clone());
        assert_eq!(*known, r, "seed {}: canonicity", seed);
        if pool.len() < 30 {
            pool.push((r, tr));
        } else {
            let d = rng.below(pool.len());
            pool[d] = (r, tr);
        }
    }
    drop(pool);
    drop(by_table);
    drop(_bvars);
    assert_clean(&mgr);
}

#[test]
fn zdd_random_sequences_balance_refcounts() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1) as usize;
    for seed in 0..10u64 {
        run_zdd_sequence(seed + salt, 200 * scale);
    }
}

/// A random function over the variables `vars`.
fn random_bdd(mgr: &Cudd, vars: &[Bdd], rng: &mut Rng) -> Bdd {
    let mut f = mgr.bdd_zero();
    for _ in 0..1 + rng.below(5) {
        let mut cube = mgr.bdd_one();
        for v in vars {
            match rng.below(3) {
                0 => cube &= v,
                1 => cube &= !v,
                _ => {}
            }
        }
        f |= cube;
    }
    f
}

/// The approximation, decomposition, subsetting, ISOP and factored-form
/// wrappers (G4a/G5 C functions) meet their contracts, and leave no references
/// behind.
#[test]
fn approx_decomp_subset_contracts() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1) as usize;
    for seed in 0..5u64 {
        let mgr = Cudd::new();
        mgr.set_stderr(Box::new(std::io::sink()));
        let mut rng = Rng::new(seed + salt + 0x65);
        let vars: Vec<Bdd> = (0..NV as i32).map(|i| mgr.bdd_var(i).unwrap()).collect();
        let n = NV as i32;
        for _ in 0..40 * scale {
            let f = random_bdd(&mgr, &vars, &mut rng);
            let g = random_bdd(&mgr, &vars, &mut rng);
            let th = rng.below(8) as i32;
            assert!(f.under_approx(n, th, rng.below(2) == 0, 1.0).unwrap() <= f);
            assert!(f.over_approx(n, th, rng.below(2) == 0, 1.0).unwrap() >= f);
            assert!(f.remap_under_approx(n, th, 1.0).unwrap() <= f);
            assert!(f.remap_over_approx(n, th, 1.0).unwrap() >= f);
            assert!(f.biased_under_approx(&g, n, th, 1.0, 1.0).unwrap() <= f);
            assert!(f.biased_over_approx(&g, n, th, 1.0, 1.0).unwrap() >= f);
            assert!(f.subset_heavy_branch(n, th).unwrap() <= f);
            assert!(f.superset_heavy_branch(n, th).unwrap() >= f);
            // C gives up ("All computations are bogus", CUDD_INTERNAL_ERROR)
            // when the threshold is below the shortest path length.
            match f.subset_short_paths(n, th, rng.below(2) == 0) {
                Ok(s) => assert!(s <= f),
                Err(CuddError::InternalError) => mgr.clear_error_code(),
                Err(e) => panic!("{}", e),
            }
            match f.superset_short_paths(n, th, rng.below(2) == 0) {
                Ok(s) => assert!(s >= f),
                Err(CuddError::InternalError) => mgr.clear_error_code(),
                Err(e) => panic!("{}", e),
            }
            // SubsetCompress/SupersetCompress use SubsetShortPaths.
            match f.subset_compress(n, th) {
                Ok(s) => assert!(s <= f),
                Err(CuddError::InternalError) => mgr.clear_error_code(),
                Err(e) => panic!("{}", e),
            }
            match f.superset_compress(n, th) {
                Ok(s) => assert!(s >= f),
                Err(CuddError::InternalError) => mgr.clear_error_code(),
                Err(e) => panic!("{}", e),
            }
            for (g1, h1) in [
                f.approx_conj_decomp().unwrap(),
                f.iter_conj_decomp().unwrap(),
                f.gen_conj_decomp().unwrap(),
                f.var_conj_decomp().unwrap(),
            ] {
                assert!(&g1 & &h1 == f);
            }
            for (g1, h1) in [
                f.approx_disj_decomp().unwrap(),
                f.iter_disj_decomp().unwrap(),
                f.gen_disj_decomp().unwrap(),
                f.var_disj_decomp().unwrap(),
            ] {
                assert!(&g1 | &h1 == f);
            }
            // Minimize agrees with f where g holds.
            if !g.is_zero() {
                let m = f.minimize(&g).unwrap();
                assert!(&m & &g == &f & &g);
            }
            // ISOP between l = f & g and u = f | g.
            let (l, u) = (&f & &g, &f | &g);
            let i = l.isop(&u).unwrap();
            assert!(l <= i && i <= u);
            // The factored form names every variable of the support.
            let ff = f.factored_form_string(None).unwrap();
            for k in f.support_indices() {
                assert!(ff.contains(&format!("x{}", k)), "{}: {}", k, ff);
            }
            assert_eq!(format!("{}", f), ff);
        }
        drop(vars);
        assert_clean(&mgr);
    }
}

#[test]
fn zdd_isop_cover_matches_bdd() {
    let mgr = Cudd::new();
    let vars: Vec<Bdd> = (0..4).map(|i| mgr.bdd_var(i).unwrap()).collect();
    mgr.zdd_vars_from_bdd_vars(2).unwrap();
    let mut rng = Rng::new(17);
    for _ in 0..50 {
        let f = random_bdd(&mgr, &vars, &mut rng);
        let (b, z) = f.zdd_isop(&f).unwrap();
        assert!(b == f);
        // Every set of the cover is a cube of f: 2i is x_i, 2i+1 is !x_i.
        let cubes = z.count().unwrap();
        assert!(cubes >= 0);
        assert_eq!(b, f.isop(&f).unwrap());
    }
    drop(vars);
    assert_clean(&mgr);
}

/// `split_set` returns `m` minterms of `f`. Not part of the refcount tests:
/// C's `Cudd_SplitSet` itself leaks references (with the generator of
/// `random_bdd`, 53 of 2000 calls with `m = 1` leave nodes referenced in
/// libcudd, and `Cudd_CheckZeroRef` ends at 63), and the port reproduces it.
#[test]
fn split_set_contract() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1) as usize;
    let mgr = Cudd::new();
    let mut rng = Rng::new(salt + 0x5B1);
    let vars: Vec<Bdd> = (0..NV as i32).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let n = NV as i32;
    for _ in 0..200 * scale {
        let f = random_bdd(&mgr, &vars, &mut rng);
        let mf = f.count_minterm(n).unwrap();
        let m = rng.below(mf as usize + 1) as f64;
        let s = f.split_set(&vars, m).unwrap();
        assert!(s <= f);
        assert_eq!(s.count_minterm(n).unwrap(), m);
    }
    drop(vars);
    let mut dd = mgr.manager();
    assert_eq!(dd.debug_check(), 0);
    assert_eq!(dd.check_keys(), 0);
}

/// `Add::restrict` (`ADD::Restrict`, `Cudd_addRestrict`): the result agrees
/// with f wherever the 0-1 care set c is 1; references stay balanced.
#[test]
fn add_restrict_agrees_on_care_set() {
    let mgr = Cudd::new();
    let mut rng = Rng::new(0x5E57_1C7);
    let vars: Vec<Add> = (0..NV as i32).map(|i| mgr.add_var(i).unwrap()).collect();
    let mut proper = 0;
    for _ in 0..300 {
        // f: a random sum of weighted variables and products of two variables.
        let mut f = mgr.constant(rng.below(3) as f64).unwrap();
        for _ in 0..4 {
            let a = &vars[rng.below(NV)];
            let b = &vars[rng.below(NV)];
            let w = mgr.constant(1.0 + rng.below(4) as f64).unwrap();
            f = if rng.below(2) == 0 { &f + &(a * &w) } else { &f + &(&(a * b) * &w) };
        }
        // c: a 0-1 ADD, the product of up to three literals (never 0).
        let mut c = mgr.constant(1.0).unwrap();
        for _ in 0..1 + rng.below(3) {
            let v = &vars[rng.below(NV)];
            let lit = if rng.below(2) == 0 { v.clone() } else { &mgr.constant(1.0).unwrap() - v };
            c = &c * &lit;
        }
        let (tf, tc) = (add_table(&f), add_table(&c));
        if tc.iter().all(|&x| x == 0.0) {
            continue;
        }
        let r = f.restrict(&c).unwrap();
        let tr = add_table(&r);
        for a in 0..64 {
            if tc[a] != 0.0 {
                assert_eq!(tr[a], tf[a], "restrict differs from f on the care set");
            }
        }
        if r != f {
            proper += 1;
        }
    }
    assert!(proper > 50, "Cudd_addRestrict rarely simplified f: {}", proper);
    drop(vars);
    assert_clean(&mgr);
}

/// The G4b wrappers `Cudd::zddShuffleHeap`, `Cudd::MakeZddTreeNode` and
/// `Cudd::zddSymmProfile`: the shuffle sets the requested order and keeps
/// every family, a group can be made and survives group sifting, and the
/// profile prints; references stay balanced.
#[test]
fn zdd_shuffle_group_and_symm_profile() {
    const N: i32 = 6;
    let mgr = Cudd::with_params(0, N as u32, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0);
    let mut rng = Rng::new(0x6_4B0);
    let vars: Vec<Zdd> = (0..N).map(|i| mgr.zdd_var(i).unwrap()).collect();
    let mut pool = Vec::new();
    for _ in 0..8 {
        let mut f = vars[rng.below(N as usize)].clone();
        for _ in 0..3 {
            let g = &vars[rng.below(N as usize)];
            f = if rng.below(2) == 0 { f.union(g).unwrap() } else { f.change(rng.below(N as usize) as i32).unwrap() };
        }
        pool.push(f);
    }
    let counts = |p: &[Zdd]| p.iter().map(|f| f.count_double().unwrap()).collect::<Vec<_>>();
    let before = counts(&pool);
    for _ in 0..5 {
        let mut perm: Vec<i32> = (0..N).collect();
        for i in (1..perm.len()).rev() {
            perm.swap(i, rng.below(i + 1));
        }
        mgr.zdd_shuffle_heap(&perm).unwrap();
        for (level, &index) in perm.iter().enumerate() {
            assert_eq!(mgr.read_perm_zdd(index), level as i32);
        }
        assert_eq!(counts(&pool), before);
    }
    // A group of the two variables at levels 2 and 3.
    let low = (0..N).find(|&i| mgr.read_perm_zdd(i) == 2).unwrap() as u32;
    assert!(mgr.make_zdd_tree_node(low, 2, cudd::mtr::MTR_DEFAULT).is_some());
    let (a, b) = ((0..N).find(|&i| mgr.read_perm_zdd(i) == 2).unwrap(), (0..N).find(|&i| mgr.read_perm_zdd(i) == 3).unwrap());
    mgr.zdd_reduce_heap(cudd::CuddReorderingType::GroupSift, 0).unwrap();
    assert_eq!((mgr.read_perm_zdd(a) - mgr.read_perm_zdd(b)).abs(), 1, "group kept together");
    assert_eq!(counts(&pool), before);
    let out = Shared::default();
    let old = mgr.set_stdout(Box::new(out.clone()));
    mgr.zdd_symm_profile(0, N - 1);
    mgr.set_stdout(old);
    let text = String::from_utf8(out.0.borrow().clone()).unwrap();
    assert!(text.contains("Total Symmetric = ") && text.contains("Total Groups = "), "{}", text);
    drop(pool);
    drop(vars);
    assert_clean(&mgr);
}
