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

(Correction: the entry above was written at 2026-12-14T02:55Z, not 03:10Z. From now on headers come from `date -u`.)

## 2026-12-14T03:05Z  agents back; two core-fixes

- Helper agents' results (A: st/mtr/util; B: epd/apa/cuddUtil; C: read,
  harwell, levelq, init, export; priority and ZDD prints already covered by
  G1b / AUDITZ).
- core-fix 26957ab: Mtr_ReadGroups: \v is white space for fscanf, flag token
  stops at NUL. Test fails before the fix.
- core-fix 14d16a7: %lf in addRead/Harwell: hex floats and dangling
  exponents as glibc (probed glibc myself: "0x." = 0, "0x" fails, "0x.p1" = 0
  leaving "p1", "0xp1" fails). Fuzz test vs glibc: 60k cases x 5 salts.
- audit7_util out-of-nodes sweep: SubsetWithMaskVars excluded (C uses
  Cudd_Support/Cudd_Cofactor results unchecked: NULL deref, new C defect);
  PickArbitraryMinterms failures leave CD-003 key-count noise, same in C and
  Rust. Two test bugs of mine on the way (ClassifySupport cubes and
  PickArbitraryMinterms results are returned unreferenced).
- Documented, not fixed (C UB / exits / misuse / harmless): see PROGRESS
  Deviations/V-audit7.

## 2026-12-14T03:24Z  two more core-fixes; PROGRESS

- core-fix 1571204: cstringstream keeps capacity apart from inUse (old bytes
  come back after shrink/clear + grow), copy = strncpy, string = C string,
  append = strlen. C lockstep on random op sequences (my first version read
  uninitialised C bytes: only grow within bytes ever written).
- core-fix 72923d1: util_file_search / check_file use the fopen mode (the
  library is built without UNIX). Lockstep on plain/read-only/missing files.
- PROGRESS: V-audit7 row, Deviations/V-audit7 (3 new C-defect candidates:
  SubsetWithMaskVars NULL derefs, ApaPrintExponential carry, MakeGroup
  duplicate), 4 Design-issue entries. Gates running.

## 2026-12-14T03:33Z  done

Gates: build/doc 0 warnings; workspace 368 passed; difftest + support-difftest
at salt 717171: 84 passed. PROGRESS log line written. cargo clean next, then
the report.
