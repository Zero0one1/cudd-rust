//! One interface over the C library and the Rust port, so that the stress
//! workloads run the *same* sequence of CUDD calls on both.
//!
//! Every operation returns `Some(referenced result)` or `None` for C's
//! `NULL`; the caller reads the error code after a `None`.

use std::cell::Cell;
use std::os::raw::{c_int, c_void};
use std::rc::Rc;

use cudd::{CuddReorderingType, DdAop, DdManager, DdNode};

use super::cffi;
use crate::ffi;

/// Binary ADD operators used by the workloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddOp {
    Plus,
    Times,
    Max,
    Minus,
}

/// Manager counters read after each workload step. All of them are
/// deterministic functions of the call sequence in a faithful port, as long
/// as the computed table behaves the same (see the module docs of
/// [`super`]).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Snap {
    pub keys: u32,
    pub dead: u32,
    pub gcs: i32,
    pub reorderings: u32,
    pub size: i32,
}

pub trait Dd: Sized {
    type N: Copy + Eq + std::fmt::Debug;
    const NAME: &'static str;

    fn init(nvars: u32, slots: u32, cache: u32, maxmem: usize) -> Self;

    fn one(&mut self) -> Self::N;
    fn not(&self, f: Self::N) -> Self::N;
    /// `Cudd_bddIthVar` (not referenced).
    fn ith_var(&mut self, i: i32) -> Option<Self::N>;
    /// `Cudd_bddNewVar` (not referenced).
    fn new_var(&mut self) -> Option<Self::N>;
    fn r(&mut self, f: Self::N);
    fn d(&mut self, f: Self::N);

    fn and(&mut self, f: Self::N, g: Self::N) -> Option<Self::N>;
    fn or(&mut self, f: Self::N, g: Self::N) -> Option<Self::N>;
    fn xor(&mut self, f: Self::N, g: Self::N) -> Option<Self::N>;
    fn ite(&mut self, f: Self::N, g: Self::N, h: Self::N) -> Option<Self::N>;
    fn exist(&mut self, f: Self::N, cube: Self::N) -> Option<Self::N>;
    fn univ(&mut self, f: Self::N, cube: Self::N) -> Option<Self::N>;
    fn and_abs(&mut self, f: Self::N, g: Self::N, cube: Self::N) -> Option<Self::N>;
    fn xor_exist(&mut self, f: Self::N, g: Self::N, cube: Self::N) -> Option<Self::N>;
    fn and_limit(&mut self, f: Self::N, g: Self::N, limit: u32) -> Option<Self::N>;
    fn and_abs_limit(&mut self, f: Self::N, g: Self::N, cube: Self::N, limit: u32) -> Option<Self::N>;
    fn exist_limit(&mut self, f: Self::N, cube: Self::N, limit: u32) -> Option<Self::N>;
    fn compose(&mut self, f: Self::N, g: Self::N, v: i32) -> Option<Self::N>;
    fn permute(&mut self, f: Self::N, perm: &[i32]) -> Option<Self::N>;
    fn vector_compose(&mut self, f: Self::N, vector: &[Self::N]) -> Option<Self::N>;
    fn constrain(&mut self, f: Self::N, c: Self::N) -> Option<Self::N>;
    fn restrict(&mut self, f: Self::N, c: Self::N) -> Option<Self::N>;
    fn boolean_diff(&mut self, f: Self::N, x: i32) -> Option<Self::N>;
    fn cube(&mut self, idx: &[i32]) -> Option<Self::N>;
    fn bdd_to_add(&mut self, f: Self::N) -> Option<Self::N>;
    fn add_pattern(&mut self, f: Self::N) -> Option<Self::N>;
    fn add_apply(&mut self, op: AddOp, f: Self::N, g: Self::N) -> Option<Self::N>;
    fn add_exist(&mut self, f: Self::N, cube: Self::N) -> Option<Self::N>;
    fn add_threshold(&mut self, f: Self::N, v: f64) -> Option<Self::N>;

    fn dag(&mut self, f: Self::N) -> i32;
    fn minterm(&mut self, f: Self::N, n: i32) -> f64;
    fn eval(&mut self, f: Self::N, inputs: &[i32]) -> bool;
    /// Value of an ADD at a variable assignment.
    fn add_value(&mut self, f: Self::N, inputs: &[i32]) -> f64;
    fn add_permute(&mut self, f: Self::N, perm: &[i32]) -> Option<Self::N>;
    /// `Cudd_SolveEqn(f, y, G, &yIndex, n)`: the referenced consistency
    /// condition and the solution components (referenced by CUDD), or None.
    fn solve_eqn(&mut self, f: Self::N, y: Self::N, n: usize) -> Option<(Self::N, Vec<Self::N>)>;

