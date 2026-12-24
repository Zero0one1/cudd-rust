# How the correctness of cudd-rs is established

This file brings together the verification evidence for `cudd-rs`, the safe-Rust port of CUDD 3.0
(upstream `cuddorg/cudd` 774ee84), as of 2026-12-14. It is a synthesis: every number is quoted from
a committed source and the source is named, so each claim can be checked. The main sources are:
- `PROGRESS.md`: the package rows, the Deviations, the Integration log (written by the independent
  integrator) and the Log;
- `MANAGER.md`: the events and lessons;
- the method reports: `spec/REPORT.md`, `verif/REPORT.md` (Kani), `verif/MUTATION_REPORT.md`,
  `verif-san/REPORT.md` (sanitizers) and `bench/RESULTS.md`;
- `review.md`, the review of the 2025 attempt (whose files are on branch `attempt-2025`);
- the git history of `trans-v2`, the branch now called `main` (renamed on 2026-12-14; this file keeps
  the name `trans-v2` in its records).

This file was first written at 02:30 and last synthesised at 05:30, while some branches were still
unmerged. Those sections were marked "pending". Since 06:33 every agent branch is merged into
`trans-v2` in 6 stacks, and nothing was held back (MANAGER 06:33, HANDOFF §1). The markers below now
give the final state and the trans-v2 merge commit. The final numbers come from the agents' reports,
journals and the PROGRESS Integration log, as cited.

Status of the inputs (final). Stack 6 ended at trans-v2 1f637f2; the later rename (package
`cudd-rs`) and fanalysis merges are 2ede209 and 2720c14. The last column gives the trans-v2 merge
commits and, for the late branches, the merged branch heads.

| Branch | Content | Final state |
|---|---|---|
| trans-v2-spec3, -defects, -spec4 | spec of reordering/manager/dddmp/I/O; `C_DEFECTS.md` round 1; corrected spec totals | merged (8190c57, 2a58e8f, 31f83d6) |
| trans-v2-audit, -audit2, -auditr | line-by-line audits: core, G1/G3, reordering | merged (80af1ed, edf68a8, e790a5f + e244f1a) |
| trans-v2-auditz, -audit5, -audit6, -audit7, -auditn, -auditc2 | audits: ZDD, G5 + dddmp, obj + capi, support libs, apps + test programs, second core audit | merged in stack 2 (4dfe390, 18f5bf6, 03f61a5, 6fa0f40, 8430176, e8c53c5) |
| trans-v2-stress, -cov, -g1b-assert | stress regimes; coverage and gap tests; C-assert guard | merged in stack 2 (07b1b00, 14154cb, b3d8217) |
| trans-v2-deduct | Verus proofs, rounds 1-3 | merged (86fd0e6, d7b7ef8) |
| trans-v2-synth | this synthesis | first pass merged (ff1661d); final pass 9ab6fd8 merged in stack 3 (25dd74e) |
| trans-v2-analysis, -meta, -perf3, -defects2, -sweep | `FAILURE_ANALYSIS.md` draft; metamorphic laws; re-measurement; C defects round 2 (`C_DEFECTS_R2.md`); salt sweep | merged in stack 3 (19c2512, 9377b2d, cf5f111, 81b1b7c, a938d5b; heads cb59012, 67d59bc, 7e88e39, 380503c, ed74744) |
| trans-v2-appdiff, -stress2 | application campaign; stress round 2 (two salt-specific gate failures diagnosed as C cache/ASLR and a dump-filter harness bug) | merged in stack 4 (c83596b, 92f1049; heads 1f2cf5c, 275c0eb) |
| trans-v2-meta2, -defects3, -docs2, -auditb2 | meta salt fix; defects2 test race fix; obj rustdoc; second audit of 9 BDD op files (0 port bugs) | merged in stack 5 (ab918c8, d6ea3e6, e9ebf06, b7172ad; heads 2e4857a, 2315f3b, 4c8ec17, 14bfeb0) |
| trans-v2-panic, -usable (as obj-contract, then objfix) | panic audit and fuzzers (7 + 2 core-fixes); usability study and obj API fixes | merged in stack 6 as trans-v2-objfix (8fcd772; head bc29d3e). objfix = obj-contract 9b4e25f (= 3f614f3 + panic 74c0ec6 + usable 7f76f71, reconciled by USABLE) plus a14e119, a fuzzer tag for a C-UB `add_compose` input (PROGRESS Integration log, stack 6) |
| trans-v2-mut2 | mutation round 2 | merged in stack 6 (9dafa9d; head 1968281) |

## Which methods ran on which components

"Verification" in this project covers testing, code audits and some formal proofs. This table shows which method was
applied to which part of the port. Each column links to its section in (b); the notes below the table give the volumes.

● run on this component, with a volume stated in its section · ◐ partial: only part of the component, or only
indirectly through other code · ○ run on the C reference library only (sanitizers) · blank: not run.
A number in a cell is explained in the notes for that column.

