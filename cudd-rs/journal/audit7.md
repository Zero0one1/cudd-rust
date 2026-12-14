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
