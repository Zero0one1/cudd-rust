# support journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (roster, events 16:48-17:10), PROGRESS.md
(Integration log entries for trans-v2-support, P0-support row, Deviations/P0-support, Log) and
`git log trans-v2-support`. The agent kept no journal. Times UTC.

## Role
P0-support: port of st/, mtr/, epd/, util/ (incl. `util::cfmt` C printf formatting and
`util_qsort`) and cuddApa, plus the `support-difftest` crate against libcudd.a.

## Time span, branch, merge
- 16:20-17:05 (MANAGER roster: 374k tokens). First report 16:48 (347k tokens, 28 min); review-fix
  round 27k tokens (MANAGER 17:05).
- Branch `trans-v2-support`, 6 commits 16:38-17:01, tip 8f3d0d5.
- First integrator audit of 7e93ef0: **held**. Second audit of 8f3d0d5: merged as 02a90a8 (17:03).

## What was done / numbers
- testst 5/5; testmtr matches `mtr/test.out` (PROGRESS P0-support row).
- Difftests at committed seeds and at salts 1/2/3/77 x10: per salt st 1200 tables / 114,000
  iteration-order comparisons, mtr 450,000 tree comparisons, 30,000 ReadGroups inputs, epd 4.0M ops,
  apa 600,000 cases, util_qsort 200,000 arrays, printf 2.0M values (PROGRESS Log).
- Integrator re-run with salts 4711 and 987654321 at scale 10: all green; 29/29 tests (PROGRESS).
- Coverage after the apimap fix: P0-support 130/139; the 9 missing are documented skips
  (EpdAlloc/EpdFree, st_free_*, util_pipefork, MMalloc family).
- Mutation checks in its own log: injected bugs in st rehash, mtr MakeGroup/ReorderGroups/SwapGroups,
  epd IsNanOrInf, apa rounding, util_qsort thresholds all detected.

## Findings
- C defect (first of the project): `Mtr_ReadGroups` `fscanf("%s")` overflows `char attrib[33]`;
  gcc -O2 removes the `strlen > 32` check, so the C binary accepts 33-36 char tokens that the source
  rejects. Found by the integrator's fresh salt 1 (case 1046), not by the author's fixed seeds.
  Rust follows the source; the difftest skips such inputs.
- Other C defects documented under Deviations/P0-support: st_delete stale pointer with reorder_flag,
  Mtr_FindGroup NULL dereference, EpdGetString NULL dereference, ApaPrintExponential negative
  precision OOB read. Later the SAN agent found the `st_strhash` INT_MIN case (core-fix e6a6db0 by
  the integrator).

## Holds and fixes
- Hold reasons (MANAGER 17:05): the UB case above; seeds not overridable. Fix round: skip such
  inputs, document the deviation, `CUDD_DIFFTEST_SALT`/`CUDD_DIFFTEST_SCALE`, no panic for negative
  precision in `apa_print_exponential`.

## Lessons
- Fresh-seed re-runs by a separate agent pay off at once; seeds must be overridable (MANAGER
  Lessons, verification).
- The compiled C binary is not the spec: where C has UB, the binary and the source disagree, and a
  faithful port follows the source.
