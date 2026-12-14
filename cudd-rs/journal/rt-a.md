# Journal: RT-A (retarget upstream reports CD-001..CD-050 to cuddorg/cudd 4.0.0 @ d1857bf)

Brief: .temp/briefs/RETARGET.md (+ COMMON, UPSTREAM, PLAIN). Worktree .temp/wt/rt-a (branch trans-v2-rt-a).
Scratch .temp/scratch-rt-a/: up/ (local clone of cuddorg/cudd at d1857bf), catch2/ (Catch2 v3.4.0 install, the
version of Ubuntu 24.04's apt catch2 that upstream CI uses), pt/ (patched copy), build trees, tp/ (per-report runs).
Range: CD-001..CD-050 (no CD-042; no dddmp-only report in range), incl. CD-013/018 (not to be sent), CD-014
(CorrelHash only), the cudd part of CD-044 (RT-DDDMP writes CD-044-dddmp.md).
Status line: DONE (49 reports retargeted, committed; cleanup queued: review_queue/rt-a-clean-builds.py).

## 2026-12-14 11:16 UTC start
- Plan: build 4.0.0 with CI flags (-DCUDD_BUILD_WITH_STATS=ON -DCUDD_BUILD_TESTS=ON) against Catch2 v3.4.0; baseline
  ctest; per report: header + Upstream status row, 4.0.0 build commands (install layout: include/cudd/cudd.h,
  lib/libcudd.a; st.h/mtr.h/epd.h/cuddInt.h are not installed -> -I$CUDD_SRC/src), re-run repro on 4.0.0,
  diff with a/src/ paths + git apply --check, patched-copy repro + ctest (script, one patch at a time,
  incremental rebuild); finally all diffs together + ctest.
## 2026-12-14 11:25 UTC setup done, batch running, forks started
- Catch2 v3.4.0 built in scratch. Pristine 4.0.0 d1857bf with CI flags: 1955/1955 ctest pass (6.5 s).
- 4.0.0 install layout: include/cudd/{cudd.h,cudd.hpp,cuddObj.hh}, lib/libcudd.a (+ cmake config). st.h, mtr.h,
  epd.h, util.h, cuddInt.h are not installed (src/ of the tree; cuddInt.h includes <cudd/cudd.h> -> also -I include).
- .c sources: line numbers identical to 3.0.0 except mtrGroup.c (+1 after 776) and st.c (-1 after 915).
- Tools (scratch tools/): build.sh (ci/plain/san trees per tag), runrepro.sh, tp.sh (apply, build, repro, ctest,
  revert; regenerates the diff from pt with git diff), batch.sh, checkreport.py (report diff -> git apply --check on
  pristine 4.0.0 + same +/- lines as tested + private-path scan).
- All 49 reproducers re-run on pristine 4.0.0 (plain/san as in the reports): same as UPCHECK's runs.
  CD-021's repro included cudd.h before epd.h, so Cudd_EpdCountMinterm was implicitly declared (warning; also
  on 3.0.0): include order swapped. CD-015 needs ASAN_OPTIONS=halt_on_error=1 (else loops), as the report says.
- Batch patch test started (46 diffs; CD-013/018 skipped = fixed; CD-014 only the cuddBddCorr.c hunk; CD-044
  without dddmp). Forks: forkA CD-019..035, forkB CD-036..050 (notes in scratch notes-fork*.md); me CD-001..018.
- CD-001 retargeted (template).
## 2026-12-14 11:39 UTC CD-001..018 retargeted (CD-004, 011 await re-test)
- Tools: retarget.py (mechanical: Affects row, cudd/->src/ paths, -I$PREFIX/include/cudd, diff block replaced by
  the tested git diff of pt), edit.py (exact replacements + @patched/@status/@plainbuild/@actual-same/@analysis-same).
- CD-011: upstream tests/cuddTable.test.cpp:38 fails with our diff (requires Cudd_Prime(1) == 1; :39 requires
  Cudd_Prime(2) == 3). Test change added to the report diff (expects 2, 2, 2 for p = 0, 1, 2; adds the 32-bit end
  4294967291 -> itself, 4294967292 -> 0; drops a stale helper comment). Report also notes Cudd_Prime(1) == 1 (the
  3.0.0 report only mentioned p = 0); repro got a Cudd_Prime(1) line.