    fn err(&mut self) -> i32;
    fn clear_err(&mut self);
    fn snap(&mut self) -> Snap;
    fn counters(&mut self) -> crate::Counters;
    fn node_count(&mut self) -> i64;
    fn mem(&mut self) -> usize;

    fn set_max_live(&mut self, n: u32);
    fn set_max_memory(&mut self, m: usize) -> usize;
    fn set_max_cache_hard(&mut self, n: u32);
    fn set_time_limit(&mut self, ms: u64);
    fn unset_time_limit(&mut self);
    fn reset_start_time(&mut self);
    /// Registers a timeout handler that counts its calls.
    fn count_timeouts(&mut self);
    fn timeout_calls(&self) -> u64;
    /// Registers a termination callback that returns true from its
    /// `after`-th call on (`None` unregisters).
    fn terminate_after(&mut self, after: Option<u64>);
    fn termination_calls(&self) -> u64;

    fn autodyn(&mut self, m: CuddReorderingType, next: u32);
    fn autodyn_disable(&mut self);
    fn set_next_reordering(&mut self, next: u32);
    /// Variable order (`perm` of every variable) and `Cudd_ReadNextReordering`.
    fn order_state(&mut self) -> (Vec<i32>, u32);
    /// `Cudd_ReadCacheLookUps`, `Cudd_ReadCacheHits`. C's hits depend on
    /// where its nodes are in memory (the computed table hashes pointers),
    /// the port's on its pseudo-addresses: the two may differ.
    fn cache_stats(&mut self) -> (f64, f64);
    fn reduce_heap(&mut self, m: CuddReorderingType) -> i32;

    fn check_zero_ref(&mut self) -> i32;
    /// Leak oracle that also holds after linear sifting (whose projection
    /// functions are no longer single nodes, so that `Cudd_CheckZeroRef` is
    /// not 0 even without leaks): returns `ReadNodeCount - (SharingSize(all
    /// projection functions) - number of projection functions with ref 1)`,
    /// i.e. the number of live nodes not reachable from a projection
    /// function. 0 when nothing but the projection functions is referenced.
    fn unreachable_live(&mut self) -> i64;
    /// `Cudd_DebugCheck | Cudd_CheckKeys` (0 when clean).
    fn debug_check(&mut self) -> i32;
    /// Like [`Dd::debug_check`], also returning what the two functions
    /// printed (on `err` and `out`).
    fn debug_check_text(&mut self) -> (i32, String);
}

/* ------------------------------------------------------------------------ */
/* C                                                                        */
/* ------------------------------------------------------------------------ */

type CN = *mut ffi::DdNode;

pub struct CDd {
    pub dd: *mut ffi::DdManager,
    devnull: *mut ffi::FILE,
    timeouts: Box<Cell<u64>>,
    term: Box<(Cell<u64>, Cell<u64>)>,
}

unsafe extern "C" fn c_timeout(_dd: *mut ffi::DdManager, arg: *mut c_void) {
    let c = &*(arg as *const Cell<u64>);
    c.set(c.get() + 1);
}

unsafe extern "C" fn c_terminate(arg: *const c_void) -> c_int {
    let (calls, after) = &*(arg as *const (Cell<u64>, Cell<u64>));
    calls.set(calls.get() + 1);
    (calls.get() >= after.get()) as c_int
}

fn aop_c(op: AddOp) -> cffi::DdAop {
    match op {
        AddOp::Plus => cffi::Cudd_addPlus,
        AddOp::Times => cffi::Cudd_addTimes,
        AddOp::Max => cffi::Cudd_addMaximum,
        AddOp::Minus => cffi::Cudd_addMinus,
    }
}

macro_rules! cres {
    ($e:expr) => {{
        // SAFETY: every handle passed in is a live node of this manager.
        let r: CN = unsafe { $e };
        if r.is_null() {
            None
        } else {
            // SAFETY: r is a live node.
            unsafe { ffi::Cudd_Ref(r) };
            Some(r)
        }
    }};
}

impl Drop for CDd {
    fn drop(&mut self) {
        // SAFETY: the manager is quit once; the FILE outlives it.
        unsafe {
            ffi::Cudd_Quit(self.dd);
            cffi::fclose(self.devnull);
        }
    }
}

impl Dd for CDd {
    type N = CN;
    const NAME: &'static str = "C";

