//! Differential testing of the Rust port against the C CUDD library.
//!
//! A deterministic random sequence of [`Op`]s is applied in lockstep to a C
//! manager (through [`ffi`]) and a Rust manager. Both sides keep a pool of
//! referenced BDDs with identical positions, so an operation names its
//! operands by pool position. After every step the harness compares:
//!
//! * the truth table of every new result (over all variables, n <= 10);
//! * `Cudd_DagSize` of every new result and the scalar results of queries;
//! * the manager counters that must agree exactly in a faithful port:
//!   `keys`, `dead`, unique-table `slots`, `minDead`, number of garbage
//!   collections, peak node count (memory chunks), and the variable order.
//!
//! To add an operation: add a variant to [`Op`], generate it in
//! [`gen_op`], and handle it in [`CSide::apply`] and [`RSide::apply`].
//!
//! This crate is the only place where `unsafe` is allowed.

pub mod ffi;
pub mod ops_g4a;
/// G1a operations (abstraction, cofactors, composition, generalized cofactors).
pub mod ops_g1a;
/// G5 operations (approximation, subsetting, decomposition, splitting, export).
pub mod ops_g5;
pub mod ops_g3; // G3-add differential tests
pub mod ops_g1b;
pub mod ops_g2;
pub mod ops_g6;
/// V-stress: stress regimes (reordering storms, limits, hooks, timeouts).
pub mod stress;
pub mod ops_g4b;

/// Reads the environment variable `name` and parses it as `T`, or returns
/// `default` when it is unset. Panics with a clear message when it is set
/// but does not parse (e.g. `CUDD_DIFFTEST_SALT=0x1f`), so that a typo
/// cannot silently fall back to the default seeds.
pub fn env_parse<T: std::str::FromStr>(name: &str, default: T) -> T {
    match std::env::var(name) {
        Err(std::env::VarError::NotPresent) => default,
        Err(e) => panic!("environment variable {name}: {e}"),
        Ok(v) => v.trim().parse().unwrap_or_else(|_| {
            panic!(
                "environment variable {name}={v:?} does not parse as {} (decimal expected)",
                std::any::type_name::<T>()
            )
        }),
    }
}

use std::fmt;
use std::os::raw::{c_int, c_uint};

use cudd::{DdManager, DdNode};

/// Default maximum number of BDD variables.
pub const MAX_VARS: usize = 10;
/// Up to this many variables truth tables are complete; above it, results
/// are compared on `SAMPLE_ROWS` pseudo-random assignments.
pub const FULL_TABLE_VARS: usize = 10;
const SAMPLE_ROWS: usize = 256;
/// Pool size above which the generator prefers dereferencing.
const POOL_SOFT_MAX: usize = 48;

/// One step of a differential test. Operand fields are pool positions (taken
/// modulo the pool length when the step is applied).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// `Cudd_bddNewVar`.
    NewVar,
    /// `Cudd_bddNewVarAtLevel(level % (size + 1))`.
    NewVarAtLevel(usize),
    /// `Cudd_bddIthVar(i % size)` (an existing variable).
    IthVar(usize),
    /// `Cudd_bddIte`.
    Ite(usize, usize, usize),
    /// `Cudd_bddAnd`.
    And(usize, usize),
    /// `Cudd_bddOr`.
    Or(usize, usize),
    /// `Cudd_bddNand`.
    Nand(usize, usize),
    /// `Cudd_bddNor`.
    Nor(usize, usize),
    /// `Cudd_bddXor`.
    Xor(usize, usize),
    /// `Cudd_bddXnor`.
    Xnor(usize, usize),
    /// `Cudd_Not` (adds a referenced complement to the pool).
    Not(usize),
    /// `Cudd_bddIntersect`.
    Intersect(usize, usize),
    /// `Cudd_bddIteConstant` (scalar: constant result or non-constant).
    IteConstant(usize, usize, usize),
    /// `Cudd_bddLeq` (scalar).
    Leq(usize, usize),
    /// `Cudd_Support`.
    Support(usize),
    /// `Cudd_SupportSize` (scalar).
    SupportSize(usize),
    /// `Cudd_CountMinterm` over the current number of variables (scalar).
    CountMinterm(usize),
    /// `Cudd_CountPath` (scalar).
    CountPath(usize),
    /// `Cudd_EstimateCofactor(dd, f, var, phase)` (scalar).
    EstimateCofactor(usize, usize, i32),
    /// `Cudd_bddPickOneCube` (scalar: the cube; exercises `Cudd_Random`).
    PickOneCube(usize),
    /// `Cudd_PrintDebug(dd, f, size, pr)` with `pr` in 1..=2 (scalar: the
    /// printed text; `pr >= 3` prints addresses and is not comparable).
    PrintDebug(usize, i32),
    /// APA printing with `nvars = size + extra` (scalar: the printed text):
    /// kind 0 `Cudd_ApaPrintMinterm`, 1 `Cudd_ApaPrintMintermExp` (precision
    /// `extra + 3`), 2 `Cudd_ApaPrintDensity`.
    ApaPrint(usize, u8, i32),
    /// Variable group tree (scalar): kind 0 creates the tree if needed
    /// (`Mtr_InitGroupTree(invperm[0], size)` + `Cudd_SetTree`, whose
    /// `fixVarTree` turns the index `invperm[0]` into level 0; a root built
    /// with low 0 would cover levels past the end once `perm[0] != 0`, and C
    /// then reads `invperm` out of bounds) and calls
    /// `Mtr_MakeGroup` with a level range derived from the two values;
    /// kind 1 `Cudd_PrintGroupedOrder(dd, "BDD", NULL)`; kind 2
    /// `Cudd_FreeTree`. Later variable insertions exercise `ddPatchTree`.
    Tree(u8, usize, usize),
    /// `Cudd_RecursiveDeref` and removal from the pool.
    Deref(usize),
    /// `Cudd_IterDerefBdd` and removal from the pool.
    IterDeref(usize),
    /// `Cudd_DelayedDerefBdd` and removal from the pool.
    DelayedDeref(usize),
    /// `cuddGarbageCollect(dd, 1)`.
    GarbageCollect,
    /// `Cudd_ReadNodeCount` (scalar; clears the death row).
    ReadNodeCount,
}

impl Op {
    /// The first pool operand of the operation, if any (used to print
    /// operand listings on a mismatch in verbose mode).
    pub fn first_operand(&self) -> Option<usize> {
        use Op::*;
        match *self {
            NewVar | NewVarAtLevel(_) | IthVar(_) | GarbageCollect | ReadNodeCount | Tree(..) => None,
            Ite(a, _, _) | IteConstant(a, _, _) | And(a, _) | Or(a, _) | Nand(a, _) | Nor(a, _)
            | Xor(a, _) | Xnor(a, _) | Intersect(a, _) | Leq(a, _) => Some(a),
            Not(a) | Support(a) | SupportSize(a) | CountMinterm(a) | CountPath(a) | PickOneCube(a) => Some(a),
            EstimateCofactor(a, _, _) | PrintDebug(a, _) | ApaPrint(a, _, _) => Some(a),
            Deref(a) | IterDeref(a) | DelayedDeref(a) => Some(a),
        }
    }
}

