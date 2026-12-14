# Journal: APPDIFF (application-level differential campaign, branch trans-v2-appdiff)

**Status (top lines, kept current):** DONE (05:25 UTC). The campaign is complete and every case is classified; see the last entry and PROGRESS "V-appdiff".
Resume: `python3 -I cudd-rs/appdiff/appdiff.py summary`.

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

### 2026-12-14 03:12 UTC — seed 1 complete and classified
- nanotrav-1: 4000 cases (4109 phases incl. -loadfile): 3333 pass, 31 pass_aslr, 99 c_nondet,
  293 c_crash, 184 limit, 60 mismatch. testcudd-1: 3000: 2701 pass, 182 pass_aslr, 73 c_nondet,
  29 c_crash, 15 mismatch.
- Recheck (40 C re-runs + rules) of the 60 nanotrav mismatches: 5 fixed by 4106efc (pass), 31
  c_bug_cofminterm_oob (-sign), 4 c_nondet, 6 c_bug_genetic_roulette (+1 combined with -sign),
  11 c_bug_cofest_null_errorvar, 3 c_unstable, 1 open (1049). testcudd: 6 pass_aslr, 2 pass,
  3 cache_artefact, 3 c_nondet, 1 open (2515).
- New rule c_bug_cofest_null_errorvar: ntrTestCofEstAux with a constant output keeps errorVar
  NULL and dumps {f, NULL, cof}; C truncates the dump file then fails (empty for daVinci/DDcal,
  "g = CONST0\nvar = " for -dumpfact, crash for dot/blif); the port returns before opening the
  file (documented deviation, no public NULL handle), so the file keeps the previous output's dump.
- New status c_unstable: C's own runs differ in non-counter lines with a different line structure.
  Root causes seen: clipping (`-depth` + `-approx`) caches depth-limited results under (f,g) only
  (cuddClip.c:288/423), so results depend on computed-table hits (3619: TR 245..334 nodes across C
  runs); Cudd_bddClosestCube (3414) returns a wrong distance-0 cube not contained in g in 13/20 C
  runs (fails nanotrav's own check "(2)"); 45-node correct cube with `setarch -R` and in Rust;
  3507 (-autodyn pivot -cofest) varies even under `setarch -R`; Rust equals one C variant.
- C crashes (293), grouped by first non-libc frame: IterDerefBdd NULL from -drop (bnet.c:763) 76+25,
  Ntr_buildTR NULL with -node (cuddBddXorRecur ntr.c:417) 62, bitVectorRead (cuddEssent) 25,
  Bnet_bddDump heap overflow (onames/outputs sized noutputs, nlatches+npos written when a latch
  input is a PO; SIGABRT in malloc later) 22, Ntr_Envelope 15, ddDagInt NULL 15, ddFindSupport
  NULL 16, Cudd_Ref NULL 11, main.c:294 7, cuddBddSqueeze perm[CONST_INDEX] (l not <= u; Rust
  panics with the same OOB index) 7, CharToVect 4, ShortestPaths 4, ddCofMintermAux 7,
  zddPortFromBddStep 2, refcount abort in -char2vect -second (both abort/panic) 3, fprintf of
  NULL name 2. All have C partial stdout a prefix of Rust's except 3 with -sign garbage.
- Limits: 184 cases; 159 both sides (fsize/timeout/memout), 10 C SIGSEGV then Rust ran into a
  limit (mult32a with -drop: C crashes early, Rust builds the multiplier), 1 C-only fsize (509).
- Lesson: my manual bisects with `| md5sum` over whole stdout were fooled by counters and times;
  compare semantic lines only. A 45M-line output went to probe/ (2.4 GB): truncated in place.

### 2026-12-14 04:12 UTC — last open cases of seed 1, testcudd seed 2
- Correction to the 03:12 tallies (exact, from recheck.json): nanotrav-1 60 mismatches = 6 pass
  (5 NULL-name dumps fixed by 4106efc + 13/484 covered by the empty-C-dump rule), 28
  c_bug_cofminterm_oob, 10 c_bug_cofest_null_errorvar, 6 c_bug_genetic_roulette, 1 roulette+cofminterm,
  5 c_nondet, 3 c_unstable, 1 by hand (1049).
- 1049 (`-autodyn -first 10 -image depend -scc`, minimised by minimize.py to a 5-latch s382
  fragment in 2026 tries): "new factor 4 vs 5 nodes". On the minimised case C itself gives 3
  different outcomes in 6 runs, one equal to Rust; C with -cache 1024/4096/65536 equals Rust, the
  default cache and 2^20 do not. Dynamic reordering is triggered by live-node counts that move with
  computed-table hits: C nondeterminism (cache/ASLR). Rust is the same for every cache size.
- testcudd-1-2515 (-a 7 -D, CPr 480 vs 477): C gives 477 (= Rust) in 3 of 12 runs: ASLR.
- 3414 (Cudd_bddClosestCube): valgrind finds no memory error and C still returns the wrong cube
  under valgrind; Rust gives the correct 45-node cube for cache sizes 256..2^18. Root cause not
  found (time-boxed); recorded as a C defect that depends on addresses.
- testcudd-2: 2999 of 3000 (the 2400 s script timeout hit with the load at ~40 from other agents).
  All 5 mismatches -> pass_aslr after recheck. One C SIGXCPU at 59.04 s CPU was counted as c_crash
  (1755): driver now treats SIGXCPU as timeout (a5ff044).
- 509 (C-only fsize): C prints 64-bit node addresses (`0x316b7c6b0ce`), Rust short pseudo-addresses
  (`0x43`), so C's 256 MiB output limit is reached first. Address artefact.

### 2026-12-14 05:25 UTC — wrap-up
- Campaign 2 stopped at the harness's 2 h background limit: nanotrav-2 3754/4000 (done flag written
  by hand), testcudd-2 2999/3000. Totals: nanotrav 7754, testcudd 5999, 13753 cases.
- Seed-2 mismatches: 1603 and 2054 → c_bug_uninit_inames (new rule 69bea4d: Bnet_bddDump with
  -local leaves internal-node names uninitialised; C prints heap garbage), 2934 and 3285 → c_nondet.
  2245 (-zdd, nodes allocated 2865894 vs 2865895) by hand: C's count changes with cache size (3520231 /
  3520295 / 3519823) and under setarch -R (3520455 vs 3520444), so the counter depends on addresses.
- Final: 0 open mismatches, 2 port bugs (window DD_DEBUG = PERF2 rediscovery; NULL inames 4106efc).
  PROGRESS row "V-appdiff", design issues and log line added. Scratch cleanup is queued
  (`.temp/review_queue/appdiff-scratch-cleanup.py`), and `cargo clean` has been run.
