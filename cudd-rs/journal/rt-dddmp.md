# Journal of agent RT-DDDMP (retarget the dddmp reports to cuddorg/dddmp)

**Task:** brief .temp/briefs/RETARGET.md ("RT-DDDMP specifics"): retarget CD-095..110, CD-122, CD-124, CD-143
(+ new CD-044-dddmp.md for the dddmp site of CD-044) to cuddorg/dddmp main, built against cuddorg/cudd 4.0.0 d1857bf.
**Where I am:** see the last entry. Scratch: .temp/scratch-rt-dddmp/ (build.sh, suite.sh, run4.sh, diffs.py, rep/CD-*/).

## 2026-12-14 11:20 UTC setup and baseline
- Cloned https://github.com/cuddorg/dddmp (read-only): one branch `main` at 4c9e9e1 (2025-10-11), 7 commits, no tags.
  It is the 3.0.0 dddmp code with: licence header removed (9 lines, so every 3.0.0 line number is -9 in the same
  file), `dddmp.h` includes `<cudd/cudd.h>` instead of util.h, DDDMP_VERSION "DDDMP-4.0", `DDDMP_FREE` is now a
  do/while statement macro, a few FREE/ALLOC -> DDDMP_FREE/DDDMP_ALLOC in dddmpStoreMisc.c/dddmpStoreCnf.c.
  No other code change: all 19 reported dddmp defects are still in the code (repros below).
- Build: dddmp's CMake pulls cudd via FetchContent (GIT_TAG 4.0.0-rc2, FIND_PACKAGE_ARGS). I build with
  -DFETCHCONTENT_SOURCE_DIR_CUDD=<local clone of cuddorg/cudd at d1857bf>, -DCMAKE_BUILD_TYPE=None, -O2 -g (and an
  ASan/UBSan variant), then install dddmp + cudd into one prefix (lib/libdddmp.a, lib/libcudd.a, include/cudd/).
- Upstream build findings (not in our catalogue): (1) against an *installed* cudd 4.0.0 (find_package), dddmp's
  configure fails: "INSTALL(EXPORT) given unknown export cuddTargets" (CMakeLists.txt installs EXPORT cuddTargets
  instead of dddmpTargets); (2) even then src/dddmpInt.h includes "cuddInt.h", which cudd 4.0.0 does not install,
  so dddmp only builds with cudd as a CMake subproject. (3) dddmpInt.h's DDDMP_ALLOC is now plain malloc (cuddInt.h
  4.0.0 no longer pulls util.h, so ALLOC is undefined): allocation failures are no longer fatal via MMalloc.
- dddmp test suite: CMake option DDDMP_BUILD_TESTS exists but builds nothing (TODO). tests/testdddmp.c +
  tests/exp/test1..7.sh.in are autoconf templates. suite.sh builds testdddmp by hand (needs -I cudd src for
  cuddInt.h) and runs the 7 scripts (@top_srcdir@=../.., rm -f disabled). Baseline on unmodified main:
  6/7 FAIL only because the expected files say ".ver DDDMP-2.0" (DDDMP_VERSION changed in 5026c73, expected files
  not updated). With NORMVER=1 (accept that one line): 7/7 ok, plain and ASan/UBSan (no sanitizer report).
- Paths > 79 chars break testdddmp (fgets into an 80-byte buffer), so the scripts use relative paths.
- gh api: cuddorg/dddmp has 1 issue (#1, open, 2026-04, no comments: AFL++ fuzzing of the loader; its crashes at
  dddmpLoad.c:1079 (convertids[var]) and :1082 (bddIte on unchecked node ids) are CD-107's sites), 0 PRs.
- Reproducers on 4.0.0 (run4.sh, UPCHECK's extracted files, compile lines rewritten for the install layout):
  all 18 still fail the same way; differences vs 3.0.0 are only line numbers (-9), MMalloc frames gone, except
  CD-108 (the 2^64-4 byte malloc now returns NULL and the loader segfaults, instead of "CUDD: out of memory" exit),
  CD-107 (ASan now says heap-use-after-free for the same out-of-bounds read: allocation layout changed),
  CD-124(b) (UBSan now also reports the out-of-bounds int store/load: exact malloc sizes).
- All 20 diffs (incl. CD-044's dddmp hunk) apply with git apply --check after mapping dddmp/x -> src/x,
  dddmp.h -> include/cudd/dddmp.h, testdddmp.c -> tests/testdddmp.c (offset -9).
