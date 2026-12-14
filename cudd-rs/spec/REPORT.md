# Executable spec of CUDD 3.0: coverage, C and Rust conformance, comparison of methods

Date: 2026-12-13. Branch `trans-v2-spec`, first written against `trans-v2` at 5aafec5 (core, BDD ops,
ADD, reordering). Updated on `trans-v2-spec2` (a7d40ed): Rust adapters for every category, including
approximation, `Cudd_addRestrict` (G1a-r) and ZDD (G4a). ZDD reordering (G4b) is not merged yet.
(The spec agent wrote this; the manager committed it because subagents can't write report files.)
Updated on `trans-v2-spec3` (2026-12-14): four new categories (reordering/order, manager and limits,
dddmp, printing/dumping), run on C and on Rust, and one port bug found and fixed (`Cudd_DumpBlif`, §3.3 item 5).
Then a fifth category, `extra` (§4.10), for the documented functions that were still not exercised.

## 1. What this is

- **`spec/`** (crate `spec`, with no dependency on any CUDD implementation) models:
  - Boolean functions as truth tables (`Tt`, n <= 12);
  - ADDs as `AddFn`, a `Vec<f64>` over the minterms;
  - ZDDs as families of sets (`Family`).
- It has one item per CUDD operation:
  - a **function** where the documentation determines the result;
  - a **relation** `*_ok(inputs, result)` where the documentation only constrains it.
- Every item quotes the C doc comment it formalises (`src_c/cudd/<file>.c:<line>`).
- **`spec/AMBIGUITIES.md`** has 170 entries (G 3, B 23, U 28, A 27, Z 26, P 15, O 11, D 7, I 10, M 9, X 11). Each covers a place where the docs are vague, contradictory or silent. It says what the spec chose and whether the C code resolved the question. 27 entries are at least partly open.
- **`spec-vs-c/`** checks implementations against the spec on seeded random inputs plus edge cases.
  - The interface is `DdImpl` plus one `*Ops` trait per category.
  - `CImpl` implements it through FFI to `.temp/cinstall/lib/libcudd.a`. This is the only `unsafe` code.
  - `RustImpl` implements it for the port (the `cudd` crate) in `src/rimpl*.rs`.
  - Both use the same checks and the same seeds.

Run:

```
cargo run --release -p spec-vs-c --bin conformance [bdd bdd_util add zdd approx order mgr dddmp io extra] [--c-only|--rust-only]
cargo test --release -p spec-vs-c                               # per-category C tests + rust_port
cargo test --release --no-fail-fast -p spec-vs-c -- --ignored   # strict deviation tests (all fail)
SPEC_SEED=7 SPEC_CASES=300 ...                                  # also SPEC_NMAX, SPEC_NMAX_SLOW
```

The default config is seed 2026 with 40 cases per variable count, n = 0..8. Expensive operations use n = 0..6, and the `*Limit/uint_max` checks use 12 variables. The whole default run (C and Rust, all categories) takes 4.2 s in release. Seed 7 with 300 cases per n takes 25 s.

## 2. Spec coverage

| module | C files | spec items quoting a C doc | of which relations | distinct `Cudd_*` names |
|---|---|---:|---:|---:|
| `bdd` | cuddBddIte, cuddBddAbs, cuddAndAbs, cuddCof, cuddCompose, cuddLiteral, cuddEssent, cuddBddCorr, cuddPriority, cuddSolve, cuddAPI (vars), cuddBridge (transfer) | 57 | 11 | 58 |
| `bdd_util` | cuddUtil, cuddSat, cuddSign, cuddApa, cuddGenCof (constrain, restrict, NPAnd, LICompaction, decompositions, squeeze, interpolate, minimize), cuddSplit | 51 | 20 | 57 |
| `add` | cuddAddAbs, cuddAddApply, cuddAddFind, cuddAddInv, cuddAddIte, cuddAddNeg, cuddAddWalsh, cuddMatMult, cuddBridge, cuddCompose (ADD), cuddGenCof (ADD) | 66 | 4 | 55 |
| `zdd` | cuddZddFuncs, cuddZddSetop, cuddZddIsop, cuddZddCount, cuddZddMisc, cuddZddPort, cuddZddUtil | 33 | 5 | 35 |
| `approx` | cuddApprox, cuddSubsetHB, cuddSubsetSP, cuddClip, cuddDecomp | 26 | 20 | 23 |
| `order` | cuddReorder, cuddAPI (order, groups, autodyn, realign), cuddZddReord, cuddGroup, cuddZddGroup, cuddLinear, cuddSymmetry, cuddWindow, cuddAnneal, cuddGenetic, cuddExact | 18 | 4 | 20 |
| `mgr` | cuddAPI (parameters, limits, hooks, error codes, variable flags and binding), cuddBddIte (AndLimit) | 13 | 2 | 46 |
| `io` | cuddUtil (Print*), cuddExport (Dump*, FactoredFormString), cuddZddUtil, cuddEssent (two-literal clauses) | 23 | 6 | 18 |
| `dddmp` | dddmpStoreBdd, dddmpLoad, dddmpStoreCnf, dddmpLoadCnf, dddmpUtil (header) | 11 | 1 | 6 |
| `extra` | cuddRead, cuddHarwell, cuddExport (DaVinci), cuddZddUtil (PrintCover), cuddAPI (reordering reports, PrintGroupedOrder), mtrGroup, dddmpStoreMisc, dddmpConvert, dddmpLoadCnf | 22 | 5 | 28 |
| **total** | | **320** | **78** | **330** |

Priority (a) is the `bdd` and `bdd_util` rows: BDD core, abstraction, compose, cofactor, generalized cofactors, counting and support. It is complete for the assigned functions.

The last column counts `Cudd_*`/`Dddmp_*` names quoted in the module; the total counts distinct names (102 are new on `trans-v2-spec3`). The five new modules have 87 items:
- `order`: permutations under `Cudd_ShuffleHeap`/`Cudd_ReduceHeap` for every method (BDD and ZDD), function preservation, group trees, realignment, automatic reordering, reordering counters and limits;
- `mgr`: parameter set/read round trips, `*Limit` and `maxLive`, hooks, the termination callback and time limit, error codes, variable flags and binding;
- `io`: printers and dumpers, read back by parsers in the spec (minterm/cover listings, PrintDebug, factored forms, DDcal, BLIF, dot);
- `dddmp`: store-then-load identity in text and binary mode, header fields, the variable-matching modes, CNF store and load;
- `extra`:
  - the matrix readers `Cudd_addRead`, `Cudd_bddRead` and `Cudd_addHarwell`;
  - `Cudd_DumpDaVinci`, read back through a term parser;
  - `Cudd_zddPrintCover`;
  - the reordering reports (`Cudd_Enable/DisableReorderingReporting`, `Cudd_ReorderingReporting`, `Cudd_StdPre/PostReordHook` with BDD and ZDD reordering) and `Cudd_PrintGroupedOrder`;
  - the dddmp prefix, BLIF and SMV stores (single and array);
  - `Dddmp_Text2Bin`/`Bin2Text`;
  - `Dddmp_cuddBddArrayLoadCnf`;
  - `Dddmp_cuddHeaderLoadCnf`.

Not specified:
- `Cudd_PrintLinear`, `Cudd_zddPrintSubtable`, `Cudd_PrintVersion` (statistics and version printers without a documented content);
- `Cudd_LdblCountMinterm` (`long double` has no Rust FFI type);
- `Dddmp_cuddBddDisplayBinary`, `Cudd_Read/Set/FreeZddTree`, `Cudd_RegisterOutOfMemoryCallback`, `Cudd_OutOfMem[Silent]`.

## 3. Conformance results

### 3.1 Totals (default config)

| category | C: names / cases / failing | Rust: names / cases / failing |
|---|---|---|
| bdd | 79 / 23 072 / 7 | 79 / 23 072 / 7 |
| bdd_util | 51 / 18 223 / 8 | 51 / 18 223 / 7 |
| add | 74 / 25 268 / 9 | 74 / 25 268 / 9 |
| zdd | 34 / 12 355 / 3 | 34 / 12 355 / 1 |
| approx | 35 / 13 097 / 8 (4 of them "informative") | 35 / 13 097 / 8 (same 4 informative) |
| order | 80 / 18 566 / 9 | 80 / 18 566 / 9 |
| mgr | 16 / 1 394 / 3 | 16 / 1 394 / 3 |
| dddmp | 26 / 5 576 / 5 | 26 / 5 576 / 5 |
| io | 16 / 5 904 / 2 | 16 / 5 904 / 2 (4 before the `Cudd_DumpBlif` fix) |
| extra | 23 / 4 542 / 4 | 23 / 4 542 / 4 |
| sum of the rows | 434 / 127 997 / 58 | 434 / 127 997 / 55 |
| **total (distinct names)** | **432 / 127 997 / 58** | **432 / 127 997 / 55** |

- **Names** are recorded spec items, including edge-case sub-items such as `inequality/N=0` or `add_round_off@second_n`.
- **How the total is formed:** the counts come from one run of `conformance` (all categories) on `origin/trans-v2` at 5ca2355. Its `TOTAL` line merges the categories' statistics by name.
  - Two names are recorded in two categories:
    - `bdd_and_limit`: in `bdd` the `*Limit` relation, and in `mgr` the limit-enforcement check;
    - `zdd_dag_size`: in `bdd` the ZDD size after BDD→ZDD transfer, and in `zdd` the `Cudd_zddDagSize` item.
  - So the rows sum to 434 names, but the total has 432 distinct names. The cases add up exactly, and each of the two names fails in only one of its categories, so the failing counts add up too.
  - Correction (`trans-v2-spec4`):
    - The `zdd` row used to read 32 / 11 715. It left out two names that contain spaces: `zdd_dag_size (C semantics: internal nodes)` (360 cases) and `zdd_isop (undocumented: prime cubes)` (280 cases). The per-category counts had been taken by splitting the side-by-side table on whitespace. That is the 2-name / 640-case gap between the rows and the total, here and in the pre-`trans-v2-spec3` table (rows 271 / 91 375 vs. total 272 / 92 015 = 271 + 2 − 1 duplicate / + 640).
    - The old Rust total of 56 was a stale sum. Its `zdd` row said 1 when Rust failed 2 names (`zdd_dag_size` and `zdd_vars_from_bdd_vars`). Since G4b, `zdd_vars_from_bdd_vars` passes (§3.3 item 4), so Rust now fails 55 names and C 58.
- **Rust now runs every name** (since a7d40ed). C fails 58 names and Rust 55: see §3.2. The only differences are the three C defects the port fixes (`cof_minterm`, `zdd_divide`, `zdd_divide_f`). The 23 failing names of the five new categories are the same on both sides.
- **Crash-only items** run in a child process on both sides: `zdd_group_tree@symm_sift_conv` (order), `dddmp_load_cnf@constant` (dddmp) and `dddmp_array_load_cnf@multi` (extra).
- `dddmp_convert` (6 cases) is the harness's per-n invariant row of the conversion check. The conversions themselves are recorded as `dddmp_text2bin` and `dddmp_bin2text`.
- **Informative names:** `approx/informative:*` names measure properties the docs do not promise. They never count as deviations.
- **Larger run:** seed 7 with 300 cases per n covers the first five categories with 680 389 cases on each side; C fails 37 names and Rust fails 35. The differences were exactly the four items of §3.3 (measured before G4b closed item 4; not re-run on `trans-v2-spec4`). The five new categories and the `rust_port` gate also pass at seed 7 (default case counts).

### 3.2 C and Rust side by side (every failing name; default config, pass/fail)

| spec item | C | Rust | verdict |
|---|---:|---:|---|
| inequality/N=0 | 31/132 | 31/132 | both: C bug, kept by the port |
| bdd_{and,or,xnor,ite,exist_abstract,and_abstract}_limit/uint_max | 10/38 | 10/38 | both: C bug, kept |
| cof_minterm | 246/123 | 369/0 | **C only: C bug fixed in the port** |
| bdd_np_and | 327/33 | 327/33 | both: C vs doc |
| subset_with_mask_vars | 309/60 | 309/60 | both: C bug |
| bdd_char_to_vect | 252/117 | 252/117 | both: C vs doc |
| bdd_constrain_decomp | 303/66 | 303/66 | both: C vs doc (f = 0) |
| bdd_largest_prime_unate | 246/41 | 246/41 | both: C vs doc (f = 0) |
| epd_count_minterm | 315/45 | 315/45 | both: C bug (f = 0) |
| foreach_prime_irredundant | 273/7 | 273/7 | both: doc contradiction (U-16) |
| add_non_sim_compose | 279/8 | 279/8 | both: C bug, kept |
| add_residue@tc | 29/113 | 29/113 | both: C bug, kept |
| add_matrix_multiply@reuse | 137/143 | 137/143 | both: C bug (cache key), kept |
| add_round_off@second_n | 46/314 | 46/314 | both: C bug (cache key), kept |
| equal_sup_norm@reuse | 333/10 | 333/10 | both: C bug (cache key), kept |
| count_minterm_add@constant_table | 359/2 | 359/2 | both: C bug (constant table), kept |
| equal_sup_norm@boundary | 0/12 | 0/12 | both: C vs doc (`<` for `<=`) |
| add_eval_const@f_zero | 5/30 | 5/30 | both: C vs doc |
| add_new_var_at_level@beyond | 0/14 | 0/14 | both: C vs doc |
| zdd_dag_size | 9/360 | 9/360 | both: doc error ("duplicates Cudd_DagSize"; terminals not counted), kept |
| zdd_divide, zdd_divide_f | 284/3, 285/2 | 287/0, 287/0 | **C only: C bug (dead-node counters), fixed in the port** |
| zdd_vars_from_bdd_vars | 1040/0 | 1040/0 | **was Rust only: port gap** (800/240 before G4b), now passes (§3.3 item 4) |
| subset_short_paths, superset_short_paths | 341/28, 694/26 | 341/28, 694/26 | both: C bug (hardlimit not enforced), kept |
| subset_compress, superset_compress | 361/8, 351/9 | 361/8, 351/9 | both: inherited from ShortPaths (threshold 0) |
| approx informative rows (biased_under_approx, subset_heavy_branch, subset_short_paths ×3, bdd_clipping_and_abstract) | | | identical counts on both sides |
| reduce_heap@symm_return, zdd_reduce_heap@symm_return | 5/200, 0/200 | 5/200, 0/200 | both: C vs doc (returns 1, not 1 + number of symmetric variables) |
| zdd_reduce_heap@linear, @linear_converge | 51/21, 48/24 | 51/21, 48/24 | both: C bug (ZDD linear sifting changes the family), kept |
| zdd_group_tree@linear, @linear_converge | 49/11, 56/4 | 49/11, 56/4 | both: same C bug, kept |
| zdd_realign@shuffle_heap | 14/41 | 14/41 | both: ambiguity O-11 (realignment only in ReduceHeap) |
| max_reorderings_zdd | 0/67 | 0/67 | both: C vs doc (the limit is ignored by `Cudd_zddReduceHeap`) |
| autodyn@small_threshold | 19/22 | 19/22 | both: C bug (NULL with error code 0), kept |
| bdd_and_limit, max_live | 3/38, 3/38 | 3/38, 3/38 | both: C vs doc (limits checked only when the free list is empty; M-2) |
| bdd_var_is_bound | 8/320 | 8/320 | both: C vs doc (polarity; M-9) |
| dddmp_load@matchauxids_text, _binary | 166/30, 143/21 | 166/30, 143/21 | both: C bug (dddmpLoad.c:764-766), kept |
| dddmp_store_cnf@node | 235/52 | 235/52 | both: C bug (non-identity order), kept |
| dddmp_store_cnf@constant | 1/40 | 1/40 | both: C vs doc (`p cnf -1 0`, no clauses, for 0 and 1) |
| dddmp_load_cnf@mode0 | 5/200 | 5/200 | both: C vs doc (NULL roots) |
| dump_factored_form | 213/156 | 213/156 | both: C bug (`(` for `)`), kept |
| print_debug@zero | 9/360 | 9/360 | both: C vs doc (I-10) |
| dump_blif, dump_blif_body | 369/0, 369/0 | 369/0, 369/0 | **was Rust only: port bug** (275/94 and 269/100), fixed (§3.3 item 5) |
| zdd_print_cover | 201/45 | 201/45 | both: C bug (`@` for nodes with equal children), kept |
| print_grouped_order | 171/34 | 171/34 | both: C bug (missing `,`), kept |
| dddmp_store_smv@syntax | 0/360 | 0/360 | both: C vs doc (not valid SMV: no `;`; X-8) |
| dddmp_header_load_cnf | 73/132 | 73/132 | both: C bug (array CNF store writes a wrong `.nsuppvars`), kept |

Everything else passes for both implementations. `tests/rust_port.rs` turns this table into a regression gate. It fails if C and Rust ever fail different names, apart from the documented differences of §3.3. It also fails when a documented difference stops occurring, so the list cannot go stale. The unported list is empty. C's crashing ZDD checks (`zdd_diff_const_repeat`, where C segfaults; `zdd_vars_from_bdd_vars` with 0 BDD variables and m > 1, UB in C) run in-process for Rust and pass (328/0 and 80/0).

### 3.3 Rust port findings

Out of the 272 spec items of the first five categories, C and Rust differed on four. Three are C defects the port fixes (`cof_minterm`, `zdd_divide`, `zdd_divide_f`); one was a port gap (`zdd_vars_from_bdd_vars`), closed by G4b. A fifth difference (`bdd_is_var`) was a port bug, fixed after the spec found it.

1. **`Cudd_bddIsVar` on a complemented projection function (port divergence).**
   - `bdd_is_var(!x)` returns 1 in Rust. C returns 0, and the spec (B-21) requires 0.
   - The C code (cuddAPI.c:241) is `f != 0 && cuddT(f) == one && cuddE(f) == Cudd_Not(one)`, with no `Cudd_Regular`.
   - For a complemented pointer, C reads the node fields through an odd address. This is undefined behaviour, and the values it happens to see are not `one`.
   - The port's `cudd_t` ignores the complement bit, so it reads the real children of `x`.
   - The port follows the C source and the C binary follows the UB. Only the spec says which one is right.
   - Reproducer: n = 1, `f = Not(bddIthVar(0))`. It fails in 25 of 369 default cases.
   - **Fixed** in the port by corefix2 (67fdc4f): `bdd_is_var` returns 0 for complemented `f`. The gate now requires both sides to pass.
2. **`Cudd_CofMinterm` on a constant (C bug, fixed by the port).**
   - C reads `values[size-1]` of a 1-element array (cuddSign.c:126-135) and gets garbage.
   - Its pass count varies from run to run (244 or 245 of 369).
   - The port allocates `size + 1` entries and passes every case.
3. **`Cudd_zddDivide` / `Cudd_zddDivideF` dead-node counters (C bug, fixed by the port).**
   - `cuddZddGetCofactors2` leaves a fresh node unreferenced while it recurses. C then "reclaims" it, so `deadZ` drifts and C's own `Cudd_DebugCheck` fails (284/3 and 285/2). Results are unchanged.
   - The port keeps the reference counts consistent and passes 287/287. The spec confirms the C bug independently of the differential tests, and confirms that the port's fix is correct.
4. **`Cudd_zddVarsFromBddVars` when ZDD variables already exist (port gap).**
   - Reproducer: 1 BDD variable and 2 ZDD variables, then `zdd_vars_from_bdd_vars(1)`. C returns 1 with ZDD order [0, 1]. Rust returns 0 and sets `CUDD_INVALID_ARG`.
   - It fails 240 of 1040 default cases (every multiplicity 1–3 once ZDD variables exist).
   - Cause: the branch is a `TODO(G4b)` stub in `cudd/src/cudd/api_zdd.rs`. C builds a permutation and calls `Cudd_zddShuffleHeap` (cuddAPI.c:446-464), which comes with ZDD reordering (G4b). nanotrav's C17 and s641 golden tests fail on the same stub.
   - **Closed** by G4b, which wired `Cudd_zddShuffleHeap` into that branch. Rust now passes 1040/1040 and the gate requires both sides to pass (`tests/rust_port.rs`).

5. **`Cudd_DumpBlif` / `Cudd_DumpBlifBody` node names (port bug, fixed).**
   - C names a node `(ptruint) f / sizeof(DdNode)` in hex, a large heap-derived number. The port used its small arena index (`plain_id` in `cudd/src/cudd/export.rs`).
   - Without `inames`, inputs are named by their decimal index. A node could then get the name of an input: the constant node (arena index 1) was named `1`, like input 1, so the network read back computed another function.
   - Reproducer: n = 2, f = `Tt{n=2, 1011}`, no inames: the dump contains `.names 1` (the constant) and `.names 1 1 1 6`, and the network read back is `x0`. Rust failed 94 of 369 cases of `dump_blif` and 100 of `dump_blif_body`; C passes all.
   - **Fixed** by the `core-fix:` commit on `trans-v2-spec3`: the unmasked IDs are offset by `0x2aaa_aaaa_0000`, so every ID has the hex digit `a` in its high part (close to C's heap addresses) and can no longer be read as an input index or another small name. The ignored reproducer is now the regression test `rust_dump_blif_regression` (`tests/io.rs`), and the two documented differences are gone from the gate.
   - The other exporters were checked for the same collision. `Cudd_DumpDot`, `Cudd_zddDumpDot` and `Cudd_DumpDaVinci` print masked IDs as quoted `"0x..."` strings, `Cudd_DumpDDcal` as `n0x...`, dddmp as `node<hex>`, and `Cudd_PrintDebug` only prints IDs as information; none of them can collide with an input name. `Cudd_DumpFactoredForm` names no nodes.

There is no other difference in 92 015 Rust cases (680 389 with seed 7). The port reproduces every ADD defect of C case for case, including the cache-key bugs and the CountMinterm constant-table pollution. This is strong evidence that the port is faithful on these packages.

The approximation package matches C case for case, including the clipping functions whose results depend on cache contents, and the shared ShortPaths hardlimit bug.

`Cudd_addRestrict` passes on both sides (369/369; 2709/2709 at seed 7). Apart from item 4, the ZDD package matches C case for case, including ISOP and covers, the set operations, products and division, counting, conversion and path enumeration.

## 4. C deviations from the documentation, with reproducers

Every item below has an `#[ignore]`d strict test in `spec-vs-c/tests/<category>.rs`. There are 56 such tests (30 before `trans-v2-spec3`), and all of them fail when run with `--ignored`. Crash reproducers run in a child process. Standalone C reproducers for §4.6-4.10 are in `.temp/scratch-spec3/c/`.

### 4.1 BDD core (`tests/bdd.rs`)

- **D-B1: `Cudd_Inequality` with N = 0 is inverted (C bug).**
  - Doc: "Generates a BDD for the function x - y >= c" (cuddPriority.c:682-684). With no bits, both numbers are 0, so the result should be the constant `0 >= c`.
  - The code (cuddPriority.c:730-733) returns `c >= 0` instead.
  - `Cudd_Inequality(dd, 0, 1, NULL, NULL)` = 1 (expected 0).
  - `Cudd_Inequality(dd, 0, -2, NULL, NULL)` = 0 (expected 1).
  - `Cudd_Disequality` handles N = 0 correctly.
- **D-B2: `*Limit` with `limit` near `UINT_MAX` (C bug).**
  - Doc: "NULL if the intermediate result blows up or more new nodes than `limit` are required" (cuddBddIte.c:337-339 and siblings).
  - `maxLive = (keys - dead) + (keysZ - deadZ) + limit` wraps around in `unsigned int` (cuddBddIte.c:147, 356, 426, 593; cuddBddAbs.c:157; cuddAndAbs.c:150).
  - The call therefore fails with `CUDD_TOO_MANY_NODES` as soon as `cuddAllocNode` finds the free list empty (cuddTable.c:245).
  - Reproducer: 12 variables, random f and g of about 1500 nodes each. `Cudd_bddAndLimit(dd, f, g, UINT_MAX)` returns NULL in 19 of 20 calls, while `Cudd_bddAnd` succeeds. `limit = 2^30` never fails.
  - The intuitive "no limit" value is the one that fails.
- **Crash on an undocumented precondition (B-1).**
  - `Cudd_bddAndAbstract[Limit]` and `Cudd_SolveEqn` read `cube->index` through a complemented cube pointer.
  - `Cudd_bddAndAbstract(dd, x1 ^ x2, 1, Cudd_Not(x1))` segfaults.
  - The sibling abstractions return NULL with "Can only abstract positive cubes".
- **Undefined behaviour without a visible effect.**
  - `Cudd_bddClosestCube` with an empty argument converts `CUDD_CONST_INDEX + 1.0` to int (B-17).
  - `Cudd_bddIsVar` reads through complemented pointers (B-21, see 3.3).
- **Doc imprecision, not a bug (B-3).** The `limit` of the `*Limit` functions is only enforced at node-chunk granularity. With `limit = 0`, results that need hundreds of new nodes are still returned.

### 4.2 BDD utilities and generalized cofactors (`tests/bdd_util.rs`)

- **`Cudd_bddNPAnd`.**
  - Doc: "the variables that appear in the result also appear in f" (cuddGenCof.c:241-246).
  - C quantifies only the top variable of g, then continues with plain AND (cuddGenCof.c:1160). The result can therefore depend on variables that are not in f.
  - `NPAnd(f, f)` returns 1 instead of f (`if (f == g) return(one)`, cuddGenCof.c:1086-1088).
- **`Cudd_SubsetWithMaskVars` (C bug).**
  - The weight is computed for the i-th mask variable but looked up by variable index (cuddUtil.c:1719-1728 vs 3991).
  - A weight of 0 prefers THEN, but the doc says "if the weight is greater than 0.0, choose THEN" (cuddUtil.c:1673-1674).
- **`Cudd_bddCharToVect`.**
  - Doc: "Each BDD in the vector is not larger than the BDD of the given characteristic function" (cuddGenCof.c:461-470).
  - With n = 4 and f = 0x959A, one component has size 7, larger than f's 6.
  - With f = 1, the projection functions have size 2, larger than f's 1.
  - It returns NULL in a manager with 0 variables.
- **`Cudd_bddConstrainDecomp(0)`.** All components are 1, so their conjunction is 1 instead of f. cuddGenCof.c:1520 returns before any component is set.
- **`Cudd_bddLargestPrimeUnate(0)`.** It returns the constant 1, which is not an implicant of 0 (cuddSat.c:1674-1690).
- **`Cudd_EpdCountMinterm(0)` (C bug).** The count is `max - max`. `EpdNormalize` turns that 0.0 into `1.0 * 2^(e-1023)` (epd.c:745-816), so a tiny non-zero number comes back instead of 0.
- **`Cudd_CofMinterm` on constants (C bug).** Out-of-bounds read (cuddSign.c:126-135); see 3.3.
- **`Cudd_FirstPrime` vs `Cudd_ForeachPrime` (doc contradiction).**
  - cuddUtil.c:2089-2091 promises a "prime and irredundant cover".
  - cudd.h:403-404 says "prime, but not necessarily irredundant".
  - C's greedy cover is redundant in 7 of 280 cases. The prime-cover relation always holds.
- **Crash: `Cudd_SplitSet` with m above the minterm count of S.** It recurses until the stack overflows (U-15; child-process test).

### 4.3 ADD (`tests/add.rs`)

1. **`Cudd_addNonSimCompose` computes a wrong result (C bug).**
   - Reproducer: n = 2, f = `2 + x1`, `vector = [addConst(0), 0-1 ADD of (x0 ∨ x1)]`. The doc result is `2 + x1`; C returns 3.
   - Both cofactors of a substituted variable get the same key `∃x_v key` (cuddCompose.c:1494-1506).
   - The lookup `(f, key, cube)` (cuddCompose.c:1464) therefore lets the else branch reuse the then branch's result.
2. **`Cudd_addResidue` ignores `CUDD_RESIDUE_TC` (C bug).**
   - `Cudd_addResidue(dd, 1, 4, CUDD_RESIDUE_TC, 0)` at x0 = 1 should give `-1 mod 4 = 3`; C gives 1.
   - The adjustment runs after the last bit has already been used (cuddAddWalsh.c:235-239).
3. **`Cudd_addMatrixMultiply` leaves z out of its cache key (C bug).**
   - Reproducer: n = 2, A = `x0 XNOR x1`, B = 1.
   - `MatrixMultiply(A, B, {x0, x1})` gives 2. A following `MatrixMultiply(A, B, {x1})` also returns 2 (expected 1).
   - The key is `(A, B)` only (cuddMatMult.c:378-380).
4. **`Cudd_addRoundOff` leaves N out of its cache key (C bug).**
   - Reproducer: f = `x0 ? 2.0 : 0.123`.
   - `RoundOff(f, 0)` gives `x0 ? 2 : 1`. A following `RoundOff(f, 2)` returns the same (expected `x0 ? 2 : 0.13`).
   - Source: cuddAddNeg.c:238-239.
5. **`Cudd_EqualSupNorm` leaves the tolerance out of its cache key (C bug).**
   - Reproducer: f = `x0 ? 1.25 : 1.0`, g = 1.
   - Tolerance 0.5 gives 1. A following call with tolerance 0.1 also gives 1 (expected 0).
   - Only successes are cached, keyed on (f, g) (cuddSat.c:796-801).
6. **`Cudd_CountMinterm` corrupts the constant table (C bug).**
   - Reproducer: n = 8, f = the 0-1 ADD of `(x0 ∨ x1) ∧ g(x4..x7)` with |g| = 9. The count (108) is correct.
   - Afterwards, `Cudd_addConst(dd, 0.0)` returns a constant of value 6.4e-306 that is not `Cudd_ReadZero`.
   - Cause: CountMinterm sets epsilon to 0 (cuddUtil.c:604-607) and stores scaled counts as constants. Once epsilon is restored, `cuddUniqueConst(0.0)` accepts such a constant from the same bucket (cuddTable.c:1542-1558).
   - Constant canonicity is lost from then on.
7. **`Cudd_EqualSupNorm` uses `<` where the doc says "less than or equal" (C vs doc).** With f = 1, g = 1.5 and tolerance 0.5, the doc gives 1 and C gives 0 (cuddInt.h:893, cuddSat.c:780).
8. **`Cudd_addEvalConst(0, g constant)` (C vs doc).** The doc says the background value (0) is returned. C returns g (5 for g = 5), because it tests `f == DD_ONE || cuddIsConstant(g)` first (cuddAddIte.c:252-257).
9. **`Cudd_addNewVarAtLevel(level > size)` (C vs doc).**
   - On an empty manager, `Cudd_addNewVarAtLevel(dd, 1)` returns the variable with index 1 and also creates variable 0.
   - The doc says the new variable gets "index equal to the largest previous index plus 1" (cuddAPI.c:151).

### 4.4 ZDD (`tests/zdd.rs`, C only)

1. **`Cudd_zddDiffConst` poisons the computed table (C bug, crash).**
   - It inserts `DD_NON_CONSTANT` under the `cuddZddDiff` tag (cuddZddSetop.c:259).
   - The next lookup of the same pair dereferences `Cudd_Regular(1)`, which is NULL.
   - Reproducer: nz = 4, P = {{0}}, Q = {{1}}. A second `Cudd_zddDiffConst(P, Q)`, or `Cudd_zddDiff(P, Q)`, segfaults.
2. **`Cudd_zddVarsFromBddVars(dd, m > 1)` with 0 BDD variables (C UB, crash).** cuddAPI.c:474 reads `invpermZ[0]` of an empty array, and `addMultiplicityGroups` (cuddAPI.c:4751) uses it.
3. **`Cudd_zddDivide` and `Cudd_zddDivideF` corrupt the dead-node counters (C bug).**
   - `cuddZddGetCofactors2` (cuddZddFuncs.c:1437-1454) leaves `*f1` unreferenced while it computes `*f0`.
   - Reproducer: nz = 3, F = {{0},{0,1},{2},{1,2}}, G = {{1}}. The quotient {{0},{2}} is correct, but `Cudd_DebugCheck` then reports "Wrong number of dead found in ZDD unique table".
4. **`Cudd_zddDagSize` (doc error).** It is documented as duplicating `Cudd_DagSize`, but it does not count terminals (cuddZddMisc.c:226-231). {∅} gives 0 instead of 1, and {{0}} gives 1 instead of 3.
5. **`Cudd_zddIsop` and `Cudd_bddIsop` with L not below U** call `exit(1)` (Z-17).

### 4.5 Approximation (`tests/approx.rs`, C only)

1. **`Cudd_SubsetShortPaths` and `Cudd_SupersetShortPaths` do not enforce the hard limit (C bug).**
   - Doc: "If it is set to 1, the procedure ensures that result is never larger than the specified limit" (cuddSubsetSP.c:169-171, 221-223).
   - Reproducer: n = 2, f = `x0·x1`. `Cudd_SubsetShortPaths(dd, f, 2, 1, 1)` returns f, which has 2 internal nodes (more than 1), although 0 is a valid answer.
   - A larger case: n = 5, f = `10000001010010000001100000000101` (MSB = minterm 31), threshold 6, gives a subset with 9 internal nodes.
   - Cause: cuddSubsetSP.c:1524-1533 only stops adding nodes of maximal path length.
   - Standalone reproducers: `.temp/scratch-spec/approx-c/t2.c` and `t3.c`.
2. **`threshold = 0` makes ShortPaths and Compress fail.** They return NULL with `CUDD_INTERNAL_ERROR` ("All computations are bogus", cuddSubsetSP.c:384), although 0 is a valid answer.

### 4.6 Reordering (`tests/order.rs`)

C and Rust fail identically on every item; the port keeps the C behaviour.

1. **`Cudd_ReduceHeap` / `Cudd_zddReduceHeap` with `CUDD_REORDER_SYMM_SIFT[_CONV]` return 1 (C vs doc).**
   - Doc: "1 plus the number of symmetric variables" (cuddReorder.c:119-121).
   - `cuddTreeSifting` discards the count returned by `cuddSymmSifting`. It fails 200 of 205 BDD cases and all 200 ZDD cases.
2. **ZDD linear sifting changes the families (C bug).**
   - `Cudd_zddReduceHeap` accepts `CUDD_REORDER_LINEAR[_CONVERGE]`, which is not in its documented method list. `cuddZddLinearSifting` applies linear transformations, so the stored ZDDs no longer denote the same families.
   - Reproducer (`zlin.c`): {{x0, x1}} becomes {{x0}}. Fails 21/72 and 24/72 cases, and 11/60 and 4/60 under a ZDD group tree.
3. **`zdd_realign@shuffle_heap` (ambiguity O-11).** `Cudd_zddRealignEnable` says ZDDs are realigned "after the BDDs have been reordered", but only `Cudd_ReduceHeap` realigns (cuddReorder.c:245); `Cudd_ShuffleHeap` never does.
4. **Automatic ZDD reordering ignores `Cudd_SetMaxReorderings` (C vs doc).** The automatic ZDD trigger (cuddTable.c:1450) does not test `maxReorderings`. Fails all 67 cases.
5. **Automatic reordering with fewer than 10 live nodes (C bug).**
   - When the threshold is reached with fewer than 10 live nodes, `cuddUniqueInter[Zdd]` calls `Cudd_[zdd]ReduceHeap(..., 10)`. That returns 1 without reordering (cuddReorder.c:142), `reordered` stays 0, and the operation returns NULL with error code `CUDD_NO_ERROR` (cuddTable.c:1188-1200, 1449-1460).
   - Reproducer: `autodyn.c`. Fails 22 of 41 cases.
6. **Crash: `Cudd_zddReduceHeap(CUDD_REORDER_SYMM_SIFT_CONV)` under a ZDD group tree allocates without bound (C bug).**
   - Example: 5 ZDD variables, order [2,1,3,0,4], groups {4} and {3,0} fixed, {2,1} default. C ends with "CUDD: out of memory"; the port aborts the same way.
   - Reproducer: `zsym.c`. It runs in a child process with `ulimit -v`.

### 4.7 Manager and limits (`tests/mgr.rs`)

1. **`Cudd_bddAndLimit` and `Cudd_SetMaxLive` are not enforced (C vs doc, M-2).**
   - The limit (as `maxLive`) is only checked when the node free list is empty (`cuddAllocNode`, cuddTable.c:234-249).
   - `Cudd_bddAndLimit` with limit 21 returns a result that needed 75 new nodes, with `CUDD_NO_ERROR`. After `Cudd_SetMaxLive(245)`, 298 nodes are live after a call. Each fails 38 of 41 cases.
2. **`Cudd_bddVarIsBound` has the opposite polarity (C vs doc, M-9).**
   - Doc: "returns 1 if a variable is enabled for sifting" (cuddAPI.c:4283-4291). C returns the `bindVar` flag: 1 after `Cudd_bddBindVar`, 0 initially.
   - Reproducer: `bind.c`. Fails 320 of 328 cases.

### 4.8 dddmp (`tests/dddmp.rs`)

1. **`DDDMP_VAR_MATCHAUXIDS` matches only some variables (C bug).**
   - The inverse aux-id table is built only for reading-manager variables whose index occurs in the file's support (dddmpLoad.c:764-766, `invauxids[varmatchauxids[Hdr->ids[i]]]`).
   - A stored variable whose aux id belongs to another reading variable is "not found" and matched by ID. Fails 30 (text) and 21 (binary) cases.
2. **`Dddmp_cuddBddStoreCnf(DDDMP_CNF_MODE_NODE)` with a non-identity order writes wrong clauses (C bug).**
   - Reproducer: f = `!x0 & !x1` with order [1,0] gives the single clause `-3` (`cnfnor.c`, `SHUF=1`). Fails 52 of 287 cases.
3. **The CNF of a constant is `p cnf -1 0` with no clauses (C vs doc).** The constant 0 is stored as a satisfiable, empty CNF, and the header is not DIMACS.
4. **`Dddmp_cuddBddLoadCnf` mode 0 returns `DDDMP_SUCCESS` with `nRoots = 1` but a NULL root array (C vs doc, dddmpLoadCnf.c:79-85).**
5. **Crash: loading the CNF file stored for a constant.** C allocates a negative size ("CUDD: out of memory allocating 18446744073709551612 bytes") and exits; the port panics (`load_cnf.rs`). Reproducer: `cnfconst.c`, child-process test.

### 4.9 Printing and dumping (`tests/io.rs`)

1. **`Cudd_DumpFactoredForm` closes a parenthesised complemented ELSE factor with `(` (C bug).**
   - Example: `f0 = x0 * (x1 * x2) + !x0 * !(x1 * x2(`.
   - Source: cuddExport.c:1387. The string version, `Cudd_FactoredFormString` (cuddExport.c:1478), is right. Fails 156 of 369 cases.
2. **`Cudd_PrintDebug` of the zero DD prints `: is the zero DD` (C vs doc, I-10).** It prints neither the documented statistics nor the products or node list (cuddUtil.c:329-333).

### 4.10 Remaining documented functions (`tests/extra.rs`)

C and Rust fail identically on every item.

1. **`Cudd_zddPrintCover` prints `@` (C bug).**
   - A cover that contains a cube both with and without a literal has a ZDD node with equal children. An example is {x0, 1}, i.e. the patterns `1` and `-`.
   - `zddPrintCoverAux` then sets `list[index] = 2`, which the printer maps to `@` ("should never happen", cuddZddUtil.c:1040-1041, 1055-1058).
   - Reproducer: `zpc.c` prints `@ 1` for that cover. It fails 45 of 246 cases.
2. **`Cudd_PrintGroupedOrder` omits a `,` (C bug).**
   - After a group that is followed by exactly one level of its parent, `Mtr_PrintGroupedOrder` tests `level < root->low + root->size - 1` instead of `< root->low + root->size` (mtrGroup.c:658).
   - Reproducer: `pgo.c`. With 4 variables and the group {0,1,2}, it prints `((0,1,2)3)`. It fails 34 of 205 cases.
3. **The SMV store is not valid SMV (C vs doc, X-8).** `Dddmp_cuddBdd[Array]StoreSmv` ends only the constant's `DEFINE` line with `;` (dddmpStoreMisc.c:1357-1362, 1509-1513). The functions read back leniently are right (`dddmp_store_smv` passes).
4. **`Dddmp_cuddBddArrayStoreCnf` writes `.nsuppvars` as the sum of the roots' support sizes (C bug).**
   - The count is not taken over the union (dddmpStoreCnf.c:370-388), so `Dddmp_cuddHeaderLoadCnf` returns too many support variables and reads `varIds` past the `.ids` line (garbage in C, zeros in the port).
   - Reproducer: `acnf.c` (2 roots over 2 variables gives `.nsuppvars 4`). It fails 132 of 205 cases.
5. **Crash: `Dddmp_cuddBddArrayLoadCnf` with several roots (C bug).**
   - Root i takes the clauses up to and *including* the first clause of root i + 1 (`toLine = Hdr->rootids[i+1]`, dddmpLoadCnf.c:987; it should be `rootids[i+1] - 1`), and that clause is dereferenced twice.
   - The roots come back wrong: with three roots, x0 + !x1 is loaded as x0·x1 (`acnf.c 3 2 2`). Then C segfaults and the port panics (`load_cnf.rs:466`).
   - It runs in a child process. One-root files load correctly (`dddmp_array_load_cnf@mode1/2`, 205/205 each).

The readers (`Cudd_addRead`, `Cudd_bddRead`, `Cudd_addHarwell`), `Cudd_DumpDaVinci`, the reordering reports and hooks, the prefix and BLIF stores, and `Dddmp_Text2Bin`/`Bin2Text` pass on both sides.

## 5. Ambiguities (summary; details in `AMBIGUITIES.md`)

Priority (a) covers the B and U sections, 51 entries. 41 are resolved from the C code or the doc, and 10 are at least partly open:
- B-1: positive-cube precondition of AndAbstract and SolveEqn (they crash otherwise);
- B-7: `Cudd_Cofactor` with a non-cube (sometimes NULL, sometimes a silent answer);
- B-13: completeness of two-literal clauses;
- B-17: ClosestCube on empty arguments;
- U-12: PickOneMinterm contradicts itself;
- U-13: "evenly distributed";
- U-14: SubsetWithMaskVars branch rules;
- U-15: SplitSet with an infeasible m;
- U-16: the ForeachPrime irredundancy contradiction;
- U-28: "small" in Squeeze and Minimize.

The `trans-v2-spec3` sections add 48 entries (O 11, D 7, I 10, M 9, X 11). 42 are resolved from the C code, and 6 are at least partly open:
- O-11: ZDD realignment after `Cudd_ShuffleHeap`;
- I-10: `Cudd_PrintDebug` of the zero DD;
- M-2: how hard the `*Limit` and `maxLive` limits are;
- M-9: `Cudd_bddVarIsBound` polarity;
- X-3: `Cudd_zddPrintCover` on covers with redundant cubes;
- X-8: the "SMV notation" of the dddmp SMV store.

The output formats of all printers and dumpers are undocumented (I-1), so the `io` checks parse each output and compare the denoted functions, not the text.

Patterns that recur across all categories:

- **Unstated preconditions that crash when violated:** positive cubes, L <= U for ISOP, a feasible m for SplitSet, `nvars >= support` for counting and ShortPaths.
- **Edge values the docs skip:** the constant 0 for decompositions, unate primes and EPD counts; N = 0 for Inequality; level > size; f = 0 for EvalConst.
- **Unquantified words:** "small", "evenly distributed", "tries to", "meaningful".
- **Contradictions between `cudd.h` and the `.c` doc comments:** ForeachPrime, ForeachNode order, zddDagSize.
- **Cache keys that omit an argument.** These turn deterministic doc statements into behaviour that depends on call history: MatrixMultiply, RoundOff, EqualSupNorm, NonSimCompose, Clipping, ClosestCube, MinHammingDist.

## 6. Spec-based conformance vs C-vs-Rust differential testing

Until now, the port was verified by differential testing (MANAGER.md "Lessons (verification)", PROGRESS.md). That method runs the port in lockstep with the C library on random operation sequences. It compares results, node counts and manager counters.

C defects that differential testing found:
- the `Mtr_ReadGroups` buffer overflow;
- the Harwell UB shift;
- the cuddEssent two-literal-clause list overrun;
- the CofMinterm out-of-bounds read on constants;
- addNonSimCompose's heap overflow and wrong results;
- the ZDD GetCofactors2 dead count;
- the cached `DD_NON_CONSTANT` in zddDiffConst;
- several dddmp bugs: ADD store corrupts the constant table, a binary-load ref leak, a CNF double deref, and files that C cannot reload.

### 6.1 Which of the differential findings the spec approach detects

| C defect found by C-vs-Rust differential testing | detected by the spec? | why |
|---|---|---|
| CofMinterm out-of-bounds read on constants | **yes** (`cof_minterm`, C fails 124/369) | the garbage values violate the documented fractions |
| addNonSimCompose wrong results | **yes** (`add_non_sim_compose`, 8/287) | the computed function is wrong |
| addNonSimCompose heap overflow (cuddCompose.c:1547) | no | the out-of-bounds write has no visible effect at these sizes; needs a sanitizer |
| zddDivide/DivideF dead-node counters | **yes** (`zdd_divide*`) | every check runs `Cudd_DebugCheck` after each batch |
| zddDiffConst cached `DD_NON_CONSTANT` (NULL dereference) | **yes** (crash test) | a repeated call on the same pair crashes |
| cuddEssent two-literal-clause list overrun | no | `find_two_literal_clauses` passes; the overrun does not show in the results |
| Mtr_ReadGroups buffer overflow | no | out of scope (a parser with no mathematical spec) |
| Harwell UB shift | no | out of scope (file reader) |
| dddmp bugs (store/load, CNF, ref leak) | no | out of scope; a store-then-load identity spec would catch the corrupting ones, but not the ref leak |
| MinHammingDist cache keyed by node only (result below the true minimum for small bounds) | no | the relation passes at the bounds generated; a check with a small `upperBound` would catch it |
| FindTwoLiteralClauses incomplete under non-identity orders | no | the spec harness uses the identity order (G-2) |

### 6.2 What only the spec approach detects

A faithful port reproduces every defect that lives in the C source. C and Rust then agree, so lockstep comparison cannot see these defects.

- **None of the 24 shared failures was reported as a C bug by the differential tests.**
- **Some were noticed but not classified.** Porters saw RESIDUE_TC and the RoundOff and MatrixMultiply cache keys while reading the code. They kept them on purpose as "C quirks" (PROGRESS.md, "C quirks kept on purpose") but did not classify them as doc violations.
- **The rest were unknown:**
  - BDD and utilities: Inequality N = 0, the `*Limit` overflow at `UINT_MAX`, NPAnd, SubsetWithMaskVars, CharToVect, ConstrainDecomp(0), LargestPrimeUnate(0), EpdCountMinterm(0);
  - ADD: EqualSupNorm (tolerance key and `<`), the CountMinterm constant-table pollution, addEvalConst, addNewVarAtLevel;
  - C-only categories: the ShortPaths hard limit, zddDagSize, zddVarsFromBddVars.
- **One existing oracle encoded the bug.** The G1a oracle tests specified NPAnd as "the functional spec of the C recursion", so they captured the C behaviour rather than the doc.

The spec also decides **who is right when C and Rust differ because of UB**. `bdd_is_var` differed between the C binary and the port. Differential testing could only report the mismatch. The spec showed that the port was the side that violated the doc, and the port was fixed (corefix2).

### 6.3 Strengths and limits of each method

| | C-vs-Rust differential | spec conformance |
|---|---|---|
| oracle | the C binary (UB included) | the documentation, made executable |
| finds | port bugs; C memory errors that make the binary disagree with its own source | C bugs (and shared bugs) against the doc; doc gaps and contradictions; which side is right when C and Rust differ |
| misses | every defect the port reproduces faithfully | memory errors without visible effects; anything outside the spec's scope; behaviour beyond small n |
| precision | exact: node counts, counters, cache-independent hard state | semantic: functions and relations; sizes only where the doc mentions them |
| needs | a second implementation | a careful reading of each doc comment (the spec itself can be wrong; all shared failures were rechecked against the C source) |

The two methods are complementary. Together they classify every observation:
- both fail: a doc issue or a shared C bug;
- only C fails: a C bug the port fixed, or an effect of C UB;
- only Rust fails: a port bug.

The `rust_port` test makes this classification permanent.

## 7. Limitations

- **Small sizes only:** n <= 8, or 12 for the limit checks. Behaviour that needs large DDs or memory pressure is not exercised: timeouts, `maxLive`, real `limit` enforcement.
- **Identity variable order** except where a check shuffles explicitly. Reordering is specified only by its documented effects (`order`): functions preserved, a valid permutation, groups and counters. The quality of the order found is not checked.
- **Quality claims are not enforced.** Relations accept every result the doc allows, so claims such as "small" or "tries to" are only measured, as informative rows.
- **Rust adapters are complete** for every category.
