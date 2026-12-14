//! V-mut2: tests for the gaps found by the second mutation study
//! (`verif/MUTATION_REPORT.md`, "Round 2, 2026-12-14"). Each test names the
//! surviving mutant(s) it kills.

mod common;

use common::*;
use cudd::{CuddErrorType, DdManager, DdNode};

fn no_oom(_: usize) {}

/// N009 (`cuddSlowTableGrowth`, `cacheSlack = -(cacheSlots + 1)` with the
/// minus dropped). When the node arena is full, the garbage collection frees
/// nothing and the stash is released, `cuddAllocNode` calls
/// `cuddSlowTableGrowth`, which stops the computed table from growing:
/// `maxCacheHard = cacheSlots - 1` and `cacheSlack = -(cacheSlots + 1)`, so
/// `Cudd_ReadMaxCache` (= 2 * cacheSlots + cacheSlack) is `cacheSlots - 1`.
/// C reaches this path only when `malloc` fails; the port's arena limit
/// (`fault_limit_arena`) takes the same path.
#[test]
fn slow_table_growth_after_the_stash_is_released() {
    let old = cudd::cudd::api::install_out_of_memory_handler(no_oom);
    let mut dd = DdManager::init(24, 0, 256, 4096, 0).unwrap();
    dd.register_out_of_memory_callback(no_oom);
    dd.fault_limit_arena(Some(2));
    let vars: Vec<DdNode> = (0..24).map(|i| dd.bdd_ith_var(i).unwrap()).collect();
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut kept = Vec::new();
    let mut f = dd.read_logic_zero();
    dd.ref_(f);
    let failed = loop {
        let a = vars[rng.below(24)];
        let b = vars[rng.below(24)];
        let Some(p) = dd.bdd_and(a, b.not()) else { break true };
        dd.ref_(p);
        let Some(g) = dd.bdd_xor(f, p) else {
            dd.recursive_deref(p);
            break true;
        };
        dd.ref_(g);
        dd.recursive_deref(p);
        kept.push(f);
        f = g;
        if kept.len() > 100_000 {
            break false;
        }
    };
    assert!(failed, "the arena limit was never reached");
    assert_eq!(dd.read_error_code(), CuddErrorType::MemoryOut);
    let slots = dd.read_cache_slots();
    assert_eq!(dd.read_max_cache_hard(), slots - 1, "maxCacheHard after cuddSlowTableGrowth");
    assert_eq!(dd.read_max_cache(), slots - 1, "Cudd_ReadMaxCache after cuddSlowTableGrowth");
    dd.fault_limit_arena(None);
    dd.clear_error_code();
    dd.recursive_deref(f);
    for k in kept {
        dd.recursive_deref(k);
    }
    assert_eq!(dd.check_zero_ref(), 0);
    assert_invariants(&mut dd);
    cudd::cudd::api::install_out_of_memory_handler(old);
}

/// BDD from a truth table over `vars` (bit i of the row index = variable i);
/// the result is returned unreferenced.
fn build(dd: &mut DdManager, vars: &[DdNode], t: &[bool]) -> DdNode {
    fn rec(dd: &mut DdManager, vars: &[DdNode], t: &[bool], k: usize) -> DdNode {
        if t.len() == 1 {
            let r = if t[0] { dd.read_one() } else { dd.read_logic_zero() };
            dd.ref_(r);
            return r;
        }
        let lo: Vec<bool> = t.iter().step_by(2).copied().collect();
        let hi: Vec<bool> = t.iter().skip(1).step_by(2).copied().collect();
        let e = rec(dd, vars, &lo, k + 1);
        let th = rec(dd, vars, &hi, k + 1);
        let r = dd.bdd_ite(vars[k], th, e).unwrap();
        dd.ref_(r);
        dd.recursive_deref(th);
        dd.recursive_deref(e);
        r
    }
    let r = rec(dd, vars, t, 0);
    dd.deref(r);
    r
}

