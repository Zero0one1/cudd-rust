# V-cov: which code of the Rust port the test system executes

Branch `trans-v2-cov` (from trans-v2 883d10c). Agent COV, 2026-12-14. Scope: `cudd-rs/cudd/src`
(modules `cudd`, `dddmp`, `obj`, `mtr`, `st`, `epd`, `util`); unit-test modules inside `src`
(`#[cfg(test)] mod tests`) are excluded from all numbers.

## Summary

| | lines | regions | functions | public functions never run |
|---|---:|---:|---:|---:|
| before | 85.96% (31170/36260) | 85.39% (58900/68980) | 74.53% (1923/2580) | 518 |
| after | **90.38%** (32771/36260) | **90.49%** (62417/68980) | **97.25%** (2509/2580) | **19** |

Uncovered lines by class (heuristic classifier plus manual verdicts, see below):

| | (a) error / OOM / limit | (b) ordinary input, untested | (c) dead or unreachable |
|---|---:|---:|---:|
| before | 2280 | 2205 | 605 |
| after | 2258 | 649 | 582 |

The (b) gap went from 2205 to 649 lines: obj 1264 -> 11, cudd 729 -> 452, dddmp 166 -> 140.
In the core files (table, refs, cache, reorder, bdd_ite, and_abs, bdd_abs, api, init, check, lcache,
cudd_int) 44 (b) lines remain, against 225 (a) and 439 (c).