/// Result of applying an [`Op`] to one side.
#[derive(Debug)]
pub enum OpResult<N> {
    /// A new function (already referenced by the caller of `apply`), or
    /// `None` for a NULL result.
    Node(Option<N>),
    /// A scalar result, rendered as text so any type can be compared.
    Scalar(String),
    /// Nothing to compare (e.g. a dereference).
    Unit,
}

/// Counters compared after each step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counters {
    pub size: i32,
    pub keys: u32,
    pub dead: u32,
    pub slots: u32,
    pub min_dead: u32,
    pub garbage_collections: i32,
    pub peak_node_count: i64,
    pub perm: Vec<i32>,
    /// `Cudd_ReadMemoryInUse` minus the computed table's share,
    /// `(Cudd_ReadCacheSlots + 1) * sizeof(DdCache)` (V-gaps). The cache
    /// size itself is soft (resizing follows the address-dependent hit
    /// rate); everything else in `memused` (node chunks, unique subtables,
    /// variable arrays) must match C exactly.
    pub memory_in_use_wo_cache: usize,
}

extern "C" {
    /// `sizeof(DdCache)` of the C build (difftest/csrc/fault_shim.c).
    fn fault_sizeof_ddcache() -> usize;
}

/// Memory in use without the computed table (see
/// [`Counters::memory_in_use_wo_cache`]).
fn memory_wo_cache(memory_in_use: usize, cache_slots: u32) -> usize {
    // SAFETY: returns a constant.
    let entry = unsafe { fault_sizeof_ddcache() };
    memory_in_use.wrapping_sub((cache_slots as usize + 1) * entry)
}

/// Counters that legitimately depend on hash values of node addresses
/// (cache resizing is driven by the hit rate, which depends on collisions).
/// They are reported but not required to match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoftCounters {
    pub cache_slots: u32,
    pub cache_look_ups: u64,
    pub cache_hits: u64,
    pub memory_in_use: usize,
}

/// The C side of a lockstep run.
pub struct CSide {
    pub dd: *mut ffi::DdManager,
    pub pool: Vec<*mut ffi::DdNode>,
}

/// The Rust side of a lockstep run.
pub struct RSide {
    pub dd: DdManager,
    pub pool: Vec<DdNode>,
}

fn pick(len: usize, i: usize) -> usize {
    i % len
}

impl CSide {
    pub fn new(num_vars: u32) -> CSide {
        Self::with_sizes(num_vars, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS)
    }

    pub fn with_sizes(num_vars: u32, num_slots: u32, cache_size: u32) -> CSide {
        // SAFETY: plain C call; the manager is freed in Drop.
        let dd = unsafe { ffi::Cudd_Init(num_vars, 0, num_slots, cache_size, 0) };
        assert!(!dd.is_null(), "Cudd_Init failed");
        stress::cfg::init_c(dd);
        CSide { dd, pool: Vec::new() }
    }

    fn p(&self, i: usize) -> *mut ffi::DdNode {
        self.pool[pick(self.pool.len(), i)]
    }

    fn remove(&mut self, i: usize) -> *mut ffi::DdNode {
        let k = pick(self.pool.len(), i);
        self.pool.swap_remove(k)
    }

    /// Applies `op`; node results are referenced and pushed on the pool.
    pub fn apply(&mut self, op: &Op) -> OpResult<*mut ffi::DdNode> {
        if stress::cfg::skip_op(op) {
            return OpResult::Unit;
        }
        let dd = self.dd;
        // SAFETY: all pointers come from this manager and are referenced.
        let node = unsafe {
            match *op {
                Op::NewVar => ffi::Cudd_bddNewVar(dd),
                Op::NewVarAtLevel(l) => {
                    let size = ffi::Cudd_ReadSize(dd) as usize;
                    ffi::Cudd_bddNewVarAtLevel(dd, (l % (size + 1)) as c_int)
                }
                Op::IthVar(i) => {
                    let size = ffi::Cudd_ReadSize(dd) as usize;
                    ffi::Cudd_bddIthVar(dd, (i % size) as c_int)
                }
                Op::Ite(a, b, c) => ffi::Cudd_bddIte(dd, self.p(a), self.p(b), self.p(c)),
                Op::And(a, b) => ffi::Cudd_bddAnd(dd, self.p(a), self.p(b)),
                Op::Or(a, b) => ffi::Cudd_bddOr(dd, self.p(a), self.p(b)),
                Op::Nand(a, b) => ffi::Cudd_bddNand(dd, self.p(a), self.p(b)),
                Op::Nor(a, b) => ffi::Cudd_bddNor(dd, self.p(a), self.p(b)),
                Op::Xor(a, b) => ffi::Cudd_bddXor(dd, self.p(a), self.p(b)),
                Op::Xnor(a, b) => ffi::Cudd_bddXnor(dd, self.p(a), self.p(b)),
                Op::Not(a) => (self.p(a) as usize ^ 1) as *mut ffi::DdNode,
                Op::Intersect(a, b) => ffi::Cudd_bddIntersect(dd, self.p(a), self.p(b)),
                Op::Support(a) => ffi::Cudd_Support(dd, self.p(a)),
                Op::IteConstant(a, b, c) => {
                    let r = ffi::Cudd_bddIteConstant(dd, self.p(a), self.p(b), self.p(c));
                    let one = ffi::Cudd_ReadOne(dd);
                    let s = if r == one {
                        "1"
                    } else if r == ffi::Cudd_ReadLogicZero(dd) {
                        "0"
                    } else if r as usize == 1 {
                        "non-constant"
                    } else {
                        "other"
                    };
                    return OpResult::Scalar(s.to_string());
                }
                Op::Leq(a, b) => return OpResult::Scalar(ffi::Cudd_bddLeq(dd, self.p(a), self.p(b)).to_string()),
                Op::SupportSize(a) => return OpResult::Scalar(ffi::Cudd_SupportSize(dd, self.p(a)).to_string()),
                Op::CountMinterm(a) => {
                    let n = ffi::Cudd_ReadSize(dd);
                    return OpResult::Scalar(format!("{:e}", ffi::Cudd_CountMinterm(dd, self.p(a), n)));
                }
                Op::CountPath(a) => return OpResult::Scalar(format!("{:e}", ffi::Cudd_CountPath(self.p(a)))),
                Op::EstimateCofactor(a, v, phase) => {
                    let v = (v % ffi::Cudd_ReadSize(dd) as usize) as c_int;
                    return OpResult::Scalar(ffi::Cudd_EstimateCofactor(dd, self.p(a), v, phase).to_string());
                }
                Op::PickOneCube(a) => {
                    let size = ffi::Cudd_ReadSize(dd) as usize;
                    let mut s = vec![0 as std::os::raw::c_char; size.max(1)];
                    let r = ffi::Cudd_bddPickOneCube(dd, self.p(a), s.as_mut_ptr());
                    return OpResult::Scalar(format!("{} {:?}", r, &s[..size]));
                }
                Op::PrintDebug(a, pr) => {
                    let n = ffi::Cudd_ReadSize(dd);
                    let f = self.p(a);
                    let text = self.capture(|dd| {
                        ffi::Cudd_PrintDebug(dd, f, n, pr);
                    });
                    return OpResult::Scalar(text);
                }
                Op::ApaPrint(a, kind, extra) => {
                    let n = ffi::Cudd_ReadSize(dd) + extra;
                    let f = self.p(a);
                    let mut ret = 0;
                    let text = self.capture(|dd| {
                        let fp = ffi::Cudd_ReadStdout(dd);
                        ret = match kind {
                            0 => ffi::Cudd_ApaPrintMinterm(fp, dd, f, n),
                            1 => ffi::Cudd_ApaPrintMintermExp(fp, dd, f, n, extra + 3),
                            _ => ffi::Cudd_ApaPrintDensity(fp, dd, f, n),
                        };
                    });
                    return OpResult::Scalar(format!("{} {}", ret, text));
                }
                Op::Tree(kind, a, b) => {
                    return OpResult::Scalar(match kind {
                        0 => {
                            let mut tree = ffi::Cudd_ReadTree(dd);
                            if tree.is_null() {
                                /* Indices as Cudd_SetTree expects them (see Op::Tree). */
                                tree = ffi::Mtr_InitGroupTree(ffi::Cudd_ReadInvPerm(dd, 0), ffi::Cudd_ReadSize(dd));
                                ffi::Cudd_SetTree(dd, tree);
                            }
                            let n = ffi::mtr_size(tree) as usize;
                            if n == 0 {
                                "empty".to_string()
                            } else {
                                let low = a % n;
                                let size = 1 + b % (n - low);
                                let flags = if (a >> 16) & 1 == 1 { 4 } else { 0 };
                                let g = ffi::Mtr_MakeGroup(tree, low as c_uint, size as c_uint, flags);
                                format!("{} {}", n, !g.is_null())
                            }
                        }
                        1 => self.capture(|dd| {
                            let s = b"BDD\0";
                            ffi::Cudd_PrintGroupedOrder(dd, s.as_ptr() as *const std::os::raw::c_char, std::ptr::null_mut());
                        }),
                        _ => {
                            ffi::Cudd_FreeTree(dd);
                            String::new()
                        }
                    });
                }
                Op::Deref(a) => {
                    let n = self.remove(a);
                    ffi::Cudd_RecursiveDeref(dd, n);
                    return OpResult::Unit;
                }
                Op::IterDeref(a) => {
                    let n = self.remove(a);
                    ffi::Cudd_IterDerefBdd(dd, n);
                    return OpResult::Unit;
                }
                Op::DelayedDeref(a) => {
                    let n = self.remove(a);
                    ffi::Cudd_DelayedDerefBdd(dd, n);
                    return OpResult::Unit;
                }
                Op::GarbageCollect => {
                    return OpResult::Scalar(ffi::cuddGarbageCollect(dd, 1).to_string());
                }
                Op::ReadNodeCount => return OpResult::Scalar(ffi::Cudd_ReadNodeCount(dd).to_string()),
            }
        };
        if node.is_null() {
            return OpResult::Node(None);
        }
        // SAFETY: node is a valid result of this manager.
        unsafe { ffi::Cudd_Ref(node) };
        self.pool.push(node);
        OpResult::Node(Some(node))
    }

