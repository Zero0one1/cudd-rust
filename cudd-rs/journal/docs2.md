# docs2 journal (DOCS2, branch trans-v2-docs2)

Status line: doc-comment-only pass over the public API of the `cudd` crate. Commits per module.
Resume: see the latest entry below for what is done; gates are build/doc/doc-test/test.

## 2026-12-14 04:40 UTC start
- Plan: (1) measure missing_docs; (2) document cudd_h / dddmp re-exports; (3) improve obj docs
  (summary, semantics, C mirror, error conditions) and add doc examples for the key methods;
  (4) C-style core ops (ref/deref, bdd_and/or/..., init). Skip methods USABLE edits (permute, eval,
  vector_compose, swap_variables, bdd_compute_cube, shuffle_heap, Zdd::count, mixed-manager
  comparisons, sets()/cubes()).
- Before (`cargo rustdoc -p cudd -- -W missing_docs`): 126 missing in total:
  obj 0, cudd/cudd_h.rs 104 (crate-root re-exports: enum variants and C-name constants),
  dddmp/mod.rs 22 (C-name constants). Every other module 0.
- After cudd_h + dddmp pass: 0 in total.

## 2026-12-14 04:49 UTC obj + C-style pass done
- obj already had 0 missing_docs, so `#![warn(missing_docs)]` is now on `obj` (mod.rs). Note for
  integration: undocumented pub items added by USABLE/PANIC in obj will now warn (build gate).
- Commits: cudd_h, dddmp, obj::Bdd (type-level "# Errors" list + semantics/C mirrors), count_minterm,
  Zdd/Add (type semantics, union/intersect/times), obj lint, cudd::refs ownership rules, core Cudd_bdd*
  None conditions, Add apply-operator semantics.
- Doc examples added (13): Bdd::and, Bdd::or, Bdd::and_abstract, Bdd::univ_abstract, Bdd::compose,
  Bdd/Add::count_minterm, Bdd::pick_one_cube, Zdd::union, Zdd::intersect, Add::times,
  DdManager::bdd_and_abstract (C-style). Already present and kept: Bdd::exist_abstract, Add::plus,
  Cudd::reduce_heap, DdManager::add_apply. Skipped on purpose (USABLE owns them): permute (has one),
  Zdd::count (count shown via count_double in union/intersect), eval.
- Findings while checking claims against C: the old docs of ref_/deref said "if not saturated";
  64-bit C (cuddSatInc = x++) and the port do not saturate -> corrected. recursive_deref of a
  zero-count node is not detected (wraps), as in C without DD_DEBUG -> documented.
  Cudd_bddCompose with v out of range returns NULL without an error code (obj: Err(Unexpected)).
  GROUP_CHECK, 2-4, 6, 8, 9 are rejected by group sifting in 3.0 ("Unknown group ckecking method").
- Doc tests: cudd 50 passed (was 37 at start of this pass: 26 X-docs + later additions).

## 2026-12-14 05:02 UTC gates + PROGRESS
- Correction to the entry above: 12 example blocks, 13 doc-tests (count_minterm is in the shared
  Bdd/Add macro, so it runs twice). cudd doc-tests 37 -> 50.
- Gates at 1d7..: build 0 warnings, doc 0 warnings, doc-tests 50/50, workspace tests 393 passed,
  0 failed, 60 ignored. `git diff 4cec0b9 -- cudd/src`: only `///` lines plus the obj lint line.
- PROGRESS: row V-docs2 after V-deduct, log line at the end.
- Next: merge origin/trans-v2 once it moves past 4cec0b9 (manager: PANIC obj changes 05:00-05:30),
  re-run gates, cargo clean.

## 2026-12-14 05:44 UTC merged origin/trans-v2 (3f614f3), final gates, done
- Merge f9f0658: only PROGRESS.md conflicted (appends on both sides; kept theirs then ours). PANIC
  was dropped from the stack, so no obj argument-check changes arrived.
- Post-merge gates: build 0 warnings, doc 0 warnings, missing_docs 0, cudd doc-tests 50/50,
  `cargo test --workspace` 544 passed / 0 failed / 65 ignored.
- Trial merge (git merge-tree) with trans-v2-usable 7f76f71: doc-comment conflicts in obj/abdd.rs
  (count_minterm), add.rs (times_plus, triangle), bdd.rs (and_limit, compose), PROGRESS.md. Both
  sides are docs; whoever merges second should keep USABLE's error text (its new argument checks)
  plus this branch's examples.
- cargo clean run afterwards.
