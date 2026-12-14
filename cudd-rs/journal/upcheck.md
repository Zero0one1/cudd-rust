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

## 2026-12-14 10:51 UTC all reproducers run on 3.0.0 and 4.0.0; diffs checked; issues/PRs matched
- Harness (scratch-upcheck/tools): extract.py pulls the Steps-to-reproduce files and command blocks of each
  report; runone.sh runs them with $PREFIX/$SRC/$BUILD pointing at 3.0.0 (cinstall[-san], src_c, cbuild[-san]) or
  4.0.0 (i4[-san], a 3.0.0-layout symlink tree onto upstream/src); bin/cc adds include dirs and sanitizer flags;
  norm.py masks addresses/PIDs/paths/times; compare.py diffs; actual.py checks each 3.0.0 run against the
  report's "Actual behaviour" (all low-overlap cases inspected by hand: crash messages formatted differently).
- Special builds: nanotrav and testcudd for both versions (tbin/; 4.0.0 nanotrav linked with the 3.0.0 dddmp
  sources because 4.0.0 fetches dddmp from a separate repository); DD_DEBUG libs (dbg3/dbg4) for CD-136.
- Results: identical behaviour on 4.0.0 for all non-dddmp reports except CD-013 and CD-018 (fixed upstream),
  CD-014 (3 of 4 hash functions fixed; CorrelHash remains), CD-075 (see below). Address-dependent diffs only
  (CD-003 list-length stat, CD-065/087/094/151 values vary by address, line-number shifts in nanotrav/testcudd).
- FINDING: upstream's partial fix of CD-075 (d49b14d, PR #100: skip test j+lower-1 -> j+lower) introduced a
  heap-buffer-overflow in updateEntry (cuddExact.c:836, past the getMatrix block sized with size - unused)
  plus a NULL store: CD-075's check.c crashes on 4.0.0 at n=5 seed 7 (plain: SIGSEGV). 3.0.0 does not crash
  there. Our CD-075 diff (hunk 3 rebased: context j+lower) fixes it: n=5 1000 seeds and n=6 500 seeds all
  optimal, no crash.
- Diffs: 109 apply with git apply on 4.0.0 after path mapping, 7 more only with GNU patch (also on 3.0.0:
  blank context lines lack the leading space; CD-054/055/062/063/068/087/123), 5 do not apply
  (CD-013/018 already fixed - patch -F3 would add a second Mtr_FreeTree = double free; CD-014 only the
  CorrelHash hunk applies; CD-075 hunk 3; CD-140 context changed by 1052018), 20 touch dddmp (removed).
- Fork helper matched issues/PRs (scratch gh/matches.md): issue #25 = CD-014 (st_strhash part); PRs #23/#49/#61/#100
  merged fixes; open PR #45 partial for CD-056; upstream tests assert buggy behaviour for CD-011 (Cudd_Prime)
  and CD-077 (zddReduceHeap LINEAR returns 1); open issue #117 (Hopper fuzzing) item 6 possibly CD-127.

## 2026-12-14 10:54 UTC DONE
- Outputs committed: cudd-rs/upstream_reports/UPSTREAM_STATUS.md, upstream_status.csv (146 rows).
  Counts: 123 STILL PRESENT (CD-014 partly fixed), 2 FIXED UPSTREAM (CD-013, CD-018), 21 CHANGED (CD-075; 19 dddmp; CD-121).
- No cargo build was made in this worktree (nothing to cargo clean). Scratch build artefacts (~833 MB) queued for
  deletion: .temp/review_queue/upcheck-clean-builds.py (+ .md). Clone kept (11 MB) with i4/i4san and all text outputs.
- Open: cuddorg/dddmp not checked (needs permission); Catch2 suite of 4.0.0 not run with our diffs (Catch2 not installed).
