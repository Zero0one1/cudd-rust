//! AUDITC2: targeted lockstep tests of the core invariants (cuddTable.c,
//! cuddRef.c, cuddCache.c, cuddBddIte.c, cuddReorder.c), against the C
//! library. Each scenario drives one path an audit of the C/Rust code pair
//! singled out, and after every step compares `Cudd_DebugCheck`,
//! `Cudd_CheckKeys`, the node, dead and free-list counts and the results
//! (structure listing, so complement bits and sharing are compared too).
//!
//! Seeds: `CUDD_DIFFTEST_SALT` (decimal) perturbs the random scenarios.

use cudd::{DdNode, CUDD_REORDER_SIFT, DD_NON_CONSTANT};
use difftest::ffi::{self, DdManager as CMgr, DdNode as CNode};
use difftest::{CSide, RSide, Rng};
use std::os::raw::c_int;

extern "C" {
    fn Cudd_CheckKeys(dd: *mut CMgr) -> c_int;
    fn Cudd_ShuffleHeap(dd: *mut CMgr, permutation: *mut c_int) -> c_int;
    fn Cudd_ReduceHeap(dd: *mut CMgr, heuristic: c_int, minsize: c_int) -> c_int;
    fn Cudd_ReadInvPerm(dd: *mut CMgr, i: c_int) -> c_int;
    fn cuddUniqueInter(dd: *mut CMgr, index: c_int, t: *mut CNode, e: *mut CNode) -> *mut CNode;
    fn fault_free_list_len(dd: *const CMgr) -> usize;
    fn Cudd_SetLooseUpTo(dd: *mut CMgr, lut: std::os::raw::c_uint);
    fn Cudd_AutodynEnable(dd: *mut CMgr, method: c_int);
    fn Cudd_SetNextReordering(dd: *mut CMgr, next: std::os::raw::c_uint);
    fn Cudd_addConst(dd: *mut CMgr, c: f64) -> *mut CNode;
    fn cuddDestroySubtables(dd: *mut CMgr, n: c_int) -> c_int;
}

const C_REORDER_SIFT: c_int = 4;

