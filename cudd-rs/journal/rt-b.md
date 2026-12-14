# Journal: RT-B (retarget upstream reports CD-051..CD-094 to cuddorg/cudd 4.0.0 @ d1857bf)

Brief: .temp/briefs/RETARGET.md. Range: CD-051..CD-094 (CD-095..CD-100 are dddmp -> RT-DDDMP), incl. CD-075 rewrite.
Worktree .temp/wt/rt-b (branch trans-v2-rt-b). Scratch .temp/scratch-rt-b/ (up4 = local clone of 4.0.0 d1857bf,
catch2 = Catch2 v3.16.1 install for upstream's test suite).
Status line (update): STARTED.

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
