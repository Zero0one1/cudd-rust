# DEFECTS journal (append-only)

Now: done (awaiting integrator). C_DEFECTS.md has 121 entries; run_all.sh 111 passed / 0 failed / 1 skipped.
Up to: final report sent to the manager.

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

## 2026-12-14 02:25 UTC — catalogue assembled

- Harness made strict: -Werror=implicit-function-declaration (the mtr.h-before-cudd.h trap). All reproducers still
  pass: 111 passed, 0 failed, 1 skipped (binary-code Unused bit: valgrind sees nothing in the reference build).
- IDs renumbered to a contiguous CD-001..CD-121 (CD-045 and CD-062 of the plan were never assigned; every plan id
  >= 46 moved down by 1, >= 63 by 2). Reproducers renamed with git mv, ids in their text rewritten, run_all re-run.
- C_DEFECTS.md generated from the per-defect fragments (scratch-defects/entries2, build_md.py): intro (sources,
  how to reproduce, status/category/severity definitions, duplicates merged, corrections to earlier notes), summary
  table, detailed entries in ten sections. Counts: 111 VERIFIED, 3 NOT REPRODUCED, 7 SOURCE-ONLY; high 15,
  medium 39, low 67.
- trans-v2-gaps was merged into trans-v2 (08e76c6) meanwhile: its test references now point at trans-v2 paths.
- PROGRESS.md: V-defects row and log line (append only). No library or Cargo change (diff vs merge base: only
  C_DEFECTS.md, PROGRESS.md, journal/, c_defects/).
- Lesson: forked agents per section with a fixed ID plan, one header-directive harness and per-ID fragment files
  merged without conflicts; the forks' re-verification corrected five earlier claims (see C_DEFECTS.md).
