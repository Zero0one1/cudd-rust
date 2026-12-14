# AUDIT7 journal (branch trans-v2-audit7, worktree .temp/wt/audit7)

Status (top lines = where I am): starting. Plan: (1) side-by-side read of
the support libraries (st, mtr, epd, util) and the remaining cudd files
(cuddUtil rest, cuddApa, cuddRead, cuddHarwell, cuddLevelQ, cuddInit,
cuddExport, cuddPriority if uncovered, cuddZddUtil prints if AUDITZ
skipped them), by 3 read-only helper agents plus my own checks; (2) lockstep
tests against C for the entry points no test reaches (PickOneMinterm/Cube,
CountPathsToNonZero, AverageDistance, VectorSupport, IndicesToCube,
st_gen_int, Mtr_PrintGroups, ...) in difftest/tests/audit7_support.rs;
(3) core-fix for real bugs after checking PENDING_FIXES.md and C_DEFECTS.md
(cite CD ids); (4) PROGRESS "V-audit7" row; report.

## 2026-12-14T03:00Z  start

Base 29083ec (trans-v2 with spec3 and defects). Existing C lockstep for the
support libraries: support-difftest/tests/diff_{st,mtr,epd,apa,util}.rs.
grep of difftest/support-difftest/ctests/capi for uncovered entry points:
Cudd_PickOneMinterm, Cudd_PickOneCube, Cudd_CountPathsToNonZero,
Cudd_AverageDistance, Cudd_VectorSupport, Cudd_IndicesToCube, st_gen_int,
Mtr_PrintGroups have 0 hits.
(Correction: the start entry above was written at 02:51Z, not 03:00Z.)

## 2026-12-14T03:10Z  audit7_util.rs

Three read-only helper agents are reading side by side: (A) st, mtr, util;
(B) epd, cuddApa, cuddUtil; (C) cuddRead, cuddHarwell, cuddLevelQ,
cuddInit, cuddExport, cuddPriority (if uncovered), cuddZddUtil prints (if
AUDITZ skipped them).
New test difftest/tests/audit7_util.rs: 4 BDDs (and complements) and 3
ADDs per seed; CountPathsToNonZero, CountLeaves, CountMinterm/Density at
nvars in {0,1,N-3,N+5,1000,1100,2100,-3}, SupportIndices/SupportIndex,
EstimateCofactorSimple, FirstCube/NextCube, FirstNode/NextNode order,
BddToCubeArray, SharingSize, VectorSupport*, IndicesToCube (duplicates),
ClassifySupport, CubeArrayToBdd, bdd/addComputeCube (phase and NULL);
Srandom with 0, negative, INT_MIN, INT_MAX seeds. All equal to C: 8360
results at default, 83600 at scale 10 for salts 1, 2, 3, 77.
Dead end: a C segfault in Cudd_DebugCheck came from my test dereferencing
the (unreferenced) ClassifySupport cubes; fixed in the test.
