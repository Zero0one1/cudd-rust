# trans-v2 manager log: plan, progress, lessons

**To resume, read `HANDOFF.md` first** (current state, open questions, follow-ups, rules, process).
The operating files from `.temp/` (agent brief, review queue, integrator notes, usage meter) are copied
into `process/`. The Agents table below is historical and incomplete: the final status of each
agent is in `journal/<agent>.md` and the Events section.

The manager (orchestrating Claude session) maintains this file. All times are UTC. The detailed
per-module status is in `PROGRESS.md`; the design contract is in `DESIGN.md`.

## Budget and timeline

- Weekly token budget expires at about **2026-12-14 06:05** (13.5 h after 16:35 on 12-13).
- Target: use **85–95%** of the remaining budget. If the projection says we'll overrun, pause
  agents (the work resumes in a later session).
- Usage meter: `/utils/trans_proj/.temp/scripts/usage.sh` (helper `claude` CLI in tmux session
  `cudd-usage2`, which runs `/usage`). Sample it on every tick and project to 06:00. Aim for about
  6–7% per hour of the remaining budget.
- Wrap-up starts at **05:00**: stop launching packages, merge what passes, final verification,
  push, summary.

## User decisions (2026-12-13)

1. Priority: translate the **core** first so we can say "the core is done and usable", with strong
   empirical correctness from tests (differential testing against C, oracles, golden outputs).
   Verification research starts with something clean and simple.
2. Two API layers: a faithful C-style API, plus later a RAII safe wrapper (a port of `cuddObj`).
3. "Safe" means no `unsafe` in the library crate. Test crates that call C via FFI may use it.
4. The manager must not be blocked by work: delegate implementation, merging and verification to
   subagents, and stay responsive.
5. Push `trans-v2` to GitHub (via `gh` credentials). Commit occasionally, never huge commits.

## Plan

Phase A (now): P0-core, P0-support, API map, executable spec. These run in parallel.
Phase B (after the core merges): G1-bdd, G2-reorder (sifting and window first), G3-add, G4-zdd
(basic set ops), G6-dddmp, in parallel. A verifier/integrator agent merges each package after
re-running the gates with fresh seeds.
Phase C (if budget remains): G5-approx, the rest of G2, G7 (testcudd, nanotrav golden outputs),
the RAII layer, performance comparison with C.
Verification track: start simple. Run the spec agent's C-vs-spec conformance, then the same spec
against the Rust port. Possibly Kani bounded proofs of the unique-table normal form.

## Agents

| Agent | Work package | Worktree / branch | Started | Ended | Tokens | Result |
|-------|--------------|-------------------|---------|-------|--------|--------|
| core | P0-core + P0-test | .temp/wt/core · trans-v2-core | 16:20 | 17:26 | 380k | done; integrator verifying |
| g1a (done) | | | 17:03 | 17:20 | 329k | done; merge after core |
| support | P0-support | .temp/wt/support · trans-v2-support | 16:20 | 17:05 | 374k | MERGED after a fix round |
| apimap | API inventory | .temp/wt/apimap · trans-v2-apimap | 16:30 | 16:52 | 225k | done |
| spec | Executable spec + C conformance | .temp/wt/spec · trans-v2-spec | 16:30 | 18:32 | ? | STALLED at 16:58; stopped |
| spec2 | salvage + finish the spec; Rust adapters (approx, addRestrict, ZDD) | .temp/wt/spec · trans-v2-spec2 | 18:33 | 19:50 | ~1M | done: all 272 items for C and Rust; d0a97e7 queued |
| integrator | verify + merge (reused) | .temp/integrator | 16:51 | | | |
| nanotrav | G7 nanotrav port | .temp/wt/nanotrav · trans-v2-nanotrav | 16:58 | 19:45 | 366k | 11/13 golden; C17/s641 wait for g4b zddShuffleHeap |
| g1a | BDD abs/AndAbs/Cof/Compose/GenCof (+ g1a-r addRestrict) | .temp/wt/g1a | 17:03 | 19:35 | 226k (g1a-r) | g1a merged; g1a-r 6d01e4c queued |
| g1b | Sat/Essent/Priority/Clip/Literal/Sign/Solve/Corr/Util-rest | .temp/wt/g1b | 17:03 | 17:50 | 344k | done; queued |
| g2 | reordering (sift first) | .temp/wt/g2 | 17:03 | 18:14 | 282k | done; queued |
| g4b | ZDD reordering | .temp/wt/g4b (from g2) | 18:15 | | | |
| g3 | ADD + bridge + Harwell + cuddRead | .temp/wt/g3 | 17:03 | | | |
| g4a | ZDD algebra | .temp/wt/g4a | 17:03 | 19:20 | 217k (fix round) | MERGED 4b6dc3b |
| g6 | dddmp | .temp/wt/g6 | 17:03 | 17:45 | 366k | done; queued for the integrator |
| perf | C-vs-Rust benchmarks + safe optimisation | .temp/wt/perf | 17:52 | 19:18 | 115k | done: Rust/C 0.91; queued (handle layout change) |
| xcpp | cuddObj → RAII API + examples (xcpp2 follow-up running) | .temp/wt/xcpp · trans-v2-xcpp2 | 18:12 | | | xcpp merged; xcpp2 running |
| verifier2 | pre-verify g5, xcpp | .temp/verifier2 | 18:46 | | | |
| mut | VERIF-2 mutation study | .temp/wt/mut | 18:50 | | | |
| g7tests | testcudd/testextra golden | .temp/wt/g7tests | 18:12 | 19:48 | 232k | done: 319/319 + 31/31; 959e818 queued |
| verif | VERIF-1 Kani bounded proofs | .temp/wt/verif | 18:12 | | | |
| g5 | approx/subset/decomp/split/export (+ bddMinimize, SubsetCompress) | .temp/wt/g5 (from g1a) | 17:28 | 18:05 | 260k | done; queued |
| capi | C-ABI drop-in cdylib (unsafe only there) | .temp/wt/capi | 19:52 | | | |
| docs | crate docs, examples, publish dry-run | .temp/wt/docs | 19:52 | 20:22 | 236k | done; queued |
| san | ASan/UBSan audit of C defects | .temp/wt/san | 20:32 | | | |
| ergo | additive obj conveniences | .temp/wt/ergo | 20:32 | | | |
| capi | (done) C-ABI | .temp/wt/capi | 19:52 | 20:45 | 343k | MERGED a1d8ce3 |
| perf2 | 2nd perf pass | .temp/wt/perf2 | 21:32 | | | |
| gaps | mutation-gap tests | .temp/wt/gaps | 21:32 | | | |
| panic | public-API panic/robustness audit | .temp/wt/panic | 22:12 | | | |
| spec3 | spec coverage extension | .temp/wt/spec3 | 22:33 | | | |
| g1b (g1b-flake) | MinHammingDist harness | .temp/wt/g1b-flake | 22:05 | | | |
| g3 (g3fix) | addApply NULL-on-reorder fix | .temp/wt/g3fix | 21:28 | | | |
| g1a (g1a-flake) | NonSimCompose harness flake | .temp/wt/g1a-flake | 21:20 | | | |
| review | old-attempt review.md (text) | .temp/wt/review (read-only) | 20:56 | | | |
| stress | stress/robustness regimes | .temp/wt/stress | 20:57 | | | |
| g5 (flakefix) | soft counters for g1b/g5 lockstep | .temp/wt/flakefix | 20:48 | | | |
| appdiff | app-level differential campaign | .temp/wt/appdiff | 22:50 | | | |
| audit | unanchored core audit | .temp/wt/audit | 22:50 | | | |
| cov | coverage + gap tests | .temp/wt/cov | 01:32 | | | |
| deduct | deductive verification feasibility | .temp/wt/deduct | 01:32 | | | |
| defects | C defect catalogue | .temp/wt/defects | 01:32 | | | |
| audit2 | audit G1/G3 algorithm files (audit agent reused) | .temp/wt/audit2 | 02:00 | | | |
| auditz | audit ZDD files | .temp/wt/auditz | 02:00 | | | |
| auditr | audit reordering algorithms | .temp/wt/auditr | 02:20 | | | |
| audit5 | audit G5 + dddmp | .temp/wt/audit5 | 02:20 | | | |
| synth | journals back-fill + VERIFICATION.md + EXPERIMENT.md | .temp/wt/synth | 02:20 | | | |

The phase-B agents branch from trans-v2-core and follow `.temp/briefs/COMMON.md` (the shared brief:
rules, gates, hazards, conflict-avoidance).

## Lessons (process)

- Disk: about 20 parallel worktrees with debug and release builds can eat 20 GB/h. Make every agent run `cargo clean` when it finishes, and check `df` every tick.
- The integrator merges in the main checkout. The manager must not `git pull` there during a merge; use `git ls-remote` to check, and commit only between merges.

- When many agents fix bugs in parallel, keep a shared "pending fixes on unmerged branches" list. Without one, later agents re-fix the same bugs; the hook walk was fixed 3 times.

- Agent memory lived only in transcripts and final reports. Make each agent keep a committed journal file from the start; it allows resuming and auditing.
- An output-identical diff test cannot catch memory corruption in FFI glue (the capi realloc heap overflow). Run the C-ABI tests under valgrind or ASan as a gate.
- Run an adversarial claims review before publishing. It found a third of claims overstated and a quarter stale; synthesis agents drift toward strong wording.
- Quote heredoc delimiters (<<'EOF') for log text: an unquoted heredoc executed a backticked word.
- Late in a budget window, the single integrator is the throughput bottleneck. Stacked gates (one merge commit per branch, one gate per stack) let 12 branches land in about 1 h. Add a 2nd integrator or a lighter docs/tests gate if you need more.
- Decide API contracts (panic vs Err in the obj layer) up front in COMMON.md. Otherwise agents pin opposite contracts in tests, and the merge goes red.
- Duplicate fixes on two branches can auto-merge side by side (E0428 duplicate fn). The pending-fixes list must name the exact function.
- No `tail -f` watchers: they outlive the agent. Scan for ppid-1 leftovers every tick.
- C behaviour keyed on cache-miss counts (termination/time-limit polls) inherits C's address-dependent hashing, so lockstep oracles must tolerate cache-explained offsets.
- Agents can hang inside harness hooks (not their own processes). Include hook processes in the hang scan; TaskStop plus a resume recovers them.
- Tests that write fixed file names into a shared temp dir race under parallel test threads. Require unique per-test paths.
- Wait loops of the form `while pgrep -f X` match their own command line and never exit. Wait on a PID or a done file instead.

- From the 2025 attempt: the agent's self-reports and self-reviews ("A+, no critical issues", 100%
  tests passing) hid a broken core invariant, wrong results and an infinite loop (see ../review.md). Never accept a package
  on its own report. Gates are re-run by a separate agent with fresh seeds.
- A manager doing hands-on work (probing, reading C) stops responding. Delegate it.

## Events

- 16:20 Branch trans-v2, DESIGN.md and PROGRESS.md; C reference built in .temp/cinstall with its
  `make check` passing. The core and support agents launched.
- 16:30 The apimap and spec agents launched. Orchestrator cron tick at :07, :27, :47.
- 16:41 trans-v2 pushed to origin. User decisions recorded above.
- 16:48 Usage meter working: tmux helper Claude + `.temp/scripts/usage.sh`; **5% used**, reset
  Dec 14 06:00. Budget is ample, so scale up. Asked the core agent to commit a compilable API skeleton
  plus CORE_API.md early, so G1–G6 can start in parallel. New user rule: no `rm`/`kill` in shell;
  use careful Python scripts instead. All agents notified.

- 16:48 support DONE (347k tokens, 28 min): st/mtr/epd/util/apa ported, difftests match C
  (hundreds of thousands of comparisons). The integrator agent launched to independently verify it, then
  merge it and push. The core agent was told to add StKeyBits/ApaDdView, use util::cfmt, and watch the
  hash-order hazard.
