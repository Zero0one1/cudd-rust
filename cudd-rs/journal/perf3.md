# PERF3 journal (trans-v2 speed answer: re-measure, drop-in capi, obj overhead)

Status line: see the newest entry. Worktree /utils/trans_proj/.temp/wt/perf3, branch
trans-v2-perf3 (from origin/trans-v2 6c48614). Scratch: .temp/scratch-perf3/ (suite logs,
nanotrav drop-in harness run_nt.py, patch_nt.py, combine.py).

## 2026-12-14 04:31 UTC
- Plan: (1) bench suite 5 on trans-v2, twice, combine min; check >5% regressions vs perf2;
  (2) C nanotrav + testextra linked against libcudd_capi.a (perf profile) vs libcudd.a;
  (3) `cudd::obj` versions of queens/adder-bad/image/zsetops, `cudd-bench run obj`, `objsuite`.
- Machine: 20 cores, load 45..67 the whole time (other agents' fuzzers/tests); /proc/stat showed
  0% idle on every core. All runs pinned with taskset, min of N.
- Library diff 7f44416..trans-v2 under cudd/src: only export.rs (DumpBlif node-id offset) and
  fault.rs (cfg(test/feature fault-injection), not compiled in the bench). So no hot-path change
  can exist; "regressions" in the suite are noise. Verifying with a Rust-vs-Rust run of the bench
  built at 7f44416 (git archive into scratch, same target dir).
- Suite runs: 0.81 and 0.92 geomean (52 workloads); min-of-both 0.92 (perf2: 0.94 on the same set
  by the table values). Run-to-run spread per workload up to 2x (queens:9 0.42 vs 0.89).
- C nanotrav cannot link capi as is: it includes cuddInt.h and reads DdNode->index, cuddT/E,
  DD_ONE/DD_ZERO and writes dd->siftMaxVar, nextDyn, maxGrowth, ... (the field writes corrupted
  the Rust CMgr box: free(0x8) in Cudd_Quit). patch_nt.py rewrites those to the public cudd.h
  calls (Cudd_NodeReadIndex, Cudd_T, Cudd_SetSiftMaxVar, ...); BOTH sides are built from the
  patched sources. st/util/mtr from the C build (libsupport.a), Dddmp_cuddBddStore/Load stubbed
  (not used by the standard examples). Result: 12/12 golden-file matches on both sides
  (rcn25 separately), C == Rust output on every case.
- testcudd.c not practical (23 direct internal accesses); testextra linked as in run_upstream.sh.

## 2026-12-14 04:45 UTC — done
- Suite (2 passes, min): Rust/C 0.92 over 52 (passes 0.81 / 0.92); perf2 table 0.94 on the same set.
- Bench built at 7f44416: 52/52 fingerprints bit-identical to trans-v2. Direct Rust-vs-Rust on the
  11 flagged workloads: 0.77..1.36 both directions = noise. No regression, nothing to bisect.
- Drop-in (capi perf .a vs libcudd.a), 22 cases: output identical C vs Rust, 13/13 golden;
  capi/C geomean 0.98 (on), 0.78 (off), testextra 0.89; rcn25 51.0 s vs 56.8 s, 148 vs 243 MiB.
- obj vs C-style: geomean 1.00 (0.87..1.15), results = C.
- RESULTS.md: new section at the top, old sections kept below a separator. PROGRESS row + log.
- Lesson: wait4 ru_maxrss of a Python-forked child includes the Python image (11 MiB floor);
  use /usr/bin/time %M. A self-written old build via `git archive` + shared target dir is a cheap
  "bisect" that needs no worktree.