    fn init(nvars: u32, slots: u32, cache: u32, maxmem: usize) -> CDd {
        // SAFETY: plain C calls.
        unsafe {
            let dd = ffi::Cudd_Init(nvars, 0, slots, cache, maxmem);
            assert!(!dd.is_null());
            let devnull = cffi::fopen(c"/dev/null".as_ptr(), c"w".as_ptr());
            assert!(!devnull.is_null());
            cffi::Cudd_SetStdout(dd, devnull);
            cffi::Cudd_SetStderr(dd, devnull);
            CDd { dd, devnull, timeouts: Box::new(Cell::new(0)), term: Box::new((Cell::new(0), Cell::new(u64::MAX))) }
        }
    }

    fn one(&mut self) -> CN {
        unsafe { ffi::Cudd_ReadOne(self.dd) }
    }
    fn not(&self, f: CN) -> CN {
        (f as usize ^ 1) as CN
    }
    fn ith_var(&mut self, i: i32) -> Option<CN> {
        let r = unsafe { ffi::Cudd_bddIthVar(self.dd, i) };
        (!r.is_null()).then_some(r)
    }
    fn new_var(&mut self) -> Option<CN> {
        let r = unsafe { cffi::Cudd_bddNewVar(self.dd) };
        (!r.is_null()).then_some(r)
    }
    fn r(&mut self, f: CN) {
        unsafe { ffi::Cudd_Ref(f) }
    }
    fn d(&mut self, f: CN) {
        unsafe { ffi::Cudd_RecursiveDeref(self.dd, f) }
    }
    fn and(&mut self, f: CN, g: CN) -> Option<CN> {
        cres!(ffi::Cudd_bddAnd(self.dd, f, g))
    }
    fn or(&mut self, f: CN, g: CN) -> Option<CN> {
        cres!(ffi::Cudd_bddOr(self.dd, f, g))
    }
    fn xor(&mut self, f: CN, g: CN) -> Option<CN> {
        cres!(ffi::Cudd_bddXor(self.dd, f, g))
    }
    fn ite(&mut self, f: CN, g: CN, h: CN) -> Option<CN> {
        cres!(ffi::Cudd_bddIte(self.dd, f, g, h))
    }
    fn exist(&mut self, f: CN, cube: CN) -> Option<CN> {
        cres!(cffi::Cudd_bddExistAbstract(self.dd, f, cube))
    }
    fn univ(&mut self, f: CN, cube: CN) -> Option<CN> {
        cres!(cffi::Cudd_bddUnivAbstract(self.dd, f, cube))
    }
    fn and_abs(&mut self, f: CN, g: CN, cube: CN) -> Option<CN> {
        cres!(cffi::Cudd_bddAndAbstract(self.dd, f, g, cube))
    }
    fn xor_exist(&mut self, f: CN, g: CN, cube: CN) -> Option<CN> {
        cres!(cffi::Cudd_bddXorExistAbstract(self.dd, f, g, cube))
    }
    fn and_limit(&mut self, f: CN, g: CN, limit: u32) -> Option<CN> {
        cres!(cffi::Cudd_bddAndLimit(self.dd, f, g, limit))
    }
    fn and_abs_limit(&mut self, f: CN, g: CN, cube: CN, limit: u32) -> Option<CN> {
        cres!(cffi::Cudd_bddAndAbstractLimit(self.dd, f, g, cube, limit))
    }
    fn exist_limit(&mut self, f: CN, cube: CN, limit: u32) -> Option<CN> {
        cres!(cffi::Cudd_bddExistAbstractLimit(self.dd, f, cube, limit))
    }
    fn compose(&mut self, f: CN, g: CN, v: i32) -> Option<CN> {
        cres!(cffi::Cudd_bddCompose(self.dd, f, g, v))
    }
    fn permute(&mut self, f: CN, perm: &[i32]) -> Option<CN> {
        let mut p = perm.to_vec();
        cres!(cffi::Cudd_bddPermute(self.dd, f, p.as_mut_ptr()))
    }
    fn vector_compose(&mut self, f: CN, vector: &[CN]) -> Option<CN> {
        let mut v = vector.to_vec();
        cres!(cffi::Cudd_bddVectorCompose(self.dd, f, v.as_mut_ptr()))
    }
    fn constrain(&mut self, f: CN, c: CN) -> Option<CN> {
        cres!(cffi::Cudd_bddConstrain(self.dd, f, c))
    }
    fn restrict(&mut self, f: CN, c: CN) -> Option<CN> {
        cres!(cffi::Cudd_bddRestrict(self.dd, f, c))
    }
    fn boolean_diff(&mut self, f: CN, x: i32) -> Option<CN> {
        cres!(cffi::Cudd_bddBooleanDiff(self.dd, f, x))
    }
    fn cube(&mut self, idx: &[i32]) -> Option<CN> {
        let mut v = idx.to_vec();
        cres!(cffi::Cudd_IndicesToCube(self.dd, v.as_mut_ptr(), v.len() as c_int))
    }
    fn bdd_to_add(&mut self, f: CN) -> Option<CN> {
        cres!(cffi::Cudd_BddToAdd(self.dd, f))
    }
    fn add_pattern(&mut self, f: CN) -> Option<CN> {
        cres!(cffi::Cudd_addBddPattern(self.dd, f))
    }
    fn add_apply(&mut self, op: AddOp, f: CN, g: CN) -> Option<CN> {
        cres!(cffi::Cudd_addApply(self.dd, aop_c(op), f, g))
    }
    fn add_exist(&mut self, f: CN, cube: CN) -> Option<CN> {
        cres!(cffi::Cudd_addExistAbstract(self.dd, f, cube))
    }
    fn add_threshold(&mut self, f: CN, v: f64) -> Option<CN> {
        cres!(cffi::Cudd_addBddStrictThreshold(self.dd, f, v))
    }

