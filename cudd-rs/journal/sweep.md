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
