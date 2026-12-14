# Upstream-ready CUDD 3.0.0 defect reports (DRAFTS, not sent)

One report per defect in `../C_DEFECTS.md` (CD-001..CD-121) and `../C_DEFECTS_R2.md` (CD-122..CD-151),
written for the CUDD maintainers. **Status: drafts for the repository owner's review. Nothing has been
sent to any tracker, mailing list or person.** Where (and whether) to send them is still to be decided.

**New to CUDD? Read [PRIMER.md](PRIMER.md) first.** It explains, for readers who know C but not decision
diagrams, what CUDD is, its history, and each internal concept the reports refer to (unique table,
computed table, complement edges, reference counts, reordering, ...), with links from every report.

Written 2026-12-14 by agents UPSTREAM-A (CD-001..050), UPSTREAM-B (CD-051..100) and UPSTREAM-C
(CD-101..151); process, catalogue corrections and dead ends in `../journal/upstream-{a,b,c}.md`.

## How the reports were checked
- Every reproducer was re-run on 2026-12-14 against libcudd 3.0.0 built from `src_c` (plain, and
  ASan/UBSan where stated). Each report pastes the output obtained that day (addresses replaced by `0x…`).
- Every suggested diff applies to pristine CUDD 3.0.0. "Patch tested: yes" means the reproducer behaves
  as expected on a patched copy **and** `make check` passes there.
- All diffs applied together, one copy per batch: `make check` 28/30 (A), 30/30 (B), 29/30 (C). The three
  failures are intended reference-output changes, listed under "Applying several patches".
- Each report has a standalone C program, build command, expected vs actual output, root-cause analysis
  and a unified diff (or options, when the fix is a design decision).

## Counts
- **146 reports.** Not written (5): CD-042, CD-111, CD-148, CD-150 (not reproduced), CD-131 (duplicate of
  CD-130). CD-140 covers only its memset part (its use-after-free part was refuted).
- **Severity:** 16 high, 46 medium, 84 low.
- **Evidence:** 143 reproduced, 1 partly (CD-044: some sites by source reading only), 2 source reading only
  (CD-092, CD-120). Several catalogue entries marked source-only or not reproduced were reproduced while
  writing these (CD-044 partly, CD-071, CD-084 BDD case, CD-088, CD-089, CD-103, CD-118, CD-140).
- **Patch tested:** 125 yes; 9 documentation-only; 11 design decisions with options (CD-032, 047, 070,
  077, 079, 086, 088, 094, 113, 129, 136); 1 no reproducer (CD-120, `make check` passes).

## High severity (16)
CD-004, CD-013, CD-029, CD-045, CD-046, CD-049, CD-050, CD-051, CD-061, CD-062, CD-063, CD-064, CD-075, CD-077,
CD-095, CD-097: wrong results from computed-table keys that omit an argument (049, 050, 051), crashes and
heap overflows (013, 045, 046, 062, 064), reference-count / garbage-collection corruption (061, 063, 097),
lost canonicity of constants (004, 095), an out-of-bounds read that crashes after any reordering (029), non-optimal "exact" reordering (075), and ZDD reordering that
changes the represented families (077).

## Applying several patches
- CD-030's diff contains CD-029's fix; CD-063's patch equals CD-062's; CD-065's contains CD-064's.
- CD-006 and CD-024 touch the same lines (merged by hand in testing). CD-051 and CD-062 each add a cache
  tag on the same `cuddInt.h` line (applies with fuzz).
- Intended reference-output changes: CD-004 (`r7x8.1.out`: 999 → 991 keys), CD-030 (`nanotrav/s641.out`:
  87 → 89 clauses, all old clauses implied), CD-129 (mtr test output, because the code is changed to match the
  documentation), CD-121 (`test.out`).

## Decisions for the reviewer
Each report lists the options; the patch implements the one named first.
- **Code or documentation:** CD-007, 009, 032, 053, 070, 077, 079, 086, 088, 090, 094, 129.
- **Semantics chosen by the patch:** CD-011 (new return value 0), 022 (precision < 1), 028 (empty argument),
  055 (NaN / out-of-range leaf counts as 0), 060 (NaN leaves share one node), 066 (empty divisor →
  `CUDD_INVALID_ARG`), 099 (unknown root name → file order + warning), 113 (C++ "not constant"),
  147 (check in setter vs guard in reader).
- **Behaviour change under failure:** CD-087 (refused GC now fails the reordering, so under autodyn the
  triggering operation returns NULL).
