//! V-meta classification of two findings of the metamorphic harness
//! (`cudd/tests/meta_laws.rs`) against the C library.
//!
//! 1. `countminterm_bdd_pollutes_constants`: CD-004 (`Cudd_CountMinterm` leaves
//!    constants made with epsilon 0 in the constant table) is triggered by
//!    counting the minterms of a plain BDD too, not only of an ADD; afterwards
//!    `Cudd_addConst(0.0)` (or an ADD operation whose result is 0, such as
//!    negating twice) can return one of those constants instead of `DD_ZERO`.
//!
//! 2. `linear_sifting_eval_matches_c`: after linear sifting (`CUDD_REORDER_LINEAR`,
//! `CUDD_REORDER_LINEAR_CONVERGE`), does `Cudd_Eval` of a BDD still give the
//! value of the function it was built from? The metamorphic harness
//! (`cudd/tests/meta_laws.rs`) found points where it does not, in the port. Here
//! the same formulas are built in C and in the port, reordered with the same
//! method, and evaluated at the same points: the mismatches must be the same
//! on both sides (a defect C shares) and the DAG sizes equal.
//!
//! Result (2026-12-14): C and the port agree exactly (DAG sizes and every Eval),
//! and in both about 3% of the sampled points give the wrong value: linear
//! sifting changes the functions that `Cudd_Eval` (and every operation that reads
//! node indices as variables) sees. A C behaviour, kept faithfully.
//!
//! Seeds: `CUDD_DIFFTEST_SALT`, `CUDD_DIFFTEST_SCALE`.

use std::os::raw::c_int;

use cudd::obj::{Bdd, Cudd};
use cudd::{CuddReorderingType, CUDD_REORDER_LINEAR, CUDD_REORDER_LINEAR_CONVERGE};
use difftest::ffi;

type CMgr = *mut ffi::DdManager;
type CNode = *mut ffi::DdNode;

extern "C" {
    fn Cudd_ReduceHeap(dd: CMgr, heuristic: c_int, minsize: c_int) -> c_int;
    fn Cudd_addConst(dd: CMgr, c: std::os::raw::c_double) -> CNode;
}

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Postfix formula: `Var(i)`, or a binary operator over the two topmost values.
#[derive(Clone, Copy)]
enum Tok {
    Var(usize, bool),
    And,
    Or,
    Xor,
}

fn gen(rng: &mut Rng, n: usize, leaves: usize) -> Vec<Tok> {
    let mut out = Vec::new();
    let w = 12.min(n);
    let start = rng.below(n - w + 1);
    for k in 0..leaves {
        out.push(Tok::Var(start + rng.below(w), rng.below(3) == 0));
        if k > 0 {
            out.push(match rng.below(3) {
                0 => Tok::And,
                1 => Tok::Or,
                _ => Tok::Xor,
            });
        }
    }
    out
}

fn eval(toks: &[Tok], a: &[bool]) -> bool {
    let mut st = Vec::new();
    for t in toks {
        match *t {
            Tok::Var(i, neg) => st.push(a[i] ^ neg),
            op => {
                let y = st.pop().unwrap();
                let x = st.pop().unwrap();
                st.push(match op {
                    Tok::And => x & y,
                    Tok::Or => x | y,
                    _ => x ^ y,
                });
            }
        }
    }
    st[0]
}

fn build_rust(mgr: &Cudd, vars: &[Bdd], toks: &[Tok]) -> Bdd {
    let mut st: Vec<Bdd> = Vec::new();
    for t in toks {
        match *t {
            Tok::Var(i, neg) => st.push(if neg { !&vars[i] } else { vars[i].clone() }),
            op => {
                let y = st.pop().unwrap();
                let x = st.pop().unwrap();
                st.push(match op {
                    Tok::And => &x & &y,
                    Tok::Or => &x | &y,
                    _ => &x ^ &y,
                });
            }
        }
    }
    let _ = mgr;
    st.pop().unwrap()
}