- 16:52 apimap DONE (225k tokens, 23 min): 1,176 C functions (603 public). Plan changes adopted:
  cuddLCache moves to P0-core; G4 splits into **G4a** (ZDD algebra, needs only P0) and **G4b** (ZDD
  reordering, after G2); cuddLevelQ moves to G5; new WP **X-cpp** (cuddObj port = RAII layer).
  Hazards to brief every porter on: `util_qsort` tie order (never `sort_unstable`); the
  `Cudd_Random` sequence; pointer-order swaps (`if f > g`); address-dependent printing (needs
  test filters like C's sed). The apimap merge is queued with the integrator.

- 16:58 nanotrav agent launched (G7, stage 1: BLIF parser and options; stage 2 after the core skeleton).
  New user rule: subagents never delete or kill; they queue scripts in `.temp/review_queue/`
  and the manager reviews and runs them. All agents notified.

- 17:05 integrator (110k tokens, 7 min): **apimap merged and pushed**. **support HELD**: a fresh seed
  found that C `Mtr_ReadGroups` has UB (`fscanf %s` overflows `char attrib[33]`; gcc -O2 removed
  the `strlen > 32` check, so the binary accepts what the source rejects). Rust follows the
  source. The support agent was resumed to skip such inputs in the test, record the deviation, make
  seeds overridable (env salt and scale), and fix minor issues. The apimap agent was resumed to fix
  coverage.py undercounting (102/139).

- 16:58 The core agent committed a compilable core (9.4k lines, 0 `todo!`, CORE_API.md). **Phase B
  launched**: g1a, g1b, g2, g3, g4a, g6 (6 agents) on worktrees from trans-v2-core. The apimap
  coverage.py fix is done (support coverage 129/139); its merge is queued for the integrator.
  (Note: the 17:05 timestamp above was a mis-estimate; the actual time was about 16:55.)

- 17:05 The support agent fixed all four findings (27k tokens). Integrator asked to re-verify with new salts,
  merge support and the apimap fix, then push.

- 17:10 **P0-support MERGED** into trans-v2 (02a90a8) after re-verification with new salts 4711 and 987654321
  at scale 10, all green. The apimap fix was merged too (support coverage 130/139; the 9 missing items are
  documented skips). trans-v2 builds with 0 warnings and passes 29/29 tests. Pushed at 273930d.
  The integrator costs about 110–135k tokens per merge.

- 17:15 **core reports P0 ported** (138k tokens, 52 min, 10 commits). The difftest matched C on every
  result, truth table, DagSize and hard counter (keys/dead/slots/minDead/GC count/peak/perm):
  seeds 1–200×5000 steps at 10 vars, 10 seeds×3000 at 20 vars, 30 seeds with 16 slots (heavy
  GC/resize). The difftest caught one of the agent's own bugs (Cudd_Complement vs Cudd_Not in
  EstimateCofactor). Soft deviation: cache hit/lookup statistics differ (pseudo-address hashing).
  Missing: the mtr/st-dependent functions. Stubs: tree sifting and interaction (for G2), ZddGetNodeIVO (G4a).
  Manager stopped a runaway 4.5 GB difftest (PID 2425824) via a reviewed Python script, then resumed the core
  agent to merge support, add StKeyBits/ApaDdView/cfmt, port the remaining mtr/st functions, and re-run.

- 17:20 **g1a done** (329k tokens, 20 min). 54/73 ported, 3 replaced by HashMap, 16 blocked (11 on G3,
  2 on G3 + cuddLiteral, 3 on G5). Oracle: all 65,536 pairs of 3-var functions × 3 orders, plus 13.6k hang
  regressions on the ops the manager wrongly thought hung in 2025 (all instant; see the 21:30 correction). Difftest: about 760k steps, identical to C. An injected
  mutation was caught at seed 1, step 69. Merge order: core → g1a (g1b already merged g1a). Reviewed and ran
  g1a's stray-file cleanup script. **Follow-up WP "G1a-add"**: the ADD compose/permute family after G3 merges.

- 17:27 **core finished** (P0-core coverage 256/256, 41 tests; fresh seeds 2000–5199 match C; total
  380k tokens, 65 min). The integrator was asked to verify and merge core, then g1a, with an adversarial
  canonicity check of its own. **G5 launched** (from trans-v2-g1a), replacing core and g1a in the pool.
  Usage 11% at 17:27 (+2% in 17 min ≈ 7%/h, projecting about 98%). Hold at about 8 agents; trim if the rate stays
  ≥ 7%/h.

- 17:35 **g3 done**: 77/77 ADD functions; 650 difftest seeds plus 12k reader inputs agree with C; testcudd
  ADD output is 222 lines identical to r7x8.1.out. Found C UB in Harwell (`1 << (lny-1)` with lny=0). Queued for
  the integrator after core and g1a. The g1a agent was resumed for its 13 G3-blocked ADD compose/permute/restrict functions.

- 17:40 **nanotrav paused at the end of stage 2** (241k tokens, 43 min). The whole app is ported (8 C files) and the
  BLIF and option front end is identical to C on 486/486 runs. Golden tests pass 1/13 (s27b); 12 are blocked on
  G1/G2/G3/G4/G5 functions via 81 clean "unimplemented feature" stand-ins (`nanotrav/src/pending.rs`).
  `golden.py` reproduces C's sed and diff check, and passes 13/13 on the C binary. Plan: resume the same agent after the G1, G2,
  G4a and G5 merges to swap the stand-ins for real calls, then use the golden tests as the end-to-end gate. Risk:
  s27c's `ntrPartCompare` sorts by pointer, so the order may differ from C.

- 17:45 **g6 dddmp done** (366k tokens, 48 min). 111/111; testdddmp 7/7, with 21 output files byte-identical to C; difftest
  about 8k byte-identical files per salt plus cross-loading. Reproduces several C dddmp bugs faithfully (ADD store
  corrupts the constant table, binary load leaks the ref of ONE, CNF double deref). Temporary `shim.rs` copies of addIte and
  bddExistAbstract. Queued for the integrator after g3, with a shim swap and a probe of the skip justification.

- 17:50 **g1b done** (344k tokens, 50 min). 126/134 (the missing 8 are alloc/free callbacks), with exact C agreement
  on about 42k ops including shortest paths, primes and minterm picks. Two C UB cases found (two-literal clause list read past
  the end; CofMinterm on constants). 80-bit long double emulated and checked bit-exact via a C shim. Queued:
  core → g1a → g3 → g1b → g6.

