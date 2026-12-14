# Status of the 146 draft reports on the current upstream CUDD (cuddorg/cudd)

> **Snapshot from before the retarget (2026-12-14, ~11:00 UTC).** The reports have since been retargeted to these upstream lines; their own "Upstream status" rows are current. Kept for the record of how each defect was matched to upstream issues and PRs.

Checked 2026-12-14 by agent UPCHECK (process and dead ends: `../journal/upcheck.md`). Machine-readable copy:
`upstream_status.csv` (same rows, plus title and severity). The CD-*.md reports themselves were not edited.

## Which upstream, and how it was checked
- **Current line: branch `4.0.0` of https://github.com/cuddorg/cudd at d1857bf (2025-12-12).** It is the newest
  ref, contains tag `4.0.0-rc2` (0e7d4d4) plus 100 commits, and is the head of the open release PR #28.
  `main`, `release`, `3.0.0` and tag `3.0.0` are still f54f533 (the 2016 import of cudd-3.0.0, identical to our
  `src_c` apart from a README). `develop` = tag `4.0.0-rc1` (cd03687, 2025-07) is an older side line that was
  replaced by "Initial 4.0.0-rc2". Its 5 commits not in 4.0.0 are CMake and C++/ADD API additions that don't
  touch any reported code. The 21 `copilot/*` branches only add tests, except the open PR #45 (see CD-056).