    /// Runs `f` with the manager's stdout redirected to a temporary file and
    /// returns what was written.
    ///
    /// # Safety
    /// `f` must only use the manager passed to it.
    unsafe fn capture(&mut self, f: impl FnOnce(*mut ffi::DdManager)) -> String {
        let dd = self.dd;
        let tmp = ffi::tmpfile();
        assert!(!tmp.is_null(), "tmpfile failed");
        let old = ffi::Cudd_ReadStdout(dd);
        ffi::Cudd_SetStdout(dd, tmp);
        f(dd);
        ffi::Cudd_SetStdout(dd, old);
        ffi::fflush(tmp);
        ffi::rewind(tmp);
        let mut out = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let k = ffi::fread(buf.as_mut_ptr() as *mut std::os::raw::c_void, 1, buf.len(), tmp);
            if k == 0 {
                break;
            }
            out.extend_from_slice(&buf[..k]);
        }
        ffi::fclose(tmp);
        String::from_utf8_lossy(&out).into_owned()
    }

    pub fn counters(&self) -> Counters {
        let dd = self.dd;
        // SAFETY: read-only accessors.
        unsafe {
            let size = ffi::Cudd_ReadSize(dd);
            Counters {
                size,
                keys: ffi::Cudd_ReadKeys(dd),
                dead: ffi::Cudd_ReadDead(dd),
                slots: ffi::Cudd_ReadSlots(dd),
                min_dead: ffi::Cudd_ReadMinDead(dd),
                garbage_collections: ffi::Cudd_ReadGarbageCollections(dd),
                peak_node_count: ffi::Cudd_ReadPeakNodeCount(dd) as i64,
                perm: (0..size).map(|i| ffi::Cudd_ReadPerm(dd, i)).collect(),
                memory_in_use_wo_cache: memory_wo_cache(ffi::Cudd_ReadMemoryInUse(dd), ffi::Cudd_ReadCacheSlots(dd)),
            }
        }
    }

    pub fn soft_counters(&self) -> SoftCounters {
        // SAFETY: read-only accessors.
        unsafe {
            SoftCounters {
                cache_slots: ffi::Cudd_ReadCacheSlots(self.dd),
                cache_look_ups: ffi::Cudd_ReadCacheLookUps(self.dd) as u64,
                cache_hits: ffi::Cudd_ReadCacheHits(self.dd) as u64,
                memory_in_use: ffi::Cudd_ReadMemoryInUse(self.dd),
            }
        }
    }

    pub fn dag_size(&self, f: *mut ffi::DdNode) -> i32 {
        // SAFETY: f belongs to this manager.
        unsafe { ffi::Cudd_DagSize(f) }
    }

    pub fn truth_table(&self, f: *mut ffi::DdNode, n: usize) -> Vec<bool> {
        let dd = self.dd;
        // SAFETY: f belongs to this manager; inputs has `size` entries.
        unsafe {
            let size = (ffi::Cudd_ReadSize(dd) as usize).max(n).max(1);
            let one = ffi::Cudd_ReadOne(dd);
            let mut inputs = vec![0 as c_int; size];
            (0..1usize << n)
                .map(|a| {
                    for (i, x) in inputs.iter_mut().enumerate().take(n) {
                        *x = ((a >> i) & 1) as c_int;
                    }
                    ffi::Cudd_Eval(dd, f, inputs.as_mut_ptr()) == one
                })
                .collect()
        }
    }

    /// Evaluates f on each assignment (`Cudd_Eval`).
    pub fn eval_rows(&self, f: *mut ffi::DdNode, rows: &[Vec<i32>]) -> Vec<bool> {
        // SAFETY: f belongs to this manager; each row covers all variables.
        unsafe {
            let one = ffi::Cudd_ReadOne(self.dd);
            rows.iter()
                .map(|row| {
                    let mut inputs: Vec<c_int> = row.clone();
                    ffi::Cudd_Eval(self.dd, f, inputs.as_mut_ptr()) == one
                })
                .collect()
        }
    }

    /// Structural listing of pool entry `i` (DFS, then-child first): one
    /// line per node with index, reference count and children, numbered in
    /// visit order so that C and Rust listings are directly comparable.
    pub fn dump(&self, i: usize) -> String {
        let mut ids = std::collections::HashMap::new();
        let mut out = String::new();
        // SAFETY: the pool entry and its descendants are live nodes.
        unsafe { c_dump(self.p(i), &mut ids, &mut out) };
        out
    }

    pub fn debug_check(&self) -> i32 {
        // SAFETY: plain C call.
        unsafe { ffi::Cudd_DebugCheck(self.dd) }
    }

    /// `Cudd_CheckZeroRef`: number of nodes with references (other than
    /// the manager's own). Clears the death row, like the Rust side.
    pub fn check_zero_ref(&self) -> i32 {
        // SAFETY: plain C call.
        unsafe { ffi::Cudd_CheckZeroRef(self.dd) }
    }

    pub fn srandom(&mut self, seed: i32) {
        // SAFETY: plain C call.
        unsafe { ffi::Cudd_Srandom(self.dd, seed) }
    }
}

