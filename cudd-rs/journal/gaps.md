# gaps journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (21:30, 22:35, 23:00-01:25, 02:00 events),
PROGRESS.md (V-gaps row, "V-gaps: C defects kept", Integration log gaps, Design issues, Log) and
`git log trans-v2-gaps`. No journal was kept (the journal rule came at 01:50). Times UTC.

## Role
V-gaps: tests for the gaps the mutation study left: fault injection on error paths, cache contract,
untested ZDD paths, `memory_in_use`, clipping ref balance, and a re-run of the survivor list.

## Time span, branch, merge
- Launched 21:30 (real clock), done by 01:25 (197k tokens). Commits 21:31-23:01, tip 37d81d9.
  Merged 08e76c6 (01:42) with integrator fix cd6ac49 (semantic conflict with g3fix's new test).

## Numbers
- Fault injection (`difftest/tests/fault_injection.rs`): allocation failure at every point of 60
  operations, C and Rust in lockstep: 2,319 out-of-nodes cases + 177 max-memory cases, C == Rust on
  outcome, error code, counters, CheckZeroRef, DebugCheck/CheckKeys. Reordering out of memory for 15
  methods (Rust only).
- `memory_in_use_wo_cache` promoted to a hard difftest counter.
- Cache contract for 39 more ops; ZDD set-family oracle with 51 GCs; Cudd_PrintInfo text (36/48 lines exact).
- Clipping AND/AndAbstract: per-call CheckZeroRef balance; 4 injected missing derefs now caught by
  both lockstep_g1b and oracle_g1b (before: lockstep caught none).
- Mutation re-run: 237 of 255 placeable mutants killed (was 206/256); 18 survivors, all equivalent; M170
  cannot be placed.
- Integrator: an injected `cuddBddAndRecur` leak is caught only by `fault_injection` (a real gap closed);
  345/345 tests at merge.

## Findings (6 C defects, kept and compared)
- addApply constant-operator OOM: C SIGSEGV (port overflows its stack).
- `cuddUniqueInterZdd`/`cuddUniqueConst` count keys before allocation.
- TimesPlus and zddDivide leak references on allocation failure.
- `cuddSwapInPlace`/`cuddLinearInPlace` out of memory: no rollback.
- `cuddDestroySubtables` not transactional.
- +inf + -inf gives a fresh NaN constant each time.

## Problems
- Left a self-matching `pgrep` wait loop running for hours (MANAGER 01:50).

## Lessons
- Test-only fault hooks behind a feature (`fault-injection`, off by default) let both sides be driven
  through the same failure points without changing normal builds (checked with `cargo tree`).