fn build_raw(dd: &mut cudd::DdManager, toks: &[Tok]) -> cudd::DdNode {
    let mut st: Vec<cudd::DdNode> = Vec::new();
    for t in toks {
        match *t {
            Tok::Var(i, neg) => {
                let v = dd.bdd_ith_var(i as i32).unwrap();
                let v = if neg { v.not() } else { v };
                dd.ref_(v);
                st.push(v);
            }
            op => {
                let y = st.pop().unwrap();
                let x = st.pop().unwrap();
                let r = match op {
                    Tok::And => dd.bdd_and(x, y),
                    Tok::Or => dd.bdd_or(x, y),
                    _ => dd.bdd_xor(x, y),
                }
                .unwrap();
                dd.ref_(r);
                dd.recursive_deref(x);
                dd.recursive_deref(y);
                st.push(r);
            }
        }
    }
    st.pop().unwrap()
}

unsafe fn build_c(dd: CMgr, toks: &[Tok]) -> CNode {
    let mut st: Vec<CNode> = Vec::new();
    for t in toks {
        match *t {
            Tok::Var(i, neg) => {
                let v = ffi::Cudd_bddIthVar(dd, i as c_int);
                let v = if neg { ((v as usize) ^ 1) as CNode } else { v };
                ffi::Cudd_Ref(v);
                st.push(v);
            }
            op => {
                let y = st.pop().unwrap();
                let x = st.pop().unwrap();
                let r = match op {
                    Tok::And => ffi::Cudd_bddAnd(dd, x, y),
                    Tok::Or => ffi::Cudd_bddOr(dd, x, y),
                    _ => ffi::Cudd_bddXor(dd, x, y),
                };
                assert!(!r.is_null());
                ffi::Cudd_Ref(r);
                ffi::Cudd_RecursiveDeref(dd, x);
                ffi::Cudd_RecursiveDeref(dd, y);
                st.push(r);
            }
        }
    }
    st.pop().unwrap()
}

fn method_code(m: CuddReorderingType) -> c_int {
    if m == CUDD_REORDER_LINEAR {
        18
    } else {
        19
    }
}

