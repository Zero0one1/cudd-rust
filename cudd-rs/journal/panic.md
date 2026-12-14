# panic journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (22:12, 23:00-01:25, 02:00, 02:20 events),
`.temp/briefs/PENDING_FIXES.md`, and the V-panic row/log lines in PROGRESS.md **on the unmerged
branch** `trans-v2-panic` (`git show trans-v2-panic:cudd-rs/PROGRESS.md`). No journal was kept.
Times UTC. Status at back-fill time: done, queued for the integrator, **not merged**.

## Role
V-panic: reachable panics in the public API (both layers), hostile-input fuzzers, comparison with C
error codes; fix class (a) panics, make the obj layer return graceful errors.

## Time span, branch
- Launched 22:12; done by 01:25 (268k tokens). 18 commits 23:07-00:57, tip ef6bbf3.

## Numbers (branch PROGRESS log)
- Inventory of non-test `cudd/src`: 74 unwrap, 50 expect, 17 panic!, 27 assert!, 97 debug_assert!,
  3,126 explicit indexings; by-name call graph: 363/507 C-style and 426/448 obj public functions reach
  a panic site.
- Fuzzers: fuzz_api (400x40 at 3 salts, and 3,000 seeds isolated: 0 aborts, 0 hangs), fuzz_obj (3,000
  seeds), fuzz_files (mutated dddmp/ADD/CNF/addRead/Harwell, 6 salts), fuzz_blif (3x10,000 mutants):
  0 non-UB panics after the fixes. 13 regression tests (`panic_regress.rs`; the row says 14, corrected).
- Classified: 7 class-(a) core-fixes, 1 port bug, about 45 obj argument checks.

## Findings
- **Port bug** (e0db32f): obj `deref_node` released a node before applying the queued refs.
- Core-fixes (PENDING_FIXES.md): negative n in SetVarMap/SwapVariables swaps nothing (like C);
  LongDouble huge exponents; Inequality/Disequality wrap c±1 (port-only overflow; DEFECTS later
  showed this is not a C defect); dddmp loader rejects malformed input; ddResizeTable fails with
  CUDD_MEMORY_OUT; Harwell OOM and INT_MIN sizes; DddmpReadInt error instead of assert abort.
- Several of these were re-fixed independently by AUDIT2/AUDITZ before PENDING_FIXES.md existed
  (MANAGER 02:20).

## Lessons
- An inventory plus call-graph reachability gives a denominator for "panic-free"; fuzzers with
  per-seed isolation separate C-UB inputs (expected panics) from real ones.
