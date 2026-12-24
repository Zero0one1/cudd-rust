# Bug reports for upstream CUDD (DRAFTS, not sent)

One report per defect in `../C_DEFECTS.md` and `../C_DEFECTS_R2.md`, written for the CUDD maintainers and
**retargeted to the current upstream**: [cuddorg/cudd](https://github.com/cuddorg/cudd) branch `4.0.0` at
d1857bf (2025-12-12), and [cuddorg/dddmp](https://github.com/cuddorg/dddmp) `main` at 4c9e9e1 for the dddmp
reports (dddmp is a separate repository since 4.0). Each report also says whether CUDD 3.0.0 is affected.
**Status: drafts for the repository owner's review. Nothing has been sent to any tracker, mailing list or
person.**

**Start with [OVERVIEW.md](OVERVIEW.md):** all reports grouped by cause, with a short explanation and the fix for each.

**New to CUDD? Read [PRIMER.md](PRIMER.md) first.** It explains, for readers who know C but not decision
diagrams, what CUDD is, its history, and each internal concept the reports refer to (unique table,
computed table, complement edges, reference counts, reordering, ...). Every report starts with an
"In plain words" section that links to it.

History: written against 3.0.0 by UPSTREAM-A/B/C, made readable by PRIMER and PLAIN-A/B/C, checked against
upstream by UPCHECK ([UPSTREAM_STATUS.md](UPSTREAM_STATUS.md), the pre-retarget snapshot), retargeted by
RT-A/B/C/DDDMP (2026-12-14). Journals: `../journal/{upstream-*,plain-*,primer,upcheck,rt-*}.md`.

## How the reports were checked
- Every reproducer was re-run on 2026-12-14 against cuddorg/cudd 4.0.0 d1857bf (plain build, and ASan/UBSan
  where stated) and against 3.0.0. Each report pastes the 4.0.0 output (addresses replaced by `0x…`) and notes
  where 3.0.0 differs.
- Every diff is against 4.0.0 (`a/src/...`, or dddmp's tree) and passes `git apply --check` there.
- "Patch tested: yes" means: on a patched 4.0.0 copy the reproducer behaves as expected **and** upstream's
  Catch2 suite passes (`ctest` 1955/1955, built as in upstream CI with Catch2 3.4.0). dddmp has no test
  target; its reports use dddmp's `tests/testdddmp.c` and its 7 scripts (plain and ASan/UBSan).
- The reports CD-150, CD-152 to CD-171 and CUDD4-LIBM were written on 2026-12-24 and checked in the same way: diff and program
  were taken from the finished report and run again by the manager. They have no row in `UPSTREAM_STATUS.md`.
- All diffs of 2026-12-14 applied together (one copy per agent): `ctest` 1955/1955 for each cudd batch; dddmp's 7 scripts
  pass with no sanitizer messages. Conflicts are listed under "Applying several patches".
- Several upstream tests encode the reported behaviour; the affected reports include the test change
  (CD-011, CD-128, CD-151) or choose the fix that keeps upstream's tests meaningful (CD-077, CD-087).

## Counts
- **165 reports to send**, 137 for cuddorg/cudd and 28 for cuddorg/dddmp (CD-044-dddmp is the dddmp part of
  CD-044; CUDD4-LIBM and DDDMP-BUILD are about building 4.0.0 and dddmp, and have no CD number). Archived, not to be sent ([archive/](archive/)): CD-013 and CD-018 (fixed upstream), CD-121 (only a
  legacy test script 4.0.0 no longer runs). Not written (6): CD-042, CD-111, CD-148 (not reproduced),
  CD-131, CD-161, CD-163 (duplicates of CD-130, CD-119, CD-132).
- **On the current upstream:** 164 still present; CD-075 partly fixed (and the partial fix now crashes).
  CD-014 covers only its unfixed `CorrelHash` part.
- **Severity:** 15 high, 59 medium, 91 low (CD-135 lowered to low: it aborts only with assertions enabled; CD-086
  raised to medium on 2026-12-24: it also gives wrong results).
- **Patch tested:** 144 yes, 9 documentation-only, 11 design decisions with options (CD-032, 047, 070, 077,
  079, 086, 088, 094, 113, 129, 136), 1 without reproducer (CD-120: suite passes, nanotrav output unchanged).
- Upstream already touched some of these without fixing them: tests dropped or weakened (CD-017, 025, 026,
  074, 151), C++ tests commented out (CD-113, 115, 116), an open partial PR (CD-056, PR #45), and dddmp issue
  #1, an open fuzzing report whose crashes include CD-107's sites.

## High severity (15)
CD-004, CD-029, CD-045, CD-046, CD-049, CD-050, CD-051, CD-061, CD-062, CD-063, CD-064, CD-075, CD-077,
CD-095, CD-097: wrong results from computed-table keys that omit an argument (049, 050, 051), crashes and
heap overflows (045, 046, 062, 064, and 075 on 4.0.0), reference-count / garbage-collection corruption (061,
063, 097), lost canonicity of constants (004, 095), an out-of-bounds read that crashes after any reordering
(029), and ZDD reordering that changes the represented families (077).

## Applying several patches
- Send or apply as one: CD-029 + CD-030 (CD-030's diff contains CD-029's fix); CD-062 + CD-063 (identical
  diffs); CD-064 + CD-065 (CD-065's contains CD-064's); CD-033 + CD-127 (CD-127's contains CD-033's fix).
- Neighbouring hunks, merged by hand in testing: CD-006 / CD-024 (`Cudd_bddAndAbstractLimit`); CD-051 / CD-062
  (both add a cache tag in `cuddInt.h`); CD-081 then CD-087 (`Cudd_zddShuffleHeap`, applies with fuzz 2);
  dddmp: CD-099 / CD-107 (a shared context line), CD-096 needs a NULL check once CD-044-dddmp is applied;
  CD-044-dddmp / CD-107 (third hunk, see CD-107).
- CD-044 / CD-164: apply the second one with `git apply -C1`. CD-044 / CD-165: after CD-044, only one line of CD-165
  remains (given in that report). CD-020 / CD-152 share one hunk; CUDD4-LIBM and DDDMP-BUILD (item 2, option A) share
  the libm hunk: apply each of them once.
- Belong together: CD-168, CD-169 and CD-170 with CD-107 (damaged files); CD-075 with CD-162 (exact reordering).
- Intended changes to reference outputs that 4.0.0 no longer compares: CD-004 (`tests/legacy/cudd/r7x8.1.out`),
  CD-030 (nanotrav `s641.out`).

## Decisions
Taken by the repository owner on 2026-12-14: CD-121 archived; CD-135 lowered to low; the upstream test
changes in CD-011 (`Cudd_Prime` tests require the current values), CD-128 and CD-151 (tightened tests that
fail on unpatched 4.0.0) are kept; CD-107 goes as a comment on cuddorg/dddmp issue #1; one combined dddmp
build/packaging report is to be written. Each report's own option (named first) stands for the items below;
the maintainers may prefer another listed option.
- **Code or documentation:** CD-007, 009, 032, 053, 070, 077, 079, 086, 088, 090, 094, 129.
- **Semantics chosen by the patch:** CD-011, 022 (precision < 1), 028 (empty argument), 055 (NaN / out-of-range
  leaf counts as 0), 060 (NaN leaves share one node), 066 (empty divisor → `CUDD_INVALID_ARG`), 099 (unknown
  root name → file order + warning), 113 (C++ "not constant"), 147 (check in setter vs guard in reader).
- **Behaviour under failure:** CD-087 (an expired time limit keeps the current order and returns 1; a vetoing
  pre-GC hook still returns 0).
- **Fix design:** CD-012, 024, 045, 047, 050 (internal signature change), 130 (exact only while groups stay
  contiguous), 136.
- **dddmp build/packaging:** [DDDMP-BUILD.md](DDDMP-BUILD.md), one combined report (wrong install export, the
  uninstalled `cuddInt.h`, stale test expectations, unused `DDDMP_BUILD_TESTS`), each item tested on cuddorg/dddmp
  `main`. Owner to choose: item 2's option (A also needs a cuddorg/cudd change), the cudd pin (d1857bf or a new
  upstream tag), item 3 (a) update the expected files or (b) restore the version string.
- **CD-107** starts with a draft comment for cuddorg/dddmp issue #1 (covers the issue's bugs 1, 4 and 5).
- **New on 2026-12-24** (suggested choice first):
  - CD-086: refuse calls with a variable argument while the linear transform is not the identity, or only document it;
  - CD-154: reject m = 1, as the documentation says, or keep returning 0;
  - CD-158: install `mtr.h` and `epd.h`, or declare the group functions in `cudd.h`;
  - CD-159: the public name `DD_NON_CONSTANT`, or one with the prefix `CUDD_`;
  - CD-164: repair the functions, or refuse the calls after linear sifting;
  - CD-166: switch reordering off during the call, or use the retry loop;
  - CD-167: keep the generated names in the caller's array, or work on a copy;
  - CD-168: reject header lines in an unusual order, or accept any order;
  - CD-169: `.rootids 0` gives a NULL root with a warning, or an error.
- **Seen, but not in any report:** `testdddmp` loops forever if its input ends without `quit`; a library built with
  `DD_DEBUG` fails an assertion in `cuddReorder.c:1685` when sifting follows linear sifting. Two small dddmp problems
  are only described under "Not covered" in CD-169 (a CNF file with too few clauses; storing a NULL root).

## Index
| Id | Title | Repo | Severity | On current upstream | Patch tested |
|---|---|---|---|---|---|
| [CD-001](CD-001.md) | Cudd_bddIsVar dereferences a complemented pointer | cudd | low | present | yes |
| [CD-002](CD-002.md) | Cudd_bddVarIsDependent reads the index of a complemented variable pointer | cudd | low | present | yes |
| [CD-003](CD-003.md) | cuddUniqueConst and cuddUniqueInterZdd count a new key before the allocation, so a failed allocation leaves the key counters too high | cudd | medium | present | yes |
| [CD-004](CD-004.md) | Cudd_CountMinterm leaves tiny constants in the constant table; a later Cudd_addConst(0.0) returns one of them instead of the zero constant | cudd | high | present | yes |
| [CD-005](CD-005.md) | cuddDestroySubtables releases projection functions before it has checked the whole range; a refused call leaves dangling entries in dd->vars | cudd | low | present | yes |
| [CD-006](CD-006.md) | The *Limit functions wrap maxLive around for a limit near UINT_MAX and then fail | cudd | medium | present | yes |
| [CD-007](CD-007.md) | Node limits (maxLive and the limit of the *Limit functions) are only checked when the free list is empty | cudd | low | present | n/a (docs) |
| [CD-008](CD-008.md) | The documentation of Cudd_bddVarIsBound describes the opposite return value | cudd | low | present | n/a (docs) |
| [CD-009](CD-009.md) | Cudd_addNewVarAtLevel / Cudd_bddNewVarAtLevel with level >= size create a variable with index = level | cudd | low | present | yes |
| [CD-010](CD-010.md) | Cudd_PrintDebug and Cudd_PrintSummary print no statistics for the zero DD; the documentation does not mention it | cudd | low | present | n/a (docs) |
| [CD-011](CD-011.md) | Cudd_Prime returns wrong values for p <= 2 and for large p (the trial-division bound wraps around) | cudd | low | present | yes |
| [CD-012](CD-012.md) | With automatic reordering, operations return NULL without an error code while fewer than 10 nodes are live | cudd | medium | present | yes |
| [CD-014](CD-014.md) | CorrelHash (Cudd_bddCorrelation) can return a negative bin index: `-val` overflows for INT_MIN | cudd | low | present | yes |
| [CD-015](CD-015.md) | st_delete on a table with the reorder flag frees an entry that is still linked | cudd | low | present | yes |
| [CD-016](CD-016.md) | Mtr_FindGroup dereferences NULL for a range after the last child | cudd | low | present | yes |
| [CD-017](CD-017.md) | Mtr_ReadGroups overflows its 33-byte flag buffer | cudd | medium | present | yes |
| [CD-019](CD-019.md) | Mtr_MakeGroup accepts a group that partially overlaps a later sibling | cudd | low | present | yes |
| [CD-020](CD-020.md) | EpdGetExponentDecimal and EpdGetString dereference NULL when the number is printed without an exponent | cudd | low | present | yes |
| [CD-021](CD-021.md) | Cudd_EpdCountMinterm of the zero function returns a tiny non-zero number | cudd | low | present | yes |
| [CD-022](CD-022.md) | Cudd_ApaPrintExponential reads outside its digit array for a precision below 1 | cudd | low | present | yes |
| [CD-023](CD-023.md) | Cudd_ApaIntDivision divides through double and returns wrong digits | cudd | low | present | yes |
| [CD-024](CD-024.md) | Cudd_bddAndAbstract and Cudd_SolveEqn crash on a complemented cube | cudd | medium | present | yes |
| [CD-025](CD-025.md) | Cudd_Inequality with N = 0 returns the wrong constant | cudd | medium | present | yes |
| [CD-026](CD-026.md) | Cudd_Inequality / Cudd_Disequality evaluate undefined shifts | cudd | low | present | yes |
| [CD-027](CD-027.md) | Cudd_Inequality / Cudd_Disequality return a wrong constant for N = 31 (`1 << N` overflows) | cudd | medium | present | yes |
| [CD-028](CD-028.md) | Cudd_bddClosestCube with an empty argument converts 2^31 to int | cudd | low | present | yes |
| [CD-029](CD-029.md) | Cudd_FindTwoLiteralClauses reads past its clause arrays when variable 0 is not at the top of the order | cudd | high | present | yes |
| [CD-030](CD-030.md) | Cudd_FindTwoLiteralClauses misses clauses when the variable order is not the identity | cudd | low | present | yes |
| [CD-031](CD-031.md) | Cudd_CofMinterm on a constant reads past a one-element array | cudd | medium | present | yes |
| [CD-032](CD-032.md) | Cudd_bddNPAnd returns 1 for NPAnd(f, f), and its result can depend on variables not in f | cudd | medium | present | design decision |
| [CD-033](CD-033.md) | Cudd_SubsetWithMaskVars stores the weights by mask position but reads them by variable index | cudd | medium | present | yes |
| [CD-034](CD-034.md) | Cudd_bddCharToVect documentation: components can be larger than f; NULL for a manager without variables | cudd | low | present | n/a (docs) |
| [CD-035](CD-035.md) | Cudd_bddCharToVect releases the wrong vector entries after a reordering | cudd | medium | present | yes |
| [CD-036](CD-036.md) | Cudd_bddConstrainDecomp of the constant 0 returns components whose conjunction is 1 | cudd | low | present | yes |
| [CD-037](CD-037.md) | Cudd_bddLargestPrimeUnate returns the constant 1 for the zero function | cudd | low | present | yes |
| [CD-038](CD-038.md) | Cudd_FirstPrime documentation promises an irredundant cover; the enumeration can be redundant | cudd | low | present | n/a (docs) |
| [CD-039](CD-039.md) | Cudd_SplitSet recurses until the stack overflows when m exceeds the minterm count of S | cudd | medium | present | yes |
| [CD-040](CD-040.md) | Cudd_SplitSet leaks references (result of selectMintermsFromUniverse referenced twice) | cudd | medium | present | yes |
| [CD-041](CD-041.md) | Cudd_MinHammingDist can return less than the true minimum distance | cudd | medium | present | yes |
| [CD-043](CD-043.md) | cuddEstimateCofactor sets the complement bit where it should toggle it | cudd | low | present | yes |
| [CD-044](CD-044.md) | Failure paths with wrong or missing NULL checks (Walsh, Xeqy, OuterSum, BuildConjuncts, Squeeze, Decreasing) | cudd | medium | present | yes |
| [CD-044-dddmp](CD-044-dddmp.md) | dddmp loader passes a failed `Cudd_bddIte` / `Cudd_addIte` result to `cuddRef` (crash on failure paths) | dddmp | medium | present | yes |
| [CD-045](CD-045.md) | Cudd_addApply crashes when an operator's terminal case fails (Minus with reordering, constant operators out of nodes) | cudd | high | present | yes |
| [CD-046](CD-046.md) | Cudd_addNonSimCompose writes past its cofactor vectors (heap buffer overflow) | cudd | high | present | yes |
| [CD-047](CD-047.md) | Cudd_addNonSimCompose returns wrong results when a substituted function depends on a substituted variable | cudd | medium | present | design decision |
| [CD-048](CD-048.md) | Cudd_addResidue ignores CUDD_RESIDUE_TC | cudd | medium | present | yes |
| [CD-049](CD-049.md) | Cudd_addMatrixMultiply: computed-table key omits the summation variables | cudd | high | present | yes |
| [CD-050](CD-050.md) | Cudd_addRoundOff: computed-table key omits the number of digits N | cudd | high | present | yes |
| [CD-051](CD-051.md) | Cudd_EqualSupNorm: the computed-table key omits the tolerance | cudd | high | present | yes |
| [CD-052](CD-052.md) | Cudd_EqualSupNorm: documentation says "less than or equal", code tests "less than" | cudd | low | present | n/a (docs) |
| [CD-053](CD-053.md) | Cudd_addEvalConst(0, g) returns g, not the background value, when g is constant | cudd | low | present | yes |
| [CD-054](CD-054.md) | Cudd_addEvalConst never hits its own computed-table entries (lookup and insert use different keys) | cudd | low | present | yes |
| [CD-055](CD-055.md) | Cudd_addIthBit / Cudd_addBddIthBit convert leaf values to int without a range check (undefined behaviour for inf, NaN, large values) | cudd | low | present | yes |
| [CD-056](CD-056.md) | Cudd_addHarwell: shift by -1 and wrong matrix for a one-column matrix with right-hand sides | cudd | medium | present | yes |
| [CD-057](CD-057.md) | Cudd_addRead / Cudd_bddRead accept negative matrix dimensions (signed overflow for INT_MIN) | cudd | low | present | yes |
| [CD-058](CD-058.md) | cuddAddPermuteRecur leaks references to T and E when cuddUniqueInter fails (Cudd_addPermute, Cudd_addSwapVariables) | cudd | medium | present | yes |
| [CD-059](CD-059.md) | Cudd_addTimesPlus leaks the partial cube when Cudd_addIte fails | cudd | low | present | yes |
| [CD-060](CD-060.md) | NaN leaves are never shared (constant table loses canonicity); 0 * inf = 0 is undocumented | cudd | low | present | yes |
| [CD-061](CD-061.md) | cuddZddGetCofactors2 leaves *f1 unreferenced while computing *f0: ZDD dead counts drift, garbage collection aborts | cudd | high | present | yes |
| [CD-062](CD-062.md) | Cudd_zddDiffConst caches DD_NON_CONSTANT under the cuddZddDiff tag; the next lookup dereferences NULL | cudd | high | present | yes |
| [CD-063](CD-063.md) | Cudd_zddDiffConst revives a dead cached cuddZddDiff result that nobody owns; the next garbage collection aborts | cudd | high | present | yes |
| [CD-064](CD-064.md) | Cudd_zddIthVar tests the index, not the level, against sizeZ - 1: wrong variable function or out-of-bounds read of univ | cudd | high | present | yes |
| [CD-065](CD-065.md) | Cudd_zddIthVar computes its child outside the retry loop: automatic ZDD reordering inside the call gives a wrong or illegal ZDD | cudd | medium | present | yes |
| [CD-066](CD-066.md) | ZDD division by the empty family uses CUDD_CONST_INDEX as a variable index: huge allocation or crash | cudd | medium | present | yes |
| [CD-067](CD-067.md) | Cudd_zddIsop calls exit(1) when L is not contained in U; Cudd_bddIsop crashes | cudd | low | present | yes |
| [CD-068](CD-068.md) | Cudd_zddDagSize does not count the constant nodes, although documented as duplicating Cudd_DagSize | cudd | low | present | n/a (docs) |
| [CD-069](CD-069.md) | Cudd_zddVarsFromBddVars with multiplicity > 1 in a manager without variables reads uninitialised invpermZ | cudd | low | present | yes |
| [CD-070](CD-070.md) | ZDD cover operations build illegal ZDDs when the two literal variables of a pair are adjacent but in the other order | cudd | medium | present | design decision |
| [CD-071](CD-071.md) | cuddZddDivide / cuddZddDivideF leak the first partial quotient when the second recursive division fails | cudd | low | present | yes |
| [CD-072](CD-072.md) | Cudd_ShuffleHeap reads uninitialised invperm entries when a group extends past the last variable | cudd | medium | present | yes |
| [CD-073](CD-073.md) | ddWindowConv2 calls itself with the same arguments on a one-level window | cudd | low | present | yes |
| [CD-074](CD-074.md) | Genetic reordering: roulette() spins on wheel[numvars-1] and reads past the wheel when the population is smaller than the number of variables | cudd | medium | present | yes |
| [CD-075](CD-075.md) | Exact reordering: the unused-variable skip overflows the subset matrix (crash on 4.0.0), and the skip and the lower bound make it return non-optimal orders | cudd | high | partly fixed | yes |
| [CD-076](CD-076.md) | Cudd_ReduceHeap / Cudd_zddReduceHeap: symmetric sifting returns 1, not "1 plus the number of symmetric variables" | cudd | low | present | n/a (docs) |
| [CD-077](CD-077.md) | Cudd_zddReduceHeap accepts CUDD_REORDER_LINEAR / LINEAR_CONVERGE and changes the families represented by the ZDDs | cudd | high | present | design decision |
| [CD-078](CD-078.md) | Automatic ZDD reordering ignores Cudd_SetMaxReorderings | cudd | low | present | yes |
| [CD-079](CD-079.md) | Cudd_ShuffleHeap does not realign the ZDD order although ZDD realignment is enabled | cudd | low | present | design decision |
| [CD-080](CD-080.md) | zddReorderPostprocess: unsigned wrap-around makes Cudd_ReadMemoryInUse grow by about 2^35 bytes when ZDD subtables shrink | cudd | medium | present | yes |
| [CD-081](CD-081.md) | Cudd_zddShuffleHeap ignores the ZDD group tree; the next ZDD sifting never returns | cudd | medium | present | yes |
| [CD-082](CD-082.md) | ZDD group sifting leaves the ZDD group tree stale; a group added later makes sifting loop forever | cudd | medium | present | yes |
| [CD-083](CD-083.md) | ZDD realignment can leave the ZDD order unaligned and still report success | cudd | low | present | yes |
| [CD-084](CD-084.md) | CUDD_REORDER_RANDOM_PIVOT draws the lower swap position without adding `lower`; variables are moved across groups | cudd | low | present | yes |
| [CD-085](CD-085.md) | ZDD symmetric sifting to convergence sifts stale entries of its variable array (groups broken, hangs) | cudd | medium | present | yes |
| [CD-086](CD-086.md) | After linear sifting, functions that take a variable (Cudd_bddExistAbstract, Cudd_bddCompose, ...) silently return wrong results, and Cudd_CheckZeroRef reports leaks | cudd | medium | present | design decision |
| [CD-087](CD-087.md) | Reordering ignores a refused garbage collection (expired time limit or pre-GC hook) and corrupts the unique table | cudd | medium | present | yes |
| [CD-088](CD-088.md) | cuddSwapInPlace / cuddLinearInPlace leave the unique table half swapped when a node allocation fails | cudd | low | present | design decision |
| [CD-089](CD-089.md) | Mtr_MakeGroup on the manager's group tree leaves the group's index at 0; group sifting then loops forever | cudd | low | present | n/a (docs) |
| [CD-090](CD-090.md) | Cudd_SubsetShortPaths / Cudd_SupersetShortPaths: hardlimit = 1 does not bound the result size | cudd | medium | present | yes |
| [CD-091](CD-091.md) | Cudd_SubsetShortPaths / Cudd_SubsetCompress fail with CUDD_INTERNAL_ERROR (and leak) when the threshold is below the shortest path | cudd | low | present | yes |
| [CD-092](CD-092.md) | StoreNodes (cuddSubsetHB.c) tests Cudd_IsConstantInt on the manager pointer instead of the node | cudd | low | present | yes |
| [CD-093](CD-093.md) | Cudd_DumpFactoredForm closes a parenthesised ELSE factor with "(" instead of ")" | cudd | low | present | yes |
| [CD-094](CD-094.md) | Cudd_DumpDot output order depends on heap addresses | cudd | low | present | design decision |
| [CD-095](CD-095.md) | dddmp stores cut the collision chains of the constant table (constant canonicity lost) | dddmp | high | present | yes |
| [CD-096](CD-096.md) | Dddmp ADD load leaves the dead count one too high when a node is a projection function (next GC aborts) | dddmp | medium | present | yes |
| [CD-097](CD-097.md) | Binary dddmp load drops one reference of the constant 1 per load (GC abort) | dddmp | high | present | yes |
| [CD-098](CD-098.md) | Dddmp_cuddBddArrayLoadCnf: overlapping root clause ranges (wrong roots, double release); unreferenced roots in mode 2; leak in mode 1 | dddmp | medium | present | yes |
| [CD-099](CD-099.md) | DDDMP_ROOT_MATCHNAMES ignores the requested names (roots are returned in file order) | dddmp | medium | present | yes |
| [CD-100](CD-100.md) | DDDMP_VAR_MATCHAUXIDS only works when the reading variable has the stored variable's index | dddmp | medium | present | yes |
| [CD-101](CD-101.md) | Dddmp_cuddBddArrayStoreCnf writes a .nsuppvars count larger than the support lists | dddmp | low | present | yes |
| [CD-102](CD-102.md) | Dddmp_cuddBddDisplayBinary misdecodes binary files written by the library and can abort in DddmpReadInt | dddmp | low | present | yes |
| [CD-103](CD-103.md) | dddmp binary byte I/O errors are compared with EOF and never detected; a failed BDD store leaves nodes unlinked from the unique table | dddmp | medium | present | yes |
| [CD-104](CD-104.md) | Text store with DDDMP_VARAUXIDS / DDDMP_VARNAMES but no auxids / varnames writes a file that crashes the loader | dddmp | low | present | yes |
| [CD-105](CD-105.md) | Dddmp_cuddBddArrayStore / Dddmp_cuddAddArrayStore write a generated root name through rootnames[ids[i]] | dddmp | medium | present | yes |
| [CD-106](CD-106.md) | Dddmp_cuddBddLoadCnf releases extra roots through *rootsPtrPtr[i] (out-of-bounds read) | dddmp | medium | present | yes |
| [CD-107](CD-107.md) | dddmp loaders use node, variable and root ids from the file without range checks | dddmp | medium | present | yes |
| [CD-108](CD-108.md) | CNF store of a constant writes "p cnf -1 0" for both 0 and 1; loading the file asks for 2^64-4 bytes and crashes | dddmp | low | present | yes |
| [CD-109](CD-109.md) | CNF node-mode store drops the clauses of a node when a child has CNF id 1 (wrong CNF for some variable orders) | dddmp | medium | present | yes |
| [CD-110](CD-110.md) | CNF load with mode 0 returns success but no BDDs, and leaks the clause BDDs | dddmp | low | present | yes |
| [CD-112](CD-112.md) | C++ Cudd::Xeqy(std::vector<ADD>, std::vector<ADD>) passes x twice | cudd | medium | present | yes |
| [CD-113](CD-113.md) | C++ IteConstant / EvalConst / DiffConst wrap DD_NON_CONSTANT in a DD and Cudd_Ref it (crash) | cudd | medium | present | design decision |
| [CD-114](CD-114.md) | C++ Cudd::Read(..., std::vector<BDD>& x, std::vector<BDD>& y, ...) copies y with x's length | cudd | low | present | yes |
| [CD-115](CD-115.md) | C++ Cudd::Hamming(std::vector<ADD>, std::vector<ADD>) passes ADD variables to Cudd_addHamming, which needs BDD variables (crash) | cudd | low | present | yes |
| [CD-116](CD-116.md) | C++ two-way decompositions throw "Unexpected error." for a valid one-piece result | cudd | low | present | yes |
| [CD-117](CD-117.md) | nanotrav: -cofest -dumpfile passes a NULL variable to the dump when an output is constant | cudd | low | present | yes |
| [CD-118](CD-118.md) | nanotrav: Ntr_maximum01Flow writes neW[MAXLAYER], one past the end of its layer array | cudd | low | present | yes |
| [CD-119](CD-119.md) | nanotrav crashes when an option value or the input network is missing from the command line | cudd | low | present | yes |
| [CD-120](CD-120.md) | nanotrav: ntrPartCompare orders transition-relation parts by node address | cudd | low | present | no |
| [CD-122](CD-122.md) | Dddmp load with DDDMP_VAR_MATCHPERMIDS into a manager with fewer variables writes invconvertids[-1] | dddmp | medium | present | yes |
| [CD-123](CD-123.md) | Cudd_SubsetShortPaths / Cudd_SupersetShortPaths write past pathLengthArray when numVars is smaller than the support of f | cudd | low | present | yes |
| [CD-124](CD-124.md) | dddmp loaders: an unknown `.mode` crashes the BDD loader; a long CNF clause overflows the clause buffer | dddmp | low | present | yes |
| [CD-125](CD-125.md) | Cudd_Init does not initialise the application hook; Cudd_ReadApplicationHook returns heap garbage | cudd | low | present | yes |
| [CD-126](CD-126.md) | Cudd_SolveEqn leaks the partial solutions G[j] when the recursion fails (e.g. after a reordering) | cudd | medium | present | yes |
| [CD-127](CD-127.md) | Cudd_SubsetWithMaskVars: unchecked NULL from Cudd_Cofactor, and weight[] overflow with more mask variables than manager variables | cudd | low | present | yes |
| [CD-128](CD-128.md) | Cudd_ApaPrintExponential drops the leading digit when rounding carries past it (9999999 prints "e+06") | cudd | low | present | yes |
| [CD-129](CD-129.md) | Mtr_MakeGroup for an existing group nests a duplicate group instead of returning the existing one | cudd | low | present | design decision |
| [CD-130](CD-130.md) | bddFixTree sets group lows from a stale variable index after BDD realignment to the ZDD order: wrong group tree, root past the last level, later sifting splits groups | cudd | medium | present | yes |
| [CD-132](CD-132.md) | RANDOM, ANNEALING and GENETIC reordering loop forever on a group that has only one existing level; RANDOM_PIVOT swaps a non-existent level | cudd | medium | present | yes |
| [CD-133](CD-133.md) | Exact reordering: getMatrix computes cols * rows in int, which overflows for 29 or more variables | cudd | low | present | yes |
| [CD-134](CD-134.md) | Cudd_SetTree(dd, Cudd_ReadTree(dd)) frees the tree it then keeps (use after free); same in Cudd_SetZddTree | cudd | low | present | yes |
| [CD-135](CD-135.md) | Cudd_EpdCountMinterm / Cudd_EpdPrintMinterm of an ADD with a zero (background) leaf abort in EpdMultiply | cudd | low | present | yes |
| [CD-136](CD-136.md) | After linear sifting, the isolated-projection-function count drifts during swaps; the DD_DEBUG assertion of ddPermuteWindow3/4 fails | cudd | low | present | design decision |
| [CD-137](CD-137.md) | nanotrav: Ntr_getStateCube uses uninitialised state characters for an empty or short sink file | cudd | low | present | yes |
| [CD-138](CD-138.md) | nanotrav: Bellman-Ford shortest paths stop one round early and report a spurious "Negative cycle" | cudd | low | present | yes |
| [CD-139](CD-139.md) | nanotrav: Bnet_bddDump writes past its outputs array when a latch input is also a primary output | cudd | low | present | yes |
| [CD-140](CD-140.md) | nanotrav: Bnet_ReadNetwork clears a new node with memset before checking the allocation | cudd | low | present | yes |
| [CD-141](CD-141.md) | nanotrav: -f <options file> leaves argv[0] of the new argument vector uninitialised | cudd | low | present | yes |
| [CD-142](CD-142.md) | testcudd: "-d -" closes stdout, uninitialised m/n after a failed read, Cudd_Ref(NULL) in testHamming | cudd | low | present | yes |
| [CD-143](CD-143.md) | testdddmp: "bc" uses vi0/vi1 uninitialised when the variable range does not parse | dddmp | low | present | yes |
| [CD-144](CD-144.md) | Cudd_bddConstrainDecomp leaks the components already computed when the decomposition fails | cudd | low | present | yes |
| [CD-145](CD-145.md) | Cudd_addNonSimCompose leaks the cube when building the replacement relation fails | cudd | low | present | yes |
| [CD-146](CD-146.md) | cuddAddIteRecur reads the children of a constant condition that is not 0 or 1 | cudd | low | present | yes |
| [CD-147](CD-147.md) | Cudd_bddSetPairIndex does not check pairIndex; lazy sifting then reads perm[] out of bounds | cudd | low | present | yes |
| [CD-149](CD-149.md) | Cudd_addResidue does not release its projection function when Cudd_addIte fails | cudd | low | present | yes |
| [CD-150](CD-150.md) | Cudd_DumpDDcal gives two nodes the same name when a reordering starts inside it | cudd | medium | present | yes |
| [CD-151](CD-151.md) | One-key local hash tables lose entries on resize (rehash uses ddLCHash2, lookups use ddLCHash1) | cudd | low | present | yes |
| [CD-152](CD-152.md) | EpdNormalize treats subnormal doubles as normal numbers: EpdPow2(n) for n < -1022 and EpdConvert of a subnormal give wrong values | cudd | low | present | yes |
| [CD-153](CD-153.md) | The epd NaN tests recognise only one NaN bit pattern: EpdConvert(NAN) becomes the finite number 2.696540e+308 | cudd | low | present | yes |
| [CD-154](CD-154.md) | Cudd_addResidue rejects its arguments only if both are invalid (`&&` instead of `\|\|`): division by zero, NULL dereference | cudd | low | present | yes |
| [CD-155](CD-155.md) | Cudd_DebugCheck reads past its subtable array and crashes when it reports a reference-count error of a constant | cudd | low | present | yes |
| [CD-156](CD-156.md) | A failed CNF load calls free() on the address of the caller's variable | dddmp | medium | present | yes |
| [CD-157](CD-157.md) | Dddmp_cuddBddDisplayBinary leaves its files open on every error | dddmp | low | present | yes |
| [CD-158](CD-158.md) | mtr.h and epd.h are not installed, so the group-tree functions and Cudd_EpdCountMinterm cannot be used from an installed CUDD | cudd | low | present | yes |
| [CD-159](CD-159.md) | DD_NON_CONSTANT, a documented return value of four public functions, is not defined in cudd.h | cudd | low | present | yes |
| [CD-160](CD-160.md) | The test program testdddmp cuts file names after 79 characters, so the test scripts fail in a long directory | dddmp | low | present | yes |
| [CD-162](CD-162.md) | Exact reordering loses its symmetry pruning when the range does not start at level 0 | cudd | low | present | yes |
| [CD-164](CD-164.md) | Subset, superset and Gen decomposition functions return wrong results after linear sifting; Cudd_SubsetCompress crashes | cudd | medium | present | yes |
| [CD-165](CD-165.md) | Cudd_addOuterSum returns a wrong ADD, or crashes, when a reordering starts in its inner Cudd_addApply | cudd | medium | present | yes |
| [CD-166](CD-166.md) | Cudd_bddMakePrime fails, returns a cube that is not prime, or crashes when a reordering starts inside it | cudd | medium | present | yes |
| [CD-167](CD-167.md) | Generated variable names overflow a 10-byte buffer and can be given to two variables | dddmp | medium | present | yes |
| [CD-168](CD-168.md) | The header readers read past a list when its count comes later in the file or changes | dddmp | medium | present | yes |
| [CD-169](CD-169.md) | The loaders use the id lists of the header without checking that they exist and are in range | dddmp | medium | present | yes |
| [CD-170](CD-170.md) | Loading a file with a word of 500 or more characters writes past the end of a stack buffer | dddmp | medium | present | yes |
| [CD-171](CD-171.md) | After a failed Cudd_bddIthVar the node counters are too high, and the next garbage collection aborts | cudd | medium | present | yes |
| [CUDD4-LIBM](CUDD4-LIBM.md) | the exported CMake target of a static cudd does not name the math library, so C programs fail to link | cudd | medium | present | yes |
| [DDDMP-BUILD](DDDMP-BUILD.md) | dddmp's CMake build: wrong install export, needs cudd's uninstalled `cuddInt.h`, stale test expectations, `DDDMP_BUILD_TESTS` unused | dddmp | medium | present | yes |
