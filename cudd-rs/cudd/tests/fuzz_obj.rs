//! V-panic: seeded random API-sequence fuzzer for the object layer
//! (`cudd::obj`), with hostile but type-valid inputs.
//!
//! Each seed builds two managers and runs random steps on them. Arguments
//! include DDs of the other manager, out-of-range indices and levels,
//! permutations of the wrong length or with duplicates, short vectors,
//! extreme counts and sizes (also ones that do not fit C's `int`), termination callbacks that panic or call the
//! manager, and calls during a `Cudd::manager()` borrow.
//!
//! The contract checked (see `cudd/src/obj/DESIGN_OBJ.md`, "Errors"):
//!
//! - A `Result` method never panics: misuse is `Err`. Mixed managers give
//!   exactly `Err(CuddError::DifferentManager)`, a rejected argument
//!   `Err(CuddError::InvalidArg)`.
//! - The operators and the methods that cannot return a `Result` panic, with
//!   one of the documented messages: "Operands come from different
//!   manager.", "Invalid argument: ...", or the "already in use" message of
//!   a re-entrant call. A panicking termination callback's panic is resumed
//!   after the operation.
//! - After every seed, with all DDs dropped, `Cudd_CheckZeroRef`,
//!   `Cudd_DebugCheck` and `Cudd_CheckKeys` are clean in both managers:
//!   no panic or error path leaks a reference.
//!
//! Environment: `CUDD_FUZZ_SEEDS` (default 300), `CUDD_FUZZ_STEPS` (default
//! 40), `CUDD_DIFFTEST_SALT` (fresh seeds), `CUDD_FUZZ_REPORT=1`.
mod common;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Once;

use common::Rng;
use cudd::obj::{Add, Bdd, Cudd, CuddError, Zdd};
use cudd::CuddReorderingType;

thread_local! {
    static CAPTURE: Cell<bool> = const { Cell::new(false) };
    static LAST: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

fn install_hook() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if CAPTURE.with(|c| c.get()) {
                let loc = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
                let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
                    s.to_string()
                } else if let Some(s) = info.payload().downcast_ref::<String>() {
                    s.clone()
                } else {
                    String::from("<non-string payload>")
                };
                LAST.with(|l| *l.borrow_mut() = Some((loc, msg)));
            } else {
                prev(info);
            }
        }));
    });
}

/// Runs `f`; `Err((location, message))` if it panicked. Nests.
fn guarded<R>(f: impl FnOnce() -> R) -> Result<R, (String, String)> {
    install_hook();
    let outer = CAPTURE.with(|c| c.replace(true));
    LAST.with(|l| *l.borrow_mut() = None);
    let r = catch_unwind(AssertUnwindSafe(f));
    CAPTURE.with(|c| c.set(outer));
    r.map_err(|_| LAST.with(|l| l.borrow_mut().take()).unwrap_or_default())
}

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

fn salt() -> u64 {
    std::env::var("CUDD_DIFFTEST_SALT").ok().and_then(|s| s.parse().ok()).unwrap_or(0)
}

const DIFFERENT: &str = "Operands come from different manager.";
const BUSY: &str = "the manager is already in use";
const INVALID: &str = "Invalid argument:";
const CALLBACK: &str = "fuzz: termination callback panics";

/// The documented panics of the object layer.
fn documented(msg: &str) -> bool {
    msg == DIFFERENT || msg.contains(BUSY) || msg.starts_with(INVALID) || msg == CALLBACK
}

const NV: usize = 6;
/// The largest C `int`; a larger index, count or size is InvalidArg.
const INT_MAX: usize = i32::MAX as usize;

struct Side {
    mgr: Cudd,
    bdds: Vec<Bdd>,
    adds: Vec<Add>,
    zdds: Vec<Zdd>,
}

impl Side {
    fn new() -> Side {
        let mgr = Cudd::new();
        mgr.set_stdout(Box::new(std::io::sink()));
        mgr.set_stderr(Box::new(std::io::sink()));
        let bdds: Vec<Bdd> = (0..NV).map(|i| mgr.bdd_var(i).unwrap()).collect();
        let adds: Vec<Add> = (0..NV).map(|i| mgr.add_var(i).unwrap()).collect();
        let zdds: Vec<Zdd> = (0..NV).map(|i| mgr.zdd_var(i).unwrap()).collect();
        Side { mgr, bdds, adds, zdds }
    }
}

struct Ctx {
    a: Side,
    b: Side,
    /// A failure of the contract in this step (an `Err` of the wrong kind,
    /// or `Ok` where `Err` is required).
    wrong: Option<String>,
    op: &'static str,
    detail: String,
    /// A call after which `Cudd_CheckZeroRef` is not 0 in C either (a C
    /// reference leak kept by the port, or a linear reordering).
    leaky: bool,
}

