//! `cargo test -p difftest --test auditz_zdd`: deterministic lockstep probes
//! (V-auditz) for rare ZDD paths that the random G4a/G4b generators do not
//! reach:
//!
//! * ZDD operations on a variable index `>= sizeZ` (`cuddUniqueInterZdd`
//!   grows the ZDD table and rebuilds the universe in the middle of a
//!   recursion), both inside `maxSizeZ` and beyond it, after a ZDD shuffle;
//! * `Cudd_zddPortFromBdd` with fewer ZDD than BDD variables and
//!   `Cudd_zddPortToBdd` with more ZDD than BDD variables;
//! * `Cudd_zddVarsFromBddVars` on a manager whose ZDD variables outnumber
//!   `size * multiplicity` (identity tail of the shuffle permutation);
//! * the `res != DD_NON_CONSTANT` filter of `cuddZddDiff` after
//!   `Cudd_zddDiffConst` (Rust only: C dereferences `Cudd_Regular(1)` in
//!   `cuddCacheLookup2Zdd` and crashes; see the oracle in the test).
//!
//! Every probe compares families, `Cudd_zddDagSize`, the live node counts and
//! the ZDD order with C, and requires a clean `Cudd_DebugCheck` on both sides.

#![allow(non_snake_case)]

use std::os::raw::{c_int, c_uint};

use cudd::mtr::{MtrArena, MtrNode as RMtr, MTR_DEFAULT};
use cudd::{DdManager, CUDD_UNIQUE_SLOTS};

use difftest::ffi::{self, DdManager as CMgr, DdNode as CNode};
use difftest::ops_g4a::{r_family, ZCSide, ZOp, ZRSide, ZRes};

extern "C" {
    fn Cudd_zddIthVar(dd: *mut CMgr, i: c_int) -> *mut CNode;
    fn Cudd_zddChange(dd: *mut CMgr, p: *mut CNode, var: c_int) -> *mut CNode;
    fn Cudd_zddSubset1(dd: *mut CMgr, p: *mut CNode, var: c_int) -> *mut CNode;
    fn Cudd_zddSubset0(dd: *mut CMgr, p: *mut CNode, var: c_int) -> *mut CNode;
    fn Cudd_zddUnion(dd: *mut CMgr, p: *mut CNode, q: *mut CNode) -> *mut CNode;
    fn Cudd_zddShuffleHeap(dd: *mut CMgr, permutation: *mut c_int) -> c_int;
    fn Cudd_zddVarsFromBddVars(dd: *mut CMgr, multiplicity: c_int) -> c_int;
    fn Cudd_ReadZddSize(dd: *mut CMgr) -> c_int;
    fn Cudd_ReadZddTree(dd: *mut CMgr) -> *mut CMtrView;
    fn Cudd_MakeTreeNode(dd: *mut CMgr, low: c_uint, size: c_uint, type_: c_uint) -> *mut CMtrView;
}

/// Field view of a C `MtrNode` (`mtrInt.h`, 64-bit layout).
#[repr(C)]
struct CMtrView {
    flags: u32,
    low: u32,
    size: u32,
    index: u32,
    parent: *mut CMtrView,
    child: *mut CMtrView,
    elder: *mut CMtrView,
    younger: *mut CMtrView,
}

/// `(flags, low, size, index, depth)` in preorder.
type TreeRow = (u32, u32, u32, u32, u32);

fn c_tree(root: *mut CMtrView) -> Vec<TreeRow> {
    fn walk(n: *mut CMtrView, depth: u32, out: &mut Vec<TreeRow>) {
        let mut a = n;
        while !a.is_null() {
            // SAFETY: `a` is a live node of a tree owned by a live manager.
            let r = unsafe { &*a };
            out.push((r.flags, r.low, r.size, r.index, depth));
            walk(r.child, depth + 1, out);
            a = r.younger;
        }
    }
    let mut out = Vec::new();
    walk(root, 0, &mut out);
    out
}

