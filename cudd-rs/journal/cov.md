# Journal: COV (coverage of the Rust port by the whole test system)

Append-only. Newest status first in this header; entries below in time order.

**Now:** done. Final measurement, REPORT.md, PROGRESS.md row/log/design issues committed; profraw deletion queued (review_queue/cov-drop-profraw.py).

_Earlier status lines:_ step 2, running all suites instrumented.

## 2026-12-14 01:41 UTC — setup and first run
- Plan: source-based coverage (`-C instrument-coverage`, stable 1.94.1 / LLVM 21 llvm-tools), separate
  target dir and profraw per run under `.temp/scratch-cov/`; run cargo test --workspace, capi C programs,
  nanotrav golden, ctests golden, difftest bins at modest scale; merge; report per file; close (b) gaps.
- `fault.rs` (fault injection) exists only on `trans-v2-gaps` (not merged into trans-v2 yet); class (a)
  items will be judged against it.
- Instrumented build of all test targets: 17 s wall (no warnings). `cargo test --workspace`
  instrumented: 9 min 16 s wall, 72 test binaries, 330 passed, 0 failed, 31 ignored (spec-vs-c C
  deviation tests + reorder_g2::debug_groups, which needs an env seed). Profraw with `%4m` pools: 6.1 MB.
- No ignored-but-runnable long difftests exist; the "long" difftests are the `difftest*` binaries, run
  separately at modest scale.

## 2026-12-14 01:55 UTC — baseline measured, first gap test
- All suites instrumented: cargo test (330 pass), capi run_diff 7/7 identical, run_upstream (testobj/testmulti/
  testextra; testobj vs golden differs only at the known line 82, both C and Rust), nanotrav golden 13/13
  (debug instrumented binary, 89 s), difftest bins (difftest 12 seeds x 3000, g3 8x1500, g4a 6x2000+20
  oneshot, g4b 8x600): all ok. Profraw total ~9 MB (pools %4m).
- Gotcha: the capi staticlib linked into C programs writes no profile unless the link forces the
  runtime: CC="cc -Wl,-u,__llvm_profile_runtime" (same for CXX).
