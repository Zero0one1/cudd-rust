# V-stress journal (branch trans-v2-stress, worktree .temp/wt/stress)

**Current status (2026-12-14 05:49 UTC, stress2 done):** the salt-87001 failure is diagnosed (the G5 dot filter
could not handle a missing root level under linear sifting; not a port bug) and fixed in the
harness. Gates pass. Reported; `cargo clean` done. Nothing pushed.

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

## 2026-12-14 03:08 UTC — round 3: stress_timeout oracle bug (integrator hold)

- Report: time_limits_with_autodyn_{c,rust} "retry differs" at salt 84001 (mixed:10:300:4012).
  C and Rust agree; the oracle was wrong.
- Merged origin/trans-v2 (29083ec) with no conflicts. trans-v2 has no run_hooks yet (audit not
  landed), so ours (e56faad) stays. Release workspace build is clean.
- Cause, confirmed: under autodyn the retry starts from the order the timed-out run left. Even
  without a timeout, sifting stops once the time limit has passed and turns autodyn off
  (cuddReorder.c:492). Logged start states differ between C and Rust in most runs, including
  0 ms runs (the limit is checked against the clock) and runs that did not time out.
  Constrain/restrict results depend on the order.
- Fix:
  - `Vm::order_dep` marks constrain/restrict results and every result that has a marked operand
    (per-op operand lists).
  - Limit ops are canonical when they succeed. Their failures (TooManyNodes in the retry) are
    tolerated under autodyn and compared in lockstep.
  - Per side, only unmarked outputs are compared with the reference.
  - New test `time_limits_with_autodyn_lockstep`: when C's and Rust's start states are equal
    (failure, keys, dead, gcs, reorderings, size, perm, next threshold), it compares everything.
    A 60 s limit gives at least one such case per workload.
- Dead end: conservative tainting (all of a, b, c) marked 24/24 outputs. The precise version still
  marks 22/24, because 6% of the ops are generalized cofactors that spread through the pool. So I
  added the `mixed-canon` workload (xor/or instead of constrain/restrict), which has 0 marks, to
  keep the reference oracle meaningful.
- Results:
  - stress_timeout clean at 84001 + 23417 34589 45631 56783 67891 78137 89261 91373 102481 113591.
    13-23 of 36 lockstep runs had equal start states; 57-132 order-dependent outputs were compared.
  - Debug build ok.
  - The other stress tests are clean at salts 271828, 314159 and 161803.
  - Workspace builds with 0 warnings.

## 2026-12-14 03:21 UTC — round 3 gates

- `cargo test --workspace` (debug): 398 passed, 0 failed. The log is in
  `.temp/scratch-stress/r3-test-debug.log`.
- Workspace build: 0 warnings. Next: `cargo clean` (disk rule).

## 2026-12-14 03:21 UTC — rustdoc gate

- `cargo doc --workspace --no-deps` (run from a clean target) gave 4 warnings here; the integrator
  saw 5. All were unresolved intra-doc links in `difftest/src/stress/mod.rs`: `dd`, `dd::Dd`,
  `work` and `regimes`. `cfg` "resolved", most likely to the built-in `cfg` macro.
- Fix: explicit `crate::stress::...` link targets. The rerun of `cargo doc --workspace --no-deps`
  printed no warnings. Then `cargo clean`.

## 2026-12-14 05:25 UTC — stress2: termination_callback at salt 86002

- Setup:
  - Worktree `.temp/wt/stress2`, branch trans-v2-stress2, from origin/trans-v2 4cec0b9. The
    remote fetch fails (no credentials), so I used the local ref.
  - Merged trans-v2-stress for the stress tests. That left two `run_hooks` (audit's and mine,
    semantically identical); I kept trans-v2's (6cd20c7), so the library equals trans-v2 again.
- Reproduced on both branches:
  - `mixed:10:250:49841`, Terminate(1): C fails at op 221 (cube, e5); the port at op 222.
  - C-vs-C (1-13 spacer managers, 6 separate processes with ASLR) is always op 221.
