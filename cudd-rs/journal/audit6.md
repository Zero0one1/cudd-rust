# AUDIT6 journal (independent audit of cudd::obj and capi)

Status line: started; reading briefs. Plan: (1) capi unsafe review + C edge-case tests,
(2) obj infra (refcount/pending/Drop/transfer/errors/Cudd members) + property test with
live-refcount invariant, (3) helper agent audits DD-level members vs cuddObj.cc (read-only).

## 2026-12-14 02:52 UTC
- Worktree /utils/trans_proj/.temp/wt/audit6, branch trans-v2-audit6 at 29083ec.
- Spawned a read-only helper for BDD/ADD/ZDD/ABDD member mapping (probe file
  cudd/tests/obj_audit6_probe.rs, uncommitted until reviewed).

## 2026-12-14 03:13 UTC
Status: capi fixes committed (7bda356, 237267a, valgrind script), obj reader fix a771db5.
Findings so far:
- capi vars_out (Cudd_addRead/bddRead/addHarwell) realloc'd half the pointer array: heap
  overflow, found by valgrind on t_extra (run_diff identical outputs hid it). Fixed + test.
- capi side tables (timeout handler, OOM callback, app hook, MtrNode map) survived Cudd_Quit;
  Cudd_UnregisterOutOfMemoryCallback didn't record Cudd_OutOfMemSilent; Cudd_ReadTimeoutHandler
  returned NULL inside the running handler. Fixed + tests (capi/tests/audit6.rs, t_audit6.c).
- C defect (new): dd->hooks (application hook) never initialised by Cudd_Init (valgrind
  "uninitialised value" at Cudd_ReadApplicationHook on a fresh manager).
- C defect (new): Cudd_SolveEqn leaks the partial solutions G[j] stored by deeper recursion
  when cuddSolveEqnRecur fails (retry after reordering): C CheckZeroRef 70 after 60 calls
  with autodyn, 0 without; the Rust port gives exactly 70 too (scratch-audit6/solve).
- obj Cudd::add_read/bdd_read/harwell leaked (C++ bug): fixed.
- Helper audit of 244 DD-level members: no mapping/operator/cross-manager bug; rediscovered
  the queued-ref-vs-direct-deref bug (trans-v2-panic e0db32f) and SolveEqn n>|Y| abort
  (trans-v2-panic).
- Exact refcount invariant must flush the death row (Cudd_DelayedDerefBdd) first: a first
  version "found" a leak in AndAbstract that was the death row.
Next: termination-callback re-entrancy (soundness), SolveEqn lockstep in t_audit6, Cudd members.

## 2026-12-14 03:34 UTC
Status: DONE. Gates: workspace 0 warnings, 378 passed/0 failed/63 ignored; doc 0 warnings;
run_diff 8/8 identical; run_upstream as baseline (testobj golden quirk only); run_valgrind 8/8.
Also: t_audit6 SolveEqn lockstep (C 70 = Rust 70); capi lib.rs documents termination-callback
re-entrancy (formal aliasing UB) and the container-of offset in hook trampolines.
Not done: C++ lockstep of the random obj sequence (Rust-only exact invariant instead);
Harwell reader tested only through the shared read_matrix path; generated.rs reviewed by
pattern (generator templates) not function by function.
Lesson: run_diff (output equality) cannot see heap corruption; valgrind found the realloc bug at once.