unsafe fn c_dump(
    f: *mut ffi::DdNode,
    ids: &mut std::collections::HashMap<usize, usize>,
    out: &mut String,
) -> String {
    let n = ffi::regular(f);
    let c = if n == f { "" } else { "!" };
    if let Some(id) = ids.get(&(n as usize)) {
        return format!("{}{}", c, id);
    }
    let id = ids.len();
    ids.insert(n as usize, id);
    if ffi::Cudd_IsConstant(n) != 0 {
        out.push_str(&format!("{} const ref {}\n", id, ffi::node_ref(n)));
    } else {
        let t = c_dump(ffi::Cudd_T(n), ids, out);
        let e = c_dump(ffi::Cudd_E(n), ids, out);
        out.push_str(&format!("{} var {} ref {} T {} E {}\n", id, ffi::Cudd_NodeReadIndex(n), ffi::node_ref(n), t, e));
    }
    format!("{}{}", c, id)
}

fn r_dump(dd: &DdManager, f: DdNode, ids: &mut std::collections::HashMap<DdNode, usize>, out: &mut String) -> String {
    let n = f.regular();
    let c = if n == f { "" } else { "!" };
    if let Some(id) = ids.get(&n) {
        return format!("{}{}", c, id);
    }
    let id = ids.len();
    ids.insert(n, id);
    if dd.is_constant(n) != 0 {
        out.push_str(&format!("{} const ref {}\n", id, dd.node_ref_count(n)));
    } else {
        let t = r_dump(dd, dd.t(n), ids, out);
        let e = r_dump(dd, dd.e(n), ids, out);
        out.push_str(&format!("{} var {} ref {} T {} E {}\n", id, dd.node_read_index(n), dd.node_ref_count(n), t, e));
    }
    format!("{}{}", c, id)
}

impl Drop for CSide {
    fn drop(&mut self) {
        // SAFETY: the pool nodes belong to this manager; it is freed once.
        unsafe {
            for &n in &self.pool {
                ffi::Cudd_RecursiveDeref(self.dd, n);
            }
            stress::cfg::before_quit_c(self.dd);
            ffi::Cudd_Quit(self.dd);
        }
    }
}

impl RSide {
    pub fn new(num_vars: u32) -> RSide {
        Self::with_sizes(num_vars, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS)
    }

    pub fn with_sizes(num_vars: u32, num_slots: u32, cache_size: u32) -> RSide {
        let dd = DdManager::init(num_vars, 0, num_slots, cache_size, 0).expect("init");
        let dd = stress::cfg::init_r(dd);
        RSide { dd, pool: Vec::new() }
    }

    fn p(&self, i: usize) -> DdNode {
        self.pool[pick(self.pool.len(), i)]
    }

    fn remove(&mut self, i: usize) -> DdNode {
        let k = pick(self.pool.len(), i);
        self.pool.swap_remove(k)
    }