- **Fix design:** CD-012, 013 (keeps existing hash values), 024, 045, 047, 050 (internal signature change),
  130 (exact only while groups stay contiguous), 136.
- **Severity raised while writing:** CD-027, 029, 044, 103; the catalogue (`../C_DEFECTS*.md`) now agrees.

## Seen while writing, not reported (no CD id yet)
- `EpdNormalize` mishandles subnormals; `EpdGetString(+NaN)` prints 2.696540e+308.
- `Cudd_addResidue` tests `n < 1 && m < 2` (`cuddAddWalsh.c:154`; should be `||`).
- `Cudd_DebugCheck` segfaults in `debugFindParent` on a constant with a reference-count error.
- `dddmpLoadCnf.c:1070` frees the address of the caller's variable; CNF load mode 1 leaks its cubes;
  `Dddmp_cuddBddDisplayBinary` doesn't close files on error; the ADD store has CD-103's failure-path bug.
- `make install` installs neither `mtr.h` nor the `util.h`/`config.h` that `dddmp.h` needs;
  `DD_NON_CONSTANT` is not in the public header.
- `make check` dddmp tests 2 and 4 fail in a long source path (80-character file names in `testdddmp`).
- Unverified: `cuddExact.c:934` (`checkSymmInfo`) when `lower > 0`; `CUDD_REORDER_ANNEALING` not finishing
  within 20 s on 1 variable with a group of size 2.

