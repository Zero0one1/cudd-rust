# Journal: usable (new-user usability study of `cudd::obj`)

Status line: STARTED. Writing 7 tasks as a new user in .temp/scratch-usable; report in cudd-rs/USABILITY.md.

## 2026-12-14 03:39 UTC
Plan: read README + rustdoc + examples only; write tasks 1-7 in scratch project (path dep);
log time and friction per task; promote good ones to cudd/examples/usable_*.rs; doc-only fixes as small commits;
USABILITY.md with findings table + top-10. Deadline 05:15 UTC.

## 2026-12-14 03:46 UTC
Tasks 1-7 all written in .temp/scratch-usable/src/bin/t*.rs; each compiled first or second try.
Times (wall, incl. reading docs): T1 queens ~2 min (92/352/724 ok), T2 Peterson+counter ~2 min (10 states, checked
by explicit-state Python), T5 sifting in T2 (12-bit counter, split order: T 10237 -> 103 nodes), T3 ZDD exact
cover ~2 min (Knuth example; domino tilings 36/6728/12988816), T4 ADD ~2 min, T6 dddmp ~1 min, T7 errors ~4 min.
Findings so far:
- and_limit(0) means unlimited; a cached result bypasses the limit (and_limit(1) after and() succeeds). Same in
  C (checked with a C program in scratch-usable/c/lim.c: limits 1..1000 -> NULL, 100000 ok; Rust identical).
- Zdd::count() of 2^40 sets returns Ok(0) (silent i32 wrap). count_u64/count_double correct.
- Slice-length preconditions are unchecked: swap_variables, permute, eval, vector_compose, bdd_compute_cube phase,
  shuffle_heap panic with internal "index out of bounds" messages inside cudd/src/cudd/*.rs.
- Mixed managers: and()/leq()/<=/compute_cube panic (handler called first); == is false. README documents it.
- compose(v=99) -> Err(Unexpected) (C returns NULL without error code). indices_to_cube(&[99]) silently creates 92 vars.
- No obj iterator over ZDD paths / BDD cubes: must drop to mgr.manager().zdd_first_path + is_gen_empty()==0.
Next: promote examples, doc fixes, USABILITY.md.

## 2026-12-14 03:53 UTC
Committed: doc fixes (e1a733a + indices_to_cube), 3 examples (usable_mutex_reach, usable_exact_cover,
usable_node_limit; debug run 0.2/0.3/1.4 s), README example rows. Handler is NOT called for TooManyNodes
(C++ checkReturnValue breaks), so the crate doc claim was wrong: fixed. USABILITY.md written (22 findings,
top 10). Not promoted: queens/ADD/dddmp programs (duplicate n_queens, add_matrix, dddmp_roundtrip).
Gates running (build --all-targets, doc --workspace, test --workspace with CUDD_C_PREFIX).

## 2026-12-14 04:07 UTC
Status: DONE. Gates: build --workspace --all-targets 0 warnings; doc --workspace 0 warnings; test --workspace
360 passed / 0 failed / 60 ignored. PROGRESS row V-usable + log line added. Next: cargo clean (worktree, scratch).

## 2026-12-14 04:25 UTC  (round 2: implement fixes in obj)
Done and committed: (1) argument checks -> Err(InvalidArg) (eval now returns Result), compose index;
(2) Zdd::count overflow -> Err(InvalidArg); (3) CuddError::DifferentManagers for Result methods,
partial_cmp None; (4) Bdd::cubes / Add::cubes / Zdd::sets holding the manager borrow, flushing queued
refs on drop (rediscovered the deref_node ordering bug fixed on trans-v2-panic e0db32f); (5) Display for
Zdd/Add, re-exports. Tests cudd/tests/obj_usable.rs (10). hamming() untouched (panic branch CD-115).
Gates running; then PROGRESS log line, cargo clean.

## 2026-12-14 04:42 UTC
Round 2 DONE. Gates: build 0 warnings, doc 0 warnings, test --workspace 378 passed / 0 failed / 60 ignored.
PROGRESS log line added. cargo clean next.

## 2026-12-14 05:12 UTC  (round 3/4: obj contract)
Trial merge of trans-v2-panic onto usable = 6499cda (PANIC's checks as base, usable features on top; iterator
drop workaround removed since e0db32f fixes deref_node). Trial gates: build 0 warn, doc 0 warn, test --workspace
399 passed / 0 failed / 60 ignored. Plan change: PANIC dropped from stack 2; I own the combined obj contract on
branch trans-v2-objcontract (from 6499cda). Waiting for origin/trans-v2 to move past 4cec0b9, then merge it, fix
obj_audit6 cross_manager test + 4 obj_cov *_match_the_c_style_calls tests (investigate leaked-ref 0 vs 14).

## 2026-12-14 05:44 UTC: obj-contract merge done
origin/trans-v2 moved to 3f614f3 at ~05:28. Merged into trans-v2-objcontract (already holds 74c0ec6 + usable 7f76f71
via 6499cda). Conflicts: compose.rs (kept PANIC's set_var_map slicing x[..n], per integrator: audit2's version
pre-allocates and aborts with 16 GB in fuzz_c_style_api), DESIGN_OBJ.md (both bullets), PROGRESS.md (both, append-only),
journal/panic.md add/add (PANIC's entries kept). Tests updated with the prepared scripts (py/fix_obj_cov.py,
py/fix_obj_audit6.py). "0 vs 14" leaked refs: the matrix-reader leak fixed by audit6 a771db5 (a real C++ wrapper leak in
add_read/bdd_read/harwell, not an Err-path leak); with it merged, obj_cov manager_matrix_readers passes with 0. The
Err paths of the new checks are checked clean: audit6 cross_manager test runs debug_check/check_keys on all 4 managers,
obj_cov assert_clean (CheckZeroRef, DebugCheck, CheckKeys) after the Err cases. Variant name stays
`CuddError::DifferentManager` (singular, PANIC's, used by its fuzzers).
Gates: build --workspace --all-targets 0 warnings; doc --workspace --no-deps 0 warnings; test --workspace 573 passed /
0 failed / 64 ignored (incl. 47 doctests, fuzz_api/obj/files/blif at default salt); fresh salt 60617: all 4 fuzzers ok.