- 17:52 The integrator merged **core (2464c89), g1a (1be78cb), g3 (244e134)** into trans-v2 (details in the PROGRESS
  Integration log). Usage 13%. Overall since 16:48 that's about 7.7%/h, but only about 3%/h over the last 20 min, so the
  projection is about 85–100%. **PERF agent launched** (C-vs-Rust benchmarks plus behaviour-preserving safe
  optimisation; answers the user's "speed?" question). The spec agent has uncommitted edits (active, not stuck).

- 17:58 **g1a ADD update done** (185k tokens). 11 ADD compose/permute functions; cuddCompose 24/24; G1a 68/73.
  **C defects found in Cudd_addNonSimCompose**: (1) a heap overflow (arrays sized by the max substituted index but
  indexed by the top variable's index); (2) WRONG RESULTS when substitutions interact (a shared cache key across branches),
  e.g. f=x1, x1:=x0, x0:=x2 gives 1 instead of x2, cache-size dependent. The port keeps C's semantics where defined.
  `Cudd_addRestrict` waits for g1b (needs bddLiteralSetIntersection). Queued for the integrator after g1b.

- 18:05 **g5 done** (260k tokens, 37 min). Approx 20/20, SubsetHB 12/12, SubsetSP 11/11, Decomp 18/18, Split 5/5,
  Export 12/12, LevelQ 9/9, plus G1a's blocked bddMinimize/Subset/SupersetCompress. Difftest about 1.1M steps identical;
  mutation check: 7/10 caught at default scale, 1 only at scale 6, 2 not observable. Kept C bugs: SplitSet leaks refs; the
  factored-form dump prints `(` instead of `)`. Queued for the integrator. G2 told that LevelQ is done.

- 18:12 **g1b merged** (a7262ac). Usage 14%; the recent rate is only about 3%/h (projecting 50–75%, UNDER target). Launched 3
  packages from trans-v2: **X-cpp** (cuddObj → RAII Rust API, examples, README "Using cudd-rs"), **G7-tests**
  (testcudd/testextra golden outputs r7x8.1.out and extra.out), **VERIF-1** (Kani bounded proofs: handle algebra,
  hash bounds, unique-table canonicity, ITE correctness over all 2-var functions, refcount safety; stretch: CBMC
  C-vs-Rust equivalence). Still pending: G4b (ZDD reordering, after G2), nanotrav resume (after G2/G4a/G5).

- 18:15 **g2 reordering done** (282k tokens, 72 min): all 21 methods plus shuffle and autodyn. The exact order and counters
  match C over about 104k reorderings at fresh salts; random methods are bit-exact; exact reordering is checked against a
  brute-force optimum. C defects: a cuddExact OOB read (`subtables[-1]`) and subset-table overflow, which also makes it
  non-optimal; ddWindowConv2 infinite recursion; genetic roulette overrun; uninitialised invperm reads with
  groups beyond existing levels. Queued for the integrator (high priority). **G4b launched** (ZDD reordering, from g2).

- 18:20 **g4a done** (191k tokens, 78 min): ZDD algebra complete (92/140; the rest is G4b). 900k-step runs identical.
  Core-fix f4c5fa5: cache-tag spacing `1<<20` (neighbouring tags collided; node counts drifted after GC). The lockstep
  was LOOSENED to accept a keys/dead mismatch after a cache divergence → the integrator must review scope and re-run
  all difftests. Rust fixes C's cuddZddGetCofactors2 dead-count corruption (C's own DebugCheck fails). A 12 GB
  harness blow-up came from listing families at ≥16 vars. G4b told to merge g4a and finish VarsFromBddVars.

- 18:25 **g7tests done** (213k tokens, 18 min). **testcudd vs r7x8.1.out: 319/319 identical**; testextra 26/31 (the 5 testZdd lines
  need G4a). In a scratch trial merge with g4a+g2+g5: testextra 31/31, and testcudd output identical to C for EVERY reorder
  method (`-a 0,2..17`) and for autodyn `-D`. Found a core bug: a self-unregistering timeout handler gets reinstalled
  (no golden impact). The core agent was resumed to fix it on branch trans-v2-corefix1. Core-fix 1906b8d makes a few internals
  `pub` for testcudd. Plan: after g4a/g2/g5 merge, resume g7tests to swap stubs, then integrate.

- 18:33 **g2 merged** (9702ea9). The integrator held **g6**: its fresh salts found two harness defects (a CNF root check
  ignoring a documented C range-overlap bug; an unguarded C abort in DisplayBinary on a C-written file). The integrator
  is handling it. Usage 16% (6%/h, projecting about 85%, on target). **The spec agent stalled** (no file writes since 16:58,
  no processes, 7.3k lines uncommitted), so I stopped it and launched a **spec2** agent to salvage, commit, finish
  narrowed priorities, and ADD a Rust-port `DdImpl`, so spec conformance is reported for C and Rust side by side.
  Lesson: watch for agents with no commits or file writes for 30+ min, and require checkpoint commits.

- 18:38 corefix1 (timeout handler re-registration, C-compared regression test) is done and queued for the integrator.

- 18:45 **xcpp done** (104k tokens, 33 min). The RAII API `cudd::obj` covers 410/496 C++ rows (81 pending on G4a/G5/addRestrict, 5 N/A).
  testobj: 209/602 filtered lines reproduced (the rest need ZDD/approx); testmulti equals multi.out byte for byte; refcount
  property tests pass; 3 examples plus README "Using cudd-rs". Found: C's test_obj sed filter is invalid, so the C test
  always passes; C's CheckKeys fails after its own OOM test. The integrator is a bottleneck, so **VERIFIER-2** was launched
  to pre-verify g5 and xcpp in parallel (verdict files; the integrator merges).

- 18:50 The integrator (185k tokens) **merged g1a-ADD (649b9ab), g2 (9702ea9), corefix1 (d7cda5a), g5 (803e836)**; trans-v2 is at
  406de0d. **Held g6** (2 harness defects; the g6 agent was resumed to fix them plus the shim) and **g4a** (a flaky GC return-value
  compare after cache divergence; the g4a agent was resumed to fix it and to RESTORE C's well-defined-but-wrong zddIthVar
  behaviour, per the faithful-port policy). Tag spacing approved. VERIFIER-2 was redirected to xcpp only. **nanotrav
  resumed** (stage 3: swap stand-ins, golden tests). **VERIF-2 launched** (mutation study of the verification suite).
  Usage 17% at 18:44 (about 5%/h, projecting about 75%), so there's room.
- 18:55 **spec2 done** (268k tokens, 21 min). 233 spec items (60 relations) covering 228 Cudd_* functions;
  AMBIGUITIES.md has 122 entries (21 open). Conformance C vs Rust (seed 7, about 490k cases): identical failing items on
  BDD/bdd_util/ADD, i.e. the port reproduces C's doc violations exactly. About 24 C-vs-doc violations (Inequality N=0, Limit
  at UINT_MAX, NPAnd only quantifies the top var, SubsetWithMaskVars wrong index, CharToVect bound, MatrixMultiply/RoundOff/
  EqualSupNorm cache keys missing an argument, EqualSupNorm `<` vs `<=`, zddDagSize not counting terminals, ShortPaths ignoring
  its hardlimit, ...). **Port bug found: bdd_is_var(!x) returns 1** (C returns 0 via UB), sent to the core agent (corefix2). Method
  comparison: the spec finds doc violations that a faithful-port difftest can NEVER see; the difftest finds
  memory/UB bugs the spec misses. Complementary. REPORT.md pending (the agent was told it's authorized).
- 19:05 The manager wrote and committed spec/REPORT.md (cc30c4d) from the agent's text: the subagent harness forbids subagents
  writing report files. Lesson: ask subagents for report content in their reply and write it myself.
  corefix2 done (bdd_is_var plus an accessor difftest on complemented handles). Both are queued for the integrator.
- 19:08 g6 harness fixed (68k tokens): CNF last-root check, C DisplayBinary abort guarded, shim calls the real functions;
  testdddmp 22/22 files byte-identical now that real reordering is in. Ready for re-verify and merge.
- 18:55 VERIFIER-2 (62k tokens): **xcpp READY**. About 3M BDD and 0.75M ADD fresh-salt steps clean; testmulti matches the C++ binary; panic-safe.
  Non-blocking issues for the xcpp follow-up: (1) a termination callback calling obj methods panics with RefCell already borrowed
  and leaks 87 refs; (2) callbacks capturing a Cudd/DD make an Rc cycle; (3) clone while `manager()` is borrowed panics (needs docs);
  (4) coverage.py shows 323/496 (it can't match overloads/operators) vs the claimed 410. Follow-up after the G4a merge: enable the
  G5/G4a wrappers and the pending testobj lines, and fix or document 1–3.
- 19:00 **nanotrav end-to-end (interim): all 13 golden configurations match the C binary** except the ZDD parts of C17
  and s641 (G4a not merged yet) and one address artefact in s27c's `-depend` BLIF dump. That covers C880 (dfs
  order + autodyn sifting), s27 (annealing), mult32a (sifting), closest (genetic), adj49 (cogroup), ham01 (linear) and
  s382 (bellman shortest paths): the whole stack against real circuits. Waiting for G4a, then the ZDD stand-ins get swapped
  (zddSymmProfile is G4b).
- 19:05 The integrator (219k tokens) **merged corefix2, g6 (re-verified, 8.1k byte-identical files per salt), spec, xcpp**; trans-v2 is
  e24f76a with 203/203 tests. After corefix2 the spec shows NO Rust-only failures. Only g4a is held (fix in progress). Resumed the
  g1a agent for addRestrict (branch g1a-r) and the spec agent to wire the approx/minimize/split_set Rust adapters (branch spec2).
- Decision: where C is well defined but wrong, KEEP C's behaviour (document it as a "C defect kept"); deviate only
  where C has UB or crashes.
- 19:12 spec2 done (163c706): Rust approx/split_set/minimize adapters. The **port matches C case for case on the whole
  approximation package** (incl. cache-dependent clipping). Only remaining C/Rust spec difference: cof_minterm (C OOB).
  The manager updated REPORT.md (acb815e on spec2) and sent it to the integrator. ZDD adapters come after G4a. An unused
  worktree .temp/wt/review (branch trans-v2-review) exists for a later old-attempt review; still paused.
- 19:20 perf done (114k tokens, 84 min): **the safe port is about 9% faster than C** (Rust/C geomean 1.04 → 0.91 over 28
  workloads), peak RAM about 40% lower (20-byte nodes, 16-byte cache entries), every counter fingerprint identical. It changed
  the handle layout and added a 2^28-node arena cap (a deviation). Queued to the integrator after spec2. In-flight branches
  must be told about the layout change after the merge.
- 19:22 g4a fixed (97fa3ef: soft GC return value after cache divergence; zddIthVar C behaviour kept). Integrator order:
  spec2 (merged, 8447a9d) → g4a → perf. verif checkpoint 87c9dfc: 11 Kani harnesses pass; told about the handle-layout change.
- 19:30 Coverage: core/G2/G3/G6 100%, G1 95% (only addRestrict plus free helpers), support 93% (free/malloc helpers),
  G5 76% (cuddLCache internals, replaced), G4 10% (in progress), X-cpp 65% (waits for G4a). No porting gap outside ZDD.
  The rate dipped to about 3%/h (perf, spec2 and nanotrav finished). The 4 ZDD follow-ups resume after the g4a merge, so hold.
  If still under 5%/h at 20:10, add a docs/usability agent (rustdoc, examples, publish dry-run) and an overnight soak run.
- 19:40 **G4a merged** (4b6dc3b, re-verified by the integrator). Resumed the 4 ZDD follow-ups: spec2 (ZDD adapters),
  nanotrav (ZDD swap, target 13/13; 11/13 before, and the only differences were ZDD-related), g7tests (testextra 31/31),
  xcpp2 (G5/G4a wrappers, RefCell fixes). Told g4b to merge trans-v2.
  g1a-r done (6d01e4c, addRestrict; exact runs clear the cache before Restrict because cache misses create temporary nodes).
  spec2 dab02f5 merges g1a-r and wires add_restrict, so Rust now runs every spec item except ZDD and ADD is identical to C.
  Integrator queue: perf → g1a-r + spec2 dab02f5 together.
- 19:50 nanotrav: G6 and G4a stand-ins swapped (b796bf1, edf524d); still 11/13. C17 and s641 now fail at the ISOP test because
  zddVarsFromBddVars has a `TODO(G4b)` placeholder (the zddShuffleHeap path) that returns 0 quietly. g4b was asked to wire it
  (the only TODO(G4b) in the crate). dddmp -store/-loadfile is byte-identical to C.
- 20:00 spec2 a7d40ed: **Rust runs all 272 spec items** (92k cases, 680k with seed 7). C and Rust differ on only 4:
  cof_minterm, zdd_divide and zdd_divide_f fail only in C (C bugs the port fixes), and zdd_vars_from_bdd_vars fails only in
  Rust (the same TODO(G4b) gap nanotrav hit). Two independent methods found the same gap. The manager updated REPORT.md
  (d0a97e7). Integrator: merge spec2 up to d0a97e7. g4b: remove the gate entry when its fix lands.
  Accepted deviation: the zddDivide dead-count fix. C's own DebugCheck fails there (internal accounting corruption), so it is
  treated like the UB class.
- 19:50 (real clock; my 19:40/20:00 entries ran ahead) g7tests done (959e818): testcudd 319/319, testextra 31/31 exact. Ran its
  cleanup script after saving the trial worktree's uncommitted diff to .temp/scratch-g7tests/trial-uncommitted.patch.
  Integrator queue: perf → g1a-r + spec2 d0a97e7 → g7tests (+ fix the testdddmp path-length test).
  Usage 21%: about 3%/h recently, projecting about 72%, under target. **Launched 2 agents:**
  - CAPI (a33aedd8ffedbdb84, wt/capi): a C-ABI drop-in cdylib, unsafe only in that crate, that runs C clients (cuddObj
    testobj/testmulti, own C programs) on the Rust port. It serves compatibility and gives a second differential harness.
  - DOCS (a30ec16e238f3dc71, wt/docs): crate docs, 7 examples, doc-tests, publish dry-run, README status.
  Disk: /utils 93% used (134G free); .temp is 36G. Watch it.
- 20:05 **perf merged** (5f8783b). Told g4b, verif, capi and docs to merge trans-v2.
  xcpp2 done (efdbabb): obj layer has the G4a/G5 wrappers, testobj compares all 602 lines (176 in a fresh manager because of
  the G4b gap; a third detection of the same gap), callback panics no longer leak, and clone-while-borrowed is deferred.
  X-cpp 486/496 by hand. New C defect: Cudd_SplitSet leaks refs (53 of 2000 calls in libcudd). Queued after g7tests.
- 20:10 **g1a-r + spec2 merged** (8051edd, 6c896d6). trans-v2 now runs all 272 spec items for Rust. Asked mut for a checkpoint
  (87 min without a commit). g4b, verif, capi and docs merged trans-v2 after perf.
- 20:25 DOCS done (235k tokens): 0 rustdoc warnings, 9 examples, 26 doc-tests, publish dry-run OK; queued after xcpp2.
  **For the user:** the crates.io name `cudd` is taken by an unrelated crate. Options: package `cudd-rs` with
  `[lib] name = "cudd"`. Not decided; we are not publishing anyway.
  It listed 11 usability problems. Plan an ERGO follow-up (additive only, obj layer) after xcpp2 merges:
  - obj dddmp store/load;
  - `Bdd::from_referenced`;
  - `DdManager::new()`/Default;
  - a `Zdd::manager` naming alias;
  - `rust-version = 1.85`.
  Keep the faithful C-style signatures (i32 returns etc.) as they are.
- 20:30 **g7tests + xcpp2 merged** (+ testdddmp path fix, + obj Add::restrict by the integrator). verif c6b1162: 12 L1/L2 Kani
  harnesses pass on the new layout. Cudd_Init verifies (213 s, 3.7 GB); a symbolic cuddUniqueInter step exceeds 8 GiB.
  New C defect: Cudd_Prime 32-bit i*i overflow (kept).
  Usage 24%, only 3%/h, projecting about 70%. **Launched 2 agents:**
  - SAN (a6094d4f3929f0301, wt/san): ASan+UBSan build of C CUDD; runs our C-side harnesses and classifies reports against the
    C-defect tally (research data point: differential testing vs sanitizers).
  - ERGO (aa3f81ab27a9f1a1e, wt/ergo): additive obj conveniences (dddmp for obj, from_referenced, DdManager::new, rust-version).
    It avoids README/lib.rs until docs merges.
- 20:40 **CAPI done** (334k): all 468 cudd.h functions are exported from a cdylib/staticlib (373 generated, 91 manual, 4 stubs).
  The same C program linked against libcudd or the port gives identical output for t_bdd/t_add/t_zdd/t_misc/t_reorder
  (all 20 methods), upstream testextra and C++ testmulti, and testobj up to the G4b gap. It found 3 bugs in its own shim
  layer plus a **silent ZDD reorder no-op** (cuddZddTreeSifting stub returns 1). Sent to g4b. The unsafe code is confined
  to the capi crate (ffi.rs helpers, 4 transmutes, 1 naked fn for long double).
  testcudd and nanotrav are blocked because they use cuddInt.h internals. Follow-up running: merge trans-v2 and wire addRestrict.
- 20:50 **Integrator round done: 8 merges** (spec2, g4a, perf, g1a-r + spec2, testdddmp path fix, g7tests, xcpp2,
  docs). trans-v2 = bb7d1ba, 263/263 tests, 0 warnings. Perf Rust/C ratio confirmed independently (queens:10 0.85).
  capi e058b97 (addRestrict wired) queued, and the integrator is on it now.
  Open: g1b/g5 small-table lockstep harnesses are flaky (C keys/dead are address-dependent) → resumed the g5 agent on
  wt/flakefix to apply the shared soft-counter rule. Told ERGO that docs has merged.
- 20:55 **capi merged** (a1d8ce3, 265/265 tests). Usage 25%, about 3–5%/h, projecting about 60–70%, well under target. Launched:
  - REVIEW (a0985085b6840ce40): the old-attempt review.md, which the user paused at 16:xx "to translate first". The
    translation core is done and spare budget exists, so it runs now at low priority. The reply is text; the manager saves it.
  - STRESS (a0c691755ea705269, wt/stress): memory limits, autodyn inside ops, timeouts, large n, hooks, threads.
- 21:00 **G4b done** (4ee7311, 330k tokens, 2.7 h): ZDD reordering 52/52, G4-zdd 140/140, so **every CUDD package is now
  ported**. 0 failures in 258k reorder ops (6M ZDD comparisons); 5 of 5 injected mutants caught. It found 7 more C
  misbehaviours (group-tree corruption, hangs in subgroup methods, illegal ZDDs under autodyn in zddIthVar, ...); the
  generator avoids them. Queued to the integrator with priority. After the merge: nanotrav 13/13, xcpp (testobj in order,
  SymmProfile/MakeZddTreeNode), capi (drop 3 stubs).
- 21:10 ERGO done (303k): obj dddmp I/O, from_referenced, DdManager::new/Default, MSRV 1.85 (checked with clippy), count_u64.
  It found 4 more C bugs (dddmp ADD load revives a dead node, which explains G6's "difference=1"; stores cut the constant-table
  links; zddDiffConst returns an unreferenced node; the binary-load ref). **Decision:** fix them in the obj layer and keep
  the C-style layer faithful. Queued after g4b.
- 21:15 flakefix done (4cf7c2c): shared check_counters_soft/soft_gc_result; 20/20 at salt 70909. Queue: g4b → flakefix → ergo.
  Disk: .temp grew 36→54G in 80 min (about 13G/h) and /utils had 123G free. Ran manager-clean-finished-targets.py (deletes only
  <wt>/cudd-rs/target with CACHEDIR.TAG for 11 finished worktrees), so 138G free now. Re-check every tick; ask the integrator
  to queue cleanup of its probe/ and target-trial/ (8G) if needed.
- 21:25 SAN done (240k): **upstream `make check` is clean under ASan+UBSan (30/30)**, yet 22 distinct C defects exist. Every
  one the sanitizers flag under our harnesses was already known. Two are new: Inequality UB shifts, and st_strhash
  INT_MIN → negative bin heap overflow. 9 known defects show up only in unguarded probes, because the differential harnesses
  skip UB inputs on purpose. The manager saved verif-san/REPORT.md (7b33b9e). Queued after ergo, plus a st bin-index no-panic fix.
- 21:30 **REVIEW done** (246k); saved as `../review.md`. Main points:
  - Measured with a truth-table oracle: cofactor is wrong 88% of the time, compose 86%, count_minterm 90%, exist 40%, and
    get_one_assignment loops forever on 40% of inputs. There is no real GC or reordering, and ZDDs use the BDD reduction rule.
  - Its tests never check the key ops. Its proptests ignore the seed. A failing De Morgan check was weakened to XOR-equivalence.
  - **Correction of the manager's 16:xx finding:** constrain, restrict, and_abstract and xor_exist_abstract do NOT hang. The
    probe only labelled some calls, and the unlabelled get_one_assignment loop was blamed on the last labelled op. Fixed in
    DESIGN.md, the lessons and memory.
- 21:45 **G4b merged** (daad4fe; the integrator also wired testobj in order and the obj ZDD-reorder wrappers, 3d20847).
  Every package is now on trans-v2. Resumed nanotrav (target 13/13) and capi (capi2: drop the 3 stubs).
  SAN late finding: lockstep_g1a_add_non_sim_interacting fails at salt 1 (cache-dependent C NonSimCompose), so the g1a
  agent is on wt/g1a-flake. Stopped the leftover duplicate SAN campaign with a reviewed script (manager-stop-san-leftovers.py).
- 21:55 capi2 8c6bd96: 0 stubs; all 7 C programs and full testobj (603 lines) identical to C; fixed a short-name-array
  overread in its shim. **nanotrav 13/13 golden** (12f3d5f). Hard counters match C on all 13 circuits. It also found that the
  g7tests merge dropped the G4a design-issue bullets from PROGRESS.md and restored them. Both are queued.
  Lesson: union-merging PROGRESS.md by hand loses lines; the integrator should diff sections after each merge.
- 22:05 **MUT done** (361k, 2.7 h): 256 viable mutants.
  - Kill rate: 67% as configured, 70% running every suite, 80% with 5 new small tests.
  - By layer: oracle 55%, difftest 61%, golden 20%.
  - Reordering is only verifiable by comparing against C (oracle 46% vs difftest 88%).
  - Weak spots: dropped reorder retries (19%), skipped cache inserts (0%), Regular→Not (22%; mostly equivalent in Rust).
  - Cheapest gains: forced-autodyn property tests and cache-contract tests.
  - 3 new C defects; the worst is addApply(Minus) under in-call reordering (C segfaults, the port is wrong). The g3 agent is
    fixing it on g3fix. Ran the mut cleanup script (2.8G; also removed the agent's stray 24-byte /tmp file).
- NOTE: the real clock was 21:30 at this tick. The event labels 21:25–22:05 above ran ahead by up to about 35 min.
  From now on, take labels from `date -u`.
- 21:30 (real) usage 28%: about 3%/h for the last 20 min, 4.9%/h on average, projecting about 70%. **Launched 2 agents:**
  - PERF2 (a1d564f96f6b30fcb, wt/perf2): reordering, ZDD and dddmp benches; SwapInPlace/DagSize/permute hotspots;
    bit-identical gate.
  - GAPS (a10b3dda57d1bb9ca, wt/gaps): mutation-study gaps: fault injection for error paths, cache contract, the ZDD paths
    no test runs, memory_in_use, and a re-run of the survivor list.
  Merged so far: san + st_strhash core-fix (e6a6db0). Integrator queue: flakefix, ergo, capi2, nanotrav, mut.
- 21:45 verif cc28f2d: L3–L5 recorded as intractable (cuddUniqueInter step out of memory at 8 GiB, 340–446 s). FFI proofs are done
  for ddHash, the cache slots, Cudd_Prime (<2^8) and ApaCompare; Kani found that ApaIntDivision is inexact (C defect, kept).
  g1a-flake 6b666f4: a model of the C recursion classifies each NonSimCompose call as cache-(in)dependent; the strict
  comparison is stronger than before.
  g3fix 5e4a7df: ADD apply operators propagate terminal-case failure (fixes the C segfault on Minus under reorder); queued.
- 21:55 **Integrator round: merged g4b, ergo, st_strhash fix, san, capi2, nanotrav, mut, g1a-flake.** trans-v2 = 764ef97,
  323/323 tests, 0 warnings, 0 rustdoc warnings. It checked the g4b generator restrictions against the C source and its own
  C probes; all are justified.
  - It audited all 64 merges for lost PROGRESS.md lines; only the 18 G4a lines were lost (restored by nanotrav).
  - HOLD flakefix: `keys-dead` depends on GC timing, so it isn't a valid live measure; use CheckZeroRef. Sent back to g5.
  - HOLD g3fix: the Minus negation failure without a reorder is defined in C ("not terminal, continue"); narrow the fix to
    reordered==1. Sent back to g3.
  The integrator's careful holds are paying off: both were subtle.
- 21:55 (real) Disk: 123G free (−15G in 35 min). Ran manager-clean-finished-targets-2.py on 7 finished worktrees: 138G free.
  Asked the integrator to queue a cleanup of its 23G area. Usage 30% (6%/h recently; projecting about 75–80%).
  Six agents are active (verif, stress, perf2, gaps, g5-flakefix, g3fix); hold the agent count.
- 22:10 Ran integrator-cleanup.py (20.7G; it saved uncommitted patches first), so 156G free. Resubmitted after the holds:
  - g3fix 93c7030: a Minus negation NULL fails only on a reorder or a constant G; a new termination difftest
    matches C on 7,475 cases. New C defect: cuddUniqueConst key count off by one on allocation failure.
  - flakefix 537f27d: CheckZeroRef as the live measure; 10/10 at both problem salts; a leak is still caught.
  - New flake: lockstep_g1b_permuted_order at salt 271828 (C MinHammingDist result is cache-dependent). The g1b agent is on
    wt/g1b-flake with a model-based classification.
- 22:12 Usage 32% (6%/h; projecting about 79%). Launched PANIC (a91d0d630af73c155, wt/panic): reachable panics in the public
  API, a hostile-input fuzzer (both layers), compared against C error codes; fix (a)/(c) and graceful obj errors.
- 22:20 **VERIF-1 done** (293k, about 4 h). 12 Rust-only and 12 C-vs-Rust Kani harnesses are proven: handle algebra, hash bounds,
  the rehash split law, cache-key injectivity, and C≡Rust for ddHash, the cache slots, Cudd_Prime(<2^8) and Apa
  add/sub/compare/shift. The manager-level proofs (unique-table canonicity, ITE, GC) are intractable: one symbolic
  cuddUniqueInter step exceeds 8 GiB. 2 C defects found (Cudd_Prime wrap; ApaIntDivision through double; Kani produced
  the counterexample class). The manager saved verif/REPORT.md (9c90bae). Queued.
- 22:35 **flakefix and verif merged**; trans-v2 = cd1cbae, 326/326 tests. g3fix is HOLD again, only for its new test (strict counters
  fail at salt 79003 because of C cache hits), and was sent back for the soft rule. Integrator note: clipping AND is only
  value-checked, so its ref counts are never compared with C (a gap). Forwarded to GAPS.
- 22:30 g1b-flake merged (cd123b7, 327 tests): the integrator confirmed with an injected leak that the constant pinning can't hide one.
  g3fix resubmitted at 2b7788e (soft rule via captured state). Usage 33% (about 4%/h; projecting about 70–75%). Launched
  SPEC3 (ab6b733798876d456, wt/spec3): spec items for reordering properties, dddmp round-trip, counting/IO, limits and hooks,
  and any remaining documented functions. Added two rules to COMMON.md: rustdoc must have 0 warnings, and difftests use the
  shared soft rule. Plan: a final synthesis agent (VERIFICATION.md, text) around 01:30–02:00.
- 22:45 g3fix merged (a7fd7a3; trans-v2 415c4e5, 329 tests). **PERF2 done** (367k): 24 new workloads (reordering, ZDD, dddmp);
  Rust/C geomean over 52 workloads 0.96 → 0.93; instructions 1.49 → 1.32 of C; peak RAM still about 40% below C.
  **Found a G2 port bug** (5b9fde0): WINDOW*_CONV ran C's DD_DEBUG-only second pass. Results were the same, but the unique table
  grew. The reorder_g2 sweeps were too small to see it; bench-scale workloads found it. Queued.
- 22:50 Usage 34%. Launched APPDIFF (app-level C-vs-Rust campaign: random BLIF/.mat + option sets, wt/appdiff) and AUDIT (unanchored line-by-line audit of core rare paths, wt/audit).
- 23:00–01:25 (no manager ticks recorded: the context was compacted). **perf2 merged** 7f44416 (trans-v2 883d10c, 330 tests; all gates pass with integrator salts 80417–80420).
  **GAPS done** (197k): fault-injection lockstep (2319 OOM points, C≡Rust), memory_in_use_wo_cache is now a hard counter, per-call clipping ref balance, cache contract; mutation study 237/255 killed, with 18 equivalent survivors; 6 new C defects (addApply const-OOM SIGSEGV, UniqueInterZdd/UniqueConst key count, TimesPlus/zddDivide OOM leaks, swap OOM with no rollback, DestroySubtables).
  **PANIC done** (268k): inventory, 7 core-fixes to error paths, obj panic contract, 4 fuzzers. **SPEC3 done** (354k): 138 new items in order/mgr/dddmp/io; 13 new C-vs-doc deviations;
  **1 port bug**: DumpBlif names collide (arena index vs inputs/constant). SAN finished (leftover wait loops only).
- 01:30 User online: usage 37% (about 1.2%/h since 22:50, low, the ticks were lost). 4.5 h left to 85–95% means about 11%/h, so scale up. Queued gaps then panic to the integrator.
  SPEC3 resumed: fix dump_blif, write REPORT.md, then P5 (uncovered functions). Launched COV (llvm-cov coverage and closing gaps, wt/cov),
  DEDUCT (Verus/Creusot feasibility on APA, handles, hashes; wt/deduct) and DEFECTS (re-verified C_DEFECTS.md catalogue with reproducers, wt/defects).
- 01:50 User asked for: periodic hang/dead checks, a timer that survives, and per-agent records. Hang scan (python over /proc cwd) found no
  leftovers, only active gates and the usage helper. Added COMMON.md rules: an append-only `cudd-rs/journal/<agent>.md` per agent, and every long
  command gets a timeout with no self-matching pgrep wait loops (SAN and GAPS each left one running for hours). Told all 7 running agents.
  Re-created the cron tick (fc8cfdb5) with a hang-check step. The final synthesis agent will also back-fill journals for finished agents
  from PROGRESS, MANAGER and git logs.
- 01:58 **STRESS done** (321k, about 4.8 h): 6 regimes C-vs-Rust: memory pressure, autodyn inside operations (19 methods × 20 salts), timeouts,
  large problems (20 runs, Rust faster on 16/20, 20–50% less RSS), hooks/veto, threads. 1 port bug fixed (e56faad: C walks the live hook list),
  13 C defects (GC veto during reordering corrupts dead counts, SolveEqn/addResidue/PermuteRecur leaks, CharToVect uninitialised free,
  local-cache resize hash mismatch, …). The branch predates G4b (ZDD reordering was a stub there), so it was sent back to merge trans-v2,
  extend run_hooks to the ZDD reordering code, and add a ZDD stress regime. Ran stress-scratch-targets.py (450 MB).
- 02:00 **gaps merged** (08e76c6 + cd6ac49 integrator fix; trans-v2 ea3b3de, 345 tests). The panic gates are almost done (363/363, fingerprint identical).
  **AUDIT done** (178k): about 177 core functions audited. It found the SAME hook-list bug as STRESS, independently (b7bfb69 vs e56faad). Two methods, code reading
  and fuzzing, agree. 9 newly documented divergences (ZDD key-count drift, universe NULL on resize, partial-create free-list, expired
  timeout reordering with dead nodes, …). APPDIFF independently rediscovered the WINDOW_CONV DD_DEBUG bug (its 8af86f0 duplicates 5b9fde0)
  and was told to merge trans-v2. Integrator queue: panic → spec3 → stress (after its round 2) → audit (keep one run_hooks).
  Usage 41% (9%/h since 01:30; projecting about 77%). Added AUDIT2 (the same agent, G1/G3 algorithm files, wt/audit2) and AUDITZ (new, ZDD files, wt/auditz).
  Disk: 103G free. Freed about 18 GB of finished worktree targets (manager-clean-finished-targets-3.py) and 9120 spec3 scratch files, leaving 121G.
- 02:10 **DEFECTS done** (240k): C_DEFECTS.md lists 121 deduplicated C defects (111 verified by standalone reproducers, 3 not reproduced, 7 source-only); run_all.sh gives
  111 pass. By category: 36 wrong result, 23 crash, 21 memory safety, 14 doc, 9 UB, 7 accounting, 6 leak, 3 nondeterminism. Severity: 15 high, 39 medium, 67 low.
  It corrected 5 earlier claims (e.g. the Inequality c±1 overflow is port-only; the real C defect is 1<<31). Queued after spec3.
- 02:05–02:15 User asked for a main-branch README notice before publishing. Pushed to `main`: dd33e1e (an archived-experiment notice: why it was discontinued,
  links to trans-v2 and review.md; warning banners on GETTING_STARTED/MIGRATION_GUIDE). Added a BSD-3-Clause LICENSE (UC notice kept) to main (1a5b9f1)
  and trans-v2 (ab10b4b); GitHub detects BSD-3-Clause. Asked the user whether to replace the stale 2025 root README on trans-v2.
- 02:20 Usage 43% (6%/h; projecting about 65%). AUDIT2 and AUDITZ were re-fixing bugs already fixed on unmerged branches (panic's SwapVariables n<0; the hook walk,
  now found 3 times). Wrote .temp/briefs/PENDING_FIXES.md (the unmerged fixes) and told them about it. Launched AUDITR (reordering algorithms),
  AUDIT5 (G5 approx/decomp/export plus dddmp) and SYNTH (journal back-fill, VERIFICATION.md, EXPERIMENT.md; update round at 04:30).

- 02:25–02:50 The user OK'd replacing the trans-v2 root README (a44cb59). **AUDITZ done** (about 150 ZDD functions). New port bug in addMultiplicityGroups (e03fea3); the hook walk was its 3rd independent find. Round 2: ZDD reorder coverage gaps, plus salt() rejecting unparseable values (a hex salt silently became 0). **SYNTH pass 1 done**: 30 back-filled journals, VERIFICATION.md, EXPERIMENT.md, README/lib.rs/DESIGN_OBJ status fixes (91e253d, docs-only, queued). It counts 18 port bugs found by verification (12 merged); only 3 of the 12 were caught by their package's own gates.
- **panic HOLD**: the fuzzers fail at fresh salts:
  - a fuzz_api hang after autodyn at 82007;
  - the odd-sizeZ cover-op panic (C UB, misclassified);
  - a group.rs negative index (possibly a port bug);
  - an infallible dddmp loader allocation.
  Routed to PANIC. Pre-existing: lockstep_g1b_small_tables at salt 82003 aborts on a C assert in Mtr_PrintGroupedOrder; routed to g1b (wt/g1b-assert).
- 02:50 The user flagged disk (98G free). Ran cargo clean on audit, spec3, stress and defects (17 GB) and manager-clean-scratch-4.py, reaching 112G. Then cov-drop-profraw and integrator-cleanup2 brought it to 129G. Added a DISK rule to COMMON.md; told AUDIT5 to clean its 14.6 GB target. The user asked whether all 71k lines are translated: yes, all of src_c (115k lines with comments and tests). coverage.py gives 98.7% of the 56.7k lines of C function code; the rest is allocator/st-callback helpers, C++ overloads, and types/macros folded into other constructs.
- 03:00 **COV done**: lines 85.96% → 90.38%, never-run public functions 518 → 19, (b)-class untested lines 2205 → 649; no port bugs. It found a C infinite loop in ZDD SYMM_SIFT_CONV under group trees, a bddFixTree OOB print, and a window.rs debug_assert that C DD_DEBUG also fails. Decisions: break the hang only if C-identical where C terminates; make the print defined; drop the assert; fix the obj-layer bugs. Round 2 is running.
- Lesson: the integrator merges in the main checkout, so the manager must not `git pull` there while a merge is in progress (a collision happened at 02:55, nothing lost).
- 03:05 spec3 merged (8190c57) and defects merged (2a58e8f); trans-v2 is at ef721fd. The integrator is now gating stress, then audit (keeping a single run_hooks). g1b-assert fixed the 82003 C-assert harness issue (faaa812); it was asked to also guard the main lockstep loop.

- 02:50 (real clock; the "03:05" label in the previous entry ran ahead of `date -u`). Usage 47% (about 7%/h since 02:17; projecting about 70%). **AUDIT2 done**: about 200 functions, every one of the 140 cache tags matches C, 1 new port bug (Cudd_Decreasing caches an interrupted NULL, 046df70), 1 duplicate (n<0), and 2 newly documented C leaks (ConstrainDecomp, NonSimCompose). Queued after audit. Reused the agent for AUDIT7 (support libs st/mtr/epd/util plus cuddUtil/Apa/Read/Harwell/LevelQ/Init/Export, wt/audit7). Launched AUDIT6 (obj layer vs cuddObj, and capi unsafe soundness) and SWEEP (whole C-comparison suite at 30+ fresh salts, triage of salt-dependent failures). APPDIFF's 6-way campaign is still running (python workers active).
- 03:00 **DEDUCT done** (305k): Verus 0.2026.12.06 proves 183 obligations, 0 errors, for all inputs and lengths, over 63 token-for-token copies of the port.
  Proved: APA add/sub/shortdiv/shift/compare/literal/pow2; the handle algebra and the 2^28 cap; hash ranges and the rehash split; Cudd_Random invariants; and the cuddUniqueInter insertion walk (sorted plus canonical).
  ApaIntDivision is exact iff divisor <= 2^21 (a paper proof plus 6M tests; Kani timed out on f64). Effort: about 2080 annotation lines for about 320 code lines, about 45 minutes of agent time. No port bug.
  Its install self-updated the shared rustup from 1.29.1 to 1.29.3 (harmless). The manager saved verif-deduct/REPORT.md (128613b); queued after synth. Round 2: util_qsort, cache-key injectivity, st as a map, Cudd_Prime.
- 03:10 **AUDITR done** (308k): 144 reordering and mtr functions. 3 new port bugs fixed: the MakeTreeNode MAXHIGH signedness; ddWindowConv2 one-level ranges, where the reference binary returns 1 while the C source recurses forever; and Mtr_ReadGroups fscanf separators. It found the hook walk a 4th time. It also documented RANDOM/ANNEALING/GENETIC hanging on one-level ranges, genetic overflowing its wheel above 120 vars, and the exact int overflow at 29 or more vars. Queued after audit2.
  **stress HOLD**: a stress_timeout oracle bug at salt 84001 (order-dependent ops vs the reference after autodyn; C equals Rust). Sent back to STRESS. The integrator merges audit on its own first.
- 03:25 **g1b-assert done** (055b322): the shared skip_tree_print guard in every runner (C mtrGroup.c:648); a 2nd aborting salt, 91234, was found and is now guarded. Queued. Ran its target cleanup (5 GB). **AUDITZ round 2 done** (9a82abc): the env parsers now panic on malformed values; 7 ZDD-reordering lockstep tests (nested/fixed/partial trees, RANDOM*, symmetry groups 2-4 and CONV, early stops, multiplicity realignment, odd sizeZ cover ops). No port bugs. New C defect: bddFixTree after cuddBddAlignToZdd leaves stale lows, and the next ZDD sift hangs on both sides. Queued. The integrator's stacked trial (audit, audit2, auditr, synth, deduct) passed verify with an identical fingerprint; gate2 running.
- 03:17 Usage 51% (about 9%/h; projecting about 75%). Launched AUDITN (nanotrav, ctests and obj test-program ports, line by line; wt/auditn) and MUT2 (re-runs the original mutant set on current trans-v2, plus a new about-250-mutant set weighted to bug-dense files; wt/mut2). All active agents committed in the last 30 min, no hung processes, 113G free, queue empty. The stress gate set finished: besides the 84001 oracle bug it has 5 rustdoc warnings, to fix on resubmission.
- 03:30 **AUDIT7 done** (313k): the support libs plus cuddUtil/Apa/Read/Harwell/LevelQ/Init/Export. 4 port bugs, each with a lockstep test: Mtr_ReadGroups separators (rediscovering auditr's), the readers' %lf parsing (hex floats, dangling e), CStringStream, and util_file_search modes. 3 new C defects (SubsetWithMaskVars NULL, ApaPrintExponential carry, Mtr_MakeGroup duplicate nest). Queued after auditz. **STRESS resubmitted** at 874aba1 (oracle fixed, plus a clock-dependent early-stop insight; rustdoc 0). The combined trial hit a C assertion in auditr's audit_reorder at salt 85002; sent to AUDITR to triage.
- 03:35 **AUDIT6 done** (294k): all 244 obj DD members compared with cuddObj.cc, every capi `unsafe` block reviewed. **Real memory-safety bug in capi**: the vars_out realloc used the 4-byte handle size instead of 8 bytes, so every matrix read overflowed the heap. run_diff missed it because the outputs stayed identical; valgrind showed 22 errors. Fixed in 237267a, plus a new run_valgrind.sh (8/8 clean). Also fixed: capi side tables surviving Cudd_Quit, the OOM-callback unregister, ReadTimeoutHandler, and obj matrix-reader ref leaks (a771db5). 2 new C defects: SolveEqn leaks partial solutions on retry, and Cudd_Init leaves dd->hooks uninitialised. Documented termination-callback re-entrancy as formal aliasing UB in capi. Queued after audit7.
  The integrator found that two worktrees sharing one CARGO_TARGET_DIR gave stale test binaries; it now uses one trial worktree (cleanup3 ran).
- 03:37 Usage 53% (about 6%/h; projecting about 67%). Launched AUDITC2 (a second, unanchored audit of the core against invariants: table/ref/cache/ite/swap), META (oracle-free metamorphic algebraic-law tests at scale under reordering) and USABLE (a new-user usability trial from the docs only). Reports due about 05:15.

- 03:43 **AUDIT5 done** (108k): G5 (93 functions: approx/subset HB+SP/decomp/split/export/priority/apa/zddutil) and dddmp (about 75). **No port bugs.** C defects reproduced faithfully: BuildConjuncts double deref when h2 is NULL (refcount underflow under reordering; CD-044 wrongly says unreachable), a group-sifting infinite loop with raw Mtr_MakeGroup (CD-089 wrongly says not reproduced), dddmp MATCHPERMIDS invconvertids[-1] on a valid file (new), and the SubsetSP pathLengthArray overflow (new). Queued after audit6. The C_DEFECTS corrections go to SYNTH's update round.
- 03:45 **AUDITN done** (56k): a line-by-line review of nanotrav (bnet/main/ntr/BddTest/Mflow/Short/Heap/ZddTest) and testcudd/testextra/testobj/testmulti/testdddmp, plus about 150 C-vs-Rust reproducer runs. **8 port divergences fixed** in 4 commits, all in app and test-program I/O parsing (isspace \v, the strchr NUL, a directory read as EOF, hex atof, atoi saturation, %d truncation, -g range, perror text). No core bugs. Proposed new C defects: getStateCube reads uninitialised data, the ntrShort Bellman bound gives a spurious negative cycle, the Bnet_bddDump outputs overflow, testcudd -d - closes stdout, and others. Queued after audit5.
- 03:47 **DEDUCT round 2 done** (147k): 261 Verus VCs with 0 errors, check_sync 91 items with 3931/3931 mutations caught.
  - **util_qsort:** permutation, sorted, terminates and no OOB, proved for all inputs; the tie order equals C, tested on 49.5k inputs.
  - **Cache keys:** proved injective across 3-/2-/1-op keys; slot range and resize proved; the arity discipline is script-checked (check_arity.py).
  - **st table:** bounded only (204.8M exhaustive replays plus random runs); Verus can't copy it (Cell, Rc dyn, f64) and Kani ran out of memory.
  - **Cudd_Prime:** proved for p <= 4294836197; returns 1 for p > 4294967279 (as in C, where it is UB).
  - Tool limits found: Verus termination with mut params plus recursion; Kani on StTable.
  - No port bug. The manager saved REPORT round 2 (aef702a); deduct-r2 is queued after auditn.
- 03:48 **AUDITR triage of 85002**: the C assert was Cudd_ReadLinear (cuddLinear.c:156). For fixed-leaf groups, C uses GROUP_SIFT and never builds the linear matrix, but the harness reads it. The test now skips those configs. Valgrind also showed that C's ddWindowConv2(low, low) writes events[0] into a 0-byte malloc (cuddWindow.c:252/258), corrupting the heap and segfaulting later tests at salts 31337/4096. The test now runs Rust only there. New head c857c58; integrator told. New C defect for SYNTH.
- 03:56 Usage 55% (about 6%/h; projecting about 67%). All agents are committing (META hasn't committed yet, 20 min in). No hung processes: only APPDIFF's campaign2 (49 min) and the helper claude. Disk 99G. The review queue is empty. Launched REVIEW2 (an adversarial check of every published claim in README/VERIFICATION/EXPERIMENT/C_DEFECTS/RESULTS against the evidence, based on trans-v2-synth; report by 04:50) and PERF3 (bench re-measure after the fixes, drop-in capi speed with the C nanotrav/testcudd, and obj-layer overhead; report by 05:00).

- 04:04 **COV round 2 done** (3fa45be). The ZDD SYMM_SIFT_CONV hang is broken where C provably never returns: ring walks are bounded by sizeZ (INTERNAL_ERROR), and two identical stuck rounds take C's only possible exit (MEMORY_OUT). Lockstep: 697 seeds identical to C; 81 where C hangs and 2 where it segfaults were skipped. 3 port hangs and 3 debug panics remain on seeds where C also hangs or segfaults; no provably C-identical stop rule exists, so they're left as C-shared. Also: PrintGroupedOrder past size is defined, the window3/4 debug asserts are dropped (a C DD_DEBUG build aborts on them too), and the EPD minterm count of ADDs with a zero leaf is fixed (C aborts in EpdMultiply). Queued after audit6, before audit5.
- 04:08 **USABLE done** (161k). As a docs-only new user it got all 7 tasks right on the first try: queens 92/352/724, Peterson reachability (10 states), exact cover/domino tilings, ADD shortest paths, sifting 10237 → 103 nodes, dddmp round trips, node limits (the and_limit semantics equal C). Bugs: Zdd::count silently overflows i32 (returns Ok(0) for 2^40); short slices panic in obj instead of returning Err; the error-handler doc was wrong. 22 findings and a top-10 list (iterators, argument checking, mixed-manager Err, usize indices, Display...) are in USABILITY.md, and 3 examples were added. Round 2: it is implementing items 1–4 (argument checking, count overflow, mixed-manager Err, sets()/cubes() iterators) in obj by 05:05.
- 04:09 **REVIEW2 done** (172k, 11 min). 70 claims checked: 23 SUPPORTED, 24 OVERCLAIM, 16 STALE, 6 WRONG, 1 UNSUPPORTED; all fixed doc-only on trans-v2-review2 (built on synth plus trans-v2), except CD-044 and CD-089, which go to SYNTH. Key corrections:
  - "verified port" is now "safe-Rust port, tested against the C original";
  - the soft-counter rule is used by only some suites (others are strict; g3 odd/g1a ADD-restrict/g4a still use keys-dead);
  - Kani is 10 bounded harnesses, not "for all inputs";
  - capi is "drop-in" only for testextra/testobj/testmulti (testcudd/testdddmp/nanotrav use internal headers), and is tested, not proven memory-safe;
  - the bench is 0.93 over 52 workloads (was a stale 0.91/28) and memory is 18–46% lower;
  - spec §3.1 totals don't add up.
  Decisions: keep the honest title; SYNTH starts its update round now on top of review2; SPEC3 reconciles the §3.1 totals (wt/spec4); SWEEP optionally moves the keys-dead harnesses to the soft rule.
- Lesson: an adversarial claims review found a third of published claims overstated and another quarter stale. Synthesis agents drift toward strong wording ("verified", "every", "for all inputs"). Always run a separate claims check before publishing.
- 04:15 **AUDITC2 done** (341k). An unanchored second audit of the core (table, ref, cache, ite, swap, API var creation) against an invariant checklist. **0 new port bugs.** 8 lockstep tests: all 10,648 ITE terminal triples with IteConstant, 484 pairs × 7 operators, GC and autodyn inside recursions, rehash and resize, constant table; strict state including the free list and perm bijection. It independently rediscovered CD-087 (new trigger: a pre-GC hook returning 0; C's result depends on node addresses), the debug-only dead-=1 underflow, and the 2 kept C defects. It **missed** the hook-list clone fix that the first audit found. Rule slip: its wait script used kill on its own tail child (logged). Queued after deduct-r2.
- Lesson: two independent audits of the same core files: the second found no new port bug and missed 1 of the first's. Audit recall per pass is high but below 1, and agreement between independent passes is the useful signal. Rule slips (kill in a wait script) still happen despite the brief. Restate "no kill, even of your own children; use timeout" in COMMON.md.
- Manager slip (04:15): an unquoted shell heredoc containing a backticked `kill` executed the word as a command substitution. It ran `kill` with no arguments, which only printed usage and stopped nothing. Lesson: always quote heredoc delimiters (<<'EOF') for log text, and pass variables some other way.
- 04:16 **SPEC3 → spec4** (9edf869, docs-only): the §3.1 totals are reconciled. 432 distinct names (the rows sum to 434 because 2 names are in two categories) and 127,997 cases; C fails 58, Rust 55, and the only differences are 3 C bugs the port fixes (cof_minterm, zdd_divide, zdd_divide_f). The 640-case gap came from whitespace-splitting names that contain spaces. Queued after auditc2; numbers sent to SYNTH.
- 04:16 tick: usage 57% (about 6%/h; projecting about 68%). Disk 137G. Queue empty. No hung processes (APPDIFF's campaign2 is active and committing). Launched ANALYSIS (draft FAILURE_ANALYSIS.md: 2025 claims vs truth, root causes, what 2026 changed and whether it worked, lessons; requested publicly by the user's README note) and gave DEDUCT round 3 (Verus proofs of the BDD core logic: VarToCanonical normalisation, the ITE/And/Xor terminal cases, then-edge regularity; by 05:20).

- 04:21 **PANIC hold resolved** (74c0ec6). The 82007 'hang' was a valid permute creating about 1M vars, followed by a 62 GB interaction-matrix request; C calls its OOM handler there. Port fixes: b0e6cb5 (allocation failure calls the OOM handler first, as C does) and fc1972e (dddmp huge-nvars renumbering is now a sort, same numbering). obj product/weak_div return Err on odd ZDD size. Fuzzers run in a child process with 4 GB/600 s CPU limits; all 4 pass at 10 fresh salts. C defects classified: an annealing/genetic infinite loop on one-variable ranges via partial group trees (cuddAnneal.c:173, cuddGenetic.c:776), an addIte non-0/1 condition (cuddAddIte.c:484), and asserts after time limits. Reviewed and ran panic-scratch-builds.py (6 GB). Queued after cov.
- 04:22 **SYNTH update round done** (f53d92f, on top of review2; Markdown only). C_DEFECTS: CD-044 corrected, CD-089 reproduced, CD-122–145 added as provisional candidates (not counted). VERIFICATION: audits table, P-19–P-29 (on unmerged branches), valgrind finding, rediscoveries, residual risks #12/#13. EXPERIMENT timeline to 04:10. Root README numbers split merged/unmerged. Decision: lib.rs keeps '100% safe' but scoped to this crate, with capi using unsafe. Final pass at 05:15.
- 04:26 **Combined set merged** (4cec0b9): audit, audit2, auditr (27b5125 + c857c58), synth@91e253d, deduct@128613b. Green on a clean rebuild: workspace 381/381, 0 warnings, doc 0. Stack 2 (stress → spec4) started; conflicts resolved through cov, now on panic.
- 04:27 **ANALYSIS done**: draft FAILURE_ANALYSIS.md (about 440 lines, trans-v2-analysis; for author review). Findings:
  - 2025 was a rewrite from memory, not a translation: the canonicity and cofactor bugs were in the first code commit, and the C source wasn't in the repo until 11-18.
  - There was no C oracle, although the plan required one.
  - The same agent tested and reviewed its own work, and humans merged a median 13 minutes after the agent's summary.
  - The prompts rewarded progress: 16 of 45 commit subjects say "Complete" or "Approve".
  - 2026 worked where C is the reference: 9 of 12 merged port bugs were caught outside the packages' own gates. It still repeated 2025's failure modes at smaller scale (placeholders, "improvements" to C, rediscoveries, overclaiming 31/70).
  - Model vs process effects are confounded.
  Queued for stack 3.
- 04:29 **DEDUCT round 3 done**: Verus 287 VCs with 0 errors; check_sync 101 items, 5357/5357 mutations caught. Planted wrong answers break verification, so the model isn't vacuous.
  - **Proved on token-identical copies:** bddVarToCanonical(Simple) preserves the ITE semantics (all 7 rewrites, with the complement flag) and gives regular f and g; every terminal return of ITE/And/Xor recur is semantically correct, using new prefix-copy checking.
  - **Proved only as model laws, not tied to code:** the regular then-edge at the cuddUniqueInter calls.
  - **Not proved:** the uniqueness half of canonicity, and the non-terminal recursion.
  - No port bug. Integrator told to take the latest deduct head.
- 04:32 **Stack 2 first build red**: E0428, a duplicate fn in mtr/group.rs. audit7's c_isspace/NUL hunks auto-merged next to auditr's identical 393fb74 copies. The integrator dropped audit7's hunks (keeping auditr's Mtr code) and is rebuilding with deduct at 5d8243c. On its request the manager stopped its stale gate chain (5 PIDs) with the reviewed manager-stop-stale-integ-gate.py. Rule slip disclosed by the integrator: `rm -f` on an empty file it had just created in its own scratch dir; harmless and logged.
- Lesson: duplicate fixes of the same bug on two branches don't always conflict textually. Git can auto-merge both copies side by side, and only the compiler catches it. The pending-fixes list should name the exact function, so the integrator knows to drop one side.
- 04:36 tick: usage 59% (about 6%/h; projecting about 68%). Disk 131G. Queue empty. No hung processes (APPDIFF's campaign2 and MUT2's workers are active and committing). Stack 2 gate running on fe3ed82. Launched AUDITB2 (an unanchored second audit of the BDD op files: abs/andabs/compose/cof/gencof/sat/literal/clip/essent; measures rediscovery against AUDIT2) and DOCS2 (rustdoc completeness for obj plus core C-style docs and 15 doc examples, docs-only). DEFECTS round 2 re-verifies the provisional CD-122–145 with C reproducers (separate file C_DEFECTS_R2.md). All are due 05:45; merges after 05:45 may run past the 06:00 reset.
- 04:39 **PERF3 done** (182k), measured under heavy load (38–67 on 20 cores), so per-workload ratios are ±15%.
  - **Speed:** Rust/C geomean 0.92 over 52 workloads (perf2 0.94); memory 40–45% lower; no regression (bench fingerprints bit-identical to 7f44416).
  - **Drop-in capi with real C programs:** nanotrav 0.98 (reorder on) / 0.78 (off), testextra 0.89, rcn25 0.90 (51 s vs 57 s), memory 148 vs 243 MiB. nanotrav needed 49 lines changed from internal cuddInt.h field access to public calls; unmodified, it corrupts the Rust manager. testcudd isn't practical (23 internal accesses).
  - **obj RAII layer:** zero overhead (obj/C-style geomean 1.00).
  - Branch trans-v2-perf3 (7e88e39, bench code plus RESULTS.md). Reviewed and ran perf3-scratch-binaries.py (70 MB). Queued for stack 3.
- 04:42 **USABLE round 2 done**: in obj, argument checks return Err(InvalidArg) across about 25 methods; Zdd::count overflow is now an Err; a new CuddError::DifferentManagers, with PartialOrd giving None across managers; Bdd/Add::eval return Result (an API change); cubes()/sets()/Add::cubes() iterators that hold the manager borrow (other obj calls during iteration panic with "already in use"); Display for Zdd/Add; obj re-exports. 10 new tests; the C-style layer is untouched. It hit the known deref_node ordering bug (fixed on panic e0db32f) and worked around it in the iterator's drop. Queued for stack 3.
- 04:43 The integrator dropped usable from stack 3: 68 conflict hunks with panic's obj argument-check layer. Decision: panic is the base (merged and fuzzed: is_add_var, check_permutation); usable re-layers its features on top (Err where a Result exists, DifferentManagers, iterators, Display) after stack 2 pushes; deadline 05:50. Another stack 2 integration fix: the compose.rs resolution took audit2's set_var_map, which pre-allocates n entries, and caused a 16 GB abort in fuzz_c_style_api; it now takes panic's slice-first version (bf44683). DOCS2 was told to merge trans-v2 before finishing.
- Lesson: two agents assigned overlapping concerns (robustness checks in PANIC, usability checks in USABLE) built parallel argument-validation layers in the same files. Give each concern one owning agent per file set, or sequence them.
- 04:56 tick: usage 61% (about 6%/h; projecting about 67% at reset). Disk 134G. Queue empty. All agents committing. **Wrap-up started**: APPDIFF (05:40), MUT2 (05:30), SWEEP (05:30) and META (05:25) were asked to converge, with no new long runs after about 05:15. Stack 2 is in gate2 at bf44683. No more new agents: work launched now couldn't be merged before the reset. We'll end about 20 points under the 85% target. Reason: the rate stayed at about 6%/h with 10–12 agents, and late agents add merge load that the single integrator can't absorb.
- Lesson: the integrator is the throughput bottleneck at the end. With one integrator doing stacked gates (about 40–60 min per stack), adding agents late gives unmerged branches, not merged value. To spend budget late, add a 2nd integrator or let docs/tests-only branches merge with a lighter gate.
- 04:59 **META done** (243k): an oracle-free law harness with 146 laws over BDD/ADD/ZDD/approximation/reorder invariance, in 5 configurations (plain, forced GC, mid-law reorders with 19 methods, 2 autodyn methods per seed). About 467k checks, **0 port bugs**.
  - C-shared defects re-found: CD-004 (CountMinterm of a plain BDD leaves tiny constants, so a 0.0 leaf matches 6.4e-295; reproduced in C) and CD-044 (reached through autodyn, independently of AUDIT5).
  - Its 'new C defect' (Cudd_Eval differs after LINEAR sifting) is, in the manager's view, CUDD's documented linear-transform semantics (variables become XOR combinations; see Cudd_ReadLinear). It is not a defect, but spec/AMBIGUITIES.md O-2 ("linear sifting preserves BDDs") is wrong and needs correcting.
  - Its own law and harness errors were fixed (an order-read race; NPAnd law). Queued for stack 3.
- 05:04 **DEFECTS round 2 done** (288k). The 26 provisional candidates: 24 verified, 1 duplicate, 1 refuted; 0 high, 5 medium. The STRESS mapping: 10 duplicates, 2 new verified (CD-149 addResidue leak; CD-151 cuddLCache resize rehashes one-key entries with the wrong hash, losing 128 of 200), 2 not reproduced. CD-124(c) is a port-only issue (dddmp; see C_DEFECTS_R2.md). It adds 34 C reproducers and 20 pinning tests; the reproducer suite gives 142 pass, 0 fail, 3 skipped. Queued for stack 3; SYNTH folds the verdicts into C_DEFECTS.md.
- 05:04 **SWEEP done** (243k): 75 fresh salts × 31 binaries, 2940 runs, about 5 h of process time, **0 port bugs**.
  - Failures: F1, the mtrGroup.c:648 C abort, hits about 1 salt in 7 and is fixed by g1b-assert in stack 2.
  - 3 harness fixes: g4a odd sizeZ cover operations read C's uninitialised permZ[sizeZ] (a new C defect candidate, distinct from CD-070); the zdd_divide defect is seed-dependent; concurrent rust_port processes shared temp files.
  - The keys-dead harnesses moved to check_counters_soft, and it held at all 75 salts.
  Queued for stack 3.
- 05:12 **Stack 2 gate red at 86002** (6 failures). (a) fuzz_api: already fixed by the compose.rs integration fix. (b) Panic's obj Err contract broke 5 earlier tests (an obj_audit6 cross-manager panic test, 4 obj_cov match tests including a leaked-ref count of 0 vs 14). (c) stress_limits termination_callback at 86002 only: C terminates at op 221 (cube), Rust doesn't; not caused by stack 2.
  Decisions: drop panic from stack 2 and re-gate (ETA 05:40). Panic plus usable become one "obj-contract" job owned by USABLE: Err where a Result exists, keeping panic's checks, updating the 5 tests and checking the ref-count question; it may land after 06:00. STRESS investigates (c) in wt/stress2. The manager stopped the integrator's gate2 chain (9 PIDs) via the reviewed manager-stop-integ-gate2.py.
- Lesson: a contract change (panic → Err) made by one agent silently conflicts with tests that pin the old contract, written by other agents (audit6, cov). Contract decisions belong to the manager, made up front and written into COMMON.md before agents add tests that pin behaviour.
- 05:16 tick: usage 62% (projecting about 66% at reset). Disk 132G. Stopped 2 orphaned watchers left by the finished AUDITC2 (tail -f and grep, ppid 1, 79 min idle) via the reviewed manager-stop-auditc2-orphans.py. Stack 2 is re-gating without panic; the obj_cov "0 vs 14 leaked refs" is cov's test pinning the C++ matrix-reader leak that audit6 fixed, and the integrator was told to update the test to 0. Stack 3 trial at 000269b. Pending: APPDIFF, MUT2, AUDITB2, DOCS2, obj-contract (USABLE), stress2.
- Lesson: background watchers (`tail -f | grep`) started by agents outlive the agent when it ends; they get reparented to init. Add "no `tail -f` watchers; poll with bounded `timeout`" to COMMON.md, and scan for ppid-1 processes on every tick.
- 05:28 **Stack 2 merged and pushed**: trans-v2 4cec0b9..3f614f3, 11 merges (stress, g1b-assert, auditz, audit7, audit6, cov, audit5, auditn, deduct@5d8243c, auditc2, spec4); panic dropped. Integration fixes: audit7's duplicate group.rs hunks dropped; the cov obj_cov tests expect 0 leaked refs after audit6's a771db5. Gate green: verify at 86001 with an identical fingerprint; workspace at 86002; build and doc 0; 13 overflow-checked release tests; spec 12/12; stress_timeout; nanotrav golden 13/13; stage1 486/486; capi 8/8; valgrind 8/8; check_sync. The only known failure is termination_callback at 86002 (STRESS). Stack 3 started (analysis, perf3, meta, defects2, sweep, then synth).
- 05:30 **APPDIFF done** (273k): 13,753 app-level cases (nanotrav 7754, testcudd 5999) with dddmp store files byte-compared in 469 cases. Every mismatch is classified.
  - **2 port bugs:** the window DD_DEBUG extra pass (a rediscovery of PERF2's merged 5b9fde0) and NULL input names in DumpDot/DumpDDcal, printed "(null)" where C prints the index (core-fix 4106efc).
  - **C side:** 639 C crashes where Rust fails cleanly or completes (IterDerefBdd NULL, cuddEssent OOB, the Bnet_bddDump heap overflow, Cudd_Ref(NULL) in testcudd...); a CofMinterm OOB; the genetic-roulette over-read; and Cudd_bddClosestCube giving a wrong cube in about 2/3 of C runs depending on addresses (valgrind clean, root cause unknown).
  - 797 address/ASLR/cache artefacts and 358 both-side timeouts.
  Reviewed and ran appdiff-scratch-cleanup.py (4.7 GB). Queued for stack 4 with AUDITB2, DOCS2 and obj-contract.
- 05:31 **AUDITB2 done**: an unanchored second audit of 9 BDD op files (3 read-only sub-agents for compose/gencof/sat+essent). 0 confirmed port bugs. A new lockstep test, auditb2_ops: 44 ops under forced sifting, about 600 allocation-failure/termination NULL paths, strict. Against AUDIT2: rediscovered the ConstrainDecomp leak, clip cache-dependence and the cache tags; missed the n<0 fix and the Decreasing NULL caching (already merged). **OPEN**: addVectorCompose/addGeneralVectorCompose under autodyn end with a different variable order (reorderings C 49→93 vs Rust 49→108 from an identical pre-state), so it may be a port bug. addSwapVariables gives a mirrored DebugCheck 'wrong number of dead' on both sides. AUDITB2 was sent to root-cause it until 06:30. Queued for stack 4 (test-only so far).
- 05:32 **SYNTH final pass done** (9ab6fd8). lib.rs scopes "100% safe" to the cudd crate. C_DEFECTS totals: 150 defects (138 verified, 7 source-only, 5 not reproduced; 15 high, 44 medium, 91 low), relying on defects2 in stack 3. AMBIGUITIES O-2 corrected, with a linear-sifting caveat in the README. Port-bug table: 26 fixes in trans-v2, 5 pending (panic P-15/16/17-rest/30 via obj-contract; P-31 on appdiff). Perf3/meta/usable/deduct r3 folded in. Queued as the last item of stack 3.
- 05:37 tick: usage 63% (projecting about 64% at the 06:00 reset). Disk 123G. No orphaned processes. MUT2 is overdue (quiet since 04:49) and was pinged. Stack 3 gate running (synth 9ab6fd8 merges cleanly). Running past 06:00: AUDITB2 (addVectorCompose root cause, until 06:30), USABLE obj-contract, STRESS stress2 (termination_callback 86002), DOCS2 (merged trans-v2, finishing).
- 05:37 **STRESS: termination_callback 86002 diagnosed, not a port bug.** C's address-hashed cache had one extra collision (op 74), which moved cacheMisses by 1, so the CUDD_CHECK_MASK poll fired one lookup earlier in C (op 221 vs 222). It is layout-dependent; at salt 86035 it reproduces in about 3/6 runs. The oracle now tolerates differences that follow a cache-counter divergence, capped at 10% of runs, with a terminate-trace triage tool (stress2 214deff). Queued for stack 4.
- Lesson: any C behaviour keyed on cache-miss counts (termination/timeout polls, give-up checks) inherits C's address-dependent hashing. Exact lockstep on "when does it stop" is impossible, and oracles must accept a cache-divergence-explained offset.
- 05:39 Stack 3 gate green apart from a pre-existing failure: stress_autodyn runners_linear_anneal_genetic at 87001 only (linear storm, step 421 NewVar, filtered dump differs; reproduces identically on 3f614f3, so not from stack 3). Not holding stack 3. Routed to STRESS (stress2, until 06:40): linear matrix growth on NewVar (cuddResizeLinear) vs a cache artefact.
- 05:43 **Stack 3 merged and pushed**: trans-v2 3f614f3..ca8bc69 (analysis, perf3, meta, defects2, sweep, synth 9ab6fd8). Build 0, doc 0, doctests 38/38. Stack 4 started: appdiff, stress2, then auditb2/docs2/obj-contract as they come in (past the 06:00 reset).

- 05:44 **obj-contract green** (USABLE; trans-v2-objcontract 9b4e25f = 3f614f3 + panic 74c0ec6 + usable 7f76f71). Panic's set_var_map kept; the obj_audit6/obj_cov tests updated to the Err contract, with the Err paths leaving CheckZeroRef/DebugCheck/CheckKeys clean. The 0-vs-14 was audit6's reader-leak fix, not an Err-path leak. The variant is CuddError::DifferentManager (panic's name). Workspace 573/0/64 ignored including the 4 fuzzers; fresh salt 60617 OK. Handed to the integrator for stack 4.
- 05:45 **DOCS2 done** (4c8ec17). Crate missing_docs 126 → 0 (obj was already 0, now guarded by warn(missing_docs)); 13 new doctests (50/50); ownership/None semantics on the C-style core ops. Corrected the ref/deref docs: there is no saturation on 64-bit, as in C. Documented C-identical quirks: the group-sift aggregation types limit, and Compose/zddChange returning NULL without an error code. Queued for stack 4 after obj-contract, with doc-only conflicts.
- 05:50 **STRESS: 87001 diagnosed, not a port bug.** After linear sifting, Cudd_VectorSupport ANDs projection functions that are now XOR combinations, so DumpDot's support walk misses the root's level and both C and Rust print a root edge to an unlisted node. The harness norm_dot then couldn't rename the unreachable nodes. Harness fix: signature-based naming of unreachable nodes (b342f1f, stress2 275c0eb). Same root cause as META's linear-sifting caveat.
- 05:52 Stack 4 (appdiff, stress2 275c0eb) gating. Stack 5 (objcontract 9b4e25f plus docs2 4c8ec17) is pre-merged with 0 warnings; doc conflicts were resolved per the rule, and meta tests got eval().unwrap() for the Result change. A salt-fragile test, meta_c_classify countminterm_bdd_pollutes_constants (CD-004 not hit at 88002 on either side), was routed to META (wt/meta2).
- 05:53 META2 ready (2e4857a): meta_c_classify existence assertions (CD-004 hits, linear Eval mismatches) apply only at salt 0/scale 1; other salts check C == Rust per run and point. Checked salts 0, 87002 and 88002. Sent to the integrator for stack 5/6.
- 05:53 usage 64% (final sample before the 06:00 reset; about 64–65% at reset). In flight past the reset: stack 4 (appdiff, stress2) gating; stack 5 (meta2, objcontract, docs2) pre-merged; AUDITB2 addVectorCompose root cause (until 06:30); MUT2 overdue.
- 05:55 Flaky test race in defects2's nanotrav/tests/c_defects_r2_f3.rs: 3 tests write the same cnt_2.blif in parallel and fail about 2/5. Routed to DEFECTS (wt/defects3). Stack 4: verify, fingerprint, golden and stage1 OK; capi and valgrind running.
- Lesson: tests that write fixed file names into a shared temp dir race under cargo's parallel test threads. Brief agents to use unique per-test paths.
- 05:56 tick: usage 64% at the reset boundary (final for the week). Disk 138G. Queue empty. Hang scan: a harness pretooluse hook process (pid 1408378) has run 64 min under the main claude process. It's possibly the reason MUT2 is silent (no commit for 68 min, the 05:37 ping unanswered). Not an agent process, so it's left alone. If MUT2 is still silent at about 06:15, stop it with TaskStop and collect its committed branch as-is.
- 05:57 **AUDITB2 resolved the open item: not a port bug.** In addVectorCompose under autodyn, C's own reorder count varies 28–388 across runs on the same input (ASLR), and Rust's 128 lies within C's range; at seed 34 Rust matched C exactly in 3/6 runs. The cause is C's address-hashed cache with drop-on-collision, amplified through dozens of reorder retries. The addSwapVariables DebugCheck was a harness bug (the result aliased a released var node). The test is split into strict BDD+autodyn (60 seeds) and all-ops without autodyn (30); ADD+autodyn stays ignored. Head 14bfeb0, added to stack 5. **No unexplained port divergence remains open.**
- 06:02 **Stack 4 pushed**: trans-v2 49bcd01..5cf873d (appdiff 1f2cf5c with core-fix 4106efc, stress2 275c0eb). Gate green apart from the meta flake and the defects race, both fixed in stack 5. Stack 5 gating (meta2, defects3, objcontract, docs2, auditb2) with the full gate at 89002/89003.
- 06:12 Stack 5: objcontract HELD. fuzz_c_style_api at 89002 has 1 untagged panic at cudd_int.rs:558 index_of in add_compose with a garbage handle; it reproduces on 9b4e25f alone. Pushing stack 5 without it (meta2, defects3, docs2, auditb2). Routed to PANIC in wt/objfix (trans-v2-objfix): fuzzer UB-tagging vs a real stale-handle bug.
- 06:17 Post-reset (the new week starts at 0%). MUT2 was silent for 88 min, stuck in a harness pretooluse hook (pid 1408378 ran 64+ min); stopped via TaskStop (the hook then exited), and resumed only to finish its report (20 min). Trans-v2 at 5cf873d; stack 5 variant (without objcontract) gating; PANIC on objfix. From now on, only in-flight work is finished; no new agents.
- Lesson: an agent can hang inside a harness hook, outside its own processes, so the hang check must look at hook processes too. TaskStop plus a resume recovers it.
- 06:19 **MUT2 done** (1968281). Original set saturated at 228/246 (93%); its 18 survivors are equivalent. New weighted set: 78 of 250 run, 66 killed (85%), then 71/78 with new tests, i.e. every non-equivalent one. 5 real test gaps fixed (N009 OOM slow growth, N030 ExpectedUsedSlots with ZDD, N198 zddChange bound, N218/N224 missing reorder-retry coverage). 172 new mutants not yet run; cargo-mutants too slow. Rule slip: rm -f on its own marker file (logged). Reviewed and ran mut2-scratch-cleanup.py (260 MB). Queued for stack 6.
- 06:22 **objfix done** (bc29d3e): the 89002 fuzz_c_style_api panic was a fuzzer UB-tagging gap, not a port bug. add_compose with a non-0/1 g is C UB (cuddAddIte.c:484, the same class as add_xeqy). The fuzzer now tags it; 4 fuzzers pass at default/89002/94001/94002; workspace 123 suites. Stack 6 = objfix (objcontract + fix) + mut2.
- 06:22 **Stack 5 pushed**: trans-v2 5cf873d..a346164 (meta2, defects3, docs2, auditb2; objcontract held). Workspace at 89004: 576 passed, 0 failed. Stack 6 (objfix bc29d3e + mut2) started.
- 06:33 **All 6 stacks pushed**: trans-v2 at 1f637f2 (stack 6: objfix bc29d3e = obj-contract with panic's port fixes, plus mut2). Nothing held. Every pushed stack passed: build 0, doc 0, verify at a fresh salt with an identical fingerprint, workspace at a fresh salt, capi/valgrind 8/8, nanotrav golden 13/13, stage1 486/486. Every finding during gating was reproduced on its base and routed: 86002 cache collision, 87001 dump filter, 88002 meta assert, the defects2 test race and the 89002 fuzzer UB tag; none were port bugs. Reviewed and ran integrator-cleanup4.py (5.7 GiB). The integrator is done.

- 06:35 **Session end (weekly window 2026-12-07..14).** Final usage last week: 64% (target 85–95% not reached; late-session throughput was limited by the single integrator, see the lessons). trans-v2 = 1f637f2, with every agent branch merged and nothing held.
  - **Port bugs:** 31 fixed by verification and all merged, including panic's and appdiff's. In the last rounds, the independent second audits (AUDITC2, AUDITB2), META's 467k law checks, SWEEP's 2940 fresh-salt runs and APPDIFF's 13.7k app runs found no new core port bugs. Every C/Rust divergence found during gating was traced to C address-dependent hashing, C UB or harness limits.
  - **Formal:** 287 Verus VCs.
  - **C defects:** 150 catalogued, 138 verified with reproducers.
  - **Speed:** Rust/C 0.92 over 52 workloads; memory 40–45% lower; capi drop-in about C speed; obj overhead about 0.
  - **Open for the user:** the crates.io name, upstream C-defect reports, stale remote branches, the copyright line, and review of the draft FAILURE_ANALYSIS.md.
  - **Follow-ups:** 172 unrun MUT2 mutants; the unproven uniqueness half of canonicity; the ADD+autodyn lockstep is inherently C-nondeterministic; the drop-in limits for programs using cuddInt.h.
- 08:45 New session after compaction. Resume page `HANDOFF.md` + `process/` (27d0df4). Cleanup: `cargo clean` of the integrator target (15.5 GiB) and a stress target; reviewed manager-cleanup-final.py (8.1 GiB: 50 scratch dirs, integrator run outputs, 11 vgcores); `.temp` 25 → 2 GB.
- 08:55 User answered the 5 open questions (see HANDOFF §2). Dropped trans-v2-san (its note is fixed by 6b666f4). Deleted 23 merged 2025 `claude/*` remote branches. Launched RENAME, FANALYSIS, UPSTREAM-A/B/C (brief `.temp/briefs/UPSTREAM.md`), then VREFRESH.
- 09:05 RENAME merged (2ede209): package cudd-rs, lib cudd; test -p cudd-rs 343 passed; publish dry-run ok.
- 09:12 FANALYSIS merged (2720c14): §4 causes by dimension (validation and task design primary, workflow amplifier, harness contributed).
- 09:25 VREFRESH merged (76f04a5). UPSTREAM-A merged (a76638a): 49 reports, 13 catalogue errors.
- 09:40 UPSTREAM-C merged (9b9ae45): 47 reports. Stopped its leftover background `cc -x c -` (hung on a heredoc stdin; TaskStop of its task id worked from the manager).
- 09:53 UPSTREAM-B had 49 files and 0 commits after 55 min; nudged. 09:58 merged: 50 reports; all 49 of its diffs together pass `make check` 30/30. Index `upstream_reports/README.md` (2abc250): 146 reports, 15 high / 46 medium / 85 low; 125 patch-tested.
- Lesson: "commit every ~10" in a brief is not enough; the tick must check commit counts, not just file counts. A subagent's leftover background shell can be stopped by the manager with TaskStop on the subagent's task id.
- 10:25 User: make the reports understandable to undergraduates; upstream = cuddorg/cudd (src_c is its 774ee84 = 3.0.0; active line branch 4.0.0). Launched PRIMER, PLAIN-A/B/C, UPCHECK, CATFIX. All merged by 10:55: PRIMER.md (34 anchors, all links valid), "In plain words" in every report, catalogue 160 defects (CD-152..163 new).
- 11:00 UPCHECK: on 4.0.0 d1857bf 123 present, 2 fixed (CD-013/018), 21 changed; upstream's partial CD-075 fix crashes; dddmp moved to cuddorg/dddmp. User approved: retarget to 4.0.0, drop CD-013/018, trim CD-014, clone cuddorg/dddmp.
- 11:13 Launched RT-A/B/C/DDDMP and README (landing page for C CUDD users). README draft merged 691720c (awaiting the user's review; default-branch switch and root cleanup pending the user's answers).
- 12:05 All four RT agents merged (rt-dddmp b05cfb7, rt-c 8106bd8, rt-a 368029c, rt-b 765af2f): 147 report files (127 cudd, 20 dddmp), every diff applies to 4.0.0, ctest 1955/1955 per batch with all diffs applied; index rewritten (6fd5414). Cleanups reviewed and run (~4 GB).
- Lesson: LD_PRELOAD=libstdbuf.so in this environment stops ASan binaries; run them with `env -u LD_PRELOAD` (added to COMMON.md).
- 12:15 User accepted all choices. Manager: root cleanup (2025 files removed, review.md → cudd-rs/), archived CD-013/018/121, CD-135 low; GitHub: `main`→`attempt-2025`, `trans-v2`→`main` (default), description and topics set. Launched DOCS3, DDDMPBUILD.
- 12:38 DOCS3 merged: README "verify" note, LOC table (C 70,450 / Rust lib 46,126 / all Rust 133,681, cloc), methods × components table in VERIFICATION.md, branch names in current docs. 12:43 DDDMPBUILD merged: DDDMP-BUILD.md, CD-107 as a draft comment on cuddorg/dddmp#1; 3 new dddmp/cudd findings listed. No agents running.

## Lessons (verification)

- Independent rediscovery is strong evidence. The hook-list bug was found by both a stress fuzzer and an unanchored code audit, and the WINDOW_CONV bug by both bench
  workloads and an app-level differential run. Line-by-line audits against C pay off on rare paths that random tests seldom reach.
- Bigger, realistic workloads catch what small random lockstep sweeps miss (WINDOW_CONV debug pass: identical results, different
  table growth). Run hard-counter fingerprints on bench-scale workloads too.
- Kani/CBMC: pure kernels prove in seconds, division doesn't scale, and the full manager is the wall (Vec heap +
  field sensitivity). Prove an abstract model and refine to it; use exhaustive concrete testing for small n.
- Mutation study: forcing auto-reordering inside every API call is the cheapest strong test; it killed mutants no difftest
  reached and exposed 2 C defects. Run every suite rather than scaling up one.
- Label every call in a probe and use a watchdog that names the running op. Classify a hang by RSS: flat means a loop,
  growing means blowup. The manager's own early probe blamed an unlabelled infinite loop on 4 innocent functions.
- Sanitizers and differential testing barely overlap. Differential harnesses must guard against C UB, so they run clean
  over exactly the paths ASan would flag; sanitizers can't judge answers. Use both, and run probes without the guards.
- A C-ABI layer turns every existing C client into a differential harness. It found a silent stub (ZDD reorder no-op) that
  the Rust-side tests had not flagged, and it re-detected the zddShuffleHeap gap. That gap has now been detected 4 ways:
  nanotrav golden, spec, testobj, capi.
- Placeholders for unported cases must fail loudly (panic "not ported" or a dedicated error), not return a plausible
  error code. nanotrav found a `TODO(G4b)` path only because C17's golden output diverged at the ISOP test.
- Downstream stand-ins can shadow real library methods (a `&mut self` stand-in beats a `&self` method on `&mut DdManager`),
  so after a merge the stand-ins compile and keep running. Delete stand-ins as soon as the real function lands.
- Tests that copy C's fixed buffer limits (testdddmp's 80-char line) fail when paths are long (worktrees): an environment-dependent test.

- Fresh-seed re-runs by a separate agent pay off at once: the author's fixed seeds never
  produced a 33-char flag token. Make seeds overridable in every difftest.
- Tally of C defects found so far by C-vs-Rust differential testing (17:58): Mtr_ReadGroups buffer overflow;
  Harwell UB shift; cuddEssent two-literal-clause list overrun; CofMinterm OOB on constants; the
  addNonSimCompose heap overflow AND wrong results; several dddmp bugs (ADD store corrupts the constant table, binary-load
  ref leak, CNF double deref, files C can't reload). These came from porting faithfully plus lockstep comparison:
  the porter must explain every mismatch, which forces root-causing in C.
- The differential "oracle" (compiled C) is not the spec. The C binary and the C source disagree
  where there's UB, and a faithful port follows the source. A research data point: C-vs-Rust
  differential testing found a C memory-safety bug.

## Usage samples

| time | weekly % used | concurrent agents |
|------|---------------|-------------------|
| 16:48 | 5% | 4 |
| 16:50 | 6% | 4 (2 just finished) |
| 16:59 | 7% | 10 |
| 18:50 | 18% | 8 active. Average 6.5%/h since 16:48, projecting about 91%. On target. corefix2 merged (67fdc4f). verif is running CBMC (5.7 GB, timeout 20 min). |
| 19:10 | 19% | 7 active. About 6.5%/h, projecting about 90%. On target. spec2 done; g4a fixing; verif quiet for 64 min (CBMC). |
| 19:30 | 20% | 3%/h over the last 20 min (fewer agents); 5.6%/h average projects about 79%. ZDD follow-ups will raise it; re-check 20:10. |
| 19:50 | 21% | about 3%/h for the last 40 min; projecting about 72%. Added CAPI and DOCS agents. |
| 20:10 | 23% | 6%/h with CAPI and DOCS running; projecting about 82%. Fine; re-check 20:30. |
| 20:30 | 24% | 3%/h; projecting about 70%. Added SAN and ERGO. |
| 20:50 | 25% | about 3%/h recently, 5%/h on average; projecting 60–70%. Added REVIEW and STRESS. |
| 21:10 | 27% | 6%/h; projecting about 80%. The g4b follow-ups (nanotrav, xcpp, capi) will add more. Hold. |
| 21:30 | 28% | 3%/h recently, 4.9%/h average; projecting about 70%. Added PERF2 and GAPS. |
| 21:50 | 30% | 6%/h; projecting about 79%. 6 agents active. Plan a final synthesis agent around 01:00 if still under. |
| 22:10 | 32% | 6%/h; projecting about 79%. Added PANIC. |
| 03:17 | 51% | ~9%/h → ~75%. Added AUDITN, MUT2. |
| 05:56 | 64% | final for the week (reset at 06:00). |
| 05:37 | 63% | ~5%/h → ~64% at reset; wrap-up, merging is the bottleneck. |
| 05:16 | 62% | ~66%. Wrap-up. |
| 04:56 | 61% | ~67%. Wrap-up started; no new agents. |
| 04:36 | 59% | ~68%. Added AUDITB2, DOCS2, DEFECTS r2. |
| 04:16 | 57% | ~6%/h → ~68%. Added ANALYSIS, DEDUCT r3; USABLE r2, SYNTH update, SPEC4 resumed. |
| 03:56 | 55% | ~6%/h → ~67%. Added REVIEW2, PERF3. |
| 03:37 | 53% | ~6%/h → ~67%. Added AUDITC2, META, USABLE. |
| 02:17 | 43% | ~6%/h → ~65%. Added AUDITR, AUDIT5, SYNTH. |
| 01:57 | 41% | ~9%/h → ~77%. Added AUDIT2, AUDITZ. |
| 01:30 | 37% (user) | ~1.2%/h since 22:50; need ~11%/h to reach 85% by 06:00. Added COV, DEDUCT, DEFECTS; SPEC3 resumed. |
| 22:50 | 34% | ~3%/h; added APPDIFF, AUDIT. |
| 22:30 | 33% | about 4%/h; projecting about 72%. Added SPEC3. |
| 18:44 | 17% | about 9 (g6-fix, g4a-fix, nanotrav, mut, verifier2, spec2, perf, verif, g4b). About 5%/h → about 75%. |
| 18:30 | 16% | 7 (spec2, perf, xcpp, verif, g4b, integrator, core-fix). 6%/h → about 85%. |
| 18:10 | 14% | 5 active, so +3 launched (xcpp, g7tests, verif) → 8. |
| 17:50 | 13% | 6 active (spec, g1a-add, g2, g4a, g5, integrator) + perf launched. |
| 17:30 | 12% | 9 (g1a resumed for ADD functions). 9%/h over 17:10–17:30, projecting about 124% if sustained. Hold, no new agents. Phase B agents should finish within about 1 h. Spec told to checkpoint and narrow its scope. If still ≥ 8%/h at 17:47, ask nanotrav and spec to wrap up. |
| 17:27 | 11% | 8 (core and g1a done; g5 added). About 7%/h, projecting about 98%. |
| 17:10 | 9% | 10. Rate ≈ 11%/h, so the naive projection is about 150%. Don't add agents; re-check at 17:27. Phase B agents will finish and the rate should drop. Pause the lowest-priority agents (spec, nanotrav) if the rate stays above 8%/h. |

Per-package size from api_map (functions/LoC): P0-core 256/6.6k, G1 206/10k, G2 142/8.1k,
G3 77/3.2k, G4 140/7.8k, G5 105/7.7k, G6 111/6.6k, G7 177/12k, X-cpp 496/3.6k.
