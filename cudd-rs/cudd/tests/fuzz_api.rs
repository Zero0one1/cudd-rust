//! V-panic: seeded random API-sequence fuzzer for the C-style layer
//! (`cudd::DdManager`), with hostile but type-valid inputs.
//!
//! Every step builds random arguments and calls one public function inside
//! `catch_unwind`. Arguments are drawn from distributions that include
//! out-of-range indices and levels, permutations of the wrong length or with
//! duplicates, arrays that are empty or shorter than the count argument,
//! negative and huge sizes, limits of 0 and `u32::MAX`, nodes of another
//! manager, dead (released) nodes, garbage handles, callbacks and hooks that
//! panic or re-enter the manager.
//!
//! Each step is classified by the generator from the C source of the function:
//!
//! - `ub = false`: C is well-defined on these arguments (it may return `NULL`
//!   or an error code). Rust must not panic, and `Cudd_DebugCheck` /
//!   `Cudd_CheckKeys` must stay clean.
//! - `ub = true`: C has undefined behaviour (out-of-bounds access, stale or
//!   foreign pointer, re-entrant reordering, ...). A Rust panic is allowed;
//!   the manager is discarded after such a step.
//!
//! CI mode (default): a fixed set of seeds, fails on any panic or invariant
//! violation in a `ub = false` step. Environment:
//! `CUDD_FUZZ_SEEDS` (number of managers, default 400), `CUDD_FUZZ_STEPS`
//! (steps per manager, default 40), `CUDD_DIFFTEST_SALT` (fresh seeds),
//! `CUDD_FUZZ_REPORT=1` (print every panic site with its class).
mod common;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Once;

use common::Rng;
use cudd::cudd::add_apply::{DdAop, DdMaop};
use cudd::{CuddHookType, CuddReorderingType, DdManager, DdNode, CUDD_MAXINDEX};

// ---------------------------------------------------------------------
// Panic capture
// ---------------------------------------------------------------------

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

/// Runs `f`, returning `Err((location, message))` if it panicked.
pub fn guarded<R>(f: impl FnOnce() -> R) -> Result<R, (String, String)> {
    install_hook();
    CAPTURE.with(|c| c.set(true));
    LAST.with(|l| *l.borrow_mut() = None);
    let r = catch_unwind(AssertUnwindSafe(f));
    CAPTURE.with(|c| c.set(false));
    r.map_err(|_| LAST.with(|l| l.borrow_mut().take()).unwrap_or_default())
}

fn salt() -> u64 {
    std::env::var("CUDD_DIFFTEST_SALT").ok().and_then(|s| s.parse().ok()).unwrap_or(0)
}

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

// ---------------------------------------------------------------------
// Fuzzing context
// ---------------------------------------------------------------------

struct Ctx {
    dd: DdManager,
    other: DdManager,
    n: i32,
    bdds: Vec<DdNode>,
    adds: Vec<DdNode>,
    zdds: Vec<DdNode>,
    foreign: Vec<DdNode>,
    dead: Vec<DdNode>,
    /// `epoch()` when the dead nodes were made.
    dead_epoch: (i32, u32),
    /// Set by the generator when the current step has C undefined behaviour.
    ub: bool,
    /// Name of the current op (for the report).
    op: &'static str,
    /// Set by ops whose result legitimately breaks invariants in C too (kept C defects).
    skip_check: bool,
    /// Set by a C-well-defined call after which later calls have C undefined
    /// behaviour (e.g. a group of variables that do not exist yet): every
    /// later step of this manager counts as `ub`.
    tainted: bool,
}

fn sink() -> Box<dyn std::io::Write> {
    Box::new(std::io::sink())
}

impl Ctx {
    fn new(rng: &mut Rng) -> Ctx {
        let n = 2 + rng.below(5) as i32;
        let nz = rng.below(2 * n as usize + 1) as u32;
        let slots = [1u32, 16, 256][rng.below(3)];
        let cache = [1u32, 64, 1024][rng.below(3)];
        let mut dd = DdManager::init(n as u32, nz, slots, cache, 0).expect("init");
        dd.set_stdout(sink());
        dd.set_stderr(sink());
        let mut other = DdManager::init(n as u32 + 3, 0, 16, 64, 0).expect("init");
        other.set_stdout(sink());
        other.set_stderr(sink());
        let mut foreign = Vec::new();
        for i in 0..(n + 3) {
            let v = other.bdd_ith_var(i).unwrap();
            let w = other.bdd_ith_var((i + 1) % (n + 3)).unwrap();
            let f = other.bdd_and(v, w.not()).unwrap();
            other.ref_(f);
            foreign.push(f);
            foreign.push(v);
        }
        let mut c = Ctx { dd, other, n, bdds: vec![], adds: vec![], zdds: vec![], foreign, dead: vec![], ub: false, op: "", skip_check: false, tainted: false, dead_epoch: (0, 0) };
        // A few valid functions in each pool.
        for i in 0..n {
            let v = c.dd.bdd_ith_var(i).unwrap();
            c.dd.ref_(v);
            c.bdds.push(v);
            let a = c.dd.add_ith_var(i).unwrap();
            c.dd.ref_(a);
            c.adds.push(a);
        }
        for _ in 0..4 {
            let f = c.pick_valid_bdd(rng);
            let g = c.pick_valid_bdd(rng);
            if let Some(h) = c.dd.bdd_xor(f, g.not_cond(rng.below(2) == 0)) {
                c.dd.ref_(h);
                c.bdds.push(h);
            }
        }
        let one = c.dd.read_one();
        c.dd.ref_(one);
        c.bdds.push(one);
        for i in 0..nz as i32 {
            let z = c.dd.zdd_ith_var(i).unwrap();
            c.dd.ref_(z);
            c.zdds.push(z);
        }
        if nz == 0 {
            let z = c.dd.read_zdd_one(0).unwrap();
            c.dd.ref_(z);
            c.zdds.push(z);
        }
        // Dead nodes: built, referenced and released.
        for _ in 0..2 {
            let f = c.pick_valid_bdd(rng);
            let g = c.pick_valid_bdd(rng);
            if let Some(h) = c.dd.bdd_and(f, g.not()) {
                c.dd.ref_(h);
                c.dd.recursive_deref(h);
                if !c.bdds.contains(&h) && !c.bdds.contains(&h.not()) && c.dd.node_ref_count(h) == 0 {
                    c.dead.push(h);
                }
            }
        }
        c.dead_epoch = c.epoch();
        c
    }

    fn pick_valid_bdd(&self, rng: &mut Rng) -> DdNode {
        let f = self.bdds[rng.below(self.bdds.len())];
        f.not_cond(rng.below(2) == 0)
    }

    /// The next call has undefined behaviour in C: the core specification does not apply either.
    fn mark_ub(&mut self) {
        self.ub = true;
        self.dd.fault_spec_off();
    }

    /// A BDD argument: mostly valid, sometimes hostile (then `ub`).
    fn bdd(&mut self, rng: &mut Rng) -> DdNode {
        if rng.below(100) < 92 {
            return self.pick_valid_bdd(rng);
        }
        // ADD and ZDD nodes are not passed as BDDs: the BDD recursions stop
        // only at the BDD constants and loop forever past an ADD constant
        // (C crashes too; a Rust stack overflow cannot be caught).
        self.hostile(rng)
    }

    fn add(&mut self, rng: &mut Rng) -> DdNode {
        if rng.below(100) < 92 {
            return self.adds[rng.below(self.adds.len())];
        }
        if rng.below(3) == 0 {
            self.mark_ub();
            return self.pick_valid_bdd(rng).not();
        }
        self.hostile(rng)
    }

    fn zdd(&mut self, rng: &mut Rng) -> DdNode {
        if rng.below(100) < 92 {
            return self.zdds[rng.below(self.zdds.len())];
        }
        if rng.below(3) == 0 {
            self.mark_ub();
            return self.pick_valid_bdd(rng);
        }
        self.hostile(rng)
    }

