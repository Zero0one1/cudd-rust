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

## 2026-12-14 11:44 UTC all 19 dddmp reports retargeted + new CD-044-dddmp.md
- Method (scratch): rep/CD-*/files = UPCHECK's extracted reproducers; run4.sh rewrites the compile line for the
  install layout (-I$PREFIX/include/cudd -I$PREFIX/include, libdddmp.a + libcudd.a); ptest.sh applies one diff to a
  clean dddmp-w, regenerates the diff (rep/CD/final.diff), rebuilds plain + ASan/UBSan, reruns the reproducer and
  the suite; do.sh rebuilds a report from the 957f4f9 original: reflines.py (3.0.0 -> 4.0.0 line refs in prose
  and output blocks), then rt.py with specs/CD-*.py (table rows, Steps build block, Actual header, fix diff,
  REPL edits, test note). checkall.py: every report's diff applies to pristine main and equals the tested diff.
- Per report: patch tested yes for all 20 (reproducer as expected + suite 7/7 plain and ASan/UBSan, 0 sanitizer
  messages). Diffs: all regenerated against main (offset -9); whitespace of added lines cleaned in CD-109 and
  the CD-044 dddmp hunk. No diff needed a real rebase.
- Facts changed on cuddorg/dddmp: CD-108 (load crashes with SIGSEGV in Cudd_Ref(NULL) at src/dddmpLoadCnf.c:985
  after reading rel[-2], because DDDMP_ALLOC is plain malloc and the 2^64-4 byte malloc returns NULL; 3.0.0 exits
  via MMalloc's out-of-memory handler; title changed to "... asks for 2^64-4 bytes and crashes", README index
  needs the new title); CD-107 (ASan says heap-use-after-free instead of heap-buffer-overflow for the same
  out-of-bounds read, plus a UBSan line; related cuddorg/dddmp issue #1); CD-124(b) (UBSan now also reports the
  overflow: with plain malloc the compiler knows the object size; correction of my first entry, it is not about
  rounding); CD-143 (garbage range: under valgrind this build creates variables until stopped, no OOM exit).
- Report corrections (also wrong for 3.0.0): CD-097 said Cudd_DebugCheck errs "after the first load"; it returns 0
  after the first load and errs (then crashes) after the second (checked on 3.0.0 and 4.0.0). CD-124 cited
  dddmpLoadCnf.c:832 for the overflowing store; it is :833 in 3.0.0 (:824 on main), as ASan says.
- Not re-run on 4.0.0 (marked "CUDD 3.0.0" in the text): CD-103's RLIMIT_FSIZE test, CD-109's 300-function sweep.
- CD-044-dddmp.md (new, RT-A owns CD-044.md): the dddmp site was source-only in CD-044; now reproduced with the
  public API (n extra Cudd_bddNewVar to use up the free list + termination callback): 12 of 2100 loads crash at
  src/dddmpLoad.c:1099 cuddRef(NULL) on main and on 3.0.0; with the CD-044 dddmp hunk: 12 return NULL, 0 crash.
- All diffs together on one main copy: 18 apply in order with git apply, CD-044-dddmp needs patch offsets, CD-107's
  last hunk conflicts with CD-099 (context line rootids[i] -> rootids[j]; applied with that context). Semantic
  interaction: CD-096 adds cuddRef/cuddDeref(pnodes[i]) after Cudd_addIte, which needs a NULL guard once
  CD-044-dddmp's NULL handling is in (guard added in the combined tree; notes added to CD-096, CD-107,
  CD-044-dddmp). Combined tree: suite 7/7 plain and ASan/UBSan, 0 sanitizer messages; all 20 reproducers give
  the same output as with their single fix (CD-143 too, under valgrind).

## 2026-12-14 11:44 UTC done
- Cleanup queued: .temp/review_queue/rt-dddmp-cleanup-builds.py (+ .md): 153 paths, ~750 MB of build trees,
  prefixes, suite work dirs and binaries in scratch-rt-dddmp; sources, scripts, specs, diffs, text outputs kept.
- For the manager: README index needs CD-044-dddmp (new) and CD-108's new title; UPSTREAM_STATUS/csv rows for the
  19 dddmp ids can become STILL PRESENT on cuddorg/dddmp main 4c9e9e1 (CD-108 behaviour changed: crash).
- Possible extra upstream items (not written as reports): dddmp CMake install(EXPORT cuddTargets) breaks
  configure against an installed cudd; dddmpInt.h needs cudd's uninstalled cuddInt.h; tests/exp expected files
  still say DDDMP-2.0 (6/7 scripts fail on unmodified main); DDDMP_BUILD_TESTS unused.