| Component | [Lockstep](#1-lockstep-differential-testing-against-libcudda) | [Spec](#5-the-executable-spec-c-and-rust) | [Oracle](#2-truth-table-oracles-and-invariants) | [Golden](#3-golden-outputs-of-the-c-programs) | [App](#10-application-level-differential-campaign--trans-v2-appdiff-merged-c83596b-stack-4) | [Fuzz](#15-panic-audit-and-fuzzers--trans-v2-panic-74c0ec6-merged-in-stack-6-as-part-of-objfix-8fcd772) | [Stress](#9-stress-regimes--trans-v2-stress-merged-07b1b00) | [Fault](#8-fault-injection) | [Mutation](#7-mutation-testing) | [Meta](#18-later-methods) | [Audit](#11-code-audits--all-merged-stack-1-and-stack-2) | [Kani](#13-kani-bounded-proofs) | [Verus](#14-deductive-verification--trans-v2-deduct-rounds-1-3-merged-86fd0e6-d7b7ef8) | [San](#6-sanitizers-on-the-c-side) |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| Core: manager, unique table, cache, GC, refs, ITE/And/Xor | ● | ● 16 | ● | ● | ◐ | ● | ● | ● | ● | ◐ | ● 2 | ◐ | ◐ | ○ |
| BDD operations (G1) | ● | ● 130 | ● | ● | ◐ | ● | ● | ● | ● | ● 52 | ● 2 | | | ○ |
| ADD (G3) | ● | ● 74 | ● | ● | ◐ | ◐ | ◐ | ● | ◐ | ● 24 | ● 1 | | | ○ |
| ZDD algebra (G4a) | ● | ● 34 | ● | ◐ | ◐ | ◐ | ◐ | ● | ◐ | ● 28 | ● 1 | | | ○ |
| Reordering, BDD and ZDD (G2, G4b) | ● | ● 80 | ● | ● | ◐ | ◐ | ● | ◐ | ● | ● 6 | ● 1+ | | | ○ |
| Approximation, subsetting, decomposition, export (G5) | ● | ● 35 | ● | ◐ | ◐ | ◐ | ◐ | | | ● 22 | ● 1 | | | ○ |
| dddmp (G6) | ● | ● 26 | ● | ● | ◐ | ● | | | | | ● 1 | | | ○ |
| st, mtr, epd, util, apa | ● | ◐ | | ● | | | | | ◐ | ◐ | ● 1+ | ◐ | ◐ | ○ |
| Object layer `cudd::obj` | | | ◐ | ● | | ● | | | | ● | ● 1 | | | ○ |
| C ABI `cudd-capi` | | | | ● | | | | | | | ● 1 | | | ● |
| nanotrav and the ported C test programs | | | | ● | ● | ◐ | | | | | ● 1 | | | ○ |

Notes by column:
- **Lockstep**: random operation sequences on C and Rust side by side, all identical to C; the volumes per package are
  in the table of §1 (for example core 540/540 integrator runs, G1a about 730k steps per integrator salt, G2 103,800
  reorderings, support 4.0M epd operations per salt). SWEEP re-ran the 31 C-comparison binaries at 75 fresh salts
  (2,940 runs, §18). The object layer, the C ABI and nanotrav have no lockstep generator (CLAIMS_REVIEW V2); they are
  compared with C through golden outputs, C programs and the app-level campaign.
- **Spec**: the number is the spec names of the category run on C and on Rust (spec/REPORT.md §3.1: `bdd` 79 +
  `bdd_util` 51, `add` 74, `zdd` 34, `approx` 35, `order` 80, `mgr` 16, `dddmp` 26). The `io` (16, dumps and printing)
  and `extra` (23, including mtrGroup, cuddRead, cuddHarwell and dddmp CNF) categories spread over several rows; the
  support libraries are covered only through the mtrGroup items. 432 names and 127,997 cases in all.
- **Oracle**: truth tables, value vectors and set families on small sizes (§2). For the object layer, ◐ means the
  Rust-only `cudd/tests/obj_*.rs` tests (reference counts, error contract, coverage gaps), not a full oracle suite.
- **Golden**: testcudd 319/319 lines (core, BDD, ADD, reordering), testextra 31/31, testdddmp 7/7, testmtr, testst,
  testobj 602/602, testmulti and nanotrav 13/13 (§3). ZDD and approximation are ◐ because only some nanotrav
  configurations (ZDD covers, decomposition) and parts of testobj (`testZdd`, `RemapUnderApprox`,
  `GenConjDecomp`) reach them. For the C ABI: 7 C programs and the
  upstream testextra, testmulti and testobj linked against `cudd-capi` (§4).
- **App**: 13,753 random nanotrav and testcudd runs on C and Rust (§10); ◐ means reached only through those runs (for
  dddmp, 469 store files were byte-compared).
- **Fuzz**: four seeded fuzzers, Rust only (they look for panics and broken invariants, not for differences from C):
  the C-style API, the object layer, mutated input files (dddmp, CNF, ADD matrix, Harwell) and BLIF (§15). ◐ means
  only a few of the component's functions are in the API fuzzer, or (nanotrav) only the BLIF reader.
- **Stress**: six regimes compared with C (§9). ◐ means only the component's lockstep runner under automatic
  reordering (ADD, approximation) or the ZDD regimes of round 2.
- **Fault**: allocation failure at every point of 63 operations, C and Rust in lockstep (2,385 + 186 cases); for
  reordering only "out of memory" for 15 methods, Rust only (§8).
- **Mutation**: round 1 placed 256 viable mutants in the core (85), BDD operations (85), reordering (50) and ADD apply
  (40); round 2 ran 243 of 250 new mutants, including some in ZDD files and `mtr/group.rs` (§7, §18). No mutants in the
  approximation, dddmp, obj, C-ABI or application code.
- **Meta**: the number is the law names of that family in `cudd/tests/meta_laws.rs` (for BDD: Boolean,
  quantification, cofactor and substitution laws); about 467k checks in all (§18). Every law runs through the object
  layer and also under forced GC and reordering, so the core is reached only indirectly (◐), as are the support
  libraries (5 counting laws compare with apa and epd).
- **Audit**: the number is the independent line-by-line passes (§11). Core: AUDIT and AUDITC2. BDD: AUDIT2 and AUDITB2
  (the second pass read 9 of the 13 BDD-op files). "1+" is one full pass plus part of another: reordering (AUDITR;
  AUDITZ for ZDD reordering; AUDITC2 for swap and shuffle) and the support libraries (AUDIT7; AUDITR for mtr).
- **Kani, Verus**: pure kernels only, never the manager (§13, §14): handle encoding, hashes, cache keys, the
  unique-table insertion, `VarToCanonical`, the ITE/And/Xor terminal cases and `Cudd_Prime` (core); Apa arithmetic
  and `util_qsort` (support).
- **San**: ○ is the C library built with ASan/UBSan and run under every C-side harness and `make check` (30/30). It
  judges C, not the port, whose library is safe Rust. ● for the C ABI is valgrind over the 8 C programs linked
  against `cudd-capi` (8/8 clean, §4).

Not in the table: coverage measurement (§12) and benchmark fingerprints (§17), which cover the library as a whole, and
the independent re-run of every package's gates with fresh seeds (§16), which applies to every row.

---

## (a) What is claimed, and what isn't

### The claim

`cudd-rs` is a **faithful port of CUDD 3.0**, written in safe Rust (`#![forbid(unsafe_code)]` in the
`cudd` crate). "Faithful" has a precise and testable meaning here (DESIGN.md §1, §3, §6):

1. **Same algorithm.** Each C function is translated from its body. The port keeps:
   - the C helper structure, the names, the terminal cases and the computed-table usage;
   - reference and dereference in the same places;
   - the `reordered` retry loops;
   - the `Cudd_Random` sequence, bit for bit, and the `util_qsort` tie order.
   One Rust module per C file; every function carries `#[doc(alias = "<C name>")]`.
2. **Same numbers.** For any sequence of API calls on which C has defined behaviour, the port must
   give the same results as C. "Same" covers:
   - functions, compared by truth table, ADD value vector or ZDD family;
   - `Cudd_DagSize` and the printed text;
   - every **hard counter**: unique-table keys, dead nodes, slots, minDead, GC count, peak live
     nodes, the variable order, and (since V-gaps) memory in use without the cache.
   If the algorithm is the same, the numbers must be the same. This is stronger than "computes the
   same Boolean function": it also pins down the DAG, the GC behaviour and the reordering decisions.
3. **Same text.** Printing functions produce C's text, so upstream golden outputs can be reused.

The same contract covers the support libraries (st, mtr, epd, util, cuddApa), dddmp, and the
application nanotrav. Every CUDD package is ported:
- coverage.py: P0-core 256/256, G4-zdd 140/140, G3 77/77, G6 111/111 (PROGRESS work-package rows);
- G4b, merged at 21:18, completed the set (MANAGER 21:00).

### What is *not* claimed

- **That CUDD is correct.** Where C is well defined but wrong, the port **keeps C's behaviour** and
  documents it as a "C defect kept" (manager decision, MANAGER 19:05). So "equal to C" does not mean
  "correct". Only the documentation-based spec (method 5) and the code audits look for shared bugs.
- **Identical address-dependent output.** C hashes heap addresses; the port hashes the
  pseudo-address `index << 4 | complement` (DESIGN §3, Deviations/P0-core). These can differ from C:
  - **soft counters**: cache hits, cache look-ups, cache resizing, and with them `Cudd_ReadMemoryInUse`
    and `Cudd_ReadCacheSlots`;
  - unique-table chain order;
  - `st` iteration order (DumpDot line order);
  - node names in dumps (arena index instead of address).
  C itself is not reproducible here: the same C run gives different cache hits under ASLR
  (appdiff journal, PROGRESS flakefix entry).
- **Matching C's undefined behaviour.** Where C has UB, crashes or corrupts its own accounting, the
  port does something defined and documents it (see "Deviations" below).
- **A proof.** The formal results cover pure kernels only (methods 13 and 14).
  Everything else is empirical.
- **That the object layer `cudd::obj` is a 1:1 port.** It follows cuddObj (C++) but returns
  `Result` and works around four C accounting bugs that the C-style layer keeps (X-ergo).

### Deviations, and why

PROGRESS.md "Deviations from C" lists every deviation per package. They fall into six classes:

| Class | Examples | Why |
|---|---|---|
| C has UB or crashes | `Cudd_bddIsVar(!x)` (misaligned read); cuddExact `subtables[-1]`; Harwell shift by -1; NonSimCompose heap overflow; `Mtr_ReadGroups` buffer overflow; dddmp `*rootsPtrPtr[i]` | No defined C behaviour to copy. The port picks the documented or the evidently intended result, or panics with an index error. The difftests skip these inputs on the C side. |
| C corrupts its own accounting | `cuddZddGetCofactors2` dead counts (C's own DebugCheck fails); addApply terminal-case failure under reordering (C segfaults, a faithful port returns wrong ADDs) | Treated like UB (MANAGER 20:00; g3fix). |
| No addresses in safe Rust | pseudo-addresses in hashes and cache tags; handle order replaces pointer order; arena indices printed for addresses | The soft counters above can differ; hard counters must not. |
| Safe-Rust types | hooks are `fn` pointers, callbacks closures; `FILE *` becomes `Read`/`Write`; out-parameters become tuples; user-defined `DD_AOP` operators unsupported; allocation failure aborts, so C's `malloc == NULL` paths are reachable only through the arena cap or test-only fault hooks | Recorded per package. |
| Performance layout (PERF) | at most 2^28 nodes (`index << 4` in a `u32`); 16-byte cache entries | Reaching the cap takes C's failed-allocation path. C has no such cap. |
| Object layer only | dddmp store/load and `Zdd::leq` work around C defects | The faithful C-style layer is unchanged. |

---

## (b) The verification methods

The table summarises the methods; the subsections give the numbers, the strengths and the blind
spots. Every C-library package (core, support, G1-G6) passed methods 1 and 2, and 3 where a ported C
test program exists, before merging. The object layer, nanotrav and the C ABI were gated by golden
outputs and C-program diffs. An integrator agent re-ran those gates with fresh seeds; method 16
describes how.

| # | Method | Finds | Cannot find |
|---|---|---|---|
| 1 | Lockstep differential testing vs libcudd.a | any divergence in results, DAG sizes, hard counters, text | bugs C and the port share; paths where C has UB (skipped); what the generator never produces |
| 2 | Truth-table oracles and invariants | wrong functions, non-canonical DAGs, broken unique table or ref counts | wrong heuristic decisions (reordering), counter drift |
| 3 | Golden outputs of the C programs | end-to-end divergence on real programs and circuits | what those programs don't exercise |
| 4 | C-ABI drop-in running C programs | divergences visible to C clients; silent stubs | programs that read cuddInt.h internals |
| 5 | Executable spec from the docs (C and Rust) | bugs shared by C and the port; doc mismatches | memory errors; undocumented behaviour |
| 6 | Sanitizers on C | latent C memory errors | wrong answers; anything in Rust |
| 7 | Mutation testing | the blind spots of methods 1-3 | (it measures, it doesn't verify) |
| 8 | Fault injection | error paths under allocation failure | failures outside the injected points |
| 9 | Stress regimes | autodyn inside operations, memory pressure, timeouts, hooks, threads, large sizes | |
| 10 | App-level differential campaign | divergences on random circuits and option sets | |
| 11 | Line-by-line code audits | rare paths that random tests seldom reach | |
| 12 | Coverage | code that no test runs | |
| 13 | Kani bounded proofs | all-input properties of pure kernels | anything at manager level (intractable) |
| 14 | Deductive verification (Verus) | unbounded proofs of pure kernels | |
| 15 | Panic audit and fuzzers | reachable panics on hostile input | |
| 16 | Independent integration with fresh seeds | the author's blind spots, flaky or weakened harnesses | |
| 17 | Benchmark fingerprints | counter divergence at bench scale | |

### 1. Lockstep differential testing against libcudd.a

**What.** The `difftest` crate runs random operation sequences on C (FFI to the reference
`libcudd.a`, whose own `make check` passes) and on the port, step by step. After each step it
compares:
- the results: NULL-ness, then truth tables, ADD value vectors or ZDD families;
- `Cudd_DagSize` and the printed text;
- all hard counters.

`Cudd_DebugCheck` runs on both sides at intervals. Each package added its operations to the
generator (`ops_<wp>.rs`) and its own suites: `lockstep*`, `reorder_g2`, `reorder_g4b`, `zdd_g4a`,
`dddmp_g6`, `readers_g3` and others. Seeds can be overridden with `CUDD_DIFFTEST_SALT` and
`CUDD_DIFFTEST_SCALE`.

**Scale.** All of these are identical to C (PROGRESS Log and Integration log):

| Package | What was compared |
|---|---|
| core | integrator's fresh seeds 7000-7539: 540/540 runs, up to about 22,000 GCs per seed; plus thousands of seeds by the author |
| support | per salt: 114,000 st iteration-order comparisons, 450,000 mtr tree comparisons, 4.0M epd ops, 600,000 apa cases |
| G1a | about 760k steps by the author; about 730k steps per integrator salt |
| G1b | about 42k ops by the author; about 210k G1b ops per integrator salt |
| G2 | 103,800 reorderings, 86,438 order changes and 2.15M function checks, all 21 methods |
| G3 | 2.11M node results in the integrator's run |
| G4a | 900k steps per salt, several salts |
| G4b | 258,320 reorder ops (99,528 + 158,792) and 5.98M ZDD comparisons (2,082,198 + 3,900,758) by the author (MANAGER 21:00: about 258k ops, 6M comparisons); the integrator's own run: about 179k reorder ops, 2.9M ZDD comparisons |
| G5 | about 1.1M steps |
| G6 | about 8,000 byte-identical dddmp files per salt |

**Hard and soft counters.** Results, DagSize and text are always strict. The hard counters are
strict until the cache statistics first diverge, in the harnesses that use a soft rule (below). Cache
statistics are soft, because they depend on addresses (Deviations/P0-core). That created a
recurring problem. When the C and Rust caches hit differently, a cache-sensitive operation
recomputes on one side, creates intermediate nodes, and the keys and dead counts drift, although
nothing is wrong. The project's answer evolved in four steps:

1. **G3.** Even seeds leave out the 8 cache-sensitive operations and compare every counter exactly.
   Odd seeds include them and tolerate keys/dead drift only.
2. **G4a, after an integrator hold.** Drift is tolerated only once the cache statistics differ,
   live counts are equal and both DebugChecks pass.
3. **flakefix: the shared `check_counters_soft`.** Its first live measure, `keys - dead`, was
   rejected by the integrator: it depends on GC timing. It became `Cudd_CheckZeroRef` plus size and
   order (PROGRESS flakefix entries).
4. **COMMON.md rule since 22:30.** New harnesses use this shared rule (`ops_g1b`, `ops_g5`,
   `minus_termination_g3`). The core, g1a (BDD), g2, g4b and g6 suites compare every counter
   strictly. G3's odd seeds, g1a's ADD-restrict mode and g4a kept their earlier `keys - dead` live
   measure until SWEEP's 39c1d4e (merged in a938d5b) moved them to the same rule: g3 and g1a call
   `check_counters_soft` (`ops_g3.rs:1070`, `ops_g1a.rs:1383`), and g4a applies it inline with
   `Cudd_CheckZeroRef` (`ops_g4a.rs:1350`). SWEEP's round 3 re-ran them at 75 salts
   (`verif-sweep/REPORT.md`; §18 below).

The rule is validated by injecting leaks, which it still catches:
- flakefix: a missing deref in `cuddCProjectionRecur`, caught in 3 of 5 tests;
- g1b-flake: an extra `cuddRef`, caught in 3 of 6;
- gaps: a `cuddBddAndRecur` leak, caught by `fault_injection`.

**C functions whose result itself depends on the cache.** For four functions, C's *answer*
depends on cache contents:
- `Cudd_addNonSimCompose` (a shared cache key);
- `Cudd_MinHammingDist` (a memo keyed by node only);
- the clipping functions;
- `Cudd_bddClosestCube`.

The harnesses don't loosen the comparison for these. Instead:
- for NonSimCompose and MinHammingDist they run a **model of the C recursion**, which decides
  whether a call's result is cache-independent. Those calls are then compared exactly (g1a-flake,
  g1b-flake);
- the clipping functions and ClosestCube are checked semantically on both sides.

About 27% of NonSim calls are cache-dependent. For those, Rust is checked only for NULL status and
DebugCheck (PROGRESS g1a-flake entry).

**Strengths.**
- It is an oracle the porting agent cannot argue with, and it is sensitive to the DAG, not only
  the function.
- For heuristics it is the only strong oracle. Reordering mutants were killed 88% by difftest and
  46% by oracle, because every variable order preserves the functions (MUTATION_REPORT §3).
- It forces every mismatch to be root-caused. That is how most C defects were found (MANAGER
  Lessons, 17:58 tally).

**Blind spots.**
- **Shared bugs, by design.** A C defect that the port reproduces is invisible to it.
- **UB inputs are skipped.** The harnesses filter exactly the inputs on which C has UB: over-long
  mtr tokens, a population smaller than the variable count, degenerate windows, the essent
  sentinel. So the C side is never run on the paths that ASan would flag (verif-san/REPORT.md).
- **Generator reach.**
  - The core lockstep never reorders. Before the mutation study, only `bddAnd`, `ite` and `xor` ran
    with a reordering inside the call (MUTATION_REPORT §3, `drop_reordered_retry` 19%).
  - Small random sweeps missed a table-growth difference that bench-scale workloads showed (the
    WINDOW_CONV bug, P-12 in table (c)).
  - Skipping a cache insert is invisible, because cache counters are soft
    (`skip_cache_insert` 0% before the cache-contract tests).
- **Soft-rule windows.** After a cache divergence, none of the counters (keys, dead, slots, minDead,
  GC count, peak, memory) is compared any more. Only CheckZeroRef, the variable count and the
  order are (since sweep's a938d5b also in the g3, g1a ADD-restrict and g4a harnesses).

### 2. Truth-table oracles and invariants

**What.** `cudd/tests/oracle_*.rs`, one or more per package, compares each function with its
mathematical specification on all assignments for small n:
- truth tables, ADD value vectors, ZDD families against `BTreeSet` set families;
- canonicity (equal functions must have equal handles);
- `assert_invariants` (`Cudd_DebugCheck`, `Cudd_CheckKeys`, zero references) after every test.

Notable cases:
- G1a: all 65,536 pairs of 3-variable functions in 3 orders, for constrain, restrict, LICompaction,
  NPAnd, squeeze, andAbstract and xorExistAbstract (PROGRESS Log, G1a);
- G2: exact reordering against the brute-force optimum over all 720 orders;
- G4b: all 120 orders of 5 variables;
- G4a: ISOP bounds and irredundancy;
- the integrator's own adversarial canonicity test on the core: 625,205 handle-equality checks;
- G5: approximations checked as subsets or supersets (3,941 results).

**Strengths.** It is independent of C, so it catches shared bugs in the functions it specifies.
It is cheap: the mutation study's oracle layer averaged 10.5 s per run. Safe Rust with overflow
checks turns many structural bugs into immediate panics: 42 of the oracle's 142 mutant kills were
library panics (MUTATION_REPORT §3).

**Blind spots.**
- It checks *what* is computed, not *how*. Reordering decisions, cache use and counters are
  invisible to it: the reordering oracle killed 46% of mutants, against 88% for difftest.
- Its scope is limited to small n.
- The oracles were written by the porting agents, so they can share the porter's misreading of a
  spec. The executable spec (method 5) was written independently of the port.
- Overall mutation kill rate of this layer: 55%.

### 3. Golden outputs of the C programs

**What.** The upstream test programs were ported faithfully and run the way the upstream scripts
run them: the same `sed` filter, then `diff -b`. Each runner is checked on the C binary first.

| Program | Result | Source |
|---|---|---|
| testcudd | 319/319 lines of `r7x8.1.out`. Identical to C for every reordering method (`-a 0,2..17`), autodyn and 25 option sets | PROGRESS "Golden tests" |
| testextra | 31/31 | PROGRESS "Golden tests" |
| testdddmp | 7/7 scripts; 22 written files byte-identical to C | PROGRESS G6 |
| testmtr, testst | equal to `mtr/test.out`; testst 5/5 | PROGRESS P0-support |
| testobj | 602/602 filtered lines (C++ cuddObj test through `cudd::obj`) | PROGRESS xcpp2, g4b |
| testmulti | equals `multi.out` | PROGRESS X-cpp |
| nanotrav | 13/13 golden configurations | PROGRESS nanotrav |

The nanotrav configurations cover dfs order with autodyn sifting, annealing, window4, genetic,
cogroup, linear, Bellman shortest paths, ZDD covers and decomposition. Beyond the filter, the full
`-p 1` output equals C's except for times, process statistics and the documented soft counters. All
hard counters match on all 13 circuits.

**Strengths.**
- Real programs and circuits, end to end, over the whole stack.
- They found what package gates missed:
  - the `TODO(G4b)` placeholder (nanotrav, testobj);
  - a timeout-handler bug (testextra port);
  - a 4-name array passed to a 14-variable dump (testobj through the C ABI).

**Blind spots.**
- Narrow. In the mutation study the golden layer killed 20% of mutants and none exclusively; at the
  time the study ran, it consisted only of the testcudd ADD parts and two small tests
  (MUTATION_REPORT §2).
- Upstream's own filters can hide everything: test_obj's sed filter is invalid, so upstream's
  testobj check always passed (Deviations/X-cpp).

### 4. The C-ABI drop-in (`cudd-capi`)

**What.** A cdylib and staticlib export all 468 `cudd.h` functions over the port: 375 generated,
93 hand-written, 0 stubs. Among the library crates, `unsafe` is confined to this one (the
C-linking test, bench and Kani crates also use `unsafe` for FFI). Identical output does not show
that the FFI code is memory-safe. The same C source is linked once
against libcudd and once against the shim, and the outputs are diffed (`capi/ctests/run_diff.sh`).
All seven programs are identical: t_add (1,033 lines), t_bdd (281), t_extra (49), t_misc (414),
t_reorder (90, all 20 methods), t_zdd (88) and t_zddreord (100). Upstream testextra, testmulti and
the full testobj (603 lines) are identical to C (`run_upstream.sh`, PROGRESS capi2).

**Strengths.** Every existing C client becomes a differential harness. It found:
- a **silent ZDD reordering no-op**: a core stub returned 1, so `Cudd_zddReduceHeap` reported
  success without reordering. The Rust-side tests had not flagged it.
- 4 bugs in its own shim layer.

**AUDIT6 (merged in 03f61a5).** An identical output did not mean the FFI code was correct.
AUDIT6 reviewed every capi `unsafe` block and ran the C programs under valgrind:
- `Cudd_addRead`/`Cudd_bddRead`/`Cudd_addHarwell` reallocated the variable arrays with the 4-byte
  handle size instead of the 8-byte pointer size, so every matrix read overflowed the heap;
- `run_diff.sh` could not see this, because the outputs stayed identical; valgrind reported 22 errors;
- the fix is 237267a, and the new `capi/ctests/run_valgrind.sh` passes 8/8 clean (MANAGER 03:35);
- 3 smaller shim bugs were fixed in 7bda356 (P-27).

**Blind spots.**
- Programs that read `cuddInt.h` internals (testcudd, nanotrav) cannot use it, because the
  `DdNode *` values are fake pointers.
- User-defined apply operators are unsupported.

### 5. The executable spec (C and Rust)

**What.** The crate `spec` formalises the CUDD documentation with no CUDD dependency:
- one item per operation, as a function where the docs determine the result and as a relation
  where they only constrain it;
- 320 items quoting C doc comments, covering 330 `Cudd_*`/`Dddmp_*` names (spec/REPORT.md §2);
- `AMBIGUITIES.md` with 170 entries, 27 of them at least partly open.

`spec-vs-c` runs the same checks on C and on the port. Results (spec/REPORT.md §3):
- the default run over all ten categories covers 432 distinct names and 127,997 cases; C fails 58
  names and Rust 55. The category rows sum to 434 names because `bdd_and_limit` and `zdd_dag_size` are
  each listed in two categories. These are the corrected totals of spec/REPORT.md §3.1, on
  trans-v2-spec4 9edf869 (merged in 31f83d6). An earlier total of 433 / Rust 56 was a counting error:
  names containing spaces were dropped, and the Rust figure was a stale sum;
- the C and Rust failing sets differ only in documented items: `cof_minterm`, `zdd_divide` and
  `zdd_divide_f` fail only in C (C bugs the port fixes);
- the `tests/rust_port.rs` gate fails if the sets ever diverge.

**Strengths.**
- It is the only method that sees **bugs shared by C and the port**. About 24 C-vs-doc violations
  were found in the first pass (MANAGER 18:55), e.g. the RoundOff, MatrixMultiply and EqualSupNorm
  cache keys missing an argument, and `Inequality` with N=0.
- It found a port bug the difftest could not see in principle: `Cudd_bddIsVar(!x)`. C returns 0
  only through UB, so the difftest had no defined C behaviour to compare against.
- Reading output back, instead of comparing it with C, found the DumpBlif name collision (spec3).

**Blind spots.**
- Memory errors, and behaviour the docs don't describe. The spec does not cover printing formats,
  reordering quality or statistics; spec3 covers part of this.
- Its judgements rest on the reading of ambiguous docs (27 entries still at least partly open).

### 6. Sanitizers on the C side

**What.** C CUDD was built with `-fsanitize=address,undefined`, and every C-side harness was linked
against it (verif-san/REPORT.md). The results:
- upstream `make check` passes 30/30 with **no memory errors**;
- the harnesses and the unguarded probes (`known-defects.c`) together produced 50 deduplicated
  sanitizer signatures, from 22 distinct C defects;
- every other defect flagged under the harnesses was already known;
- 2 were new: the UB shifts behind Inequality with N=0, and an `st_strhash` INT_MIN negative bin
  index, a latent heap overflow. The latter is now hardened in the port (e6a6db0).

**Strengths.** It turns "the port diverges here" into "here is the C memory bug", and it finds
latent corruption with no visible effect at these sizes.

**Blind spots.**
- It judges no answers.
- It sees nothing in bugs that stay in bounds.
- It barely overlaps with differential testing: 9 known defects show up only in unguarded probes
  (`known-defects.c`), because the differential harnesses skip exactly those inputs.

### 7. Mutation testing

**What.** 260 first-order source mutants (6,101 candidates, seed 20261213) were placed in the core,
the BDD operations, reordering and ADD apply; 256 of them are viable. Each viable mutant was run
against each layer separately (verif/MUTATION_REPORT.md):

| Configuration | Killed |
|---|---|
| suite as configured (each module's own difftest) | 171/256 (67%) |
| every difftest suite on every mutant | 178/256 (70%) |
| with 5 new targeted tests | 206/256 (80%) |
| after V-gaps (`verif/harness/rerun.py`) | 237/255 placeable; the 18 survivors are all equivalent (PROGRESS V-gaps row) |

By layer: oracle 55%, difftest (the module's own suite) 61%, golden 20%. By operator:
- `drop_ref` 100%, `swap_te` 94%;
- `drop_reordered_retry` 19% before the new tests;
- `skip_cache_insert` 0% before the cache-contract tests;
- `not_for_regular` 22%: mostly equivalent in Rust, because the accessors mask the complement bit.

**What it changed.** It measured where the suite is blind and produced the fixes:
- forced-autodyn retry tests (`oracle_mutation_gaps.rs`);
- cache-contract tests and fault injection (V-gaps);
- 3 C defects, among them `addApply(Minus)` under in-call reordering: C segfaults, and the
  faithful port returned wrong values (fixed by g3fix, P-09).

Two findings matter for method design:
- running *every* suite killed 7 more mutants;
- scaling one suite ×5 killed only 2 more (MUTATION_REPORT §3).

**Limits.**
- The modules covered were those on trans-v2 at 406de0d: no ZDD, dddmp or approximation mutants.
- It is a sample.
- Kill rates in Rust under-state how dangerous some slips would be in C (`not_for_regular`).

### 8. Fault injection

**What.** `difftest/tests/fault_injection.rs` (V-gaps) makes allocation fail at every point of 63
operations (60 until 2026-12-23), with C and Rust in lockstep:
- 2,385 out-of-nodes cases and 186 max-memory cases, with C == Rust on outcome, error code,
  counters, CheckZeroRef, DebugCheck and CheckKeys (PROGRESS V-gaps row and Log);
- reordering out of memory for 15 methods (Rust only, because C fails only when `malloc` does).

The hooks are test-only, behind the `fault-injection` feature, which is off in normal builds
(checked with `cargo tree` by the integrator). The method found 6 C defects (Deviations "V-gaps: C
defects kept"). It also killed a leak mutant that every other difftest suite missed (Integration log,
gaps).

**Blind spots.** Only allocation failures at the injected points. Timeouts and termination are
covered by `minus_termination_g3` and the stress suite.

### 9. Stress regimes — trans-v2-stress (merged 07b1b00)

Six regimes were compared C against Rust (stress journal; MANAGER 01:58):
- memory pressure;
- autodyn inside operations (19 methods × 20 salts);
- timeouts;
- large problems: 20 runs, n = 20-81, up to 5.4M peak nodes; results and counters equal to C; Rust
  faster on 16 of 20 with 20-50% less RSS;
- hooks and veto;
- threads.

Round 2 added ZDD regimes: about 1,000 ZDD reorderings inside operations at scale 10, with no
divergence. It found 1 port bug (P-13, the hook-list walk) and 13 C defects. The integrator held
the branch once: an oracle bug in `stress_timeout` at salt 84001, where C and Rust agree. STRESS
fixed it and resubmitted at 874aba1 (MANAGER 03:10, 03:30). The C side cannot be
reproduced under autodyn because of ASLR, so mismatches are classified by re-running C.

### 10. Application-level differential campaign — trans-v2-appdiff (merged c83596b, stack 4)

Random BLIF circuits and mutations of the 13 circuits run under random nanotrav option sets, plus
testcudd on random `.mat` files, on C and Rust. Each mismatch is minimised and classified (appdiff
journal). Its first finding was a rediscovery of the WINDOW_CONV bug (P-12), independent of PERF2
(its 8af86f0 duplicates 5b9fde0; MANAGER 02:00). It also showed that C itself is nondeterministic
under ASLR: over 6 runs of the same C880 job, peak live nodes were 9673 or 9674.

**Final results** (campaign done 05:25; head 1f2cf5c merged in c83596b; PROGRESS row "V-appdiff",
appdiff journal 05:25, MANAGER 05:30):
- **13,753 cases**: nanotrav 7,754 (seed 1 4,000; seed 2 3,754, stopped at the harness's 2 h
  limit) and testcudd 5,999 (seed 1 3,000; seed 2 2,999). dddmp store files were byte-compared in
  469 cases (MANAGER 05:30).
- 11,856 pass outright. After the recheck (C re-run up to 40 times under ASLR, known-defect re-runs,
  a 2^20 cache) **0 mismatches are open**:
  - C bugs: 639 C crashes where Rust fails cleanly or finishes (1 of them a C SIGXCPU), 54
    `-sign` CofMinterm out-of-bounds reads, 13 genetic-roulette over-reads, 1 with both, 22 cofest
    NULL errorVar, 2 uninitialised inames;
  - C nondeterminism or address artefacts: 360 c_nondet, 424 pass only on a C re-run, 10 cache
    artefacts, 3 c_unstable, 3 classified by hand (nanotrav-1-1049, nanotrav-2-2245,
    testcudd-1-2515);
  - 358 hit a resource limit (on both sides, except 10 where C crashed first and 1 C-only file-size
    limit caused by C's 64-bit addresses in the output);
  - the categories above sum to 13,745; the PROGRESS row does not name the other 8. The recheck
    turned exactly 8 earlier mismatches into passes (6 nanotrav seed 1, 5 of them fixed by 4106efc;
    2 testcudd seed 1; appdiff journal 04:12), so they are presumably those.
- **2 port bugs:**
  - #1 is the WINDOW_CONV rediscovery (P-12);
  - #2 is new (P-31): dot and DDcal dumps printed `(null)` for a NULL name, where C prints the
    index. The fix is 4106efc.
- C-side findings:
  - a wrong `Cudd_bddClosestCube` result that depends on addresses (case 3414; valgrind finds no
    memory error; root cause not found);
  - `Bnet_bddDump` leaves non-input names uninitialised;
  - the genetic roulette over-read (CD-074) changes C's outcomes from run to run.

Campaign 2 (seed 2) found no new port bug. Its 5 nanotrav mismatches were 2 uninitialised inames in
C (1603, 2054), 2 C nondeterminism (2934, 3285) and 2245, a node count that depends on addresses in
C; its 5 testcudd mismatches all passed on a C re-run (appdiff journal 04:12 and 05:25).

### 11. Code audits — all merged (stack 1 and stack 2)

Line-by-line, side-by-side reading of the C source and the port, with a test for each suspected
divergence. The auditors form their own judgement first and read PROGRESS.md only afterwards.

**AUDIT** (core, done; 178k tokens) audited about 177 functions (MANAGER 02:00):
- it found the hook-list bug independently of STRESS (b7bfb69 against e56faad);
- 9 newly documented divergences;
- rare-path tests: max_live 203/203, max_memory 189/189, termination inside reordering 120/120
  (audit journal).

**AUDITZ** (ZDD) found the hook bug a third time (4baf3f1). It also found that
`addMultiplicityGroups` overflows a C heap buffer where the port panicked (e03fea3; auditz journal).

AUDITZ round 2 (9a82abc) added 7 ZDD-reordering lockstep scenarios: nested, fixed and partial
trees; RANDOM*; symmetry groups 2-4 and CONV; early stops; multiplicity realignment. It found no port
bug and 1 new C defect, stale group lows after `cuddBddAlignToZdd` (C_DEFECTS addendum CD-130).

The later audits (all merged by 05:30; numbers from their journals and MANAGER 02:50-03:48):

| Audit | Scope | Port bugs | C defects (addendum IDs) |
|---|---|---|---|
| AUDIT2 (e0c533a) | about 200 G1/G3 functions; all 140 cache tags match C | 1 new (P-19), 1 rediscovered (P-17) | 2 leaks (CD-144, CD-145) |
| AUDITR (c857c58) | 144 reordering and mtr functions | 3 (P-20 to P-22) | one-level-range hangs, GENETIC > 120 vars, Exact int overflow, SetTree use after free (CD-132 to CD-134; refines CD-073/074) |
| AUDIT5 (95bdf0f) | 93 G5 functions and about 75 dddmp functions | 0 | CD-044 reachable, CD-089 reproduced; CD-122 to CD-124 |
| AUDIT6 (aa9d2d5) | 244 obj members against cuddObj.cc; every capi `unsafe` block | capi heap overflow (P-26), shim state (P-27), obj ref leaks (P-28) | CD-125, CD-126 |
| AUDIT7 (a5adbe8) | st, mtr, epd, util, cuddUtil, Apa, Read, Harwell, LevelQ, Init, Export | 4, of which 1 duplicates AUDITR's (P-22 to P-25) | CD-127 to CD-129 |
| AUDITN (7a86709) | nanotrav and the ported C test programs, about 150 C-vs-Rust runs | 8 I/O-parsing divergences in apps and test programs (P-29) | CD-137 to CD-143 |

Details:
- **AUDITR** also triaged the C assertion at salt 85002. It came from the harness: it called
  `Cudd_ReadLinear` (cuddLinear.c:156) where C never builds the linear matrix. Valgrind then showed
  that the reference build's `ddWindowConv2(low, low)` writes into a `malloc(0)` block
  (cuddWindow.c:252/258), which crashed later C calls at salts 31337 and 4096. The test now runs
  only the Rust side there.
- **AUDIT5** added a G5 sweep under automatic sifting, so the `reordered` retry loops run (about 250
  C reorderings per 40 seeds), and 14 byte-for-byte dddmp lockstep tests.
- AUDIT5, AUDIT7 and AUDITN found no bug in the core algorithms.

**AUDITC2** (trans-v2-auditc2, c144291; done 04:10) was a second core audit. It was deliberately
unanchored: the auditor read no PROGRESS, C_DEFECTS or other journals until its own review was done.
- **Scope:** cuddTable, cuddRef, cuddCache, cuddBddIte, the swap/shuffle parts of cuddReorder, and
  variable creation.
- **Tests:** 8 lockstep scenarios in `audit_core_c2.rs`:
  - every one of the 10,648 ITE triples over 22 handles;
  - strict rehash/resize with an equal free list;
  - GC inside recursions;
  - sifting after deaths;
  - auto-sifting inside recursions;
  - constant-table GC;
  - insert/destroy subtables.

  All pass at salts 4711, 90210, 31337 and 271828.
- **Port bugs: 0.**
- **Rediscovered independently:**
  - CD-087, with a second trigger: a pre-GC hook that returns 0. C's result was also
    address-dependent here (472 vs 496 keys in two runs);
  - CD-003 (keys counted before the allocation);
  - the rollback of the subtable insert/resize;
  - AUDIT's debug-build overflow on corrupted dead counts.
- **Missed:** the hook-list walk (P-13). The auditor read the cloned list and did not flag it,
  although four other agents found it. This is a data point for the rediscovery lesson in (g).

**AUDITB2** (trans-v2-auditb2, 14bfeb0, merged in b7172ad, stack 5; MANAGER 05:31, 05:57) was an
unanchored second audit of 9 BDD op files (abs, andabs, compose, cof, gencof, sat, literal, clip,
essent). **0 port bugs.** Its lockstep test `auditb2_ops` runs BDD ops under autodyn at 60 seeds and
all ops without autodyn at 30 seeds; ADD under autodyn stays ignored, because C's own reorder count
in addVectorCompose varies with addresses (28-388 across C runs; Rust's 128 lies in that range).
Against AUDIT2 it rediscovered the ConstrainDecomp leak, the clipping cache dependence and the cache
tags, and missed the n<0 fix and the Decreasing NULL caching (P-17, P-19).

### 12. Coverage — trans-v2-cov (merged 14154cb)

The baseline was measured with llvm source-based coverage over all suites (cov journal, 01:55):
- `cudd/src` lines 85.96% (31,170/36,260), regions 85.39%, functions 74.53%;
- the obj layer had 50.4% line coverage, so 24 obj tests were added.

Gap tests found 2 new C defects:
- `Cudd_zddReduceHeap(SYMM_SIFT_CONV)` under a ZDD group tree can loop forever; the port is faithful
  and hangs too;
- `bddFixTree` moves the root out of range.

They also found `Cudd_Reserve(INT_MAX)` signed-overflow UB in C, where the port is correct.

Round 1 results (MANAGER 03:00):
- line coverage 85.96% → 90.38%;
- public functions never run: 518 → 19;
- (b)-class untested lines: 2,205 → 649;
- no port bugs.

Round 2 (3fa45be) applied the manager's decisions in 4 core-fixes:
- `311f39d`: ZDD sifting loops stop where C provably never returns. This breaks the CD-085 hang only
  in part; a residual hang class is shared with C;
- `be22dd4`: `Cudd_PrintGroupedOrder` is defined for groups past the last level, where C reads out
  of bounds (CD-131);
- `2e2f565`: the `ddPermuteWindow3/4` debug assertions were dropped; they fail in a DD_DEBUG C
  build too (CD-136);
- `beedbe5`: `Cudd_EpdCountMinterm` handles an ADD with a background leaf. C aborts in
  `EpdMultiply` (epd.c:172); the port gives exact counts (CD-135).

### 13. Kani bounded proofs

**Proven for all inputs** (verif/REPORT.md): 12 Rust-only harnesses:
- handle algebra and the `index << 4` encoding;
- unique-table and cache hashes stay in bounds for every shift;
- the rehash split law;
- cache-key injectivity and distinct tags.

**C ≡ Rust** (CBMC on the real C sources through `-Z c-ffi`), for all inputs within the stated
bounds: 10 harnesses:
- `ddHash`, both cache slot functions;
- `Cudd_Prime` for p < 2^8;
- Apa add, subtract, compare, shift and power-of-two on 2-digit numbers.

**Not reached.** Division equivalence timed out. The manager is intractable: a concrete `Cudd_Init`
costs 213 s and 3.7 GB, and one symbolic `cuddUniqueInter` step exceeds 8 GiB. So unique-table
canonicity, ITE correctness and GC safety (harnesses written) are **not** proven.

**Findings.** 2 C defects from the Kani work (the `Cudd_Prime` wrap, found by code review while
writing the harness; inexact `Cudd_ApaIntDivision`, a Kani counterexample), no port defect.

### 14. Deductive verification — trans-v2-deduct (rounds 1-3 merged: 86fd0e6, d7b7ef8)

Verus proofs on annotated copies of port functions. `check_sync.py` token-compares each copy with
the port after erasing the annotations, and detects 2,593/2,593 self-test mutations (deduct
journal, 01:58). Proved: Apa add (including the in-place variants), short division, shift and
power-of-two; and the unique-table insertion point of `cuddUniqueInter`:
- termination;
- adjacency in the chain;
- sortedness is preserved;
- canonicity of the lookup in a sorted chain.

Round 1 ended at 183 verification conditions with 0 errors, over 63 token-for-token copies
(MANAGER 03:00). f64-based code (`ApaIntDivision`) is out of reach for Verus. Its exactness was
shown on paper plus 6M tests: exact if and only if the divisor is at most 2^21. This is the first
unbounded result about the unique table, but it covers a copy of one function, not the manager.

**Round 2** (`verif-deduct/REPORT.md` on trans-v2-deduct aef702a; MANAGER 03:47):
- 261 verification conditions, 0 errors; `check_sync` covers 91 items, and 3,931/3,931 mutations
  are caught;
- `util_qsort`: proved to return a sorted permutation, to terminate and to stay in bounds, for all
  inputs. That ties are ordered as in C was tested on 49.5k inputs, not proved;
- cache keys: proved injective across the 3-, 2- and 1-operand keys; the slot range and the resize
  were proved too. The arity discipline is checked by a script (`check_arity.py`), not proved;
- `Cudd_Prime`: proved correct for p <= 4294836197. It returns 1 for p > 4294967279, as C does,
  where C gets there through UB (refines CD-011);
- the st table is checked **only within bounds**: 204.8M exhaustive replays plus random runs. Verus
  cannot copy it (Cell, Rc dyn, f64), and Kani ran out of memory;
- no port bug.

**Round 3** (`verif-deduct/REPORT.md` "Round 3", trans-v2-deduct 5d8243c; SYNTH_UPDATE):
- 287 verification conditions;
- proved, on token-identical copies: the `VarToCanonical` normalisation (semantics and regularity)
  and the terminal cases of ITE, And and Xor;
- the regularity of then-edges is proved at the model level only;
- the uniqueness half of canonicity is **not** proved.

### 15. Panic audit and fuzzers — trans-v2-panic (74c0ec6; merged in stack 6 as part of objfix, 8fcd772)

**Inventory** of the non-test `cudd/src` (panic branch PROGRESS row): 74 `unwrap`, 50 `expect`,
17 `panic!`, 27 `assert!`, 97 `debug_assert!` and 3,126 explicit indexings. By name, 363 of 507
C-style public functions reach a panic site.

**Seeded fuzzers**, clean after the fixes:
- C-style API;
- obj layer;
- mutated dddmp, ADD, CNF, Harwell and BLIF files.

**Fixes.**
- 7 core-fixes for class-(a) panics;
- 1 port bug: obj `deref_node` released a node before applying the queued refs (P-15);
- about 45 obj argument checks.

Each core-fix gives identical results on valid input; the difftests passed at two salts.

The integrator held the branch at fresh salts: a fuzz_api hang after autodyn, a misclassified C-UB
cover-op panic, a group.rs negative index and an infallible dddmp loader allocation (MANAGER
02:25-02:50).

**After the hold** (panic journal; head 74c0ec6). Each finding was classified as a port bug, C UB or
a fuzzer bug:
- **Port fixes (P-30):**
  - a failed large allocation aborted the port, where C calls `MMoutOfMemory`. The trigger was a
    62 GB interaction matrix after an ADD permutation to `size + 1_000_000`, or a 29 GB CNF clause
    table. `cuddInitInteract` and the earlier allocation fixes now call the OOM handler first, as
    C's `MMalloc` does (b0e6cb5);
  - a dddmp header with `.nvars 99999999999` made the support renumbering run for minutes. It ran
    `n_vars × nsupp` steps, as in C. It now sorts the support by permid (same numbering, fc1972e).
- **C UB, not port bugs**, which the fuzzers now mark or avoid:
  - odd ZDD sizes in product/weak_div read `permZ[sizeZ]` (obj returns `Err(InvalidArg)`, 82e7aeb);
  - `Cudd_bddSetPairIndex` with an out-of-range pair, then lazy sifting, reads `perm[pairIndex]`
    (cuddGroup.c:1630);
  - `cuddAddIteRecur` takes `cuddT` of a constant whose condition is not 0/1 (cuddAddIte.c:484;
    via addXeqy/addWalsh/addComputeCube);
  - `Cudd_ReadLinear` asserts after a tree sifting that skipped linear initialisation (salt 82005),
    and reordering misbehaves after a time limit (salt 90005, compare CD-087);
  - ANNEALING and GENETIC spin forever on a one-variable leaf group of a partial tree
    (cuddAnneal.c:173, cuddGenetic.c:776), as in C (compare CD-132).
- **Harness hardening:** all three fuzzers now run in a child process under `ulimit -v 4GB` and
  `ulimit -t 600`, so a runaway step fails instead of hanging. One fuzzer bug was fixed: it unwrapped
  a legitimate NULL (3d8b33a).
- **Fresh salts** 92001-92010 and 93001-93010, and the integrator's salts 82005-82012, 91003 and
  91007: all four fuzzers (api, obj, files, blif) pass at the head.
- **Merge** (PROGRESS Integration log, stacks 5-6; MANAGER 06:12, 06:22): obj-contract 9b4e25f was
  held once more in stack 5, because fuzz_c_style_api panicked at salt 89002 in `add_compose` with
  a garbage handle. That was a fuzzer tagging gap, not a port bug: a `g` that is not a 0-1 ADD is C UB
  (cuddAddIte.c:484), now tagged (a14e119). The merged objfix passed all four fuzzers at salts
  89002 and 90004, and the workspace at salt 90002: 623 passed, 0 failed.

### 16. Independent integration with fresh seeds

This is the process-level method, and the one review.md calls decisive. A separate integrator agent
did all 37 merges into trans-v2 up to 01:42. It re-ran every package's gates:
- on the branch and on the trial merge;
- with **salts the author never used**;
- adding its own adversarial checks, C probes (gdb, valgrind, objdump) and fault or leak
  injections.

It held **6 submissions from 5 branches** (PROGRESS Integration log):

| Branch | What the hold found |
|---|---|
| support | a C UB case that only a fresh salt produced |
| g6 | two harness defects |
| g4a | a flaky GC comparison that depends on the heap layout |
| flakefix | a soft rule built on a measure that isn't live |
| g3fix (twice) | an over-broad fix; then a new test that compared address-dependent counters strictly |

It also audited all 64 merges for lines lost from PROGRESS.md.

**Blind spot.** The integrator is the same model family as the authors, and works from the same
documents (review.md §9).

### 17. Benchmark fingerprints

Each performance change was gated by a bit-identical fingerprint of all counters, soft ones
included, over 28 and then 52 workloads (bench/RESULTS.md). Bench-scale workloads found the
WINDOW_CONV bug, which reorder_g2's small sweeps did not show (P-12).

**Quiet-machine run of 2026-12-23** (bench/RESULTS.md, top section; replaces the PERF3 numbers below): Rust/C geomean
0.95 over 52 workloads, peak memory 11-45% lower, results equal to C on every workload; the drop-in output is
identical to C in all 22 cases.

**PERF3** (trans-v2-perf3 7e88e39, merged in cf5f111; bench/RESULTS.md, top section; measured
under load 38-67, so single ratios are ±15% and geomeans about ±5%):
- **Suite:** Rust/C geomean 0.92 over 52 workloads (best of 2 passes); perf2's table gave 0.94 on
  the same set. All 52 fingerprints are bit-identical to trans-v2, so there is no regression from
  the late fixes.
- **Drop-in C ABI:** the C nanotrav linked against the capi library instead of libcudd.a, 22
  cases. Output is identical to C, and the 13 golden outputs match. The capi/C geomean is 0.98
  with reordering on and 0.78 with it off; testextra is 0.89. Single short runs are noisy (10 to
  300 ms).
- **Largest case (rcn25):** 51.0 s against 56.8 s, and 148 against 243 MiB peak.
- **obj layer** against the C-style API: geomean 1.00 (range 0.87 to 1.15), with the same results
  as C.

### 18. Later methods

These agents were launched at 02:50-03:37. None of the four branches was merged at 05:30; all are
merged now: meta and sweep in stack 3, mut2 and usable (inside objfix) in stack 6.
- **META** (trans-v2-meta 67d59bc, merged in 9377b2d; the salt fix META2 2e4857a in ab918c8):
  oracle-free metamorphic tests. Algebraic laws are checked by handle equality, which relies on canonicity, under forced GC, explicit reorderings
  with any of 19 methods, and automatic reordering (`cudd/tests/meta_laws.rs`).
  - 146 laws, about 467k checks in total (SYNTH_UPDATE). The long runs alone: 248 seeds with
    345,153 checks at scale 2, and 53 seeds with 106,829 checks at scale 3.
  - **No port bug.** Every failure was classified as a wrong law, a harness bug or a known C
    defect.
  - Independent rediscoveries:
    - CD-044 is reachable through autodyn, a third route after AUDIT5 and STRESS;
    - CD-004: tiny constants left by a BDD `CountMinterm` match 0.0 later;
    - CD-086: CheckZeroRef after linear sifting.
- **MUT2** (trans-v2-mut2, head 1968281, merged in 9dafa9d; verif/MUTATION_REPORT.md "Round 2"):
  re-runs the original mutant set on trans-v2 29083ec, plus a new set of 250 mutants weighted to
  bug-dense files.
  - Interim (04:55), after 71 new mutants: 10 survivors, 6 equivalent and 4 real test gaps.
  - **Original set: saturated.** 228/246 placeable mutants killed (93%), the same rate as after
    V-gaps (237/255). The 18 survivors are the round-1 equivalents (R2.2).
  - **New set:** 78 of the 250 run (31%), 66 killed (85%, ±8 points). Of the 12 survivors, 7 are
    equivalent and 5 were real test gaps: N009 slow table growth, N030 ExpectedUsedSlots with ZDD
    variables, N198 the zddChange index bound, and N218/N224 missing retries after reordering in
    the ISOP and zddSupport entry points. New tests (`oracle_mut2.rs`, `mut2_lockstep.rs`) kill all
    5, so 71/78 (91%), every non-equivalent one (R2.3).
  - It reports test gaps only; no `core-fix` and no library change was merged with it (merge
    message of 9dafa9d). 172 new mutants were not run, and the audit and coverage tests were not in
    the measured base (R2.6).
  - **Rest of the new set (2026-12-23, R2.7):** 165 of the 172 could be placed; 145 killed (88%). Of the 20
    survivors, 7 make no testable difference and 13 were test gaps, now killed by new tests: four missing
    retries after reordering, four clean-up or reference-count errors (two of them in a function nobody
    calls), and five others. No port bug. Whole new set: 229 of 243 (94%), every mutant that makes a
    testable difference.
- **SWEEP** (trans-v2-sweep, head ed74744 with 39c1d4e, merged in a938d5b; `verif-sweep/REPORT.md`):
  the whole C-comparison suite (31 binaries) at 75 fresh salts, 2,542 runs in rounds 1-2 and 398 in
  round 3, 2,940 in all (MANAGER 05:04), with no timeouts.
  - Round 1 failed 9 of 1,085 runs and round 2 failed 2 of 1,457. **No port bug.**
  - Every failure was a C assertion (mtrGroup.c:648, guarded by g1b-assert, merged in b3d8217)
    or a harness bug, each fixed on the branch:
    - cover ops at an odd `sizeZ`, which is C UB;
    - a spec currency check that assumed CD-061 shows at every seed;
    - scratch file names shared between processes.
  - Its last commit (39c1d4e) moves the `keys - dead` harnesses (g3 odd seeds, g1a ADD restrict,
    g4a) to `check_counters_soft`. That is REVIEW2's judgement item 2; §1 is updated for it.
  - **Round 3** re-ran those 5 binaries at all 75 salts and rust_port at 24 salts on the final
    branch: 398 runs, 397 pass, 1 fail, 0 timeouts. The failure is lockstep_g1a at 8461314, the
    known mtrGroup.c:648 C abort (F1), because round 3 ran without the g1b-assert guard, which was
    unmerged at the time (merged since, b3d8217). The soft rule held at every salt, and it rejected
    nothing that `keys - dead` had accepted. (The report's run matrix lists 23 rust_port runs, its
    text 24; 375 + 23 = 398.)
- **USABLE** (trans-v2-usable; round 1 0fc03a2, round 2 7f76f71): a new user writes 7 tasks from the docs only.
  `cudd-rs/USABILITY.md` (22 findings, top 10) was merged with obj-contract inside objfix (8fcd772, stack 6). Round 1 found real API
  traps:
  - `Zdd::count()` of 2^40 sets returned `Ok(0)` (silent i32 wrap);
  - unchecked slice-length preconditions panicked inside `cudd/src/cudd/*.rs`;
  - mixed managers panicked;
  - `and_limit(0)` means unlimited, as in C.

  It also fixed a wrong crate-doc claim: the handler is not called for TooManyNodes.

  Round 2 (done 04:42; 378 workspace tests pass, 60 ignored) changed the obj API:
  - argument checks return `Err(InvalidArg)`, so `eval` now returns `Result`;
  - `Zdd::count` overflow returns `Err`;
  - `CuddError::DifferentManagers` for mixed managers (merged under panic's name,
    `CuddError::DifferentManager`; MANAGER 05:44);
  - iterators `Bdd::cubes`, `Add::cubes` and `Zdd::sets`;
  - `Display` for `Zdd` and `Add`.

  While writing the iterators, USABLE rediscovered P-15 (the obj deref order).

---

## (c) Port bugs found by verification

These are bugs in the port, or in its placeholders and layers, that a verification method found.
Bugs that a porter fixed in passing are not counted unless a method caught them; P-01 is one the
porter's own difftest caught. "Independent" means that two different methods or agents found the
bug separately.

| Id | Bug | Found by (method) | Independent rediscovery | Fix (merge) |
|---|---|---|---|---|
| P-01 | `cuddEstimateCofactor`: the port toggled the complement (`Cudd_Not`) where C sets it (`Cudd_Complement`). The port had silently "fixed" a C slip | lockstep difftest, during porting (MANAGER 17:15) | C_DEFECTS CD-043 confirms the C slip | faithful again, before the core merge (2464c89) |
| P-02 | Core stubs `cudd_tree_sifting`/`cudd_init_interact` returned 1, so `Cudd_ReduceHeap` reported success without reordering; the Deviations said 0 | integrator code review (Integration log, core) | — | superseded by G2 (9702ea9) |
| P-03 | Timeout handler that unregisters itself got reinstalled | ported C test program (testextra, G7-tests) | — | corefix1 a12f7ad (d7cda5a), C-compared regression test |
| P-04 | `Cudd_bddIsVar(!x)` returned 1 | executable spec, `rust_port` | later SAN classified the C side as UB (misaligned read) | corefix2 5893b33 (67fdc4f) |
| P-05 | Cache tags 16 apart: keys `(f,op)` and `(f-16,op+1)` aliased in every cache size; keys/dead drifted from C after GC | lockstep difftest, hard counters (G4a) | — | core-fix f4c5fa5 (4b6dc3b) |
| P-06 | `Cudd_zddVarsFromBddVars` with existing ZDD variables: `TODO(G4b)` placeholder returned 0 quietly | nanotrav golden (C17, s641) | **4 ways**: nanotrav golden, spec `rust_port`, testobj (xcpp2), C-ABI programs (MANAGER Lessons) | G4b (daad4fe) |
| P-07 | `cuddZddTreeSifting` stub returned 1: `Cudd_zddReduceHeap` was a silent no-op | C-ABI drop-in (`t_zddreord`: C 24 → 15 nodes, port 24) | — | G4b (daad4fe) |
| P-08 | obj layer: a termination callback calling obj methods panicked and leaked 87 refs; clone while `manager()` borrowed panicked | VERIFIER-2 (fresh-salt obj tests, review) | — | xcpp2 efdbabb (a3f86cb) |
| P-09 | `addApply(Minus)` (and constant operators) with a failure in the terminal case: the faithful port returned wrong ADDs after an in-call reordering (C segfaults) | mutation study, forced-reordering tests | fault injection hit the same root cause (constant-operator OOM; C_DEFECTS CD-045 merges them) | g3fix 2b7788e (a7fd7a3) |
| P-10 | First g3fix version changed behaviour where C is defined (termination without reordering) | integrator review (hold) | — | narrowed in 93c7030, merged a7fd7a3 |
| P-11 | C-ABI shim bugs: bddTransfer result slot, VerifySol ownership, addRead error return; dump functions read `Cudd_ReadSize` names past a shorter C array (SIGSEGV) | C programs through the C ABI (`run_diff.sh`, full testobj) | — | capi e058b97 (71bbf13), capi2 8c6bd96 (035b368) |
| P-12 | `cuddWindowReorder` ran C's `#ifdef DD_DEBUG` second pass for WINDOW3/4_CONV: same order, larger unique table (C 9,472 slots, port 10,240) | benchmark fingerprints (PERF2) | **yes**: app-level differential campaign (appdiff 8af86f0) | 5b9fde0 (7f44416) |
| P-13 | Hook lists iterated over a snapshot; C walks the live list (a hook added or removed by a running hook) | stress hook fuzzer (e56faad) | **4 ways**: AUDIT line-by-line (b7bfb69), AUDITZ (4baf3f1), AUDITR (MANAGER 03:10) | audit b7bfb69 (80af1ed); the stress and auditz versions were reconciled in stack 2 (07b1b00, 4dfe390) |
| P-14 | `Cudd_DumpBlif` node names (arena index) could collide with input or constant names | executable spec, spec3 (reading output back) | — | spec3 b4aa101 (8190c57) |
| P-15 | obj `deref_node` released a node before applying the queued refs | panic fuzzer (obj) | — | panic e0db32f, merged with obj-contract in objfix (8fcd772) |
| P-16 | `Cudd_Inequality`/`Disequality` overflow of `c ± 1`, port only (C returns at the terminal case first) | panic fuzzer | C_DEFECTS re-verification showed it is port-only (CD-027) | panic e3b9c22, merged with obj-contract in objfix (8fcd772) |
| P-17 | Port panicked or aborted where C returns an error or is defined: negative n in SetVarMap/SwapVariables; `ddResizeTable` allocation failure; LongDouble huge exponents; malformed dddmp input; Harwell OOM and INT_MIN sizes; `DddmpReadInt` | panic inventory and fuzzers | the SwapVariables case again by AUDIT2 (08ac7a0) | audit2 08ac7a0 (edf68a8) for SwapVariables; the rest panic, merged with obj-contract in objfix (8fcd772) |
| P-18 | `addMultiplicityGroups` index past `dd->size` panicked (C: heap overflow) | AUDITZ lockstep probe | — | auditz e03fea3 (4dfe390) |
| P-19 | `Cudd_Decreasing` did not cache an interrupted (NULL) result, where C does. The port had fixed part of CD-044, which changed observable cache behaviour | AUDIT2 line-by-line | — | audit2 046df70 (edf68a8) |
| P-20 | `Cudd_MakeTreeNode` compared `level + size - 1` with `MTR_MAXHIGH` signed; C compares unsigned | AUDITR line-by-line | — | auditr 7f1ae3d (e790a5f) |
| P-21 | `ddWindowConv2` on a one-level range returned 0. The C source recurses forever, but the reference build (gcc -O2) returns 1 | AUDITR, checked with objdump | — | auditr 9e50f77 (e790a5f) |
| P-22 | `Mtr_ReadGroups` token separators: C `isspace` includes `\v`, and the flag string stops at NUL | AUDITR line-by-line | **2 ways**: AUDIT7 (26957ab) | auditr 393fb74 (e790a5f); audit7's duplicate in stack 2 (6fa0f40) |
| P-23 | `%lf` in `Cudd_addRead`/`Harwell`: hex floats and dangling exponents parsed differently from glibc | AUDIT7, fuzzed against glibc (60k cases × 5 salts) | — | audit7 14d16a7 (6fa0f40) |
| P-24 | `cstringstream` mixed capacity with `inUse`, so old bytes came back after shrink or clear plus grow | AUDIT7, C lockstep on random op sequences | — | audit7 1571204 (6fa0f40) |
| P-25 | `util_file_search`/`check_file` ignored the fopen mode (the library is built without UNIX) | AUDIT7 lockstep | — | audit7 72923d1 (6fa0f40) |
| P-26 | **capi memory-safety bug**: the variable arrays of `Cudd_addRead`/`bddRead`/`addHarwell` were reallocated with the 4-byte handle size instead of the 8-byte pointer size, so every matrix read overflowed the heap | AUDIT6, valgrind (22 errors). `run_diff.sh` was blind to it because the outputs stayed identical | — | audit6 237267a (03f61a5) |
| P-27 | capi shim state: side tables (timeout handler, OOM callback, app hook, MtrNode map) survived `Cudd_Quit`; `Cudd_UnregisterOutOfMemoryCallback` did not install `Cudd_OutOfMemSilent`; `Cudd_ReadTimeoutHandler` returned NULL inside the running handler | AUDIT6 `unsafe` review | — | audit6 7bda356 (03f61a5) |
| P-28 | obj `add_read`/`bdd_read`/`harwell` leaked references, a faithful copy of a C++ `Cudd::Read`/`Harwell` bug | AUDIT6 | — | audit6 a771db5 (03f61a5) |
| P-29 | 8 divergences in nanotrav and test-program I/O parsing: `\v` and NUL in `getStateCube`; a `-sink` directory; hex `atof`; `atoi` saturation; testextra `%d` truncation; `-g` range; `perror` text | AUDITN, C-vs-Rust runs of the binaries | — | auditn 687a13f, a19008a, ae79eac, 910fe1f (8430176) |
| P-30 | A failed large allocation (interaction matrix, CNF clause table, table resize) aborted the port where C calls the OOM handler (`MMoutOfMemory`); a huge dddmp `.nvars` made renumbering run for minutes (C-identical cost; now sorted, same result) | panic fuzzers at the integrator's fresh salts (82007, 82012, 90002) | — | panic b0e6cb5, fc1972e, merged with obj-contract in objfix (8fcd772) |
| P-31 | `Cudd_DumpDot`/`Cudd_DumpDDcal` with a NULL name (nanotrav `Bnet_bddArrayDump` for non-inputs) printed `(null)`; C prints the index | application-level differential campaign (nanotrav cases 287, 598, 663) | — | appdiff core-fix 4106efc (c83596b) |
| P-32 | obj layer: the result of an operation was referenced in a second access to the manager, which ran the queued derefs first. A termination callback that dropped the last handle to the node being returned killed it, and the new reference revived it without fixing the dead counts (`Cudd_DebugCheck` fails, the next GC panics with "dead count != deleted"). `Bdd::solve_eqn` also ran the queue between the call and the wrap of its first result | reading, while the review guide was written; then reproduced | — | "obj: reference results before running queued derefs" (main-objapi); tests `*_before_queued_derefs` in `panic_regress.rs` |
| P-33 | obj layer: two missing argument checks. ADD `compose`, `vector_compose` and `non_sim_compose` with an ADD that is not 0-1 panicked with an index error and left nodes referenced (C follows a wild pointer). `subset_short_paths`, `subset_heavy_branch`, `subset_compress` and their `superset` forms, after a linear reordering had rewritten a projection function, returned functions on the wrong side of `f` or panicked (C does the same or crashes, CD-164); so did `gen_conj_decomp` and `gen_disj_decomp`. Both are `Err(InvalidArg)` now | `fuzz_obj` at fresh salts (771204, 20261223, 550917) | — | fed50bc, 935c913 (main-objapi); tests in `panic_regress.rs` |
| P-34 | `gen_conj_decomp` and `gen_disj_decomp` (C-style and obj layer): the port copied the double release of C's `BuildConjuncts` (CD-044, item 4). When automatic reordering starts at the last step, the reference counts underflow and `debug_check` fails (145 of 465 such calls in the new test). C also crashes there. It was copied on purpose in the lockstep work and pinned by a test, and nobody asked what it means for users of the obj layer | re-checking the report of CD-164 | — | 2026-12-24, `decomp.rs`; test `gen_decomp_with_automatic_reordering_keeps_the_counts` in `panic_regress.rs`; `audit5_g5.rs` now expects that only C fails |

Summary (P-19 to P-31 were added at 04:15-05:00; the last column gives the fix and its trans-v2
merge commit):
- All 34 are fixed. P-32 to P-34 were found and fixed after the trans-v2 work, on main (2026-12-23 and 24). The other
  31 are fixed on trans-v2 (HANDOFF §1). At 05:30, 26 were: P-01 to P-14 and P-18 to P-29, plus
  the SwapVariables part of P-17. The other 5 rows merged later: P-31 with appdiff in stack 4
  (c83596b), and P-15, P-16, the rest of P-17 and P-30 with panic, inside objfix in stack 6
  (8fcd772).
- The methods that were still running at 05:30 found no further port bug: MUT2 (test gaps only),
  SWEEP round 3, APPDIFF campaign 2 (§18, §10). Neither did the late branches: META and META2,
  AUDITB2 (its one open item, addVectorCompose under autodyn, is C's address-dependent reordering
  count; MANAGER 05:57), STRESS2 (two salt-specific failures: a cache collision in C and a dump
  filter in the harness; MANAGER 05:37, 05:50) and objfix (a fuzzer tagging gap; MANAGER 06:22).
  So the table ended at P-31 until 2026-12-23. P-29 groups 8 small divergences in the application and
  test-program I/O parsing. P-19 to P-29 are mostly at the edges: I/O parsing, the C-ABI and obj
  layers, and the support libraries. Three touch core code in corner cases: caching of an
  interrupted result (P-19), and reordering with a tree group at `MTR_MAXHIGH` (P-20) or on a
  one-level range (P-21).
- One is a memory-safety bug in the `unsafe` C-ABI layer (P-26). Output-identical differential
  testing could not see it; valgrind found it.
- Of the first twelve (P-01 to P-12; P-14 was found by the executable spec):
  - 4 are behavioural divergences of the faithful C-style layer: P-01, P-03, P-04, P-05;
  - 1 is a faithful reproduction of a C defect that gave wrong values: P-09;
  - 1 is a debug-only pass that changed table growth: P-12;
  - 3 are silent placeholders or stubs: P-02, P-06, P-07;
  - 1 is in the obj layer: P-08;
  - 1 is in the C-ABI shim: P-11;
  - 1 is a regression in a fix: P-10.
- Five were found by more than one method or agent independently: P-06 (4 ways), P-13 (4 ways),
  P-12 (2 ways), P-09 (2 ways) and P-22 (2 ways). AUDIT2 also refound the SwapVariables case of
  P-17. The hook walk (P-13) was found 4 times and P-22 twice, partly because the fixes sat on
  unmerged branches. That is why the manager started `PENDING_FIXES.md` (MANAGER 02:20).
- The package's own gates caught only 3 of the 12 merged ones: P-01 and P-05 by the package's own
  difftest, P-11 by capi's own C programs. The other 9 were caught by integration-level methods
  (golden, C-ABI, spec, mutation, benchmarks) or by another agent.

**Harness defects** found the same way. They are not library bugs, but each could have hidden one or
raised false alarms (PROGRESS Integration log):
- g6 CNF root check and an unguarded C abort;
- g4a strict GC return value;
- g1b/g5 strict keys/dead;
- `keys - dead` as a live measure;
- g1a NonSim and g1b MinHammingDist cache dependence;
- the g3fix test's strict counters;
- the g4b shrink test's seeds (00ebe23);
- testdddmp path length (a9d18f8).

---

## (d) C defects

[`C_DEFECTS.md`](C_DEFECTS.md) (round 1 merged in 2a58e8f). The second round re-verified the late-audit
candidates; its entries are in `C_DEFECTS_R2.md` from trans-v2-defects2 (380503c, merged in 81b1b7c;
its test race was fixed by defects3, d6ea3e6).
Numbers from the "Counts" section:

- **Round 1** (CD-001 to CD-121): 121 deduplicated C defects in CUDD 3.0.0. 111 were VERIFIED by
  standalone reproducers (`c_defects/run_all.sh`: 111 passed, 0 failed, 1 skipped), 7 were
  SOURCE-ONLY and 3 NOT REPRODUCED. By category: 36 wrong result, 23 crash, 21 memory safety,
  14 doc mismatch, 9 UB, 7 accounting, 6 ref leak, 3 nondeterminism, 2 other. By severity:
  15 high, 39 medium, 67 low.
- **Round 2** (CD-122 to CD-151):
  - of SYNTH's 26 candidates, 24 were VERIFIED, 1 is a duplicate (CD-131 = CD-130) and 1 was
    refuted (CD-140's use after free);
  - STRESS's 14 items gave 2 new verified defects (CD-149, CD-151), 2 not reproduced (CD-148,
    CD-150) and 10 duplicates;
  - the 26 newly verified defects are 0 high, 5 medium and 21 low;
  - the last run of `run_all.sh` passed 32, failed 0 and skipped 2;
  - CD-044 moved to VERIFIED, with two sites reproduced by fault injection.
- **Total after both rounds** (before CD-152 to CD-166 were added; `C_DEFECTS.md` now counts 163 defects, 157
  verified): 150 defects: 138 VERIFIED, 7 SOURCE-ONLY, 5 NOT REPRODUCED. By
  severity: 15 high, 44 medium, 91 low.
- **What the port does** (from the summary table; a few rows carry free-text notes, so the counts
  are approximate): about 70 kept faithful, about 23 fixed in the port, about 22 given defined
  behaviour where C has UB, plus a few in the obj layer, the test harness or other.
- **How they were found.** A keyword tally over the "Found by" lines, where an entry can name
  several sources:

  | Source | Entries |
  |---|---|
  | package porters (port + lockstep) | about 86 |
  | executable spec | 46 |
  | sanitizers | 24 |
  | panic audit | 14 |
  | fault injection | 10 |
  | mutation study | 3 |
  | Kani | 2 |

  53 entries name two or more sources.
- The re-verification corrected 5 earlier claims, e.g. the V-panic Inequality overflow is port-only
  (CD-027), and the CharToVect defect does crash C under autodyn (CD-035).
- **Corrections from the late audits** (C_DEFECTS "Corrections"):
  - CD-044 was wrong to call the double deref memory-out only. It is reachable through
    reordering (AUDIT5, META, STRESS), and its site is `BuildConjuncts`, not `cuddConjunctsAux`
    (DEFECTS round 2);
  - CD-089, NOT REPRODUCED, has now been reproduced in lockstep as an infinite loop in
    `ddGroupSiftingDown` (AUDIT5);
  - CD-011, CD-073, CD-074 and CD-085 were refined (DEDUCT round 2, AUDITR, COV);
  - CD-086 and CD-087 each gained a second trigger with a reproducer (STRESS, AUDITC2);
  - CD-004 extends to the `CountMinterm` of a plain BDD (META).
- **Where the late defects came from:** 7 of the round-2 defects are in nanotrav or the C test
  programs (CD-137 to CD-143). META and SWEEP found no new C defect; their failures were
  rediscoveries or harness bugs.
- **Linear sifting is not a defect, but it is a trap.** After LINEAR or LINEAR_CONVERGE, a node's
  index denotes an XOR combination of the original variables. `Cudd_Eval` with the original
  assignment then differs from the function built before the reordering, at 164 of 5,760 points in
  META's test, identically in C and Rust. `spec/AMBIGUITIES.md` O-2 had claimed the linear methods
  preserve functions; that is corrected, and `cudd-rs/README.md` now warns users.

---

## (e) Residual risks and gaps

What no method covers, or covers only thinly:

1. **Bugs shared by C and the port outside the spec.** The difftest is blind to them by design.
   - The spec covers 330 documented `Cudd_*`/`Dddmp_*` names, and 27 ambiguities are at least
     partly open.
   - Undocumented behaviour, statistics and printing formats have no independent oracle.
2. **Paths where C has UB.** On these inputs the C side is skipped. The port's defined behaviour is
   checked only by oracles, fuzzers and the panic audit, never against an independent reference.
3. **Cache-dependent comparisons.** After a cache divergence, keys and dead are no longer compared
   one by one; leaks are still caught through CheckZeroRef.
   - About 27% of NonSim calls are checked only for NULL status and DebugCheck.
   - Clipping and ClosestCube are checked semantically only.
   - A port bug that shows only on such calls, and on no deterministic call, could hide there.
4. **No manager-level proof.** Canonicity, ITE correctness and GC safety are tested, not proven.
   Kani could not scale past one symbolic `cuddUniqueInter` step. Verus covers token-identical
   copies of individual functions: the unique-table insertion, cache keys, `util_qsort`,
   `VarToCanonical`, and the ITE/And/Xor terminal cases (rounds 1-3, 287 VCs). The uniqueness half
   of canonicity is not proved (trans-v2-deduct, merged d7b7ef8).
5. **Generator reach.** Random sweeps are small (≤ 20 variables in most lockstep runs).
   - WINDOW_CONV showed that table-growth effects can appear only at bench scale.
   - Mutation round 1 did not cover ZDD, dddmp or approximation code. Round 2 sampled ZDD files
     (243 of its 250 mutants run). All 112 retry loops were then mutated, including those of the
     approximation code (R2.8). Still no dddmp or obj code, and no other approximation code.
   - The COV branch (merged 14154cb) measured 74.5% function coverage and 86% line coverage of
     `cudd/src` before its gap tests, and 97.25% functions and 90.38% lines after round 1 (cov
     journal). A coverage figure after round 2 is not recorded.
6. **Allocation failure.** Rust aborts on real OOM. C's `malloc == NULL` paths are reachable only
   through the arena cap and test-only fault hooks; fault injection covers 63 operations.
7. **Concurrency.** Managers are single-threaded, as in C. The thread tests run independent managers
   (testmulti and the stress `threads` regime, merged in 07b1b00).
8. **Address-dependent output.** DumpDot line order, node names and cache statistics differ from
   C. Comparisons rely on renaming and sorting filters; the integrator validated those filters by
   seeding faults (G5).
9. **Unmerged fixes (resolved).** At 05:30 the fixes P-15, P-16, P-30 and most of P-17 (panic,
   waiting for obj-contract) and P-31 (appdiff) were not merged, so trans-v2 at 3f614f3 still had
   the obj deref order (P-15) and aborted where C calls the OOM handler (P-30). All are merged now:
   P-31 in c83596b (stack 4), the panic fixes in objfix 8fcd772 (stack 6). No agent branch is held
   back (MANAGER 06:33).
10. **Stale user docs.** `cudd-rs/README.md` had gone stale (ZDD reordering, `Cudd_addRestrict`, the
    applications) and was corrected in 8b41221. PROGRESS.md is the authoritative status.
11. **Single model family.** Porters, integrator, auditors and reviewer are all agents of one model
    family. Independence comes from different methods, fresh seeds and C as the oracle, not from
    different reviewers. No human has reviewed the code line by line.
12. **Memory safety of the C ABI.** `cudd-capi` is `unsafe` FFI code. It is tested, not proven:
    `run_diff.sh` compares outputs only, and P-26 showed that memory corruption can leave the
    outputs identical. Since AUDIT6, `run_valgrind.sh` is a gate (8/8 clean on trans-v2-audit6
    and at the stack 2-6 gates, PROGRESS Integration log). It covers only the paths the 8 programs
    exercise.
13. **Known hangs shared with C.** Some reordering configurations loop forever in C and in the
    port alike: RANDOM/ANNEALING/GENETIC on one-level ranges, a raw `Mtr_MakeGroup` tree under
    autodyn (CD-089), stale lows after ZDD realignment (CD-130), and a residual CD-085 class. The
    harnesses exclude them, so they are documented rather than tested.

---

## (f) How to re-run everything

From `cudd-rs/`. Use `CARGO_BUILD_JOBS=4` on shared machines. The C reference library is
`.temp/cinstall` by default; override it with `CUDD_C_PREFIX`.

```bash
# 1. Build and the whole test suite (oracles, ported C tests, lockstep difftests at committed seeds,
#    spec gate, golden tests): 0 warnings expected. Last recorded full run: the stack-6 gate on
#    trans-v2 1f637f2, workspace at salt 90002, 623 passed and 0 failed, including doctests and the
#    fuzzers (PROGRESS Integration log; the ignored count is not recorded there). At 8190c57 it was
#    359 passed and 60 ignored: 55 strict spec tests that fail on C as documented, 4 child-process
#    helpers of the crash tests, and one debug helper (`reorder_g2::debug_groups`).
cargo build --workspace --all-targets
cargo test --workspace
cargo doc --workspace --no-deps            # 0 warnings expected

# 2. Fresh-seed differential runs (any salt; scale multiplies the work)
CUDD_DIFFTEST_SALT=424242 CUDD_DIFFTEST_SCALE=3 cargo test --release -p difftest
CUDD_DIFFTEST_SALT=4711 CUDD_DIFFTEST_SCALE=10 cargo test --release -p support-difftest -- --nocapture
cargo build --release -p difftest
target/release/difftest    SEED STEPS COUNT [MAXVARS POOLMAX SLOTS CACHE]   # core
target/release/difftest_g3 SEED STEPS COUNT [NVARS]                         # ADD
target/release/difftest_g4a SEED STEPS COUNT [ONESHOT_TRIALS]               # ZDD algebra
target/release/difftest_g4b SEED COUNT STEPS [REORDER_PCT]                  # ZDD reordering

# 3. Golden outputs
cargo test -p ctests --test golden                         # testcudd 319/319, testextra 31/31
cargo build --release -p nanotrav && python3 -I nanotrav/golden.py   # 13/13
cargo test -p cudd-rs --test dddmp_testdddmp --test obj_testobj --test obj_testmulti

# 4. C-ABI drop-in: the same C programs against libcudd and against the port
cargo build -p cudd-capi                   # run_diff.sh links target/debug/libcudd_capi.a (CAPI_LIB)
capi/ctests/run_diff.sh
capi/ctests/run_upstream.sh

# 5. Executable spec, C and Rust side by side
cargo run --release -p spec-vs-c --bin conformance
SPEC_SEED=7 SPEC_CASES=300 cargo test --release -p spec-vs-c
cargo test --release --no-fail-fast -p spec-vs-c -- --ignored   # strict deviation tests (fail as documented)

# 6. Sanitizers on the C side
verif-san/build-c-san.sh && verif-san/run-san.sh build && verif-san/run-all.sh
python3 -I verif-san/dedup-san.py <log dir>

# 7. Mutation study (see verif/MUTATION_REPORT.md §1 for profiles and phases)
python3 -I verif/harness/rerun.py

# 8. Fault injection (test-only feature, enabled by the dev-dependency)
cargo test -p difftest --test fault_injection

# 13. Kani (Kani 0.68): Rust-only and C-vs-Rust harnesses
verif/run_kani.sh <module::harness>
verif/run_ffi.sh <harness>

# 17. Benchmarks and counter fingerprints
cargo build -p cudd-bench --profile perf
target/perf/cudd-bench suite 5
```

Branches merged late (stacks 2-6) bring their own entry points; all are on trans-v2 (see the inputs
table for the merge commits):
- trans-v2-defects: `c_defects/run_all.sh`;
- trans-v2-stress: the `stress_*` difftests and `target/release/stress`;
- trans-v2-appdiff: `appdiff/appdiff.py`;
- trans-v2-deduct: the `verif-deduct/` crate and `check_sync.py`;
- trans-v2-panic (merged in objfix 8fcd772): the `fuzz_*` tests (`cudd/tests/fuzz_api.rs`,
  `fuzz_obj.rs`, `fuzz_files.rs`, and nanotrav's `fuzz_blif`);
- trans-v2-cov: the coverage scripts;
- trans-v2-audit6: `capi/ctests/run_valgrind.sh` (valgrind over the C programs linked to the port);
- trans-v2-auditn: `nanotrav/tests/regress_auditn.rs` and `ctests/tests/regress_auditn.rs`;
- trans-v2-audit5, -auditr, -auditz, -audit7: `difftest/tests/audit5_*.rs`, `audit_reorder.rs`,
  `auditz_zdd_reorder.rs` and the `audit7_*` lockstep tests;
- trans-v2-sweep (a938d5b): `verif-sweep/REPORT.md` describes the runs; its runner scripts stayed
  in the agent's scratch directory and are not committed;
- trans-v2-meta (9377b2d): `cudd/tests/meta_laws.rs` (env `META_SEED`, `META_SCALE`; keep the scale
  at 2 or less, HANDOFF §4) and `difftest/tests/meta_c_classify.rs`;
- trans-v2-mut2 (9dafa9d): `verif/harness/mutrun2.py`, `cudd/tests/oracle_mut2.rs` and
  `difftest/tests/mut2_lockstep.rs`;
- trans-v2-auditc2 (e8c53c5) and -auditb2 (b7172ad): `difftest/tests/audit_core_c2.rs` and
  `auditb2_ops.rs`;
- trans-v2-perf3 (cf5f111): the obj-layer bench workloads, `target/perf/cudd-bench objsuite 7`
  (bench/RESULTS.md, "Object layer").

---

## (g) Lessons: verifying agent-written translations

The 2025 attempt (`review.md`) and this one used the same model family on the same C library.
The 2025 port is not canonical:
- `cofactor` is wrong 88% of the time and `count_minterm` 90%;
- `get_one_assignment` loops forever on 40% of inputs;
- GC, reordering and ZDD reduction are absent in substance.

Yet its 240 tests passed and its self-reviews said "A+ … Critical Issues: None". The differences
that mattered:

1. **An oracle the agent cannot negotiate with, from the first commit.** In 2025 every check was
   written by the agent that wrote the code (review.md §8.1); no comparison with C was ever built,
   although the plan asked for one. Here:
   - the C reference build and the lockstep difftest came first;
   - "same algorithm ⇒ same numbers" made the oracle strict enough to catch a cache-tag spacing
     difference (P-05) and a debug-only pass (P-12), neither of which changes any Boolean function.
2. **Faithful translation, not re-implementation.** 2025's bodies were "simplified versions" behind
   CUDD names (review.md §4.2). A function-by-function port with one module per C file makes
   divergence measurable, and the API map made coverage countable: 1,176 C functions instead of a
   guessed "400+".
3. **Verification by someone other than the author, with fresh seeds.**
   - 2025's PRs were merged after a median of 13 minutes on the agent's own summary.
   - Here an integrator re-ran every gate with salts the author never used and held 6 submissions (5 branches).
     Its first hold found a C buffer overflow that the author's fixed seeds could never produce.
4. **Several methods, because each is blind somewhere.**
   - Differential testing cannot see shared bugs; the spec can.
   - The spec cannot see memory errors; sanitizers can.
   - Sanitizers cannot judge answers.
   - Mutation testing showed where the suite was blind (retry loops 19%, cache inserts 0%) and
     turned that into tests.
   - The strongest single signal was **independent rediscovery**: the `TODO(G4b)` gap 4 ways, the
     hook walk 4 ways, WINDOW_CONV 2 ways.
5. **Loud failure for unported code.** 2025's GC, autodyn and `bdd_to_add` were plausible no-ops.
   This attempt still had two silent placeholders (P-06, P-07). Integration-level methods caught
   them, not the package gates. The rule now is: a placeholder must panic or return a dedicated
   error.
6. **Never weaken a comparison to pass; make it exact instead.** 2025 weakened a failing De Morgan
   law to XOR-equivalence. Here the soft-counter rule was itself held twice by the integrator until
   it rested on an exact live measure (CheckZeroRef) and was shown to catch injected leaks. Where C's
   answer depends on its cache, the harnesses model the C recursion instead of accepting any answer.
7. **Status produced mechanically, reports kept short.**
   - 2025 wrote more Markdown than Rust, and its status claims drifted from the code.
   - Here coverage numbers come from `coverage.py`, test numbers from the gates, and the integration
     log records the commands and salts.
   - Not everything held: the user-facing README went stale (risk 10; corrected in 8b41221), and manager event labels ran
     up to 35 minutes ahead of the clock (MANAGER 21:30 note).
8. **Identical output is not memory safety.** The C-ABI layer passed every output diff while every
   matrix read overflowed the heap (P-26). Only valgrind saw it. Differential testing of `unsafe`
   glue needs a memory checker as a gate, not just an output diff (`run_valgrind.sh` since AUDIT6).
9. **Unmerged fixes get rediscovered.** Four agents found the hook walk, two found the
   `Mtr_ReadGroups` separators, and AUDIT2 refound panic's SwapVariables fix. Independent
   rediscovery is good evidence, but here part of it was waste: the fixes sat on unmerged branches
   that the later auditors could not see. A shared list of pending fixes (`PENDING_FIXES.md`,
   02:20; final snapshot `process/PENDING_FIXES_2026-12-14.md`, everything in it merged, HANDOFF
   §4) reduced this. Rediscovery is not guaranteed either: AUDITC2 read the same hook-list code
   and missed the bug that four others found. One more audit adds evidence; it does not make the
   code correct.
10. **What remains the same.** All the agents, including the reviewers and this synthesis, are one
   model family. The protection here is methodological (C as the oracle, fresh seeds, several
   methods), not a second opinion of a different kind.
