# g1b journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (17:50, 18:12, 22:10 events), PROGRESS.md (G1b row,
Integration log g1b and g1b-flake, Deviations/G1b, Log) and git (`trans-v2-g1b`, `-g1b-flake`).
No journal was kept. Times UTC.

## Role
G1b: cuddSat (rest), cuddLiteral, cuddEssent, cuddClip, cuddPriority, cuddSign, cuddSolve,
cuddBddCorr, cuddUtil (G1 part). Resumed at 22:05 for a MinHammingDist harness flake (g1b-flake).

## Time span, branches, merges
- 17:03-17:50 (344k tokens, 50 min). Branch tip 9fd65f5, merged a7262ac (18:06; it also brought
  g1a's ADD commit a23e94c, which the integrator tested with a scratch lockstep test).
- g1b-flake 22:05-22:22 (6519357), merged d90c060 (22:29).

## Numbers
- 126/134 api_map rows (the 8 missing are alloc/free callbacks with no Rust counterpart).
- Exact C agreement on about 42k ops (shortest paths, primes, minterm picks); 20 oracle tests.
- 80-bit `long double` emulated (`LongDouble`) and checked bit-exact against C through a 10-line C shim.
- Integrator fresh salts 61/862 at x5: ~210k G1b ops per salt identical; ~5.3k skipped per salt
  (C UB cases and precondition skips).

## Findings (C defects)
- `computeClauses` (cuddEssent) reads past the clause array when var 0 is not on top (SIGSEGV in the
  difftest; valgrind-confirmed by the integrator).
- `Cudd_CofMinterm` on constants reads out of bounds.
- `Cudd_MinHammingDist` memo keyed by node only (values truncated by smaller bounds reused), plus the
  `DdHashTable` resize quirk: results depend on addresses (g1b-flake root cause, salt 271828 seed
  271828509: C 3, Rust 2). The harness now uses a model (`MhdModel`) giving the set of possible
  values; exact comparison when the set is a singleton.
- Clipping and ClosestCube results depend on cache contents; checked semantically, not in lockstep
  (C_DEFECTS later lists the ASLR variation as not reproduced).

## Problems
- The small-table lockstep harness compared address-dependent keys/dead strictly and was flaky
  (3/5 failures at salt 70909); fixed by the g5 agent in flakefix.
- Clipping ref counts were never compared with C (integrator note at 22:35), closed by GAPS.

## Lessons
- When C's answer depends on addresses, model the set of answers C could give rather than accept any.