impl Ctx {
    /// Whether a linear reordering has changed what the indices of manager `a` mean.
    fn linear(&self) -> bool {
        (0..self.size()).any(|i| {
            let v = self.a.mgr.bdd_var(i).unwrap();
            v.node_count() != 2 || v.node_read_index() != Some(i)
        })
    }
    fn size(&self) -> usize {
        self.a.mgr.read_size()
    }
    fn own_bdd(&self, rng: &mut Rng) -> Bdd {
        self.a.bdds[rng.below(self.a.bdds.len())].clone()
    }
    fn own_add(&self, rng: &mut Rng) -> Add {
        self.a.adds[rng.below(self.a.adds.len())].clone()
    }
    fn own_zdd(&self, rng: &mut Rng) -> Zdd {
        self.a.zdds[rng.below(self.a.zdds.len())].clone()
    }
    /// An operand: a BDD of manager `a`, or (sometimes) of manager `b`,
    /// which sets `foreign`.
    fn bdd(&self, rng: &mut Rng, foreign: &mut bool) -> Bdd {
        if rng.below(100) < 12 {
            *foreign = true;
            self.b.bdds[rng.below(self.b.bdds.len())].clone()
        } else {
            self.a.bdds[rng.below(self.a.bdds.len())].clone()
        }
    }
    fn add(&self, rng: &mut Rng, foreign: &mut bool) -> Add {
        if rng.below(100) < 12 {
            *foreign = true;
            self.b.adds[rng.below(self.b.adds.len())].clone()
        } else {
            self.a.adds[rng.below(self.a.adds.len())].clone()
        }
    }
    fn zdd(&self, rng: &mut Rng, foreign: &mut bool) -> Zdd {
        if rng.below(100) < 12 {
            *foreign = true;
            self.b.zdds[rng.below(self.b.zdds.len())].clone()
        } else {
            self.a.zdds[rng.below(self.a.zdds.len())].clone()
        }
    }
    fn bdd_vec(&self, rng: &mut Rng, len: usize, foreign: &mut bool) -> Vec<Bdd> {
        (0..len)
            .map(|_| {
                if rng.below(100) < 4 {
                    *foreign = true;
                    self.b.bdds[rng.below(NV)].clone()
                } else {
                    self.a.mgr.bdd_var(rng.below(self.size())).unwrap()
                }
            })
            .collect()
    }
    /// ADD variables; `any` is set if an entry may be another ADD.
    fn add_vec(&self, rng: &mut Rng, len: usize, foreign: &mut bool, any: &mut bool) -> Vec<Add> {
        (0..len)
            .map(|_| {
                if rng.below(100) < 4 {
                    *foreign = true;
                    self.b.adds[rng.below(NV)].clone()
                } else if rng.below(100) < 5 {
                    *any = true;
                    self.a.adds[rng.below(self.a.adds.len())].clone()
                } else {
                    self.a.mgr.bdd_var(rng.below(self.size())).unwrap().to_add().unwrap()
                }
            })
            .collect()
    }
    /// An index: valid, or out of range or extreme.
    fn index(&self, rng: &mut Rng) -> usize {
        let n = self.size();
        if rng.below(100) < 60 {
            return rng.below(n);
        }
        [usize::MAX, 1 << 32, INT_MAX + 1, n, n + 1, INT_MAX, INT_MAX - 1, n + 3][rng.below(8)]
    }
    fn count(&self, rng: &mut Rng) -> usize {
        [0, 1, 2, NV, usize::MAX, INT_MAX + 1, INT_MAX, 1000][rng.below(8)]
    }
    /// A permutation of `0..n`, possibly broken. Returns it and whether it
    /// is valid (extra trailing entries are allowed).
    fn perm(&self, rng: &mut Rng, n: usize) -> (Vec<usize>, bool) {
        let mut p: Vec<usize> = (0..n).collect();
        for i in (1..p.len()).rev() {
            p.swap(i, rng.below(i + 1));
        }
        if rng.below(2) == 0 {
            return (p, true);
        }
        match rng.below(5) {
            0 => {
                p.pop();
            }
            1 => {
                p.push(0);
                return (p, true);
            }
            2 if p.len() >= 2 => p[0] = p[1],
            3 if !p.is_empty() => {
                let k = rng.below(p.len());
                p[k] = [usize::MAX, n, INT_MAX, 1 << 32][rng.below(4)];
            }
            _ => p.clear(),
        }
        let ok = p.len() >= n && {
            let mut seen = vec![false; n];
            p[..n].iter().all(|&v| v < n && !std::mem::replace(&mut seen[v], true))
        };
        (p, ok)
    }

