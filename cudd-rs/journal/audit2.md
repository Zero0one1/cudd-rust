# AUDIT2 journal (branch trans-v2-audit2, worktree .temp/wt/audit2)

Status (top lines = where I am): cache-tag table done (140/140 calls match);
side-by-side read done (3 helper agents + spot checks); 2 core-fixes
(08ac7a0 negative n, DUPLICATE of trans-v2-panic's fix, integrator keeps
one; 046df70 Decreasing caches interrupted NULL, new). Now: final runs of
difftest/tests/audit2_algo.rs, then PROGRESS "V-audit2" row, gates, report.

## 2026-12-14T02:00Z  start

Targets: cuddBddAbs, cuddAndAbs, cuddBddIte (non-core), cuddCompose,
cuddGenCof, cuddSat, cuddBddCorr, cuddEssent, cuddCof, cuddClip,
cuddLiteral; then G3: cuddAddApply, cuddAddAbs, cuddAddIte, cuddAddNeg,
cuddAddFind, cuddBridge, cuddMatMult. 15.7k C lines.

## 2026-12-14T02:30Z  findings so far

- Cache tags: extracted every cuddCacheLookup*/Insert*/ConstantLookup call
  per function in the 18 files (C 140, Rust 140); tags, operand order and
  the `ref != 1` insert conditions match, including the dynamic tags (clip
  direction, clip-abs UP/DOWN, addApply operator -> CacheOp, RoundOff,
  MMRecur) and Cudd_addEvalConst's lookup3/insert2 mismatch (mirrored).
- 08ac7a0 core-fix: n < 0 in Cudd_bdd/addSwapVariables, Cudd_SetVarMap
  panicked (C loops zero times). NOTE: duplicates the fix on
  trans-v2-panic (see .temp/briefs/PENDING_FIXES.md); kept as the
  coordinator asked, the integrator keeps one.
- 046df70 core-fix: Cudd_Decreasing inserted nothing when the recursion was
  interrupted; C inserts the NULL (cache-insertion counter differs). Test
  audit2_decreasing_interrupted_caches_null fails without the fix (C 1-2
  more insertions in 8/8 seeds), passes with it.
- Agents' side-by-side reading: group A (abs, and_abs, ite non-core,
  compose, cof, literal, clip) and C (G3 ADD files): no new divergences;
  group B (gen_cof, sat, corr, essent): the Decreasing one above; the rest
  are mirrored C defects already documented.
- Low-confidence (C UB, newly noted): nz > z.len() is truncated in
  add_matrix_multiply but panics in add_triangle/add_times_plus.
- Dead end: NonSimCompose with vector[i] = x(i+1) differed C vs Rust under
  salts. Diagnosis: C's own result changes after cuddCacheFlush in 95/480
  calls (cache-key defect, already in PROGRESS g1b/g1a-flake). Test now uses
  a conflict-free vector (no image is itself substituted).
- Lessons: AddOuterSum (unchecked NULL) and Cudd_addLog on a failed
  cuddUniqueConst are C UB under fault injection; pre-create constants,
  exclude OuterSum. Limit variants set maxLive themselves, so the free-list
  cut never makes them fail.

## 2026-12-14T02:37Z  cache-dependent results in the test (c578a46)

- Clipping: at salt 0, scale 10, ClipAnd/ClipAndAbs differed C vs Rust
  even with equal cache statistics, and not on every run (ASLR). The cache
  key lacks the remaining depth (known, Deviations/G1b). Now compared by
  NULL status and the approximation bound (exact And/AndAbstract + Leq).
  In the fault sweep, clip counters use the soft rule.
- ALog: DagSize 121 vs 119 with identical values: NaN leaves (log of -1),
  never shared, so the count depends on cache hits. Now Log of ANZ only.
- Both fault-sweep tables show identical CheckZeroRef leaks for
  NonSimCompose (3-6) and ConstrainDecomp (up to 21): mirrored C defects,
  newly written into PROGRESS Deviations/V-audit2.
- Quick tests pass at salts 0, 515151, 1-8 (scale 10); build/doc 0 warnings.
  Next: workspace test gate, fresh-salt difftest, report.

## 2026-12-14T02:55Z  done

Gates: build/doc 0 warnings; workspace 349 passed; difftest salt 616161
65 passed; audit2_algo scale 10 at salts 515151/1/2 (all 4 tests) green.
PROGRESS row, deviations, log written. Report sent to coordinator.
(Correction: the entry above was written at 2026-12-14T02:49Z, not 02:55Z.)
