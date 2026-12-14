# Journal: APPDIFF (application-level differential campaign, branch trans-v2-appdiff)

**Status (top lines, kept current):** building the campaign driver `cudd-rs/appdiff/appdiff.py`
(+ `minimize.py`); smoke runs on nanotrav done, classification machinery being added. Next: full
nanotrav + testcudd campaigns (6 jobs, ~2 h), then minimise/classify every mismatch, PROGRESS row
"V-appdiff". Scratch: `/utils/trans_proj/.temp/scratch-appdiff/` (results/*.jsonl, mismatch/<case>/).
Resume: `python3 -I cudd-rs/appdiff/appdiff.py summary`, then continue with the seeds not yet in results/.

## Entries (append only)

### 2026-12-14 01:41 UTC — plan and first findings
- Plan: (1) nanotrav: random BLIF (10–60 inputs, 0–17 latches, growing size) + mutations of the 13
  circuits, random option sets covering every reordering/autodyn/ordering/feature flag, -p 0..4,
  dumps in all formats, -store then -loadfile; (2) testcudd: random .mat files, -p/-a/-c/-C/-g/-v/...;
  (3) testdddmp: no standalone Rust driver exists (the port is inside `cudd/tests/dddmp_testdddmp.rs`),
  so dddmp store/load is exercised through nanotrav -store/-loadfile with byte comparison.
- Driver design: each side runs in its own cwd with relative paths; limits by RLIMIT_CPU (timeout,
  kernel-enforced, no kill), RLIMIT_AS 3 GiB, RLIMIT_FSIZE 256 MiB, RLIMIT_STACK 1 GiB for both
  (the Rust nanotrav runs main in a 1 GiB-stack thread; with RLIMIT_AS 1 GiB it could not spawn it —
  first smoke run, 59/60 false mismatches).
- Filters: argv[0], `N sec` times, the util_print_cpu_stats block, documented soft counters
  (cache look-ups/hits/insertions/collisions/deletions, used slots, used unique buckets, nodes
  reclaimed, average distance, recursive calls), cache entries/memory in use only when the cache
  counters differ, address renaming per block (0x IDs, DumpBlif hex names), DOT structural hash.
- Finding: C is itself nondeterministic under ASLR (computed-table hashes use addresses): the same
  C880 run gave cache hits 88191..88507, peak live nodes 9673/9674, nodes allocated 66872/66876
  over 6 runs; `setarch -R` makes it deterministic. So "nodes allocated" and "peak live nodes"
  are cache-dependent too. Driver now re-runs C up to 6 times on a mismatch: `pass_aslr` if one C
  run equals Rust, `c_nondet` if every differing line also varies between C runs.
- C bugs seen so far: (a) bnet.c:763 `-drop` with a fanin never built (empty cover or all-'-'
  column) → Cudd_IterDerefBdd(NULL) SIGSEGV (Rust skips the NULL); generator now makes 97% of
  covers well-formed. (b) Cudd_CofMinterm on a constant (`-sign` with constant output) reads out
  of bounds (known defect, PROGRESS "CofMinterm OOB"); C prints denormal garbage, Rust 1.000/0.000.