    /// A handle that is not a live node of this manager (C: a pointer into
    /// another manager, a freed node, or garbage): always `ub`.
    ///
    /// Handles are chosen so that they cannot lead to unbounded recursion:
    /// a handle whose slot in this manager is a *freed* node reads `NULL`
    /// children (the sentinel, whose children are `NULL` again), and the
    /// recursive procedures then recurse until the stack overflows, which
    /// aborts the process in Rust (and crashes C). So foreign handles are used
    /// only when their slot is out of range or holds a live node here, dead
    /// handles only while no garbage collection or reordering has run, and
    /// garbage handles point past the arena (an index panic).
    fn hostile(&mut self, rng: &mut Rng) -> DdNode {
        self.mark_ub();
        let kind = rng.below(3);
        if kind == 1 {
            // A dead node freed by a collection or reordering inside the call
            // would make the recursions loop forever (stack overflow) or
            // hang: neither may run while it is in use. (The manager is
            // dropped after this step anyway.)
            self.dd.disable_garbage_collection();
            self.dd.autodyn_disable();
        }
        if std::env::var("CUDD_FUZZ_TRACE").is_ok() {
            eprintln!("  hostile handle (kind {kind}) in {}", self.op);
        }
        match kind {
            0 => {
                let h = self.foreign[rng.below(self.foreign.len())];
                let dd = &self.dd;
                // Only handles past this manager's arena (an index panic): a
                // slot of this arena may be a freed node, on which the
                // recursions loop forever (a stack overflow, not catchable).
                let outside = catch_unwind(AssertUnwindSafe(|| dd.node_ref_count(h))).is_err();
                if outside {
                    return h;
                }
            }
            1 if !self.dead.is_empty() && self.dead_epoch == self.epoch() => {
                return self.dead[rng.below(self.dead.len())];
            }
            _ => {}
        }
        // Index in [2^27, 2^28): past any arena these small managers reach.
        DdNode::from_raw((((1u32 << 27) + rng.below(1 << 27) as u32) << 4) | rng.below(2) as u32)
    }

    /// Garbage collections and reorderings so far (dead nodes may be freed by either).
    fn epoch(&self) -> (i32, u32) {
        (self.dd.read_garbage_collections(), self.dd.read_reorderings())
    }

    /// A variable index or level: valid, or hostile (out of range, negative,
    /// extreme). Hostile values are *not* `ub` by themselves: the op decides.
    fn index(&self, rng: &mut Rng) -> (i32, bool) {
        let n = self.dd.read_size().max(1);
        if rng.below(100) < 60 {
            return (rng.below(n as usize) as i32, false);
        }
        let v = match rng.below(9) {
            0 => -1,
            1 => n,
            2 => n + 1 + rng.below(4) as i32,
            3 => i32::MIN,
            4 => i32::MAX,
            5 => CUDD_MAXINDEX as i32,
            6 => (CUDD_MAXINDEX - 1) as i32,
            7 => -(rng.below(1000) as i32) - 2,
            _ => 1 << 20,
        };
        (v, true)
    }

    /// An index that is safe for functions that *create* variables up to the
    /// index (C and Rust would allocate that many variables).
    fn create_index(&self, rng: &mut Rng) -> (i32, bool) {
        let (v, h) = self.index(rng);
        if v == 1 << 20 {
            (self.n + 30, true)
        } else {
            (v, h)
        }
    }

    fn size(&self, rng: &mut Rng) -> i32 {
        match rng.below(8) {
            0 => 0,
            1 => -1,
            2 => i32::MIN,
            3 => i32::MAX,
            4 => self.dd.read_size(),
            _ => rng.below(2 * self.dd.read_size() as usize + 2) as i32,
        }
    }

    fn limit(&self, rng: &mut Rng) -> u32 {
        match rng.below(5) {
            0 => 0,
            1 => u32::MAX,
            2 => 1,
            _ => rng.below(100) as u32,
        }
    }

    /// A permutation of `0..size`, possibly of the wrong length, with
    /// duplicates or with out-of-range entries. Returns (perm, well_formed).
    fn perm(&self, rng: &mut Rng, size: i32) -> (Vec<i32>, bool) {
        let mut p: Vec<i32> = (0..size).collect();
        for i in (1..p.len()).rev() {
            let j = rng.below(i + 1);
            p.swap(i, j);
        }
        if rng.below(100) < 50 {
            return (p, true);
        }
        match rng.below(5) {
            0 => {
                p.pop();
            }
            // C reads only the first `size` entries: extra ones are harmless.
            1 => {
                p.push(size);
                return (p, true);
            }
            2 if p.len() >= 2 => {
                let k = p.len() - 1;
                p[0] = p[k];
            }
            3 if !p.is_empty() => {
                let k = rng.below(p.len());
                // Not `size`: vars[size] is a spare slot of the table (C
                // reads garbage, the port the NULL sentinel, on which the
                // recursions loop forever: a stack overflow).
                // `size + 1000`, not more: ADD permutations create the
                // variables up to the entry (C-defined), and a million
                // variables make the next reordering allocate a 62 GB
                // interaction matrix.
                p[k] = [-1, size + 1000, i32::MAX, i32::MIN][rng.below(4)];
            }
            _ => p.clear(),
        }
        (p, false)
    }

    fn keep(&mut self, r: Option<DdNode>) {
        if let Some(f) = r {
            self.dd.ref_(f);
            self.bdds.push(f);
        }
    }
    fn keep_add(&mut self, r: Option<DdNode>) {
        if let Some(f) = r {
            self.dd.ref_(f);
            self.adds.push(f);
        }
    }
    fn keep_zdd(&mut self, r: Option<DdNode>) {
        if let Some(f) = r {
            self.dd.ref_(f);
            self.zdds.push(f);
        }
    }

    /// Projection functions (as used for x/y/z vectors), possibly hostile.
    fn var_vec(&mut self, rng: &mut Rng, len: usize) -> Vec<DdNode> {
        (0..len)
            .map(|_| {
                if rng.below(100) < 95 {
                    let i = rng.below(self.n as usize) as i32;
                    self.dd.bdd_ith_var(i).unwrap()
                } else {
                    self.bdd(rng)
                }
            })
            .collect()
    }
    /// Whether the first `k` entries of `v` can be read with C's `v[i]->index`:
    /// a complemented handle is a misaligned pointer in C and a constant has
    /// index CUDD_CONST_INDEX (out of bounds of perm/map/string).
    fn index_ok(&self, v: &[DdNode], k: i32) -> bool {
        v[..(k.max(0) as usize).min(v.len())].iter().all(|&x| !x.is_complement() && self.dd.is_constant(x) == 0)
    }
    /// Whether the first `k` entries of `v` are 0-1 ADDs, as the condition
    /// of `Cudd_addIte` must be: on another constant C's cuddAddIteRecur
    /// takes `cuddT` of the constant (cuddAddIte.c:484, the value read as a
    /// pointer).
    fn zero_one_adds(&self, v: &[DdNode], k: i32) -> bool {
        let mut seen = std::collections::HashSet::new();
        let mut stack: Vec<DdNode> = v[..(k.max(0) as usize).min(v.len())].to_vec();
        while let Some(f) = stack.pop() {
            if f.is_complement() {
                return false;
            }
            if !seen.insert(f) {
                continue;
            }
            if self.dd.is_constant(f) != 0 {
                if f != self.dd.read_one() && f != self.dd.read_zero() {
                    return false;
                }
            } else {
                stack.push(self.dd.t(f));
                stack.push(self.dd.e(f));
            }
        }
        true
    }
    fn add_var_vec(&mut self, rng: &mut Rng, len: usize) -> Vec<DdNode> {
        (0..len)
            .map(|_| {
                if rng.below(100) < 95 {
                    let i = rng.below(self.n as usize) as i32;
                    self.dd.add_ith_var(i).unwrap()
                } else {
                    self.add(rng)
                }
            })
            .collect()
    }
    fn cube(&mut self, rng: &mut Rng) -> DdNode {
        let n = self.n as usize;
        let vars: Vec<DdNode> = (0..1 + rng.below(n)).map(|_| self.dd.bdd_ith_var(rng.below(n) as i32).unwrap()).collect();
        // May fail like any construction (limits, time limit): then the
        // first variable, a cube of one literal.
        let c = self.dd.bdd_compute_cube(&vars, None, vars.len() as i32).unwrap_or(vars[0]);
        self.dd.ref_(c);
        self.bdds.push(c);
        c
    }
}

fn hook_panic(_dd: &mut DdManager, _s: &str, _d: usize) -> i32 {
    panic!("fuzz: hook panics");
}
/// Re-enters the manager from a hook.
fn hook_reenter(dd: &mut DdManager, _s: &str, _d: usize) -> i32 {
    // Re-entrant use of the manager from a hook: build a node.
    let x = dd.bdd_ith_var(0).unwrap();
    let y = dd.bdd_ith_var(1).unwrap();
    if let Some(f) = dd.bdd_and(x, y) {
        dd.ref_(f);
        dd.recursive_deref(f);
    }
    1
}
fn hook_fail(_dd: &mut DdManager, _s: &str, _d: usize) -> i32 {
    0
}

const HOOKS: [CuddHookType; 4] =
    [CuddHookType::PreGcHook, CuddHookType::PostGcHook, CuddHookType::PreReorderingHook, CuddHookType::PostReorderingHook];

/// Marks the step as C undefined behaviour when `cond` holds.
macro_rules! ub_if {
    ($c:expr, $cond:expr) => {
        if $cond {
            $c.mark_ub();
        }
    };
}

/// Annealing and genetic reordering never end on a range of one variable
/// (C retries for a second distinct position), which C reaches through a
/// group tree whose leaf group only partly exists.
fn spins_on_one_variable(c: &Ctx, m: CuddReorderingType) -> bool {
    matches!(m, CuddReorderingType::Annealing | CuddReorderingType::Genetic) && c.dd.read_tree().is_some()
}

