# CUDD 3.0 API map

A machine-readable inventory of every function in the C sources (`../../src_c`). It is
used to schedule the cudd-rs v2 port and to track coverage (`../DESIGN.md`, `../PROGRESS.md`).

| file | what |
|---|---|
| `api_map.csv` | one row per function definition (plus header function-like macros) |
| `README.md` | this file; everything between the `GENERATED` markers is rewritten by the generator |
| `gen_api_map.py` | the generator (libclang); dev tool, not part of the crate |
| `coverage.py` | per-WP port coverage: `#[doc(alias = ..)]` in any form, or a `fn` named like the C function (C name, snake_case, or `rust_name`) in the module DESIGN prescribes |

```sh
# regenerate (needs python3-clang/libclang 18 and a configured build dir holding config.h)
python3 -I cudd-rs/api/gen_api_map.py --cbuild /utils/trans_proj/.temp/cbuild --verify
# coverage (defaults: kinds public,internal,static; all WPs; sources = cudd-rs/ minus target/)
python3 -I cudd-rs/api/coverage.py
python3 -I cudd-rs/api/coverage.py --wp P0-core --missing   # what is left, in port order
```

## Totals at a glance

- **C library**: 89 files, **1176 functions** (603 public, 212 internal, 361 static),
  **53,159 body lines**, plus 58 function-like macros from the headers.
- C++ wrapper `cuddObj.cc/.hh`: 496 methods (3,594 lines), WP `X-cpp`.
- Applications (tests + nanotrav): 177 functions (12,063 lines), WP `G7-apps`, kind `app`.
- The per-WP and per-file tables are in the generated section below.

## CSV columns

| column | meaning |
|---|---|
| `c_name` | C name. C++ methods are `Class::method`; overloads get the signature, e.g. `Cudd::bddVar(int)`. Same-named `static` functions in different files appear once per file |
| `header` | header holding the prototype (`cudd.h`, `cuddInt.h`, `dddmp.h`, `dddmpInt.h`, `mtr.h`, `mtrInt.h`, `st.h`, `epd.h`, `util.h`, `cstringstream.h`, `cuddObj.hh`, `ntr.h`, `bnet.h`); empty for statics |
| `c_file`, `c_line` | where the definition is (relative to `src_c/`); the line is the function name's line |
| `kind` | `public` (prototype in a public header: cudd.h, dddmp.h, mtr.h, st.h, epd.h, util.h, cstringstream.h; public C++ members), `internal` (prototype in `cuddInt.h`/`dddmpInt.h`/`mtrInt.h`/`epdInt.h`, or extern with no prototype; private/protected C++ members), `static`, `macro` (function-like macro in a header), `app` (tests, nanotrav) |
| `rust_name` | DESIGN §4: `Cudd_bddAnd`→`bdd_and`, `Cudd_Ref`→`ref_` (keywords get `_`), `cuddBddAndRecur`→`cudd_bdd_and_recur`, statics snake-cased (`ddDagInt`→`dd_dag_int`). Support libraries are module-qualified: `st::init_table`, `mtr::init_tree`, `epd::get_string` (`Epd` prefix dropped), `util::cpu_time`, `dddmp::cudd_bdd_store` (`Dddmp_` dropped; internal `DddmpX` keeps it, since `DddmpCuddBddArrayStore` would collide with `Dddmp_cuddBddArrayStore`). C++ is a placeholder scheme `cpp::Class::method`; operators map to `std::ops` names |
| `wp` | work package (rules below) |
| `loc` | physical lines of the body, `{` to `}` inclusive (comments and blank lines included) |
| `calls` | other CUDD functions called directly, in first-call order: public, internal, static and support-library functions, including those reached through macros (e.g. `ALLOC` → `MMalloc`, `checkWhetherToGiveUp` → `util_cpu_time`). A callee name resolves to the static in the caller's own file if there is one, otherwise to the unique non-static |
| `needs_epd_apa_mtr_st` | support libraries the function uses directly, through calls or types (`EpDouble`, `DdApaNumber`, `MtrNode`, `st_table`/`st_generator`); a library is not listed for its own functions |
| `fn_refs` | functions whose **address** is taken without a call: apply operators (`Cudd_addApply(dd, Cudd_addPlus, ..)`), comparators, `st` hash/compare functions, hooks. These count as dependencies for port order |
| `cache_tags` | functions used only as computed-table operator tags (`cuddCacheLookup2(dd, Cudd_bddAnd, ..)`). **Not** dependencies; each needs a unique tag (DESIGN §3) |
| `globals` | file-scope or `static`-local variables the function reads or writes |
| `hazards` | order-, address-, time- or randomness-dependent constructs (see the hazards section), with counts (`ptr_cmpx6`) |
| `topo_layer` | port layer inside its WP (0 = no dependency inside the WP) |
| `scc` | members of the function's mutual-recursion group, if any |
| `macros` | macros used in the body (top-level expansions only) |
| `signature` | C prototype; for macros, the definition text |

## Method and known gaps

**Method.** `gen_api_map.py` parses every translation unit with libclang (python3-clang 18).
It uses the same flags as the reference build: `-DHAVE_CONFIG_H`, `config.h` from
`/utils/trans_proj/.temp/cbuild`, and include paths for `cudd/ util/ st/ mtr/ epd/ dddmp/`. It
walks the typed AST. Calls are taken from `CallExpr` nodes and resolved by USR, so statics are
told apart per file and overloads per signature. Address-taken functions are `DeclRefExpr`s that
are not callees. Pointer comparisons are relational operators whose operands both have canonical
pointer type. Pointer→integer casts are classified by the macro they come from (complement-bit
macros are ignored; `ddHash`/`ddCHash*`/`lqHash`/`do_hash` count as hashing) and by the
enclosing expression (printf argument, `&`/`|`, arithmetic). Macro uses come from the
preprocessing record. WP port layers come from Tarjan SCC condensation of the intra-WP call
graph (calls + `fn_refs`).

**Verification.**
- `--verify` runs Universal Ctags (which ignores `#if`) on every C file. The function sets
  match exactly in all 89 library files and the app files, except functions in disabled
  preprocessor branches (next point). For `cuddObj.cc`, ctags also finds 495 functions, the same
  as clang.
- Spot checks by hand: `Cudd_bddAnd` (cuddBddIte.c:314, 13 body lines, calls
  `cuddBddAndRecur` only); `cuddBddAndRecur` (`Cudd_bddAnd` appears as a cache tag, not a
  dependency); `cuddUniqueInter` (body 1123–1313; calls `Cudd_ReduceHeap`, `cuddGarbageCollect`,
  `cuddRehash`, `ddResizeTable`; six `DdNode*` comparisons for the sorted collision chains);
  `Cudd_addHamming` (`Cudd_addPlus` in `fn_refs`); `Cudd_SupportIndices` (`util_qsort` +
  `indexCompare`). clang reported 0 errors.

**Known gaps.**
1. **Disabled preprocessor code is not mapped.** The map reflects the configured default build,
   which is the build the port must match. Missing: `cuddOrderedInsert`, `cuddOrderedThread`,
   `cuddRotateLeft`, `cuddRotateRight`, `cuddDoRebalance` (`DD_RED_BLACK_FREE_LIST`),
   `cuddCheckCollisionOrdering` (`DD_DEBUG`), `cuddLocalCacheProfile`, `ddCountInternalMtrNodes`,
   `zddCountInternalMtrNodes`, `find_average_fitness` (`DD_STATS`/`DD_VERBOSE`), `powl`
   (`!HAVE_POWL`), and the static `num_calls` in cuddBddCorr.c (`CORREL_STATS`). Statistics
   fields updated under `DD_STATS`/`DD_COUNT` are invisible too.
2. **Calls through function pointers are not edges.** This covers hooks, `Cudd_addApply`'s
   operator, comparators, and timeout/termination callbacks. Where the pointee is a named
   function, its address appears in `fn_refs`. Implicit C++ destructor calls are not recorded.
3. **Macros**: only function-like macros from headers get rows; object-like constants
   (`DD_P1`, `CUDD_UNIQUE_SLOTS`, ...) and macros local to a `.c` file do not. A macro row's
   `calls` is token-based. Function rows list only top-level macro expansions in `macros`;
   macros nested in another macro's arguments are not listed.
4. **Hazard flags are syntactic heuristics** that I reviewed by hand (summary below):
   - `st_ptr_table` means the function references `st_ptrhash`/`st_ptrcmp`. `st_iter` means it
     iterates *some* st table (`st_foreach`, `st_gen`). Data flow between the two is not tracked.
   - `time` is mostly the `checkWhetherToGiveUp` time-limit check in recursive functions.
   - `ptr_pun` is the leftover pointer→int casts; all 17 were reviewed and are integers stored
     in pointer-typed slots.
5. Body `loc` counts comments and blank lines inside the body.
6. `calls` includes the allocator wrappers `MMalloc`/`MMrealloc` (reached through
   `ALLOC`/`REALLOC`). They make every WP depend on `util/safe_mem.c` (P0-support), which is
   expected.

## WP assignment rules

1. File → WP as in the `PROGRESS.md` table. `cuddApa.c` → P0-support. `st/ mtr/ epd/ util/` →
   P0-support. `dddmp/` → G6-dddmp. Tests and nanotrav → G7-apps.
2. **cuddAPI.c** defaults to P0-core, with these exceptions:
   - Functions with `zdd` or `Zdd` in the name, plus `addMultiplicityGroups`, go to G4-zdd.
   - `Cudd_addConst`, `Cudd_addIthVar`, `Cudd_addNewVar` and `Cudd_addNewVarAtLevel` go to G3-add.
   - These go to G2-reorder: `Cudd_StdPre/PostReordHook`,
     `Cudd_Enable/Disable/ReorderingReporting`, `Cudd_PrintGroupedOrder`, and
     `Cudd_Enable/Disable/OrderingMonitoring`.
   - Anything P0-core calls stays in P0-core.
3. **cuddUtil.c "core subset"**: PROGRESS leaves this undefined, so I used this rule:
   - ADD functions (`Cudd_addComputeCube`) go to G3-add.
   - A cuddUtil function goes to P0-core (transitive closure) if P0-core needs it, or if any
     library WP other than G1-bdd uses it.
   - The result is: `Cudd_DagSize`, `Cudd_SharingSize`, `Cudd_Support`, `Cudd_SupportIndices`,
     `Cudd_SupportSize`, `Cudd_VectorSupport`, `Cudd_VectorSupportIndices`, `Cudd_EstimateCofactor`,
     `Cudd_Random`, `Cudd_Srandom`, `Cudd_OutOfMem`, `Cudd_OutOfMemSilent`, `cuddStCountfree`,
     `cuddCollectNodes`, `cuddUniqueLookup` and their statics.
   - Everything else in cuddUtil.c goes to G1-bdd.
4. `cuddObj.cc/.hh` have no row in PROGRESS.md, so they are put in **`X-cpp`**. This needs an
   orchestrator decision; it is a thin wrapper over all WPs and should come last.

The assignment lives in `FILE_WP` / `API_OVERRIDE` at the top of `gen_api_map.py`. Change it
there and regenerate; the layers, matrix and blocker lists follow.

## Cross-WP dependencies and recommended schedule

The full matrix and the per-function blocker lists are in the generated section. The ones that
matter for scheduling are below.

**P0-core reaches into G packages (five edges; use stubs or move code):**
- `cuddUniqueInter` → `Cudd_ReduceHeap` (G2) and `cuddUniqueInterZdd` → `Cudd_zddReduceHeap` (G4).
  These run only when automatic reordering fires. P0 should keep the call site and
  `reordered = 1` retry protocol exactly (DESIGN §3), and call a stub that returns failure until
  G2/G4 land. Tests keep `autoDyn` off meanwhile.
- `cuddGarbageCollect` → `cuddLocalCacheClearDead` (cuddLCache.c, G5).
  **Recommendation: move `cuddLCache.c` (765 lines) to P0-core.** Besides the local caches it
  holds the `cuddHashTable*` tables, which G1 uses (`Cudd_CountMinterm`, `Cudd_bddPermute`,
  `Cudd_bddVectorCompose`, `Cudd_MinHammingDist`, the ADD compose/permute functions) and G5 uses
  (`gatherInfo`, `cuddBiasedUnderApprox`). G2 calls `cuddLocalCacheClearAll` from
  `ddReorderPreprocess`. In 3.0 nothing calls `cuddLocalCacheInit`, so the local-cache list is
  always empty. Port it anyway; it is small.
- `cuddZddGetNodeIVO` (in cuddTable.c) → `cuddZddProduct`, `cuddZddUnion` (G4). Its only caller
  is `cuddZddIsop`. **Recommendation: port it in G4.**

**Other recommended moves:**
- `cuddLevelQ.c` (262 lines) is in G2 by the table, but only G5 uses it (`UAmarkNodes`,
  `RAmarkNodes`, `BAmarkNodes`, `computeSavings`, `updateRefs`). Move it to G5-approx, or let G5
  port it.
- `Cudd_zddReadNodeCount` is used by the G2 reporting hooks. It is a one-line accessor; port it
  in P0-core.

**Couplings that stay:**
- **G2 ↔ G4.** ZDD reordering needs G2's `cuddDynamicAllocNode` (cuddReorder.c, 14 call sites)
  and `cuddBddAlignToZdd`. `Cudd_ReduceHeap` calls `cuddZddAlignToBdd`, but only when
  realignment is enabled.
  **Split G4:**
  - G4a (algebra): `cuddZddSetop`, `cuddZddFuncs`, `cuddZddIsop`, `cuddZddCount`, `cuddZddMisc`,
    `cuddZddUtil`, `cuddZddPort` and the ZDD accessors. G4a needs only P0.
  - G4b (reordering): `cuddZddReord`, `cuddZddLin`, `cuddZddSymm`, `cuddZddGroup`. G4b starts
    once G2 has `cuddReorder.c`'s swap and allocation core.
- **G1 → G3** (20 edges). These are the ADD functions that live in G1 files:
  - cuddCompose.c: `Cudd_addCompose`, `Cudd_addPermute`, `Cudd_addVectorCompose`,
    `Cudd_addGeneralVectorCompose`, `Cudd_addNonSimCompose` and their `Recur`s.
  - cuddGenCof.c: `Cudd_addRestrict`, `Cudd_addConstrain`.
  - cuddPriority.c: `Cudd_addHamming`, `Cudd_addXeqy`.
  - cuddSat.c: `Cudd_bddClosestCube` → `cuddAddBddDoPattern`.

  They need G3's `cuddAddIteRecur`, `cuddAddApplyRecur`, `Cudd_addApply` with `Cudd_addPlus`,
  `Cudd_addTimes`, `Cudd_addOr` and `Cudd_addXnor`, plus `Cudd_BddToAdd`. G1 should do its BDD
  functions first and these last, after G3's layer 0–2 (cuddAddIte.c, cuddAddApply.c), or hand
  them to G3.
- **G1 → G5.** `Cudd_bddMinimize` → `Cudd_RemapOverApprox`; `Cudd_SubsetCompress` →
  `Cudd_RemapUnderApprox`, `Cudd_SubsetShortPaths`. These are the last items in G1.
- **G5 → G1.** cuddDecomp.c needs `Cudd_bddLICompaction` and `Cudd_bddSqueeze` (cuddGenCof.c).
  **G5 → G3.** `Cudd_addRead` needs `Cudd_addApply`, `Cudd_addIte`, `Cudd_addTimes`.
