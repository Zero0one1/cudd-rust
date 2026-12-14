# AUDITR journal (reviewer: reordering algorithms C vs Rust, line by line)

Status line: see the latest entry. Worktree .temp/wt/auditr, branch trans-v2-auditr.

## 2026-12-14T02:18Z start
Plan: side-by-side audit of cuddSymmetry/Linear/Group (me), Window/Exact/Genetic/Anneal
(sub-auditor A), cuddReorder non-core + Interact + mtrGroup/mtrBasic (sub-auditor B).
Suspects -> deterministic lockstep difftests (difftest/tests/audit_reorder.rs) -> core-fix commits.
Not reading PROGRESS.md until the review is done.

## 2026-12-14T02:38Z progress
- Me: cuddSymmetry.c (all 14 fns), cuddLinear.c (all 14), cuddGroup.c (all 26 incl. DD_STATS-only) audited
  line by line: faithful except Cudd_MakeTreeNode's MTR_MAXHIGH check (signed in port) -> FIXED 7f1ae3d.
- Sub-auditor A (window/exact/genetic/anneal): no defined-behaviour divergence; C UB only
  (exact cols*rows int overflow >=29 vars; genetic wheel[numvars-1] past end when popsize<numvars,
  incl. default popsize cap 120 for >120 vars; window conv2 self-recursion).
- Sub-auditor B (reorder non-core, interact, mtr): hook snapshot (already PENDING), Mtr_ReadGroups
  tokenising ('\v' separator, embedded NUL), C asserts vs debug_assert!.
- Found by lockstep: ddWindowConv2(high==low): reference gcc -O2 build DELETES the infinite
  self-recursion and returns 1 (objdump of libcudd.a); port returned 0 -> ReduceHeap 0. FIXED.
- Tests: difftest/tests/audit_reorder.rs (MakeTreeNode, extreme params x19 methods, linear >64 vars,
  termination callback at every poll (295 runs), one-level partial group).
- Lesson: one-level ranges hang RANDOM/ANNEALING/GENETIC in C too; a test with them ran into the
  1500 s timeout (background, left to expire).
Next: Mtr_ReadGroups '\v'/NUL lockstep; then PROGRESS.md comparison.