fn r_tree(dd: &DdManager) -> Vec<TreeRow> {
    fn walk(a: &MtrArena, n: Option<RMtr>, depth: u32, out: &mut Vec<TreeRow>) {
        let mut x = n;
        while let Some(m) = x {
            let r = &a[m];
            out.push((r.flags, r.low, r.size, r.index, depth));
            walk(a, r.child, depth + 1, out);
            x = r.younger;
        }
    }
    let mut out = Vec::new();
    walk(dd.mtr(), dd.read_zdd_tree(), 0, &mut out);
    out
}

/// Pushes a referenced C ZDD on the pool.
fn cpush(c: &mut ZCSide, n: *mut CNode) {
    assert!(!n.is_null());
    // SAFETY: n is a node of c.dd.
    unsafe { ffi::Cudd_Ref(n) };
    c.zpool.push(n);
}

fn rpush(r: &mut ZRSide, n: Option<DdNode>) {
    let n = n.expect("Rust returned NULL where C did not");
    r.dd.ref_(n);
    r.zpool.push(n);
}

use cudd::DdNode;

/// Compares the last pool entries (`Union(i, i)` returns the node itself and
/// reports its family and DAG size), the live counters and the debug checks.
fn same(c: &mut ZCSide, r: &mut ZRSide, what: &str) {
    let i = c.zpool.len() - 1;
    assert_eq!(i, r.zpool.len() - 1, "{}: pool lengths", what);
    let (cr, rr) = (c.apply(&ZOp::Union(i, i)), r.apply(&ZOp::Union(i, i)));
    assert!(matches!(cr, ZRes::Zdd(Some(_))), "{}: {:?}", what, cr);
    assert_eq!(cr, rr, "{}: family / dag size", what);
    let (cc, rc) = (c.counters(true), r.counters(true));
    assert_eq!(cc.live(), rc.live(), "{}: live counters / order", what);
    assert_eq!((cc.keys_z, cc.dead_z), (rc.keys_z, rc.dead_z), "{}: keysZ/deadZ", what);
    assert_eq!(c.debug_check(), 0, "{}: C DebugCheck", what);
    assert_eq!(r.debug_check(), 0, "{}: Rust DebugCheck", what);
}

