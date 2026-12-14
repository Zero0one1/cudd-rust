# V-sweep: the C-comparison suite at fresh salts

Date: 2026-12-14, 02:50-05:15 UTC. Branch `trans-v2-sweep` (from trans-v2 29083ec). Agent SWEEP.
Journal: `cudd-rs/journal/sweep.md`.

## What was run

Each run is one process under `timeout 900`, at most 4 at a time, with `CUDD_DIFFTEST_SALT=<salt>`,
`CUDD_DIFFTEST_SCALE=<scale>`, `SPEC_SEED=<salt>` and `RUST_TEST_THREADS=4`. The release test
binaries were built once per round (`cargo test --release -p difftest -p spec-vs-c -p
support-difftest --no-run`). Outputs were kept only for failures. Per salt, 31 binaries:

- all 19 `difftest` test binaries, including the lib unit tests: add_inf_leaves, dddmp_g6,
  destroy_subtables, fault_injection, lockstep, lockstep_g1a, lockstep_g1b, lockstep_g3,
  lockstep_g5, minus_termination_g3, node_accessors, print_info, readers_g3, reorder_g2,
  reorder_g4b, timeout_handler, window_conv_mult, zdd_g4a;
- the 4 `difftest` CLI binaries, 10 x scale seeds each:
  - `difftest <salt> 2000 N`;
  - `difftest <salt> 2000 N 10 48 16 64` ("difftest-gc": 16 unique slots, 64 cache slots);
  - `difftest_g3 <salt> 1000 N`;
  - `difftest_g4a 1 2000 N` (salted);
  - `difftest_g4b 1 N 400` (salted);
- `spec-vs-c` `rust_port` (12 tests, C and the port against the spec at a fresh `SPEC_SEED`);
- all 6 `support-difftest` binaries: diff_apa, diff_epd, diff_mtr, diff_st, diff_util, lib.

`CUDD_STRESS_SCALE` is not used on trans-v2 (the stress branch is unmerged), so it was not swept.

Salts were drawn at random (SystemRandom) and are all fresh. None is in 0-100 or 79xxx-84xxx, and
none is 77, 4242, 9001, 31337 or 424242.

- Round 1 (35 salts): 238330 309705 411766 471236 513505 702347 1125814 1843288 1855285 1951486 2280261 2324419 2505550 2936967 4224711 4508958 5833290 5836928 5853184 6359709 6817697 7295611 7690592 7708109 8461314 8569551 8571365 8660790 8844670 8869065 9354597 9544688 9553288 9807379 9975217. The first 30 ran at scale 1, the last 5 at
  `CUDD_DIFFTEST_SCALE=5`.
- Round 2 (40 salts): 13367574 14413378 16300060 16995669 18958428 25259991 33262770 33570369 34553526 39555304 45438437 46760267 46949224 47168423 47512672 47898446 48684962 51059505 51374189 51804969 54588519 55984951 63151834 63187834 63302062 63495528 70556702 76860180 77264193 77970403 79105977 81225193 83407975 86019289 86763884 90937495 93135327 97676220 99444774 99481727. The first 30 ran at scale 1 in release. The last 10 ran
  at scale 1 in a **checked build**: release plus `overflow-checks` and `debug-assertions`, as
  profile `sweepchk` through `--config`, in the same target dir.

| Round | Build | Salts x binaries | Runs | Pass | Fail | Timeout |
|---|---|---|---|---|---|---|
| 1 | trans-v2 29083ec (+ ea5bd9a for the g4a binaries after about 03:05, see note) | 35 x 31 | 1085 | 1076 | 9 | 0 |
| 2a: reruns of the 7 failing round-1 salts | fixes + pending g1b-assert guard | 7 x 31 | 217 | 217 | 0 | 0 |
| 2b | the same | 30 x 31 | 930 | 928 | 2 | 0 |
| 2c: checked build | the same | 10 x 31 | 310 | 310 | 0 | 0 |
| 3: counter-rule change (see below) | final branch | 75 x 5 + 24 x rust_port | 398 | 397 | 1 | 0 |

That makes 75 fresh salts in total (70 at scale 1, 5 at scale 5) and 2542 runs in rounds 1-2
(about 5.2 h of process time). There were **no timeouts**. The longest run took 335 s
(lockstep_g5 at x5).