/// N218 (`Cudd_MakeBddFromZddCover` without its `reordered` retry loop): the
/// ISOP entry points (`Cudd_zddIsop`, `Cudd_bddIsop`,
/// `Cudd_MakeBddFromZddCover`) are called with `nextDyn = 0`, so BDD sifting
/// fires inside them; each must still return the full result. Round 1's
/// `ops_retry_after_forced_reordering` did not include them.
#[test]
fn isop_ops_retry_after_forced_reordering() {
    const N: usize = 6;
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let vars: Vec<DdNode> = (0..N).map(|_| dd.bdd_new_var().unwrap()).collect();
    assert_eq!(dd.zdd_vars_from_bdd_vars(2), 1);
    dd.autodyn_enable(cudd::CuddReorderingType::Sift);
    let mut rng = Rng(0x00c0_ffee_1234);
    let mut reordered = [0u32; 3];
    for _round in 0..12 {
        let t: Vec<bool> = (0..1usize << N).map(|_| rng.below(3) == 0).collect();
        let f = build(&mut dd, &vars, &t);
        dd.ref_(f);

        let before = dd.read_reorderings();
        dd.set_next_reordering(0);
        let (b, z) = dd.zdd_isop(f, f).expect("Cudd_zddIsop");
        reordered[0] += dd.read_reorderings() - before;
        dd.ref_(b);
        dd.ref_(z);
        assert_eq!(truth_table(&dd, b, N), t, "zddIsop BDD");
        // Drop the BDD so that converting the cover has to build nodes.
        dd.recursive_deref(b);
        dd.reduce_heap(cudd::CuddReorderingType::Sift, 0);

        let before = dd.read_reorderings();
        dd.set_next_reordering(0);
        let c = dd.make_bdd_from_zdd_cover(z).expect("Cudd_MakeBddFromZddCover");
        reordered[1] += dd.read_reorderings() - before;
        dd.ref_(c);
        assert_eq!(truth_table(&dd, c, N), t, "MakeBddFromZddCover");
        dd.recursive_deref(c);
        dd.recursive_deref_zdd(z);
        dd.reduce_heap(cudd::CuddReorderingType::Sift, 0);

        let before = dd.read_reorderings();
        dd.set_next_reordering(0);
        let i = dd.bdd_isop(f, f).expect("Cudd_bddIsop");
        reordered[2] += dd.read_reorderings() - before;
        dd.ref_(i);
        assert_eq!(truth_table(&dd, i, N), t, "bddIsop");
        dd.recursive_deref(i);
        dd.recursive_deref(f);
        assert_invariants(&mut dd);
    }
    assert!(reordered.iter().all(|&r| r > 0), "some op never reordered inside the call: {:?}", reordered);
    dd.autodyn_disable();
    assert_eq!(dd.check_zero_ref(), 0);
}

/// N198 (`Cudd_zddChange`, `var >= CUDD_MAXINDEX - 1` -> `var >= CUDD_MAXINDEX`):
/// the largest index C accepts is `CUDD_MAXINDEX - 2`; `CUDD_MAXINDEX - 1`
/// returns NULL at once (pinned against C in
/// `difftest/tests/mut2_lockstep.rs::zdd_change_index_bound_matches_c`).
#[test]
fn zdd_change_rejects_the_reserved_index() {
    let mut dd = DdManager::init(0, 4, 256, 1024, 0).unwrap();
    let one = dd.read_one();
    for var in [cudd::CUDD_MAXINDEX - 1, cudd::CUDD_MAXINDEX, u32::MAX] {
        assert!(dd.zdd_change(one, var as i32).is_none(), "zddChange accepted index {}", var);
    }
    assert_eq!(dd.read_zdd_size(), 4);
    assert_invariants(&mut dd);
}

/// N224 (`Cudd_zddSupport` without its `reordered` retry loop): building the
/// support cube calls `cuddBddAndRecur`, so with `nextDyn = 0` BDD sifting
/// fires inside the call and the loop must retry. The result must be the
/// cube of exactly the variables that occur in some set of the family.
#[test]
fn zdd_support_retries_after_forced_reordering() {
    const N: usize = 8;
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let vars: Vec<DdNode> = (0..N).map(|_| dd.bdd_new_var().unwrap()).collect();
    assert_eq!(dd.zdd_vars_from_bdd_vars(1), 1);
    dd.autodyn_enable(cudd::CuddReorderingType::Sift);
    let mut rng = Rng(0x5a5a_1234_abcd);
    let mut reordered = 0;
    for _round in 0..10 {
        // A random family of sets over the ZDD variables.
        let mut fam = dd.read_zero();
        dd.ref_(fam);
        let mut used = [false; N];
        for _ in 0..1 + rng.below(4) {
            let mut s = dd.read_one();
            dd.ref_(s);
            for (v, u) in used.iter_mut().enumerate() {
                if rng.below(3) == 0 {
                    *u = true;
                    let t = dd.zdd_change(s, v as i32).unwrap();
                    dd.ref_(t);
                    dd.recursive_deref_zdd(s);
                    s = t;
                }
            }
            let u = dd.zdd_union(fam, s).unwrap();
            dd.ref_(u);
            dd.recursive_deref_zdd(fam);
            dd.recursive_deref_zdd(s);
            fam = u;
        }
        // Keep some BDDs alive so that sifting has work to do.
        let t: Vec<bool> = (0..1usize << N).map(|_| rng.below(2) == 0).collect();
        let g = build(&mut dd, &vars, &t);
        dd.ref_(g);

        let before = dd.read_reorderings();
        dd.set_next_reordering(0);
        let s = dd.zdd_support(fam).expect("Cudd_zddSupport");
        reordered += dd.read_reorderings() - before;
        dd.ref_(s);
        let want: Vec<bool> =
            (0..1usize << N).map(|a| (0..N).all(|v| !used[v] || (a >> v) & 1 == 1)).collect();
        assert_eq!(truth_table(&dd, s, N), want, "zddSupport cube, support {:?}", used);
        dd.recursive_deref(s);
        dd.recursive_deref(g);
        dd.recursive_deref_zdd(fam);
        assert_invariants(&mut dd);
    }
    assert!(reordered > 0, "Cudd_zddSupport never reordered inside the call");
    dd.autodyn_disable();
    assert_eq!(dd.check_zero_ref(), 0);
}