/// Counts above this would make Rust (and C) allocate gigabytes before the
/// out-of-bounds access that C has anyway: such UB calls are not run (an
/// allocation failure aborts the process; it cannot be caught).
const HUGE: i32 = 1 << 20;

/// One random step. Sets `c.op` to its name and `c.ub` when C has undefined
/// behaviour on the generated arguments (the comment on each arm says why).
fn step(c: &mut Ctx, rng: &mut Rng) {
    let n = c.n;
    let size = c.dd.read_size();
    match rng.below(65) {
        0 => {
            c.op = "bdd_ith_var";
            // C: `(unsigned) i >= CUDD_MAXINDEX - 1` -> NULL; otherwise creates
            // variables up to i (create_index keeps that small).
            let (i, _) = c.create_index(rng);
            let r = c.dd.bdd_ith_var(i);
            c.keep(r);
        }
        1 => {
            c.op = "add_ith_var";
            let (i, _) = c.create_index(rng);
            let r = c.dd.add_ith_var(i);
            c.keep_add(r);
        }
        2 => {
            c.op = "zdd_ith_var";
            let (i, _) = c.create_index(rng);
            let r = c.dd.zdd_ith_var(i);
            c.keep_zdd(r);
        }
        3 => {
            c.op = "new_var_at_level";
            // C: level >= size -> Cudd_bddIthVar(level) (checked); a negative
            // level reaches cuddInsertSubtables, which indexes subtables[level].
            let (l, _) = c.create_index(rng);
            ub_if!(c, l < 0);
            if rng.below(2) == 0 {
                let r = c.dd.bdd_new_var_at_level(l);
                c.keep(r);
            } else {
                let r = c.dd.add_new_var_at_level(l);
                c.keep_add(r);
            }
        }
        4 => {
            c.op = "read_perm/inv_perm/vars/zdd_one";
            // All range-checked in C.
            let (i, _) = c.index(rng);
            let _ = (c.dd.read_perm(i), c.dd.read_inv_perm(i), c.dd.read_perm_zdd(i), c.dd.read_inv_perm_zdd(i), c.dd.read_vars(i));
            let _ = c.dd.read_zdd_one(i);
        }
        5 => {
            c.op = "bdd_and/ite/xor(_limit)";
            let f = c.bdd(rng);
            let g = c.bdd(rng);
            let h = c.bdd(rng);
            let r = match rng.below(5) {
                0 => c.dd.bdd_and(f, g),
                1 => c.dd.bdd_ite(f, g, h),
                2 => c.dd.bdd_xor(f, g),
                3 => {
                    let l = c.limit(rng);
                    c.dd.bdd_and_limit(f, g, l)
                }
                _ => {
                    let l = c.limit(rng);
                    c.dd.bdd_ite_limit(f, g, h, l)
                }
            };
            c.keep(r);
        }
        6 => {
            c.op = "bdd_compose";
            // C: `v < 0 || v >= dd->size` -> NULL.
            let (v, _) = c.index(rng);
            let f = c.bdd(rng);
            let g = c.bdd(rng);
            let r = c.dd.bdd_compose(f, g, v);
            c.keep(r);
        }
        7 => {
            c.op = "add_compose";
            let (v, _) = c.index(rng);
            let f = c.add(rng);
            let g = c.add(rng);
            // "g must be a 0-1 ADD" (Cudd_addCompose): cuddAddComposeRecur
            // calls cuddAddIteRecur(g, f1, f0), see zero_one_adds.
            ub_if!(c, !c.ub && !c.zero_one_adds(&[g], 1));
            let r = c.dd.add_compose(f, g, v);
            c.keep_add(r);
        }
        8 => {
            c.op = "bdd_permute";
            // C reads permut[index] for the support of f: short arrays and bad
            // entries read or index out of bounds.
            let (p, ok) = c.perm(rng, size);
            ub_if!(c, !ok);
            let f = c.bdd(rng);
            let r = c.dd.bdd_permute(f, &p);
            c.keep(r);
        }
        9 => {
            c.op = "add_permute";
            let (p, ok) = c.perm(rng, size);
            ub_if!(c, !ok);
            let f = c.add(rng);
            let r = c.dd.add_permute(f, &p);
            c.keep_add(r);
        }
        10 => {
            c.op = "shuffle_heap";
            // C: reads permutation[i] for i < size and writes perm[permutation[i]];
            // a duplicate leaves perm entries uninitialized. No validation.
            let (p, ok) = c.perm(rng, size);
            ub_if!(c, !ok);
            // C defect: once the time limit has expired, cuddGarbageCollect
            // returns at once and the reordering swaps subtables that still
            // hold dead nodes (a DD_DEBUG assertion of cuddSwapInPlace).
            ub_if!(c, c.dd.read_time_limit() != u64::MAX);
            let _ = c.dd.shuffle_heap(&p);
        }
        11 => {
            c.op = "zdd_shuffle_heap";
            let (p, ok) = c.perm(rng, c.dd.read_zdd_size());
            ub_if!(c, !ok);
            // C defect (see shuffle_heap).
            ub_if!(c, c.dd.read_time_limit() != u64::MAX);
            let _ = c.dd.zdd_shuffle_heap(&p);
        }
        12 => {
            c.op = "reduce_heap";
            let m = CuddReorderingType::from_i32(rng.below(22) as i32).unwrap();
            let minsize = c.size(rng);
            // C defect (see shuffle_heap).
            ub_if!(c, c.dd.read_time_limit() != u64::MAX);
            // C defect, not run: with a group tree a leaf group that only
            // partly exists is clamped to one variable (ddFindNodeHiLo), and
            // annealing / genetic then retry forever for a second distinct
            // position (cuddAnneal.c:173 `while (x == y)`, cuddGenetic.c:776
            // `while (cut1 == cut2)`); the port does the same.
            if spins_on_one_variable(c, m) {
                return;
            }
            let _ = c.dd.reduce_heap(m, minsize);
        }
        13 => {
            c.op = "zdd_reduce_heap";
            let m = CuddReorderingType::from_i32(rng.below(22) as i32).unwrap();
            let minsize = c.size(rng);
            // C defect (see shuffle_heap).
            ub_if!(c, c.dd.read_time_limit() != u64::MAX);
            let _ = c.dd.zdd_reduce_heap(m, minsize);
        }
        14 => {
            c.op = "bdd_vector_compose";
            // C reads vector[i] for i < dd->size.
            let len = rng.below(2 * n as usize + 1);
            let v: Vec<DdNode> = (0..len).map(|_| c.bdd(rng)).collect();
            ub_if!(c, (len as i32) < size);
            let f = c.bdd(rng);
            let r = c.dd.bdd_vector_compose(f, &v);
            c.keep(r);
        }
        15 => {
            c.op = "bdd/add_swap_variables";
            // C: `for (i = 0; i < n; i++)` reads x[i], y[i]: n > len is out of
            // bounds; n <= 0 is the identity (well-defined).
            let k = c.size(rng);
            let lx = rng.below(n as usize + 2);
            let x = c.var_vec(rng, lx);
            let ly = rng.below(n as usize + 2);
            let y = c.var_vec(rng, ly);
            ub_if!(c, k > 0 && (k as usize > lx || k as usize > ly));
            ub_if!(c, !c.index_ok(&x, k) || !c.index_ok(&y, k));
            if rng.below(2) == 0 {
                let f = c.bdd(rng);
                let r = c.dd.bdd_swap_variables(f, &x, &y, k);
                c.keep(r);
            } else {
                let ax = c.add_var_vec(rng, lx);
                let ay = c.add_var_vec(rng, ly);
                ub_if!(c, !c.index_ok(&ax, k) || !c.index_ok(&ay, k));
                let f = c.add(rng);
                let r = c.dd.add_swap_variables(f, &ax, &ay, k);
                c.keep_add(r);
            }
        }
        16 => {
            c.op = "set_var_map/bdd_var_map";
            let k = c.size(rng);
            let lx = rng.below(n as usize + 2);
            let x = c.var_vec(rng, lx);
            let y = c.var_vec(rng, lx);
            ub_if!(c, k > 0 && k as usize > lx);
            ub_if!(c, !c.index_ok(&x, k) || !c.index_ok(&y, k));
            let _ = c.dd.set_var_map(&x, &y, k);
            let f = c.bdd(rng);
            let r = c.dd.bdd_var_map(f);
            c.keep(r);
        }
        17 => {
            c.op = "make_tree_node";
            // C accepts groups of variables that do not exist yet (position =
            // index), but later reorderings and Cudd_zddVarsFromBddVars read
            // perm/permZ at those indices: the manager is tainted.
            let (low, h1) = c.index(rng);
            let sz = c.size(rng);
            let t = [0u32, 4, 8, 12, u32::MAX][rng.below(5)];
            if h1 || sz < 0 || low as i64 + sz as i64 > size as i64 {
                c.tainted = true;
                c.dd.fault_spec_off();
            }
            // With a huge group, the next tree sifting allocates a perm entry
            // per index up to it (an allocation abort): the manager is
            // dropped right away.
            ub_if!(c, h1 && (low < 0 || low > HUGE) || sz < 0 || sz > HUGE);
            let _ = c.dd.make_tree_node(low as u32, sz as u32, t);
        }
        18 => {
            c.op = "make_zdd_tree_node";
            let (low, h1) = c.index(rng);
            let sz = c.size(rng);
            if h1 || sz < 0 || low as i64 + sz as i64 > c.dd.read_zdd_size() as i64 {
                c.tainted = true;
                c.dd.fault_spec_off();
            }
            ub_if!(c, h1 && (low < 0 || low > HUGE) || sz < 0 || sz > HUGE);
            let _ = c.dd.make_zdd_tree_node(low as u32, sz as u32, 0);
        }
        19 => {
            c.op = "cube_array_to_bdd";
            // C reads array[i] for i < dd->size; entries other than 0/1 are
            // don't cares.
            let len = rng.below(2 * n as usize + 1);
            let arr: Vec<i32> = (0..len).map(|_| [0, 1, 2, -1, 7][rng.below(5)]).collect();
            ub_if!(c, (len as i32) < size);
            let r = c.dd.cube_array_to_bdd(&arr);
            c.keep(r);
        }
        20 => {
            c.op = "indices_to_cube";
            // C: Cudd_bddIthVar(array[i]) (checked; creates missing variables).
            let len = rng.below(n as usize + 2);
            let arr: Vec<i32> = (0..len).map(|_| c.create_index(rng).0).collect();
            let r = c.dd.indices_to_cube(&arr);
            c.keep(r);
        }
        21 => {
            c.op = "bdd/add_compute_cube";
            // C: `for (i = n - 1; i >= 0; i--)` reads vars[i] and phase[i]:
            // n > len is out of bounds, n == INT_MIN overflows; n <= 0 gives one.
            let k = c.size(rng);
            let len = rng.below(n as usize + 2);
            let vars = c.var_vec(rng, len);
            let phase: Option<Vec<i32>> = if rng.below(2) == 0 { Some((0..rng.below(len + 2)).map(|_| rng.below(2) as i32).collect()) } else { None };
            ub_if!(c, k == i32::MIN || (k > 0 && (k as usize > len || phase.as_ref().is_some_and(|p| (k as usize) > p.len()))));
            if rng.below(2) == 0 {
                let r = c.dd.bdd_compute_cube(&vars, phase.as_deref(), k);
                c.keep(r);
            } else {
                let av = c.add_var_vec(rng, len);
                // Cudd_addIte(dd, vars[i], ..).
                ub_if!(c, !c.ub && !c.zero_one_adds(&av, k));
                let r = c.dd.add_compute_cube(&av, phase.as_deref(), k);
                c.keep_add(r);
            }
        }
        22 => {
            c.op = "eval";
            // C reads inputs[index] for each variable on the path.
            let len = rng.below(n as usize + 3);
            let inputs: Vec<i32> = (0..len).map(|_| [0, 1, 2, -1][rng.below(4)]).collect();
            ub_if!(c, (len as i32) < size);
            let f = c.bdd(rng);
            let _ = c.dd.eval(f, &inputs);
        }
        23 => {
            c.op = "count_minterm/density/dag_size/support";
            // C: pow(2, nvars + DBL_MIN_EXP): INT_MIN overflows.
            let f = c.bdd(rng);
            let nv = c.size(rng);
            ub_if!(c, nv == i32::MIN);
            let _ = c.dd.count_minterm(f, nv);
            let _ = c.dd.density(f, nv);
            let _ = c.dd.dag_size(f);
            let _ = c.dd.support_indices(f);
            let _ = c.dd.count_leaves(f);
        }
        24 => {
            c.op = "apa/epd/ldbl_count_minterm";
            // C Cudd_ApaCountMinterm: nvars < 0 gives 0 digits and
            // Cudd_ApaSetToLiteral writes number[-1]; INT_MAX overflows nvars+1.
            // Huge nvars allocates nvars/32 digits.
            let f = c.bdd(rng);
            let nv = c.size(rng);
            if nv > HUGE {
                return;
            }
            let apa_ub = c.ub || nv < 0;
            let saved = c.ub;
            c.ub = apa_ub;
            let _ = c.dd.apa_count_minterm(f, nv);
            c.ub = saved || nv == i32::MIN;
            let _ = c.dd.epd_count_minterm(f, nv);
            let _ = c.dd.ldbl_count_minterm(f, nv);
            c.ub = c.ub || apa_ub;
        }
        25 => {
            c.op = "bdd_pick_one_cube";
            // C writes string[i] for i < dd->size.
            let f = c.bdd(rng);
            let len = rng.below(n as usize + 2);
            let mut s = vec![0i8; len];
            ub_if!(c, (len as i32) < size);
            let _ = c.dd.bdd_pick_one_cube(f, &mut s);
        }
        26 => {
            c.op = "bdd_pick_one_minterm";
            // C: ALLOC(int, n): n < 0 fails and the default MMoutOfMemory
            // handler exits the process; n > len reads vars out of bounds.
            let f = c.bdd(rng);
            let k = c.size(rng);
            let len = rng.below(n as usize + 2);
            let vars = c.var_vec(rng, len);
            ub_if!(c, k < 0 || k as usize > len || !c.index_ok(&vars, k));
            if k > HUGE {
                return;
            }
            let r = c.dd.bdd_pick_one_minterm(f, &vars, k);
            c.keep(r);
        }
        27 => {
            c.op = "bdd_pick_arbitrary_minterms";
            // C: ALLOC(char *, k) and ALLOC(int, n) (negative: exit), vars[i]
            // for i < n; Cudd_CountMinterm(f, n) (INT_MIN overflows).
            let f = c.bdd(rng);
            let k = c.size(rng);
            let len = rng.below(n as usize + 2);
            let vars = c.var_vec(rng, len);
            let m = [0, 1, 3, -1, i32::MIN, 100][rng.below(6)];
            ub_if!(c, k < 0 || m < 0 || k as usize > len || !c.index_ok(&vars, k));
            if k > HUGE {
                return;
            }
            // The variables must be distinct and cover the support of f:
            // otherwise C's count of minterms over them overstates the
            // distinct minterms, and the loop that draws m distinct ones
            // never ends (C hangs too). Not run.
            if !c.ub {
                let idx: Vec<u32> = vars[..k as usize].iter().map(|&v| c.dd.node_read_index(v)).collect();
                let distinct = idx.iter().enumerate().all(|(i, v)| !idx[..i].contains(v));
                let covers = c.dd.support_indices(f).iter().all(|&s| idx.contains(&(s as u32)));
                if !(distinct && covers) {
                    c.mark_ub();
                    return;
                }
            } else {
                return;
            }
            if let Some(v) = c.dd.bdd_pick_arbitrary_minterms(f, &vars, k, m) {
                for x in v {
                    c.keep(Some(x));
                }
            }
        }
        28 => {
            c.op = "split_set";
            // C requires xVars to contain the support of S and m to be a
            // number of minterms (an integer in [0, 2^n]); otherwise
            // mintermsFromUniverse reads vars out of bounds or recurses without
            // end (a stack overflow in C and in Rust, which cannot be caught:
            // those calls are not run).
            let f = c.bdd(rng);
            let full = rng.below(2) == 0;
            let vars: Vec<DdNode> = if full { (0..size).map(|i| c.dd.bdd_ith_var(i).unwrap()).collect() } else { let l = rng.below(n as usize + 2);
                c.var_vec(rng, l)
            };
            let k = if full && rng.below(3) > 0 { vars.len() as i32 } else { c.size(rng) };
            let m = [0.0, 1.0, 3.0, -1.0, f64::NAN, 1e300, 2.5][rng.below(7)];
            ub_if!(c, !full || k != vars.len() as i32);
            if m.is_nan() || m < 0.0 || m.fract() != 0.0 || (c.ub && m <= 2f64.powi(k)) {
                return;
            }
            // C also requires m <= the number of minterms of S (C has no
            // check: m larger recurses without end and C crashes, probe
            // c/split.c). Not run either.
            let zero = c.dd.read_logic_zero();
            if m != 0.0 && f != zero && m <= 2f64.powi(k) && m > c.dd.count_minterm(f, k) {
                c.mark_ub();
                return;
            }
            let r = c.dd.split_set(f, &vars, k, m);
            c.keep(r);
        }
        29 => {
            c.op = "xgty/xeqy/dxy/inequality/disequality";
            // C Cudd_Xgty & co. start with x[N-1]: N <= 0 or N > len is out of
            // bounds. Cudd_Inequality/Disequality check N < 0 (-> NULL) after
            // computing `1 << (N-1)` (INT_MIN overflows).
            let k = c.size(rng);
            let lx = rng.below(n as usize + 2);
            let x = c.var_vec(rng, lx);
            let y = c.var_vec(rng, lx);
            let z = c.var_vec(rng, lx);
            let which = rng.below(6);
            ub_if!(c, (k > 0 && k as usize > lx) || (which < 4 && k <= 0) || k == i32::MIN);
            let r = match which {
                0 => c.dd.xgty(k, &z, &x, &y),
                1 => c.dd.xeqy(k, &x, &y),
                2 => c.dd.dxygtdxz(k, &x, &y, &z),
                3 => c.dd.dxygtdyz(k, &x, &y, &z),
                4 => {
                    let cc = [0, 1, -1, i32::MAX, i32::MIN][rng.below(5)];
                    ub_if!(c, k > 30);
                    c.dd.inequality(k, cc, &x, &y)
                }
                _ => {
                    let cc = [0, 1, -1, i32::MAX, i32::MIN][rng.below(5)];
                    ub_if!(c, k > 30);
                    c.dd.disequality(k, cc, &x, &y)
                }
            };
            c.keep(r);
        }
        30 => {
            c.op = "bdd_interval";
            // C: `for (i = N-1; i >= 0; i--)` reads x[i].
            let k = c.size(rng);
            let lx = rng.below(n as usize + 2);
            let x = c.var_vec(rng, lx);
            ub_if!(c, k == i32::MIN || (k > 0 && k as usize > lx));
            let lo = c.limit(rng);
            let hi = c.limit(rng);
            let r = c.dd.bdd_interval(k, &x, lo, hi);
            c.keep(r);
        }
        31 => {
            c.op = "add_xeqy/hamming/walsh";
            // C Cudd_addXeqy reads x[N-1] first; addWalshInt reads y[n-1]
            // unless n == 0; Cudd_addHamming loops i < nVars.
            let k = c.size(rng);
            let lx = rng.below(n as usize + 2);
            let x = c.add_var_vec(rng, lx);
            let y = c.add_var_vec(rng, lx);
            let which = rng.below(3);
            ub_if!(c, (k > 0 && k as usize > lx) || (which == 0 && k <= 0) || (which == 2 && k < 0));
            // (Hostile handles are ub already and are not walked.)
            ub_if!(c, which != 1 && !c.ub && !(c.zero_one_adds(&x, k) && c.zero_one_adds(&y, k)));
            let (bx, by) = (c.var_vec(rng, lx), c.var_vec(rng, lx));
            let r = match which {
                0 => c.dd.add_xeqy(k, &x, &y),
                // Cudd_addHamming takes BDD variables (Cudd_bddIte(x[i], ..)).
                1 => c.dd.add_hamming(&bx, &by, k),
                _ => c.dd.add_walsh(&x, &y, k),
            };
            c.keep_add(r);
        }
        32 => {
            c.op = "add_residue";
            // A huge modulus makes C allocate two arrays of m pointers and m
            // constants; n < 1 && m < 2 -> NULL; negative m: ALLOC fails.
            let k = [0, 1, 2, 3, -1, i32::MIN, 33, 40][rng.below(8)];
            let m = [0, 1, 2, 3, -1, i32::MIN, 7, i32::MAX][rng.below(8)];
            let opt = rng.below(4) as i32;
            let top = c.index(rng).0;
            if top > c.n + 30 || k > 32 || m > 1000 {
                return;
            }
            // Past the sanity check (n < 1 && m < 2 -> NULL): m < 0 makes
            // ALLOC fail (the default handler exits), m == 0 divides by zero,
            // variable indices top..top+n must not be negative, and n < 0
            // returns an entry of the uninitialized layer array[(n-1) & 1]
            // (C crashes, probe c/resid.c).
            if !(k < 1 && m < 2) {
                ub_if!(c, m <= 0 || (k >= 1 && (top < 0 || top.checked_add(k).is_none())) || k < 0);
            }
            let r = c.dd.add_residue(k, m, opt, top);
            c.keep_add(r);
        }
        33 => {
            c.op = "add_ith_bit";
            let f = c.add(rng);
            let bit = [0, 1, 31, 32, 63, -1, i32::MAX, i32::MIN][rng.below(8)];
            if rng.below(2) == 0 {
                let r = c.dd.add_ith_bit(f, bit);
                c.keep_add(r);
            } else {
                let r = c.dd.add_bdd_ith_bit(f, bit);
                c.keep(r);
            }
        }
        34 => {
            c.op = "add_round_off";
            let f = c.add(rng);
            let k = [0, 1, 5, -1, 400, i32::MAX, i32::MIN][rng.below(7)];
            let r = c.dd.add_round_off(f, k);
            c.keep_add(r);
        }
        35 => {
            c.op = "bdd_clipping_and";
            let f = c.bdd(rng);
            let g = c.bdd(rng);
            let d = [0, 1, -1, i32::MAX, i32::MIN][rng.below(5)];
            let dir = [0, 1, -1, 2][rng.below(4)];
            // C decrements the distance before recurring: INT_MIN overflows.
            ub_if!(c, d == i32::MIN);
            let r = c.dd.bdd_clipping_and(f, g, d, dir);
            c.keep(r);
        }
        36 => {
            c.op = "approx/subset";
            // cuddSubsetShortPaths: ALLOC(unsigned, numVars + 1) then indexes it
            // by path length: numVars < 0 (or INT_MAX, which overflows) is out
            // of bounds. The other approximations only use numVars in pow().
            let f = c.bdd(rng);
            let nv = c.size(rng);
            let th = c.size(rng);
            let q = [1.0, 0.0, -1.0, 1e300, f64::NAN][rng.below(5)];
            let which = rng.below(8);
            // Path lengths reach the support size: a smaller nonzero numVars
            // is out of bounds too.
            let support = c.dd.support_size(f);
            ub_if!(c, (which == 6 || which == 7) && (nv < 0 || nv == i32::MAX || (nv != 0 && nv < support)));
            let r = match which {
                0 => c.dd.under_approx(f, nv, th, rng.below(2) as i32, q),
                1 => c.dd.over_approx(f, nv, th, rng.below(2) as i32, q),
                2 => c.dd.remap_under_approx(f, nv, th, q),
                3 => c.dd.remap_over_approx(f, nv, th, q),
                4 => c.dd.subset_heavy_branch(f, nv, th),
                5 => c.dd.superset_heavy_branch(f, nv, th),
                6 => {
                    let hl = rng.below(2) as i32;
                    c.dd.subset_short_paths(f, nv, th, hl)
                }
                _ => c.dd.subset_compress(f, nv, th),
            };
            c.keep(r);
        }
        37 => {
            c.op = "vars_are_symmetric/is_var_essential/estimate_cofactor";
            // Cudd_VarsAreSymmetric: indices >= size are fine, negative ones
            // read vars[-k]. Cudd_bddIsVarEssential passes Cudd_bddIthVar's NULL
            // to Cudd_bddLeq. Cudd_EstimateCofactor(Simple) read perm[i].
            let f = c.bdd(rng);
            let (i, _) = c.create_index(rng);
            let (j, _) = c.create_index(rng);
            let ph = [0, 1, -1, 2][rng.below(4)];
            match rng.below(4) {
                0 => {
                    ub_if!(c, i < 0 || j < 0);
                    let _ = c.dd.vars_are_symmetric(f, i, j);
                }
                1 => {
                    ub_if!(c, i < 0 || i as u32 >= CUDD_MAXINDEX - 1);
                    let _ = c.dd.bdd_is_var_essential(f, i, ph);
                }
                2 => {
                    ub_if!(c, i < 0 || i >= c.dd.read_size());
                    let _ = c.dd.estimate_cofactor(f, i, ph);
                }
                _ => {
                    ub_if!(c, i < 0 || i >= c.dd.read_size());
                    let _ = c.dd.estimate_cofactor_simple(f, i);
                }
            }
        }
        38 => {
            c.op = "boolean_diff/decreasing/increasing";
            // Cudd_bddBooleanDiff: x >= size -> zero; negative reads vars[x].
            // Cudd_Decreasing/Increasing: assert(0 <= i && i < size) (abort).
            let f = c.bdd(rng);
            let (i, _) = c.index(rng);
            let r = match rng.below(3) {
                0 => {
                    ub_if!(c, i < 0);
                    c.dd.bdd_boolean_diff(f, i)
                }
                1 => {
                    ub_if!(c, i < 0 || i >= size);
                    c.dd.decreasing(f, i)
                }
                _ => {
                    ub_if!(c, i < 0 || i >= size);
                    c.dd.increasing(f, i)
                }
            };
            c.keep(r);
        }
        39 => {
            c.op = "bind/pi/ps/ns/pair/grouping";
            // All range-checked in C.
            let (i, _) = c.index(rng);
            let (j, _) = c.index(rng);
            let _ = c.dd.bdd_bind_var(i);
            let _ = c.dd.bdd_unbind_var(i);
            let _ = c.dd.bdd_var_is_bound(i);
            let _ = c.dd.bdd_set_pi_var(i);
            let _ = c.dd.bdd_set_ps_var(i);
            let _ = c.dd.bdd_set_ns_var(i);
            let _ = (c.dd.bdd_is_pi_var(i), c.dd.bdd_is_ps_var(i), c.dd.bdd_is_ns_var(i));
            // C checks `index` but not `pairIndex`; lazy sifting then reads
            // perm[pairIndex] (cuddGroup.c:1630): a bad pair taints the
            // manager.
            if c.dd.bdd_set_pair_index(i, j) == 1 && !(0..c.dd.read_size()).contains(&j) {
                c.tainted = true;
                c.dd.fault_spec_off();
            }
            let _ = c.dd.bdd_read_pair_index(i);
            let _ = c.dd.bdd_set_var_to_be_grouped(i);
            let _ = c.dd.bdd_set_var_hard_group(i);
            let _ = c.dd.bdd_reset_var_to_be_grouped(i);
            let _ = c.dd.bdd_is_var_to_be_grouped(i);
            let _ = c.dd.bdd_set_var_to_be_ungrouped(i);
            let _ = c.dd.bdd_is_var_to_be_ungrouped(i);
            let _ = c.dd.bdd_is_var_hard_group(i);
        }
        40 => {
            c.op = "read_linear";
            // C: assert(size == linearSize) (abort unless a linear sifting ran
            // since the last variable was added), then linear[x*rows + y]
            // without range check.
            let m = [CuddReorderingType::Linear, CuddReorderingType::LinearConverge][rng.below(2)];
            // C defect (see shuffle_heap): reordering after the time limit.
            ub_if!(c, c.dd.read_time_limit() != u64::MAX);
            let ok = c.dd.reduce_heap(m, 0) == 1;
            let (i, hi) = c.index(rng);
            let (j, hj) = c.index(rng);
            // With a group tree, tree sifting may skip every group (and the
            // linear matrix stays uninitialized); an expired time limit stops
            // reordering early: C asserts (cuddLinear.c:156).
            ub_if!(c, !ok || hi || hj || c.dd.read_tree().is_some() || c.dd.read_time_limit() != u64::MAX);
            let _ = c.dd.read_linear(i, j);
        }
        41 => {
            c.op = "symm_profile/zdd_symm_profile";
            // C loops over levels lower..=upper (BDD) or lower..upper (ZDD)
            // and reads subtables[i] without range check.
            let (lo, _) = c.index(rng);
            let (hi, _) = c.index(rng);
            // Past the last level, C (and the port) can follow a `next` cycle
            // that does not contain the start level: an endless loop. Those
            // calls are not run.
            if rng.below(2) == 0 {
                ub_if!(c, lo <= hi && (lo < 0 || hi >= size));
                if lo >= 0 && hi >= size {
                    return;
                }
                c.dd.symm_profile(lo, hi);
            } else {
                let zsize = c.dd.read_zdd_size();
                ub_if!(c, lo < hi && (lo < 0 || hi > zsize));
                if lo >= 0 && hi > zsize {
                    return;
                }
                c.dd.zdd_symm_profile(lo, hi);
            }
        }
        42 => {
            c.op = "zdd_union/subset/change/product/divide";
            // cuddZddSubset1/0/Change call cuddUniqueInterZdd(var): a negative
            // var reads permZ[var]; a huge one resizes the table to it.
            let p = c.zdd(rng);
            let q = c.zdd(rng);
            let (v, _) = c.create_index(rng);
            let which = rng.below(7);
            ub_if!(c, (1..4).contains(&which) && (v < 0 || v > c.n + 1000));
            // cuddZddGetCofactors3 (product, weak division) reads permZ of a
            // level as if it were an index: after a ZDD reordering C computes
            // wrong cofactors and corrupts the table (crash, probe c/zprod2.c).
            let zid = (0..c.dd.read_zdd_size()).all(|i| c.dd.read_perm_zdd(i) == i);
            ub_if!(c, (which == 4 || which == 6) && !zid);
            // The cover functions pair ZDD variables 2i and 2i+1: with an odd
            // number of ZDD variables cuddZddGetNegVarLevel reads
            // permZ[sizeZ] (also found by AUDITZ).
            ub_if!(c, (which == 4 || which == 6) && c.dd.read_zdd_size() % 2 == 1);
            // Division by the empty family: cuddZddDivide/WeakDiv take
            // v = g->index of the constant and read permZ[CUDD_CONST_INDEX].
            ub_if!(c, (which == 5 || which == 6) && q == c.dd.read_zero());
            let r = match which {
                0 => c.dd.zdd_union(p, q),
                1 => c.dd.zdd_subset1(p, v),
                2 => c.dd.zdd_subset0(p, v),
                3 => c.dd.zdd_change(p, v),
                4 => c.dd.zdd_product(p, q),
                5 => c.dd.zdd_divide(p, q),
                _ => c.dd.zdd_weak_div(p, q),
            };
            c.keep_zdd(r);
        }
        43 => {
            c.op = "zdd_count/print";
            let p = c.zdd(rng);
            let path = c.size(rng);
            ub_if!(c, path == i32::MIN);
            let _ = c.dd.zdd_count(p);
            let _ = c.dd.zdd_count_minterm(p, path);
            let _ = c.dd.zdd_dag_size(p);
            let _ = c.dd.zdd_print_minterm(p);
            let _ = c.dd.zdd_print_cover(p);
        }
        44 => {
            c.op = "zdd_vars_from_bdd_vars";
            // C: multiplicity < 1 -> CUDD_INVALID_ARG.
            let m = c.size(rng);
            if m > 4 {
                return;
            }
            // Without a BDD tree, addMultiplicityGroups walks a mask of
            // `size` entries over sizeZ / m ZDD variables: extra ZDD
            // variables write past it.
            ub_if!(c, m > 1 && c.dd.read_tree().is_none() && c.dd.read_zdd_size() > c.dd.read_size() * m);
            let _ = c.dd.zdd_vars_from_bdd_vars(m);
        }
        45 => {
            c.op = "print_debug/summary/minterm";
            // Cudd_PrintDebug: Cudd_CountMinterm(f, n) (INT_MIN overflows);
            // Cudd_PrintSummary: Cudd_ApaCountMinterm(f, n) (n < 0 or INT_MAX
            // out of bounds, see above).
            let f = c.bdd(rng);
            let k = c.size(rng);
            let pr = [0, 1, 2, 3, 4, -1, i32::MAX][rng.below(7)];
            let which = rng.below(3);
            ub_if!(c, (which == 0 && k == i32::MIN) || (which == 1 && (k < 0 || k == i32::MAX)));
            match which {
                0 => {
                    let _ = c.dd.print_debug(Some(f), k, pr);
                }
                1 => {
                    if k > HUGE {
                        return;
                    }
                    let _ = c.dd.print_summary(Some(f), k, pr);
                }
                _ => {
                    let _ = c.dd.print_minterm(f);
                }
            }
        }
        46 => {
            c.op = "zdd_cover_path_to_string";
            // C: odd sizeZ -> NULL; then reads path[i] for i < sizeZ.
            let len = rng.below(2 * n as usize + 3);
            let path: Vec<i32> = (0..len).map(|_| [0, 1, 2, 3, -1][rng.below(5)]).collect();
            let sz = c.dd.read_zdd_size();
            ub_if!(c, sz % 2 == 0 && (len as i32) < sz);
            let _ = c.dd.zdd_cover_path_to_string(&path);
        }
        47 => {
            c.op = "bdd_to_cube_array";
            // C writes array[i] for i < dd->size.
            let f = c.bdd(rng);
            let len = rng.below(n as usize + 2);
            let mut arr = vec![0i32; len];
            ub_if!(c, (len as i32) < size);
            let _ = c.dd.bdd_to_cube_array(f, &mut arr);
        }
        48 => {
            c.op = "min_hamming_dist";
            // C reads minterm[index] for the variables of f.
            let f = c.bdd(rng);
            let len = rng.below(n as usize + 2);
            let mt: Vec<i32> = (0..len).map(|_| [0, 1, 2, -1][rng.below(4)]).collect();
            ub_if!(c, (len as i32) < size);
            let ub = [0, 1, -1, i32::MAX][rng.below(4)];
            let _ = c.dd.min_hamming_dist(f, &mt, ub);
        }
        49 => {
            c.op = "correlation_weights/shortest_length";
            // C reads prob[index] / weight[index] for the variables of f.
            let f = c.bdd(rng);
            let g = c.bdd(rng);
            let len = rng.below(n as usize + 2);
            let prob: Vec<f64> = (0..len).map(|_| [0.5, 0.0, 1.0, -1.0, f64::NAN][rng.below(5)]).collect();
            ub_if!(c, (len as i32) < size);
            let _ = c.dd.bdd_correlation_weights(f, g, &prob);
            let w: Option<Vec<i32>> = if rng.below(2) == 0 { Some(prob.iter().map(|&p| p as i32).collect()) } else { None };
            let _ = c.dd.shortest_length(f, w.as_deref());
        }
        50 => {
            c.op = "add_matrix_multiply/times_plus/triangle";
            // C: `for (i = 0; i < nz; i++)` (MatrixMultiply, Triangle) and
            // `for (i = nz-1; i >= 0; i--)` (TimesPlus, addComputeCube).
            let a = c.add(rng);
            let b = c.add(rng);
            let k = c.size(rng);
            let lz = rng.below(n as usize + 2);
            let z = c.add_var_vec(rng, lz);
            ub_if!(c, k == i32::MIN || (k > 0 && k as usize > lz));
            let r = match rng.below(3) {
                0 => c.dd.add_matrix_multiply(a, b, &z, k),
                1 => c.dd.add_times_plus(a, b, &z, k),
                _ => c.dd.add_triangle(a, b, &z, k),
            };
            c.keep_add(r);
        }
        51 => {
            c.op = "solve_eqn";
            // C: yIndex = ALLOC(int, n) (n < 0: exit) and writes yIndex[i] for
            // each variable of the cube Y: n must be at least its size.
            let f = c.bdd(rng);
            let y = c.cube(rng);
            let ny = c.dd.support_size(y);
            let k = if rng.below(2) == 0 { ny } else { c.size(rng) };
            let mut g = vec![c.dd.read_one(); rng.below(n as usize + 2)];
            // The back substitution reads yIndex[j] for j < n: entries past
            // the size of the cube are uninitialized, so n must equal it.
            ub_if!(c, k != ny || ny as usize > g.len());
            if k > HUGE {
                return;
            }
            let (r, yi) = c.dd.solve_eqn(f, y, &mut g, k);
            if r.is_some() {
                c.keep(r);
                for x in g.iter().take(yi.len().min(ny as usize)) {
                    c.keep(Some(*x));
                }
            }
        }
        52 => {
            c.op = "exist_abstract(_limit)/and_abstract";
            let f = c.bdd(rng);
            let g = c.bdd(rng);
            let cube = if rng.below(4) == 0 { c.bdd(rng) } else { c.cube(rng) };
            let l = c.limit(rng);
            let r = match rng.below(4) {
                0 => c.dd.bdd_exist_abstract(f, cube),
                1 => c.dd.bdd_exist_abstract_limit(f, cube, l),
                2 => {
                    // Not checked in C: a complemented cube reads
                    // perm[CUDD_CONST_INDEX] (zero) or a tagged pointer.
                    ub_if!(c, cube.is_complement());
                    c.dd.bdd_and_abstract_limit(f, g, cube, l)
                }
                _ => c.dd.bdd_xor_exist_abstract(f, g, cube),
            };
            c.keep(r);
        }
        53 => {
            c.op = "cofactor/constrain/restrict/squeeze";
            // Cudd_bddSqueeze requires l <= u: otherwise it reaches a constant
            // u and reads perm[CUDD_CONST_INDEX].
            let f = c.bdd(rng);
            let g = c.bdd(rng);
            let r = match rng.below(5) {
                0 => c.dd.cofactor(f, g),
                1 => c.dd.bdd_constrain(f, g),
                2 => c.dd.bdd_restrict(f, g),
                3 => c.dd.bdd_li_compaction(f, g),
                _ => {
                    if rng.below(3) == 0 || c.ub {
                        c.mark_ub();
                        c.dd.bdd_squeeze(f, g)
                    } else {
                        // Both may fail (node or memory limit, time limit,
                        // termination callback): C returns NULL.
                        let Some(l) = c.dd.bdd_and(f, g) else { return };
                        c.dd.ref_(l);
                        let Some(u) = c.dd.bdd_or(f, g) else {
                            c.dd.recursive_deref(l);
                            return;
                        };
                        c.dd.ref_(u);
                        let r = c.dd.bdd_squeeze(l, u);
                        c.keep(r);
                        c.dd.recursive_deref(l);
                        c.dd.recursive_deref(u);
                        None
                    }
                }
            };
            c.keep(r);
        }
        54 => {
            c.op = "set_limits";
            // Hostile genetic parameters make the next Cudd_ReduceHeap(GENETIC)
            // allocate or index by them: tainted.
            let u = c.limit(rng);
            let i = c.size(rng);
            match rng.below(14) {
                0 => c.dd.set_max_live(u),
                1 => {
                    c.dd.set_max_memory([0usize, 1, usize::MAX][rng.below(3)]);
                }
                2 => c.dd.set_max_cache_hard(u),
                3 => c.dd.set_loose_up_to(u),
                4 => c.dd.set_min_hit(u),
                5 => c.dd.set_next_reordering(u),
                6 => c.dd.set_sift_max_var(i),
                7 => c.dd.set_sift_max_swap(i),
                8 => {
                    c.tainted |= !(0..=64).contains(&i);
                    c.dd.set_population_size(i)
                }
                9 => {
                    c.tainted |= !(0..=64).contains(&i);
                    c.dd.set_number_xovers(i)
                }
                10 => c.dd.set_reordering_cycle(i),
                11 => c.dd.set_recomb(i),
                12 => c.dd.set_max_growth([0.0, -1.0, 1e300, f64::NAN, 1.2][rng.below(5)]),
                _ => {
                    let tl = [0u64, 1, u64::MAX][rng.below(3)];
                    let _ = c.dd.set_time_limit(tl);
                    // C defect (see shuffle_heap): once the limit expires, any
                    // reordering, explicit or automatic (autodyn in
                    // cuddUniqueInter), swaps with dead nodes. Timing decides
                    // when; later steps of this manager count as UB.
                    c.tainted |= tl != u64::MAX;
                }
            }
        }
        55 => {
            c.op = "autodyn_enable";
            let mut m = CuddReorderingType::from_i32(rng.below(22) as i32).unwrap();
            // The tree may be made after this call, so the methods that can
            // spin (see reduce_heap) are not enabled for automatic runs.
            if matches!(m, CuddReorderingType::Annealing | CuddReorderingType::Genetic) {
                m = CuddReorderingType::Sift;
            }
            if rng.below(2) == 0 {
                c.dd.autodyn_enable(m);
            } else {
                c.dd.autodyn_enable_zdd(m);
            }
        }
        56 => {
            c.op = "reserve";
            let amount = [0, 1, -1, i32::MIN, 100][rng.below(5)];
            let _ = c.dd.reserve(amount);
        }
        57 => {
            c.op = "hooks";
            let w = HOOKS[rng.below(4)];
            let (h, ub): (cudd::cudd::cudd_h::DdHfp, bool) = match rng.below(3) {
                // A panicking hook unwinds through GC or reordering (C has no
                // unwinding; a longjmp out of a hook leaves the same mess).
                0 => (hook_panic, true),
                // Re-entering the manager from a GC or reordering hook: C UB.
                1 => (hook_reenter, true),
                // `hook_reorder` (Cudd_ReduceHeap from a GC or reordering hook)
                // recurses without bound in C and in Rust (stack overflow, an
                // abort that catch_unwind cannot catch); not run here.
                //
                // A failing pre-GC hook makes cuddGarbageCollect return without
                // collecting, and ddReorderPreprocess ignores that: the swaps
                // then run with dead nodes (C asserts under DD_DEBUG and corrupts
                // reference counts otherwise; Rust's debug_assert fires).
                _ => (hook_fail, w == CuddHookType::PreGcHook),
            };
            ub_if!(c, ub);
            let _ = c.dd.add_hook(h, w);
            let _ = c.dd.garbage_collect();
            let _ = c.dd.reduce_heap(CuddReorderingType::Sift, 0);
            let _ = c.dd.remove_hook(h, w);
        }
        58 => {
            c.op = "termination_callback";
            // A panicking callback unwinds through a recursive operation (no
            // C counterpart).
            let panics = rng.below(2) == 0;
            ub_if!(c, panics);
            let mut k = 0u32;
            c.dd.register_termination_callback(Box::new(move || {
                k += 1;
                if panics && k > 2 {
                    panic!("fuzz: termination callback panics");
                }
                k > 3
            }));
            for _ in 0..4 {
                let f = c.bdd(rng);
                let g = c.bdd(rng);
                let r = c.dd.bdd_and(f, g);
                c.keep(r);
            }
            c.dd.unregister_termination_callback();
            c.dd.clear_error_code();
        }
        59 => {
            c.op = "timeout_handler";
            // A timeout handler may use the manager (C allows it).
            let panics = rng.below(3) == 0;
            ub_if!(c, panics);
            c.dd.register_timeout_handler(Some(Box::new(move |dd: &mut DdManager| {
                if panics {
                    panic!("fuzz: timeout handler panics");
                }
                let x = dd.bdd_ith_var(0).unwrap();
                let _ = dd.bdd_and(x, x.not());
                let _ = dd.set_time_limit(u64::MAX);
            })));
            let _ = c.dd.set_time_limit(0);
            let f = c.bdd(rng);
            let g = c.bdd(rng);
            let r = c.dd.bdd_and(f, g.not());
            c.keep(r);
            c.dd.unset_time_limit();
            c.dd.register_timeout_handler(None);
            c.dd.clear_error_code();
        }
        60 => {
            c.op = "double_deref";
            // Releasing a reference twice: C asserts (ddReportRefMess) or
            // corrupts the counts.
            let f = c.bdd(rng);
            c.mark_ub();
            c.dd.recursive_deref(f);
            c.dd.recursive_deref(f);
        }
        61 => {
            c.op = "essential/np_and/largest_cube/isop/decomp/tlc";
            let f = c.bdd(rng);
            let r = match rng.below(6) {
                0 => c.dd.find_essential(f),
                1 => c.dd.bdd_np_and(f, f),
                2 => c.dd.largest_cube(f).0,
                3 => c.dd.bdd_isop(f, f),
                4 => {
                    if let Some(v) = c.dd.bdd_constrain_decomp(f) {
                        for x in v {
                            c.keep(Some(x));
                        }
                    }
                    None
                }
                _ => {
                    let (_, v) = c.dd.bdd_approx_conj_decomp(f);
                    for x in v {
                        c.dd.recursive_deref(x);
                    }
                    None
                }
            };
            c.keep(r);
            // Cudd_ReadIthClause checks i against the clause count.
            if let Some(t) = c.dd.find_two_literal_clauses(f) {
                let (k, _) = c.index(rng);
                let _ = t.read_ith_clause(k);
            }
        }
        62 => {
            c.op = "first_cube/next_cube";
            let f = c.bdd(rng);
            if let Some(mut gen) = c.dd.first_cube(f) {
                let mut k = 0;
                while gen.is_gen_empty() == 0 && k < 8 {
                    c.dd.next_cube(&mut gen);
                    k += 1;
                }
                let _ = c.dd.gen_free(gen);
            }
        }
        63 => {
            c.op = "add_apply/monadic";
            let f = c.add(rng);
            let g = c.add(rng);
            let op = DdAop::ALL[rng.below(DdAop::ALL.len())];
            let r = c.dd.add_apply(op, f, g);
            c.keep_add(r);
            let r = c.dd.add_monadic_apply(DdMaop::Log, f);
            c.keep_add(r);
        }
        _ => {
            c.op = "bdd_transfer/debug_check";
            let f = c.bdd(rng);
            let r = c.dd.bdd_transfer(&mut c.other, f);
            if let Some(r) = r {
                c.other.ref_(r);
                c.other.recursive_deref(r);
            }
            let _ = c.dd.debug_check();
        }
    }
}