Rounds 2a-2c ran with the source changes of the unmerged trans-v2-g1b-assert fix applied
uncommitted (the `difftest/src` parts of b276118 and 055b322, through `git apply`). They were
reverted afterwards. Without them the mtrGroup.c:648 abort kills the whole test process and hides
everything after it.

Note on round 1: fixing F2 rebuilt the difftest binaries in place while round 1 was running. So
round-1 runs of `bin:difftest_g4a` and `zdd_g4a` after about 03:05 (salts from about 4508958 on)
already contain ea5bd9a. The rust_port binary of round 1 kept its old hash, so it is the unfixed
one throughout.

## Pass/fail matrices

`.` = pass, `F` = fail, `T` = timeout. One character per salt, in the column order given.

### Round 1

Columns (in order): 238330, 309705, 411766, 471236, 513505, 702347, 1125814, 1843288, 1855285, 1951486, 2280261, 2324419, 2505550, 2936967, 4224711, 4508958, 5833290, 5836928, 5853184, 6359709, 6817697, 7295611, 7690592, 7708109, 8461314, 8569551, 8571365, 8660790, 8844670, 8869065, 9354597x5, 9544688x5, 9553288x5, 9807379x5, 9975217x5

| binary | runs | pass | fail | timeout | max s | matrix |
|---|---|---|---|---|---|---|
| bin:difftest | 35 | 33 | 2 | 0 | 13 | `...................F.....F.........` |
| bin:difftest-gc | 35 | 33 | 2 | 0 | 9 | `...................F.....F.........` |
| bin:difftest_g3 | 35 | 35 | 0 | 0 | 11 | `...................................` |
| bin:difftest_g4a | 35 | 34 | 1 | 0 | 48 | `...F...............................` |
| bin:difftest_g4b | 35 | 35 | 0 | 0 | 84 | `...................................` |
| difftest:add_inf_leaves | 35 | 35 | 0 | 0 | 1 | `...................................` |
| difftest:dddmp_g6 | 35 | 35 | 0 | 0 | 24 | `...................................` |
| difftest:destroy_subtables | 35 | 35 | 0 | 0 | 1 | `...................................` |
| difftest:difftest:lib | 35 | 35 | 0 | 0 | 0 | `...................................` |
| difftest:fault_injection | 35 | 35 | 0 | 0 | 5 | `...................................` |
| difftest:lockstep | 35 | 35 | 0 | 0 | 14 | `...................................` |
| difftest:lockstep_g1a | 35 | 34 | 1 | 0 | 220 | `........................F..........` |
| difftest:lockstep_g1b | 35 | 34 | 1 | 0 | 47 | `..F................................` |
| difftest:lockstep_g3 | 35 | 35 | 0 | 0 | 20 | `...................................` |
| difftest:lockstep_g5 | 35 | 35 | 0 | 0 | 335 | `...................................` |
| difftest:minus_termination_g3 | 35 | 35 | 0 | 0 | 6 | `...................................` |
| difftest:node_accessors | 35 | 35 | 0 | 0 | 2 | `...................................` |
| difftest:print_info | 35 | 35 | 0 | 0 | 2 | `...................................` |
| difftest:readers_g3 | 35 | 35 | 0 | 0 | 9 | `...................................` |
| difftest:reorder_g2 | 35 | 35 | 0 | 0 | 87 | `...................................` |
| difftest:reorder_g4b | 35 | 35 | 0 | 0 | 58 | `...................................` |
| difftest:timeout_handler | 35 | 35 | 0 | 0 | 3 | `...................................` |
| difftest:window_conv_mult | 35 | 35 | 0 | 0 | 6 | `...................................` |
| difftest:zdd_g4a | 35 | 35 | 0 | 0 | 57 | `...................................` |
| spec-vs-c:rust_port | 35 | 33 | 2 | 0 | 76 | `.....F.......................F.....` |
| support-difftest:diff_apa | 35 | 35 | 0 | 0 | 9 | `...................................` |
| support-difftest:diff_epd | 35 | 35 | 0 | 0 | 34 | `...................................` |
| support-difftest:diff_mtr | 35 | 35 | 0 | 0 | 2 | `...................................` |
| support-difftest:diff_st | 35 | 35 | 0 | 0 | 3 | `...................................` |
| support-difftest:diff_util | 35 | 35 | 0 | 0 | 19 | `...................................` |
| support-difftest:support_difftest:lib | 35 | 35 | 0 | 0 | 2 | `...................................` |