    fn dag(&mut self, f: CN) -> i32 {
        unsafe { ffi::Cudd_DagSize(f) }
    }
    fn minterm(&mut self, f: CN, n: i32) -> f64 {
        unsafe { ffi::Cudd_CountMinterm(self.dd, f, n) }
    }
    fn eval(&mut self, f: CN, inputs: &[i32]) -> bool {
        let mut v = inputs.to_vec();
        unsafe { ffi::Cudd_Eval(self.dd, f, v.as_mut_ptr()) == ffi::Cudd_ReadOne(self.dd) }
    }
    fn add_value(&mut self, f: CN, inputs: &[i32]) -> f64 {
        let mut v = inputs.to_vec();
        unsafe { ffi::Cudd_V(ffi::Cudd_Eval(self.dd, f, v.as_mut_ptr())) }
    }
    fn add_permute(&mut self, f: CN, perm: &[i32]) -> Option<CN> {
        let mut p = perm.to_vec();
        cres!(cffi::Cudd_addPermute(self.dd, f, p.as_mut_ptr()))
    }
    fn solve_eqn(&mut self, f: CN, y: CN, n: usize) -> Option<(CN, Vec<CN>)> {
        let mut g = vec![std::ptr::null_mut(); n];
        let mut yi: *mut c_int = std::ptr::null_mut();
        let r = cres!(cffi::Cudd_SolveEqn(self.dd, f, y, g.as_mut_ptr(), &mut yi, n as c_int));
        if !yi.is_null() {
            // SAFETY: allocated by Cudd_SolveEqn with malloc.
            unsafe { cffi::free(yi as *mut c_void) };
        }
        r.map(|r| (r, g))
    }

    fn err(&mut self) -> i32 {
        unsafe { cffi::Cudd_ReadErrorCode(self.dd) }
    }
    fn clear_err(&mut self) {
        unsafe { cffi::Cudd_ClearErrorCode(self.dd) }
    }
    fn snap(&mut self) -> Snap {
        unsafe {
            Snap {
                keys: cffi::Cudd_ReadKeys(self.dd),
                dead: cffi::Cudd_ReadDead(self.dd),
                gcs: cffi::Cudd_ReadGarbageCollections(self.dd),
                reorderings: cffi::Cudd_ReadReorderings(self.dd),
                size: cffi::Cudd_ReadSize(self.dd),
            }
        }
    }
    fn counters(&mut self) -> crate::Counters {
        unsafe {
            let dd = self.dd;
            let size = cffi::Cudd_ReadSize(dd);
            crate::Counters {
                size,
                keys: cffi::Cudd_ReadKeys(dd),
                dead: cffi::Cudd_ReadDead(dd),
                slots: cffi::Cudd_ReadSlots(dd),
                min_dead: cffi::Cudd_ReadMinDead(dd),
                garbage_collections: cffi::Cudd_ReadGarbageCollections(dd),
                peak_node_count: cffi::Cudd_ReadPeakNodeCount(dd) as i64,
                perm: (0..size).map(|i| cffi::Cudd_ReadPerm(dd, i)).collect(),
                memory_in_use_wo_cache: crate::memory_wo_cache(
                    cffi::Cudd_ReadMemoryInUse(dd),
                    crate::ffi::Cudd_ReadCacheSlots(dd),
                ),
            }
        }
    }
    fn node_count(&mut self) -> i64 {
        unsafe { cffi::Cudd_ReadNodeCount(self.dd) as i64 }
    }
    fn mem(&mut self) -> usize {
        unsafe { cffi::Cudd_ReadMemoryInUse(self.dd) }
    }