    /// Applies `op`; node results are referenced and pushed on the pool.
    pub fn apply(&mut self, op: &Op) -> OpResult<DdNode> {
        if stress::cfg::skip_op(op) {
            return OpResult::Unit;
        }
        let node = match *op {
            Op::NewVar => self.dd.bdd_new_var(),
            Op::NewVarAtLevel(l) => {
                let size = self.dd.read_size() as usize;
                self.dd.bdd_new_var_at_level((l % (size + 1)) as i32)
            }
            Op::IthVar(i) => {
                let size = self.dd.read_size() as usize;
                self.dd.bdd_ith_var((i % size) as i32)
            }
            Op::Ite(a, b, c) => {
                let (a, b, c) = (self.p(a), self.p(b), self.p(c));
                self.dd.bdd_ite(a, b, c)
            }
            Op::And(a, b) => {
                let (a, b) = (self.p(a), self.p(b));
                self.dd.bdd_and(a, b)
            }
            Op::Or(a, b) => {
                let (a, b) = (self.p(a), self.p(b));
                self.dd.bdd_or(a, b)
            }
            Op::Nand(a, b) => {
                let (a, b) = (self.p(a), self.p(b));
                self.dd.bdd_nand(a, b)
            }
            Op::Nor(a, b) => {
                let (a, b) = (self.p(a), self.p(b));
                self.dd.bdd_nor(a, b)
            }
            Op::Xor(a, b) => {
                let (a, b) = (self.p(a), self.p(b));
                self.dd.bdd_xor(a, b)
            }
            Op::Xnor(a, b) => {
                let (a, b) = (self.p(a), self.p(b));
                self.dd.bdd_xnor(a, b)
            }
            Op::Not(a) => Some(self.p(a).not()),
            Op::Intersect(a, b) => {
                let (a, b) = (self.p(a), self.p(b));
                self.dd.bdd_intersect(a, b)
            }
            Op::Support(a) => {
                let a = self.p(a);
                self.dd.support(a)
            }
            Op::IteConstant(a, b, c) => {
                let (a, b, c) = (self.p(a), self.p(b), self.p(c));
                let r = self.dd.bdd_ite_constant(a, b, c);
                let s = if r == self.dd.read_one() {
                    "1"
                } else if r == self.dd.read_logic_zero() {
                    "0"
                } else if r == cudd::DD_NON_CONSTANT {
                    "non-constant"
                } else {
                    "other"
                };
                return OpResult::Scalar(s.to_string());
            }
            Op::Leq(a, b) => {
                let (a, b) = (self.p(a), self.p(b));
                return OpResult::Scalar(self.dd.bdd_leq(a, b).to_string());
            }
            Op::SupportSize(a) => {
                let a = self.p(a);
                return OpResult::Scalar(self.dd.support_size(a).to_string());
            }
            Op::CountMinterm(a) => {
                let a = self.p(a);
                let n = self.dd.read_size();
                return OpResult::Scalar(format!("{:e}", self.dd.count_minterm(a, n)));
            }
            Op::CountPath(a) => {
                let a = self.p(a);
                return OpResult::Scalar(format!("{:e}", self.dd.count_path(a)));
            }
            Op::EstimateCofactor(a, v, phase) => {
                let a = self.p(a);
                let v = (v % self.dd.read_size() as usize) as i32;
                return OpResult::Scalar(self.dd.estimate_cofactor(a, v, phase).to_string());
            }
            Op::PickOneCube(a) => {
                let a = self.p(a);
                let size = self.dd.read_size() as usize;
                let mut s = vec![0i8; size.max(1)];
                let r = self.dd.bdd_pick_one_cube(a, &mut s);
                return OpResult::Scalar(format!("{} {:?}", r, &s[..size]));
            }
            Op::PrintDebug(a, pr) => {
                let f = self.p(a);
                let n = self.dd.read_size();
                let buf = SharedBuf::default();
                let old = self.dd.set_stdout(Box::new(buf.clone()));
                self.dd.print_debug(Some(f), n, pr);
                self.dd.set_stdout(old);
                return OpResult::Scalar(buf.text());
            }
            Op::Tree(kind, a, b) => {
                return OpResult::Scalar(match kind {
                    0 => {
                        let tree = match self.dd.read_tree() {
                            Some(t) => t,
                            None => {
                                let size = self.dd.read_size();
                                let lower = self.dd.read_inv_perm(0);
                                let t = self.dd.mtr_mut().init_group_tree(lower, size);
                                self.dd.set_tree(Some(t));
                                t
                            }
                        };
                        let n = self.dd.mtr()[tree].size as usize;
                        if n == 0 {
                            "empty".to_string()
                        } else {
                            let low = a % n;
                            let size = 1 + b % (n - low);
                            let flags = if (a >> 16) & 1 == 1 { cudd::mtr::MTR_FIXED } else { cudd::mtr::MTR_DEFAULT };
                            let g = self.dd.mtr_mut().make_group(tree, low as u32, size as u32, flags);
                            format!("{} {}", n, g.is_some())
                        }
                    }
                    1 => {
                        let buf = SharedBuf::default();
                        let old = self.dd.set_stdout(Box::new(buf.clone()));
                        cudd::cudd::api::print_grouped_order(&mut self.dd, "BDD", 0);
                        self.dd.set_stdout(old);
                        buf.text()
                    }
                    _ => {
                        self.dd.free_tree();
                        String::new()
                    }
                });
            }
            Op::ApaPrint(a, kind, extra) => {
                let f = self.p(a);
                let n = self.dd.read_size() + extra;
                let mut out: Vec<u8> = Vec::new();
                let ret = match kind {
                    0 => self.dd.apa_print_minterm(&mut out, f, n),
                    1 => self.dd.apa_print_minterm_exp(&mut out, f, n, extra + 3),
                    _ => self.dd.apa_print_density(&mut out, f, n),
                };
                return OpResult::Scalar(format!("{} {}", ret, String::from_utf8_lossy(&out)));
            }
            Op::Deref(a) => {
                let n = self.remove(a);
                self.dd.recursive_deref(n);
                return OpResult::Unit;
            }
            Op::IterDeref(a) => {
                let n = self.remove(a);
                self.dd.iter_deref_bdd(n);
                return OpResult::Unit;
            }
            Op::DelayedDeref(a) => {
                let n = self.remove(a);
                self.dd.delayed_deref_bdd(n);
                return OpResult::Unit;
            }
            Op::GarbageCollect => return OpResult::Scalar(self.dd.garbage_collect().to_string()),
            Op::ReadNodeCount => return OpResult::Scalar(self.dd.read_node_count().to_string()),
        };
        match node {
            None => OpResult::Node(None),
            Some(n) => {
                self.dd.ref_(n);
                self.pool.push(n);
                OpResult::Node(Some(n))
            }
        }
    }

    pub fn counters(&self) -> Counters {
        let dd = &self.dd;
        dd.fault_spec_point();
        let size = dd.read_size();
        Counters {
            size,
            keys: dd.read_keys(),
            dead: dd.read_dead(),
            slots: dd.read_slots(),
            min_dead: dd.read_min_dead(),
            garbage_collections: dd.read_garbage_collections(),
            peak_node_count: dd.read_peak_node_count(),
            perm: (0..size).map(|i| dd.read_perm(i)).collect(),
            memory_in_use_wo_cache: memory_wo_cache(dd.read_memory_in_use(), dd.read_cache_slots()),
        }
    }

    pub fn soft_counters(&self) -> SoftCounters {
        SoftCounters {
            cache_slots: self.dd.read_cache_slots(),
            cache_look_ups: self.dd.read_cache_look_ups() as u64,
            cache_hits: self.dd.read_cache_hits() as u64,
            memory_in_use: self.dd.read_memory_in_use(),
        }
    }

    pub fn truth_table(&self, f: DdNode, n: usize) -> Vec<bool> {
        let size = (self.dd.read_size() as usize).max(n).max(1);
        let one = self.dd.read_one();
        let mut inputs = vec![0i32; size];
        (0..1usize << n)
            .map(|a| {
                for (i, x) in inputs.iter_mut().enumerate().take(n) {
                    *x = ((a >> i) & 1) as i32;
                }
                self.dd.eval(f, &inputs) == one
            })
            .collect()
    }

    /// Evaluates f on each assignment (`Cudd_Eval`).
    pub fn eval_rows(&self, f: DdNode, rows: &[Vec<i32>]) -> Vec<bool> {
        let one = self.dd.read_one();
        rows.iter().map(|row| self.dd.eval(f, row) == one).collect()
    }

    /// `Cudd_DebugCheck` plus `Cudd_CheckKeys` (its statistics line is sent
    /// to a sink). Returns 0 if both are clean.
    /// Same listing as [`CSide::dump`].
    pub fn dump(&self, i: usize) -> String {
        let mut ids = std::collections::HashMap::new();
        let mut out = String::new();
        r_dump(&self.dd, self.p(i), &mut ids, &mut out);
        out
    }

    pub fn debug_check(&mut self) -> i32 {
        let old = self.dd.set_stdout(Box::new(std::io::sink()));
        let ck = self.dd.check_keys();
        self.dd.set_stdout(old);
        self.dd.debug_check() | ck
    }

    /// `Cudd_CheckZeroRef` (see [`CSide::check_zero_ref`]).
    pub fn check_zero_ref(&mut self) -> i32 {
        self.dd.check_zero_ref()
    }
}

