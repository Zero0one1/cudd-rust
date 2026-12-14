# DEFECTS journal (append-only)

Now: round 2 done (branch trans-v2-defects2): C_DEFECTS_R2.md, 34 reproducers, 20 pinning tests; awaiting fold-in.
Up to: report sent to the manager (05:45 UTC deadline).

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

## 2026-12-14 05:05 UTC — round 2 (late-audit candidates CD-122..CD-147, STRESS map)

- Fresh worktree .temp/wt/defects2 (trans-v2-defects2 from origin/trans-v2 4cec0b9; round 1 already merged there).
  Scratch .temp/scratch-defects2/ (PLAN2.md, entries/, assemble/, cargo target).
- Four forks (r2f1 122-128; r2f2 129-136; r2f3 135, 137-143; r2f4 144-147 + AUDITC2 + STRESS's 14 items), same
  conventions as round 1; per-ID fragments assembled into C_DEFECTS_R2.md (separate file to avoid SYNTH conflicts).
- Results: 24 of SYNTH's 26 VERIFIED, CD-131 DUPLICATE of CD-130, CD-140 REFUTED (FREE nulls the pointer; memset
  part source-only); sub-items CD-124(c) refuted (port-only), CD-142(d) not reproduced. STRESS: 10 duplicates (SYNTH
  right except NonSimCompose-reordering, which is CD-148 not CD-145), new CD-149 and CD-151 verified, CD-148 and
  CD-150 not reproduced. AUDITC2 GC veto = CD-087 (reproduced).
- run_all.sh gained a `debug` build kind (CUDD_DEBUG_PREFIX, from c_defects/build-c-debug.sh) for CD-136; round-2
  reproducers: 32 passed, 0 failed, 2 skipped (the two not-reproduced probes).
- Pinning tests: cudd c_defects_r2_f1/f2/f4 (8+3+2), ctests c_defects_r2_f3 (3), nanotrav c_defects_r2_f3 (4): all
  pass, no warnings.
- Lessons: run_all's default CD_OUT pointed at round 1's scratch; forks must set CD_OUT. Valgrind is needed for four
  nanotrav/test-program reproducers. A candidate's evidence "C and port agree" still needs a C run: three claims
  (CD-124a, CD-130 hang, CD-140 UAF) changed on re-verification.


## 2026-12-14 05:56 UTC — round-2 test race fix (branch trans-v2-defects3)

- nanotrav/tests/c_defects_r2_f3.rs: bellman, empty_sink and options_file wrote cnt_2.blif into one shared
  CARGO_TARGET_TMPDIR directory in parallel, so a nanotrav could read a file another test had just truncated
  (bellman failed ~2 in 5 runs). Each test now has its own subdirectory (nanotrav_c_defects_r2_f3/<test>);
  ctests' scratch dir renamed ctests_c_defects_r2_f3 (CARGO_TARGET_TMPDIR is workspace-wide). cudd r2 tests
  write no files. Verified: 10 parallel runs of the nanotrav test, 10/10 green; ctests 3/3.
- Lesson: tests that share CARGO_TARGET_TMPDIR need per-test file names.