/// A node reachable from `f` (BDD or ADD) whose children are the NULL
/// sentinel: a freed node (the recursions would loop on it forever).
fn malformed(dd: &DdManager, f: DdNode) -> Option<DdNode> {
    let mut seen = std::collections::HashSet::new();
    let mut stack = vec![f.regular()];
    while let Some(n) = stack.pop() {
        if !seen.insert(n) || dd.is_constant(n) != 0 {
            continue;
        }
        let (t, e) = (dd.t(n), dd.e(n));
        if t.regular() == DdNode::from_raw(0) || e.regular() == DdNode::from_raw(0) {
            return Some(n);
        }
        stack.push(t.regular());
        stack.push(e.regular());
    }
    None
}

#[derive(Default)]
struct Timing {
    calls: usize,
    nanos: u128,
}

#[derive(Default)]
struct Stats {
    count: usize,
    ub: usize,
    sample: String,
}

fn run(seeds: usize, steps: usize, report: bool) -> (usize, usize, BTreeMap<(String, String), Stats>) {
    let salt = salt();
    let mut sites: BTreeMap<(String, String), Stats> = BTreeMap::new();
    let mut total = 0;
    let mut bad = 0;
    let trace = std::env::var("CUDD_FUZZ_TRACE").is_ok();
    let mut timing: BTreeMap<&'static str, Timing> = BTreeMap::new();
    let first = env_usize("CUDD_FUZZ_FIRST", 0) as u64;
    let check_every = env_usize("CUDD_FUZZ_CHECK_EVERY", 4).max(1);
    for s in first..first + seeds as u64 {
        let seed = (s + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ salt.wrapping_mul(0x2545_f491_4f6c_dd1d) | 1;
        let mut rng = Rng(seed);
        let mut ctx = match guarded(|| Ctx::new(&mut Rng(seed))) {
            Ok(c) => c,
            Err((loc, msg)) => panic!("setup panicked at {loc}: {msg}"),
        };
        for t in 0..steps {
            ctx.ub = ctx.tainted;
            ctx.skip_check = false;
            ctx.op = "";
            total += 1;
            let mut name = "";
            if trace {
                eprintln!("seed#{s} step {t} rng={:x}", rng.0);
            }
            let t0 = std::time::Instant::now();
            let r = guarded(|| {
                step(&mut ctx, &mut rng);
                name = ctx.op;
                if trace {
                    eprintln!("  done {name} ub={}", ctx.ub);
                }
                if !ctx.ub && !ctx.skip_check && t % check_every == check_every - 1 {
                    let old = ctx.dd.set_stdout(sink());
                    let ck = ctx.dd.check_keys();
                    ctx.dd.set_stdout(old);
                    let dc = ctx.dd.debug_check();
                    for &f in ctx.bdds.iter().chain(&ctx.adds).chain(&ctx.zdds) {
                        if ctx.dd.node_ref_count(f) == 0 {
                            panic!("pool node {f:?} lost its reference after {name}");
                        }
                    }
                    for &f in ctx.bdds.iter().chain(&ctx.adds) {
                        if let Some(bad) = malformed(&ctx.dd, f) {
                            panic!("pool node {f:?} reaches a freed node {bad:?} after {name}");
                        }
                    }
                    if ck != 0 || dc != 0 {
                        panic!("invariant violation after {name}: check_keys={ck} debug_check={dc}");
                    }
                }
            });
            let ub = ctx.ub;
            let name = ctx.op;
            let failed = r.is_err();
            let tm = timing.entry(if failed { "(panicked)" } else { name }).or_default();
            tm.calls += 1;
            tm.nanos += t0.elapsed().as_nanos();
            let tm = timing.entry(name).or_default();
            tm.calls += 1;
            tm.nanos += t0.elapsed().as_nanos();
            if report && t0.elapsed().as_millis() > 200 {
                println!("SLOW {} ms: seed#{s} step {t} {name} ub={ub} panicked={failed}", t0.elapsed().as_millis());
            }
            if let Err((loc, msg)) = r {
                let e = sites.entry((loc.clone(), name.to_string())).or_default();
                e.count += 1;
                if ub {
                    e.ub += 1;
                } else {
                    bad += 1;
                }
                // The sample is the first non-UB hit if there is one.
                if e.sample.is_empty() || (!ub && e.count - e.ub == 1) {
                    e.sample = format!("seed#{s} step {t} ub={ub}: {msg}");
                }
            }
            if failed || ub {
                // The manager may be inconsistent after a panic or a UB step.
                ctx = Ctx::new(&mut rng);
            }
        }
    }
    if report {
        for (op, tm) in &timing {
            println!("  time {:8.1} ms in {:6} calls  {op}", tm.nanos as f64 / 1e6, tm.calls);
        }
        println!("{total} steps, {bad} non-UB panics");
        for ((loc, op), st) in &sites {
            println!("SITE {:5} (ub {:5}) {loc}  [{op}]  {}", st.count, st.ub, st.sample.lines().next().unwrap_or(""));
        }
    }
    (total, bad, sites)
}

/// CI mode: no panic and no invariant violation on any C-well-defined step.
#[test]
fn fuzz_c_style_api() {
    // Run in a child process with 4 GB of address space and 10 minutes of
    // CPU (Linux): huge allocations then fail, as C's do, instead of
    // swapping, and a runaway step fails the test instead of hanging it.
    if cfg!(target_os = "linux") && std::env::var("CUDD_FUZZ_CHILD").is_err() {
        let exe = std::env::current_exe().expect("test executable");
        let status = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg("ulimit -v 4000000 && ulimit -t 600 && exec \"$0\" fuzz_c_style_api --exact --test-threads=1")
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
    let seeds = env_usize("CUDD_FUZZ_SEEDS", 400);
    let steps = env_usize("CUDD_FUZZ_STEPS", 40);
    let report = std::env::var("CUDD_FUZZ_REPORT").is_ok();
    let (total, bad, sites) = run(seeds, steps, report);
    let msgs: Vec<String> = sites
        .iter()
        .filter(|(_, st)| st.count > st.ub)
        .map(|((loc, op), st)| format!("{loc} [{op}] x{}: {}", st.count - st.ub, st.sample))
        .collect();
    assert!(bad == 0, "{bad} of {total} C-well-defined steps panicked:\n{}", msgs.join("\n"));
}