/// ZDD operations on indices beyond `sizeZ`: the easy resize (index below
/// `maxSizeZ = sizeZ + DD_DEFAULT_RESIZE`) and the reallocating one, after a
/// shuffle that makes `permZ` non-trivial.
#[test]
fn zdd_ops_on_new_indices() {
    let levels = [0, 1, 2];
    let mut c = ZCSide::new(&levels, 1);
    let mut r = ZRSide::new(&levels, 1);
    /* {{0},{2}} */
    for side in 0..2 {
        if side == 0 {
            // SAFETY: plain C calls on c.dd; results referenced via cpush.
            unsafe {
                let one = ffi::Cudd_ReadOne(c.dd);
                let a = Cudd_zddChange(c.dd, one, 0);
                cpush(&mut c, a);
                let b = Cudd_zddChange(c.dd, one, 2);
                cpush(&mut c, b);
                let u = Cudd_zddUnion(c.dd, a, b);
                cpush(&mut c, u);
                let mut perm = [2, 0, 1];
                assert_eq!(Cudd_zddShuffleHeap(c.dd, perm.as_mut_ptr()), 1);
            }
        } else {
            let one = r.dd.read_one();
            let a = r.dd.zdd_change(one, 0);
            rpush(&mut r, a);
            let b = r.dd.zdd_change(one, 2);
            rpush(&mut r, b);
            let u = r.dd.zdd_union(a.unwrap(), b.unwrap());
            rpush(&mut r, u);
            assert_eq!(r.dd.zdd_shuffle_heap(&[2, 0, 1]), 1);
        }
    }
    same(&mut c, &mut r, "after shuffle");
    let u = 2;
    /* Change on index 5 (< maxSizeZ = 13): easy resize. */
    let cdd = c.dd;
    let cu = c.zpool[u];
    // SAFETY: plain C calls on live nodes of cdd.
    cpush(&mut c, unsafe { Cudd_zddChange(cdd, cu, 5) });
    let ru = r.zpool[u];
    let x = r.dd.zdd_change(ru, 5);
    rpush(&mut r, x);
    same(&mut c, &mut r, "change(5)");
    /* Subset1 / Subset0 on fresh indices. */
    let cl = *c.zpool.last().unwrap();
    // SAFETY: plain C calls on live nodes of cdd.
    cpush(&mut c, unsafe { Cudd_zddSubset1(cdd, cl, 5) });
    let rl = *r.zpool.last().unwrap();
    let x = r.dd.zdd_subset1(rl, 5);
    rpush(&mut r, x);
    same(&mut c, &mut r, "subset1(5)");
    // SAFETY: plain C calls on live nodes of cdd.
    cpush(&mut c, unsafe { Cudd_zddSubset0(cdd, cu, 7) });
    let x = r.dd.zdd_subset0(ru, 7);
    rpush(&mut r, x);
    same(&mut c, &mut r, "subset0(7) on a new index");
    /* Change on index 30 (>= maxSizeZ): reallocating resize. */
    // SAFETY: plain C calls on live nodes of cdd.
    cpush(&mut c, unsafe { Cudd_zddChange(cdd, cl, 30) });
    let x = r.dd.zdd_change(rl, 30);
    rpush(&mut r, x);
    same(&mut c, &mut r, "change(30)");
    assert_eq!(unsafe { Cudd_ReadZddSize(c.dd) }, 31);
    assert_eq!(r.dd.read_zdd_size(), 31);
    /* An ITE over the grown universe. */
    let k = c.zpool.len();
    let (ci, ri) = (c.apply(&ZOp::Ite(k - 1, 2, k - 3)), r.apply(&ZOp::Ite(k - 1, 2, k - 3)));
    assert_eq!(ci, ri, "ite after growth");
    same(&mut c, &mut r, "ite after growth");
}

/// `Cudd_zddPortFromBdd` with `sizeZ < size`: the ZDD node for the extra BDD
/// variable is created in the recursion (ZDD table grows, universe rebuilt);
/// `Cudd_zddPortToBdd` with `sizeZ > size` creates BDD variables.
#[test]
fn port_with_mismatched_sizes() {
    let levels = [0, 1, 2];
    let mut c = ZCSide::new(&levels, 1);
    let mut r = ZRSide::new(&levels, 1);
    // SAFETY: plain C calls; BDD results referenced and kept in bpool.
    unsafe {
        let v3 = ffi::Cudd_bddNewVar(c.dd);
        let v1 = ffi::Cudd_bddIthVar(c.dd, 1);
        let f = ffi::Cudd_bddAnd(c.dd, v3, (v1 as usize ^ 1) as *mut CNode);
        ffi::Cudd_Ref(f);
        c.bpool.push(f);
    }
    let v3 = r.dd.bdd_new_var().unwrap();
    let v1 = r.dd.bdd_ith_var(1).unwrap();
    let f = r.dd.bdd_and(v3, v1.not()).unwrap();
    r.dd.ref_(f);
    r.bpool.push(f);
    let (cr, rr) = (c.apply(&ZOp::PortFromBdd(0)), r.apply(&ZOp::PortFromBdd(0)));
    assert!(matches!(cr, ZRes::Zdd(Some(_))), "{:?}", cr);
    assert_eq!(cr, rr, "port from bdd");
    same(&mut c, &mut r, "port from bdd");
    assert_eq!(r.dd.read_zdd_size(), 4);
    /* Now sizeZ == size == 4; add ZDD variables 4..6 and port back. */
    let cz = unsafe { Cudd_zddIthVar(c.dd, 6) };
    cpush(&mut c, cz);
    let rz = r.dd.zdd_ith_var(6);
    rpush(&mut r, rz);
    let k = c.zpool.len();
    let (cu, ru) = (c.apply(&ZOp::Union(k - 1, k - 2)), r.apply(&ZOp::Union(k - 1, k - 2)));
    assert_eq!(cu, ru);
    let k = c.zpool.len() - 1;
    let (cb, rb) = (c.apply(&ZOp::PortToBdd(k)), r.apply(&ZOp::PortToBdd(k)));
    assert!(matches!(cb, ZRes::Bdd(Some(_))), "{:?}", cb);
    assert_eq!(cb, rb, "port to bdd");
    assert_eq!(unsafe { ffi::Cudd_ReadSize(c.dd) }, r.dd.read_size());
    same(&mut c, &mut r, "port to bdd");
}

