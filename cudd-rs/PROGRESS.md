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

## Work packages

| WP | C files | Status | Owner / notes |
|----|---------|--------|---------------|
| P0-core | cuddInt.h, cudd.h types, cuddInit, cuddTable, cuddRef, cuddCache, cuddCheck, cuddAPI (manager/vars/ref/read/set), cuddBddIte, cuddUtil (core subset), cuddLCache | ported (awaiting integrator) | branch `trans-v2-core` (trans-v2 incl. P0-support merged in); conventions and dated API changes in `cudd/CORE_API.md`. coverage.py: P0-core 256/256. Stubs left to G2/G4 (see Deviations). Integrates support: `StKeyBits for DdNode`, `ApaDdView for DdManager` + `apa_*` wrappers, printing via `util::cfmt`, `util_qsort`, group trees in an `MtrArena` |
| P0-test | oracle helpers, `assert_invariants`, `difftest` crate + FFI + random-op generator | ported (awaiting integrator) | `cudd/tests/common`, `cudd/tests/oracle_bdd_ite.rs`, `difftest/` (lib + `difftest` binary + `tests/lockstep.rs`; ops incl. EstimateCofactor, APA printing, group trees). testcudd.c left to G7 (needs ADD/ZDD/export functions) |
| P0-support | st/, mtr/, epd/, util/ (cpu time, strings), cuddApa | verified (see notes) | Branch `trans-v2-support`. Ported: st.c (all functions), mtrBasic.c + mtrGroup.c (all), epd.c (all but EpdAlloc/EpdFree), util/ (see "P0-support API"), cuddApa.c (all). Gates: zero warnings, `cargo test --workspace` green (~6 s), no `unsafe` in `cudd`; ported testst.c (5/5 ok) and testmtr.c (matches `mtr/test.out` under the `test_mtr.test` filter); `support-difftest` vs libcudd.a all green with committed seeds and with salts 1/2/3/77 at scale 10 (numbers in Log; re-run instructions under "Re-running the differential tests"). Not verifiable against C: `util_cpu_time`/`util_cpu_ctime`/`util_print_cpu_stats`/`getSoftDataLimit` read `/proc` (format checked, values are machine state). `Cudd_ApaCountMinterm`/`PrintMinterm`/`PrintMintermExp`/`PrintDensity` are verified through `ApaDdView` over the C DAG; the `DdManager` impl of `ApaDdView` is pending (P0-core). |
| G1-bdd | cuddBddAbs, cuddAndAbs, cuddCof, cuddCompose, cuddGenCof, cuddSat, cuddLiteral, cuddEssent, cuddClip, cuddPriority, cuddSign, cuddSolve, cuddBddCorr, cuddUtil (rest) | todo | |
| G2-reorder | cuddReorder, cuddWindow, cuddSymmetry, cuddGroup, cuddLinear, cuddAnneal, cuddGenetic, cuddExact, cuddLevelQ, cuddInteract | todo | |
| G3-add | cuddAddAbs, cuddAddApply, cuddAddFind, cuddAddInv, cuddAddIte, cuddAddNeg, cuddAddWalsh, cuddMatMult, cuddHarwell, cuddBridge | todo | |
| G4-zdd | cuddZddCount, cuddZddFuncs, cuddZddGroup, cuddZddIsop, cuddZddLin, cuddZddMisc, cuddZddPort, cuddZddReord, cuddZddSetop, cuddZddSymm, cuddZddUtil | todo | |
| G5-approx | cuddApprox, cuddSubsetHB, cuddSubsetSP, cuddDecomp, cuddSplit, cuddLCache, cuddExport, cuddRead | todo | |
| G6-dddmp | dddmp/* | ported (awaiting integrator) | Branch `trans-v2-g6`, module `cudd::dddmp`. api_map: 111/111 functions ported (all 13 C files), plus the macros `Dddmp_Warning`/`Dddmp_CheckAndReturn`/`Dddmp_CheckAndGotoLabel`; not ported: `Dddmp_Assert` (only under `DDDMP_DEBUG`), `DDDMP_ALLOC`/`DDDMP_FREE` (Vec). Gates: zero warnings; testdddmp.c ported (`cudd/tests/dddmp_testdddmp.rs`, scripts test1-7: all diff checks pass, transcripts equal to the C program, every written file byte-identical to C, DebugCheck/CheckKeys verdicts equal to C); `cudd/tests/oracle_g6.rs` (11 tests); `difftest/src/ops_g6.rs` + `difftest/tests/dddmp_g6.rs` against libcudd.a. Depends on two **temporary shims** (see Design issues): `Cudd_addIte` (G3) and `Cudd_bddExistAbstract` (G1). |
| G7-apps | testcudd.c, testextra.c → tests; nanotrav → `nanotrav/` reproducing `*.out` | todo | |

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

### G6-dddmp

Faithfully replicated C bugs (each one is visible in the tests and identical on both sides):
- Storing an ADD unlinks its constants from the constant table for numbering and relinks them
  with `next` cut (`DddmpUnnumberAddNodes` sets `next = NULL`), so constant-table chains lose
  their tails and later DebugCheck/CheckKeys report errors. Loading an ADD (e.g. `exp/1.add`)
  already leaves a wrong dead count in a subtable ("difference=1"), in C and in Rust.
- A binary load never references the constant one but dereferences it at the end: each binary
  load lowers its reference count by one (after a few loads in one manager C frees the constant
  one and crashes; the difftest compensates with a `Cudd_Ref` on both sides).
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

## Design issues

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
- G6: the reference files `src_c/dddmp/exp/*.bdd` are ignored by the root `.gitignore` (`*.bdd`);
  they were added with `git add -f` on `trans-v2-g6` (the scripted tests need them).
- st iteration order for tables keyed by `DdNode` follows `st_ptrhash` of the key bits, which in C
  are heap addresses. Outputs that iterate such tables (`st_init_gen` in cuddExport.c DumpDot/
  DumpDaVinci/DumpFactoredForm visited tables, cuddZddUtil.c, cuddBridge.c, cuddEssent.c,
  cuddSubsetHB.c, cuddDecomp.c) cannot reproduce C's order; they will be deterministic but
  different. Where golden outputs are affected, compare modulo order (C's own tests already filter
  addresses).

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
