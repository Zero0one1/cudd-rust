//! V-mut2: tests for the gaps found by the second mutation study
//! (`verif/MUTATION_REPORT.md`, "Round 2"). Each test names the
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

/// N128 (`Cudd_addCompose` without its `reordered` retry loop).
#[test]
fn add_compose_retries_after_forced_reordering() {
    const N: usize = 7;
    let mut dd = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let vars: Vec<DdNode> = (0..N).map(|_| dd.bdd_new_var().unwrap()).collect();
    dd.autodyn_enable(cudd::CuddReorderingType::Sift);
    let mut rng = Rng(0x7e57_c0de_0128);
    let mut reordered = 0;
    for _round in 0..12 {
        let tf: Vec<bool> = (0..1usize << N).map(|_| rng.below(2) == 0).collect();
        let tg: Vec<bool> = (0..1usize << N).map(|_| rng.below(2) == 0).collect();
        let v = rng.below(N);
        let mut adds = Vec::new();
        for t in [&tf, &tg] {
            let b = build(&mut dd, &vars, t);
            dd.ref_(b);
            let a = dd.bdd_to_add(b).unwrap();
            dd.ref_(a);
            dd.recursive_deref(b);
            adds.push(a);
        }
        let before = dd.read_reorderings();
        dd.set_next_reordering(0);
        let r = dd.add_compose(adds[0], adds[1], v as i32).expect("Cudd_addCompose");
        reordered += dd.read_reorderings() - before;
        dd.ref_(r);
        let rb = dd.add_bdd_pattern(r).unwrap();
        dd.ref_(rb);
        let want: Vec<bool> = (0..1usize << N).map(|m| tf[(m & !(1 << v)) | ((tg[m] as usize) << v)]).collect();
        assert_eq!(truth_table(&dd, rb, N), want, "addCompose, variable {}", v);
        for n in [r, rb, adds[0], adds[1]] {
            dd.recursive_deref(n);
        }
        assert_invariants(&mut dd);
    }
    assert!(reordered > 0, "Cudd_addCompose never reordered inside the call");
    dd.autodyn_disable();
    assert_eq!(dd.check_zero_ref(), 0);
}

/// N044 and N034 (`Cudd_zddIthVar` without the retry after reordering, for
/// the node of the variable itself and for the nodes above it). C builds an
/// illegal ZDD when the reordering changes the order (CD-065), so a fixed
/// group keeps the order here.
#[test]
fn zdd_ith_var_retries_after_forced_reordering() {
    const N: i32 = 12; // at least 10 nodes, otherwise Cudd_zddReduceHeap does nothing
    for keep_own_node in [false, true] {
        let mut dd = DdManager::init(0, N as u32, 256, 1024, 0).unwrap();
        let i = N - 1;
        // With `keep_own_node` the node at the level of variable i exists
        // already, so the first new node is one of those above it.
        let own = if keep_own_node {
            let one = dd.read_one();
            let n = dd.zdd_change(one, i).unwrap();
            dd.ref_(n);
            Some(n)
        } else {
            None
        };
        dd.make_zdd_tree_node(0, N as u32, cudd::mtr::MTR_FIXED).unwrap();
        dd.autodyn_enable_zdd(cudd::CuddReorderingType::Sift);
        let before = dd.read_reorderings();
        dd.set_next_reordering(0);
        let v = dd.zdd_ith_var(i).expect("Cudd_zddIthVar");
        dd.ref_(v);
        assert_eq!(dd.read_reorderings() - before, 1, "exactly one reordering inside the call");
        dd.autodyn_disable_zdd();
        assert!((0..N).all(|k| dd.read_perm_zdd(k) == k), "the order changed");
        // All sets that contain variable i.
        assert_eq!(dd.zdd_count(v), 1 << (N - 1));
        let without = dd.zdd_subset0(v, i).unwrap();
        assert_eq!(without, dd.read_zero());
        dd.recursive_deref_zdd(v);
        if let Some(n) = own {
            dd.recursive_deref_zdd(n);
        }
        assert_invariants(&mut dd);
        assert_eq!(dd.check_zero_ref(), 0);
    }
}

