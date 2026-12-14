//! AUDIT6: independent audit of the RAII layer (`cudd::obj`) against the C++
//! wrapper (`cuddObj.cc`).
//!
//! * Member checks (operators against the C++ bodies, reference counts of
//!   out-parameter and array results, cross-manager checks, the
//!   `checkReturnValue` mapping), written while auditing the DD-level members.
//! * The matrix readers (`Cudd::add_read`, `bdd_read`, `harwell`), which
//!   leaked references in C++ and in the port before AUDIT6.
//! * A random obj-level sequence with an exact reference-count invariant
//!   after every step: each node reachable from a live DD has
//!   `ref == wrappers + parent edges (+1 for a projection function)`, under
//!   explicit and automatic reordering, garbage collection, transfers between
//!   two managers and clones/drops queued during a `manager()` borrow.
//!
//! Seeds: `CUDD_DIFFTEST_SALT` (added to every seed) and `CUDD_DIFFTEST_SCALE`
//! (multiplies the number of steps).

use std::cell::RefCell;
use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use cudd::obj::{Add, Bdd, Cudd, CuddError, Zdd};
use cudd::{CuddReorderingType, DdManager, DdNode};
use std::collections::HashMap;
use std::io::Cursor;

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

/// (CheckZeroRef, DebugCheck, CheckKeys, messages) after a garbage collection.
fn checks(mgr: &Cudd) -> (i32, i32, i32, String) {
    let err = Shared::default();
    let old_err = mgr.set_stderr(Box::new(err.clone()));
    let old_out = mgr.set_stdout(Box::new(std::io::sink()));
    let r = {
        let mut dd = mgr.manager();
        dd.garbage_collect();
        (dd.check_zero_ref(), dd.debug_check(), dd.check_keys())
    };
    mgr.set_stderr(old_err);
    mgr.set_stdout(old_out);
    let msgs = String::from_utf8(err.0.borrow().clone()).unwrap();
    (r.0, r.1, r.2, msgs)
}

fn assert_clean(mgr: &Cudd, what: &str) {
    let (z, d, k, m) = checks(mgr);
    assert_eq!((z, d, k), (0, 0, 0), "{}: zero_ref/debug/keys; {}", what, m);
}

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

// ---------------------------------------------------------------------------
// Handler recording (thread-local: tests run on separate threads).
// ---------------------------------------------------------------------------

