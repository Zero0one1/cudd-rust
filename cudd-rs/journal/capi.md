# capi journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (19:50, 20:40, 20:55, 21:45, 21:55 events),
PROGRESS.md (X-capi row, Integration log capi/capi2, Deviations/X-capi, Design issues, Log) and git
(`trans-v2-capi`, `-capi2`). No journal was kept. Times UTC.

## Role
X-capi: a C-ABI drop-in library (`cudd-capi`, cdylib + staticlib) exporting cudd.h over the Rust port,
so unmodified C programs run on the port. `unsafe` only in this crate.

## Time span, branches, merges
- 19:52-20:45 (roster 343k; event 334k). e058b97 merged 71bbf13 (20:41).
- capi2 21:45-21:55 (8c6bd96), merged 035b368 (21:32 git; MANAGER labels ran ahead).

## Numbers
- All 468 cudd.h functions exported: 376 generated + 92 manual, 0 stubs after capi2.
- `run_diff.sh`: the same C program linked to libcudd and to the shim gives identical output for
  t_add 1033, t_bdd 281, t_extra 49, t_misc 414, t_reorder 90 (all 20 methods), t_zdd 88,
  t_zddreord 100 lines. Upstream: testextra = extra.out, testmulti = multi.out, full testobj
  identical to C (603 lines).

## Findings
- **Silent ZDD reorder no-op**: `cuddZddTreeSifting` stub returned 1, so `Cudd_zddReduceHeap`
  reported success without reordering (t_zddreord: C 24 -> 15 nodes, port kept 24). Rust-side tests
  had not flagged it. Fourth detection of the G4b gap.
- 3 bugs in its own shim layer (bddTransfer slot, VerifySol ownership, addRead error path), plus a
  name-array overread (read Cudd_ReadSize names, testobj passes 4) found by full testobj in capi2.
- core-fix 2c2dc6d `DdNode::from_raw`.

## Limits
- testcudd and nanotrav cannot use the shim: they read cuddInt.h internals through fake pointers.

## Lessons
- A C-ABI layer turns every existing C client into a differential harness (MANAGER Lessons).
