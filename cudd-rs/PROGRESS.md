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
| P0-core | cuddInt.h, cudd.h types, cuddInit, cuddTable, cuddRef, cuddCache, cuddCheck, cuddAPI (manager/vars/ref/read/set), cuddBddIte, cuddUtil (core subset), cuddLCache | wip | API skeleton committed (`cudd/CORE_API.md`); all listed files ported except local caches; verification in progress |
| P0-test | oracle helpers, `assert_invariants`, `difftest` crate + FFI + random-op generator | todo | with P0-core |
| P0-support | st/, mtr/, epd/, util/ (cpu time, strings), cuddApa | todo | |
| G1-bdd | cuddBddAbs, cuddAndAbs, cuddCof, cuddCompose, cuddGenCof, cuddSat, cuddLiteral, cuddEssent, cuddClip, cuddPriority, cuddSign, cuddSolve, cuddBddCorr, cuddUtil (rest) | todo | |
| G1a | cuddBddAbs, cuddAndAbs, cuddCof, cuddCompose, cuddGenCof | verified (BDD part + addConstrain); ADD part blocked | 57/73 api_map functions (54 ported + 3 `MarkCache*` replaced by a `HashMap` key). Blocked on G3 (`cuddAddIteRecur`, `cuddAddApplyRecur`, `cuddAddExistAbstractRecur`): `Cudd_addCompose`, `cuddAddComposeRecur`, `Cudd_addPermute`, `cuddAddPermuteRecur`, `Cudd_addSwapVariables`, `Cudd_addVectorCompose`, `cuddAddVectorComposeRecur`, `Cudd_addGeneralVectorCompose`, `cuddAddGeneralVectorComposeRecur`, `Cudd_addNonSimCompose`, `cuddAddNonSimComposeRecur`; on G3 + cuddLiteral (`Cudd_bddLiteralSetIntersection`): `Cudd_addRestrict`, `cuddAddRestrictRecur`; on G5: `Cudd_bddMinimize` (`Cudd_RemapOverApprox`), `Cudd_SubsetCompress` (`Cudd_SubsetShortPaths`, `Cudd_RemapUnderApprox`), `Cudd_SupersetCompress`. Tests: `cudd/tests/oracle_g1a.rs`, `gen_cof::tests`, `difftest/src/ops_g1a.rs`, `difftest/tests/lockstep_g1a.rs` |
| G2-reorder | cuddReorder, cuddWindow, cuddSymmetry, cuddGroup, cuddLinear, cuddAnneal, cuddGenetic, cuddExact, cuddLevelQ, cuddInteract | todo | |
| G3-add | cuddAddAbs, cuddAddApply, cuddAddFind, cuddAddInv, cuddAddIte, cuddAddNeg, cuddAddWalsh, cuddMatMult, cuddHarwell, cuddBridge | todo | |
| G4-zdd | cuddZddCount, cuddZddFuncs, cuddZddGroup, cuddZddIsop, cuddZddLin, cuddZddMisc, cuddZddPort, cuddZddReord, cuddZddSetop, cuddZddSymm, cuddZddUtil | todo | |
| G5-approx | cuddApprox, cuddSubsetHB, cuddSubsetSP, cuddDecomp, cuddSplit, cuddLCache, cuddExport, cuddRead | todo | |
| G6-dddmp | dddmp/* | todo | |
| G7-apps | testcudd.c, testextra.c → tests; nanotrav → `nanotrav/` reproducing `*.out` | todo | |

## Deviations from C (with reasons)

- Hooks (`DD_HFP`) are plain `fn` pointers, not closures: `Cudd_RemoveHook`/`Cudd_IsInHook` identify hooks by function identity. The `void *` argument is a `usize`.
- `ddReportRefMess` prints the C message and then panics (C calls `abort()`).

- G1a `cuddBddSqueeze`: the two "c-remap" branches call `cuddRef` on the result of a recursive
  call without a NULL check (C would crash on NULL); the port returns NULL there instead.
- G1a `Cudd_bddLICompaction`: the two `st_table`s keyed by pointers and the mark cache
  (`MarkCacheKey` with `MarkCacheHash`/`MarkCacheCompare`/`MarkCacheCleanUp`) are `HashMap`s. C never
  enumerates them (only to free keys), so behaviour is identical.
- G1a `Cudd_bddConstrainDecomp`/`Cudd_bddCharToVect` return `Vec<DdNode>` (C: malloc'ed array).

## Design issues

(none yet)

## Log

- 2026-12-13: branch, DESIGN.md, PROGRESS.md created. C reference built in `.temp/cinstall`.
- 2026-12-13: P0-core API skeleton (compiling, smoke test green) committed on `trans-v2-core`; see `cudd/CORE_API.md`.
- 2026-12-13 G1a (trans-v2-g1a): cuddBddAbs.c (10/10), cuddAndAbs.c (3/3), cuddCof.c (7/7), cuddCompose.c
  (13/24, ADD part blocked on G3), cuddGenCof.c (20/28 + 3 replaced; addRestrict blocked on G3/cuddLiteral,
  Minimize/Subset/SupersetCompress on G5). No core-fix needed; `CacheOp` got 12 variants. Oracle
  (`oracle_g1a`, 10 tests, 2 s debug): all 65536 pairs of 3-var functions in 3 variable orders checked for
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
