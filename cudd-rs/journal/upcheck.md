# Journal: UPCHECK (check the 146 upstream reports against the current upstream cuddorg/cudd)

Brief: .temp/briefs/UPCHECK.md. Output: cudd-rs/upstream_reports/UPSTREAM_STATUS.md + upstream_status.csv.
Scratch: .temp/scratch-upcheck/ (upstream = clone; b4/i4 = 4.0.0 plain build/install (-O2 -g, no NDEBUG,
like cbuild); b4san/i4san = ASan/UBSan (same flags as cbuild-san); rep/CD-NNN = per-report extracted
reproducers and outputs on 3.0.0 vs 4.0.0).

## 2026-12-14 10:28 UTC start; current line identified, builds done
- Clone of https://github.com/cuddorg/cudd.git. Refs: main = 3.0.0 = release = tag 3.0.0 = f54f533 (2016 import of
  cudd-3.0.0.tar.gz); develop = tag 4.0.0-rc1 = cd03687 (2025-07-23); tag 4.0.0-rc2 = 0e7d4d4 (2025-10-12);
  branch 4.0.0 = d1857bf (2025-12-12) = rc2 + 100 commits; 21 unmerged copilot/* branches.
- Our src_c (submodule 774ee84, not reachable in the clone any more) = f54f533 tree + README.md: library sources identical.
- CURRENT LINE = branch 4.0.0 @ d1857bf: newest, contains rc2, 102 commits over 3.0.0. develop/rc1 is an older side
  line (5 commits, CMake + C++ ADD/ZDD API + Cudd_addPickOneCube), superseded by "Initial 4.0.0-rc2".
- 4.0.0 vs 3.0.0 library source: layout moved to src/ + include/cudd/; dddmp REMOVED; cudd.h API identical (export
  macros only). Code changes only: cuddExact.c j+lower-1 -> j+lower (d49b14d, PR #100); st_strhash and
  MarkCacheHash unsigned (1052018, PR #23); array_hash unsigned (3a41765, PR #49); Mtr_ReadGroups frees root on bad
  flag (2e83c1b, PR #61); CUDD_VERSION moved to config.h. Unmerged branch copilot/fix-222384808...: scan-build
  fixes in cuddDecomp/Harwell (lny shift)/Linear/Table/ZddGroup.
- Built 4.0.0 with CMake (CMAKE_BUILD_TYPE=None, -O2 -g) and a sanitizer variant; installed to i4 / i4san.
