# g3fix journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (22:05, 21:45, 21:55, 22:10, 22:35, 22:45 events),
PROGRESS.md (Integration log g3fix x3, Deviations/G3-add "Failure inside an operator's terminal case",
Log) and `git log trans-v2-g3fix`. The g3 agent was resumed on worktree wt/g3fix. Times UTC.

## Role
Fix the mutation-study finding: `Cudd_addApply(Cudd_addMinus)` with a reordering inside the call.
C reads a failed terminal case (NULL) as "not terminal" and recurses with stale levels: C segfaults
(`verif/minus_reorder.c`), the faithful port returned wrong ADDs.

## Time span, branch, merge
- Launched 21:28 (MANAGER roster). Three submissions: 5e4a7df (held), 93c7030 (held), 2b7788e
  (merged a7fd7a3, 22:35). Branch commits 21:37-22:30.

## What was done
- `AopTerm` (Terminal / NotTerminal / Failed) in add_apply.rs; NULL on Failed so the `reordered`
  retry loop recomputes. Regression test `oracle_g3_reorder` (sifting forced inside each of the 16
  operators and Log; fails on the old code).
- Narrowed after hold 1: a failed negation counts as failure only after a reordering or for a constant
  G; otherwise C's "not terminal, continue" is kept (C can return a correct result with
  CUDD_TERMINATION set).
- New difftest `minus_termination_g3` (C in child processes, fire-once termination callback).
  After hold 2, it uses the soft counter rule on captured states (`check_counters_soft_states`).

## Numbers
- minus_termination_g3: 7,475 cases at 5 salts x10; 1,225 finish correct with CUDD_TERMINATION set;
  25 C segfaults (Rust returns NULL). Integrator: salts 79003/79301/79302 at x50/x50/x20 green.
- difftest_g3 seeds 9400-9599 x2000: 200/200 agree with C; integrator 793001-793200: 200/200.

## Findings
- New C defect: `cuddUniqueConst` increments `keys`/`constants.keys` before `cuddAllocNode`; a failed
  allocation leaves them one too high (kept; C_DEFECTS CD-003 merges it with the ZDD case).

## Holds
1. The fix changed behaviour where C is defined (timeout/termination without reordering).
2. The new test compared hard counters strictly; C's address-hashed cache got fewer hits at salt
   79003 case 1509 (slots C 672 vs Rust 688).

## Lessons
- "Fix only where C is undefined" needs care: the same NULL means failure in one context and a
  legitimate continuation in another.
- Every new difftest must use the shared soft rule (added to COMMON.md at 22:30).
