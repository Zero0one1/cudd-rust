# DEFECTS journal (append-only)

Now: assembling C_DEFECTS.md from the five forks' entries, then harmonising, run_all gate and commits.
Up to: 121 IDs catalogued (CD-001..CD-123, CD-045/CD-062 unused), reproducers written by forks A-E.

## 2026-12-14 01:54 UTC — plan and progress so far

- Plan: mine PROGRESS.md (Deviations, Design issues, log), DESIGN.md, spec/REPORT.md, spec/AMBIGUITIES.md,
  verif-san/REPORT.md, verif/REPORT.md, verif/MUTATION_REPORT.md §6, verif_c_defects.rs, source comments, and the
  unmerged branches trans-v2-gaps / trans-v2-panic / trans-v2-spec3 (read-only via git show) plus the scratch probes
  of spec3 and panic. Deduplicate into one ID list (scratch-defects/PLAN.md), one reproducer per defect under
  c_defects/repro/, harness c_defects/run_all.sh (header directives build/args/env/timeout/expect/skip; builds
  plain, ASan+UBSan via .temp/cinstall-san, or C++).
- Harness written and checked on three sample reproducers (cd025 plain self-check, cd031 ASan, cd064 crash in a
  forked child via repro.h).
- Five forks did reproducers + entries by section (A core/support, B BDD, C ADD/ZDD, D reorder/approx/export,
  E dddmp/C++/nanotrav). Results reported: A 23/23 verified; B 19 verified, CD-042 not reproduced, CD-044
  source-only; C 26 verified, CD-073 source-only; D 20 verified, CD-090/094 source-only, CD-091 not reproduced;
  E 23 verified, CD-113 not reproduced, CD-105/120/122 source-only.
- Dead ends / corrections found by the forks: CD-027 V-panic claim (c-1/c+1 overflow) is not a C defect (C returns
  at the terminal case first); the real C defect there is N = 31 (`1 << N`). CD-035 (CharToVect after reordering),
  listed as "not reproduced in C" by the mutation study, does crash C with autodyn. CD-042 (clipping results vary
  with ASLR) did not show in 2000 calls. CD-111 root cause is CNF id 1 used for both the constant and a variable,
  not the order. CD-063 ends in a GC abort, not only a DebugCheck failure.
- Lesson: cudd.h declares the MtrNode API only when mtr.h is included first; with -w an implicit declaration
  truncates the pointer and a "crash" can be fake. Harness gets -Werror=implicit-function-declaration.