fn salt() -> u64 {
    std::env::var("CUDD_DIFFTEST_SALT").ok().and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// Strict state of one side: counters plus free-list length, `invperm`.
#[derive(Debug, PartialEq)]
struct Hard {
    counters: difftest::Counters,
    free: usize,
    invperm: Vec<i32>,
}

fn c_hard(c: &CSide) -> Hard {
    // SAFETY: read-only accessors on a live manager.
    unsafe {
        let n = ffi::Cudd_ReadSize(c.dd);
        Hard {
            counters: c.counters(),
            free: fault_free_list_len(c.dd),
            invperm: (0..n).map(|i| Cudd_ReadInvPerm(c.dd, i)).collect(),
        }
    }
}

fn r_hard(r: &RSide) -> Hard {
    let n = r.dd.read_size();
    Hard {
        counters: r.counters(),
        free: r.dd.fault_free_list_len(),
        invperm: (0..n).map(|i| r.dd.read_inv_perm(i)).collect(),
    }
}

/// perm/invperm must be inverse bijections on both sides.
fn assert_bijection(h: &Hard, ctx: &str) {
    let n = h.counters.perm.len();
    assert_eq!(h.invperm.len(), n, "{ctx}");
    for i in 0..n {
        let l = h.counters.perm[i];
        assert!((0..n as i32).contains(&l), "{ctx}: perm[{i}] = {l}");
        assert_eq!(h.invperm[l as usize], i as i32, "{ctx}: invperm[perm[{i}]]");
    }
}

/// `Cudd_DebugCheck` | `Cudd_CheckKeys` of the C side (statistics line of
/// CheckKeys goes to a temporary file).
fn c_check(c: &CSide) -> i32 {
    // SAFETY: plain C calls; the temporary stdout is restored and closed.
    unsafe {
        let old = ffi::Cudd_ReadStdout(c.dd);
        let tmp = ffi::tmpfile();
        ffi::Cudd_SetStdout(c.dd, tmp);
        let k = Cudd_CheckKeys(c.dd);
        ffi::Cudd_SetStdout(c.dd, old);
        ffi::fclose(tmp);
        ffi::Cudd_DebugCheck(c.dd) | k
    }
}

/// Invariants after a step: both sides clean, and (if `strict`) identical
/// hard state.
fn check(c: &CSide, r: &mut RSide, strict: bool, ctx: &str) {
    assert_eq!(c_check(c), 0, "C DebugCheck/CheckKeys: {ctx}");
    assert_eq!(r.debug_check(), 0, "Rust DebugCheck/CheckKeys: {ctx}");
    let (ch, rh) = (c_hard(c), r_hard(r));
    assert_bijection(&ch, ctx);
    assert_bijection(&rh, ctx);
    if strict {
        assert_eq!(ch, rh, "hard state: {ctx}");
    }
}

/// Pushes a C/Rust result pair (referenced) and compares the structure.
fn push_cmp(c: &mut CSide, r: &mut RSide, cn: *mut CNode, rn: DdNode, ctx: &str) {
    assert_eq!(cn.is_null(), false, "C NULL: {ctx}");
    // SAFETY: cn is a live node of c.dd.
    unsafe { ffi::Cudd_Ref(cn) };
    r.dd.ref_(rn);
    c.pool.push(cn);
    r.pool.push(rn);
    let i = c.pool.len() - 1;
    assert_eq!(c.dump(i), r.dump(i), "structure: {ctx}");
}

fn ci(c: &CSide, i: usize) -> *mut CNode {
    c.pool[i]
}

/// Base functions over 4 variables: the constants, the projections and some
/// small composite functions; then all complements. Everything stays
/// referenced in the pools (pool entries 0..len).
fn base_pool(c: &mut CSide, r: &mut RSide) -> usize {
    // SAFETY: plain C calls on live nodes.
    unsafe {
        let one = ffi::Cudd_ReadOne(c.dd);
        push_cmp(c, r, one, r.dd.read_one(), "one");
        for v in 0..4 {
            let cv = ffi::Cudd_bddIthVar(c.dd, v);
            let rv = r.dd.bdd_ith_var(v).unwrap();
            push_cmp(c, r, cv, rv, "var");
        }
        let specs: [(u8, usize, usize); 6] = [(0, 1, 2), (1, 2, 3), (2, 1, 4), (0, 3, 4), (1, 5, 6), (2, 7, 8)];
        for (k, (op, a, b)) in specs.iter().enumerate() {
            let (ca, cb, ra, rb) = (ci(c, *a), ci(c, *b), r.pool[*a], r.pool[*b]);
            let (cn, rn) = match op {
                0 => (ffi::Cudd_bddAnd(c.dd, ca, cb), r.dd.bdd_and(ra, rb).unwrap()),
                1 => (ffi::Cudd_bddXor(c.dd, ca, cb), r.dd.bdd_xor(ra, rb).unwrap()),
                _ => (ffi::Cudd_bddOr(c.dd, ca, cb), r.dd.bdd_or(ra, rb).unwrap()),
            };
            push_cmp(c, r, cn, rn, &format!("base {k}"));
        }
        let n = c.pool.len();
        for i in 0..n {
            let cn = (ci(c, i) as usize ^ 1) as *mut CNode;
            let rn = r.pool[i].not();
            push_cmp(c, r, cn, rn, "complement");
        }
    }
    c.pool.len()
}

/// Terminal-case normalisation for all complement combinations: ITE on all
/// triples, the binary operators on all pairs, IteConstant (including its
/// DD_NON_CONSTANT detection) and Leq (against the truth tables). All results
/// stay referenced, so no node dies and the hard state must match exactly
/// whatever the cache does.
#[test]
fn terminal_cases_all_complement_combinations() {
    let mut c = CSide::with_sizes(4, 256, 4096);
    let mut r = RSide::with_sizes(4, 256, 4096);
    let n = base_pool(&mut c, &mut r);
    check(&c, &mut r, true, "base pool");
    let tts: Vec<Vec<bool>> = (0..n).map(|i| r.truth_table(r.pool[i], 4)).collect();
    // SAFETY: all operands are live, referenced nodes of c.dd.
    unsafe {
        for a in 0..n {
            for b in 0..n {
                let (ca, cb, ra, rb) = (ci(&c, a), ci(&c, b), r.pool[a], r.pool[b]);
                // Leq against the oracle.
                let cl = ffi::Cudd_bddLeq(c.dd, ca, cb);
                let rl = r.dd.bdd_leq(ra, rb);
                let oracle = tts[a].iter().zip(&tts[b]).all(|(x, y)| !*x || *y) as i32;
                assert_eq!((cl, rl), (oracle, oracle), "Leq({a},{b})");
                // One operator at a time: each result is referenced before
                // the next call (an unreferenced fresh node found by a later
                // cache lookup would be "reclaimed" although not dead).
                for (k, name) in ["and", "or", "nand", "nor", "xor", "xnor", "intersect"].iter().enumerate() {
                    let (cn, rn) = match k {
                        0 => (ffi::Cudd_bddAnd(c.dd, ca, cb), r.dd.bdd_and(ra, rb)),
                        1 => (ffi::Cudd_bddOr(c.dd, ca, cb), r.dd.bdd_or(ra, rb)),
                        2 => (ffi::Cudd_bddNand(c.dd, ca, cb), r.dd.bdd_nand(ra, rb)),
                        3 => (ffi::Cudd_bddNor(c.dd, ca, cb), r.dd.bdd_nor(ra, rb)),
                        4 => (ffi::Cudd_bddXor(c.dd, ca, cb), r.dd.bdd_xor(ra, rb)),
                        5 => (ffi::Cudd_bddXnor(c.dd, ca, cb), r.dd.bdd_xnor(ra, rb)),
                        _ => (ffi::Cudd_bddIntersect(c.dd, ca, cb), r.dd.bdd_intersect(ra, rb)),
                    };
                    push_cmp(&mut c, &mut r, cn, rn.unwrap(), &format!("{name}({a},{b})"));
                }
                // Intersect is a witness: included in f & g, zero iff disjoint.
                let w = r.truth_table(*r.pool.last().unwrap(), 4);
                let both: Vec<bool> = tts[a].iter().zip(&tts[b]).map(|(x, y)| *x && *y).collect();
                assert!(w.iter().zip(&both).all(|(x, y)| !*x || *y), "intersect({a},{b}) not included");
                assert_eq!(w.iter().any(|x| *x), both.iter().any(|x| *x), "intersect({a},{b}) witness");
                for _ in 0..7 {
                    ffi::Cudd_RecursiveDeref(c.dd, c.pool.pop().unwrap());
                    r.dd.recursive_deref(r.pool.pop().unwrap());
                }
            }
        }
        // The dereferenced results died: collect them on both sides so the
        // triple loop starts from equal hard state.
        assert_eq!(ffi::cuddGarbageCollect(c.dd, 1), r.dd.garbage_collect());
        check(&c, &mut r, true, "after pairs");
        for a in 0..n {
            for b in 0..n {
                for h in 0..n {
                    let (ca, cb, ch) = (ci(&c, a), ci(&c, b), ci(&c, h));
                    let (ra, rb, rh) = (r.pool[a], r.pool[b], r.pool[h]);
                    let ctx = format!("ite({a},{b},{h})");
                    let cn = ffi::Cudd_bddIte(c.dd, ca, cb, ch);
                    let rn = r.dd.bdd_ite(ra, rb, rh).unwrap();
                    push_cmp(&mut c, &mut r, cn, rn, &ctx);
                    let tt = r.truth_table(rn, 4);
                    for (k, t) in tt.iter().enumerate() {
                        assert_eq!(*t, if tts[a][k] { tts[b][k] } else { tts[h][k] }, "{ctx} semantics");
                    }
                    // IteConstant: DD_NON_CONSTANT on both sides, or the
                    // same existing function.
                    let ck = ffi::Cudd_bddIteConstant(c.dd, ca, cb, ch);
                    let rk = r.dd.bdd_ite_constant(ra, rb, rh);
                    let cnc = ck as usize == 1;
                    assert_eq!(cnc, rk == DD_NON_CONSTANT, "{ctx} IteConstant non-constant");
                    let is_const = tt.iter().all(|x| *x) || tt.iter().all(|x| !*x);
                    if !cnc {
                        push_cmp(&mut c, &mut r, ck, rk, &format!("{ctx} IteConstant"));
                        assert_eq!(r.truth_table(rk, 4), tt, "{ctx} IteConstant value");
                        ffi::Cudd_RecursiveDeref(c.dd, c.pool.pop().unwrap());
                        r.dd.recursive_deref(r.pool.pop().unwrap());
                    } else {
                        assert!(!is_const, "{ctx}: IteConstant says non-constant for a constant");
                    }
                    if (a * n + b) * n + h & 63 == 0 {
                        check(&c, &mut r, true, &ctx);
                    }
                }
            }
        }
    }
    check(&c, &mut r, true, "end");
}

/// Reclaim paths: a dead node found again by `cuddUniqueInter` and a dead
/// result found in the computed table (`cuddCacheLookup*` reclaims it); the
/// dead counts of the subtables must come back exactly.
#[test]
fn reclaim_through_unique_table_and_cache() {
    let mut c = CSide::with_sizes(6, 256, 4096);
    let mut r = RSide::with_sizes(6, 256, 4096);
    // SAFETY: plain C calls on live, referenced nodes.
    unsafe {
        let cv: Vec<_> = (0..6).map(|i| ffi::Cudd_bddIthVar(c.dd, i)).collect();
        let rv: Vec<_> = (0..6).map(|i| r.dd.bdd_ith_var(i).unwrap()).collect();
        // f = x0 & x1 & ... & x5 (a chain of 6 nodes), g = ITE(x0, x2^x4, x5)
        let mut cf = ffi::Cudd_ReadOne(c.dd);
        let mut rf = r.dd.read_one();
        ffi::Cudd_Ref(cf);
        r.dd.ref_(rf);
        for i in (0..6).rev() {
            let cn = ffi::Cudd_bddAnd(c.dd, cv[i], cf);
            let rn = r.dd.bdd_and(rv[i], rf).unwrap();
            ffi::Cudd_Ref(cn);
            r.dd.ref_(rn);
            ffi::Cudd_RecursiveDeref(c.dd, cf);
            r.dd.recursive_deref(rf);
            cf = cn;
            rf = rn;
        }
        check(&c, &mut r, true, "chain built");
        // Kill the chain: its 5 nodes above the projection function x5 die
        // (dead == 5) and stay in the table.
        ffi::Cudd_RecursiveDeref(c.dd, cf);
        r.dd.recursive_deref(rf);
        assert_eq!((ffi::Cudd_ReadDead(c.dd), r.dd.read_dead()), (5, 5));
        check(&c, &mut r, true, "chain dead");
        // Re-create the top node directly: cuddUniqueInter must reclaim it
        // and its whole (dead) cone.
        let ct = ffi::Cudd_T(cf);
        let rt = r.dd.t(rf);
        let cn = cuddUniqueInter(c.dd, 0, ct, ffi::Cudd_ReadLogicZero(c.dd));
        let rn = r.dd.cudd_unique_inter(0, rt, r.dd.read_logic_zero()).unwrap();
        assert_eq!(cn, cf, "C reclaims the same node");
        assert_eq!(rn, rf, "Rust reclaims the same node");
        push_cmp(&mut c, &mut r, cn, rn, "reclaimed by cuddUniqueInter");
        assert_eq!(ffi::Cudd_ReadDead(c.dd), 0);
        check(&c, &mut r, true, "reclaimed");
        // Cache reclaim: compute g, kill it, compute again (cache hit).
        let cx = ffi::Cudd_bddXor(c.dd, cv[2], cv[4]);
        let rx = r.dd.bdd_xor(rv[2], rv[4]).unwrap();
        push_cmp(&mut c, &mut r, cx, rx, "xor");
        let cg = ffi::Cudd_bddIte(c.dd, cv[0], cx, cv[5]);
        let rg = r.dd.bdd_ite(rv[0], rx, rv[5]).unwrap();
        push_cmp(&mut c, &mut r, cg, rg, "ite");
        ffi::Cudd_RecursiveDeref(c.dd, c.pool.pop().unwrap());
        r.dd.recursive_deref(r.pool.pop().unwrap());
        assert!(ffi::Cudd_ReadDead(c.dd) > 0);
        check(&c, &mut r, true, "ite dead");
        let cg2 = ffi::Cudd_bddIte(c.dd, cv[0], cx, cv[5]);
        let rg2 = r.dd.bdd_ite(rv[0], rx, rv[5]).unwrap();
        assert_eq!((cg2, rg2), (cg, rg), "same nodes back");
        push_cmp(&mut c, &mut r, cg2, rg2, "ite again");
        assert_eq!(ffi::Cudd_ReadDead(c.dd), 0);
        check(&c, &mut r, true, "ite reclaimed");
        // Garbage collection with nothing dead and with dead nodes.
        assert_eq!(ffi::cuddGarbageCollect(c.dd, 1), r.dd.garbage_collect());
        ffi::Cudd_RecursiveDeref(c.dd, c.pool.pop().unwrap());
        r.dd.recursive_deref(r.pool.pop().unwrap());
        assert_eq!(ffi::cuddGarbageCollect(c.dd, 1), r.dd.garbage_collect());
        check(&c, &mut r, true, "collected");
    }
}

/// Monotonic growth in tiny subtables: `cuddUniqueInter` rehashes during
/// insertion (no dead nodes, so no GC), new variables are created at levels
/// (`cuddInsertSubtables`, also past `maxSize`), `Cudd_bddIthVar` far beyond
/// the size (`ddResizeTable`'s reallocation branch), with a variable map in
/// place. Nothing dies, so everything is strict.
#[test]
fn rehash_insert_subtables_resize_strict() {
    let mut rng = Rng::new(0xa0d1_7c2 ^ salt().wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let mut c = CSide::with_sizes(3, 8, 1024);
    let mut r = RSide::with_sizes(3, 8, 1024);
    check(&c, &mut r, true, "init");
    // SAFETY: plain C calls on live, referenced nodes.
    unsafe {
        for step in 0..400 {
            let size = ffi::Cudd_ReadSize(c.dd) as usize;
            let roll = rng.below(100);
            let ctx = format!("step {step} roll {roll}");
            if roll < 6 && size < 40 {
                let l = rng.below(size + 1);
                let cn = ffi::Cudd_bddNewVarAtLevel(c.dd, l as c_int);
                let rn = r.dd.bdd_new_var_at_level(l as i32).unwrap();
                push_cmp(&mut c, &mut r, cn, rn, &format!("{ctx} new var at {l}"));
            } else if roll < 8 && size < 40 {
                let i = size + rng.below(12);
                let cn = ffi::Cudd_bddIthVar(c.dd, i as c_int);
                let rn = r.dd.bdd_ith_var(i as i32).unwrap();
                push_cmp(&mut c, &mut r, cn, rn, &format!("{ctx} ith var {i}"));
            } else if roll < 9 {
                // A variable map x_i -> x_{n-1-i}: kept across insertions.
                let n = size as c_int;
                let mut cx: Vec<_> = (0..n).map(|i| ffi::Cudd_bddIthVar(c.dd, i)).collect();
                let mut cy: Vec<_> = (0..n).map(|i| ffi::Cudd_bddIthVar(c.dd, n - 1 - i)).collect();
                let rx: Vec<_> = (0..n).map(|i| r.dd.bdd_ith_var(i).unwrap()).collect();
                let ry: Vec<_> = (0..n).map(|i| r.dd.bdd_ith_var(n - 1 - i).unwrap()).collect();
                extern "C" {
                    fn Cudd_SetVarMap(dd: *mut CMgr, x: *mut *mut CNode, y: *mut *mut CNode, n: c_int) -> c_int;
                }
                let a = Cudd_SetVarMap(c.dd, cx.as_mut_ptr(), cy.as_mut_ptr(), n);
                let b = r.dd.set_var_map(&rx, &ry, n);
                assert_eq!(a, b, "{ctx} SetVarMap");
            } else if c.pool.len() >= 2 {
                let (i, j, k) = (rng.below(c.pool.len()), rng.below(c.pool.len()), rng.below(c.pool.len()));
                let (ca, cb, cc) = (ci(&c, i), ci(&c, j), ci(&c, k));
                let (ra, rb, rc) = (r.pool[i], r.pool[j], r.pool[k]);
                let neg = rng.below(2) == 1;
                let (ca, ra) = if neg { ((ca as usize ^ 1) as *mut CNode, ra.not()) } else { (ca, ra) };
                let (cn, rn) = match rng.below(3) {
                    0 => (ffi::Cudd_bddAnd(c.dd, ca, cb), r.dd.bdd_and(ra, rb)),
                    1 => (ffi::Cudd_bddXor(c.dd, ca, cb), r.dd.bdd_xor(ra, rb)),
                    _ => (ffi::Cudd_bddIte(c.dd, ca, cb, cc), r.dd.bdd_ite(ra, rb, rc)),
                };
                push_cmp(&mut c, &mut r, cn, rn.unwrap(), &ctx);
            } else {
                let cn = ffi::Cudd_bddNewVar(c.dd);
                let rn = r.dd.bdd_new_var().unwrap();
                push_cmp(&mut c, &mut r, cn, rn, &format!("{ctx} new var"));
            }
            assert_eq!(ffi::Cudd_ReadDead(c.dd), 0, "{ctx}: nothing may die here");
            check(&c, &mut r, true, &ctx);
        }
        // Coverage: the subtables were rehashed (slots grew beyond the
        // initial 8 per variable) and the variable arrays were reallocated
        // (more than the initial maxSize = 3 + DD_DEFAULT_RESIZE variables).
        let size = ffi::Cudd_ReadSize(c.dd) as u32;
        assert!(size > 13, "only {size} variables");
        assert!(ffi::Cudd_ReadSlots(c.dd) > 8 * size, "no rehash");
        assert_eq!(ffi::Cudd_ReadGarbageCollections(c.dd), 0);
    }
}

/// Garbage collection in the middle of recursions: tiny subtables and cache,
/// many dead nodes, so `cuddUniqueInter` collects garbage (or rehashes) while
/// ITE/And/Xor recursions hold referenced intermediates, and the cache is
/// cleaned of dead entries. Results are compared strictly; the hard counters
/// with difftest's soft rule (a cache hit on one side only legitimately
/// changes keys/dead), plus the free list while not diverged.
#[test]
fn gc_during_recursion() {
    for round in 0..4u64 {
        let seed = 0x5eed_c2 + round + salt().wrapping_mul(0x2545_f491_4f6c_dd1d);
        let mut rng = Rng::new(seed);
        let nv = 10;
        let mut c = CSide::with_sizes(nv, 4, 16);
        let mut r = RSide::with_sizes(nv, 4, 16);
        let mut diverged: Option<usize> = None;
        // SAFETY: plain C calls on live, referenced nodes.
        unsafe {
            // Keep the GC fraction low (cuddRehash resets it once slots >
            // looseUpTo), so that cuddUniqueInter collects garbage often.
            Cudd_SetLooseUpTo(c.dd, 1);
            r.dd.set_loose_up_to(1);
            for v in 0..nv as c_int {
                let (cv, rv) = (ffi::Cudd_bddIthVar(c.dd, v), r.dd.bdd_ith_var(v).unwrap());
                push_cmp(&mut c, &mut r, cv, rv, "var");
            }
            let gc0 = ffi::Cudd_ReadGarbageCollections(c.dd);
            for step in 0..1500 {
                let ctx = format!("seed {seed} step {step}");
                let len = c.pool.len();
                if len > 12 && rng.below(3) == 0 {
                    let k = rng.below(len - nv as usize) + nv as usize;
                    let cn = c.pool.swap_remove(k);
                    let rn = r.pool.swap_remove(k);
                    let how = rng.below(3);
                    if how == 0 {
                        ffi::Cudd_IterDerefBdd(c.dd, cn);
                        r.dd.iter_deref_bdd(rn);
                    } else if how == 1 {
                        // death row: dereferenced later, cleared by GC
                        ffi::Cudd_DelayedDerefBdd(c.dd, cn);
                        r.dd.delayed_deref_bdd(rn);
                    } else {
                        ffi::Cudd_RecursiveDeref(c.dd, cn);
                        r.dd.recursive_deref(rn);
                    }
                } else {
                    let (i, j, k) = (rng.below(len), rng.below(len), rng.below(len));
                    let (ca, cb, cc) = (ci(&c, i), ci(&c, j), ci(&c, k));
                    let (ra, rb, rc) = (r.pool[i], r.pool[j], r.pool[k]);
                    let m = rng.below(4);
                    let (ca, ra) = if m & 1 == 1 { ((ca as usize ^ 1) as *mut CNode, ra.not()) } else { (ca, ra) };
                    let (cb, rb) = if m & 2 == 2 { ((cb as usize ^ 1) as *mut CNode, rb.not()) } else { (cb, rb) };
                    let (cn, rn) = match rng.below(4) {
                        0 => (ffi::Cudd_bddAnd(c.dd, ca, cb), r.dd.bdd_and(ra, rb)),
                        1 => (ffi::Cudd_bddXor(c.dd, ca, cb), r.dd.bdd_xor(ra, rb)),
                        2 => (ffi::Cudd_bddIntersect(c.dd, ca, cb), r.dd.bdd_intersect(ra, rb)),
                        _ => (ffi::Cudd_bddIte(c.dd, ca, cb, cc), r.dd.bdd_ite(ra, rb, rc)),
                    };
                    push_cmp(&mut c, &mut r, cn, rn.unwrap(), &ctx);
                    if c.pool.len() > 40 {
                        // keep sizes small: drop the oldest non-variable
                        let cn = c.pool.remove(nv as usize);
                        let rn = r.pool.remove(nv as usize);
                        ffi::Cudd_RecursiveDeref(c.dd, cn);
                        r.dd.recursive_deref(rn);
                    }
                }
                check(&c, &mut r, false, &ctx);
                if diverged.is_none() {
                    let (cf, rf) = (fault_free_list_len(c.dd), r.dd.fault_free_list_len());
                    difftest::check_counters_soft(&c, &mut r, step, &mut diverged).unwrap_or_else(|e| panic!("{ctx}: {e}"));
                    if diverged.is_none() {
                        assert_eq!(cf, rf, "{ctx}: free list");
                    }
                } else {
                    difftest::check_counters_soft(&c, &mut r, step, &mut diverged).unwrap_or_else(|e| panic!("{ctx}: {e}"));
                }
            }
            assert!(
                ffi::Cudd_ReadGarbageCollections(c.dd) > gc0 + 5,
                "seed {seed}: the scenario must collect garbage during recursions"
            );
            // Final explicit collection: everything dead is freed on both
            // sides, so keys + free list cover the same chunks.
            ffi::cuddGarbageCollect(c.dd, 1);
            r.dd.garbage_collect();
            check(&c, &mut r, false, "final");
            if diverged.is_none() {
                assert_eq!(c_hard(&c), r_hard(&r), "seed {seed}: final hard state");
            }
            eprintln!(
                "gc_during_recursion seed {seed}: {} GCs, diverged at {diverged:?}",
                ffi::Cudd_ReadGarbageCollections(c.dd) - gc0
            );
        }
    }
}

/// Reordering (ShuffleHeap and sifting) after many nodes died: the
/// preprocessing GC must leave no dead node, every `cuddSwapInPlace` keeps
/// keys, the free list, the order and every live function equal to C.
///
/// Not compared: swapping *with* dead nodes. A pre-GC hook returning 0 (or
/// an expired time limit) makes `cuddGarbageCollect` give up, so
/// `ddReorderPreprocess` leaves dead nodes and `cuddSwapInPlace` meets them:
/// its y-layer GC dereferences the children of dead nodes a second time, so
/// live nodes get freed while referenced. C's outcome then depends on node
/// addresses (two runs of the same scenario gave 472 and 496 keys; the port
/// is deterministic, 482), so there is nothing to compare. The port's
/// `debug_assert!`s (C's DD_DEBUG asserts) stop it in debug builds.
#[test]
fn swap_in_place_after_deaths() {
    for round in 0..4u64 {
        let seed = 0xd0_5a9 + round + salt().wrapping_mul(0x9e37_79b9);
        let mut rng = Rng::new(seed);
        let nv = 8usize;
        let mut c = CSide::with_sizes(nv as u32, 16, 256);
        let mut r = RSide::with_sizes(nv as u32, 16, 256);
        // SAFETY: plain C calls on live, referenced nodes.
        unsafe {
            for v in 0..nv as c_int {
                let (cv, rv) = (ffi::Cudd_bddIthVar(c.dd, v), r.dd.bdd_ith_var(v).unwrap());
                push_cmp(&mut c, &mut r, cv, rv, "var");
            }
            for step in 0..60 {
                let len = c.pool.len();
                let (i, j, k) = (rng.below(len), rng.below(len), rng.below(len));
                let m = rng.below(2) == 1;
                let (ca, ra) =
                    if m { ((ci(&c, i) as usize ^ 1) as *mut CNode, r.pool[i].not()) } else { (ci(&c, i), r.pool[i]) };
                let cn = ffi::Cudd_bddIte(c.dd, ca, ci(&c, j), ci(&c, k));
                let rn = r.dd.bdd_ite(ra, r.pool[j], r.pool[k]).unwrap();
                push_cmp(&mut c, &mut r, cn, rn, &format!("build {step}"));
            }
            // Kill a third of the functions (dead nodes in many layers).
            for _ in 0..20 {
                let k = nv + rng.below(c.pool.len() - nv);
                ffi::Cudd_RecursiveDeref(c.dd, c.pool.swap_remove(k));
                r.dd.recursive_deref(r.pool.swap_remove(k));
            }
            check(&c, &mut r, true, "before reordering");
            assert!(ffi::Cudd_ReadDead(c.dd) > 0);
            for round2 in 0..6 {
                let ctx = format!("seed {seed} reorder {round2}");
                let (cres, rres) = if round2 % 3 == 2 {
                    (Cudd_ReduceHeap(c.dd, C_REORDER_SIFT, 0), r.dd.reduce_heap(CUDD_REORDER_SIFT, 0))
                } else {
                    let mut perm: Vec<c_int> = (0..nv as c_int).collect();
                    for x in (1..nv).rev() {
                        perm.swap(x, rng.below(x + 1));
                    }
                    let rperm: Vec<i32> = perm.clone();
                    (Cudd_ShuffleHeap(c.dd, perm.as_mut_ptr()), r.dd.shuffle_heap(&rperm))
                };
                assert_eq!(cres, rres, "{ctx}: return value");
                assert_eq!(ffi::Cudd_ReadDead(c.dd), 0, "{ctx}: no dead node after reordering");
                check(&c, &mut r, true, &ctx);
                let rows = difftest::assignments(nv, seed);
                for i in 0..c.pool.len() {
                    assert_eq!(c.dump(i), r.dump(i), "{ctx}: structure of pool {i}");
                    assert_eq!(c.eval_rows(ci(&c, i), &rows), r.eval_rows(r.pool[i], &rows), "{ctx}: function {i}");
                }
                // A few more deaths between reorderings.
                for _ in 0..3 {
                    let k = nv + rng.below(c.pool.len() - nv);
                    ffi::Cudd_RecursiveDeref(c.dd, c.pool.swap_remove(k));
                    r.dd.recursive_deref(r.pool.swap_remove(k));
                }
            }
        }
    }
}

/// Dynamic reordering triggered inside `cuddUniqueInter` in the middle of
/// recursions (the `reordered` retry loops of the public wrappers), with
/// deaths in between. Results and orders strict; counters with the soft rule.
#[test]
fn auto_reordering_inside_recursions() {
    for round in 0..3u64 {
        let seed = 0xa7_0d1 + round + salt().wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut rng = Rng::new(seed);
        let nv = 9;
        let mut c = CSide::with_sizes(nv, 16, 256);
        let mut r = RSide::with_sizes(nv, 16, 256);
        let mut diverged: Option<usize> = None;
        // SAFETY: plain C calls on live, referenced nodes.
        unsafe {
            Cudd_AutodynEnable(c.dd, C_REORDER_SIFT);
            r.dd.autodyn_enable(CUDD_REORDER_SIFT);
            Cudd_SetNextReordering(c.dd, 60);
            r.dd.set_next_reordering(60);
            for v in 0..nv as c_int {
                let (cv, rv) = (ffi::Cudd_bddIthVar(c.dd, v), r.dd.bdd_ith_var(v).unwrap());
                push_cmp(&mut c, &mut r, cv, rv, "var");
            }
            for step in 0..400 {
                let ctx = format!("seed {seed} step {step}");
                let len = c.pool.len();
                if len > 14 && rng.below(4) == 0 {
                    let k = rng.below(len - nv as usize) + nv as usize;
                    ffi::Cudd_RecursiveDeref(c.dd, c.pool.swap_remove(k));
                    r.dd.recursive_deref(r.pool.swap_remove(k));
                } else {
                    let (i, j, k) = (rng.below(len), rng.below(len), rng.below(len));
                    let neg = rng.below(2) == 1;
                    let (ca, ra) =
                        if neg { ((ci(&c, i) as usize ^ 1) as *mut CNode, r.pool[i].not()) } else { (ci(&c, i), r.pool[i]) };
                    let (cn, rn) = match rng.below(3) {
                        0 => (ffi::Cudd_bddAnd(c.dd, ca, ci(&c, j)), r.dd.bdd_and(ra, r.pool[j])),
                        1 => (ffi::Cudd_bddXor(c.dd, ca, ci(&c, j)), r.dd.bdd_xor(ra, r.pool[j])),
                        _ => (ffi::Cudd_bddIte(c.dd, ca, ci(&c, j), ci(&c, k)), r.dd.bdd_ite(ra, r.pool[j], r.pool[k])),
                    };
                    push_cmp(&mut c, &mut r, cn, rn.unwrap(), &ctx);
                    if c.pool.len() > 30 {
                        ffi::Cudd_RecursiveDeref(c.dd, c.pool.remove(nv as usize));
                        r.dd.recursive_deref(r.pool.remove(nv as usize));
                    }
                }
                check(&c, &mut r, false, &ctx);
                difftest::check_counters_soft(&c, &mut r, step, &mut diverged).unwrap_or_else(|e| panic!("{ctx}: {e}"));
            }
            let reord = ffi::Cudd_ReadReorderings(c.dd);
            assert_eq!(reord, r.dd.read_reorderings(), "seed {seed}: reorderings");
            assert!(reord >= 2, "seed {seed}: only {reord} reorderings");
            eprintln!("auto_reordering seed {seed}: {reord} reorderings, diverged at {diverged:?}");
        }
    }
}

/// Constant table: many ADD constants (rehash of the constant subtable,
/// `cuddUniqueConst`'s epsilon match), their deaths (`constants.dead`) and
/// collection, then re-creation. Strict.
#[test]
fn constant_table_rehash_and_gc() {
    let mut c = CSide::with_sizes(2, 8, 256);
    let mut r = RSide::with_sizes(2, 8, 256);
    // SAFETY: plain C calls; constants are referenced while in the pools.
    unsafe {
        for round in 0..3 {
            for k in 0..700 {
                let v = (k as f64) * 0.37 - 50.0 + round as f64 * 1e-13; // within epsilon of round 0
                let cn = Cudd_addConst(c.dd, v);
                let rn = r.dd.add_const(v).unwrap();
                push_cmp(&mut c, &mut r, cn, rn, &format!("const {round} {k}"));
            }
            check(&c, &mut r, true, &format!("constants round {round}"));
            // Kill every other constant created this round.
            let base = c.pool.len() - 700;
            for k in (0..700).rev().step_by(2) {
                ffi::Cudd_RecursiveDeref(c.dd, c.pool.remove(base + k));
                r.dd.recursive_deref(r.pool.remove(base + k));
            }
            check(&c, &mut r, true, &format!("constants dead {round}"));
            if round == 1 {
                assert_eq!(ffi::cuddGarbageCollect(c.dd, 1), r.dd.garbage_collect());
                check(&c, &mut r, true, "constants collected");
            }
        }
    }
}

/// `cuddDestroySubtables` success path after `cuddInsertSubtables`, with
/// the variable map destroyed and the cache flushed. Strict.
#[test]
fn insert_then_destroy_subtables() {
    let mut c = CSide::with_sizes(4, 8, 256);
    let mut r = RSide::with_sizes(4, 8, 256);
    // SAFETY: plain C calls on live, referenced nodes.
    unsafe {
        let f_c = ffi::Cudd_bddAnd(c.dd, ffi::Cudd_bddIthVar(c.dd, 0), ffi::Cudd_bddIthVar(c.dd, 3));
        let f_r = {
            let (a, b) = (r.dd.bdd_ith_var(0).unwrap(), r.dd.bdd_ith_var(3).unwrap());
            r.dd.bdd_and(a, b).unwrap()
        };
        push_cmp(&mut c, &mut r, f_c, f_r, "f");
        for l in [0, 2, 1] {
            let cn = ffi::Cudd_bddNewVarAtLevel(c.dd, l);
            let rn = r.dd.bdd_new_var_at_level(l).unwrap();
            assert_eq!(ffi::Cudd_NodeReadIndex(cn), r.dd.node_read_index(rn));
        }
        check(&c, &mut r, true, "inserted");
        let (a, b) = (cuddDestroySubtables(c.dd, 3), r.dd.cudd_destroy_subtables(3));
        assert_eq!((a, b), (1, 1));
        check(&c, &mut r, true, "destroyed");
        let cn = ffi::Cudd_bddNewVarAtLevel(c.dd, 1);
        let rn = r.dd.bdd_new_var_at_level(1).unwrap();
        push_cmp(&mut c, &mut r, cn, rn, "new var after destroy");
        let cg = ffi::Cudd_bddXor(c.dd, ci(&c, 0), ci(&c, 1));
        let rg = r.dd.bdd_xor(r.pool[0], r.pool[1]).unwrap();
        push_cmp(&mut c, &mut r, cg, rg, "xor after destroy");
        check(&c, &mut r, true, "end");
    }
}
