> Copy of a 2026-12-14 agent brief (originally in `.temp/briefs/`). Paths under `.temp/` refer to scratch that no longer
> exists; the shared rules are in `AGENT_BRIEF_COMMON.md` (was `.temp/briefs/COMMON.md`).

# Brief: upstream-ready C defect reports (agents UPSTREAM-A/B/C)

Read `/utils/trans_proj/.temp/briefs/COMMON.md` first: its "Hard rules" apply (no rm/kill, review queue,
scratch only in `.temp/scratch-<agent>/`, journal, small commits, never push, quoted heredocs, timeouts).
The porting parts of COMMON.md don't apply: you write documents, not Rust.

## Goal
The user wants each CUDD 3.0.0 C defect from our catalogue written as an upstream-ready bug report,
one Markdown file per defect, for the user to review before anything is sent anywhere.
**Never contact any external service, issue tracker or mailing list. Never push.**

Sources (in your worktree): `cudd-rs/C_DEFECTS.md` (CD-001..CD-121), `cudd-rs/C_DEFECTS_R2.md`
(CD-122..CD-151), reproducers `cudd-rs/c_defects/repro/`, runner `cudd-rs/c_defects/run_all.sh`,
C source `src_c/`. Built libcudd 3.0.0: `/utils/trans_proj/.temp/cinstall` (plain) and
`/utils/trans_proj/.temp/cinstall-san` (ASan/UBSan); build trees `.temp/cbuild`, `.temp/cbuild-san`.
Do not modify those shared builds; build patched copies in your scratch dir.

## Which defects
Your id range is given in your prompt. Write a report for every VERIFIED and SOURCE-ONLY entry in it.
Skip DUPLICATE, REFUTED and NOT REPRODUCED entries (list them in your journal with one line each),
unless the entry says it was reproduced later, in which case treat it as VERIFIED.

## Output
`cudd-rs/upstream_reports/CD-NNN.md`, one per defect, exactly this structure:

```
# CD-NNN: <one-line title in upstream terms (no Rust)>

| | |
|---|---|
| Affects | CUDD 3.0.0, `cudd/cuddXxx.c:LINE` (`Function`) |
| Kind | undefined behaviour / crash / wrong result / memory leak / hang / misleading documentation / … |
| Severity | high / medium / low (as in the catalogue; say if you disagree and why) |
| Evidence | reproduced (plain / ASan / UBSan / valgrind) — or — found by source reading, not reproduced |
| Patch tested | yes (repro passes + `make check` passes on patched copy) / no (why) |
| Related | other CD ids with the same root cause or fix, if any |

## Summary
2-4 sentences for a maintainer.

## Steps to reproduce
A minimal standalone C program (inline, complete, compiles against the public `cudd.h`; shrink the
catalogue reproducer if it has port-specific scaffolding), plus the exact build and run command, e.g.
`cc -I$PREFIX/include repro.c $PREFIX/lib/libcudd.a -lm -o repro && ./repro`.

## Expected behaviour
## Actual behaviour
Exact output you obtained today (re-run it; don't copy the catalogue). Replace addresses with `0x…`.

## Analysis
Root cause with a short excerpt of the C code (file:line).

## Suggested fix
A unified diff against the CUDD 3.0.0 sources (paths `a/cudd/cuddXxx.c`).
```

## Verification (do it, don't just copy)
1. Re-run every reproducer against the installed library (san build where the catalogue says so) and
   paste the real output. If it no longer reproduces, say so in the report and the journal.
2. Patch testing: copy `src_c` into your scratch dir once, apply your suggested diffs (one at a time or
   batched when they don't interact), rebuild (`./configure && make -j4`, or reuse the approach in
   `c_defects/build-c-debug.sh`), confirm the reproducer now behaves as expected and `make check` still
   passes. Mark "Patch tested: yes" only when both hold. If a fix is a design question (e.g. API
   semantics), give the options instead of a diff and mark "no (design decision)".
3. Keep the catalogue's facts; if you find a catalogue error, write it in your journal and in your final reply
   (don't edit C_DEFECTS*.md, other agents work in parallel).

## Writing and privacy
- Plain, neutral, factual English; short sentences; no hype; no blame. Write for the CUDD maintainers,
  not for us: no references to the Rust port, P-ids, agents, journals or our test crates, except at
  most one closing line "Found while porting CUDD 3.0.0 to Rust (cudd-rust)."
- No absolute local paths (`/utils/...`, `/home/...`), no user names, no e-mail addresses, no
  machine details beyond OS/compiler version (`uname -sr`, `cc --version` first line).
- Don't create an index or README in `upstream_reports/` (the manager writes it after merging).

## Process
- Work in your worktree only; commit every ~10 reports (`upstream: CD-xxx..CD-yyy`).
- Journal `cudd-rs/journal/<agent-name-lowercase>.md` (append-only, `date -u` timestamps).
- Clean up: patched C copies and binaries in your scratch dir go through a review-queue script at the end
  (or keep them under 200 MB and say so).
- Final reply (concise): counts written / skipped (with ids and reason) / patch tested yes/no,
  catalogue errors found, defects that no longer reproduce, anything the user must decide.