    fn set_max_live(&mut self, n: u32) {
        unsafe { cffi::Cudd_SetMaxLive(self.dd, n) }
    }
    fn set_max_memory(&mut self, m: usize) -> usize {
        unsafe { cffi::Cudd_SetMaxMemory(self.dd, m) }
    }
    fn set_max_cache_hard(&mut self, n: u32) {
        unsafe { cffi::Cudd_SetMaxCacheHard(self.dd, n) }
    }
    fn set_time_limit(&mut self, ms: u64) {
        unsafe {
            cffi::Cudd_SetTimeLimit(self.dd, ms as _);
        }
    }
    fn unset_time_limit(&mut self) {
        unsafe { cffi::Cudd_UnsetTimeLimit(self.dd) }
    }
    fn reset_start_time(&mut self) {
        unsafe { cffi::Cudd_ResetStartTime(self.dd) }
    }
    fn count_timeouts(&mut self) {
        let arg = &*self.timeouts as *const Cell<u64> as *mut c_void;
        // SAFETY: the counter is boxed and outlives the manager.
        unsafe { cffi::Cudd_RegisterTimeoutHandler(self.dd, Some(c_timeout), arg) }
    }
    fn timeout_calls(&self) -> u64 {
        self.timeouts.get()
    }
    fn terminate_after(&mut self, after: Option<u64>) {
        match after {
            None => unsafe { cffi::Cudd_UnregisterTerminationCallback(self.dd) },
            Some(k) => {
                self.term.0.set(0);
                self.term.1.set(k);
                let arg = &*self.term as *const (Cell<u64>, Cell<u64>) as *const c_void;
                // SAFETY: the state is boxed and outlives the manager.
                unsafe { cffi::Cudd_RegisterTerminationCallback(self.dd, Some(c_terminate), arg) }
            }
        }
    }
    fn termination_calls(&self) -> u64 {
        self.term.0.get()
    }

    fn autodyn(&mut self, m: CuddReorderingType, next: u32) {
        unsafe {
            cffi::Cudd_AutodynEnable(self.dd, m as c_int);
            cffi::Cudd_SetNextReordering(self.dd, next);
        }
    }
    fn autodyn_disable(&mut self) {
        unsafe { cffi::Cudd_AutodynDisable(self.dd) }
    }
    fn set_next_reordering(&mut self, next: u32) {
        unsafe { cffi::Cudd_SetNextReordering(self.dd, next) }
    }
    fn order_state(&mut self) -> (Vec<i32>, u32) {
        // SAFETY: read-only accessors on a live manager.
        unsafe {
            let perm = (0..cffi::Cudd_ReadSize(self.dd)).map(|i| cffi::Cudd_ReadPerm(self.dd, i)).collect();
            (perm, cffi::Cudd_ReadNextReordering(self.dd))
        }
    }
    fn cache_stats(&mut self) -> (f64, f64) {
        // SAFETY: read-only accessors on a live manager.
        unsafe { (crate::ffi::Cudd_ReadCacheLookUps(self.dd), crate::ffi::Cudd_ReadCacheHits(self.dd)) }
    }
    fn reduce_heap(&mut self, m: CuddReorderingType) -> i32 {
        unsafe { cffi::Cudd_ReduceHeap(self.dd, m as c_int, 0) }
    }
    fn check_zero_ref(&mut self) -> i32 {
        unsafe { cffi::Cudd_CheckZeroRef(self.dd) }
    }
    fn unreachable_live(&mut self) -> i64 {
        c_unreachable_live(self.dd)
    }
    fn debug_check(&mut self) -> i32 {
        unsafe { cffi::Cudd_DebugCheck(self.dd) | cffi::Cudd_CheckKeys(self.dd) }
    }
    fn debug_check_text(&mut self) -> (i32, String) {
        c_debug_check_text(self.dd)
    }
}