impl Drop for RSide {
    fn drop(&mut self) {
        for &n in &self.pool {
            self.dd.recursive_deref(n);
        }
        stress::cfg::before_quit_r(&mut self.dd);
    }
}

/// The assignments on which results are compared: all `2^n` of them for
/// `n <= FULL_TABLE_VARS`, otherwise `SAMPLE_ROWS` pseudo-random ones.
pub fn assignments(n: usize, seed: u64) -> Vec<Vec<i32>> {
    let width = n.max(1);
    if n <= FULL_TABLE_VARS {
        (0..1usize << n).map(|a| (0..width).map(|i| ((a >> i) & 1) as i32).collect()).collect()
    } else {
        let mut rng = Rng::new(seed);
        (0..SAMPLE_ROWS).map(|_| (0..width).map(|_| (rng.next_u64() >> 33) as i32 & 1).collect()).collect()
    }
}

/// A cloneable in-memory writer used to capture the Rust manager's output.
#[derive(Clone, Default)]
pub struct SharedBuf(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);

impl SharedBuf {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.borrow()).into_owned()
    }
}

impl std::io::Write for SharedBuf {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Deterministic xorshift64* generator used to produce operation sequences.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}

/// Generates the next operation given the current pool length and number
/// of variables.
pub fn gen_op(rng: &mut Rng, pool_len: usize, nvars: usize, max_vars: usize, pool_max: usize) -> Op {
    if nvars == 0 {
        return Op::NewVar;
    }
    if pool_len < 2 {
        return Op::IthVar(rng.below(64));
    }
    let a = rng.below(1 << 16);
    let b = rng.below(1 << 16);
    let c = rng.below(1 << 16);
    let deref_bias = if pool_len > pool_max { 30 } else { 0 };
    let roll = rng.below(100 + deref_bias);
    match roll {
        0..=1 if nvars < max_vars => Op::NewVar,
        2..=3 if nvars < max_vars => Op::NewVarAtLevel(a),
        0..=5 => Op::IthVar(a),
        6..=15 => Op::Ite(a, b, c),
        16..=25 => Op::And(a, b),
        26..=32 => Op::Or(a, b),
        33..=36 => Op::Nand(a, b),
        37..=40 => Op::Nor(a, b),
        41..=48 => Op::Xor(a, b),
        49..=53 => Op::Xnor(a, b),
        54..=56 => Op::Not(a),
        57..=59 => Op::Intersect(a, b),
        60..=62 => Op::IteConstant(a, b, c),
        63..=65 => Op::Leq(a, b),
        66..=67 => Op::Support(a),
        68 => Op::SupportSize(a),
        69..=70 => Op::CountMinterm(a),
        71 => {
            if rng.below(2) == 0 {
                Op::CountPath(a)
            } else {
                Op::EstimateCofactor(a, b, (c % 2) as i32)
            }
        }
        72 => {
            match rng.below(10) {
                0 | 1 => Op::PrintDebug(a, 1 + (b % 2) as i32),
                2 => Op::ApaPrint(a, (b % 3) as u8, (c % 4) as i32),
                3 => Op::Tree(0, a, b),
                4 => Op::Tree(if c % 8 == 0 { 2 } else { 1 }, a, b),
                _ => Op::PickOneCube(a),
            }
        }
        73..=80 => Op::Deref(a),
        81..=85 => Op::IterDeref(a),
        86..=91 => Op::DelayedDeref(a),
        92..=93 => Op::GarbageCollect,
        94..=95 => Op::ReadNodeCount,
        _ => Op::Deref(a),
    }
}

/// A mismatch between C and Rust.
#[derive(Debug)]
pub struct Mismatch {
    pub seed: u64,
    pub step: usize,
    pub op: Op,
    pub what: String,
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "seed {} step {} op {:?}: {}", self.seed, self.step, self.op, self.what)
    }
}

/// Summary of a successful run.
#[derive(Debug, Default, Clone)]
pub struct RunStats {
    pub steps: usize,
    pub final_counters: Option<Counters>,
    pub final_soft: Option<SoftCounters>,
    /// Steps at which the soft counters (cache size, memory) differed.
    pub soft_mismatches: usize,
    pub first_soft_mismatch: Option<(usize, SoftCounters, SoftCounters)>,
    /// Step at which keys/dead (and what follows from them) were first
    /// allowed to differ, see [`check_counters_soft`].
    pub diverged_at: Option<usize>,
    /// `Op::Tree(1, ..)` steps skipped on both sides (C would abort at
    /// mtrGroup.c:648, see [`skip_tree_print`]).
    pub tree_print_skipped: usize,
}

/// The address-independent state compared under the soft rule:
/// `Cudd_CheckZeroRef` (nodes with references), number of variables and the
/// variable order. `keys - dead` is not used: it also counts unreferenced
/// nodes that were never counted dead, until a GC removes them, so it
/// depends on GC timing. A leaked reference still shows as +1.
fn soft_live(c: &CSide, r: &mut RSide) -> bool {
    let (cc, rc) = (c.counters(), r.counters());
    c.check_zero_ref() == r.check_zero_ref() && cc.size == rc.size && cc.perm == rc.perm
}

impl SoftCounters {
    /// Cache statistics (slots, look-ups, hits).
    pub fn cache_stats(&self) -> (u32, u64, u64) {
        (self.cache_slots, self.cache_look_ups, self.cache_hits)
    }
}

/// Whether a differing result of `op` is accepted under the "soft keys/dead
/// after cache divergence" rule (see [`check_counters_soft`]): only the
/// number of nodes freed by `cuddGarbageCollect` (`Op::GarbageCollect`),
/// which is the dead count, and only once the run has diverged or, at this
/// step, if the cache statistics differ, the live state (`soft_live`)
/// is equal and
/// `Cudd_DebugCheck` is clean on both sides (the step is then recorded).
/// Every other result stays strict.
pub fn soft_gc_result(c: &CSide, r: &mut RSide, op: &Op, step: usize, diverged_at: &mut Option<usize>) -> bool {
    if *op != Op::GarbageCollect {
        return false;
    }
    if diverged_at.is_some() {
        return true;
    }
    let cache_differs = c.soft_counters().cache_stats() != r.soft_counters().cache_stats();
    let live_equal = soft_live(c, r);
    if cache_differs && live_equal && c.debug_check() == 0 && r.debug_check() == 0 {
        *diverged_at = Some(step);
        return true;
    }
    false
}

