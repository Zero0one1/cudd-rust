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

## Work packages

| WP | C files | Status | Owner / notes |
|----|---------|--------|---------------|
| P0-core | cuddInt.h, cudd.h types, cuddInit, cuddTable, cuddRef, cuddCache, cuddCheck, cuddAPI (manager/vars/ref/read/set), cuddBddIte, cuddUtil (core subset), cuddLCache | ported | branch `trans-v2-core`; conventions in `cudd/CORE_API.md`. coverage.py: 247/256 P0-core rows. Missing: mtr tree functions (`Cudd_ReadTree/SetTree/FreeTree`, `fixVarTree`, `ddPatchTree`, `cuddPrintVarGroups`), `Cudd_InstallOutOfMemoryHandler` (util global), st-based `cuddCollectNodes`/`cuddStCountfree`; all wait for P0-support. Stubs (TODO G2/G4): see Deviations. Not `verified` until P0-support is merged and the st/mtr parts are done |
| P0-test | oracle helpers, `assert_invariants`, `difftest` crate + FFI + random-op generator | ported | `cudd/tests/common`, `cudd/tests/oracle_bdd_ite.rs`, `difftest/` (lib + `difftest` binary + `tests/lockstep.rs`). testcudd.c left to G7 (needs ADD/ZDD/export functions) |
| P0-support | st/, mtr/, epd/, util/ (cpu time, strings), cuddApa | todo | |
| G1-bdd | cuddBddAbs, cuddAndAbs, cuddCof, cuddCompose, cuddGenCof, cuddSat, cuddLiteral, cuddEssent, cuddClip, cuddPriority, cuddSign, cuddSolve, cuddBddCorr, cuddUtil (rest) | todo | |
| G2-reorder | cuddReorder, cuddWindow, cuddSymmetry, cuddGroup, cuddLinear, cuddAnneal, cuddGenetic, cuddExact, cuddLevelQ, cuddInteract | todo | |
| G3-add | cuddAddAbs, cuddAddApply, cuddAddFind, cuddAddInv, cuddAddIte, cuddAddNeg, cuddAddWalsh, cuddMatMult, cuddHarwell, cuddBridge | todo | |
| G4-zdd | cuddZddCount, cuddZddFuncs, cuddZddGroup, cuddZddIsop, cuddZddLin, cuddZddMisc, cuddZddPort, cuddZddReord, cuddZddSetop, cuddZddSymm, cuddZddUtil | todo | |
| G5-approx | cuddApprox, cuddSubsetHB, cuddSubsetSP, cuddDecomp, cuddSplit, cuddLCache, cuddExport, cuddRead | todo | |
| G6-dddmp | dddmp/* | todo | |
| G7-apps | testcudd.c, testextra.c → tests; nanotrav → `nanotrav/` reproducing `*.out` | todo | |

## Deviations from C (with reasons)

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
  - When P0-support lands: st tables keyed by `DdNode` hash the handle, so `st_foreach` order
    differs from C. Any function whose *output* depends on st iteration order (e.g. DumpDot,
    which uses `cuddCollectNodes`) must document or avoid this.
- `Cudd_CountPath`, `Cudd_CountPathsToNonZero`, `cuddP` and `Cudd_EstimateCofactor` use
  `HashMap`/`HashSet` instead of a pointer-keyed `st_table` (lookups only, no iteration, so no
  visible difference). `Cudd_CountMinterm` uses the ported `DdHashTable`.
- `DdHashTable` keeps C's resize quirk (1-key items are rehashed with `ddLCHash2(k,k)`).
- `cuddEstimateCofactor` keeps C's `Cudd_Complement` (sets the bit, does not toggle) where a
  toggle might be intended; difftest found the difference.
- Allocation-failure paths (`MMalloc` returning NULL, `CUDD_MEMORY_OUT` from alloc) are kept
  where they are cheap but are unreachable: Rust aborts on OOM. `maxmem`/`maxMemory` limits
  still work as in C.
- `util_cpu_time` reads `/proc/self/stat` (100 ticks/s assumed; wall clock as fallback) and
  `getSoftDataLimit` reads `/proc/self/limits`, because safe Rust cannot call `times`/
  `getrlimit` (`port_util.rs`; to be replaced by `util` from P0-support).
- Printing of `%g`/`%e` values uses `port_util::fmt_g*` until `util::cfmt` is merged.
- **Stubs** (TODO(G2)): `cuddTreeSifting`, `cuddZddTreeSifting`, `cuddInitInteract` return
  failure (0) after their checks; `Cudd_ReduceHeap`/`Cudd_zddReduceHeap` are otherwise
  faithful (hooks, GC, retry loops, `nextDyn` update). `cuddBddAlignToZdd`/`cuddZddAlignToBdd`
  do only checks and GC. `cuddZddGetNodeIVO` is a `todo!()` for G4.

## Design issues

- DESIGN §3 says hooks are closures. `Cudd_RemoveHook`/`Cudd_IsInHook` need hook identity, so
  `DD_HFP` hooks are `fn` pointers compared with `std::ptr::fn_addr_eq`. The termination
  and timeout callbacks are closures as specified.
- Functions that walk a DD with the visited-flag trick (complemented `next`) take `&mut self`
  even when C treats them as read-only (`Cudd_DagSize`, `Cudd_SupportIndices`, ...).

## Log

- 2026-12-13: branch, DESIGN.md, PROGRESS.md created. C reference built in `.temp/cinstall`.
- 2026-12-13: P0-core API skeleton (compiling, smoke test green) committed on `trans-v2-core`; see `cudd/CORE_API.md`.
- 2026-12-13: P0-core ported (incl. cuddLCache, Cudd_EstimateCofactor); P0-test: oracle tests,
  `difftest` crate. Verification (release builds): `difftest` seeds 1–200 × 5000 steps
  (10 vars, pool 48, default sizes), seeds 1000–1009 × 3000 steps (20 vars, pool 200, sampled
  truth tables), seeds 1–20 and 300–309 × 3000 steps with 16 unique slots / 16 cache slots
  (many GCs and resizes): every result, truth table, DagSize and hard counter equal to C,
  DebugCheck clean every 100 steps. `cargo test --workspace` green, zero warnings.
