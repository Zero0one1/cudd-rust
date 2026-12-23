# objapi journal: remaining usability items of the object layer (2026-12-23)

## Role
Implement the open items of `USABILITY.md` (F3, F8, F13, F14, F17, F18, F19) in `cudd::obj`.
Branch `main-objapi`, from main 93203a7. The C-style layer (`cudd/src/cudd/`) is unchanged.
Breaking changes without aliases: the crate is 0.x and unpublished.

## What changed
- **Types.** Indices, levels, positions, counts, sizes and thresholds are `usize`; 0/1 numbers are
  `bool`; cube literals are `Option<bool>`; C sentinels are `None`. The table is in
  `DESIGN_OBJ.md`, "Integer types". `c_int` in `obj/mod.rs` is the only conversion to C's `int`.
- **Error code.** `Cudd::op` clears the code and runs an operation; `Cudd::with` keeps it.
  `DESIGN_OBJ.md`, "The error code", has the rules.
- **Helpers.** `Bdd::count_minterm_over`, `count_u64`, `count_u128`; `Cudd::add_from_fn`,
  `add_from_matrix`, `bdd_and_all`, `bdd_or_all`.
- **Bugs fixed** in the object layer, each in its own commit:
  - P-32: results are referenced before the queued derefs run (see `VERIFICATION.md`).
  - ADD `compose`, `vector_compose` and `non_sim_compose` with an ADD that is not 0-1 panicked with
    an index error and left referenced nodes. Now `Err(InvalidArg)`.
  - `short_paths`, `heavy_branch` and `compress` after a linear reordering returned functions on the
    wrong side of `f`, or panicked. Now `Err(InvalidArg)` if a projection function in the support was
    rewritten.
- Tests: `obj_ergo2.rs` (20 tests, new), `panic_regress.rs` (P-32 and the two argument checks), two
  tests of `obj_audit6.rs` enabled. The examples lost their index casts.

## Decisions
- The code is cleared at the start of an operation. Clearing it in `with` would let `read_size()`
  after a failure wipe the code; clearing it when the error is reported would hide it from
  `read_error_code()`.
- A rejected argument is not an operation, so it keeps the code.
- `usable_node_limit` asserted that `TooManyNodes` stays set after later successful operations. That
  was F3 itself; it asserts `NoError` now.
- The count helpers work bottom-up by level, without recursion.
- The composition check asks for 0-1 ADDs in every entry, also for variables outside the support of
  `f`. C's documentation asks for the same, and the check stays simple.
- The approximations are checked in the object layer only. The C-style functions give the same wrong
  results as C.

## Findings
- **C defect (not in `C_DEFECTS.md` as its own entry): approximations after linear sifting.**
  `BuildSubsetBdd` (`cuddSubsetSP.c:1501`, `cuddSubsetHB.c:1275`) rebuilds a node as
  `ITE(vars[index], T, E)`, but linear sifting rewrites `vars[]`. For 5,875 random functions of 6
  variables after `CUDD_REORDER_LINEAR_CONVERGE`, `Cudd_SubsetShortPaths(f, 0, 2, 0)` was not a subset
  of `f` 626 times and `Cudd_SubsetHeavyBranch(f, 0, 2)` 446 times. The port gives the same counts and
  the same hash of the result sizes. `Cudd_SubsetCompress` then crashes in C (SIGSEGV) and panics in
  the C-style port (`gen_cof.rs`, index out of bounds). `cuddDecomp.c`, `cuddLiteral.c` and
  `cuddPriority.c` also read `vars[index]`; they were not examined.
- `Cudd::set_background` does not reference the node, as in C and C++. If the last handle is dropped
  and a garbage collection runs, the background value can change. Not fixed.
- A dddmp load that fails half way leaves the nodes built so far referenced, as in C
  (`cudd/src/dddmp/load.rs`). Not fixed.

## Results
- `cargo build --workspace --all-targets` and `cargo doc --workspace --no-deps`: 0 warnings.
- Workspace tests with doctests, default salt: 663 passed, 0 failed, 64 ignored (main before:
  623 / 0 / 66).
- `fuzz_obj` (3,000 seeds), `obj_refcount`, `obj_ergo2`, `meta_laws` and `panic_regress` at the salts
  20261223, 771204, 550917, 31337042 and 8842173: all pass. The first three salts had failed in
  `fuzz_obj` and led to the two argument checks above.
- All 13 examples run.
- With the clearing in `Cudd::op` removed, three tests of `obj_ergo2`, one of `obj_cov` and `fuzz_obj`
  fail, so the tests see a stale code.