- CD-013 / CD-018: "Not to be sent" banner + Upstream status row; rest kept as 3.0.0 record. 4.0.0 repros clean.
- CD-014 rewritten for CorrelHash only. The old repro covered only the 3 functions fixed upstream (clean on 4.0.0).
  New repro evaluates CorrelHash's expression on a crafted pair (f*997+g == 2^31 mod 2^32): UBSan "negation of
  -2147483648", bin -2 of 11; fixed expression gives bin 2; plus Cudd_bddCorrelation calls (unchanged by patch).
  Evidence stays "source reading" for the library path (needs a real node pair hashing to INT_MIN).
- CD-017 (report correction): the 3.0.0 report said the sanitizer build prints "Mtr_ReadGroups -> NULL"; today
  both 3.0.0 (UPCHECK's v3 run) and 4.0.0 sanitizer builds print "-> tree" (the length check is folded away at
  -O1 too). Report now shows today's output.
- CD-015: the report's ASan frames said repro.c:15/13/11; the program as printed gives 14/12/10 (corrected).
- CD-005: severity note updated: only caller in the 4.0.0 tree is tests/legacy/cudd/testcudd.c.
## 2026-12-14 11:57 UTC DONE
- Batch: 46 diffs patch-tested one at a time on 4.0.0 (incremental CI-flag build + -O2 plain + ASan/UBSan
  installs; repro on the patched install + ctest). All 1955/1955 except CD-011 before its test change (1 failure:
  tests/cuddTable.test.cpp:38); CD-011 with the test change and CD-014 with the new repro re-tested: 1955/1955.
- CD-004: no legacy run in CMake; built tests/legacy/cudd/testcudd.c by hand: pristine 4.0.0 matches
  r7x8.1.out; patched differs in the one expected "Number of keys 991 vs 999" line (same as on 3.0.0).
- Forks: forkA (CD-019..035) and forkB (CD-036..050) finished; notes in scratch notes-fork{A,B}.md. Highlights:
  CD-021 include order; CD-025/026 cite PR #50 (tests left out the UB cases); CD-029 wording fixed (8 ASan
  reports then SEGV); CD-030 reference is extras/nanotrav/tests/data/s641.out, test_s641 does not compare; CD-033
  issue #117 item 6 is a different symptom; CD-038 cudd.h lines now include/cudd/cudd.h:454-455; CD-043 PR #98
  possibly related; CD-044 cudd part only (gen_conj rename), dddmp site -> CD-044-dddmp (RT-DDDMP).
  Incident: forkB applied/reverted CD-049 in pt/ once without the lock at 11:49:45-55 (after BATCH-DONE, before
  my locked re-tests; my CD-011 regen diff shows only CD-011). The combined run below covers all diffs anyway.
- No diff needed a line rebase (4.0.0 .c line numbers = 3.0.0 in all touched places); every report diff is
  the git diff of the tested copy (a/src/..., exact 4.0.0 hunk headers), git apply --check OK on pristine d1857bf
  (checkreport.py: 47/47 sendable reports; CD-013/018 keep their 3.0.0 diffs as record).
- COMBINED RUN (all/ = d1857bf + all report diffs, CD-029 left out because CD-030's diff replaces it, CD-013/018
  not applicable): 45 applied with git apply; CD-024 conflicts textually with CD-006 in Cudd_bddAndAbstractLimit
  (CD-006 adds `unsigned int live;` and rewrites the maxLive lines that are CD-024's context) -> merged by hand
  (check after the declarations); both reports now mention it. Build OK; ctest 1955/1955 pass. All repros run
  against the combined install: same as with the single patch except CD-003 (address-dependent stat line),
  CD-029 (CD-030's clause order), CD-044 (0 instead of 1 DebugCheck error: CD-003's fix), CD-014 (path masking).
- Cleanup: review_queue/rt-a-clean-builds.py (+ .md) removes 16 build/install dirs + 161 binaries (~850 MB).
