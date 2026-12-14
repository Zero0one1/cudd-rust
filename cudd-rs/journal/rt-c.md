# Journal: RT-C (retarget upstream reports CD-101..CD-151, non-dddmp, to cuddorg/cudd 4.0.0 @ d1857bf)

Brief: .temp/briefs/RETARGET.md (+ COMMON, UPSTREAM, PLAIN). Worktree .temp/wt/rt-c (branch trans-v2-rt-c).
Scratch .temp/scratch-rt-c/: upstream/ (local clone at d1857bf), catch2/ (Catch2 v3.4.0 installed, same version as
Ubuntu 24.04's apt catch2 used by upstream CI), build_suite.sh (CI flags: -DCUDD_BUILD_WITH_STATS=ON -DCUDD_BUILD_TESTS=ON).
Range (34 reports): CD-112..121, 123, 125..130, 132..142, 144..147, 149, 151 (CD-101..110, 122, 124, 143 are dddmp = RT-DDDMP).

## 2026-12-14 setup
- Catch2 v3.4.0 built and installed in scratch. Pristine 4.0.0 d1857bf suite: 1955/1955 ctest pass (7.8 s), full build 39 s.
- Tools (scratch-rt-c): i4/ i4san/ = pristine 4.0.0 installs (None -O2 -g; ASan/UBSan); mkinst.sh; pt.sh W DIFF..
  (worker tree w$W/src reset + git apply + suite + plain/san installs); bin/nanotrav4 = extras/nanotrav built by hand
  against i4 + cuddorg/dddmp main 4c9e9e1 (local copy of RT-DDDMP's clone; nanotrav's CMake fetches that repo).
- Template report: CD-125 retargeted (repro same on 4.0.0; patched: repro NULL x3, ctest 1955/1955).
- Split: helper H1 (fork) = C++/nanotrav/testcudd/legacy: CD-112..121, 137..142; helper H2 (fork) = library:
  CD-123, 126..130, 132..136, 144..147, 149, 151. Each helper: one build at a time (≤2 parallel total).