thread_local! {
    static MSGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn record(msg: &str) {
    MSGS.with(|m| m.borrow_mut().push(msg.to_string()));
}

fn take_msgs() -> Vec<String> {
    MSGS.with(|m| std::mem::take(&mut *m.borrow_mut()))
}

// ---------------------------------------------------------------------------
// Operators
// ---------------------------------------------------------------------------

/// BDD operators against the C++ bodies: `*`/`&` = Cudd_bddAnd, `+`/`|` =
/// Cudd_bddOr, `^` = Cudd_bddXor, `-` = Cudd_bddAnd(f, !g), `!` = Cudd_Not;
/// compound forms; `<=`/`>=` = Cudd_bddLeq, `<`/`>` = `!=` && Leq.
#[test]
fn bdd_operators_match_cpp_bodies() {
    let mgr = Cudd::new();
    let vars: Vec<Bdd> = (0..5).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let mut rng = Rng::new(1);
    for _ in 0..200 {
        let f = random_bdd(&mgr, &vars, &mut rng);
        let g = random_bdd(&mgr, &vars, &mut rng);
        assert!(&f * &g == f.and(&g).unwrap());
        assert!(&f & &g == f.and(&g).unwrap());
        assert!(&f + &g == f.or(&g).unwrap());
        assert!(&f | &g == f.or(&g).unwrap());
        assert!(&f ^ &g == f.xor(&g).unwrap());
        assert!(&f - &g == f.and(&g.not()).unwrap());
        assert!(!&f == f.nand(&mgr.bdd_one()).unwrap());
        let mut h = f.clone();
        h *= &g;
        assert!(h == &f & &g);
        let mut h = f.clone();
        h -= &g;
        assert!(h == &f & !&g);
        let mut h = f.clone();
        h ^= g.clone();
        assert!(h == &f ^ &g);
        let mut h = f.clone();
        h += &g;
        assert!(h == &f | &g);
        assert_eq!(f <= g, f.leq(&g));
        assert_eq!(f >= g, g.leq(&f));
        assert_eq!(f < g, f != g && f.leq(&g));
        assert_eq!(f > g, f != g && g.leq(&f));
        let pc = f.partial_cmp(&g);
        match pc {
            Some(std::cmp::Ordering::Equal) => assert!(f == g),
            Some(std::cmp::Ordering::Less) => assert!(f < g),
            Some(std::cmp::Ordering::Greater) => assert!(f > g),
            None => assert!(!(f <= g) && !(g <= f)),
        }
    }
    drop(vars);
    assert_clean(&mgr, "bdd operators");
}

/// ADD operators: `*`/`&` = Times, `+` = Plus, binary `-` = Minus, `|` =
/// Cudd_addOr, unary `-` = Negate, `!` (C++ `~`) = Cmpl; `<=` = Cudd_addLeq.
#[test]
fn add_operators_match_cpp_bodies() {
    let mgr = Cudd::new();
    let vars: Vec<Bdd> = (0..4).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let mut rng = Rng::new(2);
    for _ in 0..100 {
        let fb = random_bdd(&mgr, &vars, &mut rng);
        let gb = random_bdd(&mgr, &vars, &mut rng);
        let c1 = mgr.constant(rng.below(5) as f64).unwrap();
        let c2 = mgr.constant(rng.below(5) as f64 - 2.0).unwrap();
        let f = fb.to_add().unwrap().times(&c1).unwrap();
        let g = gb.to_add().unwrap().plus(&c2).unwrap();
        assert!(&f * &g == f.times(&g).unwrap());
        assert!(&f & &g == f.times(&g).unwrap());
        assert!(&f + &g == f.plus(&g).unwrap());
        assert!(&f - &g == f.minus(&g).unwrap());
        assert!(&f | &g == f.or(&g).unwrap());
        assert!(-&f == f.negate().unwrap());
        assert!(!&f == f.cmpl().unwrap());
        let mut h = f.clone();
        h -= &g;
        assert!(h == f.minus(&g).unwrap());
        let mut h = f.clone();
        h &= &g;
        assert!(h == f.times(&g).unwrap());
        let mut h = f.clone();
        h |= &g;
        assert!(h == f.or(&g).unwrap());
        assert_eq!(f <= g, f.leq(&g));
        assert_eq!(f >= g, g.leq(&f));
        assert_eq!(f < g, f != g && f.leq(&g));
        assert_eq!(f > g, f != g && g.leq(&f));
    }
    drop(vars);
    assert_clean(&mgr, "add operators");
}

fn family(mgr: &Cudd, sets: &[&[i32]]) -> Zdd {
    let mut f = mgr.zdd_zero();
    for s in sets {
        let mut z = mgr.zdd_empty_set_family();
        for &v in *s {
            z = z.change(v).unwrap();
        }
        f = &f | &z;
    }
    f
}

/// ZDD operators: `*`/`&` = Intersect, `+`/`|` = Union, `-` = Diff; `<=` is
/// DiffConst == zero, `<` adds `!=`. Also `diff_const` (ZDD::DiffConst) after a
/// dead cached Diff (CD-063) through the wrapping path, then GC.
#[test]
fn zdd_operators_match_cpp_bodies() {
    let mgr = Cudd::with_vars(0, 4);
    let mut rng = Rng::new(3);
    for _ in 0..200 {
        let mk = |rng: &mut Rng| {
            let mut sets: Vec<Vec<i32>> = Vec::new();
            for _ in 0..rng.below(5) {
                let s: Vec<i32> = (0..4).filter(|_| rng.below(2) == 0).collect();
                sets.push(s);
            }
            let refs: Vec<&[i32]> = sets.iter().map(|s| s.as_slice()).collect();
            family(&mgr, &refs)
        };
        let a = mk(&mut rng);
        let b = mk(&mut rng);
        assert!(&a * &b == a.intersect(&b).unwrap());
        assert!(&a & &b == a.intersect(&b).unwrap());
        assert!(&a + &b == a.union(&b).unwrap());
        assert!(&a | &b == a.union(&b).unwrap());
        assert!(&a - &b == a.diff(&b).unwrap());
        let mut h = a.clone();
        h -= &b;
        assert!(h == a.diff(&b).unwrap());
        let mut h = a.clone();
        h *= b.clone();
        assert!(h == a.intersect(&b).unwrap());
        let incl = (&a - &b) == mgr.zdd_zero();
        assert_eq!(a <= b, incl);
        assert_eq!(a < b, incl && a != b);
        assert_eq!(a >= b, (&b - &a) == mgr.zdd_zero());
        // DiffConst after a dead cached Diff result.
        let d = a.diff(&b).unwrap();
        drop(d);
        match a.diff_const(&b) {
            Some(z) => assert_eq!(z == mgr.zdd_zero(), incl),
            None => assert!(!incl),
        }
        let (_, dbg, keys, msgs) = checks(&mgr);
        assert_eq!((dbg, keys), (0, 0), "{}", msgs);
    }
    assert_clean(&mgr, "zdd operators");
}

// ---------------------------------------------------------------------------
// Out-parameters and arrays: reference counts
// ---------------------------------------------------------------------------

/// The decompositions on the trivial cases (C returns one piece; Rust adds the
/// neutral element, DESIGN_OBJ.md) and on small functions: contracts and
/// balanced references.
#[test]
fn trivial_decompositions_balanced() {
    let mgr = Cudd::new();
    let x = mgr.bdd_var(0).unwrap();
    let y = mgr.bdd_var(1).unwrap();
    let cases = vec![mgr.bdd_one(), mgr.bdd_zero(), x.clone(), !&x, &x & &y, &x | &y, &x ^ &y];
    for f in &cases {
        for (g, h) in [
            f.approx_conj_decomp().unwrap(),
            f.iter_conj_decomp().unwrap(),
            f.gen_conj_decomp().unwrap(),
            f.var_conj_decomp().unwrap(),
        ] {
            assert!(&g & &h == *f, "conj {:?}", f);
        }
        for (g, h) in [
            f.approx_disj_decomp().unwrap(),
            f.iter_disj_decomp().unwrap(),
            f.gen_disj_decomp().unwrap(),
            f.var_disj_decomp().unwrap(),
        ] {
            assert!(&g | &h == *f, "disj {:?}", f);
        }
    }
    drop((cases, x, y));
    assert_clean(&mgr, "decompositions");
}

/// CharToVect / ConstrainDecomp (C returns referenced arrays; C++ Cudd_Deref +
/// BDD()), ClassifySupport (three out-parameters), ShortestPath / LargestCube
/// (length out-parameter), SolveEqn (G referenced by C, released after
/// wrapping) and VerifySol.
#[test]
fn array_and_out_parameter_results_balanced() {
    let mgr = Cudd::new();
    let n = 6;
    let vars: Vec<Bdd> = (0..n).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let mut rng = Rng::new(4);
    for _ in 0..100 {
        let f = random_bdd(&mgr, &vars, &mut rng);
        let g = random_bdd(&mgr, &vars, &mut rng);
        if !f.is_zero() {
            let v = f.char_to_vect().unwrap();
            assert_eq!(v.len(), n as usize);
        } else {
            assert_eq!(f.char_to_vect().unwrap_err(), CuddError::Unexpected);
        }
        let d = f.constrain_decomp().unwrap();
        assert_eq!(d.len(), n as usize);
        if !f.is_zero() {
            let mut conj = mgr.bdd_one();
            for p in &d {
                conj &= p;
            }
            assert!(conj == f);
        }
        let (c, of, og) = f.classify_support(&g).unwrap();
        assert!(&c & &of == f.support().unwrap());
        assert!(&c & &og == g.support().unwrap());
        let (p, len) = f.shortest_path(None, None).unwrap();
        if !f.is_zero() {
            assert!(p <= f);
            assert!(len >= 0);
        }
        let (lc, _) = f.largest_cube().unwrap();
        if !f.is_zero() {
            assert!(lc <= f);
        }
        // Solve f(x, y) = 0 for y = {x4, x5}.
        let ycube = &vars[4] & &vars[5];
        let (consist, sols, yidx) = f.solve_eqn(&ycube, 2).unwrap();
        assert_eq!(sols.len(), 2);
        assert_eq!(yidx.len(), 2);
        let check = f.verify_sol(&sols, &yidx).unwrap();
        // Substituting the solutions gives the consistency condition (C test).
        assert!(check == consist, "VerifySol != consistency condition");
    }
    drop(vars);
    assert_clean(&mgr, "arrays/out-params");
}

/// zddIsop: both results are wrapped once (C returns them unreferenced).
#[test]
fn zdd_isop_and_port_balanced() {
    let mgr = Cudd::new();
    let vars: Vec<Bdd> = (0..4).map(|i| mgr.bdd_var(i).unwrap()).collect();
    mgr.zdd_vars_from_bdd_vars(2).unwrap();
    let mut rng = Rng::new(5);
    for _ in 0..50 {
        let f = random_bdd(&mgr, &vars, &mut rng);
        let g = random_bdd(&mgr, &vars, &mut rng);
        let (l, u) = (&f & &g, &f | &g);
        let (b, z) = l.zdd_isop(&u).unwrap();
        assert!(l <= b && b <= u);
        let back = z.port_to_bdd();
        let _ = back;
        let pz = f.port_to_zdd().unwrap();
        assert!(pz.port_to_bdd().unwrap() == f);
    }
    drop(vars);
    assert_clean(&mgr, "zdd isop");
}

// ---------------------------------------------------------------------------
// Cross-manager checks
// ---------------------------------------------------------------------------

fn panics(f: impl FnOnce()) -> bool {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let r = catch_unwind(AssertUnwindSafe(f)).is_err();
    std::panic::set_hook(prev);
    r
}

/// Every two-operand member rejects operands from different managers, after
/// calling the handler, including the members for which C++ omits
/// checkSameManager (VarIsDependent, Biased*Approx, SwapVariables,
/// AdjPermuteX, VectorCompose, PrioritySelect, VerifySol, SplitSet,
/// PickOneMinterm, MatrixMultiply's z, ...). The object-layer contract
/// (V-panic + V-usable): members that return a `Result` give
/// `Err(CuddError::DifferentManager)`; operators and members that return a
/// plain value panic; `==` is `false` and `partial_cmp` is `None` (so `<=`,
/// `<` are `false`), without a handler call. No reference is left behind, and
/// the managers stay consistent.
#[test]
fn cross_manager_operands_panic_everywhere() {
    let m1 = Cudd::new();
    let m2 = Cudd::new();
    m1.set_handler(record);
    let a: Vec<Bdd> = (0..3).map(|i| m1.bdd_var(i).unwrap()).collect();
    let b: Vec<Bdd> = (0..3).map(|i| m2.bdd_var(i).unwrap()).collect();
    let (f, g) = (&a[0] & &a[1], &b[0] | &b[1]);
    let fa = f.to_add().unwrap();
    let ga = g.to_add().unwrap();
    let mz1 = Cudd::with_vars(0, 3);
    let mz2 = Cudd::with_vars(0, 3);
    let za = mz1.zdd_var(0).unwrap();
    let zb = mz2.zdd_var(0).unwrap();
    take_msgs();
    // No Result: these panic.
    let panicking: Vec<(&str, Box<dyn FnOnce()>)> = vec![
        ("and", Box::new(|| drop(&f & &g))),
        ("var_is_dependent", Box::new(|| { let _ = f.var_is_dependent(&b[0]); })),
        ("equiv_dc", Box::new(|| { let _ = f.equiv_dc(&f, &g); })),
        ("add_times", Box::new(|| drop(&fa * &ga))),
        ("add_eval_const", Box::new(|| drop(fa.eval_const(&ga)))),
        ("zdd_union", Box::new(|| drop(&za | &zb))),
        ("zdd_diff_const", Box::new(|| drop(za.diff_const(&zb)))),
    ];
    let n_panicking = panicking.len();
    for (name, c) in panicking {
        assert!(panics(c), "{}: mixing managers did not panic", name);
    }
    // Members that return a Result: Err(DifferentManager).
    let erring: Vec<(&str, Box<dyn FnOnce() -> Result<(), CuddError>>)> = vec![
        ("biased_under_approx", Box::new(|| f.biased_under_approx(&g, 3, 0, 1.0, 1.0).map(drop))),
        ("swap_variables", Box::new(|| f.swap_variables(&a[..1], &b[1..2]).map(drop))),
        ("adj_permute_x", Box::new(|| f.adj_permute_x(&b).map(drop))),
        ("vector_compose", Box::new(|| f.vector_compose(&b).map(drop))),
        ("priority_select", Box::new(|| f.priority_select(&a, &b, None, None, None).map(drop))),
        ("verify_sol", Box::new(|| f.verify_sol(&b[..1], &[0]).map(drop))),
        ("split_set", Box::new(|| f.split_set(&b, 1.0).map(drop))),
        ("pick_one_minterm", Box::new(|| f.pick_one_minterm(&b).map(drop))),
        ("classify_support", Box::new(|| f.classify_support(&g).map(drop))),
        ("zdd_isop", Box::new(|| f.zdd_isop(&g).map(drop))),
        ("solve_eqn", Box::new(|| f.solve_eqn(&g, 1).map(drop))),
        ("print_cover_with", Box::new(|| f.print_cover_with(&g))),
        ("add_matrix_multiply_z", Box::new(|| fa.matrix_multiply(&fa, &[ga.clone()]).map(drop))),
        ("add_ite", Box::new(|| fa.ite(&fa, &ga).map(drop))),
        ("zdd_ite", Box::new(|| za.ite(&za, &zb).map(drop))),
    ];
    let n_erring = erring.len();
    for (name, c) in erring {
        let r = catch_unwind(AssertUnwindSafe(c));
        assert!(matches!(r, Ok(Err(CuddError::DifferentManager))), "{}: mixing managers did not give Err(DifferentManager)", name);
    }
    // Comparisons: no panic, no handler call.
    assert!(!f.eq(&b[0]));
    assert!(!(f <= g) && !(f < g) && !(f >= g) && !(f > g));
    assert_eq!(f.partial_cmp(&g), None);
    assert!(!(za <= zb));
    let msgs = take_msgs();
    assert!(msgs.iter().all(|m| m == "Operands come from different manager."), "{:?}", msgs);
    // One handler call per rejected case, except the 3 ZDD cases (mz1 has the default handler).
    assert_eq!(msgs.len(), n_panicking + n_erring - 3, "{:?}", msgs);
    for m in [&m1, &m2, &mz1, &mz2] {
        m.debug_check().unwrap();
        m.check_keys().unwrap();
    }
    drop((f, g, fa, ga, a, b, za, zb));
    assert_clean(&m1, "m1");
    assert_clean(&m2, "m2");
    assert_clean(&mz1, "mz1");
    assert_clean(&mz2, "mz2");
}

// ---------------------------------------------------------------------------
// checkReturnValue mapping
// ---------------------------------------------------------------------------

/// DD-level `checkReturnValue`: TooManyNodes calls no handler; InvalidArg
/// calls the error handler with "Invalid argument."; a NULL with no error code
/// gives "Unexpected error."; MakePrime of a non-cube calls the handler first.
#[test]
fn check_return_value_mapping() {
    let mgr = Cudd::new();
    mgr.set_stderr(Box::new(std::io::sink()));
    mgr.set_handler(record);
    let vars: Vec<Bdd> = (0..12).map(|i| mgr.bdd_var(i).unwrap()).collect();
    take_msgs();
    let mut f = mgr.bdd_zero();
    for v in vars.iter().take(6) {
        f = &f ^ v;
    }
    // Non-cube for ExistAbstract: InvalidArg + handler.
    let nc = &vars[0] | &vars[1];
    assert_eq!(f.exist_abstract(&nc).unwrap_err(), CuddError::InvalidArg);
    assert_eq!(take_msgs(), vec!["Invalid argument.".to_string()]);
    mgr.clear_error_code();
    // CharToVect(0): NULL with no error code.
    assert_eq!(mgr.bdd_zero().char_to_vect().unwrap_err(), CuddError::Unexpected);
    assert_eq!(take_msgs(), vec!["Unexpected error.".to_string()]);
    // MakePrime with a non-cube.
    assert_eq!(nc.make_prime(&f).unwrap_err(), CuddError::InvalidArg);
    assert_eq!(take_msgs(), vec!["Invalid argument.".to_string()]);
    mgr.clear_error_code();
    drop((f, nc, vars));
    assert_clean(&mgr, "check_return_value");
}

// ---------------------------------------------------------------------------
// Exploratory: SolveEqn under automatic reordering.
// ---------------------------------------------------------------------------

/// Runs 60 calls under forced automatic reordering (sifting, next reordering
/// just above the live node count) and returns the number of referenced nodes
/// left after every wrapper is dropped. `solve` selects SolveEqn (+ VerifySol)
/// or a control workload with the same reordering pressure.
fn autodyn_leftover(solve: bool) -> i32 {
    let mgr = Cudd::new();
    let n = 10;
    let vars: Vec<Bdd> = (0..n).map(|i| mgr.bdd_var(i).unwrap()).collect();
    mgr.autodyn_enable(cudd::CuddReorderingType::Sift);
    let mut rng = Rng::new(6);
    let mut reorders = 0;
    for _ in 0..60 {
        let f = random_bdd(&mgr, &vars, &mut rng);
        let ycube = &vars[6] & &vars[7] & &vars[8] & &vars[9];
        let before = mgr.read_reorderings();
        mgr.set_next_reordering(mgr.read_node_count() as u32 + 1);
        if solve {
            if let Ok((c, sols, yidx)) = f.solve_eqn(&ycube, 4) {
                let check = f.verify_sol(&sols, &yidx).unwrap();
                assert!(check == c);
            }
        } else {
            let _ = f.exist_abstract(&ycube).unwrap();
            let _ = (&f & &ycube).univ_abstract(&ycube).unwrap();
        }
        reorders += mgr.read_reorderings() - before;
    }
    mgr.autodyn_disable();
    assert!(reorders > 0, "no reordering happened");
    drop(vars);
    let (z, d, k, m) = checks(&mgr);
    assert_eq!((d, k), (0, 0), "{}", m);
    z
}

/// Control: the same reordering pressure without SolveEqn leaves nothing.
#[test]
fn autodyn_control_is_balanced() {
    assert_eq!(autodyn_leftover(false), 0);
}

/// C defect (not in C_DEFECTS.md at the time of AUDIT6): `Cudd_SolveEqn`
/// retries `cuddSolveEqnRecur` after a reordering, but the recursion returns
/// NULL without releasing the solutions `G[j]` (j > i) it has already stored
/// and referenced at deeper levels (cuddSolve.c, failure paths of
/// `cuddSolveEqnRecur`); the retry overwrites them. The port reproduces it,
/// and `Bdd::solve_eqn` (like C++ `BDD::SolveEqn`) cannot release them.
/// Observed: 15 referenced nodes left (seed 6). Ignored so that the probe
/// passes; run with `--ignored` to see it.
#[test]
#[ignore = "C defect: Cudd_SolveEqn leaks partial solutions when a reordering interrupts it"]
fn solve_eqn_under_autodyn_leaks_partial_solutions() {
    assert_eq!(autodyn_leftover(true), 0, "SolveEqn under reordering leaves referenced nodes");
}

/// Out-parameter / array members under forced automatic reordering (each
/// retried by its C function): reference balance per member. Members whose C
/// function leaks on the retry path are reported by name.
#[test]
fn out_param_members_under_autodyn() {
    type Op = fn(&Cudd, &Bdd, &Bdd, &[Bdd]);
    let ops: Vec<(&str, Op)> = vec![
        ("zdd_isop", |_, f, g, _| {
            let (l, u) = (f & g, f | g);
            let _ = l.zdd_isop(&u);
        }),
        ("constrain_decomp", |_, f, _, _| {
            let _ = f.constrain_decomp();
        }),
        ("classify_support", |_, f, g, _| {
            let _ = f.classify_support(g);
        }),
        ("shortest_path", |_, f, _, _| {
            let _ = f.shortest_path(None, None);
        }),
        ("largest_cube", |_, f, _, _| {
            let _ = f.largest_cube();
        }),
        ("approx_conj_decomp", |_, f, _, _| {
            let _ = f.approx_conj_decomp();
        }),
        ("iter_disj_decomp", |_, f, _, _| {
            let _ = f.iter_disj_decomp();
        }),
        ("gen_conj_decomp", |_, f, _, _| {
            let _ = f.gen_conj_decomp();
        }),
        ("var_disj_decomp", |_, f, _, _| {
            let _ = f.var_disj_decomp();
        }),
        ("c_projection", |_, f, _, v| {
            let y = &v[0] & &v[1];
            let _ = f.c_projection(&y);
        }),
        ("priority_select", |_, f, _, v| {
            let _ = f.priority_select(&v[0..3], &v[3..6], None, None, Some(|dd: &mut cudd::DdManager, n: i32, z: &[cudd::DdNode], x: &[cudd::DdNode], y: &[cudd::DdNode]| dd.xgty(n, z, x, y)));
        }),
        ("make_prime", |_, f, _, _| {
            if let Ok((c, _)) = f.largest_cube() {
                if !f.is_zero() {
                    let _ = c.make_prime(f);
                }
            }
        }),
        ("isop", |_, f, g, _| {
            let (l, u) = (f & g, f | g);
            let _ = l.isop(&u);
        }),
    ];
    let mut leaky = Vec::new();
    for (name, op) in ops {
        let mgr = Cudd::new();
        let vars: Vec<Bdd> = (0..10).map(|i| mgr.bdd_var(i).unwrap()).collect();
        mgr.zdd_vars_from_bdd_vars(2).unwrap();
        mgr.autodyn_enable(cudd::CuddReorderingType::Sift);
        let mut rng = Rng::new(7);
        let mut reorders = 0;
        for _ in 0..40 {
            let f = random_bdd(&mgr, &vars, &mut rng);
            let g = random_bdd(&mgr, &vars, &mut rng);
            let before = mgr.read_reorderings();
            mgr.set_next_reordering(mgr.read_node_count() as u32 + 1);
            op(&mgr, &f, &g, &vars);
            reorders += mgr.read_reorderings() - before;
            mgr.clear_error_code();
        }
        mgr.autodyn_disable();
        drop(vars);
        let (z, d, k, m) = checks(&mgr);
        eprintln!("{}: reorders {}, leftover refs {}, debug {}, keys {}", name, reorders, z, d, k);
        if (z, d, k) != (0, 0, 0) {
            leaky.push((name, z, d, k, m));
        }
    }
    assert!(leaky.is_empty(), "{:?}", leaky);
}

/// `BDD::SolveEqn(Y, G, yIndex, n)` with `n` larger than the number of
/// variables of the cube `Y`: C leaves `g[i]` (i >= |Y|) unset (C++ then
/// wraps uninitialised pointers: UB). Rust on trans-v2-audit6: the unset
/// entries stay `DdNode::NULL`, the recursion composes with them and
/// overflows the stack: the process ABORTS (not a catchable panic). Fixed on
/// the unmerged trans-v2-panic branch (`n == support_size(y)` check).
/// Ignored because it kills the test binary.
#[test]
#[ignore = "aborts the process (stack overflow); argument check is on trans-v2-panic"]
fn solve_eqn_n_larger_than_cube() {
    let mgr = Cudd::new();
    let v: Vec<Bdd> = (0..4).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let f = &v[0] ^ &v[2];
    let y = &v[2] & &v[3];
    let r = catch_unwind(AssertUnwindSafe(|| {
        let (c, sols, yidx) = f.solve_eqn(&y, 3).unwrap();
        eprintln!("c = {:?}, sols = {:?}, yidx = {:?}", c, sols, yidx);
        drop((c, sols));
    }));
    eprintln!("solve_eqn(n = 3, |Y| = 2): panicked = {}", r.is_err());
    drop((f, y, v));
    let (z, d, k, m) = checks(&mgr);
    eprintln!("after: zero_ref {}, debug {}, keys {} {}", z, d, k, m);
}

/// Destructor (`ABDD::~ABDD`) after a clone queued during a `manager()`
/// borrow: on trans-v2-audit6 `deref_node` releases the node at once, before
/// the queued `Cudd_Ref` of the clone runs, so the node dies and is then
/// revived without fixing the dead counts. (Fixed on the unmerged
/// trans-v2-panic branch, commit e0db32f "obj: run queued refs before a direct
/// deref".) Observed on audit6: the GC in `checks` panics with
/// "cuddGarbageCollect: dead count != deleted".
#[test]
#[ignore = "fails on trans-v2-audit6 (GC: dead count != deleted); fixed by trans-v2-panic e0db32f"]
fn drop_after_clone_queued_during_borrow() {
    let mgr = Cudd::new();
    let x = mgr.bdd_var(0).unwrap();
    let y = mgr.bdd_var(1).unwrap();
    let f = &x & &y; // only `f` references this node
    let g = {
        let _dd = mgr.manager();
        f.clone() // Cudd_Ref queued
    };
    drop(f); // direct Cudd_RecursiveDeref: ref 1 -> 0 (dead) before the queued Ref
    let (_, d, k, m) = checks(&mgr);
    assert_eq!((d, k), (0, 0), "DebugCheck/CheckKeys after drop: {}", m);
    drop((g, x, y));
    assert_clean(&mgr, "drop after queued clone");
}

// ---------------------------------------------------------------------------
// Matrix readers (Cudd::Read, Cudd::Harwell): C returns the new variables and
// E referenced, also when it fails on a bad entry. C++ adds a reference to
// each new variable and never drops C's, and leaks everything on failure.
// ---------------------------------------------------------------------------

fn zero_ref(mgr: &Cudd) -> i32 {
    mgr.manager().check_zero_ref()
}

#[test]
fn add_read_balanced() {
    let mgr = Cudd::new();
    {
        let (mut x, mut y, mut xn, mut yn): (Vec<Add>, Vec<Add>, Vec<Add>, Vec<Add>) = (vec![], vec![], vec![], vec![]);
        let mut fp = Cursor::new(b"4 4\n0 1 2.0\n3 2 1.5\n".to_vec());
        let (e, m, n) = mgr.add_read(&mut fp, &mut x, &mut y, &mut xn, &mut yn, 0, 2, 1, 2).unwrap();
        eprintln!("add_read m={m} n={n} x={} y={} dag={}", x.len(), y.len(), e.node_count());
    }
    assert_eq!(zero_ref(&mgr), 0, "add_read");
}

#[test]
fn bdd_read_balanced() {
    let mgr = Cudd::new();
    {
        let (mut x, mut y): (Vec<Bdd>, Vec<Bdd>) = (vec![], vec![]);
        let mut fp = Cursor::new(b"4 4\n0 1\n3 2\n".to_vec());
        let (e, m, n) = mgr.bdd_read(&mut fp, &mut x, &mut y, 0, 2, 1, 2).unwrap();
        eprintln!("bdd_read m={m} n={n} x={} y={} dag={}", x.len(), y.len(), e.node_count());
    }
    assert_eq!(zero_ref(&mgr), 0, "bdd_read");
}

#[test]
fn bdd_read_error_balanced() {
    let mgr = Cudd::new();
    {
        let (mut x, mut y): (Vec<Bdd>, Vec<Bdd>) = (vec![], vec![]);
        let mut fp = Cursor::new(b"4 4\n0 1\n9 2\n".to_vec());
        let r = mgr.bdd_read(&mut fp, &mut x, &mut y, 0, 2, 1, 2);
        eprintln!("bdd_read error: {:?}", r.is_err());
    }
    assert_eq!(zero_ref(&mgr), 0, "bdd_read error path");
}

#[test]
fn add_read_error_balanced() {
    let mgr = Cudd::new();
    {
        let (mut x, mut y, mut xn, mut yn): (Vec<Add>, Vec<Add>, Vec<Add>, Vec<Add>) = (vec![], vec![], vec![], vec![]);
        let mut fp = Cursor::new(b"4 4\n0 1 2.0\n9 2 1.0\n".to_vec());
        let r = mgr.add_read(&mut fp, &mut x, &mut y, &mut xn, &mut yn, 0, 2, 1, 2);
        eprintln!("add_read error: {:?}", r.is_err());
    }
    assert_eq!(zero_ref(&mgr), 0, "add_read error path");
}

// ---------------------------------------------------------------------------
// Random sequence with an exact reference-count invariant.
// ---------------------------------------------------------------------------

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

const NV: usize = 6;

/// Truth table over the first `NV` variable indices (bit `a` = value at the
/// assignment whose bit `i` is variable `i`).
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

fn var_tt(i: usize) -> u64 {
    (0..64).filter(|a| (a >> i) & 1 == 1).fold(0u64, |t, a| t | (1 << a))
}

fn exists(t: u64, vars: &[usize]) -> u64 {
    vars.iter().fold(t, |t, &v| {
        let m = var_tt(v);
        let hi = t & m;
        let lo = t & !m;
        let s = (hi >> (1 << v)) | lo;
        s | (s << (1 << v))
    })
}

/// The invariant: for every non-constant node reachable from `roots` (the
/// nodes the live DDs hold, one entry per DD) and from the projection
/// functions, `ref == wrappers + parent edges + [projection function]`.
/// Constants are skipped (the manager holds extra references to them).
///
/// A garbage collection first empties the death row: `Cudd_DelayedDerefBdd`
/// (used by AndAbstract, ...) parks a reference there until the queue slot is
/// reused, so a node can legitimately hold one more reference for a while.
fn check_exact_refs(dd: &mut DdManager, roots: &[DdNode], what: &str) {
    dd.garbage_collect();
    let mut expect: HashMap<DdNode, u32> = HashMap::new();
    for r in roots {
        *expect.entry(r.regular()).or_default() += 1;
    }
    let mut stack: Vec<DdNode> = expect.keys().copied().collect();
    for i in 0..dd.read_size() {
        let v = dd.read_vars(i).expect("projection function").regular();
        *expect.entry(v).or_default() += 1;
        stack.push(v);
    }
    let mut seen = std::collections::HashSet::new();
    while let Some(n) = stack.pop() {
        if dd.is_constant(n) != 0 || !seen.insert(n) {
            continue;
        }
        for c in [dd.t(n).regular(), dd.e(n).regular()] {
            *expect.entry(c).or_default() += 1;
            stack.push(c);
        }
    }
    for n in seen {
        let want = expect[&n];
        let have = dd.node_ref_count(n);
        assert_eq!(have, want, "{what}: node {n:?} (index {}) has ref {have}, expected {want}", dd.node_read_index(n));
    }
}

fn roots_of(bdds: &[(Bdd, u64)], adds: &[Add]) -> Vec<DdNode> {
    bdds.iter().map(|(b, _)| b.node()).chain(adds.iter().map(|a| a.node())).collect()
}

const METHODS: [CuddReorderingType; 6] = [
    CuddReorderingType::Sift,
    CuddReorderingType::Window2,
    CuddReorderingType::Random,
    CuddReorderingType::SymmSift,
    CuddReorderingType::GroupSift,
    CuddReorderingType::Annealing,
];

fn run_exact_sequence(seed: u64, steps: usize) {
    let a = Cudd::with_params(0, 0, 64, 256, 0);
    let b = Cudd::with_params(0, 0, 64, 256, 0);
    let mut rng = Rng::new(seed);
    let va: Vec<Bdd> = (0..NV as i32).map(|i| a.bdd_var(i).unwrap()).collect();
    let vb: Vec<Bdd> = (0..NV as i32).map(|i| b.bdd_var(i).unwrap()).collect();
    let mut pool: Vec<(Bdd, u64)> = va.iter().enumerate().map(|(i, v)| (v.clone(), var_tt(i))).collect();
    pool.push((a.bdd_one(), u64::MAX));
    let mut adds: Vec<Add> = vec![a.add_one()];
    let mut in_b: Vec<(Bdd, u64)> = Vec::new();
    if rng.below(2) == 0 {
        a.autodyn_enable(CuddReorderingType::Sift);
        a.set_next_reordering(20 + rng.below(40) as u32);
    }
    for step in 0..steps {
        let i = rng.below(pool.len());
        let j = rng.below(pool.len());
        let k = rng.below(pool.len());
        let (f, tf) = pool[i].clone();
        let (g, tg) = pool[j].clone();
        let (h, th) = pool[k].clone();
        let op = rng.below(18);
        let res: Option<(Bdd, u64)> = match op {
            0 => Some((&f & &g, tf & tg)),
            1 => Some((&f | &g, tf | tg)),
            2 => Some((&f ^ &g, tf ^ tg)),
            3 => Some((f.ite(&g, &h).unwrap(), (tf & tg) | (!tf & th))),
            4 => {
                let qv: Vec<usize> = (0..1 + rng.below(2)).map(|_| rng.below(NV)).collect();
                let cube = a.compute_cube(&qv.iter().map(|&v| va[v].clone()).collect::<Vec<_>>()).unwrap();
                Some((f.and_abstract(&g, &cube).unwrap(), exists(tf & tg, &qv)))
            }
            5 => {
                let mut r = f.clone();
                r &= &g;
                r ^= h.clone();
                Some((r, (tf & tg) ^ th))
            }
            6 => {
                // Round trip through the second manager (Cudd_bddTransfer).
                let t = f.transfer(&b).unwrap();
                let back = t.transfer(&a).unwrap();
                assert_eq!(back, f, "transfer round trip");
                in_b.push((t, tf));
                if in_b.len() > 12 {
                    in_b.swap_remove(rng.below(in_b.len()));
                }
                None
            }
            7 => {
                // Clones and drops queued during a manager() borrow, flushed
                // before any direct deref (the drop-before-queued-ref order is
                // the known issue fixed on trans-v2-panic, e0db32f).
                let extra = {
                    let _dd = a.manager();
                    let c1 = f.clone();
                    let c2 = g.clone();
                    drop(c2);
                    if pool.len() > NV + 4 {
                        let d = NV + 1 + rng.below(pool.len() - NV - 1);
                        pool.swap_remove(d);
                    }
                    c1
                };
                let _ = a.read_size(); // flush the queue
                Some((extra, tf))
            }
            8 => {
                let m = METHODS[rng.below(METHODS.len())];
                a.reduce_heap(m, 0).unwrap();
                None
            }
            9 => {
                let mut perm: Vec<i32> = (0..a.read_size()).collect();
                for x in (1..perm.len()).rev() {
                    perm.swap(x, rng.below(x + 1));
                }
                a.shuffle_heap(&perm).unwrap();
                None
            }
            10 => {
                let ad = f.to_add().unwrap();
                let back = ad.bdd_pattern().unwrap();
                adds.push(ad);
                Some((back, tf))
            }
            11 if adds.len() >= 2 => {
                let x = adds[rng.below(adds.len())].clone();
                let y = adds[rng.below(adds.len())].clone();
                let s = if rng.below(2) == 0 { x.plus(&y).unwrap() } else { x.times(&y).unwrap() };
                adds.push(s);
                if adds.len() > 10 {
                    adds.swap_remove(rng.below(adds.len()));
                }
                None
            }
            12 => {
                let v = rng.below(NV);
                let hi = {
                    let m = var_tt(v);
                    let c = tf & m;
                    c | (c >> (1 << v))
                };
                let lo = {
                    let m = var_tt(v);
                    let c = tf & !m;
                    c | (c << (1 << v))
                };
                Some((f.compose(&g, v as i32).unwrap(), (tg & hi) | (!tg & lo)))
            }
            13 => {
                // Garbage: build and drop, then collect.
                for _ in 0..4 {
                    let _ = random_bdd(&a, &va, &mut rng);
                }
                a.manager().garbage_collect();
                None
            }
            14 => Some((!&f, !tf)),
            15 => {
                let c = if tg == 0 { a.bdd_one() } else { g.clone() };
                let r = f.restrict(&c).unwrap();
                let tr = tt(&r);
                let tc = if tg == 0 { u64::MAX } else { tg };
                assert_eq!(tr & tc, tf & tc, "restrict");
                Some((r, tr))
            }
            _ => {
                if pool.len() > NV + 2 {
                    pool.swap_remove(NV + 1 + rng.below(pool.len() - NV - 1));
                }
                None
            }
        };
        drop((f, g, h));
        if let Some((r, tr)) = res {
            assert_eq!(tt(&r), tr, "seed {seed} step {step} op {op}: truth table");
            if pool.len() < 30 {
                pool.push((r, tr));
            } else {
                let d = NV + 1 + rng.below(pool.len() - NV - 1);
                pool[d] = (r, tr);
            }
        }
        let what = format!("seed {seed} step {step} op {op}");
        let mut ra = roots_of(&pool, &adds);
        ra.extend(va.iter().map(|x| x.node()));
        check_exact_refs(&mut a.manager(), &ra, &what);
        let rb: Vec<DdNode> = in_b.iter().map(|(x, _)| x.node()).chain(vb.iter().map(|x| x.node())).collect();
        check_exact_refs(&mut b.manager(), &rb, &what);
        for (x, t) in &in_b {
            assert_eq!(tt(x), *t, "{what}: transferred function");
        }
    }
    a.autodyn_disable();
    drop((pool, adds, va, in_b, vb));
    assert_clean(&a, "manager a");
    assert_clean(&b, "manager b");
}

#[test]
fn exact_refcounts_random_sequences() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1) as usize;
    for seed in 0..24u64 {
        run_exact_sequence(seed + salt, 150 * scale);
    }
}

/// Dropping the last `Cudd` handle while DDs are alive keeps the manager
/// alive (C++ would dangle); the manager is freed after the last DD, and
/// the DDs keep working meanwhile, including clones and transfers.
#[test]
fn manager_outlives_its_handles() {
    let (f, g) = {
        let m = Cudd::new();
        let x = m.bdd_var(0).unwrap();
        let y = m.bdd_var(1).unwrap();
        (&x & &y, x | y)
    };
    let h = &f ^ &g;
    let other = Cudd::new();
    let t = h.transfer(&other).unwrap();
    assert_eq!(t.node_count(), h.node_count());
    let m = f.cudd().clone();
    drop((f, g, h));
    assert_clean(&m, "after dropping the DDs");
    drop(t);
    assert_clean(&other, "destination");
}