- **G6 → G1** (`Cudd_bddExistAbstract` for CNF loading) and **G6 → G3** (`Cudd_addConst`,
  `Cudd_addIte`, `Cudd_addIthVar` for ADD loading). BDD store/load needs only P0.
- **P0-support → P0-core.** `Cudd_ApaPrintDensity` → `Cudd_DagSize`. cuddApa.c needs the
  manager, so port it after P0-core's `Cudd_DagSize`.
- **What P0-core needs from P0-support:** `util` (safe_mem, cpu_time, datalimit, ucbqsort), `st`
  (cuddCheck, ...) and `mtr` (variable-group trees in cuddAPI/cuddInit/cuddTable). P0-core does
  not need `epd` or `apa`. P0-support should therefore deliver util → st → mtr first, then
  epd → apa (G1's counting functions need those).

**Recommended parallel schedule** (assuming the moves above):

| phase | runs in parallel | starts when |
|---|---|---|
| 0 | P0-support (util, st, mtr first), P0-core layers L0–L4 (manager, tables, cache, GC, ref), P0-test harness | now |
| 1 | P0-core L5–L7 (`cuddBddAndRecur`, `cuddBddIteRecur`, `Cudd_bddIte`, ...) + epd/apa; then the G7 pieces `testst`, `testmtr` (need only P0-support) | P0-core L4, util/st/mtr |
| 2 | **G1-bdd** (BDD parts), **G2-reorder**, **G3-add**, **G4a** (ZDD algebra), **G5-approx** (all except cuddDecomp and `Cudd_addRead`), **G6-dddmp** (BDD store/load) | P0-core done |
| 3 | G4b (ZDD reordering, after G2's cuddReorder.c core); G1's ADD functions (after G3 L0–2); cuddDecomp (after G1's cuddGenCof); `Cudd_bddMinimize` and `Cudd_SubsetCompress` (after G5); G6 ADD/CNF load; `testdddmp` | dependencies listed |
| 4 | G7: `testcudd` (P0, G1, G2, G3, G5), `testextra` (P0, G1, G3, G4), nanotrav (every WP including G6); X-cpp | all library WPs |

## Order-, address- and state-dependent behaviour (faithfulness hazards)

The full per-function lists are generated below. In summary:

**A. These change results or printed output. They must be reproduced or explicitly handled.**
1. **`util_qsort` tie order (`qsort`, 13 functions).** All sifting variants sort variables by
   subtable size with `util_qsort` (util/ucbqsort.c). This is CUDD's own *unstable* quicksort;
   `USE_SYSTEM_QSORT` is off in the reference build. The comparators (`ddUniqueCompare`,
   `ddSymmUniqueCompare`, `ddLinearUniqueCompare`, `ddUniqueCompareGroup`,
   `cuddZddUniqueCompare`, ...) deliberately leave ties unordered; see the `#if 0` stable
   tie-break in `ddUniqueCompare`. The variable order after reordering therefore depends on
   `util_qsort`'s exact algorithm. **Port `util_qsort` line by line and use it; never
   `slice::sort*`.** Users: `cuddSifting`, `cuddSymmSifting(Conv)`, `cuddLinearAndSifting`,
   `ddGroupSifting`, the ZDD equivalents, `Cudd_(Vector)SupportIndices` (ints, ties
   harmless), and dddmp's `qsort` on strings (harmless).
2. **`Cudd_Random`** (manager state `cuddRand`, `cuddRand2`, `shuffleSelect`, `shuffleTable`;
   no C statics in 3.0). It must be bit-exact (DESIGN §4). Users: `Cudd_ReduceHeap`
   (it jitters `nextDyn` by `Cudd_Random & randomizeOrder`, see `Cudd_SetOrderRandomization`),
   `cuddSwapping` (`CUDD_REORDER_RANDOM*`), `cuddZddSwapping`, `cuddAnnealing`, and cuddGenetic's
   `random_generator`, `rand_int`, `roulette`. Also `cuddConjunctsAux` (cuddDecomp) and
   `Cudd_bddPickOneCube`, `Cudd_bddPickOneMinterm`, `Cudd_bddPickArbitraryMinterms`. The order of
   calls to `Cudd_Random` must match C too.
3. **Non-canonical results that depend on computed-table contents.** `cuddBddClippingAndRecur`
   and `cuddBddClipAndAbsRecur` cache `(f, g, direction)` *without the depth*. Their result
   depends on which sub-problems were cached first, and that depends on cache collisions, which
   are address-hashed in C. The same applies to anything stopped by a time limit (`time`, 79
   functions via `checkWhetherToGiveUp`), and to the node-limit variants
   (`Cudd_bddAndLimit`, `OrLimit`, `XnorLimit`, `IteLimit`, `AndAbstractLimit`,
   `ExistAbstractLimit`), where reclaiming dead nodes can change the count.
   **Differential tests should check these semantically** (is it a valid over/under
   approximation; is the result NULL or correct) rather than compare DAGs with C.
4. **Iterating pointer-keyed `st` tables** (`st_iter` ∩ `st_ptr_table`). `st_ptrhash` hashes
   addresses, so `st_gen`/`st_foreach` order follows addresses. This affects the order of nodes
   in `Cudd_DumpDot`, `Cudd_DumpDaVinci`, `Cudd_DumpDDcal` and `Cudd_zddDumpDot`. In
   `Cudd_DebugCheck`, `cuddBddTransfer`, `Cudd_CountPath`, `Cudd_ShortestPath`/`LargestCube`, the
   `Cudd_*CountMinterm` variants and the subset functions the iteration only frees or checks
   entries; still review each when porting. Porting `st` with `st_ptrhash` over arena indices
   gives a *different but deterministic* order.
5. **Addresses in printed text** (`ptr_print`, 27): the DOT, daVinci, DDcal and BLIF dumps name
   nodes by `address / sizeof(DdNode)`. Others are `Cudd_PrintDebug`/`dp2` and
   `Cudd_zddPrintSubtable`/`zp2` (`ID = 0x...`), `cuddPrintNode`, `Cudd_DebugCheck`
   diagnostics, `Mtr_PrintTree`, the dddmp text stores, and `Cudd_PrintLinear`. The C test
   scripts already filter these: `test_mtr` strips `0x[0-9a-f]*`, `test_cudd` drops the
   `Average distance` and `Cache used slots` lines. The port should print an index-based id,
   and the ported tests must apply the same `sed` filters.
6. **`Cudd_AverageDistance`** (`ptr_arith`) averages address differences between nodes. It is
   address-dependent by definition; testcudd's filter already excludes it.
7. **Global state.** `MMoutOfMemory` (util/safe_mem.c) is a *process-global* handler. It is
   installed by `Cudd_InstallOutOfMemoryHandler`. `cuddRehash`, `cuddCacheResize`,
   `cuddSwapInPlace`, `cuddHashTableResize`, `ddRehashZdd`, `zddReorderPostprocess`, etc.
   temporarily replace it with `unique->outOfMemCallback` around allocations that may fail, then
   restore it. In Rust it becomes per-manager state plus an explicit "allocation may fail" path.
   Other global state is minor: the static buffer in `util_print_time` (return a `String`) and
   `num_calls` (only under `CORREL_STATS`). CUDD 3.0 has no other mutable statics. The
   genetic, annealing and random state live in `DdManager`.

**B. These don't change results of canonical operations, but affect performance and statistics.**
- **`ptr_cmp`** (32 functions): `if (f > g) swap` normalises operands for cache efficiency.
  Users: `cuddBddAndRecur`, `cuddBddXorRecur`, `cuddBddIntersectRecur`,
  `cuddBddAndAbstractRecur`, `cuddBddXorExistAbstractRecur`, the commutative ADD operators
  (`Cudd_addPlus`, `Times`, `Minimum`, `Maximum`, `Or`, `Nand`, `Nor`, `Xor`, `Xnor`),
  `addMMRecur`, `addTriangleRecur`, the correlation functions, `Cudd_EquivDC`, `Cudd_bddLeq`,
  `Cudd_bddLeqUnless`, and ITE normalisation in `bddVarToCanonical`.
  Pointer comparison also keeps unique-table collision chains sorted: `cuddUniqueInter`,
  `cuddUniqueLookup`, `cuddShrinkSubtable`, `cuddSwapInPlace`, `cuddLinearInPlace`, dddmp's
  `RestoreInUniqueRecur*`.

  DESIGN's `Ord` on handles (index order) keeps canonical results identical. Recursion order,
  node creation order and cache hit counts can still differ from C, which matters for category A.3.
  Index order equals C address order *within* an allocation chunk if the arena mirrors
  `cuddAllocNode`: chunks of `DD_MEM_CHUNK` nodes, a LIFO free list, and the GC's free order.
- **`ptr_hash`** (60): unique table (`ddHash`), computed table (`ddCHash*`), `cuddHashTable*`,
  level queue (`lqHash`), `st_ptrhash`, `CorrelHash`, `MarkCacheHash`. Hash collisions trigger
  cache evictions and resizes (`cuddCacheResize` depends on the hit ratio), so
  `Cudd_ReadCacheHits`, `Cudd_ReadCacheUsedSlots` and slot counts will not match C exactly.
- **`ptr_tag_bits`** (23): low pointer bits used as flags. Examples: computed-table `h` holds
  op bits (`cuddCacheInsert`, `cuddCacheLookup*`, `cuddConstantLookup`); `cuddAllocNode`
  alignment; dddmp visited flags in `node->next` (`DddmpVisited*`, `DddmpSetVisited*`,
  `DddmpClearVisited*`); cuddDecomp `Factors*` tags; `cuddBddLICMarkEdges`. Use explicit
  fields in Rust.
- **`ptr_pun`** (17): integers stored in pointer-typed slots. Examples: `dd->stack` used as an
  int array (`Cudd_SupportIndices`, `ddClearVars`); the reordering method passed as hook
  `void *data` (`Cudd_StdPre/PostReordHook`); int records in `st` (`st_lookup_int`,
  `st_gen_int`, ...). Use typed storage in Rust.
- **`fnptr_tag`** (6) / `cache_tags` column: function addresses as computed-table tags. Give
  each a unique tag constant (DESIGN §3).

<!-- BEGIN GENERATED -->
### Totals per work package

| WP | functions | public | internal | static | app | LoC (bodies) | macros |
|----|----:|----:|----:|----:|----:|----:|----:|
| P0-core | 256 | 190 | 48 | 18 | 0 | 6642 | 38 |
| P0-support | 139 | 133 | 0 | 6 | 0 | 3098 | 14 |
| G1-bdd | 206 | 111 | 24 | 71 | 0 | 9999 | 0 |
| G2-reorder | 142 | 15 | 28 | 99 | 0 | 8129 | 0 |
| G3-add | 77 | 52 | 12 | 13 | 0 | 3208 | 0 |
| G4-zdd | 140 | 51 | 37 | 52 | 0 | 7820 | 0 |
| G5-approx | 105 | 28 | 25 | 52 | 0 | 7690 | 0 |
| G6-dddmp | 111 | 23 | 38 | 50 | 0 | 6573 | 6 |
| X-cpp | 496 | 482 | 14 | 0 | 0 | 3594 | 0 |
| G7-apps | 177 | 0 | 0 | 0 | 177 | 12063 | 0 |
| **total** | 1849 | 1085 | 226 | 361 | 177 | 68816 | 58 |

### Totals per C file

| C file | WP(s) | functions | public | internal | static | LoC (bodies) |
|---|---|----:|----:|----:|----:|----:|
| cplusplus/cuddObj.cc | X-cpp | 495 | 481 | 14 | 0 | 3593 |
| cplusplus/cuddObj.hh | X-cpp | 1 | 1 | 0 | 0 | 1 |
| cudd/cuddAPI.c | P0-core (152), G4-zdd (15), G2-reorder (9), G3-add (4) | 180 | 178 | 0 | 2 | 1634 |
| cudd/cuddAddAbs.c | G3-add | 7 | 3 | 3 | 1 | 320 |
| cudd/cuddAddApply.c | G3-add | 21 | 19 | 2 | 0 | 422 |
| cudd/cuddAddFind.c | G3-add | 4 | 3 | 0 | 1 | 133 |
| cudd/cuddAddInv.c | G3-add | 2 | 1 | 1 | 0 | 59 |
| cudd/cuddAddIte.c | G3-add | 8 | 5 | 2 | 1 | 366 |
| cudd/cuddAddNeg.c | G3-add | 4 | 2 | 2 | 0 | 119 |
| cudd/cuddAddWalsh.c | G3-add | 3 | 2 | 0 | 1 | 214 |
| cudd/cuddAndAbs.c | G1-bdd | 3 | 2 | 1 | 0 | 200 |
| cudd/cuddAnneal.c | G2-reorder | 10 | 0 | 1 | 9 | 470 |
| cudd/cuddApa.c | P0-support | 23 | 21 | 0 | 2 | 519 |
| cudd/cuddApprox.c | G5-approx | 20 | 6 | 3 | 11 | 1482 |
| cudd/cuddBddAbs.c | G1-bdd | 10 | 6 | 3 | 1 | 456 |
| cudd/cuddBddCorr.c | G1-bdd | 7 | 2 | 0 | 5 | 234 |
| cudd/cuddBddIte.c | P0-core | 21 | 14 | 4 | 3 | 895 |
| cudd/cuddBridge.c | G3-add | 15 | 7 | 2 | 6 | 599 |
| cudd/cuddCache.c | P0-core | 15 | 0 | 15 | 0 | 633 |
| cudd/cuddCheck.c | P0-core | 6 | 2 | 3 | 1 | 552 |
| cudd/cuddClip.c | G1-bdd | 6 | 2 | 2 | 2 | 310 |
| cudd/cuddCof.c | G1-bdd | 7 | 3 | 2 | 2 | 280 |
| cudd/cuddCompose.c | G1-bdd | 24 | 13 | 2 | 9 | 1070 |
| cudd/cuddDecomp.c | G5-approx | 18 | 8 | 0 | 10 | 1562 |
| cudd/cuddEssent.c | G1-bdd | 22 | 6 | 0 | 16 | 837 |
| cudd/cuddExact.c | G2-reorder | 15 | 0 | 1 | 14 | 495 |
| cudd/cuddExport.c | G5-approx | 12 | 7 | 0 | 5 | 1063 |
| cudd/cuddGenCof.c | G1-bdd | 28 | 13 | 6 | 9 | 1617 |
| cudd/cuddGenetic.c | G2-reorder | 11 | 0 | 1 | 10 | 557 |
| cudd/cuddGroup.c | G2-reorder | 23 | 1 | 1 | 21 | 1520 |
| cudd/cuddHarwell.c | G3-add | 1 | 1 | 0 | 0 | 443 |
| cudd/cuddInit.c | P0-core | 4 | 2 | 2 | 0 | 120 |
| cudd/cuddInteract.c | G2-reorder | 7 | 0 | 3 | 4 | 158 |
| cudd/cuddLCache.c | G5-approx | 25 | 0 | 19 | 6 | 765 |
| cudd/cuddLevelQ.c | G2-reorder | 9 | 0 | 5 | 4 | 262 |
| cudd/cuddLinear.c | G2-reorder | 14 | 2 | 5 | 7 | 944 |
| cudd/cuddLiteral.c | G1-bdd | 2 | 1 | 1 | 0 | 121 |
| cudd/cuddMatMult.c | G3-add | 7 | 4 | 0 | 3 | 445 |
| cudd/cuddPriority.c | G1-bdd | 18 | 13 | 2 | 3 | 1389 |
| cudd/cuddRead.c | G5-approx | 2 | 2 | 0 | 0 | 327 |
| cudd/cuddRef.c | P0-core | 13 | 7 | 6 | 0 | 445 |
| cudd/cuddReorder.c | G2-reorder | 22 | 2 | 7 | 13 | 1535 |
| cudd/cuddSat.c | G1-bdd | 21 | 12 | 1 | 8 | 1166 |
| cudd/cuddSign.c | G1-bdd | 2 | 1 | 0 | 1 | 143 |
| cudd/cuddSolve.c | G1-bdd | 4 | 2 | 2 | 0 | 166 |
| cudd/cuddSplit.c | G5-approx | 5 | 1 | 1 | 3 | 463 |
| cudd/cuddSubsetHB.c | G5-approx | 12 | 2 | 1 | 9 | 884 |
| cudd/cuddSubsetSP.c | G5-approx | 11 | 2 | 1 | 8 | 1144 |
| cudd/cuddSymmetry.c | G2-reorder | 13 | 1 | 3 | 9 | 1301 |
| cudd/cuddTable.c | P0-core | 24 | 2 | 16 | 6 | 2357 |
| cudd/cuddUtil.c | G1-bdd (52), P0-core (21), G3-add (1) | 74 | 48 | 4 | 22 | 2512 |
| cudd/cuddWindow.c | G2-reorder | 9 | 0 | 1 | 8 | 720 |
| cudd/cuddZddCount.c | G4-zdd | 6 | 2 | 0 | 4 | 118 |
| cudd/cuddZddFuncs.c | G4-zdd | 20 | 7 | 13 | 0 | 1140 |
| cudd/cuddZddGroup.c | G4-zdd | 14 | 1 | 1 | 12 | 892 |
| cudd/cuddZddIsop.c | G4-zdd | 6 | 3 | 3 | 0 | 673 |
| cudd/cuddZddLin.c | G4-zdd | 7 | 0 | 1 | 6 | 677 |
| cudd/cuddZddMisc.c | G4-zdd | 4 | 3 | 0 | 1 | 77 |
| cudd/cuddZddPort.c | G4-zdd | 4 | 2 | 0 | 2 | 195 |
| cudd/cuddZddReord.c | G4-zdd | 19 | 2 | 7 | 10 | 1099 |
| cudd/cuddZddSetop.c | G4-zdd | 19 | 8 | 8 | 3 | 671 |
| cudd/cuddZddSymm.c | G4-zdd | 12 | 1 | 3 | 8 | 1287 |
| cudd/cuddZddUtil.c | G4-zdd | 14 | 8 | 1 | 5 | 750 |
| dddmp/dddmpBinary.c | G6-dddmp | 6 | 0 | 4 | 2 | 135 |
| dddmp/dddmpConvert.c | G6-dddmp | 2 | 2 | 0 | 0 | 64 |
| dddmp/dddmpDbg.c | G6-dddmp | 1 | 1 | 0 | 0 | 77 |
| dddmp/dddmpLoad.c | G6-dddmp | 8 | 5 | 0 | 3 | 1106 |
| dddmp/dddmpLoadCnf.c | G6-dddmp | 8 | 3 | 0 | 5 | 771 |
| dddmp/dddmpNodeAdd.c | G6-dddmp | 10 | 0 | 7 | 3 | 181 |
| dddmp/dddmpNodeBdd.c | G6-dddmp | 10 | 0 | 7 | 3 | 182 |
| dddmp/dddmpNodeCnf.c | G6-dddmp | 18 | 0 | 8 | 10 | 426 |
| dddmp/dddmpStoreAdd.c | G6-dddmp | 5 | 2 | 1 | 2 | 659 |
| dddmp/dddmpStoreBdd.c | G6-dddmp | 6 | 2 | 1 | 3 | 782 |
| dddmp/dddmpStoreCnf.c | G6-dddmp | 12 | 2 | 0 | 10 | 1056 |
| dddmp/dddmpStoreMisc.c | G6-dddmp | 15 | 6 | 0 | 9 | 951 |
| dddmp/dddmpUtil.c | G6-dddmp | 10 | 0 | 10 | 0 | 183 |
| epd/epd.c | P0-support | 37 | 37 | 0 | 0 | 739 |
| mtr/mtrBasic.c | P0-support | 11 | 11 | 0 | 0 | 148 |
| mtr/mtrGroup.c | P0-support | 10 | 9 | 0 | 1 | 527 |
| st/st.c | P0-support | 26 | 25 | 0 | 1 | 468 |
| util/cpu_stats.c | P0-support | 1 | 1 | 0 | 0 | 141 |
| util/cpu_time.c | P0-support | 2 | 2 | 0 | 0 | 45 |
| util/cstringstream.c | P0-support | 16 | 16 | 0 | 0 | 121 |
| util/datalimit.c | P0-support | 1 | 1 | 0 | 0 | 23 |
| util/pathsearch.c | P0-support | 3 | 2 | 0 | 1 | 74 |
| util/pipefork.c | P0-support | 1 | 1 | 0 | 0 | 59 |
| util/prtime.c | P0-support | 1 | 1 | 0 | 0 | 6 |
| util/safe_mem.c | P0-support | 3 | 3 | 0 | 0 | 25 |
| util/strsav.c | P0-support | 1 | 1 | 0 | 0 | 3 |
| util/texpand.c | P0-support | 1 | 1 | 0 | 0 | 45 |
| util/ucbqsort.c | P0-support | 2 | 1 | 0 | 1 | 155 |
| cudd/testcudd.c | G7-apps | 8 | 0 | 0 | 0 | 937 |
| cudd/testextra.c | G7-apps | 9 | 0 | 0 | 0 | 453 |
| dddmp/testdddmp.c | G7-apps | 33 | 0 | 0 | 0 | 1470 |
| mtr/testmtr.c | G7-apps | 4 | 0 | 0 | 0 | 155 |
| nanotrav/bnet.c | G7-apps | 23 | 0 | 0 | 0 | 1612 |
| nanotrav/chkMterm.c | G7-apps | 2 | 0 | 0 | 0 | 83 |
| nanotrav/main.c | G7-apps | 10 | 0 | 0 | 0 | 1105 |
| nanotrav/ntr.c | G7-apps | 30 | 0 | 0 | 0 | 2342 |
| nanotrav/ntrBddTest.c | G7-apps | 20 | 0 | 0 | 0 | 1734 |
| nanotrav/ntrHeap.c | G7-apps | 10 | 0 | 0 | 0 | 139 |
| nanotrav/ntrMflow.c | G7-apps | 10 | 0 | 0 | 0 | 1138 |
| nanotrav/ntrShort.c | G7-apps | 4 | 0 | 0 | 0 | 374 |
| nanotrav/ntrZddTest.c | G7-apps | 3 | 0 | 0 | 0 | 318 |
| st/testst.c | G7-apps | 11 | 0 | 0 | 0 | 203 |

### Cross-WP dependency matrix

Edges = distinct (caller, callee) pairs, direct calls plus function-pointer references. Row = caller's WP, column = callee's WP.

| caller \ callee | P0-core | P0-support | G1-bdd | G2-reorder | G3-add | G4-zdd | G5-approx | G6-dddmp | X-cpp | G7-apps |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| P0-core | · | 55 | · | 1 | · | 3 | 1 | · | · | · |
| P0-support | 1 | · | · | · | · | · | · | · | · | · |
| G1-bdd | 262 | 179 | · | · | 20 | · | 31 | · | · | · |
| G2-reorder | 24 | 49 | · | · | · | 3 | 1 | · | · | · |
| G3-add | 134 | 36 | · | · | · | · | · | · | · | · |
| G4-zdd | 132 | 69 | · | 15 | · | · | · | · | · | · |
| G5-approx | 89 | 146 | 4 | 18 | 3 | · | · | · | · | · |
| G6-dddmp | 53 | 38 | 1 | · | 3 | · | · | · | · | · |
| X-cpp | 253 | 17 | 94 | 9 | 93 | 59 | 31 | · | · | · |
| G7-apps | 398 | 186 | 188 | 13 | 29 | 30 | 37 | 19 | · | · |

### Cross-WP edges that are not into P0 (potential blockers)

Edges into P0-core/P0-support are expected and omitted here, except the reverse direction (P0 calling a G package), which is listed first.

- **P0-core → G2-reorder** (1):
  - `Cudd_ReduceHeap` ← `cuddUniqueInter`
- **P0-core → G4-zdd** (3):
  - `Cudd_zddReduceHeap` ← `cuddUniqueInterZdd`
  - `cuddZddProduct` ← `cuddZddGetNodeIVO`
  - `cuddZddUnion` ← `cuddZddGetNodeIVO`
- **P0-core → G5-approx** (1):
  - `cuddLocalCacheClearDead` ← `cuddGarbageCollect`
- **G1-bdd → G3-add** (20):
  - `Cudd_BddToAdd` ← `Cudd_addHamming`
  - `Cudd_addApply` ← `Cudd_addHamming`, `Cudd_addNonSimCompose`
  - `Cudd_addIte` ← `Cudd_addXeqy`
  - `Cudd_addIthVar` ← `Cudd_addNonSimCompose`, `cuddAddNonSimComposeRecur`
  - `Cudd_addOr` ← `cuddAddRestrictRecur`
  - `Cudd_addPlus` ← `Cudd_addHamming`, `cuddAddGeneralVectorComposeRecur`
  - `Cudd_addTimes` ← `Cudd_addNonSimCompose`, `cuddAddGeneralVectorComposeRecur`
  - `Cudd_addXnor` ← `Cudd_addNonSimCompose`
  - `cuddAddApplyRecur` ← `cuddAddGeneralVectorComposeRecur`, `cuddAddRestrictRecur`
  - `cuddAddBddDoPattern` ← `Cudd_bddClosestCube`
  - `cuddAddExistAbstractRecur` ← `cuddAddNonSimComposeRecur`
  - `cuddAddIteRecur` ← `cuddAddComposeRecur`, `cuddAddNonSimComposeRecur`, `cuddAddPermuteRecur`, `cuddAddVectorComposeRecur`
- **G1-bdd → G5-approx** (31):
  - `Cudd_RemapOverApprox` ← `Cudd_bddMinimize`
  - `Cudd_RemapUnderApprox` ← `Cudd_SubsetCompress`
  - `Cudd_SubsetShortPaths` ← `Cudd_SubsetCompress`
  - `cuddHashTableInit` ← `Cudd_CountMinterm`, `Cudd_MinHammingDist`, `Cudd_addGeneralVectorCompose`, `Cudd_addPermute`, `Cudd_addVectorCompose`, `Cudd_bddPermute`, `Cudd_bddVectorCompose`
  - `cuddHashTableInsert1` ← `cuddAddGeneralVectorComposeRecur`, `cuddAddPermuteRecur`, `cuddAddVectorComposeRecur`, `cuddBddPermuteRecur`, `cuddBddVectorComposeRecur`, `cuddMinHammingDistRecur`, `ddCountMintermAux`
  - `cuddHashTableLookup1` ← `cuddAddGeneralVectorComposeRecur`, `cuddAddPermuteRecur`, `cuddAddVectorComposeRecur`, `cuddBddPermuteRecur`, `cuddBddVectorComposeRecur`, `cuddMinHammingDistRecur`, `ddCountMintermAux`
  - `cuddHashTableQuit` ← `Cudd_CountMinterm`, `Cudd_MinHammingDist`, `Cudd_addGeneralVectorCompose`, `Cudd_addPermute`, `Cudd_addVectorCompose`, `Cudd_bddPermute`, `Cudd_bddVectorCompose`
- **G2-reorder → G4-zdd** (3):
  - `Cudd_zddReadNodeCount` ← `Cudd_StdPostReordHook`, `Cudd_StdPreReordHook`
  - `cuddZddAlignToBdd` ← `Cudd_ReduceHeap`
- **G2-reorder → G5-approx** (1):
  - `cuddLocalCacheClearAll` ← `ddReorderPreprocess`
- **G4-zdd → G2-reorder** (15):
  - `cuddBddAlignToZdd` ← `Cudd_zddReduceHeap`
  - `cuddDynamicAllocNode` ← `cuddZddLinearDown`, `cuddZddLinearInPlace`, `cuddZddLinearUp`, `cuddZddSiftingDown`, `cuddZddSiftingUp`, `cuddZddSwapInPlace`, `cuddZddSymmSifting_down`, `cuddZddSymmSifting_up`, `cuddZddUndoMoves`, `zddGroupMove`, `zddGroupSiftingDown`, `zddGroupSiftingUp`, `zddSwapAny`, `zdd_group_move`
- **G5-approx → G1-bdd** (4):
  - `Cudd_bddLICompaction` ← `Cudd_bddApproxConjDecomp`, `Cudd_bddIterConjDecomp`
  - `Cudd_bddSqueeze` ← `Cudd_bddApproxConjDecomp`, `Cudd_bddIterConjDecomp`
- **G5-approx → G2-reorder** (18):
  - `cuddLevelQueueDequeue` ← `BAmarkNodes`, `RAmarkNodes`, `UAmarkNodes`, `computeSavings`, `updateRefs`
  - `cuddLevelQueueEnqueue` ← `BAmarkNodes`, `RAmarkNodes`, `UAmarkNodes`, `computeSavings`, `updateRefs`
  - `cuddLevelQueueFirst` ← `computeSavings`, `updateRefs`
  - `cuddLevelQueueInit` ← `BAmarkNodes`, `RAmarkNodes`, `UAmarkNodes`
  - `cuddLevelQueueQuit` ← `BAmarkNodes`, `RAmarkNodes`, `UAmarkNodes`
- **G5-approx → G3-add** (3):
  - `Cudd_addApply` ← `Cudd_addRead`
  - `Cudd_addIte` ← `Cudd_addRead`
  - `Cudd_addTimes` ← `Cudd_addRead`
- **G6-dddmp → G1-bdd** (1):
  - `Cudd_bddExistAbstract` ← `DddmpCnfClauses2Bdd`
- **G6-dddmp → G3-add** (3):
  - `Cudd_addConst` ← `DddmpCuddDdArrayLoad`
  - `Cudd_addIte` ← `DddmpCuddDdArrayLoad`
  - `Cudd_addIthVar` ← `DddmpCuddDdArrayLoad`

### What the applications (G7) need, per WP

- `nanotrav`: P0-core 48; P0-support 23; G1-bdd 45; G2-reorder 6; G3-add 10; G4-zdd 20; G5-approx 15; G6-dddmp 2
- `testcudd`: P0-core 32; P0-support 4; G1-bdd 24; G2-reorder 4; G3-add 8; G5-approx 3
- `testdddmp`: P0-core 9; P0-support 1; G1-bdd 1; G2-reorder 1; G6-dddmp 15
- `testextra`: P0-core 20; P0-support 8; G1-bdd 7; G3-add 4; G4-zdd 5
- `testmtr`: P0-support 14
- `testst`: P0-support 16

### Port order within each WP

Layer *k* functions call (or take the address of) only functions in layers < *k* of the same WP, plus functions of other WPs. All functions of a layer can be ported in parallel. `{a,b}` marks a mutually recursive group (port together). Statics are included because their callers cannot be finished without them.

<details><summary><b>P0-core</b>: 256 functions, 8 layers</summary>

- L0 (185): `Cudd_bddIsVar`, `Cudd_ReadMaxIndex`, `Cudd_IsConstant`, `Cudd_IsNonConstant`, `Cudd_T`, `Cudd_E`, `Cudd_V`, `Cudd_ReadStartTime`, `Cudd_ReadElapsedTime`, `Cudd_SetStartTime`, `Cudd_ResetStartTime`, `Cudd_ReadTimeLimit`, `Cudd_SetTimeLimit`, `Cudd_UpdateTimeLimit`, `Cudd_IncreaseTimeLimit`, `Cudd_UnsetTimeLimit`, `Cudd_TimeLimited`, `Cudd_RegisterTerminationCallback`, `Cudd_UnregisterTerminationCallback`, `Cudd_RegisterOutOfMemoryCallback`, `Cudd_RegisterTimeoutHandler`, `Cudd_ReadTimeoutHandler`, `Cudd_AutodynDisable`, `Cudd_ReorderingStatus`, `Cudd_ReorderingStatusZdd`, `Cudd_zddRealignmentEnabled`, `Cudd_bddRealignmentEnabled`, `Cudd_bddRealignEnable`, `Cudd_bddRealignDisable`, `Cudd_ReadOne`, `Cudd_ReadZero`, `Cudd_ReadLogicZero`, `Cudd_ReadPlusInfinity`, `Cudd_ReadMinusInfinity`, `Cudd_ReadBackground`, `Cudd_SetBackground`, `Cudd_ReadCacheSlots`, `Cudd_ReadCacheUsedSlots`, `Cudd_ReadCacheLookUps`, `Cudd_ReadCacheHits`, `Cudd_ReadRecursiveCalls`, `Cudd_ReadMinHit`, `Cudd_SetMinHit`, `Cudd_ReadLooseUpTo`, `Cudd_SetLooseUpTo`, `Cudd_ReadMaxCache`, `Cudd_ReadMaxCacheHard`, `Cudd_SetMaxCacheHard`, `Cudd_ReadSize`, `Cudd_ReadSlots`, `Cudd_ReadUsedSlots`, `Cudd_ExpectedUsedSlots`, `Cudd_ReadKeys`, `Cudd_ReadDead`, `Cudd_ReadMinDead`, `Cudd_ReadReorderings`, `Cudd_ReadMaxReorderings`, `Cudd_SetMaxReorderings`, `Cudd_ReadReorderingTime`, `Cudd_ReadGarbageCollections`, `Cudd_ReadGarbageCollectionTime`, `Cudd_ReadNodesFreed`, `Cudd_ReadNodesDropped`, `Cudd_ReadUniqueLookUps`, `Cudd_ReadUniqueLinks`, `Cudd_ReadSiftMaxVar`, `Cudd_SetSiftMaxVar`, `Cudd_ReadSiftMaxSwap`, `Cudd_SetSiftMaxSwap`, `Cudd_ReadMaxGrowth`, `Cudd_SetMaxGrowth`, `Cudd_ReadMaxGrowthAlternate`, `Cudd_SetMaxGrowthAlternate`, `Cudd_ReadReorderingCycle`, `Cudd_SetReorderingCycle`, `Cudd_ReadTree`, `Cudd_FreeTree`, `Cudd_NodeReadIndex`, `Cudd_ReadPerm`, `Cudd_ReadInvPerm`, `Cudd_ReadVars`, `Cudd_ReadEpsilon`, `Cudd_SetEpsilon`, `Cudd_ReadGroupcheck`, `Cudd_SetGroupcheck`, `Cudd_GarbageCollectionEnabled`, `Cudd_EnableGarbageCollection`, `Cudd_DisableGarbageCollection`, `Cudd_DeadAreCounted`, `Cudd_TurnOnCountDead`, `Cudd_TurnOffCountDead`, `Cudd_ReadRecomb`, `Cudd_SetRecomb`, `Cudd_ReadSymmviolation`, `Cudd_SetSymmviolation`, `Cudd_ReadArcviolation`, `Cudd_SetArcviolation`, `Cudd_ReadPopulationSize`, `Cudd_SetPopulationSize`, `Cudd_ReadNumberXovers`, `Cudd_SetNumberXovers`, `Cudd_ReadOrderRandomization`, `Cudd_SetOrderRandomization`, `Cudd_ReadMemoryInUse`, `Cudd_ReadPeakNodeCount`, `Cudd_ReadPeakLiveNodeCount`, `Cudd_AddHook`, `Cudd_RemoveHook`, `Cudd_IsInHook`, `Cudd_SetApplicationHook`, `Cudd_ReadApplicationHook`, `Cudd_ReadErrorCode`, `Cudd_ClearErrorCode`, `Cudd_InstallOutOfMemoryHandler`, `Cudd_ReadStdout`, `Cudd_SetStdout`, `Cudd_ReadStderr`, `Cudd_SetStderr`, `Cudd_ReadNextReordering`, `Cudd_SetNextReordering`, `Cudd_ReadSwapSteps`, `Cudd_ReadMaxLive`, `Cudd_SetMaxLive`, `Cudd_ReadMaxMemory`, `Cudd_SetMaxMemory`, `Cudd_bddBindVar`, `Cudd_bddUnbindVar`, `Cudd_bddVarIsBound`, `Cudd_bddSetPiVar`, `Cudd_bddSetPsVar`, `Cudd_bddSetNsVar`, `Cudd_bddIsPiVar`, `Cudd_bddIsPsVar`, `Cudd_bddIsNsVar`, `Cudd_bddSetPairIndex`, `Cudd_bddReadPairIndex`, `Cudd_bddSetVarToBeGrouped`, `Cudd_bddSetVarHardGroup`, `Cudd_bddResetVarToBeGrouped`, `Cudd_bddIsVarToBeGrouped`, `Cudd_bddSetVarToBeUngrouped`, `Cudd_bddIsVarToBeUngrouped`, `Cudd_bddIsVarHardGroup`, `fixVarTree`, `bddVarToConst`, `bddVarToCanonical`, `bddVarToCanonicalSimple`, `cuddCacheInsert`, `cuddCacheInsert2`, `cuddCacheInsert1`, `cuddCacheProfile`, `cuddCacheResize`, `cuddCacheFlush`, `cuddComputeFloorLog2`, `Cudd_CheckKeys`, `cuddHeapProfile`, `cuddPrintNode`, `cuddPrintVarGroups`, `debugFindParent`, `Cudd_Ref`, `Cudd_RecursiveDeref`, `Cudd_IterDerefBdd`, `Cudd_DelayedDerefBdd`, `Cudd_RecursiveDerefZdd`, `Cudd_Deref`, `cuddReclaim`, `cuddReclaimZdd`, `cuddIsInDeathRow`, `cuddTimesInDeathRow`, `Cudd_Prime`, `cuddShrinkSubtable`, `cuddFindParent`, `ddPatchTree`, `ddReportRefMess`, `Cudd_Srandom`, `Cudd_OutOfMem`, `Cudd_OutOfMemSilent`, `cuddStCountfree`, `cuddCollectNodes`, `ddDagInt`, `cuddUniqueLookup`, `ddClearFlag`, `ddFindSupport`, `ddClearVars`, `indexCompare`
- L1 (24): `Cudd_UnregisterOutOfMemoryCallback`, `Cudd_SetTree`, `Cudd_PrintInfo`, `cuddInitCache`, `cuddCacheLookup`, `cuddCacheLookupZdd`, `cuddCacheLookup2`, `cuddCacheLookup1`, `cuddCacheLookup2Zdd`, `cuddCacheLookup1Zdd`, `cuddConstantLookup`, `Cudd_DebugCheck`, `cuddZddFreeUniv`, `cuddShrinkDeathRow`, `cuddClearDeathRow`, `cuddInitTable`, `ddFixLimits`, `Cudd_DagSize`, `Cudd_SharingSize`, `Cudd_SupportIndices`, `Cudd_SupportSize`, `Cudd_VectorSupportIndices`, `Cudd_Random`, `cuddEstimateCofactor`
- L2 (9): `Cudd_AutodynEnable`, `Cudd_ReadNodeCount`, `Cudd_bddIteConstant`, `Cudd_bddLeq`, `Cudd_CheckZeroRef`, `cuddFreeTable`, `cuddGarbageCollect`, `cuddSlowTableGrowth`, `Cudd_EstimateCofactor`
- L3 (5): `Cudd_Quit`, `cuddAllocNode`, `cuddRehash`, `cuddDestroySubtables`, `ddRehashZdd`
- L4 (3): `{cuddResizeTableZdd,cuddUniqueInterZdd,cuddZddInitUniv}`, `{cuddUniqueInter,ddResizeTable}`, `cuddUniqueConst`
- L5 (10): `Cudd_bddNewVar`, `Cudd_bddIthVar`, `cuddBddIntersectRecur`, `cuddBddAndRecur`, `cuddBddXorRecur`, `Cudd_Init`, `Cudd_Reserve`, `cuddZddGetNode`, `cuddZddGetNodeIVO`, `cuddInsertSubtables`
- L6 (12): `Cudd_bddNewVarAtLevel`, `Cudd_bddIntersect`, `Cudd_bddAnd`, `Cudd_bddAndLimit`, `Cudd_bddOr`, `Cudd_bddOrLimit`, `Cudd_bddNand`, `Cudd_bddNor`, `Cudd_bddXor`, `Cudd_bddXnor`, `Cudd_bddXnorLimit`, `cuddBddIteRecur`
- L7 (5): `Cudd_bddIte`, `Cudd_bddIteLimit`, `cuddUniqueInterIVO`, `Cudd_Support`, `Cudd_VectorSupport`

</details>

<details><summary><b>P0-support</b>: 139 functions, 6 layers</summary>

- L0 (65): `Cudd_ApaNumberOfDigits`, `Cudd_FreeApaNumber`, `Cudd_ApaCopy`, `Cudd_ApaAdd`, `Cudd_ApaSubtract`, `Cudd_ApaShortDivision`, `Cudd_ApaIntDivision`, `Cudd_ApaShiftRight`, `Cudd_ApaSetToLiteral`, `Cudd_ApaPowerOfTwo`, `Cudd_ApaCompare`, `Cudd_ApaPrintHex`, `cuddApaStCountfree`, `EpdCmp`, `EpdFree`, `EpdGetExponent`, `EpdGetExponentDecimal`, `EpdMakeInf`, `EpdMakeZero`, `EpdMakeNan`, `EpdCopy`, `EpdIsZero`, `IsInfDouble`, `IsNanDouble`, `IsNanOrInfDouble`, `Mtr_DeallocNode`, `Mtr_MakeFirstChild`, `Mtr_MakeLastChild`, `Mtr_MakeNextSibling`, `Mtr_PrintTree`, `Mtr_FindGroup`, `Mtr_ReorderGroups`, `Mtr_PrintGroups`, `Mtr_PrintGroupedOrder`, `mtrShiftHL`, `st_free_table`, `st_count`, `st_foreach`, `st_strhash`, `st_numhash`, `st_ptrhash`, `st_numcmp`, `st_ptrcmp`, `st_gen`, `st_gen_int`, `st_free_gen`, `util_print_cpu_stats`, `util_cpu_time`, `util_cpu_ctime`, `newStringStream`, `deleteStringStream`, `clearStringStream`, `resizeStringStream`, `sizeStringStream`, `getStringStream`, `putStringStream`, `stringFromStringStream`, `getSoftDataLimit`, `check_file`, `util_pipefork`, `util_print_time`, `MMout_of_memory`, `MMalloc`, `MMrealloc`, `qst`
- L1 (25): `Cudd_NewApaNumber`, `EpdAlloc`, `EpdNormalize`, `EpdNormalizeDecimal`, `EpdIsInf`, `EpdIsNan`, `EpdIsNanOrInf`, `Mtr_AllocNode`, `Mtr_FreeTree`, `Mtr_DissolveGroup`, `Mtr_SwapGroups`, `st_init_table_with_params`, `st_lookup`, `st_lookup_int`, `st_find`, `st_copy`, `st_delete`, `st_delete_int`, `st_init_gen`, `rehash`, `copyStringStream`, `appendCharStringStream`, `appendStringStringStream`, `util_strsav`, `util_qsort`
- L2 (31): `Cudd_ApaCompareRatios`, `Cudd_ApaPrintDecimal`, `Cudd_ApaStringDecimal`, `Cudd_ApaPrintExponential`, `EpdConvert`, `EpdMultiply2`, `EpdMultiply2Decimal`, `EpdMultiply3`, `EpdMultiply3Decimal`, `EpdDivide2`, `EpdDivide3`, `EpdAdd2`, `EpdAdd3`, `EpdSubtract2`, `EpdSubtract3`, `Mtr_InitTree`, `Mtr_CopyTree`, `Mtr_CreateFirstChild`, `Mtr_CreateLastChild`, `Mtr_MakeGroup`, `st_init_table`, `st_init_table_with_params_and_arg`, `st_insert`, `st_add_direct`, `st_find_or_add`, `appendIntStringStream`, `appendUnsignedStringStream`, `appendLongStringStream`, `appendUnsignedLongStringStream`, `appendDoubleStringStream`, `util_tilde_expand`
- L3 (10): `cuddApaCountMintermAux`, `EpdMultiply`, `EpdDivide`, `EpdAdd`, `EpdSubtract`, `EpdPow2`, `EpdPow2Decimal`, `Mtr_InitGroupTree`, `st_init_table_with_arg`, `util_file_search`
- L4 (4): `Cudd_ApaCountMinterm`, `EpdGetValueAndDecimalExponent`, `Mtr_ReadGroups`, `util_path_search`
- L5 (4): `Cudd_ApaPrintMinterm`, `Cudd_ApaPrintMintermExp`, `Cudd_ApaPrintDensity`, `EpdGetString`

</details>

<details><summary><b>G1-bdd</b>: 206 functions, 6 layers</summary>

- L0 (105): `Cudd_bddVarIsDependent`, `cuddBddExistAbstractRecur`, `cuddBddBooleanDiffRecur`, `bddCheckPositiveCube`, `bddCorrelationAux`, `bddCorrelationWeightsAux`, `CorrelCompare`, `CorrelHash`, `CorrelCleanUp`, `{Cudd_bddClippingAnd,cuddBddClippingAnd,cuddBddClippingAndRecur}`, `cuddGetBranches`, `cuddCofactorRecur`, `ddVarsAreSymmetricBetween`, `Cudd_SetVarMap`, `cuddBddComposeRecur`, `cuddAddComposeRecur`, `cuddAddPermuteRecur`, `cuddBddPermuteRecur`, `cuddBddVarMapRecur`, `cuddAddVectorComposeRecur`, `cuddAddGeneralVectorComposeRecur`, `cuddAddNonSimComposeRecur`, `cuddBddVectorComposeRecur`, `ddIsIthAddVar`, `ddIsIthAddVarPair`, `Cudd_bddIsVarEssential`, `Cudd_tlcInfoFree`, `emptyClauseSet`, `sentinelp`, `equalp`, `beforep`, `oneliteralp`, `bitVectorAlloc`, `bitVectorClear`, `bitVectorFree`, `bitVectorRead`, `bitVectorSet`, `tlcInfoAlloc`, `cuddBddConstrainRecur`, `cuddBddRestrictRecur`, `cuddBddNPAndRecur`, `cuddAddConstrainRecur`, `cuddAddRestrictRecur`, `cuddBddCharToVect`, `cuddBddLICMarkEdges`, `cuddBddLICBuildResult`, `MarkCacheHash`, `MarkCacheCompare`, `MarkCacheCleanUp`, `cuddBddSqueeze`, `cuddBddInterpolate`, `cuddBddLiteralSetIntersectionRecur`, `Cudd_Xgty`, `Cudd_Xeqy`, `Cudd_addXeqy`, `Cudd_Dxygtdxz`, `Cudd_Dxygtdyz`, `Cudd_Inequality`, `Cudd_Disequality`, `Cudd_bddInterval`, `Cudd_addHamming`, `cuddMinHammingDistRecur`, `separateCube`, `createResult`, `Cudd_Eval`, `Cudd_Decreasing`, `Cudd_EquivDC`, `Cudd_bddLeqUnless`, `Cudd_EqualSupNorm`, `freePathPair`, `getShortest`, `getPath`, `getLargest`, `getCube`, `ddBddMaximallyExpand`, `ddBddShortestPathUnate`, `ddGetLargestCubeUnate`, `ddCofMintermAux`, `Cudd_VectorSupportSize`, `Cudd_ClassifySupport`, `Cudd_bddPickOneCube`, `Cudd_FirstCube`, `Cudd_NextCube`, `Cudd_bddComputeCube`, `Cudd_CubeArrayToBdd`, `Cudd_NextNode`, `Cudd_GenFree`, `Cudd_IsGenEmpty`, `Cudd_IndicesToCube`, `Cudd_PrintVersion`, `Cudd_AverageDistance`, `dp2`, `ddPrintMintermAux`, `cuddNodeArrayRecur`, `cuddEstimateCofactorSimple`, `ddCountMintermAux`, `ddCountPathAux`, `ddEpdCountMintermAux`, `ddLdblCountMintermAux`, `ddCountPathsToNonZero`, `ddSupportStep`, `ddLeavesInt`, `ddPickRepresentativeCube`, `ddEpdFree`, `ddLdblFree`
- L1 (58): `cuddBddAndAbstractRecur`, `Cudd_bddExistAbstract`, `Cudd_bddExistAbstractLimit`, `Cudd_bddUnivAbstract`, `Cudd_bddBooleanDiff`, `cuddBddXorExistAbstractRecur`, `Cudd_bddCorrelation`, `Cudd_bddCorrelationWeights`, `cuddBddClipAndAbsRecur`, `Cudd_Cofactor`, `Cudd_CheckCube`, `ddVarsAreSymmetricBefore`, `Cudd_bddCompose`, `Cudd_addCompose`, `Cudd_addPermute`, `Cudd_bddPermute`, `Cudd_bddVarMap`, `Cudd_addVectorCompose`, `Cudd_addGeneralVectorCompose`, `Cudd_addNonSimCompose`, `Cudd_bddVectorCompose`, `Cudd_ReadIthClause`, `ddFindEssentialRecur`, `computeClausesWithUniverse`, `impliedp`, `Cudd_bddConstrain`, `Cudd_bddNPAnd`, `Cudd_addConstrain`, `Cudd_bddCharToVect`, `Cudd_bddSqueeze`, `Cudd_bddInterpolate`, `cuddBddLICompaction`, `cuddBddConstrainDecomp`, `Cudd_bddLiteralSetIntersection`, `Cudd_MinHammingDist`, `{Cudd_bddClosestCube,cuddBddClosestCube}`, `cuddCProjectionRecur`, `Cudd_ShortestPath`, `Cudd_LargestCube`, `Cudd_ShortestLength`, `Cudd_Increasing`, `Cudd_bddMaximallyExpand`, `Cudd_CofMinterm`, `cuddSolveEqnRecur`, `Cudd_PrintMinterm`, `Cudd_EstimateCofactorSimple`, `Cudd_CountMinterm`, `Cudd_CountPath`, `Cudd_EpdCountMinterm`, `Cudd_LdblCountMinterm`, `Cudd_CountPathsToNonZero`, `Cudd_SupportIndex`, `Cudd_VectorSupportIndex`, `Cudd_CountLeaves`, `Cudd_bddPickOneMinterm`, `Cudd_BddToCubeArray`, `cuddP`, `cuddNodeArray`
- L2 (27): `Cudd_bddAndAbstract`, `Cudd_bddAndAbstractLimit`, `Cudd_bddXorExistAbstract`, `cuddBddClippingAndAbstract`, `Cudd_VarsAreSymmetric`, `Cudd_addSwapVariables`, `Cudd_bddSwapVariables`, `Cudd_bddAdjPermuteX`, `Cudd_FindEssential`, `computeClauses`, `Cudd_bddRestrict`, `Cudd_bddConstrainDecomp`, `Cudd_addRestrict`, `Cudd_bddLICompaction`, `Cudd_SubsetCompress`, `Cudd_CProjection`, `Cudd_bddLargestPrimeUnate`, `cuddBddMakePrime`, `Cudd_SolveEqn`, `cuddVerifySol`, `Cudd_PrintDebug`, `Cudd_PrintSummary`, `Cudd_EpdPrintMinterm`, `Cudd_SubsetWithMaskVars`, `Cudd_FirstNode`, `Cudd_Density`, `ddPickArbitraryMinterms`
- L3 (8): `Cudd_bddClippingAndAbstract`, `ddFindTwoLiteralClausesRecur`, `Cudd_bddMinimize`, `Cudd_SupersetCompress`, `Cudd_PrioritySelect`, `Cudd_bddMakePrime`, `Cudd_VerifySol`, `Cudd_bddPickArbitraryMinterms`
- L4 (4): `Cudd_FindTwoLiteralClauses`, `Cudd_bddPrintCover`, `Cudd_FirstPrime`, `Cudd_NextPrime`
- L5 (1): `Cudd_PrintTwoLiteralClauses`

</details>

<details><summary><b>G2-reorder</b>: 142 functions, 11 layers</summary>

- L0 (60): `Cudd_StdPreReordHook`, `Cudd_StdPostReordHook`, `Cudd_PrintGroupedOrder`, `stopping_criterion`, `random_generator`, `copyOrder`, `getMaxBinomial`, `getMatrix`, `freeMatrix`, `getLevelKeys`, `updateUB`, `ddClearGlobal`, `updateEntry`, `pushDown`, `initSymmInfo`, `checkSymmInfo`, `largest`, `rand_int`, `array_hash`, `array_compare`, `find_best`, `roulette`, `Cudd_MakeTreeNode`, `ddFindNodeHiLo`, `ddUniqueCompareGroup`, `ddCreateGroup`, `ddMergeGroups`, `ddDissolveGroup`, `ddNoCheck`, `ddSetVarHandled`, `ddResetVarHandled`, `ddIsVarHandled`, `cuddSetInteract`, `cuddTestInteract`, `ddSuppInteract`, `ddClearLocal`, `ddClearGlobal`, `cuddLevelQueueInit`, `cuddLevelQueueQuit`, `hashLookup`, `hashDelete`, `hashResize`, `Cudd_PrintLinear`, `Cudd_ReadLinear`, `cuddInitLinear`, `cuddResizeLinear`, `ddLinearUniqueCompare`, `cuddXorLinear`, `cuddDynamicAllocNode`, `cuddNextHigh`, `cuddNextLow`, `ddUniqueCompare`, `ddReorderPostprocess`, `bddFixTree`, `ddUpdateMtrTree`, `ddCheckPermuation`, `Cudd_SymmProfile`, `cuddSymmCheck`, `ddSymmUniqueCompare`, `ddSymmSummary`
- L1 (19): `Cudd_EnableReorderingReporting`, `Cudd_DisableReorderingReporting`, `Cudd_ReorderingReporting`, `Cudd_EnableOrderingMonitoring`, `Cudd_DisableOrderingMonitoring`, `Cudd_OrderingMonitoring`, `ddCountRoots`, `computeLB`, `make_random`, `PMX`, `ddSecDiffCheck`, `ddExtSymmCheck`, `ddVarGroupCheck`, `ddUpdateInteract`, `cuddLevelQueueDequeue`, `hashInsert`, `cuddLinearInPlace`, `cuddUpdateInteractionMatrix`, `cuddSwapInPlace`
- L2 (26): `ddJumpingUp`, `ddJumpingDown`, `siftBackwardProb`, `restoreOrder`, `ddSiftUp`, `sift_up`, `ddGroupMove`, `ddGroupMoveBackward`, `cuddInitInteract`, `cuddLevelQueueEnqueue`, `cuddLevelQueueFirst`, `ddLinearAndSiftingUp`, `ddLinearAndSiftingDown`, `ddLinearAndSiftingBackward`, `ddUndoMoves`, `ddSwapAny`, `ddSiftingUp`, `ddSiftingDown`, `ddSiftingBackward`, `ddSiftUp`, `ddSymmGroupMove`, `ddSymmGroupMoveBackward`, `ddWindow2`, `ddWindowConv2`, `ddPermuteWindow3`, `ddPermuteWindow4`
- L3 (16): `ddExchange`, `ddJumpingAux`, `ddShuffle`, `ddGroupSiftingUp`, `ddGroupSiftingDown`, `ddGroupSiftingBackward`, `ddLinearAndSiftingAux`, `cuddSwapping`, `ddSiftingAux`, `ddReorderPreprocess`, `ddShuffle`, `ddSymmSiftingUp`, `ddSymmSiftingDown`, `ddSymmSiftingBackward`, `ddWindow3`, `ddWindowConv3`
- L4 (9): `ddGroupSiftingAux`, `cuddLinearAndSifting`, `Cudd_ShuffleHeap`, `cuddSifting`, `cuddBddAlignToZdd`, `ddSymmSiftingAux`, `ddSymmSiftingConvAux`, `ddWindow4`, `ddWindowConv4`
- L5 (6): `cuddAnnealing`, `build_dd`, `ddGroupSifting`, `cuddSymmSifting`, `cuddSymmSiftingConv`, `cuddWindowReorder`
- L6 (2): `cuddExact`, `cuddGa`
- L7 (1): `ddReorderChildren`
- L8 (1): `ddTreeSiftingAux`
- L9 (1): `cuddTreeSifting`
- L10 (1): `Cudd_ReduceHeap`

</details>

<details><summary><b>G3-add</b>: 77 functions, 5 layers</summary>

- L0 (38): `Cudd_addNewVar`, `Cudd_addIthVar`, `Cudd_addConst`, `addCheckPositiveCube`, `Cudd_addPlus`, `Cudd_addTimes`, `Cudd_addThreshold`, `Cudd_addSetNZ`, `Cudd_addDivide`, `Cudd_addMinimum`, `Cudd_addMaximum`, `Cudd_addOneZeroMaximum`, `Cudd_addDiff`, `Cudd_addAgreement`, `Cudd_addOr`, `Cudd_addNand`, `Cudd_addNor`, `Cudd_addXor`, `Cudd_addXnor`, `Cudd_addLog`, `cuddAddApplyRecur`, `cuddAddMonadicApplyRecur`, `Cudd_addFindMax`, `Cudd_addFindMin`, `addDoIthBit`, `cuddAddScalarInverseRecur`, `Cudd_addEvalConst`, `Cudd_addLeq`, `cuddAddCmplRecur`, `addVarToConst`, `{Cudd_addRoundOff,cuddAddRoundOffRecur}`, `cuddAddNegateRecur`, `cuddAddBddDoPattern`, `addBddDoThreshold`, `addBddDoStrictThreshold`, `addBddDoInterval`, `addBddDoIthBit`, `cuddBddTransferRecur`
- L1 (22): `Cudd_addNewVarAtLevel`, `cuddAddExistAbstractRecur`, `cuddAddUnivAbstractRecur`, `cuddAddOrAbstractRecur`, `Cudd_addApply`, `Cudd_addMinus`, `Cudd_addMonadicApply`, `Cudd_addIthBit`, `Cudd_addScalarInverse`, `Cudd_addIteConstant`, `Cudd_addCmpl`, `cuddAddIteRecur`, `Cudd_addNegate`, `Cudd_addBddThreshold`, `Cudd_addBddStrictThreshold`, `Cudd_addBddInterval`, `Cudd_addBddIthBit`, `Cudd_addBddPattern`, `cuddBddTransfer`, `ddBddToAddRecur`, `addMMRecur`, `addTriangleRecur`
- L2 (9): `Cudd_addExistAbstract`, `Cudd_addUnivAbstract`, `Cudd_addOrAbstract`, `Cudd_addIte`, `Cudd_BddToAdd`, `Cudd_bddTransfer`, `Cudd_addHarwell`, `Cudd_addMatrixMultiply`, `cuddAddOuterSumRecur`
- L3 (5): `Cudd_addResidue`, `addWalshInt`, `Cudd_addTimesPlus`, `Cudd_addOuterSum`, `Cudd_addComputeCube`
- L4 (2): `Cudd_addWalsh`, `Cudd_addTriangle`

</details>

<details><summary><b>G4-zdd</b>: 140 functions, 9 layers</summary>

- L0 (57): `Cudd_zddIthVar`, `Cudd_AutodynEnableZdd`, `Cudd_AutodynDisableZdd`, `Cudd_zddRealignEnable`, `Cudd_zddRealignDisable`, `Cudd_ReadZddOne`, `Cudd_ReadZddSize`, `Cudd_ReadZddTree`, `Cudd_SetZddTree`, `Cudd_FreeZddTree`, `Cudd_ReadPermZdd`, `Cudd_ReadInvPermZdd`, `Cudd_zddReadNodeCount`, `addMultiplicityGroups`, `cuddZddCountStep`, `cuddZddCountDoubleStep`, `st_zdd_countfree`, `st_zdd_count_dbl_free`, `cuddZddGetPosVarIndex`, `cuddZddGetNegVarIndex`, `Cudd_MakeZddTreeNode`, `zddFindNodeHiLo`, `zddUniqueCompareGroup`, `zddMergeGroups`, `cuddZddIsop`, `cuddBddIsop`, `cuddZddLinearInPlace`, `Cudd_zddPrintSubtable`, `cuddZddDagInt`, `zddPortFromBddStep`, `zddPortToBddStep`, `cuddZddNextHigh`, `cuddZddNextLow`, `cuddZddUniqueCompare`, `cuddZddSwapInPlace`, `zddReorderPreprocess`, `zddReorderPostprocess`, `zddFixTree`, `Cudd_zddDiffConst`, `cuddZddUnion`, `cuddZddIntersect`, `cuddZddDiff`, `cuddZddChangeAux`, `zdd_subset1_aux`, `zdd_subset0_aux`, `zddVarToConst`, `Cudd_zddSymmProfile`, `cuddZddSymmCheck`, `cuddZddSymmSummary`, `Cudd_zddFirstPath`, `Cudd_zddNextPath`, `Cudd_zddCoverPathToString`, `zp2`, `zdd_print_minterm_aux`, `zddPrintCoverAux`, `zddSupportStep`, `zddClearFlag`
- L1 (33): `Cudd_zddCount`, `Cudd_zddCountDouble`, `cuddZddGetPosVarLevel`, `cuddZddGetNegVarLevel`, `zddGroupMove`, `zddGroupMoveBackward`, `Cudd_zddIsop`, `Cudd_bddIsop`, `cuddZddLinearUp`, `cuddZddLinearDown`, `cuddZddLinearBackward`, `cuddZddUndoMoves`, `Cudd_zddDagSize`, `Cudd_zddPortFromBdd`, `Cudd_zddPortToBdd`, `zddSwapAny`, `cuddZddSiftingUp`, `cuddZddSiftingDown`, `cuddZddSiftingBackward`, `zddSiftUp`, `Cudd_zddUnion`, `Cudd_zddIntersect`, `Cudd_zddDiff`, `cuddZddIte`, `cuddZddSubset1`, `cuddZddSubset0`, `cuddZddChange`, `zdd_group_move`, `zdd_group_move_backward`, `Cudd_zddPrintMinterm`, `Cudd_zddPrintCover`, `Cudd_zddSupport`, `cuddZddP`
- L2 (18): `cuddZddGetCofactors3`, `cuddZddGetCofactors2`, `zddGroupSiftingUp`, `zddGroupSiftingDown`, `zddGroupSiftingBackward`, `cuddZddLinearAux`, `Cudd_zddCountMinterm`, `cuddZddSwapping`, `cuddZddSiftingAux`, `zddShuffle`, `Cudd_zddIte`, `Cudd_zddSubset1`, `Cudd_zddSubset0`, `Cudd_zddChange`, `cuddZddSymmSifting_up`, `cuddZddSymmSifting_down`, `cuddZddSymmSiftingBackward`, `Cudd_zddDumpDot`
- L3 (15): `cuddZddProduct`, `cuddZddUnateProduct`, `cuddZddWeakDiv`, `cuddZddWeakDivF`, `cuddZddDivide`, `cuddZddDivideF`, `zddGroupSiftingAux`, `cuddMakeBddFromZddCover`, `cuddZddLinearSifting`, `Cudd_zddShuffleHeap`, `cuddZddAlignToBdd`, `cuddZddSifting`, `cuddZddSymmSiftingAux`, `cuddZddSymmSiftingConvAux`, `Cudd_zddPrintDebug`
- L4 (12): `Cudd_zddVarsFromBddVars`, `Cudd_zddProduct`, `Cudd_zddUnateProduct`, `Cudd_zddWeakDiv`, `Cudd_zddDivide`, `Cudd_zddWeakDivF`, `Cudd_zddDivideF`, `cuddZddComplement`, `zddGroupSifting`, `Cudd_MakeBddFromZddCover`, `cuddZddSymmSifting`, `cuddZddSymmSiftingConv`
- L5 (2): `Cudd_zddComplement`, `zddReorderChildren`
- L6 (1): `zddTreeSiftingAux`
- L7 (1): `cuddZddTreeSifting`
- L8 (1): `Cudd_zddReduceHeap`

</details>

<details><summary><b>G5-approx</b>: 105 functions, 9 layers</summary>

- L0 (39): `Cudd_bddVarConjDecomp`, `CreateBotDist`, `CountMinterms`, `ConjunctsFree`, `PairInTables`, `PickOnePair`, `Cudd_DumpDot`, `ddDoDumpBlif`, `ddDoDumpDaVinci`, `ddDoDumpDDcal`, `ddDoDumpFactoredForm`, `ddDoFactoredFormString`, `cuddLocalCacheClearDead`, `cuddLocalCacheClearAll`, `cuddHashTableInit`, `cuddHashTableQuit`, `cuddHashTableGenericQuit`, `cuddHashTableLookup1`, `cuddHashTableGenericLookup`, `cuddHashTableLookup2`, `cuddHashTableLookup3`, `ddLCHash`, `cuddLocalCacheAddToList`, `cuddLocalCacheRemoveFromList`, `cuddHashTableAlloc`, `Cudd_addRead`, `Cudd_bddRead`, `mintermsFromUniverse`, `bddAnnotateMintermCount`, `ResizeNodeDataPages`, `ResizeCountMintermPages`, `ResizeCountNodePages`, `StoreNodes`, `ResizeNodeDistPages`, `ResizeQueuePages`, `CreateBotDist`, `AssessPathLength`, `BuildSubsetBdd`, `stPathTableDdFree`
- L1 (24): `updateParity`, `computeSavings`, `updateRefs`, `UAbuildSubset`, `RAbuildSubset`, `Cudd_bddVarDisjDecomp`, `CheckTablesCacheAndReturn`, `CheckInTables`, `Cudd_DumpBlifBody`, `Cudd_DumpDaVinci`, `Cudd_DumpDDcal`, `Cudd_DumpFactoredForm`, `Cudd_FactoredFormString`, `cuddLocalCacheInit`, `cuddLocalCacheQuit`, `cuddLocalCacheInsert`, `cuddHashTableLookup`, `cuddLocalCacheResize`, `cuddHashTableResize`, `selectMintermsFromUniverse`, `SubsetCountMintermAux`, `SubsetCountNodesAux`, `BuildSubsetBdd`, `CreateTopDist`
- L2 (15): `UAmarkNodes`, `RAmarkNodes`, `BAmarkNodes`, `ZeroCase`, `Cudd_DumpBlif`, `cuddLocalCacheLookup`, `cuddHashTableInsert`, `cuddHashTableInsert1`, `cuddHashTableGenericInsert`, `cuddHashTableInsert2`, `cuddHashTableInsert3`, `cuddSplitSetRecur`, `SubsetCountMinterm`, `SubsetCountNodes`, `CreatePathTable`
- L3 (6): `gatherInfoAux`, `BAapplyBias`, `BuildConjuncts`, `Cudd_SplitSet`, `cuddSubsetHeavyBranch`, `cuddSubsetShortPaths`
- L4 (6): `gatherInfo`, `cuddConjunctsAux`, `Cudd_SubsetHeavyBranch`, `Cudd_SupersetHeavyBranch`, `Cudd_SubsetShortPaths`, `Cudd_SupersetShortPaths`
- L5 (4): `cuddUnderApprox`, `cuddRemapUnderApprox`, `cuddBiasedUnderApprox`, `Cudd_bddGenConjDecomp`
- L6 (7): `Cudd_UnderApprox`, `Cudd_OverApprox`, `Cudd_RemapUnderApprox`, `Cudd_RemapOverApprox`, `Cudd_BiasedUnderApprox`, `Cudd_BiasedOverApprox`, `Cudd_bddGenDisjDecomp`
- L7 (2): `Cudd_bddApproxConjDecomp`, `Cudd_bddIterConjDecomp`
- L8 (2): `Cudd_bddApproxDisjDecomp`, `Cudd_bddIterDisjDecomp`

</details>

<details><summary><b>G6-dddmp</b>: 111 functions, 7 layers</summary>

- L0 (38): `WriteByteBinary`, `ReadByteBinary`, `DddmpReadCnfClauses`, `DddmpCnfClauses2Bdd`, `DddmpWriteNodeIndexAdd`, `DddmpReadNodeIndexAdd`, `DddmpVisitedAdd`, `DddmpSetVisitedAdd`, `DddmpClearVisitedAdd`, `RestoreInUniqueRecurAdd`, `DddmpWriteNodeIndexBdd`, `DddmpReadNodeIndexBdd`, `DddmpVisitedBdd`, `DddmpSetVisitedBdd`, `DddmpClearVisitedBdd`, `RestoreInUniqueRecurBdd`, `DddmpWriteNodeIndexCnf`, `DddmpVisitedCnf`, `DddmpSetVisitedCnf`, `DddmpReadNodeIndexCnf`, `DddmpWriteNodeIndexCnfWithTerminalCheck`, `DddmpClearVisitedCnf`, `RestoreInUniqueRecurCnf`, `NodeTextStoreAdd`, `NodeTextStoreBdd`, `StoreCnfOneNode`, `printCubeCnf`, `DddmpCuddDdArrayStorePrefixStep`, `DddmpCuddDdArrayStoreBlifStep`, `DddmpCuddDdArrayStoreSmvStep`, `QsortStrcmp`, `FindVarname`, `DddmpStrDup`, `DddmpStrArrayWrite`, `DddmpStrArrayFree`, `DddmpIntArrayDup`, `DddmpIntArrayRead`, `DddmpIntArrayWrite`
- L1 (29): `DddmpWriteCode`, `DddmpReadCode`, `DddmpWriteInt`, `DddmpReadInt`, `DddmpFreeHeader`, `DddmpFreeHeaderCnf`, `DddmpUnnumberAddNodes`, `NumberNodeRecurAdd`, `RemoveFromUniqueRecurAdd`, `DddmpUnnumberBddNodes`, `NumberNodeRecurBdd`, `RemoveFromUniqueRecurBdd`, `DddmpUnnumberDdNodesCnf`, `NumberNodeRecurCnf`, `DddmpDdNodesCheckIncomingAndScanPath`, `DddmpDdNodesNumberEdgesRecur`, `DddmpDdNodesResetCountRecur`, `DddmpDdNodesCountEdgesRecur`, `RemoveFromUniqueRecurCnf`, `DddmpPrintBddAndNextRecur`, `NodeStoreRecurAdd`, `StoreCnfNodeByNodeRecur`, `StoreCnfMaxtermByMaxtermRecur`, `StoreCnfBestNotSharedRecur`, `DddmpCuddDdArrayStorePrefixBody`, `DddmpCuddDdArrayStoreBlifBody`, `DddmpCuddDdArrayStoreSmvBody`, `DddmpStrArrayDup`, `DddmpStrArrayRead`
- L2 (15): `Dddmp_cuddBddDisplayBinary`, `DddmpBddReadHeader`, `DddmpBddReadHeaderCnf`, `DddmpNumberAddNodes`, `DddmpNumberBddNodes`, `DddmpNumberDdNodesCnf`, `DddmpDdNodesCountEdgesAndNumber`, `DddmpPrintBddAndNext`, `NodeBinaryStoreBdd`, `StoreCnfNodeByNode`, `StoreCnfMaxtermByMaxterm`, `StoreCnfBestSharedRecur`, `DddmpCuddDdArrayStorePrefix`, `DddmpCuddDdArrayStoreBlif`, `DddmpCuddDdArrayStoreSmv`
- L3 (10): `Dddmp_cuddHeaderLoad`, `DddmpCuddDdArrayLoad`, `Dddmp_cuddHeaderLoadCnf`, `DddmpCuddDdArrayLoadCnf`, `DddmpCuddDdArrayStoreBdd`, `NodeStoreRecurBdd`, `StoreCnfBest`, `Dddmp_cuddBddArrayStorePrefix`, `Dddmp_cuddBddArrayStoreBlif`, `Dddmp_cuddBddArrayStoreSmv`
- L4 (9): `Dddmp_cuddBddArrayLoad`, `Dddmp_cuddAddArrayLoad`, `Dddmp_cuddBddArrayLoadCnf`, `Dddmp_cuddAddArrayStore`, `DddmpCuddBddArrayStore`, `DddmpCuddBddArrayStoreCnf`, `Dddmp_cuddBddStorePrefix`, `Dddmp_cuddBddStoreBlif`, `Dddmp_cuddBddStoreSmv`
- L5 (6): `Dddmp_cuddBddLoad`, `Dddmp_cuddAddLoad`, `Dddmp_cuddBddLoadCnf`, `Dddmp_cuddAddStore`, `Dddmp_cuddBddArrayStore`, `Dddmp_cuddBddArrayStoreCnf`
- L6 (4): `Dddmp_Text2Bin`, `Dddmp_Bin2Text`, `Dddmp_cuddBddStore`, `Dddmp_cuddBddStoreCnf`

</details>

<details><summary><b>X-cpp</b>: 496 functions, 5 layers</summary>

- L0 (180): `Capsule::Capsule`, `Capsule::~Capsule`, `DD::DD()`, `DD::DD(Capsule *, DdNode *)`, `DD::DD(const DD &)`, `DD::~DD`, `DD::checkSameManager`, `DD::checkReturnValue(const void *)`, `DD::checkReturnValue(int, int)`, `DD::manager`, `DD::getNode`, `DD::getRegularNode`, `DD::nodeCount`, `DD::NodeReadIndex`, `ABDD::~ABDD`, `ABDD::IsOne`, `BDD::IsZero`, `BDD::IsVar`, `ADD::IsZero`, `ZDD::~ZDD`, `ZDD::print`, `Cudd::Cudd(const Cudd &)`, `Cudd::~Cudd`, `Cudd::getManager`, `Cudd::makeVerbose`, `Cudd::makeTerse`, `Cudd::isVerbose`, `Cudd::operator=`, `Cudd::setHandler`, `Cudd::getHandler`, `Cudd::setTimeoutHandler`, `Cudd::getTimeoutHandler`, `Cudd::setTerminationHandler`, `Cudd::getTerminationHandler`, `Cudd::pushVariableName`, `Cudd::clearVariableNames`, `Cudd::getVariableName`, `Cudd::checkReturnValue(const void *)`, `Cudd::checkReturnValue(const int)`, `defaultError`, `Cudd::ReadStartTime`, `Cudd::ReadElapsedTime`, `Cudd::SetStartTime`, `Cudd::ResetStartTime`, `Cudd::ReadTimeLimit`, `Cudd::SetTimeLimit`, `Cudd::UpdateTimeLimit`, `Cudd::IncreaseTimeLimit`, `Cudd::UnsetTimeLimit`, `Cudd::TimeLimited`, `Cudd::RegisterTerminationCallback`, `Cudd::UnregisterTerminationCallback`, `Cudd::RegisterOutOfMemoryCallback`, `Cudd::UnregisterOutOfMemoryCallback`, `Cudd::AutodynEnable`, `Cudd::AutodynDisable`, `Cudd::ReorderingStatus`, `Cudd::AutodynEnableZdd`, `Cudd::AutodynDisableZdd`, `Cudd::ReorderingStatusZdd`, `Cudd::zddRealignmentEnabled`, `Cudd::zddRealignEnable`, `Cudd::zddRealignDisable`, `Cudd::bddRealignmentEnabled`, `Cudd::bddRealignEnable`, `Cudd::bddRealignDisable`, `Cudd::ReadCacheSlots`, `Cudd::ReadCacheLookUps`, `Cudd::ReadCacheUsedSlots`, `Cudd::ReadCacheHits`, `Cudd::ReadMinHit`, `Cudd::SetMinHit`, `Cudd::ReadLooseUpTo`, `Cudd::SetLooseUpTo`, `Cudd::ReadMaxCache`, `Cudd::ReadMaxCacheHard`, `Cudd::SetMaxCacheHard`, `Cudd::ReadSize`, `Cudd::ReadZddSize`, `Cudd::ReadSlots`, `Cudd::ReadKeys`, `Cudd::ReadDead`, `Cudd::ReadMinDead`, `Cudd::ReadReorderings`, `Cudd::ReadMaxReorderings`, `Cudd::SetMaxReorderings`, `Cudd::ReadReorderingTime`, `Cudd::ReadGarbageCollections`, `Cudd::ReadGarbageCollectionTime`, `Cudd::ReadSiftMaxVar`, `Cudd::SetSiftMaxVar`, `Cudd::ReadSiftMaxSwap`, `Cudd::SetSiftMaxSwap`, `Cudd::ReadMaxGrowth`, `Cudd::SetMaxGrowth`, `Cudd::ReadTree`, `Cudd::SetTree`, `Cudd::FreeTree`, `Cudd::ReadZddTree`, `Cudd::SetZddTree`, `Cudd::FreeZddTree`, `Cudd::ReadPerm`, `Cudd::ReadPermZdd`, `Cudd::ReadInvPerm`, `Cudd::ReadInvPermZdd`, `Cudd::ReadEpsilon`, `Cudd::SetEpsilon`, `Cudd::ReadGroupcheck`, `Cudd::SetGroupcheck`, `Cudd::GarbageCollectionEnabled`, `Cudd::EnableGarbageCollection`, `Cudd::DisableGarbageCollection`, `Cudd::DeadAreCounted`, `Cudd::TurnOnCountDead`, `Cudd::TurnOffCountDead`, `Cudd::ReadRecomb`, `Cudd::SetRecomb`, `Cudd::ReadSymmviolation`, `Cudd::SetSymmviolation`, `Cudd::ReadArcviolation`, `Cudd::SetArcviolation`, `Cudd::ReadPopulationSize`, `Cudd::SetPopulationSize`, `Cudd::ReadNumberXovers`, `Cudd::SetNumberXovers`, `Cudd::ReadOrderRandomization`, `Cudd::SetOrderRandomization`, `Cudd::ReadMemoryInUse`, `Cudd::ReadPeakNodeCount`, `Cudd::ReadNodeCount`, `Cudd::zddReadNodeCount`, `Cudd::IsInHook`, `Cudd::ReorderingReporting`, `Cudd::ReadErrorCode`, `Cudd::ClearErrorCode`, `Cudd::InstallOutOfMemoryHandler`, `Cudd::ReadStdout`, `Cudd::SetStdout`, `Cudd::ReadStderr`, `Cudd::SetStderr`, `Cudd::ReadNextReordering`, `Cudd::SetNextReordering`, `Cudd::ReadSwapSteps`, `Cudd::ReadMaxLive`, `Cudd::SetMaxLive`, `Cudd::ReadMaxMemory`, `Cudd::SetMaxMemory`, `Cudd::bddBindVar`, `Cudd::bddUnbindVar`, `Cudd::bddVarIsBound`, `Cudd::ApaNumberOfDigits`, `Cudd::NewApaNumber`, `Cudd::ApaCopy`, `Cudd::ApaAdd`, `Cudd::ApaSubtract`, `Cudd::ApaShortDivision`, `Cudd::ApaShiftRight`, `Cudd::ApaSetToLiteral`, `Cudd::ApaPowerOfTwo`, `ABDD::ApaCountMinterm`, `BDD::VarIsDependent`, `BDD::VarAreSymmetric`, `ABDD::IsCube`, `BDD::IsVarEssential`, `Cudd::MakeTreeNode`, `Cudd::ReadLinear`, `BDD::MinHammingDist`, `Cudd::SymmProfile`, `Cudd::Prime`, `BDD::EstimateCofactorSimple`, `ABDD::CountLeaves`, `Cudd::PrintVersion`, `Cudd::AverageDistance`, `Cudd::Random`, `Cudd::Srandom`, `Cudd::MakeZddTreeNode`, `Cudd::zddPrintSubtable`, `Cudd::zddSymmProfile`, `Cudd::OrderString`, `DD::operator bool`
- L1 (92): `DD::DD(const Cudd &, DdNode *)`, `ABDD::ABDD()`, `ABDD::ABDD(Capsule *, DdNode *)`, `ABDD::ABDD(const ABDD &)`, `ABDD::operator==`, `ABDD::operator!=`, `ABDD::print`, `ABDD::summary`, `BDD::operator<=`, `BDD::operator>=`, `BDD::operator<`, `BDD::operator>`, `operator<<`, `ADD::operator<=`, `ADD::operator>=`, `ADD::operator<`, `ADD::operator>`, `ZDD::ZDD(Capsule *, DdNode *)`, `ZDD::ZDD()`, `ZDD::ZDD(const ZDD &)`, `ZDD::operator==`, `ZDD::operator!=`, `ZDD::operator<=`, `ZDD::operator>=`, `ZDD::operator<`, `ZDD::operator>`, `Cudd::Cudd(unsigned int, unsigned int, unsigned int, unsigned int, unsigned long, PFC)`, `Cudd::info`, `Cudd::zddVarsFromBddVars`, `Cudd::SetBackground`, `Cudd::AddHook`, `Cudd::RemoveHook`, `Cudd::EnableReorderingReporting`, `Cudd::DisableReorderingReporting`, `ADD::Leq`, `Cudd::ApaPrintHex`, `Cudd::ApaPrintDecimal`, `Cudd::ApaStringDecimal`, `Cudd::ApaPrintExponential`, `ABDD::ApaPrintMinterm`, `ABDD::ApaPrintMintermExp`, `ABDD::EpdPrintMinterm`, `ABDD::LdblCountMinterm`, `BDD::Correlation`, `BDD::CorrelationWeights`, `BDD::Leq`, `Cudd::DebugCheck`, `Cudd::CheckKeys`, `ABDD::PrintTwoLiteralClauses`, `Cudd::DumpBlif`, `Cudd::DumpDot(const std::vector<BDD> &, const char *const *, const char *const *, FILE *)`, `Cudd::DumpDot(const std::vector<ADD> &, const char *const *, const char *const *, FILE *)`, `Cudd::DumpDaVinci(const std::vector<BDD> &, const char *const *, const char *const *, FILE *)`, `Cudd::DumpDaVinci(const std::vector<ADD> &, const char *const *, const char *const *, FILE *)`, `Cudd::DumpDDcal`, `Cudd::DumpFactoredForm`, `BDD::PrintFactoredForm`, `BDD::FactoredFormString`, `Cudd::PrintLinear`, `Cudd::ReduceHeap`, `Cudd::ShuffleHeap`, `ABDD::ShortestLength`, `ABDD::EquivDC`, `BDD::LeqUnless`, `ADD::EqualSupNorm`, `ABDD::CofMinterm`, `Cudd::Reserve`, `ABDD::PrintMinterm`, `BDD::PrintCover()`, `BDD::PrintCover(const BDD &)`, `BDD::EstimateCofactor`, `Cudd::SharingSize(DD *, int)`, `Cudd::SharingSize(const std::vector<BDD> &)`, `ABDD::CountMinterm`, `ABDD::CountPath`, `ABDD::SupportSize`, `ABDD::SupportIndices`, `Cudd::SupportIndices(const std::vector<BDD> &)`, `Cudd::SupportIndices(const std::vector<ADD> &)`, `Cudd::nodeCount`, `Cudd::VectorSupportSize(const std::vector<BDD> &)`, `Cudd::VectorSupportSize(const std::vector<ADD> &)`, `BDD::PickOneCube`, `ABDD::Density`, `ZDD::Count`, `ZDD::CountDouble`, `ZDD::CountMinterm`, `Cudd::zddReduceHeap`, `Cudd::zddShuffleHeap`, `ZDD::PrintMinterm`, `ZDD::PrintCover`, `Cudd::DumpDot(const std::vector<ZDD> &, const char *const *, const char *const *, FILE *)`
- L2 (36): `ABDD::ABDD(const Cudd &, DdNode *)`, `BDD::BDD()`, `BDD::BDD(Capsule *, DdNode *)`, `BDD::BDD(const BDD &)`, `ADD::ADD()`, `ADD::ADD(Capsule *, DdNode *)`, `ADD::ADD(const ADD &)`, `ZDD::operator=`, `ZDD::operator*`, `ZDD::operator*=`, `ZDD::operator&`, `ZDD::operator&=`, `ZDD::operator+`, `ZDD::operator+=`, `ZDD::operator|`, `ZDD::operator|=`, `ZDD::operator-`, `ZDD::operator-=`, `Cudd::zddVar`, `Cudd::zddOne`, `Cudd::zddZero`, `ZDD::Product`, `ZDD::UnateProduct`, `ZDD::WeakDiv`, `ZDD::Divide`, `ZDD::WeakDivF`, `ZDD::DivideF`, `BDD::PortToZdd`, `ZDD::Ite`, `ZDD::Union`, `ZDD::Intersect`, `ZDD::Diff`, `ZDD::DiffConst`, `ZDD::Subset1`, `ZDD::Subset0`, `ZDD::Change`
- L3 (179): `BDD::BDD(const Cudd &, DdNode *)`, `BDD::operator=`, `BDD::operator!`, `BDD::operator~`, `BDD::operator*`, `BDD::operator*=`, `BDD::operator&`, `BDD::operator&=`, `BDD::operator+`, `BDD::operator+=`, `BDD::operator|`, `BDD::operator|=`, `BDD::operator^`, `BDD::operator^=`, `BDD::operator-`, `BDD::operator-=`, `ADD::ADD(const Cudd &, DdNode *)`, `ADD::operator=`, `ADD::operator-()`, `ADD::operator*`, `ADD::operator*=`, `ADD::operator+`, `ADD::operator+=`, `ADD::operator-(const ADD &)`, `ADD::operator-=`, `ADD::operator~`, `ADD::operator&`, `ADD::operator&=`, `ADD::operator|`, `ADD::operator|=`, `Cudd::bddVar()`, `Cudd::bddVar(int)`, `Cudd::bddOne`, `Cudd::bddZero`, `Cudd::addVar()`, `Cudd::addVar(int)`, `Cudd::addOne`, `Cudd::addZero`, `Cudd::constant`, `Cudd::plusInfinity`, `Cudd::minusInfinity`, `Cudd::addNewVarAtLevel`, `Cudd::bddNewVarAtLevel`, `Cudd::background`, `Cudd::ReadVars`, `ADD::ExistAbstract`, `ADD::UnivAbstract`, `ADD::OrAbstract`, `ADD::Plus`, `ADD::Times`, `ADD::Threshold`, `ADD::SetNZ`, `ADD::Divide`, `ADD::Minus`, `ADD::Minimum`, `ADD::Maximum`, `ADD::OneZeroMaximum`, `ADD::Diff`, `ADD::Agreement`, `ADD::Or`, `ADD::Nand`, `ADD::Nor`, `ADD::Xor`, `ADD::Xnor`, `ADD::Log`, `ADD::FindMax`, `ADD::FindMin`, `ADD::IthBit`, `ADD::ScalarInverse`, `ADD::Ite`, `ADD::IteConstant`, `ADD::EvalConst`, `ADD::Cmpl`, `ADD::Negate`, `ADD::RoundOff`, `Cudd::Walsh`, `Cudd::addResidue`, `BDD::AndAbstract`, `BDD::UnderApprox`, `BDD::OverApprox`, `BDD::RemapUnderApprox`, `BDD::RemapOverApprox`, `BDD::BiasedUnderApprox`, `BDD::BiasedOverApprox`, `BDD::ExistAbstract`, `BDD::XorExistAbstract`, `BDD::UnivAbstract`, `BDD::BooleanDiff`, `BDD::Ite`, `BDD::IteConstant`, `BDD::Intersect`, `BDD::And`, `BDD::Or`, `BDD::Nand`, `BDD::Nor`, `BDD::Xor`, `BDD::Xnor`, `ADD::BddThreshold`, `ADD::BddStrictThreshold`, `ADD::BddInterval`, `ADD::BddIthBit`, `BDD::Add`, `ADD::BddPattern`, `BDD::Transfer`, `BDD::ClippingAnd`, `BDD::ClippingAndAbstract`, `ADD::Cofactor`, `BDD::Cofactor`, `BDD::Compose`, `ADD::Compose`, `ADD::Permute`, `ADD::SwapVariables`, `BDD::Permute`, `BDD::SwapVariables`, `BDD::AdjPermuteX`, `ADD::VectorCompose`, `ADD::NonSimCompose`, `BDD::VectorCompose`, `ABDD::FindEssential`, `BDD::Constrain`, `BDD::Restrict`, `BDD::NPAnd`, `ADD::Constrain`, `BDD::ConstrainDecomp`, `ADD::Restrict`, `BDD::CharToVect`, `BDD::LICompaction`, `BDD::Squeeze`, `BDD::Interpolate`, `BDD::Minimize`, `BDD::SubsetCompress`, `BDD::SupersetCompress`, `Cudd::Harwell`, `BDD::LiteralSetIntersection`, `ADD::MatrixMultiply`, `ADD::TimesPlus`, `ADD::Triangle`, `BDD::PrioritySelect`, `Cudd::Xgty`, `Cudd::Xeqy(std::vector<BDD>, std::vector<BDD>)`, `Cudd::Xeqy(std::vector<ADD>, std::vector<ADD>)`, `Cudd::Dxygtdxz`, `Cudd::Dxygtdyz`, `Cudd::Inequality`, `Cudd::Disequality`, `Cudd::Interval`, `BDD::CProjection`, `Cudd::Hamming`, `Cudd::Read(FILE *, std::vector<ADD> &, std::vector<ADD> &, std::vector<ADD> &, std::vector<ADD> &, int *, int *, int, int, int, int)`, `Cudd::Read(FILE *, std::vector<BDD> &, std::vector<BDD> &, int *, int *, int, int, int, int)`, `ADD::Eval`, `BDD::Eval`, `ABDD::ShortestPath`, `ABDD::LargestCube`, `BDD::Decreasing`, `BDD::Increasing`, `BDD::MakePrime`, `BDD::MaximallyExpand`, `BDD::LargestPrimeUnate`, `BDD::SolveEqn`, `BDD::VerifySol`, `BDD::SplitSet`, `BDD::SubsetHeavyBranch`, `BDD::SupersetHeavyBranch`, `BDD::SubsetShortPaths`, `BDD::SupersetShortPaths`, `ABDD::Support`, `Cudd::VectorSupport(const std::vector<BDD> &)`, `Cudd::VectorSupport(const std::vector<ADD> &)`, `BDD::PickOneMinterm`, `Cudd::bddComputeCube`, `Cudd::computeCube(const std::vector<BDD> &)`, `Cudd::addComputeCube`, `Cudd::computeCube(const std::vector<ADD> &)`, `Cudd::IndicesToCube`, `BDD::zddIsop`, `BDD::Isop`, `ZDD::PortToBdd`, `ZDD::Support`
- L4 (9): `BDD::ApproxConjDecomp`, `BDD::ApproxDisjDecomp`, `BDD::IterConjDecomp`, `BDD::IterDisjDecomp`, `BDD::GenConjDecomp`, `BDD::GenDisjDecomp`, `BDD::VarConjDecomp`, `BDD::VarDisjDecomp`, `ABDD::ClassifySupport`

</details>

<details><summary><b>G7-apps</b>: 177 functions, 8 layers</summary>

- L0 (87): `usage`, `open_file`, `testWalsh`, `testIterators`, `testXor`, `testHamming`, `testSupport`, `testBdd`, `testAdd`, `testZdd`, `testApa`, `testCount`, `testLdbl`, `timeoutHandler`, `ManagerQuit`, `A2B`, `B2A`, `HeaderWrite`, `Help`, `SetLoadMatchmode`, `CompleteInfoStruct`, `ReadInt`, `ReadString`, `usage`, `open_file`, `printHeader`, `Bnet_FreeNetwork`, `{Bnet_BuildNodeBDD,buildExorBDD,buildMuxBDD}`, `Bnet_bddArrayDump`, `Bnet_PrintOrder`, `readString`, `readList`, `printList`, `bnetGenerateNewNames`, `bnetFindVectorSupport`, `bnetLevelDFS`, `bnetLevelCompare`, `stFree`, `mainInit`, `readLine`, `open_file`, `reorder`, `freeOption`, `ntrReadTree`, `Ntr_initState`, `Ntr_getStateCube`, `makecube`, `ntrCountDFS`, `ntrPreimage`, `ntrChooseFrom`, `ntrUpdateReached`, `ntrSignatureCompare`, `ntrSignatureCompare2`, `ntrPartCompare`, `ntrAllocMatrix`, `ntrFreeMatrix`, `ntrPermuteParts`, `ntrIncreaseRef`, `ntrDecreaseRef`, `Ntr_TestTwoLiteralClauses`, `ntrTestCharToVect`, `ntrCompress2`, `ntrNodeIsBuffer`, `Ntr_InitHeap`, `Ntr_FreeHeap`, `Ntr_HeapCount`, `Ntr_HeapForeach`, `Ntr_TestHeap`, `ntrHeapify`, `trellis`, `rhombus`, `hourglass`, `trellisPush`, `rhombusPush`, `hourglassPush`, `ntrBellman`, `ntrWarshall`, `ntrSquare`, `reorderZdd`, `testString`, `testUintPtr`, `testInt`, `mys_cmp`, `mys_hash`, `mys_accm`, `array_cmp`, `array_hash`
- L1 (57): `main`, `testTimeout`, `ManagerInit`, `OneCreate`, `BddZeroCreate`, `LeafCreate`, `BddCreate`, `HeaderLoadBdd`, `HeaderLoadCnf`, `OrderNamesLoad`, `IntArrayLoad`, `BddLoad`, `BddArrayLoad`, `AddLoad`, `AddArrayLoad`, `BddLoadCnf`, `BddArrayLoadCnf`, `Operation`, `BddStore`, `BddArrayStore`, `AddStore`, `AddArrayStore`, `BddStoreCnf`, `BddArrayStoreCnf`, `DynamicReordering`, `main`, `Bnet_PrintNetwork`, `Bnet_ReadOrder`, `bnetBlifWriteReencode`, `bnetSetLevel`, `bnetOrderRoots`, `bnetDfsOrder`, `checkMinterms`, `ntrReadOptionsFile`, `startCudd`, `Ntr_buildTR`, `Ntr_freeTR`, `Ntr_TransitiveClosure`, `ntrInitializeCount`, `ntrLatchDependencies`, `Ntr_VerifyEquivalence`, `ntrTestMinimizationAux`, `ntrTestDensityAux`, `ntrTestDecompAux`, `ntrTestCofEstAux`, `ntrTestClippingAux`, `ntrTestEquivAndContainAux`, `ntrTestClosestCubeAux`, `Ntr_HeapExtractMin`, `Ntr_HeapClone`, `ntrHeapResize`, `propagate_maximal_flow`, `maximal_push`, `Ntr_testZDD`, `Ntr_testISOP`, `testStruct`, `testArg`
- L2 (20): `main`, `main`, `Bnet_ReadNetwork`, `Bnet_DfsVariableOrder`, `bnetDumpReencodingLogic`, `ntrReadOptions`, `Ntr_cloneTR`, `Ntr_ClosureTrav`, `Ntr_TestMinimization`, `Ntr_TestDensity`, `Ntr_TestDecomp`, `Ntr_TestCofactorEstimate`, `Ntr_TestClipping`, `Ntr_TestEquivAndContain`, `Ntr_TestClosestCube`, `Ntr_TestCharToVect`, `Ntr_HeapInsert`, `maximal_pull`, `Ntr_ShortestPaths`, `main`
- L3 (4): `Bnet_bddDump`, `Ntr_buildDDs`, `ntrUpdateQuantificationSchedule`, `Ntr_maximum01Flow`
- L4 (2): `Ntr_maxflow`, `ntrEliminateDependencies`
- L5 (1): `ntrImage`
- L6 (3): `Ntr_Trav`, `Ntr_SCC`, `Ntr_Envelope`
- L7 (1): `main`

</details>

### Functions with order-, address- or state-dependent behaviour

- **fnptr_tag** (6): `cuddCacheInsert2`, `cuddCacheInsert1`, `cuddCacheLookup2`, `cuddCacheLookup1`, `cuddCacheLookup2Zdd`, `cuddCacheLookup1Zdd`
- **ptr_arith** (1): `Cudd_AverageDistance`
- **ptr_cmp** (32): `Cudd_addPlus`, `Cudd_addTimes`, `Cudd_addMinimum`, `Cudd_addMaximum`, `Cudd_addOr`, `Cudd_addNand`, `Cudd_addNor`, `Cudd_addXor`, `Cudd_addXnor`, `cuddBddAndAbstractRecur`, `cuddBddXorExistAbstractRecur`, `bddCorrelationAux`, `bddCorrelationWeightsAux`, `Cudd_bddLeq`, `cuddBddIntersectRecur`, `cuddBddAndRecur`, `cuddBddXorRecur`, `bddVarToCanonical`, `cuddBddClippingAndRecur`, `cuddBddClipAndAbsRecur`, `cuddLinearInPlace`, `addMMRecur`, `addTriangleRecur`, `cuddSwapInPlace`, `Cudd_EquivDC`, `Cudd_bddLeqUnless`, `cuddUniqueInter`, `cuddShrinkSubtable`, `cuddUniqueLookup`, `RestoreInUniqueRecurAdd`, `RestoreInUniqueRecurBdd`, `RestoreInUniqueRecurCnf`
- **ptr_cmp_other[char]** (2): `util_qsort`[ptr_cmp_other[char]], `qst`[ptr_cmp_other[char]]
- **ptr_diff** (1): `qst`[ptr_diff[char]]
- **ptr_hash** (60): `CorrelHash`, `cuddCacheInsert2`, `cuddCacheInsert1`, `cuddCacheLookup2`, `cuddCacheLookup1`, `cuddCacheLookup2Zdd`, `cuddCacheLookup1Zdd`, `cuddCacheResize`, `Cudd_DebugCheck`, `Cudd_DumpDot`, `Cudd_DumpDaVinci`, `Cudd_DumpDDcal`, `MarkCacheHash`, `array_hash`, `cuddHashTableInsert1`, `cuddHashTableLookup1`, `cuddHashTableGenericInsert`, `cuddHashTableGenericLookup`, `cuddHashTableInsert2`, `cuddHashTableLookup2`, `cuddHashTableInsert3`, `cuddHashTableLookup3`, `ddLCHash`, `cuddHashTableResize`, `hashLookup`, `hashInsert`, `hashDelete`, `hashResize`, `cuddLinearInPlace`, `cuddSwapInPlace`, `cuddUniqueInter`, `cuddUniqueInterZdd`, `cuddRehash`, `cuddShrinkSubtable`, `ddRehashZdd`, `cuddUniqueLookup`, `cuddZddLinearInPlace`, `cuddZddSwapInPlace`, `zddReorderPostprocess`, `Cudd_zddDumpDot`, `DddmpReadNodeIndexAdd`, `RemoveFromUniqueRecurAdd`, `RestoreInUniqueRecurAdd`, `DddmpReadNodeIndexBdd`, `RemoveFromUniqueRecurBdd`, `RestoreInUniqueRecurBdd`, `DddmpReadNodeIndexCnf`, `RemoveFromUniqueRecurCnf`, `RestoreInUniqueRecurCnf`, `st_lookup`, `st_lookup_int`, `st_insert`, `st_add_direct`, `st_find_or_add`, `st_find`, `st_delete`, `st_delete_int`, `st_numhash`, `st_ptrhash`, `rehash`
- **ptr_print** (27): `UAmarkNodes`, `RAmarkNodes`, `BAmarkNodes`, `Cudd_DebugCheck`, `cuddHeapProfile`, `cuddPrintNode`, `debugFindParent`, `Cudd_DumpBlifBody`, `Cudd_DumpDot`, `Cudd_DumpDDcal`, `ddDoDumpBlif`, `ddDoDumpDaVinci`, `ddDoDumpDDcal`, `Cudd_PrintLinear`, `Cudd_EqualSupNorm`, `dp2`, `Cudd_zddPrintSubtable`, `Cudd_zddDumpDot`, `zp2`, `DddmpPrintBddAndNextRecur`, `DddmpCuddDdArrayStorePrefixBody`, `DddmpCuddDdArrayStorePrefixStep`, `DddmpCuddDdArrayStoreBlifBody`, `DddmpCuddDdArrayStoreBlifStep`, `DddmpCuddDdArrayStoreSmvBody`, `DddmpCuddDdArrayStoreSmvStep`, `Mtr_PrintTree`
- **ptr_pun** (17): `Cudd_StdPreReordHook`, `Cudd_StdPostReordHook`, `cuddCacheInsert`, `cuddCacheLookup`, `cuddCacheLookupZdd`, `cuddConstantLookup`, `Cudd_DumpDot`, `Cudd_DumpDaVinci`, `Cudd_DumpDDcal`, `array_compare`, `Cudd_SupportIndices`, `Cudd_VectorSupportIndices`, `ddClearVars`, `Cudd_zddDumpDot`, `st_lookup_int`, `st_delete_int`, `st_gen_int`
- **ptr_tag_bits** (23): `cuddInitCache`, `cuddCacheInsert`, `cuddCacheLookup`, `cuddCacheLookupZdd`, `cuddConstantLookup`, `cuddCacheResize`, `BuildConjuncts`, `cuddConjunctsAux`, `ddDoDumpDaVinci`, `ddDoDumpDDcal`, `cuddBddLICMarkEdges`, `cuddDynamicAllocNode`, `cuddAllocNode`, `cuddGarbageCollect`, `DddmpVisitedAdd`, `DddmpSetVisitedAdd`, `DddmpClearVisitedAdd`, `DddmpVisitedBdd`, `DddmpSetVisitedBdd`, `DddmpClearVisitedBdd`, `DddmpVisitedCnf`, `DddmpSetVisitedCnf`, `DddmpClearVisitedCnf`
- **qsort** (13): `ddGroupSifting`, `cuddLinearAndSifting`, `cuddSifting`, `cuddSymmSifting`, `cuddSymmSiftingConv`, `Cudd_SupportIndices`, `Cudd_VectorSupportIndices`, `zddGroupSifting`, `cuddZddLinearSifting`, `cuddZddSifting`, `cuddZddSymmSifting`, `cuddZddSymmSiftingConv`, `DddmpCuddDdArrayLoad`
- **random** (14): `Cudd::Random`, `Cudd::Srandom`, `cuddAnnealing`, `random_generator`, `cuddConjunctsAux`, `rand_int`, `roulette`, `Cudd_ReduceHeap`, `cuddSwapping`, `Cudd_bddPickOneCube`, `Cudd_bddPickOneMinterm`, `Cudd_bddPickArbitraryMinterms`, `Cudd_Random`, `cuddZddSwapping`
- **st_iter** (25): `Cudd_ApaCountMinterm`, `Cudd_bddCorrelation`, `Cudd_bddCorrelationWeights`, `cuddBddTransfer`, `Cudd_DebugCheck`, `cuddConjunctsAux`, `Cudd_FindTwoLiteralClauses`, `Cudd_DumpDot`, `Cudd_DumpDaVinci`, `Cudd_DumpDDcal`, `cuddBddLICompaction`, `Cudd_ShortestPath`, `Cudd_LargestCube`, `Cudd_ShortestLength`, `Cudd_CofMinterm`, `Cudd_SplitSet`, `cuddSubsetHeavyBranch`, `cuddSubsetShortPaths`, `Cudd_CountPath`, `Cudd_EpdCountMinterm`, `Cudd_LdblCountMinterm`, `Cudd_CountPathsToNonZero`, `Cudd_zddCount`, `Cudd_zddCountDouble`, `Cudd_zddDumpDot`
- **st_ptr_table** (34): `Cudd_ApaCountMinterm`, `cuddBddTransfer`, `Cudd_DebugCheck`, `cuddConjunctsAux`, `Cudd_FindTwoLiteralClauses`, `Cudd_DumpBlifBody`, `Cudd_DumpDot`, `Cudd_DumpDaVinci`, `Cudd_DumpDDcal`, `cuddBddLICompaction`, `Cudd_ShortestPath`, `Cudd_LargestCube`, `Cudd_ShortestLength`, `Cudd_bddLargestPrimeUnate`, `Cudd_CofMinterm`, `Cudd_SplitSet`, `cuddSubsetHeavyBranch`, `SubsetCountMinterm`, `cuddSubsetShortPaths`, `CreatePathTable`, `Cudd_EstimateCofactor`, `Cudd_CountPath`, `Cudd_EpdCountMinterm`, `Cudd_LdblCountMinterm`, `Cudd_CountPathsToNonZero`, `cuddP`, `Cudd_zddCount`, `Cudd_zddCountDouble`, `Cudd_zddDagSize`, `Cudd_zddDumpDot`, `cuddZddP`, `DddmpCuddDdArrayStorePrefixBody`, `DddmpCuddDdArrayStoreBlifBody`, `DddmpCuddDdArrayStoreSmvBody`
- **time** (79): `DD::checkReturnValue(const void *)`, `DD::checkReturnValue(int, int)`, `Cudd::checkReturnValue(const void *)`, `Cudd::checkReturnValue(const int)`, `Cudd::ReadElapsedTime`, `Cudd_ReadElapsedTime`, `Cudd_ResetStartTime`, `Cudd_UpdateTimeLimit`, `Cudd_StdPostReordHook`, `cuddAddExistAbstractRecur`, `cuddAddUnivAbstractRecur`, `cuddAddOrAbstractRecur`, `cuddAddApplyRecur`, `cuddAddMonadicApplyRecur`, `Cudd_addFindMax`, `Cudd_addFindMin`, `addDoIthBit`, `cuddAddScalarInverseRecur`, `cuddAddIteRecur`, `cuddAddCmplRecur`, `cuddAddNegateRecur`, `cuddAddRoundOffRecur`, `cuddBddAndAbstractRecur`, `cuddBddExistAbstractRecur`, `cuddBddXorExistAbstractRecur`, `cuddBddIteRecur`, `cuddBddIntersectRecur`, `cuddBddAndRecur`, `cuddBddXorRecur`, `cuddAddBddDoPattern`, `addBddDoThreshold`, `addBddDoStrictThreshold`, `addBddDoInterval`, `addBddDoIthBit`, `ddBddToAddRecur`, `cuddBddClippingAndRecur`, `cuddBddClipAndAbsRecur`, `cuddCofactorRecur`, `cuddBddComposeRecur`, `cuddAddComposeRecur`, `cuddBddVarMapRecur`, `cuddAddNonSimComposeRecur`, `ddFindEssentialRecur`, `cuddBddConstrainRecur`, `cuddBddRestrictRecur`, `cuddBddNPAndRecur`, `cuddAddConstrainRecur`, `cuddAddRestrictRecur`, `cuddBddCharToVect`, `cuddBddSqueeze`, `cuddBddInterpolate`, `ddGroupSifting`, `cuddBddLiteralSetIntersectionRecur`, `addMMRecur`, `addTriangleRecur`, `cuddAddOuterSumRecur`, `cuddCProjectionRecur`, `cuddBddClosestCube`, `Cudd_ReduceHeap`, `cuddSifting`, `Cudd_Decreasing`, `ddBddMaximallyExpand`, `cuddSymmSifting`, `cuddSymmSiftingConv`, `cuddAllocNode`, `cuddInitTable`, `cuddGarbageCollect`, `cuddUniqueInter`, `cuddUniqueInterZdd`, `cuddUniqueConst`, `zddGroupSifting`, `cuddZddLinearSifting`, `Cudd_zddReduceHeap`, `cuddZddSifting`, `cuddZddSymmSifting`, `cuddZddSymmSiftingConv`, `util_print_cpu_stats`, `util_cpu_time`, `util_cpu_ctime`

### Global and static variables (library only)

| variable | defined in | static | const | used by |
|---|---|---|---|---|
| `util_print_time::s` | util/prtime.c:76 | yes | no | `util_print_time` |
| `MMoutOfMemory` | util/safe_mem.c:79 | no | no | `Cudd_Init`, `Cudd_InstallOutOfMemoryHandler`, `MMalloc`, `MMrealloc`, `cuddAllocNode`, `cuddCacheResize`, `cuddDynamicAllocNode`, `cuddHashTableAlloc`, `cuddHashTableResize`, `cuddLocalCacheResize`, `cuddRehash`, `cuddShrinkSubtable`, `cuddSwapInPlace`, `ddRehashZdd`, `hashResize`, `zddReorderPostprocess` |

### Extraction notes

- Non-static library functions with no prototype in any header (kind=internal, header empty): 1: `operator<<` (cplusplus/cuddObj.cc)
- clang errors during parsing: 0
<!-- END GENERATED -->