/// N168 (`zddReorderPostprocess`: a wrong hash when a sparse ZDD subtable is
/// shrunk). After the shrink every node must still be found: building the
/// same family again must return the same node.
#[test]
fn zdd_nodes_are_found_after_a_subtable_shrinks() {
    const N: usize = 12;
    // A small initial table, so that the subtables grow and can shrink.
    let mut dd = DdManager::init(0, N as u32, 8, 1024, 0).unwrap();
    let mut rng = Rng(0x0168_0168_0168);
    let family = |dd: &mut DdManager, sets: &[usize]| {
        let mut f = dd.read_zero();
        dd.ref_(f);
        for &m in sets {
            let mut s = dd.read_one();
            dd.ref_(s);
            for v in (0..N).filter(|v| (m >> v) & 1 == 1) {
                let t = dd.zdd_change(s, v as i32).unwrap();
                dd.ref_(t);
                dd.recursive_deref_zdd(s);
                s = t;
            }
            let u = dd.zdd_union(f, s).unwrap();
            dd.ref_(u);
            dd.recursive_deref_zdd(f);
            dd.recursive_deref_zdd(s);
            f = u;
        }
        f
    };
    let small: Vec<usize> = (0..60).map(|_| rng.below(1 << N)).collect();
    let big: Vec<usize> = (0..1500).map(|_| rng.below(1 << N)).collect();
    let f = family(&mut dd, &small);
    let g = family(&mut dd, &big);
    dd.recursive_deref_zdd(g);
    let before = dd.read_slots();
    assert_eq!(dd.zdd_reduce_heap(cudd::CuddReorderingType::Same, 0), 1);
    assert_eq!(dd.zdd_reduce_heap(cudd::CuddReorderingType::Sift, 0), 1);
    assert!(dd.read_slots() < before, "no subtable shrank: {} slots", before);
    assert_invariants(&mut dd);
    let again = family(&mut dd, &small);
    assert_eq!(again, f, "the family was built twice");
    dd.recursive_deref_zdd(again);
    dd.recursive_deref_zdd(f);
    assert_eq!(dd.check_zero_ref(), 0);
    assert_invariants(&mut dd);
}

/// `Cudd_zddComplement`: the reference counts must be right after the call,
/// not only the result. (The internal twin `cuddZddComplement`, mutants N208
/// and N209, has no callers; its test is in `cudd/src/cudd/fault.rs`.)
#[test]
fn zdd_complement_keeps_reference_counts() {
    const N: usize = 5;
    let mut dd = DdManager::init(0, 0, 256, 1024, 0).unwrap();
    let vars: Vec<DdNode> = (0..N).map(|_| dd.bdd_new_var().unwrap()).collect();
    assert_eq!(dd.zdd_vars_from_bdd_vars(2), 1);
    let mut rng = Rng(0x0209_0209);
    for _round in 0..20 {
        let t: Vec<bool> = (0..1usize << N).map(|_| rng.below(2) == 0).collect();
        let f = build(&mut dd, &vars, &t);
        dd.ref_(f);
        let (b, z) = dd.zdd_isop(f, f).unwrap();
        dd.ref_(b);
        dd.ref_(z);
        dd.recursive_deref(b);
        dd.recursive_deref(f);
        let c = dd.zdd_complement(z).unwrap();
        dd.ref_(c);
        assert_invariants(&mut dd);
        let cb = dd.make_bdd_from_zdd_cover(c).unwrap();
        dd.ref_(cb);
        assert_eq!(truth_table(&dd, cb, N), t.iter().map(|x| !x).collect::<Vec<_>>(), "zddComplement");
        dd.recursive_deref(cb);
        dd.recursive_deref_zdd(c);
        dd.recursive_deref_zdd(z);
        assert_eq!(dd.check_zero_ref(), 0);
        assert_invariants(&mut dd);
    }
}

