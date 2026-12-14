# Journal: RT-A (retarget upstream reports CD-001..CD-050 to cuddorg/cudd 4.0.0 @ d1857bf)

Brief: .temp/briefs/RETARGET.md (+ COMMON, UPSTREAM, PLAIN). Worktree .temp/wt/rt-a (branch trans-v2-rt-a).
Scratch .temp/scratch-rt-a/: up/ (local clone of cuddorg/cudd at d1857bf), catch2/ (Catch2 v3.4.0 install, the
version of Ubuntu 24.04's apt catch2 that upstream CI uses), pt/ (patched copy), build trees, tp/ (per-report runs).
Range: CD-001..CD-050 (no CD-042; no dddmp-only report in range), incl. CD-013/018 (not to be sent), CD-014
(CorrelHash only), the cudd part of CD-044 (RT-DDDMP writes CD-044-dddmp.md).
Status line: STARTED.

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