/// `Cudd_DebugCheck | Cudd_CheckKeys` on a C manager, with what they print
/// on the manager's `out` and `err` captured (both restored afterwards).
pub fn c_debug_check_text(dd: *mut ffi::DdManager) -> (i32, String) {
    // SAFETY: a temporary FILE we own; the manager's streams are restored
    // before it is closed.
    unsafe {
        let (out0, err0) = (cffi::Cudd_ReadStdout(dd), cffi::Cudd_ReadStderr(dd));
        let tmp = ffi::tmpfile();
        assert!(!tmp.is_null());
        cffi::Cudd_SetStdout(dd, tmp);
        cffi::Cudd_SetStderr(dd, tmp);
        let rc = cffi::Cudd_DebugCheck(dd) | cffi::Cudd_CheckKeys(dd);
        cffi::Cudd_SetStdout(dd, out0);
        cffi::Cudd_SetStderr(dd, err0);
        ffi::fflush(tmp);
        ffi::rewind(tmp);
        let mut out = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let k = ffi::fread(buf.as_mut_ptr() as *mut c_void, 1, buf.len(), tmp);
            if k == 0 {
                break;
            }
            out.extend_from_slice(&buf[..k]);
        }
        ffi::fclose(tmp);
        (rc, strip_chain_lengths(&String::from_utf8_lossy(&out)))
    }
}

/// [`Dd::unreachable_live`] on a C manager.
pub fn c_unreachable_live(dd: *mut ffi::DdManager) -> i64 {
    // SAFETY: plain C calls; the projection functions are live nodes.
    unsafe {
        let n = cffi::Cudd_ReadSize(dd);
        let mut vars: Vec<CN> = (0..n).map(|i| ffi::Cudd_bddIthVar(dd, i)).collect();
        let isolated = vars.iter().filter(|&&v| ffi::node_ref(v) == 1).count() as i64;
        let sharing = cffi::Cudd_SharingSize(vars.as_mut_ptr(), n) as i64;
        cffi::Cudd_ReadNodeCount(dd) as i64 - (sharing - isolated)
    }
}

/// [`Dd::unreachable_live`] on a Rust manager.
pub fn r_unreachable_live(dd: &mut DdManager) -> i64 {
    let n = dd.read_size();
    let vars: Vec<DdNode> = (0..n).map(|i| dd.bdd_ith_var(i).expect("existing variable")).collect();
    let isolated = vars.iter().filter(|&&v| dd.node_ref_count(v) == 1).count() as i64;
    let sharing = dd.sharing_size(&vars) as i64;
    dd.read_node_count() - (sharing - isolated)
}

/// Drops `Cudd_CheckKeys`'s "Average length of non-empty lists" line: the
/// unique table hashes node addresses (C) or arena indices (Rust), so chain
/// lengths legitimately differ.
pub fn strip_chain_lengths(text: &str) -> String {
    text.lines().filter(|l| !l.starts_with("Average length of non-empty lists")).map(|l| format!("{}\n", l)).collect()
}

/// [`Dd::debug_check_text`] on a Rust manager (its streams are restored).
pub fn r_debug_check_text(dd: &mut DdManager) -> (i32, String) {
    let buf = crate::SharedBuf::default();
    let out0 = dd.set_stdout(Box::new(buf.clone()));
    let err0 = dd.set_stderr(Box::new(buf.clone()));
    let rc = dd.debug_check() | dd.check_keys();
    dd.set_stdout(out0);
    dd.set_stderr(err0);
    (rc, strip_chain_lengths(&buf.text()))
}

/* ------------------------------------------------------------------------ */
/* Rust                                                                     */
/* ------------------------------------------------------------------------ */

pub struct RDd {
    pub dd: DdManager,
    timeouts: Rc<Cell<u64>>,
    term_calls: Rc<Cell<u64>>,
}

fn aop_r(op: AddOp) -> DdAop {
    match op {
        AddOp::Plus => DdAop::Plus,
        AddOp::Times => DdAop::Times,
        AddOp::Max => DdAop::Maximum,
        AddOp::Minus => DdAop::Minus,
    }
}

macro_rules! rres {
    ($s:ident, $e:expr) => {{
        let r = $e;
        if let Some(n) = r {
            $s.dd.ref_(n);
        }
        r
    }};
}

impl Dd for RDd {
    type N = DdNode;
    const NAME: &'static str = "Rust";

    fn init(nvars: u32, slots: u32, cache: u32, maxmem: usize) -> RDd {
        let mut dd = DdManager::init(nvars, 0, slots, cache, maxmem).expect("init");
        dd.set_stdout(Box::new(std::io::sink()));
        dd.set_stderr(Box::new(std::io::sink()));
        RDd { dd, timeouts: Rc::new(Cell::new(0)), term_calls: Rc::new(Cell::new(0)) }
    }

