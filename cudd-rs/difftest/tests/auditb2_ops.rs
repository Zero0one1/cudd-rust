//! AUDITB2: lockstep differential runs of the BDD operation files
//! (cuddBddAbs, cuddAndAbs, cuddCompose, cuddCof, cuddGenCof, cuddSat,
//! cuddLiteral, cuddClip, cuddEssent) against the C library, with
//! automatic sifting on (small `nextDyn`) and, per seed, a small `maxLive`
//! window or a termination callback, so that the reorder-retry loops and
//! the interrupted-NULL paths run.
//!
//! Strict: perm after every op, results (truth table + DagSize) when both
//! sides succeed, NULL-ness and error code in the no-limit mode,
//! DebugCheck/CheckKeys of both managers every few steps, and the final
//! CheckZeroRef after all pool references are dropped (a leak on a NULL path
//! shows up there). Soft: NULL-ness under limits (cache contents are
//! address-dependent in C), clipping results (they depend on the cache; we
//! only check the approximation direction).
//!
//! `CUDD_DIFFTEST_SALT` and `CUDD_DIFFTEST_SCALE` change seeds and lengths.

#![allow(non_snake_case)]

use std::cell::Cell;
use std::os::raw::{c_int, c_uint, c_void};
use std::rc::Rc;

