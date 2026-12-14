# V-stress journal (branch trans-v2-stress, worktree .temp/wt/stress)

**Current status (2026-12-14 01:41 UTC):** all six regimes are done and committed. Gates pass:
the workspace builds with 0 warnings, `cargo test --workspace` is 300 passed / 0 failed in debug,
and the stress tests take about 12 s of test time in debug. PROGRESS.md entries are written but
not committed yet. Next: commit PROGRESS.md, the debug-build test fixes and this journal, then
send the final report to the manager. Nothing pushed.

Resume notes:
- Triage tools are in `.temp/scratch-stress/`: the instrumented C library `cinstr/`, logs, and
  `bin/crashbt.sh`.
- The triage CLI is `target/release/stress`. Its usage is in the module docs of
  `difftest/src/bin/stress.rs`.
- Cleanup of the scratch target directories is queued in
  `.temp/review_queue/stress-scratch-targets.{py,md}`.

## 2026-12-14 01:41 UTC — catch-up summary (journal started on coordinator request)

### Plan

Exercise the regimes the other harnesses do not reach, compared C vs Rust over FFI:

1. memory pressure
2. autodyn inside operations
3. time limits
4. large problems
5. hooks
6. threads (Rust only)

Every mismatch gets triaged as a port bug, a C bug or a harness problem.

### Commits

| Commit | Content |
|---|---|
| `8ba43f2` | `difftest/src/stress/` (cfg, dd, work, regimes) and `stress_limits` |
| `b014d86`, `96ef4b5` | `stress_autodyn`: 6 lockstep runners x 19 methods, storms, hook logs, and C-bug reproducers |
| `2f340c9` | `stress_timeout` |
| `e56faad` | **core-fix**: hook lists are traversed live, as C does (`run_hooks`, api.rs); regression test `cudd/tests/hook_traversal.rs` |
| `ff3a574` | `stress_hooks` (hook-list fuzz) and `runners_veto` |
| `4e903f1` | `stress_threads`: raw API and obj layer, 8 threads, results equal to sequential |
| `0f7049b` | `stress_large` and `stress large/large-cmp` (one process per side, time and VmHWM) |

### Findings

The port deviation (fixed by `e56faad`):
- The Rust hook loops iterated over a snapshot of the hook list.
- In C, a hook added during a traversal runs in that same traversal, and a later hook that gets
  removed during the traversal does not run.

C defects. The port is faithful unless noted. All are listed in PROGRESS Deviations/V-stress.

| C defect | Location | Notes |
|---|---|---|
| GC veto inside reordering | `ddReorderPreprocess`, cuddReorder.c:1783 | |
| `Cudd_addResidue` leaks var | cuddAddWalsh.c:215-224 | |
| `addWalshInt` u/t typo | cuddAddWalsh.c:357-365 | Known; reachable through any failure |
| `Cudd_SolveEqn` leaks G[j] on retry | cuddSolve.c:122-125 | |
| addMinus/negate reordering | | Dead counter underflow |
| `cuddAddPermuteRecur` leak | | |
| NonSimCompose swallows reordering | | |
| Squeeze NULL | | Known |
| CharToVect clean-up | | |
| DumpDDcal mask | | |
| BuildConjuncts double deref | | |
| `cuddUniqueConst` key drift | | |
| LCache one-key resize hash | cuddLCache.c:1346 | Address dependence |
| Linear-sifting preconditions | | |

Quirks:
- Autodyn with fewer than 10 live nodes, and a vetoed reordering, both return NULL without an
  error code.
- `BddToAdd` never calls the timeout handler.

### Numbers

The large-problem table is in PROGRESS.md under the Deviations/V-stress section:
- 20 runs, n = 20-81 variables, up to 5.4M peak nodes.
- Results and counters are equal to C in every run.
- Rust is faster on 16 of the 20 runs.
- Rust peak RSS is 20-50% lower than C.

### Dead ends and lessons

- C is not reproducible under autodyn, because the computed table hashes addresses (ASLR). The
  spacer/re-run classification handles this.
- Storms below about 24 livelock operations that need more new nodes, because every reordering
  flushes the cache. Example: Cudd_addHamming with storm 6.
- Only the core runner tolerates NULL from arbitrary operations. The other harnesses build their
  arguments with unchecked calls, so reordering vetoes are restricted to the core runner.
- ZDD sifting is still the G4b stub, so ZDD orders are not compared.
- `ptrace` attach is not allowed here. To get a backtrace of a hang, run under gdb with
  `follow-fork-mode child` and `timeout -s ABRT`.
- Do not wait with pgrep loops: they match themselves. Two such waits were stopped.
- Debug-only differences:
  - `debug_assert!(dead == 0)` in window.rs.
  - The overflow panic in `cudd_reclaim` (refs.rs).
  - The reproducers expect these panics in debug builds.

## 2026-12-14 01:41 UTC — finished

All committed (last: 077dcd4 PROGRESS). Final report sent to the manager. Nothing pushed.

## 2026-12-14 01:42 UTC — round 2 started

Coordinator: merge trans-v2 (G4b ZDD reordering, perf2, gaps...), extend run_hooks to the real ZDD reordering code, add ZDD regimes (autodyn inside ZDD ops, hooks/veto in ZDD reordering, ZDD under memory pressure; 10 salts), gates. Time box ~1.5 h.
