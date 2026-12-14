# Journal: RT-C (retarget upstream reports CD-101..CD-151, non-dddmp, to cuddorg/cudd 4.0.0 @ d1857bf)

Brief: .temp/briefs/RETARGET.md (+ COMMON, UPSTREAM, PLAIN). Worktree .temp/wt/rt-c (branch trans-v2-rt-c).
Scratch .temp/scratch-rt-c/: upstream/ (local clone at d1857bf), catch2/ (Catch2 v3.4.0 installed, same version as
Ubuntu 24.04's apt catch2 used by upstream CI), build_suite.sh (CI flags: -DCUDD_BUILD_WITH_STATS=ON -DCUDD_BUILD_TESTS=ON).
Status: DONE (34/34 retargeted, all committed; combined run 1955/1955; cleanup queued).
Range (34 reports): CD-112..121, 123, 125..130, 132..142, 144..147, 149, 151 (CD-101..110, 122, 124, 143 are dddmp = RT-DDDMP).

## 2026-12-14 setup
- Catch2 v3.4.0 built and installed in scratch. Pristine 4.0.0 d1857bf suite: 1955/1955 ctest pass (7.8 s), full build 39 s.
- Tools (scratch-rt-c): i4/ i4san/ = pristine 4.0.0 installs (None -O2 -g; ASan/UBSan); mkinst.sh; pt.sh W DIFF..
  (worker tree w$W/src reset + git apply + suite + plain/san installs); bin/nanotrav4 = extras/nanotrav built by hand
  against i4 + cuddorg/dddmp main 4c9e9e1 (local copy of RT-DDDMP's clone; nanotrav's CMake fetches that repo).
- Template report: CD-125 retargeted (repro same on 4.0.0; patched: repro NULL x3, ctest 1955/1955).
- Split: helper H1 (fork) = C++/nanotrav/testcudd/legacy: CD-112..121, 137..142; helper H2 (fork) = library:
  CD-123, 126..130, 132..136, 144..147, 149, 151. Each helper: one build at a time (≤2 parallel total).

## 2026-12-14 11:53 UTC DONE: all 34 retargeted (H1: commits 928d7b8, 1efd1a5; H2: ab20eab, 7921c4d, d2dcd47; template 941fd42)
- Every report: Affects 4.0.0 path first + 3.0.0, `Upstream status` row, 4.0.0 build commands (+3.0.0 line), repro
  re-run today on 4.0.0 (all 34 still show the defect, same as 3.0.0 up to addresses/line numbers), diff against
  d1857bf (chkdiff.py: all 33 diffs pass `git apply --check`; CD-136 has no diff).
- Each diff tested alone on a patched copy: repro as expected + Catch2 suite 1955/1955 (33/33). nanotrav/testcudd/legacy
  C++ fixes additionally checked by hand (13 extras/nanotrav/tests reference outputs unchanged; r7x8.1.out unchanged).
- Patch tested: yes 30; no (design decision) 3: CD-113 (option 1 tested), CD-129 (option 2 tested, passes suite; only
  legacy tests/legacy/mtr output breaks, not run by CMake), CD-136 (no diff; re-run on 4.0.0 DD_DEBUG build).
- Diffs changed: CD-140 rebased (context from 1052018); CD-123 blank-context whitespace fixed; CD-128 and CD-151 gained
  test hunks (upstream tests that run the bug but accept it: cuddApa.test.cpp "Print with rounding up" checks only "e+";
  cuddLCache.test.cpp:975-977 comment accepts lost entries after resize). Each test hunk alone fails on unpatched 4.0.0.
- Facts changed on 4.0.0: CD-121 and CD-142 (legacy scripts/testcudd no longer built or run), CD-129 (blocking test is
  legacy only), CD-135 (default Release build has NDEBUG: no abort, only CD-021's tiny error; Debug/None abort),
  CD-151 (seen upstream in a test comment; UPSTREAM_STATUS missed it).
- Upstream tests encoding the behaviour: CD-151 (comment accepts it), CD-128 (weak check); CD-113/115/116 C++ tests
  commented out upstream (would need REQUIRE changes when enabled).
- Combined run: all 33 diffs applied together to one d1857bf copy with no conflict (29 files): ctest 1955/1955 (11.4 s);
  nanotrav 13 reference outputs same; testcudd r7x8.1 same as pristine.
- Cross-range overlaps: CD-127's diff includes CD-033's fix (RT-A): RT-A's CD-033 diff does not apply on top of
  CD-127 (src/cuddUtil.c:1715) - send them together / apply only one. CD-133 and upcheck's rebased CD-075 diff apply
  together.
- Environment note (H1): LD_PRELOAD=libstdbuf.so stops ASan binaries; run them with `env -u LD_PRELOAD`.
- Aside (H2, not investigated): tests/cuddObj.test.cpp:2771/2796 comment out C++ SolveEqn tests ("heap-buffer-overflow
  in cuddSolveEqnRecur"); not the CD-126 leak and not in our catalogue.
- User decisions: CD-113 C++ "not constant" API option; CD-129 code vs doc option; CD-135 severity (medium; on 4.0.0
  only assertion builds abort); keep test hunks in CD-128/CD-151?; CD-121 worth sending (legacy only)?
- Cleanup: review_queue/rt-c-clean-builds.py (+.md), ~900 MB of build trees and binaries; sources/outputs kept
  (scratch ~100 MB after). Helper notes: scratch-rt-c/notes-h1.md, notes-h2.md.
- Count precision: Patch tested yes 30 + CD-120 (source-only, no reproducer: patched nanotrav checked for unchanged
  output and suite only) + no 3 (CD-113, CD-129, CD-136) = 34.