/// `Cudd_zddVarsFromBddVars` (not all new) when `sizeZ > size * mult`: the
/// tail of the shuffle permutation is the identity on the extra indices.
#[test]
fn vars_from_bdd_vars_with_extra_zdd_vars() {
    let levels = [0, 0, 1]; /* BDD order 1 0 2 */
    for mult in [1, 2] {
        let mut c = ZCSide::new(&levels, mult);
        let mut r = ZRSide::new(&levels, mult);
        // SAFETY: plain C calls.
        let cz = unsafe { Cudd_zddIthVar(c.dd, 8) };
        cpush(&mut c, cz);
        let rz = r.dd.zdd_ith_var(8);
        rpush(&mut r, rz);
        let mut perm: Vec<c_int> = (0..9).rev().collect();
        assert_eq!(unsafe { Cudd_zddShuffleHeap(c.dd, perm.as_mut_ptr()) }, 1);
        assert_eq!(r.dd.zdd_shuffle_heap(&perm), 1);
        same(&mut c, &mut r, "before");
        let other = 3 - mult;
        assert_eq!(unsafe { Cudd_zddVarsFromBddVars(c.dd, other) }, r.dd.zdd_vars_from_bdd_vars(other));
        same(&mut c, &mut r, "after VarsFromBddVars");
        // SAFETY: read-only walk of the C tree.
        let ct = c_tree(unsafe { Cudd_ReadZddTree(c.dd) });
        check_mult_tree(&ct, &r_tree(&r.dd), 3, other as u32, "extra ZDD vars");
    }
}

/// The ZDD group tree after `Cudd_zddVarsFromBddVars(dd, mult)` with
/// `nb` BDD variables: Rust has exactly one `MTR_FIXED` group of `mult`
/// positions per BDD variable, each indexed by a ZDD variable derived from
/// a BDD variable, and every Rust row is also a C row. C may have more
/// rows: when `addMultiplicityGroups` overflows `vmask` (C UB) it groups the
/// remaining ZDD variables too if the bytes past the array happen to be 0.
fn check_mult_tree(c: &[TreeRow], r: &[TreeRow], nb: u32, mult: u32, what: &str) {
    if mult == 1 {
        assert_eq!(c, r, "{}: tree", what);
        return;
    }
    let fixed: Vec<&TreeRow> = r.iter().filter(|t| t.0 == cudd::mtr::MTR_FIXED).collect();
    assert_eq!(fixed.len() as u32, nb, "{}: Rust groups {:?}", what, r);
    for t in &fixed {
        assert!(t.2 == mult && t.3 < nb * mult, "{}: Rust group {:?}", what, t);
    }
    let mut cs: Vec<TreeRow> = c.to_vec();
    for t in r {
        let k = cs.iter().position(|x| x == t).unwrap_or_else(|| panic!("{}: Rust row {:?} not in C tree {:?}", what, t, c));
        cs.remove(k);
    }
    for t in &cs {
        assert_eq!(t.0, cudd::mtr::MTR_FIXED, "{}: extra C row {:?}", what, t);
    }
}

