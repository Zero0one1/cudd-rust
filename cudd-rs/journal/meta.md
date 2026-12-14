# Journal: META (V-meta, metamorphic law testing)

**What / where:** oracle-free check of the port by algebraic laws (handle equality = canonicity),
20-60 variables. Branch `trans-v2-meta`, worktree `.temp/wt/meta`. Harness
`cudd/tests/meta_laws.rs` (env META_SEED, META_SEEDS, META_SCALE, META_SECONDS, META_ONLY,
META_TRACE, META_PARANOID, META_VERBOSE). C classification `difftest/tests/meta_c_classify.rs`.
**Status:** harness done and green; all failures classified (no port bug found). Long runs done
(see the last entry). Scratch: `.temp/scratch-meta/` (run logs only).

## 2026-12-14 03:38 UTC - start
Plan: obj-layer harness (RAII refs avoid harness ref bugs), own splitmix64 PRNG, formula ASTs
kept for truth sampling and fresh rebuilds. Configs per seed: plain, forced GC (30%),
mid-law reorders (explicit ReduceHeap with any of 19 methods or ShuffleHeap), and two automatic
methods rotating over SIFT, SYMM_SIFT, GROUP_SIFT, WINDOW3_CONV, SIFT_CONVERGE, RANDOM_PIVOT,
LAZY_SIFT, LINEAR.

## 03:55-04:15 UTC - first runs, findings
1. `add.negate` / `add.minus_plus` failed: a leaf 6.36e-295 where 0.0 was expected. Instrumented
   cuddUniqueConst (reverted): the tiny constants are made by ddCountMintermAux, which runs with
   epsilon 0 (Cudd_CountMinterm of a *BDD*). Later lookups of 0.0 match them within epsilon.
   = CD-004 (catalogued for ADDs). New evidence: plain BDD counts trigger it too, confirmed against
   C in `meta_c_classify::countminterm_bdd_pollutes_constants` (C 2/40 runs, port 2/40, same runs).
   Harness: ADD laws get their own manager (no CountMinterm there).
2. `cof.np_and` (f∧c = NPAnd(f,c)) failed: my law was wrong; NPAnd has Restrict's terminal cases
   (NPAnd(f,f)=1). Law fixed to NPAnd(f,c)∧c = f∧c (holds); the documented support property fails
   = CD-032, counted as known.
3. `approx.subset_sp.hardlimit`: = CD-090 (counted). CD-091 (INTERNAL_ERROR for small thresholds)
   handled as known.
4. `reorder.truth` after LINEAR / LINEAR_CONVERGE: Cudd_Eval disagrees with the formula at some
   points. `meta_c_classify::linear_sifting_eval_matches_c`: C and the port agree exactly (sizes
   and every Eval: 164/5760 wrong points in both). C-shared; NOT in C_DEFECTS.md, and
   spec/AMBIGUITIES.md O-2 says linear sifting preserves BDDs, which is false for Eval.
   Inside the manager the transformed world stays consistent (rebuilding from the projection
   functions gives the same handle: `reorder.rebuild_handle.linear`, 115/115 at default scale).
   Side lesson: linear sifting decisions depend on extra references (obj `Bdd` clones of the
   projections gave C/port size differences until the port side used the same ref operations).
5. `cof.constrain.and` failed once under auto GroupSift: law only holds for a fixed order; now
   compared only if no reordering happened in between (same for bdd_isop vs zdd_isop cover).
6. GC panic "dead count != deleted" (seed 14, auto RandomPivot). META_PARANOID located it in
   Cudd_bddGenDisjDecomp: cuddConjunctsAux, `h2 == NULL` path dereferences factorsNv->g and
   factorsNnv->h a second time (cuddDecomp.c:1882-1892). Port is faithful (decomp.rs keeps it with
   a comment). CD-044 lists this site as "memory-out only, unreachable in Rust": it IS reachable
   through automatic reordering. Harness runs GenConj/GenDisj with autodyn off.
7. `zdd.count.incl_excl` off by 2 at 1.38e16: double rounding above 2^53, my law; now only below 9e15.
8. CheckZeroRef != 0 at the end of some configs: all coincide with a linear method having run
   in that manager = CD-086. Classified per manager (`linear_used`); otherwise it fails.
   A randomized per-operation probe (21 ops x 40 seeds, no reordering) showed no leaks.

## Numbers
See PROGRESS.md log line V-meta (default run and long runs).

## 04:28-04:31 UTC - long run batch 1 (debug binary, 3 x ~10 min, META_SCALE=2)
Seeds 1000-1094, 2000-2072, 3000-3079 (248 seeds, 345153 checks). 4 failures, all
`reorder.size_vs_rebuild` under automatic reordering (auto-Sift, auto-LazySift). Diagnosed with a
DAG check (order, redundant, duplicate, complemented then-edge, perm/invperm) and a transfer to
the fresh manager: the DAG was canonical; the fresh manager's order differed because rebuilding
the *previous* formula in the reordered manager had triggered another automatic reordering after
the order was read. Harness bug, fixed (order read per function). All 3 seeds pass now.
Lesson: with autodyn on, any node-creating call between "read the order" and "compare" invalidates
the comparison; order-dependent laws must check `read_reorderings()` or re-read the order.

## 04:32-04:54 UTC - long run batch 2 (release, META_SCALE=3) and wrap-up
Process seeds 20000..20052: 106829 checks, 0 failures, 854 s. The other two processes (seeds
10000.., 30000..) were stopped by their outer `timeout 1000` inside a long seed; no META FAILURE
was printed before. Traced re-runs (seeds 10040.., 30040..): not a hang, operand blow-up at scale
3 (one boolean family reached 2.06M live nodes and took 88 s; approx under auto RandomPivot
523k nodes, 49 s). The traced re-runs printed no failure either. If more long runs are wanted:
keep META_SCALE <= 2, or lower the size caps in `Ctx::bdd`.
Gates: `cargo build --workspace --all-targets` 0 warnings; `cargo test --workspace` all pass.
Final state: 4 commits on trans-v2-meta, nothing pushed; no core-fix (no port bug found).

## 2026-12-14 05:53 UTC - follow-up (meta2)
meta_c_classify: the "C defect shows" assertions (CD-004 hits > 0, linear Eval mismatches > 0) now apply only at the committed seeds (salt 0, scale 1); other salts assert C == Rust per run/point only (salt 88002 has 0 CD-004 hits on both sides). Checked at salts 0, 87002, 88002: CD-004 C/Rust 2/2, 2/2, 0/0; linear 164/164, 213/213, 119/119.
