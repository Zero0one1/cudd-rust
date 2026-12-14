//! Reordering corner cases left unexecuted by the other suites (V-cov,
//! `verif-cov/REPORT.md`): symmetric sifting (plain and converging) with
//! symmetry groups at the sifting boundaries, the `siftMaxSwap` / `siftMaxVar`
//! early exits, group sifting with a variable group tree, the converging
//! window methods on short ranges, and the same for ZDDs (symmetric sifting,
//! group sifting); `cuddBddAlignToZdd` with a BDD group tree (`bddFixTree`).
//!
//! The functions are built to have many symmetries (threshold and parity
//! functions of variable subsets, sums of products of pairs) so that the
//! symmetry-group code paths run. One generic scenario runs on the C library
//! and on the port; the resulting orders, DAG sizes, live node counts and
//! grouped-order printouts must be equal, and DebugCheck / CheckZeroRef must
//! be clean. Seeds: `CUDD_DIFFTEST_SALT`; sizes: `CUDD_DIFFTEST_SCALE`.

use std::os::raw::{c_char, c_int, c_uint, c_void};

use cudd::{CuddReorderingType as R, DdManager, DdNode};
use difftest::ffi::{self, DdManager as CMgr, DdNode as CNode};
use difftest::ops_g2::{salt, scale};

extern "C" {
    fn Cudd_ShuffleHeap(dd: *mut CMgr, permutation: *mut c_int) -> c_int;
    fn Cudd_ReduceHeap(dd: *mut CMgr, heuristic: c_int, minsize: c_int) -> c_int;
    fn Cudd_SetSiftMaxSwap(dd: *mut CMgr, sms: c_int);
    fn Cudd_SetSiftMaxVar(dd: *mut CMgr, smv: c_int);
    fn Cudd_MakeTreeNode(dd: *mut CMgr, low: c_uint, size: c_uint, type_: c_uint) -> *mut ffi::MtrNode;
    fn Cudd_MakeZddTreeNode(dd: *mut CMgr, low: c_uint, size: c_uint, type_: c_uint) -> *mut ffi::MtrNode;
    fn Cudd_zddVarsFromBddVars(dd: *mut CMgr, multiplicity: c_int) -> c_int;
    fn Cudd_zddPortFromBdd(dd: *mut CMgr, b: *mut CNode) -> *mut CNode;
    fn Cudd_zddReduceHeap(dd: *mut CMgr, heuristic: c_int, minsize: c_int) -> c_int;
    fn Cudd_ReadPermZdd(dd: *mut CMgr, i: c_int) -> c_int;
    fn Cudd_ReadZddSize(dd: *mut CMgr) -> c_int;
    fn Cudd_zddDagSize(f: *mut CNode) -> c_int;
    fn Cudd_RecursiveDerefZdd(dd: *mut CMgr, n: *mut CNode);
    fn Cudd_bddRealignEnable(dd: *mut CMgr);
    fn Cudd_ReadNodeCount(dd: *mut CMgr) -> std::os::raw::c_long;
    fn Cudd_zddReadNodeCount(dd: *mut CMgr) -> std::os::raw::c_long;
}