    fn one(&mut self) -> DdNode {
        self.dd.read_one()
    }
    fn not(&self, f: DdNode) -> DdNode {
        f.not()
    }
    fn ith_var(&mut self, i: i32) -> Option<DdNode> {
        self.dd.bdd_ith_var(i)
    }
    fn new_var(&mut self) -> Option<DdNode> {
        self.dd.bdd_new_var()
    }
    fn r(&mut self, f: DdNode) {
        self.dd.ref_(f)
    }
    fn d(&mut self, f: DdNode) {
        self.dd.recursive_deref(f)
    }
    fn and(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        rres!(self, self.dd.bdd_and(f, g))
    }
    fn or(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        rres!(self, self.dd.bdd_or(f, g))
    }
    fn xor(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        rres!(self, self.dd.bdd_xor(f, g))
    }
    fn ite(&mut self, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
        rres!(self, self.dd.bdd_ite(f, g, h))
    }
    fn exist(&mut self, f: DdNode, cube: DdNode) -> Option<DdNode> {
        rres!(self, self.dd.bdd_exist_abstract(f, cube))
    }
    fn univ(&mut self, f: DdNode, cube: DdNode) -> Option<DdNode> {
        rres!(self, self.dd.bdd_univ_abstract(f, cube))
    }
    fn and_abs(&mut self, f: DdNode, g: DdNode, cube: DdNode) -> Option<DdNode> {
        rres!(self, self.dd.bdd_and_abstract(f, g, cube))
    }
    fn xor_exist(&mut self, f: DdNode, g: DdNode, cube: DdNode) -> Option<DdNode> {
        rres!(self, self.dd.bdd_xor_exist_abstract(f, g, cube))
    }
    fn and_limit(&mut self, f: DdNode, g: DdNode, limit: u32) -> Option<DdNode> {
        rres!(self, self.dd.bdd_and_limit(f, g, limit))
    }
    fn and_abs_limit(&mut self, f: DdNode, g: DdNode, cube: DdNode, limit: u32) -> Option<DdNode> {
        rres!(self, self.dd.bdd_and_abstract_limit(f, g, cube, limit))
    }
    fn exist_limit(&mut self, f: DdNode, cube: DdNode, limit: u32) -> Option<DdNode> {
        rres!(self, self.dd.bdd_exist_abstract_limit(f, cube, limit))
    }
    fn compose(&mut self, f: DdNode, g: DdNode, v: i32) -> Option<DdNode> {
        rres!(self, self.dd.bdd_compose(f, g, v))
    }
    fn permute(&mut self, f: DdNode, perm: &[i32]) -> Option<DdNode> {
        rres!(self, self.dd.bdd_permute(f, perm))
    }
    fn vector_compose(&mut self, f: DdNode, vector: &[DdNode]) -> Option<DdNode> {
        rres!(self, self.dd.bdd_vector_compose(f, vector))
    }
    fn constrain(&mut self, f: DdNode, c: DdNode) -> Option<DdNode> {
        rres!(self, self.dd.bdd_constrain(f, c))
    }
    fn restrict(&mut self, f: DdNode, c: DdNode) -> Option<DdNode> {
        rres!(self, self.dd.bdd_restrict(f, c))
    }
    fn boolean_diff(&mut self, f: DdNode, x: i32) -> Option<DdNode> {
        rres!(self, self.dd.bdd_boolean_diff(f, x))
    }
    fn cube(&mut self, idx: &[i32]) -> Option<DdNode> {
        rres!(self, self.dd.indices_to_cube(idx))
    }
    fn bdd_to_add(&mut self, f: DdNode) -> Option<DdNode> {
        rres!(self, self.dd.bdd_to_add(f))
    }
    fn add_pattern(&mut self, f: DdNode) -> Option<DdNode> {
        rres!(self, self.dd.add_bdd_pattern(f))
    }
    fn add_apply(&mut self, op: AddOp, f: DdNode, g: DdNode) -> Option<DdNode> {
        rres!(self, self.dd.add_apply(aop_r(op), f, g))
    }
    fn add_exist(&mut self, f: DdNode, cube: DdNode) -> Option<DdNode> {
        rres!(self, self.dd.add_exist_abstract(f, cube))
    }
    fn add_threshold(&mut self, f: DdNode, v: f64) -> Option<DdNode> {
        rres!(self, self.dd.add_bdd_strict_threshold(f, v))
    }