/// `Cudd_zddVarsFromBddVars(dd, 2)` with more ZDD variables than
/// `2 * size` and no BDD tree (`Cudd_Init(3, 9, ..)`), and with a BDD group
/// tree that extends past the BDD variables. `addMultiplicityGroups` then
/// indexes `vmask`/`lmask` (allocated with `dd->size` entries) past their
/// end: heap-buffer-overflow in C (AddressSanitizer, cuddAPI.c:4756), and
/// the C tree depends on the heap contents. The port used to panic; it now
/// groups the ZDD variables derived from BDD variables only (see
/// [`check_mult_tree`]).
#[test]
fn multiplicity_groups_past_bdd_size() {
    for (nz, mult, bdd_tree) in [(9, 2, None), (8, 2, None), (7, 2, None), (12, 3, None), (0, 2, Some((0u32, 6u32))), (0, 2, Some((1, 4)))] {
        let what = format!("Cudd_Init(3, {}), tree {:?}, mult {}", nz, bdd_tree, mult);
        // SAFETY: plain C calls; the manager is freed at the end.
        let (cret, crows, cperm, cdc) = unsafe {
            let dd = ffi::Cudd_Init(3, nz, ffi::CUDD_UNIQUE_SLOTS, difftest::ops_g4a::cache_slots(), 0);
            if let Some((low, size)) = bdd_tree {
                assert!(!Cudd_MakeTreeNode(dd, low, size, MTR_DEFAULT).is_null());
            }
            let ret = Cudd_zddVarsFromBddVars(dd, mult);
            let rows = c_tree(Cudd_ReadZddTree(dd));
            let sz = Cudd_ReadZddSize(dd);
            let perm: Vec<i32> = (0..sz).map(|i| ffi_read_perm_zdd(dd, i)).collect();
            let dc = ffi::Cudd_DebugCheck(dd);
            ffi::Cudd_Quit(dd);
            (ret, rows, perm, dc)
        };
        let mut dd = DdManager::init(3, nz as u32, CUDD_UNIQUE_SLOTS, difftest::ops_g4a::cache_slots(), 0).unwrap();
        if let Some((low, size)) = bdd_tree {
            assert!(dd.make_tree_node(low, size, MTR_DEFAULT).is_some());
        }
        let rret = dd.zdd_vars_from_bdd_vars(mult);
        let rperm: Vec<i32> = (0..dd.read_zdd_size()).map(|i| dd.read_perm_zdd(i)).collect();
        assert_eq!(cret, rret, "{}: return value", what);
        assert_eq!(cperm, rperm, "{}: permZ", what);
        check_mult_tree(&crows, &r_tree(&dd), 3, mult as u32, &what);
        assert_eq!(cdc, 0);
        assert_eq!(dd.debug_check(), 0);
    }
}

fn ffi_read_perm_zdd(dd: *mut CMgr, i: c_int) -> i32 {
    extern "C" {
        fn Cudd_ReadPermZdd(dd: *mut CMgr, i: c_int) -> c_int;
    }
    // SAFETY: plain accessor.
    unsafe { Cudd_ReadPermZdd(dd, i) }
}

/// `cuddZddDiff` ignores a `DD_NON_CONSTANT` cache entry left by
/// `Cudd_zddDiffConst`, and a second `Cudd_zddDiffConst` on the same
/// operands returns the cached `DD_NON_CONSTANT`. C crashes on both (its
/// `cuddCacheLookup2Zdd` reads `Cudd_Regular(DD_NON_CONSTANT)->ref`, i.e.
/// `NULL->ref`), so this is checked against the set semantics only.
#[test]
fn diff_after_diff_const_rust_only() {
    let mut r = ZRSide::new(&[0, 1, 2], 1);
    let dd = &mut r.dd;
    let one = dd.read_one();
    let a = dd.zdd_change(one, 0).unwrap();
    dd.ref_(a);
    let b = dd.zdd_change(one, 1).unwrap();
    dd.ref_(b);
    let p = dd.zdd_union(a, b).unwrap(); /* {{0},{1}} */
    dd.ref_(p);
    let q = a; /* {{0}} */
    let nc = dd.zdd_diff_const(p, q);
    assert_ne!(nc, dd.read_zero());
    assert_eq!(dd.zdd_diff_const(p, q), nc, "second DiffConst (C: NULL->ref)");
    let d = dd.zdd_diff(p, q).unwrap(); /* {{1}} */
    assert_eq!(d, b, "Diff after DiffConst");
    assert_eq!(dd.zdd_diff_const(q, p), dd.read_zero(), "inclusion");
    let f = r_family(dd, d);
    assert_eq!(f.sets.unwrap().into_iter().collect::<Vec<_>>(), vec![1u32 << 1]);
    for n in [a, b, p] {
        dd.recursive_deref_zdd(n);
    }
    assert_eq!(dd.debug_check(), 0);
}