- Diagnosis:
  - Terminate(1) stops at the first poll. The poll is `checkWhetherToGiveUp`:
    `cacheMisses & 0x7ff == 0`.
  - The initial cacheMisses is (int)(262144 * 30/70 + 1) = 112348. C has 292 misses by op 221
    (112640 = 55 * 2048); the port has 291.
  - The per-op cache stats first differ at op 116 (`addmax`): the port hits, C misses.
  - A temporary count of used cache entries (not committed) showed the cause at op 74
    (`addexist`, 1 miss and 1 insert): the port gained an entry, C did not. C's insert overwrote a
    colliding entry, because C hashes real pointers and the port hashes pseudo-addresses.
- Determinism:
  - C is stable for 86002 in this binary.
  - Salt 86035 (cnf:24:70:3:6:168, Terminate(5)) shows a cache divergence in about 3 of 6 test
    runs. With several test threads the malloc layout differs from run to run, so C's collisions
    are layout-dependent.
- Fix (791f397):
  - `Outcome.cache` holds per-op (lookups, hits); it is not part of the comparison.
  - `compare_outcomes_or_cache` tolerates a difference only if the cache stats diverged no later
    than the first trace difference.
  - The per-side oracles still apply.
  - `sweep` fails if more than 10% of its runs are tolerated.
  - New triage command: `stress terminate-trace`.
- Results:
  - Scanned salts 86000-86039: 2 need the tolerance, 0 failures.
  - Also ran 0, 84001, 86010-12, 87001, 88123, 90001 and 91234.
  - Workspace builds with 0 warnings; cargo doc has 0 warnings.
- Lesson: a C-vs-C check with spacer managers shifts all addresses uniformly. Hash differences
  depend only on address differences, so that check does not show layout dependence.
  Multi-threaded runs (different malloc arenas) do.

## 2026-12-14 05:37 UTC — stress2: reproduced on trans-v2 3f614f3, merged

- Reproduced on 3f614f3 (detached checkout in stress2): the same trace line 220, C e5 vs port e0.
- Merged 3f614f3 into trans-v2-stress2 with no conflicts. The diff to 3f614f3 is harness and docs
  only; the library is identical.
- Gates:
  - Workspace builds with 0 warnings; `cargo doc --workspace --no-deps` has 0 warnings.
  - stress_limits passes at salts 86002, 86035 and 0.
  - Before the merge: `cargo test --workspace` (debug) 420 passed, 0 failed, and every stress
    test at 86002 passed (37/0).

## 2026-12-14 05:43 UTC — stress2: runners_linear_anneal_genetic at salt 87001

- Reproduced standalone with
  `STRESS_SKIP=<the test's G5 skips> stress runner g5 linear 1188962419 600 49 59`: step 421,
  Dump kind 2 (DumpDot), "filtered dump differs".
- Raw dumps (temporary eprintln):
  - Both sides show the same structure, but `"F0" -> "0x3e9"` points to a node that is listed in
    no rank, and none of its edges are printed.
  - `norm_dot` starts renaming from the output edges, so it reached nothing, and every name
    stayed a raw address (C heap vs port pseudo-addresses).
- Cause:
  - `Cudd_DumpDot` prints only the levels of the variables it gets by walking
    `Cudd_VectorSupport`'s result with `cuddT`.
  - `Cudd_VectorSupport` ANDs `dd->vars[index]`, and after linear sifting those are XOR
    combinations, so the "cube" walk misses variables (here the root's).
  - The C behaviour and the port are faithful to each other. This is the same family as the
    linear-sifting precondition issues of G1a/G1b.
- Fix (harness, ops_g5.rs `norm_dot`, lines added):
  - Unreached source nodes are visited in the order of a structural signature (rank label,
    children's signatures, edge styles; std DefaultHasher with fixed keys).
  - Regression test: `stress_autodyn::norm_dot_root_level_not_printed`.
- The runner now passes all 600 steps. runners_linear_anneal_genetic passes at 87001, 0, 87003
  and 87004.
- Gates (2026-12-14 05:49 UTC):
  - Workspace builds with 0 warnings; rustdoc has 0 warnings.
  - `cargo test --release -p difftest`: 174 passed, 0 failed.
  - stress_autodyn at salts 87001, 87002 and 88001: 39 passed, 0 failed.