Tests added (all lockstep against the C library, except obj_cov which checks each wrapper against the
port's C-style call it forwards to, which the other difftests compare with C):

| file | tests | what |
|---|---:|---|
| `difftest/tests/cov_api.rs` | 2 | ~45 cuddAPI.c accessors/settings never called (var types PI/PS/NS, bind/unbind, grouping flags, loose-up-to, max reorderings, order randomisation and `nextDyn`, stats readers, max growth alternate, reordering cycle, max live, minus infinity, time-limit update/increase/unset/start time, count-dead, GC enable/disable), reordering reporting and ordering monitoring (hook output compared after filtering times), GC hooks, failing pre-reordering hook, `Cudd_ReduceHeap` NONE/SAME/minsize exits, `Cudd_Reserve`, `cuddDestroySubtables` with subtables shifted down and its busy check, `Cudd_addLog` via `addMonadicApply`, `Cudd_bddIteConstant` patterns, `Cudd_bddExistAbstract` with non-positive cubes; Rust-only: application hook, OOM callback, `read_stderr` |
| `difftest/tests/cov_reorder.rs` | 2 | generic scenario (one trait, C and Rust sides) over symmetry-rich functions (threshold, parity with a complemented variable, sums of pair products): BDD symmetric sifting (plain/conv), group sifting (plain/conv) with fixed and free group trees, Window2/3/4 conv, sifting with `siftMaxSwap`/`siftMaxVar` limits, linear conv; ZDD symmetric sifting, sifting, linear with ZDD group trees; BDD tree + `Cudd_bddRealignEnable` + `Cudd_zddReduceHeap` (cuddBddAlignToZdd / bddFixTree). Orders, DAG sizes, live node counts, grouped-order printout, tree shape, DebugCheck and CheckZeroRef compared. 40 + 30 seeds by default; salts 0/1/2/3/77 at scale 3 and salt 0 at scale 10 pass |
| `difftest/tests/cov_dddmp.rs` | 1 | single-root `Dddmp_cuddBddStorePrefix` / `Dddmp_cuddBddStoreSmv`, with and without names, to a file and to a stream; files equal to C after the dddmp_g6 node-name normalisation |
| `cudd/tests/obj_cov.rs` | 24 (2 ignored) | 536 of the 539 never-run `cudd::obj` functions (Bdd/Add/Zdd/ABDD operations and operators, `Cudd` manager settings, readers, hooks, APA helpers, time limits, dddmp I/O), each compared with the `DdManager` call it wraps (same manager, same nodes; node equality is exact by canonicity) or with cuddObj.cc behaviour; reference balance checked after each test |

Workspace after: `cargo test --workspace` 357 passed, 0 failed, 33 ignored (was 330/0/31), 0 warnings
(plain debug build). No library code changed for the coverage work; the follow-up fixes below did.

## Findings

No port bug was found. All differences found are C defects that the port reproduces faithfully, or
places where C has undefined behaviour (four of them were then fixed in the port, see "Follow-up
fixes" below):

1. **C hang: `Cudd_zddReduceHeap(CUDD_REORDER_SYMM_SIFT_CONV)` with a ZDD group tree can loop
   forever** (C and port). `cuddZddSymmSiftingConv` sifts, in its convergence pass,
   `ddMin(siftMaxVar, nvars)` entries of `var[]` although only the first `classes` entries were refilled
   for `[lower, upper]`; the stale entries sift variables outside the range (no `x < lower || x > upper`
   test there), the symmetry rings in `subtableZ[].next` stop closing inside the range, and
   `cuddZddSymmSummary`'s do/while never ends. The BDD version (`cuddSymmSiftingConv`) uses
   `ddMin(siftMaxVar, classes)`. Reproducer: `verif-cov/zdd_symm_conv_hang.c` (seed 27 hangs, 39 of
   seeds 1-40 finish). Located with a temporary loop-counter patch in the port (reverted); a temporary
   `min(sift_max_var, classes)` patch made the hanging case finish (reverted). The fix is a one-word
   change in `zdd_symm.rs` (and cuddZddSymm.c); it is a deviation from C, so it is left to the manager.
   `cov_reorder` avoids the combination.
2. **C out-of-bounds read / port panic: `bddFixTree` and `zddFixTree` also recompute the root's `low`**
   from `perm[root->index]`, so after `cuddBddAlignToZdd` (BDD group tree + `Cudd_bddRealignEnable` +
   ZDD reordering) the root may start at a level > 0 and extend past `size`. `Cudd_PrintGroupedOrder`
   (also used by `Cudd_EnableOrderingMonitoring`) then reads `invperm` past the variables in C (prints
   garbage such as `0,0,53`) and panics in the port (`mtr/group.rs:441`, index out of bounds).
   `cov_reorder` compares the tree shape instead (equal in C and Rust).
3. **C `DD_DEBUG` assertion that fails in C too: `ddPermuteWindow3`'s
   `assert(keys - isolated == size)`**, kept in the port as a `debug_assert!` (`window.rs:257`). After
   `CUDD_REORDER_LINEAR_CONVERGE`, a `CUDD_REORDER_WINDOW3_CONV` can violate it (seed 631755711118 of
   `cov_reorder` at scale 10). Checked against a `-DDD_DEBUG` build of libcudd (all src_c sources,
   `scratch-cov/cdebug`, used through `CUDD_C_PREFIX`): C aborts on the same assertion. Release C and
   release Rust agree; debug Rust panics. Suggestion: drop or soften that `debug_assert!`.
   `cov_reorder` avoids window methods after linear sifting.
4. **C undefined behaviour: `Cudd_Reserve(dd, INT_MAX)`**: the overflow test
   `currentSize + amount < currentSize` is signed overflow, optimised away; C then tries to allocate
   1.8e19 bytes and exits ("CUDD: out of memory"). The port uses `checked_add` and returns 0 (correct).
5. Dead in C too: `bddVarToCanonical`'s `G == !H` branch (its only caller, `Cudd_bddIteConstant`,
   returns `DD_NON_CONSTANT` before); `cuddShrinkSubtable`, `cuddHashTableInsert/Lookup` (generic key),
   `cuddHashTableInsert3/Lookup3`, the local caches (`cuddLocalCacheInit` has no caller in CUDD 3.0),
   `ddCHash`, `cuddHeapProfile`, the dddmp string/int array helpers, `DddmpPrintBddAndNext`
   (`DDDMP_DEBUG_CNF` only).
6. `cuddDestroySubtables` is not transactional (C and port): if a later variable is busy, the
   projection functions already dereferenced stay dead. Internal function, used by testcudd only.
7. From obj_cov (C/C++ defects kept, pinned by `#[ignore]`d tests): `ddEpdCountMintermAux` multiplies an
   EPD zero, which trips `EpdMultiply`'s assertion (epd.c:172), so `Add::epd_print_minterm` panics in
   debug builds for ADDs with a zero leaf (C with assertions aborts the same way); `Cudd::hamming` keeps
   the C++ signature taking ADDs, but `Cudd_addHamming` needs BDD variables (C: undefined behaviour,
   port: index out of bounds). Faithful and asserted as such: the matrix readers (`Cudd::harwell`,
   `add_read`, `bdd_read`) leave one extra reference on each new variable as cuddObj.cc does, and
   `dump_factored_form` prints `(` where `)` is meant (cuddExport.c:1387).

## Follow-up fixes (coordinator decisions, 2026-12-14 03:00-04:00 UTC)

The findings above were then acted on, each in its own `core-fix:` commit with tests (policy: stay
faithful unless C crashes, has undefined behaviour or corrupts accounting; an endless loop counts as a
crash):

1. **CD-085 hang (finding 1): partly fixed, exactly where C provably never returns.** The hang is
   not only in `cuddZddSymmSummary`: with the broken rings, C (and the port) also loop forever in the
   ring walks of `zddGroupSiftingDown` and `cuddZddSymmSifting_up/_down`, and in
   `zddGroupSiftingUp/Down` / `cuddZddSymmSifting_up/_down` iterations that swap nothing and come back
   to the same `x`, `y`. The port now stops (a) read-only walks after `sizeZ` steps (a ring has at
   most `sizeZ` members, so C's walk would never end) and (b) a sifting loop when two consecutive
   iterations swap nothing, keep `x`, `y`, `limitSize` and leave the same `next` array (the loop-head
   state repeats; C only adds a move record per round until `cuddDynamicAllocNode` fails, so its only
   possible end is the `CUDD_MEMORY_OUT` exit, which the port takes at once). In (a) the reordering
   fails with `CUDD_INTERNAL_ERROR`. Whenever C returns, these tests never fire, so the port is
   unchanged there; `cov_reorder::zdd_symm_conv_tree_lockstep` (ZDD trees: one group, two disjoint,
   nested) compares the port with C on every seed where C returns: salts 0-12 x 60 seeds, 697 seeds
   identical to C (perm, DAG sizes, live nodes, results, DebugCheck/CheckZeroRef), 81 C hangs and 2 C
   segfaults not compared. Not every
   case is caught: a Rust-only probe over 960 runs (16 salts x 60 seeds) found 3 port hangs (an
   oscillation with period > 1 in `zddGroupSiftingUp`, the ring search inside `zdd_group_move` of
   cuddZddSymm.c) and 3 debug panics (`debug_assert!(x < y)` in `zdd_group_move_backward`; C has no
   such assertion); of the 4 such seeds checked against C, C hangs on 2 and segfaults on 2. No C-identical stopping rule was found for
   those, so there the port still does what C does (or worse in debug builds). The lockstep test does
   not run the port on C-hang seeds; `cudd/tests/zdd_symm_conv_hang.rs` pins 4 seeds where C hangs
   and the port now returns. The `min(siftMaxVar, classes)` repair of the cause would change results
   where C returns (CD-085: groups broken in 100 of 300 runs), so it is not applied.
2. **`Cudd_PrintGroupedOrder` past `size` (finding 2): defined.** `invperm` is sliced to `size` and
   levels past it print as the level itself (CD-072's "position == index" convention); levels that
   exist print as in C. `bddFixTree`/`zddFixTree` are unchanged (orders stay equal to C). Tests:
   `cudd/tests/print_grouped_order_past_size.rs` (a group made before its variables; 125 of 199 seeds
   where `bddFixTree` moves the root).
3. **Window assertions (finding 3): removed.** Both `ddPermuteWindow3`'s and `ddPermuteWindow4`'s
   `keys - isolated == size` checks are comments now; a `-DDD_DEBUG` libcudd aborts on each
   (Window3Conv on seed 631755711118, Window4/Window4Conv in the new test). Test:
   `cov_reorder::bdd_window_after_linear_lockstep` (the scale-10 seed plus 30 seeds x
   Window3/4(Conv) after LinearConverge, C vs Rust); `bdd_scenario` no longer avoids window methods
   after linear sifting.
4. **EPD count of ADDs with a zero leaf (finding 7): fixed.** libcudd 3.0.0 aborts on
   `Cudd_EpdCountMinterm`/`Cudd_EpdPrintMinterm` of any ADD with a background leaf (checked:
   `epd.c:172` assertion, SIGABRT). `dd_epd_count_minterm_aux` keeps a zero half as zero and adds only
   non-zero halves (exact counts; unchanged wherever C does not abort). `obj_cov` test un-ignored.
   `Cudd::hamming` with ADD variables (CD-115) is already fixed on `trans-v2-panic` (unmerged), so not
   redone here; `Cudd_Reserve(INT_MAX)` stays documented as C undefined behaviour.

## Method

- Source-based coverage: `RUSTFLAGS="-C instrument-coverage"`, rustc 1.94.1 with the stable toolchain's
  `llvm-tools` (LLVM 21: `llvm-profdata`, `llvm-cov`). Separate `CARGO_TARGET_DIR` and profiles under
  `.temp/scratch-cov/`; `LLVM_PROFILE_FILE=.../prof/<run>/%4m.profraw` (pool of 4 files per binary
  signature, merged online, so the raw profiles stay small: about 15 MB for everything).
- Suites, all instrumented: `cargo test --workspace` (every test target, including the difftests, the
  ctests golden runner of testcudd/testextra, the dddmp/obj/support tests; the only `#[ignore]`d tests
  are spec-vs-c strict tests of C deviations that fail by design, two obj_cov defect pins, and one
  debugging helper); `capi/ctests/run_diff.sh` (7 C programs, all identical to C) and `run_upstream.sh`
  (testextra, testobj, testmulti through cuddObj.cc; testobj differs from the golden only at the known
  line 82, in C and in Rust); the 13 nanotrav golden tests with the instrumented debug nanotrav (13/13);
  the difftest binaries at modest scale (`difftest` 12 seeds x 3000 steps, `difftest_g3` 8 x 1500,
  `difftest_g4a` 6 x 2000 + 20 one-shot trials, `difftest_g4b` 8 x 600): all pass.
- The capi static library linked into C programs writes no profile unless the link forces the
  profiler runtime in: `CC="cc -Wl,-u,__llvm_profile_runtime"` (same for `CXX`).
- Objects given to `llvm-cov`: every test executable, nanotrav, one capi C program, the C++ testobj, and
  the instrumented `libcudd_capi.so`. The cdylib links all of the public API, so functions that no test
  binary links still appear (with count 0) instead of silently missing from the report.
- Metrics (`verif-cov/report.py`): lines from the lcov export (`DA` records); regions = code regions of
  all instantiations merged by source span (covered if any instantiation ran); functions merged by
  (file, first line). `#[cfg(test)]` modules inside `cudd/src` are excluded.
- Classification (`verif-cov/classify.py`) of every maximal block of uncovered lines: a list of whole
  functions known dead or debug-only in C (checked against src_c callers), a few manual block verdicts,
  then a text heuristic: a block whose text or the 3 lines above mention allocation failure, `None`
  propagation, time limit, termination, error codes or `return 0`/`return None` is (a); a lone default
  match arm is (c); the rest is (b). The heuristic over-counts (a) slightly (some `return 0` early exits
  are ordinary); the core-file list below was reviewed by hand. (a) paths are reachable with the
  fault-injection hook `cudd/src/cudd/fault.rs` of `trans-v2-gaps` (not merged into trans-v2 at the
  time of measurement), with `Cudd_SetTimeLimit`, a termination callback, a failing hook or invalid
  arguments. Out-of-memory exits of C (`*OutOfMem` labels, `Cudd_OutOfMem`) are (c) for the port: Rust
  allocation aborts instead of failing.

## Per-file coverage, before and after

Bold: changed.

| file | lines | line % before | after | region % before | after | functions | func % before | after |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| cudd/add_abs.rs | 242 | 83.1 | 83.1 | 85.9 | 85.9 | 7 | 100.0 | 100.0 |
| cudd/add_apply.rs | 479 | 97.7 | **98.3** | 98.3 | 99.0 | 33 | 97.0 | 100.0 |
| cudd/add_find.rs | 89 | 86.5 | 86.5 | 88.3 | 88.3 | 4 | 100.0 | 100.0 |
| cudd/add_inv.rs | 45 | 88.9 | 88.9 | 90.7 | 90.7 | 2 | 100.0 | 100.0 |
| cudd/add_ite.rs | 295 | 96.9 | 96.9 | 97.7 | 97.7 | 8 | 100.0 | 100.0 |
| cudd/add_neg.rs | 81 | 88.9 | 88.9 | 91.2 | 91.2 | 4 | 100.0 | 100.0 |
| cudd/add_walsh.rs | 160 | 68.1 | 68.1 | 71.1 | 71.1 | 3 | 100.0 | 100.0 |
| cudd/and_abs.rs | 153 | 99.3 | 99.3 | 99.7 | 99.7 | 3 | 100.0 | 100.0 |
| cudd/anneal.rs | 240 | 90.4 | 90.4 | 92.2 | 92.2 | 10 | 100.0 | 100.0 |
| cudd/apa.rs | 383 | 96.9 | 96.9 | 97.6 | 97.6 | 33 | 100.0 | 100.0 |
| cudd/apa_dd.rs | 53 | 100.0 | 100.0 | 100.0 | 100.0 | 14 | 100.0 | 100.0 |
| cudd/api.rs | 1014 | 72.8 | **92.7** | 74.5 | 93.1 | 195 | 75.4 | 98.5 |
| cudd/api_zdd.rs | 126 | 95.2 | 95.2 | 94.5 | 95.0 | 6 | 100.0 | 100.0 |
| cudd/approx.rs | 891 | 87.7 | 87.7 | 89.8 | 89.8 | 29 | 100.0 | 100.0 |
| cudd/bdd_abs.rs | 339 | 98.2 | 98.2 | 98.7 | 98.7 | 11 | 100.0 | 100.0 |
| cudd/bdd_corr.rs | 98 | 95.9 | 95.9 | 98.0 | 98.0 | 4 | 100.0 | 100.0 |
| cudd/bdd_ite.rs | 722 | 98.3 | **98.5** | 98.9 | 99.0 | 27 | 100.0 | 100.0 |
| cudd/bridge.rs | 363 | 84.6 | 84.6 | 86.1 | 86.1 | 16 | 100.0 | 100.0 |
| cudd/cache.rs | 239 | 97.5 | 97.5 | 98.5 | 98.5 | 18 | 94.4 | 94.4 |
| cudd/check.rs | 474 | 58.4 | 58.4 | 62.7 | 62.7 | 10 | 30.0 | 30.0 |
| cudd/clip.rs | 257 | 91.1 | 91.1 | 90.8 | 90.8 | 6 | 100.0 | 100.0 |
| cudd/cof.rs | 214 | 97.7 | 97.7 | 97.6 | 97.8 | 8 | 100.0 | 100.0 |
| cudd/compose.rs | 745 | 91.4 | 91.4 | 91.2 | 91.2 | 25 | 100.0 | 100.0 |
| cudd/cudd_h.rs | 3 | 100.0 | 100.0 | 88.9 | 88.9 | 1 | 100.0 | 100.0 |
| cudd/cudd_int.rs | 178 | 93.3 | **96.1** | 89.2 | 94.6 | 41 | 95.1 | 97.6 |
| cudd/decomp.rs | 795 | 82.6 | **82.8** | 81.6 | 81.7 | 27 | 92.6 | 92.6 |
| cudd/essent.rs | 459 | 96.1 | **96.7** | 96.2 | 96.4 | 24 | 100.0 | 100.0 |
| cudd/exact.rs | 318 | 93.4 | 93.4 | 95.7 | 95.7 | 15 | 100.0 | 100.0 |
| cudd/export.rs | 656 | 93.9 | 93.9 | 96.9 | 96.9 | 17 | 100.0 | 100.0 |
| cudd/gen_cof.rs | 1118 | 92.8 | 92.8 | 93.3 | 93.3 | 26 | 100.0 | 100.0 |
| cudd/genetic.rs | 296 | 92.9 | 92.9 | 96.2 | 96.2 | 18 | 100.0 | 100.0 |
| cudd/group.rs | 873 | 90.8 | 90.8 | 91.1 | 91.1 | 29 | 96.6 | 96.6 |
| cudd/harwell.rs | 304 | 82.6 | **83.6** | 84.1 | 85.2 | 7 | 100.0 | 100.0 |
| cudd/init.rs | 88 | 95.5 | 95.5 | 92.3 | 92.3 | 8 | 100.0 | 100.0 |
| cudd/interact.rs | 89 | 100.0 | 100.0 | 100.0 | 100.0 | 7 | 100.0 | 100.0 |
| cudd/lcache.rs | 387 | 66.7 | 66.7 | 63.9 | 63.9 | 32 | 68.8 | 68.8 |
| cudd/level_q.rs | 158 | 97.5 | 97.5 | 97.7 | 97.7 | 14 | 100.0 | 100.0 |
| cudd/linear.rs | 522 | 85.2 | **85.4** | 86.7 | 86.8 | 18 | 94.4 | 94.4 |
| cudd/literal.rs | 105 | 95.2 | 95.2 | 93.4 | 93.4 | 2 | 100.0 | 100.0 |
| cudd/mat_mult.rs | 303 | 85.5 | 85.5 | 87.5 | 87.5 | 8 | 100.0 | 100.0 |
| cudd/port_util.rs | 15 | 100.0 | 100.0 | 100.0 | 100.0 | 4 | 100.0 | 100.0 |
| cudd/priority.rs | 983 | 83.2 | **83.3** | 83.5 | 83.7 | 23 | 95.7 | 95.7 |
| cudd/raw_handle.rs | 3 | 100.0 | **0.0** | 100.0 | 0.0 | 1 | 100.0 | 0.0 |
| cudd/read.rs | 484 | 85.1 | 85.1 | 85.6 | 85.6 | 18 | 88.9 | 88.9 |
| cudd/refs.rs | 307 | 91.5 | 91.5 | 93.8 | 93.8 | 16 | 87.5 | 87.5 |
| cudd/reorder.rs | 948 | 90.9 | **93.0** | 90.6 | 92.8 | 35 | 97.1 | 97.1 |
| cudd/sat.rs | 13 | 100.0 | 100.0 | 100.0 | 100.0 | 1 | 100.0 | 100.0 |
| cudd/sat_g1.rs | 746 | 93.4 | **93.6** | 94.2 | 94.3 | 21 | 100.0 | 100.0 |
| cudd/sign.rs | 62 | 95.2 | 95.2 | 97.3 | 97.3 | 3 | 100.0 | 100.0 |
| cudd/solve.rs | 121 | 77.7 | 77.7 | 75.2 | 75.2 | 4 | 100.0 | 100.0 |
| cudd/split.rs | 280 | 87.5 | 87.5 | 88.3 | 88.3 | 6 | 100.0 | 100.0 |
| cudd/subset_hb.rs | 304 | 87.2 | 87.2 | 91.0 | 91.0 | 10 | 100.0 | 100.0 |
| cudd/subset_sp.rs | 524 | 89.9 | 89.9 | 90.6 | 90.6 | 13 | 100.0 | 100.0 |
| cudd/symmetry.rs | 792 | 85.6 | **86.1** | 85.5 | 85.7 | 15 | 100.0 | 100.0 |
| cudd/table.rs | 1334 | 83.2 | **86.4** | 82.7 | 86.0 | 39 | 89.7 | 92.3 |
| cudd/util.rs | 989 | 93.6 | **93.9** | 94.9 | 95.1 | 67 | 95.5 | 97.0 |
| cudd/util_add.rs | 26 | 92.3 | 92.3 | 93.2 | 93.2 | 2 | 100.0 | 100.0 |
| cudd/util_g1.rs | 731 | 89.5 | **89.6** | 90.3 | 90.4 | 30 | 100.0 | 100.0 |
| cudd/window.rs | 282 | 92.6 | **93.3** | 93.1 | 94.9 | 11 | 100.0 | 100.0 |
| cudd/zdd_count.rs | 57 | 96.5 | 96.5 | 98.2 | 98.2 | 4 | 100.0 | 100.0 |
| cudd/zdd_funcs.rs | 691 | 80.9 | 80.9 | 78.1 | 78.1 | 22 | 95.5 | 95.5 |
| cudd/zdd_group.rs | 420 | 91.7 | 91.7 | 92.6 | 92.6 | 15 | 93.3 | 93.3 |
| cudd/zdd_isop.rs | 407 | 69.5 | 69.5 | 69.2 | 69.2 | 8 | 100.0 | 100.0 |
| cudd/zdd_lin.rs | 451 | 88.2 | 88.2 | 88.8 | 88.8 | 10 | 90.0 | 90.0 |
| cudd/zdd_misc.rs | 48 | 97.9 | 97.9 | 98.9 | 98.9 | 4 | 100.0 | 100.0 |
| cudd/zdd_port.rs | 143 | 82.5 | 82.5 | 83.9 | 83.9 | 4 | 100.0 | 100.0 |
| cudd/zdd_reord.rs | 549 | 92.3 | 92.3 | 93.1 | 93.1 | 22 | 95.5 | 95.5 |
| cudd/zdd_setop.rs | 478 | 93.9 | 93.9 | 94.2 | 94.2 | 20 | 100.0 | 100.0 |
| cudd/zdd_symm.rs | 793 | 86.8 | **87.0** | 83.7 | 83.8 | 16 | 93.8 | 93.8 |
| cudd/zdd_util.rs | 473 | 94.7 | 94.7 | 93.4 | 93.4 | 19 | 100.0 | 100.0 |
| dddmp/binary.rs | 98 | 76.5 | 76.5 | 78.8 | 78.8 | 6 | 100.0 | 100.0 |
| dddmp/convert.rs | 49 | 93.9 | 93.9 | 94.9 | 94.9 | 3 | 100.0 | 100.0 |
| dddmp/cstdio.rs | 242 | 92.1 | 92.1 | 91.9 | 91.9 | 24 | 95.8 | 95.8 |
| dddmp/dbg.rs | 62 | 91.9 | 91.9 | 94.3 | 94.3 | 1 | 100.0 | 100.0 |
| dddmp/load.rs | 668 | 90.6 | 90.6 | 88.4 | 88.5 | 20 | 100.0 | 100.0 |
| dddmp/load_cnf.rs | 355 | 90.1 | 90.1 | 87.6 | 87.6 | 8 | 100.0 | 100.0 |
| dddmp/node_add.rs | 73 | 100.0 | 100.0 | 100.0 | 100.0 | 10 | 100.0 | 100.0 |
| dddmp/node_bdd.rs | 115 | 100.0 | 100.0 | 100.0 | 100.0 | 12 | 100.0 | 100.0 |
| dddmp/node_cnf.rs | 236 | 84.3 | 84.3 | 85.0 | 85.0 | 18 | 88.9 | 88.9 |
| dddmp/shim.rs | 10 | 100.0 | 100.0 | 100.0 | 100.0 | 2 | 100.0 | 100.0 |
| dddmp/store_add.rs | 316 | 83.9 | 83.9 | 80.4 | 80.4 | 5 | 100.0 | 100.0 |
| dddmp/store_bdd.rs | 428 | 91.4 | 91.4 | 88.0 | 88.0 | 6 | 100.0 | 100.0 |
| dddmp/store_cnf.rs | 693 | 96.0 | 96.0 | 96.2 | 96.2 | 17 | 88.2 | 88.2 |
| dddmp/store_misc.rs | 494 | 84.6 | **89.9** | 86.4 | 89.3 | 24 | 91.7 | 100.0 |
| dddmp/util.rs | 69 | 58.0 | 58.0 | 55.0 | 55.0 | 11 | 45.5 | 45.5 |
| epd/mod.rs | 536 | 99.8 | 99.8 | 99.8 | 99.8 | 50 | 100.0 | 100.0 |
| mtr/group.rs | 439 | 96.6 | 96.6 | 94.8 | 94.8 | 20 | 100.0 | 100.0 |
| mtr/mod.rs | 186 | 88.2 | 88.2 | 88.4 | 88.4 | 27 | 77.8 | 77.8 |
| obj/abdd.rs | 204 | 50.0 | **99.0** | 43.4 | 96.8 | 78 | 48.7 | 100.0 |
| obj/add.rs | 218 | 31.7 | **100.0** | 31.7 | 99.8 | 98 | 30.6 | 100.0 |
| obj/bdd.rs | 490 | 65.3 | **98.2** | 62.5 | 96.8 | 203 | 67.5 | 99.5 |
| obj/dddmp_io.rs | 329 | 85.7 | **97.3** | 84.9 | 95.6 | 56 | 80.4 | 96.4 |
| obj/extra.rs | 49 | 100.0 | 100.0 | 100.0 | 100.0 | 10 | 100.0 | 100.0 |
| obj/manager.rs | 1016 | 24.5 | **99.7** | 24.0 | 99.4 | 427 | 23.0 | 100.0 |
| obj/mod.rs | 149 | 86.6 | **94.6** | 80.4 | 92.4 | 27 | 96.3 | 100.0 |
| obj/ops.rs | 81 | 70.4 | **98.8** | 71.6 | 98.6 | 34 | 82.4 | 100.0 |
| obj/zdd.rs | 119 | 68.9 | **98.3** | 66.6 | 97.1 | 51 | 64.7 | 100.0 |
| st/mod.rs | 338 | 97.0 | 97.0 | 97.2 | 97.2 | 48 | 95.8 | 95.8 |
| util/cfmt.rs | 79 | 100.0 | 100.0 | 100.0 | 100.0 | 10 | 100.0 | 100.0 |
| util/cpu.rs | 103 | 91.3 | 91.3 | 81.8 | 81.8 | 18 | 83.3 | 83.3 |
| util/cstringstream.rs | 53 | 86.8 | 86.8 | 85.7 | 85.7 | 15 | 86.7 | 86.7 |
| util/qsort.rs | 117 | 100.0 | 100.0 | 100.0 | 100.0 | 2 | 100.0 | 100.0 |
| util/strings.rs | 38 | 76.3 | 76.3 | 73.8 | 73.8 | 6 | 83.3 | 83.3 |

| group | lines | line % before | after | region % before | after | functions | func % before | after |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| cudd | 27808 | 88.2 | 89.2 | 88.8 | 89.5 | 1233 | 92.6 | 96.5 |
| dddmp | 3908 | 89.6 | 90.3 | 88.6 | 89.0 | 167 | 92.2 | 93.4 |
| epd | 536 | 99.8 | 99.8 | 99.8 | 99.8 | 50 | 100.0 | 100.0 |
| mtr | 625 | 94.1 | 94.1 | 93.1 | 93.1 | 47 | 87.2 | 87.2 |
| obj | 2655 | 50.4 | 98.7 | 48.5 | 97.8 | 984 | 45.2 | 99.7 |
| st | 338 | 97.0 | 97.0 | 97.2 | 97.2 | 48 | 95.8 | 95.8 |
| util | 390 | 93.6 | 93.6 | 89.5 | 89.5 | 51 | 88.2 | 88.2 |
| **total** | 36260 | 86.0 | 90.4 | 85.4 | 90.5 | 2580 | 74.5 | 97.2 |

## Public functions never executed (after)

| where | function | class / note |
|---|---|---|
| `cudd/cache.rs:556` | `testcudd_clear_cache_data` | c: testcudd-only helper (`#[doc(hidden)]`) |
| `cudd/check.rs:433` | `cudd_heap_profile` | c: cuddHeapProfile, no caller in C |
| `cudd/raw_handle.rs:17` | `from_raw` | b: raw handle constructor for FFI layers (capi uses its own encoding) |
| `cudd/util.rs:113` | `cudd_out_of_mem` | a: Cudd_OutOfMem, called only on malloc failure (unreachable in the port) |
| `dddmp/cstdio.rs:74` | `position` | b: DddmpFile helper, unused by the port |
| `dddmp/node_cnf.rs:119` | `dddmp_print_bdd_and_next` | c: DddmpPrintBddAndNext, only under DDDMP_DEBUG_CNF |
| `dddmp/util.rs:45` | `dddmp_str_array_dup` | c: no caller in C |
| `dddmp/util.rs:69` | `dddmp_str_array_write` | c: no caller in C |
| `dddmp/util.rs:82` | `dddmp_str_array_free<T>` | c: no-op in Rust (values are dropped) |
| `dddmp/util.rs:88` | `dddmp_int_array_dup` | c: no caller in C |
| `dddmp/util.rs:116` | `dddmp_int_array_write` | c: no caller in C |
| `mtr/mod.rs:91` | `set` | b: MtrNode flag setter (MTR_SET), no caller in the port |
| `mtr/mod.rs:98` | `reset` | b: MtrNode flag reset (MTR_RESET), no caller in the port |
| `mtr/mod.rs:151` | `is_live` | b: arena helper (no C counterpart) |
| `mtr/mod.rs:152` | `alloc_node` | b: Mtr_AllocNode, called in C only through Mtr_InitTree etc. |
| `mtr/mod.rs:212` | `copy_tree_from` | b: Mtr_CopyTree across arenas, no caller |
| `util/cstringstream.rs:40` | `resize` | b: resizeStringStream, no caller outside its unit tests |
| `util/cstringstream.rs:85` | `append_long` | b: appendLongStringStream, no caller |
| `util/strings.rs:39` | `util_path_search` | b: util_path_search, no caller in CUDD |

Before: 518 (obj 453, cudd/api.rs 42, dddmp 9, mtr 5, util 3, other cudd files 6).

## Uncovered blocks of 3 or more lines in the core files (after)

Core files: table, refs, cache, reorder, bdd_ite, and_abs, bdd_abs, api, init, check, lcache, cudd_int,
util, and the reordering files symmetry, group, window, zdd_symm, zdd_reord, linear. Smaller blocks are
mostly one- or two-line `None`/`return 0` propagations after a failed recursive call (class a).

| class | block | lines | reason |
|---|---|---:|---|
| a | `cudd/table.rs:1338-1368` | 31 | error / limit propagation |
| c | `cudd/lcache.rs:331-358` | 28 | cuddHashTableInsert3: no caller in C |
| c | `cudd/table.rs:1143-1164` | 22 | cuddShrinkSubtable has no caller in C either |
| c | `cudd/check.rs:579-598` | 20 | debugFindParent: only after a DebugCheck failure |
| c | `cudd/lcache.rs:136-154` | 19 | cuddHashTableInsert (generic key): no caller in C |
| c | `cudd/table.rs:1768-1782` | 15 | cuddFindParent: only for nodes with saturated ref count (DD_MAXREF) |
| a | `cudd/linear.rs:767-779` | 13 | error / limit propagation |
| c | `cudd/check.rs:233-244` | 12 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:445-456` | 12 | cuddHeapProfile: no caller in C (debug statistics) |
| c | `cudd/check.rs:459-469` | 11 | cuddHeapProfile: no caller in C (debug statistics) |
| b | `cudd/zdd_symm.rs:602-612` | 11 | ordinary path |
| c | `cudd/check.rs:201-210` | 10 | consistency-failure report (corrupted manager) |
| c | `cudd/lcache.rs:363-372` | 10 | cuddHashTableLookup3: no caller in C |
| c | `cudd/table.rs:1171-1180` | 10 | cuddShrinkSubtable has no caller in C either |
| b | `cudd/group.rs:363-371` | 9 | ordinary path |
| c | `cudd/table.rs:1133-1141` | 9 | cuddShrinkSubtable has no caller in C either |
| c | `cudd/table.rs:1824-1832` | 9 | ddReportRefMess: only on a corrupted dead count (C aborts) |
| c | `cudd/zdd_symm.rs:553-561` | 9 | C out-of-memory exit; unreachable in safe Rust (allocation aborts) |
| b | `cudd/zdd_symm.rs:593-600` | 8 | ordinary path |
| c | `cudd/bdd_ite.rs:1059-1065` | 7 | bddVarToCanonical G == !H branch: its only caller, Cudd_bddIteConstant, returns DD_NON_CONSTANT first |
| c | `cudd/cudd_int.rs:504-510` | 7 | ddCHash: unused macro in C too |
| c | `cudd/lcache.rs:374-380` | 7 | cuddHashTableLookup3: no caller in C |
| c | `cudd/lcache.rs:614-620` | 7 | local caches: cuddLocalCacheInit has no caller in CUDD 3.0 |
| c | `cudd/refs.rs:445-451` | 7 | cuddTimesInDeathRow: DD_DEBUG only in C |
| a | `cudd/table.rs:1425-1431` | 7 | error / limit propagation |
| b | `cudd/zdd_symm.rs:703-709` | 7 | ordinary path |
| b | `cudd/zdd_symm.rs:760-766` | 7 | ordinary path |
| c | `cudd/check.rs:149-154` | 6 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:295-300` | 6 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:335-340` | 6 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:401-406` | 6 | consistency-failure report (corrupted manager) |
| c | `cudd/lcache.rs:189-194` | 6 | cuddHashTableLookup (generic key): no caller in C |
| c | `cudd/lcache.rs:600-605` | 6 | local caches: cuddLocalCacheInit has no caller in CUDD 3.0 |
| c | `cudd/linear.rs:338-343` | 6 | C out-of-memory exit; unreachable in safe Rust (allocation aborts) |
| c | `cudd/cache.rs:556-560` | 5 | testcudd-only helper (#[doc(hidden)]) |
| c | `cudd/check.rs:118-122` | 5 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:32-36` | 5 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:343-347` | 5 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:394-398` | 5 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:433-437` | 5 | cuddHeapProfile: no caller in C (debug statistics) |
| c | `cudd/check.rs:481-485` | 5 | cuddHeapProfile: no caller in C (debug statistics) |
| c | `cudd/check.rs:492-496` | 5 | cuddPrintNode: only called on a DebugCheck failure |
| c | `cudd/check.rs:507-511` | 5 | debug output on a DebugCheck failure |
| c | `cudd/group.rs:714-718` | 5 | C out-of-memory exit; unreachable in safe Rust (allocation aborts) |
| c | `cudd/lcache.rs:183-187` | 5 | cuddHashTableLookup (generic key): no caller in C |
| c | `cudd/lcache.rs:607-611` | 5 | local caches: cuddLocalCacheInit has no caller in CUDD 3.0 |
| a | `cudd/linear.rs:663-667` | 5 | error / limit propagation |
| c | `cudd/refs.rs:433-437` | 5 | cuddIsInDeathRow: DD_DEBUG only in C |
| c | `cudd/reorder.rs:950-954` | 5 | C out-of-memory exit; unreachable in safe Rust (allocation aborts) |
| b | `cudd/symmetry.rs:702-706` | 5 | ordinary path |
| b | `cudd/symmetry.rs:761-765` | 5 | ordinary path |
| a | `cudd/table.rs:785-789` | 5 | error / limit propagation |
| c | `cudd/zdd_reord.rs:457-461` | 5 | C out-of-memory exit; unreachable in safe Rust (allocation aborts) |
| b | `cudd/zdd_symm.rs:651-655` | 5 | ordinary path |
| c | `cudd/api.rs:1853-1856` | 4 | MMoutOfMemory: called only on malloc failure |
| c | `cudd/check.rs:171-174` | 4 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:518-521` | 4 | cuddPrintVarGroups: only under DD_DEBUG in C |
| c | `cudd/check.rs:59-62` | 4 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:95-98` | 4 | consistency-failure report (corrupted manager) |
| a | `cudd/group.rs:347-350` | 4 | error / limit propagation |
| a | `cudd/lcache.rs:246-249` | 4 | error / limit propagation |
| c | `cudd/lcache.rs:127-130` | 4 | generic-key helper of the unused cuddHashTableInsert/Lookup |
| c | `cudd/lcache.rs:473-476` | 4 | local caches: cuddLocalCacheInit has no caller in CUDD 3.0 |
| c | `cudd/lcache.rs:626-629` | 4 | local caches: cuddLocalCacheInit has no caller in CUDD 3.0 |
| b | `cudd/symmetry.rs:471-474` | 4 | ordinary path |
| b | `cudd/symmetry.rs:691-694` | 4 | ordinary path |
| a | `cudd/table.rs:429-432` | 4 | error / limit propagation |
| a | `cudd/util.rs:174-177` | 4 | error / limit propagation |
| a | `cudd/util.rs:537-540` | 4 | error / limit propagation |
| c | `cudd/util.rs:113-116` | 4 | C out-of-memory exit; unreachable in safe Rust (allocation aborts) |
| a | `cudd/zdd_reord.rs:114-117` | 4 | error / limit propagation |
| a | `cudd/zdd_reord.rs:78-81` | 4 | error / limit propagation |
| a | `cudd/api.rs:303-305` | 3 | error / limit propagation |
| a | `cudd/bdd_abs.rs:450-452` | 3 | error / limit propagation |
| c | `cudd/check.rs:138-140` | 3 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:143-145` | 3 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:157-159` | 3 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:162-164` | 3 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:440-442` | 3 | cuddHeapProfile: no caller in C (debug statistics) |
| c | `cudd/check.rs:53-55` | 3 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:65-67` | 3 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:70-72` | 3 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:75-77` | 3 | consistency-failure report (corrupted manager) |
| c | `cudd/check.rs:80-82` | 3 | consistency-failure report (corrupted manager) |
| c | `cudd/lcache.rs:30-32` | 3 | ddLCHash3: only used by cuddHashTableInsert3/Lookup3 |
| c | `cudd/lcache.rs:514-516` | 3 | local caches: cuddLocalCacheInit has no caller in CUDD 3.0 |
| a | `cudd/linear.rs:574-576` | 3 | error / limit propagation |
| a | `cudd/linear.rs:658-660` | 3 | error / limit propagation |
| a | `cudd/linear.rs:747-749` | 3 | error / limit propagation |
| a | `cudd/linear.rs:755-757` | 3 | error / limit propagation |
| a | `cudd/linear.rs:761-763` | 3 | error / limit propagation |
| b | `cudd/refs.rs:277-279` | 3 | ordinary path |
| b | `cudd/refs.rs:307-309` | 3 | ordinary path |
| b | `cudd/refs.rs:403-405` | 3 | ordinary path |
| a | `cudd/reorder.rs:1149-1151` | 3 | error / limit propagation |
| a | `cudd/reorder.rs:1173-1175` | 3 | error / limit propagation |
| b | `cudd/symmetry.rs:425-427` | 3 | ordinary path |
| b | `cudd/symmetry.rs:603-605` | 3 | ordinary path |
| b | `cudd/symmetry.rs:645-647` | 3 | ordinary path |
| a | `cudd/table.rs:445-447` | 3 | stash released on memory pressure (Cudd_Init stash): out-of-memory policy |
| a | `cudd/table.rs:777-779` | 3 | error / limit propagation |
| a | `cudd/util.rs:1436-1438` | 3 | error / limit propagation |
| b | `cudd/util.rs:1106-1108` | 3 | ordinary path |
| c | `cudd/util.rs:1599-1601` | 3 | cuddStCountfree: no caller in C |
| a | `cudd/zdd_symm.rs:1008-1010` | 3 | error / limit propagation |
| a | `cudd/zdd_symm.rs:985-987` | 3 | error / limit propagation |
| b | `cudd/zdd_symm.rs:672-674` | 3 | ordinary path |
| b | `cudd/zdd_symm.rs:748-750` | 3 | ordinary path |

Remaining (b) in the core files: the symmetric-sifting branches taken when a variable sifted in one
direction only gains new symmetries (`dd_symm_sifting_conv_aux`, `cudd_zdd_symm_sifting_conv_aux`);
`cov_reorder` with about 700 scenarios did not reach them; group trees straddling the variable count
(`dd_find_node_hi_lo`); `Cudd_CheckZeroRef` with extra references on ZDD universe nodes; the death-row
shrink (`cuddShrinkDeathRow`, reached through a memory limit with a populated death row).

## Reproduce

```
cd cudd-rs
verif-cov/run-cov.sh after          # ~20 min; writes under .temp/scratch-cov (env S)
python3 -I verif-cov/table.py before after      # markdown table (needs both reports)
python3 -I verif-cov/show_unc.py after cudd/table.rs 3   # uncovered blocks with source
python3 -I verif-cov/classify.py after --show b --files 'cudd/'
```

`run-cov.sh` builds with `-C instrument-coverage` into `$S/target`, runs the suites above with one
profraw subdirectory per suite (`$S/prof/NAME-*`), merges them into `$S/reports/NAME/all.profdata`,
writes `files.tsv`, `zero_fn.tsv`, `zero_pub.tsv`, `uncovered.tsv`, `classified.tsv`, the lcov/JSON
exports and an HTML report (`$S/reports/NAME/html`, not in git). The "before" numbers come from the same
procedure on trans-v2 883d10c (the new tests did not exist yet).

DD_DEBUG C library used for finding 3 (not needed otherwise):

```
for f in src_c/{cudd/cudd*,mtr/mtr*,st/st,epd/epd,util/*,dddmp/dddmp*}.c; do  # minus test programs
  gcc -O1 -g -DDD_DEBUG -DHAVE_CONFIG_H -I.temp/cbuild -Isrc_c/{cudd,mtr,st,epd,util,dddmp} -c $f; done
ar crs $S/cdebug/lib/libcudd.a *.o; cp .temp/cinstall/include/* $S/cdebug/include/
CUDD_C_PREFIX=$S/cdebug CARGO_TARGET_DIR=$S/target-cdebug COV_SEED=631755711118 \
  cargo test -p difftest --test cov_reorder bdd
```