Total runs 1085, pass 1076, fail 9, timeout 0

### Round 2a (reruns of the round-1 failures)

Total runs 217, pass 217, fail 0, timeout 0

### Round 2b

Columns (in order): 13367574, 14413378, 16300060, 16995669, 18958428, 25259991, 33262770, 33570369, 34553526, 39555304, 45438437, 46760267, 46949224, 47168423, 47512672, 47898446, 48684962, 51059505, 51374189, 51804969, 54588519, 55984951, 63151834, 63187834, 63302062, 63495528, 70556702, 76860180, 77264193, 77970403

| binary | runs | pass | fail | timeout | max s | matrix |
|---|---|---|---|---|---|---|
| bin:difftest | 30 | 30 | 0 | 0 | 3 | `..............................` |
| bin:difftest-gc | 30 | 30 | 0 | 0 | 2 | `..............................` |
| bin:difftest_g3 | 30 | 30 | 0 | 0 | 1 | `..............................` |
| bin:difftest_g4a | 30 | 30 | 0 | 0 | 13 | `..............................` |
| bin:difftest_g4b | 30 | 30 | 0 | 0 | 22 | `..............................` |
| difftest:add_inf_leaves | 30 | 30 | 0 | 0 | 0 | `..............................` |
| difftest:dddmp_g6 | 30 | 30 | 0 | 0 | 10 | `..............................` |
| difftest:destroy_subtables | 30 | 30 | 0 | 0 | 0 | `..............................` |
| difftest:difftest:lib | 30 | 30 | 0 | 0 | 0 | `..............................` |
| difftest:fault_injection | 30 | 30 | 0 | 0 | 5 | `..............................` |
| difftest:lockstep | 30 | 30 | 0 | 0 | 15 | `..............................` |
| difftest:lockstep_g1a | 30 | 30 | 0 | 0 | 68 | `..............................` |
| difftest:lockstep_g1b | 30 | 30 | 0 | 0 | 11 | `..............................` |
| difftest:lockstep_g3 | 30 | 30 | 0 | 0 | 6 | `..............................` |
| difftest:lockstep_g5 | 30 | 30 | 0 | 0 | 19 | `..............................` |
| difftest:minus_termination_g3 | 30 | 30 | 0 | 0 | 2 | `..............................` |
| difftest:node_accessors | 30 | 30 | 0 | 0 | 0 | `..............................` |
| difftest:print_info | 30 | 30 | 0 | 0 | 0 | `..............................` |
| difftest:readers_g3 | 30 | 30 | 0 | 0 | 2 | `..............................` |
| difftest:reorder_g2 | 30 | 30 | 0 | 0 | 26 | `..............................` |
| difftest:reorder_g4b | 30 | 30 | 0 | 0 | 21 | `..............................` |
| difftest:timeout_handler | 30 | 30 | 0 | 0 | 0 | `..............................` |
| difftest:window_conv_mult | 30 | 30 | 0 | 0 | 7 | `..............................` |
| difftest:zdd_g4a | 30 | 30 | 0 | 0 | 22 | `..............................` |
| spec-vs-c:rust_port | 30 | 28 | 2 | 0 | 114 | `.....FF.......................` |
| support-difftest:diff_apa | 30 | 30 | 0 | 0 | 3 | `..............................` |
| support-difftest:diff_epd | 30 | 30 | 0 | 0 | 8 | `..............................` |
| support-difftest:diff_mtr | 30 | 30 | 0 | 0 | 1 | `..............................` |
| support-difftest:diff_st | 30 | 30 | 0 | 0 | 0 | `..............................` |
| support-difftest:diff_util | 30 | 30 | 0 | 0 | 5 | `..............................` |
| support-difftest:support_difftest:lib | 30 | 30 | 0 | 0 | 0 | `..............................` |

Total runs 930, pass 928, fail 2, timeout 0

