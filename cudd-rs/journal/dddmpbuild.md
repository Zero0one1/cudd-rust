# Journal of agent DDDMPBUILD (dddmp build/packaging report + CD-107 as a comment on cuddorg/dddmp#1)

**Task:** .temp/briefs/DDDMPBUILD.md: write upstream_reports/DDDMP-BUILD.md (4 build/packaging items on
cuddorg/dddmp main 4c9e9e1) and turn CD-107.md into a draft comment for cuddorg/dddmp issue #1.
**Where I am:** see the last entry. Scratch: .temp/scratch-dddmpbuild/ (fresh clones dddmp/, cudd/; cudd-rc2,
cudd-400 = cudd d1857bf, cudd-400A = d1857bf + option-A patch; fix/ = git repo with branches item1, optA,
item3a, item3b, item4, combined; scripts/ suite.sh matrixA.sh matrixC.sh; i1repro/fwd.c).

## 2026-12-14 12:34 UTC verification of the four items (fresh clones today)
- cuddorg/dddmp main still 4c9e9e1, 1 issue (#1, open, 0 comments), 0 PRs. dddmp pins cudd tag 4.0.0-rc2
  (0e7d4d4); cudd 4.0.0 branch head d1857bf.
- Item 1 (install(EXPORT cuddTargets)): README steps (FetchContent rc2) succeed, but the install has
  lib/cmake/cudd/dddmpTargets.cmake that defines only cudd::cudd, pointing at lib/libcudd.a which is not
  installed; no dddmp target, no dddmpConfig.cmake (find_package(dddmp) fails). Against installed cudd
  d1857bf: "CMake Error: INSTALL(EXPORT) given unknown export "cuddTargets"". Against installed rc2: rc2's
  cuddConfig.cmake includes a cuddTargets.cmake rc2 never installs (cudd issue). The fix
  install(EXPORT dddmpTargets) fails with rc2 as subproject ("requires target cudd that is not in any export
  set"), so the fix also bumps GIT_TAG to d1857bf (4.0.0 branch, which installs cuddTargets).
- Item 2 (cuddInt.h): against installed cudd: fatal error cuddInt.h: No such file. Extra: with
  BUILD_SHARED_LIBS=ON libdddmp.so has 6 unresolved st_* symbols (libcudd.so is built with hidden
  visibility); linking a program fails. Only st_* are needed as functions; the rest are struct fields/macros.
- Item 3: 6/7 scripts fail, the only diff is ".ver DDDMP-2.0" vs "DDDMP-4.0" (21 files; 1.bdd, 2.bdd CRLF).
- Item 4: DDDMP_BUILD_TESTS=ON builds nothing ("No test configuration file found").
- Found while testing (cudd side, not dddmp): cudd 4.0.0 d1857bf does not link libm (removed in 99ed7ee);
  static consumers fail with undefined exp/log/pow.

## 2026-12-14 12:43 UTC fixes tested, report and draft comment written
- Diffs (scratch diffs/, branches in fix/): item1 install(EXPORT dddmpTargets) + cmake/dddmpConfig.cmake.in +
  GIT_TAG d1857bf; item2 option A = cudd side (cudd::internal INTERFACE target, internal headers installed to
  include/cudd/internal, st.h "#pragma GCC visibility push(default)", libm link restored) + one dddmp line
  (PUBLIC $<BUILD_INTERFACE:cudd::internal>); item3 (a) sed the 21 expected files to DDDMP-4.0 (17 at line
  1, 4 CNF files at line 5; 1.bdd/2.bdd CRLF kept), (b) DDDMP_VERSION back to "DDDMP-2.0"; item4
  tests/CMakeLists.txt (copies exp data, configure_file scripts with top_srcdir=../.., 7 add_test).
  The four dddmp diffs apply in order with git apply; result == tested combined tree (checked byte-wise,
  also for the diff blocks pasted in the report).
- Tests: combined dddmp + patched cudd, ctest 7/7 in 5 builds (subproject static/shared/ASan+UBSan, installed
  static/shared), 0 sanitizer messages; consumer find_package(dddmp) static+shared runs; patched cudd Catch2
  1955/1955 (CI flags, Catch2 3.4.0 from scratch-rt-a, read-only); libcudd.so exports 25 st_* (0 local).
  Item1 alone with real FetchContent from GitHub at the d1857bf pin: builds/installs, consumer OK with a
  libm workaround. Item3a/3b alone: 7/7. Item4 alone: 1/7 (expected; stale files).
- First st.h attempt used CUDD_API per prototype (config.h's macro is dllimport on Windows -> would break
  static Windows builds); replaced by the GCC visibility pragma, retested.
- CD-107 draft comment for cuddorg/dddmp#1: issue bugs 1, 4, 5 reproduced exactly with 3-node text files
  (rc2 + ASan: cuddBddAndRecur cuddBddIte.c:1009 / cuddBddXorRecur :1144 (issue says :1142) /
  dddmpLoad.c:1079), all fixed by CD-107's diff (load returns NULL). Bugs 2, 3, 6 are header-reader paths:
  .orderedvarnames before .nvars -> heap-buffer-overflow at dddmpLoad.c:446 (bug 2's line); not confirmed
  as the issue's cause; not catalogued.
- New C defects seen (not catalogued, not written up): (1) dddmpStoreBdd.c:428-431 and dddmpStoreAdd.c:~424
  generate "DUMMY%d" into DDDMP_ALLOC(char, 10): heap-buffer-overflow for variable index >= 10000 when a
  varnames entry is NULL (ASan-reproduced, i1repro/dummy.c); (2) the header-order issue above.
- cudd notes in the report: rc2 installs no cuddTargets.cmake; 4.0.0 d1857bf does not link libm (99ed7ee);
  open cuddorg/cudd PR #22 removes src/config.h (affects option A's install list).
- Cleanup queued: .temp/review_queue/dddmpbuild-cleanup-builds.py (+ .md), 89 paths, ~500 MB.
