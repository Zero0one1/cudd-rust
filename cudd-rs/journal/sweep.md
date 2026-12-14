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