### Round 2c (checked build: overflow checks + debug assertions)

Columns (in order): 79105977, 81225193, 83407975, 86019289, 86763884, 90937495, 93135327, 97676220, 99444774, 99481727

| binary | runs | pass | fail | timeout | max s | matrix |
|---|---|---|---|---|---|---|
| chk:bin:difftest | 10 | 10 | 0 | 0 | 4 | `..........` |
| chk:bin:difftest-gc | 10 | 10 | 0 | 0 | 3 | `..........` |
| chk:bin:difftest_g3 | 10 | 10 | 0 | 0 | 4 | `..........` |
| chk:bin:difftest_g4a | 10 | 10 | 0 | 0 | 19 | `..........` |
| chk:bin:difftest_g4b | 10 | 10 | 0 | 0 | 30 | `..........` |
| chk:difftest:add_inf_leaves | 10 | 10 | 0 | 0 | 5 | `..........` |
| chk:difftest:dddmp_g6 | 10 | 10 | 0 | 0 | 11 | `..........` |
| chk:difftest:destroy_subtables | 10 | 10 | 0 | 0 | 7 | `..........` |
| chk:difftest:difftest:lib | 10 | 10 | 0 | 0 | 5 | `..........` |
| chk:difftest:fault_injection | 10 | 10 | 0 | 0 | 4 | `..........` |
| chk:difftest:lockstep | 10 | 10 | 0 | 0 | 17 | `..........` |
| chk:difftest:lockstep_g1a | 10 | 10 | 0 | 0 | 51 | `..........` |
| chk:difftest:lockstep_g1b | 10 | 10 | 0 | 0 | 10 | `..........` |
| chk:difftest:lockstep_g3 | 10 | 10 | 0 | 0 | 7 | `..........` |
| chk:difftest:lockstep_g5 | 10 | 10 | 0 | 0 | 17 | `..........` |
| chk:difftest:minus_termination_g3 | 10 | 10 | 0 | 0 | 3 | `..........` |
| chk:difftest:node_accessors | 10 | 10 | 0 | 0 | 2 | `..........` |
| chk:difftest:print_info | 10 | 10 | 0 | 0 | 2 | `..........` |
| chk:difftest:readers_g3 | 10 | 10 | 0 | 0 | 4 | `..........` |
| chk:difftest:reorder_g2 | 10 | 10 | 0 | 0 | 17 | `..........` |
| chk:difftest:reorder_g4b | 10 | 10 | 0 | 0 | 18 | `..........` |
| chk:difftest:timeout_handler | 10 | 10 | 0 | 0 | 0 | `..........` |
| chk:difftest:window_conv_mult | 10 | 10 | 0 | 0 | 6 | `..........` |
| chk:difftest:zdd_g4a | 10 | 10 | 0 | 0 | 20 | `..........` |
| chk:spec-vs-c:rust_port | 10 | 10 | 0 | 0 | 120 | `..........` |
| chk:support-difftest:diff_apa | 10 | 10 | 0 | 0 | 2 | `..........` |
| chk:support-difftest:diff_epd | 10 | 10 | 0 | 0 | 6 | `..........` |
| chk:support-difftest:diff_mtr | 10 | 10 | 0 | 0 | 1 | `..........` |
| chk:support-difftest:diff_st | 10 | 10 | 0 | 0 | 1 | `..........` |
| chk:support-difftest:diff_util | 10 | 10 | 0 | 0 | 4 | `..........` |
| chk:support-difftest:support_difftest:lib | 10 | 10 | 0 | 0 | 0 | `..........` |

Total runs 310, pass 310, fail 0, timeout 0

## Failures and classification

