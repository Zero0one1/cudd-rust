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

## 2026-12-14 03:48 UTC
- First run too slow (load 45): killed mutants 40-150 s, survivors 450-550 s (stage "other"
  build alone 160-190 s, nanotrav golden 77 s). 500 mutants would need ~14 h on 3 workers.
  Drained the workers without killing them (appended a bad line to each copy's Cargo.toml so
  every remaining build failed at once; records from the drain discarded, Cargo.toml restored).
- Relocation: the round-1 offsets no longer place 25 mutants by context; added a line-based
  fallback (mutrun2.relocate_by_line, nearest occurrence of the whole source line). 10 round-1
  mutants stay unplaceable (M013 M021 M047 M064 M076 M170 M184 M189 M196 M226), none of them a
  V-gaps survivor. New-set offsets are used directly (same file text).
- Restarted 03:46 with queues: w0/w1 new set, interleaved by file (stratified prefix), stages
  cudd+difftest (tier 1); w2: the 18 V-gaps survivors with stage "other" only (the suites
  V-gaps did not run; cudd/difftest tests unchanged since), then a random sample of round-1
  phase-1 kills with all stages.
- Kept results from the first run: N000-N011 (3 survivors N001 N005 N009, all stages).
  N001 (stack realloc `>`->`>=`): equivalent (same size, scratch stack, memused += 0).
  N005 (cuddFindParent `.regular()`->`.not()`): equivalent (T == node forces E == !node).
  N009 (cuddSlowTableGrowth, minus dropped): gap, OOM path. Test
  cudd/tests/oracle_mut2.rs::slow_table_growth_after_the_stash_is_released (arena limit).
- cargo-mutants: per-mutant cost >= one cudd test rebuild (~60-100 s here), window.rs alone has
  273 mutants, mtr/group.rs 173, zdd_lin.rs 157 -> hours per file; not run (see report).
