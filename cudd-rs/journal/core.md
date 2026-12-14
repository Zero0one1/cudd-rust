# core journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14. The core agent kept no journal (the journal rule dates from
MANAGER 01:50). Sources: MANAGER.md (roster, events 16:48-18:38), PROGRESS.md (Integration log,
P0-core row, Deviations/P0-core, Log), `git log trans-v2-core`, `trans-v2-corefix1`, `trans-v2-corefix2`.
Times are UTC. Git commit times are used where MANAGER event labels disagree.

## Role
P0-core plus P0-test: the core of the faithful port: cuddInt.h types, cuddInit, cuddTable (unique
table), cuddRef, cuddCache, cuddCheck, cuddAPI (manager/variables/refs), cuddBddIte, the core subset
of cuddUtil, and cuddLCache (moved into P0 after the API map, MANAGER 16:52). Also the `difftest`
crate (lockstep C-vs-Rust random sequences against libcudd.a) and the oracle helpers
(`assert_invariants`). Resumed twice as a core-fix agent (corefix1, corefix2).

## Time span, branches, merges
- Launched 16:20, finished 17:27 (MANAGER roster: 380k tokens, 65 min; the first report at 17:15
  was 138k tokens, 52 min, 10 commits).
- Branch `trans-v2-core`: 13 non-merge commits 16:51-17:27 (4a03d6e compiling core API ... e145a66).
- Merged into trans-v2 as 2464c89 (17:35) after the integrator's fresh-seed audit of e145a66.
- corefix1 (`trans-v2-corefix1`, a12f7ad 18:33): timeout handler that unregisters itself was
  reinstalled; merged d7cda5a (18:35).
- corefix2 (`trans-v2-corefix2`, 5893b33 18:49): `Cudd_bddIsVar(!x)` returned 1; merged 67fdc4f (18:50).

## What was done
- Compilable API skeleton plus `cudd/CORE_API.md` committed early on request (MANAGER 16:48, git
  4a03d6e 16:51) so phase B (g1a, g1b, g2, g3, g4a, g6) could branch from it at about 16:58.
- Full core port; coverage.py P0-core 256/256 (PROGRESS P0-core row).
- difftest crate (474f61d), oracle for cuddBddIte (94057d3), cuddLCache (d2010b5),
  `StKeyBits`/`ApaDdView` integration of support, printing through `util::cfmt` (854087f), group
  trees (00d79a0).
- Declared stubs left for G2/G4: tree sifting, interaction matrix, align shuffles,
  `cuddZddGetNodeIVO` (`todo!`).

## Numbers
- Own campaign (PROGRESS Log): difftest seeds 1-200 x 5000 steps (10 vars), 1000-1009 x 3000
  (20 vars), seeds 1-20 and 300-309 x 3000 with 16 unique/16 cache slots; then fresh seeds
  2000-2399, 3000-3029, 3100-3299, 4000-4059, 4100-4399, 5000-5199: every result, truth table,
  DagSize, printed text and hard counter (keys, dead, slots, minDead, GC count, peak, perm) equal to C.
  41 tests green, 0 warnings.
- Integrator audit (PROGRESS Integration log, core e145a66): seeds 7000-7539, 540/540 identical to C;
  independent canonicity test with 625,205 handle-equality checks; a seeded unique-table mutation caught.
  Soft deviation: cache hits <= 1.4% and look-ups <= 0.09% drift (pseudo-address hashing).

## Findings
- Port bugs caught in its own work: `Cudd_Complement` vs `Cudd_Not` in EstimateCofactor (found by the
  difftest; MANAGER 17:15). A generator bug (tree root with low 0, C UB in Mtr_PrintGroupedOrder),
  fixed in the generator (PROGRESS Log).
- Port bugs found later by others and fixed here: corefix1 (timeout handler re-registration,
  found by g7tests) and corefix2 (`bdd_is_var(!x)`, found by the spec conformance run).
- Integrator discrepancy: Deviations said the G2 stubs "return failure (0)", but
  `cudd_tree_sifting`/`cudd_init_interact` returned 1, so `Cudd_ReduceHeap` reported success
  without reordering (PROGRESS Integration log, core).

## Problems
- A runaway 4.5 GB difftest process was stopped by the manager through a reviewed Python script
  (MANAGER 17:15).

## Lessons
- An early compilable skeleton plus an API contract file unblocked six parallel porters.
- Lockstep comparison of hard counters (not just results) is what found the Complement/Not slip.