    // Results are kept only when every operand is of manager `a` (otherwise
    // the call fails, or panics, before).
    fn keep_bdd(&mut self, r: Result<Bdd, CuddError>) {
        if let Ok(f) = r {
            if self.a.bdds.len() < 24 {
                self.a.bdds.push(f);
            } else {
                let k = f.node_count() % self.a.bdds.len();
                self.a.bdds[k] = f;
            }
        }
    }
    fn keep_add(&mut self, r: Result<Add, CuddError>) {
        if let Ok(f) = r {
            if self.a.adds.len() < 16 {
                self.a.adds.push(f);
            }
        }
    }
    fn keep_zdd(&mut self, r: Result<Zdd, CuddError>) {
        if let Ok(f) = r {
            if self.a.zdds.len() < 16 {
                self.a.zdds.push(f);
            }
        }
    }

    /// Records a contract failure unless `r` is `Err(want)` (when `bad`) or
    /// any result (when `!bad`: C may still fail, e.g. on a limit).
    ///
    /// After a linear reordering, operations that name variables give
    /// `InvalidArg`, whatever their arguments are (`linear_refused.rs` checks
    /// which ones).
    fn expect_err<T>(&mut self, r: &Result<T, CuddError>, bad: bool, want: CuddError) {
        if matches!(r, Err(CuddError::InvalidArg)) && self.linear() {
            return;
        }
        if bad {
            match r {
                Err(e) if *e == want => {}
                Err(e) => self.wrong = Some(format!("{}: expected Err({want:?}), got Err({e:?})", self.op)),
                Ok(_) => self.wrong = Some(format!("{}: expected Err({want:?}), got Ok", self.op)),
            }
        } else if let Err(CuddError::DifferentManager | CuddError::InvalidArg) = r {
            self.wrong = Some(format!("{}: valid arguments rejected: {r:?}", self.op, r = r.as_ref().err()));
        }
    }
    /// Mixed managers take precedence over invalid arguments.
    fn expect(&mut self, r: &Result<impl Sized, CuddError>, foreign: bool, invalid: bool) {
        if foreign {
            self.expect_err(r, true, CuddError::DifferentManager);
        } else {
            self.expect_err(r, invalid, CuddError::InvalidArg);
        }
    }
}