- Report script: scripts/report.py (lcov lines, merged regions, functions by (file,line); excludes
  #[cfg(test)] modules; libcudd_capi.so added as object so never-linked functions show as 0).
- BEFORE: cudd/src lines 85.96% (31170/36260), regions 85.39%, functions 74.53% (1923/2580);
  cudd/ 88.15% lines; obj/ 50.4% lines (Rust obj wrappers barely used: C++ testobj goes through
  cuddObj.cc). 657 functions never run (518 pub, ~400 of them obj).
- Heuristic classifier (scripts/classify.py): uncovered lines a 2287 / b 2339 / c 464 (b: obj 1264).
- New difftest/tests/cov_api.rs: lockstep C vs Rust over ~40 api.rs accessors (var types, binding,
  grouping flags, GC control, reporting/monitoring hook output, GC hooks, ReduceHeap early exits,
  order randomisation, Reserve, cuddDestroySubtables shift path, addLog, IteConstant, ExistAbstract
  bad cubes). Passes.
- Findings: (1) C Cudd_Reserve(dd, INT_MAX) exits ("out of memory allocating 1.8e19 bytes"): the
  overflow check currentSize + amount < currentSize is signed-overflow UB and gets optimised away;
  the port uses checked_add and returns 0 (port correct, C defect). (2) bddVarToCanonical's G == !H
  branch is dead in C too (only caller Cudd_bddIteConstant returns DD_NON_CONSTANT first).
  (3) cuddDestroySubtables is not transactional: a busy variable found after others were already
  dereferenced leaves those projections dead (same in C and Rust; internal function, testcudd only).

## 2026-12-14 02:18 UTC — reorder corner cases, a C hang, obj wrappers
- difftest/tests/cov_reorder.rs: generic scenario (trait Side for C and Rust) over symmetric-rich
  functions (thresholds, parity with a complemented var, sums of pair products): BDD SymmSift(Conv),
  GroupSift(Conv) with group trees, Window*Conv, Sift, LinearConverge, siftMaxSwap/siftMaxVar limits;
  ZDD symm/sift/linear with ZDD trees, BDD tree + bddRealign (cuddBddAlignToZdd/bddFixTree). 40+30 seeds,
  salts 0/1/2/3/77 at scale 3 all equal to C.
- C DEFECT found: Cudd_zddReduceHeap(SYMM_SIFT_CONV) inside a ZDD group tree can loop forever in
  cuddZddSymmSummary (convergence pass iterates min(siftMaxVar, nvars) entries of var[] instead of
  classes, so stale entries sift variables outside [lower,upper]; BDD version uses classes). Port is
  faithful and hangs too. Reproducer verif-cov/zdd_symm_conv_hang.c (seed 27 hangs, 39/40 finish).
  Located with a temporary loop-counter patch (reverted); a temporary min(.., classes) patch made the
  hanging seed finish (reverted). Test avoids that combination; left for the manager to decide.
- C DEFECT: bddFixTree/zddFixTree also recompute the ROOT's low from perm[root->index], so after
  alignment the root may start at level > 0 and span past size; Cudd_PrintGroupedOrder then reads
  invperm out of bounds in C (garbage "0,0,53") and the port panics (index out of bounds). Test
  compares the tree shape instead.
- Dead end: gdb (can't read /proc/pid/mem in this sandbox) and perf (no linux-tools) unusable.
- Subagent wrote cudd/tests/obj_cov.rs (24 tests, 22 run + 2 ignored C/C++ defects): 536/539 never-run
  obj rows now covered. Defects kept: EpdMultiply debug_assert on ADD zero leaf (epd.c:172),
  Cudd::Hamming passes ADDs to Cudd_addHamming (needs BDD vars) -> C UB / Rust panic.

## 2026-12-14 02:24 UTC — mid measurement, DD_DEBUG C library
- MID (before + cov_api + cov_reorder + obj_cov): lines 90.31%, regions 90.45%, functions 97.17%
  (2507/2580); obj 98.7% lines; zero-exec pub functions 518 -> 21.
- cov_reorder at scale 10 found a debug-build panic: window.rs:257 debug_assert (C's DD_DEBUG assert
  keys - isolated == size in ddPermuteWindow3) after LinearConverge then Window3Conv (seed
  631755711118). Built a -DDD_DEBUG libcudd in scratch-cov/cdebug (gcc -O1 over src_c cudd/mtr/st/epd/
  util/dddmp, 89 objects) and ran the same seed via CUDD_C_PREFIX: C aborts on the same assertion. So a C
  invariant that does not hold in C either; release C is fine, debug Rust panics. Test now avoids
  window methods after linear sifting. Left as a design issue (drop or soften that debug_assert).
- More seeds (scale 10, ~700 scenarios) did not reach the remaining symmetry-conv branches
  (new symmetry found while sifting a group in one direction only).

## 2026-12-14 02:45 UTC — final measurement and report
- Final instrumented run (run7 cargo test + capi/nanotrav/difftest-bin profiles): 357 passed / 0 failed /
  33 ignored. AFTER: lines 90.38% (32771/36260), regions 90.49%, functions 97.25% (2509/2580), public
  never run 518 -> 19 (each with a verdict in REPORT.md). Classes: (a) 2258, (b) 649 (was 2205), (c) 582;
  core files (b) 44.
- Core lines before -> after: api 72.8 -> 92.7, table 83.2 -> 86.4, reorder 90.9 -> 93.0, cudd_int
  93.3 -> 96.1; check 58.4 and lcache 66.7 unchanged (debug printers / dead in C).
- Plain gate: `cargo test --workspace` 357/0/33, 0 warnings. No library code changed, no core-fix.
- PROGRESS.md: V-cov row, 4 Design-issues bullets, log line. REPORT.md written by report.py + manual
  sections. Queued review_queue/cov-drop-profraw.py (13 prof subdirs) for the manager.
- Lesson: staticlib in C programs needs -Wl,-u,__llvm_profile_runtime or no profile is written.