#[test]
fn linear_sifting_eval_matches_c() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1).max(1);
    assert_eq!(CUDD_REORDER_LINEAR as c_int, 18);
    assert_eq!(CUDD_REORDER_LINEAR_CONVERGE as c_int, 19);
    let (mut bad_c, mut bad_r, mut runs, mut points) = (0u64, 0u64, 0u64, 0u64);
    let (mut size_diff, mut eval_diff) = (0u64, 0u64);
    for seed in 0..30 * scale {
        let mut rng = Rng(seed ^ salt.wrapping_mul(0x1234_5678_9ABC_DEF1));
        let n = 16 + rng.below(16);
        let m = if rng.below(2) == 0 { CUDD_REORDER_LINEAR } else { CUDD_REORDER_LINEAR_CONVERGE };
        let fs: Vec<Vec<Tok>> = (0..3).map(|_| {
            let l = 6 + rng.below(14);
            gen(&mut rng, n, l)
        }).collect();
        // The port is driven through the C-style API with the same reference
        // operations as the C side: extra references (such as `Bdd` clones of
        // the projection functions) change linear sifting's decisions, in C as well.
        let raw = true;
        let mgr = Cudd::with_params(n, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
        let vars: Vec<Bdd> = if raw { Vec::new() } else { (0..n).map(|i| mgr.bdd_var(i).unwrap()).collect() };
        let rf: Vec<Bdd> = if raw {
            let nodes: Vec<cudd::DdNode> = { let mut dd = mgr.manager(); fs.iter().map(|t| build_raw(&mut dd, t)).collect() };
            nodes.into_iter().map(|nd| Bdd::from_referenced(&mgr, nd)).collect()
        } else {
            fs.iter().map(|t| build_rust(&mgr, &vars, t)).collect()
        };
        unsafe {
            let dd = ffi::Cudd_Init(n as u32, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
            let cf: Vec<CNode> = fs.iter().map(|t| build_c(dd, t)).collect();
            for (r, &c) in rf.iter().zip(&cf) {
                assert_eq!(r.node_count() as c_int, ffi::Cudd_DagSize(c), "seed {seed}: size before reordering");
            }
            assert_eq!(Cudd_ReduceHeap(dd, method_code(m), 1), 1);
            mgr.reduce_heap(m, 1).unwrap();
            runs += 1;
            for (k, (r, &c)) in rf.iter().zip(&cf).enumerate() {
                if r.node_count() as c_int != ffi::Cudd_DagSize(c) {
                    size_diff += 1;
                    eprintln!("seed {seed} n {n} f{k}: size after {m:?}: Rust {} C {}", r.node_count(), ffi::Cudd_DagSize(c));
                }
                for _ in 0..64 {
                    let pt: Vec<bool> = (0..n).map(|_| rng.below(2) == 1).collect();
                    let mut ins: Vec<c_int> = pt.iter().map(|&b| b as c_int).collect();
                    let want = eval(&fs[k], &pt);
                    let cv = ffi::Cudd_Eval(dd, c, ins.as_mut_ptr()) == ffi::Cudd_ReadOne(dd);
                    // The C-style layer: the object layer may refuse (InvalidArg).
                    let rv = {
                        let dd = mgr.manager();
                        dd.eval(r.node(), &ins) == dd.read_one()
                    };
                    points += 1;
                    bad_c += (cv != want) as u64;
                    bad_r += (rv != want) as u64;
                    if cv != rv {
                        eval_diff += 1;
                    }
                }
            }
            for c in cf {
                ffi::Cudd_RecursiveDeref(dd, c);
            }
            ffi::Cudd_Quit(dd);
        }
    }
    eprintln!(
        "meta_c_classify linear: {runs} reorderings, {points} points: Eval != formula in C {bad_c}, in Rust {bad_r}; C/Rust size differences {size_diff}, Eval differences {eval_diff}"
    );
    assert_eq!((size_diff, eval_diff), (0, 0), "C and the port differ");
    assert_eq!(bad_c, bad_r);
    // The C behaviour this test pins: linear sifting changes what Eval returns.
    // The C behaviour is pinned only at the committed seeds (salt 0, scale 1);
    // other salts check agreement with C only (per point, above).
    if salt == 0 && scale == 1 {
        assert!(bad_c > 0, "expected Eval mismatches after linear sifting (C behaviour)");
    }
}

#[test]
fn countminterm_bdd_pollutes_constants() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1).max(1);
    let (mut hit_c, mut hit_r, mut runs) = (0u64, 0u64, 0u64);
    for seed in 0..40 * scale {
        let mut rng = Rng(seed ^ salt.wrapping_mul(0x0F1E_2D3C_4B5A_6978) ^ 0x4004);
        let n = 20 + rng.below(30);
        let l = 8 + rng.below(16);
        let toks = gen(&mut rng, n, l);
        let mgr = Cudd::with_params(n, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
        let rf = {
            let mut dd = mgr.manager();
            build_raw(&mut dd, &toks)
        };
        let rf = Bdd::from_referenced(&mgr, rf);
        unsafe {
            let dd = ffi::Cudd_Init(n as u32, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
            let cf = build_c(dd, &toks);
            let cc = ffi::Cudd_CountMinterm(dd, cf, n as c_int);
            let rc = rf.count_minterm(n).unwrap();
            assert_eq!(cc, rc, "seed {seed}: counts");
            let c0 = Cudd_addConst(dd, 0.0);
            let c_polluted = c0 != ffi::Cudd_ReadZero(dd);
            let r_polluted = mgr.constant(0.0).unwrap() != mgr.add_zero();
            assert_eq!(c_polluted, r_polluted, "seed {seed}: C and the port differ");
            hit_c += c_polluted as u64;
            hit_r += r_polluted as u64;
            runs += 1;
            ffi::Cudd_RecursiveDeref(dd, cf);
            ffi::Cudd_Quit(dd);
        }
    }
    eprintln!("meta_c_classify CD-004 on BDDs: {runs} runs, addConst(0.0) != ReadZero after CountMinterm: C {hit_c}, Rust {hit_r}");
    assert_eq!(hit_c, hit_r);
    // CD-004 shows in a few runs only (2/40 at salt 0): pin it at the committed
    // seeds (salt 0, scale 1); other salts check agreement with C only (per
    // run, above), as rust_vs_c_zdd does.
    if salt == 0 && scale == 1 {
        assert!(hit_c > 0, "expected CD-004 to show on BDD counts (C behaviour)");
    }
}