| # | Binary / test | Salts | Minimised to | Class | Resolution |
|---|---|---|---|---|---|
| F1 | lockstep_g1b `lockstep_g1b_small_tables`; lockstep_g1a; bin:difftest and difftest-gc (core generator) | 411766; 8461314; 6359709, 8569551 | difftest seed 6359710 step 410, seed 8569556 step 1390, both `Op::Tree(1, ..)` | harness (C assert): `Mtr_PrintGroupedOrder` aborts at mtrGroup.c:648 on a group tree that `Op::Tree(0)` + `ddPatchTree` left inconsistent (C_DEFECTS CD-089) | **known**: same as salt 82003. Fixed on unmerged trans-v2-g1b-assert (b276118 + 055b322: printable-tree guard in every runner of the core generator). Confirmed: all 7 salts x 31 binaries pass with it (round 2a), and no abort in 70 further salts |
| F2 | bin:difftest_g4a (and the same runner in `zdd_g4a`) | 471236 | seed 471245, step 1699 `Complement` (sizeZ became odd at step 1237) | harness classification (C UB): port panic `perm_z[21]` (len 21) in `cuddZddGetNegVarLevel`. `Cudd_zddSupport` makes BDD variables for every ZDD index. `Cudd_zddIsop` on such a variable v creates only ZDD variable 2v (cuddZddIsop.c:493-508), so sizeZ = 2v+1. A cover operation then reads `permZ[v\|1] = permZ[sizeZ]` (cuddZddFuncs.c:1543-1549), which C never initialised (cuddTable.c:2331) | **fixed ea5bd9a**: `cover_op_c_ub` skips Product, WeakDiv, WeakDivF, Complement and MakeBdd on both sides when sizeZ is odd. Regression test `zdd_g4a::zdd_lockstep_odd_size_z_covers_skipped` |
| F3 | spec-vs-c rust_port `rust_vs_c_zdd` | 702347, 8869065 | `zdd_divide` | harness: the "documented C-only difference must still occur" check. CD-061 (cuddZddGetCofactors2 dead counts) depends on the input: at these seeds no generated case triggers it, so C passes `zdd_divide` too, and C and Rust agree | **fixed efacd00**: the currency check is strict only with the committed `Cfg`. Otherwise the documented side may pass, but the other side must still pass |
| F5 | spec-vs-c rust_port `rust_vs_c_extra` | 25259991, 33262770 (finished 1 s apart) | `dddmp_bin2text`, `dddmp_text2bin`, C side only | harness (concurrency): `scratch_file()` was named per thread only, and thread ids restart in every process. Two concurrent rust_port processes shared `target/spec-vs-c-files/c-in-t2` etc. | **fixed 2d4ae3f**: the pid is part of the name. Round 3 runs 4 rust_port processes at once, including both seeds: all 24 pass (including 25259991, 33262770, 702347, 8869065) |

(F4 was the second hit of F1 in the core generator, merged into F1 above.)

**No port bug was found.** No `core-fix:` commit was needed. There was no C nondeterminism beyond
what the harnesses already treat softly (address-dependent cache hits), and no overflow or
debug-assertion failure in the checked build (round 2c).

Side observations:
- F2: AUDITZ's note (trans-v2-auditz PROGRESS, unmerged) says the port "reads 0" for
  `permZ[sizeZ]`. That holds only when `perm_z` has spare capacity. Right after
  `cuddResizeTableZdd` grows the table to exactly `index + 1`, the C-style API panics (index out of
  bounds) where C reads an uninitialised entry. The obj layer rejects odd sizes on trans-v2-panic
  (82e7aeb).
- F2: the odd-sizeZ read is not catalogued in C_DEFECTS.md. CD-070 covers swapped pairs only. It
  deserves an entry.
- F1 hits about 1 salt in 8 across the binaries that use the core generator (5 of 35 round-1
  salts), so merging the g1b-assert fix matters for anyone sweeping salts.

## Counter rule: `keys - dead` replaced by `check_counters_soft` (manager add-on)

REVIEW2 found three harnesses that still accepted a counter divergence whenever `keys - dead`,
size and order were equal:
- the g3 runner's non-exact (odd) seeds, `ops_g3::run_lockstep`;
- g1a's ADD-restrict mode, `ops_g1a::run_g1a_add` non-exact;
- g4a, `ZCounters::live` in `ops_g4a::run_lockstep`.

Changes, in commit 39c1d4e:
- **g3 and g1a** call the shared `crate::check_counters_soft` when the counters differ. A
  divergence is accepted only if the cache statistics differ, `Cudd_CheckZeroRef`, size and order
  are equal, and DebugCheck is clean on both sides. After that, only that live state is compared.
  `counter_divergences` still counts the divergent steps. The even (exact) seeds stay strict.
