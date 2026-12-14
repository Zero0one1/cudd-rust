# V-stress journal (branch trans-v2-stress, worktree .temp/wt/stress)

**Current status (2026-12-14 01:59 UTC, round 2 done):** trans-v2 merged; ZDD regimes committed
(9a2661f). Gates pass: workspace 0 warnings (debug and release), `cargo test --workspace` 383
passed / 0 failed in debug, difftest release 97/0 at the default salt and 97/0 at salt 424242.
PROGRESS + journal committed. Report sent. Nothing pushed.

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

## 2026-12-14 01:58 UTC — round 2: merge, ZDD regimes

Merge:
- trans-v2 moved during the merge (gaps landed), so merged twice (3e78ad9, then cd6ac49). PROGRESS
  union checked: 0 trans-v2 lines missing; the stale X-capi row of our base replaced by theirs.
- Post-merge fixes (2f3ba2a): Counters gained `memory_in_use_wo_cache` (stress/dd.rs);
  `c_bug_add_minus_negate_reordering` now asserts C corrupted / Rust clean, because G3's core-fix
  93c7030 makes the port treat the failed negation as a failure. Release and debug pass.
- run_hooks vs C: C calls hooks only in cuddGarbageCollect, Cudd_ReduceHeap and
  Cudd_zddReduceHeap (cuddZddReord.c:160 pre, :228 post); cuddZddSymm/Lin/Group call none.
  G4b's zdd_reduce_heap already calls run_hooks for both, in the same place as C. Nothing to add.

ZDD regimes (9a2661f):
- `stress_zdd.rs` drives the G4a lockstep runner under `stress::cfg` (additive lines in
  ops_g4a.rs: init_c/init_r, skip_named, before_quit). New cfg fields: `autodyn_zdd` and
  `zdd_extra_vars`. Hook log lines get ` z<zddReadNodeCount>`; ZDD post-reordering lines log permZ.
- Dead end: the first run had 0 ZDD reorderings. G4a's shapes have 2-8 ZDD variables and the
  families stay under ~20 nodes, below `next` (10-40) or below minsize 10. Fix: thresholds 10-19,
  storm +1..6, 600 steps, `zdd_extra_vars` 2-8 (shape() adds them). Now 2-9 reorderings per run,
  about 120 per method at scale 10.
- Skipped under ZDD autodyn, as in G4b's run_reorder: IthVar (stale lower), the cover ops, the
  port ops.
- stress_hooks fuzz: event 3 now builds ZDD unions (zpool); zdd_reduce_heap picks one of
  Sift/SymmSift/Linear/Random; state includes the ZDD node count and permZ; it asserts reordered
  ZDD orders occur (4466 events at scale 1).
- Results: stress_zdd + stress_hooks clean at salts 0-7, 77, 9001. stress_zdd at scale 10, salts
  0 and 9001: about 1000 ZDD reorderings inside operations, about 390 under veto (with about 410
  vetoes), 160 memory-pressure runs. Debug build passes too. No divergence, no new C defect.
- Lesson: check that a regime actually triggers (count the events and assert > 0) before running
  salts. Small harness shapes can make autodyn silently no-op.

## 2026-12-14 01:59 UTC — round 2 gates

- `cargo build --workspace --all-targets` (debug and release): 0 warnings.
- `cargo test --workspace` (debug): 383 passed, 0 failed.
- `cargo test --release -p difftest`: 97 passed / 0 failed at the default salt, and 97 / 0 at
  `CUDD_DIFFTEST_SALT=424242`. Logs are in `.temp/scratch-stress/r2-*.log`.
