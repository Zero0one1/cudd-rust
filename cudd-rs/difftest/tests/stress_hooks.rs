//! V-stress regime 5: GC and reordering hooks.
//!
//! * `hook_list_fuzz`: four hook functions per side, registered in the four
//!   hook lists at random; every call logs itself and may add hooks, remove
//!   *other* hooks (from any list, including the one being traversed) or
//!   return 0. The driver interleaves BDD/ZDD work, garbage collections and
//!   (BDD and ZDD) reorderings. The complete call sequences, return values
//!   and list memberships must be equal in C and Rust.
//! * `hook_adds_hook_during_traversal`, `hook_removes_next_hook_during_traversal`:
//!   the two traversal cases in isolation (C appends new hooks at the tail of
//!   the list it is traversing, and unlinks removed ones, so both changes are
//!   visible to the running traversal).
//! * Vetoing hooks inside automatic reordering: `runners_veto` in
//!   `stress_autodyn.rs` (the configured lockstep runners compare the hook
//!   logs).
//!
//! Not exercised: a hook removing *itself* from the list being traversed.
//! C frees the list item and then reads its `next` field
//! (`hook = hook->next` after the call, cuddTable.c:773, cuddReorder.c:164,
//! cuddZddReord.c:164): use after free.
//!
//! Seeds: `CUDD_DIFFTEST_SALT`; sizes: `CUDD_STRESS_SCALE`.

use std::cell::RefCell;
use std::os::raw::{c_char, c_int, c_void};

use cudd::{CuddHookType, CuddReorderingType, DdHfp, DdManager, DdNode};
use difftest::ffi;
use difftest::stress::cffi;
use difftest::stress::work::Rng;
use difftest::stress::{salt, scale, seed};

const LISTS: [CuddHookType; 4] =
    [CuddHookType::PreGcHook, CuddHookType::PostGcHook, CuddHookType::PreReorderingHook, CuddHookType::PostReorderingHook];

/// What a hook does when called, per side.
struct HookState {
    rng: Rng,
    log: Vec<String>,
    /// Probability (in 1/100) of each action.
    p_add: usize,
    p_remove: usize,
    p_veto: usize,
}