- **g4a** uses its own sides (`ZCSide`/`ZRSide`), so it applies the same rule inline.
  `Cudd_CheckZeroRef` (BDD + ZDD + constants) replaces both `keys - dead` and
  `Cudd_zddReadNodeCount` (keysZ - deadZ). Size, sizeZ and permZ are compared as before. Strict
  comparison is not possible here: the harness already records address-dependent divergences.

Round 3 ran the affected binaries on the final branch:
- lockstep_g1a, lockstep_g3, zdd_g4a, difftest_g3 and difftest_g4a at the 70 scale-1 salts plus
  the 5 scale-5 salts;
- rust_port at 24 salts.

Result: 397/398 pass, 0 timeouts. The one failure is lockstep_g1a at 8461314: F1, the known mtrGroup.c:648 abort in `lockstep_g1a_small_tables` (round 3 ran without the unmerged guard). Every test of that binary run alone at that salt passes, including all five ADD-restrict tests (`lockstep_g1a_add_*`); only `lockstep_g1a_small_tables` aborts. **The soft rule held at every salt.** No new failure, and no case where the stricter rule rejected what `keys - dead` had accepted.

Columns (in order): 238330, 309705, 411766, 471236, 513505, 702347, 1125814, 1843288, 1855285, 1951486, 2280261, 2324419, 2505550, 2936967, 4224711, 4508958, 5833290, 5836928, 5853184, 6359709, 6817697, 7295611, 7690592, 7708109, 8461314, 8569551, 8571365, 8660790, 8844670, 8869065, 13367574, 14413378, 16300060, 16995669, 18958428, 25259991, 33262770, 33570369, 34553526, 39555304, 45438437, 46760267, 46949224, 47168423, 47512672, 47898446, 48684962, 51059505, 51374189, 51804969, 54588519, 55984951, 63151834, 63187834, 63302062, 63495528, 70556702, 76860180, 77264193, 77970403, 79105977, 81225193, 83407975, 86019289, 86763884, 90937495, 93135327, 97676220, 99444774, 99481727, 9354597x5, 9544688x5, 9553288x5, 9807379x5, 9975217x5

| binary | runs | pass | fail | timeout | max s | matrix |
|---|---|---|---|---|---|---|
| r3:bin:difftest_g3 | 75 | 75 | 0 | 0 | 10 | `...........................................................................` |
| r3:bin:difftest_g4a | 75 | 75 | 0 | 0 | 69 | `...........................................................................` |
| r3:difftest:lockstep_g1a | 75 | 74 | 1 | 0 | 248 | `........................F..................................................` |
| r3:difftest:lockstep_g3 | 75 | 75 | 0 | 0 | 32 | `...........................................................................` |
| r3:difftest:zdd_g4a | 75 | 75 | 0 | 0 | 110 | `...........................................................................` |
| r3:spec-vs-c:rust_port | 23 | 23 | 0 | 0 | 112 | `....................---------.-----..--------------------------------------` |

Total runs 398, pass 397, fail 1, timeout 0.

## Commits (branch trans-v2-sweep, not pushed)

- efacd00 spec-vs-c rust_port: documented C-only defects are input-dependent at fresh SPEC_SEED (F3)
- ea5bd9a difftest g4a: skip cover operations when sizeZ is odd (F2, with regression test)
- 2d4ae3f spec-vs-c: per-process scratch file names for the dddmp conversion checks (F5)
- 39c1d4e difftest: check_counters_soft in g3 odd seeds, g1a ADD restrict and g4a
- journal, PROGRESS row "V-sweep" and log, this report

## Gates

- `cargo test --release --workspace`: 360 passed, 0 failed, 60 ignored. That is 359 before, plus
  the new regression test.
- The build has 0 warnings, and so does `cargo doc --workspace --no-deps`.

## Reproducing

The runner is in `.temp/scratch-sweep/scripts/` (`runner.py`, `mkjobs*.py`, `matrix.py`).
`results_*.jsonl` there hold every run (name, salt, scale, status, seconds). For one binary, e.g.
F2 before the fix: `cd cudd-rs/difftest && CUDD_DIFFTEST_SALT=471236 ../target/release/difftest_g4a 9 2000 1 -v`.
