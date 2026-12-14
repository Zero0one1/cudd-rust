# perf2 journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (21:30, 22:45 events), PROGRESS.md (Integration log
perf2, Design issues PERF2 fix, Log) and `git log trans-v2-perf2`. No journal was kept. Times UTC.

## Role
Second performance pass: reordering, ZDD and dddmp workloads; hotspots SwapInPlace, DagSize, permute;
bit-identical fingerprint gate.

## Time span, branch, merge
- 21:30-22:45 (367k tokens). Commits 21:41-22:46, tip 4f2a99a, merged 7f44416 (23:01).

## Numbers
- 24 new workloads; 6 optimisation commits; Rust/C geomean over 52 workloads 0.96 -> **0.93**;
  instructions 1.49 -> 1.32 of C; peak RAM still about 40% below C (MANAGER 22:45).
- Integrator gate at salts 80417-80420: difftest 300/300, GC pressure 200/200, g3 200/200,
  reorder_g2 17/17, reorder_g4b 4/4, spec rust_port 7/7, capi run_diff 7/7; 330/330 tests.

## Findings
- **Port bug in G2** (5b9fde0): WINDOW3_CONV/WINDOW4_CONV ran C's `#ifdef DD_DEBUG` second pass. Same
  results, but the unique table grew (11-bit multiplier: C 9,472 slots, port 10,240). The reorder_g2
  sweeps were too small to see it; bench-scale workloads did. Regression test `window_conv_mult`
  fails before the fix. Rediscovered independently by APPDIFF (8af86f0, MANAGER 02:00).

## Lessons
- Run hard-counter fingerprints on bench-scale workloads too (MANAGER Lessons, verification).
