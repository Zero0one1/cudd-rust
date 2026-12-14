# g1b journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (17:50, 18:12, 22:10 events), PROGRESS.md (G1b row,
Integration log g1b and g1b-flake, Deviations/G1b, Log) and git (`trans-v2-g1b`, `-g1b-flake`).
No journal was kept. Times UTC.

## Role
G1b: cuddSat (rest), cuddLiteral, cuddEssent, cuddClip, cuddPriority, cuddSign, cuddSolve,
cuddBddCorr, cuddUtil (G1 part). Resumed at 22:05 for a MinHammingDist harness flake (g1b-flake).

## Time span, branches, merges
- 17:03-17:50 (344k tokens, 50 min). Branch tip 9fd65f5, merged a7262ac (18:06; it also brought
  g1a's ADD commit a23e94c, which the integrator tested with a scratch lockstep test).
- g1b-flake 22:05-22:22 (6519357), merged d90c060 (22:29).

## Numbers
- 126/134 api_map rows (the 8 missing are alloc/free callbacks with no Rust counterpart).
- Exact C agreement on about 42k ops (shortest paths, primes, minterm picks); 20 oracle tests.
- 80-bit `long double` emulated (`LongDouble`) and checked bit-exact against C through a 10-line C shim.
- Integrator fresh salts 61/862 at x5: ~210k G1b ops per salt identical; ~5.3k skipped per salt
  (C UB cases and precondition skips).

## Findings (C defects)
- `computeClauses` (cuddEssent) reads past the clause array when var 0 is not on top (SIGSEGV in the
  difftest; valgrind-confirmed by the integrator).
- `Cudd_CofMinterm` on constants reads out of bounds.
- `Cudd_MinHammingDist` memo keyed by node only (values truncated by smaller bounds reused), plus the
  `DdHashTable` resize quirk: results depend on addresses (g1b-flake root cause, salt 271828 seed
  271828509: C 3, Rust 2). The harness now uses a model (`MhdModel`) giving the set of possible
  values; exact comparison when the set is a singleton.
- Clipping and ClosestCube results depend on cache contents; checked semantically, not in lockstep
  (C_DEFECTS later lists the ASLR variation as not reproduced).

## Problems
- The small-table lockstep harness compared address-dependent keys/dead strictly and was flaky
  (3/5 failures at salt 70909); fixed by the g5 agent in flakefix.
- Clipping ref counts were never compared with C (integrator note at 22:35), closed by GAPS.

## Lessons
- When C's answer depends on addresses, model the set of answers C could give rather than accept any.
# G1b journal

## 2026-12-14 lockstep_g1b_small_tables abort at salt 82003 (branch trans-v2-g1b-assert, from a44cb59)

- Symptom: `CUDD_DIFFTEST_SALT=82003` (release) aborts the test process (SIGABRT) on C's
  `assert(child->low >= root->low && ...)` in `Mtr_PrintGroupedOrder` (mtrGroup.c:648).
  Deterministic; salts 0 and 81003 pass.
- Located with `CUDD_DIFFTEST_VERBOSE=1`: seed 82003901, core ops `Tree(0, ..)` at step 305 (group
  made with `Mtr_MakeGroup` on the manager's tree), `NewVarAtLevel` at step 385, then `Tree(1, ..)`
  (`Cudd_PrintGroupedOrder`) at step 461 aborts. No G1b operation is involved.
- Cause (harness-induced invalid state, C UB class): `Mtr_MakeGroup` leaves the new group's `index` at
  0 (`Mtr_AllocNode`); only `Cudd_MakeTreeNode` sets it. `cuddInsertSubtables` then runs
  `ddPatchTree`, which sets every group's `low = perm[index]` = `perm[0]`, so the group can lie outside
  its parent's range. G2 already excludes `Tree(0)` for the same reason (`gen_op_g2`, ops_g2.rs).
- Fix (ops_g1b.rs `run_g1b`): before each core `Tree(1, ..)` step the harness walks both group trees
  (`group_tree_printable` on Rust, `c_group_tree_printable` reads the C `struct MtrNode_`), requires
  the listings and verdicts to be identical (a new lockstep check), and skips the print on both sides
  when the tree fails the assertions at mtrGroup.c:640-649. The skips are counted in
  `G1bStats::tree_print_skipped` and reported. Tree creation and patching are still exercised and
  compared.
- Verification: salt 82003 passes (2 prints skipped, both in small_tables); salts 0, 82004, 90517,
  314159, 777001, 4096123 pass (no skips). Workspace: 0 warnings (debug and release), 345 tests pass.
- Note: the core lockstep loop in difftest/src/lib.rs uses the same generator and has no such guard;
  some other salt could hit the same abort there.

## 2026-12-14 Printable-tree guard for every runner (same branch)

- The helpers moved from ops_g1b.rs to difftest/src/lib.rs: `group_tree_printable` (Rust tree),
  `c_group_tree_printable` (C `struct MtrNode_`) and `skip_tree_print(c, r, op)`. For
  `Op::Tree(1, ..)` it requires both trees to be identical (an error otherwise) and returns whether the
  print must be skipped (C would abort at mtrGroup.c:648).
- Applied in every runner that applies the core generator's ops: `difftest::run` (main lockstep),
  `run_g1a`, `run_g1b`, the G5 runner, both G2 reorder loops (`gen_op_g2`) and the G6 pool
  construction. Skipped steps become `(Unit, Unit)`, so the per-step checks (counters, DebugCheck) still
  run. Counters: `RunStats::tree_print_skipped`, `G1bStats::tree_print_skipped`,
  `ReorderStats::tree_print_skipped`, `DddmpStats::tree_print_skipped`.
- New difftest/tests/tree_print_guard.rs:
  - `unprintable_tree_is_skipped`: a deterministic tree that fails the mtrGroup.c:648 condition (var 0
    at level 3 of 7, a group over all levels, then an insertion at level 0, so low 4 and size 7 in an
    8-level root). C and Rust agree, and the guard skips the print.
  - Two salted runs of the main `difftest::run`, which `lockstep.rs` does not salt.
- Verification:
  - `cargo test --release -p difftest` (25 binaries, 64 tests) passes at salts 82003, 82005, 91234,
    271001, 600613 and 3141593.
  - Guard hits: 82003 (g1b small_tables, 2) and 91234 (g1b permuted_order, 1; this one would also have
    aborted before). The main runner hit no unprintable tree at these salts.
  - Workspace: 0 warnings (debug and release); `cargo test --workspace --release`: 348 passed.