- **What changed in 4.0.0:**
  - Sources moved to `src/` and `include/cudd/`; `cudd.h` declares the same API (export macros only).
  - The legacy test programs moved to `tests/legacy/`, which the CMake build no longer runs.
  - nanotrav moved to `extras/nanotrav/`, which is not part of the default build.
  - **dddmp was removed.** nanotrav's CMake fetches it from the separate repository `cuddorg/dddmp`, which was
    not checked because it was outside the allowed access.
  - Library code changes: `st_strhash` / `MarkCacheHash` (1052018, PR #23), `array_hash` (3a41765, PR #49),
    `Mtr_ReadGroups` leak (2e83c1b, PR #61), `cuddExact` skip index (d49b14d, PR #100).
- **Reproducers:**
  - Each report's "Steps to reproduce" files and commands were extracted and run unchanged against 3.0.0
    (our reference builds) and 4.0.0. 4.0.0 was built with its own CMake (`CMAKE_BUILD_TYPE=None`,
    `-O2 -g` like the 3.0.0 reference, plus an ASan/UBSan variant with the same flags as the 3.0.0 one).
  - Only the include paths and the library were swapped.
  - Outputs were compared after masking addresses, PIDs, paths and times. Every 3.0.0 run was also checked
    against the report's "Actual behaviour".
  - nanotrav and testcudd were built by hand for both versions. 4.0.0 nanotrav needs dddmp, so the 3.0.0
    dddmp sources were used.
  - CD-136 used `-DDD_DEBUG` builds of both versions.
- **Diffs:** each report's diff was checked with `git apply --check` on 4.0.0 after mapping the paths
  (`cudd|st|mtr|epd|util|cplusplus/x` → `src/x`, `cudd.h`/`cuddObj.hh` → `include/cudd/`,
  `nanotrav/x` → `extras/nanotrav/src/x`, test programs → `tests/legacy/...`). If that failed,
  `patch --dry-run` (default fuzz) was tried.
- **Upstream issues and PRs:** all 12 issues and 103 PRs (open and closed), with their comments, were read
  with `gh api` (GET only), and the 4.0.0 tests (`tests/*.test.cpp`) were searched for the reported cases.

## Summary
| Status on 4.0.0 | Count | Ids |
|---|---|---|
| STILL PRESENT | 123 | all others (includes CD-014, which is only partly fixed) |
| FIXED UPSTREAM | 2 | CD-013 (1052018, PR #23), CD-018 (2e83c1b, PR #61) |
| CHANGED | 21 | CD-075 (partial upstream fix, which crashes); dddmp moved out of the repository: CD-095..110, 122, 124, 143; CD-121 (legacy test script no longer run) |
| CANNOT TEST | 0 | (the 19 dddmp reports cannot be tested in this repository; they are counted as CHANGED) |

**Diff applies on 4.0.0:**
- yes: 109;
- with GNU patch only: 7 (CD-054, 055, 062, 063, 068, 087, 123). Their blank context lines lost the
  leading space, so `git apply` rejects them as corrupt, on 3.0.0 too. Fix them before sending;
- no: 5 (CD-013 and CD-018 are already fixed; CD-014 only the CorrelHash hunk; CD-075 hunk 3; CD-140
  context changed);
- dddmp: 19 n/a, plus CD-044 partly (its cudd part applies);
- no diff: 5.

### Points that change what we send
1. **Do not send CD-013 or CD-018.** Both are fixed upstream. The CD-018 one-line diff still "applies" with
   `patch -F3` and would then insert a second `Mtr_FreeTree(root)`, which is a double free.
2. **CD-014: send only the `CorrelHash` part.** `st_strhash` and `MarkCacheHash` were fixed in 1052018 and
   `array_hash` in 3a41765. Issue #25 already reported the `st_strhash` overflow.
3. **CD-075: rewrite against 4.0.0. Upstream's partial fix introduced a crash.**
   - d49b14d (PR #100) changed the skip test from `j+lower-1` to `j+lower`. That removed the
     `subtables[-1]` read.
   - The new skip leaves out other variables, so more subsets are stored than the block from `getMatrix`
     holds (it is sized with `size - unused`). `updateEntry` then reads past the heap block
     (`cuddExact.c:836`) and stores through NULL.
   - The report's own `check.c` segfaults on 4.0.0 (n = 5, seed 7). 3.0.0 completes it.
   - Our diff, with hunk 3 rebased on the new context, removes the crash and the non-optimal results on
     4.0.0: 0 of 1000 (n = 5), 0 of 500 (n = 6) and 0 of 200 (n = 7) not optimal.
   - The report should lead with the 4.0.0 crash.
4. **dddmp (19 reports, plus the dddmp site of CD-044):** these belong to `cuddorg/dddmp`, which was not
   checked. To check them we need permission to clone that repository.
5. **Upstream tests encode the reported behaviour.**
   - CD-011: `tests/cuddTable.test.cpp:38-39` require `Cudd_Prime(1) == 1` and `Cudd_Prime(2) == 3`. Our
     diff breaks these tests.
   - CD-077: about 20 tests in `cuddZddLin.test.cpp` / `cuddZddReord.test.cpp` require
     `Cudd_zddReduceHeap(LINEAR[_CONVERGE]) == 1`. Option 1 of the report (refuse) breaks them; option 2 (map
     to sifting) keeps them passing.
   - The reports should mention this. The legacy reference outputs touched by CD-004, CD-121 and CD-129 are
     no longer run by 4.0.0.
6. **Seen upstream but not fixed: say so in the reports.**
   - CD-017: the test comment in `mtrGroup.test.cpp:1317`.
   - CD-025 / CD-026: PR #50 removed the tests.
   - CD-074: PR #81.
   - CD-113, CD-115, CD-116: C++ tests are commented out in `cuddObj.test.cpp`. PR #32 gives the same
     diagnosis as CD-116.
   - CD-056: the open PR #45 removes only the undefined shift and conflicts with our diff.
7. **New 4.0.0 / CI context.**
   - The library is built as `src/*.c` with CMake. The autotools `make check` that the reports cite for
     "patch tested" no longer exists upstream. The equivalent is the Catch2 suite (`-DCUDD_BUILD_TESTS=ON`),
     which wasn't run here because Catch2 is not installed.
   - Open issue #117 (Hopper fuzzing of 4.0.0-rc2, no maintainer reply yet) item 6, an "illegal free in
     `Cudd_SubsetWithMaskVars`", may be CD-127 or CD-033. The other 12 items are not among our reports.
   - Upstream test PRs #64, #92 and #116 also mention a possible defect we have no report for:
     `cuddZddGetCofactors3` reads `permZ[numVarsZ]` when the number of ZDD variables is odd.

## Per report
Evidence "repro: same output" means the report's reproducer gives the same (masked) output on 4.0.0 as on 3.0.0,
where it shows the defect.

| Id | Status on 4.0.0 | Evidence (commit / issue / PR) | Diff applies? | Note |
|---|---|---|---|---|
| [CD-001](CD-001.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes |  |
| [CD-002](CD-002.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes |  |
| [CD-003](CD-003.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes | only the address-dependent "Average length of non-empty lists" line differs |
| [CD-004](CD-004.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-005](CD-005.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-006](CD-006.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-007](CD-007.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-008](CD-008.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-009](CD-009.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-010](CD-010.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-011](CD-011.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes | tests/cuddTable.test.cpp:38-39 assert Cudd_Prime(1) == 1 and Cudd_Prime(2) == 3: our diff breaks them |
| [CD-012](CD-012.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-013](archive/CD-013.md) | FIXED UPSTREAM | 1052018 (PR #23, merged 2025-11-07); issue #25 | no (already fixed) | st_strhash now computes in unsigned and returns val % (unsigned) modulus, so the bin index cannot be negative; repro clean on 4.0.0 ASan/UBSan. Do not send. |
| [CD-014](CD-014.md) | STILL PRESENT | partly fixed: 1052018 (PR #23: st_strhash, MarkCacheHash), 3a41765 (PR #49: array_hash); issue #25 = st_strhash part | partly (only the cuddBddCorr.c hunk) | repro clean on 4.0.0 UBSan (it covers only the 3 fixed functions); CorrelHash (cuddBddCorr.c:441-443) unchanged, source reading. Only the cuddBddCorr.c hunk of the diff still applies: rewrite the report for CorrelHash only. |
| [CD-015](CD-015.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes |  |
| [CD-016](CD-016.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-017](CD-017.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes | PR #61 / tests/mtrGroup.test.cpp:1317-1321 note that the path cannot be tested without the overflow; not fixed |
| [CD-018](archive/CD-018.md) | FIXED UPSTREAM | 2e83c1b (PR #61, merged 2025-11-28) | no (already fixed) | same fix (Mtr_FreeTree(root) before return NULL); LeakSanitizer clean on 4.0.0. Do not send: patch -F3 would insert a second Mtr_FreeTree (double free). |
| [CD-019](CD-019.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-020](CD-020.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-021](CD-021.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-022](CD-022.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes |  |
| [CD-023](CD-023.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-024](CD-024.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-025](CD-025.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes | PR #50 removed the N <= 0 tests (UB noticed); not fixed |
| [CD-026](CD-026.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes | PR #50 removed the N <= 0 / negative c tests (UB noticed); not fixed |
| [CD-027](CD-027.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-028](CD-028.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes |  |
| [CD-029](CD-029.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes |  |
| [CD-030](CD-030.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-031](CD-031.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes |  |
| [CD-032](CD-032.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-033](CD-033.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes | possibly issue #117 item 6 (Cudd_SubsetWithMaskVars) |
| [CD-034](CD-034.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-035](CD-035.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-036](CD-036.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-037](CD-037.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-038](CD-038.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-039](CD-039.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-040](CD-040.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-041](CD-041.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-043](CD-043.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes | possibly related: PR #98 (valgrind uninitialised read in cuddEstimateCofactor; test reduced) |
| [CD-044](CD-044.md) | STILL PRESENT | repro: same output on 4.0.0 (fault injection) | yes for the cudd files; dddmp part n/a | cudd sites unchanged (diff applies after excluding dddmp/); the dddmp/dddmpLoad.c site moved with dddmp to the separate cuddorg/dddmp repository (not checked). |
| [CD-045](CD-045.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-046](CD-046.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes |  |
| [CD-047](CD-047.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-048](CD-048.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-049](CD-049.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-050](CD-050.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-051](CD-051.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-052](CD-052.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-053](CD-053.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-054](CD-054.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes with patch(1) only (blank context lines lack the leading space; git apply rejects it, also on 3.0.0) |  |
| [CD-055](CD-055.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes with patch(1) only (blank context lines lack the leading space; git apply rejects it, also on 3.0.0) |  |
| [CD-056](CD-056.md) | STILL PRESENT | repro: same output on 4.0.0; open PR #45 (unmerged) guards the 1 << (lny-1) shift | yes | PR #45 removes only the undefined shift; with lny = 0 the right-hand side still lands in column 0. PR #45 and our diff touch the same lines (conflict). |
| [CD-057](CD-057.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes |  |
| [CD-058](CD-058.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-059](CD-059.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-060](CD-060.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-061](CD-061.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-062](CD-062.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes with patch(1) only (blank context lines lack the leading space; git apply rejects it, also on 3.0.0) |  |
| [CD-063](CD-063.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes with patch(1) only (blank context lines lack the leading space; git apply rejects it, also on 3.0.0) |  |
| [CD-064](CD-064.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-065](CD-065.md) | STILL PRESENT | repro: still wrong on 4.0.0 (8 sets, expected 2048; 3.0.0 run: 256) | yes | the count varies with addresses, as stated in the report |
| [CD-066](CD-066.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-067](CD-067.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-068](CD-068.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes with patch(1) only (blank context lines lack the leading space; git apply rejects it, also on 3.0.0) |  |
| [CD-069](CD-069.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-070](CD-070.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | no diff |  |
| [CD-071](CD-071.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-072](CD-072.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes | related: PR #59 (uninitialised reads in ddFindNodeHiLo; tests changed) |
| [CD-073](CD-073.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-074](CD-074.md) | STILL PRESENT | repro: heap-buffer-overflow still reported on 4.0.0 (ASan) | yes | only the array_hash overflow (CD-014, fixed by 3a41765) disappeared from the output; PR #81 found the wheel[numvars-1] bug and changed the test instead |
| [CD-075](CD-075.md) | CHANGED | partial fix d49b14d (PR #100, merged 2025-12-04): skip test reads subtables[j+lower] | no (hunk 3: context now j+lower) | subtables[-1] read gone, but 4.0.0 now crashes: the skip leaves out other variables, more subsets than the getMatrix block (sized with size - unused) are stored, and updateEntry overflows the heap (cuddExact.c:836) and then stores through NULL. check.c segfaults at n = 5 (seed 7). 3.0.0 does not crash there. Non-optimal orders: not addressed. Our diff (hunk 3 rebased on j+lower) fixes the crash and the non-optimality on 4.0.0 (n=5: 0/1000, n=6: 0/500, n=7: 0/200). Report must be rewritten for 4.0.0. |
| [CD-076](CD-076.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes | tests/cuddZddSymm.test.cpp:316 requires 1, consistent with the documentation fix |
| [CD-077](CD-077.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes | ~20 upstream tests (cuddZddLin.test.cpp, cuddZddReord.test.cpp) require zddReduceHeap(LINEAR[_CONVERGE]) == 1: option 1 breaks them, option 2 (map to sifting) does not |
| [CD-078](CD-078.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-079](CD-079.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-080](CD-080.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-081](CD-081.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-082](CD-082.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-083](CD-083.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-084](CD-084.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-085](CD-085.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-086](CD-086.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | no diff |  |
| [CD-087](CD-087.md) | STILL PRESENT | repro: same checks fail on 4.0.0 | yes with patch(1) only (blank context lines lack the leading space; git apply rejects it, also on 3.0.0) | DebugCheck details differ (address-dependent); PR #72 removed timeout tests for similar leaks/uninitialised reads |
| [CD-088](CD-088.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | no diff |  |
| [CD-089](CD-089.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-090](CD-090.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-091](CD-091.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-092](CD-092.md) | STILL PRESENT | source: cuddSubsetHB.c identical in 4.0.0 | yes | source-only report |
| [CD-093](CD-093.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-094](CD-094.md) | STILL PRESENT | repro: dumps still differ between runs on 4.0.0 | no diff | the output is address-dependent by nature (the defect) |
| [CD-095](CD-095.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-096](CD-096.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-097](CD-097.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-098](CD-098.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-099](CD-099.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-100](CD-100.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-101](CD-101.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-102](CD-102.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-103](CD-103.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-104](CD-104.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-105](CD-105.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-106](CD-106.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-107](CD-107.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-108](CD-108.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-109](CD-109.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-110](CD-110.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-112](CD-112.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-113](CD-113.md) | STILL PRESENT | repro: same output on 4.0.0 | yes | tests/cuddObj.test.cpp comments out the DiffConst/IteConstant/EvalConst C++ tests because they segfault (not diagnosed upstream) |
| [CD-114](CD-114.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-115](CD-115.md) | STILL PRESENT | repro: same output on 4.0.0 | yes | C++ Hamming test commented out upstream (tests/cuddObj.test.cpp:2080) |
| [CD-116](CD-116.md) | STILL PRESENT | repro: same output on 4.0.0; PR #32 gives the same diagnosis | yes | upstream comments out the tests; no fix |
| [CD-117](CD-117.md) | STILL PRESENT | repro: same output with 4.0.0 nanotrav | yes | nanotrav is in extras/nanotrav, not built by the default CMake build; built here with the 3.0.0 dddmp sources |
| [CD-118](CD-118.md) | STILL PRESENT | repro: same output with 4.0.0 nanotrav (ASan) | yes | nanotrav built by hand (see CD-117) |
| [CD-119](CD-119.md) | STILL PRESENT | repro: same output with 4.0.0 nanotrav | yes | nanotrav built by hand (see CD-117) |
| [CD-120](CD-120.md) | STILL PRESENT | source: ntr.c identical in 4.0.0 | yes | source-only report |
| [CD-121](archive/CD-121.md) | CHANGED | tests/legacy/cplusplus/test_obj.test.in and test.out identical to 3.0.0 | yes | the autotools test script is kept under tests/legacy/ but the 4.0.0 CMake build no longer runs it; low value now |
| [CD-122](CD-122.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-123](CD-123.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes with patch(1) only (blank context lines lack the leading space; git apply rejects it, also on 3.0.0) |  |
| [CD-124](CD-124.md) | CHANGED | dddmp/ removed from cuddorg/cudd 4.0.0 (still in 3.0.0 / main) | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access). Reproducer still fails on 3.0.0. |
| [CD-125](CD-125.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-126](CD-126.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-127](CD-127.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes | possibly issue #117 item 6 (open; fuzzer: illegal free() in Cudd_SubsetWithMaskVars) |
| [CD-128](CD-128.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-129](CD-129.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-130](CD-130.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-132](CD-132.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes | related: PR #59 (uninitialised reads in ddFindNodeHiLo; tests changed) |
| [CD-133](CD-133.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes |  |
| [CD-134](CD-134.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes | related: PR #32 / #69 (use-after-free in tests calling SetTree with a manager-owned tree; treated as misuse) |
| [CD-135](CD-135.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-136](CD-136.md) | STILL PRESENT | repro: same assertion failure on 4.0.0 (DD_DEBUG builds of both) | no diff |  |
| [CD-137](CD-137.md) | STILL PRESENT | repro: same valgrind reports with 4.0.0 nanotrav | yes | nanotrav built by hand (see CD-117) |
| [CD-138](CD-138.md) | STILL PRESENT | repro: same output with 4.0.0 nanotrav | yes | extras/nanotrav/tests runs -shortpaths bellman without comparing output |
| [CD-139](CD-139.md) | STILL PRESENT | repro: same ASan report with 4.0.0 nanotrav (bnet.c line numbers +1) | yes | nanotrav built by hand (see CD-117) |
| [CD-140](CD-140.md) | STILL PRESENT | repro: same crashing malloc numbers with 4.0.0 bnet.c | no (context changed by 1052018) | diff context changed by 1052018 (newnode->name = net->inputs[...]); needs rebasing |
| [CD-141](CD-141.md) | STILL PRESENT | repro: same valgrind report with 4.0.0 nanotrav | yes | nanotrav built by hand (see CD-117) |
| [CD-142](CD-142.md) | STILL PRESENT | repro: same output with tests/legacy/cudd/testcudd.c of 4.0.0 | yes | testcudd is no longer built or run by the 4.0.0 CMake build |
| [CD-143](CD-143.md) | CHANGED | dddmp/testdddmp.c removed from cuddorg/cudd 4.0.0 | n/a (dddmp removed) | dddmp moved to the separate repository cuddorg/dddmp (fetched by nanotrav's CMake); not checked (outside the allowed access) |
| [CD-144](CD-144.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-145](CD-145.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-146](CD-146.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes |  |
| [CD-147](CD-147.md) | STILL PRESENT | repro: same output on 4.0.0 (ASan/UBSan) | yes | related: PR #59 (LAZY_SIFT + SetPairIndex fail under sanitizers; tests simplified) |
| [CD-149](CD-149.md) | STILL PRESENT | repro: same output on 4.0.0 (plain) | yes |  |
| [CD-151](CD-151.md) | STILL PRESENT | repro: same output on 4.0.0 | yes | count varies with addresses (128 vs 129 in the report) |