use cudd::{CuddErrorType, CuddReorderingType, DdManager, DdNode, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
use difftest::ffi::{self, DdManager as CMgr, DdNode as CNode};
use difftest::Rng;

type DdThfpC = unsafe extern "C" fn(arg: *const c_void) -> c_int;

extern "C" {
    fn Cudd_AutodynEnable(dd: *mut CMgr, method: c_int);
    fn Cudd_AutodynDisable(dd: *mut CMgr);
    fn Cudd_SetNextReordering(dd: *mut CMgr, next: c_uint);
    fn Cudd_SetMaxLive(dd: *mut CMgr, m: c_uint);
    fn Cudd_ReadMaxLive(dd: *mut CMgr) -> c_uint;
    fn Cudd_RegisterTerminationCallback(dd: *mut CMgr, cb: Option<DdThfpC>, arg: *mut c_void);
    fn Cudd_UnregisterTerminationCallback(dd: *mut CMgr);
    fn Cudd_ClearErrorCode(dd: *mut CMgr);
    fn Cudd_CheckKeys(dd: *mut CMgr) -> c_int;
    fn Cudd_ReadNodeCount(dd: *mut CMgr) -> std::os::raw::c_long;
    fn free(p: *mut c_void);
    fn fault_free_list_len(dd: *const CMgr) -> usize;
    fn fault_truncate_free_list(dd: *mut CMgr, keep: usize) -> usize;

    fn Cudd_bddExistAbstract(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddExistAbstractLimit(dd: *mut CMgr, f: *mut CNode, c: *mut CNode, l: c_uint) -> *mut CNode;
    fn Cudd_bddUnivAbstract(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddXorExistAbstract(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddBooleanDiff(dd: *mut CMgr, f: *mut CNode, x: c_int) -> *mut CNode;
    fn Cudd_bddVarIsDependent(dd: *mut CMgr, f: *mut CNode, v: *mut CNode) -> c_int;
    fn Cudd_bddAndAbstract(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddAndAbstractLimit(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, c: *mut CNode, l: c_uint) -> *mut CNode;
    fn Cudd_bddCompose(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, v: c_int) -> *mut CNode;
    fn Cudd_bddVectorCompose(dd: *mut CMgr, f: *mut CNode, v: *mut *mut CNode) -> *mut CNode;
    fn Cudd_bddPermute(dd: *mut CMgr, f: *mut CNode, p: *mut c_int) -> *mut CNode;
    fn Cudd_bddSwapVariables(dd: *mut CMgr, f: *mut CNode, x: *mut *mut CNode, y: *mut *mut CNode, n: c_int) -> *mut CNode;
    fn Cudd_bddVarMap(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_SetVarMap(dd: *mut CMgr, x: *mut *mut CNode, y: *mut *mut CNode, n: c_int) -> c_int;
    fn Cudd_Cofactor(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_bddConstrain(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddRestrict(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddNPAnd(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddLICompaction(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddSqueeze(dd: *mut CMgr, l: *mut CNode, u: *mut CNode) -> *mut CNode;
    fn Cudd_bddMinimize(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_bddInterpolate(dd: *mut CMgr, l: *mut CNode, u: *mut CNode) -> *mut CNode;
    fn Cudd_bddCharToVect(dd: *mut CMgr, f: *mut CNode) -> *mut *mut CNode;
    fn Cudd_bddConstrainDecomp(dd: *mut CMgr, f: *mut CNode) -> *mut *mut CNode;
    fn Cudd_ShortestPath(dd: *mut CMgr, f: *mut CNode, w: *mut c_int, s: *mut c_int, l: *mut c_int) -> *mut CNode;
    fn Cudd_LargestCube(dd: *mut CMgr, f: *mut CNode, l: *mut c_int) -> *mut CNode;
    fn Cudd_bddMakePrime(dd: *mut CMgr, cube: *mut CNode, f: *mut CNode) -> *mut CNode;
    fn Cudd_bddMaximallyExpand(dd: *mut CMgr, lb: *mut CNode, ub: *mut CNode, f: *mut CNode) -> *mut CNode;
    fn Cudd_bddLargestPrimeUnate(dd: *mut CMgr, f: *mut CNode, p: *mut CNode) -> *mut CNode;
    fn Cudd_Decreasing(dd: *mut CMgr, f: *mut CNode, i: c_int) -> *mut CNode;
    fn Cudd_Increasing(dd: *mut CMgr, f: *mut CNode, i: c_int) -> *mut CNode;
    fn Cudd_EquivDC(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, d: *mut CNode) -> c_int;
    fn Cudd_bddLeqUnless(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, d: *mut CNode) -> c_int;
    fn Cudd_bddLiteralSetIntersection(dd: *mut CMgr, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_bddClippingAnd(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, d: c_int, dir: c_int) -> *mut CNode;
    fn Cudd_bddClippingAndAbstract(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, c: *mut CNode, d: c_int, dir: c_int) -> *mut CNode;
    fn Cudd_FindEssential(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_bddIsVarEssential(dd: *mut CMgr, f: *mut CNode, id: c_int, phase: c_int) -> c_int;

    fn Cudd_addConst(dd: *mut CMgr, c: f64) -> *mut CNode;
    fn Cudd_BddToAdd(dd: *mut CMgr, f: *mut CNode) -> *mut CNode;
    fn Cudd_addApply(dd: *mut CMgr, op: CAop, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_addPlus(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addCompose(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, v: c_int) -> *mut CNode;
    fn Cudd_addPermute(dd: *mut CMgr, f: *mut CNode, p: *mut c_int) -> *mut CNode;
    fn Cudd_addSwapVariables(dd: *mut CMgr, f: *mut CNode, x: *mut *mut CNode, y: *mut *mut CNode, n: c_int) -> *mut CNode;
    fn Cudd_addVectorCompose(dd: *mut CMgr, f: *mut CNode, v: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addGeneralVectorCompose(dd: *mut CMgr, f: *mut CNode, on: *mut *mut CNode, off: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addConstrain(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
    fn Cudd_addRestrict(dd: *mut CMgr, f: *mut CNode, c: *mut CNode) -> *mut CNode;
}

type CAop = unsafe extern "C" fn(*mut CMgr, *mut *mut CNode, *mut *mut CNode) -> *mut CNode;

/* ---- Event tracing (AUDITB2_HOOK_STEP): GC and reordering hooks ---- */

type CHook = unsafe extern "C" fn(*mut CMgr, *const std::os::raw::c_char, *mut c_void) -> c_int;
extern "C" {
    fn Cudd_AddHook(dd: *mut CMgr, f: CHook, w: c_int) -> c_int;
    fn Cudd_RemoveHook(dd: *mut CMgr, f: CHook, w: c_int) -> c_int;
    fn Cudd_ReadNextReordering(dd: *mut CMgr) -> c_uint;
    fn cuddCacheFlush(dd: *mut CMgr);
    fn Cudd_Deref(node: *mut CNode);
}

thread_local! {
    static EV_C: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    static EV_R: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

unsafe fn c_state(dd: *mut CMgr, tag: &str) -> String {
    let perm: Vec<i32> = (0..NV).map(|i| ffi::Cudd_ReadPerm(dd, i as c_int)).collect();
    format!(
        "{} keys {} dead {} next {} reord {} gc {} cache {} {} {} perm {:?}",
        tag,
        ffi::Cudd_ReadKeys(dd),
        ffi::Cudd_ReadDead(dd),
        Cudd_ReadNextReordering(dd),
        ffi::Cudd_ReadReorderings(dd),
        ffi::Cudd_ReadGarbageCollections(dd),
        ffi::Cudd_ReadCacheLookUps(dd),
        ffi::Cudd_ReadCacheHits(dd),
        ffi::Cudd_ReadCacheSlots(dd),
        perm
    )
}

fn r_state(dd: &DdManager, tag: &str) -> String {
    let perm: Vec<i32> = (0..NV).map(|i| dd.read_perm(i as i32)).collect();
    format!(
        "{} keys {} dead {} next {} reord {} gc {} cache {} {} {} perm {:?}",
        tag,
        dd.read_keys(),
        dd.read_dead(),
        dd.read_next_reordering(),
        dd.read_reorderings(),
        dd.read_garbage_collections(),
        dd.read_cache_look_ups(),
        dd.read_cache_hits(),
        dd.read_cache_slots(),
        perm
    )
}

macro_rules! chook {
    ($name:ident, $tag:expr) => {
        unsafe extern "C" fn $name(dd: *mut CMgr, _: *const std::os::raw::c_char, _: *mut c_void) -> c_int {
            let s = c_state(dd, $tag);
            EV_C.with(|e| e.borrow_mut().push(s));
            1
        }
    };
}
chook!(c_pre_gc, "preGC");
chook!(c_post_gc, "postGC");
chook!(c_pre_re, "preReorder");
chook!(c_post_re, "postReorder");

macro_rules! rhook {
    ($name:ident, $tag:expr) => {
        fn $name(dd: &mut DdManager, _: &str, _: usize) -> i32 {
            let s = r_state(dd, $tag);
            EV_R.with(|e| e.borrow_mut().push(s));
            1
        }
    };
}
rhook!(r_pre_gc, "preGC");
rhook!(r_post_gc, "postGC");
rhook!(r_pre_re, "preReorder");
rhook!(r_post_re, "postReorder");

fn hooks_on(cdd: *mut CMgr, r: &mut DdManager, on: bool) {
    use cudd::CuddHookType::*;
    let ch: [CHook; 4] = [c_pre_gc, c_post_gc, c_pre_re, c_post_re];
    let rh: [cudd::DdHfp; 4] = [r_pre_gc, r_post_gc, r_pre_re, r_post_re];
    let wh = [PreGcHook, PostGcHook, PreReorderingHook, PostReorderingHook];
    for k in 0..4 {
        unsafe {
            if on {
                Cudd_AddHook(cdd, ch[k], k as c_int);
            } else {
                Cudd_RemoveHook(cdd, ch[k], k as c_int);
            }
        }
        if on {
            r.add_hook(rh[k], wh[k]);
        } else {
            r.remove_hook(rh[k], wh[k]);
        }
    }
}

const NV: usize = 14;

/// Run the ADD ops (37..=43) with automatic reordering on. Off by default:
/// see `auditb2_add_ops_autodyn_open`.
static ADD_DYN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 0: ADD ops (37..=43) replaced by Ite; 1: ADD ops included and automatic
/// reordering off for the whole seed. ADD results depend on C's
/// address-hashed computed table (hit counts drift), and with sifting on
/// that drift moves later reorderings, so ADD ops and autodyn are not mixed
/// in the strict tests.
static ADD_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// Truth tables are compared on this many fixed pseudo-random assignments.
const TT_ROWS: usize = 1024;

fn row(m: usize, i: usize) -> i32 {
    let mut x = (m as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 32;
    ((x >> i) & 1) as i32
}
const POOL: usize = 36;
const NOPS: usize = 47;

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// Limit mode of one seed.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Plain,
    MaxLive,
    Terminate,
}

/// Termination callback (C): fires once the counter behind `arg` reaches 0.
unsafe extern "C" fn c_term(arg: *const c_void) -> c_int {
    let c = &*(arg as *const Cell<i64>);
    let v = c.get();
    c.set(v - 1);
    (v <= 0) as c_int
}

/// One operation outcome, in a side-neutral form.
#[derive(Debug, PartialEq, Clone)]
enum Out<N> {
    Node(Option<N>),
    Int(i64),
    Nodes(Option<Vec<N>>),
    NodeLen(Option<N>, i32, Vec<i32>),
    /// ADD result (compared by value table), never stored in the pool.
    Add(Option<N>),
}

struct CSide {
    dd: *mut CMgr,
    pool: Vec<*mut CNode>,
    term: Box<Cell<i64>>,
    /// Free-list cut to (re)apply right before the operation proper.
    cut: Option<usize>,
    snap: std::cell::RefCell<Vec<i64>>,
}

struct RSide {
    dd: DdManager,
    pool: Vec<DdNode>,
    term: Rc<Cell<i64>>,
    cut: Option<usize>,
    snap: Vec<i64>,
}

impl CSide {
    fn arm(&self) {
        unsafe {
            let mut v: Vec<i64> = (0..NV).map(|i| ffi::Cudd_ReadPerm(self.dd, i as c_int) as i64).collect();
            v.push(ffi::Cudd_ReadKeys(self.dd) as i64);
            v.push(ffi::Cudd_ReadDead(self.dd) as i64);
            v.push(ffi::Cudd_ReadReorderings(self.dd) as i64);
            *self.snap.borrow_mut() = v;
        }
        if let Some(k) = self.cut {
            unsafe {
                fault_truncate_free_list(self.dd, k);
                if self.term.get() == i64::MAX {
                    Cudd_SetMaxLive(self.dd, 0);
                }
            }
        }
    }
    fn var(&self, i: usize) -> *mut CNode {
        unsafe { ffi::Cudd_bddIthVar(self.dd, i as c_int) }
    }
    fn tt(&self, f: *mut CNode) -> Vec<bool> {
        let one = unsafe { ffi::Cudd_ReadOne(self.dd) };
        (0..TT_ROWS)
            .map(|m| {
                let mut a: Vec<c_int> = (0..NV).map(|i| row(m, i)).collect();
                unsafe { ffi::Cudd_Eval(self.dd, f, a.as_mut_ptr()) == one }
            })
            .collect()
    }
    fn vt(&self, f: *mut CNode) -> Vec<f64> {
        (0..TT_ROWS)
            .map(|m| {
                let mut a: Vec<c_int> = (0..NV).map(|i| row(m, i)).collect();
                unsafe { ffi::Cudd_V(ffi::Cudd_Eval(self.dd, f, a.as_mut_ptr())) }
            })
            .collect()
    }
    /// 0-1 ADD of pool BDD `j`, referenced; NULL on failure.
    fn add01(&self, j: usize) -> *mut CNode {
        unsafe {
            let r = Cudd_BddToAdd(self.dd, self.pool[j]);
            if !r.is_null() {
                ffi::Cudd_Ref(r);
            }
            r
        }
    }
    fn rref(&self, f: *mut CNode) {
        unsafe { ffi::Cudd_Ref(f) }
    }
    fn deref(&self, f: *mut CNode) {
        unsafe { ffi::Cudd_RecursiveDeref(self.dd, f) }
    }
    fn cube(&self, vars: &[usize], phase: &[bool]) -> *mut CNode {
        unsafe {
            let ml = Cudd_ReadMaxLive(self.dd);
            Cudd_SetMaxLive(self.dd, !0);
            let tm = self.term.replace(i64::MAX);
            let mut c = ffi::Cudd_ReadOne(self.dd);
            ffi::Cudd_Ref(c);
            for (k, &v) in vars.iter().enumerate().rev() {
                let mut x = self.var(v);
                if !phase[k] {
                    x = ((x as usize) ^ 1) as *mut CNode;
                }
                let n = ffi::Cudd_bddAnd(self.dd, x, c);
                assert!(!n.is_null());
                ffi::Cudd_Ref(n);
                ffi::Cudd_RecursiveDeref(self.dd, c);
                c = n;
            }
            Cudd_SetMaxLive(self.dd, ml);
            self.term.set(tm);
            c
        }
    }
}

impl RSide {
    fn arm(&mut self) {
        let mut v: Vec<i64> = (0..NV).map(|i| self.dd.read_perm(i as i32) as i64).collect();
        v.push(self.dd.read_keys() as i64);
        v.push(self.dd.read_dead() as i64);
        v.push(self.dd.read_reorderings() as i64);
        self.snap = v;
        if let Some(k) = self.cut {
            self.dd.fault_truncate_free_list(k);
            if self.term.get() == i64::MAX {
                self.dd.set_max_live(0);
            }
        }
    }
    fn var(&mut self, i: usize) -> DdNode {
        self.dd.bdd_ith_var(i as i32).unwrap()
    }
    fn tt(&self, f: DdNode) -> Vec<bool> {
        let one = self.dd.read_one();
        (0..TT_ROWS)
            .map(|m| {
                let a: Vec<i32> = (0..NV).map(|i| row(m, i)).collect();
                self.dd.eval(f, &a) == one
            })
            .collect()
    }
    fn vt(&self, f: DdNode) -> Vec<f64> {
        (0..TT_ROWS)
            .map(|m| {
                let a: Vec<i32> = (0..NV).map(|i| row(m, i)).collect();
                self.dd.v(self.dd.eval(f, &a))
            })
            .collect()
    }
    fn add01(&mut self, j: usize) -> Option<DdNode> {
        let r = self.dd.bdd_to_add(self.pool[j]);
        if let Some(r) = r {
            self.dd.ref_(r);
        }
        r
    }
    fn cube(&mut self, vars: &[usize], phase: &[bool]) -> DdNode {
        let ml = self.dd.read_max_live();
        self.dd.set_max_live(!0);
        let tm = self.term.replace(i64::MAX);
        let mut c = self.dd.read_one();
        self.dd.ref_(c);
        for (k, &v) in vars.iter().enumerate().rev() {
            let mut x = self.var(v);
            if !phase[k] {
                x = x.not();
            }
            let n = self.dd.bdd_and(x, c).unwrap();
            self.dd.ref_(n);
            self.dd.recursive_deref(c);
            c = n;
        }
        self.dd.set_max_live(ml);
        self.term.set(tm);
        c
    }
}

/// Operation parameters drawn once and applied to both sides.
#[derive(Debug, Clone)]
struct Params {
    kind: usize,
    a: usize,
    b: usize,
    c: usize,
    v: usize,
    cube_vars: Vec<usize>,
    cube_phase: Vec<bool>,
    perm: Vec<i32>,
    vec_src: Vec<Option<usize>>,
    weights: Vec<i32>,
    lim: u32,
    depth: i32,
    dir: i32,
    k: usize,
}

fn draw(rng: &mut Rng, pool_len: usize) -> Params {
    let mut kind = rng.below(NOPS);
    if (37..=43).contains(&kind) && ADD_MODE.load(std::sync::atomic::Ordering::SeqCst) == 0 && !ADD_DYN.load(std::sync::atomic::Ordering::SeqCst) {
        kind = NOPS - 1;
    }
    if let Ok(skip) = std::env::var("AUDITB2_SKIP") {
        if skip.split(',').any(|x| x.parse() == Ok(kind)) {
            kind = NOPS - 1;
        }
    }
    let mut cube_vars: Vec<usize> = (0..NV).filter(|_| rng.below(3) == 0).collect();
    if cube_vars.is_empty() {
        cube_vars.push(rng.below(NV));
    }
    let cube_phase = cube_vars.iter().map(|_| rng.below(2) == 0).collect();
    let mut perm: Vec<i32> = (0..NV as i32).collect();
    for i in (1..NV).rev() {
        let j = rng.below(i + 1);
        perm.swap(i, j);
    }
    let vec_src = (0..NV).map(|_| if rng.below(3) == 0 { Some(rng.below(pool_len)) } else { None }).collect();
    let weights = (0..NV).map(|_| rng.below(7) as i32).collect();
    Params {
        kind,
        a: rng.below(pool_len),
        b: rng.below(pool_len),
        c: rng.below(pool_len),
        v: rng.below(NV),
        cube_vars,
        cube_phase,
        perm,
        vec_src,
        weights,
        lim: rng.below(40) as u32,
        depth: rng.below(6) as i32,
        dir: rng.below(2) as i32,
        k: 1 + rng.below(NV / 2),
    }
}

/// Applies `p` on the C side. The returned nodes are referenced.
fn c_apply(s: &mut CSide, p: &Params) -> Out<*mut CNode> {
    unsafe {
        let dd = s.dd;
        let (a, b, c) = (s.pool[p.a], s.pool[p.b], s.pool[p.c]);
        let pos: Vec<bool> = vec![true; p.cube_vars.len()];
        let node = |r: *mut CNode| -> Out<*mut CNode> {
            if r.is_null() {
                Out::Node(None)
            } else {
                ffi::Cudd_Ref(r);
                Out::Node(Some(r))
            }
        };
        let with_cube = |s: &CSide, ph: &[bool], f: &mut dyn FnMut(*mut CNode) -> Out<*mut CNode>| {
            let cb = s.cube(&p.cube_vars, ph);
            s.arm();
            let o = f(cb);
            s.deref(cb);
            o
        };
        let with_lu = |s: &CSide, f: &mut dyn FnMut(*mut CNode, *mut CNode) -> Out<*mut CNode>| {
            let l = ffi::Cudd_bddAnd(dd, a, b);
            if l.is_null() {
                return Out::Node(None);
            }
            ffi::Cudd_Ref(l);
            let u = ffi::Cudd_bddOr(dd, a, b);
            if u.is_null() {
                s.deref(l);
                return Out::Node(None);
            }
            ffi::Cudd_Ref(u);
            s.arm();
            let o = f(l, u);
            s.deref(l);
            s.deref(u);
            o
        };
        let zero = ffi::Cudd_ReadLogicZero(dd);
        match p.kind {
            0 => with_cube(s, &pos, &mut |cb| node(Cudd_bddExistAbstract(dd, a, cb))),
            1 => with_cube(s, &pos, &mut |cb| node(Cudd_bddUnivAbstract(dd, a, cb))),
            2 => with_cube(s, &pos, &mut |cb| node(Cudd_bddXorExistAbstract(dd, a, b, cb))),
            3 => node(Cudd_bddBooleanDiff(dd, a, p.v as c_int)),
            4 => Out::Int(Cudd_bddVarIsDependent(dd, a, s.var(p.v)) as i64),
            5 => with_cube(s, &pos, &mut |cb| node(Cudd_bddAndAbstract(dd, a, b, cb))),
            6 => with_cube(s, &pos, &mut |cb| node(Cudd_bddAndAbstractLimit(dd, a, b, cb, p.lim))),
            7 => with_cube(s, &pos, &mut |cb| node(Cudd_bddExistAbstractLimit(dd, a, cb, p.lim))),
            8 => node(Cudd_bddCompose(dd, a, b, p.v as c_int)),
            9 => {
                let mut v: Vec<*mut CNode> = (0..NV).map(|i| p.vec_src[i].map(|j| s.pool[j]).unwrap_or(s.var(i))).collect();
                node(Cudd_bddVectorCompose(dd, a, v.as_mut_ptr()))
            }
            10 => {
                let mut pm = p.perm.clone();
                node(Cudd_bddPermute(dd, a, pm.as_mut_ptr()))
            }
            11 => {
                let mut x: Vec<*mut CNode> = (0..p.k).map(|i| s.var(i)).collect();
                let mut y: Vec<*mut CNode> = (0..p.k).map(|i| s.var(NV - p.k + i)).collect();
                node(Cudd_bddSwapVariables(dd, a, x.as_mut_ptr(), y.as_mut_ptr(), p.k as c_int))
            }
            12 => node(Cudd_bddVarMap(dd, a)),
            13 => with_cube(s, &p.cube_phase, &mut |cb| node(Cudd_Cofactor(dd, a, cb))),
            14 if b != zero => node(Cudd_bddConstrain(dd, a, b)),
            15 => node(Cudd_bddRestrict(dd, a, b)),
            16 => node(Cudd_bddNPAnd(dd, a, b)),
            17 => node(Cudd_bddLICompaction(dd, a, b)),
            18 => with_lu(s, &mut |l, u| node(Cudd_bddSqueeze(dd, l, u))),
            19 => node(Cudd_bddMinimize(dd, a, b)),
            20 => with_lu(s, &mut |l, u| node(Cudd_bddInterpolate(dd, l, u))),
            21 | 22 => {
                let arr = if p.kind == 21 { Cudd_bddCharToVect(dd, a) } else { Cudd_bddConstrainDecomp(dd, a) };
                if arr.is_null() {
                    Out::Nodes(None)
                } else {
                    let n = ffi::Cudd_ReadSize(dd) as usize;
                    let v: Vec<*mut CNode> = (0..n).map(|i| *arr.add(i)).collect();
                    free(arr as *mut c_void);
                    Out::Nodes(Some(v))
                }
            }
            23 => {
                let mut w = p.weights.clone();
                let mut sup = vec![0 as c_int; NV];
                let mut len: c_int = -7;
                let r = Cudd_ShortestPath(dd, a, w.as_mut_ptr(), sup.as_mut_ptr(), &mut len);
                if !r.is_null() {
                    ffi::Cudd_Ref(r);
                }
                Out::NodeLen((!r.is_null()).then_some(r), len, sup)
            }
            24 => {
                let mut len: c_int = -7;
                let r = Cudd_LargestCube(dd, a, &mut len);
                if !r.is_null() {
                    ffi::Cudd_Ref(r);
                }
                Out::NodeLen((!r.is_null()).then_some(r), len, vec![])
            }
            25 => {
                if a == zero {
                    return Out::Int(-1);
                }
                let mut len: c_int = 0;
                let cb = Cudd_LargestCube(dd, a, &mut len);
                if cb.is_null() {
                    return Out::Node(None);
                }
                ffi::Cudd_Ref(cb);
                let o = node(Cudd_bddMakePrime(dd, cb, a));
                s.deref(cb);
                o
            }
            26 => with_lu(s, &mut |l, u| if l == zero { Out::Int(-2) } else { node(Cudd_bddMaximallyExpand(dd, l, u, u)) }),
            27 => {
                let all: Vec<usize> = (0..NV).collect();
                let ph: Vec<bool> = p.perm.iter().map(|&x| x % 2 == 0).collect();
                let cb = s.cube(&all, &ph);
                s.arm();
                let o = node(Cudd_bddLargestPrimeUnate(dd, a, cb));
                s.deref(cb);
                o
            }
            28 => node(Cudd_Decreasing(dd, a, p.v as c_int)),
            29 => node(Cudd_Increasing(dd, a, p.v as c_int)),
            30 => Out::Int(Cudd_EquivDC(dd, a, b, c) as i64),
            31 => Out::Int(Cudd_bddLeqUnless(dd, a, b, c) as i64),
            32 => {
                let c1 = s.cube(&p.cube_vars, &p.cube_phase);
                let ph2: Vec<bool> = p.cube_phase.iter().enumerate().map(|(i, &x)| x ^ (i % 3 == 0)).collect();
                let c2 = s.cube(&p.cube_vars[p.cube_vars.len() / 2..], &ph2[p.cube_vars.len() / 2..]);
                s.arm();
                let o = node(Cudd_bddLiteralSetIntersection(dd, c1, c2));
                s.deref(c1);
                s.deref(c2);
                o
            }
            33 => node(Cudd_bddClippingAnd(dd, a, b, p.depth, p.dir)),
            34 => with_cube(s, &pos, &mut |cb| node(Cudd_bddClippingAndAbstract(dd, a, b, cb, p.depth, p.dir))),
            35 => node(Cudd_FindEssential(dd, a)),
            36 => Out::Int(Cudd_bddIsVarEssential(dd, a, p.v as c_int, p.dir) as i64),
            37..=43 => {
                // F = add(a) + add(b): a multi-valued ADD.
                let fa = s.add01(p.a);
                let fb = s.add01(p.b);
                let g = s.add01(p.c);
                let mut held: Vec<*mut CNode> = vec![fa, fb, g];
                let f = if fa.is_null() || fb.is_null() { std::ptr::null_mut() } else { Cudd_addApply(dd, Cudd_addPlus, fa, fb) };
                if !f.is_null() {
                    ffi::Cudd_Ref(f);
                }
                held.push(f);
                let mut vecs: Vec<*mut CNode> = vec![];
                let mut ok = !f.is_null() && !g.is_null();
                if ok && (p.kind == 40 || p.kind == 43) {
                    for i in 0..NV {
                        let x = match p.vec_src[i] {
                            Some(j) => s.add01(j),
                            None => {
                                let x = ffi::Cudd_addIthVar(dd, i as c_int);
                                if !x.is_null() {
                                    ffi::Cudd_Ref(x);
                                }
                                x
                            }
                        };
                        ok &= !x.is_null();
                        vecs.push(x);
                    }
                }
                let out = if !ok {
                    Out::Int(-3)
                } else {
                    s.arm();
                    let r = match p.kind {
                        37 => Cudd_addCompose(dd, f, g, p.v as c_int),
                        38 => {
                            let mut pm = p.perm.clone();
                            Cudd_addPermute(dd, f, pm.as_mut_ptr())
                        }
                        39 => {
                            // ADD projection functions are not permanent: reference them.
                            let mk = |i: usize| {
                                let n = ffi::Cudd_addIthVar(dd, i as c_int);
                                if !n.is_null() {
                                    ffi::Cudd_Ref(n);
                                }
                                n
                            };
                            let mut x: Vec<*mut CNode> = (0..p.k).map(|i| mk(i)).collect();
                            let mut y: Vec<*mut CNode> = (0..p.k).map(|i| mk(NV - p.k + i)).collect();
                            if std::env::var("AUDITB2_GC39").is_ok() {
                                ffi::cuddGarbageCollect(dd, 1);
                            }
                            if std::env::var("AUDITB2_FLUSH39").is_ok() {
                                cuddCacheFlush(dd);
                            }
                            let dbg = std::env::var("AUDITB2_DBG39").is_ok();
                            if dbg {
                                eprintln!("DBG39 before swap: DebugCheck {} k {} x {:?} y {:?}", ffi::Cudd_DebugCheck(dd), p.k,
                                    x.iter().map(|&n| ffi::Cudd_NodeReadIndex(n)).collect::<Vec<_>>(),
                                    y.iter().map(|&n| ffi::Cudd_NodeReadIndex(n)).collect::<Vec<_>>());
                            }
                            let r = if x.iter().chain(y.iter()).any(|n| n.is_null()) {
                                std::ptr::null_mut()
                            } else {
                                Cudd_addSwapVariables(dd, f, x.as_mut_ptr(), y.as_mut_ptr(), p.k as c_int)
                            };
                            if dbg {
                                eprintln!("DBG39 after swap: DebugCheck {}", ffi::Cudd_DebugCheck(dd));
                            }
                            // r may BE one of the x/y projection nodes:
                            // protect it while they are released (else it
                            // dies and the later Cudd_Ref skips the reclaim).
                            if !r.is_null() {
                                ffi::Cudd_Ref(r);
                            }
                            for n in x.into_iter().chain(y) {
                                if !n.is_null() {
                                    s.deref(n);
                                }
                            }
                            if !r.is_null() {
                                Cudd_Deref(r);
                            }
                            if dbg {
                                eprintln!("DBG39 after deref x/y: DebugCheck {}", ffi::Cudd_DebugCheck(dd));
                            }
                            r
                        }
                        40 => Cudd_addVectorCompose(dd, f, vecs.as_mut_ptr()),
                        41 => Cudd_addConstrain(dd, f, g),
                        42 => Cudd_addRestrict(dd, f, g),
                        _ => {
                            let mut off: Vec<*mut CNode> = vecs.iter().rev().cloned().collect();
                            Cudd_addGeneralVectorCompose(dd, f, vecs.as_mut_ptr(), off.as_mut_ptr())
                        }
                    };
                    if !r.is_null() {
                        ffi::Cudd_Ref(r);
                    }
                    Out::Add((!r.is_null()).then_some(r))
                };
                for x in held.into_iter().chain(vecs) {
                    if !x.is_null() {
                        s.deref(x);
                    }
                }
                out
            }
            _ => {
                // Grow the pool: ite(a, b, c).
                node(ffi::Cudd_bddIte(dd, a, b, c))
            }
        }
    }
}

/// Applies `p` on the Rust side. The returned nodes are referenced.
fn r_apply(s: &mut RSide, p: &Params) -> Out<DdNode> {
    let (a, b, c) = (s.pool[p.a], s.pool[p.b], s.pool[p.c]);
    let pos: Vec<bool> = vec![true; p.cube_vars.len()];
    fn node(dd: &mut DdManager, r: Option<DdNode>) -> Out<DdNode> {
        if let Some(r) = r {
            dd.ref_(r);
        }
        Out::Node(r)
    }
    macro_rules! with_cube {
        ($ph:expr, |$cb:ident| $e:expr) => {{
            let $cb = s.cube(&p.cube_vars, $ph);
            s.arm();
            let o = $e;
            s.dd.recursive_deref($cb);
            o
        }};
    }
    macro_rules! with_lu {
        (|$l:ident, $u:ident| $e:expr) => {{
            match s.dd.bdd_and(a, b) {
                None => Out::Node(None),
                Some($l) => {
                    s.dd.ref_($l);
                    match s.dd.bdd_or(a, b) {
                        None => {
                            s.dd.recursive_deref($l);
                            Out::Node(None)
                        }
                        Some($u) => {
                            s.dd.ref_($u);
                            s.arm();
                            let o = $e;
                            s.dd.recursive_deref($l);
                            s.dd.recursive_deref($u);
                            o
                        }
                    }
                }
            }
        }};
    }
    let zero = s.dd.read_logic_zero();
    let var_v = s.var(p.v);
    match p.kind {
        0 => with_cube!(&pos, |cb| { let r = s.dd.bdd_exist_abstract(a, cb); node(&mut s.dd, r) }),
        1 => with_cube!(&pos, |cb| { let r = s.dd.bdd_univ_abstract(a, cb); node(&mut s.dd, r) }),
        2 => with_cube!(&pos, |cb| { let r = s.dd.bdd_xor_exist_abstract(a, b, cb); node(&mut s.dd, r) }),
        3 => { let r = s.dd.bdd_boolean_diff(a, p.v as i32); node(&mut s.dd, r) }
        4 => Out::Int(s.dd.bdd_var_is_dependent(a, var_v) as i64),
        5 => with_cube!(&pos, |cb| { let r = s.dd.bdd_and_abstract(a, b, cb); node(&mut s.dd, r) }),
        6 => with_cube!(&pos, |cb| { let r = s.dd.bdd_and_abstract_limit(a, b, cb, p.lim); node(&mut s.dd, r) }),
        7 => with_cube!(&pos, |cb| { let r = s.dd.bdd_exist_abstract_limit(a, cb, p.lim); node(&mut s.dd, r) }),
        8 => { let r = s.dd.bdd_compose(a, b, p.v as i32); node(&mut s.dd, r) }
        9 => {
            let v: Vec<DdNode> = (0..NV).map(|i| p.vec_src[i].map(|j| s.pool[j]).unwrap_or_else(|| s.dd.bdd_ith_var(i as i32).unwrap())).collect();
            let r = s.dd.bdd_vector_compose(a, &v);
            node(&mut s.dd, r)
        }
        10 => { let r = s.dd.bdd_permute(a, &p.perm); node(&mut s.dd, r) }
        11 => {
            let x: Vec<DdNode> = (0..p.k).map(|i| s.var(i)).collect();
            let y: Vec<DdNode> = (0..p.k).map(|i| s.var(NV - p.k + i)).collect();
            let r = s.dd.bdd_swap_variables(a, &x, &y, p.k as i32);
            node(&mut s.dd, r)
        }
        12 => { let r = s.dd.bdd_var_map(a); node(&mut s.dd, r) }
        13 => with_cube!(&p.cube_phase, |cb| { let r = s.dd.cofactor(a, cb); node(&mut s.dd, r) }),
        14 if b != zero => { let r = s.dd.bdd_constrain(a, b); node(&mut s.dd, r) }
        15 => { let r = s.dd.bdd_restrict(a, b); node(&mut s.dd, r) }
        16 => { let r = s.dd.bdd_np_and(a, b); node(&mut s.dd, r) }
        17 => { let r = s.dd.bdd_li_compaction(a, b); node(&mut s.dd, r) }
        18 => with_lu!(|l, u| { let r = s.dd.bdd_squeeze(l, u); node(&mut s.dd, r) }),
        19 => { let r = s.dd.bdd_minimize(a, b); node(&mut s.dd, r) }
        20 => with_lu!(|l, u| { let r = s.dd.bdd_interpolate(l, u); node(&mut s.dd, r) }),
        21 => Out::Nodes(s.dd.bdd_char_to_vect(a)),
        22 => Out::Nodes(s.dd.bdd_constrain_decomp(a)),
        23 => {
            let mut sup = vec![0i32; NV];
            let (r, len) = s.dd.shortest_path(a, Some(&p.weights), Some(&mut sup));
            if let Some(r) = r {
                s.dd.ref_(r);
            }
            Out::NodeLen(r, len, sup)
        }
        24 => {
            let (r, len) = s.dd.largest_cube(a);
            if let Some(r) = r {
                s.dd.ref_(r);
            }
            Out::NodeLen(r, len, vec![])
        }
        25 => {
            if a == zero {
                return Out::Int(-1);
            }
            let (cb, _) = s.dd.largest_cube(a);
            let Some(cb) = cb else { return Out::Node(None) };
            s.dd.ref_(cb);
            let r = s.dd.bdd_make_prime(cb, a);
            let o = node(&mut s.dd, r);
            s.dd.recursive_deref(cb);
            o
        }
        26 => with_lu!(|l, u| if l == zero { Out::Int(-2) } else { let r = s.dd.bdd_maximally_expand(l, u, u); node(&mut s.dd, r) }),
        27 => {
            let all: Vec<usize> = (0..NV).collect();
            let ph: Vec<bool> = p.perm.iter().map(|&x| x % 2 == 0).collect();
            let cb = s.cube(&all, &ph);
            s.arm();
            let r = s.dd.bdd_largest_prime_unate(a, cb);
            let o = node(&mut s.dd, r);
            s.dd.recursive_deref(cb);
            o
        }
        28 => { let r = s.dd.decreasing(a, p.v as i32); node(&mut s.dd, r) }
        29 => { let r = s.dd.increasing(a, p.v as i32); node(&mut s.dd, r) }
        30 => Out::Int(s.dd.equiv_dc(a, b, c) as i64),
        31 => Out::Int(s.dd.bdd_leq_unless(a, b, c) as i64),
        32 => {
            let c1 = s.cube(&p.cube_vars, &p.cube_phase);
            let ph2: Vec<bool> = p.cube_phase.iter().enumerate().map(|(i, &x)| x ^ (i % 3 == 0)).collect();
            let h = p.cube_vars.len() / 2;
            let c2 = s.cube(&p.cube_vars[h..], &ph2[h..]);
            s.arm();
            let r = s.dd.bdd_literal_set_intersection(c1, c2);
            let o = node(&mut s.dd, r);
            s.dd.recursive_deref(c1);
            s.dd.recursive_deref(c2);
            o
        }
        33 => { let r = s.dd.bdd_clipping_and(a, b, p.depth, p.dir); node(&mut s.dd, r) }
        34 => with_cube!(&pos, |cb| { let r = s.dd.bdd_clipping_and_abstract(a, b, cb, p.depth, p.dir); node(&mut s.dd, r) }),
        35 => { let r = s.dd.find_essential(a); node(&mut s.dd, r) }
        36 => Out::Int(s.dd.bdd_is_var_essential(a, p.v as i32, p.dir) as i64),
        37..=43 => {
            let fa = s.add01(p.a);
            let fb = s.add01(p.b);
            let g = s.add01(p.c);
            let mut held: Vec<Option<DdNode>> = vec![fa, fb, g];
            let f = match (fa, fb) {
                (Some(x), Some(y)) => s.dd.add_apply(cudd::DdAop::Plus, x, y),
                _ => None,
            };
            if let Some(f) = f {
                s.dd.ref_(f);
            }
            held.push(f);
            let mut vecs: Vec<Option<DdNode>> = vec![];
            let mut ok = f.is_some() && g.is_some();
            if ok && (p.kind == 40 || p.kind == 43) {
                for i in 0..NV {
                    let x = match p.vec_src[i] {
                        Some(j) => s.add01(j),
                        None => {
                            let x = s.dd.add_ith_var(i as i32);
                            if let Some(x) = x {
                                s.dd.ref_(x);
                            }
                            x
                        }
                    };
                    ok &= x.is_some();
                    vecs.push(x);
                }
            }
            let out = if !ok {
                Out::Int(-3)
            } else {
                let (f, g) = (f.unwrap(), g.unwrap());
                let vv: Vec<DdNode> = vecs.iter().map(|x| x.unwrap()).collect();
                s.arm();
                let r = match p.kind {
                    37 => s.dd.add_compose(f, g, p.v as i32),
                    38 => s.dd.add_permute(f, &p.perm),
                    39 => {
                        let mut mk = |i: usize| {
                            let n = s.dd.add_ith_var(i as i32);
                            if let Some(n) = n {
                                s.dd.ref_(n);
                            }
                            n
                        };
                        let x: Vec<Option<DdNode>> = (0..p.k).map(&mut mk).collect();
                        let y: Vec<Option<DdNode>> = (0..p.k).map(|i| mk(NV - p.k + i)).collect();
                        if std::env::var("AUDITB2_FLUSH39").is_ok() {
                            s.dd.testcudd_clear_cache_data();
                        }
                        let dbg = std::env::var("AUDITB2_DBG39").is_ok();
                        let before = if dbg { s.dd.debug_check() } else { 0 };
                        let r = if x.iter().chain(y.iter()).any(|n| n.is_none()) {
                            None
                        } else {
                            let xs: Vec<DdNode> = x.iter().map(|n| n.unwrap()).collect();
                            let ys: Vec<DdNode> = y.iter().map(|n| n.unwrap()).collect();
                            s.dd.add_swap_variables(f, &xs, &ys, p.k as i32)
                        };
                        if dbg {
                            let after = s.dd.debug_check();
                            let (da, db, df) = (s.dd.dag_size(a), s.dd.dag_size(b), s.dd.dag_size(f));
                            let dr = r.map(|r| s.dd.dag_size(r)).unwrap_or(-1);
                            eprintln!("RDBG39 k {} dag a {} b {} f {} r {} pool a {} b {} c {}: before {} after {}", p.k, da, db, df, dr, p.a, p.b, p.c, before, after);
                        }
                        // Protect r (it may be one of x/y) while x/y are released.
                        if let Some(r) = r {
                            s.dd.ref_(r);
                        }
                        for n in x.into_iter().chain(y).flatten() {
                            s.dd.recursive_deref(n);
                        }
                        if let Some(r) = r {
                            s.dd.deref(r);
                        }
                        r
                    }
                    40 => s.dd.add_vector_compose(f, &vv),
                    41 => s.dd.add_constrain(f, g),
                    42 => s.dd.add_restrict(f, g),
                    _ => {
                        let off: Vec<DdNode> = vv.iter().rev().cloned().collect();
                        s.dd.add_general_vector_compose(f, &vv, &off)
                    }
                };
                if let Some(r) = r {
                    s.dd.ref_(r);
                }
                Out::Add(r)
            };
            for x in held.into_iter().chain(vecs).flatten() {
                s.dd.recursive_deref(x);
            }
            out
        }
        _ => { let r = s.dd.bdd_ite(a, b, c); node(&mut s.dd, r) }
    }
}

const NAMES: [&str; NOPS] = [
    "ExistAbstract", "UnivAbstract", "XorExistAbstract", "BooleanDiff", "VarIsDependent",
    "AndAbstract", "AndAbstractLimit", "ExistAbstractLimit", "Compose", "VectorCompose",
    "Permute", "SwapVariables", "VarMap", "Cofactor", "Constrain", "Restrict", "NPAnd",
    "LICompaction", "Squeeze", "Minimize", "Interpolate", "CharToVect", "ConstrainDecomp",
    "ShortestPath", "LargestCube", "MakePrime", "MaximallyExpand", "LargestPrimeUnate",
    "Decreasing", "Increasing", "EquivDC", "LeqUnless", "LiteralSetIntersection",
    "ClippingAnd", "ClippingAndAbstract", "FindEssential", "IsVarEssential",
    "addCompose", "addPermute", "addSwapVariables", "addVectorCompose", "addConstrain", "addRestrict",
    "addGeneralVectorCompose", "Ite", "Ite", "Ite",
];

#[derive(Default, Debug)]
struct Stats {
    ok: Vec<usize>,
    null_both: Vec<usize>,
    null_soft: Vec<usize>,
    clip_diff: usize,
    freelist_diff: usize,
    reorders_c: u32,
}

fn c_err(dd: *mut CMgr) -> i32 {
    unsafe { ffi::Cudd_ReadErrorCode(dd) as i32 }
}

fn r_err(dd: &DdManager) -> i32 {
    match dd.read_error_code() {
        CuddErrorType::NoError => 0,
        CuddErrorType::MemoryOut => 1,
        CuddErrorType::TooManyNodes => 2,
        CuddErrorType::MaxMemExceeded => 3,
        CuddErrorType::TimeoutExpired => 4,
        CuddErrorType::Termination => 5,
        CuddErrorType::InvalidArg => 6,
        CuddErrorType::InternalError => 7,
    }
}

/// Runs one seed. Returns the stats or a mismatch description.
fn run_seed(seed: u64, steps: usize, mode: Mode, st: &mut Stats) -> Result<(), String> {
    let mut rng = Rng::new(seed);
    let cache = env_u64("AUDITB2_CACHE", 4096) as u32;
    let cdd = unsafe { ffi::Cudd_Init(NV as u32, 0, ffi::CUDD_UNIQUE_SLOTS, cache, 0) };
    let mut cs = CSide { dd: cdd, pool: vec![], term: Box::new(Cell::new(i64::MAX)), cut: None, snap: Default::default() };
    let mut rs = RSide {
        dd: DdManager::init(NV as u32, 0, CUDD_UNIQUE_SLOTS, cache, 0).unwrap(),
        pool: vec![],
        term: Rc::new(Cell::new(i64::MAX)),
        cut: None,
        snap: vec![],
    };
    let _ = CUDD_CACHE_SLOTS;
    // Initial pool: random 3-literal ites and conjunctions.
    for i in 0..POOL {
        let (x, y, z) = (rng.below(NV), rng.below(NV), rng.below(NV));
        let pc = if i < NV {
            (cs.var(i), rs.var(i))
        } else {
            let (j, k) = (rng.below(cs.pool.len()), rng.below(cs.pool.len()));
            let _ = (x, y, z);
            let neg = rng.below(2) == 1;
            unsafe {
                let mut cj = cs.pool[j];
                let mut rj = rs.pool[j];
                if neg {
                    cj = ((cj as usize) ^ 1) as *mut CNode;
                    rj = rj.not();
                }
                let op = rng.below(3);
                let c = match op {
                    0 => ffi::Cudd_bddAnd(cdd, cj, cs.pool[k]),
                    1 => ffi::Cudd_bddXor(cdd, cj, cs.pool[k]),
                    _ => ffi::Cudd_bddIte(cdd, cs.var(x), cj, cs.pool[k]),
                };
                let xv = rs.var(x);
                let r = match op {
                    0 => rs.dd.bdd_and(rj, rs.pool[k]),
                    1 => rs.dd.bdd_xor(rj, rs.pool[k]),
                    _ => rs.dd.bdd_ite(xv, rj, rs.pool[k]),
                };
                (c, r.unwrap())
            }
        };
        cs.rref(pc.0);
        rs.dd.ref_(pc.1);
        cs.pool.push(pc.0);
        rs.pool.push(pc.1);
    }
    // Variable map for VarMap: a random permutation of the variables.
    {
        let mut perm: Vec<usize> = (0..NV).collect();
        for i in (1..NV).rev() {
            let j = rng.below(i + 1);
            perm.swap(i, j);
        }
        let mut cx: Vec<*mut CNode> = (0..NV).map(|i| cs.var(i)).collect();
        let mut cy: Vec<*mut CNode> = perm.iter().map(|&i| cs.var(i)).collect();
        let rx: Vec<DdNode> = (0..NV).map(|i| rs.var(i)).collect();
        let ry: Vec<DdNode> = perm.iter().map(|&i| rs.var(i)).collect();
        let a = unsafe { Cudd_SetVarMap(cdd, cx.as_mut_ptr(), cy.as_mut_ptr(), NV as c_int) };
        let b = rs.dd.set_var_map(&rx, &ry, NV as i32);
        assert_eq!(a, b);
    }
    // Hold the ADD constants the ADD ops can produce (0..8), so that no
    // constant is created under an allocation cut: a failed cuddUniqueConst
    // corrupts the C constant table (C_DEFECTS CD-003).
    let c_consts: Vec<*mut CNode> = (0..=8)
        .map(|v| unsafe {
            let c = Cudd_addConst(cdd, v as f64);
            ffi::Cudd_Ref(c);
            c
        })
        .collect();
    let r_consts: Vec<DdNode> = (0..=8)
        .map(|v| {
            let c = rs.dd.add_const(v as f64).unwrap();
            rs.dd.ref_(c);
            c
        })
        .collect();
    let no_dyn = std::env::var("AUDITB2_NO_AUTODYN").is_ok() || ADD_MODE.load(std::sync::atomic::Ordering::SeqCst) == 1;
    unsafe {
        if !no_dyn {
            Cudd_AutodynEnable(cdd, CuddReorderingType::Sift as c_int);
        }
        let n = ffi::Cudd_ReadKeys(cdd) - ffi::Cudd_ReadDead(cdd);
        Cudd_SetNextReordering(cdd, n + 20);
    }
    if !no_dyn {
        rs.dd.autodyn_enable(CuddReorderingType::Sift);
    }
    let n = rs.dd.read_keys() - rs.dd.read_dead();
    rs.dd.set_next_reordering(n + 20);
    if mode == Mode::Terminate {
        unsafe {
            Cudd_RegisterTerminationCallback(cdd, Some(c_term), &*cs.term as *const Cell<i64> as *mut c_void);
        }
        let t = rs.term.clone();
        rs.dd.register_termination_callback(Box::new(move || {
            let v = t.get();
            t.set(v - 1);
            v <= 0
        }));
    }

    let mut fail: Option<String> = None;
    for step in 0..steps {
        let p = draw(&mut rng, cs.pool.len());
        let ctx = |msg: String| format!("seed {} mode {:?} step {} op {} ({:?}): {}", seed, mode, step, NAMES[p.kind], p, msg);
        unsafe { Cudd_ClearErrorCode(cdd) };
        rs.dd.clear_error_code();
        let limited = match mode {
            Mode::Plain => false,
            Mode::MaxLive => rng.below(2) == 0,
            Mode::Terminate => rng.below(2) == 0,
        };
        // ConstrainDecomp leaks the components already stored when it fails
        // (mirrored C leak, PROGRESS.md "cuddGenCof" notes): keep it unlimited
        // so the final CheckZeroRef == 0 stays strict for every other op.
        // GeneralVectorCompose can create new ADD constants (CD-003 under
        // a cut corrupts C's constant table), so it also runs unlimited.
        // The ADD ops (37..=43) also run unlimited unless ADD_DYN is set:
        // see auditb2_add_ops_autodyn_open.
        let add_open = ADD_DYN.load(std::sync::atomic::Ordering::SeqCst);
        let limited = limited && p.kind != 22 && p.kind != 43 && (add_open || !(37..=43).contains(&p.kind));
        let budget = if rng.below(2) == 0 { rng.below(3) } else { rng.below(12) } as u32;
        // CharToVect runs with autodyn off (C_DEFECTS CD-035: C crashes).
        if rng.below(3) == 0 {
            // Force a reordering soon: inside this operation, most likely.
            let k = rng.below(30) as u32;
            unsafe { Cudd_SetNextReordering(cdd, ffi::Cudd_ReadKeys(cdd) - ffi::Cudd_ReadDead(cdd) + k) };
            let n = rs.dd.read_keys() - rs.dd.read_dead() + k;
            rs.dd.set_next_reordering(n);
        }
        if limited {
            match mode {
                Mode::MaxLive => unsafe {
                    // Allocation number budget+1 fails (cuddAllocNode checks
                    // maxLive only when the free list is empty).
                    let (lc, lr) = (fault_free_list_len(cdd), rs.dd.fault_free_list_len());
                    if lc != lr {
                        st.freelist_diff += 1;
                    }
                    cs.cut = Some(budget as usize);
                    rs.cut = Some(budget as usize);
                    cs.arm();
                    rs.arm();
                },
                Mode::Terminate => {
                    // The callback fires at its first call: when the free
                    // list runs out (cuddAllocNode) or at a cacheMisses
                    // multiple of 2048 (checkWhetherToGiveUp).
                    cs.term.set(0);
                    rs.term.set(0);
                    cs.cut = Some(budget as usize);
                    rs.cut = Some(budget as usize);
                    cs.arm();
                    rs.arm();
                }
                Mode::Plain => {}
            }
        }
        if std::env::var("AUDITB2_TRACE").is_ok() {
            eprintln!("seed {} mode {:?} step {} op {} limited {} budget {} {:?}", seed, mode, step, NAMES[p.kind], limited, budget, p);
        }
        let dyn_off = p.kind == 21 || ((37..=43).contains(&p.kind) && !ADD_DYN.load(std::sync::atomic::Ordering::SeqCst));
        if dyn_off && !no_dyn {
            unsafe { Cudd_AutodynDisable(cdd) };
            rs.dd.autodyn_disable();
        }
        let hook_step = std::env::var("AUDITB2_HOOK_STEP").ok().and_then(|v| v.parse::<usize>().ok());
        if hook_step == Some(step) {
            EV_C.with(|e| e.borrow_mut().clear());
            EV_R.with(|e| e.borrow_mut().clear());
            hooks_on(cdd, &mut rs.dd, true);
        }
        let co = c_apply(&mut cs, &p);
        let ro = r_apply(&mut rs, &p);
        if hook_step == Some(step) {
            hooks_on(cdd, &mut rs.dd, false);
            let ec = EV_C.with(|e| e.borrow().clone());
            let er = EV_R.with(|e| e.borrow().clone());
            eprintln!("HOOK events C {} R {}", ec.len(), er.len());
            for k in 0..ec.len().max(er.len()) {
                let a = ec.get(k).cloned().unwrap_or_default();
                let b = er.get(k).cloned().unwrap_or_default();
                if a != b {
                    eprintln!("FIRST DIFF at event {}:", k);
                    for j in k.saturating_sub(3)..(k + 2).min(ec.len().max(er.len())) {
                        eprintln!("  C[{}] {}", j, ec.get(j).cloned().unwrap_or_default());
                        eprintln!("  R[{}] {}", j, er.get(j).cloned().unwrap_or_default());
                    }
                    break;
                }
            }
        }
        if dyn_off && !no_dyn {
            unsafe { Cudd_AutodynEnable(cdd, CuddReorderingType::Sift as c_int) };
            rs.dd.autodyn_enable(CuddReorderingType::Sift);
        }
        cs.cut = None;
        rs.cut = None;
        if limited {
            unsafe { Cudd_SetMaxLive(cdd, !0) };
            rs.dd.set_max_live(!0);
            cs.term.set(i64::MAX);
            rs.term.set(i64::MAX);
        }
        let (ce, re) = (c_err(cdd), r_err(&rs.dd));
        // Variable order must agree after every operation.
        let cperm: Vec<i32> = (0..NV).map(|i| unsafe { ffi::Cudd_ReadPerm(cdd, i as c_int) }).collect();
        let rperm: Vec<i32> = (0..NV).map(|i| rs.dd.read_perm(i as i32)).collect();
        if cperm != rperm && fail.is_none() {
            let post = unsafe { (ffi::Cudd_ReadKeys(cdd), ffi::Cudd_ReadDead(cdd), ffi::Cudd_ReadReorderings(cdd)) };
            let rpost = (rs.dd.read_keys(), rs.dd.read_dead(), rs.dd.read_reorderings());
            fail = Some(ctx(format!("perm C {:?} R {:?}; before op proper C {:?} R {:?}; after (keys, dead, reorderings) C {:?} R {:?}", cperm, rperm, cs.snap.borrow(), rs.snap, post, rpost)));
        }
        if std::env::var("AUDITB2_CACHECMP").is_ok() {
            let c = unsafe { (ffi::Cudd_ReadCacheLookUps(cdd), ffi::Cudd_ReadCacheHits(cdd), ffi::Cudd_ReadKeys(cdd), ffi::Cudd_ReadDead(cdd)) };
            let r = (rs.dd.read_cache_look_ups(), rs.dd.read_cache_hits(), rs.dd.read_keys(), rs.dd.read_dead());
            if c != r {
                eprintln!("CACHECMP first diff step {} op {}: (lookups, hits, keys, dead) C {:?} R {:?}; before op proper C {:?} R {:?}", step, NAMES[p.kind], c, r, cs.snap.borrow(), rs.snap);
                break;
            }
        }
        if std::env::var("AUDITB2_KEYS").is_ok() && fail.is_none() {
            let c = unsafe { (ffi::Cudd_ReadKeys(cdd), ffi::Cudd_ReadDead(cdd)) };
            let r = (rs.dd.read_keys(), rs.dd.read_dead());
            if c != r {
                fail = Some(ctx(format!("(keys, dead) C {:?} R {:?}; before op proper C {:?} R {:?}", c, r, cs.snap.borrow(), rs.snap)));
            }
        }
        // Compare and collect results to store or drop.
        let mut c_res: Vec<*mut CNode> = vec![];
        let mut r_res: Vec<DdNode> = vec![];
        let mut store = false;
        // A soft NULL-ness difference (limits hit at address-dependent
        // points in C) leaves the two managers in different states: stop
        // the lockstep of this seed after cleaning up.
        let mut soft_stop = false;
        let cmp_nodes = |cs: &CSide, rs: &mut RSide, cn: &[*mut CNode], rn: &[DdNode], strict: bool| -> Result<(), String> {
            if cn.len() != rn.len() {
                return Err(format!("component count C {} R {}", cn.len(), rn.len()));
            }
            for (k, (&c, &r)) in cn.iter().zip(rn).enumerate() {
                let (tc, tr) = (cs.tt(c), rs.tt(r));
                let (dc, dr) = (unsafe { ffi::Cudd_DagSize(c) }, rs.dd.dag_size(r));
                if strict && (tc != tr || dc != dr) {
                    return Err(format!("component {} differs: dag C {} R {}, tt equal {}", k, dc, dr, tc == tr));
                }
            }
            Ok(())
        };
        let is_clip = p.kind == 33 || p.kind == 34;
        match (&co, &ro) {
            (Out::Node(cn), Out::Node(rn)) => match (cn, rn) {
                (Some(c), Some(r)) => {
                    if is_clip {
                        let (tc, tr) = (cs.tt(*c), rs.tt(*r));
                        if tc != tr {
                            st.clip_diff += 1;
                        }
                        // Direction check on the Rust side: 0 under, 1 over.
                        let a = rs.tt(rs.pool[p.a]);
                        let b = rs.tt(rs.pool[p.b]);
                        for m in 0..tr.len() {
                            let ab = a[m] && b[m];
                            if p.kind == 33 && ((p.dir == 0 && tr[m] && !ab) || (p.dir == 1 && ab && !tr[m])) && fail.is_none() {
                                fail = Some(ctx("clipping direction violated".into()));
                            }
                        }
                    } else if let Err(e) = cmp_nodes(&cs, &mut rs, &[*c], &[*r], true) {
                        fail.get_or_insert(ctx(e));
                    }
                    st.ok[p.kind] += 1;
                    c_res.push(*c);
                    r_res.push(*r);
                    store = !is_clip;
                }
                (None, None) => {
                    st.null_both[p.kind] += 1;
                    if ce != re && fail.is_none() {
                        fail = Some(ctx(format!("error code C {} R {}", ce, re)));
                    }
                }
                _ => {
                    if let Some(c) = cn {
                        c_res.push(*c);
                    }
                    if let Some(r) = rn {
                        r_res.push(*r);
                    }
                    if limited {
                        st.null_soft[p.kind] += 1;
                        soft_stop = true;
                    } else if fail.is_none() {
                        fail = Some(ctx(format!("NULL-ness C {:?} R {:?} err C {} R {}", cn.is_some(), rn.is_some(), ce, re)));
                    }
                }
            },
            (Out::Int(a), Out::Int(b)) => {
                st.ok[p.kind] += 1;
                if a != b && !limited && fail.is_none() {
                    fail = Some(ctx(format!("int C {} R {}", a, b)));
                }
            }
            (Out::Nodes(cn), Out::Nodes(rn)) => match (cn, rn) {
                (Some(c), Some(r)) => {
                    st.ok[p.kind] += 1;
                    if let Err(e) = cmp_nodes(&cs, &mut rs, c, r, true) {
                        fail.get_or_insert(ctx(e));
                    }
                    c_res.extend(c);
                    r_res.extend(r);
                }
                (None, None) => {
                    st.null_both[p.kind] += 1;
                    if ce != re && fail.is_none() {
                        fail = Some(ctx(format!("error code C {} R {}", ce, re)));
                    }
                }
                _ => {
                    if let Some(c) = cn {
                        c_res.extend(c);
                    }
                    if let Some(r) = rn {
                        r_res.extend(r);
                    }
                    if limited {
                        st.null_soft[p.kind] += 1;
                        soft_stop = true;
                    } else if fail.is_none() {
                        fail = Some(ctx("NULL-ness (vector)".into()));
                    }
                }
            },
            (Out::NodeLen(cn, cl, csup), Out::NodeLen(rn, rl, rsup)) => {
                match (cn, rn) {
                    (Some(c), Some(r)) => {
                        st.ok[p.kind] += 1;
                        if let Err(e) = cmp_nodes(&cs, &mut rs, &[*c], &[*r], true) {
                            fail.get_or_insert(ctx(e));
                        }
                        if (cl != rl || csup != rsup) && fail.is_none() {
                            fail = Some(ctx(format!("len/support C {} {:?} R {} {:?}", cl, csup, rl, rsup)));
                        }
                        c_res.push(*c);
                        r_res.push(*r);
                    }
                    (None, None) => st.null_both[p.kind] += 1,
                    _ => {
                        if let Some(c) = cn {
                            c_res.push(*c);
                        }
                        if let Some(r) = rn {
                            r_res.push(*r);
                        }
                        if limited {
                            st.null_soft[p.kind] += 1;
                            soft_stop = true;
                        } else if fail.is_none() {
                            fail = Some(ctx("NULL-ness (path)".into()));
                        }
                    }
                }
            }
            (Out::Add(cn), Out::Add(rn)) => match (cn, rn) {
                (Some(c), Some(r)) => {
                    st.ok[p.kind] += 1;
                    let (vc, vr) = (cs.vt(*c), rs.vt(*r));
                    let (dc, dr) = (unsafe { ffi::Cudd_DagSize(*c) }, rs.dd.dag_size(*r));
                    if (vc != vr || dc != dr) && fail.is_none() {
                        fail = Some(ctx(format!("ADD differs: dag C {} R {}, values equal {}", dc, dr, vc == vr)));
                    }
                    c_res.push(*c);
                    r_res.push(*r);
                }
                (None, None) => {
                    st.null_both[p.kind] += 1;
                    if ce != re && fail.is_none() {
                        fail = Some(ctx(format!("error code C {} R {}", ce, re)));
                    }
                }
                _ => {
                    if let Some(c) = cn {
                        c_res.push(*c);
                    }
                    if let Some(r) = rn {
                        r_res.push(*r);
                    }
                    if limited {
                        st.null_soft[p.kind] += 1;
                        soft_stop = true;
                    } else if fail.is_none() {
                        fail = Some(ctx("NULL-ness (ADD)".into()));
                    }
                }
            },
            _ => {
                if fail.is_none() {
                    fail = Some(ctx(format!("shape C {:?} R {:?}", std::mem::discriminant(&co), std::mem::discriminant(&ro))));
                }
            }
        }
        // Store single results in the pool (same slot both sides) or drop.
        if store && c_res.len() == 1 && r_res.len() == 1 {
            let slot = rng.below(POOL - NV) + NV;
            cs.deref(cs.pool[slot]);
            rs.dd.recursive_deref(rs.pool[slot]);
            cs.pool[slot] = c_res[0];
            rs.pool[slot] = r_res[0];
        } else {
            for c in c_res {
                cs.deref(c);
            }
            for r in r_res {
                rs.dd.recursive_deref(r);
            }
        }
        if step % 25 == 0 || step + 1 == steps || std::env::var("AUDITB2_CHECK_EVERY").is_ok() {
            let (dc, kc) = unsafe { (ffi::Cudd_DebugCheck(cdd), Cudd_CheckKeys(cdd)) };
            let (dr, kr) = (rs.dd.debug_check(), rs.dd.check_keys());
            if (dc != 0 || kc != 0 || dr != 0 || kr != 0) && fail.is_none() {
                fail = Some(ctx(format!("DebugCheck/CheckKeys C {} {} R {} {}", dc, kc, dr, kr)));
            }
            let (nc, nr) = (unsafe { Cudd_ReadNodeCount(cdd) }, rs.dd.read_node_count());
            if nc != nr && fail.is_none() && mode == Mode::Plain {
                fail = Some(ctx(format!("NodeCount C {} R {}", nc, nr)));
            }
        }
        if fail.is_some() || soft_stop {
            break;
        }
    }
    st.reorders_c += unsafe { ffi::Cudd_ReadReorderings(cdd) };
    // Drop everything and compare leaks.
    if mode == Mode::Terminate {
        unsafe { Cudd_UnregisterTerminationCallback(cdd) };
        rs.dd.unregister_termination_callback();
    }
    for c in std::mem::take(&mut cs.pool) {
        cs.deref(c);
    }
    for r in rs.pool.drain(..) {
        rs.dd.recursive_deref(r);
    }
    for c in c_consts {
        cs.deref(c);
    }
    for c in r_consts {
        rs.dd.recursive_deref(c);
    }
    let zc = unsafe { ffi::Cudd_CheckZeroRef(cdd) };
    let zr = rs.dd.check_zero_ref();
    unsafe { ffi::Cudd_Quit(cdd) };
    if let Some(f) = fail {
        return Err(f);
    }
    if zc != zr || zr != 0 {
        return Err(format!("seed {} mode {:?}: CheckZeroRef C {} R {}", seed, mode, zc, zr));
    }
    Ok(())
}

fn run_modes(seeds: std::ops::Range<u64>, steps: usize) {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1) as usize;
    let mut st = Stats { ok: vec![0; NOPS], null_both: vec![0; NOPS], null_soft: vec![0; NOPS], ..Default::default() };
    let mut errs = vec![];
    for seed in seeds {
        let mode = match seed % 3 {
            0 => Mode::Plain,
            1 => Mode::MaxLive,
            _ => Mode::Terminate,
        };
        if let Err(e) = run_seed(seed + salt * 1000, steps * scale, mode, &mut st) {
            errs.push(e);
        }
    }
    for k in 0..NOPS - 3 {
        eprintln!("{:24} ok {:5} null-both {:4} null-soft {:4}", NAMES[k], st.ok[k], st.null_both[k], st.null_soft[k]);
    }
    eprintln!("clip results differing from C: {}; free-list length differences {}; C reorderings {}", st.clip_diff, st.freelist_diff, st.reorders_c);
    for e in &errs {
        eprintln!("MISMATCH {}", e);
    }
    assert!(errs.is_empty(), "{} mismatching seeds", errs.len());
}

#[test]
fn auditb2_ops_lockstep() {
    run_modes(1..61, 300);
}

/// All ops including the ADD ones, automatic reordering off.
#[test]
fn auditb2_ops_lockstep_add_no_autodyn() {
    ADD_MODE.store(1, std::sync::atomic::Ordering::SeqCst);
    run_modes(101..131, 300);
}

/// ADD operations with sifting inside them (and allocation limits). Expected
/// to report mismatches, none of them a port bug (AUDITB2 follow-up):
/// - addVectorCompose / addGeneralVectorCompose can end with another
///   variable order than C. C itself is address-dependent here: the same
///   input gives 28..388 GC/reorder hook events over runs under ASLR (stable
///   with `setarch -R`), and Rust's outcome is one C exhibits (seed 34: 3 of
///   6 C runs equal Rust). Both caches are flushed at the same point before
///   each reordering; the hit/lookup differences come from pointer hashing
///   and pointer-order normalisation, so the retry loop's reorderings
///   (dozens per call) drift apart.
/// - CheckZeroRef leaks equal in C and Rust: CD-058 (cuddAddPermuteRecur
///   leaks T and E when cuddUniqueInter fails), mirrored.
/// (The addSwapVariables DebugCheck = 1 seen earlier was a harness bug: the
/// result can be one of the x/y projection nodes and was referenced only
/// after they were released. Fixed; the op now runs in the strict test.)
#[test]
#[ignore]
fn auditb2_add_ops_autodyn_open() {
    ADD_DYN.store(true, std::sync::atomic::Ordering::SeqCst);
    run_modes(1..61, 300);
}

/// Rust-only probe of `Cudd_bddCharToVect` when a reordering interrupts it
/// (C reads uninitialised `vect` slots there and crashes: C_DEFECTS CD-035).
/// The port leaks there, as documented, but DebugCheck/CheckKeys stay clean.
#[test]
fn auditb2_char_to_vect_reorder_probe() {
    let mut hits = 0;
    let mut leaks = 0;
    let mut bad = vec![];
    for seed in 0..40u64 {
        for k in 0..30u32 {
            let mut dd = DdManager::init(NV as u32, 0, CUDD_UNIQUE_SLOTS, 4096, 0).unwrap();
            let mut rng = Rng::new(seed);
            let mut f = dd.read_one();
            dd.ref_(f);
            for _ in 0..6 {
                let (x, y, z) = (rng.below(NV), rng.below(NV), rng.below(NV));
                let (vx, vy, vz) = (dd.bdd_ith_var(x as i32).unwrap(), dd.bdd_ith_var(y as i32).unwrap(), dd.bdd_ith_var(z as i32).unwrap());
                let cl = dd.bdd_ite(vx, vy.not(), vz).unwrap();
                dd.ref_(cl);
                let g = dd.bdd_and(f, cl).unwrap();
                dd.ref_(g);
                dd.recursive_deref(f);
                dd.recursive_deref(cl);
                f = g;
            }
            if f == dd.read_logic_zero() {
                dd.recursive_deref(f);
                continue;
            }
            dd.autodyn_enable(CuddReorderingType::Sift);
            let n = dd.read_keys() - dd.read_dead() + k;
            dd.set_next_reordering(n);
            let before = dd.read_reorderings();
            let v = dd.bdd_char_to_vect(f);
            dd.autodyn_disable();
            let reordered = dd.read_reorderings() != before;
            if let Some(v) = v {
                for x in v {
                    dd.recursive_deref(x);
                }
            }
            dd.recursive_deref(f);
            if reordered {
                hits += 1;
                let (d, c, z) = (dd.debug_check(), dd.check_zero_ref(), dd.check_zero_ref());
                let _ = c;
                let c = dd.check_keys();
                if d != 0 || c != 0 {
                    bad.push((seed, k, d, c, z));
                }
                leaks += (z != 0) as usize;
            }
        }
    }
    // CD-035 is kept faithful: the clean-up releases placeholder slots and
    // leaks filled ones, but the port must stay memory-safe and consistent.
    eprintln!("char_to_vect with reordering: {} runs, {} leaking (CD-035), {} with broken invariants: {:?}", hits, leaks, bad.len(), &bad[..bad.len().min(10)]);
    assert!(hits > 0, "no reordering happened inside bdd_char_to_vect");
    assert!(bad.is_empty());
}

/// Debug helper: first step count at which seed `AUDITB2_SEED` leaks.
#[test]
#[ignore]
fn auditb2_bisect_leak() {
    let seed = env_u64("AUDITB2_SEED", 28);
    let mode = match seed % 3 {
        0 => Mode::Plain,
        1 => Mode::MaxLive,
        _ => Mode::Terminate,
    };
    let mut st = Stats { ok: vec![0; NOPS], null_both: vec![0; NOPS], null_soft: vec![0; NOPS], ..Default::default() };
    if std::env::var("AUDITB2_ADD_DYN").is_ok() {
        ADD_DYN.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    if let Ok(n) = std::env::var("AUDITB2_EXACT") {
        let n: usize = n.parse().unwrap();
        eprintln!("exact run: {:?}", run_seed(seed, n, mode, &mut st));
        return;
    }
    for n in 1..=env_u64("AUDITB2_STEPS", 300) as usize {
        if let Err(e) = run_seed(seed, n, mode, &mut st) {
            eprintln!("first failing length {}: {}", n, e);
            return;
        }
    }
    eprintln!("no failure");
}