thread_local! {
    static ST: RefCell<Option<HookState>> = const { RefCell::new(None) };
    /// Set by the driver around `Cudd_ReduceHeap`/`Cudd_zddReduceHeap`:
    /// pre-GC hooks then do not veto (see
    /// `c_bug_gc_veto_inside_reordering`).
    static IN_REORDER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn reordering<T>(f: impl FnOnce() -> T) -> T {
    IN_REORDER.with(|r| r.set(true));
    let out = f();
    IN_REORDER.with(|r| r.set(false));
    out
}

#[derive(Clone, Copy)]
enum Act {
    Add(usize, usize),
    Remove(usize, usize),
    Veto,
    Nothing,
}

/// Logs the call of hook `i` and draws its action.
fn on_call(i: usize, s: &str, data: Option<usize>, keys: u32) -> Act {
    ST.with(|st| {
        let mut st = st.borrow_mut();
        let st = st.as_mut().expect("hook state");
        st.log.push(format!("H{} {} {:?} k{}", i, s, data, keys));
        let r = st.rng.below(100);
        let (j, w) = (st.rng.below(4), st.rng.below(4));
        if r < st.p_add {
            Act::Add(j, w)
        } else if r < st.p_add + st.p_remove {
            // Never the running hook itself (C: use after free).
            Act::Remove(if j == i { (j + 1) % 4 } else { j }, w)
        } else if r < st.p_add + st.p_remove + st.p_veto && !(s == "DD" && IN_REORDER.with(|r| r.get())) {
            Act::Veto
        } else {
            Act::Nothing
        }
    })
}

fn log(line: String) {
    if std::env::var("CUDD_STRESS_VERBOSE").is_ok_and(|v| v == "2") {
        eprintln!("{}", line);
    }
    ST.with(|st| st.borrow_mut().as_mut().expect("hook state").log.push(line));
}

/* ---- C ---------------------------------------------------------------- */

fn c_hook(i: usize, dd: *mut ffi::DdManager, s: *const c_char, data: *mut c_void) -> c_int {
    // SAFETY: s is the NUL-terminated string CUDD passes to hooks.
    let s = unsafe { std::ffi::CStr::from_ptr(s) }.to_string_lossy().into_owned();
    // A hook cannot tell a pre- from a post-reordering call, and the data of
    // the latter is a start time: reordering data is not compared (the
    // heuristic passed to pre-reordering hooks is, in stress_autodyn).
    let data = (s == "DD").then_some(data as usize);
    // SAFETY: read-only accessor.
    let act = on_call(i, &s, data, unsafe { cffi::Cudd_ReadKeys(dd) });
    // SAFETY: hook list updates on the live manager.
    unsafe {
        match act {
            Act::Add(j, w) => log(format!("  add H{} {} -> {}", j, w, cffi::Cudd_AddHook(dd, C_HOOKS[j], w as c_int))),
            Act::Remove(j, w) => log(format!("  remove H{} {} -> {}", j, w, cffi::Cudd_RemoveHook(dd, C_HOOKS[j], w as c_int))),
            Act::Veto => {
                log("  veto".to_string());
                return 0;
            }
            Act::Nothing => {}
        }
    }
    1
}

unsafe extern "C" fn c_h0(dd: *mut ffi::DdManager, s: *const c_char, d: *mut c_void) -> c_int {
    c_hook(0, dd, s, d)
}
unsafe extern "C" fn c_h1(dd: *mut ffi::DdManager, s: *const c_char, d: *mut c_void) -> c_int {
    c_hook(1, dd, s, d)
}
unsafe extern "C" fn c_h2(dd: *mut ffi::DdManager, s: *const c_char, d: *mut c_void) -> c_int {
    c_hook(2, dd, s, d)
}
unsafe extern "C" fn c_h3(dd: *mut ffi::DdManager, s: *const c_char, d: *mut c_void) -> c_int {
    c_hook(3, dd, s, d)
}
const C_HOOKS: [cffi::DdHfp; 4] = [c_h0, c_h1, c_h2, c_h3];

/* ---- Rust ------------------------------------------------------------- */

fn r_hook(i: usize, dd: &mut DdManager, s: &str, data: usize) -> i32 {
    let data = (s == "DD").then_some(data);
    match on_call(i, s, data, dd.read_keys()) {
        Act::Add(j, w) => log(format!("  add H{} {} -> {}", j, w, dd.add_hook(R_HOOKS[j], LISTS[w]))),
        Act::Remove(j, w) => log(format!("  remove H{} {} -> {}", j, w, dd.remove_hook(R_HOOKS[j], LISTS[w]))),
        Act::Veto => {
            log("  veto".to_string());
            return 0;
        }
        Act::Nothing => {}
    }
    1
}

fn r_h0(dd: &mut DdManager, s: &str, d: usize) -> i32 {
    r_hook(0, dd, s, d)
}
fn r_h1(dd: &mut DdManager, s: &str, d: usize) -> i32 {
    r_hook(1, dd, s, d)
}
fn r_h2(dd: &mut DdManager, s: &str, d: usize) -> i32 {
    r_hook(2, dd, s, d)
}
fn r_h3(dd: &mut DdManager, s: &str, d: usize) -> i32 {
    r_hook(3, dd, s, d)
}
const R_HOOKS: [DdHfp; 4] = [r_h0, r_h1, r_h2, r_h3];

/* ---- Driver ----------------------------------------------------------- */

const NV: i32 = 8;
const NZ: i32 = 6;

/// The manager operations the driver needs, on one side.
trait Side {
    type N: Copy;
    fn new() -> Self;
    fn var(&mut self, i: i32) -> Self::N;
    fn zvar(&mut self, i: i32) -> Self::N;
    fn and(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn xor(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn zunion(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn deref(&mut self, f: Self::N);
    fn zderef(&mut self, f: Self::N);
    fn gc(&mut self) -> i32;
    fn reduce_heap(&mut self, m: CuddReorderingType) -> i32;
    fn zdd_reduce_heap(&mut self, m: CuddReorderingType) -> i32;
    fn add_hook(&mut self, j: usize, w: usize) -> i32;
    fn remove_hook(&mut self, j: usize, w: usize) -> i32;
    fn is_in_hook(&mut self, j: usize, w: usize) -> i32;
    /// keys, dead, GCs, reorderings, BDD order, live ZDD nodes, ZDD order.
    fn state(&mut self) -> String;
}

struct C(*mut ffi::DdManager);

impl Side for C {
    type N = *mut ffi::DdNode;
    fn new() -> C {
        // SAFETY: plain C calls.
        unsafe {
            let dd = ffi::Cudd_Init(NV as u32, NZ as u32, 256, 1 << 12, 0);
            assert!(!dd.is_null());
            C(dd)
        }
    }
    fn var(&mut self, i: i32) -> Self::N {
        // SAFETY: plain C calls on a live manager.
        unsafe {
            let v = ffi::Cudd_bddIthVar(self.0, i);
            ffi::Cudd_Ref(v);
            v
        }
    }
    fn zvar(&mut self, i: i32) -> Self::N {
        // SAFETY: as above.
        unsafe {
            let v = cffi::Cudd_zddIthVar(self.0, i);
            ffi::Cudd_Ref(v);
            v
        }
    }
    fn and(&mut self, f: Self::N, g: Self::N) -> Self::N {
        // SAFETY: f, g are live referenced nodes.
        unsafe {
            let r = ffi::Cudd_bddAnd(self.0, f, g);
            ffi::Cudd_Ref(r);
            r
        }
    }
    fn xor(&mut self, f: Self::N, g: Self::N) -> Self::N {
        // SAFETY: as above.
        unsafe {
            let r = ffi::Cudd_bddXor(self.0, f, g);
            ffi::Cudd_Ref(r);
            r
        }
    }
    fn zunion(&mut self, f: Self::N, g: Self::N) -> Self::N {
        // SAFETY: f, g are live referenced ZDD nodes.
        unsafe {
            let r = cffi::Cudd_zddUnion(self.0, f, g);
            assert!(!r.is_null());
            ffi::Cudd_Ref(r);
            r
        }
    }
    fn deref(&mut self, f: Self::N) {
        // SAFETY: f is a referenced node.
        unsafe { ffi::Cudd_RecursiveDeref(self.0, f) }
    }
    fn zderef(&mut self, f: Self::N) {
        // SAFETY: f is a referenced ZDD node.
        unsafe { cffi::Cudd_RecursiveDerefZdd(self.0, f) }
    }
    fn gc(&mut self) -> i32 {
        // SAFETY: plain C call.
        unsafe { ffi::cuddGarbageCollect(self.0, 1) }
    }
    fn reduce_heap(&mut self, m: CuddReorderingType) -> i32 {
        // SAFETY: plain C call.
        unsafe { cffi::Cudd_ReduceHeap(self.0, m as c_int, 0) }
    }
    fn zdd_reduce_heap(&mut self, m: CuddReorderingType) -> i32 {
        // SAFETY: plain C call.
        unsafe { cffi::Cudd_zddReduceHeap(self.0, m as c_int, 0) }
    }
    fn add_hook(&mut self, j: usize, w: usize) -> i32 {
        // SAFETY: plain C call.
        unsafe { cffi::Cudd_AddHook(self.0, C_HOOKS[j], w as c_int) }
    }
    fn remove_hook(&mut self, j: usize, w: usize) -> i32 {
        // SAFETY: plain C call.
        unsafe { cffi::Cudd_RemoveHook(self.0, C_HOOKS[j], w as c_int) }
    }
    fn is_in_hook(&mut self, j: usize, w: usize) -> i32 {
        // SAFETY: plain C call.
        unsafe { cffi::Cudd_IsInHook(self.0, C_HOOKS[j], w as c_int) }
    }
    fn state(&mut self) -> String {
        // SAFETY: read-only accessors.
        unsafe {
            let perm: Vec<i32> = (0..cffi::Cudd_ReadSize(self.0)).map(|i| cffi::Cudd_ReadPerm(self.0, i)).collect();
            let permz: Vec<i32> = (0..cffi::Cudd_ReadZddSize(self.0)).map(|i| cffi::Cudd_ReadPermZdd(self.0, i)).collect();
            format!(
                "k{} d{} gc{} r{} {:?} z{} {:?}",
                cffi::Cudd_ReadKeys(self.0),
                cffi::Cudd_ReadDead(self.0),
                cffi::Cudd_ReadGarbageCollections(self.0),
                cffi::Cudd_ReadReorderings(self.0),
                perm,
                cffi::Cudd_zddReadNodeCount(self.0),
                permz
            )
        }
    }
}

impl Drop for C {
    fn drop(&mut self) {
        // SAFETY: quit once.
        unsafe { ffi::Cudd_Quit(self.0) }
    }
}

struct R(DdManager);

impl Side for R {
    type N = DdNode;
    fn new() -> R {
        R(DdManager::init(NV as u32, NZ as u32, 256, 1 << 12, 0).expect("init"))
    }
    fn var(&mut self, i: i32) -> DdNode {
        let v = self.0.bdd_ith_var(i).expect("var");
        self.0.ref_(v);
        v
    }
    fn zvar(&mut self, i: i32) -> DdNode {
        let v = self.0.zdd_ith_var(i).expect("zvar");
        self.0.ref_(v);
        v
    }
    fn and(&mut self, f: DdNode, g: DdNode) -> DdNode {
        let r = self.0.bdd_and(f, g).expect("and");
        self.0.ref_(r);
        r
    }
    fn xor(&mut self, f: DdNode, g: DdNode) -> DdNode {
        let r = self.0.bdd_xor(f, g).expect("xor");
        self.0.ref_(r);
        r
    }
    fn zunion(&mut self, f: DdNode, g: DdNode) -> DdNode {
        let r = self.0.zdd_union(f, g).expect("zunion");
        self.0.ref_(r);
        r
    }
    fn deref(&mut self, f: DdNode) {
        self.0.recursive_deref(f)
    }
    fn zderef(&mut self, f: DdNode) {
        self.0.recursive_deref_zdd(f)
    }
    fn gc(&mut self) -> i32 {
        self.0.garbage_collect()
    }
    fn reduce_heap(&mut self, m: CuddReorderingType) -> i32 {
        self.0.reduce_heap(m, 0)
    }
    fn zdd_reduce_heap(&mut self, m: CuddReorderingType) -> i32 {
        self.0.zdd_reduce_heap(m, 0)
    }
    fn add_hook(&mut self, j: usize, w: usize) -> i32 {
        self.0.add_hook(R_HOOKS[j], LISTS[w])
    }
    fn remove_hook(&mut self, j: usize, w: usize) -> i32 {
        self.0.remove_hook(R_HOOKS[j], LISTS[w])
    }
    fn is_in_hook(&mut self, j: usize, w: usize) -> i32 {
        self.0.is_in_hook(R_HOOKS[j], LISTS[w])
    }
    fn state(&mut self) -> String {
        let d = &self.0;
        let perm: Vec<i32> = (0..d.read_size()).map(|i| d.read_perm(i)).collect();
        let permz: Vec<i32> = (0..d.read_zdd_size()).map(|i| d.read_perm_zdd(i)).collect();
        format!(
            "k{} d{} gc{} r{} {:?} z{} {:?}",
            d.read_keys(),
            d.read_dead(),
            d.read_garbage_collections(),
            d.read_reorderings(),
            perm,
            d.zdd_read_node_count(),
            permz
        )
    }
}

/// Runs a random driver script on one side; returns the log.
fn fuzz<S: Side>(s: u64, events: usize, p: (usize, usize, usize)) -> Vec<String> {
    ST.with(|st| {
        *st.borrow_mut() = Some(HookState { rng: Rng::new(s ^ 0x4b00c), log: Vec::new(), p_add: p.0, p_remove: p.1, p_veto: p.2 })
    });
    let mut rng = Rng::new(s);
    let mut dd = S::new();
    let vars: Vec<S::N> = (0..NV).map(|i| dd.var(i)).collect();
    let zvars: Vec<S::N> = (0..NZ).map(|i| dd.zvar(i)).collect();
    let mut pool: Vec<S::N> = Vec::new();
    let mut zpool: Vec<S::N> = Vec::new();
    for _ in 0..3 {
        let (j, w) = (rng.below(4), rng.below(4));
        let r = dd.add_hook(j, w);
        log(format!("init add H{} {} -> {}", j, w, r));
    }
    const Z_METHODS: [CuddReorderingType; 4] =
        [CuddReorderingType::Sift, CuddReorderingType::SymmSift, CuddReorderingType::Linear, CuddReorderingType::Random];
    const METHODS: [CuddReorderingType; 4] =
        [CuddReorderingType::Sift, CuddReorderingType::Window2, CuddReorderingType::SymmSift, CuddReorderingType::Window3];
    for e in 0..events {
        let ev = rng.below(10);
        let what = match ev {
            0..=2 => {
                // BDD work: a random conjunction/xor of two pool entries or
                // variables.
                let pick = |rng: &mut Rng, pool: &Vec<S::N>| {
                    if !pool.is_empty() && rng.below(2) == 0 {
                        pool[rng.below(pool.len())]
                    } else {
                        vars[rng.below(vars.len())]
                    }
                };
                let (a, b) = (pick(&mut rng, &pool), pick(&mut rng, &pool));
                let f = if rng.below(2) == 0 { dd.and(a, b) } else { dd.xor(a, b) };
                pool.push(f);
                if pool.len() > 8 {
                    let x = pool.swap_remove(rng.below(pool.len()));
                    dd.deref(x);
                }
                "bdd".to_string()
            }
            3 => {
                // ZDD work: the union of two ZDD pool entries or variables
                // (ZDD reordering is real since G4b; the ZDD order and live
                // ZDD node count are compared).
                let pick = |rng: &mut Rng, zpool: &Vec<S::N>| {
                    if !zpool.is_empty() && rng.below(2) == 0 {
                        zpool[rng.below(zpool.len())]
                    } else {
                        zvars[rng.below(zvars.len())]
                    }
                };
                let (a, b) = (pick(&mut rng, &zpool), pick(&mut rng, &zpool));
                let f = dd.zunion(a, b);
                zpool.push(f);
                if zpool.len() > 8 {
                    let x = zpool.swap_remove(rng.below(zpool.len()));
                    dd.zderef(x);
                }
                "zdd".to_string()
            }
            4 | 5 => format!("gc -> {}", dd.gc()),
            6 => {
                let m = METHODS[rng.below(METHODS.len())];
                format!("reduce_heap {:?} -> {}", m, reordering(|| dd.reduce_heap(m)))
            }
            7 => {
                let m = Z_METHODS[rng.below(Z_METHODS.len())];
                format!("zdd_reduce_heap {:?} -> {}", m, reordering(|| dd.zdd_reduce_heap(m)))
            }
            8 => {
                let (j, w) = (rng.below(4), rng.below(4));
                format!("add H{} {} -> {}", j, w, dd.add_hook(j, w))
            }
            _ => {
                let (j, w) = (rng.below(4), rng.below(4));
                format!("remove H{} {} -> {}", j, w, dd.remove_hook(j, w))
            }
        };
        let member: String =
            (0..4).flat_map(|w| (0..4).map(move |j| (j, w))).map(|(j, w)| char::from(b'0' + dd.is_in_hook(j, w) as u8)).collect();
        let st = dd.state();
        log(format!("#{} {} | {} | {}", e, what, member, st));
    }
    for f in pool {
        dd.deref(f);
    }
    for f in zpool {
        dd.zderef(f);
    }
    for f in vars {
        dd.deref(f);
    }
    for f in zvars {
        dd.zderef(f);
    }
    drop(dd);
    ST.with(|st| st.borrow_mut().take().expect("hook state").log)
}

fn compare(what: &str, c: &[String], r: &[String]) {
    if c != r {
        let i = c.iter().zip(r).position(|(a, b)| a != b).unwrap_or(c.len().min(r.len()));
        let from = i.saturating_sub(6);
        panic!(
            "{} (salt {}): hook logs differ at line {} (C {} / Rust {} lines)\n  C:\n    {}\n  Rust:\n    {}",
            what,
            salt(),
            i,
            c.len(),
            r.len(),
            c[from..(i + 3).min(c.len())].join("\n    "),
            r[from..(i + 3).min(r.len())].join("\n    ")
        );
    }
}

#[test]
fn hook_list_fuzz() {
    let mut calls = 0;
    let mut changes = 0;
    let mut zorders = 0;
    for k in 0..(40 * scale()) as u64 {
        let s = seed(900 + k);
        // Triage: STRESS_HOOK_SEED=<seed> runs one seed only.
        if std::env::var("STRESS_HOOK_SEED").is_ok_and(|v| v != s.to_string()) {
            continue;
        }
        // Mostly harmless hooks; every fourth run with frequent list changes
        // and vetoes.
        let p = if k % 4 == 3 { (25, 25, 10) } else { (8, 8, 3) };
        if std::env::var_os("CUDD_STRESS_VERBOSE").is_some() {
            eprintln!("seed {} p {:?}", s, p);
        }
        let c = fuzz::<C>(s, 120, p);
        let r = fuzz::<R>(s, 120, p);
        compare(&format!("seed {} p {:?}", s, p), &c, &r);
        calls += r.iter().filter(|l| l.starts_with('H')).count();
        changes += r.iter().filter(|l| l.starts_with("  add") || l.starts_with("  remove")).count();
        // Events after which the ZDD order is not the identity.
        let identity = format!("{:?}", (0..NZ).collect::<Vec<i32>>());
        zorders += r.iter().filter(|l| l.starts_with('#') && !l.ends_with(&identity)).count();
    }
    eprintln!("hook_list_fuzz: {} hook calls, {} list changes inside hooks, {} events with a reordered ZDD order", calls, changes, zorders);
    assert!(calls > 0 && changes > 0 && zorders > 0);
}

/* ---- The two traversal cases in isolation ----------------------------- */

thread_local! {
    static CALLS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

fn calls() -> Vec<&'static str> {
    CALLS.with(|c| std::mem::take(&mut *c.borrow_mut()))
}
fn called(n: &'static str) {
    CALLS.with(|c| c.borrow_mut().push(n));
}

unsafe extern "C" fn ca(dd: *mut ffi::DdManager, _: *const c_char, _: *mut c_void) -> c_int {
    called("A");
    // Adds B to the list being traversed (pre-GC / pre-reordering).
    if THEN.with(|t| t.get()) == 0 {
        cffi::Cudd_AddHook(dd, cb, WHERE.with(|w| w.get()));
    } else {
        cffi::Cudd_RemoveHook(dd, cb, WHERE.with(|w| w.get()));
    }
    1
}
unsafe extern "C" fn cb(_: *mut ffi::DdManager, _: *const c_char, _: *mut c_void) -> c_int {
    called("B");
    1
}
fn ra(dd: &mut DdManager, _: &str, _: usize) -> i32 {
    called("A");
    if THEN.with(|t| t.get()) == 0 {
        dd.add_hook(rb, LISTS[WHERE.with(|w| w.get()) as usize]);
    } else {
        dd.remove_hook(rb, LISTS[WHERE.with(|w| w.get()) as usize]);
    }
    1
}
fn rb(_: &mut DdManager, _: &str, _: usize) -> i32 {
    called("B");
    1
}

thread_local! {
    /// 0: A adds B; 1: A removes B.
    static THEN: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    static WHERE: std::cell::Cell<c_int> = const { std::cell::Cell::new(0) };
}

/// For each of the four lists: registers A (and B when A removes it), then
/// triggers the list twice. Returns the call sequence per list.
fn traversal_case(then: i32) -> (Vec<Vec<&'static str>>, Vec<Vec<&'static str>>) {
    THEN.with(|t| t.set(then));
    let mut out_c = Vec::new();
    let mut out_r = Vec::new();
    for w in 0..4usize {
        WHERE.with(|x| x.set(w as c_int));
        let trigger_c = |c: &mut C| {
            if w < 2 {
                c.gc();
            } else {
                c.reduce_heap(CuddReorderingType::Sift);
            }
        };
        let mut c = C::new();
        // SAFETY: plain C calls.
        unsafe {
            cffi::Cudd_AddHook(c.0, ca, w as c_int);
            if then == 1 {
                cffi::Cudd_AddHook(c.0, cb, w as c_int);
            }
        }
        calls();
        trigger_c(&mut c);
        let first = calls();
        trigger_c(&mut c);
        out_c.push([first, vec!["|"], calls()].concat());
        drop(c);

        let mut r = R::new();
        r.0.add_hook(ra, LISTS[w]);
        if then == 1 {
            r.0.add_hook(rb, LISTS[w]);
        }
        let trigger_r = |r: &mut R| {
            if w < 2 {
                r.gc();
            } else {
                r.reduce_heap(CuddReorderingType::Sift);
            }
        };
        calls();
        trigger_r(&mut r);
        let first = calls();
        trigger_r(&mut r);
        out_r.push([first, vec!["|"], calls()].concat());
    }
    (out_c, out_r)
}

/// C appends the new hook at the tail of the list being traversed
/// (`Cudd_AddHook`, cuddAPI.c:3473-3490) and the traversal reads
/// `hook->next` after each call, so the new hook runs in the same
/// traversal: `A B | A B`.
#[test]
fn hook_adds_hook_during_traversal() {
    let (c, r) = traversal_case(0);
    for (w, seq) in c.iter().enumerate() {
        assert_eq!(seq, &["A", "B", "|", "A", "B"], "C, list {}", w);
    }
    assert_eq!(c, r, "C vs Rust (per list: pre-GC, post-GC, pre-reordering, post-reordering)");
}

/// C unlinks the removed item, so a later hook removed by an earlier one
/// does not run in the same traversal: `A | A`.
#[test]
fn hook_removes_next_hook_during_traversal() {
    let (c, r) = traversal_case(1);
    for (w, seq) in c.iter().enumerate() {
        assert_eq!(seq, &["A", "|", "A"], "C, list {}", w);
    }
    assert_eq!(c, r, "C vs Rust (per list: pre-GC, post-GC, pre-reordering, post-reordering)");
}


/* ---- C bug: a pre-GC hook vetoing the GC of a reordering -------------- */

unsafe extern "C" fn c_veto(_: *mut ffi::DdManager, _: *const c_char, _: *mut c_void) -> c_int {
    0
}
fn r_veto(_: &mut DdManager, _: &str, _: usize) -> i32 {
    0
}

/// C bug: `ddReorderPreprocess` (cuddReorder.c:1783) ignores the result of
/// `cuddGarbageCollect(table, 0)`, which fails when a pre-GC hook returns 0
/// (as do `zddReorderPreprocess`, cuddZddReord.c:1343, and the two
/// alignment functions, cuddReorder.c:1227, cuddZddReord.c:340). The
/// reordering then swaps subtables that still contain dead nodes, which the
/// swap code does not expect: the dead counters no longer match the tables.
/// `Cudd_DebugCheck` reports it, and the next garbage collection aborts
/// ("cuddGarbageCollect: problem in table 1 / dead count != deleted";
/// found by `hook_list_fuzz`, seed 907002721, salt 0, Window3). The port
/// reproduces the same state (reorder.rs `dd_reorder_preprocess`); the
/// fuzz does not veto GCs inside reorderings.
#[test]
fn c_bug_gc_veto_inside_reordering() {
    fn script<S: Side>(dd: &mut S) -> Vec<S::N> {
        let v: Vec<S::N> = (0..NV).map(|i| dd.var(i)).collect();
        let mut keep = Vec::new();
        for i in 0..NV as usize - 1 {
            let a = dd.and(v[i], v[(i * 3 + 1) % NV as usize]);
            let x = dd.xor(a, v[(i + 2) % NV as usize]);
            dd.deref(a);
            keep.push(x);
        }
        // Dead nodes: half of the results.
        for _ in 0..keep.len() / 2 {
            let x = keep.pop().unwrap();
            dd.deref(x);
        }
        keep
    }
    let mut out = Vec::new();
    {
        let mut c = C::new();
        let _keep = script(&mut c);
        let before = c.state();
        // SAFETY: plain C calls.
        let res = unsafe {
            cffi::Cudd_AddHook(c.0, c_veto, CuddHookType::PreGcHook as c_int);
            let r = cffi::Cudd_ReduceHeap(c.0, CuddReorderingType::Window3 as c_int, 0);
            cffi::Cudd_RemoveHook(c.0, c_veto, CuddHookType::PreGcHook as c_int);
            r
        };
        // `Cudd_DebugCheck` itself crashes on this state (debugFindParent,
        // cuddCheck.c:774); `Cudd_CheckKeys` only counts.
        // SAFETY: plain C call.
        let check = unsafe { cffi::Cudd_CheckKeys(c.0) };
        // No GC before Cudd_Quit: it would abort.
        out.push((before, res, c.state(), check));
    }
    {
        let mut r = R::new();
        let buf = difftest::SharedBuf::default();
        r.0.set_stdout(Box::new(buf.clone()));
        r.0.set_stderr(Box::new(buf.clone()));
        let _keep = script(&mut r);
        let before = r.state();
        r.0.add_hook(r_veto, CuddHookType::PreGcHook);
        if cfg!(debug_assertions) {
            // C's `assert(table->dead == 0)` (cuddWindow.c:332, DD_DEBUG
            // only) is a `debug_assert!` in the port (window.rs): a debug
            // build stops there instead of corrupting the counts.
            let p = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.0.reduce_heap(CuddReorderingType::Window3, 0)));
            assert!(p.is_err(), "debug build: expected the dead == 0 assertion");
            std::mem::forget(r);
            return;
        }
        let res = r.0.reduce_heap(CuddReorderingType::Window3, 0);
        r.0.remove_hook(r_veto, CuddHookType::PreGcHook);
        let check = r.0.check_keys();
        out.push((before, res, r.state(), check));
        // C prints the same (to its stderr); its return value only counts
        // key mismatches.
        assert!(buf.text().contains("Wrong number of dead found in unique table no. 0 (difference=4)"), "{}", buf.text());
    }
    eprintln!("C    {:?}\nRust {:?}", out[0], out[1]);
    assert!(out[0].1 == 1, "C reorders");
    assert_eq!(out[0], out[1]);
}

/// C bug: when `Cudd_addIte` fails inside `Cudd_addResidue`, the clean-up
/// (cuddAddWalsh.c:215-224) releases both residue arrays but not the
/// projection function `var` referenced at line 211: one node leaks per
/// failure. The internal retry of `Cudd_addIte` hides reorderings, so this
/// needs a real failure: here a pre-reordering hook vetoes the reordering
/// (`reordered = 2`, cuddTable.c:1201), as in `runners_veto` (G3 runner,
/// Window3, seed 813002439, salt 0, step 115); a node limit or time limit
/// gives the same. The port is faithful (add_walsh.rs, `add_residue`).
#[test]
fn c_bug_add_residue_leaks_var_on_failure() {
    let base = residue_run(false);
    eprintln!("no veto: C {:?} Rust {:?}", base[0], base[1]);
    assert_eq!(base[0], base[1]);
    let out = residue_run(true);
    eprintln!("veto:    C {:?} Rust {:?}", out[0], out[1]);
    assert_eq!(out[0], out[1]);
    assert_eq!(out[0].0, (true, 0, 1), "NULL without error code after one (vetoed) reordering");
    // One leaked node, `var` = x0 (ADD): CheckZeroRef counts it and the
    // wrong reference counts of its children, the constants 1 and 0.
    assert_eq!(out[0].1, base[0].1 + 3, "one node leaked");
}

type ResidueOut = ((bool, c_int, u32), i32);

/// `Cudd_addResidue(3, 3)` with the next reordering due at the first new
/// node; with `veto`, a pre-reordering hook refuses it. Returns (NULL?,
/// error code, reorderings) and CheckZeroRef after releasing everything.
fn residue_run(veto: bool) -> Vec<ResidueOut> {
    let mut out = Vec::new();
    // SAFETY: plain C calls; every node used is referenced.
    unsafe {
        let dd = ffi::Cudd_Init(0, 0, 256, 1 << 12, 0);
        let vars: Vec<_> = (0..6)
            .map(|i| {
                let v = ffi::Cudd_addIthVar(dd, i);
                ffi::Cudd_Ref(v);
                v
            })
            .collect();
        if veto {
            cffi::Cudd_AddHook(dd, c_veto, CuddHookType::PreReorderingHook as c_int);
        }
        cffi::Cudd_AutodynEnable(dd, CuddReorderingType::Sift as c_int);
        cffi::Cudd_SetNextReordering(dd, cffi::Cudd_ReadKeys(dd));
        let r = cffi::Cudd_addResidue(dd, 3, 3, 0, 0);
        let res = (r.is_null(), cffi::Cudd_ReadErrorCode(dd), cffi::Cudd_ReadReorderings(dd));
        cffi::Cudd_AutodynDisable(dd);
        if !r.is_null() {
            ffi::Cudd_Ref(r);
            ffi::Cudd_RecursiveDeref(dd, r);
        }
        for v in vars {
            ffi::Cudd_RecursiveDeref(dd, v);
        }
        out.push((res, cffi::Cudd_CheckZeroRef(dd)));
        ffi::Cudd_Quit(dd);
    }
    let mut dd = DdManager::init(0, 0, 256, 1 << 12, 0).unwrap();
    dd.set_stdout(Box::new(std::io::sink()));
    dd.set_stderr(Box::new(std::io::sink()));
    let vars: Vec<_> = (0..6)
        .map(|i| {
            let v = dd.add_ith_var(i).unwrap();
            dd.ref_(v);
            v
        })
        .collect();
    if veto {
        dd.add_hook(r_veto, CuddHookType::PreReorderingHook);
    }
    dd.autodyn_enable(CuddReorderingType::Sift);
    let k = dd.read_keys();
    dd.set_next_reordering(k);
    let r = dd.add_residue(3, 3, 0, 0);
    let res = (r.is_none(), dd.read_error_code() as c_int, dd.read_reorderings());
    dd.autodyn_disable();
    if let Some(r) = r {
        dd.ref_(r);
        dd.recursive_deref(r);
    }
    for v in vars {
        dd.recursive_deref(v);
    }
    out.push((res, dd.check_zero_ref()));
    out
}
