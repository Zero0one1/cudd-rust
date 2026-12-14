# SWEEP agent journal (V-sweep)

What: salt sweep of the whole C-comparison suite (all difftest test binaries, spec-vs-c rust_port,
support-difftest) at fresh decimal salts, to find rare salt-dependent failures; classify, minimise,
fix. Worktree /utils/trans_proj/.temp/wt/sweep, branch trans-v2-sweep (from trans-v2 29083ec).
Scratch /utils/trans_proj/.temp/scratch-sweep (runner script, failure logs only). Report:
cudd-rs/verif-sweep/REPORT.md.
Where I am: see the last entry.

## 2026-12-14 02:51 UTC start
- Read COMMON.md, PENDING_FIXES.md, PROGRESS "Re-running the differential tests".
- Known pending: lockstep_g1b Mtr_PrintGroupedOrder assert (mtrGroup.c:648) at salt 82003, fixed on
  trans-v2-g1b-assert (b276118/faaa812, not merged). Failures of that shape are "known".
- CUDD_STRESS_SCALE is not used on trans-v2 (the stress branch is unmerged), so not swept.
- Plan: build release tests once (cargo test --release --no-run for difftest, spec-vs-c,
  support-difftest); python runner, 4 processes, timeout 900 s per binary, outputs kept only for
  failures; 30 salts at scale 1 + 5 salts at scale 5; SPEC_SEED fresh per salt.

## 2026-12-14 03:06 UTC sweep running; 3 failures so far, 2 fixed
- Build: release tests 3 min. One salt of the full suite: ~170 s CPU, ~50 s wall at 4 procs.
  Jobs: 26 test binaries (difftest 19 incl. lib, spec-vs-c rust_port, support-difftest 6) + the
  4 difftest CLI bins (difftest SEED=salt 2000 steps x10 seeds, difftest GC mode slots 16 cache 64,
  difftest_g3, difftest_g4a, difftest_g4b; counts x scale) = 31 per salt.
- Salts (random 238330..9975217, all fresh): see scratch-sweep/salts.txt; last 5 at scale 5.
- F1 lockstep_g1b_small_tables salt 411766: C abort mtrGroup.c:648 (Mtr_PrintGroupedOrder).
  Known: same as 82003, fixed on trans-v2-g1b-assert b276118 (unmerged). To verify with a
  non-committed cherry-pick after the sweep.
- F2 difftest_g4a salt 471236 seed 471245 step 1699: port panic perm_z[21] (len 21) in
  cuddZddGetNegVarLevel from Complement. sizeZ became odd: Support (BDD vars := ZDD size), then
  Isop creating only ZDD var 2v. C reads permZ[sizeZ] = uninitialised. Harness classification
  bug (C UB); fixed ea5bd9a (skip cover ops at odd sizeZ, both sides) + regression test.
- F3 spec-vs-c rust_port rust_vs_c_zdd SPEC_SEED=702347: C passes zdd_divide at this seed
  (CD-061 is input-dependent), so the "documented difference must still occur" check failed.
  Harness bug; fixed efacd00 (strict currency check only with the committed config).
- NOTE: rebuilding difftest for F2 replaced the difftest bins/zdd_g4a binary in place while the
  sweep ran; runs after ~03:05 use the g4a fix. rust_port's sweep binary is the old hash.

## 2026-12-14 03:52 UTC round 1 done (35 salts, 1085 runs, 9 fail, 0 timeout); round 2 running
- Round-1 failures, all classified: mtrGroup.c:648 C assert (known, pending g1b-assert b276118 +
  055b322) in lockstep_g1b 411766, lockstep_g1a 8461314, bin:difftest + GC mode 6359709 (seed
  6359710 step 410 Tree(1)) and 8569551 (seed 8569556 step 1390 Tree(1)); F2 g4a odd sizeZ
  (fixed ea5bd9a); F3 rust_port zdd_divide at SPEC_SEED 702347 and 8869065 (fixed efacd00).
- Round 2 = release build with my fixes + the pending g1b-assert guard applied UNCOMMITTED
  (git apply of the difftest/src parts of b276118 and 055b322, to unmask what the abort hides):
  reruns of the 7 failing salts (217 runs, all pass), 30 new salts (salts2.txt, first 30), and 10
  salts (last 10) on a checked profile (release + overflow-checks + debug-assertions, profile
  "sweepchk" via --config, same target dir).
- F5 rust_port rust_vs_c_extra dddmp_bin2text/dddmp_text2bin "only C fails" at SPEC_SEED
  25259991 and 33262770, which finished 1 s apart: spec-vs-c scratch_file() names were per
  thread only, thread ids restart per process, so concurrent rust_port processes shared
  target/spec-vs-c-files/c-in-t2 etc. Harness bug; fix: pid in the name (to commit after
  verification).

## 2026-12-14 04:58 UTC rounds 2-3 done; wrap-up
- Round 2: reruns 217/217; 30 salts 928/930 (F5: concurrent rust_port shared scratch files,
  fixed 2d4ae3f); checked build (overflow + debug assertions) 10 salts 310/310.
- Manager add-on: keys - dead -> check_counters_soft in g3 odd seeds, g1a ADD restrict, g4a
  (CheckZeroRef inline): 39c1d4e. Round 3 (final branch) 397/398, the 1 = known F1 abort; the
  g1a ADD tests at that salt pass individually. No strict-rule finding.
- No port bug found; no core-fix. 0 timeouts over 2940 runs.
- Report verif-sweep/REPORT.md. Remaining: workspace test gate, cargo clean.
