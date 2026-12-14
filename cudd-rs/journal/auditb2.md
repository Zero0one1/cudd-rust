# AUDITB2 journal (independent second review of BDD op files, C vs Rust)

Status line (keep current): DONE 06:00 UTC incl. follow-up; OPEN 1 = C address dependence, OPEN 2 = harness bug (fixed).
Worktree /utils/trans_proj/.temp/wt/auditb2, branch trans-v2-auditb2. Scratch .temp/scratch-auditb2.

## 2026-12-14 04:40 UTC
Plan: side-by-side read (forks for Compose, GenCof, Sat+Essent; self for Abs/AndAbs/Cof/Literal/Clip),
collect suspects, then lockstep difftest tests (autodyn + small limits) in difftest/tests/auditb2_ops.rs.
Not reading AUDIT2 / PROGRESS / C_DEFECTS / VERIFICATION / PENDING_FIXES until own review done.

## 2026-12-14 04:48 UTC  side-by-side review done
- Self: bdd_abs.rs, and_abs.rs, cof.rs, literal.rs, clip.rs vs C: every function matches (terminal
  cases, cache tags + operand order, `F->ref != 1` gating re-read at insert time, NULL-path derefs,
  retry loops, timeout handler). cuddI with CUDD_CONST_INDEX = 0x7fffffff (positive int) checked.
- Forks (read-only): compose.rs, gen_cof.rs, sat_g1.rs/sat.rs, essent.rs: no unmirrored divergence.
  Noted (all mirrored or intended): cuddSatDec skip at DD_MAXREF (unreachable); NonSimCompose arrays
  (intended deviation, C UB); CharToVect clean-up after reorder (C UB); ConstrainDecomp leak on
  failure; Squeeze c-remap cuddRef(NULL) (intended); computeClauses var-0 sentinel (C UB);
  getShortest int overflow (extreme weights only).

## 2026-12-14 05:00 UTC  lockstep difftest/tests/auditb2_ops.rs
- 37 BDD ops + 7 ADD ops, NV=14, pool 36, autodyn SIFT with nextDyn forced low inside ops,
  modes Plain / MaxLive (fault-shim free-list cut + SetMaxLive(0), re-armed right before the op
  proper) / Terminate (cut + callback firing). Strict perm, results, error codes, DebugCheck,
  CheckKeys, final CheckZeroRef == 0.
- Lessons: maxLive and termination are checked only in cuddAllocNode with an empty free list;
  building helper cubes with the limit lifted refills the free list, so re-arm the cut after
  helpers. Hold ADD constants (CD-003). Cudd_addIthVar results are not permanent: Ref them.
  LargestPrimeUnate needs a full phase cube; MaximallyExpand asserts lb != 0 (C asserts live).
- Rediscovered: CD-035 (C SEGV in Cudd_bddCharToVect after reordering; Rust leaks 1-5 refs,
  memory-safe; probe test pins DebugCheck/CheckKeys clean); ConstrainDecomp mirrored leak
  (seed 28, C 5 = R 5).
- OPEN 1: Cudd_addVectorCompose (also GeneralVectorCompose) under autodyn: identical state before
  the op proper (perm, keys, dead, reorderings) but different perm after; reorderings inside one
  call C 49->93 vs R 49->108 (seed 9 step 250). Not the computed cache (same with 1M slots); with
  autodyn off keys/dead match after every call. Candidate: reorder/GC interplay with the local
  DdHashTable or ADD sifting. Not isolated (time box).
- OPEN 2: Cudd_addSwapVariables (harness refs the Cudd_addIthVar x/y nodes) leaves DebugCheck = 1
  ("wrong number of dead", difference 1) on BOTH sides at the same steps, even without autodyn
  or limits; next GC in C aborts. Mirrored, so not a port divergence; cause not isolated.
- Both OPEN items: #[ignore] test auditb2_add_ops_autodyn_open.

## 2026-12-14 05:35 UTC  gates + wrap-up
- Gates: build --workspace --all-targets 0 warnings; workspace tests excl. difftest 299 passed 0 failed;
  difftest 84 passed 0 failed (3 ignored) at default salt; auditb2_ops at CUDD_DIFFTEST_SALT=4271 green.
- vs AUDIT2: rediscovered ConstrainDecomp mirrored leak, clipping cache-dependence (cache key lacks
  depth), cache tags all matching (forks). Missed: negative n in SwapVariables/SetVarMap (08ac7a0),
  Decreasing interrupted-NULL insertion (046df70, already fixed on trans-v2 so my read saw it
  matching). New: lockstep under autodyn + allocation cut for ops absent from fault_injection
  (VarMap, Cofactor, Sat, Essent, Clip, LiteralSet, Limit variants); CD-035 reproduced in lockstep;
  OPEN 1 (addVectorCompose perm divergence under autodyn) and OPEN 2 (addSwapVariables DebugCheck=1
  mirrored).
- Next for whoever resumes: isolate OPEN 1 (reorder/GC with live DdHashTable during ADD vector
  compose; compare reorder-by-reorder counts with AUDITB2_TRACE and a hook) and OPEN 2.

## 2026-12-14 05:55 UTC  follow-up (manager): root-cause OPEN 1 and OPEN 2
- Instrumented with CUDD hooks (pre/post GC, pre/post reorder) on both sides at one step
  (AUDITB2_HOOK_STEP), logging keys/dead/nextDyn/reorderings/GCs/cache stats/perm.
- OPEN 1 (seed 9 step 250, only op 40): first diff after an identical post-reorder state; next
  reorder fires at the same live count (keys-dead = nextDyn) but Rust has 2977 more dead nodes.
  Cache lookups already differed before the call. C alone, same input: 28, 44, 68 (x4), 76 (x2),
  96, 108, 116, 124, 156, 172, 180, 388 hook events under ASLR; 68 stable under setarch -R
  (env size still shifts addresses). Rust: 128 every run. Seed 34 step 21 (GeneralVectorCompose):
  3 of 6 C runs equal Rust exactly. With per-op CACHECMP the first C/R difference is one cache
  hit with equal lookups (seed 27 step 32 or 36 depending on the run). Reorder flush is at the
  same point (cuddReorder.c:1779 / reorder.rs:1331); nextDyn update and trigger match.
  Conclusion: address-dependent C computed table (pointer hashing, pointer-order normalisation),
  amplified by dozens of reorder-retries per call. Not a port bug.
- OPEN 2: dead report (temporary Rust diagnostic, reverted) at seed 33 step 71: level 13 dead
  counter one too high; f = X0 (held as x[0]), result r = Y13 = held y[0]. The harness released
  x/y before referencing r, so r died and Cudd_Ref revived it without reclaim. Harness bug; fixed
  (protect r while releasing x/y). Earlier "after swap" DebugChecks were confounded by the
  unreferenced fresh result.
- Also found: ADD ops + autodyn in one manager make the strict test flaky (C address-dependent
  hits drift keys, sifting then moves); and Terminate mode can stop at different points via
  checkWhetherToGiveUp (cacheMisses). Fixes: separate tests (BDD+autodyn; ADD without autodyn),
  stop a seed at the first soft divergence.
