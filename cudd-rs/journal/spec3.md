# SPEC3 journal (branch trans-v2-spec3)

**Now:** P5 is done. The `extra` category is committed (a30cb2c, 0e84020) and REPORT.md is updated. Final report to the coordinator is next.
**Up to:** all three follow-ups are done; nothing is pushed.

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

## 2026-12-14T02:05Z — P5 done (extra category)

- Commits:
  - a30cb2c: spec::extra and the conformance category `extra` (C and Rust), with tests/extra.rs, a rust_port entry and X-1..X-9.
  - 0e84020: Cudd_addHarwell and Cudd_PrintGroupedOrder, with X-10 and X-11.
- Totals: 23 names, 4 542 cases. C and Rust fail the same 4 names.
- Findings (C bugs, all kept by the port):
  - zddPrintCover prints '@' when a ZDD node has equal children (a redundant cover).
  - Mtr_PrintGroupedOrder misses the ',' after a group followed by exactly one level (mtrGroup.c:658).
  - The SMV store is not valid SMV: no ';' on DEFINE lines.
  - ArrayStoreCnf writes .nsuppvars as the sum of the supports, so HeaderLoadCnf reads garbage ids.
  - ArrayLoadCnf with several roots has an off-by-one clause range (dddmpLoadCnf.c:987). It returns wrong roots, then C segfaults and the port panics. This runs as a child-process crash check.
- Passing on both sides:
  - addRead, bddRead, addHarwell;
  - DumpDaVinci;
  - the reordering reports and hooks;
  - the prefix and BLIF stores;
  - Text2Bin/Bin2Text;
  - one-root ArrayLoadCnf.
- Dead end / lesson: the first conversion check made fresh file names per call (pid + counter) and left about 9 000 files in target/spec-vs-c-files. The names are now per thread and tag, so the set is bounded. A clean-up script is queued as .temp/review_queue/spec3-scratch-files.py.
- Lesson: when a C check segfaults, run the probe under gdb, then write each generated input to a file before the call. The last file written is the reproducer. This found the ArrayLoadCnf off-by-one within minutes.
- Lesson: "hook" printers (PrintGroupedOrder) and format writers (SMV) are where the C code is least tested. A strict parser for the documented shape found two bugs that a lenient read-back misses. So keep the lenient semantic check and the syntax check as separate items.
- Not covered, and why: PrintLinear, zddPrintSubtable and PrintVersion have no documented content. LdblCountMinterm returns long double, which Rust FFI can't represent. DisplayBinary, Read/Set/FreeZddTree and the OOM callbacks were not in the P5 list.