fn step(c: &mut Ctx, rng: &mut Rng, skip: &[usize]) {
    let mut fo = false;
    let k = rng.below(30);
    if skip.contains(&k) {
        return;
    }
    match k {
        0 => {
            c.op = "and/or/xor/ite";
            let f = c.own_bdd(rng);
            let g = c.bdd(rng, &mut fo);
            let r = match rng.below(4) {
                0 => f.and(&g),
                1 => f.or(&g),
                2 => f.xor(&g),
                _ => {
                    let h = c.bdd(rng, &mut fo);
                    f.ite(&g, &h)
                }
            };
            c.expect(&r, fo, false);
            c.keep_bdd(r);
        }
        1 => {
            c.op = "operators";
            let f = c.own_bdd(rng);
            let g = c.bdd(rng, &mut fo);
            let r = match rng.below(3) {
                0 => &f & &g,
                1 => &f | &g,
                _ => &f ^ &g,
            };
            // Reached only without a panic, i.e. one manager.
            if fo {
                c.wrong = Some("operator on two managers did not panic".into());
            }
            c.keep_bdd(Ok(r));
        }
        2 => {
            c.op = "leq/var_is_dependent/==";
            let f = c.own_bdd(rng);
            let g = c.bdd(rng, &mut fo);
            let _ = f == g;
            let _ = if rng.below(2) == 0 { f.leq(&g) } else { f.var_is_dependent(&g) };
            if fo {
                c.wrong = Some("leq on two managers did not panic".into());
            }
        }
        3 => {
            c.op = "exist_abstract/and_abstract/constrain/restrict/compose";
            let f = c.own_bdd(rng);
            let g = c.bdd(rng, &mut fo);
            let which = rng.below(6);
            c.detail = format!("which={which} f={} g={}", f.factored_form_string(None).unwrap_or_default(), if fo { String::from("foreign") } else { g.factored_form_string(None).unwrap_or_default() });
            let r = match which {
                5 => {
                    // C decrements the depth before recurring.
                    let d = [0, 1, usize::MAX, INT_MAX, INT_MAX + 1][rng.below(5)];
                    let r = f.clipping_and(&g, d, rng.below(2) == 1);
                    if !fo {
                        c.expect(&r, false, d > INT_MAX);
                    }
                    r
                }
                0 => f.exist_abstract(&g),
                1 => {
                    let h = c.bdd(rng, &mut fo);
                    let r = f.and_abstract(&g, &h);
                    if !fo && h.node().is_complement() {
                        c.expect(&r, false, true);
                    }
                    r
                }
                2 => f.constrain(&g),
                3 => f.restrict(&g),
                _ => {
                    // C checks v (NULL, no error code: C++ "Unexpected error.").
                    let v = c.index(rng);
                    let r = f.compose(&g, v);
                    if !fo && v >= c.size() && r.is_ok() {
                        c.wrong = Some(format!("compose with v = {v} returned Ok"));
                    }
                    r
                }
            };
            if fo {
                c.expect(&r, true, false);
            }
            c.keep_bdd(r);
        }
        4 => {
            c.op = "bdd/add permute";
            let (p, ok) = {
                let n = c.size();
                let (mut p, ok) = c.perm(rng, n);
                // A substitution, not only a permutation: entries may repeat.
                if ok && rng.below(3) == 0 && n > 1 {
                    p[0] = p[1];
                }
                (p, ok)
            };
            let n = c.size();
            let subst = p.len() >= n && p[..n].iter().all(|&v| v < n);
            let _ = ok;
            if rng.below(2) == 0 {
                let f = c.own_bdd(rng);
                let r = f.permute(&p);
                c.expect(&r, false, !subst);
                c.keep_bdd(r);
            } else {
                let f = c.own_add(rng);
                let r = f.permute(&p);
                c.expect(&r, false, !subst);
                c.keep_add(r);
            }
        }
        5 => {
            c.op = "swap_variables/vector_compose";
            let lx = rng.below(NV + 2);
            let ly = rng.below(NV + 2);
            let swap = rng.below(2) == 0;
            let x = c.bdd_vec(rng, lx, &mut fo);
            let y = if swap { c.bdd_vec(rng, ly, &mut fo) } else { vec![] };
            let f = c.own_bdd(rng);
            if swap {
                let r = f.swap_variables(&x, &y);
                c.expect(&r, fo, ly < lx);
                c.keep_bdd(r);
            } else {
                let r = f.vector_compose(&x);
                c.expect(&r, fo, lx < c.size());
                c.keep_bdd(r);
            }
        }
        6 => {
            c.op = "shuffle_heap";
            let n = c.size();
            let (p, ok) = c.perm(rng, n);
            let r = c.a.mgr.shuffle_heap(&p);
            c.expect(&r, false, !ok);
        }
        7 => {
            c.op = "bdd_var/add_var/zdd_var/new_var_at_level";
            let i = c.index(rng);
            if i > 1000 && i < INT_MAX - 1 {
                return; // creates i variables
            }
            match rng.below(4) {
                0 => {
                    let r = c.a.mgr.bdd_var(i);
                    if i > INT_MAX {
                        c.expect(&r, false, true);
                    }
                    c.keep_bdd(r);
                }
                1 => {
                    let r = c.a.mgr.add_var(i);
                    if i > INT_MAX {
                        c.expect(&r, false, true);
                    }
                    c.keep_add(r);
                }
                2 => {
                    let r = c.a.mgr.zdd_var(i);
                    if i > INT_MAX {
                        c.expect(&r, false, true);
                    }
                    c.keep_zdd(r);
                }
                _ => {
                    let r = c.a.mgr.bdd_new_var_at_level(i);
                    if i > INT_MAX {
                        c.expect(&r, false, true);
                    }
                    c.keep_bdd(r);
                }
            }
        }
        8 => {
            c.op = "decreasing/increasing/estimate_cofactor/boolean_diff";
            let f = c.own_bdd(rng);
            let i = c.index(rng);
            let bad = i >= c.size();
            match rng.below(4) {
                0 => {
                    let r = f.decreasing(i);
                    c.expect(&r, false, bad);
                    c.keep_bdd(r);
                }
                1 => {
                    let r = f.increasing(i);
                    c.expect(&r, false, bad);
                    c.keep_bdd(r);
                }
                2 => {
                    let r = f.estimate_cofactor(i, rng.below(2) == 1);
                    c.expect(&r, false, bad);
                }
                _ => {
                    let r = f.boolean_diff(i);
                    if i > INT_MAX {
                        c.expect(&r, false, true);
                    }
                    c.keep_bdd(r);
                }
            }
        }
        9 => {
            c.op = "count_minterm/density/apa/ldbl";
            let f = c.own_bdd(rng);
            let n = c.count(rng);
            let which = rng.below(5);
            c.detail = format!("which={which} n={n}");
            match which {
                0 => c.expect(&f.count_minterm(n), false, n > INT_MAX),
                1 => c.expect(&f.density(n), false, n > INT_MAX),
                2 => c.expect(&f.ldbl_count_minterm(n), false, n > INT_MAX),
                3 => {
                    let r = f.apa_count_minterm(n);
                    if n >= INT_MAX && r.is_some() {
                        c.wrong = Some(format!("apa_count_minterm({n}) returned Some"));
                    }
                }
                _ => c.expect(&f.apa_print_minterm_to(n, &mut std::io::sink()), false, n >= INT_MAX),
            }
        }
        10 => {
            c.op = "compute_cube";
            let l = rng.below(NV + 2);
            let vars = c.bdd_vec(rng, l, &mut fo);
            let pl = rng.below(l + 2);
            let phase: Vec<bool> = (0..pl).map(|_| rng.below(2) == 1).collect();
            let with_phase = rng.below(2) == 0;
            let r = c.a.mgr.bdd_compute_cube(&vars, if with_phase { Some(&phase) } else { None });
            c.expect(&r, fo, with_phase && pl < l);
            c.keep_bdd(r);
        }
        11 => {
            c.op = "xgty/xeqy/dxygtdxz/inequality/disequality/interval";
            let l = rng.below(4);
            let x = c.bdd_vec(rng, l, &mut fo);
            let ly = if rng.below(4) == 0 { rng.below(4) } else { l };
            let which = rng.below(6);
            let y = if which != 4 { c.bdd_vec(rng, ly, &mut fo) } else { vec![] };
            let z = if which == 0 || which == 2 { c.bdd_vec(rng, ly, &mut fo) } else { vec![] };
            let cc = [0, 1, -1, i32::MAX, i32::MIN][rng.below(5)];
            let (r, bad) = match which {
                0 => (c.a.mgr.xgty(&x, &y, &z), l == 0 || ly < l),
                1 => (c.a.mgr.xeqy(&x, &y), l == 0 || ly < l),
                2 => (c.a.mgr.dxygtdxz(&x, &y, &z), l == 0 || ly < l),
                3 => (c.a.mgr.inequality(cc, &x, &y), ly < l),
                5 => (c.a.mgr.disequality(cc, &x, &y), ly < l),
                _ => (c.a.mgr.interval(&x, rng.below(9) as u32, [0u32, 3, u32::MAX][rng.below(3)]), false),
            };
            c.expect(&r, fo, bad);
            c.keep_bdd(r);
        }
        12 => {
            c.op = "hamming/walsh/add_xeqy";
            let mut any = false;
            let l = rng.below(4);
            let x = c.add_vec(rng, l, &mut fo, &mut any);
            let ly = if rng.below(4) == 0 { rng.below(4) } else { l };
            let y = c.add_vec(rng, ly, &mut fo, &mut any);
            let short = ly < l;
            let r = match rng.below(3) {
                // Non-projection ADDs are rejected too (not checked here).
                0 => {
                    let r = c.a.mgr.hamming(&x, &y);
                    if fo || short {
                        c.expect(&r, fo, true);
                    }
                    r
                }
                1 => {
                    let r = c.a.mgr.walsh(&x, &y);
                    if fo || !any {
                        c.expect(&r, fo, short);
                    }
                    r
                }
                _ => {
                    let r = c.a.mgr.add_xeqy(&x, &y);
                    if fo || !any {
                        c.expect(&r, fo, l == 0 || short);
                    }
                    r
                }
            };
            c.keep_add(r);
        }
        13 => {
            c.op = "add_residue";
            let n = [0, 1, 3, usize::MAX][rng.below(4)];
            let m = [0, 1, 2, 5, -1, i32::MIN][rng.below(6)];
            let top = [0, 2, usize::MAX, INT_MAX][rng.below(4)];
            let opt = rng.below(4) as i32;
            c.detail = format!("n={n} m={m} opt={opt} top={top} size={}", c.size());
            let r = c.a.mgr.add_residue(n, m, opt, top);
            if !(n < 1 && m < 2) {
                let bad = m < 1 || top.saturating_add(n) >= INT_MAX - 1;
                c.expect(&r, false, bad);
            }
            c.keep_add(r);
        }
        14 => {
            c.op = "zdd subset/change/set ops";
            let p = c.own_zdd(rng);
            let q = if rng.below(8) == 0 { c.a.mgr.zdd_zero() } else { c.zdd(rng, &mut fo) };
            let v = c.index(rng);
            let bad = v >= INT_MAX - 64;
            let which = rng.below(6);
            c.detail = format!("which={which} v={v} zdd_size={}", c.a.mgr.read_zdd_size());
            match which {
                0 => {
                    let r = p.subset1(v);
                    c.expect(&r, false, bad);
                    c.keep_zdd(r);
                }
                1 => {
                    let r = p.change(v);
                    c.expect(&r, false, bad);
                    c.keep_zdd(r);
                }
                2 => {
                    let r = p.union(&q);
                    c.expect(&r, fo, false);
                    c.keep_zdd(r);
                }
                3 => {
                    // After a ZDD reordering: InvalidArg (C defect, see Zdd::product).
                    let reordered = {
                        let dd = c.a.mgr.manager();
                        // Also an odd number of ZDD variables (C reads permZ[sizeZ]).
                        dd.read_zdd_size() % 2 == 1 || (0..dd.read_zdd_size()).any(|i| dd.read_perm_zdd(i) != i)
                    };
                    let r = p.product(&q);
                    c.expect(&r, fo, reordered);
                    c.keep_zdd(r);
                }
                5 => {
                    // Division by the empty family: InvalidArg (C reads the
                    // constant's index as a variable).
                    let reordered = {
                        let dd = c.a.mgr.manager();
                        // Also an odd number of ZDD variables (C reads permZ[sizeZ]).
                        dd.read_zdd_size() % 2 == 1 || (0..dd.read_zdd_size()).any(|i| dd.read_perm_zdd(i) != i)
                    };
                    let empty = !fo && q.node() == c.a.mgr.zdd_zero().node();
                    let (r, bad) = match rng.below(4) {
                        0 => (p.divide(&q), empty),
                        1 => (p.divide_f(&q), empty),
                        2 => (p.weak_div(&q), empty || reordered),
                        _ => (p.weak_div_f(&q), empty || reordered),
                    };
                    c.expect(&r, fo, bad);
                    c.keep_zdd(r);
                }
                _ => {
                    let r = p.count_minterm(c.count(rng));
                    let _ = r;
                }
            }
        }
        15 => {
            c.op = "split_set";
            let f = c.own_bdd(rng);
            let l = rng.below(NV + 1);
            let x = if rng.below(2) == 0 { (0..c.size()).map(|i| c.a.mgr.bdd_var(i).unwrap()).collect() } else { c.bdd_vec(rng, l, &mut fo) };
            let m = [0.0, 1.0, 2.0, 3.0, 7.0, -1.0, 2.5, f64::NAN, 1e300][rng.below(9)];
            let r = f.split_set(&x, m);
            if fo {
                c.expect(&r, true, false);
            }
            // Cudd_SplitSet can leak references in C (kept by the port).
            c.leaky |= r.is_ok();
        }
        16 => {
            c.op = "reduce_heap";
            let m = CuddReorderingType::from_i32(rng.below(22) as i32).unwrap();
            c.detail = format!("{m:?}");
            // After a linear transformation the projection functions are no
            // longer single nodes: Cudd_CheckZeroRef counts them (C too,
            // probe c/lin.c).
            c.leaky |= matches!(m, CuddReorderingType::Linear | CuddReorderingType::LinearConverge);
            let minsize = [0, 1, usize::MAX, INT_MAX][rng.below(4)];
            let r = c.a.mgr.reduce_heap(m, minsize);
            c.expect(&r, false, minsize > INT_MAX);
        }
        17 => {
            c.op = "transfer";
            let f = c.own_bdd(rng);
            let r = f.transfer(&c.b.mgr);
            if let Ok(g) = r {
                if c.b.bdds.len() < 24 {
                    c.b.bdds.push(g);
                }
            }
        }
        18 => {
            c.op = "termination callback calls the manager";
            let m2 = c.a.mgr.clone();
            c.a.mgr.register_termination_callback(Box::new(move || {
                let _ = m2.bdd_one();
                false
            }));
            let f = c.own_bdd(rng);
            let g = c.bdd(rng, &mut fo);
            let r = guarded(|| f.xnor(&g).and_then(|h| h.or(&g)));
            // Break the Rc cycle before anything else.
            c.a.mgr.unregister_termination_callback();
            if let Err((loc, msg)) = r {
                if !(msg.contains(BUSY) || (fo && msg == DIFFERENT)) {
                    std::panic::panic_any(format!("{msg} (at {loc})"));
                }
            }
        }
        19 => {
            c.op = "termination callback panics";
            let k = Cell::new(rng.below(5));
            c.a.mgr.register_termination_callback(Box::new(move || {
                if k.get() == 0 {
                    panic!("{}", CALLBACK);
                }
                k.set(k.get() - 1);
                false
            }));
            let f = c.own_bdd(rng);
            let g = c.bdd(rng, &mut fo);
            let r = guarded(|| f.xor(&g).and_then(|h| h.and(&f)));
            c.a.mgr.unregister_termination_callback();
            if let Err((loc, msg)) = r {
                if msg != CALLBACK && !(fo && msg == DIFFERENT) {
                    std::panic::panic_any(format!("{msg} (at {loc})"));
                }
            }
        }
        20 => {
            c.op = "call during manager() borrow";
            let mgr = c.a.mgr.clone();
            let f = c.a.bdds[rng.below(c.a.bdds.len())].clone();
            let r = guarded(|| {
                let _dd = mgr.manager();
                // Clone and drop are deferred; other methods panic.
                let g = f.clone();
                drop(g);
                f.and(&f)
            });
            match r {
                Err((_, msg)) if msg.contains(BUSY) => {}
                other => c.wrong = Some(format!("call during manager() borrow: {:?}", other.map(|_| ()))),
            }
        }
        21 => {
            c.op = "eval/min_hamming_dist/correlation_weights/is_var_essential/var_are_symmetric";
            let f = c.own_bdd(rng);
            let n = c.size();
            let l = rng.below(n + 2);
            match rng.below(5) {
                0 => {
                    let _ = f.eval(&vec![true; l]);
                }
                1 => {
                    let _ = f.min_hamming_dist(&vec![false; l], 3);
                }
                2 => {
                    let g = c.bdd(rng, &mut fo);
                    let _ = f.correlation_weights(&g, &vec![0.5; l]);
                }
                3 => {
                    let i = c.index(rng);
                    if i > 1000 && i < INT_MAX - 1 {
                        return;
                    }
                    let _ = f.is_var_essential(i, rng.below(2) == 1);
                }
                _ => {
                    let _ = f.var_are_symmetric(c.index(rng), c.index(rng));
                }
            }
        }
        22 => {
            c.op = "approximations";
            let f = c.own_bdd(rng);
            let n = c.count(rng);
            let which = rng.below(4);
            let support = c.a.mgr.support_indices(std::slice::from_ref(&f)).len();
            // A linear reordering can change projection functions (C is wrong then).
            let linear = c.a.mgr.support_indices(std::slice::from_ref(&f)).into_iter().any(|i| {
                let v = c.a.mgr.bdd_var(i).unwrap();
                v.node_count() != 2 || v.node_read_index() != Some(i)
            });
            let bad = n >= INT_MAX || (n != 0 && n < support) || linear;
            c.detail = format!("which={which} n={n} support={support} size={} f={}", c.size(), f.factored_form_string(None).unwrap_or_default());
            let r = match which {
                0 => f.subset_short_paths(n, 10, rng.below(2) == 0),
                1 => f.superset_short_paths(n, 10, false),
                2 => f.subset_compress(n, 4),
                _ => f.superset_compress(n, 4),
            };
            c.expect(&r, false, bad);
            if let Ok(r) = &r {
                if !(if which % 2 == 0 { r.leq(&f) } else { f.leq(r) }) {
                    c.wrong = Some(String::from("approximation on the wrong side of f"));
                }
            }
            c.keep_bdd(r);
        }
        23 => {
            c.op = "solve_eqn/verify_sol";
            let f = c.own_bdd(rng);
            let l = rng.below(3);
            let ys = c.bdd_vec(rng, l, &mut fo);
            if fo {
                return;
            }
            let y = ys.iter().fold(c.a.mgr.bdd_one(), |acc, v| &acc & v);
            let support = c.a.mgr.support_indices(std::slice::from_ref(&y)).len();
            let n = if rng.below(2) == 0 { support } else { c.count(rng) };
            c.detail = format!("f={} y={} n={n} support={support}", f.factored_form_string(None).unwrap_or_default(), y.factored_form_string(None).unwrap_or_default());
            let r = f.solve_eqn(&y, n);
            // After a linear reordering the projection functions, and so y,
            // need not be cubes (C rejects those).
            if y.is_cube() {
                c.expect(&r, false, n != support);
            }
            if let Ok((_, g, yi)) = r {
                let short = &yi[..yi.len().saturating_sub(rng.below(2))];
                let r = f.verify_sol(&g, short);
                c.expect(&r, false, short.len() < g.len());
            }
        }
        24 => {
            c.op = "zdd_shuffle_heap/zdd_vars_from_bdd_vars";
            let n = c.a.mgr.read_zdd_size();
            let (p, ok) = c.perm(rng, n);
            c.detail = format!("perm={p:?} ok={ok}");
            if rng.below(2) == 0 {
                let r = c.a.mgr.zdd_shuffle_heap(&p);
                c.expect(&r, false, !ok);
            } else {
                let _ = c.a.mgr.zdd_vars_from_bdd_vars([1, 2, 0, usize::MAX][rng.below(4)]);
            }
        }
        25 => {
            c.op = "add ops";
            let f = c.own_add(rng);
            let g = c.add(rng, &mut fo);
            let r = match rng.below(3) {
                0 => f.plus(&g),
                1 => f.times(&g),
                _ => {
                    // A condition that is not a 0-1 ADD is InvalidArg.
                    let h = c.add(rng, &mut fo);
                    let r = f.ite(&g, &h);
                    if fo {
                        c.expect(&r, true, false);
                    }
                    c.keep_add(r);
                    return;
                }
            };
            c.expect(&r, fo, false);
            c.keep_add(r);
        }
        26 => {
            c.op = "add swap/vector_compose";
            let mut any = false;
            let lx = rng.below(NV + 2);
            let ly = rng.below(NV + 2);
            let swap = rng.below(2) == 0;
            let x = c.add_vec(rng, lx, &mut fo, &mut any);
            let y = if swap { c.add_vec(rng, ly, &mut fo, &mut any) } else { vec![] };
            let f = c.own_add(rng);
            if swap {
                let r = f.swap_variables(&x, &y);
                if fo || ly < lx {
                    c.expect(&r, fo, true);
                }
                c.keep_add(r);
            } else {
                let r = f.vector_compose(&x);
                if fo || lx < c.size() {
                    c.expect(&r, fo, true);
                }
                c.keep_add(r);
            }
        }
        27 => {
            c.op = "shortest_path/print";
            let f = c.own_bdd(rng);
            let n = c.size();
            let l = rng.below(n + 2);
            let w = vec![1; l];
            match rng.below(3) {
                0 => {
                    let r = f.shortest_length(Some(&w));
                    c.expect(&r, false, l < n);
                }
                1 => {
                    let r = f.print(c.count(rng), rng.below(4) as i32);
                    let _ = r;
                }
                _ => {
                    let r = f.summary(c.count(rng), false);
                    let _ = r;
                }
            }
        }
        28 => {
            c.op = "drop";
            if c.a.bdds.len() > NV {
                let k = rng.below(c.a.bdds.len());
                c.a.bdds.swap_remove(k);
            }
            if c.a.adds.len() > NV {
                let k = rng.below(c.a.adds.len());
                c.a.adds.swap_remove(k);
            }
        }
        _ => {
            c.op = "garbage_collect/debug_check";
            let r = c.a.mgr.debug_check();
            if r.is_err() {
                c.wrong = Some("debug_check failed".into());
            }
        }
    }
}