/// N041 (`Cudd_StdPostReordHook`, milliseconds to seconds): with a start
/// time 5000 s in the past, the hook must report about 5000 s.
#[test]
fn std_post_reord_hook_prints_seconds() {
    #[derive(Clone, Default)]
    struct Buf(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Buf {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut dd = DdManager::init(3, 0, 256, 1024, 0).unwrap();
    let buf = Buf::default();
    dd.set_stdout(Box::new(buf.clone()));
    let start = cudd::util::util_cpu_time().wrapping_sub(5_000_000);
    assert_eq!(cudd::cudd::api::std_post_reord_hook(&mut dd, "BDD", start as usize), 1);
    let text = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
    let words: Vec<&str> = text.split_whitespace().collect();
    assert_eq!((words[1], words[2], words[4]), ("nodes", "in", "sec"), "{}", text);
    let secs: f64 = words[3].parse().unwrap();
    assert!((5000.0..5600.0).contains(&secs), "{}", text);
}

/// N210 (`Cudd_zddWeakDivF` without its `reordered` retry loop): all the
/// cover operations with such a loop, with ZDD sifting forced inside the
/// call. The operations need the two ZDD variables of each BDD variable next
/// to each other, so a fixed group keeps the order. The reference results
/// come from a second manager without reordering.
#[test]
fn zdd_cover_ops_retry_after_forced_reordering() {
    use std::collections::BTreeSet;
    type Fam = BTreeSet<u32>;
    const NZ: usize = 12;
    fn fam(dd: &DdManager, f: DdNode) -> Fam {
        if f == dd.read_zero() {
            return Fam::new();
        }
        if f == dd.read_one() {
            return [0u32].into_iter().collect();
        }
        let v = 1u32 << dd.node_read_index(f);
        let mut r = fam(dd, dd.e(f));
        r.extend(fam(dd, dd.t(f)).iter().map(|s| s | v));
        r
    }
    fn make(dd: &mut DdManager, sets: &[u32]) -> DdNode {
        let mut acc = dd.read_zero();
        dd.ref_(acc);
        for &m in sets {
            let mut s = dd.read_one();
            dd.ref_(s);
            for v in (0..NZ).filter(|v| (m >> v) & 1 == 1) {
                let t = dd.zdd_change(s, v as i32).unwrap();
                dd.ref_(t);
                dd.recursive_deref_zdd(s);
                s = t;
            }
            let u = dd.zdd_union(acc, s).unwrap();
            dd.ref_(u);
            dd.recursive_deref_zdd(acc);
            dd.recursive_deref_zdd(s);
            acc = u;
        }
        acc
    }
    type ZddOp = fn(&mut DdManager, DdNode, DdNode) -> Option<DdNode>;
    let ops: [(&str, ZddOp); 6] = [
        ("zddProduct", DdManager::zdd_product),
        ("zddUnateProduct", DdManager::zdd_unate_product),
        ("zddWeakDiv", DdManager::zdd_weak_div),
        ("zddDivide", DdManager::zdd_divide),
        ("zddWeakDivF", DdManager::zdd_weak_div_f),
        ("zddDivideF", DdManager::zdd_divide_f),
    ];
    let mut rng = Rng(0x0210_0210_0210);
    let mut reordered = [0u32; 6];
    // A cube of a cover: each BDD variable absent, positive or negative.
    let cube = |rng: &mut Rng, vars: std::ops::Range<usize>| -> u32 {
        vars.map(|v| [0u32, 0, 1, 2][rng.below(4)] << (2 * v)).sum()
    };
    for _round in 0..12 {
        // f = g * q plus a remainder, so that the quotients are not empty.
        let g: Vec<u32> = (0..3).map(|_| cube(&mut rng, 0..2) | 1 << 4).collect();
        let q: Vec<u32> = (0..6).map(|_| cube(&mut rng, 3..6)).collect();
        let mut f: Vec<u32> = g.iter().flat_map(|a| q.iter().map(move |b| a | b)).collect();
        f.extend((0..4).map(|_| cube(&mut rng, 0..6)));
        for (k, (name, op)) in ops.iter().enumerate() {
            let mut out = Vec::new();
            for forced in [false, true] {
                let mut dd = DdManager::init(0, NZ as u32, 256, 1024, 0).unwrap();
                dd.make_zdd_tree_node(0, NZ as u32, cudd::mtr::MTR_FIXED).unwrap();
                let (zf, zg) = (make(&mut dd, &f), make(&mut dd, &g));
                // Collect the dead nodes, so that the call has to build its own.
                assert_eq!(dd.zdd_reduce_heap(cudd::CuddReorderingType::Sift, 0), 1);
                let before = dd.read_reorderings();
                if forced {
                    dd.autodyn_enable_zdd(cudd::CuddReorderingType::Sift);
                    dd.set_next_reordering(0);
                }
                let r = op(&mut dd, zf, zg).unwrap_or_else(|| panic!("{}: no result", name));
                dd.ref_(r);
                if forced {
                    reordered[k] += dd.read_reorderings() - before;
                }
                out.push(fam(&dd, r));
                for n in [r, zf, zg] {
                    dd.recursive_deref_zdd(n);
                }
                dd.autodyn_disable_zdd();
                assert_eq!(dd.check_zero_ref(), 0, "{}", name);
                assert_invariants(&mut dd);
            }
            assert_eq!(out[0], out[1], "{}: result with and without reordering", name);
        }
    }
    assert!(reordered.iter().all(|&r| r > 0), "some op never reordered inside the call: {:?}", reordered);
}