## Index
| Id | Title | Kind | Severity | Evidence | Patch tested |
|---|---|---|---|---|---|
| [CD-001](CD-001.md) | Cudd_bddIsVar dereferences a complemented pointer | undefined behaviour (misaligned member access) | low | reproduced | yes |
| [CD-002](CD-002.md) | Cudd_bddVarIsDependent reads the index of a complemented variable pointer | crash (invalid read through a complemented pointer) | low | reproduced | yes |
| [CD-003](CD-003.md) | cuddUniqueConst and cuddUniqueInterZdd count a new key before the allocation, so a failed allocation leaves the key counters too high | wrong result (manager accounting: key counters) | medium | reproduced | yes |
| [CD-004](CD-004.md) | Cudd_CountMinterm leaves tiny constants in the constant table; a later Cudd_addConst(0.0) returns one of them instead of the zero constant | wrong result (constant canonicity lost) | high | reproduced | yes |
| [CD-005](CD-005.md) | cuddDestroySubtables releases projection functions before it has checked the whole range; a refused call leaves dangling entries in dd->vars | use after free (dangling `dd->vars` entry after a refused call) | low | reproduced | yes |
| [CD-006](CD-006.md) | The *Limit functions wrap maxLive around for a limit near UINT_MAX and then fail | wrong result (spurious failure, unsigned wrap-around) | medium | reproduced | yes |
| [CD-007](CD-007.md) | Node limits (maxLive and the limit of the *Limit functions) are only checked when the free list is empty | misleading documentation | low | reproduced | n/a (docs) |
| [CD-008](CD-008.md) | The documentation of Cudd_bddVarIsBound describes the opposite return value | misleading documentation | low | reproduced | n/a (docs) |
| [CD-009](CD-009.md) | Cudd_addNewVarAtLevel / Cudd_bddNewVarAtLevel with level >= size create a variable with index = level | misleading documentation (behaviour differs from the documented one for level >= number of variables) | low | reproduced | yes |
| [CD-010](CD-010.md) | Cudd_PrintDebug and Cudd_PrintSummary print no statistics for the zero DD; the documentation does not mention it | misleading documentation | low | reproduced | n/a (docs) |
| [CD-011](CD-011.md) | Cudd_Prime returns wrong values for p <= 2 and for large p (the trial-division bound wraps around) | wrong result | low | reproduced | yes |
| [CD-012](CD-012.md) | With automatic reordering, operations return NULL without an error code while fewer than 10 nodes are live | wrong result (spurious NULL with `CUDD_NO_ERROR`) | medium | reproduced | yes |
| [CD-013](CD-013.md) | st_strhash returns a negative bin index for a string that hashes to INT_MIN | memory error (heap buffer underflow) / crash | high | reproduced | yes |
| [CD-014](CD-014.md) | Signed integer overflow in the `val * 997 + x` hash functions | undefined behaviour (signed integer overflow) | low | reproduced | yes |
| [CD-015](CD-015.md) | st_delete on a table with the reorder flag frees an entry that is still linked | memory error (use after free, double free) | low | reproduced | yes |
| [CD-016](CD-016.md) | Mtr_FindGroup dereferences NULL for a range after the last child | crash (NULL pointer dereference) | low | reproduced | yes |
| [CD-017](CD-017.md) | Mtr_ReadGroups overflows its 33-byte flag buffer | memory error (stack buffer overflow) | medium | reproduced | yes |
| [CD-018](CD-018.md) | Mtr_ReadGroups leaks the partial tree on an unknown flag letter | memory leak | low | reproduced | yes |
| [CD-019](CD-019.md) | Mtr_MakeGroup accepts a group that partially overlaps a later sibling | wrong result (invalid group tree accepted) | low | reproduced | yes |
| [CD-020](CD-020.md) | EpdGetExponentDecimal and EpdGetString dereference NULL when the number is printed without an exponent | crash (NULL pointer dereference) | low | reproduced | yes |
| [CD-021](CD-021.md) | Cudd_EpdCountMinterm of the zero function returns a tiny non-zero number | wrong result | low | reproduced | yes |
| [CD-022](CD-022.md) | Cudd_ApaPrintExponential reads outside its digit array for a precision below 1 | memory error (heap buffer out-of-bounds read) | low | reproduced | yes |
| [CD-023](CD-023.md) | Cudd_ApaIntDivision divides through double and returns wrong digits | wrong result; undefined behaviour (float-to-integer conversion out of range) | low | reproduced | yes |
| [CD-024](CD-024.md) | Cudd_bddAndAbstract and Cudd_SolveEqn crash on a complemented cube | crash (read through a misaligned pointer) | medium | reproduced | yes |
| [CD-025](CD-025.md) | Cudd_Inequality with N = 0 returns the wrong constant | wrong result | medium | reproduced | yes |
| [CD-026](CD-026.md) | Cudd_Inequality / Cudd_Disequality evaluate undefined shifts | undefined behaviour (negative shift exponent, left shift of a negative value) | low | reproduced | yes |
| [CD-027](CD-027.md) | Cudd_Inequality / Cudd_Disequality return a wrong constant for N = 31 (`1 << N` overflows) | wrong result (caused by signed integer overflow, undefined behaviour) | medium | reproduced | yes |
| [CD-028](CD-028.md) | Cudd_bddClosestCube with an empty argument converts 2^31 to int | undefined behaviour (floating-point to integer conversion out of range) | low | reproduced | yes |
| [CD-029](CD-029.md) | Cudd_FindTwoLiteralClauses reads past its clause arrays when variable 0 is not at the top of the order | crash / heap buffer over-read | high | reproduced | yes |
| [CD-030](CD-030.md) | Cudd_FindTwoLiteralClauses misses clauses when the variable order is not the identity | wrong result (incomplete clause set) | low | reproduced | yes |
| [CD-031](CD-031.md) | Cudd_CofMinterm on a constant reads past a one-element array | heap buffer over-read / wrong result | medium | reproduced | yes |
| [CD-032](CD-032.md) | Cudd_bddNPAnd returns 1 for NPAnd(f, f), and its result can depend on variables not in f | wrong result (f == g) and misleading documentation | medium | reproduced | no (design decision) |
| [CD-033](CD-033.md) | Cudd_SubsetWithMaskVars stores the weights by mask position but reads them by variable index | wrong result | medium | reproduced | yes |
| [CD-034](CD-034.md) | Cudd_bddCharToVect documentation: components can be larger than f; NULL for a manager without variables | misleading documentation | low | reproduced | n/a (docs) |
| [CD-035](CD-035.md) | Cudd_bddCharToVect releases the wrong vector entries after a reordering | crash (dereference of an uninitialised pointer) / reference leak | medium | reproduced | yes |
| [CD-036](CD-036.md) | Cudd_bddConstrainDecomp of the constant 0 returns components whose conjunction is 1 | wrong result | low | reproduced | yes |
| [CD-037](CD-037.md) | Cudd_bddLargestPrimeUnate returns the constant 1 for the zero function | wrong result | low | reproduced | yes |
| [CD-038](CD-038.md) | Cudd_FirstPrime documentation promises an irredundant cover; the enumeration can be redundant | misleading documentation | low | reproduced | n/a (docs) |
| [CD-039](CD-039.md) | Cudd_SplitSet recurses until the stack overflows when m exceeds the minterm count of S | crash (stack overflow) | medium | reproduced | yes |
| [CD-040](CD-040.md) | Cudd_SplitSet leaks references (result of selectMintermsFromUniverse referenced twice) | memory leak (reference count leak) | medium | reproduced | yes |
| [CD-041](CD-041.md) | Cudd_MinHammingDist can return less than the true minimum distance | wrong result | medium | reproduced | yes |
| [CD-043](CD-043.md) | cuddEstimateCofactor sets the complement bit where it should toggle it | wrong result (estimate larger than needed; no crash) | low | reproduced | yes |
| [CD-044](CD-044.md) | Failure paths with wrong or missing NULL checks (Walsh, Xeqy, OuterSum, BuildConjuncts, Squeeze, Decreasing, dddmp loader) | crash (NULL dereference) / reference-count corruption, on failure paths | medium | reproduced (partly) | yes |
| [CD-045](CD-045.md) | Cudd_addApply crashes when an operator's terminal case fails (Minus with reordering, constant operators out of nodes) | crash (segmentation fault) | high | reproduced | yes |
| [CD-046](CD-046.md) | Cudd_addNonSimCompose writes past its cofactor vectors (heap buffer overflow) | undefined behaviour (heap buffer overflow) | high | reproduced | yes |
| [CD-047](CD-047.md) | Cudd_addNonSimCompose returns wrong results when a substituted function depends on a substituted variable | wrong result | medium | reproduced | no (design decision) |
| [CD-048](CD-048.md) | Cudd_addResidue ignores CUDD_RESIDUE_TC | wrong result | medium | reproduced | yes |
| [CD-049](CD-049.md) | Cudd_addMatrixMultiply: computed-table key omits the summation variables | wrong result | high | reproduced | yes |
| [CD-050](CD-050.md) | Cudd_addRoundOff: computed-table key omits the number of digits N | wrong result | high | reproduced | yes |
| [CD-051](CD-051.md) | Cudd_EqualSupNorm: the computed-table key omits the tolerance | wrong result | high | reproduced | yes |
| [CD-052](CD-052.md) | Cudd_EqualSupNorm: documentation says "less than or equal", code tests "less than" | misleading documentation | low | reproduced | n/a (docs) |
| [CD-053](CD-053.md) | Cudd_addEvalConst(0, g) returns g, not the background value, when g is constant | misleading documentation / wrong result | low | reproduced | yes |
| [CD-054](CD-054.md) | Cudd_addEvalConst never hits its own computed-table entries (lookup and insert use different keys) | performance (cache never hits) | low | reproduced | yes |
| [CD-055](CD-055.md) | Cudd_addIthBit / Cudd_addBddIthBit convert leaf values to int without a range check (undefined behaviour for inf, NaN, large values) | undefined behaviour | low | reproduced | yes |
| [CD-056](CD-056.md) | Cudd_addHarwell: shift by -1 and wrong matrix for a one-column matrix with right-hand sides | undefined behaviour / wrong result | medium | reproduced | yes |
| [CD-057](CD-057.md) | Cudd_addRead / Cudd_bddRead accept negative matrix dimensions (signed overflow for INT_MIN) | undefined behaviour / missing input validation | low | reproduced | yes |
| [CD-058](CD-058.md) | cuddAddPermuteRecur leaks references to T and E when cuddUniqueInter fails (Cudd_addPermute, Cudd_addSwapVariables) | memory leak (reference leak) | medium | reproduced | yes |
| [CD-059](CD-059.md) | Cudd_addTimesPlus leaks the partial cube when Cudd_addIte fails | memory leak (reference leak) | low | reproduced | yes |
| [CD-060](CD-060.md) | NaN leaves are never shared (constant table loses canonicity); 0 * inf = 0 is undocumented | wrong result (canonicity) / misleading documentation | low | reproduced | yes |
| [CD-061](CD-061.md) | cuddZddGetCofactors2 leaves *f1 unreferenced while computing *f0: ZDD dead counts drift, garbage collection aborts | accounting error leading to abort | high | reproduced | yes |
| [CD-062](CD-062.md) | Cudd_zddDiffConst caches DD_NON_CONSTANT under the cuddZddDiff tag; the next lookup dereferences NULL | crash (NULL pointer dereference) | high | reproduced | yes |
| [CD-063](CD-063.md) | Cudd_zddDiffConst revives a dead cached cuddZddDiff result that nobody owns; the next garbage collection aborts | accounting error leading to abort | high | reproduced | yes |
| [CD-064](CD-064.md) | Cudd_zddIthVar tests the index, not the level, against sizeZ - 1: wrong variable function or out-of-bounds read of univ | wrong result / out-of-bounds read (crash) | high | reproduced | yes |
| [CD-065](CD-065.md) | Cudd_zddIthVar computes its child outside the retry loop: automatic ZDD reordering inside the call gives a wrong or illegal ZDD | wrong result / corrupted ZDD | medium | reproduced | yes |
| [CD-066](CD-066.md) | ZDD division by the empty family uses CUDD_CONST_INDEX as a variable index: huge allocation or crash | crash / exit | medium | reproduced | yes |
| [CD-067](CD-067.md) | Cudd_zddIsop calls exit(1) when L is not contained in U; Cudd_bddIsop crashes | process exit / crash | low | reproduced | yes |
| [CD-068](CD-068.md) | Cudd_zddDagSize does not count the constant nodes, although documented as duplicating Cudd_DagSize | misleading documentation | low | reproduced | n/a (docs) |
| [CD-069](CD-069.md) | Cudd_zddVarsFromBddVars with multiplicity > 1 in a manager without variables reads uninitialised invpermZ | uninitialised read (crash under ASan) | low | reproduced | yes |
| [CD-070](CD-070.md) | ZDD cover operations build illegal ZDDs when the two literal variables of a pair are adjacent but in the other order | wrong result (non-canonical ZDD) | medium | reproduced | no (design decision) |
| [CD-071](CD-071.md) | cuddZddDivide / cuddZddDivideF leak the first partial quotient when the second recursive division fails | reference leak | low | reproduced | yes |
| [CD-072](CD-072.md) | Cudd_ShuffleHeap reads uninitialised invperm entries when a group extends past the last variable | undefined behaviour (read of uninitialised memory, then an out-of-bounds read); wrong result | medium | reproduced | yes |
| [CD-073](CD-073.md) | ddWindowConv2 calls itself with the same arguments on a one-level window | crash (unbounded recursion; with gcc -O2 an out-of-bounds write and a segfault instead) | low | reproduced | yes |
| [CD-074](CD-074.md) | Genetic reordering: roulette() spins on wheel[numvars-1] and reads past the wheel when the population is smaller than the number of variables | undefined behaviour (heap buffer over-read); biased parent selection | medium | reproduced | yes |
| [CD-075](CD-075.md) | Exact reordering reads subtables[-1], and its unused-variable skip and lower bound make it return non-optimal orders | undefined behaviour (heap buffer over-read); wrong result (non-optimal order from `CUDD_REORDER_EXACT`) | high | reproduced | yes |
| [CD-076](CD-076.md) | Cudd_ReduceHeap / Cudd_zddReduceHeap: symmetric sifting returns 1, not "1 plus the number of symmetric variables" | misleading documentation | low | reproduced | n/a (docs) |
| [CD-077](CD-077.md) | Cudd_zddReduceHeap accepts CUDD_REORDER_LINEAR / LINEAR_CONVERGE and changes the families represented by the ZDDs | wrong result (silent corruption of every ZDD in the manager) | high | reproduced | no (design decision) |
| [CD-078](CD-078.md) | Automatic ZDD reordering ignores Cudd_SetMaxReorderings | misleading documentation / inconsistent behaviour (BDD and ZDD automatic reordering differ) | low | reproduced | yes |
| [CD-079](CD-079.md) | Cudd_ShuffleHeap does not realign the ZDD order although ZDD realignment is enabled | misleading documentation (ambiguous; behaviour differs between `Cudd_ReduceHeap` and `Cudd_ShuffleHeap`) | low | reproduced | no (design decision) |
| [CD-080](CD-080.md) | zddReorderPostprocess: unsigned wrap-around makes Cudd_ReadMemoryInUse grow by about 2^35 bytes when ZDD subtables shrink | wrong result (memory accounting) | medium | reproduced | yes |
| [CD-081](CD-081.md) | Cudd_zddShuffleHeap ignores the ZDD group tree; the next ZDD sifting never returns | hang | medium | reproduced | yes |
| [CD-082](CD-082.md) | ZDD group sifting leaves the ZDD group tree stale; a group added later makes sifting loop forever | hang (after a stale group tree) | medium | reproduced | yes |
| [CD-083](CD-083.md) | ZDD realignment can leave the ZDD order unaligned and still report success | wrong result | low | reproduced | yes |
| [CD-084](CD-084.md) | CUDD_REORDER_RANDOM_PIVOT draws the lower swap position without adding `lower`; variables are moved across groups | wrong result (group constraints violated) | low | reproduced | yes |
| [CD-085](CD-085.md) | ZDD symmetric sifting to convergence sifts stale entries of its variable array (groups broken, hangs) | hang / wrong result (group constraints violated) | medium | reproduced | yes |
| [CD-086](CD-086.md) | After linear sifting, projection functions are no longer variable nodes (Cudd_CheckZeroRef reports leaks, cube arguments rejected) | misleading leak report / rejected valid input (design) | low | reproduced | no (design decision) |
| [CD-087](CD-087.md) | Reordering ignores a refused garbage collection (expired time limit or pre-GC hook) and corrupts the unique table | memory corruption / crash | medium | reproduced | yes |
| [CD-088](CD-088.md) | cuddSwapInPlace / cuddLinearInPlace leave the unique table half swapped when a node allocation fails | memory corruption after out-of-memory (inconsistent unique table) | low | reproduced | no (design decision) |
| [CD-089](CD-089.md) | Mtr_MakeGroup on the manager's group tree leaves the group's index at 0; group sifting then loops forever | hang (API misuse that is not documented as such) | low | reproduced | n/a (docs) |
| [CD-090](CD-090.md) | Cudd_SubsetShortPaths / Cudd_SupersetShortPaths: hardlimit = 1 does not bound the result size | wrong result (documented guarantee not met) | medium | reproduced | yes |
| [CD-091](CD-091.md) | Cudd_SubsetShortPaths / Cudd_SubsetCompress fail with CUDD_INTERNAL_ERROR (and leak) when the threshold is below the shortest path | wrong result (spurious failure) / memory leak | low | reproduced | yes |
| [CD-092](CD-092.md) | StoreNodes (cuddSubsetHB.c) tests Cudd_IsConstantInt on the manager pointer instead of the node | type confusion (dead code), no visible effect | low | source only | yes |
| [CD-093](CD-093.md) | Cudd_DumpFactoredForm closes a parenthesised ELSE factor with "(" instead of ")" | wrong result (malformed output) | low | reproduced | yes |
| [CD-094](CD-094.md) | Cudd_DumpDot output order depends on heap addresses | nondeterministic output | low | reproduced | no (design decision) |
| [CD-095](CD-095.md) | dddmp stores cut the collision chains of the constant table (constant canonicity lost) | wrong result (corrupted constant table) | high | reproduced | yes |
| [CD-096](CD-096.md) | Dddmp ADD load leaves the dead count one too high when a node is a projection function (next GC aborts) | crash (abort in garbage collection) / corrupted manager accounting | medium | reproduced | yes |
| [CD-097](CD-097.md) | Binary dddmp load drops one reference of the constant 1 per load (GC abort) | crash (abort in garbage collection) / reference-count error | high | reproduced | yes |
| [CD-098](CD-098.md) | Dddmp_cuddBddArrayLoadCnf: overlapping root clause ranges (wrong roots, double release); unreferenced roots in mode 2; leak in mode 1 | wrong result / reference-count errors / reference leak | medium | reproduced | yes |
| [CD-099](CD-099.md) | DDDMP_ROOT_MATCHNAMES ignores the requested names (roots are returned in file order) | wrong result | medium | reproduced | yes |
| [CD-100](CD-100.md) | DDDMP_VAR_MATCHAUXIDS only works when the reading variable has the stored variable's index | wrong result | medium | reproduced | yes |
| [CD-101](CD-101.md) | Dddmp_cuddBddArrayStoreCnf writes a .nsuppvars count larger than the support lists | wrong result (inconsistent file header), leading to an uninitialised read in the loader | low | reproduced | yes |
| [CD-102](CD-102.md) | Dddmp_cuddBddDisplayBinary misdecodes binary files written by the library and can abort in DddmpReadInt | crash (assertion failure) / wrong result | low | reproduced | yes |
| [CD-103](CD-103.md) | dddmp binary byte I/O errors are compared with EOF and never detected; a failed BDD store leaves nodes unlinked from the unique table | wrong result (manager corrupted after a failed store) / uninitialised read (truncated file) | medium | reproduced | yes |
| [CD-104](CD-104.md) | Text store with DDDMP_VARAUXIDS / DDDMP_VARNAMES but no auxids / varnames writes a file that crashes the loader | crash (the file is accepted by the store but cannot be loaded back) | low | reproduced | yes |
| [CD-105](CD-105.md) | Dddmp_cuddBddArrayStore / Dddmp_cuddAddArrayStore write a generated root name through rootnames[ids[i]] | memory corruption (out-of-bounds read and write) | medium | reproduced | yes |
| [CD-106](CD-106.md) | Dddmp_cuddBddLoadCnf releases extra roots through *rootsPtrPtr[i] (out-of-bounds read) | memory corruption (out-of-bounds read, then `Cudd_RecursiveDeref` of a garbage pointer) | medium | reproduced | yes |
| [CD-107](CD-107.md) | dddmp loaders use node, variable and root ids from the file without range checks | memory corruption (out-of-bounds reads of the node table on malformed input) | medium | reproduced | yes |
| [CD-108](CD-108.md) | CNF store of a constant writes "p cnf -1 0" for both 0 and 1; loading the file allocates 2^64-4 bytes and exits | wrong result (0 and 1 give the same file) / crash (process exit on load) | low | reproduced | yes |
| [CD-109](CD-109.md) | CNF node-mode store drops the clauses of a node when a child has CNF id 1 (wrong CNF for some variable orders) | wrong result (the stored CNF is not equivalent to the BDD) | medium | reproduced | yes |
| [CD-110](CD-110.md) | CNF load with mode 0 returns success but no BDDs, and leaks the clause BDDs | wrong result (documented mode not implemented) / memory leak (referenced nodes) | low | reproduced | yes |
| [CD-112](CD-112.md) | C++ Cudd::Xeqy(std::vector<ADD>, std::vector<ADD>) passes x twice | wrong result | medium | reproduced | yes |
| [CD-113](CD-113.md) | C++ IteConstant / EvalConst / DiffConst wrap DD_NON_CONSTANT in a DD and Cudd_Ref it (crash) | crash | medium | reproduced | no (design decision) |
| [CD-114](CD-114.md) | C++ Cudd::Read(..., std::vector<BDD>& x, std::vector<BDD>& y, ...) copies y with x's length | wrong result (exception) / uninitialised array entries passed to `Cudd_bddRead` | low | reproduced | yes |
| [CD-115](CD-115.md) | C++ Cudd::Hamming(std::vector<ADD>, std::vector<ADD>) passes ADD variables to Cudd_addHamming, which needs BDD variables (crash) | crash | low | reproduced | yes |
| [CD-116](CD-116.md) | C++ two-way decompositions throw "Unexpected error." for a valid one-piece result | wrong result (spurious exception) / memory leak | low | reproduced | yes |
| [CD-117](CD-117.md) | nanotrav: -cofest -dumpfile passes a NULL variable to the dump when an output is constant | crash (NULL dereference) | low | reproduced | yes |
| [CD-118](CD-118.md) | nanotrav: Ntr_maximum01Flow writes neW[MAXLAYER], one past the end of its layer array | heap buffer overflow (write) | low | reproduced | yes |
| [CD-119](CD-119.md) | nanotrav crashes when an option value or the input network is missing from the command line | crash (NULL dereference of `argv[argc]`) | low | reproduced | yes |
| [CD-120](CD-120.md) | nanotrav: ntrPartCompare orders transition-relation parts by node address | nondeterminism (order depends on heap addresses); relational comparison of unrelated pointers | low | source only | no |
| [CD-121](CD-121.md) | test_obj.test: invalid sed filter makes the C++ output comparison pass for any output | test suite: comparison always passes | low | reproduced | yes |
| [CD-122](CD-122.md) | Dddmp load with DDDMP_VAR_MATCHPERMIDS into a manager with fewer variables writes invconvertids[-1] | memory safety (heap buffer underflow), then crash | medium | reproduced | yes |
| [CD-123](CD-123.md) | Cudd_SubsetShortPaths / Cudd_SupersetShortPaths write past pathLengthArray when numVars is smaller than the support of f | memory safety (heap buffer overflow), crash | low | reproduced | yes |
| [CD-124](CD-124.md) | dddmp loaders: an unknown `.mode` crashes the BDD loader; a long CNF clause overflows the clause buffer | (a) crash (NULL dereference); (b) memory safety (heap buffer overflow) | low | reproduced | yes |
| [CD-125](CD-125.md) | Cudd_Init does not initialise the application hook; Cudd_ReadApplicationHook returns heap garbage | uninitialised read | low | reproduced | yes |
| [CD-126](CD-126.md) | Cudd_SolveEqn leaks the partial solutions G[j] when the recursion fails (e.g. after a reordering) | memory leak (references never released) | medium | reproduced | yes |
| [CD-127](CD-127.md) | Cudd_SubsetWithMaskVars: unchecked NULL from Cudd_Cofactor, and weight[] overflow with more mask variables than manager variables | crash (NULL dereference); memory safety (heap buffer overflow) | low | reproduced | yes |
| [CD-128](CD-128.md) | Cudd_ApaPrintExponential drops the leading digit when rounding carries past it (9999999 prints "e+06") | wrong result (wrong printed value) | low | reproduced | yes |
| [CD-129](CD-129.md) | Mtr_MakeGroup for an existing group nests a duplicate group instead of returning the existing one | misleading documentation (or wrong result, depending on the intended semantics) | low | reproduced | no (design decision) |
| [CD-130](CD-130.md) | bddFixTree sets group lows from a stale variable index after BDD realignment to the ZDD order: wrong group tree, root past the last level, later sifting splits groups | wrong result (corrupted variable group tree; group constraints violated); out-of-range read in `Cudd_PrintGroupedOrder` | medium | reproduced | yes |
| [CD-132](CD-132.md) | RANDOM, ANNEALING and GENETIC reordering loop forever on a group that has only one existing level; RANDOM_PIVOT swaps a non-existent level | hang (endless loop); corrupted permutation | medium | reproduced | yes |
| [CD-133](CD-133.md) | Exact reordering: getMatrix computes cols * rows in int, which overflows for 29 or more variables | undefined behaviour (signed integer overflow), leading to a huge or too small allocation | low | reproduced | yes |
| [CD-134](CD-134.md) | Cudd_SetTree(dd, Cudd_ReadTree(dd)) frees the tree it then keeps (use after free); same in Cudd_SetZddTree | memory safety (use after free, later double free) | low | reproduced | yes |
| [CD-135](CD-135.md) | Cudd_EpdCountMinterm / Cudd_EpdPrintMinterm of an ADD with a zero (background) leaf abort in EpdMultiply | crash (assertion failure) | medium | reproduced | yes |
| [CD-136](CD-136.md) | After linear sifting, the isolated-projection-function count drifts during swaps; the DD_DEBUG assertion of ddPermuteWindow3/4 fails | wrong internal accounting (size estimates during reordering); assertion failure in `DD_DEBUG` builds | low | reproduced | no (design decision) |
| [CD-137](CD-137.md) | nanotrav: Ntr_getStateCube uses uninitialised state characters for an empty or short sink file | uninitialised read (wrong input accepted) | low | reproduced | yes |
| [CD-138](CD-138.md) | nanotrav: Bellman-Ford shortest paths stop one round early and report a spurious "Negative cycle" | wrong result | low | reproduced | yes |
| [CD-139](CD-139.md) | nanotrav: Bnet_bddDump writes past its outputs array when a latch input is also a primary output | heap buffer overflow (write) | low | reproduced | yes |
| [CD-140](CD-140.md) | nanotrav: Bnet_ReadNetwork clears a new node with memset before checking the allocation | NULL pointer dereference on allocation failure | low | reproduced | yes |
| [CD-141](CD-141.md) | nanotrav: -f <options file> leaves argv[0] of the new argument vector uninitialised | uninitialised read | low | reproduced | yes |
| [CD-142](CD-142.md) | testcudd: "-d -" closes stdout, uninitialised m/n after a failed read, Cudd_Ref(NULL) in testHamming | lost output (a); uninitialised read (b); crash (c) | low | reproduced | yes |
| [CD-143](CD-143.md) | testdddmp: "bc" uses vi0/vi1 uninitialised when the variable range does not parse | uninitialised read; huge allocation | low | reproduced | yes |
| [CD-144](CD-144.md) | Cudd_bddConstrainDecomp leaks the components already computed when the decomposition fails | memory leak (references never released) | low | reproduced | yes |
| [CD-145](CD-145.md) | Cudd_addNonSimCompose leaks the cube when building the replacement relation fails | memory leak (references never released) | low | reproduced | yes |
| [CD-146](CD-146.md) | cuddAddIteRecur reads the children of a constant condition that is not 0 or 1 | crash (invalid memory read) | low | reproduced | yes |
| [CD-147](CD-147.md) | Cudd_bddSetPairIndex does not check pairIndex; lazy sifting then reads perm[] out of bounds | crash (out-of-bounds read) | low | reproduced | yes |
| [CD-149](CD-149.md) | Cudd_addResidue does not release its projection function when Cudd_addIte fails | memory leak (reference never released) | low | reproduced | yes |
| [CD-151](CD-151.md) | One-key local hash tables lose entries on resize (rehash uses ddLCHash2, lookups use ddLCHash1) | wrong internal result (lost memo entries: repeated work, no wrong final result) | low | reproduced | yes |

