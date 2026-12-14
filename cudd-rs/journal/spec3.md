# SPEC3 journal (branch trans-v2-spec3)

**Now:** priority 5, the uncovered public functions (about 2 h box). I'm writing the new spec module `spec/src/extra.rs` and the new conformance category `extra`.
**Up to:** step 1 (the DumpBlif core fix) and step 2 (REPORT.md) are committed (b4aa101, d72286a) and reported to the coordinator.

Entries are append-only, newest at the bottom.

## 2026-12-14T01:41Z — catch-up summary (spec2 → spec3)

Done on this branch so far:
- 3add737..2678df4: four new categories, all run on C and Rust:
  - order (80 names, 18 566 cases);
  - mgr (16, 1 394);
  - dddmp (26, 5 576);
  - io (16, 5 904).
- Every failure is classified. Each has an `#[ignore]` strict reproducer and C reproducers in `.temp/scratch-spec3/c/`.
- 37 new ambiguities were added (O/D/I/M).
- The rust_port gate is extended to the new categories.
- b4aa101 (core-fix): the port's DumpBlif named nodes by their small arena index, which could collide with an input name. The IDs are now offset by 0x2aaa_aaaa_0000. The other exporters were checked and are fine.
- d72286a: REPORT.md updated. Totals are 410 names and 123 455 cases; C fails 54 names and Rust fails 52.

Lessons, and what was hard about writing spec items from the docs:
- **The docs describe effects, not formats.** Printers and dumpers have no documented syntax (I-1). The workable approach was this:
  - parse each output with the token layout the C code uses;
  - compare the *function denoted*, never the text.
  Every parser also needed edge cases the docs never mention: n = 0, a constant DD, and default names (`i`, `x<i>`, `v<i>`, `inNode<i>`).
- **"Returns 1 plus the number of ..." style claims are easy to falsify, but the right relation is hard to pick.** Reordering only promises that functions are kept and the permutation is valid. Everything about quality has to stay out of the spec, or it fails for legitimate reasons.
- **Manager state leaks between cases** through the harness's manager reuse. Examples: variable flags, the CountMinterm constant-table pollution, and hooks. State-sensitive checks need a fresh manager per case. Otherwise failures look like C bugs but are artefacts.
- **Undocumented preconditions cause crashes**, for example the CNF of a constant, or ZDD symmetric sifting under group trees. They must run in child processes (with `ulimit -v` against OOM), or one item kills the whole run.
- **"Limits" (maxLive, `*Limit`) are enforced only when the free list is empty.** Whether that is a bug or a doc imprecision is a judgement call. I record such cases as C vs doc, with an open ambiguity.
- **Make failure messages lead with the key facts**, because the harness truncates them at about 600 chars.
- **A port bug can hide behind "both sides pass most cases".** DumpBlif failed only when a node ID happened to equal an input index. Reading back the output, rather than comparing it with C, is what exposed it.
- Process: use run_in_background for long gates (foreground `sleep` is blocked). Scratch goes only under `.temp/scratch-spec3`.

Plan for P5:
- `spec::extra` with these items:
  - addRead/bddRead;
  - DumpDaVinci (term parser);
  - zddPrintCover;
  - reordering reports (pre/post hooks, enable/disable/query);
  - dddmp Prefix/Blif/Smv stores (single and array);
  - Text2Bin/Bin2Text;
  - ArrayLoadCnf;
  - HeaderLoadCnf.
- Category `extra`: ops_extra.rs (C), rimpl_extra.rs (Rust), tests/extra.rs, and a rust_port entry.
- Early C observations: the SMV store omits `;` after DEFINE lines. zddPrintCover prints '@' when T == E (a redundant cover). Both are to be confirmed by the checks.