/* ---------------------------------------------------------------------- */
/* Hook lists mutated by a hook during the pass                            */
/* ---------------------------------------------------------------------- */

mod hooks {
    use std::os::raw::{c_char, c_int, c_void};
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    use cudd::{CuddHookType as H, CuddReorderingType as R, DdManager};
    use difftest::ffi::{self, DdManager as CMgr};

    type CHook = extern "C" fn(*mut CMgr, *const c_char, *mut c_void) -> c_int;
    extern "C" {
        fn Cudd_AddHook(dd: *mut CMgr, f: CHook, where_: c_int) -> c_int;
        fn Cudd_RemoveHook(dd: *mut CMgr, f: CHook, where_: c_int) -> c_int;
        fn Cudd_zddReduceHeap(dd: *mut CMgr, heuristic: c_int, minsize: c_int) -> c_int;
        fn Cudd_ReduceHeap(dd: *mut CMgr, heuristic: c_int, minsize: c_int) -> c_int;
        fn Cudd_zddIthVar(dd: *mut CMgr, i: c_int) -> *mut ffi::DdNode;
    }
    const PRE_GC: c_int = 0;
    const PRE_REORD: c_int = 2;
    const POST_REORD: c_int = 3;
    const SIFT: c_int = R::Sift as c_int;