/// Compares the hard counters of both sides with the "soft keys/dead after
/// cache divergence" rule (the rule of the g3 and g4a harnesses; see
/// [`soft_gc_result`] for the freed-node count of `cuddGarbageCollect`).
///
/// The computed table hashes node addresses: C's heap addresses collide in
/// other slots than Rust's pseudo-addresses (and vary from run to run with
/// the C heap layout), so a result can be a cache hit on one side and be
/// recomputed on the other. A recomputation re-creates intermediate nodes
/// that die again, so `keys` and `dead` (and then GC timing, `slots`,
/// `minDead`, the GC count and the peak) can differ while every result is
/// the same. A difference is accepted only if the cache statistics differ,
/// the referenced-node counts (`Cudd_CheckZeroRef`), the number of
/// variables and the order are equal, and `Cudd_DebugCheck` is clean on both
/// sides; the step is recorded in `diverged_at`. From then on only that live
/// state is compared (results, DagSize and printed text are compared by the
/// callers as before). `Cudd_CheckZeroRef` clears the death row; it is only
/// called when the counters differ, and on both sides alike.
pub fn check_counters_soft(
    c: &CSide,
    r: &mut RSide,
    step: usize,
    diverged_at: &mut Option<usize>,
) -> Result<(), String> {
    let cc = c.counters();
    let rc = r.counters();
    if cc == rc {
        return Ok(());
    }
    if diverged_at.is_none() {
        let cache_differs = c.soft_counters().cache_stats() != r.soft_counters().cache_stats();
        let (cd, rd) = (c.debug_check(), r.debug_check());
        let (czr, rzr) = (c.check_zero_ref(), r.check_zero_ref());
        if cache_differs && czr == rzr && cc.size == rc.size && cc.perm == rc.perm && cd == 0 && rd == 0 {
            *diverged_at = Some(step);
            return Ok(());
        }
        return Err(format!(
            "counters differ (DebugCheck C {} Rust {}, cache stats differ: {}, CheckZeroRef C {} Rust {}):\n  C    {:?}\n  Rust {:?}",
            cd, rd, cache_differs, czr, rzr, cc, rc
        ));
    }
    let (czr, rzr) = (c.check_zero_ref(), r.check_zero_ref());
    if czr != rzr || cc.size != rc.size || cc.perm != rc.perm {
        return Err(format!(
            "live state differs after cache divergence at step {} (CheckZeroRef C {} Rust {}):\n  C    {:?}\n  Rust {:?}",
            diverged_at.unwrap_or(0),
            czr,
            rzr,
            cc,
            rc
        ));
    }
    Ok(())
}

/// The state [`check_counters_soft`] reads from one side, captured in the
/// same order (counters, cache statistics, `Cudd_DebugCheck`,
/// `Cudd_CheckZeroRef`). For harnesses that run C in a child process (C
/// crashes on some of their inputs) and so cannot pass a live [`CSide`].
#[derive(Clone, Debug, PartialEq)]
pub struct SoftRuleState {
    pub counters: Counters,
    pub cache_stats: (u32, u64, u64),
    pub debug_check: i32,
    pub check_zero_ref: i32,
}

/// [`check_counters_soft`] for a single comparison (no earlier divergence)
/// on captured states: `Ok(false)` if the counters are equal, `Ok(true)` if
/// they differ but the difference is accepted (cache statistics differ,
/// `Cudd_CheckZeroRef`, size and order equal, `Cudd_DebugCheck` clean on
/// both sides), `Err` otherwise.
pub fn check_counters_soft_states(c: &SoftRuleState, r: &SoftRuleState) -> Result<bool, String> {
    let (cc, rc) = (&c.counters, &r.counters);
    if cc == rc {
        return Ok(false);
    }
    let cache_differs = c.cache_stats != r.cache_stats;
    if cache_differs
        && c.check_zero_ref == r.check_zero_ref
        && cc.size == rc.size
        && cc.perm == rc.perm
        && c.debug_check == 0
        && r.debug_check == 0
    {
        return Ok(true);
    }
    Err(format!(
        "counters differ (DebugCheck C {} Rust {}, cache stats differ: {}, CheckZeroRef C {} Rust {}):\n  C    {:?}\n  Rust {:?}",
        c.debug_check, r.debug_check, cache_differs, c.check_zero_ref, r.check_zero_ref, cc, rc
    ))
}

/// Parameters of a run.
#[derive(Clone, Debug)]
pub struct RunConfig {
    pub seed: u64,
    pub steps: usize,
    /// Initial number of variables passed to `Cudd_Init`.
    pub init_vars: u32,
    /// Run `Cudd_DebugCheck` on both sides every this many steps (0 = only at
    /// the end).
    pub check_every: usize,
    pub verbose: bool,
    /// Maximum number of variables created by the generator.
    pub max_vars: usize,
    /// Pool size above which dereferencing is favoured.
    pub pool_max: usize,
    /// `numSlots` and `cacheSize` arguments of `Cudd_Init`.
    pub unique_slots: u32,
    pub cache_size: u32,
}

impl RunConfig {
    pub fn new(seed: u64, steps: usize) -> RunConfig {
        RunConfig {
            seed,
            steps,
            init_vars: (seed % 4) as u32,
            check_every: 100,
            verbose: false,
            max_vars: MAX_VARS,
            pool_max: POOL_SOFT_MAX,
            unique_slots: cudd::CUDD_UNIQUE_SLOTS,
            cache_size: cudd::CUDD_CACHE_SLOTS,
        }
    }
}

/// Runs one lockstep sequence. Returns the first mismatch, if any.
pub fn run(cfg: &RunConfig) -> Result<RunStats, Mismatch> {
    let mut rng = Rng::new(cfg.seed);
    let mut c = CSide::with_sizes(cfg.init_vars, cfg.unique_slots, cfg.cache_size);
    let mut r = RSide::with_sizes(cfg.init_vars, cfg.unique_slots, cfg.cache_size);
    let seed32 = (cfg.seed % 1000) as i32 + 1;
    c.srandom(seed32);
    r.dd.srandom(seed32);
    let mut stats = RunStats::default();

    let fail = |step: usize, op: Op, what: String| Mismatch { seed: cfg.seed, step, op, what };

    let cc = c.counters();
    let rc = r.counters();
    if cc != rc {
        return Err(fail(0, Op::NewVar, format!("initial counters differ: C {:?} Rust {:?}", cc, rc)));
    }

    for step in 1..=cfg.steps {
        let nvars = r.dd.read_size() as usize;
        let op = gen_op(&mut rng, r.pool.len(), nvars, cfg.max_vars, cfg.pool_max);
        if cfg.verbose {
            eprintln!("step {} {:?}", step, op);
        }
        /* Tree(1): C would abort at mtrGroup.c:648 on an inconsistent tree. */
        let (co, ro) = if skip_tree_print(&c, &r, &op).map_err(|m| fail(step, op, m))? {
            stats.tree_print_skipped += 1;
            (OpResult::Unit, OpResult::Unit)
        } else {
            (c.apply(&op), r.apply(&op))
        };
        match (co, ro) {
            (OpResult::Node(cn), OpResult::Node(rn)) => match (cn, rn) {
                (None, None) => {}
                (Some(cn), Some(rn)) => {
                    let n = r.dd.read_size() as usize;
                    let rows = assignments(n, cfg.seed ^ (step as u64).wrapping_mul(0x9E37_79B9));
                    let ct = c.eval_rows(cn, &rows);
                    let rt = r.eval_rows(rn, &rows);
                    if ct != rt {
                        return Err(fail(step, op, "truth tables differ".to_string()));
                    }
                    let cs = c.dag_size(cn);
                    let rs = r.dd.dag_size(rn);
                    if cs != rs {
                        return Err(fail(step, op, format!("DagSize C {} Rust {}", cs, rs)));
                    }
                }
                (cn, rn) => {
                    return Err(fail(step, op, format!("NULL mismatch: C {:?} Rust {:?}", cn.is_some(), rn.is_some())))
                }
            },
            (OpResult::Scalar(cs), OpResult::Scalar(rs)) => {
                if cs != rs {
                    if cfg.verbose {
                        if let Some(a) = op.first_operand() {
                            let (cd, rd) = (c.dump(a), r.dump(a));
                            eprintln!("operand listing C:\n{}operand listing Rust:\n{}", cd, rd);
                            if cd == rd {
                                eprintln!("(listings identical)");
                            }
                        }
                    }
                    return Err(fail(step, op, format!("result C {} Rust {}", cs, rs)));
                }
            }
            (OpResult::Unit, OpResult::Unit) => {}
            (co, ro) => return Err(fail(step, op, format!("result kinds differ: {:?} / {:?}", co, ro))),
        }
        let cc = c.counters();
        let rc = r.counters();
        if cc != rc {
            return Err(fail(step, op, format!("counters differ:\n  C    {:?}\n  Rust {:?}", cc, rc)));
        }
        let cs = c.soft_counters();
        let rs = r.soft_counters();
        if cs != rs {
            stats.soft_mismatches += 1;
            if stats.first_soft_mismatch.is_none() {
                stats.first_soft_mismatch = Some((step, cs, rs));
            }
        }
        if (cfg.check_every != 0 && step % cfg.check_every == 0) || step == cfg.steps {
            let cd = c.debug_check();
            let rd = r.debug_check();
            if cd != 0 || rd != 0 {
                return Err(fail(step, op, format!("DebugCheck C {} Rust {}", cd, rd)));
            }
        }
        stats.steps = step;
    }
    stats.final_counters = Some(r.counters());
    stats.final_soft = Some(r.soft_counters());
    Ok(stats)
}