/// The operations the scenario needs, on either library.
trait Side {
    type N: Copy;
    fn var(&mut self, i: i32) -> Self::N;
    fn one(&mut self) -> Self::N;
    fn not(&self, f: Self::N) -> Self::N;
    fn and(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn or(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn xor(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn ref_(&mut self, f: Self::N);
    fn deref(&mut self, f: Self::N);
    fn shuffle(&mut self, p: &[i32]) -> i32;
    fn reduce(&mut self, m: R) -> i32;
    fn sift_limits(&mut self, max_swap: i32, max_var: i32);
    fn tree_node(&mut self, low: u32, size: u32, fixed: bool) -> bool;
    fn size(&mut self) -> i32;
    fn perm(&mut self) -> String;
    fn dag(&mut self, f: Self::N) -> i32;
    fn node_count(&mut self) -> i64;
    fn grouped(&mut self) -> String;
    fn checks(&mut self) -> (i32, i32);
    // ZDD part
    fn zdd_vars(&mut self, mult: i32) -> i32;
    fn zdd_port(&mut self, f: Self::N) -> Self::N;
    fn zdd_deref(&mut self, f: Self::N);
    fn zdd_reduce(&mut self, m: R) -> i32;
    fn zdd_tree_node(&mut self, low: u32, size: u32) -> bool;
    fn zdd_perm(&mut self) -> String;
    fn zdd_dag(&mut self, f: Self::N) -> i32;
    fn zdd_node_count(&mut self) -> i64;
    fn bdd_realign(&mut self);
    /// (low, size, index) of the BDD group-tree root and of its first child.
    fn tree_shape(&mut self) -> String;
}

/* ---------------- C ---------------- */

struct C(*mut CMgr);

impl C {
    fn new(n: u32) -> C {
        // SAFETY: plain C call.
        C(unsafe { ffi::Cudd_Init(n, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0) })
    }
}
impl Drop for C {
    fn drop(&mut self) {
        // SAFETY: manager owned by self.
        unsafe { ffi::Cudd_Quit(self.0) }
    }
}

// SAFETY (all methods): plain C calls on the manager owned by `self`; node
// arguments come from that manager and are referenced by the scenario.
impl Side for C {
    type N = *mut CNode;
    fn var(&mut self, i: i32) -> Self::N {
        unsafe { ffi::Cudd_bddIthVar(self.0, i) }
    }
    fn one(&mut self) -> Self::N {
        unsafe { ffi::Cudd_ReadOne(self.0) }
    }
    fn not(&self, f: Self::N) -> Self::N {
        (f as usize ^ 1) as *mut CNode
    }
    fn and(&mut self, f: Self::N, g: Self::N) -> Self::N {
        unsafe { ffi::Cudd_bddAnd(self.0, f, g) }
    }
    fn or(&mut self, f: Self::N, g: Self::N) -> Self::N {
        unsafe { ffi::Cudd_bddOr(self.0, f, g) }
    }
    fn xor(&mut self, f: Self::N, g: Self::N) -> Self::N {
        unsafe { ffi::Cudd_bddXor(self.0, f, g) }
    }
    fn ref_(&mut self, f: Self::N) {
        unsafe { ffi::Cudd_Ref(f) }
    }
    fn deref(&mut self, f: Self::N) {
        unsafe { ffi::Cudd_RecursiveDeref(self.0, f) }
    }
    fn shuffle(&mut self, p: &[i32]) -> i32 {
        let mut v = p.to_vec();
        unsafe { Cudd_ShuffleHeap(self.0, v.as_mut_ptr()) }
    }
    fn reduce(&mut self, m: R) -> i32 {
        unsafe { Cudd_ReduceHeap(self.0, m as c_int, 0) }
    }
    fn sift_limits(&mut self, max_swap: i32, max_var: i32) {
        unsafe {
            Cudd_SetSiftMaxSwap(self.0, max_swap);
            Cudd_SetSiftMaxVar(self.0, max_var);
        }
    }
    fn tree_node(&mut self, low: u32, size: u32, fixed: bool) -> bool {
        unsafe { !Cudd_MakeTreeNode(self.0, low, size, if fixed { 4 } else { 0 }).is_null() }
    }
    fn size(&mut self) -> i32 {
        unsafe { ffi::Cudd_ReadSize(self.0) }
    }
    fn perm(&mut self) -> String {
        let n = self.size();
        (0..n).map(|i| unsafe { ffi::Cudd_ReadPerm(self.0, i) }.to_string()).collect::<Vec<_>>().join(",")
    }
    fn dag(&mut self, f: Self::N) -> i32 {
        unsafe { ffi::Cudd_DagSize(f) }
    }
    fn node_count(&mut self) -> i64 {
        unsafe { Cudd_ReadNodeCount(self.0) as i64 }
    }
    fn grouped(&mut self) -> String {
        unsafe {
            let tmp = ffi::tmpfile();
            let old = ffi::Cudd_ReadStdout(self.0);
            ffi::Cudd_SetStdout(self.0, tmp);
            ffi::Cudd_PrintGroupedOrder(self.0, b"BDD\0".as_ptr() as *const c_char, std::ptr::null_mut::<c_void>());
            ffi::Cudd_SetStdout(self.0, old);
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
            String::from_utf8_lossy(&out).trim_end().to_string()
        }
    }
    fn checks(&mut self) -> (i32, i32) {
        unsafe { (ffi::Cudd_DebugCheck(self.0), ffi::Cudd_CheckZeroRef(self.0)) }
    }
    fn zdd_vars(&mut self, mult: i32) -> i32 {
        unsafe { Cudd_zddVarsFromBddVars(self.0, mult) }
    }
    fn zdd_port(&mut self, f: Self::N) -> Self::N {
        unsafe { Cudd_zddPortFromBdd(self.0, f) }
    }
    fn zdd_deref(&mut self, f: Self::N) {
        unsafe { Cudd_RecursiveDerefZdd(self.0, f) }
    }
    fn zdd_reduce(&mut self, m: R) -> i32 {
        unsafe { Cudd_zddReduceHeap(self.0, m as c_int, 0) }
    }
    fn zdd_tree_node(&mut self, low: u32, size: u32) -> bool {
        unsafe { !Cudd_MakeZddTreeNode(self.0, low, size, 0).is_null() }
    }
    fn zdd_perm(&mut self) -> String {
        let n = unsafe { Cudd_ReadZddSize(self.0) };
        (0..n).map(|i| unsafe { Cudd_ReadPermZdd(self.0, i) }.to_string()).collect::<Vec<_>>().join(",")
    }
    fn zdd_dag(&mut self, f: Self::N) -> i32 {
        unsafe { Cudd_zddDagSize(f) }
    }
    fn zdd_node_count(&mut self) -> i64 {
        unsafe { Cudd_zddReadNodeCount(self.0) as i64 }
    }
    fn bdd_realign(&mut self) {
        unsafe { Cudd_bddRealignEnable(self.0) }
    }
    fn tree_shape(&mut self) -> String {
        // MtrNode: flags, low, size, index (32-bit), then parent, child, ...
        unsafe {
            let shape = |n: *mut ffi::MtrNode| {
                let w = n as *const u32;
                format!("{}/{}/{}", *w.add(1), *w.add(2), *w.add(3))
            };
            let root = ffi::Cudd_ReadTree(self.0);
            if root.is_null() {
                return "none".into();
            }
            let child = *((root as *const u8).add(24) as *const *mut ffi::MtrNode);
            format!("root {} child {}", shape(root), if child.is_null() { "none".into() } else { shape(child) })
        }
    }
}

/* ---------------- Rust ---------------- */

struct Rs(DdManager);

impl Side for Rs {
    type N = DdNode;
    fn var(&mut self, i: i32) -> DdNode {
        self.0.bdd_ith_var(i).unwrap()
    }
    fn one(&mut self) -> DdNode {
        self.0.read_one()
    }
    fn not(&self, f: DdNode) -> DdNode {
        f.not()
    }
    fn and(&mut self, f: DdNode, g: DdNode) -> DdNode {
        self.0.bdd_and(f, g).unwrap()
    }
    fn or(&mut self, f: DdNode, g: DdNode) -> DdNode {
        self.0.bdd_or(f, g).unwrap()
    }
    fn xor(&mut self, f: DdNode, g: DdNode) -> DdNode {
        self.0.bdd_xor(f, g).unwrap()
    }
    fn ref_(&mut self, f: DdNode) {
        self.0.ref_(f)
    }
    fn deref(&mut self, f: DdNode) {
        self.0.recursive_deref(f)
    }
    fn shuffle(&mut self, p: &[i32]) -> i32 {
        self.0.shuffle_heap(p)
    }
    fn reduce(&mut self, m: R) -> i32 {
        self.0.reduce_heap(m, 0)
    }
    fn sift_limits(&mut self, max_swap: i32, max_var: i32) {
        self.0.set_sift_max_swap(max_swap);
        self.0.set_sift_max_var(max_var);
    }
    fn tree_node(&mut self, low: u32, size: u32, fixed: bool) -> bool {
        let t = if fixed { cudd::mtr::MTR_FIXED } else { cudd::mtr::MTR_DEFAULT };
        self.0.make_tree_node(low, size, t).is_some()
    }
    fn size(&mut self) -> i32 {
        self.0.read_size()
    }
    fn perm(&mut self) -> String {
        (0..self.0.read_size()).map(|i| self.0.read_perm(i).to_string()).collect::<Vec<_>>().join(",")
    }
    fn dag(&mut self, f: DdNode) -> i32 {
        self.0.dag_size(f)
    }
    fn node_count(&mut self) -> i64 {
        self.0.read_node_count()
    }
    fn grouped(&mut self) -> String {
        let buf = difftest::SharedBuf::default();
        let old = self.0.set_stdout(Box::new(buf.clone()));
        cudd::cudd::api::print_grouped_order(&mut self.0, "BDD", 0);
        self.0.set_stdout(old);
        buf.text().trim_end().to_string()
    }
    fn checks(&mut self) -> (i32, i32) {
        (self.0.debug_check(), self.0.check_zero_ref())
    }
    fn zdd_vars(&mut self, mult: i32) -> i32 {
        self.0.zdd_vars_from_bdd_vars(mult)
    }
    fn zdd_port(&mut self, f: DdNode) -> DdNode {
        self.0.zdd_port_from_bdd(f).unwrap()
    }
    fn zdd_deref(&mut self, f: DdNode) {
        self.0.recursive_deref_zdd(f)
    }
    fn zdd_reduce(&mut self, m: R) -> i32 {
        self.0.zdd_reduce_heap(m, 0)
    }
    fn zdd_tree_node(&mut self, low: u32, size: u32) -> bool {
        self.0.make_zdd_tree_node(low, size, cudd::mtr::MTR_DEFAULT).is_some()
    }
    fn zdd_perm(&mut self) -> String {
        (0..self.0.read_zdd_size()).map(|i| self.0.read_perm_zdd(i).to_string()).collect::<Vec<_>>().join(",")
    }
    fn zdd_dag(&mut self, f: DdNode) -> i32 {
        self.0.zdd_dag_size(f)
    }
    fn zdd_node_count(&mut self) -> i64 {
        self.0.zdd_read_node_count()
    }
    fn bdd_realign(&mut self) {
        self.0.bdd_realign_enable()
    }
    fn tree_shape(&mut self) -> String {
        let Some(root) = self.0.read_tree() else { return "none".into() };
        let m = self.0.mtr();
        let shape = |n: cudd::mtr::MtrNode| format!("{}/{}/{}", m[n].low, m[n].size, m[n].index);
        format!("root {} child {}", shape(root), m[root].child.map_or("none".into(), shape))
    }
}

/* ---------------- scenario ---------------- */

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn perm(&mut self, n: usize) -> Vec<i32> {
        let mut p: Vec<i32> = (0..n as i32).collect();
        for i in (1..n).rev() {
            let j = self.below(i + 1);
            p.swap(i, j);
        }
        p
    }
    fn subset(&mut self, n: usize, k: usize) -> Vec<i32> {
        let mut p = self.perm(n);
        p.truncate(k);
        p
    }
}

/// Threshold function "at least t of vars" (totally symmetric).
fn threshold<S: Side>(s: &mut S, vars: &[i32], t: usize) -> S::N {
    // Dynamic programming over the variables: f[j] = at least j of the first i.
    let one = s.one();
    let zero = s.not(one);
    let mut f: Vec<S::N> = (0..=t).map(|j| if j == 0 { one } else { zero }).collect();
    for x in f.iter() {
        s.ref_(*x);
    }
    for &v in vars {
        let xv = s.var(v);
        let mut g = Vec::with_capacity(t + 1);
        g.push(one);
        s.ref_(one);
        for j in 1..=t {
            let a = s.and(xv, f[j - 1]);
            s.ref_(a);
            let b = s.or(a, f[j]);
            s.ref_(b);
            s.deref(a);
            g.push(b);
        }
        for x in f {
            s.deref(x);
        }
        f = g;
    }
    let r = f[t];
    s.ref_(r);
    for x in f {
        s.deref(x);
    }
    r
}

/// Builds a pool of symmetric-rich functions over `n` variables.
fn build<S: Side>(s: &mut S, n: usize, rng: &mut Rng) -> Vec<S::N> {
    let mut pool = Vec::new();
    // Threshold functions on two random subsets.
    for _ in 0..2 {
        let k = 3 + rng.below(n - 3);
        let vars = rng.subset(n, k);
        let t = 1 + rng.below(k - 1);
        pool.push(threshold(s, &vars, t));
    }
    // Parity of a subset, with one variable complemented (negative symmetry).
    let k = 2 + rng.below(n - 2);
    let vars = rng.subset(n, k);
    let mut f = s.var(vars[0]);
    f = s.not(f);
    s.ref_(f);
    for &v in &vars[1..] {
        let xv = s.var(v);
        let g = s.xor(f, xv);
        s.ref_(g);
        s.deref(f);
        f = g;
    }
    pool.push(f);
    // Sum of products of disjoint pairs (pairs symmetric, pairs interchangeable).
    let p = rng.perm(n);
    let one = s.one();
    let mut f = s.not(one);
    s.ref_(f);
    for c in p.chunks(2).filter(|c| c.len() == 2) {
        let (a, b) = (s.var(c[0]), s.var(c[1]));
        let t = s.and(a, b);
        s.ref_(t);
        let g = s.or(f, t);
        s.ref_(g);
        s.deref(t);
        s.deref(f);
        f = g;
    }
    pool.push(f);
    pool
}

fn snapshot<S: Side>(s: &mut S, pool: &[S::N], tag: &str, log: &mut Vec<String>) {
    let sizes: Vec<String> = pool.iter().map(|&f| s.dag(f).to_string()).collect();
    let nc = s.node_count();
    let perm = s.perm();
    log.push(format!("{} perm {} sizes {} live {}", tag, perm, sizes.join("/"), nc));
}

const METHODS: [R; 9] = [
    R::SymmSift,
    R::SymmSiftConv,
    R::GroupSift,
    R::GroupSiftConv,
    R::Window2Conv,
    R::Window3Conv,
    R::Window4Conv,
    R::Sift,
    R::LinearConverge,
];

fn bdd_scenario<S: Side>(s: &mut S, seed: u64) -> Vec<String> {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let n = s.size() as usize;
    let mut log = Vec::new();
    let pool = build(s, n, &mut rng);
    snapshot(s, &pool, "built", &mut log);
    let mode = seed % 4;
    if mode == 1 {
        // A group tree: two fixed or free groups.
        let lo = rng.below(n - 3) as u32;
        let ok1 = s.tree_node(lo, 2, rng.below(2) == 0);
        let ok2 = s.tree_node(lo + 2, 2, false);
        log.push(format!("tree {} {} {}", lo, ok1, ok2));
    }
    if mode == 2 {
        // Early exits: very few swaps / variables.
        let ms = 1 + rng.below(12) as i32;
        let mv = 1 + rng.below(n) as i32;
        s.sift_limits(ms, mv);
        log.push(format!("limits {} {}", ms, mv));
    }
    for round in 0..3 {
        let p = rng.perm(n);
        let sh = s.shuffle(&p);
        // Window methods after linear sifting included: ddPermuteWindow3's
        // DD_DEBUG assertion fails there in C too, the port no longer has it
        // (see bdd_window_after_linear_lockstep).
        let m = METHODS[rng.below(METHODS.len())];
        let r = s.reduce(m);
        snapshot(s, &pool, &format!("r{} shuffle {} {:?} -> {}", round, sh, m, r), &mut log);
    }
    if mode == 1 {
        log.push(format!("grouped {}", s.grouped()));
    }
    for f in pool {
        s.deref(f);
    }
    log.push(format!("checks {:?}", s.checks()));
    log
}

fn zdd_scenario<S: Side>(s: &mut S, seed: u64) -> Vec<String> {
    let mut rng = Rng(seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1);
    let n = s.size() as usize;
    let mut log = Vec::new();
    let pool = build(s, n, &mut rng);
    log.push(format!("zddvars {}", s.zdd_vars(1)));
    let zs: Vec<S::N> = pool
        .iter()
        .map(|&f| {
            let z = s.zdd_port(f);
            s.ref_(z);
            z
        })
        .collect();
    let mode = seed % 3;
    if mode == 1 {
        let lo = rng.below(n - 3) as u32;
        let ok = s.zdd_tree_node(lo, 3);
        log.push(format!("zdd tree {} {}", lo, ok));
    }
    if mode == 2 {
        // BDD group tree + realignment of the BDD order after ZDD reordering.
        let lo = rng.below(n - 3) as u32;
        let ok = s.tree_node(lo, 2, false);
        s.bdd_realign();
        log.push(format!("bdd tree {} {} realign", lo, ok));
    }
    let zm = [R::SymmSift, R::SymmSiftConv, R::Sift, R::SiftConverge, R::Linear, R::LinearConverge];
    for round in 0..3 {
        let mut m = zm[rng.below(zm.len())];
        if mode == 1 && m == R::SymmSiftConv {
            // C defect (verif-cov/zdd_symm_conv_hang.c): converging symmetric
            // sifting inside a ZDD group tree can loop forever in
            // cuddZddSymmSummary; the port reproduces it.
            m = R::SymmSift;
        }
        let r = s.zdd_reduce(m);
        let sizes: Vec<String> = zs.iter().map(|&z| s.zdd_dag(z).to_string()).collect();
        let (zp, zc) = (s.zdd_perm(), s.zdd_node_count());
        let bp = s.perm();
        log.push(format!("z{} {:?} -> {} zperm {} sizes {} live {} bperm {}", round, m, r, zp, sizes.join("/"), zc, bp));
    }
    if mode == 2 {
        // bddFixTree (after cuddBddAlignToZdd) recomputes the root's low from
        // perm[root->index] too, so the root may no longer start at level 0;
        // Cudd_PrintGroupedOrder then reads invperm past the size in C (and
        // panics in Rust), so only the tree shape is compared here. See
        // verif-cov/REPORT.md.
        log.push(format!("tree {}", s.tree_shape()));
    }
    for z in zs {
        s.zdd_deref(z);
    }
    for f in pool {
        s.deref(f);
    }
    log.push(format!("checks {:?}", s.checks()));
    log
}

fn compare(c: Vec<String>, r: Vec<String>, what: &str, seed: u64) {
    if c != r {
        let mut msg = format!("{} seed {}: C and Rust differ\n", what, seed);
        for (i, (a, b)) in c.iter().zip(r.iter()).enumerate() {
            msg += &format!("{} {}\n  C: {}\n  R: {}\n", if a == b { " " } else { "!" }, i, a, b);
        }
        if c.len() != r.len() {
            msg += &format!("lengths C {} Rust {}\n", c.len(), r.len());
        }
        panic!("{}", msg);
    }
}

fn seeds(n: usize) -> Box<dyn Iterator<Item = u64>> {
    if let Ok(one) = std::env::var("COV_SEED") {
        return Box::new(std::iter::once(one.parse().expect("COV_SEED")));
    }
    let salt = salt();
    Box::new((1..=(n * scale()) as u64).map(move |s| s.wrapping_mul(2_654_435_761).wrapping_add(salt.wrapping_mul(104_729))))
}

#[test]
fn bdd_symmetric_reordering_lockstep() {
    let mut lines = 0;
    for seed in seeds(40) {
        let n = 7 + (seed % 6) as u32;
        eprintln!("bdd seed {}", seed);
        let c = bdd_scenario(&mut C::new(n), seed);
        if std::env::var_os("COV_SHOW").is_some() {
            eprintln!("C:\n{}", c.join("\n"));
        }
        let r = bdd_scenario(&mut Rs(DdManager::init(n, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap()), seed);
        if std::env::var_os("COV_SHOW").is_some() {
            eprintln!("Rust:\n{}", r.join("\n"));
        }
        lines += c.len();
        compare(c.clone(), r, "bdd", seed);
        // DebugCheck must be clean; CheckZeroRef can be non-zero after linear
        // sifting (the projection functions are linear combinations), equal
        // in C and Rust (compared above).
        assert!(c.last().unwrap().starts_with("checks (0, "), "seed {}: checks {:?}", seed, c.last());
    }
    eprintln!("bdd: {} log lines compared", lines);
}

#[test]
fn zdd_symmetric_reordering_lockstep() {
    let mut lines = 0;
    for seed in seeds(30) {
        let n = 6 + (seed % 5) as u32;
        eprintln!("zdd seed {}", seed);
        let c = zdd_scenario(&mut C::new(n), seed);
        if std::env::var_os("COV_SHOW").is_some() {
            eprintln!("C:\n{}", c.join("\n"));
        }
        let r = zdd_scenario(&mut Rs(DdManager::init(n, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap()), seed);
        if std::env::var_os("COV_SHOW").is_some() {
            eprintln!("Rust:\n{}", r.join("\n"));
        }
        lines += c.len();
        compare(c.clone(), r, "zdd", seed);
        // DebugCheck must be clean; CheckZeroRef can be non-zero after linear
        // sifting (the projection functions are linear combinations), equal
        // in C and Rust (compared above).
        assert!(c.last().unwrap().starts_with("checks (0, "), "seed {}: checks {:?}", seed, c.last());
    }
    eprintln!("zdd: {} log lines compared", lines);
}

/* ------- window permutations after linear sifting ------- */

/// LinearConverge, then a window method. C's DD_DEBUG assertion
/// `keys - isolated == size` in ddPermuteWindow3/4 does not hold here (a
/// -DDD_DEBUG libcudd aborts on it as well); release C goes on and the port
/// must match it, also in debug builds.
fn linear_then_window<S: Side>(s: &mut S, seed: u64, m: R) -> Vec<String> {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let n = s.size() as usize;
    let mut log = Vec::new();
    let pool = build(s, n, &mut rng);
    snapshot(s, &pool, "built", &mut log);
    let p = rng.perm(n);
    let sh = s.shuffle(&p);
    let r = s.reduce(R::LinearConverge);
    snapshot(s, &pool, &format!("shuffle {} linear -> {}", sh, r), &mut log);
    let r = s.reduce(m);
    snapshot(s, &pool, &format!("{:?} -> {}", m, r), &mut log);
    for f in pool {
        s.deref(f);
    }
    log.push(format!("checks {:?}", s.checks()));
    log
}

#[test]
fn bdd_window_after_linear_lockstep() {
    // The cov_reorder seed (scale 10) on which the port's debug_assert!
    // fired in ddPermuteWindow3 (LinearConverge, then Window3Conv).
    let seed = 631_755_711_118u64;
    let n = 7 + (seed % 6) as u32;
    let mk = || Rs(DdManager::init(n, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap());
    let c = bdd_scenario(&mut C::new(n), seed);
    assert!(c.iter().any(|l| l.contains("Window3Conv")), "the seed no longer reaches Window3Conv");
    compare(c, bdd_scenario(&mut mk(), seed), "bdd (window after linear)", seed);
    let mut lines = 0;
    for seed in seeds(30) {
        for m in [R::Window3Conv, R::Window4Conv, R::Window3, R::Window4] {
            let n = 7 + (seed % 6) as u32;
            let c = linear_then_window(&mut C::new(n), seed, m);
            let r = linear_then_window(&mut Rs(DdManager::init(n, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap()), seed, m);
            lines += c.len();
            assert!(c.last().unwrap().starts_with("checks (0, "), "seed {}: checks {:?}", seed, c.last());
            compare(c, r, "linear then window", seed);
        }
    }
    eprintln!("linear then window: {} log lines compared", lines);
}

/* ------- ZDD SYMM_SIFT_CONV inside ZDD group trees (CD-085) ------- */

/// Converging ZDD symmetric sifting with one or two ZDD groups (nested or
/// disjoint). C can hang here (C_DEFECTS CD-085); the port stops only where
/// C's loops never end (`cudd_zdd_symm_summary`, `zdd_ring_bottom`).
fn zdd_conv_tree_scenario<S: Side>(s: &mut S, seed: u64) -> Vec<String> {
    let mut rng = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407) | 1);
    let n = s.size() as usize;
    let mut log = Vec::new();
    let pool = build(s, n, &mut rng);
    log.push(format!("zddvars {}", s.zdd_vars(1)));
    let zs: Vec<S::N> = pool
        .iter()
        .map(|&f| {
            let z = s.zdd_port(f);
            s.ref_(z);
            z
        })
        .collect();
    let size = 2 + rng.below(3) as u32;
    let lo = rng.below(n - size as usize + 1) as u32;
    let ok = s.zdd_tree_node(lo, size);
    log.push(format!("zdd tree {} {} {}", lo, size, ok));
    match rng.below(3) {
        0 => {}
        1 => {
            // A second, disjoint group (may fail if it overlaps).
            let lo2 = rng.below(n - 1) as u32;
            let ok = s.zdd_tree_node(lo2, 2);
            log.push(format!("zdd tree {} 2 {}", lo2, ok));
        }
        _ => {
            // An enclosing group.
            let lo2 = lo.saturating_sub(1);
            let size2 = (size + 2).min(n as u32 - lo2);
            let ok = s.zdd_tree_node(lo2, size2);
            log.push(format!("zdd tree {} {} {}", lo2, size2, ok));
        }
    }
    for round in 0..3 {
        let r = s.zdd_reduce(R::SymmSiftConv);
        let sizes: Vec<String> = zs.iter().map(|&z| s.zdd_dag(z).to_string()).collect();
        let (zp, zc) = (s.zdd_perm(), s.zdd_node_count());
        log.push(format!("z{} -> {} zperm {} sizes {} live {}", round, r, zp, sizes.join("/"), zc));
    }
    for z in zs {
        s.zdd_deref(z);
    }
    for f in pool {
        s.deref(f);
    }
    log.push(format!("checks {:?}", s.checks()));
    log
}

const ZCONV_CHILD: &str = "COV_ZCONV_CHILD";
const ZCONV_TEST: &str = "zdd_symm_conv_tree_lockstep";

fn zconv_seeds() -> Vec<u64> {
    seeds(60).collect()
}

fn zconv_n(seed: u64) -> u32 {
    7 + (seed % 5) as u32
}

/// C side, run in a child process: prints `START i` and `C i <log>` per
/// case; a watchdog thread ends the process with `HANG i` when a case runs
/// longer than 10 s (C loops forever there).
fn zconv_child(start: usize) {
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    let seeds = zconv_seeds();
    let current = Arc::new(AtomicUsize::new(usize::MAX));
    let watch = current.clone();
    std::thread::spawn(move || {
        let mut last = usize::MAX;
        let mut since = std::time::Instant::now();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(200));
            let c = watch.load(Ordering::SeqCst);
            if c != last {
                last = c;
                since = std::time::Instant::now();
            } else if c != usize::MAX && since.elapsed().as_secs() >= 10 {
                println!("HANG {}", c);
                std::io::stdout().flush().unwrap();
                std::process::exit(3);
            }
        }
    });
    let mut out = std::io::stdout();
    for (i, &seed) in seeds.iter().enumerate().skip(start) {
        current.store(i, Ordering::SeqCst);
        writeln!(out, "START {}", i).unwrap();
        out.flush().unwrap();
        let log = zdd_conv_tree_scenario(&mut C::new(zconv_n(seed)), seed);
        writeln!(out, "C {} {}", i, log.join(" | ")).unwrap();
        out.flush().unwrap();
    }
    current.store(usize::MAX, Ordering::SeqCst);
}

#[test]
fn zdd_symm_conv_tree_lockstep() {
    if let Ok(start) = std::env::var(ZCONV_CHILD) {
        zconv_child(start.parse().unwrap());
        return;
    }
    let seeds = zconv_seeds();
    let mut c_logs: Vec<Option<String>> = vec![None; seeds.len()];
    let mut c_hung = Vec::new();
    let mut c_crashed = Vec::new();
    let mut start = 0;
    while start < seeds.len() {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", ZCONV_TEST, "--nocapture", "--test-threads=1"])
            .env(ZCONV_CHILD, start.to_string())
            .output()
            .expect("spawn child");
        let text = String::from_utf8_lossy(&out.stdout);
        let (mut hung, mut started) = (None, None);
        for l in text.lines() {
            if let Some(rest) = l.strip_prefix("C ") {
                let (i, log) = rest.split_once(' ').unwrap();
                c_logs[i.parse::<usize>().unwrap()] = Some(log.to_string());
            } else if let Some(rest) = l.strip_prefix("HANG ") {
                hung = Some(rest.parse::<usize>().unwrap());
            } else if let Some(rest) = l.strip_prefix("START ") {
                started = Some(rest.parse::<usize>().unwrap());
            }
        }
        if out.status.success() {
            break;
        }
        // A hang (watchdog) or a crash of C (CD-085 also corrupts memory:
        // segfaults seen) on case i: go on with i + 1.
        let i = hung.or(started).expect("C child failed before its first case");
        assert!(c_logs[i].is_none(), "C child failed after case {}: {:?}", i, out.status);
        if hung.is_some() {
            c_hung.push(i);
        } else {
            c_crashed.push(i);
        }
        start = i + 1;
    }
    let (mut compared, mut lines) = (0, 0);
    for (i, &seed) in seeds.iter().enumerate() {
        let Some(c) = &c_logs[i] else {
            // C never returns here (or crashes). The port stops C's endless loops where it
            // can prove them endless (zdd_symm_conv_hang.rs pins such seeds),
            // but not in every case (see verif-cov/REPORT.md), so the port is
            // not run on these seeds.
            assert!(c_hung.contains(&i) || c_crashed.contains(&i), "seed {}: no C result", seed);
            eprintln!("seed {}: C hangs or crashes (CD-085), not compared", seed);
            continue;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mgr = DdManager::init(zconv_n(seed), 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
            let _ = tx.send(zdd_conv_tree_scenario(&mut Rs(mgr), seed));
        });
        let r = rx
            .recv_timeout(std::time::Duration::from_secs(120))
            .unwrap_or_else(|_| panic!("seed {}: the port did not return where C does", seed));
        let c: Vec<String> = c.split(" | ").map(String::from).collect();
        assert!(c.last().unwrap().starts_with("checks (0, "), "seed {}: C checks {:?}", seed, c.last());
        lines += c.len();
        compare(c, r, "zdd conv tree", seed);
        compared += 1;
    }
    eprintln!(
        "zdd conv tree: {} seeds equal to C ({} log lines), {} C hangs, {} C crashes (not compared)",
        compared,
        lines,
        c_hung.len(),
        c_crashed.len()
    );
}