    /* Call counters: [C, Rust] per hook. Only `hook_list_mutation` uses them. */
    static COUNT_A: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
    static COUNT_B: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
    static COUNT_C: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
    static COUNT_G: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];

    extern "C" fn c_a(_: *mut CMgr, _: *const c_char, _: *mut c_void) -> c_int {
        COUNT_A[0].fetch_add(1, SeqCst);
        1
    }
    extern "C" fn c_b(_: *mut CMgr, _: *const c_char, _: *mut c_void) -> c_int {
        COUNT_B[0].fetch_add(1, SeqCst);
        1
    }
    extern "C" fn c_c(_: *mut CMgr, _: *const c_char, _: *mut c_void) -> c_int {
        COUNT_C[0].fetch_add(1, SeqCst);
        1
    }
    extern "C" fn c_g(_: *mut CMgr, _: *const c_char, _: *mut c_void) -> c_int {
        COUNT_G[0].fetch_add(1, SeqCst);
        1
    }
    /// Pre-reordering: appends `a` (runs later in the same pass in C).
    extern "C" fn c_add(dd: *mut CMgr, _: *const c_char, _: *mut c_void) -> c_int {
        // SAFETY: dd is the live manager running the hook.
        unsafe { Cudd_AddHook(dd, c_a, PRE_REORD) };
        1
    }
    /// Post-reordering: removes the earlier `b` and the later `c`; also adds
    /// the pre-GC hook `g` from a pre-GC hook (`c_gadd`).
    extern "C" fn c_rm(dd: *mut CMgr, _: *const c_char, _: *mut c_void) -> c_int {
        // SAFETY: dd is the live manager running the hook.
        unsafe {
            Cudd_RemoveHook(dd, c_b, POST_REORD);
            Cudd_RemoveHook(dd, c_c, POST_REORD);
        }
        1
    }
    extern "C" fn c_gadd(dd: *mut CMgr, _: *const c_char, _: *mut c_void) -> c_int {
        // SAFETY: dd is the live manager running the hook.
        unsafe { Cudd_AddHook(dd, c_g, PRE_GC) };
        1
    }

    fn r_a(_: &mut DdManager, _: &str, _: usize) -> i32 {
        COUNT_A[1].fetch_add(1, SeqCst);
        1
    }
    fn r_b(_: &mut DdManager, _: &str, _: usize) -> i32 {
        COUNT_B[1].fetch_add(1, SeqCst);
        1
    }
    fn r_c(_: &mut DdManager, _: &str, _: usize) -> i32 {
        COUNT_C[1].fetch_add(1, SeqCst);
        1
    }
    fn r_g(_: &mut DdManager, _: &str, _: usize) -> i32 {
        COUNT_G[1].fetch_add(1, SeqCst);
        1
    }
    fn r_add(dd: &mut DdManager, _: &str, _: usize) -> i32 {
        dd.add_hook(r_a, H::PreReorderingHook);
        1
    }
    fn r_rm(dd: &mut DdManager, _: &str, _: usize) -> i32 {
        dd.remove_hook(r_b, H::PostReorderingHook);
        dd.remove_hook(r_c, H::PostReorderingHook);
        1
    }
    fn r_gadd(dd: &mut DdManager, _: &str, _: usize) -> i32 {
        dd.add_hook(r_g, H::PreGcHook);
        1
    }

    fn counts() -> [[usize; 2]; 4] {
        [&COUNT_A, &COUNT_B, &COUNT_C, &COUNT_G].map(|c| [c[0].load(SeqCst), c[1].load(SeqCst)])
    }

    /// C walks the live `DdHook` list (`hook = hook->next` after the call), so
    /// a hook appended by a hook runs in the same pass, a later hook removed
    /// by a hook does not run, and removing an earlier hook does not disturb
    /// the walk. Checked for the ZDD and BDD reordering hooks and the GC hook.
    #[test]
    fn hook_list_mutation() {
        // SAFETY: plain C calls; the manager is freed at the end.
        let cres = unsafe {
            let dd = ffi::Cudd_Init(0, 4, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
            for i in 0..3 {
                ffi::Cudd_bddNewVar(dd);
                Cudd_zddIthVar(dd, i);
            }
            assert_eq!(Cudd_AddHook(dd, c_add, PRE_REORD), 1);
            assert_eq!(Cudd_AddHook(dd, c_b, POST_REORD), 1);
            assert_eq!(Cudd_AddHook(dd, c_rm, POST_REORD), 1);
            assert_eq!(Cudd_AddHook(dd, c_c, POST_REORD), 1);
            assert_eq!(Cudd_AddHook(dd, c_gadd, PRE_GC), 1);
            let z = Cudd_zddReduceHeap(dd, SIFT, 0);
            let b = Cudd_ReduceHeap(dd, SIFT, 0);
            ffi::Cudd_Quit(dd);
            (z, b)
        };
        let mut dd = DdManager::init(0, 4, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
        for i in 0..3 {
            dd.bdd_new_var();
            dd.zdd_ith_var(i);
        }
        assert_eq!(dd.add_hook(r_add, H::PreReorderingHook), 1);
        assert_eq!(dd.add_hook(r_b, H::PostReorderingHook), 1);
        assert_eq!(dd.add_hook(r_rm, H::PostReorderingHook), 1);
        assert_eq!(dd.add_hook(r_c, H::PostReorderingHook), 1);
        assert_eq!(dd.add_hook(r_gadd, H::PreGcHook), 1);
        let rres = (dd.zdd_reduce_heap(R::Sift, 0), dd.reduce_heap(R::Sift, 0));
        assert_eq!(cres, rres, "return values");
        let n = counts();
        eprintln!("hook calls [C, Rust]: a {:?} b {:?} c {:?} g {:?}", n[0], n[1], n[2], n[3]);
        for (name, k) in ["a (added)", "b (earlier, removed)", "c (later, removed)", "g (added pre-GC)"].iter().zip(n) {
            assert_eq!(k[0], k[1], "calls of hook {}", name);
        }
        /* The C numbers (pinned): a runs in both passes, b only in the
         * first, c never, g in both GCs after the first. */
        assert_eq!(n.map(|k| k[0]), [2, 1, 0, 2]);
    }
}