    fn dag(&mut self, f: DdNode) -> i32 {
        self.dd.dag_size(f)
    }
    fn minterm(&mut self, f: DdNode, n: i32) -> f64 {
        self.dd.count_minterm(f, n)
    }
    fn eval(&mut self, f: DdNode, inputs: &[i32]) -> bool {
        self.dd.eval(f, inputs) == self.dd.read_one()
    }
    fn add_value(&mut self, f: DdNode, inputs: &[i32]) -> f64 {
        let c = self.dd.eval(f, inputs);
        self.dd.v(c)
    }
    fn add_permute(&mut self, f: DdNode, perm: &[i32]) -> Option<DdNode> {
        rres!(self, self.dd.add_permute(f, perm))
    }
    fn solve_eqn(&mut self, f: DdNode, y: DdNode, n: usize) -> Option<(DdNode, Vec<DdNode>)> {
        // Initial contents are overwritten (as in the G1b harness).
        let mut g = vec![f; n];
        let (r, _) = self.dd.solve_eqn(f, y, &mut g, n as i32);
        rres!(self, r).map(|r| (r, g))
    }

    fn err(&mut self) -> i32 {
        self.dd.read_error_code() as i32
    }
    fn clear_err(&mut self) {
        self.dd.clear_error_code()
    }
    fn snap(&mut self) -> Snap {
        Snap {
            keys: self.dd.read_keys(),
            dead: self.dd.read_dead(),
            gcs: self.dd.read_garbage_collections(),
            reorderings: self.dd.read_reorderings(),
            size: self.dd.read_size(),
        }
    }
    fn counters(&mut self) -> crate::Counters {
        let dd = &self.dd;
        let size = dd.read_size();
        crate::Counters {
            size,
            keys: dd.read_keys(),
            dead: dd.read_dead(),
            slots: dd.read_slots(),
            min_dead: dd.read_min_dead(),
            garbage_collections: dd.read_garbage_collections(),
            peak_node_count: dd.read_peak_node_count(),
            perm: (0..size).map(|i| dd.read_perm(i)).collect(),
            memory_in_use_wo_cache: crate::memory_wo_cache(dd.read_memory_in_use(), dd.read_cache_slots()),
        }
    }
    fn node_count(&mut self) -> i64 {
        self.dd.read_node_count()
    }
    fn mem(&mut self) -> usize {
        self.dd.read_memory_in_use()
    }

    fn set_max_live(&mut self, n: u32) {
        self.dd.set_max_live(n)
    }
    fn set_max_memory(&mut self, m: usize) -> usize {
        self.dd.set_max_memory(m)
    }
    fn set_max_cache_hard(&mut self, n: u32) {
        self.dd.set_max_cache_hard(n)
    }
    fn set_time_limit(&mut self, ms: u64) {
        self.dd.set_time_limit(ms);
    }
    fn unset_time_limit(&mut self) {
        self.dd.unset_time_limit()
    }
    fn reset_start_time(&mut self) {
        self.dd.reset_start_time()
    }
    fn count_timeouts(&mut self) {
        let c = self.timeouts.clone();
        self.dd.register_timeout_handler(Some(Box::new(move |_dd: &mut DdManager| c.set(c.get() + 1))));
    }
    fn timeout_calls(&self) -> u64 {
        self.timeouts.get()
    }
    fn terminate_after(&mut self, after: Option<u64>) {
        match after {
            None => self.dd.unregister_termination_callback(),
            Some(k) => {
                self.term_calls.set(0);
                let c = self.term_calls.clone();
                self.dd.register_termination_callback(Box::new(move || {
                    c.set(c.get() + 1);
                    c.get() >= k
                }));
            }
        }
    }
    fn termination_calls(&self) -> u64 {
        self.term_calls.get()
    }

    fn autodyn(&mut self, m: CuddReorderingType, next: u32) {
        self.dd.autodyn_enable(m);
        self.dd.set_next_reordering(next);
    }
    fn autodyn_disable(&mut self) {
        self.dd.autodyn_disable()
    }
    fn set_next_reordering(&mut self, next: u32) {
        self.dd.set_next_reordering(next)
    }
    fn order_state(&mut self) -> (Vec<i32>, u32) {
        let perm = (0..self.dd.read_size()).map(|i| self.dd.read_perm(i)).collect();
        (perm, self.dd.read_next_reordering())
    }
    fn cache_stats(&mut self) -> (f64, f64) {
        (self.dd.read_cache_look_ups(), self.dd.read_cache_hits())
    }
    fn reduce_heap(&mut self, m: CuddReorderingType) -> i32 {
        self.dd.reduce_heap(m, 0)
    }
    fn check_zero_ref(&mut self) -> i32 {
        self.dd.check_zero_ref()
    }
    fn unreachable_live(&mut self) -> i64 {
        r_unreachable_live(&mut self.dd)
    }
    fn debug_check(&mut self) -> i32 {
        self.dd.debug_check() | self.dd.check_keys()
    }
    fn debug_check_text(&mut self) -> (i32, String) {
        r_debug_check_text(&mut self.dd)
    }
}
