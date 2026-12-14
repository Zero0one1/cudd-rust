# Journal of UPSTREAM-C (upstream-ready reports CD-101..CD-151)

Status line: see the latest entry at the bottom.
Task: write cudd-rs/upstream_reports/CD-NNN.md for each VERIFIED / SOURCE-ONLY defect in CD-101..CD-151
(brief .temp/briefs/UPSTREAM.md). Scratch: .temp/scratch-upstream-c/. Branch trans-v2-upstream-c.

## 2026-12-14T09:00:24Z start
Plan: re-run reproducers (run_all.sh with CD_OUT in scratch), write standalone repros, one patched copy of src_c
with all suggested diffs batched (configure + make -j4 + make check), re-run repros against it, write reports.
Skipped by rule: CD-111 (NOT REPRODUCED), CD-131 (DUPLICATE of CD-130), CD-148 (NOT REPRODUCED),
CD-150 (NOT REPRODUCED). CD-140: REFUTED use-after-free part skipped; SOURCE-ONLY memset part gets a report.

## 2026-12-14T09:15:31Z setup done, CD-101..103 written
- All reproducers in range re-run against .temp/cinstall(-san): 44 PASS, 4 SKIP (CD-111/136/148/150; 136 needs DD_DEBUG lib, built in scratch/cdebug).
- Infra: scratch-upstream-c/scripts/{setup_worker,build_worker,mksan,runrepro}.sh; worker "me" = patched git copy me/s + build + inst.
- Observation (not in catalogue): make check's dddmp tests 2 and 4 fail when the source tree path is long: testdddmp reads
  file names with fgets(…, 80) (DDDMPTEST_MAX_STRING_LENGTH, testdddmp.c:42/2281), so paths >79 chars are split. Worker
  source dirs are named "s" to stay below the limit. Pristine copy then passes 30/30.
- Observation: installed dddmp.h includes util.h and config.h, which make install does not install; the reports
  add -I$SRC/util -I$SRC to the build line.
- CD-103 (SOURCE-ONLY in catalogue) is now REPRODUCED: store to unbuffered /dev/full -> failure path leaves nodes out
  of the unique table (DebugCheck "wrong number of total nodes", duplicate node of x0&x1); truncated binary load ->
  valgrind uninitialised read at dddmpLoad.c:963. Fix also needs marking nodes before DddmpUnnumberBddNodes
  (restore only relinks visited nodes). Patched copy: RLIMIT_FSIZE sweep through the node section all clean.
- Forks: fork A writes CD-122..136 (worker fa), fork B CD-137..151 (worker fb). I do CD-101..121.