/// Whether a group tree passes the assertions of `Mtr_PrintGroupedOrder`
/// (mtrGroup.c:640-649, in particular mtrGroup.c:648: every child lies
/// within its parent's level range). The core `Op::Tree(0, ..)` makes
/// groups with `Mtr_MakeGroup` directly on the manager's tree, which leaves
/// the group's `index` at 0 (only `Cudd_MakeTreeNode` sets it). A later
/// variable insertion (`cuddInsertSubtables`) runs `ddPatchTree`, which
/// moves every such group to `low = perm[index]` = `perm[0]`; the group can
/// then stick out of its parent, and printing the tree aborts C on the
/// assertion at mtrGroup.c:648 (seen at salt 82003, seed 82003901:
/// Tree(0) at step 305, NewVarAtLevel at step 385, Tree(1) at step 461).
/// The state is invalid for the C library, so such prints are skipped on
/// both sides by [`skip_tree_print`], used by every runner that applies the
/// core generator's operations.
///
/// Returns the pre-order listing `(depth, flags, low, size, index)` of the
/// Rust tree and whether it is printable.
pub fn group_tree_printable(dd: &DdManager) -> (Vec<[u32; 5]>, bool) {
    fn walk(mtr: &cudd::mtr::MtrArena, root: cudd::mtr::MtrNode, depth: u32, out: &mut Vec<[u32; 5]>) -> bool {
        let rd = &mtr[root];
        out.push([depth, rd.flags as u32, rd.low as u32, rd.size as u32, rd.index as u32]);
        let mut ok = rd.younger.is_none_or(|y| mtr[y].elder == Some(root))
            && rd.elder.is_none_or(|e| mtr[e].younger == Some(root));
        let (low, end) = (rd.low as u64, rd.low as u64 + rd.size as u64);
        let mut child = rd.child;
        while let Some(ch) = child {
            let cd = &mtr[ch];
            ok &= cd.low as u64 >= low && cd.low as u64 + cd.size as u64 <= end && cd.parent == Some(root);
            ok &= walk(mtr, ch, depth + 1, out);
            child = cd.younger;
        }
        ok
    }
    let mut out = Vec::new();
    let ok = match dd.read_tree() {
        Some(t) => walk(dd.mtr(), t, 0, &mut out),
        None => true,
    };
    (out, ok)
}

/// [`group_tree_printable`] on the C manager's tree (`struct MtrNode_`
/// read field by field: four `MtrHalfWord`s, then parent, child, elder,
/// younger).
pub fn c_group_tree_printable(c: &CSide) -> (Vec<[u32; 5]>, bool) {
    #[repr(C)]
    struct CMtr {
        flags: u32,
        low: u32,
        size: u32,
        index: u32,
        parent: *const CMtr,
        child: *const CMtr,
        elder: *const CMtr,
        younger: *const CMtr,
    }
    /// # Safety
    /// `root` points to a live node of a well-linked C group tree.
    unsafe fn walk(root: *const CMtr, depth: u32, out: &mut Vec<[u32; 5]>) -> bool {
        let rd = &*root;
        out.push([depth, rd.flags, rd.low, rd.size, rd.index]);
        let mut ok = (rd.younger.is_null() || (*rd.younger).elder == root)
            && (rd.elder.is_null() || (*rd.elder).younger == root);
        let (low, end) = (rd.low as u64, rd.low as u64 + rd.size as u64);
        let mut child = rd.child;
        while !child.is_null() {
            let cd = &*child;
            ok &= cd.low as u64 >= low && cd.low as u64 + cd.size as u64 <= end && cd.parent == root;
            ok &= walk(child, depth + 1, out);
            child = cd.younger;
        }
        ok
    }
    let mut out = Vec::new();
    // SAFETY: the tree belongs to the live C manager; MtrHalfWord is
    // uint32_t in this build (see ffi::mtr_size).
    let ok = unsafe {
        let t = ffi::Cudd_ReadTree(c.dd) as *const CMtr;
        t.is_null() || walk(t, 0, &mut out)
    };
    (out, ok)
}

/// For `Op::Tree(1, ..)` (`Cudd_PrintGroupedOrder`): compares the C and
/// Rust group trees (an error if they differ) and returns `Ok(true)` if the
/// print must be skipped on both sides because C would abort on the
/// assertion at mtrGroup.c:648 (see [`group_tree_printable`]). `Ok(false)`
/// for every other operation.
pub fn skip_tree_print(c: &CSide, r: &RSide, op: &Op) -> Result<bool, String> {
    if !matches!(op, Op::Tree(1, ..)) {
        return Ok(false);
    }
    let (rt, rok) = group_tree_printable(&r.dd);
    let (ct, cok) = c_group_tree_printable(c);
    if (&ct, cok) != (&rt, rok) {
        return Err(format!("group trees differ:\n  C    {:?} ({})\n  Rust {:?} ({})", ct, cok, rt, rok));
    }
    Ok(!rok)
}
