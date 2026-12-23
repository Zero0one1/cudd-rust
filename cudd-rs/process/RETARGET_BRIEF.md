> Copy of a 2026-12-14 agent brief (originally in `.temp/briefs/`). Paths under `.temp/` refer to scratch that no longer
> exists; the shared rules are in `AGENT_BRIEF_COMMON.md` (was `.temp/briefs/COMMON.md`).

# Brief: retarget the upstream reports to cuddorg/cudd 4.0.0 (agents RT-A, RT-B, RT-C, RT-DDDMP)

Follow the hard rules in `/utils/trans_proj/.temp/briefs/COMMON.md` (no rm/kill, review queue, scratch only in
`/utils/trans_proj/.temp/scratch-<agent>/`, journal `cudd-rs/journal/<agent>.md`, commits ending with
`Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`, never push, quoted heredocs, `timeout` on long
commands, make/cmake -j4, **commit at least every 10 reports**). Also read `/utils/trans_proj/.temp/briefs/UPSTREAM.md`
(the report format and writing/privacy rules still apply) and `/utils/trans_proj/.temp/briefs/PLAIN.md`
(the "In plain words" section stays and must stay accurate).

## Decision by the user (2026-12-14)
1. Retarget the reports to the current upstream line: **cuddorg/cudd branch `4.0.0` at d1857bf** (see
   `cudd-rs/upstream_reports/UPSTREAM_STATUS.md` and `upstream_status.csv` for each report's status there).
2. CD-013 and CD-018 are fixed upstream: don't send them. CD-014: only the unfixed `CorrelHash` part is sent.
3. dddmp moved to the separate repository cuddorg/dddmp; agent RT-DDDMP may clone it (read-only).

## Allowed external access (read-only)
`git clone`/`git fetch` of https://github.com/cuddorg/cudd.git, https://github.com/cuddorg/dddmp.git (RT-DDDMP)
and, if needed for upstream's test suite, https://github.com/catchorg/Catch2.git (or let CMake FetchContent fetch
it); `gh api` GET on `repos/cuddorg/...`. Nothing else; never create/comment/fork/star. Send no personal data.

## Existing material (reuse, don't redo)
`/utils/trans_proj/.temp/scratch-upcheck/`: `upstream/` (clone of cuddorg/cudd), `i4/` and `i4san/` (4.0.0
installed, plain and ASan/UBSan), `rep/<CD>/` (extracted reproducers and their 3.0.0/4.0.0 outputs), `tools/`,
`gh/matches.md` (issue/PR matching), `cfg4.txt` (build config). Read-only for you: copy what you need into your
own scratch dir. The UPCHECK journal `cudd-rs/journal/upcheck.md` explains it.

## For every report in your range
1. **Header table:** `Affects` names the 4.0.0 location first (`src/cudd/...:LINE` at d1857bf; give the path as in
   the 4.0.0 tree) and then "also CUDD 3.0.0 (`cudd/...:LINE`)". Add a row `Upstream status` (still present on
   4.0.0 d1857bf / partly fixed by <commit, PR> / related issue or PR #n). `Patch tested` describes the 4.0.0 test.
2. **Steps to reproduce:** build and run commands against an installed 4.0.0 (CMake install layout, e.g.
   `-I$PREFIX/include -L$PREFIX/lib -lcudd -lm` or the static library; check what the install provides). Keep the
   program standalone. If 3.0.0 needs different flags, add one line for it.
3. **Actual behaviour:** the output on 4.0.0, re-run today (addresses masked). Add a one-line note if 3.0.0 differs.
4. **Suggested fix:** a unified diff against 4.0.0 d1857bf (paths `a/src/...`), checked with `git apply --check`
   (also fix the blank-context whitespace problem of CD-054, 055, 062, 063, 068, 087, 123). Rebase where needed
   (e.g. CD-140, CD-075's third hunk).
5. **Patch tested:** on a patched 4.0.0 copy: the reproducer now behaves as expected AND upstream's test suite
   passes (CMake + Catch2 + `ctest`; if the suite can't be built, say exactly why and use the legacy test programs
   in `tests/legacy/` built by hand as a fallback, stating that). If an upstream test *encodes the reported
   behaviour* (e.g. CD-011: `cuddTable.test.cpp:38-39` require `Cudd_Prime(1)==1`, `Cudd_Prime(2)==3`; CD-077:
   ~20 tests require `Cudd_zddReduceHeap(LINEAR)==1`), say so in the report, include the test change in the diff
   or prefer the option that keeps the tests meaningful (CD-077: the "map to sifting" option), and explain.
6. Keep `In plain words` and `Who is affected` accurate for 4.0.0 (edit if the facts changed).
7. CD-013, CD-018 (RT-A): add at the top `> **Not to be sent: fixed upstream in <commit> (PR #n).**`, keep the rest
   as a record. CD-014 (RT-A): rewrite to cover only `CorrelHash` (`src/cudd/cuddBddCorr.c`), mention the upstream
   fixes of the other sites. CD-075 (RT-B): rewrite for 4.0.0: upstream's partial fix d49b14d (PR #100) now reads
   past a heap buffer and writes through NULL (`cuddExact.c:836` area); keep the non-optimality part; use the
   rebased diff and UPCHECK's numbers (0/1000 n=5, 0/500 n=6, 0/200 n=7), re-run to confirm.
8. At the end: apply all your diffs together to one 4.0.0 copy and run the suite once; record the result and
   any conflicts in your journal and final reply.

## RT-DDDMP specifics
Range: the dddmp reports (CD-095..110, CD-122, CD-124, CD-143; check `upstream_status.csv` for the exact list),
plus the dddmp part of CD-044 (write it as a separate report `CD-044-dddmp.md` if the cudd part stays in cuddorg/cudd;
coordinate by editing only that new file, RT-A owns CD-044.md). Clone cuddorg/dddmp, find its current line,
how it builds against cudd 4.0.0, and retarget the same way (paths in that repository, its own tests if any).
Note in each report's table `Repository | cuddorg/dddmp`.

## Ranges
- RT-A: CD-001..CD-050 (not dddmp ones), RT-B: CD-051..CD-100 (not dddmp), RT-C: CD-101..CD-151 (not dddmp),
  RT-DDDMP: the dddmp reports. Each report file is owned by exactly one agent. Don't edit README.md,
  PRIMER.md, UPSTREAM_STATUS.md or upstream_status.csv (the manager updates them from your journals).
- Clean up big builds at the end through a review-queue script (keep sources and small outputs).

## Final reply (concise)
Counts: retargeted / patch tested on 4.0.0 (suite or legacy fallback) / diffs rebased / reports whose facts
changed on 4.0.0 / not to be sent; suite result with all diffs applied; anything the user must decide.
