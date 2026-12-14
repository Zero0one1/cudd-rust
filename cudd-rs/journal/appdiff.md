# Journal: APPDIFF (application-level differential campaign, branch trans-v2-appdiff)

**Status (top lines, kept current):** campaign running (`.temp/scratch-appdiff/logs/campaign1.sh`:
testcudd seed 1 done, 3000 cases; nanotrav seed 1, 4000 requested, script timeout 6600 s, done
flag `logs/nanotrav-1.done`). Merged trans-v2 (fbf02b4). Fixed: NULL inames in dot/DDcal dumps
(4106efc). Next: when nanotrav-1 is done, testcudd seed 2 on the merged tree, `appdiff.py recheck`
(40 C re-runs) over mismatch/, minimise + classify the rest, gates, PROGRESS row "V-appdiff".
Scratch: `/utils/trans_proj/.temp/scratch-appdiff/` (results/*.jsonl, mismatch/<case>/).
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

### 2026-12-14 02:22 UTC — merge, rediscovery, first classifications
- Port bug #1 (testcudd `-a 12`/`-a 13`, unique slots 10496 vs C 7680): cuddWindowReorder ran the
  DD_DEBUG-only extra ddWindow3/4 pass after ddWindowConv3/4. My fix 8af86f0 duplicated PERF2's
  5b9fde0 (already in trans-v2, test window_conv_mult.rs): independent rediscovery. Merged trans-v2
  (fbf02b4), conflict resolved to trans-v2's version; kept `difftest/tests/window_conv_appdiff.rs`
  (random-sweep companion, failed before the fix: Window4Conv slots 4864 vs 4608).
- Release binaries rebuilt on the merged tree at 02:07 UTC; nanotrav-1 cases before about #380 ran
  on the pre-merge binary, the rest on the merged one (nanotrav rebuilt again 02:16 with 4106efc).
- Port bug #2 (nanotrav 287, 598, 663; dot/DDcal dumps with -closure/-envelope/-trav -dumpfile):
  Bnet_bddArrayDump sets non-input names to NULL; Cudd_DumpDot/DDcal print NULL as the index
  (`" 28 "`, `v28`); the port used the string "(null)". Fixed in 4106efc (core-fix:
  dump_dot_nullable/dump_ddcal_nullable + nanotrav passes None), regression test
  difftest/tests/dump_null_names_appdiff.rs (fails with the old names). Recheck: all 3 now pass.
- Genetic roulette over-read (cuddGenetic.c:882, popsize < nvars) changes the number of
  Cudd_Random draws (C 384 vs Rust 382), which shifts later random choices: GenConjDecomp
  (`lastTimeG`, #539) and PickOneMinterm in -scc (#127). Driver recheck: re-run with
  -genepop = nvars; both sides then agree → `c_bug_genetic_roulette`.
- testcudd #132 (1x8 matrix, -a 14 -n 7, peak 189 vs 199): C deterministic, Rust gets more cache
  hits that revive dead nodes in addMMRecur; with `-x 65536` both 189 → cache artefact (the
  computed table is keyed by addresses). Driver: big-cache recheck (cache 2^20) → `cache_artefact`.
- C crashes classified (Rust fails cleanly or completes): -drop NULL (bnet.c:763); -node of an
  internal node gives NULL dd at dump (C crashes for dot/blif/mv, empty file for daVinci/DDcal;
  Rust prints "BDD dump failed."); -cofest NULL errorVar (ntrBddTest.c:1610); Ntr_buildTR NULL
  with -node (ntr.c:417, main.c:294, Ntr_Envelope, ntrShort.c:134); cuddEssent bitVectorRead/
  computeClauses (known); testcudd testWalsh/testHamming Cudd_Ref(NULL) under -D (C SIGSEGV, Rust
  panic "cuddUniqueInter", stdout prefix OK).
- Lesson: 6 C re-runs are not always enough to see C's ASLR spread (30 needed for #157/#333);
  `recheck` subcommand uses 40.
- Numbers so far: testcudd-1 3000: 2701 pass, 182 pass_aslr, 73 c_nondet, 29 c_crash, 15 mismatch
  (pre-merge). nanotrav-1 at 1984: 1657 pass, 13 pass_aslr, 60 c_nondet, 131 c_crash, 90 limit,
  33 mismatch (old classification logic; to be rechecked).
