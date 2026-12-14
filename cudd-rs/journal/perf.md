# perf journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (17:52, 19:20, 20:05, 20:50 events), PROGRESS.md
(PERF row, Integration log perf, Deviations/PERF, Log), bench/RESULTS.md and `git log trans-v2-perf`.
No journal was kept. Times UTC.

## Role
C-vs-Rust benchmarks (crate `cudd-bench`, FFI to libcudd.a) and behaviour-preserving safe
optimisation, answering the user's "how fast is it?".

## Time span, branch, merge
- 17:52-19:20 (114-115k tokens, 84 min). Tip 1125c25, merged 5f8783b (20:03).

## Numbers (bench/RESULTS.md)
- Rust/C wall-time geomean over 28 workloads 1.04 -> **0.91**; peak RSS about 40% below C (20-byte
  nodes, 16-byte cache entries vs 32); instructions 1.59x -> 1.31x C.
- Every optimisation commit: bit-identical bench fingerprints (all counters, soft ones included),
  green tests and 700 difftest seeds. Integrator spot check queens:10 Rust/C 0.85 median.

## Design changes
- Handle layout `index << 4 | complement`, 32-bit computed-table keys, 2^28-node arena cap (a recorded
  deviation; before it, handles silently wrapped beyond 2^31 nodes). In-flight branches had to be told.
- Integrator audited raw-bit handle uses outside cudd_int.rs (dddmp visited marks etc.): layout independent.

## Problems
- Commit 0ab27aa is broken on its own (fixed by 285b3db); history left as is.

## Lessons
- A counter fingerprint of whole workloads makes "behaviour-preserving" checkable for every optimisation.
