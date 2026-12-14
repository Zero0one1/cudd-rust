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

## 2026-12-14T09:36:30Z all reports written (47), committed
- Reports: CD-101..110, CD-112..121 (me), CD-122..130, CD-132..136 (fork A, worker fa), CD-137..147, CD-149, CD-151
  (fork B, worker fb). Commits c986492, 7cb0b8f, 26eeb6e.
- Skipped (no report): CD-111 NOT REPRODUCED, CD-131 DUPLICATE of CD-130, CD-148 NOT REPRODUCED, CD-150 NOT REPRODUCED;
  CD-140 use-after-free part REFUTED (its memset part has a report).
- Patch tested: yes 42 (+ CD-140 yes with remaining unchecked allocations listed); no: CD-113 (C++ API design;
  option 1 tested), CD-129 (doc vs code; the doc-matching fix breaks mtr test_mtr), CD-136 (design; root cause in
  linear sifting, CD-086), CD-120 (SOURCE-ONLY, no reproducer; make check passes with the patch).
- Every report diff dry-runs cleanly on pristine 3.0.0 (scripts/chkdiffs.py). All diffs applied together to one
  pristine copy (scratch chk/all): builds; make check 29/30, the only failure is mtr test_mtr from CD-129 (expected).
- me worker with CD-101..121 fixes: make check 30/30 (test_obj now really compares, after the CD-121 filter fix).
- Catalogue corrections:
  - CD-103: SOURCE-ONLY -> REPRODUCED (/dev/full store; RLIMIT_FSIZE sweep).
  - CD-118: SOURCE-ONLY -> REPRODUCED: 10-bit counter, sink = all ones, `nanotrav -sink`: ASan/valgrind
    heap-buffer-overflow WRITE at ntrMflow.c:331 (catalogue says :282/:328; :282 is the loop, :331 the write).
  - CD-117: the crash is in the dump (Cudd_DumpDot -> ddFindSupport(NULL), ntrBddTest.c:1616), not in
    Cudd_Cofactor(dd,f,NULL), which returns f for a constant f.
  - CD-121: also hides the testmulti comparison; test_obj.log of the reference build has 4 sed errors; the fixed
    filter shows test.out line 82 stale (ABDD::EpdPrintMinterm prints no newline), multi.out matches.
  - CD-140 (fork B): memset sites are bnet.c 219-220 and 321-322 only; now reproduced by malloc-failure injection.
  - CD-143 (fork B): sscanf at testdddmp.c:571-572. CD-151 (fork B): 129 entries lost today (catalogue: 128).
  - CD-136 (fork A): root cause is `isolated` drift in cuddSwapInPlace after linear sifting (consequence of CD-086).
  - CD-127 (fork A): also an unused Cudd_Support and an unchecked Cudd_bddAnd at cuddUtil.c:1833.
  - CD-120: grouping itself is deterministic; the address dependence is in group order / heap insertion order and
    in the representative kept per group (unstable qsort); no visible output difference found.
- New observations (not catalogued): dddmpLoadCnf.c:1070 DDDMP_FREE(rootsPtrPtr) frees the caller's variable
  address; CNF load mode 1 leaks the cubes (CD-098 area); DD_NON_CONSTANT is not public (cudd.h);
  Dddmp_cuddBddDisplayBinary does not close files on error; the ADD store has the same failure-path issue as CD-103
  (mentioned in CD-103, not patched); nanotrav `-f` without a file prints "can not find cmd file (null)".
- Decisions for the user: CD-113 (how the C++ API reports "not constant"), CD-129 (doc vs code), CD-136 (options),
  CD-147 (setter check vs guard), CD-130 (fix exact only while groups stay contiguous), CD-121 (refresh test.out vs
  newline in ABDD::EpdPrintMinterm).
- A background `cc -x c -` command from an early CD-103 experiment (task b0ou7i0va) was left running; not killed per
  rules, it is bounded by the tool timeout.

## 2026-12-14T09:37:00Z cleanup queued, done
- Scratch is ~918 MB. Queued .temp/review_queue/upstream-c-cleanup.py (+ .md; --dry-run lists 133 paths, ~909 MB):
  removes builds/installs/san libs, w0, run/, cdebug/, chk copies and compiled reproducers; keeps {me,fa,fb}/s
  (git copies, one commit per fix), scripts/, chk/diffs/ and reproducer sources.
- Status: DONE. 47 reports in cudd-rs/upstream_reports.
