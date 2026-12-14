# cudd-rs v2: progress

Started 2026-12-13 on branch `trans-v2`. Contract: `DESIGN.md`. C reference build:
`/utils/trans_proj/.temp/cinstall` (its own `make check` passes).

Status values: `todo` · `wip` · `ported` (body translated, builds) · `verified` (all DESIGN §5
gates that apply pass). Never mark `verified` with failing or skipped checks.

## Integration log

Entries by the integrator/verifier (independent re-checks before a branch enters `trans-v2`).

- 2026-12-13 `trans-v2-apimap` **merged**. Adds only `cudd-rs/api/` (api_map.csv: 1907 rows).
  `python3 -I cudd-rs/api/coverage.py` runs (0% on trans-v2: no Rust code yet). 5 random rows
  checked against `src_c` (Cudd_bddRealignEnable, Cudd_addXor, ddEpdFree, BDD::SplitSet,
  DddmpDdNodesCountEdgesAndNumber): file, line, kind, calls correct (debug-only calls excluded);
  the C++ `BDD::SplitSet` signature drops its trailing `const`. Tool issue: coverage.py's alias
  regex misses `#[doc(alias = "a", alias = "b")]` and items whose Rust name equals the C name
  (rustdoc forbids such an alias), so it undercounts (P0-support shows 102/139).
  Note: the trans-v2 workspace does not build yet (member `cudd` not present until P0 merges).
- 2026-12-13 `trans-v2-support` (7e93ef0) audited, **not merged**. Passed: zero warnings,
  26/26 tests, `#![forbid(unsafe_code)]`, no `todo!`/`unimplemented!`, `testmtr` golden
  comparison; st/mtr/apa fidelity spot-checks (st_insert+rehash+FIND_ENTRY, Mtr_SwapGroups+
  mtrShiftHL, Cudd_ApaPrintExponential) match C. Failed: `diff_mtr::mtr_read_groups_match_c`
  with a fresh seed (salt 1, case 1046, input `"5 1 \t" + 33×'F'`): C accepts, Rust rejects. Cause
  is C UB: `fscanf("%s")` overflows `char attrib[33]` and gcc -O2 deletes the
  `strlen(attrib) > 32` check (no strlen call in the object code), so the C library accepts
  33–36-char flag strings. Rust follows the C source. Needed: skip such inputs in the test and
  record the deviation. With those inputs skipped (scratch copy only), all difftests pass at
  10× scale for 2 fresh salts: st 1200 tables×1500 ops (114000 order comparisons), mtr 3000
  trees×150 ops (450000 comparisons) + 30000 ReadGroups inputs, epd 4.0M ops + ~1.98M strings +
  ~67300 alignment pairs, apa 600000 cases + 440000 rounding + ~63000 minterm pairs, util_qsort
  200000 arrays, printf 2.0M values; plus 8× longer sequences (st 12000 ops, mtr 1200 ops).
- 2026-12-13 `trans-v2-support` (8f3d0d5, review fixes) **merged**. 0 warnings, 29/29 tests (on the
  branch and again on trans-v2 after the merge), `#![forbid(unsafe_code)]`, all test RNGs salted via
  `Rng::seeded`. New salts 4711 and 987654321 at `CUDD_DIFFTEST_SCALE=10`, release with overflow
  checks: all green; per salt st 1200 tables / 114000 order comparisons, mtr 450000 tree
  comparisons + 30000 ReadGroups inputs (3528 / 3608 accepted, 2967 / 3073 skipped as >32-char
  tokens), epd 4.0M ops + ~1.98M strings + ~67350 alignment pairs, apa 600000 + 440000 rounding +
  ~62700 minterm pairs, util_qsort 200000, printf 2.0M. The Mtr_ReadGroups deviation entry matches
  the integrator's objdump and probe findings.
- 2026-12-13 `trans-v2-apimap` (4080005) **merged**. api_map.csv: only the signature column
  changed (445 C++ rows gain `const`). coverage.py now counts multi-alias attrs and same-named
  fns: on trans-v2, P0-support **130/139 (93.5%)**, 2979/3098 LoC. The 9 missing are the
  documented skips (EpdAlloc/EpdFree, st_free_table/st_free_gen, deleteStringStream,
  util_pipefork, MMalloc/MMrealloc/MMout_of_memory). The 15 "unknown alias" warnings are
  macros and types (FIND_ENTRY, st_table, ...) that the map does not list.
- 2026-12-13 `trans-v2-core` (e145a66) **merged**. 0 warnings, 41/41 tests, `forbid(unsafe_code)`,
  no `unsafe`. Stubs: only the declared G2/G4 ones (tree sifting, interaction matrix,
  align-to-ZDD/BDD shuffles, `cuddZddGetNodeIVO` `todo!`); `Cudd_eval` is the only cuddSat function.
  Discrepancy: Deviations says the G2 stubs "return failure (0)", but `cudd_tree_sifting` and
  `cudd_init_interact` return 1, so `Cudd_ReduceHeap` reports success without reordering.
  Fresh difftest seeds (release, overflow checks on, 5000 steps unless noted): 7000–7299
  (10 vars), 7300–7399 (20 vars, pool 200), 7400–7499 (12 vars, 16/16 tables), 7500–7539 ×
  20000 steps (10 vars, 16/16, up to ~22000 GCs per seed): **540/540 identical to C**.
  Soft-mismatch review: the soft set is only cache slots, look-ups, hits and memory in use. Results,
  NULL-ness, truth tables, DagSize, printed text, keys/dead/slots/minDead/GC count/peak/perm and
  DebugCheck are hard and fail the run. Final drift: hits ≤ 1.4%, look-ups ≤ 0.09%, slots and
  memory equal. cuddUniqueInter, cuddGarbageCollect (incl. cache scrub and sorted free list) and
  cuddBddIteRecur (+ bddVarToCanonicalSimple, checkWhetherToGiveUp) read side by side with C:
  faithful (DD_DEBUG-only checks omitted; chains ordered by handle as documented). Independent
  canonicity test (8 vars at random levels, 16/16 tables, forced GC every 25 steps, then-child
  regular / reduced / ordered / no duplicate triples, `!(a|!a) == ReadLogicZero`, De Morgan,
  xnor = !xor, ite identities): 625205 handle-equality checks pass. A seeded unique-table
  mutation is caught.
- 2026-12-13 `trans-v2-g1a` (da41402) **merged**. Note: da41402 contains core only up to
  6135566, not e145a66, so the checks were repeated on the merged tree. At da41402: 0 warnings,
  57/57 tests, no `unsafe`, no new `todo!`. lockstep_g1a with fresh salts 41 and 777 at
  `CUDD_DIFFTEST_SCALE=10` (release, overflow checks; ~730k steps per salt; Limit variants 3200
  calls per salt, 32 / 30 NULL results): identical to C. Independent constrain/restrict
  termination check (8 vars at random levels, random and parity/majority inputs, 16/16 and default
  tables, c ∈ {random, f, !f, 0, …}): 18000 calls each of Constrain, Restrict, LICompaction and
  Squeeze; all terminate (worst single call 37 µs), all agree with f on c, restrict never
  larger than f, squeeze within [l, u]. Merged tree: 0 warnings, 58/58 tests, lockstep_g1a salt
  41 × 10 green, core difftest 7600–7659 green. The branch has since moved on (a23e94c: G3 merge +
  ADD compose family), which is not part of this merge.
- 2026-12-13 `trans-v2-g3` (8c3bf71) **merged**. 0 warnings, 56/56 tests, no `unsafe`,
  coverage G3-add 77/77; `testcudd_g3` really compares sections of `r7x8.1.out`. Fresh
  `difftest_g3` seeds (release, overflow checks): 8000–8399 × 3000, 8500–8549 × 2000 (9 vars),
  8600–8619 × 2000 (10 vars), 8701–8800 × 20000: **570/570 agree with C**, 2.11M node results
  (value vectors / truth tables, DagSize, NULL-ness, scalars). Drift review: even seeds leave out
  the 8 cache-sensitive ops and compare all counters exactly. Odd seeds include them and still
  compare keys−dead, size and perm at every step (live counts are never skipped); only
  keys/dead divergence is tolerated, plus the GC freed-count after one. With instrumentation
  (scratch), every keys/dead divergence (2 in 2.0M odd-seed steps, plus the author's seed 221)
  happened at MatrixMultiply, **after** C/Rust cache hit counts had already differed, and
  re-converged at the next GC. There were none while the cache statistics were equal. Minor: after
  a divergence, the GC freed-count stays uncompared even once the counters re-converge.
  readers_g3 and lockstep_g3 with salts 11, 12 × 10: green (3000 reader cases each). Merge
  conflicts (`CacheOp`, mod lists, PROGRESS) resolved as the union of both sides, identical to
  the g1a author's own resolution in 869f27a. Merged tree: 0 warnings, 73/73 tests,
  difftest_g3 8900–8999, core difftest 7700–7739 and lockstep_g1a/g3 salt 43 × 3: green.
- 2026-12-13 `trans-v2-g1b` (9fd65f5) **merged**; it also brings g1a's a23e94c (ADD compose
  family). At 9fd65f5: 0 warnings, 98/98 tests, no `unsafe`; core-fix commits aac423f/1110be0
  only change visibility; `difftest/csrc/g1b_shim.c` (a 10-line `long double` byte copy) is built
  only by `difftest/build.rs`, and the `cudd` crate has no build script. No duplicate
  `estimate_cofactor`/`cudd_estimate_cofactor`/`cudd_unique_lookup` at 9fd65f5 or after the merge.
  lockstep_g1b with fresh salts 61 and 862 at scale 5: ~210k G1b ops per salt (≈185k node results,
  ≈125k scalar results) identical to C; skipped ≈5.3k per salt: TwoLiteralClauses (~2k) and
  CofMinterm-on-constant (~1.3k) are C UB, reproduced with valgrind (invalid reads in
  computeClauses cuddEssent.c:794 / in Cudd_CofMinterm; 0 errors on 300 compared-class calls);
  LiteralSetIntersection/MaximallyExpand (~1k each) are precondition skips (largest cube = 0).
  a23e94c had no tests, so the integrator wrote a scratch lockstep test (6 salts × 90 seeds,
  ~51k calls per function, values + DagSize + hard counters): addCompose, addPermute,
  addSwapVariables, addVectorCompose and addGeneralVectorCompose match C exactly (keys/dead
  divergences only after cache statistics had diverged, live counts equal). addNonSimCompose:
  37 value differences, 35 of which vanish when both caches are flushed and recomputed.
  These are C defects, both reproduced in C: a cache key shared between branches makes results
  cache-dependent (documented example f = x1, x1 := x0, x0 := x2 returns the constant 1 instead of x2,
  with 2^18 and 2^20 caches), and a heap overflow at cuddCompose.c:1547
  (`vect1[index] = NULL`, index ≥ lastsub; valgrind: 2 invalid writes). Merged tree: 0
  warnings, 98/98 tests, lockstep, g1a, g1b and g3 with salt 63 × 2: green.
- 2026-12-13 g1a da016f5 (ADD part of cuddCompose.c) MERGED. Branch alone: 0 warnings, all tests
  green. Fresh salts 91 and 92 at scale 3 (release, overflow checks + debug assertions): all 9
  lockstep_g1a tests green; per salt 90k ADD steps (≈36k G1a ADD calls, ≈7.8k NonSim) and
  ≈1.4k interacting NonSim calls on fresh 2^20-cache managers, identical to C. The
  `cuddAddNonSimComposeRecur` projection fallback (index ≥ lastsub) cannot be compared with C (UB
  there; the difftest filters those inputs). A seeded fault (projection built as ¬x) is caught by
  `oracle_g1a_add::add_non_sim_compose_oracle`. The two NonSim exclusions match my g1b findings
  (cache-key defect; heap overflow). Conflict only in PROGRESS (both rows kept; their hunk's
  duplicate core log entry dropped). Merged tree: 0 warnings, 109/109 tests; lockstep g1a/g1b/g3
  with salt 93: green.
- Core check (for G5): `cuddLocalCacheAddToList` / `cuddLocalCacheRemoveFromList` ARE ported,
  inlined in `lcache.rs` (`cudd_local_cache_init` stores the cache in a free slot of
  `local_caches` or pushes it; `cudd_local_cache_quit` `take()`s the slot). The list order differs
  from C (C's list is LIFO), which is harmless: the only C readers of `localCaches` are ClearDead and
  ClearAll, and both treat each cache independently. Defect: rows 560-561 of `api/api_map.csv` name
  nonexistent `cudd_local_cache_add_to_list`/`_remove_from_list` and assign them to G5-approx
  (they are core and inlined).
- 2026-12-13 g6 0cae451 (dddmp) audited, NOT merged: two harness defects found with fresh salts at
  `CUDD_DIFFTEST_SCALE=10` (salt 31337 green: 8070 files byte-identical, 6613 roots, 385 CNF / 76 BDD
  skips). (1) Salt 4242, seed 4491: "CNF round trip: root 0 is not the stored one". C and Rust
  agree (compare_roots passed); the check ignores the documented C range-overlap bug
  (`toLine = rootids[i+1]`): for c18.cnf (roots x7, x6) C's own load returns x6∧x7 for root 0
  (probe `.temp/integrator/probe/cnfroot.c`). Fix: compare only the last root (with that, salt 4242
  is green: 8016 files, 6460 roots). (2) Salt 2718, seed 2803: the C library aborts
  (`DddmpReadInt: Assertion i<4`, dddmpBinary.c:226) in `Dddmp_cuddBddDisplayBinary` on a binary
  file that C wrote itself (byte-identical to Rust's); the harness calls it unguarded and the
  whole test process dies. It needs a skip like the other C-crash cases. The skips are justified
  (sampled from C): constant-root CNF segfaults (invalid read), all-constant CNF exits with "out of memory
  allocating 18446744073709551612 bytes", `.nsuppvars` mismatch gives 4 uninitialised/invalid reads
  in `Dddmp_cuddHeaderLoadCnf` (valgrind), BDD text files with `.varinfo` 2/3 and no aux/names:
  8/10 segfault, 2/10 "Error Reading Nodes in Text Mode". The 15 `src_c/dddmp/exp/*.bdd` are
  byte-identical to upstream. Branch alone: 0 warnings, 62 tests green.
- 2026-12-13 g2 8359933 (BDD reordering) MERGED. Branch alone: 0 warnings, 64 tests. Fresh salts
  9301 and 9302 at `CUDD_DIFFTEST_SCALE=10` (release, overflow checks + debug assertions): 17/17
  reorder_g2 tests each (41520 reorderings, 34587 order changes, 861k function checks) identical
  to C (`debug_groups` is a manual `#[ignore]` helper). Harness restrictions: removing
  "exact runs keep all vars referenced" (scratch copy) makes C segfault in `updateEntry`
  (cuddExact.c:245, gdb backtrace), so that restriction hides a C crash only. The `Mtr_MakeGroup` filter and
  group-level adjustment are commented with the C UB they avoid and only constrain the generated
  inputs (same filtered sequence on both sides). Conflicts: PROGRESS (union; G2 row from g2) and
  difftest lib.rs mod list (union). Merged tree (real reordering now replaces the core stubs for
  every package): 0 warnings, 132/132 tests; all difftest suites with salt 95 × 3 green; core
  difftest seeds 7800-7899 (10 vars) and 7900-7949 (16 vars, 16/16 slots) × 5000 and
  difftest_g3 8900-8959 × 5000: all identical to C.
- 2026-12-13 corefix1 a12f7ad (timeout handler that (un)registers handlers while it runs keeps
  that registration; generation counter) MERGED. The old `is_none()` test reinstalled a handler
  that had unregistered itself; the counter catches every re-registration. `timeout_handler`
  3/3 cases equal to C; merged tree: 0 warnings, 135/135 tests.
- 2026-12-13 g4a d575b2e (ZDD algebra) audited, NOT merged yet (harness flake, see below).
  Branch alone: 0 warnings, 52 tests. Core-fix f4c5fa5 (`CacheOp::h()` tags spaced `1<<20`) was applied
  alone on trans-v2 7f16753 (scratch): 132/132 tests, all difftest suites with salt 96 × 3, core difftest
  seeds 7800-7899 and 7900-7949 × 5000, difftest_g3 8900-8959 × 5000 (0 divergences): no
  regression. It is closer to C's behaviour: C's function addresses lie far from heap addresses,
  so C never shows the systematic `(f, op)` / `(f-16, op+1)` slot aliasing that 16-apart tags
  produced. The loosened keys/dead check lives only in `ops_g4a.rs` (shared harness untouched, no
  other package affected). It is one-way (never re-arms) and gated on differing cache statistics, equal live counts
  and clean DebugChecks. Flake: salt 50000, seeds 9100-9299 × 3000: seed 59286 fails at step 2668 in
  4/12 runs with ASLR and 0/12 with `setarch -R`. `GarbageCollect` returns C 12 vs Rust 11 freed nodes,
  after the cache statistics diverged at step 707 (G4A_CACHETRACE). The GC return value is a dead
  count, but the harness compares it as a strict result outside the divergence rule. Needed: handle
  a GC-count difference like a keys/dead difference. Salt 0, seeds 9100-9299: 600k steps green,
  0 divergences. Core-fixes e00192e (no reclaim of a cached DD_NON_CONSTANT; C NULL-dereferences)
  and c217036 (`Cudd_zddIthVar` tests the level) reviewed. c217036 also changes a *defined* C case
  (index sizeZ-1 at a higher level: C uses lower = ONE, a wrong function); in any such order
  another index hits C's out-of-bounds read, and the difftest skips these cases. Recorded under
  Deviations. The GetCofactors2 dead-count fix is reproduced in C
  (`.temp/scratch-g4a/c/dividef.c`: C DebugCheck "wrong number of dead nodes in ZDD" after
  Divide and DivideF). Recorded.
- 2026-12-13 g5 bdaacda (approx/subset/decomp/split/export/levelq) MERGED. Branch alone: 0 warnings,
  tests green. Fresh salts 9501 and 9502 at scale 3: lockstep_g5 3/3 each. Address filter: three faults seeded
  into the Rust dot exporter (scratch copy): then/else swap on every third node, a mask one hex digit
  too narrow (ID collisions), nodes printed in the neighbouring rank block. All are caught as "filtered dump
  differs" at the default scale. The filter only renames (bijective first-appearance renaming;
  for dot, canonical DFS naming plus sorting only inside node-line runs bounded by the rank lines);
  unreached tokens keep their raw address. "Mask choice invisible" holds only for a wider mask,
  which cannot change structure. Mutation claim reproduced exactly: SP hardlimit inversion is not
  caught at scale 1 and is caught at scale 6 (seed 21 step 1581). With fresh salts at scale 3 it is caught
  in 1 of 2 (salt 9501: DagSize C 405 Rust 393), so hardlimit=1 coverage is thin (worth more
  small-threshold calls). Conflict: PROGRESS only (union, no duplicates). Merged tree: 0
  warnings, 144/144 tests; all difftest suites with salt 9503 × 2 green.
- 2026-12-13 corefix2 5893b33 (`bdd_is_var` returns 0 for complemented handles) MERGED. C applies
  `cuddT`/`cuddE` to an unregularised (misaligned) pointer, which is UB and gives 0 in practice; the old port
  returned 1 for `!x`. `node_accessors` 1/1 against C; merged tree: 0 warnings, 145/145 tests.
- 2026-12-13 g6 7a4e3e3 (dddmp, re-verified after the harness fixes) MERGED. Fixes reviewed: the CNF round
  trip compares only the last root with the stored function, while the others are still compared with C. The shim
  forwards to `add_ite`/`bdd_exist_abstract`. DisplayBinary guard: C is not called where the Rust
  port panics on the replicated `assert(i<4)`. Checked in the other direction too: the one file the guard skipped with salt 2718
  aborts C with that assertion (probe `dispbin`), and C aborts would kill the test process, so
  no abort can go unnoticed. Fresh salts 8128 and 65537 at ×10 (300 seeds each): 8101 / 8086 files
  byte-identical, 6600 / 6357 roots, 6647 / 6581 check verdicts equal to C, 0 guard skips.
  Branch alone: 0 warnings, 165 tests. Conflict: PROGRESS only (union). Merged tree: 0 warnings,
  166/166 tests; all difftest suites with salt 8129 × 2 green.
- 2026-12-13 spec cc30c4d (test-only crates `spec`, `spec-vs-c`) MERGED after corefix2. Only the two
  crates, the workspace member list and the tracked Cargo.lock (two new packages) change. There are no
  build artefacts or symlinks in the branch, and the spec worktree is clean (the stray `cudd-rs/cudd` symlink and the
  untracked Cargo.lock were moved to scratch). Workspace builds with 0 warnings. `cargo test --release -p
  spec-vs-c`: green. `-- --ignored --no-fail-fast`: the 29 strict tests fail as documented; the
  30th ignored entry is `zdd_crash_child`, a child-process helper that passes trivially. `rust_port`
  on the merged tree: Rust failing sets equal C's (bdd 7/7, add 9/9), bdd_util 7 vs 8 (C-only
  `cof_minterm`, a C out-of-bounds read fixed in the port), so there are NO Rust-only failures (`bdd_is_var` is gone with corefix2).
  Follow-up for the spec agent: `bdd_minimize` and `split_set` are reported "not ported" but have been on
  trans-v2 since the g5 merge, so they should be wired into the Rust DdImpl (`zdd_dag_size` waits for g4a,
  `add_restrict` is still unported). Merged tree: 0 warnings, 188/188 tests (31 ignored).
- 2026-12-13 xcpp 8988375 (`cudd::obj`) MERGED on VERIFIER-2's READY verdict
  (`.temp/integrator/verdicts/trans-v2-xcpp.md`: about 3M BDD + 0.75M ADD obj_refcount steps on fresh salts,
  testmulti/testobj against the C++ binaries; four non-blocking notes go to the xcpp agent). Light
  check: conflicts in PROGRESS (union) and `cudd/src/lib.rs` (`pub mod dddmp;` + `pub mod obj;`).
  Merged tree: 0 warnings, 203/203 tests (31 ignored); smoke `obj_refcount` salt 50611 × 50: 12/12.
- 2026-12-13 spec2 acb815e (spec-vs-c Rust adapters for approx, SplitSet, bddMinimize; REPORT update)
  MERGED. Only spec-vs-c and spec/REPORT.md change; the gate gets stricter (the `bdd_is_var` exemption is
  removed, `rust_vs_c_approx` and the pinned UNPORTED = [add_restrict] are added). Merged tree: 0 warnings,
  205/205 tests (31 ignored). `rust_port` 5/5 with fresh `SPEC_SEED=91357` and with
  `SPEC_SEED=424243 SPEC_CASES=200`: the Rust failing sets equal C's in approx, bdd and add; bdd_util
  differs only by C-only `cof_minterm`. No Rust-only failures.
- 2026-12-13 g4a 97fa3ef (ZDD algebra, re-verified after the review fixes) MERGED before perf. be74c7a:
  `Cudd_zddIthVar` follows C where C is defined (index sizeZ-1 at a higher level: C defect kept and
  compared by the difftest); only C's out-of-bounds `univ` read is guarded and skipped. The GC return value is now
  `ZRes::Freed`: soft only once the cache statistics differ and both DebugChecks pass. Every other result
  (ZDD/BDD truth tables, DagSize, printed text, scalars) is still compared strictly, and live counts
  (BDD and ZDD), sizes and the ZDD order are checked at every step, so the rule cannot hide a wrong
  result or a leak. Seed 59286 (salt 50000) with ASLR: 20/20 pass (it failed 4/12 before). Fresh
  salts 70707 and 81818: 300 seeds × 3000 = 900k steps each, 0 failures; soft divergences in 2 and 1
  seeds. The cache tag spacing core-fix (f4c5fa5) now reaches every package. Merged tree: 0 warnings, 216/216
  tests (31 ignored); all difftest and support-difftest suites with salt 70708 × 2 green; core
  difftest seeds 7950-8049 and difftest_g3 9000-9059 × 3000 identical to C.
- 2026-12-13 perf 1125c25 (cudd-bench; handle = `index << 4 | complement`, 32-bit computed-table keys,
  2^28-node arena cap, hot-path work) MERGED after g4a. No `unsafe` (`#![forbid(unsafe_code)]` kept).
  `ptr()` values are unchanged (it now *is* the handle), so all hashing is as before. Raw-bit handle
  uses outside `cudd_int.rs` were audited: dddmp's bit-0 visited marks, the dddmp node-index
  encoding in `next` and `ddFindSupport`'s index stack (read back through `.0`) are layout-independent; the ZDD code
  (g4a) has none. `cache_misses_i` stays in step with the f64 counter (debug_assert, exercised by all
  runs with debug assertions). The perf agent's gate (`.temp/scratch-perf/verify.sh`, copied to
  `.temp/integrator/perfgate/` so it runs on my trial tree): merged on pre-g4a trans-v2, VERIFY OK
  (difftest 300/300 + 200/200 with GC pressure, difftest_g3 200/200, bench fingerprint of 26
  workloads including the soft counters identical to the pre-perf baseline, so perf is behaviour-neutral). On
  trans-v2 with g4a the fingerprint differs only in cache hits/reclaims and one workload's dead count
  (g4a's tag spacing; all results equal). Merged tree: 0 warnings, 217/217 tests (31 ignored) incl.
  testcudd golden; spec `rust_port` 5/5 (SPEC_SEED=70911, 120 cases); dddmp ×10 salt 70910: 8120 files
  byte-identical; all difftest + support-difftest suites at salt 70909 × 3 green except
  `lockstep_g1b_small_tables` / `lockstep_g5_16_vars_small_tables`. Those two are an existing harness flake, not
  caused by perf: they fail 3/5 and 3/5 (and 3/5, 5/5 before g4a) at that salt without perf too. Rust's counters are the same
  in every run (keys 57468, dead 25); C's vary (57466/23, 57469/26, 57468) even with ASLR off, so it is
  C's address-keyed cache. The g1b/g5 harnesses compare keys/dead strictly and need the soft rule
  that g3/g4a have. queens:10 spot check (9 alternating runs, load ~20): Rust/C 0.85 median, 0.84
  best (RESULTS.md: 0.84). 0ab27aa is broken on its own (fixed by 285b3db); two merge
  commits lack the trailer; history left as is.
- 2026-12-13 g1a-r 6d01e4c (`Cudd_addRestrict`, `cuddAddRestrictRecur`, CacheOp `AddRestrict`) and spec2
  d0a97e7 (add_restrict and Rust ZDD adapters; UNPORTED empty; rust_port gate over all 272 items)
  MERGED together, so the `rust_unported_list_is_current` gate stays green. The recursion matches C line by line.
  Exact difftest mode clears the computed table on both sides before each Restrict (a miss builds the
  OR of c's cofactors as a temporary, so keys/dead depend on hits, which depend on C's addresses). That
  is acceptable: values and DagSize are always exact, and `lockstep_g1a_add_live_counters` runs without
  clearing and compares live counts. Salt 71002 × 3: lockstep_g1a 10/10, 4495 exact + 2875
  live Restrict calls identical to C, 0 live divergences. Merged tree: 0 warnings, 221/221 tests (31
  ignored); rust_port 7/7 at the default seed and at SPEC_SEED=71001/120 cases. Documented Rust-only
  gap `zdd_vars_from_bdd_vars` (G4b shuffle stub) must be removed in the g4b merge.
- 2026-12-13 a9d18f8 (integrator): `dddmp_testdddmp` no longer depends on the checkout path. As in
  the C scripts (`dest=.`), the scripts run from `CARGO_TARGET_TMPDIR/dddmp_cwd` with the short relative
  names `WHERE.d` (a copy of src_c/dddmp/exp) and `DEST<n>.d`; the 79-character line check is
  unchanged. 7/7 with a normal target dir and with a 117-character one.
- 2026-12-13 g7tests 959e818 (ctests: testcudd, testextra) MERGED. Core changes are visibility only
  (`cudd_cache_profile`, `cudd_heap_profile`, `cudd_unique_inter`, `cudd_destroy_subtables` pub, as
  cuddInt.h) plus a `#[doc(hidden)]` `testcudd_clear_cache_data` (testcudd's `-c` loop). Conflicts:
  table.rs (perf's `cudd_unique_inter` body kept, made pub with g7tests' doc), Cargo.toml (members
  bench + ctests), PROGRESS (union). Golden: testcudd 319/319, testextra 31/31 (Rust and C
  binaries; the filter emulates the test script's sed + `diff -b` and has a self-test that detects a planted
  difference). My option-set check on the merged tree (with perf): `-a 0,2..17 -k`, `-c`, `-C`, `-g 5`, `-a 6
  -n 6 -C -k`, `-a 5 -x 128 -S 8 -v 1 -n 7 -k` identical to C. With `-p 1`/`-p 2` (9 sets, 91-381
  lines) the only differences are address- or environment-dependent (soft cache statistics, "Average
  distance", RSS/page faults, argv[0]), which are exactly what the golden filter strips. Merged tree: 0
  warnings, 228/228 tests (31 ignored).
- 2026-12-13 xcpp2 efdbabb (obj: G4a/G5 wrappers, testobj 602/602, RefCell fixes) MERGED. Branched before
  perf; its changes have no raw-handle uses (obj's ordering operators are semantic `leq`, as in C++).
  Conflict: PROGRESS (union). `obj_refcount` with salt 72001 × 200: 20/20 (incl. the callback-panic and
  re-entrancy tests); testobj: 426 of 602 filtered reference lines in the main run + the 176 pending ones
  (testZdd2) in a fresh manager; testmulti 1/1. `Cudd_SplitSet`'s reference leak (53/2000 libcudd calls)
  is in the G5 "C quirks kept" list. Integrator follow-up in the same push: `Add::restrict`
  (`ADD::Restrict`, now that g1a-r is in) plus `add_restrict_agrees_on_care_set` (300 cases, result
  equals f on the care set, references balanced); removed from DESIGN_OBJ "Pending". Merged tree: 0 warnings,
  238/238 tests (31 ignored).
- 2026-12-13 docs 6a84364 (documentation, 9 examples, 26 doc-tests, publish metadata, LICENSE and the
  `cudd/LICENSE` symlink, README rewrite) MERGED after xcpp2. Every change to library and difftest `.rs` files
  is a comment or doc attribute (checked: no other changed lines). Conflicts: README (kept xcpp2's RefCell/callback
  text, as asked), PROGRESS (union); obj/zdd.rs and DESIGN_OBJ.md merged cleanly, "Pending" is xcpp2's
  (without `ADD::Restrict`). `cargo doc --workspace --no-deps`: 0 warnings. All 9 examples run (exit 0,
  sensible output: 8 queens 92 solutions, adder equivalence and counterexample, sifting 2047 -> 21 nodes).
  Doc-tests 26/26. Merged tree: 0 warnings, 263/263 tests (31 ignored).
- 2026-12-13 capi e058b97 (crate `cudd-capi`: C-ABI library exporting the cudd.h functions) MERGED.
  `unsafe` audit: the only changed files that contain `unsafe` are under `capi/`; `cudd` keeps
  `#![forbid(unsafe_code)]`; capi denies `unsafe_op_in_unsafe_fn`. Core-fix 2c2dc6d `DdNode::from_raw`
  (new file raw_handle.rs) is safe: it relies only on bit 0 = complement, which holds under perf's
  `index << 4` layout; a bad value gives a bad handle (panic or stale-pointer behaviour), never UB.
  The naked x86-64 `Cudd_LdblCountMinterm` (`#[unsafe(naked)]` + `naked_asm!`, stable since 1.88)
  builds on stable rustc 1.94.1 without feature flags. Reviewed: SysV argument registers kept,
  buffer pointer in rcx, `sub rsp, 24` realigns to 16, `fld tbyte` returns in st(0). Gates (outputs in
  `.temp/integrator/capi_out/`): `run_diff.sh`: t_add, t_bdd, t_extra, t_misc, t_reorder, t_zdd identical
  to C; t_zddreord differs (Rust ZDD sifting is the G4b stub: order stays identity). `run_upstream.sh`: testextra
  C/Rust vs golden 31/31, testmulti identical, testobj without testZdd2 identical (337 lines); the full
  testobj aborts on the Rust side (`Invalid argument` from the unported `Cudd_zddShuffleHeap`, G4b) and C's
  own testobj differs from test.out by an upstream newline quirk (3 lines). capi tests 2/2. Merged
  tree: 0 warnings, 265/265 tests (31 ignored).
- 2026-12-13 g4b 4ee7311 (ZDD reordering) MERGED (daad4fe), plus integrator follow-ups 3d20847 and
  39883ef. No new `unsafe` outside difftest FFI. Generator restrictions reviewed against the C source
  and the agent's probes, which I rebuilt and re-ran myself: RANDOM_PIVOT's `x` lacks `+ lower`
  (cuddZddReord.c:735); SymmSiftConv's later passes read stale `var[]` entries past `classes` without
  the range test; ZDD reordering never calls `Mtr_ReorderGroups` (only zddFixTree at alignment);
  `Cudd_zddShuffleHeap` ignores the tree; `Mtr_MakeGroup` accepts a partial overlap (probe_mtr:
  `(0(0(0,2)4)(3,5)7)`); `Cudd_zddIthVar` computes `lower` before its retry loop (probe_ithvar:
  DebugCheck errors, then SIGSEGV); the cover ops need paired levels (`level >> 1` in
  cuddZddGetCofactors3; probe_cover: illegal children). ZDD LINEAR changes the families in C
  (probe_lin: 200/200, LINEAR_CONVERGE 50/50); the port matches C. The restrictions apply to both
  sides and only to regimes where C misbehaves. Kept C quirk: the memused wrap is checked against
  zddReorderPostprocess (`unsigned int` `slots - oldslots`, times 8, about 34 GB per shrink, so about
  206 GB after 6). The port uses wrapping_sub then `as usize`, which is the same.
  Fresh lockstep runs on a frozen release binary with checks on:
  - seeds 731101-731900 × 400 steps at 25 %, and 742001-742200 × 1000 steps at 50 %;
  - 0 failures, about 179k reorder ops, 2.9M ZDD comparisons.
  Mutation check (env-gated, wt-g4bx): `limit_size` not updated after a group move in
  zddGroupSiftingDown. Caught in 3 of the first 18 seeds.
  - Spec `rust_port`: 7/7 at SPEC_SEED 731731/200 and 88001/400. The remaining documented differences
    are all C-only (cof_minterm, zdd_divide, zdd_divide_f).
  - capi `run_diff.sh`: 7/7 identical, t_zddreord included (47 lines).
  - capi `run_upstream.sh`: testobj now gets past testZdd2, then segfaults in testBdd5.
    - Cause: a shim bug. `Cudd_DumpDot` (generated) reads `names_in(inames, Cudd_ReadSize)`, i.e. 14
      entries, but testBdd5 passes 4 names. C reads only the names of support variables.
    - The 3 capi stubs (zddShuffleHeap, zddSymmProfile, MakeZddTreeNode) can now be real calls.
    - Both are capi follow-ups.
  - Integration fix: obj_testobj failed on the merged tree. G4b makes `zddVarsFromBddVars(2)` succeed,
    while the test still expected the old InvalidArg path.
    - 3d20847 removes the PENDING range, so testobj now compares 602/602 lines in sequence.
    - It also adds the 3 pending obj wrappers `make_zdd_tree_node`, `zdd_shuffle_heap` and
      `zdd_symm_profile`, with the test `obj_refcount::zdd_shuffle_group_and_symm_profile`.
  - 39883ef: rustdoc had 7 private-link warnings (3 from G4b, 4 from capi), now 0.
  - Merged tree: 0 warnings, 283/283 tests (31 ignored).
- 2026-12-13 flakefix 4cf7c2c HELD. At salt 74001 with scale 3,
  `lockstep_g5_16_vars_small_tables` fails nondeterministically: 1 of 3 runs, then 1 of 7.
  - The failure is at seed 74001106, step 2265 (NewVar), at the first divergence. C has 18 GCs,
    Rust 17.
  - `keys - dead` is 26566 in C and 26612 in Rust, while `Cudd_CheckZeroRef` (nodes with ref > 0)
    is 26563 on both sides.
  - Cause: `keys - dead` also counts nodes left at ref 0 by `cuddDeref` that were never counted
    dead. A GC removes them, so after GC timing differs the measure is not live.
  - Fix: use `Cudd_CheckZeroRef` (or `check_zero_ref`) as the live measure. It is exact, does not
    depend on GC timing, and still catches a leaked ref as +1. The probe patch is in
    `.temp/integrator/runs/ff_probe_checkzeroref.patch`.
- 2026-12-13 ergo e9d48db (obj conveniences) MERGED (537839f).
  - The faithful layer changes only additively:
    - `DdManager::new`, `Default` and `with_vars`;
    - `dddmp_cudd_dd_array_load_counting`, whose only change from the faithful loader is
      `*unref_terminals += 1` at the binary TERMINAL code. `dddmp_cudd_dd_array_load` delegates
      to it with a dummy counter, so the faithful loader behaves byte for byte as before.
  - Dddmp difftest at salt 75003, scale 10: 300 seeds, 8030 files byte-identical, 0 DisplayBinary
    skips. testdddmp 7/7.
  - The four C bugs were checked against the C source:
    - dddmpLoad.c:966 binary TERMINAL without `Cudd_Ref`, and the final deref loop at :1168;
    - the ADD load's `Cudd_Ref`/`addIte`/`RecursiveDeref` of the projection node;
    - `RestoreInUniqueRecurBdd`/`Add` setting a constant's `next = NULL`;
    - `Cudd_zddDiffConst` cache revival.
    They are now in the C-defect lists under Deviations: G6 (store/load) and G4a (DiffConst).
  - No `unsafe`.
  - Gates:
    - `obj_ergo` 16/16 at salt 75003 ×10;
    - `cargo doc` 0 warnings;
    - all 9 examples exit 0;
    - merged tree: 0 warnings, 311/311 tests (31 ignored, doc-tests included).
- 2026-12-13 core-fix e6a6db0 (integrator, requested by the manager from the SAN audit): `st_strhash`
  takes `val.unsigned_abs() % modulus`, so a string hashing to INT_MIN (C: UB, negative bin index)
  no longer panics. The result equals C's for every other value. Unit test with the crafted key
  `"dOhCPJ"` (checked in C: accumulator `INT_MIN`, C's bin `-2` for modulus 11). Documented
  under Deviations/P0-support.
- 2026-12-13 san 7b33b9e (verif-san/ scripts + REPORT.md, one PROGRESS log line) MERGED (a655fdc).
  No library changes. `verif-san/` is not a workspace member and has no build.rs, so nothing in
  it runs under `cargo test`. Merged tree with e6a6db0: 0 warnings, 312/312 tests (31 ignored).
- 2026-12-13 capi2 8c6bd96 MERGED (035b368).
  - The last 3 stubs (`Cudd_zddShuffleHeap`, `Cudd_zddSymmProfile`, `Cudd_MakeZddTreeNode`) are
    now real calls.
  - Dump/print wrappers read only `inames[i]` for the indices of reachable nodes (`used_indices`
    + `names_in_used`), as C does. Before this, they read `Cudd_ReadSize` entries: an out-of-bounds
    read inside the shim's own `unsafe`, which segfaulted testobj at testBdd5.
  - Reviewed: no other `unsafe` change.
  - `run_diff.sh`: 7/7 identical to C, t_misc 414 and t_zddreord 100 lines included.
  - `run_upstream.sh`:
    - testobj: C and Rust identical (603 lines);
    - testextra and testmulti match the golden files;
    - testobj_noz2: 337 lines identical.
  - Full workspace at salt 76021 (the agent hadn't run it): 311 passed. One failure, in the G4b
    test `zdd_reorder_shrinks_subtables`: at salts 76021 and 76041 none of its four seeds shrank a
    subtable (C and Rust agree, `freed == 0`). Fixed in 00ebe23, which tries up to 8 rounds of
    seeds.
- 2026-12-13 nanotrav 12f3d5f MERGED (971d662). As asked, the merge also:
  - removed the empty `nanotrav/src/pending.rs` and `mod pending;`;
  - untracked the committed `nanotrav/__pycache__/golden.cpython-312.pyc` (`git rm --cached`;
    `__pycache__/` added to .gitignore).
  `#![forbid(unsafe_code)]`. Golden: `golden.py` 13/13 (own release build). Stage-1 harness
  (copy with its paths moved to `.temp/integrator/nanotrav/`) 486/486 identical. PROGRESS audit:
  - Every merge reachable from trans-v2 (64) was checked for lines dropped from either side
    (`.temp/integrator/audit/loss2.py`).
  - The only trans-v2 content lost is the 18 lines of G4a core-fix and cache bullets. They were
    dropped by the g7tests agent's own merge 959e818 (merging trans-v2 350e7ae), which I then
    merged as 3dedfcb without noticing.
  - The nanotrav merge restores all 18 (4/4 `core-fix (G4a)` bullets present).
  - No other merge dropped lines kept by both sides.
  - The nanotrav doc comment had 1 rustdoc warning; fixed in 176beb2.
- 2026-12-13 mut 5d49889 MERGED (07cd014).
  - `verif/` (report, harness, data, minus_reorder.c) and `cudd/tests/oracle_mutation_gaps.rs`;
    the new test passes 5/5.
  - Its three C defects were checked:
    - `verif/minus_reorder.c` segfaults against libcudd;
    - cuddGenCof.c:503 releases `vect[dd->invperm[j]]`;
    - cuddCompose.c `cuddAddPermuteRecur` returns NULL without releasing T and E.
    They are listed under Deviations, "VERIF-2 mutation study: C defects kept".
  - Merged tree (capi2 + nanotrav + mut, salt 76041): 0 warnings, rustdoc 0 warnings, 322 passed.
    The one failure is the shrink-test salt issue above (passes after 00ebe23).
- 2026-12-13 g1a-flake 6b666f4 MERGED (91c8bd3).
  - With salts 77001/77002/77003 at scale 3, the NonSim test passes:
    - per salt, about 1300 deterministic and about 490 cache-dependent (conflict) calls;
    - `conflict_mismatches` 0 throughout, so C and Rust agreed even on conflict calls.
  - The whole `lockstep_g1a` passes 10/10 at salt 77011.
  - Mutation check, env-gated in wt-g4bx: key1/key0 swapped in the `topk == top` branch of
    `cudd_add_non_sim_compose_recur`. Caught at the first seed: C, Rust and the model differ.
  - Limitation: on conflict calls (about 27 %) Rust is checked only for NULL status and
    DebugCheck, not against the model. A port bug can hide there only if it shows on no
    deterministic call.
  - Merged tree at salt 78011: 0 warnings, 323/323 tests (31 ignored).
- 2026-12-13 g3fix 5e4a7df HELD.
  - Gates pass:
    - salt 78001 ×5: lockstep_g3 and readers_g3;
    - `difftest_g3`: seeds 780001-780400 × 3000 steps, all ok;
    - `oracle_g3_reorder` and `oracle_mutation_gaps` 5/5 on the merged tree;
    - workspace 324/324 at salt 78021.
  - One path changes behaviour where C does not crash.
    - When `cuddAddNegateRecur` inside `Cudd_addMinus` (f == 0) fails without a reordering
      (`checkWhetherToGiveUp`: time limit or termination callback, or a failing
      `cuddUniqueInter`), C reads the NULL as "not terminal" and keeps recursing in the same
      order.
    - The `checkWhetherToGiveUp` in `cuddAddApplyRecur` is sampled (`cacheMisses & CUDD_CHECK_MASK`),
      so C can finish with a correct result and the error code set. The port now returns NULL.
  - Suggested narrowing: `Failed` only when `self.reordered == 1`; otherwise `NotTerminal`, as in
    C. `cudd_unique_const` failures can stay `Failed`: with two constants C goes on to read
    `cuddT` of a constant and crashes.
- 2026-12-13 flakefix 537f27d (resubmitted) MERGED (428e9f4). The live measure is now
  `Cudd_CheckZeroRef` plus size and order.
  - g1b and g5 lockstep at scale 3: 8/8 runs green (salt 74001 ×5, 79101 ×2, 79102).
  - Leak injection: I injected a ref leak (env-gated, the missing `cuddDeref(res2)` in
    `cuddCProjectionRecur`). It is caught in 3 of 5 g1b tests, both before divergence
    (CheckZeroRef 282 vs 285) and after it ("live state differs after cache divergence",
    434 vs 436).
  - Workspace at salt 79111: 323/323.
  - A first leak injection into clipping AND went unnoticed. That is not a flakefix issue:
    clipping is only checked semantically (`clipping_semantic`), never in lockstep, so its
    reference counts are not compared.
- 2026-12-13 g3fix 93c7030 (resubmitted, narrowed) HELD, for the new test only.
  - The library change is right. A failed negation in Minus is a failure only after a
    reordering or for a constant G; otherwise C's continuation is kept.
  - I confirmed the new C defect: cuddTable.c increments `keys`/`constants.keys` before
    `cuddAllocNode`.
  - `minus_termination_g3` passes at salts 79001/79002 ×3 (about 450 cases each). It fails
    deterministically at salt 79003 ×50, case 1509 (slots 8, F random):
    - the callback is never reached, and result, error code and DebugCheck are equal;
    - only `slots`/`minDead` differ: C 672, Rust 688.
  - The same Rust result comes from trans-v2's add_apply.rs, so this is not caused by the fix.
  - Cause: cache hits C 42 vs Rust 45 (same 857 look-ups). This is the known address-dependent
    cache, and the test compares hard counters strictly whenever no give-up point was reached.
  - Needed: apply the soft rule (`check_counters_soft` or equivalent) when the cache statistics
    differ.
- 2026-12-13 verif 9c90bae (VERIF-1) MERGED (c6f272e).
  - The non-Kani changes are `#[cfg(kani)]`-gated (`verif_kani` module, `DD_MEM_CHUNK`) plus a
    check-cfg lint entry.
  - `verif/` has its own `[workspace]` and is not a member. A workspace build creates nothing
    in `verif/`. Its auto-discovered target is only `src/lib.rs`, so the mut files (`data/`,
    `harness/`, `MUTATION_REPORT.md`, `minus_reorder.c`) are not picked up; no file names
    collide.
  - A standalone `cargo check` in verif/ succeeds. That creates an untracked
    `verif/Cargo.lock`, which is not committed.
  - `verif_c_defects` 3/3.
  - Workspace at salt 79121: 326/326.
  - rustdoc had 2 warnings, from g1a-flake (private `NonSimModel` links; my miss at that
    merge). I fixed them in the commit after the merge; rustdoc is at 0.
- 2026-12-13 g1b-flake 6519357 MERGED (d90c060).
  - lockstep_g1b at scale 3 passes 6/6 for each of 79201, 79202, 79203 and 271828 ×3.
    `min_hamming_dist_model` covers both paths: per run about 3530 exact and 65-80 set calls, a
    few of the set calls with C != Rust (both in the model's set).
  - Constant pinning cannot hide a leak, because it is symmetric:
    - a leaked ref on a constant leaves it alive after `unpin` on one side only. Strict
      counters (dead) catch it, and after a cache divergence CheckZeroRef does.
    - Injected: an extra `cuddRef` of the stored constant in `cuddMinHammingDistRecur`
      (env-gated). Caught in 3 of 6 tests, e.g. "CheckZeroRef C 223 Rust 224" with equal cache
      statistics and "167 vs 169" after divergence.
  - Workspace at salt 79211: 327/327.
  - 2 rustdoc private-link warnings fixed in the commit after the merge.
- 2026-12-13 g3fix 2b7788e (third submission) MERGED (a7fd7a3).
  - The new `check_counters_soft_states` is the captured-state form of `check_counters_soft`.
    NULL status, values, DagSize, error code, callback count and DebugCheck stay strict.
  - `minus_termination_g3` passes at every salt I tried:

    | Salt | Scale | Cases | Soft rule | C segfaults (Rust NULL) |
    |---|---|---|---|---|
    | 79003 | ×50 | 7473 | 1 (case 1509) | 27 |
    | 79301 | ×50 | 7481 | 0 | 19 |
    | 79302 | ×20 | 2992 | 1 | 8 |

    In the segfault cases, all with cuddUniqueConst's key count off by one.
  - lockstep_g3 and readers_g3 pass at salt 79311 ×5.
  - `difftest_g3` seeds 793001-793200 × 3000 steps: 200/200 ok.
  - `oracle_g3_reorder` and `oracle_mutation_gaps` 5/5 on the merged tree.
  - Workspace at salt 79321: 0 warnings, rustdoc 0, 329/329.
- 2026-12-13 perf2 4f2a99a MERGED (7f44416).
  - No `unsafe` under `cudd/`. The new `unsafe` blocks are only C FFI, in `bench/src/mgr.rs` and
    `difftest/tests/window_conv_mult.rs`.
  - G2 fix 5b9fde0 checked against cuddWindow.c. C re-runs ddWindow3/ddWindow4 after the conv
    variants only under `#ifdef DD_DEBUG`.
  - `window_conv_mult` fails on 0c38921 (before the fix) and passes after it.
  - reord-win3-conv:11 and reord-win4-conv:11: slots and the other hard counters equal C's.
  - Bench counter fingerprint, 52 workloads: identical at 5b9fde0, 4f2a99a and the merged tree.
  - Agent's gate (verify.sh) on the trial merge with salt 80417: VERIFY OK.
    - difftest 300/300, GC pressure 200/200, g3 200/200.
    - g4a/g4b pass at the default salt and at 80417.
  - reorder_g2 17/17, reorder_g4b 4/4 and window_conv_mult 1/1 at salt 80419, with overflow
    checks on.
  - spec `rust_port` 7/7 at SPEC_SEED=80420, 200 cases.
  - capi run_diff 7/7 identical.
  - Timing spot check (min of 5, machine load about 5):

    | Workload | Rust/C | RESULTS.md |
    |---|---|---|
    | queens:10 | 0.73 | – |
    | reord-sift-conv:12 | 1.03 | 0.98 |
    | reord-exact:6 | 1.02 | 1.09 |

  - Workspace at salt 80418: 0 warnings, rustdoc 0, 330/330 (31 ignored).
- 2026-12-14 gaps 37d81d9 MERGED (08e76c6), plus the integration fix cd6ac49.
  - Semantic conflict with g3fix. `minus_termination_g3` (merged after gaps' last sync at 94704fb)
    builds `Counters` from the C child's state line and did not compile. cd6ac49 carries
    `memory_in_use_wo_cache` through that line, so the counter is compared as hard there too.
    It passes at salts 79003 and 81006 ×20, and in the workspace.
  - `fault.rs` is compiled only under `cfg(any(test, feature = "fault-injection"))`.
    `cargo tree -e normal,build` shows no `fault-injection` for any package, or for the workspace.
    The perf bench fingerprint (52 workloads) is identical to perf2's.
  - No `unsafe` under `cudd/`.
  - fault_shim.c is built against the config.h of the C build tree. That tree's libcudd.a is
    byte-identical to the linked cinstall copy, so `sizeof(DdCache)` matches.
  - Leak mutant: `cuddBddAndRecur` skips the deref of `t` when `e` fails. `fault_injection` catches
    it (2 tests fail). Every other difftest suite passes, so this was a real gap.
  - Agent's gate (verify.sh) at salt 81005: VERIFY OK.
    - difftest 300/300, GC pressure 200/200, g3 200/200; g4a/g4b at the default salt and at 81005.
    - Fingerprint identical.
  - In release with overflow checks, at salt 81003, all pass: fault_injection 3/3, lockstep_g1b 6/6,
    print_info, add_inf_leaves, destroy_subtables, reorder_g2 17/17 and reorder_g4b 4/4.
  - spec `rust_port` 7/7 at SPEC_SEED=81004. capi run_diff 7/7 identical.
  - Workspace at salt 81002: 0 warnings, rustdoc 0, 345/345 (31 ignored).
- 2026-12-14 panic ef6bbf3 HELD.
  - The new fuzzers fail at fresh salts. In the 82005-82012 sweep:
    - fuzz_api hangs at 82007 (seed#41 step 37).
    - A permZ[sizeZ] panic in cuddZddGetNegVarLevel, on steps marked C-well-defined, at 5 salts.
    - A group.rs:1098 reduce_heap index panic at 82009.
    - A 29 GB infallible allocation abort in the dddmp loader under fuzz_files at 82012.
  - CI mode and all other gates passed. Routed to the PANIC agent for a resubmission.
- 2026-12-14 spec3 3d71063 MERGED (8190c57).
  - Library change: only the b4aa101 DumpBlif core-fix. `plain_id` is used only by the BLIF
    dumps; dot, daVinci, DDcal and dddmp names are unchanged. No `unsafe`.
  - Nothing compares BLIF text byte for byte against the old ids. capi `normalize.py` and difftest
    `norm_blif` rename node tokens structurally. testobj dumps only dot (masked ids). The nanotrav
    golden and stage1 runs dump no BLIF.
  - Results: capi run_diff 7/7 identical, nanotrav golden 13/13, stage1 486/486; spec categories at
    SPEC_SEED=83005: rust_port 12/12, order, mgr, dddmp, io and extra all pass.
  - The 29 newly ignored tests are spec3's strict C-deviation tests (order 11, dddmp 7, extra 6,
    mgr 3, io 2).
  - verify.sh at salt 83001: VERIFY OK, fingerprint identical. spec `rust_port` at SPEC_SEED=83004:
    12/12.
  - Release with overflow checks, at salt 83003: lockstep_g5, reorder_g2 and reorder_g4b pass.
  - Workspace at salt 83002: 0 warnings, rustdoc 0, 359/359 (60 ignored).
- 2026-12-14 defects ffa0eee MERGED (2a58e8f).
  - No library changes. The diff stat shows only C_DEFECTS.md, c_defects/ (112 reproducers +
    run_all.sh), journal/defects.md and PROGRESS.md.
  - `c_defects/run_all.sh` with CD_OUT in my scratch area: 111 passed, 0 failed, 1 skipped. The
    merged c_defects/ is identical to the copy I ran.
  - run_all.sh writes only under CD_OUT. Each reproducer runs with its cwd set to its own CD_OUT
    subdirectory and uses relative file names only (dumps, valgrind logs, cmp.sh). Nothing was
    written to the default scratch-defects dir.
  - `cargo build --workspace --all-targets` and `cargo doc --workspace --no-deps`: 0 warnings.
- 2026-12-14 stacked set MERGED: audit e2f9183 (80af1ed), audit2 e0c533a (edf68a8), auditr
  27b5125 (e790a5f) + c857c58 (e244f1a), synth 91e253d (ff1661d), deduct 128613b (86fd0e6).
  - Gated as one stacked trial in one worktree.
  - The first run gave stale binaries: two worktrees shared one CARGO_TARGET_DIR, and cargo
    treated the other worktree's build as fresh. The re-run is a forced clean rebuild.
  - Results:
    - verify.sh at salt 85001: OK (difftest 300/300, GC pressure 200/200, g3 200/200, g4a/g4b,
      fingerprint identical).
    - Workspace at salt 85002: 0 warnings, rustdoc 0, 381/381 (60 ignored).
    - Release with overflow checks at salt 85003: audit_core 10/10, audit2_algo 4/4,
      audit_reorder 7/7, fault_injection, lockstep_g1b, lockstep_g5, reorder_g2,
      reorder_g4b and window_conv_mult all pass.
    - audit2_algo at salts 0 and 85005: pass. audit_reorder at 0, 85002, 85006 and 85007: 7/7.
    - spec `rust_port` 12/12 at SPEC_SEED=85004. capi run_diff 7/7 identical.
    - deduct: verif-deduct is not a workspace member. `check_sync.py --selftest` on the merged
      tree: all copies in sync, 0 of 2593 mutations undetected. Verus: 183 verified, 0 errors.
  - Reviews:
    - run_hooks: audit's b7bfb69 and stress's e56faad are semantically identical. Audit's is
      kept; two independent methods (V-stress hook fuzzing and V-audit lockstep) found the bug.
    - 046df70 matches C (the NULL insert is a miss on lookup on both sides).
    - 7f1ae3d matches C: on 64-bit, MTR_MAXHIGH is 0x7FFFFFFF and the comparison is unsigned.
    - 9e50f77: confirmed with objdump of the reference libcudd.a. ddWindowConv2 has no recursion;
      it runs `nwin = high - low; MMalloc(nwin*4)`.
    - 393fb74 matches `fscanf("%d %d %s")`.
    - synth changes only comments in cudd/src.
- 2026-12-14 stack 2 MERGED: stress 874aba1, g1b-assert 055b322, auditz 9a82abc, audit7
  a5adbe8, audit6 aa9d2d5, cov 3fa45be, audit5 95bdf0f, auditn 7a86709, deduct 5d8243c, auditc2
  c144291 and spec4 9edf869, in queue order with one merge commit each. **panic 74c0ec6 dropped.**
  - Resolutions:
    - stress drops its duplicate run_hooks (e56faad), and auditz drops its duplicate
      cudd_run_hooks (4baf3f1), in favour of trans-v2's b7bfb69. auditz keeps trans-v2's
      reorder.rs, table.rs and zdd_reord.rs.
    - audit7: mtr/group.rs keeps auditr's 393fb74. The auto-merge also kept audit7's identical
      `c_isspace` and NUL cut, which is a duplicate fn (E0428); those are dropped.
    - cov: obj_cov `manager_matrix_readers_match_the_c_style_calls` pinned the C++
      Cudd::Read/Harwell reference leak that audit6's core-fix a771db5 removes. The test now
      expects 0 leaked refs (assert_clean).
  - panic dropped: its obj Err contract breaks obj_audit6 `cross_manager_operands_panic_everywhere`
    and 3 obj_cov `*_match_the_c_style_calls` tests. Panic and usable now form one job,
    obj-contract (USABLE). Also, a compose.rs `set_var_map` resolution to audit2's 08ac7a0 made
    fuzz_c_style_api abort with a 16 GB allocation, because `collect` pre-allocates n entries; the
    re-merge should keep panic's version, which slices x[..n] first.
  - Gate (wt-next, single target dir; run on 2918063, then obj_cov re-run on the final head):
    - verify at salt 86001: difftest 300/300, GC pressure 200/200, g3 200/200, g4a/g4b default and
      salt, fingerprint identical (52 workloads). cudd and difftest release tests pass at the
      default salt and 86001.
    - Workspace at salt 86002: build 0 warnings, rustdoc 0. 530 passed; 2 failed, both explained:
      - obj_cov: fixed above. On the final head: 23/23, build 0 warnings.
      - stress_limits `termination_callback`, at salt 86002 only. Workload mixed:10:250:49841 under
        Terminate(1): C terminates at op 221 (cube, e5); Rust does not. Salts 0, 84001, 86001 and
        86010-86012 pass. No stack-2 branch touches the cube code, so this is a pre-existing
        divergence exposed by the new test; routed to STRESS.
    - Release with overflow checks at salt 86003, all pass: stress_timeout, cov_reorder,
      tree_print_guard, audit_core, audit2_algo, audit_reorder, fault_injection, lockstep_g1a,
      lockstep_g1b, lockstep_g5, reorder_g2, reorder_g4b and window_conv_mult.
    - stress_timeout at salts 84001 and 86005: 6/6.
    - spec `rust_port` 12/12 at SPEC_SEED=86004.
    - nanotrav golden 13/13; stage1 486/486 identical.
    - capi run_diff 8/8 identical; run_valgrind.sh 8/8 with no errors.
    - verif-deduct: check_sync --selftest in sync, 0 of 5357 undetected. check_arity: 78
      CacheOp variants, each with one arity.
- 2026-12-14 stack 3 MERGED: analysis cb59012, perf3 7e88e39, meta 67d59bc, defects2 380503c,
  sweep ed74744 and synth 9ab6fd8 (review2), with one merge commit each. **usable 7f76f71
  excluded**: 68 conflict hunks with panic's obj argument checks; it moves to the obj-contract job.
  - Only documentation, bench, test and difftest-harness (g1a/g3/g4a) changes. The only
    conflicts were PROGRESS/journal unions. synth and perf3 auto-merged bench/RESULTS.md.
  - Gate, without synth: build 0, rustdoc 0.
    - verify at salt 87002: difftest 300/300, 200/200, g3 200/200, g4a/g4b, cudd and difftest
      release tests at the default salt and 87002. Fingerprint identical, including perf3's bench
      changes.
    - Workspace at salt 87001: 555 passed, 1 failed (pre-existing, below).
    - capi run_diff 8/8 identical; run_valgrind.sh 8/8 clean.
  - After synth: build 0, rustdoc 0, cudd doctests 38/38.
  - Pre-existing finding, routed to STRESS: stress_autodyn `runners_linear_anneal_genetic` at
    salt 87001 only (salts 0, 87003 and 87004 pass). Linear storm seed 1188962419, g5, step 421,
    NewVar: the filtered dump differs, and the failure is reproducible rather than C
    address-dependent. It reproduces identically on 3f614f3, before stack 3.
- 2026-12-14 stack 4 MERGED: appdiff 1f2cf5c and stress2 275c0eb, one merge commit each, on
  49bcd01.
  - appdiff core-fix 4106efc matches C. cuddExport.c:405/439 (DumpDot) and :783 (DDcal) print
    the index when `inames[i] == NULL`; DDcal's node lines pass NULL to `%s`, which prints
    `(null)`. The only conflict was the PROGRESS union.
  - Gate (with stress2 at 214deff):
    - build 0, rustdoc 0. verify at salt 88002: difftest 300/300, 200/200, g3 200/200, g4a/g4b,
      fingerprint identical.
    - Workspace at salt 88001: 559 passed, 1 failed (below).
    - capi run_diff 8/8 identical; run_valgrind.sh 8/8 clean. nanotrav golden 13/13; stage1
      486/486.
    - stress_limits at 86002 and 88003: 7/7. dump_null_names_appdiff and window_conv_appdiff at
      88004: pass.
  - stress2 275c0eb (adds b342f1f, ops_g5 norm_dot): build 0. Release difftest at salt 0
    passes. stress_autodyn at 87001 (the earlier failure) and 88005: 13/13.
  - Pre-existing, not from this stack:
    - meta_c_classify `countminterm_bdd_pollutes_constants` at salt 88002 (C 0 = Rust 0 hits;
      the test required > 0). Fixed by meta2.
    - nanotrav c_defects_r2_f3 parallel race on a shared cnt_2.blif, failing about 2 in 5 runs.
      Fixed by defects3.
- 2026-12-14 stack 5 MERGED: meta2 2e4857a, defects3 2315f3b, docs2 4c8ec17 and auditb2
  14bfeb0, one merge commit each. **objcontract 9b4e25f held** (panic and usable reconciled).
  - Why held: its fuzz_c_style_api fails at salt 89002. One non-UB step panics at
    cudd_int.rs:558 in add_compose on a garbage node handle (8 hits, 7 tagged UB). It reproduces
    on 9b4e25f alone; routed to PANIC.
  - Full gate with objcontract (stack-only results apply): verify at salt 89003 OK, fingerprint
    identical; capi run_diff and run_valgrind.sh 8/8; nanotrav golden 13/13; stage1 486/486.
  - Gate of the pushed set: build 0, rustdoc 0. Workspace at salt 89004: 576 passed, 0 failed,
    including doctests and the c_defects/meta tests. auditb2_ops at salts 0 and 89005: 3/3
    (2 ignored). meta_c_classify at 88002: 2/2. nanotrav c_defects_r2_f3: 8/8 parallel runs pass.
  - The only conflicts were PROGRESS/journal unions.
- 2026-12-14 stack 6 MERGED: objfix bc29d3e and mut2 1968281, one merge commit each.
  - objfix contains obj-contract 9b4e25f: panic 74c0ec6 and usable 7f76f71, reconciled by USABLE.
    obj Result methods return Err(InvalidArg/DifferentManager); operators panic. compose.rs
    keeps panic's set_var_map.
  - objfix adds a14e119: fuzz_api tags add_compose with a g that is not a 0-1 ADD as C-UB. The
    89002 finding was C UB, not a port bug: Cudd_addCompose documents "g must be a 0-1 ADD", and
    cuddAddIteRecur reads cuddT of a non-0/1 constant g.
  - Integration fixes inside the objfix merge:
    - docs2 doc conflicts (trans-v2 already has docs2) keep obj-contract's Errors text and
      DOCS2's prose and examples: count_minterm DOCS2; times_plus/triangle DOCS2 plus
      obj-contract's sentence; and_limit obj-contract; compose DOCS2 plus obj-contract's
      # Errors.
    - meta_laws and meta_c_classify unwrap the now-fallible `eval`.
    - The cudd/src and obj trees are identical to the stack-5 trial that held objcontract.
  - Gate:
    - build 0, rustdoc 0. verify at salt 90003: difftest 300/300, 200/200, g3 200/200,
      g4a/g4b, fingerprint identical.
    - Workspace at salt 90002: 623 passed, 0 failed, including doctests and fuzzers.
    - fuzz_api, fuzz_obj, fuzz_files and fuzz_blif at salts 89002 and 90004: pass.
      oracle_mut2 4/4 and mut2_lockstep 2/2 at 90005.
    - capi run_diff 8/8 identical; run_valgrind.sh 8/8 clean; nanotrav golden 13/13; stage1
      486/486.

## Work packages

| WP | C files | Status | Owner / notes |
|----|---------|--------|---------------|
| P0-core | cuddInt.h, cudd.h types, cuddInit, cuddTable, cuddRef, cuddCache, cuddCheck, cuddAPI (manager/vars/ref/read/set), cuddBddIte, cuddUtil (core subset), cuddLCache | ported (awaiting integrator) | branch `trans-v2-core` (trans-v2 incl. P0-support merged in); conventions and dated API changes in `cudd/CORE_API.md`. coverage.py: P0-core 256/256. Stubs left to G2/G4 (see Deviations). Integrates support: `StKeyBits for DdNode`, `ApaDdView for DdManager` + `apa_*` wrappers, printing via `util::cfmt`, `util_qsort`, group trees in an `MtrArena` |
| P0-test | oracle helpers, `assert_invariants`, `difftest` crate + FFI + random-op generator | ported (awaiting integrator) | `cudd/tests/common`, `cudd/tests/oracle_bdd_ite.rs`, `difftest/` (lib + `difftest` binary + `tests/lockstep.rs`; ops incl. EstimateCofactor, APA printing, group trees). testcudd.c left to G7 (needs ADD/ZDD/export functions) |
| P0-support | st/, mtr/, epd/, util/ (cpu time, strings), cuddApa | verified (see notes) | Branch `trans-v2-support`. Ported: st.c (all functions), mtrBasic.c + mtrGroup.c (all), epd.c (all but EpdAlloc/EpdFree), util/ (see "P0-support API"), cuddApa.c (all). Gates: zero warnings, `cargo test --workspace` green (~6 s), no `unsafe` in `cudd`; ported testst.c (5/5 ok) and testmtr.c (matches `mtr/test.out` under the `test_mtr.test` filter); `support-difftest` vs libcudd.a all green with committed seeds and with salts 1/2/3/77 at scale 10 (numbers in Log; re-run instructions under "Re-running the differential tests"). Not verifiable against C: `util_cpu_time`/`util_cpu_ctime`/`util_print_cpu_stats`/`getSoftDataLimit` read `/proc` (format checked, values are machine state). `Cudd_ApaCountMinterm`/`PrintMinterm`/`PrintMintermExp`/`PrintDensity` are verified through `ApaDdView` over the C DAG; the `DdManager` impl of `ApaDdView` is pending (P0-core). |
| G1-bdd | cuddBddAbs, cuddAndAbs, cuddCof, cuddCompose, cuddGenCof, cuddSat, cuddLiteral, cuddEssent, cuddClip, cuddPriority, cuddSign, cuddSolve, cuddBddCorr, cuddUtil (rest) | todo | |
| G1a | cuddBddAbs, cuddAndAbs, cuddCof, cuddCompose, cuddGenCof | verified (BDD part + addConstrain); ADD part blocked | 57/73 api_map functions (54 ported + 3 `MarkCache*` replaced by a `HashMap` key). Blocked on G3 (`cuddAddIteRecur`, `cuddAddApplyRecur`, `cuddAddExistAbstractRecur`): `Cudd_addCompose`, `cuddAddComposeRecur`, `Cudd_addPermute`, `cuddAddPermuteRecur`, `Cudd_addSwapVariables`, `Cudd_addVectorCompose`, `cuddAddVectorComposeRecur`, `Cudd_addGeneralVectorCompose`, `cuddAddGeneralVectorComposeRecur`, `Cudd_addNonSimCompose`, `cuddAddNonSimComposeRecur`; on G3 + cuddLiteral (`Cudd_bddLiteralSetIntersection`): `Cudd_addRestrict`, `cuddAddRestrictRecur`; on G5: `Cudd_bddMinimize` (`Cudd_RemapOverApprox`), `Cudd_SubsetCompress` (`Cudd_SubsetShortPaths`, `Cudd_RemapUnderApprox`), `Cudd_SupersetCompress`. Tests: `cudd/tests/oracle_g1a.rs`, `gen_cof::tests`, `difftest/src/ops_g1a.rs`, `difftest/tests/lockstep_g1a.rs` |
| G1b | cuddSat (rest), cuddLiteral, cuddEssent, cuddClip, cuddPriority, cuddSign, cuddSolve, cuddBddCorr, cuddUtil (G1-bdd rows not in P0-core) | verified | Branch `trans-v2-g1b` (merges `trans-v2-core`, `trans-v2-g1a` incl. G3). api_map rows of these 9 C files: **126/134** covered (coverage.py; some cuddUtil rows were ported by P0-core, e.g. `Cudd_EstimateCofactor`). The 8 uncovered rows are C memory/st-callback helpers with no Rust counterpart (tables are `HashMap`s / owned values dropped automatically): `CorrelCompare`, `CorrelHash`, `CorrelCleanUp`, `freePathPair`, `ddEpdFree`, `ddLdblFree`, `bitVectorFree`, `tlcInfoAlloc`. Blocked: none (`Cudd_addXeqy`, `Cudd_addHamming`, `Cudd_bddClosestCube` use G3; `Cudd_PrintSummary` uses the core's `ApaDdView`). Modules: `sat_g1.rs`, `literal.rs`, `essent.rs`, `clip.rs`, `priority.rs`, `sign.rs`, `solve.rs`, `bdd_corr.rs`, `util_g1.rs`. Tests: `cudd/tests/oracle_g1b.rs` (20 tests), `difftest/src/ops_g1b.rs` + `difftest/tests/lockstep_g1b.rs` (5 tests; C shim `difftest/csrc/g1b_shim.c` for the x87 `long double`). testcudd's `Cudd_ShortestPath` (see G3 note) can now use the real call. |
| G1a (update) | cuddCompose ADD part | verified; supersedes the row above | 68/73 api_map functions (65 ported + 3 `MarkCache*` replaced). cuddCompose.c 24/24 (all 11 ADD functions ported after merging G3). Still blocked: `Cudd_addRestrict`, `cuddAddRestrictRecur` (need `Cudd_bddLiteralSetIntersection`; it exists on `trans-v2-g1b`, but merging that branch duplicates core's `estimate_cofactor`/`cudd_estimate_cofactor`/`cudd_unique_lookup` (util.rs vs util_g1.rs), so it waits for the g1b integration); on G5: `Cudd_bddMinimize`, `Cudd_SubsetCompress`, `Cudd_SupersetCompress`. Tests: `cudd/tests/oracle_g1a_add.rs`, `difftest` `run_g1a_add`/`run_non_sim_interacting` |
| G1a (update 2) | cuddGenCof `Cudd_addRestrict` | verified; supersedes both rows above | 73/73 api_map functions: 67 ported by G1a + 3 `MarkCache*` replaced + `Cudd_bddMinimize`/`Cudd_SubsetCompress`/`Cudd_SupersetCompress` ported by G5. `Cudd_addRestrict` and `cuddAddRestrictRecur` ported on `trans-v2-g1a-r` (from trans-v2, which has G1b's `Cudd_bddLiteralSetIntersection`). Tests: `oracle_g1a_add::add_restrict_oracle`, difftest `G1aAddOp::Restrict` |
| G2-reorder | cuddReorder, cuddWindow, cuddSymmetry, cuddGroup, cuddLinear, cuddAnneal, cuddGenetic, cuddExact, cuddLevelQ, cuddInteract | ported (awaiting integrator) | Branch `trans-v2-g2`. coverage.py: G2-reorder 133/142; the 9 missing rows are cuddLevelQ.c (moved to G5 by the manager). Modules `reorder`, `interact`, `group`, `window`, `symmetry`, `linear`, `anneal`, `genetic`, `exact` (all 21 `CUDD_REORDER_*` methods, `Cudd_ShuffleHeap`, auto-dyn, `cuddBddAlignToZdd`, `Cudd_MakeTreeNode`, `Cudd_SymmProfile`, `Cudd_PrintLinear`/`ReadLinear`). Core stubs `Cudd_ReduceHeap`/`cuddTreeSifting`/`cuddInitInteract` replaced; `cuddZddTreeSifting` stays G4's. Gates: `difftest/tests/reorder_g2.rs` (every method vs C: same return, perm, keys, slots, minDead, GC count, peak nodes, ReadNodeCount, truth tables, DagSize, DebugCheck, printouts; auto-dyn per step), `cudd/tests/oracle_g2.rs` (truth tables + CheckKeys/DebugCheck after every reorder, exact = brute-force optimum over all 720 orders, groups contiguous). Deviations and harness restrictions (all C UB) under Deviations/G2-reorder |
| G3-add | cuddAddAbs, cuddAddApply, cuddAddFind, cuddAddInv, cuddAddIte, cuddAddNeg, cuddAddWalsh, cuddMatMult, cuddHarwell, cuddBridge | verified (see notes) | Branch `trans-v2-g3`. coverage.py: G3-add **77/77** (the 4 cuddAPI.c rows `Cudd_addNewVar/NewVarAtLevel/IthVar/Const` were already in P0-core), plus `Cudd_addComputeCube` (cuddUtil.c, in `util_add.rs`). **Also ported from cuddRead.c (G5-approx): `Cudd_addRead`, `Cudd_bddRead`** (`read.rs`, with `CFile`, an `fscanf` emulation over a `BufRead`, shared with `Cudd_addHarwell`); G5 must not port them again. Not ported: none. Gates: zero warnings, `cargo test` green; oracle `cudd/tests/oracle_g3.rs` (12 tests: every operator/function pointwise over all 2^n assignments, canonicity, DebugCheck/CheckKeys/zero refs after each test); difftest vs libcudd.a (`difftest/src/ops_g3.rs`, bin `difftest_g3`, `tests/lockstep_g3.rs`, `tests/readers_g3.rs`); testcudd ADD parts (`cudd/tests/testcudd_g3.rs`) match `r7x8.1.out` line by line. testcudd's `Cudd_ShortestPath` (G1) is replaced by the golden's cube `000000--` built with `Cudd_bddComputeCube`; G7 should switch to the real call once G1 lands. |
| G4-zdd | cuddZddCount, cuddZddFuncs, cuddZddGroup, cuddZddIsop, cuddZddLin, cuddZddMisc, cuddZddPort, cuddZddReord, cuddZddSetop, cuddZddSymm, cuddZddUtil | todo | |
| G4a-zdd-algebra | cuddZddSetop, cuddZddFuncs, cuddZddCount, cuddZddIsop, cuddZddPort, cuddZddMisc, cuddZddUtil, cuddZddGetNodeIVO (cuddTable), ZDD part of cuddAPI (zddVarsFromBddVars, Read/Set/FreeZddTree, addMultiplicityGroups) | ported (all gates below pass; awaiting integrator) | branch `trans-v2-g4a`. coverage.py: the 88 G4-zdd rows outside cuddZddReord/Group/Lin/Symm are all covered (G4-zdd total 92/140; the 48 missing are G4b files). Not ported: the branch of `Cudd_zddVarsFromBddVars` taken when ZDD variables already exist (needs `Cudd_zddShuffleHeap`, G4b): returns 0 with `CUDD_INVALID_ARG`. Tests: `cudd/tests/oracle_g4a.rs` (family-of-sets oracle, ISOP bounds/irredundancy, divisions, port round trip, testextra `testZdd` output = extra.out, print formats, dot structure), `difftest` `ops_g4a` + `tests/zdd_g4a.rs` + `difftest_g4a` binary (numbers in Log) |
| G4b-zdd-reorder | cuddZddReord, cuddZddGroup, cuddZddLin, cuddZddSymm; existing-ZDD-variables branch of Cudd_zddVarsFromBddVars | ported (all gates below pass; awaiting integrator) | Branch `trans-v2-g4b`. coverage.py: G4-zdd 140/140 (the 52 api_map rows of the four files: Reord 20, Group 13, Lin 7, Symm 12). Modules `zdd_reord` (core stub replaced: `Cudd_zddReduceHeap`, `Cudd_zddShuffleHeap`, `cuddZddAlignToBdd`, swap/sifting), `zdd_group` (`Cudd_MakeZddTreeNode`, `cuddZddTreeSifting`, group sifting), `zdd_lin`, `zdd_symm` (`Cudd_zddSymmProfile`). No core-fix. Tests: `cudd/tests/oracle_g4b.rs`, `difftest` `ops_g4b` + `tests/reorder_g4b.rs` + `difftest_g4b` binary (numbers in Log). Deviations and harness constraints (all C misbehaviour) under Deviations/G4b |
| G5-approx | cuddApprox, cuddSubsetHB, cuddSubsetSP, cuddDecomp, cuddSplit, cuddLCache, cuddExport, cuddRead | verified (all G5 rows except cuddRead/cuddLCache, see notes) | Branch `trans-v2-g5`. Ported (api_map rows with `doc(alias)`): cuddApprox 20/20, cuddSubsetHB 12/12, cuddSubsetSP 11/11, cuddDecomp 18/18, cuddSplit 5/5, cuddExport 12/12; also cuddLevelQ 9/9 (api_map says G2-reorder; ported here because cuddApprox needs it, `pub(crate) mod level_q`) and, for G1a, `Cudd_bddMinimize`/`Cudd_SubsetCompress`/`Cudd_SupersetCompress` (gen_cof.rs, api_map G1-bdd rows). Not ported here: cuddRead (`Cudd_addRead`/`Cudd_bddRead` ported by G3), cuddLCache (core). Tests: `cudd/tests/oracle_g5.rs`, `difftest/src/ops_g5.rs`, `difftest/tests/lockstep_g5.rs` |
| G6-dddmp | dddmp/* | ported (awaiting integrator) | Branch `trans-v2-g6`, module `cudd::dddmp`. api_map: 111/111 functions ported (all 13 C files), plus the macros `Dddmp_Warning`/`Dddmp_CheckAndReturn`/`Dddmp_CheckAndGotoLabel`; not ported: `Dddmp_Assert` (only under `DDDMP_DEBUG`), `DDDMP_ALLOC`/`DDDMP_FREE` (Vec). Gates: zero warnings; testdddmp.c ported (`cudd/tests/dddmp_testdddmp.rs`, scripts test1-7: all diff checks pass, transcripts equal to the C program, every written file byte-identical to C, DebugCheck/CheckKeys verdicts equal to C); `cudd/tests/oracle_g6.rs` (11 tests); `difftest/src/ops_g6.rs` + `difftest/tests/dddmp_g6.rs` against libcudd.a. Depends on two **temporary shims** (see Design issues): `Cudd_addIte` (G3) and `Cudd_bddExistAbstract` (G1). |
| G6-dddmp (update) | dddmp/* | ported (awaiting integrator); supersedes the row above | Merged `trans-v2` (core, g1a, g1b, g3, g2, g5, corefix1). `shim.rs` now only forwards to the real `DdManager::add_ite` (G3) and `DdManager::bdd_exist_abstract` (G1); no temporary ports left. With G2's real reordering, testdddmp's `4b.bdd.tmp` (stored after sifting) is byte-identical to C and now compared (22 files). Two difftest harness defects fixed (see Deviations/G6-dddmp and Log). |
| G7-apps | testcudd.c, testextra.c → tests; nanotrav → `nanotrav/` reproducing `*.out` | ported (golden 13/13; awaiting integrator) | Branch `trans-v2-nanotrav`. nanotrav **ported** (all of main.c, bnet.c, ntr.c, ntrHeap.c, ntrBddTest.c, ntrZddTest.c, ntrShort.c, ntrMflow.c; ucbqsort.c is `cudd::util::util_qsort`), `#![forbid(unsafe_code)]`, zero warnings. Every package call is a real library call (after merging trans-v2 e795315, G4b); no stand-ins left (`nanotrav/src/pending.rs` is an empty module kept only because files are not deleted here; drop it and `mod pending;` at integration). Stage 1 (options, BLIF reader, printing): 486/486 runs identical to the C binary. Golden tests: **13/13** (table below). testcudd.c/testextra.c are G7-tests. |
| G7-tests | testcudd.c, testextra.c (mtr/st tests: already ported by P0-support) | verified (testcudd 319/319, testextra 31/31) | Branch `trans-v2-g7tests`. Crate `ctests/` (workspace member): bins `testcudd`, `testextra` (faithful ports: same options, calls, printing via `util::cfmt`), `src/lib.rs` = the `sed` script + `diff -b` of `test_cudd.test.in`, `tests/golden.rs` (runner checked on the C binaries first). See "Golden tests" below. No stubs left (after merging trans-v2 350e7ae: G2, G4a, G5 all present). `cudd/tests/testcudd_g3.rs` now uses the real `Cudd_ShortestPath`. |
| V-spec | executable spec `spec/` + `spec-vs-c/` (C and Rust adapters) | done for bdd, bdd_util, add (C and Rust); zdd, approx (C only) | Branch `trans-v2-spec`. 233 spec items, AMBIGUITIES.md 122 entries. Port divergence: `Cudd_bddIsVar(!x)` returns 1 (C: 0 via UB; doc: 0), fix suggested in api.rs:194. |
| V-audit | side-by-side audit of the core rare paths: cuddTable, cuddRef, cuddCache, cuddReorder (core part), cuddInit, cuddLCache, cuddAPI thresholds, cuddBddIte | done (awaiting integrator) | Branch `trans-v2-audit`. ~180 C functions compared with their ports. 1 port bug fixed (core-fix b7bfb69: hook lists walked live), other divergences documented under Deviations "V-audit". `difftest/tests/audit_core.rs`: 10 lockstep tests against libcudd (maxLive, AndLimit, maxmemhard, small maxMemory, GC disabled + count dead, autodyn NONE/maxReorderings/randomised, termination during reordering, table growth, random rare configs, hook-list mutation). |
| X-cpp | cplusplus/cuddObj.hh, cuddObj.cc (+ testobj.cc, testmulti.cc) | ported (awaiting integrator) | Branch `trans-v2-xcpp`. Module `cudd::obj` (`Cudd`, `Bdd`, `Add`, `Zdd`, `CuddError`; design in `cudd/src/obj/DESIGN_OBJ.md`). api_map X-cpp rows: **410/496 ported** (353 methods matched by `#[doc(alias)]`, 57 constructors/destructors/operators/assignments as `Clone`/`Drop`/`std::ops`/`PartialEq`/`PartialOrd`), 5 not ported on purpose (empty constructors `BDD()`/`ADD()`/`ZDD()`/`ABDD()`, `DD::operator bool`), 81 pending because the C function is not on trans-v2: ZDD algebra/printing/tree/port + ZDD operators (G4a), approx/decomp/subset/dump/factored form + `operator<<` (G5), `ADD::Restrict` (`Cudd_addRestrict`). Every row whose C callees exist is ported. Tests: `cudd/tests/obj_testobj.rs` (testobj.cc; 209 of 602 filtered C-binary lines compared, 393 pending G4a/G5), `cudd/tests/obj_testmulti.rs` (equals `multi.out`), `cudd/tests/obj_refcount.rs` (12 tests). Examples `cudd/examples/{n_queens,reachability,add_arithmetic}.rs`; `cudd-rs/README.md` "Using cudd-rs" |
| PERF | (no C files; `bench/`) | done | Branch `trans-v2-perf`. `cudd-bench` crate (C vs Rust on identical workloads, FFI to libcudd.a; `cargo build -p cudd-bench --profile perf`). Rust/C wall time geomean 1.04 -> 0.91 over 28 workloads, peak RSS about 40% below C, instructions 1.59x -> 1.31x C. Behaviour gated by bit-identical bench fingerprints (all counters) plus tests and difftest. Details: `bench/RESULTS.md` |
| X-docs | (no C files; docs, examples, metadata) | done | Branch `trans-v2-docs` (merges trans-v2 incl. PERF). No library behaviour changed. `cargo doc --workspace --no-deps`: 0 warnings (was 14 on f437e2a, plus 3 from the PERF merge). Crate docs in `cudd/src/lib.rs` (layers, C-name -> Rust-name rules, ref counting, errors, status, deviations); `cudd/src/cudd/mod.rs` overview. Examples `cudd/examples/{n_queens,circuit_equiv,reorder_sift,add_matrix,zdd_sets,dddmp_roundtrip,c_style_api}.rs` (new or now asserting; plus the existing reachability/add_arithmetic), each < 2 s in debug. 26 doc-tests in `cudd` (was 1). `#[doc(alias)]` on the cuddLCache ports in `lcache.rs` (coverage G5-approx 80 -> 103/105). Publishing metadata in `cudd/Cargo.toml`, `LICENSE` (upstream CUDD notice; `cudd/LICENSE` is a symlink). `cargo publish --dry-run -p cudd` packages and verifies, but the name `cudd` is taken on crates.io (see Design issues). README rewritten |
| V-stress | (no C files; `difftest/src/stress/`, `difftest/tests/stress_*.rs`, bin `stress`) | done (awaiting integrator) | Branch `trans-v2-stress`. Six regimes the other harnesses do not reach, C vs Rust (FFI to libcudd.a) where deterministic, oracles otherwise: (1) memory pressure `stress_limits` (SetMaxLive/SetMaxMemory/termination callbacks/tiny tables, also under autodyn): same failing operation, error code and counters, no leaks, manager reusable; (2) autodyn inside operations `stress_autodyn` (all 6 lockstep runners x 19 methods, storms, hook logs and final checks compared; structured workloads with per-operation counters); (3) time limits + timeout handler `stress_timeout` (oracle: retry fingerprint = reference); (4) large problems `stress_large` + `stress large-cmp` (20-81 vars, up to 2.9M peak nodes; time and peak RSS per side, see V-stress notes); (5) hooks `stress_hooks` + `runners_veto` (hook-list fuzz, vetoing hooks); (6) threads `stress_threads` (raw API and obj layer, threaded == sequential). One core-fix (hook traversal, `e56faad`). 13 C defects hit (11 new, Walsh and Squeeze already documented), port faithful or already safer; plus linear-sifting precondition failures (Deviations/V-stress). Salts 0-15, 77, 4242, 9001, 31337 |
| X-capi | C ABI drop-in layer: cudd.h over the Rust port (no C files; `capi/`) | done (awaiting integrator; `trans-v2-capi2`) | Branch `trans-v2-capi`. Crate `cudd-capi` (cdylib + staticlib, `libcudd_capi.{so,a}`); `unsafe` only there. **All 468 cudd.h functions exported** (`nm` = cudd.h prototypes; the 10 macros work on the fake pointers): 376 generated by `capi/gen/gen_capi.py` from api_map `signature` + the aliased Rust signatures, 92 hand-written (`manual.rs`: out-parameters, generators, hooks/callbacks, APA, MtrNode*, DdTlcInfo*, FILE* readers, x87 `long double`), **0 stubs**; per-function list in `capi/gen/coverage.txt`. Also `EpdGetString` (for cuddObj.cc). `DdNode *` = `0xdd00..|slot<<32|raw()` (bit 0 = complement, works with both handle layouts; slot finds the manager for `Cudd_Ref`/`Cudd_T`/`Cudd_DagSize`..., several managers/threads OK). Differential (same C program linked to libcudd and to the shim, outputs diffed): `capi/ctests/run_diff.sh` t_bdd 281, t_add 942, t_zdd 88, t_reorder 90 (all 20 `CUDD_REORDER_*` methods, shuffle, autodyn, C hooks), t_misc (dumps, decomp, APA/EPD, approx, solve, picks, bddTransfer, streams), t_extra 49 lines, t_zddreord 100 lines (G4b: sift, symm sift, group sift with `Cudd_MakeZddTreeNode`, `Cudd_zddShuffleHeap`, `Cudd_zddSymmProfile`): **identical**. `run_upstream.sh`: testextra = extra.out; testmulti = C = multi.out; **full testobj identical to C (603 filtered lines, testZdd2 included)**; both C and Rust differ from test.out only at line 82 (C's missing newline, see X-cpp). `capi/tests/encoding.rs`. Deviations/blockers under X-capi |
| V-panic | (no C files; robustness of the public API) | done (awaiting integrator) | Branch `trans-v2-panic`. Inventory (non-test `cudd/src`): 74 unwrap, 50 expect, 17 panic!, 0 unreachable!, 27 assert!, 97 debug_assert!, 3126 explicit indexings; by-name call graph: 363/507 C-style, 28/34 dddmp, 63/123 support, 426/448 obj pub fns reach a panic site. Seeded catch_unwind fuzzers: `tests/fuzz_api.rs` (C-style, 400x40 steps, ~11 s), `tests/fuzz_obj.rs` (obj, two managers, 300x40, ~2 s), `tests/fuzz_files.rs` (mutated dddmp text/binary/ADD/CNF, addRead, Harwell; C-style and obj; 4 GB child, ~7 s), `nanotrav` `fuzz_blif` (C17/s27 mutants, <1 s); regression tests `tests/panic_regress.rs` (14). 7 core-fix commits (class a / hardening of C-UB file input), 1 port bug fixed (obj deref order), obj Err checks for C-UB arguments; panic contract in `src/obj/DESIGN_OBJ.md` and lib.rs `# Errors`. |
| V-gaps | (no C files; tests for the mutation-study gaps) | done (awaiting integrator) | Branch `trans-v2-gaps` (merges trans-v2-mut, then trans-v2 94704fb). Tests: `difftest/tests/fault_injection.rs` (C and Rust in lockstep, allocation failure at every point of 60 operations: 2319 out-of-nodes cases + 177 max-memory cases; plus reordering out of memory (15 methods, Rust only); ref leaks via CheckZeroRef, DebugCheck/CheckKeys, error codes), `print_info.rs` (Cudd_PrintInfo text), `destroy_subtables.rs`, `add_inf_leaves.rs`, `cudd/tests/oracle_v_gaps.rs` (cache contract for 39 more ops plus operand normalisation/sharing/resize, ZDD set-family oracle, hooks, cuddDestroySubtables, addTimes with infinite leaves), clipping AND/AndAbstract ref balance per call (`ops_g1b::clipping_semantic`, `oracle_g1b`). `memory_in_use_wo_cache` is now a hard difftest counter. Test-only hook `cudd/src/cudd/fault.rs` behind feature `fault-injection` (+ C shim `difftest/csrc/fault_shim.c`). Mutation re-run (`verif/harness/rerun.py`): of the 50 survivors, 17 already die at the merge base, 14 more with V-gaps, 18 survive (all equivalent), 1 cannot be relocated (M170). Total 237/255 killed. C defects under "V-gaps: C defects kept". |
| V-defects | (no C files; catalogue of C defects) | done (awaiting integrator) | Branch `trans-v2-defects`. `C_DEFECTS.md`: 121 deduplicated CUDD 3.0 C defects (CD-001..CD-121) mined from PROGRESS, DESIGN, spec/, verif/, verif-san/, source comments and the unmerged branches trans-v2-gaps/-panic/-spec3; each with C file:line, category, severity, trigger, expected vs actual output, port choice and pinning Rust test. 111 VERIFIED by standalone C reproducers (`c_defects/repro/`, plain libcudd.a, ASan/UBSan build, or C++), 3 NOT REPRODUCED, 7 SOURCE-ONLY. `c_defects/run_all.sh`: 111 passed, 0 failed, 1 skipped. No library change. Not filed upstream. |
| V-defects2 | (no C files; re-verification of late-audit C-defect candidates) | done (awaiting fold-in) | Branch `trans-v2-defects2`. `C_DEFECTS_R2.md`: SYNTH's CD-122..CD-147: 24 VERIFIED, 1 DUPLICATE (CD-131 = CD-130), 1 REFUTED (CD-140); STRESS's 14 C items: 10 duplicates, new CD-149/CD-151 verified, CD-148/CD-150 not reproduced; AUDITC2 GC veto = CD-087. 34 new reproducers (`c_defects/repro/cd12x..cd151`, cd044b/086b/087b), `run_all.sh` `debug` build kind; 20 pinning tests (`cudd/tests/c_defects_r2_f{1,2,4}.rs`, `ctests/tests/c_defects_r2_f3.rs`, `nanotrav/tests/c_defects_r2_f3.rs`). No library change. |
| V-usable | (no C files; new-user usability study of `cudd::obj`) | done (awaiting integrator) | Branch `trans-v2-usable`. 7 tasks (N-queens, reachability + sifting, ZDD exact cover, ADD, dddmp, errors) written from README/rustdoc/examples only; all correct at first attempt. `USABILITY.md`: 22 findings (doc / API / bug), top 10 improvements. Bugs: `Zdd::count` wraps i32 silently (2^40 sets -> Ok(0)); unchecked slice lengths (permute, eval, vector_compose, swap_variables, bdd_compute_cube phase, shuffle_heap) panic with internal index-out-of-bounds. Doc-only fixes applied (limit semantics, Panics sections, zdd_var/zdd_one, ADD matrix ops, handler not called for TooManyNodes). New examples `usable_mutex_reach`, `usable_exact_cover`, `usable_node_limit`. No API change. |
| V-audit2 | (no C files; review of cuddBddAbs, cuddAndAbs, cuddBddIte non-core, cuddCompose, cuddGenCof, cuddSat, cuddBddCorr, cuddEssent, cuddCof, cuddClip, cuddLiteral, cuddAddApply, cuddAddAbs, cuddAddIte, cuddAddNeg, cuddAddFind, cuddBridge, cuddMatMult) | done (awaiting integrator) | Branch `trans-v2-audit2` (from trans-v2 ea3b3de). Cache-operation table: all 140 cache calls of the 18 files match C 1:1 (tag, operand order, `ref != 1` conditions, dynamic tags). Side-by-side reading of terminal cases, reordering retries, NULL propagation and ref/deref on failure paths. Two core-fixes (Design issues): `Cudd_Decreasing` caches an interrupted NULL (new); negative set sizes in SwapVariables/SetVarMap (duplicate of trans-v2-panic). Test `difftest/tests/audit2_algo.rs` (C lockstep: shared-cache sequence of 60+ ops, out-of-nodes at every allocation, interrupted Decreasing, negative n). Findings under Deviations/V-audit2. Journal `journal/audit2.md` |
| V-auditr | (no C files; audit of cuddSymmetry/Linear/Group/Window/Exact/Genetic/Anneal, cuddReorder non-core, cuddInteract, mtrGroup/mtrBasic) | done (awaiting integrator) | Branch `trans-v2-auditr`. Line-by-line C/Rust audit of 144 C functions (reordering algorithms, group trees, interaction matrix). 3 core-fix commits: Cudd_MakeTreeNode MTR_MAXHIGH test (7f1ae3d), ddWindowConv2 one-level range (9e50f77), Mtr_ReadGroups isspace/NUL (393fb74). Tests: `difftest/tests/audit_reorder.rs` (8 tests), `support-difftest/tests/audit_mtr.rs`. Findings and C UB: Deviations/V-auditr. |
| V-auditz | cuddZddReord/Symm/Lin/Group/Setop/Funcs/Isop/Port/Util/Count/Misc.c, ZDD parts of cuddTable.c, addMultiplicityGroups/zddVarsFromBddVars (cuddAPI.c) | done (awaiting integrator) | Branch `trans-v2-auditz`. Line-by-line C vs Rust audit of about 150 ZDD functions (cache tags, constants, permZ/invpermZ, counters, error paths). Two core-fixes: 4baf3f1 hook lists walked like C (same bug as stress e56faad / audit b7bfb69, found independently), e03fea3 addMultiplicityGroups past `dd->size` (C heap overflow, Rust panic). Lockstep probes in `difftest/tests/auditz_zdd.rs` (6 tests). New deviations under "V-auditz (ZDD audit, C vs Rust)". |
| V-auditz-2 | (no C files; ZDD reordering coverage, harness) | done (awaiting integrator) | Branch `trans-v2-auditz`. `difftest::env_parse`: malformed `CUDD_DIFFTEST_SALT`/`SCALE`/`G4A_CACHE`/test env values panic instead of silently using the default (521b770; a hex salt used to mean 0). `ops_g4b::run_script` plus `difftest/tests/auditz_zdd_reorder.rs` (7 lockstep tests): nested/fixed/partial ZDD trees x 10 methods, RANDOM/RANDOM_PIVOT with trees, symmetry groups of 3 and 4 plus SymmSiftConv convergence, early stops (siftMaxVar, siftMaxSwap, expired time limit, termination callback with call counts), realignment with multiplicity 2/3 plus BDD-derived trees, cover ops with odd sizeZ. No C/Rust divergence. C defects under "V-auditz" (round 2). |
| V-audit7 | (no C files; review of st, mtr, epd, util, cuddUtil (rest), cuddApa, cuddRead, cuddHarwell, cuddLevelQ, cuddInit, cuddExport; cuddPriority and the cuddZddUtil prints were already covered by G1b / AUDITZ) | done (awaiting integrator) | Branch `trans-v2-audit7` (from trans-v2 29083ec). Side-by-side reading by three helper agents plus C probes. Four core-fixes (Design issues): `Mtr_ReadGroups` separators, `%lf` hex floats and dangling exponents in the readers, `cstringstream` capacity and C strings, `util_file_search` fopen modes. Tests: `difftest/tests/audit7_util.rs` (C lockstep of 20 cuddUtil entry points no difftest reached, Srandom extreme seeds, out-of-nodes sweep of the cube/support/pick functions), `difftest/tests/audit7_readers.rs` (`%lf` tokens vs glibc), `support-difftest/tests/audit7_support.rs` (ReadGroups separators, APA exponential carry, cstringstream, util_file_search). Findings under Deviations/V-audit7. Journal `journal/audit7.md` |
| V-audit6 | (no C files; audit of `cudd::obj` vs cuddObj.cc and of `capi/` unsafe) | done (awaiting integrator) | Branch `trans-v2-audit6`. obj: 244 DD-level members + the `Cudd` members with non-trivial bodies read against cuddObj.cc (arguments, out-parameters, references, `checkReturnValue`, operators, cross-manager checks); **core-fix a771db5**: `Cudd::add_read`/`bdd_read`/`harwell` leaked references (C++ bug: new variables kept C's reference, failures released nothing). `tests/obj_audit6.rs`: exact reference-count invariant after every step of random obj sequences (reorder 6 methods, shuffle, autodyn, GC, transfers, queued clones/drops), member checks, reader tests. capi: every `unsafe` in ffi.rs/manual.rs and the generator patterns reviewed; **capi-fix 237267a** heap overflow in `Cudd_addRead`/`bddRead`/`addHarwell` (`vars_out` realloc'd half the pointer array; found by valgrind); **capi-fix 7bda356** per-manager shim state survived `Cudd_Quit`, `Cudd_UnregisterOutOfMemoryCallback` lost `Cudd_OutOfMemSilent`, `Cudd_ReadTimeoutHandler` was NULL inside the handler. New `capi/ctests/t_audit6.c` (callbacks re-entering the library, generators with GC, malloc'ed results, NULL args, SolveEqn leak lockstep) and `run_valgrind.sh` (8/8 clean). Two new C defects (below, Design issues) |
| V-cov | (no C files; `verif-cov/`, `difftest/tests/cov_*.rs`, `cudd/tests/obj_cov.rs`) | done | Branch `trans-v2-cov`. LLVM source-based coverage of `cudd/src` over cargo test, capi C programs, nanotrav golden, difftest bins. Lines 85.96% -> 90.38%, regions 85.39% -> 90.49%, functions 74.53% -> 97.25%, public functions never run 518 -> 19 (all classified). Uncovered lines (a) error/limit 2258, (b) ordinary-but-untested 2205 -> 649, (c) dead 582; core files 44 (b) left. New lockstep tests vs C: cov_api, cov_reorder, cov_dddmp; obj_cov (24). No port bug; 3 C defects + 1 debug assert (Design issues). Write-up `verif-cov/REPORT.md` |
| V-audit5 | (no C files; line-by-line C vs Rust audit of G5 rare paths and G6 dddmp formats) | done (awaiting integrator) | Branch `trans-v2-audit5`. 93 G5 functions (cuddApprox 20, SubsetHB 12, SubsetSP 11, Decomp 18, Split 5, Export 8, Priority 5, Apa print/count 10, ZddUtil export 4) and about 75 dddmp functions read side by side: no port divergence, no core-fix. New tests: `difftest/tests/audit5_g5.rs` (G5 sweep with automatic sifting on both sides, so the `reordered` retry loops run: 40 seeds, about 250 C reorderings; regressions for C defects reproduced faithfully), `difftest/tests/audit5_g6.rs` (14 byte-for-byte dddmp lockstep tests). C defects found or upgraded: BuildConjuncts h2 double deref (cuddDecomp.c:1881-1889, CD-044) is reachable through reordering, not only memory-out (DebugCheck fails on both sides; C aborts later in GC); raw `Mtr_MakeGroup` tree + autodyn makes `ddGroupSiftingDown` loop forever (cuddGroup.c:1310), a reproduction of CD-089; CD-012 confirmed. Journal `journal/audit5.md`. |
| V-auditn | nanotrav/*.c, testcudd.c, testextra.c, testobj.cc, testmulti.cc, testdddmp.c (application ports) | done (awaiting integrator) | Branch `trans-v2-auditn`. Line-by-line audit of nanotrav (bnet, main, ntr, ntrBddTest, ntrMflow, ntrShort, ntrHeap, ntrZddTest) and the C test programs, with targeted C-vs-Rust reproducers (about 150 runs: BLIF lexer/parser edge cases, options, reorder methods, -from/-closure/-envelope/-scc/-image, dumps, sink files, testcudd -H -m). 8 port divergences fixed with regression tests: Ntr_getStateCube (vertical tab is white space, NUL passes strchr, directory reads as EOF), option `atof` hex floats, testcudd `atoi` saturation, `-g` outside 0..9, `perror` text, testextra `%d` truncation. C UB/defects documented only (proposed new CD entries): getStateCube uninitialised `c`/`state[]` on short sink file (ntr.c:1470), Bellman bound spurious "Negative cycle" (ntrShort.c:291), Bnet_bddDump outputs overflow when a latch next state is a PO (bnet.c:864-877), testcudd `-d -` fclose(stdout) (testcudd.c:563), uninitialised m/n (testcudd.c:279), Cudd_Ref(NULL) in testHamming (testcudd.c:976), vars[nvars/2] with 0 vars (testcudd.c:917), testdddmp sscanf (testdddmp.c:584). Cites CD-117..CD-121. No library change. |
| V-auditc2 | second, independent side-by-side audit of the core (cuddTable, cuddRef, cuddCache, cuddBddIte, cuddReorder core part, var creation in cuddAPI) by invariant: canonicity, ref/dead counts, free list, subtable keys, cache after GC/reordering, perm/invperm | done (awaiting integrator) | Branch `trans-v2-auditc2`. No port bug found in the audited bodies (no core-fix). `difftest/tests/audit_core_c2.rs`: 8 lockstep tests against libcudd that compare after every step DebugCheck+CheckKeys on both sides, keys/dead/slots/minDead/GC count/peak/memory (w/o cache)/order, the free-list length and the invperm bijection, and results by structure listing: all complement combinations of 22 handles (Leq vs truth-table oracle, and/or/nand/nor/xor/xnor/intersect on 484 pairs, ITE + IteConstant on 10648 triples), reclaim through cuddUniqueInter and the cache, rehash/insert-subtables/ddResizeTable/var map strict, GC inside recursions (4 seeds x 1500 steps, 9-15 GCs each, death row, never diverged), Shuffle/sifting after deaths, auto sifting inside recursions, constant-table rehash/GC, insert+destroy subtables. Findings: swapping with dead nodes is address-dependent in C (CD-087, new trigger: pre-GC hook returning 0); debug-only `-=` underflow in cuddReclaim (same as V-audit). |
| V-perf3 | (no C files; benchmarks) | done (awaiting integrator) | Branch `trans-v2-perf3`. bench/RESULTS.md "Re-measurement (2026-12-14)": suite Rust/C geomean 0.92 over 52 workloads (load 38-67, min of 2x5); no regression since perf2: 52/52 Rust fingerprints bit-identical between 7f44416 and trans-v2, and the library diff touches only DumpBlif ids and test-only fault.rs. Drop-in: C nanotrav (13 standard examples, reordering on/off) and testextra linked against libcudd_capi.a, identical output, all golden files match; rcn25 0.90x C time, 148 vs 243 MiB. nanotrav needs a 49-line source patch (cuddInt.h field accesses) to link capi. `cudd::obj` vs C-style: geomean 1.00 over 7 workloads (bench `run obj`, `objsuite`). No library changes. |
| V-meta | (no C files; metamorphic law tests) | done | Branch `trans-v2-meta`. `cudd/tests/meta_laws.rs`: oracle-free algebraic laws checked as handle equality (canonicity) on random BDDs/ADDs/ZDDs over 20-60 variables (formulas, cubes, sums of cubes, compose chains): 146 laws in families boolean, quantification, substitution, (generalised) cofactors, counting (double, APA, EPD, paths, support), ADD, ZDD sets/ports/ISOP, approximation/decomposition, reordering invariance (truth, size vs fresh rebuild, rebuild handle). Configurations per seed: plain, forced GC, mid-law ReduceHeap (19 methods) / ShuffleHeap, two automatic methods (rotating over 8). Env META_SEED/SEEDS/SCALE/SECONDS. `difftest/tests/meta_c_classify.rs` classifies two findings against C. No port bug found; C-shared findings: CD-004 (also on BDD counts), CD-032, CD-044 (reachable by auto reordering), CD-086, CD-090, CD-091, and a new one (linear sifting changes Eval). Journal `journal/meta.md`. |
| V-sweep | (no C files; salt sweep of the C-comparison suite) | done (awaiting integrator) | Branch `trans-v2-sweep`. 75 fresh salts (70 at scale 1, 5 at scale 5; 10 in a release build with overflow checks + debug assertions) x 31 binaries (19 difftest tests, 4 difftest CLI bins incl. a GC-pressure mode, spec-vs-c rust_port at SPEC_SEED=salt, 6 support-difftest): 2542 runs in rounds 1-2 plus 398 in round 3, 0 timeouts. 5 failure classes, no port bug: mtrGroup.c:648 C assert (known, pending trans-v2-g1b-assert 055b322; 5 of 35 salts), g4a odd sizeZ cover ops read permZ[sizeZ] (harness, ea5bd9a), rust_port documented-difference currency check at fresh SPEC_SEED (harness, efacd00), spec-vs-c scratch files shared by concurrent processes (harness, 2d4ae3f). Manager add-on: keys - dead replaced by check_counters_soft in g3/g1a-ADD/g4a (39c1d4e). Report `verif-sweep/REPORT.md` |
| V-appdiff | (no C files; `appdiff/` driver + minimiser) | done (awaiting integrator) | Branch `trans-v2-appdiff`. Application-level C vs Rust differential campaign (`appdiff/appdiff.py`, seeds in results; journal `journal/appdiff.md`). Ran: nanotrav seed 1 4000 + seed 2 3754 (random BLIF 10-60 inputs comb./seq. + mutations of the 13 circuits; random option sets over all reorder methods, autodyn, ordering, trav/image/approx, closure, envelope, scc, clauses, density, decomp, cofest, char2vect, store/loadfile with byte-compared dddmp files, all dump formats); testcudd seed 1 3000 + seed 2 2999 (random .mat, -p/-a/-c/-C/-g/-v/-n/-x/-D/-k/-d/-b). Filters: times, process stats, documented soft counters (+ average distance, recursive calls); cache entries/memory only when cache counters differ; address renaming (hex blocks, positional DumpBlif names, DOT structural canon). Every mismatch is re-run (C up to 40x under ASLR, known-defect reruns, 2^20 cache) and classified. **Port bugs: 2** — cuddWindowReorder DD_DEBUG pass (rediscovery of PERF2 5b9fde0; extra test `difftest/tests/window_conv_appdiff.rs`) and NULL input names in Cudd_DumpDot/DDcal from nanotrav Bnet_bddArrayDump (core-fix 4106efc, test `difftest/tests/dump_null_names_appdiff.rs`). Of 13753 cases 11856 pass outright. All other differences: C bugs (C crashes 639 with Rust failing cleanly or finishing, -sign CofMinterm OOB 54, genetic roulette OOB 13, both 1, cofest NULL errorVar 22, uninitialised inames 2), C nondeterminism/address artefacts (c_nondet 360, pass_aslr 424, cache_artefact 10, c_unstable 3, hand-classified 3: nanotrav-1-1049, nanotrav-2-2245, testcudd-1-2515), limits 358 (both sides, except 10 C SIGSEGV then Rust limit and 1 C-only fsize from 64-bit addresses); 1 C SIGXCPU counted as c_crash. 0 open. Gates: 0 warnings, 349 tests pass, rustdoc 0 warnings. |
| V-auditb2 | (no C files; independent second review of cuddBddAbs, cuddAndAbs, cuddCompose, cuddCof, cuddGenCof, cuddSat, cuddLiteral, cuddClip, cuddEssent) | done (awaiting integrator); no port bug found; both ADD observations resolved (follow-up log line) | Branch `trans-v2-auditb2` (from trans-v2 4cec0b9). Side-by-side C/Rust read of every function (terminal cases, cache tag/operand order, `ref != 1` gating, ref/deref on NULL paths, retry loops): no unmirrored divergence. New lockstep `difftest/tests/auditb2_ops.rs`: 44 ops (37 BDD + 7 ADD) on 14 vars, sifting forced inside operations, allocation failure at a chosen point (fault shim cut + `Cudd_SetMaxLive(0)`, or a termination callback at the cut); strict perm, results (1024-row tables + DagSize), error codes, DebugCheck/CheckKeys, final CheckZeroRef == 0 (60 seeds x 300 steps, ~800 reorderings, ~600 NULL paths in C and Rust). Excluded and documented: CharToVect under autodyn (CD-035, C crashes), ConstrainDecomp under limits (mirrored leak), clipping results soft. OPEN (`#[ignore]` `auditb2_add_ops_autodyn_open`): addVectorCompose/addGeneralVectorCompose under autodyn end with a different variable order than C from an identical start state; addSwapVariables leaves DebugCheck = 1 on both sides. Journal `journal/auditb2.md` |
| V-mut2 | (no C files; mutation study round 2) | done (awaiting integrator) | Branch `trans-v2-mut2` (from trans-v2 29083ec). `verif/MUTATION_REPORT.md` "Round 2, 2026-12-14". Original set re-run with all suites (cudd, difftest, support-difftest, spec-vs-c rust_port, ctests/nanotrav goldens, capi run_diff): before 237/255 (93%), after 228/246 placeable (93%, saturated; 10 no longer placeable). New set (seed 20261214, 250 mutants weighted to audit-bug files): 78 run, 66 killed (85%); 12 survivors = 7 equivalent + 5 gaps (N009 N030 N198 N218 N224), all killed by new tests `cudd/tests/oracle_mut2.rs` (4) and `difftest/tests/mut2_lockstep.rs` (2, vs C) -> 71/78 (91%). Harness `verif/harness/mutrun2.py`, mutgen2/prior/validate2/report2. cargo-mutants not run (too slow). |

## Golden tests (G7-tests)

Run as `src_c/cudd/test_cudd.test.in` does (`testcudd -p 2 r7x8.1.mat`, `testextra 2`, output and
golden filtered with its `sed` script, compared with `diff -b`): `cargo test -p ctests --test golden`.
The same runner passes on the C binaries of `.temp/cbuild` (test `runner_passes_on_c_binaries`).
"Matched" = golden lines (after the filter) found in order in the port's output.

| Test | Golden file | Lines matched / total | Blocker |
|------|-------------|-----------------------|---------|
| testcudd -p 2 r7x8.1.mat | r7x8.1.out | 319/319 (identical, exit 0) | none |
| testextra 2 | extra.out | 31/31 (identical, exit 0) | none |
| testmtr, testst | mtr/test.out | see P0-support (done there) | none |

With trans-v2 350e7ae merged (G2, G4a, G5 present, no stubs), C and Rust testcudd outputs (same
filter) are identical for `-a 0,2..17 -k` (every reordering method, permutations printed),
`-D -n 9`, `-a 4 -n 8 -D -k`, `-a 6 -n 6 -C -k`, `-a 14 -g 0 -n 7 -k`, `-a 5 -x 128 -S 8 -v 1 -n 7 -k`,
`-C`, `-c`, `-g 5` (25 option sets); `-d` dumps: BLIF equal up to a bijective renaming of node
names (addresses), DOT equal up to addresses and line order (st order, see Design issues). Earlier
(before the merge): `-P` (only the heap-profile address differs), `-k`, `-n 6/7`, `-x 64 -S 16 -v 2`, `-p 0/1`,
`-p 3` (equal after replacing `0x...` IDs), Harwell input `-H` (single and `-m` multi-matrix,
`-p 1/2/3`); testextra verbosity 0, 1, 3, " 4", and the usage errors `x`, `1a` (exit 255 both).
| X-cpp (update, xcpp2) | cuddObj.cc wrappers of G4a/G5 C functions | ported (awaiting integrator); supersedes the X-cpp row above | Branch `trans-v2-xcpp2` (from xcpp, merges trans-v2 350e7ae incl. G4a, G5). `coverage.py --wp X-cpp`: **445/496**. Of the 51 rows it misses, 41 are ported but unmatchable (their api_map names contain spaces, e.g. `Cudd::SharingSize(DD *, int)`, `DD::checkReturnValue(int, int)`, and rustdoc rejects whitespace in aliases), 6 are not ported on purpose (`DD()`, `ABDD()`, `BDD()`, `ADD()`, `ZDD()`, `DD::operator bool`), and 4 are pending: `Cudd::zddShuffleHeap`, `zddSymmProfile`, `MakeZddTreeNode` (G4b) and `ADD::Restrict` (`Cudd_addRestrict`). So 486/496 are ported. testobj: all 602 filtered lines of the C++ binary output are compared (426 in the main sequence, 2 of them emulated "empty DD."; the 176 lines after `zddVarsFromBddVars(2)` in testZdd2 need `Cudd_zddShuffleHeap` (G4b) and are compared by a second test in a manager without ZDD variables). testmulti equals `multi.out`. RefCell fixes (verifier notes): clones during `manager()` are deferred, termination-callback panics are caught and resumed after cleanup (no leaked refs), re-entrant use panics with a clear message, Rc cycles documented. Tests: `obj_refcount` 20, `obj_testobj` 2, `obj_testmulti` 1 |
| X-ergo | (no C files; additions to `cudd::obj`, `DdManager::new`) | done (awaiting integrator) | Branch `trans-v2-ergo` (from trans-v2 4d16555, merges trans-v2 bb7d1ba incl. X-docs). Additive only; no C-style signature changed. New: obj dddmp store/load (`Bdd/Add::store`/`store_to`, `Cudd::{bdd,add}_array_store[_to]`, `Cudd::{bdd,add}_[array_]load[_from]`, `StoreOptions`, `LoadOptions`, `VarMatch`, `DddmpMode`, `DddmpError`), `Bdd/Add/Zdd::from_referenced` and `cudd()`, `DdManager::new`/`Default`/`with_vars`, `Cudd::with_vars`, `Cudd::zdd_empty_set_family`, `Bdd::is_tautology`, `Zdd::count_u64`, `Zdd::leq` public; `rust-version = "1.85"`. The obj dddmp methods work around three C bugs (binary load drops a reference of the constant one; ADD load revives a killed projection node without fixing dead counts; store cuts the constant table's collision lists), and `Zdd::leq`/`<=` one more (`Cudd_zddDiffConst` returns a cache-revived node unreferenced); each reproduced with libcudd (GC abort) and documented in DESIGN_OBJ.md "Rust conveniences beyond cuddObj". Internal: `dddmp_cudd_dd_array_load_counting` (load.rs; counts binary terminal entries, behaviour unchanged). Tests: `cudd/tests/obj_ergo.rs` (16), 13 new doc-tests. Examples `dddmp_roundtrip`, `zdd_sets` now use the obj layer |

## nanotrav golden tests

Run with `python3 -I cudd-rs/nanotrav/golden.py` (needs `cargo build --release -p nanotrav`):
`-p 1 ARGS NAME.blif`, the sed filter of `test_ntrv.test.in` on both sides, then `diff -b`; each
run is bounded (default 600 s). The same runner passes 13/13 on the C binary. State after merging
trans-v2 e795315 (all library work packages, G4b included): **13/13**. All 13 runs take about
26 s in total (release).

| Test | Arguments | Status | Notes |
|------|-----------|--------|-------|
| C17 | `-cover` | **pass** | Passes since the G4b merge (`Cudd_zddVarsFromBddVars(dd, 2)` with existing ZDD variables uses `Cudd_zddShuffleHeap`; before it, "ISOP test failed."). |
| C880 | `-ordering dfs -autodyn -automethod sifting -reordering sifting -drop` | **pass** | |
| s27 | `-ordering hw -reordering annealing -trav` | **pass** | |
| s27b | `-ordering dfs -reordering win4 -verify s27.blif` | **pass** | |
| s27c | `-trav -image depend -depend` | **pass** | |
| mult32a | `-autodyn -reordering sifting -trav` | **pass** | |
| s382 | `-trav -image part -autodyn -automethod sifting -drop -scc -shortpaths bellman` | **pass** | |
| s641 | `-trav -autodyn -automethod group -drop -clauses -density -decomp -zdd` | **pass** | Passes since the G4b merge (`Cudd_zddVarsFromBddVars(dd, 2)` with existing ZDD variables uses `Cudd_zddShuffleHeap`; before it, "ISOP test failed."). |
| closest | `-reordering genetic -drop -closest` | **pass** | |
| adj49 | `-ordering dfs -reordering cogroup -drop -char2vect -cofest` | **pass** | |
| ham01 | `-reordering linear` | **pass** | |
| miniFirst | `-second miniSecond.blif` | **pass** | |
| rcn25 | `-envelope` | **pass** | |

Beyond the golden filter (scratch scripts, C binary vs Rust, same arguments): the full `-p 1`
output, including the statistics after "modifiable" that the filter drops, is identical except
for (a) times and process statistics (`util_print_cpu_stats`: resident size, page faults, input
blocks, context switches) and (b) the address-dependent soft counters documented under
"Deviations" (cache look-ups/hits/insertions/collisions/deletions, "Cache used slots",
"Used buckets in unique table", which counts non-empty unique-table buckets and so depends on the
pseudo-address hash, and "Total number of nodes reclaimed" in adj49 and s382: a cache miss that
C does not have recomputes a result and resurrects dead nodes). All hard counters (nodes, peak, dead, GCs, reorderings, swaps) match. At
`-p 2` the same holds, plus one address artefact: `-depend` dumps the dependency BDDs as BLIF,
and `Cudd_DumpBlif` names nodes by address (`.names 2bc57345f5b` in C, `.names 1` in Rust; see
the export deviation).
dddmp (`-store N -storefile F`, `-loadfile F`, not part of the golden set), checked on s382 and
s641: the stored text files are byte-identical to C's, and loading C's file gives the same
output as C. Loading a missing file prints dddmp's fatal error in both; C then crashes
(SIGSEGV), Rust exits with status 2.
| VERIF-1 | (no C files; `cudd/src/verif_kani.rs`, `verif/`) | partial (L1, L2, L6 proven; L3-L5 intractable with Kani, see notes) | Branch `trans-v2-verif`. Kani 0.68 / CBMC 6.11 bounded proofs. Proven for all inputs: handle algebra and the `index<<4` pseudo-pointer encoding (5 harnesses), unique-table and cache hashes stay in bounds for every valid shift plus the rehash split law (4), cache keys of 3-operand tags are injective and never equal 2-/1-operand keys, tags distinct (3); C-vs-Rust (CBMC, real C macros/sources via `-Z c-ffi`): `ddHash`, unique-table slot, both cache slots, `Cudd_ApaAdd/Subtract/Compare/ShiftRight/PowerOfTwo` (2-digit numbers) equal on all inputs, `Cudd_Prime` for p < 2^8; `Cudd_ApaShortDivision`/`IntDivision` equivalence timed out (20 min, divider circuits). Manager-level harnesses (unique-table canonicity, ite/and truth tables, GC safety) are written but out of reach: a concrete `Cudd_Init` alone costs 213 s / 3.7 GB, one symbolic `cuddUniqueInter` exceeds 8 GB. Two C defects kept (Deviations). Kani-only hook `DD_MEM_CHUNK = 16` (Design issues). Write-up: `verif/REPORT.md` |
| V-deduct | (no C files; `verif-deduct/`) | done (feasibility study): all targets proved, except ApaIntDivision correctness (bounded/tests only) | Branch `trans-v2-deduct`. Verus 0.2026.12.06.d8ac11a (Z3 4.16.0, rustc 1.100.1 in `.temp/tools/rustup`). Unbounded deductive proofs on token-identical copies of the port (`check_sync.py`: 63 items in sync, its self-test detects 2593/2593 single-token mutations); 183 VCs, 0 errors, ~5 s. Proved for all inputs and all lengths: (a) APA add/subtract/short-division/shift-right (and in-place variants), compare, set-to-literal, power-of-two against big-integer semantics; (b) handle encoding laws (Not involution, Regular/Complement idempotent, NotCond, index/complement round trip under the 2^28 cap, ptr round trip); (c) ddHash/ddCHash/ddCHash2 < 2^(32-s) for s in 0..=31, rehash split, floor-log2 and slot bound; (d) Cudd_Random/Srandom: output range, invariant, no i32 overflow, exact Lehmer steps; find_insertion_point (the cuddUniqueInter walk): termination, sorted insertion, canonicity. ApaIntDivision: memory-safe for all inputs; exact iff divisor <= 2^21 (paper proof + 6M-step tests; reproducer at 2^21+1); the Kani step proof timed out at 30 min. Finding: Srandom(+-2147483563) is silently Srandom(1) (C too). No port bug. TCB: wrapping_neg spec, f64 helper external_body, DdNode Eq/Ord stated as manual impls. Write-up: REPORT.md (returned to the manager as text) |
| V-deduct r2 | (no C files; `verif-deduct/`) | done: qsort, cache keys and Cudd_Prime proved; st table checked by exhaustive bounded tests (not deductive) | Branch `trans-v2-deduct`, on top of 128613b. 261 VCs, 0 errors; check_sync 91 items (3931/3931 mutations). util_qsort: permutation and sortedness proved; tie order = C by a differential test against ucbqsort.c (49524 inputs). Cache keys: 3-op key injective, disjoint from 1/2-op keys, 2-op key injective, 21 tags well-shaped, slot < 2^(32-shift), resize geometry; `check_arity.py`: each of 78 CacheOps has one arity. Cudd_Prime: exact for p <= 4294836197; exhaustive test above that (correct to 4294967279, then returns 1). st: refinement vs a map on the library code, exhaustive 5-step (204.8M), random 400-step up to 127 bins; Kani OOM/timeout. No port bug |
| V-deduct r3 | (no C files; `verif-deduct/src/ite.rs`) | done: ITE normalisation and AND/XOR/ITE terminal cases proved semantically; then-edge regularity proved as model laws | Branch `trans-v2-deduct`. 287 VCs, 0 errors; check_sync 101 items (5357/5357 mutations). Boolean handle model: uninterpreted `rsem` on the regular part, complement = negation, ONE regular = true. bddVarToCanonical(Simple) copies preserve ITE semantics up to the returned complement and make f, g regular. Terminal prefixes of cuddBddIteRecur/AndRecur/XorRecur (new check_sync kind `prefix`) are correct, with non-terminal remainders assumed. ITE combine passes a regular then-edge to cuddUniqueInter (no push needed) under the canonical-form assumption A2; the AND/XOR complement push is correct. Not token-tied: item 3. No port bug |
| V-docs2 | (no C files; API doc comments) | done (awaiting integrator) | Branch `trans-v2-docs2`. Doc comments only, no behaviour change (every library hunk is a `///` line or the `#![warn(missing_docs)]` attribute on `obj`). `cargo rustdoc -p cudd -- -W missing_docs`: 126 -> 0 (cudd_h.rs 104 -> 0: enum variants and C-name constants of cudd.h; dddmp/mod.rs 22 -> 0; obj was already 0, now enforced by `#![warn(missing_docs)]` in `obj/mod.rs`). obj: type-level semantics and an `# Errors` list (CuddError variant per C error code, handler rules) on `Bdd`, `Add` (refers to it) and `Zdd`; semantics + C function for and/or/nand/nor/xor/xnor/*_limit/leq/exist_abstract/univ_abstract/and_abstract/compose/pick_one_cube/count_minterm, the ADD apply operators, Zdd union/intersect/diff/subset0/subset1/change/count_double. C-style: ownership rules on ref_/recursive_deref(_zdd)/deref, None conditions and not-referenced rule on the core `Cudd_bdd*` ops, bdd_ith_var/new_var, reduce_heap (minsize, side effects), zdd_change. 13 new doc-tests (cudd doc-tests 37 -> 50): Bdd::{and, or, and_abstract, univ_abstract, compose, pick_one_cube}, count_minterm (Bdd and Add), Zdd::{union, intersect}, Add::times, DdManager::bdd_and_abstract. Not touched (USABLE/PANIC own them): permute, eval, vector_compose, swap_variables, bdd_compute_cube, shuffle_heap, Zdd::count, mixed-manager comparisons, manager.rs. Journal `journal/docs2.md` |

## P0-support API (for core / ZDD / reordering agents)

- `cudd::st`: `StTable<K, V>` with closures for compare (0 = equal) and hash (`0..modulus`).
  `init_table`, `init_table_with_params`, `init_table_with_arg`, `..._with_params_and_arg`,
  shorthands `new_num()`, `new_ptr()`, `new_str()`. Methods: `insert -> i32` (0 new / 1 existed),
  `add_direct`, `lookup(&self) -> Option<&V>` (also covers `st_lookup_int`), `is_member`,
  `find_or_add(key) -> (i32, &mut V)` (`V: Default` plays C's NULL record), `find -> Option<&mut V>`,
  `delete(&K) -> Option<(K, V)>` (also `st_delete_int`), `count`, `copy`,
  `foreach(|&K, &mut V| -> StRetval) -> i32`, `init_gen()`/`iter()` (generator with `gen()`, also an
  `Iterator`). `st_numhash/st_ptrhash/st_numcmp/st_ptrcmp` are generic over `StKeyBits` (the
  `uintptr_t` value of a key); **P0-core should `impl StKeyBits for DdNode`**. `ST_OUT_OF_MEM` is
  kept as a constant but never returned. `st_free_table`/`st_free_gen` are `Drop`.
- `cudd::mtr`: `MtrArena` holds any number of trees; `MtrNode` is a `Copy` handle (C `MtrNode *`),
  `Option<MtrNode>` is a nullable pointer. Fields are public via `arena[node].low` etc.
  (`MtrNodeData { flags, low, size, index, parent, child, elder, younger }`), with `test/set/reset`
  for `MTR_TEST/SET/RESET`. Methods use the C names: `alloc_node`, `dealloc_node`, `init_tree`,
  `free_tree(Option)`, `copy_tree(Option, expansion)` (+ `copy_tree_from(&other_arena, ..)`),
  `make_first_child`, `make_last_child`, `create_first_child`, `create_last_child`,
  `make_next_sibling`, `print_tree(Option, &mut dyn Write)`, `init_group_tree`, `make_group ->
  Option`, `dissolve_group -> Option`, `find_group -> Option`, `swap_groups -> i32`,
  `reorder_groups(node, &[i32])`, `print_groups(root, silent, &mut dyn Write)`,
  `print_grouped_order(root, &[i32], &mut dyn Write) -> i32`, `read_groups(&mut dyn Read, n)`.
  Constants `MTR_DEFAULT/TERMINAL/SOFT/FIXED/NEWNODE`, `MTR_MAXHIGH`, type `MtrHalfWord = u32`.
  Suggested manager shape: one `MtrArena` plus `tree: Option<MtrNode>`, `tree_z: Option<MtrNode>`.
- `cudd::epd`: `EpDouble { value: f64, exponent: i32 }` (`Copy`). Free functions named after C:
  `epd_convert(v, &mut e)`, `epd_multiply(&mut e, v)`, `epd_multiply2(&mut e1, &e2)`,
  `epd_multiply3(&e1, &e2, &mut e3)`, the `*_decimal`, divide, add, subtract variants likewise,
  `epd_pow2(n, &mut e)`, `epd_get_string(&e) -> String`, `epd_get_value_and_decimal_exponent(&e) ->
  (f64, i32)`, `epd_make_inf/zero/nan`, `epd_copy`, `epd_cmp`, `epd_is_*` and `is_*_double`
  (return `i32` like C). C calls that alias arguments copy first (`EpDouble` is `Copy`).
- `cudd::cudd::apa`: `DdApaDigit = u32`, `DdApaNumber = Vec<u32>`; free functions `apa_add`,
  `apa_subtract`, `apa_short_division`, `apa_int_division`, `apa_shift_right`,
  `apa_set_to_literal`, `apa_power_of_two`, `apa_compare`, `apa_compare_ratios`, `apa_copy`,
  `new_apa_number`, `apa_number_of_digits`, `apa_print_hex/decimal/exponential(&mut dyn Write, ..)
  -> i32`, `apa_string_decimal -> String`; in-place variants for C's aliasing calls
  (`apa_add_in_place`, `apa_shift_right_in_place`, `apa_short_division_in_place`). Minterm
  functions `apa_count_minterm(&M, node, nvars) -> Option<(DdApaNumber, digits)>`,
  `apa_print_minterm`, `apa_print_minterm_exp`, `apa_print_density` are generic over the trait
  `ApaDdView` (regular / is_complement / not / is_constant / then_child / else_child / ref_count /
  background / one / dag_size). **P0-core: `impl ApaDdView for DdManager`** and add thin
  `DdManager::apa_count_minterm(..)` etc. wrappers.
- `cudd::util`: `util_cpu_time() -> i64`, `util_cpu_ctime`, `util_print_cpu_stats(&mut dyn Write)`,
  `get_soft_data_limit() -> usize`, `util_print_time(u64) -> String`, `util_strsav`,
  `util_tilde_expand`, `util_path_search`, `util_file_search`, `util_qsort(&mut [T], |a, b| -> i32)`
  (exact UCB algorithm: **use it wherever C calls `util_qsort`**, `std` sorts order ties
  differently), `CStringStream` (cstringstream.c), and `util::cfmt::{fmt_e, fmt_f, fmt_g, fmt_g6}`
  = C `%.*e/%E`, `%.*f`, `%.*g/%#g/%G` (byte-identical to glibc, including its `%#g` carry quirk);
  use them for every `%e/%f/%g` in printing code.
- Skipped from util/ (no meaning in safe Rust): `MMalloc`, `MMrealloc`, `MMout_of_memory` /
  `MMoutOfMemory` (the manager's out-of-memory closure replaces the global), `ALLOC/REALLOC/FREE`,
  `util_pipefork` (unused by cudd/dddmp/nanotrav), `EpdAlloc`/`EpdFree`, `Cudd_FreeApaNumber`
  (drop).

## Deviations from C (with reasons)

### P0-core

- Hooks (`DD_HFP`) are plain `fn` pointers, not closures: `Cudd_RemoveHook`/`Cudd_IsInHook` identify hooks by function identity. The `void *` argument is a `usize`.
- `ddReportRefMess` prints the C message and then panics (C calls `abort()`).
- Termination callback and timeout handler are boxed closures; the out-of-memory callback is a
  plain `fn(usize)` (it is stored in a `Copy` field and compared, as in C). The application hook
  (`void *`) is `Option<Box<dyn Any>>`; hook/callback `void *` arguments are `usize`.
- Addresses do not exist: handles are arena indices, and C pointer values are replaced by the
  pseudo-pointer `DdNode::ptr()` = `(index << 4) | complement` in hashes and cache tags. Hence:
  - **Soft counters can differ from C**: cache hits, cache look-ups, cache resizing (which is
    triggered by the hit rate) and therefore `Cudd_ReadMemoryInUse`/`Cudd_ReadCacheSlots`.
    Cache-slot collisions depend on the hashed values. `difftest` reports these as "soft
    mismatches" (from about step 50, hits off by 1–2) but never fails on them. All **hard**
    counters (keys, dead, unique slots, minDead, GC count, peak live nodes, variable order,
    node results, `Cudd_DagSize`, printed output with `pr <= 2`) match exactly in every run.
  - Unique-table chains are sorted by handle, not by address (C sorts by pointer). Pointer
    comparisons used for normalisation (`f > g` in `cuddBddXorRecur`, `bddVarToCanonical`, ...)
    compare handles. Results and node counts are unaffected (difftest checks this).
  - Printing addresses: `cuddP`/`Cudd_PrintDebug` with `pr >= 3`, `dp2` print the arena index
    as the node ID; `cuddHeapProfile` prints address `0x0`; `Cudd_AverageDistance` uses
    pseudo-addresses. `Cudd_DebugCheck` reports errors in arena order.
  - st tables keyed by `DdNode` hash the pseudo-address (`impl StKeyBits for DdNode`), so
    `st_foreach`/generator order differs from C. Any function whose *output* depends on st
    iteration order (e.g. DumpDot, which uses `cuddCollectNodes`) must document or avoid this.
- `Cudd_CountPath`, `Cudd_CountPathsToNonZero`, `cuddP` and `Cudd_EstimateCofactor` use
  `HashMap`/`HashSet` instead of a pointer-keyed `st_table` (lookups only, no iteration, so no
  visible difference). `Cudd_CountMinterm` uses the ported `DdHashTable`.
- `DdHashTable` keeps C's resize quirk (1-key items are rehashed with `ddLCHash2(k,k)`).
- `Cudd_bddIsVar` on a complemented handle (`!x`): C applies `cuddT`/`cuddE` without
  `Cudd_Regular`, i.e. reads through a misaligned pointer (UB, cuddAPI.c:241), and returns 0
  in practice; Rust returns 0 explicitly, as documented (fixed on `trans-v2-corefix2`; it used
  to ignore the complement bit and return 1). Checked the other node accessors
  (`Cudd_IsConstant`, `Cudd_IsNonConstant`, `Cudd_NodeReadIndex`, `Cudd_T/E/V`): C uses
  `Cudd_Regular` and so does Rust; all other `Cudd_Read*`/`Cudd_*Is*` take the manager or
  an index. `Cudd_bddVarIsDependent(f, var)` with a complemented `var` also reads
  `var->index` misaligned in C (UB, misuse); Rust uses the regular node's index.
- `cuddEstimateCofactor` keeps C's `Cudd_Complement` (sets the bit, does not toggle) where a
  toggle might be intended; difftest found the difference.
- Allocation-failure paths (`MMalloc` returning NULL, `CUDD_MEMORY_OUT` from alloc) are kept
  where they are cheap but are unreachable: Rust aborts on OOM. `maxmem`/`maxMemory` limits
  still work as in C.
- Timing and data limit come from `crate::util` (`/proc`, see P0-support deviations);
  `port_util.rs` only adapts types and adds the `% g`/`%-9g` flags on top of `util::cfmt`.
- `ApaDdView::dag_size` for `DdManager` counts with a `HashSet` (the trait takes `&self`,
  the visited-flag `dag_size` needs `&mut self`); same count.
- `Cudd_InstallOutOfMemoryHandler` stores the handler in a process-wide `Mutex` (C's global
  `MMoutOfMemory`) and returns the previous one; it is never invoked because Rust
  allocations abort instead of failing.
- `cuddCollectNodes` stores `V::default()` where C stores `NULL` records; `cuddStCountfree`
  only returns `Continue` (records are owned and dropped with the table).
- Group trees: `Cudd_SetTree` takes a tree built in the manager's `MtrArena`. A tree whose
  root covers levels past `size` (e.g. `Mtr_InitGroupTree(0, n)` passed to `Cudd_SetTree`
  after `perm[0] != 0`) makes `Mtr_PrintGroupedOrder` read `invperm` out of bounds in C
  (undefined behaviour); Rust panics with an index error.
- **Stubs** (TODO(G2)): `cuddTreeSifting`, `cuddZddTreeSifting`, `cuddInitInteract` return
  failure (0) after their checks; `Cudd_ReduceHeap`/`Cudd_zddReduceHeap` are otherwise
  faithful (hooks, GC, retry loops, `nextDyn` update). `cuddBddAlignToZdd`/`cuddZddAlignToBdd`
  do only checks and GC. `cuddZddGetNodeIVO` is a `todo!()` for G4.

### P0-support

All of these only change behaviour where C crashes, leaks or has undefined behaviour.

- st: `st_delete` on tables with a non-zero `reorder_flag` unlinks through a stale pointer in C
  after the move-to-front (corrupts the chain unless the entry was first); Rust unlinks correctly.
  CUDD never creates such tables.
- st: `st_strhash` returns `((val < 0) ? -val : val) % modulus`; for `val == INT_MIN` the
  negation overflows (UB; in practice a negative bin index and a heap underflow, found by the
  sanitizer audit, trans-v2-san). Rust takes `val.unsigned_abs() % modulus`, the same value for
  every other `val`, always in range (unit test `st::tests::strhash_int_min_is_in_range` with
  the crafted key `"dOhCPJ"`).
- mtr: `Mtr_FindGroup` dereferences NULL when the range lies after the last child; Rust returns
  `None`. `Mtr_ReadGroups` leaks the partial tree on an unknown flag letter; Rust frees it.
  `Mtr_PrintTree` prints handle numbers where C prints addresses (the C test filters addresses).
  `Mtr_PrintTree`/`Mtr_PrintGroups` take a writer instead of writing to `stdout`.
  `Mtr_ReadGroups`: `fscanf("%s")` into `char attrib[33]` overflows for flag tokens longer than 32
  characters (undefined behaviour), and gcc -O2 removes the following `strlen(attrib) > 32`
  check, so the built libcudd.a accepts some 33-36 character flag strings. Rust follows the
  source and rejects every token longer than 32 (unit-tested in `support_mtr.rs`); the difftest
  skips such inputs.
- epd: `EpdGetString` and `EpdGetExponentDecimal` dereference NULL when `%e` has no `e`
  (decimal mantissa NaN/inf: unrecognised NaNs, or binary exponents near -1074 where
  `pow(10, -324)` underflows); Rust returns the `%e` text / 0.
- apa: `Cudd_ApaPrintExponential` with `precision <= 0` reads `decimal[first + precision]` and
  the digit before it, which for negative enough precisions lie before the array (out-of-bounds
  read). Rust reads digits outside the array as 0 (like the in-range digits before `first`), never
  panics, prints only the exponent (`e+NN`) and returns 1; `first + precision` saturates. `Cudd_ApaCountMinterm` hands out shared or fresh arrays and frees by reference count; Rust
  returns owned copies (same values, same caching rule).
- util: `util_cpu_time`, `util_cpu_ctime`, `util_print_cpu_stats`, `getSoftDataLimit` read
  `/proc` instead of calling `times`/`getrusage`/`getrlimit` (no libc in safe Rust); CLK_TCK is
  taken as 100 (Linux USER_HZ). Without `/proc`, CPU time falls back to a monotonic clock.

### G4a (ZDD algebra)

- `cuddZddGetCofactors2` references `*f1` while computing `*f0 = cuddZddSubset0(..)` and
  dereferences it afterwards. C leaves the fresh `f1` unreferenced; when the subset recursion
  finds it in the unique table it is "reclaimed" (`ref` 0 → 1, `deadZ--` although it was never
  counted dead), so `deadZ` drifts and C's own `Cudd_DebugCheck` fails after `Cudd_zddDivide`/
  `Cudd_zddDivideF`/`Cudd_zddUnateProduct` (repro: `.temp/scratch-g4a/c/dividef.c`). Results
  are unchanged. difftest runs these operations on fresh managers (`run_oneshot`) and counts the
  C failures (`c_dead_count_bug`); Rust must stay clean.
- `cuddCacheLookup2Zdd` skips the reclaim test for a cached `DD_NON_CONSTANT` (core-fix below);
  C dereferences `Cudd_Regular(DD_NON_CONSTANT)` and crashes on the second identical
  `Cudd_zddDiffConst` (repro: `.temp/scratch-g4a/c/diffconst.c`).
- C defect kept (found by X-ergo): `Cudd_zddDiffConst` shares the cache with `cuddZddDiff`;
  `cuddCacheLookup2Zdd` revives a dead cached result (`cuddReclaimZdd`) and returns it with
  ref 0 and no dead count, so a caller that only compares the result (C++ `ZDD::operator<=`)
  leaves a node that the next GC miscounts (`dead count != deleted`, abort). Sequence:
  `d = zddDiff(a, b)`, deref `d`, `zddDiffConst(a, b)`, GC. The obj `Zdd::leq` references and
  releases the result.
- `Cudd_zddIthVar` with a non-identity ZDD order: C tests the *index* against `sizeZ - 1` but
  reads `univ[permZ[i] + 1]`. **C defect kept**: index `sizeZ - 1` at a level above the last
  gets `DD_ONE` as lower part (not the i-th variable function; C is defined here, the port
  follows it, difftest compares it, oracle_g4a expects C's family). **Deviation (C UB)**: an
  index below `sizeZ - 1` at the last level makes C read `univ[sizeZ]`; the port uses `DD_ONE`
  there and difftest skips that case.
- `cuddZddIsop` with `U < L`: C prints the message and calls `exit(1)`; the port prints the same
  message and panics.
- Division by the empty family (`Cudd_zddWeakDiv*`/`Divide*` with `g = 0`): C uses
  `CUDD_CONST_INDEX` as a variable index and attempts a huge allocation (repro:
  `.temp/scratch-g4a/c/oneshot162.c`). The port follows the C code; difftest skips `g = 0`.
- Printed node IDs: `Cudd_zddPrintSubtable`/`cuddZddP`/`Cudd_zddPrintDebug` (pr ≥ 3) print the
  arena index; `Cudd_zddDumpDot` masks pseudo-addresses as C masks addresses (difftest masks
  both, including the bare `"0"` that `%#lx` prints for a zero masked address).
- API shape: `Cudd_zddFirstPath`/`NextPath` return the `DdGen` holding the path;
  `Cudd_zddCoverPathToString` returns an owned `String`; `Cudd_zddIsop` returns
  `(bdd, zdd)`; `Cudd_zddDagSize` takes `&self` (C uses an st table, no marks).
- `Cudd_zddVarsFromBddVars` when ZDD variables already exist: not ported (G4b, see WP row).
- (G4b) That branch is now ported: it builds the permutation and calls `zdd_shuffle_heap` as C does.
- G1a `cuddBddSqueeze`: the two "c-remap" branches call `cuddRef` on the result of a recursive
  call without a NULL check (C would crash on NULL); the port returns NULL there instead.
- G1a `Cudd_bddLICompaction`: the two `st_table`s keyed by pointers and the mark cache
  (`MarkCacheKey` with `MarkCacheHash`/`MarkCacheCompare`/`MarkCacheCleanUp`) are `HashMap`s. C never
  enumerates them (only to free keys), so behaviour is identical.
- G1a `Cudd_bddConstrainDecomp`/`Cudd_bddCharToVect` return `Vec<DdNode>` (C: malloc'ed array).
- G1a `cuddAddNonSimComposeRecur`: C allocates the cofactor arrays with `lastsub` entries but
  indexes them with the index of the top variable, which is `>= lastsub` when an unsubstituted
  variable lies above a substituted one in the order (heap overflow; it crashed the difftest).
  The port sizes the arrays to cover that index and uses the projection function for such
  (never substituted) variables, which gives the documented result.
- G1a `Cudd_addNonSimCompose` C defect, kept: when a substituted function depends on a
  substituted variable, both cofactors w.r.t. that variable recur with the same cache key (the
  replacement relation with the variable abstracted), so the else branch can get the then
  branch's result (f = x1, x1 := x0, x0 := x2 gives 1 instead of x2, in C too). The result then
  depends on cache contents, so C and Rust may differ when slot collisions differ.
### G4b (ZDD reordering)

- `zddReorderPostprocess` adds `(slots - oldslots) * sizeof(DdNode *)` to `memused` with
  unsigned `slots`: when subtables shrink the difference wraps, and `memused` grows by
  `(2^32 - d) * 8`. Reproduced (the core stub subtracted); `reorder_g4b::zdd_reorder_shrinks_subtables`
  compares the change of `Cudd_ReadMemoryInUse` with C.
- `cuddZddTreeSifting` returns `zddTreeSiftingAux`'s 1, so `Cudd_zddReduceHeap(SYMM_SIFT)`
  returns 1, not `1 + symvars` (C confirmed). ZDD `LINEAR`/`LINEAR_CONVERGE` change the
  represented families in C (200/200 probe seeds) and in the port; WINDOW*, ANNEALING,
  GENETIC, EXACT and LAZY_SIFT return 0 as in C.
- `zddFindNodeHiLo` skips subgroups with `low >= sizeZ` before reading `permZ[low]` (C reads an
  uninitialised entry), as G2 does for `ddFindNodeHiLo`.
- Where C reads or writes out of bounds the port panics on the index (e.g. `zddFixTree` leaving
  a group past the last level, then `subtableZ[sizeZ]`). The cases below are excluded by the
  difftest generator, each confirmed on the C side (probes in `.temp/scratch-g4b/`):
  - `Cudd_zddShuffleHeap` neither checks nor updates the ZDD group tree: a permutation that
    splits a group makes the next tree sifting loop forever. Shuffle only without a tree.
  - ZDD reordering updates only the `index` fields of the tree (no `Mtr_ReorderGroups`, unlike
    BDDs), so `low` is stale and siblings are unsorted. `Mtr_MakeGroup` then builds overlapping
    or non-contiguous groups, and group sifting loops forever. `Mtr_MakeGroup` also checks only
    the last included child for a cut, not the next one: a group that partially overlaps a later
    sibling is accepted (`probe_mtr.c`: `(0(0(0,2)4)(3,5)7)`). New groups are only made on a
    consistent tree (`low == permZ[index]`, sorted siblings), never partially overlapping.
  - `cuddZddAlignToBdd` permutes the level blocks `[kM, kM+M)` (`M = sizeZ/size`) of the current
    ZDD order: BDD variable `i` takes the block that holds ZDD variable `i*M`. If two such
    variables share a block, `invpermZ` is not a permutation. `zddFixTree` recomputes only
    `low`, so a group that is not exactly one level block (a user group, or multiplicity groups
    after the number of BDD variables changed) is split. BDD reordering with ZDD realignment
    runs only when neither happens.
  - `Cudd_zddCountDouble` above 2^53 rounds differently after a reordering (summation order),
    so before/after counts are compared with relative tolerance 1e-12 there; C and Rust are
    still compared exactly.
  - `cuddZddSwapping` with RANDOM_PIVOT draws `x = Cudd_Random() % (pivot - lower - 1)` without
    adding `lower`. `cuddZddSymmSiftingConv`'s convergence passes iterate over stale `var`
    entries without the range test of the first pass. Both move variables of other groups
    inside a subgroup, which breaks the `next` rings: `Cudd_zddSymmProfile` or group sifting
    then loop forever. These two methods never run with a ZDD tree.
  - `Cudd_zddIthVar` computes `lower = univ[permZ[i]+1]` and the filler range before its retry
    loops; when `cuddUniqueInterZdd` auto-reorders, it builds an illegal ZDD and later a cycle
    (`probe_ithvar.c`: DebugCheck fails, wrong count, then a crash). No IthVar under ZDD
    auto-dyn.
  - `Cudd_zddPortFromBdd` needs equal BDD/ZDD orders. The cover operations (`Product`,
    `WeakDiv*`, `Complement`, `MakeBddFromZddCover`, `PrintCover`) and `Cudd_zddIsop`
    (`cuddZddGetNodeIVO` uses `cuddZddProduct`) need each pair (2i, 2i+1) on levels
    (2k, 2k+1) with 2i on top (`cuddZddGetCofactors3` uses `level >> 1`; `probe_cover.c`).
    After a reordering these run only when the precondition holds, and never under ZDD
    auto-dyn, where the order can change inside the call.
- The difftest also checks an invariant that holds in C whenever none of the above applies:
  ZDD reordering keeps the variable set of every group (from `index`/`size`).

### G5-approx

- Page-allocated node records (cuddApprox `NodeData`, cuddSubsetHB `NodeData_t` with its minterm/node/
  light-child pages, cuddSubsetSP `NodeDist_t` and queue pages) are `Vec`s; the `Resize*Pages`
  functions are aliases of `Vec` growth. The pointer-keyed `st_table`s/`DdHashTable`s map nodes to
  indices into these vectors. cuddLevelQ is a generic arena-based queue (`DdLevelQueue<T>`, items by
  u32 handle) with the same bucket hash (on `DdNode::ptr`) and the same queue order.
- Decompositions return `(i32, Vec<DdNode>)` (C: `int` + malloc'ed `DdNode ***`); cuddDecomp's
  `Conjuncts` are passed by value.
- C quirks kept and verified against C: `Cudd_SplitSet` leaks references
  (`selectMintermsFromUniverse` returns its result referenced and the callers reference it again;
  node counters equal C's in the difftest; X-cpp measured 53 of 2000 random libcudd calls with
  `m = 1` leaking, the port the same); `ddDoDumpFactoredForm` closes a non-variable else factor
  with `(`; the h2 == NULL failure path of cuddConjunctsAux dereferences twice as in C (memory-out
  only); `Cudd_SubsetShortPaths` with `hardlimit = 1` may exceed the threshold when
  `threshold == numVars` (no subtraction in C) and returns NULL with "All computations are bogus..."
  when the threshold is below the shortest path.
- cuddSubsetHB `StoreNodes` tests `Cudd_IsConstantInt(dd)` on the manager pointer (always false in
  C); the dead test is omitted. `lightChildNodesPointer` starts at 0 where C leaves it
  uninitialized until the counting pass sets it (never read before).
- Where C would continue with an uninitialized pointer or dereference NULL on an impossible path
  (BuildSubsetBdd node missing from the quality table, `cuddUniqueInter`/`Cudd_ReadVars` failing for
  a projection function), the port panics.
- Exports: node names are `DdNode::ptr() / 16` (= arena index; C prints address /
  `sizeof(DdNode)`), masked as in C. Names are `Option<&[&str]>`, so a NULL entry inside `inames`
  (accepted by DumpDot/DumpDDcal) cannot be expressed. Write errors return 0 like C's `EOF` checks.
  `Cudd_DumpDot` lists the nodes of each level in unique-table bucket order, which depends on
  addresses: in the coverage run 63 of 123 dot dumps had a different raw line order than C; after
  canonical renaming (DFS from the outputs) and sorting within each block they are identical. All
  other dumps are DFS traversals and equal to C's text after renaming addresses by first
  appearance. The difftest also dumps ADDs (`Cudd_BddToAdd`, and doubled to 0/2 leaves, for which
  blif and DDcal fail with 0 as in C: 42 such failures in the coverage run, identical).

### G3-add

- Operators of `Cudd_addApply`/`Cudd_addMonadicApply` are the enums `DdAop` (16 operators) and
  `DdMaop` (`Log`) instead of function pointers, so user-defined operators are not supported.
  Each operator has its own `CacheOp` variant (C keys the cache by the function address).
- `cuddBddTransferRecur` uses a `HashMap` instead of a pointer-keyed st table: the table is
  only looked up and, at the end, iterated to deref its values (order irrelevant).
- `Cudd_addWalsh`/`addWalshInt`: C checks `u == NULL` after building `t` (a typo: `u` is
  already checked); Rust checks `t`. Only reachable on allocation failure.
- `cuddAddOuterSumRecur`: C dereferences the results of `cuddUniqueConst`/`Cudd_addApply`
  without NULL checks in the constant case; Rust returns NULL (only on failure/timeout).
- `Cudd_addResidue` with `m < 0`: C's `ALLOC(int, m)` fails; Rust sets `CUDD_MEMORY_OUT`
  and returns NULL without allocating.
- double -> int conversions in `addDoIthBit`/`addBddDoIthBit` emulate x86-64 `cvttsd2si`
  (`INT_MIN` for NaN and out-of-range values; `c_double_to_int` in `util_add.rs`). The
  difftest found the difference on ±inf leaves.
- `Cudd_addHarwell`: C evaluates `1 << (lny - 1)` with `lny == 0` (one column plus right-hand
  sides; shift by -1 is UB). Rust emulates x86 shift-count masking (`wrapping_shl`), which
  `readers_g3` confirms against the C library.
- Readers take a `CFile` (`fscanf` emulation: `%d`, `%lf`, `%Ns`, `%Nc`, `%*`, literals,
  EOF rules) instead of `FILE *`; the variable arrays are `&mut Vec<DdNode>` instead of
  ALLOC/REALLOC'd `DdNode **`.
- `Cudd_bddTransfer` is `dd_source.bdd_transfer(&mut dd_destination, f)`.
- C quirks kept on purpose (all verified against the C library): `Cudd_addResidue` rejects
  only `n < 1 && m < 2`, and `CUDD_RESIDUE_TC` has no effect (the adjustment happens after
  the last use); `Cudd_addEvalConst` looks up the cache with `DD_ADD_EVAL_CONST_TAG` but
  inserts with `Cudd_addEvalConst` as a 2-operand op, so it never hits its own entries;
  `Cudd_addRoundOff` ignores `N` in its cache key; `addMMRecur` keys the cache on (A, B)
  only, so the summation variables of an earlier call leak into later ones (the difftest
  uses one z set per run for this reason).
- Cache-dependent counts: functions that create intermediate nodes which become garbage
  (abstractions, MatrixMultiply, TimesPlus, Triangle, OuterSum, BddToAdd) can leave a
  different number of dead nodes than C when the cache hits differ (the cache hashes C
  addresses vs. Rust handles); results, DagSize and live node counts always agree.
  `addLog` on a non-positive leaf creates NaN constants, which never match in
  `cuddUniqueConst`, so their count is also cache-dependent.
- **Failure inside an operator's terminal case is propagated (C: UB/crash).** C's operators
  return NULL both for "not a terminal case" and when the terminal computation fails:
  `Cudd_addMinus` returns `cuddAddNegateRecur(dd, G)` when F is the zero ADD, which is NULL
  when automatic reordering (or a timeout / termination request) interrupts it; `Cudd_addPlus`,
  `Cudd_addTimes`, `Cudd_addDivide`, `Cudd_addMinus` and `Cudd_addLog` return
  `cuddUniqueConst(...)`, which is NULL on a timeout / termination request.
  `cuddAddApplyRecur` and `cuddAddMonadicApplyRecur` read every NULL as "not terminal" and keep
  recursing with the levels of the old order: the C library segfaults
  (`verif/minus_reorder.c` on `trans-v2-mut`) and the faithful port returned ADDs with wrong
  values. The port keeps the two cases apart internally (`AopTerm` in `add_apply.rs`:
  Terminal / NotTerminal / Failed) and returns NULL from the recursion on Failed, so the
  `reordered` retry loop of `Cudd_addApply`/`Cudd_addMonadicApply` (and of the callers of
  `cuddAddApplyRecur`) recomputes the result. The public operator functions keep the C
  signature (`None` = not terminal or failed). The other 12 operators cannot fail in a
  terminal case. Audit: the two `(*op)` call sites in cuddAddApply.c are the only places in
  the C library where a callback's NULL means "not terminal"; every other `!= NULL` return
  in the ADD files is a cache look-up. Behaviour is unchanged wherever C does not crash.
  Regression test: `cudd/tests/oracle_g3_reorder.rs` (sifting forced inside each of the 16
  operators and Log; values vs. specification and canonicity).
- **Narrowed after the integrator's hold (supersedes the Minus part of the entry above).** A
  NULL from `cuddAddNegateRecur` in Minus's terminal case counts as a failure only if a
  reordering happened during it (`reordered == 1`, or the `Cudd_ReadReorderings` count
  changed: `cuddUniqueInter` reports a reordering followed by a termination request / timeout
  with `reordered == 0`, and the pending levels would still build nodes in the old order) or
  if G is a constant (the failed call was `cuddUniqueConst`; C then recurses into two
  constants and segfaults). A timeout / termination without reordering on a non-constant G
  stays "not terminal", exactly as in C: the recursion continues and can return a correct
  result with `CUDD_TERMINATION` / `CUDD_TIMEOUT_EXPIRED` set. A failed `cuddUniqueConst` on
  two constants (Plus, Times, Divide, Minus, Log) remains a failure (C crashes there).
  Difftest: `difftest/tests/minus_termination_g3.rs` (fire-once termination callback, consulted
  at deterministic points: an empty free list in `cuddAllocNode`, the GC paths of
  `cuddUniqueInter`/`cuddUniqueConst`; cache cannot resize, cases whose miss count reaches a
  `checkWhetherToGiveUp` point would be cache-dependent and are only checked for correctness;
  C runs in child processes because it segfaults on some inputs). Compared with C: NULL status,
  values, DagSize, error code, number of callback calls, DebugCheck, hard counters.
- C defect found by that test, kept (core, not G3): `cuddUniqueConst` increments `keys` and
  `constants.keys` *before* `cuddAllocNode`, so when the allocation fails (termination /
  timeout / memory) the constant table's key count is one too high and `Cudd_DebugCheck`
  reports "wrong number of keys found in the constant table". The port does the same (C and
  Rust agree on it in the difftest). `cuddUniqueInter` counts after the allocation.

### VERIF-2 mutation study: C defects kept

These were found by the retry-after-reordering tests (`cudd/tests/oracle_mutation_gaps.rs`,
`verif/MUTATION_REPORT.md` section 6). The integrator checked each one against the C source.
- `Cudd_addApply(Cudd_addMinus, F, G)` with a reordering inside the call.
  - When F is the zero constant, `Cudd_addMinus` returns `cuddAddNegateRecur(dd, G)` as its
    terminal case. If that call returns NULL because of a reordering, `cuddAddApplyRecur`
    reads it as "no terminal case" and keeps recursing with the old order's levels.
  - C segfaults: `verif/minus_reorder.c` gives SIGSEGV against libcudd (integrator re-run).
  - Fixed in the port by g3fix (merged a7fd7a3): a failed negation after a reordering is
    reported as a failure and the retry loop recomputes (see Deviations/G3-add). C still
    segfaults.
- `Cudd_bddCharToVect`: after a reordering, the clean-up loop releases `vect[dd->invperm[j]]` with
  the new `invperm` (cuddGenCof.c:503), not the slots it filled.
  - C dereferences uninitialised `malloc` memory there.
  - The port releases placeholder slots and leaks the filled ones (4 references in 12 calls).
    The results are correct.
- `cuddAddPermuteRecur` (also behind `Cudd_addSwapVariables`): `var = cuddUniqueInter(..);
  if (var == NULL) return(NULL);` returns without releasing `T` and `E`.
  - The port does the same: 28 references leaked in 12 calls after forced reorderings. The result
    after the retry is correct.

### V-gaps: C defects kept (fault injection and internal APIs)

Found by `difftest/tests/fault_injection.rs` (allocation failure at every point of 60
operations, C and Rust in lockstep) and `difftest/tests/destroy_subtables.rs`. The port does
the same as C in each case, and the tests compare C and Rust on it.
- `cuddAddApplyRecur` / `cuddAddMonadicApplyRecur`: when `cuddUniqueConst` fails inside an
  operator's terminal case (e.g. `Cudd_addPlus` of two constants), the NULL is read as "no
  terminal case" and the recursion goes into the constants' children. C gives SIGSEGV
  (`verif/apply_const_oom.c`, free list cut + `Cudd_SetMaxLive(0)`), the port overflows its
  stack. The fault test creates the constants an operation needs before it cuts the free list.
- `cuddUniqueInterZdd` and `cuddUniqueConst` add to `keys` before `cuddAllocNode`, and do not
  undo it when the allocation fails. After a failed ZDD operation, `Cudd_DebugCheck` and
  `Cudd_CheckKeys` report a keys mismatch in C and in the port.
- References leaked on allocation failure: `Cudd_addTimesPlus` leaks the partial cube when
  `Cudd_addIte` fails; `cuddZddDivide` leaks `r` when `q` or the intersection fails;
  `cuddAddPermuteRecur` (already listed under VERIF-2). `Cudd_CheckZeroRef` gives the same
  count in C and Rust.
- `cuddSwapInPlace` / `cuddLinearInPlace` out of memory: the subtables are left half swapped
  (no rollback). After "cuddSwapInPlace out of memory", only the return value and error code
  are meaningful. Rust-only test: C's `cuddDynamicAllocNode` fails only when `malloc` does.
- `cuddDestroySubtables` dereferences each projection function as soon as its variable passes
  the check. If a later variable of the range is still in use, it returns 0 with the earlier
  projection functions already dead. The next GC frees them while `vars[]` still points to
  them.
- `Cudd_addApply(Cudd_addPlus)` of +inf and -inf gives NaN, and every NaN is a new constant
  (NaN != NaN in `cuddUniqueConst`). `Cudd_addTimes` returns 0 when either operand is 0, so
  0 * inf is 0, never NaN (`difftest/tests/add_inf_leaves.rs`).
- Existing port deviation (no change made): the port's `cuddZddGetCofactors2` holds a
  reference on `f1` while it computes `f0`; C does not. When `f0` fails, C dereferences an
  unreferenced `f1`, so after a failed `Cudd_zddDivide` C counts one fewer referenced node. Under max-memory, C later aborts in GC with "dead count
  != deleted". The fault test compares only success/failure and sizes for a failed ZDivide.

### G1b (cuddSat rest, cuddLiteral, cuddEssent, cuddClip, cuddPriority, cuddSign, cuddSolve, cuddBddCorr, cuddUtil rest)

Only where C has undefined behaviour, or where safe Rust has no equivalent type:

- `computeClauses` (cuddEssent.c): `beforep` orders the end-of-list sentinel (0,+0) before a
  clause whose first literal is `~x0`, so C steps past the sentinel and reads beyond the clause
  array (seen as SIGSEGV in difftest). This can only happen when variable 0 is not the top
  variable of f. The port never selects an exhausted list; in every other case the choice is
  the one `beforep` makes. difftest skips `FindTwoLiteralClauses` on such f (11–16% of calls).
- `Cudd_CofMinterm` on a constant reads `perm[CUDD_CONST_INDEX]` and `values[]` out of bounds in
  C; the port fills the result with the constant's single value. difftest skips constants.
- `bitVectorRead` with a NULL vector or an out-of-range index returns 0 (C reads the heap).
- `Cudd_Decreasing`/`Increasing`: an interrupted (NULL) recursive result is propagated without
  being cached (C caches NULL and would crash on a later hit). Only reachable with timeouts /
  termination callbacks.
- `Cudd_LdblCountMinterm`: C's x87 `long double` is emulated by `util_g1::LongDouble` (64-bit
  significand, round-to-nearest-even, x87 exponent range with denormals, `HUGE_VALL`;
  `LongDouble::OUT_OF_MEM` is `(long double) CUDD_OUT_OF_MEM`). difftest compares the 80-bit
  encoding with C bit for bit (through a 10-line C shim, because Rust FFI has no `long double`).
- `Cudd_bddClosestCube`: `(int)` of the "no pair" distance `CUDD_CONST_INDEX + 1.0` (out of the
  `int` range, UB) follows x86-64 (`INT_MIN`, G3's `c_double_to_int`).
- `Cudd_addXeqy`: C tests `w` instead of `u` after the last `Cudd_addIte` of its loop (then
  references NULL); the port propagates the failure. Unreachable without allocation failure.
- `Cudd_FirstPrime`/`NextPrime`: C's `gen->gen.primes.ub` is kept in `DdGen::stack[0]` (the core
  `DdGen` has no field for it).
- Memo `st_table`s that C only looks up / inserts and finally frees (ShortestPath/LargestCube
  visited tables, CofMinterm, bddCorrelation, FindTwoLiteralClauses, Epd/LdblCountMinterm) are
  `HashMap`s; no iteration order is observable. Hence no `CorrelCompare/Hash/CleanUp`,
  `freePathPair`, `ddEpdFree`, `ddLdblFree`; `bitVectorFree`/`tlcInfoAlloc` are `Vec`/struct
  construction.
- `Cudd_EqualSupNorm` (pr > 0) prints pseudo-addresses (`DdNode::ptr`) like the core's printers.

C behaviour that is reproduced (not a deviation, but surprising; documented for users):

- `Cudd_MinHammingDist`: the memo table is keyed by node only, so a distance truncated by a
  smaller residual bound can be reused under a larger one; the result can be smaller than the
  true minimum when `upperBound` is small (exact when `upperBound > 2 * nvars`). Same in C
  (difftest compares exact values).
- `Cudd_bddClippingAnd`/`ClippingAndAbstract` (results computed at any depth are cached) and
  `Cudd_bddClosestCube` (results computed under any distance bound are cached) depend on the
  computed-table contents, i.e. on node addresses; C's results even vary from run to run (ASLR).
  difftest checks them semantically on both sides instead of in lockstep (over/under-approximation
  of f·g resp. ∃(f·g); minimum distance and every cube minterm in f at that distance). With the
  committed seeds C and Rust happened to return identical results in all cases.
- `Cudd_FindTwoLiteralClauses` merges clause lists sorted by variable index and assumes that
  index order equals level order; with other orders the result is sound but not always the
  complete set of implied two-literal clauses (C behaves the same; difftest compares exactly).
### G2-reorder

All behavioural deviations are places where C has undefined behaviour; everything else
(including the order of `Cudd_Random` calls, `util_qsort` tie orders, free-list use by move
records, and `memused`/peak accounting) is reproduced and checked against C.

- Move lists: `Move` records live in a `Vec` (`MoveList`, last element = C list head) but each
  record still takes a node from the free list (`cuddDynamicAllocNode`) and returns it
  (`cuddDeallocMove`) in C order, so `peak_node_count`/`memused`/chunk allocation match C.
  `None` plays `CUDD_OUT_OF_MEM`/`MV_OOM`, `Some(empty)` plays `NULL`.
- Allocation-failure exits (`cuddSwapOutOfMem`, `cuddLinearOutOfMem`, `MMalloc` NULL paths)
  are kept but unreachable (Rust aborts on OOM). `DD_STATS`/`DD_DEBUG`/`DD_VERBOSE`-only code
  (counters, printouts, `cuddSymmCheck`-style assertions) is not ported; DD_DEBUG checks
  became `debug_assert!` where cheap.
- Groups past the existing variables (`Cudd_MakeTreeNode` allows `low + size > size`): C reads
  `perm`/`invperm` past the variables in use (uninitialised entries or past the array) in
  `ddFindNodeHiLo`, `Mtr_ReorderGroups(table->tree, table->perm)` (cuddTreeSifting),
  `ddCheckPermuation`/`ddUpdateMtrTree` (Cudd_ShuffleHeap). Rust uses `Cudd_MakeTreeNode`'s own
  convention (position == index) for those levels and skips subgroups with `low >= size` in
  `ddFindNodeHiLo`. The difftest creates the group variables before reordering, so C never
  reads uninitialised memory there.
- `cuddInsertSubtables` (core, faithful) does `tree->size += n` even when the root already
  extends past `size`; a later `Cudd_ShuffleHeap` then makes C's `ddCheckPermuation` read
  uninitialised `invperm` entries (segfault observed). The G2 difftest defines groups after
  `Cudd_bddNewVarAtLevel` insertions, and moves a group whose level range
  `perm[low] .. perm[low]+size` would pass the last level so that it ends there (fresh-seed
  runs showed C printing uninitialised `invperm` values in `Cudd_PrintGroupedOrder` otherwise).
- `ddWindowConv2` with `high - low < 1` recurses forever in C; Rust returns `ddWindow2`'s
  answer (0).
- cuddGenetic: `roulette` computes the first spin from `wheel[numvars-1]` (C quirk, kept); with
  a user population smaller than the number of variables this reads past the array (UB, the
  difftest saw a different order); Rust then uses `wheel[popsize-1]` and the difftest keeps
  `population >= nvars`. The computed table is an `StTable<Vec<i32>, i32>` keyed by a copy of
  the row (C keys by pointer into `storedd`, hashing/comparing contents; rows are never modified
  while they are keys, so lookups agree). `array_hash` wraps on overflow (signed overflow in C).
- cuddExact: the "skip unused variables" test reads level `j+lower-1`, i.e. `subtables[-1]`
  when `lower == 0` and `j == 0` (valgrind: invalid read at cuddExact.c:241 in every exact run);
  Rust treats that level as used. Flipping this convention changed no difftest result. Because
  the test looks at the wrong level, unused variables inside the range can produce more subsets
  than `getMaxBinomial(size - unused)`: C writes past its subset matrix (`updateEntry`, segfault
  observed); Rust grows the matrix. The same mis-skip can drop a needed subset, so C's exact
  reordering is not always optimal with unused variables (seed 3 of `exact_with_unused_variables`:
  23 vs sifting's 22); Rust reproduces this (40 golden results from C, identical). The difftest
  references every projection function in Exact runs so that no variable is unused.
- Harness only: core's `gen_op` `Op::Tree(0)` calls `Mtr_MakeGroup` on the installed tree,
  which leaves the group `index` unset; after a reordering `bddFixTree` places such groups from
  a meaningless index (C asserted in `Mtr_PrintGroupedOrder`, and with seed 30000090 C's
  `Cudd_ReduceHeap` never returned; located with progress prints, the Rust call was not reached).
  G2 runs filter `Op::Tree(0)` and `Op::Tree(2)` (FreeTree) on both sides.
- Linear sifting changes the represented functions by an affine bijection of the inputs (as in
  C); the difftest checks C/Rust equality of results, the linear matrix (`Cudd_ReadLinear`,
  `Cudd_PrintLinear`) and invariance of minterm counts instead of unchanged truth tables.

### G2-reorder: API for G4 (ZDD reordering) and later packages

`pub(crate)` in `cudd::reorder`: `Move`, `MoveList`, `IndexKey`, `dd_unique_compare`,
`CUDD_SWAP_MOVE`/`CUDD_LINEAR_TRANSFORM_MOVE`/`CUDD_INVERSE_TRANSFORM_MOVE`,
`DdManager::{cudd_dynamic_alloc_node, cudd_new_move, cudd_free_moves, cudd_next_high,
cudd_next_low, cudd_swap_in_place, cudd_sifting, cudd_swapping, cudd_bdd_align_to_zdd,
dd_reorder_preprocess, dd_reorder_postprocess, dd_shuffle, dd_sift_up, reordering_time_exceeded}`,
and the unique-table link helpers `Link`, `link_get`, `link_set`, `find_link` (the C
`DdNodePtr *previousP` idiom). `Cudd_ReduceHeap` calls `cuddZddAlignToBdd` (core stub) when
`realign` is set and `cuddBddAlignToZdd` is ported; `cuddZddTreeSifting`/`zddShuffle` in
`zdd_reord.rs` remain G4's. `cudd::interact`: `cudd_set_interact`, `cudd_test_interact`,
`cudd_init_interact` (manager field `interact: Vec<u64>`); `cudd::linear`: `linear: Vec<u64>`
persists across reorderings as in C.
- nanotrav (G7): where C dereferences NULL (a missing second network for `-clip`/`-dontcares`,
  a NULL BDD in an output, a NULL `Ntr_buildTR` result, an unchecked package result in
  ntrShort.c/ntrMflow.c, `-cofest -dumpfile` on a constant), the port fails cleanly (`return 0`,
  exit status 2) instead. Option values are read with glibc `strtol`/`strtod` semantics
  (`atoi`/`atof` on overlong numbers saturate like glibc); a missing option value prints
  `option: (null) is not defined` and the usage text, where C reads `argv[argc]`. NULL names print
  as `(null)` like glibc. Non-UTF-8 bytes in BLIF names are read lossily. `Ntr_maximum01Flow`
  allocates `MAXLAYER + 1` layers (C writes `neW[MAXLAYER]` out of bounds before exiting).
  `Cudd_EstimateCofactorSimple` gets the manager as an extra argument (the port needs it to read
  nodes).

### V-audit (core rare paths; items not documented elsewhere)

Found in the line-by-line audit of cuddTable, cuddRef, cuddCache, cuddReorder (core part),
cuddInit, cuddLCache, cuddAPI thresholds and cuddBddIte; tests in `difftest/tests/audit_core.rs`.
- Fixed: hook lists (see Design issues, V-audit core-fix).
- C defect kept (now tested): `cuddUniqueInterZdd` increments `keysZ` and the subtable `keys`
  before `cuddAllocNode` and does not undo them when it fails (`CUDD_MAX_MEM_EXCEEDED`,
  `CUDD_TOO_MANY_NODES`), like `cuddUniqueConst` (G3 note). `Cudd_DebugCheck` ("wrong number of
  total nodes in ZDD") and `Cudd_CheckKeys` then fail identically in C and the port
  (`audit_random_rare_configs`, salts 1-5 x50: 11 of 2500 cases).
- C undefined behaviour (tests stop ZDD steps there): when `cuddZddInitUniv` fails inside
  `cuddResizeTableZdd` (memory limit), C frees `univ` (`FREE` sets it to NULL) with `sizeZ`
  already grown; the next `Cudd_zddIthVar` reads `univ[..]` through NULL (segfault seen, salts 1
  and 4 x50). The port panics on the missing universe (`unwrap`). `Cudd_CheckZeroRef` then reports
  1 on both sides (it still expects the universe's two references to the constant one).
- C defect kept, not reached by a test: `ddResizeTable` / `cuddInsertSubtables` roll back a
  partial variable creation with `Cudd_IterDerefBdd` + `cuddDeallocNode` on projection nodes that
  are still linked in their subtables and without fixing `keys`; a later lookup or GC walks a
  node that is on the free list. Reachable only when `cuddUniqueInter` fails while creating
  several variables at once (memory or node limit, termination).
- C defect kept, not reached by a test (time-dependent): `ddReorderPreprocess` calls
  `cuddGarbageCollect(table, 0)`, which returns 0 without collecting when the time limit has
  expired; reordering then runs with dead nodes in the table.
- C behaviour kept (tested, `autodyn_none`): `Cudd_AutodynEnable(CUDD_REORDER_NONE)` with the
  threshold reached makes `Cudd_ReduceHeap` return 0, so `cuddUniqueInter` sets `reordered = 2`
  and the operation returns NULL with no error code.
- Debug-build difference on corrupted counts only: the port decrements `keys`/`dead` with plain
  `-=` (GC per-subtable `keys -= deleted`, table.rs:480-517; `cuddReclaim`/`cuddReclaimZdd`
  `dead -= 1`, refs.rs:296-340; `cuddDestroySubtables` table.rs:1412), which panics on underflow
  in debug builds where C's unsigned arithmetic wraps. It needs counts that are already wrong
  (C then usually ends in `ddReportRefMess`).
- Unreachable guards: the GC free-list rebuild skips `sentry->next = NULL` when no node was
  freed into the list (`sentry` NULL, table.rs:539; C would write through NULL, but GC only gets
  there with dead nodes); `cuddZddFreeUniv` skips the dereference of an empty universe
  (init.rs:130; C reads `univ[0]` of a zero-length array).
- `cuddSwapInPlace` out of memory (reachable only through the arena limit, PERF): the port puts
  the taken `xlist`/`ylist` back, which is C's in-place state (C keeps working on the subtables'
  own arrays); both leave the half-swapped level as it is. The doc comment of
  `swap_out_of_mem` still says "unreachable".

### G6-dddmp

Faithfully replicated C bugs (each one is visible in the tests and identical on both sides):
- Storing a BDD or an ADD unlinks the stored nodes from the unique tables for numbering and
  relinks constants with `next` cut (`RestoreInUniqueRecurBdd`/`Add` set `next = NULL`), so
  constant-table chains lose their tails and later DebugCheck/CheckKeys report errors (X-ergo:
  with 4000 constants an ADD store duplicates 9 of them at the next lookup). The obj stores save
  and restore the constants' `next` fields.
- Loading an ADD (e.g. `exp/1.add`) leaves a wrong dead count in a subtable ("difference=1"),
  in C and in Rust. Cause (found by X-ergo): `DddmpCuddDdArrayLoad` does `Cudd_Ref(var)`,
  `Cudd_addIte(var, T, E)`, `Cudd_RecursiveDeref(var)`, `cuddRef(result)`; when the result is the projection node and nothing else holds it, the deref kills it and
  `cuddRef` revives it without a reclaim, so the dead count stays one too high (C aborts at the
  next GC). The obj layer holds the projection nodes during ADD loads.
- A binary load never references the constant one but dereferences it at the end: each binary
  load lowers its reference count by one (after a few loads in one manager C frees the constant
  one and crashes; the difftest compensates with a `Cudd_Ref` on both sides). The obj loads
  count the terminal entries (`dddmp_cudd_dd_array_load_counting`) and give the references back.
- CNF load: root clause ranges overlap (`toLine = rootids[i+1]`), so some clause BDDs are
  dereferenced twice; mode 2 returns unreferenced roots; mode 0/1 leak. DebugCheck fails
  afterwards in both (test6/test7 of testdddmp, compared with C).
- Root matching by names looks the name up but then uses `rootids[i]` (file order).
- Variable matching by auxids builds `invauxids[varmatchauxids[ids[i]]]`, correct only when the
  file support contains every target variable.
- `Dddmp_cuddBddArrayStoreCnf` can write `.nsuppvars` larger than the number of `.ids` (C then
  reads uninitialised memory when reloading); `Dddmp_cuddBddDisplayBinary` decodes the
  `.rootnames`/`.nodes` lines as node codes and reads an int for `T`/`E` codes `TERMINAL`;
  `WriteByteBinary`/`ReadByteBinary` errors are never detected (callers compare with EOF);
  a failure after numbering leaves nodes unlinked from the unique table.
- Text stores with `.varinfo` auxids/names but no auxids/names given write node lines without
  them, which C cannot read back.

Deviations (only where C has undefined behaviour, crashes or depends on addresses):
- Prefix/BLIF/SMV node names are `node<hex arena index>` instead of `node<hex address/32>`;
  the difftest compares these files after renaming the names in order of appearance. The `st`
  visited table of these functions is a `HashSet` (membership only).
- `Dddmp_cuddBddArrayStore`: for a `NULL` root name C allocates `rootnames[i]` but writes
  `ROOT<i>` into `rootnames[ids[i]]`; the port writes it into `rootnames[i]`.
- `Dddmp_cuddBddLoadCnf` with several roots dereferences `*rootsPtrPtr[i]` (out of bounds);
  the port uses `(*rootsPtrPtr)[i]`.
- A NULL root (`id 0`) is returned as a NULL handle without `cuddRef(NULL)`; a NULL header is a
  failure instead of a crash; a NULL result of `Cudd_bddIthVar`/`Cudd_bddIte`/`Cudd_addIte`
  in `DddmpCuddDdArrayLoad` takes the failure path (C passes it on and crashes); an
  out-of-range variable position (files described in the last bullet above) gives -1 instead
  of an out-of-bounds read of `convertids`, so the load fails; in `DddmpCnfClauses2Bdd` a NULL
  result panics. A CNF file with a constant root (root id -1) makes C read `rel[-2]`; the port
  panics with an index error. `2*(-1)+1` allocations (CNF of constant roots, where C exits in
  the out-of-memory handler) are clamped to 0.
- C stdio: input files are read into memory (`DddmpFile` emulates `fscanf` `%d/%s/%*s`,
  `fgets`, `fread`, `feof` with glibc semantics, `%d` saturating like `strtol`); outputs are
  `&mut dyn Write`. The CNF store's `fgetpos`/`fsetpos` rewrite of the header is done in an
  in-memory buffer copied to the destination at the end. `c_atof` has no hexadecimal floats.
  Names are converted with lossy UTF-8. Diagnostics print the Rust `file!()`/`line!()`.
- Binary node codes: C leaves the `Unused` bit of `struct binary_dd_code` uninitialised; the
  port writes 0. All binary files written by C in the tests have it 0 (byte-identical).
- C defect, guarded in the difftest: `Dddmp_cuddBddDisplayBinary` decodes the `.rootnames`/
  `.nodes` header lines as node codes; when those bytes contain five consecutive continuation
  bits, `DddmpReadInt`'s plain `assert(i<4)` (dddmpBinary.c:226) aborts the process, even on a
  binary file C wrote itself (salt 2718 seed 2803). The port keeps the assertion as a panic; the
  harness calls Rust first under `catch_unwind` and does not call C when it panics
  (`display_binary_c_aborts`, 1 per 300 seeds at salts 2718 and 60606).
- CNF load, harness note: with overlapping root clause ranges (`toLine = rootids[i+1]`), every
  root but the last also gets the first clause of the next root (e.g. stored roots x7, x6 load
  as x6&x7, x6 in C and Rust). The difftest compares all loaded roots with C's, but only the last
  one with the stored function (salt 4242 seed 4491 had compared all of them).
### X-cpp (RAII layer)

- Errors: every method for which C++ calls `checkReturnValue` returns `Result<_, CuddError>`;
  the handlers (`fn(&str)`) are still called with the C++ messages, the default handler does
  nothing (the `Err` replaces the exception). Operators panic. Mixing managers calls the handler
  and panics; `==` across managers is `false` (C++ throws).
- C++ bugs fixed: `Cudd::Xeqy(vector<ADD>)` passes `x` twice; `IteConstant`/`EvalConst` wrap
  `DD_NON_CONSTANT` and `Cudd_Ref` it (now `Option`); `Cudd::Read(.. vector<BDD>& y ..)` bounds
  `y` by `x`'s length.
- `testobj`: `test_obj.test.in`'s sed filter is invalid (`-e /[0-9][0-9]* ms//`), so the C
  harness always passes; the port applies the intended filter against the C binary's output, which
  differs from `test.out` at line 82 (`EpdPrintMinterm` prints no newline). Filtered lines 590/598 (the
  "empty DD." exceptions, which cannot happen in Rust) are emulated; `bddVar(13)` reproduces the side
  effect of the pending `Cudd_zddDumpDot` on the BDD variable count. C's own `Cudd_CheckKeys`
  reports "Wrong number of total keys" after the out-of-memory test; the port reproduces it.
- No empty DD: `BDD()`, `ADD()`, `ZDD()`, `DD::operator bool` are not ported.
- `Add::value()` (`Cudd_V`) added; C++ has no accessor.

### PERF

- The node arena is limited to `DD_MAX_ARENA_NODES` = 2^28 nodes (5 GiB of nodes), because handles
  are `index << 4 | complement` in a `u32`. Reaching the limit takes C's failed-`ALLOC` path in
  `cuddAllocNode` and `cuddDynamicAllocNode` (callbacks, stash, `CUDD_MEMORY_OUT`). C has no such
  limit; before, the Rust handles silently wrapped beyond 2^31 nodes.
- Computed-table entries keep 32-bit keys (16 bytes instead of C's 32). Lossless under the limit above.
### G7-tests (testcudd.c, testextra.c)

- testextra's `testTimeout` handler `longjmp`s out of `Cudd_bddAnd`. The port's handler sets a
  flag; the CUDD call returns NULL and the code checks the flag after every call of the protected
  region and continues at the `setjmp` branch (same `f`/`clause` state as C).
- `%Lg` of the `long double` count: exact formatter in testextra (`fmt_lg6`, from the x87 bits,
  round half to even); identical to glibc on 200000 random values (scratch check).
- testcudd: `-g` values outside 0..9 (C stores any int in the enum) are rejected with the usage
  message; `-p 3` node IDs are arena indices (C: address / sizeof(DdNode)); the C program's
  `fopen("/dev/null")` for `pr == 0` is `std::io::sink()`.
### X-cpp (update, xcpp2)

- `ZDD::DiffConst` returns `Option<Zdd>` (C++ wraps `DD_NON_CONSTANT`); `Some(empty)` means
  inclusion.
- Two-way decompositions: C returns a single piece for a trivial decomposition and C++ then
  throws "Unexpected error."; Rust returns the piece with one (conjunctive) or zero
  (disjunctive).
- `Cudd_SplitSet` leaks references in C (libcudd: 53 of 2000 random calls with `m = 1`, final
  `Cudd_CheckZeroRef` 63; reproduced by the port). `split_set` is tested for its contract only.
- `Cudd_SubsetShortPaths` (and `SubsetCompress`/`SupersetCompress`) give up with
  `CUDD_INTERNAL_ERROR` ("All computations are bogus") for thresholds below the shortest path
  length, as in C.
- The termination callback is wrapped by `cudd::obj`: a panic in it is caught, the operation is
  told to terminate, and the panic is resumed after the operation has returned. Callbacks and
  output writers cannot call `cudd::obj` (it panics with "the manager is already in use").
  A callback or writer that owns a `Cudd`/DD of its manager forms an `Rc` cycle; the manager is
  freed only after `unregister_termination_callback` (documented; not fixable without changing
  the API).

### X-capi (C ABI layer)

- Name arrays (`inames`, `names`) of the dump/print functions are read only at the indices of the
  variables of the reachable nodes (`ffi::used_indices`), as C does; cuddObj's testBdd5 passes 4
  names in a 14-variable manager. A `NULL` entry inside a name array becomes `""` (C prints the
  index for `Cudd_DumpDot`): the Rust API takes `&str` names.
- Unsupported in C callers (abort with a message): user-defined `DD_AOP`/`DD_MAOP` operators in
  `Cudd_addApply`/`Cudd_addMonadicApply` (the port dispatches on the `DdAop` enum; the cudd.h
  operators work), user-defined `DD_PRFP` in `Cudd_PrioritySelect`, more than 8 user hooks per
  manager, `Cudd_bddTransfer` with source == destination, `MtrNode *` built with the C mtr library
  (trees must come from `Cudd_MakeTreeNode`/`Cudd_ReadTree`).
- Out-of-memory callbacks (`Cudd_RegisterOutOfMemoryCallback`, `Cudd_InstallOutOfMemoryHandler`) are
  recorded and returned but never called: Rust aborts on allocation failure.
- `Cudd_SetApplicationHook`/`Cudd_ReadApplicationHook` and the C timeout handler are kept by the shim
  (the Rust manager holds Rust values there).
- `Cudd_DumpDot` lists nodes in a different order (st iteration over pseudo addresses, see Design
  issues); the C++ comparison sorts the lines of each `digraph` block. BLIF names are compared after
  renaming address-named nodes by first appearance (`capi/ctests/normalize.py`).
- Programs that dereference `DdNode *` or `DdManager *` (cuddInt.h) cannot use the shim: the
  pointers are fake and non-canonical, so a dereference faults. cuddObj.cc includes cuddInt.h but
  only reads `node->ref` in verbose mode (verbosity > 2), so testobj/testmulti work.
- Misuse that C tolerates can panic in the Rust port (debug build): e.g. `Cudd_RecursiveDeref` on a
  ZDD node underflows `dead` (`cudd_reclaim_zdd`, refs.rs) where C silently corrupts its counters.
- testcudd.c (blocked): reads/writes `DdManager` fields (`size`, `vars`, `perm`, `invperm`, `keys`,
  `slots`, `minDead`, `cacheSlots`, writes `groupcheck`), walks the raw `dd->cache` array, reads
  `node->index`/`->ref`, `cuddV`, `DD_ONE`/`DD_ZERO`, and calls `cuddUniqueInter`,
  `cuddHeapProfile`, `cuddCacheProfile`, `cuddDestroySubtables`.
- nanotrav (blocked): main.c/ntr.c read and write about 15 `DdManager` fields (`siftMaxVar`,
  `siftMaxSwap`, `recomb`, `populationSize`, `numberXovers`, `arcviolation`, `symmviolation`,
  `maxGrowth`, `nextDyn`, `tree`, `countDead`, `err`, `size`, `sizeZ`), uses `cuddRef`, `cuddT`,
  `DD_ONE`/`DD_ZERO`, `->index` on DD nodes, `cuddTimesInDeathRow`, and the dddmp C API
  (`Dddmp_cuddBddStore`/`Load`), which the shim does not export (dddmp.h layer not done). st/util
  are plain C and could be linked from `src_c`.
- dddmp tests (not done): testdddmp.c includes dddmpInt.h and needs a C ABI for dddmp.h (~50
  functions over `cudd::dddmp`); same approach as cudd.h, not started.

### V-stress (stress regimes)

No deviation introduced; one port deviation fixed (core-fix `e56faad`, see Design issues). C bugs
found or confirmed under stress, each kept faithful in the port (same observable state as C, checked
by a C == Rust reproducer) unless noted, and the affected operations skipped where the harness needs
it:

- `ddReorderPreprocess` (cuddReorder.c:1783; also `zddReorderPreprocess` cuddZddReord.c:1343,
  cuddReorder.c:1227, cuddZddReord.c:340) ignores a failed `cuddGarbageCollect`: if a pre-GC hook
  vetoes the GC, the reordering swaps subtables that still hold dead nodes, the dead counts go wrong
  (`Cudd_DebugCheck` itself segfaults in `debugFindParent`) and the next GC aborts.
  `stress_hooks::c_bug_gc_veto_inside_reordering`.
- `Cudd_addResidue` leaks its projection function `var` when `Cudd_addIte` fails
  (cuddAddWalsh.c:215-224). `stress_hooks::c_bug_add_residue_leaks_var_on_failure`.
- `addWalshInt` tests `u` instead of `t` (cuddAddWalsh.c:357-365, already under G3-add): reachable
  through any failure inside it, e.g. a vetoed reordering, not only allocation failure (C segfaults;
  the port tests `t`).
- `Cudd_SolveEqn` (cuddSolve.c:122-125) retries after a reordering without releasing the components
  `G[j]` stored by the interrupted attempt: leaked references (15 of 40 thresholds in the reproducer).
  `stress_autodyn::c_bug_solve_eqn_leaks_components_on_reordering`.
- `Cudd_addMinus` calls `cuddAddNegateRecur` inside the apply operator (cuddAddApply.c:318); a
  reordering there leaves an orphan node whose reclaim underflows the dead counter (C: DebugCheck
  failure, later abort or wrong ADD values; port: same, a debug build panics in `cudd_reclaim`,
  refs.rs). `stress_autodyn::c_bug_add_minus_negate_reordering`.
  Since the merge of trans-v2 (G3 core-fix `93c7030`: a failed negation after a reordering is
  treated as a failure) the port stays clean on that reproducer (DebugCheck 0, values right, same
  keys as C); the test now asserts C corrupted, Rust clean.
- `cuddAddPermuteRecur` leaks T and E when the projection function cannot be created
  (cuddCompose.c:1077). `stress_autodyn::c_bug_add_permute_leaks_on_reordering`.
- `cuddAddNonSimComposeRecur` calls `Cudd_addIthVar` inside the recursion (cuddCompose.c:1494),
  whose retry loop swallows the reordering: C crashes on a NULL entry; the port returns NULL, a wrong
  result or panics on a bounds check (cudd_int.rs, via add_ite.rs), memory-safely
  (`nonsim_compose_reordering_inside_recursion`, Rust only). The comment "Unreachable" in compose.rs
  is not accurate.
- `cuddBddSqueeze` c-remap branches do not NULL-check the recursive result (cuddGenCof.c ~2063,
  ~2086): C segfaults under linear sifting (Cudd_SupersetCompress); the port returns NULL (already
  in gen_cof.rs).
- `Cudd_bddCharToVect` clean-up after a reordering uses the new `invperm` on an uninitialized array
  (cuddGenCof.c:502-504): C memory corruption; the port (NULL-initialized vector) decrements the
  sentinel slot (gen_cof.rs:294-296).
- `Cudd_DumpDDcal` computes its identifier mask (cuddExport.c:745-759) before
  `Cudd_VectorSupport` (line 771), which can reorder: colliding identifiers, address-dependent.
- `BuildConjuncts` (cuddDecomp.c:1881-1886) dereferences `factorsNv->g` and `factorsNnv->h` a
  second time when the last `cuddBddIteRecur` fails (already released at 1878-1879): C aborts.
- `cuddUniqueConst` increments `keys` before `cuddAllocNode` and does not restore it on failure
  (cuddTable.c:1570-1574): permanent CheckKeys drift of 1 per failure under node limits.
  `stress_limits::c_bug_unique_const_key_drift`.
- `cuddHashTableResize` rehashes one-key local-cache entries with `ddLCHash2(k,k)`
  (cuddLCache.c:1346) but `Insert1`/`Lookup1` use `ddLCHash1(k)` (762, 800): entries are lost after
  a resize, depending on pointer bits, so C and the port (handles) recompute different subresults in
  permute/vector-compose; under autodyn this can shift a reordering. Port faithful (lcache.rs:404).
- Linear sifting breaks the variable/cube preconditions of many functions (Cudd_Support "does not
  reorder" comment is false there; SubsetWithMaskVars cuddUtil.c:1719, SolveEqn cuddSolve.c:213 out
  of bounds / port panics on a bounds check in solve.rs, MaximallyExpand, SplitSet's
  `mintermsFromUniverse` recurses until the stack overflows, cuddSplit.c:564).
- C quirks (kept): automatic reordering with fewer than 10 live nodes makes the operation return
  NULL without an error code (cuddReorder.c:142); a vetoed reordering does the same (`reordered = 2`,
  cuddTable.c:1201); `Cudd_BddToAdd` never calls the timeout handler (cuddBridge.c:318).
- Not comparable: ZDD reordering (`cuddZddTreeSifting` is still the G4b stub), so the hook fuzz does
  not compare ZDD orders.
- Harness notes: C is not reproducible run to run under autodyn with the lossy computed table (it
  hashes addresses); `stress_autodyn` re-runs a mismatch with heap spacers and attributes it to C only
  if C's own log changes or the re-run passes (observed: Window3 seed 551001653; salts 4, 5, 8 once
  each). A storm (next reordering at `keys + d`) livelocks an operation that needs more than `d`
  new nodes (every reordering flushes the cache), so storms stay >= 24. Fixed in the shared G1b
  harness: `AddXeqy` referenced each `Cudd_addIthVar` result only after creating all of them.

Large problems (`target/release/stress large-cmp <workload> <method|none> [next]`, release
build, each side in its own process; time = manager creation to last result, single run per side, no
repetitions (light other activity on the machine); peak RSS = `VmHWM` of the process, which includes about 20 MB (Rust)
/ 40 MB (C, larger initial tables) of baseline; "counters" = keys, dead, GCs, peak live nodes,
reorderings and final order all equal; with `STRESS_LARGE_MAXMEM_MB=96` the unique table stops
growing early and GCs run: adder-bad:18 2 GCs, mult:11 4 GCs on both sides):

| workload | reordering (from 4000 live nodes) | vars | peak nodes | reorderings | C time | Rust time | C peak RSS | Rust peak RSS | results | counters |
|---|---|---|---|---|---|---|---|---|---|---|
| adder-bad:16 | none | 32 | 688828 | 0 | 168 ms | 157 ms | 77 MB | 46 MB | equal | equal |
| adder-bad:18 | none | 36 | 2753268 | 0 | 1273 ms | 836 ms | 202 MB | 126 MB | equal | equal |
| mult:10 | none | 20 | 902426 | 0 | 382 ms | 258 ms | 107 MB | 58 MB | equal | equal |
| mult:11 | none | 22 | 2870798 | 0 | 1114 ms | 1173 ms | 198 MB | 113 MB | equal | equal |
| queens:9 | none | 81 | 169652 | 0 | 148 ms | 124 ms | 49 MB | 27 MB | equal | equal |
| cnf:36:160:3:20:4 | none | 36 | 509978 | 0 | 379 ms | 302 ms | 70 MB | 38 MB | equal | equal |
| adder-bad:18 | sift | 36 | 7154 | 2 | 24 ms | 15 ms | 43 MB | 24 MB | equal | equal |
| adder-bad:20 | sift | 40 | 7154 | 3 | 23 ms | 17 ms | 43 MB | 24 MB | equal | equal |
| mult:11 | sift | 22 | 908558 | 12 | 23055 ms | 18975 ms | 71 MB | 58 MB | equal | equal |
| mult:11 | symm | 22 | 908558 | 12 | 31006 ms | 22795 ms | 72 MB | 58 MB | equal | equal |
| mult:10 | group | 20 | 318864 | 10 | 1787 ms | 1865 ms | 43 MB | 38 MB | equal | equal |
| queens:9 | sift | 81 | 172718 | 5 | 1045 ms | 1552 ms | 43 MB | 27 MB | equal | equal |
| cnf:36:160:3:20:4 | sift | 36 | 41902 | 10 | 132 ms | 203 ms | 43 MB | 24 MB | equal | equal |
| cnf:40:200:3:16:3 | win3 | 40 | 62342 | 4 | 48 ms | 39 ms | 43 MB | 25 MB | equal | equal |
| mixed:30:4000:7 | linear (from 2000) | 30 | 7154 | 0 | 16 ms | 9 ms | 43 MB | 24 MB | equal | equal |
| mult:12 | none | 24 | 5434996 | 0 | 6633 ms | 4019 ms | 579 MB | 309 MB | equal | equal |
| adder-bad:18 | none, 96 MB budget | 36 | 1967350 | 0 | 1330 ms | 1308 ms | 118 MB | 81 MB | equal | equal |
| mult:11 | none, 96 MB budget | 22 | 1602496 | 0 | 1183 ms | 1032 ms | 93 MB | 56 MB | equal | equal |
| cnf:36:160:3:20:4 | none, 96 MB budget | 36 | 509978 | 0 | 211 ms | 173 ms | 39 MB | 22 MB | equal | equal |
| queens:9 | none, 96 MB budget | 81 | 169652 | 0 | 74 ms | 63 ms | 18 MB | 12 MB | equal | equal |
- VERIF-1, C defects kept (pinned by `cudd/tests/verif_c_defects.rs`):
  `Cudd_Prime` tests divisors while `(unsigned)(i * i) <= p`; above 65535^2 the square wraps, so
  every prime there is rejected and the search wraps past 2^32: `Cudd_Prime(4294967291) == 1` in
  libcudd.a and in the port (also `Cudd_Prime(2) == 3` and `Cudd_Prime(0) == 1`). Unused near
  2^32 inside CUDD. `Cudd_ApaIntDivision` (deprecated in C) divides through `double`: with
  2-digit dividends the quotient digit can round up to 2^32 and wrap to 0
  (`0xfffffffe_ffffffff / 0xffffffff` gives q = 0, r = 0 in C and Rust); found by the Kani
  harness `apa_int_division_exact`. Not called inside CUDD (only by `Cudd_ApaCompareRatios`).
- V-stress round 2 (ZDD reordering, after G4b): `difftest/tests/stress_zdd.rs` runs the G4a ZDD
  lockstep runner under the stress configuration (additive lines in `ops_g4a.rs`:
  `stress::cfg` init/skip/quit hooks, `zdd_extra_vars` adds 2-8 BDD variables to the random
  shape): automatic ZDD reordering inside ZDD operations for all 8 `cuddZddTreeSifting` methods
  with storms (re-armed at node count + 1..6), vetoing GC/reordering hooks, and `Cudd_SetMaxLive`
  limits 40-400 with and without ZDD autodyn; hook logs (keys, dead, ZDD node count, permZ) and
  final checks equal C. Skipped under ZDD autodyn, as in G4b: `Cudd_zddIthVar` (stale `lower`),
  the cover operations and the port functions (order preconditions). `stress_hooks` fuzz now
  builds ZDDs (unions) and runs ZDD reorderings with 4 methods, comparing permZ and the ZDD node
  count. No new divergence and no new C defect; salts 0-7, 77, 9001 (stress_zdd, stress_hooks),
  scale 10 at salts 0 and 9001 (about 1000 ZDD reorderings in operations and 390 under veto per
  run). `run_hooks` (core-fix `e56faad`) already covers ZDD reordering: C calls hooks only in
  `Cudd_zddReduceHeap` (cuddZddReord.c:160/:228; cuddZddSymm/Lin/Group call none), and G4b's
  `zdd_reduce_heap` uses `run_hooks` for both.
- V-stress oracle fix (integrator hold on 74ecb18, `CUDD_DIFFTEST_SALT=84001`, not a port bug):
  `stress_timeout` under autodyn asserted "retry == reference" for every output, but the retry
  starts from the order the interrupted run left (sifting is also cut short by the time limit,
  cuddReorder.c:492, so that order is clock-dependent), and `mixed`'s constrain/restrict results
  (and everything computed from them) depend on the order. Now `Vm::order_dep` marks those
  outputs; under autodyn only the unmarked ones are compared with the reference, the marked ones
  (and a `CUDD_TOO_MANY_NODES` retry failure of a limit operation) C retry vs Rust retry whenever
  both start from the same state (failure, counters, perm, next threshold; a 60 s limit
  guarantees one per workload). New workload `mixed-canon` (xor/or for constrain/restrict) keeps
  the reference oracle on a mixed stream. Salts 84001 + 10 fresh (stress_timeout), 3 fresh for
  the other stress tests: clean.
- V-stress `stress_limits::termination_callback` at `CUDD_DIFFTEST_SALT=86002` (not a port bug):
  C stops at operation 221 (`Cudd_IndicesToCube`, CUDD_TERMINATION), the port at 222. The
  termination callback is polled by `checkWhetherToGiveUp` only when `cacheMisses &
  CUDD_CHECK_MASK (0x7ff) == 0`; C's miss count is one higher (112348 + 292 = 55 * 2048 at
  operation 221) because C's computed table, which hashes node and operator pointers, lost an
  entry in a collision (`Cudd_addExistAbstract` insert at operation 74) that the port, hashing
  pseudo-addresses, kept and hit at operation 116 (`Cudd_addMaximum`). C is self-consistent at a
  given memory layout but layout-dependent: salt 86035 shows such a divergence in about half of
  the multi-threaded test runs. `stress_limits` now tolerates a difference only when the per-op
  cache statistics diverged no later than the first trace difference (per-side oracles still
  apply; at most 10% of a sweep); 2 of 40 scanned salts (86000-86039) need it.
- V-stress `stress_autodyn::runners_linear_anneal_genetic` at `CUDD_DIFFTEST_SALT=87001` (Linear,
  seed 1188962419, G5 runner, step 421 `Cudd_DumpDot`; not a port bug, not address-dependent): C and
  the port print the same dump, but its root and root edges are missing (C and port alike), so the
  G5 address filter `norm_dot` reached no node and compared raw addresses. `Cudd_DumpDot` prints
  only the levels of the variables it finds by walking `Cudd_VectorSupport`'s cube with `cuddT`;
  that cube is the conjunction of the projection functions `dd->vars[i]`, which after linear
  sifting are no longer single variables, so the walk misses support variables (here the root's).
  Same precondition family as the G1a/G1b linear-sifting skips. `norm_dot` now also renames the
  unreached part, starting from its source nodes in the order of an address-independent
  structural signature (test `norm_dot_root_level_not_printed`).

### V-audit2 (algorithm files: review findings)
- Kept C defects, newly documented (C and Rust report the same CheckZeroRef count after
  the failure, `audit2_out_of_nodes_at_every_allocation`):
  - `Cudd_bddConstrainDecomp`: when `cuddBddConstrainDecomp` fails, the referenced entries
    of `decomp` are freed without a dereference (up to 21 leaked nodes per failure seen).
  - `Cudd_addNonSimCompose`: references leak on several build failures of key/cube (3 to 6
    per failure seen).
- Tests only, results cache-dependent in C itself (not compared strictly):
  - `Cudd_addNonSimCompose` with chained substitutions (an image that is substituted too):
    with vector[i] = x(i+1), C's own result changed after `cuddCacheFlush` in 95 of 480
    calls (cache-key defect already listed under G1a/g1b). The test uses a vector whose
    images are never substituted.
  - Clipping (see G1b): even with equal cache statistics C and Rust results differed at the
    first step where the hit pattern diverged (and C differs from C run to run). The test
    compares NULL status and the approximation bound.
  - `Cudd_addLog` of a negative leaf: NaN leaves are never shared (NaN != NaN), so DagSize
    depends on cache hits (121 vs 119 with equal values). The test uses an ADD without
    negative leaves.
- C UB, inconsistent in the port (no change): `nz > z.len()` is truncated in
  `add_matrix_multiply` but panics in `add_triangle` / `add_times_plus` (C reads past the
  array in all three).
- Fault-injection limits of the test: `cuddAddOuterSumRecur` does not check NULL (C crashes,
  so it is not swept); the Limit variants set `maxLive` themselves (not swept; see
  `lockstep_g1a_limits_hit`).
- `essent.rs` `bit_vector_alloc`: its comment says C's division rounds toward zero for size
  0, but in C `(size - 1) / (sizeof(BitVector) * 8)` is unsigned (`size_t`), so C allocates 0
  words and the port 1. Never read for size 0 (no variables); comment only.
### V-auditr (reordering audit)

Audit of the BDD reordering algorithms against the C source, function by function (the
time-limit, termination-callback, siftMaxSwap/siftMaxVar and maxGrowth checks, Cudd_Random
order, util_qsort ties, move-list order, error paths). No divergence in the algorithms
themselves; the port bugs found are fixed (core-fix, see Design issues). C behaviours kept or
documented here:
- `ddWindowConv2` with `high == low` (one-level range, reached through a tree group that extends
  past the existing variables): the C source recurses on itself, but gcc -O2 deletes that call in
  the reference libcudd.a (objdump), which then runs the body with `nwin = 0` and returns 1. The
  port now returns 1 too (supersedes the G2 entry above, which said Rust returns 0); `high < low`
  still returns 0 (C: `ALLOC(int, negative)` fails and the default handler exits).
- (V-auditr follow-up) The reference build's `ddWindowConv2(low, low)` body writes `events[0]` into
  a `malloc(0)` block (cuddWindow.c:252/258, valgrind: invalid write of size 4) before returning 1:
  C heap corruption, which crashed later C calls in `audit_reorder` with some salts. The test no
  longer runs C on WINDOW*_CONV one-level ranges (Rust-only check: returns 1, order unchanged).
  Also excluded from the grouped sweep: LINEAR/LINEAR_CONVERGE configs without a free leaf group
  (linear sifting never runs, so the harness's `Cudd_ReadLinear` trips cuddLinear.c:156
  `size == linearSize`; seen at CUDD_DIFFTEST_SALT=85002).
- One-level ranges also make RANDOM, ANNEALING and GENETIC loop forever, in C and Rust alike
  (they draw two distinct positions). RANDOM_PIVOT then swaps level `upper` with the
  non-existent level `upper + 1` (C reads garbage; UB).
- cuddSwapping RANDOM_PIVOT draws `x = Cudd_Random() % (pivot - lower - 1)` without `+ lower`
  (cuddReorder.c:605, same quirk as the ZDD one in G4b); kept. On a group that does not start at
  level 0 it moves variables out of their groups, after which C's `Mtr_PrintGroupedOrder`
  assertion (mtrGroup.c:648) aborts; `audit_reorder.rs` leaves RANDOM_PIVOT out of the grouped
  sweep.
- cuddGenetic `roulette`'s `wheel[numvars-1]` (G2 entry above) is also reached with the default
  population: `popsize` is capped at 120, so any GENETIC run on more than 120 variables reads past
  the array in C (UB).
- cuddExact `getMatrix`: `cols * rows` overflows `int` once `size - unused >= 29` (signed
  overflow; C's malloc then fails or allocates too little); the port panics in debug builds and
  tries a ~10 GB allocation in release.
- `Mtr_PrintGroups`/`Mtr_PrintGroupedOrder` C `assert`s are `debug_assert!`s: the reference C
  build has no NDEBUG, so e.g. a `MTR_TERMINAL` group with ordering monitoring aborts in C, panics
  in a Rust debug build and continues in release.
- `Cudd_SetTree(dd, dd->tree)`: C frees the tree it then keeps (use after free); Rust later
  panics with "use of a freed MtrNode".

### V-auditz (ZDD audit, C vs Rust)

Line-by-line audit of cuddZddReord/Symm/Lin/Group/Setop/Funcs/Isop/Port/Util/Count/Misc, the ZDD
parts of cuddTable/cuddInit, `Cudd_zddVarsFromBddVars`/`addMultiplicityGroups` and
`cuddBddAlignToZdd`. Two port bugs fixed (core-fix commits, see Design issues). Not documented
before; the other differences found are already listed under G4a/G4b/V-gaps.
- Fixed: hook lists. The port ran the GC and reordering hooks over a clone of the list; C walks
  the live list (`hook = hook->next` after each call), so a hook added by a hook runs in the same
  pass and a later hook removed by a hook does not run. `DdManager::cudd_run_hooks` now emulates
  the walk (lockstep test `auditz_zdd::hooks::hook_list_mutation`). A hook that removes itself
  makes C read freed memory (UB); the port continues with the hook that followed it.
- Fixed (C UB): `addMultiplicityGroups` allocates `vmask`/`lmask` with `dd->size` entries but
  indexes them up to `size / multiplicity` of the tree nodes: with more ZDD variables than
  `m * size` and no BDD tree (`Cudd_Init(3, 9, ..)` then `Cudd_zddVarsFromBddVars(dd, 2)`), or a
  BDD tree past the BDD variables, C overflows the heap (ASan: heap-buffer-overflow,
  cuddAPI.c:4756) and the groups depend on the heap contents (fresh process: groups for the
  extra variables, `index` read from `invpermZ` past `sizeZ`, e.g. 97; inside the difftest
  process: none). The port panicked on the index. It now gives multiplicity groups to the
  BDD-derived ZDD variables only (`vmask` past the end counts as grouped, `lmask` as free).
  `auditz_zdd::multiplicity_groups_past_bdd_size` compares return value, `permZ` and
  DebugCheck with C strictly and checks that the port's tree rows are a subset of C's. (The
  `size == 0` case is the separate spec finding: spec/AMBIGUITIES.md Z-6, spec/REPORT.md §4.4 item 2.)
- Out of memory, C crashes, the port continues: `cuddZddSymmSiftingAux`/`ConvAux` do not check
  the second `cuddZddSymmSifting_up/_down` for `ZDD_MV_OOM` and pass `(Move *) 1` to
  `cuddZddSymmSiftingBackward` (cuddZddSymm.c:644 and 7 more); `cuddZddLinearAux` does not check
  `cuddZddUndoMoves` for `CUDD_OUT_OF_MEM` (cuddZddLin.c:589, 607). The port turns the failed
  list into an empty one (`unwrap_or_default`) and goes on sifting; the comment in zdd_lin.rs
  calls this unreachable, but the arena cap and the fault-injection feature reach it.
- C UB, port reads 0: `Cudd_MakeZddTreeNode` with `sizeZ == 0` sets the tree index from
  `invpermZ[0]` (allocated, never set; cuddZddGroup.c:144/203); the port's zero-filled arrays
  give 0. The cover operations (`Cudd_zddProduct`, `WeakDiv*`, `MakeBddFromZddCover`, ISOP) on a
  manager with an odd number of ZDD variables read `permZ[sizeZ]` in `cuddZddGetCofactors3`
  (`nv = v | 1`) when the last variable is the top one; C reads an unset entry, the port 0. The
  G4a/G4b difftests run covers with multiplicity 2 only.
- C defect kept (faithful): `cuddZddWeakDiv`/`cuddZddWeakDivF` dereference `q` before the
  recursive call and intersect with it afterwards (cuddZddFuncs.c:797/812, 836/849, and the F
  twin): if that call garbage-collects, `q` has been freed and its slot may be reused. Same
  allocation order in the port, so C and Rust agree.
- `Cudd_zddCount` sums `int`s (signed overflow, UB in C, wraps on the reference build); the port
  wraps (`wrapping_add`).
- C crash avoided (already noted under G4a): `cuddZddDiff` after `Cudd_zddDiffConst` on the same
  operands. Rust-only test `auditz_zdd::diff_after_diff_const_rust_only`.
- Round 2 (lockstep scenarios in `difftest/tests/auditz_zdd_reorder.rs`), C defects kept:
  - `cuddBddAlignToZdd` ends with `bddFixTree`, which sets `low = perm[index]`, where `index` is
    the group's first variable at creation. After ZDD sifting moves that variable below the
    others of its BDD group (BDD tree `(0,6)` > `{(0,3), (3,2) FIXED}`, multiplicity 2), the
    group `{0,1,2}` gets low 2 although its variables are at levels 0..2, and the root (size 6)
    gets low 2 on a 6-variable manager. The next BDD sifting splits the groups and the next ZDD
    sifting loops forever, in C and in Rust (`realign_fix_tree_stale_low` pins the stale tree;
    the realign test skips that step). This is the BDD-side twin of the `zddFixTree` item under
    G4b.
  - Refines the G4b exclusion "RANDOM_PIVOT and SYMM_SIFT_CONV never run with a ZDD tree":
    RANDOM_PIVOT is defined when every non-fixed multi-variable leaf group starts at level 0, and
    SYMM_SIFT_CONV when every multi-variable leaf group is `MTR_FIXED` (internal nodes use group
    sifting). Both are tested that way. A non-fixed leaf `(0,5)` under SYMM_SIFT_CONV loops
    forever in C and Rust.

### V-audit7 (support libraries and remaining cudd files: review findings)
Kept or not emulated (C undefined behaviour, process exit, assert, or misuse); none reachable
from CUDD's own call paths with valid input unless noted:
- New C defects (candidates for C_DEFECTS.md, both kept faithful):
  - `Cudd_SubsetWithMaskVars` uses the results of `Cudd_Support` (cuddUtil.c:1701-1702) and
    `Cudd_Cofactor` (:1717-1726) without a NULL check: C dereferences NULL when an allocation
    fails, or with a constant mask variable (`Cudd_Cofactor(f, 0)` is NULL). The port returns
    `None`. Pinned Rust-only by `audit7_subset_with_mask_vars_out_of_nodes_rust_only`;
    `mvars > size` overflows `weight` in C, the port panics (CD-033 is the related index bug).
  - `Cudd_ApaPrintExponential` loses the leading digit when rounding carries past it
    (cuddApa.c:713-725: the carry goes to `decimal[first-1]`, `first` is not moved back):
    9999999 with precision 1-6 prints "e+06", reachable through `Cudd_PrintSummary(mode 1)` for
    counts 9999995-9999999. Pinned by `audit7_apa_exponential_carry_past_first_digit_matches_c`.
  - `Mtr_MakeGroup` for a group that already exists nests a duplicate instead of returning it
    (mtrGroup.c:203-207, contrary to its doc).
- `Cudd_EpdCountMinterm` / `Cudd_EpdPrintMinterm` of an ADD that reaches the background leaf:
  `EpdMultiply` on an `EpdMakeZero` value fails the assert at epd.c:172 (libcudd is built with
  asserts); the port's `debug_assert!` panics in debug builds and returns the right count in
  release builds.
- `Mtr_PrintGroupedOrder` / `Mtr_PrintGroups` on a tree with an `MTR_TERMINAL` group: C asserts
  (mtrGroup.c:691, :640-649, :571-605); the port's `debug_assert!` panics in debug builds and
  prints in release builds (harness skip on trans-v2-g1b-assert).
- `Cudd_bddPickArbitraryMinterms` with infinite minterm counts (e.g. n = 1100): C converts NaN
  to int (cuddUtil.c:3936) and writes `string[INT_MIN]`; the port's `as i32` gives 0 and the
  call returns `None`.
- APA minterm functions and `Cudd_PrintSummary` with negative `nvars`: C writes out of bounds
  (or exits on the allocation); the port panics. `Cudd_ApaPrintExponential` with precision
  near INT_MAX: C overflows `first + precision` and prints ""; the port saturates.
- `Cudd_EstimateCofactor` with i out of range and `Cudd_NextCube` after the end: C reads out of
  bounds, the port panics.
- `Cudd_addHarwell` with a negative entry or column count or a `colptr` past the entry count:
  C exits from the allocator or reads out of bounds; the port returns an empty matrix or
  panics. (The comment of the pending trans-v2-panic fix says C fails with CUDD_MEMORY_OUT; it
  exits, the manager's handler is not used there.) Header bytes that are not UTF-8 are printed
  lossily.
- `Cudd_Init` with a huge `maxMemory` (e.g. `SIZE_MAX`): C cannot allocate the memory reserve,
  prints "Unable to set aside memory" and then collects garbage before every new node chunk
  (1884 vs 3 collections on a test loop). The port always has the reserve; allocation failure
  is not observable in safe Rust and depends on the machine.
- `st` tables with a NaN or negative `grow_factor`: C exits from the allocator; the port keeps
  one bin or panics.
- No divergence found: st (hashing, rehash order, foreach with delete, generators), mtrBasic,
  the rest of mtrGroup, util_qsort, cfmt, epd arithmetic and printing, cuddApa (rest),
  cuddUtil (rest; Cudd_Random bit-exact), cuddLevelQ, cuddInit (rest), cuddExport.

## Design issues

- PERF2 fix in G2's `cudd/src/cudd/window.rs` (`5b9fde0`): `cuddWindowReorder` ran the `#ifdef DD_DEBUG`
  re-check (`ddWindow3`/`ddWindow4` after `ddWindowConv3`/`ddWindowConv4`, plus the "Convergence failed!"
  print) unconditionally and returned its result; the reference C build has no `DD_DEBUG`. Same final order
  and sizes, but extra swaps grew the unique table (11-bit multiplier: C 9472 slots, port 10240). Regression
  test `difftest/tests/window_conv_mult.rs` (windows 2/3/4 and convergent variants on 9..11-bit multipliers,
  C vs Rust keys/dead/slots/minDead/order); `reorder_g2`'s random sweeps are too small to show it.
- X-capi core-fix (`2c2dc6d`): `DdNode::from_raw(u32)`, the public inverse of `raw()`, in the new
  file `cudd/src/cudd/raw_handle.rs` (so it merges cleanly with the perf layout). The C layer needs it
  to turn a `DdNode *` back into a handle. Safe: an invalid value is just an invalid handle.
- X-capi: `Cudd_zddReduceHeap` reports success but does not reorder (`cuddZddTreeSifting` is still
  the core stub returning 1, pending G4b). C programs get a different ZDD order silently
  (`capi/ctests/t_zddreord.c`: C sifts 24 -> 15 nodes, the port keeps 24). Until G4b lands,
  consider returning 0 there. (Resolved: G4b merged in e795315; t_zddreord now identical.)
- VERIF-1 Kani hook: `DD_MEM_CHUNK` is 16 under `cfg(kani)` (1022 otherwise; normal builds are
  unchanged). With 1022 the model checker must unroll 1022-iteration allocation and GC loops and
  a concrete `Cudd_Init` did not finish in 20 min (> 5.5 GB). Only chunk-granular memory
  accounting differs, which matters to table policies far beyond the bounded scenarios.
  `cudd/src/lib.rs` has `#[cfg(kani)] pub mod verif_kani` (exports for `verif/`), and
  `cudd/Cargo.toml` declares `cfg(kani)` for `check-cfg`.
- V-spec: `bdd_is_var` (api.rs:194) returns 1 for a complemented projection function; C's
  cuddAPI.c:241 reads the complemented pointer (UB) and returns 0, which the doc and the spec
  require. Suggested core-fix: `!f.is_complement() && ...`. Found by `spec-vs-c` (`rust_port` test).
- DESIGN §3 says hooks are closures. `Cudd_RemoveHook`/`Cudd_IsInHook` need hook identity, so
  `DD_HFP` hooks are `fn` pointers compared with `std::ptr::fn_addr_eq`. The termination
  and timeout callbacks are closures as specified.
- Functions that walk a DD with the visited-flag trick (complemented `next`) take `&mut self`
  even when C treats them as read-only (`Cudd_DagSize`, `Cudd_SupportIndices`, ...).
- G6 (dddmp) needs `Cudd_addIte` (G3, ADD loader) and `Cudd_bddExistAbstract` (G1, CNF loader
  mode 2), which are not in the core yet. `cudd/src/dddmp/shim.rs` holds private faithful ports
  (`add_ite`, `bdd_exist_abstract` and their recursive steps). The exist-abstract shim cannot add
  `CacheOp::BddExistAbstract` without conflicting with G1's enum, so it caches through the
  three-operand interface with tag 0 and a private `h` key (same entry layout as a two-operand
  entry; the GC never dereferences `h` for untagged entries). **When G1/G3 land, replace the
  two shim calls (`load.rs`, `load_cnf.rs`) and delete `shim.rs`.**
- G6 (update): after merging `trans-v2`, `cudd/src/dddmp/shim.rs` only forwards to the real
  `Cudd_addIte`/`Cudd_bddExistAbstract`; the private ports and the `EXIST_ABSTRACT_KEY` cache
  key are gone (the file is kept as thin wrappers).
- G6: the reference files `src_c/dddmp/exp/*.bdd` are ignored by the root `.gitignore` (`*.bdd`);
  they were added with `git add -f` on `trans-v2-g6` (the scripted tests need them).
- st iteration order for tables keyed by `DdNode` follows `st_ptrhash` of the key bits, which in C
  are heap addresses. Outputs that iterate such tables (`st_init_gen` in cuddExport.c DumpDot/
  DumpDaVinci/DumpFactoredForm visited tables, cuddZddUtil.c, cuddBridge.c, cuddEssent.c,
  cuddSubsetHB.c, cuddDecomp.c) cannot reproduce C's order; they will be deterministic but
  different. Where golden outputs are affected, compare modulo order (C's own tests already filter
  addresses).
- G2 core changes: core-fix b88483b added `interact: Vec<u64>` and `linear: Vec<u64>` to
  `DdManager` (C `ptruint *`; empty `Vec` plays `NULL`) and, before core had them, the tree
  fields/API; on merging trans-v2-core the tree parts were replaced by core's identical design
  (`mtr: MtrArena`, `tree`, `tree_z`, Read/Set/FreeTree, `fixVarTree`, `ddPatchTree`), as was
  core-fix ca2f928 (`Cudd_PrintGroupedOrder` tree branch). No other core layout change.
- Reordering functions that edit unique-table chains use `Link`/`link_get`/`link_set` (a slot of
  a subtable's `nodelist` or the `next` field of a node) in place of C's `DdNodePtr *`.

- G1b core-fix commits: `aac423f` (`DdGen` fields `pub(crate)`, needed by `Cudd_FirstPrime`/
  `NextPrime` in `util_g1.rs`); `1110be0` (`ddDagInt` `pub(crate)`), superseded when the core
  ported `Cudd_EstimateCofactor` itself (G1b's duplicate removed in the merge, `dd_dag_int` is
  private again).
- G1b depends on G1a (`cofactor`, `cudd_bdd_exist_abstract_recur`, `cudd_cofactor_recur`,
  `cudd_bdd_compose_recur`, `cudd_bdd_restrict_recur`) and, through `trans-v2-g1a`, on G3
  (`add_ite`, `bdd_to_add`, `add_apply`, `cudd_add_bdd_do_pattern`): merge G1a/G3 before G1b.
- G1b's difftest `build.rs` compiles `difftest/csrc/g1b_shim.c` with `$CC` (default `cc`).

- core-fix (G4a): `DdGen` fields `pub(crate)` (ZDD path generators live in zdd_util.rs).
- core-fix (G4a): `cudd_cache_lookup2_zdd` does not reclaim `DD_NON_CONSTANT` (C crashes there).
- core-fix (G4a): `Cudd_zddIthVar` guards C's out-of-bounds `univ[sizeZ]` read (c217036, narrowed
  after review to the UB case only; the defined-but-wrong case keeps C's behaviour).
- core-fix (G4a): `CacheOp::h()` tags spaced `1 << 20` apart (were 16). The two-operand hash adds
  the tag to the pseudo-pointer `index << 4`, so keys `(f, op)` and `(f - 16, op + 1)` aliased to
  the same slot in every cache size. Rust then missed where C hits; after a GC the recomputation
  re-creates intermediate ZDD nodes and `keys`/`dead` drifted from C (7 of 200 G4a seeds × 3000
  steps before, 0 after). Core `difftest` (20 seeds × 2000): hard counters equal before and after;
  the first soft (cache-hit) mismatch moves from step ~912 to ~1527 on average.
- Cache hits still depend on addresses on the C side (C's heap addresses alias in other slots,
  and differ with the heap layout of the process), so a long run can legitimately see one side
  recompute what the other finds in the cache. The G4a lockstep therefore accepts a `keys`/`dead`
  difference, or a different `cuddGarbageCollect` return value (nodes freed), only when the cache
  statistics already differ, live node counts (BDD and ZDD) are equal and both
  `Cudd_DebugCheck`s pass, and from then on still compares results, DAG sizes, text, live counts,
  sizes and the ZDD order (`ZStats::diverged_at`). Heap-layout dependent: seed 59286 (salt
  50000) diverged at step 2664 in 5 of 24 runs (integrator: GC return 12 vs 11 at step 2668).
- nanotrav `ntrPartCompare` (ntr.c, `-image depend` / quantification schedule) sorts parts by
  `DdNode *` address (`util_qsort` on pointers). The port compares `DdNode` handles, which follow
  allocation order but not C's heap addresses, so the clustering order may differ. It is used by
  `ntrEliminateDependencies` (`-depend`); the order only decides which group of identical parts is
  extracted first. `s27c` (`-trav -image depend -depend`) is identical to C at `-p 1` and `-p 2`, so
  no golden output is affected. Same for the `st` iteration-order issue above.

- G7-tests core-fix `1906b8d`: `cuddUniqueInter`, `cuddDestroySubtables`, `cuddHeapProfile`,
  `cuddCacheProfile` are `pub` (testcudd.c includes cuddInt.h), plus a doc-hidden
  `testcudd_clear_cache_data` for testcudd's `-c` loop over `dd->cache[i].data`.
- Core bug reported by G7-tests (timeout handler re-registered after unregistering itself) is
  fixed on trans-v2 by `trans-v2-corefix1` (see Log).

- X-docs: the crate name `cudd` is already taken on crates.io (`cudd` 0.1.4, an unrelated crate), so
  `cargo publish` would fail. `cudd-rs`, `safe-cudd` and `cudd-safe` were free on 2026-12-13. Renaming the package
  while keeping `[lib] name = "cudd"` would keep every `use cudd::...` path; that is the manager's call.

- V-stress core-fix `e56faad`: hook lists are traversed live (`DdManager::run_hooks`, api.rs),
  as C's `hook = hook->next` loops in cuddGarbageCollect / Cudd_ReduceHeap / Cudd_zddReduceHeap:
  a hook added by a running hook runs in the same traversal, a later hook removed by a running hook
  does not. The port iterated over a clone of the Vec. Regression test `cudd/tests/hook_traversal.rs`;
  C == Rust in `difftest/tests/stress_hooks.rs` (fuzz with 20k list changes inside hooks at scale 10).

- X-ergo: C bugs found while adding the obj conveniences (all reproduced with libcudd from
  `.temp/cinstall`, each ends in `cuddGarbageCollect: dead count != deleted` + `abort()`; the
  C-style port keeps them, the obj layer works around them):
  (1) `Cudd_zddDiffConst` looks up the cache it shares with `cuddZddDiff` through
  `cuddCacheLookup2Zdd`, which revives a dead result (`cuddReclaimZdd`) and returns it with
  ref 0 and no dead count; a caller that only compares the result (C++ `ZDD::operator<=`)
  leaves a node the next GC miscounts. Sequence: `d = zddDiff(a,b)`, deref `d`,
  `zddDiffConst(a,b)`, GC. obj `Zdd::leq` now does `Cudd_Ref` + `Cudd_RecursiveDerefZdd` on
  the result.
  (2) `DddmpCuddDdArrayLoad` (ADD): `Cudd_Ref(var)`, `Cudd_addIte(var,T,E)`,
  `Cudd_RecursiveDeref(var)`, `cuddRef(result)`: if the result is the projection node and
  nothing else holds it, the deref kills it and `cuddRef` revives it without reclaiming (this
  is the G6 note "Loading an ADD (e.g. exp/1.add) leaves a wrong dead count"). obj ADD loads
  hold the projection nodes during the load.
  (3) The BDD and ADD stores relink stored constants with `next = NULL`: in a manager with
  4000 constants, an ADD store duplicates 9 of them on the next lookup (DebugCheck and
  CheckKeys fail). obj stores save/restore the constants' `next` with GC and autodyn paused.
  A faithful C-style fix would change behaviour that difftest compares with C, so none is
  proposed for the core; the integrator may decide otherwise.
- X-ergo: `cargo clippy -W clippy::incompatible_msrv` with `rust-version = "1.84"` flags only
  `std::ptr::fn_addr_eq` (api.rs, 3 uses); at 1.85 it reports nothing. Edition 2021, no
  supertrait objects (no trait upcasting), so no newer language feature is used either.
- V-panic core-fixes (each in its own `core-fix:` commit; identical results on valid input, difftests
  unchanged at the default salt and salt 271828):
  (1) `6f43738` `Cudd_SetVarMap`/`Cudd_bddSwapVariables`/`Cudd_addSwapVariables` with `n < 0`: C's
  loops do not run (probe: f itself); the port built `0..n as usize` and panicked.
  (2) `53ea19f` LongDouble rounding saturates huge exponents: `Cudd_LdblCountMinterm(f, INT_MAX)`
  is OUT_OF_MEM (-1) as in C instead of an overflow panic.
  (3) `e3b9c22` `Cudd_Inequality`/`Cudd_Disequality` compute `c - 1`/`c + 1` before the terminal
  case: C wraps for INT_MIN/INT_MAX and returns the constant (probe c/ineq.c); wrapping arithmetic.
  (4) `aac39d8` dddmp loader: node/root ids that are not nodes read before, missing or short
  `.ids/.permids/.auxids/.suppvarnames/.rootids`, negative ids and ADD leaves under BDD nodes fail
  the load (C: out-of-bounds or uninitialized reads, the port overflowed its stack or panicked);
  the DDDMP_ALLOCs C checks (header arrays, pnodes, pvars, invconvertids) are fallible.
  (5) `169d5a6` `ddResizeTable` reserves its arrays with `try_reserve_exact` and fails with
  CUDD_MEMORY_OUT like C (e.g. `Cudd_bddIthVar` with a huge index) instead of aborting.
  (6) `64864f8` `Cudd_addHarwell` colptr/rowind allocation failure -> 0 + CUDD_MEMORY_OUT;
  `Cudd_addRead`/`Cudd_bddRead` wrap `m - 1`/`n - 1` for INT_MIN (probe c/rdmin.c: r=1, nx=31).
  (7) `8b0256a` `DddmpReadInt` returns a read error where C's assert aborts.
- V-panic port bug (`e0db32f`): obj `deref_node` released a node before applying the queued
  references of the same manager, so a node still referenced by a queued `Cudd_Ref` could be freed.
- V-panic, C defects kept (documented, fuzzers mark them as C-UB): SplitSet leak; zddProduct /
  zddWeakDiv(F) after ZDD reordering (`cuddZddGetCofactors3` uses a level as an index; obj Err);
  linear reordering leaves `Cudd_CheckZeroRef` != 0 (C too); reordering after the time limit has
  expired (`cuddGarbageCollect` returns at once, `cuddSwapInPlace` then sees dead nodes: debug builds
  stop at its DD_DEBUG assertion, release builds behave like C); ADD dddmp loads with forced ids
  (dead counts, item (2) above); `Cudd_DebugCheck` fails after CNF loads of the valid C dumps.
- V-panic HOLD fixes (integrator, fresh salts 82005-82012): core-fix `b0e6cb5` failed allocations
  call the MMoutOfMemory handler first, as C's MMalloc does (`api::mm_alloc_failed`), and
  `cuddInitInteract` plus the CNF loader tables (cnf_table, clause, rel, roots) are fallible (C:
  handler, default exit(1); the port aborted on a 62 GB interaction matrix / 29 GB clause table).
  core-fix `fc1972e` dddmp permsupport numbering sorts the support by permid instead of C's
  n_vars x nsupp double loop (same numbering; `.nvars 99999999999` took minutes).
  C defects kept (fuzzers do not run them / mark them ub): annealing and genetic reordering never
  end on a range of one variable (cuddAnneal.c:173 `while (x == y)`, cuddGenetic.c:776
  `while (cut1 == cut2)`), which a partly existing leaf group of a tree reaches (ddFindNodeHiLo
  clamps upper); `Cudd_bddSetPairIndex` with an out-of-range pair index then lazy sifting reads
  perm[pairIndex]; `Cudd_addIte` with a condition that is not a 0-1 ADD takes cuddT of a constant
  (cuddAddIte.c:484; reached through addXeqy/addWalsh/addComputeCube); odd ZDD size in
  zddProduct/WeakDiv (obj now Err(InvalidArg), `82e7aeb`).
- (G3 fix, for the core owner) `cuddUniqueConst` counts the new key before `cuddAllocNode`; a
  failed allocation (termination / timeout / memory) leaves `keys` and `constants.keys` one
  too high (C defect, ported faithfully; `Cudd_DebugCheck` then reports the constant table).
  A sane-behaviour fix would move the two increments after the allocation, as in
  `cuddUniqueInter`; it would change the hard counters only on that failure path.
- V-gaps (no core fix): the fault-injection hooks (`fault_free_list_len`,
  `fault_truncate_free_list`, `fault_constant_values`, `fault_limit_arena`) are an extra
  `impl DdManager` block in `cudd/src/cudd/fault.rs`, compiled only with
  `#[cfg(any(test, feature = "fault-injection"))]`. The feature is off by default. The cudd crate
  turns it on for its own integration tests through a self dev-dependency, and difftest turns it
  on through its dev-dependency, so normal builds and dependents do not change. mod.rs gets one
  added line, and the two Cargo.toml files only get additions.
  Mutant M170 (`memused` in `cuddDynamicAllocNode`) can no longer be placed: trans-v2 merged that
  code into the shared `slice_new_chunk`. The same accounting is now checked through the hard
  `memory_in_use_wo_cache` counter.
- V-audit core-fix (hook lists walked live): `cuddGarbageCollect` (pre/post GC), `Cudd_ReduceHeap`
  and `Cudd_zddReduceHeap` (pre/post reordering) walk C's linked hook list (`hook = hook->next`
  after each call), so a hook added by a running hook is called in the same pass and a later hook
  removed by a running hook is skipped. The port iterated a clone of the `Vec` (B not called, C
  still called). New `DdManager::run_hooks` (api.rs) reads the list live and continues after the
  called hook's current position (hooks are unique by `fn_addr_eq`); a hook that removes itself
  is C use-after-free (the walk continues with its old successor). Regression test
  `audit_hook_lists_changed_by_running_hooks` (difftest/tests/audit_core.rs): 4 lists x 3
  mutations, BDD and ZDD reordering; 12 of 18 cases differed from C before, 0 after.
- V-audit2 core-fix (`Cudd_Decreasing` caches an interrupted result): when a recursive call returns
  NULL (termination or time-out found by `checkWhetherToGiveUp`), C still runs
  `cuddCacheInsert2(dd, cacheOp, f, vars[i], res)` with `res == NULL` in every caller on the way
  up: the slot is overwritten (an entry with data NULL is a miss for later lookups) and the
  insertion/collision counters advance. The port returned early with `?` (its comment claimed C
  would crash on a later hit; `cuddCacheLookup2` tests `data != NULL`). Now it inserts
  `DdNode::NULL` like C (sat_g1.rs). Regression `audit2_decreasing_interrupted_caches_null`
  (difftest/tests/audit2_algo.rs): termination callback answering yes, `Cudd_PrintInfo` cache
  insertions compared while the cache statistics agree; before the fix C counted 1-2 more
  insertions in 8 of 8 seeds.
- V-audit2 core-fix (negative set sizes): `Cudd_bddSwapVariables`, `Cudd_addSwapVariables` and
  `Cudd_SetVarMap` loop `for (i = 0; i < n; i++)`, so `n <= 0` swaps nothing; the port indexed
  with `n as usize` and panicked. Now `n.max(0)` (compose.rs). Regression `audit2_negative_set_size`.
  Note: this duplicates the same fix on trans-v2-panic (PENDING_FIXES.md); the integrator keeps one.

- V-auditr core-fix commits (branch `trans-v2-auditr`), each with a lockstep regression test:
  `Cudd_MakeTreeNode` compared `level + size - 1` with `MTR_MAXHIGH` as `i32` (never true), C
  compares unsigned and returns NULL before creating the tree for `size == 0` or a group past
  level 2^31-1 (7f1ae3d, group.rs; the ZDD twin was already right); `ddWindowConv2` on a one-level
  range returns 1 like the reference build (9e50f77, window.rs; see Deviations/V-auditr);
  `Mtr_ReadGroups` separates tokens with C `isspace` (includes `'\v'`) and ends the flag string at
  its first NUL like `strlen` (393fb74, mtr/group.rs).
- V-auditz core-fix (4baf3f1): hook lists are run by the new `DdManager::cudd_run_hooks` (api.rs),
  which emulates C's walk of the live `DdHook` list, instead of iterating over a clone; used in
  `cuddGarbageCollect` (3 loops), `Cudd_ReduceHeap` and `Cudd_zddReduceHeap` (2 each). Only
  observable when a hook adds or removes hooks.
- V-auditz core-fix (e03fea3, G4a file `api_zdd.rs`): `addMultiplicityGroups` no longer panics
  when tree nodes reach past `dd->size` (C heap overflow); see Deviations/V-auditz.

- V-audit7 core-fix (`Mtr_ReadGroups` separators): C reads the group file with
  `fscanf("%d %d %s")`, so every C `isspace` byte separates tokens, including the vertical tab;
  and it uses the flag token as a C string, so a NUL inside it ends it. The port's scanner used
  `is_ascii_whitespace` (no `\v`) and checked the whole token: `"0 2\vD"` and `"0 2 D\0F"` were
  rejected where C builds the group. Now `c_isspace` and the token is cut at the first NUL
  (mtr/group.rs). Regression `support-difftest/tests/audit7_support.rs`
  (`audit7_mtr_read_groups_separators_match_c`, fails before the fix).
- V-audit7 core-fix (`%lf` in the readers, `Cudd_addRead` / `Cudd_addHarwell`): glibc's scanner
  accepts hexadecimal floats (`0x1p3` = 8, `0X1.8P1` = 3, `0x.` = 0) and, for a dangling
  exponent (`1e`, `1.5e+`, `0x1p-`), consumes the marker and converts the number before it
  (returns 1). The port rejected both (its comment claimed glibc fails the conversion). Now
  `scan_number` follows glibc's prefix rules and `parse_c_double` converts hex floats with
  round-to-nearest-even, including long mantissas and subnormals (read.rs). Regression
  `difftest/tests/audit7_readers.rs` (random number tokens vs glibc `fscanf`, 3023 cases at the
  default scale; fails before the fix).
- V-audit7 core-fix (`cstringstream`): C keeps `capacity` apart from `inUse`, so after a shrink
  or `clearStringStream` growing again within the capacity brings the old bytes back; `copy`
  uses `strncpy` (bytes after a NUL become 0); `stringFromStringStream` is a C string (ends at
  the first NUL); `appendStringStringStream` uses `strlen`. The port's `Vec` zero-filled, cloned
  and returned everything. Now `CStringStream` keeps the allocated bytes and an `in_use`
  count (util/cstringstream.rs). CUDD itself only appends ASCII (`Cudd_FactoredFormString`), so
  only direct users of `cudd::util::CStringStream` saw this. Bytes beyond the old capacity are
  0 (uninitialised in C); non-UTF-8 bytes are replaced in the returned `String`. Regression
  `audit7_cstringstream_matches_c` (support-difftest/tests/audit7_support.rs, fails before
  the fix) and the unit test.
- V-audit7 core-fix (`util_file_search` modes): the library is built without `UNIX`, so C's
  `check_file` tries `fopen(filename, mode)`. The port opened every mode other than "w"/"a"
  read-only: "r+" succeeded on a read-only file, "w+"/"wb" neither created nor truncated, an
  invalid mode ("q", "") succeeded. Now the mode is read like glibc's `fopen` (r/w/a, then `+`
  and `x`) (util/strings.rs). CUDD does not call it. Regression
  `audit7_util_file_search_modes_match_c` (support-difftest/tests/audit7_support.rs, fails
  before the fix).
- V-audit6 (branch `trans-v2-audit6`):
  - core-fix a771db5 (`cudd/src/obj/manager.rs`): obj matrix readers release C's references
    to the new variables and, on failure, the variables and `E` (C++ leaks them). DESIGN_OBJ.md
    "Fixed C++ bugs" updated.
  - New C defect candidates for C_DEFECTS.md (not there yet): (1) `Cudd_SolveEqn` leaks the
    partial solutions `G[j]` (j > i) when `cuddSolveEqnRecur` fails at level i (cuddSolve.c,
    failure returns after line 276); with automatic reordering the retry loop overwrites them:
    60 calls leave CheckZeroRef = 70 in libcudd and in the port (0 without reordering;
    `capi/ctests/t_audit6.c` last section, `tests/obj_audit6.rs`
    `solve_eqn_under_autodyn_leaks_partial_solutions`, ignored). (2) `Cudd_Init`/`cuddInitTable`
    never initialise `dd->hooks`, so `Cudd_ReadApplicationHook` on a fresh manager reads
    uninitialised memory (valgrind on t_audit6 built with libcudd); the capi returns NULL.
  - Rediscovered (already fixed on trans-v2-panic, unmerged): obj `deref_node` before a queued
    `Cudd_Ref` (e0db32f), `Bdd::solve_eqn` with n > |Y| aborts (stack overflow).
  - capi soundness notes (documented in `capi/src/lib.rs`): a C termination callback that calls
    back into the library uses the root `DdManager *` while a protected `&mut DdManager` is live
    (formal aliasing UB; works in practice), and (un)registering the callback inside it drops the
    running closure; hook trampolines reach `CMgr` fields by a container-of offset outside the
    `&mut DdManager` range. `Cudd_InstallOutOfMemoryHandler` returns `Cudd_OutOfMem` first where
    C returns `MMout_of_memory` (util); OOM callbacks are never called by the port.

- (V-cov, C defect, ported faithfully) `Cudd_zddReduceHeap(CUDD_REORDER_SYMM_SIFT_CONV)` inside a
  ZDD group tree can loop forever: the convergence pass of `cuddZddSymmSiftingConv` iterates
  `min(siftMaxVar, nvars)` entries of `var[]` instead of `classes` (the BDD version uses
  `classes`), so stale entries sift variables outside `[lower, upper]`. C and Rust both hang;
  reproducer `verif-cov/zdd_symm_conv_hang.c` (seed 27). A one-line fix in `zdd_symm.rs`
  (`min(sift_max_var, classes)`) made the seed finish in a temporary patch (reverted); it would be
  a deviation from C, for the integrator to decide.
- (V-cov, C defect) `bddFixTree` / `zddFixTree` also recompute the ROOT group's `low` from
  `perm[root->index]`; after `Cudd_bddRealignEnable` alignment the root can start above level 0
  and span past `size`. `Cudd_PrintGroupedOrder` then reads `invperm` out of bounds in C (garbage
  output) and the port panics with an index-out-of-bounds. `cov_reorder` compares the tree shape
  instead. Fix options: keep root low at 0 in the fix-tree functions, or bound the printer.
- (V-cov) `window.rs:257` `debug_assert` (C's DD_DEBUG `assert(keys - isolated == size)` in
  `ddPermuteWindow3`) fails after LinearConverge then Window3Conv (scale 10 seed 631755711118);
  a `-DDD_DEBUG` C build aborts on the same assertion, so it is not an invariant in C either.
  Release builds agree with C; debug Rust panics. Suggest dropping or softening that assert.
- (V-cov, C UB) `Cudd_Reserve(dd, INT_MAX)` overflows `size + amount` in C (process exits); the
  port returns 0. `cov_api` uses `Reserve(0)` and documents this; no change needed.
- (V-cov fixes, coordinator decisions; branch `trans-v2-cov`, separate `core-fix:` commits)
  (1) CD-085: `zdd_symm.rs` / `zdd_group.rs` stop the ZDD sifting loops only where C provably never
  returns: read-only `next`-ring walks (`cuddZddSymmSummary`, `zdd_ring_bottom` for
  `zddGroupSiftingDown` and `cuddZddSymmSifting_up/_down`) after `sizeZ` steps (reordering fails,
  `CUDD_INTERNAL_ERROR`), and sifting iterations that repeat the loop-head state with no swap
  (`zdd_sift_loop_stuck`; C would only allocate move records until `CUDD_MEMORY_OUT`, the port takes
  that exit at once). Wherever C returns the port is unchanged (lockstep `cov_reorder::
  zdd_symm_conv_tree_lockstep`, salts 0-12: 697 seeds identical, 81 C hangs and 2 C segfaults not compared). Not complete: 3 hangs and 3 debug panics
  (`debug_assert!(x < y)` in `zdd_group_move_backward`, not in C) remain in 960 probe runs, all on
  seeds where C hangs or segfaults; see `verif-cov/REPORT.md` "Follow-up fixes". (2) CD-072:
  `Cudd_PrintGroupedOrder` prints levels past `size` as the level instead of reading/panicking past
  `invperm` (`bddFixTree`/`zddFixTree` unchanged). (3) `window.rs`: the DD_DEBUG
  `keys - isolated == size` asserts of `ddPermuteWindow3/4` are removed (a -DDD_DEBUG libcudd aborts
  on both after linear sifting). (4) `dd_epd_count_minterm_aux`: zero halves (ADD background leaf)
  stay zero instead of reaching `EpdMultiply`/`EpdAdd3`, whose assertions abort C. Supersedes the
  "Test avoids"/"Suggest" parts of the four V-cov bullets above; `Cudd::hamming` with ADDs (CD-115)
  is fixed on `trans-v2-panic`.
- APPDIFF core-fix (`4106efc`): `Cudd_DumpDot`/`Cudd_DumpDDcal` print a variable whose `inames` entry is NULL
  as its index (`" 28 "`, `v28`). nanotrav's `Bnet_bddArrayDump` sets non-input names to NULL; the port filled
  them with the string "(null)" because `&str` entries cannot be NULL (nanotrav dumps with -closure/-envelope/
  -trav -dumpfile differed). Added `DdManager::dump_dot_nullable`/`dump_ddcal_nullable` (`Option<&str>` entries;
  `dump_dot`/`dump_ddcal` delegate); nanotrav passes None. Other formats print `(null)` like glibc's `%s`.
- APPDIFF (no fix, C defects seen at application level): Cudd_bddClosestCube returns a wrong distance-0 cube
  (not contained in g, fails nanotrav's check "(2)") in about 2/3 of C runs, address-dependent (correct with
  `setarch -R`, no valgrind error; the port is correct for every cache size tried); clipping results are cached
  under (f, g) only (cuddClip.c:288/423), so `-depth`+`-approx` results vary between C runs; Bnet_bddDump leaves
  non-input names uninitialised (bnet.c:860, `-local` dumps print heap garbage) and overflows onames/outputs when a
  latch input is also a PO (SIGABRT in malloc later); ntrTestCofEstAux passes a NULL errorVar for constant outputs
  (C truncates the dump file, the port keeps the previous one: documented deviation).
## Re-running the differential tests

`cargo test -p support-difftest` uses the committed seeds. Two environment variables let
verifiers run fresh sequences without patching code:

- `CUDD_DIFFTEST_SALT=<u64>`: mixes the salt into every test seed (0 or unset = committed seeds).
- `CUDD_DIFFTEST_SCALE=<n>`: multiplies the number of tables/trees/operations/cases by `n`.

Example: `CUDD_DIFFTEST_SALT=1 CUDD_DIFFTEST_SCALE=10 cargo test --release -p support-difftest --
--nocapture` (prints per-test counts, including inputs skipped because C has undefined behaviour
on them). `CUDD_C_PREFIX` selects the C install (default `/utils/trans_proj/.temp/cinstall`).

## Log

- 2026-12-13: branch, DESIGN.md, PROGRESS.md created. C reference built in `.temp/cinstall`.
- 2026-12-13 (P0-support, branch `trans-v2-support`): st, mtr, epd, util, cuddApa ported;
  `support-difftest` crate added (links libcudd.a). Results: testst 5/5 ok; testmtr matches
  `mtr/test.out`; st 120 tables x 1500 random ops (11400 full iteration-order comparisons) +
  20000 hash checks; mtr 300 trees x 150 ops (45000 tree comparisons; 204 FindGroup requests
  run on the Rust side only, where C would crash) + 200 constructor sequences + 3000 ReadGroups
  inputs; epd 400000 random ops (bit-exact; ops whose C asserts would fire are skipped, ~3%) +
  201060 strings + 6751 alignment pairs; apa 60000 random cases (all functions and printing) +
  44000 rounding cases + 6310 minterm count/print/density checks on C BDDs/ADDs; util_qsort 20000
  arrays, printf 200000 values x 6 conversions, util_print_time 20000. Mutation checks: injected
  bugs in st rehash, mtr MakeGroup/ReorderGroups/SwapGroups, epd IsNanOrInf, apa conversion and
  rounding, util_qsort thresholds are all detected.
- 2026-12-13 (P0-support, review fixes): integrator's fresh-seed run (salt 1, x10) found
  `Mtr_ReadGroups` accepting over-long flag tokens in the C build (UB, see Deviations); the
  difftest now skips tokens longer than 32 characters and Rust's rejection is unit-tested. Seeds
  and counts are overridable (`CUDD_DIFFTEST_SALT`, `CUDD_DIFFTEST_SCALE`). `apa_print_exponential`
  no longer panics for negative precisions. `#[doc(alias)]` added to private helpers and C-named
  types (`FIND_ENTRY`, `ADD_DIRECT`, `DD_LSDIGIT`, `cuddApaCountMintermAux`, `MTR_TEST`, ...);
  items whose Rust name equals the C name (`rehash`, `qst`, `check_file`, `do_hash`) carry a
  "C origin" doc line instead, because rustdoc rejects an alias equal to the item name. All
  difftests pass with committed seeds and with salts 1, 2, 3, 77 at scale 10 (per salt: st 1200
  tables / 114000 order comparisons, mtr 450000 tree comparisons, ~3600 of 30000 ReadGroups
  inputs accepted and ~3000 skipped as over-long, epd 4M ops, apa 600000 cases).
- 2026-12-13: P0-core API skeleton (compiling, smoke test green) committed on `trans-v2-core`; see `cudd/CORE_API.md`.
- 2026-12-13: P0-core ported (incl. cuddLCache, Cudd_EstimateCofactor); P0-test: oracle tests,
  `difftest` crate. Verification (release builds): `difftest` seeds 1–200 × 5000 steps
  (10 vars, pool 48, default sizes), seeds 1000–1009 × 3000 steps (20 vars, pool 200, sampled
  truth tables), seeds 1–20 and 300–309 × 3000 steps with 16 unique slots / 16 cache slots
  (many GCs and resizes): every result, truth table, DagSize and hard counter equal to C,
  DebugCheck clean every 100 steps. `cargo test --workspace` green, zero warnings.
- 2026-12-13: merged trans-v2 (P0-support) into `trans-v2-core`; `cudd::apa` inside the core
  module; `StKeyBits for DdNode`, `ApaDdView for DdManager`, cfmt printing, `util_qsort`;
  ported the remaining P0-core rows (group tree functions, `fixVarTree`, `ddPatchTree`,
  `cuddPrintVarGroups`, `cuddCollectNodes`, `cuddStCountfree`,
  `Cudd_InstallOutOfMemoryHandler`): coverage 256/256. difftest gained `ApaPrint` and `Tree`
  ops. Fresh-seed campaign (release, all bounded, foreground): seeds 2000–2399 × 5000
  (10 vars, default sizes, 99 s), 3000–3029 × 3000 and 3100–3299 × 5000 (20 vars, pool
  200, 50 s), 4000–4059 × 3000 and 4100–4399 × 5000 (12 vars, 16 unique / 16 cache slots,
  34 s), 5000–5199 × 5000 (16 vars, pool 100, 64 / 256 slots, 48 s): all results, truth
  tables, printed text and hard counters equal to C. The first run found a generator bug
  (tree root built with low 0, C UB in `Mtr_PrintGroupedOrder`), fixed in the generator.
  `cargo test --workspace`: 41 tests green, zero warnings.

- 2026-12-13 (G4a, branch `trans-v2-g4a`): ZDD algebra ported (cuddZddSetop/Funcs/Count/Isop/
  Port/Misc/Util, cuddZddGetNodeIVO, zddVarsFromBddVars incl. treeZ + addMultiplicityGroups,
  Read/Set/FreeZddTree). 0 warnings; `cargo test -p cudd -p difftest -p support-difftest` green.
  oracle_g4a: 8 tests (400 random set-op rounds on 6 vars vs BTreeSet families incl. counts,
  dag size, canonicity; ISOP L ≤ cover ≤ U, irredundancy, bddIsop = zddIsop BDD, MakeBdd,
  divisions vs set quotient, port round trip, testextra testZdd = extra.out, print formats).
  difftest (committed seeds): 24 × 1200 = 28 800 lockstep steps, 394 one-shot trials (38 cached
  DD_NON_CONSTANT), 600 group-tree trials (3015 treeZ nodes); salt 5000 × scale 3: 86 400 steps,
  1179 one-shot, 1800 tree trials. Release campaigns (`difftest_g4a 1 3000 300 3000`): seeds
  1–300 × 3000 = 900 000 steps (331 143 ZDD / 105 826 BDD / 94 499 print results), salt 100000
  and salt 200000 (`G4A_FULL`: PrintInfo counters every step) 900 000 steps each: all results
  (families ≤ 12 vars + canonical DAGs), zddDagSize/DagSize, printed text and hard counters
  (keys, dead, keysZ, deadZ, zddReadNodeCount, slots, minDead, GCs, permZ) equal to C, 0
  address-dependent divergences; one-shot 2957 + 2960 trials, C's dead-count bug seen in 1.
- 2026-12-13 G1a (trans-v2-g1a): cuddBddAbs.c (10/10), cuddAndAbs.c (3/3), cuddCof.c (7/7), cuddCompose.c
  (13/24, ADD part blocked on G3), cuddGenCof.c (20/28 + 3 replaced; addRestrict blocked on G3/cuddLiteral,
  Minimize/Subset/SupersetCompress on G5). No core-fix needed; `CacheOp` got 12 variants. Oracle
  (`oracle_g1a`, 11 tests, 4 s debug / 0.3 s release): all 65536 pairs of 3-var functions in 3 variable orders checked for
  constrain (closest-point spec + (f'@c)=(f@c)' + agreement on c), restrict, LICompaction (agreement on
  c, never larger, support), NPAnd (functional spec of the C recursion), squeeze/interpolate (interval,
  size, support), andAbstract and xorExistAbstract (every cube), with canonicity by handle; 3900 random
  steps on 5/6/8 vars (also shuffled orders) over all 26 BDD entry points incl. error paths; 5-var hang
  regressions (13.6k constrain/restrict/andAbstract/xorExistAbstract calls on parity/majority/adder
  inputs, all orders and complements); constrain doc properties + image restriction (200 steps);
  addConstrain closest-point oracle (400 steps, in-crate); testcudd `testXor` port (400 calls); no
  leaks (node count back to baseline) and DebugCheck/CheckKeys clean after each test. Difftest
  (`lockstep_g1a`, 28 G1a ops interleaved 35-60% with the core ops): default 56 seeds / 82k steps
  (10 vars, 16 vars sampled, 16-slot unique table + 64-entry cache) plus salts 1-3 at scale 3
  (≈678k steps): truth tables, DagSize, keys/dead/slots/minDead/GCs/peak and DebugCheck identical to C
  at every step. Mutation check: replacing one `Cudd_DelayedDerefBdd` in cuddBddAndAbstractRecur by
  `Cudd_IterDerefBdd` is caught (dead count, seed 1 step 69). The random runs rarely hit the
  node limit of the Limit variants (C only checks `maxLive` when a new node block is allocated), so
  `lockstep_g1a_limits_hit` drives 14-var operands: 3200 limit calls per salt, 29-34 NULL results
  (salts 0-3) with identical error codes and counters; the oracle also checks NULL + TOO_MANY_NODES
  and recovery (`limit_variants_fail_and_recover`).
- 2026-12-13 G1a (trans-v2-g1a), ADD part: merged trans-v2-core and trans-v2-g3 (kept all `CacheOp`
  variants); ported addCompose, addPermute, addSwapVariables, addVectorCompose,
  addGeneralVectorCompose, addNonSimCompose and their 5 recursive steps (cuddCompose.c 24/24). No
  core-fix. Oracle `oracle_g1a_add` (7 tests, 0.2 s release): value vectors on 3-6 vars, identity
  and random orders, canonicity by handle, no leaks, CheckZeroRef 0; GeneralVectorCompose against the
  recursive on/off expansion; NonSim against the documented deepest-first spec on non-interacting
  vectors plus a pinned regression of the C defect (C result checked against libcudd). Difftest
  `lockstep_g1a_add_*` (G1a ADD ops at 40% between exact-mode G3 ops, vars at random levels):
  default 66k steps + salts 11-14 at scale 3 (≈790k steps, ≈315k G1a ADD calls): values,
  DagSize and all hard counters identical to C at every step; NonSim with interacting vectors on
  fresh managers (2^20 cache): 600 + 4×1800 managers, identical. Mismatch rate of that case vs cache
  size (3000 seeds, 7 vars): 478 at 32 slots, 110 at 4096, 0 at default/2^20 (collision artefacts).
  Mutation (one RecursiveDeref -> Deref in cuddAddGeneralVectorComposeRecur) caught by both.
- 2026-12-13 (G3-add, branch `trans-v2-g3`): ADDs and the BDD<->ADD bridge ported (77/77
  G3-add rows, plus `Cudd_addRead`/`Cudd_bddRead` from cuddRead.c). No core-fix commits (only
  new `CacheOp` variants, per CORE_API.md). Verification: `oracle_g3` 12 tests green;
  `difftest_g3` (release) seeds 100-399 x 3000 steps (5-8 vars), 1000-1049 x 2000 (9 vars),
  5000-5199 x 1000: all 550 seeds agree with C, 760,443 node results compared (value vectors,
  DagSize, scalars); even seeds compare all hard counters exactly, odd seeds compare live
  nodes/size/order (keys/dead diverged in 1 seed, 221, through cache-dependent garbage, see
  Deviations). `lockstep_g3` 30 seeds x 1000 steps in `cargo test`. `readers_g3` (C via
  `fmemopen`): 300 random addRead/bddRead/Harwell inputs per run, and salts 0-3 at scale 10
  (12,000 inputs, 10,863 successful reads): return value, printed output, nx/ny/m/n, values,
  DagSize and counters equal; it found the `lny == 0` shift in addHarwell. `testcudd_g3`: 222
  output lines of testcudd's ADD parts equal to `r7x8.1.out`. Merged `trans-v2-core` (e145a66):
  `cargo test` green, zero warnings; after the merge `difftest_g3` seeds 7000-7099 x 2000
  steps: 100/100 agree, 126,834 node results, no keys/dead divergence.
- 2026-12-13 (G1b, branch `trans-v2-g1b`): ported cuddSat (rest), cuddLiteral, cuddEssent,
  cuddClip, cuddPriority (incl. `Cudd_addXeqy`, `Cudd_addHamming`, `Cudd_bddClosestCube` after the
  G3 merge), cuddSign, cuddSolve, cuddBddCorr and the G1-bdd rows of cuddUtil (`util_g1.rs`:
  PrintSummary, bddPrintCover, EstimateCofactorSimple, Epd/LdblCountMinterm, EpdPrintMinterm,
  bddPickOneMinterm, bddPickArbitraryMinterms, SubsetWithMaskVars, FirstPrime/NextPrime):
  coverage 126/134 rows (8 = memory helpers, see row). Oracle: `oracle_g1b` 20 tests (brute force
  over all assignments, canonicity, DebugCheck/CheckKeys/zero refs after each). difftest vs
  libcudd.a, committed seeds: 30 seeds × 1500 steps (10 vars), 20 × 1500 (permuted orders),
  10 × 2000 (8 unique / 64 cache slots, 14 vars), 40–50% G1b ops: 42019 G1b ops (36221 node results
  compared by truth table + DagSize, 24872 exact scalar/text results, 1092 skipped C-UB cases),
  hard counters equal after every step, DebugCheck every 100 steps; clipping 400 and closest-cube
  500 semantic cases (all also identical to C). Fresh seeds: salts 3, 11 (×2), 5, 9 (×3), 20–23
  (×5, release): all green. The first runs found the C UB cases above (essent sentinel, CofMinterm
  on constants) and the address dependence of ClosestCube. `cargo test --workspace` green, zero
  warnings.
- 2026-12-13 (G7-tests, branch `trans-v2-g7tests`): crate `ctests` with testcudd/testextra ports
  and the golden runner. Runner passes on the C binaries; testcudd 319/319 golden lines,
  testextra 26/31 (5 testZdd lines blocked on G4); with G4a+G2+G5 trial-merged 31/31 and 319/319,
  and C/Rust testcudd outputs identical for all 17 reordering methods and the other options listed
  under "Golden tests". `cargo test -p ctests`: 7 tests green (2 lib, 1 bin, 4 golden), zero
  warnings. Found: the timeout-handler re-registration bug (Design issues).
- 2026-12-13 (G2-reorder, branch `trans-v2-g2`): all of cuddReorder, cuddInteract, cuddGroup,
  cuddWindow, cuddSymmetry, cuddLinear, cuddAnneal, cuddGenetic, cuddExact ported (coverage
  133/142, missing = cuddLevelQ, owned by G5; no G2 code uses the level queue). Gates: zero
  warnings, `cargo test --workspace` green; `difftest/tests/reorder_g2.rs` (17 tests, ~15 s debug)
  compares every `CUDD_REORDER_*` method, `Cudd_ShuffleHeap` and auto-dyn with C after every call
  (return, perm, keys, slots, minDead, GC count, peak nodes, ReadNodeCount, all pool truth
  tables/minterm counts, DagSize, DebugCheck, PrintGroupedOrder/SymmProfile/PrintLinear text;
  auto-dyn: counters, reorderings and nextDyn every step). Committed seeds: 2076 reorderings
  (1741 changed the order), 636 shuffles, 43025 function checks, 1968 printouts, 170 auto-dyn
  reorderings in 38400 steps. Fresh seeds, release: salts 1/2/3/77 at
  scale 4 (8304 reorderings, 2552 shuffles, ~170000 function checks, 7872 printouts, ~570
  auto-dyn reorderings in 153600 steps per salt) and salts 4-8 at scale 10 (total 103800
  reorderings, 86438 order changes, 31900 shuffles, 2148548 function checks, 98400 printouts,
  6799 auto-dyn reorderings in 1920000 steps): all equal to C. Salts 1 and 2 first found the
  harness group/insertion UB (fixed, see Deviations). valgrind over the whole G2 difftest: the
  only C memory error is cuddExact.c:241 (`subtables[-1]`). `cudd/tests/oracle_g2.rs`: 18 methods
  x 4 seeds x 3 rounds with truth tables, canonicity, CheckKeys/DebugCheck; exact = optimum of all
  720 orders on 10 random-truth-table instances (beats symmetric sifting on 6); groups contiguous
  for 8 methods; linear sifting preserves minterm counts; exact with unused variables equals 40 C
  golden results. Mutation checks detected: `sort_by` instead of `util_qsort` in cuddSifting,
  EXC_PROB 0.45 in annealing, `wheel[popsize-1]` in genetic roulette, `<=` in exact's updateUB,
  exact replaced by symmetric sifting.
- 2026-12-13 (`trans-v2-corefix1`, reported by G7-tests): `timeout_handler_check` reinstalled
  a handler that had unregistered itself (`register_timeout_handler(None)` inside the handler,
  as testextra.c does). Fixed with a registration counter: the handler is put back only if no
  registration happened during the call, so the last registration wins as in C (also when it
  registers a different handler). Regression test `difftest/tests/timeout_handler.rs` runs
  the three cases (unregister, replace, keep) on C and Rust and compares call counts and the
  final registered handler; it fails on the old code (unregister case).
- 2026-12-13 G5-approx (trans-v2-g5): cuddApprox.c 20/20, cuddSubsetHB.c 12/12, cuddSubsetSP.c
  11/11, cuddDecomp.c 18/18, cuddSplit.c 5/5, cuddExport.c 12/12, cuddLevelQ.c 9/9 and G1a's blocked
  `Cudd_bddMinimize`/`Cudd_SubsetCompress`/`Cudd_SupersetCompress`. No core-fix commits. Merged
  `trans-v2-core` and `trans-v2-g1a` (incl. G3). Oracle `oracle_g5` (6 tests, 4-8 vars, identity and
  random orders): 3941 approximation results (12 subset/superset functions + SP hardlimit 0/1)
  are subsets/supersets of f, 1895 differ from f, 259 NULL only with C's "All computations are
  bogus" message; `Superset(f) == !Subset(!f)`; DagSize(f) <= threshold returns f for
  UA/OA/RUA/ROA/BUA/BOA/HB; SP hardlimit 3307 cases within the limit for threshold > numVars (144
  over it at threshold == numVars, C behaviour); all 8 decompositions recombine exactly (g&h = f,
  g|h = f, parts implied by / implying f); SplitSet returns exactly m minterms of S (> 500 cases,
  NULL for m > 2^n); bddMinimize agrees with f on c; FactoredFormString evaluates to f and the
  blif/dot/daVinci/DDcal dumps have one entry per node; DebugCheck/CheckKeys clean, no leaks
  except SplitSet's C leak. Difftest `lockstep_g5` (31 ops interleaved 40-60% with the core ops;
  results compared by truth table, DagSize, error code and stderr text, decomposition parts, dump
  text after the address filter; keys/dead/slots/minDead/GCs/peak after every step, DebugCheck
  every 100 steps): default 30 seeds x 1500 (10 vars) + 16 seeds x 1500 (16 vars, 16 unique slots,
  64 cache) + 10 x 1000 coverage = 79k steps; salts 1-3 at scale 3 (~650k steps, before the
  g1a merge) and salts 0, 4, 5 at scale 2 (~430k steps, after it, with ADD dumps): identical to C.
  Coverage run per op: 200-300 approximation calls each, 30-60 % of them changing f, 50-75 per
  decomposition, 109-160 per export function (BDDs and ADDs). Mutation checks: 7 of 10 injected bugs caught by the
  default run (export edge style, factored-form operator, decomposition random choice, UA quality,
  HB light-child count, SplitSet minterm scaling (crash), Minimize care-set quality); SP hardlimit inversion caught
  only at scale 6 (seed 21 step 1581); export mask choice is invisible after the address filter by
  design, DBL_MAX_EXP-1 in the numVars=0 default is not observable. `cargo test` green, zero
  warnings.
- 2026-12-13 (`trans-v2-corefix2`, reported by spec-conformance): `bdd_is_var` returned 1 for
  `!x`; now 0 as documented and as observed in C (UB there, see Deviations). Regression test
  `difftest/tests/node_accessors.rs` compares `bddIsVar`, `IsConstant`, `IsNonConstant`,
  `NodeReadIndex`, `T`, `E`, `V` with C on regular and complemented BDD variables, a new
  variable, a conjunction, an ADD variable and both constants; it fails on the old code.

- 2026-12-13 (G6-dddmp, branch `trans-v2-g6`): dddmp ported, 111/111 api_map functions.
  testdddmp port: test1-7 green (all script diffs, transcripts identical to the C program, 21
  C output files byte-identical, DebugCheck/CheckKeys verdicts at the 13 manager quits equal to
  C). oracle_g6: 11 tests (900 BDD array round trips over 5 varinfos x names/auxids x
  text/binary, checked by handle identity and in a fresh manager by truth table; 40 random ADD
  files; CNF round trips with 7 store methods on 30 random functions; 4 variable-matching
  modes; headers; misc formats; convert/display; failure paths). dddmp difftest vs libcudd.a: committed
  seeds 1-30 (~800 byte-identical files); at `CUDD_DIFFTEST_SCALE=10` with salts 0, 12345, 999:
  300 seeds each, 8068 / 8004 / 8119 files byte-identical (BDD text+binary, ADD, CNF all
  methods, header-less CNF, prefix/BLIF/SMV after renaming, Text2Bin/Bin2Text, DisplayBinary),
  6520 / 6234 / 6571 loaded roots equal to C's (truth table + DagSize), ~6500 DebugCheck +
  CheckKeys verdicts equal per salt (about 900 failing on both sides: the ADD/CNF bugs above;
  0-3 C DebugChecks skipped because C's `debugFindParent` would crash on a constant). Skipped
  as not comparable: ~400 CNF and ~95 BDD files per salt that C cannot read back (C bugs above).
  `cargo test --workspace` green, zero warnings.
- 2026-12-13 (G6-dddmp, after merging `trans-v2`): shims forward to the real G1/G3 functions;
  testdddmp 7/7 with 22 files byte-identical (now including `4b.bdd.tmp` after real sifting);
  oracle_g6 11/11. Difftest harness fixes: CNF round trip checks only the last root against the
  stored function (C's overlapping ranges); DisplayBinary guarded against C's `assert(i<4)`
  abort. `CUDD_DIFFTEST_SCALE=10`, 300 seeds each, salts 4242 / 2718 / 7331 / 60606: 8016 /
  8034 / 7969 / 8012 files byte-identical, 6460 / 6723 / 6473 / 6618 roots equal to C,
  6545 / 6616 / 6580 / 6657 DebugCheck+CheckKeys verdicts equal (875 / 879 / 902 / 871 failing
  on both sides; 6 / 4 / 13 / 7 C DebugChecks skipped), DisplayBinary C calls skipped 0 / 1 / 0 / 1.
  `cargo test --workspace` green, zero warnings.
- 2026-12-13 V-spec: spec conformance, default seed: C 272 names / 92 015 cases, 35 failing (all
  documented deviations or informative); Rust (bdd, bdd_util, add) 200 names / 65 105 cases, 24
  failing = C's set minus `cof_minterm` (C OOB, fixed in port) plus `bdd_is_var` (port divergence).
  Seed 7 x 300 cases: 491 043 C / 480 225 Rust cases, same failing sets.
- 2026-12-13 (X-cpp, branch `trans-v2-xcpp`, merges trans-v2 incl. G2): `cudd::obj` ported, 410/496 api_map X-cpp rows (81 pending on G4a/G5/`Cudd_addRestrict`, 5 not ported on purpose). testobj: 209 of 602 filtered
  lines of the C binary output compared and equal (207 produced, 2 emulated; 393 pending G4a/G5). testmulti: 4 threads,
  output equals `multi.out` (node counts after SIFT/SIFT_CONVERGE, minterms, orders, random numbers). obj_refcount:
  committed seeds 20 BDD sequences x 300 steps (truth tables over 6 vars, canonicity, `<=`) and 10 ADD sequences x 150
  steps (value tables), CheckZeroRef/DebugCheck/CheckKeys clean after each; salts 7919/123456/99 at scale 5 (30000 BDD
  + 7500 ADD steps each) green after bounding the ADD oracle to |v| <= 1e6 (CUDD leaves merge -0.0/0.0 and its
  `0 * inf` terminal case differs from IEEE). Mutation check: Clone without `Cudd_Ref` fails 3 refcount tests.
  `cargo test -p cudd`: 15 targets + doctest green, zero warnings.
- 2026-12-13 (G4a, review fixes): merged trans-v2 (G1, G2, G3, G5, corefix1). `zddIthVar`
  restored to C for the defined case (C defect kept, compared by difftest). GC return value soft
  after cache divergence. `cargo test -p cudd -p difftest -p support-difftest` green, 0 warnings.
  Seed 59286 (salt 50000): 15 single-seed runs + 24 runs of seeds 59200–59299 × 3000, all pass
  (59286 diverged softly in 5 of the 24). New salts 314159 and 8675309: 300 seeds × 3000 = 900 000
  steps each, 0 failures (soft divergence in 2 and 1 seeds), one-shot 2962 + 2953 trials.
- 2026-12-13 (PERF, branch `trans-v2-perf`): `cudd-bench` crate; 9 optimisation commits in
  table/cache/refs/util (+ handle layout `index << 4`). Rust/C wall-time geomean 1.04 -> 0.91
  (28 workloads, all results equal to C); every commit has bit-identical bench fingerprints,
  green cudd/difftest tests and 700 difftest seeds. `bench/RESULTS.md`.

- 2026-12-13 G1a-r (trans-v2-g1a-r, branched from trans-v2 at e24f76a): ported `Cudd_addRestrict` +
  `cuddAddRestrictRecur` (new `CacheOp::AddRestrict`; no core-fix). As in C, a failed recursion
  returns f (error code left set). Oracle `add_restrict_oracle` (3-6 vars, identity and random
  orders, 1800 calls, >300 proper restrictions): agreement with f where c = 1, result is f or
  strictly smaller, support within f's, f on disjoint supports, exact match with a value-vector
  model of the C recursion plus the size rule, canonicity, no leaks. Difftest: `Restrict` added to
  the G1a ADD ops; salts 0 and 21-25 at scale 3 (6 x 198k steps, ≈4.5k Restrict calls and ≈470
  proper restrictions per salt in the 7-var runs alone): values, DagSize and all counters equal
  to C. `Cudd_addRestrict` is cache-sensitive (on a miss it builds the OR of c's cofactors and
  maybe an oversized result, which die), so keys/dead once differed by 1 (salt 21, seed 21104),
  and clearing the computed table before each call removed the difference. Exact runs now clear
  it before each Restrict via `Cudd_SetVarMap`; `lockstep_g1a_add_live_counters` runs without
  clearing and compares live counters (0 divergent steps in 6 x 60k steps). Mutations: OR ->
  XOR of the cofactors caught by both; a missing `cuddDeref` caught by the oracle (leak).
- 2026-12-13 (G7-tests, after merging trans-v2 350e7ae): stubs replaced by the real calls
  (`Cudd_zddIntersect/Diff/PrintMinterm`, `Cudd_SymmProfile`, `Cudd_DumpDot/Blif`); golden:
  testcudd 319/319, testextra 31/31, runner still passes on the C binaries. 25 testcudd option
  sets identical to C (all reordering methods, autodyn, CMU, cache clear). Workspace gate
  `cargo test --workspace --no-fail-fast`: 222 passed, 31 ignored, 1 failed:
  `dddmp_testdddmp::test2_load_dddmp1_bdd_array` asserts every testdddmp input line is shorter than
  79 chars, and the file paths under this worktree's `target/tmp` are too long. It passes with
  `CARGO_TARGET_DIR=/utils/trans_proj/.temp/t7` (7/7): this depends on where the checkout lives
  and is not a library failure (G6 test design; suggest a shorter temp dir).
- 2026-12-13 (X-cpp update, branch `trans-v2-xcpp2`, merges trans-v2 350e7ae): G4a/G5 wrappers in `cudd::obj`
  (ZDD algebra, operators and ordering, approx, decomp, subset, ISOP, ports, dumps, factored form, `Display for Bdd`).
  `coverage.py --wp X-cpp` 445/496 (486/496 ported; 41 unmatchable names with spaces, 6 not ported on purpose,
  4 pending G4b/`Cudd_addRestrict`). testobj: 602/602 filtered lines compared (426 in sequence incl. 2 emulated,
  176 testZdd2 lines via a fresh manager, since `zddVarsFromBddVars` with existing ZDD variables needs
  `Cudd_zddShuffleHeap`, G4b). RefCell fixes: deferred clone refs, termination-callback panic caught and resumed
  (the verifier's re-entrancy reproducer now leaves CheckZeroRef 0; without the wrapper 2 tests fail with leaked refs).
  obj_refcount 20 tests (new: ZDD sequences 10 seeds x 200 steps vs set-family tables, G5 contracts 5 x 40
  functions, split_set, zdd_isop, callback/clone tests); salts 911/31337/4242 at scale 10 green.
  Workspace gate: `cargo build --workspace --all-targets` 0 warnings; `cargo test --workspace` 225 passed,
  0 failed, 31 ignored (documented C deviations in spec/test crates and `debug_groups`).
- 2026-12-13 (X-docs, branch `trans-v2-docs`, merges trans-v2 at 1fe2aee): rustdoc warnings 14 -> 0
  (+3 from the PERF merge fixed); crate docs, README, 7 new or asserting examples (all 9 run, each < 1.5 s
  in debug; `n_queens -- 10` needs `--release`), doc-tests 1 -> 26, lcache doc aliases, publishing
  metadata + LICENSE. `cargo test --workspace`: 54 targets, 242 passed, 0 failed (5 min 26 s, debug).
  `cargo publish --dry-run -p cudd`: packages 118 files (2.0 MiB, 394 KiB compressed) and verifies;
  the crate name is taken on crates.io (Design issues). No library behaviour changed.
- 2026-12-13 (X-capi, branch `trans-v2-capi`, merged trans-v2 5f8783b with the perf layout): crate
  `cudd-capi` exports all 468 cudd.h functions (373 generated, 91 hand-written, 4 aborting stubs for
  functions missing from the port). C differential programs (`capi/ctests/run_diff.sh`, same source
  linked to libcudd.a and libcudd_capi.a): t_bdd 281, t_add 942, t_zdd 88, t_reorder 90, t_misc 369,
  t_extra 49 lines identical; t_zddreord differs (cuddZddTreeSifting stub, G4b). Upstream
  (`run_upstream.sh`): testextra = extra.out; testmulti = C = multi.out; testobj = C up to testZdd2
  (G4b), testobj minus testZdd2 = C (337 lines). Shim bugs found and fixed by the programs:
  bddTransfer result slot, VerifySol ownership of yIndex, addRead's E on error return. Workspace:
  0 warnings, `cargo test --workspace` 217 passed / 0 failed, capi 2/2.
- 2026-12-13 (X-capi, merged trans-v2 1435bb9): `Cudd_addRestrict` (G1a-r) now generated (374
  generated, 91 manual, 3 stubs: `Cudd_MakeZddTreeNode`, `Cudd_zddShuffleHeap`, `Cudd_zddSymmProfile`);
  t_add.c calls it on 4 care sets (shared, single-variable and disjoint support): t_add 1033 lines
  identical to C. Re-run: t_bdd/t_zdd/t_reorder/t_misc/t_extra identical, t_zddreord still differs (G4b);
  testextra = extra.out, testmulti = C = multi.out, testobj minus testZdd2 = C (337 lines). Workspace
  build 0 warnings.
- 2026-12-14 (V-stress, branch `trans-v2-stress`, not pushed): stress regimes for the port.
  Tests `difftest/tests/stress_{limits,autodyn,timeout,hooks,threads,large}.rs` (33 tests; debug
  `cargo test -p difftest --test stress_*` about 12 s of test time; `CUDD_STRESS_SCALE` for long
  runs, `CUDD_DIFFTEST_SALT` for fresh seeds), module `difftest/src/stress/`, bin `stress`
  (triage runner with STRESS_SKIP/STRESS_VETO, `large`/`large-cmp`). Salts run: 0-15, 77, 4242,
  9001, 31337 (autodyn, all 20; veto 0-10, 77, 4242, 9001, 31337; timeout 0, 1, 2, 77, 9001; hooks
  0-5, 77, 9001, 31337 incl. scale 10; threads 3, 77 incl. scale 4). One port deviation fixed
  (core-fix `e56faad`, hook traversal); C defects listed under Deviations/V-stress; large-problem
  table there (results and counters equal C on all 20 runs, up to 5.4M peak nodes; Rust faster on
  16 of 20 and 20-50% less peak RSS). Shared files touched additively: `difftest/src/lib.rs`,
  `ops_g1a.rs`, `ops_g1b.rs` (AddXeqy harness fix), `ops_g3.rs`, `ops_g5.rs` (skip hooks for the
  stress configuration).
- 2026-12-14 (V-stress round 2, branch `trans-v2-stress`, not pushed): trans-v2 (G4b, perf2,
  gaps) merged in; ZDD reordering regimes `difftest/tests/stress_zdd.rs` (autodyn inside ZDD
  operations for all 8 methods, hooks/veto, memory pressure) and ZDD work in the `stress_hooks`
  fuzz; equal to C at salts 0-7, 77, 9001, no new defect (Deviations/V-stress). Shared files touched
  additively: `ops_g4a.rs`. 0 warnings; `cargo test --workspace` 383/0; difftest release 97/0 at the
  default salt and at salt 424242.
- 2026-12-14 (V-stress, branch `trans-v2-stress2` from origin/trans-v2 4cec0b9 + trans-v2-stress,
  not pushed): duplicate `run_hooks` after the merge dropped (trans-v2's audit copy kept);
  `stress_limits` salt-86002 failure diagnosed as a C computed-table collision (Deviations/V-stress),
  oracle made tolerant of cache-divergence differences only. 0 warnings, rustdoc 0 warnings.
- 2026-12-14 (V-stress oracle fix, branch `trans-v2-stress`, not pushed): origin/trans-v2
  (29083ec) merged in (no conflicts; trans-v2 has no `run_hooks` yet, so e56faad's stays);
  `stress_timeout` order-dependent outputs compared C vs Rust in lockstep instead of against the
  reference (Deviations/V-stress). 0 warnings.
- 2026-12-13 (G4b, branch `trans-v2-g4b`, trans-v2 incl. perf merged in): ZDD reordering
  ported (cuddZddReord, cuddZddGroup, cuddZddLin, cuddZddSymm; coverage G4-zdd 140/140) and the
  existing-ZDD-variables branch of `Cudd_zddVarsFromBddVars` (spec gate entry removed). No
  core-fix. 0 warnings; `cargo test -p cudd` green; `cargo test -p difftest --test reorder_g4b`
  4 tests (36 s debug); spec gate `rust_port` green. oracle_g4b: 13 tests (12 seeds x 9 methods x 3
  rounds with families/canonicity, all 120 orders of 5 variables vs sifting, shuffles, linear
  invariants, groups contiguous, realignment both ways, auto-dyn, SymmProfile and C-ABI
  `t_zddreord` golden values from C). difftest vs C (release, frozen binary on the merged tree):
  seeds 1-1000 x 400 steps (99 528 reorder ops: 51 985 zddReduceHeap, 26 318 order changes,
  4 274 shuffles, 21 755 realignment checks, 51 263 reorderings incl. auto-dyn, 2 082 198 ZDD
  comparisons) and fresh seeds 900001-900400 x 1000 steps at 40 % reorder ops (158 792 reorder
  ops, 83 908 zddReduceHeap, 43 428 order changes, 7 054 shuffles, 39 114 realignments, 81 732
  reorderings, 3 900 758 ZDD comparisons): 0 failures. Every reorder op compares return value,
  memory-in-use change, counters (keys/dead/keysZ/deadZ/slots/minDead/GCs), permZ/perm, group
  tree, univ, SymmProfile text, all pool ZDDs (families <= 12 vars, canonical DAGs, counts) and
  BDDs, and DebugCheck on both sides. Subtable-shrink scenario (memused wrap) and
  `Cudd_zddVarsFromBddVars(2)` + `Cudd_zddIsop` scenario (1200 ISOPs) also equal to C. Earlier
  campaigns found the C misbehaviours listed under Deviations/G4b; each is excluded by the
  generator. Mutation checks, all detected: `sort_by` instead of `util_qsort` in
  cuddZddSifting, missing `univ` update in cuddZddSwapInPlace, `<=` in symmetric sifting
  backward, linear-step undo threshold (lockstep, seed 1 each), memused without the C wrap
  (shrink test).
- 2026-12-13 (X-ergo, branch `trans-v2-ergo`, merges trans-v2 bb7d1ba): obj conveniences and
  dddmp store/load (see X-ergo row). `cudd/tests/obj_ergo.rs` 16 tests (random cases vs the C-style
  dddmp functions: byte-identical files for text/binary, single/array, names/auxids; loads vs the
  C-style loader for Ids/Names/AuxIds/ComposeIds and semantically incl. PermIds; truth tables;
  `count`/`count_double`; `Cudd_Init`; CheckZeroRef/DebugCheck/CheckKeys clean after GC) green
  with salts 0/911/31337/4242/77 at scale 5. Gates: `cargo build --workspace --all-targets`
  0 warnings; `cargo doc --workspace --no-deps` 0 warnings; `cargo test --workspace` 291 passed,
  0 failed, 31 ignored.
- 2026-12-13 (SAN: C under ASan+UBSan as a C-bug finder). Built an instrumented C CUDD into
  `.temp/cbuild-san` / `.temp/cinstall-san` (`-O1 -g -fsanitize=address,undefined,float-cast-overflow
  -fsanitize-recover=all`; configure needs `unset LD_PRELOAD` so libasan comes first). Helpers in
  `cudd-rs/verif-san/`: `build-c-san.sh`, `run-san.sh` (links libasan/libubsan into the Rust test
  bins via RUSTFLAGS `-lasan -lubsan` + LD_PRELOAD, LeakSanitizer off since CUDD frees on Quit),
  `known-defects.c` (unguarded minimal triggers of every known C defect), `dedup-san.py`,
  `run-all.sh`. Separate CARGO_TARGET_DIR `.temp/scratch-san/target`, logs in `.temp/scratch-san/logs2`
  (full dedup in `.temp/scratch-san/dedup-final.txt`). **Upstream `make check` 30/30 PASS under
  sanitizers; zero memory errors** in testcudd/testextra/testdddmp/testmtr/testst/testobj/testmulti.
  The only reports from the C suite are benign signed-overflow-in-hashing UB in nanotrav/testst
  (st_strhash st.c:923, MarkCacheHash cuddGenCof.c:1885, array_hash testst.c:372 / cuddGenetic.c:647:
  the hash is masked to the modulus, result deterministic — not a wrong answer). 50 deduplicated
  signatures total. Every real memory-corruption defect ASan flagged under the differential/spec
  harnesses is one the port already documents and does **not** reproduce (no `unsafe` in `cudd`):
  CofMinterm OOB (cuddSign.c:137/140, conformance+bdd_util), cuddExact subtables[-1]
  (cuddExact.c:241, reorder_g2), Harwell UB shift (cuddHarwell.c:359/496, readers_g3), addDoIthBit/
  addBddDoIthBit float-cast (cuddAddFind.c:258/cuddBridge.c:771, difftest_g3), zddDiffConst NULL deref
  (cuddCache.c:558, spec-vs-c zdd), zddVarsFromBddVars (addMultiplicityGroups cuddAPI.c, spec-vs-c
  zdd), AndAbstract negative cube (cuddBddAbs.c:390, spec-vs-c bdd B-1), Cudd_bddIsVar misaligned
  (cuddAPI.c:241, conformance), ApaIntDivision float-cast (cuddApa.c:327, diff_apa). New UBSan finds
  not previously in the defect list: the shift UB behind the known `Cudd_Inequality`/`Cudd_Disequality`
  N=0 bug (cuddPriority.c:724/764/779/794/912/951/966/981, conformance; port uses `wrapping_shl`), and
  a latent `st_strhash` INT_MIN heap overflow — a string hashing to exactly INT_MIN makes
  `((val<0)?-val:val)%modulus` negative, so `st_insert` writes to `bins[-2]` (crafted `sth.c`, and a
  6-char BLIF name crashes nanotrav: SIGSEGV at st.c:536); the routine overflow above is harmless, this
  value is not (port uses wrapping arithmetic and would panic on the bin index, never corrupt memory).
  **Defects ASan does NOT flag under our harnesses, only under `known-defects.c`** (the harnesses skip
  the exact inputs that trigger the C UB, by design): Mtr_ReadGroups overflow (diff_mtr skips >32-char
  tokens), addNonSimCompose heap overflow cuddCompose.c:1547 (non_sim_filter drops the index>=lastsub
  vector), cuddEssent two-literal-clause overrun cuddEssent.c:793-825/1368 (difftest skips f with var0
  not on top), ddWindowConv2 infinite recursion cuddWindow.c:237 (harness windows are non-degenerate),
  genetic roulette overrun cuddGenetic.c:882 (harness keeps population>=nvars), ApaPrintExponential
  negative precision cuddApa.c:691 (diff_apa avoids it), dddmp LoadCnf `*rootsPtrPtr[i]`
  dddmpLoadCnf.c:123 (harness drives ArrayLoad, not the single-root wrapper), zddIthVar out-of-order
  universe cuddAPI.c:356 (difftest skips), group-past-size ddCheckPermuation cuddReorder.c:2047
  (difftest defines groups within size). All difftest/spec-vs-c/support-difftest binaries and bins run
  green under ASan (difftest seeds 1-100 and 5001-5100 x3000, difftest_g3 1-200, difftest_g4a 50 seeds
  x100000 steps + 197 oneshots, reorder_g2/g1a/g1b/g5/g4a, conformance s1+s2, support-difftest salts
  1/3). Reproduce: `verif-san/build-c-san.sh && verif-san/run-san.sh build && verif-san/run-all.sh &&
  python3 -I verif-san/dedup-san.py .temp/scratch-san/logs2`.
- 2026-12-13 (X-capi2, branch `trans-v2-capi2` from trans-v2 e795315 with G4b): the last 3 stubs
  are real exports (`Cudd_zddShuffleHeap`, `Cudd_zddSymmProfile` generated, `Cudd_MakeZddTreeNode`
  manual): 376 generated + 92 manual = 468, 0 stubs. Shim bug found by full testobj (testBdd5):
  the dump functions read `SIZE` input names, past the end of a shorter C array (SIGSEGV in
  `Cudd_DumpDot`); now only the names of reachable variables are read, as in C (regression in
  t_misc). run_diff.sh: all 7 programs identical (t_add 1033, t_bdd 281, t_extra 49, t_misc 414,
  t_reorder 90, t_zdd 88, t_zddreord 100). run_upstream.sh: testextra = extra.out; testmulti = C =
  multi.out; full testobj C = Rust (603 lines), both = test.out except C's line-82 newline.
- 2026-12-13 (G7, branch `trans-v2-nanotrav`): merged trans-v2-support and trans-v2-core (to
  e145a66; `Cudd_SetTree` now from the core). nanotrav ported in full (crate `cudd-rs/nanotrav`, `#![forbid(unsafe_code)]`, zero
  warnings). Stage 1 harness (scratch, not committed): C binary vs Rust on every .blif at -p 2/3
  with -nobuild, the -second pair, 32 edge cases, 400 random BLIF mutations, option errors and -f
  option files: 486/486 identical stdout/stderr/exit status. Golden runner `nanotrav/golden.py`:
  C 13/13, Rust 1/13 (s27b); blockers per test in the table above. 81 package functions are
  stand-ins in `nanotrav/src/pending.rs` (G1, G2 linear/symmetry, G3, G4, G5, G6,
  `Cudd_MakeTreeNode`, `ApaDdView` for DdManager).
- 2026-12-13 (G7): merged trans-v2 585e8f1 (G1a/G1b/G2/G3/G5/G6/corefix1). All stand-ins except
  the 14 ZDD functions replaced by library calls (dddmp through `cudd::dddmp::cudd_bdd_store` /
  `cudd_bdd_load`). Golden 11/13: the two failures are the ZDD parts of C17 and s641. Full
  C-vs-Rust comparison at `-p 1` (all output, statistics included) and `-p 2`: only times, process
  statistics, address-dependent soft counters, the ZDD parts and the `Cudd_DumpBlif` address names
  differ; no port bug found. Stage-1 harness still 486/486. Note: `cargo test --workspace` in this
  worktree fails `dddmp_testdddmp::test2_load_dddmp1_bdd_array` with "path too long for testdddmp":
  the test replicates C's `fgets(row, 80, stdin)` limit and the paths under
  `.temp/wt/nanotrav/cudd-rs/target/tmp` are longer than in the main checkout (environment-dependent,
  not a nanotrav change).
- 2026-12-13 (G7): merged trans-v2 350e7ae (G4a). 13 ZDD stand-ins replaced by library calls;
  only `Cudd_zddSymmProfile` (G4b) remains. `Cudd_zddCoverPathToString` returns `Option<String>`;
  nanotrav prints `None` as C's printf prints NULL, "(null)". Lesson for stand-ins: a trait
  method taking `&mut self` is chosen over an inherent `&self` method on a `&mut DdManager`
  receiver, so the old stand-ins for `zdd_first_path`/`zdd_next_path`/`zdd_cover_path_to_string`
  still compiled and ran after the merge (pending.rs doc updated). Golden still 11/13: the ZDD
  tests of C17 and s641 now match C, but `Ntr_testISOP` fails because `Cudd_zddVarsFromBddVars`
  with existing ZDD variables needs `Cudd_zddShuffleHeap` (`TODO(G4b)` in api_zdd.rs, returns 0).
  C17/s641 full output at `-p 1` and `-p 2` matches C up to that point (`-p 3` prints node
  addresses: artefact). Stage 1 486/486; workspace builds without warnings; tests green except
  the environment-dependent dddmp path-length test noted above.
- 2026-12-13 (G7): merged trans-v2 e795315 (G4b, plus perf, docs, capi, g7tests, xcpp2, g1a-r).
  Last stand-in (`Cudd_zddSymmProfile`) replaced; `pending.rs` is now empty. Golden **13/13**
  (C17 and s641 pass: ISOP needed G4b's `Cudd_zddShuffleHeap`). Full `-p 1` output vs the C
  binary, statistics included: C17 83/83 lines, 3 differ (input blocks and context switches,
  process statistics); s641 1385/1385 lines, 11 differ (cache look-ups/hits/insertions/
  collisions/deletions, cache used slots, used unique buckets, nodes reclaimed, and the 3
  process statistics). The other 11 tests: same line counts as C, only the same kinds of soft
  counters and process statistics differ. Stage 1 486/486; `cargo build --workspace
  --all-targets` 0 warnings; `cargo test -p nanotrav` green. Merge note: trans-v2 had lost the
  G4a core-fix design-issue bullets (`DdGen` fields, `cudd_cache_lookup2_zdd`, `Cudd_zddIthVar`,
  `CacheOp::h()` tag spacing, address-dependent cache hits); they disappeared in the g7tests
  merge 3dedfcb (resolution in 959e818). This merge keeps them (taken from this branch).
- 2026-12-13 G1a flake fix (trans-v2-g1a-flake, from e795315): `lockstep_g1a_add_non_sim_interacting`
  failed at salt 1, seed 100734 (7 vars). Root cause: the documented C defect of
  `Cudd_addNonSimCompose` (cache key (f, abstracted key, cube) shared by calls with different
  cofactored vectors) plus a slot collision. `ddCHash2` adds two operands, so the collision
  happened at every cache size (4096 to 2^22): C had 109 cache hits and Rust 110, and Rust equals a
  perfect-cache model of the recursion while C does not. The harness now runs a value-vector model of
  `cuddAddNonSimComposeRecur` (no cache) and records each (f, key, cube) result. If no triple has
  two different results, the C result is cache-independent: C, Rust and the model must be equal
  (values, DagSize, counters). Otherwise only NULL status and DebugCheck are compared. Salt 1 (447
  deterministic calls, 153 cache-dependent of which 1 differs) passes 10 out of 10 runs; fresh salts
  31-33 pass with 0 cache-dependent mismatches. An injected wrong Rust result (one value) and a
  recursion mutation (swapped f cofactors) are both caught. Workspace: 0 warnings, all tests pass.
- 2026-12-14 (V-panic, branch `trans-v2-panic`): public-API robustness. Inventory script
  (`.temp/scratch-panic/scripts/inventory.py`): 74 unwrap / 50 expect / 17 panic! / 27 assert! /
  97 debug_assert! / 3126 indexings in non-test code. Fuzzers: fuzz_api clean (0 non-UB panics) on
  400x40 at salts 0, 4242 and 9090, and over 3000 seeds isolated per seed (0 aborts, 0 hangs);
  fuzz_obj clean on 3000 seeds and salts 1/2/3/77; fuzz_files clean on 150 mutants/sample at salts
  0, 9, 31, 77, 123, 500 (no aborts under 4 GB, no obj panics); fuzz_blif clean on 3x10000 mutants.
  Classified: 7 class-a core-fixes, 1 port bug, ~45 obj argument checks (Err(InvalidArg) /
  DifferentManager / "Invalid argument:" panics) for C-UB inputs. Gates: workspace build 0
  warnings, `cargo test --workspace` 73 suites ok, difftest at the default salt and salt 271828 ok,
  CI fuzzers 11 s / 2 s / 7 s / <1 s.
- 2026-12-14 (V-panic, correction): `tests/panic_regress.rs` has 13 tests (the V-panic row says 14).
- 2026-12-14 (V-panic HOLD, branch `trans-v2-panic`, head `54e4b42`): merged origin/trans-v2
  (`77033b0`), core-fixes `b0e6cb5` (MMoutOfMemory + fallible interact/CNF tables) and `fc1972e`
  (dddmp permsupport numbering), obj cover ops need an even ZDD size (`82e7aeb`), fuzzers run in a
  child (ulimit -v 4 GB, -t 600 s) with Cudd_OutOfMemSilent and reclassified (`ecf14f5`, `3d8b33a`,
  `54e4b42`; see Design issues). `tests/panic_regress.rs` now has 14 tests. Fresh salts
  92001-92010 and 93001-93010, and the integrator salts 82005-82012 / 91003 / 91007:
  fuzz_api / fuzz_obj / fuzz_files / fuzz_blif all ok (load ~45:
  fuzz_api 18-49 s, obj 4-10 s, files 15-36 s, blif <1.1 s). Gates: workspace build 0 warnings,
  `cargo test --workspace` 84 suites ok, difftest default salt ok and salt 93100 24 suites ok.
  Note for the integrator: difftest salt 91234 aborts in C (lockstep_g1a, mtrGroup.c:648 assertion
  in Mtr_PrintGroupedOrder): a C-side assert hit by the generator, independent of this branch.
- 2026-12-14 (objfix, branch `trans-v2-objfix` on obj-contract 9b4e25f): fuzz_api salt 89002
  [add_compose] non-UB hit (seed#87 step 7) was a fuzzer tagging gap: `Cudd_addCompose` requires
  a 0-1 ADD g (cuddAddComposeRecur -> cuddAddIteRecur(g, ..) takes cuddT of another constant);
  the fuzzer now marks it ub and its site report samples the first non-UB hit. No port change.
  Fuzzers at salts 0 / 89002 / 94001 / 94002 ok; build 0 warnings; `cargo test --workspace` ok.
- 2026-12-13 flakefix (`trans-v2-flakefix`): `lockstep_g1b_small_tables` and
  `lockstep_g5_16_vars_small_tables` failed ~3/5 runs at salt 70909 x3 (C's keys/dead vary from run
  to run because C's computed table hashes heap addresses; Rust is deterministic). Both harnesses now
  use the g3/g4a "soft keys/dead after cache divergence" rule through shared helpers in
  `difftest/src/lib.rs`: `check_counters_soft` (a counter difference is accepted only when the cache
  statistics differ, live nodes `keys - dead`, size and order are equal and `Cudd_DebugCheck` is clean
  on both sides; the step goes to `RunStats::diverged_at`, after which live nodes/size/order stay
  strict) and `soft_gc_result` (only the freed-node count of `cuddGarbageCollect` may then differ;
  every other result, truth table and DagSize stays strict). Evidence: 20/20 runs of both harnesses at
  salt 70909 x3 pass (divergence accepted in 18 runs, at most 2 seeds per run); fresh salts 31337 and
  524287 x3 pass for all of lockstep_g1b and lockstep_g5. Local mutations (not committed) are still
  caught at salt 70909: a wrong FindEssential condition (g1b, step 78, truth tables differ), a wrong
  heavy-branch light-child count (g5, truth tables differ) and a leaked then-branch reference in
  BuildSubsetBdd (g5, step 547: cache stats differ and DebugCheck is clean, but the live counts
  differ, so the difference is rejected). `cargo test --workspace`: 59 targets, 263 passed, 0 failed;
  0 warnings.
- 2026-12-13 flakefix v2 (`trans-v2-flakefix`, after the integrator's HOLD): merged trans-v2
  (764ef97). The soft rule's live measure was `keys - dead`, which also counts unreferenced nodes
  never counted dead until a GC removes them, so it depends on GC timing (salt 74001 x3, seed
  74001106 step 2265: C one GC ahead, `keys - dead` 26566 vs 26612, `Cudd_CheckZeroRef` 26563 on both
  sides). `check_counters_soft`/`soft_gc_result` now compare `Cudd_CheckZeroRef` (+ size and order);
  it is only called when the hard counters differ, on both sides alike (it clears the death row).
  Evidence: both small-table harnesses at salt 74001 x3 10/10 runs pass (divergence accepted in 4),
  salt 70909 x3 10/10 (6), fresh salt 271828 x3 2/2; a leaked then-branch reference in
  BuildSubsetBdd (local mutation, not committed) is caught at seed 70909100 step 547 with
  CheckZeroRef C 1272 / Rust 1273, a wrong FindEssential condition at seed 70909900 step 78.
  `cargo test --workspace`: 68 targets, 323 passed, 0 failed; 0 warnings. Separate, pre-existing
  issue (not addressed): with salt 271828 x3, `lockstep_g1b_permuted_order` fails intermittently
  at seed 271828509 step 2388, `Cudd_MinHammingDist(.., upperBound 3)` C 3 / Rust 2, with the hard
  counters equal up to that step; it reproduces on 764ef97 without this change (1 of 3 runs).
  C's result depends on `F->ref != 1` (which nodes enter its local table) and on reusing values
  computed under smaller bounds, so it is not covered by the counter rule.
- 2026-12-13 (VERIF-1, branch `trans-v2-verif`): Kani 0.68 / CBMC 6.11 bounded proofs. 12 Rust-only
  harnesses verified (handles, hash bounds, rehash split, cache keys; 7-24 s, about 0.4 GB each);
  12 C-vs-Rust harnesses verified through `-Z c-ffi` (ddHash x2, cache slots x2, Cudd_Prime p < 2^8,
  Apa add/subtract/compare/shift/power-of-two; 1-37 s, < 0.6 GB). `apa_int_division_exact` fails
  as intended (C-deprecated inexactness, reproduced in C). Timeouts (20 min): Apa short/int
  division equivalence, Cudd_Prime with p < 2^10 / unwind 40. Manager level: concrete Cudd_Init
  verifies in 213 s / 3.7 GB only with chunk 16 + `--max-field-sensitivity-array-size 4096`;
  one symbolic cuddUniqueInter step hits the 8 GiB cap (3 configurations, 340-446 s), so
  canonicity / ite / GC harnesses (written, in `verif_kani.rs`) are recorded as intractable.
  `cargo test -p cudd --test verif_c_defects`: 3 passed.
- 2026-12-13 G1b flake fix (trans-v2-g1b-flake, from 831da88): `lockstep_g1b_permuted_order` failed
  intermittently at salt 271828 x3 (seed 271828509 step 2388, `Cudd_MinHammingDist(.., 3)`: C 3,
  Rust 2). Root cause: the documented C defect of `cuddMinHammingDistRecur` (local table keyed by
  the node only, stores values truncated by the residual bound for `ref != 1` nodes), together with
  the `DdHashTable` resize quirk (rehash with `ddLCHash2(k,k)`, lookup with `ddLCHash1`): hits, and
  so the result, depend on addresses (3 of 5 C runs gave 3). The harness now runs a model of the
  recursion (`MhdModel` in ops_g1b.rs): every returned value lies in [min(d,1), min(d,ub)], so the
  set of (node, bound) visits is cache-independent; the model computes the values each call can
  return (fresh values plus, for `ref != 1` nodes, values computed at the node's other bounds). If
  that set is a singleton, C = Rust = min(d, ub) exactly (d checked against the truth table);
  otherwise both must lie in the set, and constants 0..=ub are pinned on both sides so `keys`/`dead`
  stay comparable. New test `min_hamming_dist_model` (threshold functions, many shared nodes)
  asserts both paths are exercised (salt 0: 1180 exact, 20 set). Salt 271828 x3 passes 10/10
  (C != Rust in 6 of the runs, accepted by the model); fresh salts 8675309 and 1618033 x3 pass.
  Injected Rust bugs (dropped +1 on the E branch, cache hit returns h+1, no minterm swap, bound not
  decremented) are all caught. Workspace: 0 warnings, all tests pass.
- 2026-12-13 (G3 fix, branch `trans-v2-g3fix`): ADD apply operators propagate failures of their
  terminal cases (mutation-study finding: `Cudd_addMinus` + reordering, C segfaults; see
  Deviations, G3-add). New `oracle_g3_reorder` (8 rounds x 18 calls with sifting forced inside
  each operator, 144 results; salt 8675309 x10: 1440 results, every operator reordered inside
  the call) fails on the old code and passes now. Gates: `cargo build --workspace --all-targets`
  0 warnings, `cargo test --workspace` 67 suites / 313 tests green; fresh salt 8675309 x5:
  lockstep_g3 30 seeds / 95,041 node results, readers_g3 1500 inputs; `difftest_g3` seeds
  9100-9299 x 2000 steps: 200/200 agree with C, 253,815 node results, no keys/dead divergence.
- 2026-12-13 (G3 fix, narrowed after the integrator's hold; trans-v2 764ef97 merged): Minus's
  negation failure is a failure only after a reordering or on a constant G; otherwise C's
  "not terminal, continue" is kept. New `minus_termination_g3` difftest (C in child processes):
  salts 0, 1, 2, 31337, 271828 at scale 10 = 7475 cases compared with C, 1225 of them finish
  with a correct result and `CUDD_TERMINATION` set (C continued after the NULL), 25 cases
  where C segfaults (Rust returns NULL), 0 cache-dependent cases; the 5e4a7df rule fails it
  (NULL where C returns the result). `oracle_g3_reorder` still green (salt 271828 x10: 1440
  results). Gates: 0 warnings, `cargo test --workspace` 70 suites / 325 tests; fresh salt
  271828 x5: lockstep_g3 30 seeds / 95,017 node results, readers_g3 1500 inputs; `difftest_g3`
  seeds 9400-9599 x 2000: 200/200 agree with C, 253,756 node results, no divergence.
- 2026-12-13 (G3 fix, test hold): `minus_termination_g3` compared the hard counters strictly and
  failed at salt 79003 x50 case 1509 whenever C's address-hashed cache got fewer hits (C 39-41,
  Rust 45; slots C 672 vs Rust 688; callback never reached). It now applies the shared
  soft-counter rule: new `difftest::check_counters_soft_states` = `check_counters_soft` on
  captured states (counters, cache stats, DebugCheck, CheckZeroRef, read in that order; C runs in
  child processes). Results, error codes, callback calls and DebugCheck stay strict. Merged
  trans-v2 (cd1cbae). Salt 79003 x50 run 11 times: green every time, case 1509 accepted under the
  rule in 4 runs and equal in 7 (C varies run to run); salts 79001, 79002 x50 and fresh salt 86420
  x50: green (about 7475 cases each, 1205-1258 finish correct with CUDD_TERMINATION, 15-27 C
  segfaults). Workspace: 0 warnings, `cargo test --workspace` 71 suites / 328 tests.
  Correction to the line above: salt 79003 x50 was run 12 times (1 + 5 + 6), case 1509 accepted
  under the soft rule in 4 runs and equal in 8.
- 2026-12-13 (PERF2, branch `trans-v2-perf2`): 24 new bench workloads (reordering methods, autodyn, ZDD
  ISOP/cover algebra/set ops/ZDD reordering, dddmp store/load); they found the G2 window-conv bug above
  (fixed, `5b9fde0`). 6 optimisation commits (inline deref fast paths, cuddSwapInPlace/cuddLinearInPlace/
  cuddZddSwapInPlace loops, 24-byte DdHashItem, cuddUniqueInterZdd cold paths): Rust instructions -23%
  on exact/anneal/genetic, -11% on ZDD workloads; pass-2 wall -3.7% (direct A/B), Rust/C geomean over 52
  workloads 0.96 -> 0.93, all results equal to C. Every commit: bit-identical fingerprint of 52 workloads,
  cudd + difftest tests, difftests at default salt and salt 90417 (difftest 300+200 seeds, g3 200, g4a/g4b).
  Final: workspace 0 warnings (release + debug), `cargo test --workspace --release` 313 passed / 0 failed.
  `bench/RESULTS.md` "Pass 2".

- 2026-12-13 (V-gaps, branch `trans-v2-gaps`; merged trans-v2-mut, then trans-v2 94704fb): tests for
  the gaps left by the mutation study.
  Fault injection (`difftest/tests/fault_injection.rs`): the free list is cut and
  `Cudd_SetMaxLive(0)` set, or a post-GC hook is used with `Cudd_SetMaxMemory`. Results:
  2319 out-of-nodes cases and 177 max-memory cases (133 failed), C == Rust on outcome, error
  code, keys/dead, CheckZeroRef, DebugCheck and CheckKeys. Reordering out of memory, 15 methods:
  every failure is inside `cuddSwapInPlace`.
  memory_in_use minus the cache share is identical in all difftest suites, so it is now a
  hard counter.
  Cache contract: 39 more ops, plus operand order, shared operands and cache resize.
  ZDD set-family oracle with 51 GCs. Cudd_PrintInfo text vs C (36 of 48 lines exact).
  Clipping AND/AndAbstract: CheckZeroRef balance per call plus check_counters_soft vs C. 4
  injected missing derefs (`.temp/scratch-gaps/clip_leak.py`) are now caught per call by both
  lockstep_g1b and oracle_g1b. Before, lockstep_g1b caught none, and oracle_g1b caught them only
  through its final CheckZeroRef or a value check.
  C defects: see "V-gaps: C defects kept".
  Mutation re-run (`verif/harness/rerun.py`, profile mut, all cudd and difftest test targets
  including lib unit tests):
  - Merge base: 17 of the 50 survivors are already killed (trans-v2-mut tests).
  - With V-gaps, 14 more are killed: M018 M034 M038 M041 M059 M060 M066 M086 M103 M112 M120
    M129 M191 M251.
  - 18 survive, all equivalent: M006 M014 M019 M024 M032 M045 M058 M071 M083 M104 M117 M143 M156
    M200 M201 M211 M231 M248.
  - M170 cannot be placed in the current code.
  - Study total: 237 killed of 255 placeable mutants (was 206/256).
  New tests take about 14 s in debug (fault_injection 7 s, the rest under 1 s; lockstep_g1b
  unchanged at 6 s). `cargo build --workspace --all-targets`: 0 warnings;
  `cargo test --workspace`: all pass.
- 2026-12-14 (V-defects, branch `trans-v2-defects`): C defect catalogue `C_DEFECTS.md` (121 entries: high 15, medium 39, low 67; wrong result 36, crash 23, memory safety 21, doc mismatch 14, UB 9, accounting 7, ref leak 6, nondeterminism 3, other 2). Reproducers `c_defects/repro/` (112 files) re-run against `.temp/cinstall` and `.temp/cinstall-san`: `c_defects/run_all.sh` 111 passed / 0 failed / 1 skipped (CD-111, binary-code Unused bit, not observable). Corrections to earlier notes: CD-027 (V-panic's c-1/c+1 overflow is port-only; real C UB is N = 31), CD-035 (CharToVect after reordering does crash C), CD-042 (clipping run-to-run variation not reproduced), CD-061 (GetCofactors2 dead drift ends in a GC abort), CD-109 (CNF node mode: id-1 collision, not the order). Workspace untouched (no Rust/Cargo change).
- 2026-12-14 (V-usable, branch `trans-v2-usable`): usability study, `USABILITY.md`. `and_limit` checked against C (limits 1..1000 -> TooManyNodes, 100000 ok, 4019 nodes; identical). Example checks: queens 92/352/724, Peterson 10 states (explicit-state check), domino tilings 36/6728/12988816, C(20,5)=15504. Gates: `cargo build --workspace --all-targets` 0 warnings; `cargo doc --workspace --no-deps` 0 warnings; `cargo test --workspace` 360 passed, 0 failed (60 ignored, pre-existing).
- 2026-12-14 (V-usable round 2, branch `trans-v2-usable`): obj-layer fixes from USABILITY.md. Argument checks give `Err(InvalidArg)` (permute, eval, vector_compose, swap_variables, compute_cube phase, shuffle_heap, ...; `Bdd::eval`/`Add::eval` now return `Result`). `Zdd::count` overflow gives `Err(InvalidArg)`. New `CuddError::DifferentManagers` for Result methods; `partial_cmp` is `None` across managers. Iterators `Bdd::cubes`, `Add::cubes`, `Zdd::sets` hold the manager borrow and flush queued refs on drop (this rediscovered the deref_node ordering bug, trans-v2-panic e0db32f). `Display` for Zdd/Add; obj re-exports CuddReorderingType etc. The C-style layer and `hamming` are unchanged. Tests `cudd/tests/obj_usable.rs` (10) and doctests. Gates: build --workspace --all-targets 0 warnings, doc --workspace 0 warnings, test --workspace 378 passed / 0 failed (60 ignored, pre-existing).
- 2026-12-14 V-audit (trans-v2-audit): core-fix b7bfb69 (hook lists walked live like C's linked lists;
  regression `audit_hook_lists_changed_by_running_hooks`, 12/18 cases differed before, 0 after). New
  `difftest/tests/audit_core.rs` (10 tests, lockstep against libcudd with the shared soft rule; DebugCheck
  and CheckKeys compared on both sides every step). Default run: every scenario strict at every step;
  TOO_MANY_NODES, MAX_MEM_EXCEEDED and CUDD_TERMINATION reached with identical counters. Random rare
  configs, salts 1-5 x50 (2500 cases, 352k steps): all green, 96-97% of steps strict, 81-95 cases per
  salt with an error code, 225-262 with reorderings; 11 cases hit the kept cuddUniqueInterZdd keys defect
  (DebugCheck fails identically), and 2 cases segfaulted C after a failed cuddZddInitUniv until the test
  stopped ZDD steps there (C UB, documented). Gates: 0 warnings (build, doc), `cargo test --workspace`
  72 suites / 339 tests; fresh salt 424242: `cargo test -p difftest` 20 suites / 64 tests green.
- 2026-12-14 V-audit2 (branch trans-v2-audit2, 08ac7a0, 046df70, c578a46): review of the 18
  algorithm files (cache tags 140/140 equal; terminal cases, retries, failure paths). Core-fixes:
  `Cudd_Decreasing` NULL caching (new), negative set sizes (duplicate of trans-v2-panic). Test
  `difftest/tests/audit2_algo.rs`, default: shared-cache sequence 2400 steps (all with strict
  counters), out-of-nodes sweep 2314 cases, interrupted Decreasing 8 cases; scale 10 at salts
  0, 515151, 1-8 (sequence, Decreasing) and 515151, 1, 2 (also the sweep): green. Gates: build
  and rustdoc 0 warnings; `cargo test --workspace` 349 passed; `cargo test -p difftest` at
  fresh salt 616161: 65 passed.
- 2026-12-14 V-auditr: reordering audit, 144 C functions (symmetry 13, linear 14, group 24, window 9, exact 15, genetic 11, anneal 10, reorder non-core 20, interact 7, mtr 21; plus the lazy-sifting/tree API helpers). 3 core-fix commits (7f1ae3d, 9e50f77, 393fb74). New tests: audit_reorder.rs 8 (incl. 295 termination-callback runs, 19 methods x extreme parameters, autodyn 150 reorderings, linear with 62-70 vars), audit_mtr.rs 1. `cargo test --workspace`: 353 passed, 0 failed (31 ignored), 0 warnings; difftest + support-difftest with CUDD_DIFFTEST_SALT=914273: 83 passed, 0 failed; `cargo doc --workspace --no-deps`: 0 warnings.
- 2026-12-14 (V-deduct, branch `trans-v2-deduct`): deductive verification feasibility study with Verus
  0.2026.12.06.d8ac11a. The prebuilt zip plus pinned rustc 1.100.1 took about 5 min to install (isolated
  RUSTUP_HOME under `.temp/tools`). `verif-deduct/`: token-identical annotated copies of 63 port items, kept in
  sync by `check_sync.py` (self-test 2593/2593 mutations detected). `run_verus.sh`: 183 verified, 0 errors,
  about 5 s, 0.45 GB.
  Proved, unbounded:
  - all APA helpers except ApaIntDivision (functional spec over digit arrays);
  - the handle algebra;
  - the hash range for every shift, plus rehash split and slot bound;
  - Cudd_Random/Srandom range, invariant and exact LCG steps;
  - the cuddUniqueInter insertion walk (termination, sorted insertion, canonicity).
  ApaIntDivision is exact iff divisor <= 2^21: paper proof, plus `verif-deduct/kani` tests over 6M steps
  (adversarial and random), plus a reproducer `0x00200000_ffffffff / 0x200001` that gives q=0, r=0.
  The Kani step proof timed out (30 min, CBMC FP division).
  Finding: `Cudd_Srandom(+-2147483563)` is equivalent to seed 1 (C too, checked on libcudd.a).
  No port bug; library unchanged. Journal: `journal/deduct.md`.
- 2026-12-14 V-auditr follow-up: audit_reorder failure at SALT=85002 was the harness reading the linear matrix before it exists (C assert cuddLinear.c:156; config skipped), and salts 31337/4096 exposed a C heap overflow in ddWindowConv2(low,low) (cuddWindow.c:258; C no longer run there). audit_reorder 7/7 at salts 85002, 31337, 770011, 4096, 123457, 600613 (one thread) and 85002 (parallel); valgrind on one_level_partial_group: 0 errors.
- 2026-12-14 (V-auditz, branch `trans-v2-auditz`): ZDD audit C vs Rust. Core-fixes 4baf3f1 (hook walk;
  duplicate of e56faad/b7bfb69) and e03fea3 (addMultiplicityGroups past dd->size). New test file
  `difftest/tests/auditz_zdd.rs` (6 tests). New deviations: see "V-auditz (ZDD audit, C vs Rust)".
  `cargo test --workspace`: 351 passed, 0 failed, 0 warnings; difftest with CUDD_DIFFTEST_SALT=24291713:
  67 passed; `cargo doc --workspace --no-deps`: 0 warnings.
- 2026-12-14 (V-auditz round 2, branch `trans-v2-auditz`): `difftest::env_parse` (521b770; malformed
  env values panic), `ops_g4b::run_script` + `difftest/tests/auditz_zdd_reorder.rs` (f428465, 7 tests,
  about 24 s in debug). No C/Rust divergence; two C defects documented under Deviations/V-auditz
  (bddFixTree stale low after realignment, refined RANDOM_PIVOT/SYMM_SIFT_CONV tree conditions).
  `cargo test --workspace`: 359 passed, 0 failed, 0 warnings; difftest with CUDD_DIFFTEST_SALT=91827364:
  75 passed; `cargo doc --workspace --no-deps`: 0 warnings.
- 2026-12-14 V-audit7 (branch trans-v2-audit7, 26957ab, 14d16a7, 1571204, 72923d1): review of
  st, mtr, epd, util, cuddUtil (rest), cuddApa, cuddRead, cuddHarwell, cuddLevelQ, cuddInit,
  cuddExport. Four core-fixes (ReadGroups separators, `%lf` hex/dangling exponent, cstringstream,
  util_file_search modes), each with a C lockstep test that fails before the fix. audit7_util:
  8360 results per default run (83 600 at scale 10, salts 1, 2, 3, 77), out-of-nodes sweep 585
  cases; audit7_readers: 3023 tokens (60k at scale 20, salts 1-5); audit7_support: 3014
  ReadGroups inputs, 1773 APA cases, 6093 cstringstream steps, 42 file-search cases. Gates:
  build and rustdoc 0 warnings; `cargo test --workspace` 368 passed; `cargo test -p difftest
  -p support-difftest` at fresh salt 717171: 84 passed.
- 2026-12-14 (V-audit6, branch `trans-v2-audit6`): audit of `cudd::obj` and `capi/`. Fixes: capi-fix 237267a (heap overflow in `Cudd_addRead`/`bddRead`/`addHarwell` variable arrays), capi-fix 7bda356 (shim state across `Cudd_Quit`, `Cudd_UnregisterOutOfMemoryCallback`, timeout handler read-back), core-fix a771db5 (obj matrix readers leaked references). New tests: `cudd/tests/obj_audit6.rs` (16 pass, 3 ignored documenting a new C defect and two trans-v2-panic fixes; exact refcount invariant over 24 seeds x 150 steps, salts 1000/5000/9000 x scale 3 also clean), `capi/tests/audit6.rs` (3, all fail before the fixes), `capi/ctests/t_audit6.c`, `capi/ctests/run_valgrind.sh` (8/8 clean; t_extra had 22 errors before 237267a). Gates: `cargo test --workspace --no-run` 0 warnings; `cargo test --workspace` 378 passed, 0 failed, 63 ignored; `cargo doc --workspace --no-deps` 0 warnings; capi run_diff 8/8 identical (7 + t_audit6); run_upstream: testextra = golden, testmulti = golden = C, testobj C = Rust (603 lines; both differ from test.out by the known 3-line newline quirk), testobj_noz2 C = Rust.
- 2026-12-14 (V-cov, branch `trans-v2-cov`): coverage of `cudd/src` by the whole test system
  (cargo test, capi run_diff/run_upstream, nanotrav golden 13/13, difftest bins), LLVM source-based,
  profiles merged. Before: lines 85.96%, regions 85.39%, functions 74.53%, 518 public functions never
  run. Added lockstep tests vs C (`cov_api`, `cov_reorder` with C/Rust `Side` trait, `cov_dddmp`) and
  `cudd/tests/obj_cov.rs` (24 tests). After: lines 90.38%, regions 90.49%, functions 97.25%, 19 public
  never run (all dead in C or C defects); (b) "ordinary input, untested" lines 2205 -> 649. No port bug.
  Found: ZDD symm-sift-conv hang in a ZDD tree (C too), bddFixTree root low -> PrintGroupedOrder OOB,
  ddPermuteWindow3 debug assert fails in a DD_DEBUG C build too (Design issues). Gates: 0 warnings,
  `cargo test --workspace` 357 passed / 0 failed / 33 ignored. `verif-cov/REPORT.md`.
- 2026-12-14 (V-cov fixes, branch `trans-v2-cov`, coordinator decisions): merged trans-v2 (ef721fd).
  core-fix 311f39d CD-085 (ZDD sifting loops stop only where C provably never returns; lockstep
  `zdd_symm_conv_tree_lockstep` salts 0-12: 697 seeds identical to C, 81 C hangs + 2 C segfaults not
  compared; Rust-only regression on 4 C-hang seeds; 3 hangs + 3 debug panics remain on C-hang/crash
  seeds), be22dd4 PrintGroupedOrder past size defined, 2e2f565 ddPermuteWindow3/4 DD_DEBUG asserts
  dropped (fail in -DDD_DEBUG C too), beedbe5 EPD count of ADDs with a zero leaf (C aborts). Gates:
  0 warnings; `cargo test --workspace` 392 passed / 0 failed / 61 ignored; difftest at salts 40961 and
  73517: 27 suites, 68 passed / 0 failed each.
- 2026-12-14 (V-audit5, branch `trans-v2-audit5`): G5/G6 side-by-side audit, no port divergence. New
  difftests `audit5_g5` (3 tests + 1 ignored debug aid; autodyn G5 sweep 40 seeds, passes with
  salts 0, 77, 4242, 9001, 5150) and `audit5_g6` (14 tests). `run_g5_setup` added to ops_g5.rs
  (setup hook, maps over generated ops; `run_g5` unchanged). C defects: CD-044 BuildConjuncts
  double deref reachable by reordering (seed 323 salt 9001 step 990), CD-089 reproduced (hang,
  seed 308 salt 77). `cargo build --workspace --all-targets`: 0 warnings; `cargo test
  --workspace --exclude difftest`: 284 passed; `cargo test --release -p difftest`: 78 passed at
  default salt and with `CUDD_DIFFTEST_SALT=5150`; `cargo doc -p difftest`: 0 warnings.
- 2026-12-14 (V-auditn, branch `trans-v2-auditn`): side-by-side audit of nanotrav and the ported C test programs. Fixes: `ntr-fix` 687a13f (getStateCube: \v is white space, NUL accepted like strchr), a19008a (`-sink <dir>` reads as EOF), ae79eac (option atof accepts hex floats like strtod), 910fe1f (testcudd atoi saturation, `-g` outside 0..9 -> CUDD_GROUP_CHECK, perror text; testextra %d truncation). New tests: nanotrav/tests/regress_auditn.rs (4, golden pairs from the C binary in tests/data), cio unit test atof_hex_like_glibc, ctests/tests/regress_auditn.rs (4). Documented C UB / proposed new CDs (not fixed): ntr.c:1470, ntrShort.c:291, bnet.c:864-877, bnet.c:405, testcudd.c:563/279/976/917, testdddmp.c:584; see journal/auditn.md. Gates: `cargo test --workspace` 368 passed / 0 failed / 60 ignored; `cargo build --workspace --all-targets` 0 warnings; nanotrav golden 13/13; ctests golden pass. No library change.
- 2026-12-14 (V-deduct round 2, branch `trans-v2-deduct`):
  - util_qsort/qst: the verbatim copy is proved to give no panic, a permutation, and a sorted result for
    deterministic asymmetric comparators. Recursion termination is asserted (a Verus limitation with a `mut`
    param). Tie order equals C's: `verif-deduct/qsort_diff_driver.c` against `kani/src/qsort_diff.rs`,
    49524 inputs, of which 26841 of the exhaustive ones are unstable.
  - Cache keys (`src/cache_keys.rs`):
    - injectivity of the 3-op key for well-shaped tags and valid handles;
    - 3-op keys differ from 2-op/1-op keys in `f`;
    - 2-op keys are injective;
    - all 21 tags are distinct and well-shaped;
    - ddCHash2 < 2^(32-shift), and resize keeps slots = 2^(32-shift).
    `check_arity.py`: no CacheOp is used with two arities (this matters because lookup1 ignores `g`).
  - Cudd_Prime (`src/prime.rs`): proved for p <= 4294836197, the largest prime < 65535^2, with no wrap. The
    result is the smallest odd prime >= p for p >= 2, and 1 for p <= 1. Above that bound, an exhaustive library
    test gives correct results up to 4294967279; 4294967291 is rejected, so all larger p return 1.
  - st table: map refinement of `cudd::st::StTable` itself (`kani/src/st_map.rs`). All 5-step sequences
    (204.8M) and random 400-step runs with up to 127 bins pass, for both reorder flags. Kani could not finish
    (timeout, CBMC OOM). Verus cannot take a verbatim copy (Cell, Rc<dyn Fn>, f64).
  - No port bug; library unchanged.
- 2026-12-14 (V-deduct round 3, branch `trans-v2-deduct`): BDD core logic in Verus (`verif-deduct/src/ite.rs`).
  Model: a handle denotes `sem = rsem(regular bits) xor complement`, with `rsem` uninterpreted and ONE regular = true.
  - bddVarToCanonical and bddVarToCanonicalSimple (verbatim copies): proved semantics-preserving up to the returned
    complement flag; f and g come out regular; all indexing is in bounds.
  - Terminal cases of cuddBddIteRecur/AndRecur/XorRecur: verbatim prefixes (new check_sync kind `prefix`, plus
    closure-annotation erasure). Every terminal return is proved correct; the non-terminal remainders are assumed.
  - cuddUniqueInter then-edge: the ITE combine step gets a regular `t` under A2 (regular handles are true at all-ones);
    the AND/XOR complement push is proved correct. These are model laws, not token-checked.
  - Mutation check: 4 semantic mutations each break verification. `run_verus.sh` now uses `--num-threads 4`.
  - 287 VCs, 0 errors. No port bug; library unchanged.
- 2026-12-14 (V-auditc2, branch `trans-v2-auditc2`): independent second audit of the core by invariant (canonicity, ref/dead counts, free list, subtable keys, cache after GC/reordering, perm/invperm). No port bug in cuddTable/cuddRef/cuddCache/cuddBddIte/cuddReorder (core part)/var creation; no core-fix. New `difftest/tests/audit_core_c2.rs` (8 lockstep tests, ~4 s debug): strict hard state incl. free-list length where no node dies, soft rule elsewhere (never diverged: GC-in-recursion 4x1500 steps with 9-15 GCs, auto sifting 3x400 steps with 5-6 reorderings). Swapping with dead nodes (CD-087; new trigger: pre-GC hook returning 0) is address-dependent in C (472 vs 496 keys in two runs; port 482), so not compared. Missed by this audit but found by V-audit: hook lists walked live (b7bfb69). Gates: `cargo build --workspace --all-targets` 0 warnings; `cargo test --workspace` 367 passed / 0 failed (83 suites); `cargo test -p difftest` with salts 31337 and 271828: 69/69 each; audit_core_c2 with salts 4711, 90210: 8/8.
- 2026-12-14 (V-perf3, branch `trans-v2-perf3`): re-measured the bench on trans-v2 6c48614 (Rust/C 0.92, 52 workloads, results all match C; image:40:gc counters differ as before). Rust before/after perf2 merge: 52/52 fingerprints identical, so no regression to bisect. capi drop-in: 22 nanotrav/testextra cases identical C vs Rust, capi/C geomean 0.98 (reordering on), 0.78 (off); obj/C-style 1.00. Load 38-67 on 20 cores throughout: single ratios ±15%.
- 2026-12-14 (V-meta, branch `trans-v2-meta`): metamorphic law harness `cudd/tests/meta_laws.rs`
  (146 laws x BDD/ADD/ZDD x 5 configurations per seed: plain, forced GC, mid-law
  ReduceHeap/ShuffleHeap, 2 automatic methods; 20-60 variables). Default run (20 seeds,
  scale 1, debug): 14690 checks, 0 failures, 509 forced GCs, 148 mid-law reorders, 633
  reorderings, 22-41 s. Long runs: debug 3 x ~10 min at scale 2 (248 seeds, 345153 checks; 4
  failures, all a harness race since fixed: automatic reordering between reading the order and
  the fresh rebuild); release 1 x 14 min at scale 3 (53 seeds, 106829 checks, 0 failures); two
  more release processes were stopped by their outer timeout inside a long seed (no failure
  printed before). Catalogued C defects counted, not failed: CD-032 NPAnd support, CD-090
  hardlimit, CD-086 CheckZeroRef after linear sifting, CD-091; harness avoids CD-004 (ADD laws in
  their own manager) and CD-044 (GenConj/GenDisj with autodyn off). C classification
  `difftest/tests/meta_c_classify.rs`: (1) CountMinterm of a plain BDD pollutes the constant
  table in C and the port alike (CD-004 extends to BDDs); (2) after LINEAR/LINEAR_CONVERGE,
  Cudd_Eval disagrees with the built function at 164/5760 points in C and in the port (same
  points, same DAG sizes): new C defect (spec/AMBIGUITIES O-2 says linear sifting preserves
  BDDs). CD-044 correction: the cuddConjunctsAux `h2 == NULL` double deref is reachable through
  automatic reordering (GC aborts "dead count != deleted"), not only memory-out. No port bug, no
  core-fix. `cargo build --workspace --all-targets`: 0 warnings; `cargo test --workspace`: all pass.
- 2026-12-14 (V-defects2, branch `trans-v2-defects2`): late-audit candidates re-verified with standalone C reproducers (see `C_DEFECTS_R2.md`): 26 SYNTH candidates -> 24 verified / 1 duplicate / 1 refuted / 0 not reached; STRESS -> 2 new verified, 2 new not reproduced, 10 duplicates. Round-2 reproducers 32 passed / 0 failed / 2 skipped; new pinning tests 20/20 pass, 0 warnings. Corrections: CD-124(a) real cause is cuddRef(NULL) after an unknown `.mode`; CD-124(c) port-only; CD-130 hang not in the minimal case; CD-140 use-after-free refuted. Journal: `journal/defects.md`.
- 2026-12-14 (V-sweep, branch `trans-v2-sweep`): whole C-comparison suite at 75 fresh salts.
  - Round 1: 35 salts x 31 binaries (30 at scale 1, 5 at x5), 1085 runs, 9 fail, 0 timeout.
  - Round 2 (fixes + the pending g1b-assert guard applied uncommitted): reruns 217/217 pass;
    30 new salts 928/930 (2 = F5); 10 salts in a checked build (overflow checks + debug
    assertions) 310/310.
  - Round 3 (final branch, counter-rule change): lockstep_g1a, lockstep_g3, zdd_g4a, difftest_g3 and difftest_g4a at the 75 salts, plus rust_port at 24 salts with 4 processes at once: 397/398 pass, 0 timeouts; the 1 failure is the known mtrGroup.c:648 abort (lockstep_g1a_small_tables at 8461314; the binary's other 9 tests, including all ADD-restrict tests, pass at that salt).
  - Fixes: efacd00 (rust_port currency check at fresh SPEC_SEED), ea5bd9a (g4a cover ops at odd
    sizeZ, C reads permZ[sizeZ]; regression test), 2d4ae3f (spec-vs-c per-process scratch files),
    39c1d4e (check_counters_soft in g3 odd seeds, g1a ADD restrict, g4a). No port bug, no core-fix.
  - Known, still unmerged: mtrGroup.c:648 abort in every core-generator runner (lockstep_g1a/g1b,
    bin:difftest) at 5 of 35 round-1 salts; fixed by trans-v2-g1b-assert b276118 + 055b322,
    confirmed at all those salts.
  - Workspace (release): `cargo test --release --workspace`: 360 passed, 0 failed (60 ignored); build 0 warnings; `cargo doc --workspace --no-deps`: 0 warnings.

- 2026-12-14 (V-appdiff, branch `trans-v2-appdiff`): campaign done. nanotrav 7754 cases (seed 1 4000, seed 2 3754, stopped at the time limit), testcudd 5999 (3000 + 2999). Port bugs 2 (window DD_DEBUG = PERF2 rediscovery; NULL inames core-fix 4106efc). 0 open mismatches. Driver `appdiff/appdiff.py`, minimiser `appdiff/minimize.py`, journal `journal/appdiff.md`.
- 2026-12-14 V-docs2 (branch `trans-v2-docs2`): API doc pass, comments only. missing_docs 126 -> 0 (cudd_h 104, dddmp 22; obj 0, now `#![warn(missing_docs)]`). 13 new doc-tests (50 in cudd, all pass). Gates: `cargo build --workspace` 0 warnings, `cargo doc --workspace --no-deps` 0 warnings, `cargo test --workspace` 393 passed / 0 failed / 60 ignored. Doc fixes found against C: ref counts do not saturate on 64-bit (old ref_/deref docs said they do); recursive_deref of a zero count is unchecked, as in C; GROUP_CHECK/2-4/6/8/9 are rejected by group sifting in 3.0.
- 2026-12-14 V-auditb2 (branch trans-v2-auditb2, cb8ff97, f0ad808): independent second review of cuddBddAbs/AndAbs/Compose/Cof/GenCof/Sat/Literal/Clip/Essent, side by side with C: no unmirrored divergence, no library change. New `difftest/tests/auditb2_ops.rs` (44 ops, sifting forced inside ops, fault-shim cut / termination at the cut; 60 seeds x 300 steps, ~800 C reorderings, ~600 NULL paths, final CheckZeroRef 0). Rediscovered CD-035 (C SEGV in CharToVect after reordering; port leaks, memory-safe) and the mirrored ConstrainDecomp leak. OPEN (ignored `auditb2_add_ops_autodyn_open`): addVectorCompose/addGeneralVectorCompose under sifting end with a different variable order than C from identical state (C 44 vs Rust 59 reorderings in one call; same with a 1M-slot cache; keys/dead match without autodyn); addSwapVariables leaves DebugCheck = 1 on both sides. Gates: build 0 warnings; workspace (excl. difftest) 299 passed; difftest 84 passed / 0 failed at salt 0; auditb2_ops at salt 4271 green.
- 2026-12-14 V-auditb2 follow-up (966260e): both OPEN items resolved, no port bug, no library change. (1) addVectorCompose/addGeneralVectorCompose order divergence under sifting is C address dependence: one input gives 28..388 GC/reorder hook events in C over runs (ASLR; stable under `setarch -R`, but environment size still moves it); Rust (always 128) lies in that range, and at seed 34 Rust equals C in 3 of 6 runs. Hook trace: identical state after a reordering, both caches flushed at the same point (cuddReorder.c:1779 / reorder.rs:1331), then C and Rust differ first in a cache hit with equal lookups; the call's dozens of reorder-retries amplify it. (2) addSwapVariables DebugCheck = 1 was a harness bug (the result was the held y projection node, referenced only after y was released). Strict tests now: BDD ops with autodyn (60 seeds), all ops incl. ADD without autodyn (30 seeds); a seed stops at its first soft limit divergence. Green 6x at salt 0 and 2x each at salts 4271, 90817, 31.
- 2026-12-14 (V-usable round 4, branch `trans-v2-objcontract`): combined obj contract = origin/trans-v2 3f614f3 + trans-v2-panic 74c0ec6 + trans-v2-usable. Result methods give `Err(InvalidArg)` / `Err(DifferentManager)`; operators and plain-value methods panic (documented in DESIGN_OBJ.md). compose.rs keeps PANIC's `set_var_map`. Tests to the contract: obj_audit6 `cross_manager_operands_panic_everywhere`, obj_cov `*_match_the_c_style_calls`; Err paths leave CheckZeroRef/DebugCheck/CheckKeys clean. Gates: build 0 warnings, doc 0 warnings, test --workspace 573 passed / 0 failed / 64 ignored (incl. doctests and fuzz_api/obj/files/blif); fresh salt 60617: 4 fuzzers ok.
- 2026-12-14 (V-mut2, branch `trans-v2-mut2`): mutation study round 2. Original 255 mutants: 237/255 before, 228/246 placeable after (6 of 18 equivalent survivors re-run against stage-3 suites: survive; 12/12 sampled round-1 kills still killed). New 250-mutant sample: 78 run, 66/78 killed (85%), 71/78 with 6 new tests (oracle_mut2 x4, mut2_lockstep x2 vs C); survivors 7 equivalent, 5 gaps (slow table growth, ExpectedUsedSlots with ZDDs, zddChange index bound, MakeBddFromZddCover and zddSupport reorder retry). Finding: Cudd_ReadUsedSlots is address-dependent with ZDD vars. `cargo build --workspace --all-targets`: 0 warnings; `cargo test --workspace`: all pass.
