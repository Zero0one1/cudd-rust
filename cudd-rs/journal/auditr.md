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

## 2026-12-14T02:55Z done (status: finished; nothing pending)
- 3rd fix: Mtr_ReadGroups C isspace ('\v') + NUL-terminated flags (393fb74).
- More sweeps: autodyn extreme params (150 reorderings), group trees + bindVar for 18 methods.
  RANDOM_PIVOT excluded from grouped sweep: C's missing '+ lower' (cuddReorder.c:605) breaks groups,
  C asserts mtrGroup.c:648 (same assert g1b-assert skips in its harness).
- Gates: workspace 353 passed / 0 failed / 31 ignored, 0 warnings; difftest+support-difftest with
  SALT=914273: 83 passed; cargo doc 0 warnings.
- PROGRESS.md (after the review): G2 Deviations already had ddWindowConv2 (wrong: said C recurses;
  reference build returns 1), genetic wheel (user popsize only), exact subtables[-1]/matrix overflow.
  Newly documented: one-level hangs, RANDOM_PIVOT BDD quirk, popsize cap 120 => UB at >120 vars,
  exact cols*rows int overflow, Mtr asserts vs debug_assert!, SetTree(dd->tree) UAF.
- Coordinator FYI: COV edits window.rs:257 (different hunk from my 9e50f77, at ~150) - merge should be clean.

## 2026-12-14T03:47Z follow-up: integrator failure at SALT=85002
- 85002: C assert cuddLinear.c:156 (Cudd_ReadLinear size==linearSize) from the shared harness, in
  grouped_bound_extreme for LINEAR* with only fixed leaf groups (linear sifting never runs; internal
  nodes use GROUP_SIFT, cuddGroup.c:317). Config skipped in the test, with comment.
- 31337/4096: SIGSEGV in one_level_partial_group, only after other tests (heap-dependent). valgrind:
  ddWindowConv2(low,low) in libcudd.a writes events[0] into malloc(0) (cuddWindow.c:252/258).
  C no longer run for WINDOW*_CONV there; Rust-only check (ret 1, unchanged). Fix 9e50f77 kept
  (matches the reference control flow); doc comment notes the heap write.
- Verified: 85002, 31337, 770011, 4096, 123457, 600613 single-thread + 85002 parallel: 7/7.
  valgrind one_level: 0 errors.
