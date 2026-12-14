# Journal: RT-B (retarget upstream reports CD-051..CD-094 to cuddorg/cudd 4.0.0 @ d1857bf)

Brief: .temp/briefs/RETARGET.md. Range: CD-051..CD-094 (CD-095..CD-100 are dddmp -> RT-DDDMP), incl. CD-075 rewrite.
Worktree .temp/wt/rt-b (branch trans-v2-rt-b). Scratch .temp/scratch-rt-b/ (up4 = local clone of 4.0.0 d1857bf,
catch2 = Catch2 v3.16.1 install for upstream's test suite).
Status line (update): DONE 2026-12-14: 44 reports retargeted and committed; cleanup queued (review_queue/rt-b-clean-builds.py).

## 2026-12-14 11:14 UTC start
- Plan: build 4.0.0 with CUDD_BUILD_TESTS=ON against Catch2 v3.16.1 (cloned, scratch); baseline ctest; then per
  report: header/upstream status, 4.0.0 build commands, re-run repro on 4.0.0, rebase diff to a/src/..., git apply
  --check, patched-copy repro + ctest; finally all diffs together + ctest.
## 2026-12-14 11:23 UTC setup done; template CD-051
- 4.0.0 tree layout is flat: library sources in `src/` (e.g. `src/cuddSat.c`, not `src/cudd/...`), public headers in
  `include/cudd/`; install gives `$PREFIX/include/cudd/{cudd.h,cudd.hpp,cuddObj.hh}` + `$PREFIX/lib/libcudd.a`
  (static, no -lpthread needed). mtr.h/mtrInt.h are not installed: repros take them from `$CUDD_SRC/src`.
- Library .c files in my range are byte-identical in 3.0.0 and 4.0.0 except cuddExact.c (CD-075) and
  cuddGenetic.c (array_hash, same line count); cuddInt.h lines past 65 unchanged: line numbers stay the same.
- Builds (scratch): b4/p4 = 4.0.0 None -O2 -g + tests (ctest 1955/1955, 6.6 s), b4san/p4san = ASan/UBSan lib.
  Suite as in upstream CI (Release default, -DCUDD_BUILD_WITH_STATS=ON -DCUDD_BUILD_TESTS=ON, Catch2 3.4.0 =
  Ubuntu 24.04 apt version, same as RT-C): baseline 1955/1955.
- Harness tools/h.py: base = all repros on 4.0.0 (same as UPCHECK's outputs after masking, except
  address-dependent CD-065/087/094/088 stats); patch = per diff: reset pw, apply (git apply or patch(1)),
  regenerate with git diff, build+ctest (None -O2 -g), install ppw/ppwsan, run repro. tools/ciwatch.sh = per
  clean diff (no diff --git/index lines): strict git apply on pw2, CI-config suite, 3.0.0 apply check (s3).
- Template CD-051 written (same structure as RT-C's CD-125).
## 2026-12-14 12:04 UTC DONE
- Retargeted all 44 reports CD-051..CD-094 (CD-095..CD-100 are dddmp: RT-DDDMP). RT-B did 051-064 + 075; fork F1
  065-074, 076-080; fork F2 081-094 (their notes: scratch-rt-b/notes-f1.md, notes-f2.md; summary below).
- Every report: Affects = 4.0.0 `src/...:LINE` first (line numbers equal to 3.0.0 in this range; the brief's
  `src/cudd/...` does not exist: the 4.0.0 tree is flat `src/`), Upstream status row, 4.0.0 install commands
  (`-I$PREFIX/include/cudd`, internal headers via `-I$CUDD_SRC/src`) + one 3.0.0 line, outputs re-run on 4.0.0
  today (stdbuf -o0 for crashing repros: piped stdout loses lines on abort), diffs regenerated with git diff on
  d1857bf (git apply --check passes for all 41 diff blocks; also the 7 blank-context ones, e.g. CD-054/055/
  062/063/068/087), each diff also git-apply-checked on 3.0.0 after path mapping (all ok except CD-075, hunk 3
  differs: j+lower-1, stated in the report).
- Patch tested on 4.0.0 for 40 of 44 (no diff: CD-070, 086, 088, 094 = design decisions; doc-only diffs
  CD-052, 068, 076, 089 marked n/a-ish but suite run). Suite = upstream CI config (Release, STATS=ON,
  TESTS=ON, Catch2 3.4.0): 1955/1955 for every diff as finally written.
- Diffs changed: CD-077 -> option 2 (map ZDD LINEAR[_CONVERGE] to sifting); option 1 fails 30 upstream tests
  (28 cuddZddLin, 2 cuddZddReord require success). CD-087 revised: the first diff failed
  "cuddZddSymm - Time limit and termination callback" (tests/cuddZddSymm.test.cpp:2959-3024); now an expired
  time limit keeps the order and returns 1 (autoDyn off), hook veto still returns 0. CD-075 rebased (hunk 3).
- Facts changed on 4.0.0: CD-075 (rewritten: d49b14d/PR #100 removed subtables[-1] read but exact reordering
  now crashes: heap-buffer-overflow READ at updateEntry cuddExact.c:836 then NULL store; per-seed on 4.0.0:
  n=5 4/1000 crash + 1 non-optimal (seed 667, computeLB), n=6 18/500 crash, n=7 6/200 crash; 3.0.0 8/1000,
  8/500, 3/200 non-optimal, no crash; patched 4.0.0 0/1000, 0/500, 0/200, ASan clean). CD-074 (array_hash UBSan
  line gone, fixed by 3a41765/PR #49; overflow unchanged; PR #81 known). CD-085 (with an 8 GB ulimit family B
  ends with out of memory, exit 1; same on 3.0.0). CD-065/087/094 address-dependent numbers refreshed.
  Upstream cross-refs added: CD-056 open PR #45 (partial, conflicts), CD-072 PR #59, CD-087 PR #72, CD-070
  PRs #64/#92/#116 (cuddZddGetCofactors3), CD-068 test cuddZddMisc.test.cpp:30-32 supports the doc fix.
  matches.md's CD-076 claim (cuddZddSymm.test.cpp:316 requires 1) is weak: that is the minsize-skip case.
- Combined run (all report diffs on one d1857bf copy, CI config): 1955/1955. Conflicts: CD-064 is contained in
  CD-065 (apply one); CD-063 = CD-062 (same diff); CD-062 vs CD-051 both add a cache tag after
  DD_VARS_SYMM_BETWEEN_TAG in cuddInt.h (merged by hand: keep 0xa6 and 0xaa); CD-087's Cudd_zddShuffleHeap hunk
  needs patch(1) fuzz 2 after CD-081. Notes added to CD-051/062/063/081/087. CD-081's diff adds a trailing
  blank line at EOF (git apply warning only).
- Cleanup: review_queue/rt-b-clean-builds.py (+ .md) removes build trees, patched/san installs and repro
  binaries (~850 MB); sources, diffs, outputs kept. No cargo build made (nothing to cargo clean).
