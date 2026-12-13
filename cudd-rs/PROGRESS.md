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
| P0-support | st/, mtr/, epd/, util/ (cpu time, strings), cuddApa | verified (see notes) | Branch `trans-v2-support`. Ported: st.c (all functions), mtrBasic.c + mtrGroup.c (all), epd.c (all but EpdAlloc/EpdFree), util/ (see "P0-support API"), cuddApa.c (all). Gates: zero warnings, `cargo test --workspace` green (~6 s), no `unsafe` in `cudd`; ported testst.c (5/5 ok) and testmtr.c (matches `mtr/test.out` under the `test_mtr.test` filter); `support-difftest` vs libcudd.a all green (numbers in Log). Not verifiable against C: `util_cpu_time`/`util_cpu_ctime`/`util_print_cpu_stats`/`getSoftDataLimit` read `/proc` (format checked, values are machine state). `Cudd_ApaCountMinterm`/`PrintMinterm`/`PrintMintermExp`/`PrintDensity` are verified through `ApaDdView` over the C DAG; the `DdManager` impl of `ApaDdView` is pending (P0-core). |
| G1-bdd | cuddBddAbs, cuddAndAbs, cuddCof, cuddCompose, cuddGenCof, cuddSat, cuddLiteral, cuddEssent, cuddClip, cuddPriority, cuddSign, cuddSolve, cuddBddCorr, cuddUtil (rest) | todo | |
| G2-reorder | cuddReorder, cuddWindow, cuddSymmetry, cuddGroup, cuddLinear, cuddAnneal, cuddGenetic, cuddExact, cuddLevelQ, cuddInteract | todo | |
| G3-add | cuddAddAbs, cuddAddApply, cuddAddFind, cuddAddInv, cuddAddIte, cuddAddNeg, cuddAddWalsh, cuddMatMult, cuddHarwell, cuddBridge | todo | |
| G4-zdd | cuddZddCount, cuddZddFuncs, cuddZddGroup, cuddZddIsop, cuddZddLin, cuddZddMisc, cuddZddPort, cuddZddReord, cuddZddSetop, cuddZddSymm, cuddZddUtil | todo | |
| G5-approx | cuddApprox, cuddSubsetHB, cuddSubsetSP, cuddDecomp, cuddSplit, cuddLCache, cuddExport, cuddRead | todo | |
| G6-dddmp | dddmp/* | todo | |
| G7-apps | testcudd.c, testextra.c → tests; nanotrav → `nanotrav/` reproducing `*.out` | wip | Branch `trans-v2-nanotrav`. nanotrav **ported** (all of main.c, bnet.c, ntr.c, ntrHeap.c, ntrBddTest.c, ntrZddTest.c, ntrShort.c, ntrMflow.c; ucbqsort.c is `cudd::util::util_qsort`). Package functions the port lacks are called under their DESIGN §4 names through the stand-in trait `nanotrav/src/pending.rs` (prints `nanotrav: unimplemented feature: Cudd_xxx (not ported yet)` and returns C's failure value; functions without a failure value exit 2). Remove each stand-in when the owning WP lands. Stage 1 (options, BLIF reader, printing): 486/486 runs identical to the C binary. Golden tests: 1/13 (table below). testcudd.c/testextra.c: todo. |

## nanotrav golden tests

Run with `python3 -I cudd-rs/nanotrav/golden.py` (needs `cargo build --release -p nanotrav`):
`-p 1 ARGS NAME.blif`, the sed filter of `test_ntrv.test.in` on both sides, then `diff -b`.
The same runner passes 13/13 on the C binary. "First blocker" is the first missing function
nanotrav hits (it stops there); the other functions the run needs are listed after it.

| Test | Arguments | Status | First blocker / also needed |
|------|-----------|--------|-----------------------------|
| C17 | `-cover` | fail (output differs from line 5) | G4: `Cudd_zddVarsFromBddVars`; then zddPortFromBdd/ToBdd, zddPrintDebug, zddIsop, zddFirstPath/NextPath, zddCoverPathToString, zddPrintCover, zddIte/Intersect/Diff/Union. BDD build and order printing already match. |
| C880 | `-ordering dfs -autodyn -automethod sifting -reordering sifting -drop` | fail (line 3) | G2: sifting in `Cudd_ReduceHeap` (core stub returns without reordering) |
| s27 | `-ordering hw -reordering annealing -trav` | fail (exit 2) | G1: `Cudd_bddAndAbstract`; then SetVarMap/bddVarMap, bddExistAbstract; G2 annealing |
| s27b | `-ordering dfs -reordering win4 -verify s27.blif` | **pass** | (win4 does not change the s27 order in C either, so the reordering stub is not visible) |
| s27c | `-trav -image depend -depend` | fail (exit 2) | G1: `Cudd_SetVarMap`; then bddVarMap, bddAndAbstract, bddExistAbstract, bddVarIsDependent; see design issue on `ntrPartCompare` |
| mult32a | `-autodyn -reordering sifting -trav` | fail (timeout) | G2: sifting. Without reordering the BDDs blow up (131M nodes after 300 s) |
| s382 | `-trav -image part -autodyn -automethod sifting -drop -scc -shortpaths bellman` | fail (exit 2) | G1: `Cudd_SetVarMap`; then bddAndAbstract, bddSwapVariables, G2 sifting, G3 BddToAdd/addIte/addXeqy/addTriangle/addSwapVariables/addApply(addMinimum, addDiff) |
| s641 | `-trav -autodyn -automethod group -drop -clauses -density -decomp -zdd` | fail (exit 2) | G1: `Cudd_bddAndAbstract`; then G2 group sifting, G1 PrintTwoLiteralClauses, G5 approx/subset/decomposition functions, ApaPrintMinterm (`ApaDdView` for DdManager), G4 ZDD |
| closest | `-reordering genetic -drop -closest` | fail (exit 2) | G1: `Cudd_bddClosestCube`; then bddPickOneMinterm, MinHammingDist; G2 genetic |
| adj49 | `-ordering dfs -reordering cogroup -drop -char2vect -cofest` | fail (exit 2) | G1: `Cudd_bddCharToVect`; then bddVectorCompose, Cofactor, EstimateCofactorSimple; G2 cogroup |
| ham01 | `-reordering linear` | fail (line 6) | G2: linear sifting |
| miniFirst | `-second miniSecond.blif` | fail (exit 2) | G1: `Cudd_bddLICompaction`; then bddMinimize, bddRestrict, bddConstrain, bddSqueeze, bddNPAnd (bddMinimize also needs G5 RemapOverApprox) |
| rcn25 | `-envelope` | fail (exit 2) | G1: `Cudd_bddAndAbstract`; then SetVarMap/bddVarMap, bddExistAbstract |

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

All of these only change behaviour where C crashes, leaks or has undefined behaviour.

- st: `st_delete` on tables with a non-zero `reorder_flag` unlinks through a stale pointer in C
  after the move-to-front (corrupts the chain unless the entry was first); Rust unlinks correctly.
  CUDD never creates such tables.
- mtr: `Mtr_FindGroup` dereferences NULL when the range lies after the last child; Rust returns
  `None`. `Mtr_ReadGroups` leaks the partial tree on an unknown flag letter; Rust frees it.
  `Mtr_PrintTree` prints handle numbers where C prints addresses (the C test filters addresses).
  `Mtr_PrintTree`/`Mtr_PrintGroups` take a writer instead of writing to `stdout`.
- epd: `EpdGetString` and `EpdGetExponentDecimal` dereference NULL when `%e` has no `e`
  (decimal mantissa NaN/inf: unrecognised NaNs, or binary exponents near -1074 where
  `pow(10, -324)` underflows); Rust returns the `%e` text / 0.
- apa: `Cudd_ApaPrintExponential` with `precision <= 0` may read `decimal[-1]`; Rust treats it as
  even. `Cudd_ApaCountMinterm` hands out shared or fresh arrays and frees by reference count; Rust
  returns owned copies (same values, same caching rule).
- util: `util_cpu_time`, `util_cpu_ctime`, `util_print_cpu_stats`, `getSoftDataLimit` read
  `/proc` instead of calling `times`/`getrusage`/`getrlimit` (no libc in safe Rust); CLK_TCK is
  taken as 100 (Linux USER_HZ). Without `/proc`, CPU time falls back to a monotonic clock.
- Hooks (`DD_HFP`) are plain `fn` pointers, not closures: `Cudd_RemoveHook`/`Cudd_IsInHook` identify hooks by function identity. The `void *` argument is a `usize`.
- `ddReportRefMess` prints the C message and then panics (C calls `abort()`).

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

## Design issues

- st iteration order for tables keyed by `DdNode` follows `st_ptrhash` of the key bits, which in C
  are heap addresses. Outputs that iterate such tables (`st_init_gen` in cuddExport.c DumpDot/
  DumpDaVinci/DumpFactoredForm visited tables, cuddZddUtil.c, cuddBridge.c, cuddEssent.c,
  cuddSubsetHB.c, cuddDecomp.c) cannot reproduce C's order; they will be deterministic but
  different. Where golden outputs are affected, compare modulo order (C's own tests already filter
  addresses).

- nanotrav `ntrPartCompare` (ntr.c, `-image depend` / quantification schedule) sorts parts by
  `DdNode *` address (`util_qsort` on pointers). The port compares `DdNode` handles, which follow
  allocation order but not C's heap addresses, so the clustering order (and the `s27c` output) may
  differ once the needed G1 functions exist. Same for the `st` iteration-order issue above.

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
- 2026-12-13: P0-core API skeleton (compiling, smoke test green) committed on `trans-v2-core`; see `cudd/CORE_API.md`.
- 2026-12-13 (G7, branch `trans-v2-nanotrav`): merged trans-v2-support and trans-v2-core (to
  254595a). nanotrav ported in full (crate `cudd-rs/nanotrav`, `#![forbid(unsafe_code)]`, zero
  warnings). Stage 1 harness (scratch, not committed): C binary vs Rust on every .blif at -p 2/3
  with -nobuild, the -second pair, 32 edge cases, 400 random BLIF mutations, option errors and -f
  option files: 486/486 identical stdout/stderr/exit status. Golden runner `nanotrav/golden.py`:
  C 13/13, Rust 1/13 (s27b); blockers per test in the table above. 83 package functions are
  stand-ins in `nanotrav/src/pending.rs` (G1, G2 linear/symmetry, G3, G4, G5, G6, mtr trees in the
  manager, `ApaDdView` for DdManager).
