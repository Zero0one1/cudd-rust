# g1a journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (roster; events 17:20, 17:35, 17:58, 19:05,
19:40, 21:45, 21:55), PROGRESS.md (G1a rows, Integration log, Deviations/G4a section's G1a bullets,
Log) and git (`trans-v2-g1a`, `-g1a-r`, `-g1a-flake`). No journal was kept. Times UTC.

## Role
G1a: cuddBddAbs, cuddAndAbs, cuddCof, cuddCompose, cuddGenCof. Resumed three times: ADD part of
cuddCompose after G3 (17:35), `Cudd_addRestrict` (g1a-r, 19:05), and the NonSimCompose harness
flake (g1a-flake, 21:45).

## Time span, branches, merges
- 17:03-17:20 first round (329k tokens): 54/73 ported, 3 replaced by HashMap, 16 blocked
  (11 on G3, 2 on G3 + cuddLiteral, 3 on G5). Merged da41402 as 1be78cb (17:42).
- 17:35-17:58 ADD round (185k): 11 ADD compose/permute functions, cuddCompose 24/24, G1a 68/73.
  Merged da016f5 as 649b9ab (18:11).
- g1a-r 19:05-19:40 (226k): `Cudd_addRestrict` + `cuddAddRestrictRecur` (6d01e4c), merged 8051edd (20:09);
  G1a 73/73.
- g1a-flake 21:20-21:33: 6b666f4, merged 91c8bd3 (21:42).

## Numbers
- Oracle: all 65,536 pairs of 3-var functions x 3 orders (constrain, restrict, LICompaction, NPAnd,
  squeeze, andAbstract, xorExistAbstract); 13.6k "hang regressions" (all instant).
- Difftest: about 760k steps identical to C (MANAGER 17:20); integrator fresh salts 41/777 at x10
  (~730k steps each) identical. ADD part: ~790k steps, ~315k G1a ADD calls identical.
- Mutation checks: a `Cudd_DelayedDerefBdd` -> `IterDerefBdd` swap caught at seed 1 step 69.

## Findings (C defects)
- `Cudd_addNonSimCompose`: (1) heap overflow (arrays sized by the max substituted index, indexed by the
  top variable's index; crashed the difftest); (2) wrong results when substitutions interact, a cache
  key shared across branches: f=x1, x1:=x0, x0:=x2 gives 1 instead of x2, cache-size dependent.
  The port keeps C's semantics where defined (sizes the arrays).
- `cuddBddSqueeze` refs a possibly-NULL result (port returns NULL).
- g1a-flake root cause (salt 1, seed 100734): the documented NonSim cache-key defect plus a slot
  collision present at every cache size (C 109 hits, Rust 110). The harness now runs a value model of
  the recursion and compares strictly only cache-independent calls (~27% of calls are cache-dependent
  and only checked for NULL status and DebugCheck; PROGRESS g1a-flake entry).

## Problems
- The "hang regressions" tested functions the manager wrongly believed hung in 2025; that belief was
  a probe artefact (review.md §5.4, MANAGER 21:30).
- Blocking on G3/G5 created the follow-up rounds; merge order core -> g1a -> g3 -> g1b mattered.

## Lessons
- Model-based classification (which calls are cache-independent) makes a strict comparison possible
  where C's result depends on addresses, instead of loosening the comparison.