/// Zero references left, and the unique table consistent.
fn clean(mgr: &Cudd, leaky: bool) -> Result<(), String> {
    let mut dd = mgr.manager();
    let (z, d, k) = (dd.check_zero_ref(), dd.debug_check(), dd.check_keys());
    if (z == 0 || leaky) && d == 0 && k == 0 {
        Ok(())
    } else {
        Err(format!("check_zero_ref={z} debug_check={d} check_keys={k}"))
    }
}

#[test]
fn fuzz_obj_api() {
    // Run in a child process with 4 GB of address space and 10 minutes of
    // CPU (Linux): huge allocations then fail, as C's do, instead of
    // swapping, and a runaway step fails the test instead of hanging it.
    if cfg!(target_os = "linux") && std::env::var("CUDD_FUZZ_CHILD").is_err() {
        let exe = std::env::current_exe().expect("test executable");
        let status = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg("ulimit -v 4000000 && ulimit -t 600 && exec \"$0\" fuzz_obj_api --exact --test-threads=1")
            .arg(&exe)
            .env("CUDD_FUZZ_CHILD", "1")
            .status()
            .expect("running /bin/sh");
        assert!(status.success(), "the fuzzer failed in its child process (see the output above): {status}");
        return;
    }
    // As a C program can, install an out-of-memory handler that returns
    // (the default one exits like C's MMout_of_memory).
    cudd::cudd::api::install_out_of_memory_handler(cudd::cudd::util::out_of_mem_silent);
    let seeds = env_usize("CUDD_FUZZ_SEEDS", 300);
    let steps = env_usize("CUDD_FUZZ_STEPS", 40);
    let report = std::env::var("CUDD_FUZZ_REPORT").is_ok();
    let salt = salt();
    // Debugging aid: CUDD_FUZZ_SKIP=3,15 leaves out those step kinds.
    let skip: Vec<usize> = std::env::var("CUDD_FUZZ_SKIP").unwrap_or_default().split(',').filter_map(|x| x.parse().ok()).collect();
    let first = env_usize("CUDD_FUZZ_FIRST", 0) as u64;
    let trace = std::env::var("CUDD_FUZZ_TRACE").is_ok();
    let mut failures: Vec<String> = Vec::new();
    let mut panics: BTreeMap<(String, String), usize> = BTreeMap::new();
    for s in first..first + seeds as u64 {
        let seed = (s + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ salt.wrapping_mul(0x2545_f491_4f6c_dd1d) | 1;
        let mut rng = Rng(seed);
        let mut c = Ctx { a: Side::new(), b: Side::new(), wrong: None, op: "", detail: String::new(), leaky: false };
        for t in 0..steps {
            c.wrong = None;
            c.op = "";
            c.detail.clear();
            let r = guarded(|| step(&mut c, &mut rng, &skip));
            if trace {
                let dc = c.a.mgr.debug_check().is_ok();
                eprintln!("seed#{s} step {t}: {} {} -> {} (debug_check ok: {dc})", c.op, c.detail, if r.is_ok() { "returned" } else { "panicked" });
            }
            if let Some(w) = c.wrong.take() {
                failures.push(format!("seed#{s} step {t}: {w} {}", c.detail));
            }
            if let Err((loc, msg)) = r {
                *panics.entry((c.op.to_string(), msg.lines().next().unwrap_or("").to_string())).or_default() += 1;
                if !documented(&msg) {
                    failures.push(format!("seed#{s} step {t} [{}]: undocumented panic at {loc}: {msg}", c.op));
                }
            }
        }
        let Ctx { a, b, leaky, .. } = c;
        let (ma, mb) = (a.mgr.clone(), b.mgr.clone());
        drop((a, b));
        for (name, m) in [("a", &ma), ("b", &mb)] {
            if let Err(e) = clean(m, leaky && name == "a") {
                failures.push(format!("seed#{s}: manager {name} not clean at the end: {e}"));
            }
        }
    }
    if report {
        for ((op, msg), k) in &panics {
            println!("PANIC {k:5} [{op}] {msg}");
        }
    }
    assert!(failures.is_empty(), "{} contract failures:\n{}", failures.len(), failures.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}
