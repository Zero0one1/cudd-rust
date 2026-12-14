# Journal: MUT2 (mutation study round 2), branch trans-v2-mut2

Status: (see newest entry at the bottom). Worktree /utils/trans_proj/.temp/wt/mut2. Scratch:
/utils/trans_proj/.temp/scratch-mut2/ (copies w0..w2 with profile `mut` appended to Cargo.toml).
Task: (1) re-run the original 255 mutants (verif/data/mutants.json) against current trans-v2 with
ALL suites; (2) new ~250 mutant set (new seed, weighted to audit-bug files), classify survivors,
add killing tests; (3) cargo-mutants cross-check on 2-3 files if fast enough. Results go into
verif/MUTATION_REPORT.md "Round 2, 2026-12-14". Report by 05:20 UTC.

## 2026-12-14 03:25 UTC
- Read COMMON.md, MUTATION_REPORT.md, harness. Previous numbers: 171/256 configured, 206/256
  with oracle_mutation_gaps, 237/255 after V-gaps (18 equivalent survivors, M170 unlocated).
- Machine load ~45 on 20 cores, 112 GB free on /utils. Baseline build of all test targets
  (cudd, difftest, spec-vs-c, ctests, capi, nanotrav, support-difftest) in profile mut started in
  scratch-mut2/w0 to measure build and per-binary run costs.

## 2026-12-14 03:31 UTC
- New harness: verif/harness/mutrun2.py (staged, kill-fast, all suites: cudd, difftest,
  support-difftest, spec-vs-c rust_port, ctests goldens, nanotrav golden.py, capi t_*.c vs C),
  mutgen2.py (per-file quotas, seed 20261214, 250 mutants from a pool of 7215), prior.py
  (target tried first: round-1 killer / package oracle), report2.py (tables).
- Baseline on the unmutated copy (profile mut, --features cudd/fault-injection): all 63
  targets pass. Slowest: nanotrav golden 77 s, lockstep_g1a 42 s, rust_port 30 s, reorder_g2 21 s.
  First full build of the copy 279 s.
- 3 workers (copies w0..w2) started 03:30: new set first, then the round-1 set.
