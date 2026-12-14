# flakefix journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (20:50, 21:15, 21:55, 22:10, 22:35 events),
PROGRESS.md (Integration log flakefix x2, Log entries flakefix and flakefix v2) and
`git log trans-v2-flakefix`. The g5 agent was resumed on wt/flakefix. No journal was kept. Times UTC.

## Role
Make the g1b/g5 small-table lockstep harnesses deterministic: they compared C's address-dependent
keys/dead strictly and failed about 3/5 runs at salt 70909.

## Time span, branch, merge
- Launched 20:48. 4cf7c2c (21:15) **held**; 537f27d resubmitted (22:03), merged 428e9f4 (22:15).

## What was done
- Shared helpers in `difftest/src/lib.rs`: `check_counters_soft` (a counter difference is accepted
  only when the cache statistics differ, the live measure, size and order are equal and DebugCheck
  is clean; afterwards the live measure stays strict) and `soft_gc_result`.
- v2 after the hold: the live measure is `Cudd_CheckZeroRef` instead of `keys - dead`.

## Numbers
- v1: 20/20 runs at salt 70909 x3. v2: 10/10 at salts 74001 and 70909, 2/2 at 271828; 323 tests.
- Leak injections still caught (BuildSubsetBdd then-branch, CheckZeroRef 1272 vs 1273; integrator:
  cuddCProjectionRecur deref caught 3/5).

## Hold (integrator)
- `keys - dead` also counts nodes left at ref 0 that were never counted dead; GC removes them, so after
  GC timing differs it is not a live measure (salt 74001 seed 74001106: 26566 vs 26612, CheckZeroRef
  26563 on both sides).

## Findings
- Pre-existing flake left for g1b-flake: `Cudd_MinHammingDist` at salt 271828 (C 3, Rust 2).

## Lessons
- A soft rule must name an exact invariant that still catches leaks, and must be validated by
  injecting a leak. The rule became a COMMON.md requirement for every difftest (22:30).
