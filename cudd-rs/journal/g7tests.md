# g7tests journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (18:12, 18:25, 19:40, 19:50 events), PROGRESS.md
(G7-tests row, "Golden tests", Integration log g7tests, Log) and `git log trans-v2-g7tests`.
No journal was kept. Times UTC.

## Role
G7-tests: faithful ports of testcudd.c and testextra.c (crate `ctests`) and a golden runner that
reproduces `test_cudd.test.in` (sed filter + `diff -b`).

## Time span, branch, merge
- 18:12-18:25 first round (213k tokens, 18 min); resumed 19:40, done 19:50 (959e818; roster 232k).
- Merged 3dedfcb (20:17).

## Numbers
- testcudd vs r7x8.1.out 319/319 identical; testextra 31/31 (26/31 until G4a).
- testcudd output identical to C for every reorder method (`-a 0,2..17`), autodyn `-D`, and 25 option sets.
- The runner passes on the C binaries first (self-test with a planted difference).

## Findings
- Core bug: a self-unregistering timeout handler gets reinstalled (no golden impact); fixed by
  corefix1 (a12f7ad, regression test timeout_handler).

## Problems
- Its merge of trans-v2 (959e818) dropped 18 G4a design-issue lines from PROGRESS.md; the
  integrator's 3dedfcb did not notice; nanotrav restored them (MANAGER 21:55).
- The trial-merge worktree left uncommitted work; the manager saved it as a patch before cleanup.

## Lessons
- Run the golden runner on the C binary first, so the filter itself is validated.
