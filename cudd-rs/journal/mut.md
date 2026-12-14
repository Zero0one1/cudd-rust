# mut journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (18:50, 20:10, 22:05 events), verif/MUTATION_REPORT.md,
PROGRESS.md (Integration log mut, Deviations "VERIF-2 mutation study: C defects kept") and
`git log trans-v2-mut`. No journal was kept. Times UTC.

## Role
VERIF-2: a mutation study of the verification suite. Which kinds of injected bugs does each layer
(oracle, difftest, golden) catch?

## Time span, branch, merge
- 18:50-about 21:30 (361k tokens, 2.7 h). Asked for a checkpoint at 20:10 after 87 min without a
  commit. Commits 20:11-21:29, tip 5d49889, merged 07cd014 (21:35).

## Numbers (MUTATION_REPORT.md §2-3)
- 260 mutants drawn from 6,101 candidates (seed 20261213), 256 viable.
- Kill rate 67% as configured (171/256), 70% with every difftest suite, 80% with 5 new small tests (206/256).
- By layer: oracle 55%, difftest (own) 61%, golden 20% (0 exclusive).
- Reordering: difftest 88% vs oracle 46%.
- Weak classes: `drop_reordered_retry` 19% (100% with new tests), `skip_cache_insert` 0% (86%),
  `not_for_regular` 22% (mostly equivalent in Rust because accessors mask the complement bit).
- 42 of the oracle's 142 kills were library panics (bounds/overflow checks, debug_assert).
- Scale x5 with a fresh salt bought only 2 more kills; running other modules' suites bought 7.
- Later (GAPS re-run): 237/255 killed, 18 equivalent survivors.

## Findings (3 C defects)
- `addApply(Minus)` under in-call reordering: C segfaults, the faithful port gave wrong values
  (fixed by g3fix).
- `Cudd_bddCharToVect` releases `vect[invperm[j]]` with the new order after a reordering.
- `cuddAddPermuteRecur` returns NULL without releasing T and E.

## Lessons (MANAGER Lessons, verification)
- Forcing auto-reordering inside every API call is the cheapest strong test.
- Run every suite rather than scaling one up.
