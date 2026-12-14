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
