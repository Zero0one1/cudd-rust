# Claims review of the published documents (REVIEW2, 2026-12-14)

Scope: the root `README.md`, `cudd-rs/README.md`, `VERIFICATION.md`, `EXPERIMENT.md`, `C_DEFECTS.md` (header plus 19
entries spot-checked), `bench/RESULTS.md` and the crate docs in `cudd/src/lib.rs`, as of trans-v2-synth 91e253d merged
with trans-v2 6c48614. Results that are only on unmerged branches (see `.temp/briefs/SYNTH_UPDATE.md`) are not
counted as missing.

Verdicts: SUPPORTED, STALE (the number has changed), OVERCLAIM (the wording is stronger than the evidence),
UNSUPPORTED (no evidence found), WRONG. "Fixed" means that a doc-only commit on `trans-v2-review2` applies the fix;
"manager" means that it is a judgement call left to the manager (listed at the end).

Checks re-run for this review:
- `python3 api/coverage.py`: 1606/1672 rows in total; every per-package count in the READMEs and lib.rs matches.
- `cargo test -p cudd`: 229 passed, 0 failed, 0 ignored; about 87 s of test time after a 54 s compile.
- `cargo doc -p cudd --no-deps`: 0 warnings, after the lib.rs edits.
- `grep -rn unsafe cudd/src`: only comments, and `#![forbid(unsafe_code)]` is in lib.rs. `capi/src` has 1192
  occurrences of `unsafe`.
- `#[test]` count over the workspace: 381. `#[ignore]` count: 70 (69 in `spec-vs-c`: strict tests of C against its
  documentation that fail on C by design, plus child-process helpers; 1 in `difftest/tests/reorder_g2.rs::debug_groups`,
  a manual debugging aid).
- 19 C reproducers re-run with `c_defects/run_all.sh`: 18 passed and 1 skipped (CD-111, as documented).
- The bench geomeans were recomputed from the RESULTS.md tables (`.temp/scratch-review2/geo.py`).
- `check_counters_soft` (`difftest/src/lib.rs:1009`) was read to see what the difftests compare.

## Table

| # | Claim | Location | Verdict | Evidence | Fix |
|---|---|---|---|---|---|
| R1 | "a **verified** safe-Rust port of CUDD" (title) | README.md:1 | OVERCLAIM | The evidence is differential, oracle and golden testing; the formal proofs cover small pieces only (verif/REPORT.md) | Fixed: "a safe-Rust port of CUDD, tested against the C original (experiment)" |
| R2 | "`#![forbid(unsafe_code)]` and has no dependencies" | README.md:9, cudd-rs/README.md:4, lib.rs:17 | SUPPORTED | lib.rs:200; `[dependencies]` is empty (the only dev-dependency is the crate itself, with `fault-injection`) | — |
| R3 | "A C-ABI **drop-in** library: CUDD's own C test programs run unchanged on the Rust port" | README.md:25 | OVERCLAIM | `run_upstream.sh` runs testextra, testobj and testmulti; `run_diff.sh` runs 7 project-written `t_*.c`. testcudd, testdddmp and nanotrav include `cuddInt.h`, so they cannot link against capi. The crate holds all of the project's `unsafe` code | Fixed: names the three programs and the 7 project programs, says why the others are ported to Rust, and notes the `unsafe` |
| R4 | "identical node counts, variable orders after reordering, and printed output" | README.md:37, cudd-rs/README.md:10-13, lib.rs:13-16 | OVERCLAIM | lib.rs "Deviations": printed node IDs, `st` order and cache statistics differ; capi `normalize.py` and difftest `norm_blif` rename node tokens | Fixed: "(apart from address-dependent output such as node names in dumps, and cache statistics)" |
| R5 | Difftests compare "results, node counts and internal counters" (strictly, implied) | README.md:42 | OVERCLAIM | `check_counters_soft`: keys/dead/slots/GC/peak are strict only until the first cache divergence; after that only CheckZeroRef, size, order and DebugCheck | Fixed: the soft rule is stated, with a link to VERIFICATION.md |
| R6 | After each step the difftests compare "the manager counters (keys, dead nodes, slots, GC count, peak nodes)" | cudd-rs/README.md:151-153 | OVERCLAIM | as R5 | Fixed: strict until divergence, then the live state; names `check_counters_soft` |
| R7 | "Every work package was gated on" … spec, sanitizers, mutation testing, fault injection, stress, audits, Kani | README.md:41-47 | OVERCLAIM | The per-package gates (COMMON.md §4) are oracles, difftests and golden outputs. The other methods were later studies (EXPERIMENT.md "Verification agents"); stress and most audits are still on unmerged branches | Fixed: split into per-package gates and "later verification studies", plus "extensive testing, not a proof of the whole port" |
| R8 | C defects "each documented with a reproducer" | README.md:52 | OVERCLAIM | C_DEFECTS.md: 121 defects, 112 reproducer files (9 have none: 042, 044, 071, 088, 089, 092, 103, 118, 120) | Fixed: "121 are catalogued, 112 of them with a standalone C reproducer" |
| R9 | "A consolidated verification report and a C-defect catalogue are being written" | README.md:54-55 | STALE | VERIFICATION.md and C_DEFECTS.md exist | Fixed: links to both |
| R10 | "wall time is roughly on par with C or slightly faster, and peak memory is about 40% lower" | README.md:56-57 | SUPPORTED | Wall-time geomean 0.93 over 52 workloads; Rust/C RSS geomean 0.61 | — |
| R11 | "`cargo test -p cudd` … about a minute" / "under a minute" | README.md:64, cudd-rs/README.md:202 | STALE | Re-measured: 229 tests, about 87 s of test time after a 54 s compile | Fixed: "about 1.5 minutes after compiling"; the cudd-rs README keeps the old timing as history and adds the new one |
| R12 | "it has 345 now" (workspace tests) | cudd-rs/README.md:201 | STALE | PROGRESS.md, spec3 merge: "359/359 (60 ignored)" | Fixed: 359 passed and 60 ignored, with the reason for the ignores |
| R13 | "independent integrator agent had re-run the gates" before every merge | README.md:48, 73-75 | SUPPORTED | PROGRESS integration log; the defects and spec3 merges (02:46-02:48) also have integrator entries | — |
| R14 | Package counts 256/256, 130/139, 198/206, 142/142, 77/77, 140/140, 103/105, 111/111, 449/496 | cudd-rs/README.md:131-139, lib.rs:149-158 | SUPPORTED | `api/coverage.py` output, identical | — |
| R15 | C file lists per package: cuddLCache under Core; cuddRead under ADDs (lib.rs); cuddUtil whole under Core (lib.rs) | cudd-rs/README.md:131, lib.rs:149,153 | WRONG (minor) | `api_map.csv` `wp` column: cuddLCache 25 rows G5, cuddRead 2 rows G5, cuddUtil 21 P0 / 52 G1 / 1 G3. The counts were already right | Fixed: rows moved; "cuddUtil (part)" in Core and BDD operations |
| R16 | "all 21 methods" (BDD reordering) | cudd-rs/README.md:134, lib.rs:152 | SUPPORTED | `Cudd_ReorderingType` has 22 values; 21 without `CUDD_REORDER_SAME` | — |
| R17 | testobj "all 602 filtered lines", testmulti = multi.out, testcudd 319/319, testextra 31/31, nanotrav 13/13 | cudd-rs/README.md:139-140, lib.rs:158-159 | SUPPORTED | PROGRESS.md:277, 284, 342, 615, 633; integration log for spec3: nanotrav golden 13/13 | — |
| R18 | capi "468/468 functions" | cudd-rs/README.md:141 | SUPPORTED | `capi/gen/coverage.txt`: "cudd.h public functions: 468; generated 376, manual 92, stub 0" | — |
| R19 | capi: same output for the C programs | cudd-rs/README.md:141 | OVERCLAIM (scope) | as R3. Same output does not show memory safety: on unmerged trans-v2-audit6, valgrind found a realloc heap overflow in capi (SYNTH_UPDATE) | Fixed: "7 project-written C test programs" and "Tested, not proven memory-safe: the crate's FFI code is `unsafe`" |
| R20 | Bench: "results and counters equal to C" | cudd-rs/README.md:165-167 | OVERCLAIM | RESULTS.md: image:40:gc is "results (counters differ)"; C varies between runs there | Fixed: results equal; counters equal except image:40:gc |
| R21 | Oracle tests "run `Cudd_DebugCheck`/`Cudd_CheckKeys` after every test" | cudd-rs/README.md:154-156 | SUPPORTED (sampled) | `common::assert_invariants` is called from per-file `finish()` helpers (e.g. oracle_g1b.rs:26-30) | — |
| R22 | Ported testdddmp, testmtr, testst | cudd-rs/README.md:157-159 | SUPPORTED | `cudd/tests/dddmp_testdddmp.rs`, `support_mtr.rs`, `support_st.rs` | — |
| R23 | "line-by-line port" | lib.rs:12 | OVERCLAIM | DESIGN.md and both READMEs say "function by function". Handles, arenas and owned Vecs replace C memory code (8 + 2 + 9 rows not ported) | Fixed: "function-by-function port" |
| R24 | Printing functions "produce the same text as C" | lib.rs:92-93 | OVERCLAIM | Same as R4 (DumpDot/DumpBlif node names) | Fixed: "except for address-dependent node names" |
| R25 | `Cudd_bddIsVar(!x)` returns 0 | lib.rs:179 | SUPPORTED | api.rs:198-200; PROGRESS.md:772 | — |
| R26 | C quirks kept: SplitSet leak, addResidue, dddmp constant-one deref | lib.rs:180-184 | SUPPORTED | PROGRESS.md:948, 983, 995 | — |
| R27 | "Running out of memory aborts the process … MMalloc-returns-NULL paths are kept but unreachable" | lib.rs:133-135 | SUPPORTED for this tree | trans-v2-panic (unmerged) turns some aborts into CUDD_MEMORY_OUT; revisit when it merges | — (pending) |
| R28 | Kani proofs | README.md:27 | SUPPORTED | verif/REPORT.md:6-7: the harnesses are in-crate (`verif_kani.rs`, `cfg(kani)`) plus the standalone C-vs-Rust `verif/` crate. Unlike Verus (deduct, unmerged), they are not over copies of the code | — |
| R29 | All links and paths in README.md, cudd-rs/README.md and lib.rs | — | SUPPORTED | All 21 targets checked exist (DESIGN_OBJ.md, CORE_API.md, MUTATION_REPORT.md, AMBIGUITIES.md, golden.py, run_diff.sh, run_upstream.sh, obj_testmulti.rs, review.md, LICENSEs, …) | — |
| E1 | "Subagents cannot write report files (a harness restriction)" | EXPERIMENT.md:173-174 | OVERCLAIM | MANAGER.md:267 confirms the early rule. But spec3 wrote spec/REPORT.md updates (d72286a, 3d71063), defects wrote C_DEFECTS.md, and synth wrote VERIFICATION.md | Fixed: "told not to … unless the task asks for the file"; later briefs named the report as a deliverable |
| E2 | "Docs drift: `cudd-rs/README.md` still calls ZDD reordering 'in progress'" | EXPERIMENT.md:182-183 | STALE | Fixed by synth in 8b41221 | Fixed: past tense, citing 8b41221 |
| E3 | 37 merges up to 01:42; 6 holds on 5 branches; 64 merges audited; budget 06:05; about 40 agents; disk 36→54 GB, 23 GB, 12 GB, 9,120 files | EXPERIMENT.md | SUPPORTED | journal/integrator.md:22, 45; MANAGER.md:8, 162, 229, 323, 419, 476; MANAGER roster has 47 rows, including fix-up rounds | — |
| E4 | "five auditors (audit, audit2, auditz, auditr, audit5)" | EXPERIMENT.md:50 | SUPPORTED for this tree | audit6, audit7, auditc2, auditn, meta, usable, sweep and mut2 were launched later and are pending (SYNTH_UPDATE) | — (SYNTH round) |
| E5 | "hook-list walk fixed 3 times" | EXPERIMENT.md:149 | SUPPORTED for this tree | PENDING_FIXES: stress, audit, auditz. SYNTH_UPDATE says 4 | — (SYNTH round) |
| D1 | "111 of them also have a standalone C reproducer" | C_DEFECTS.md:5 | WRONG | 112 `cdNNN_*` files (107 .c, 5 .cc); 111 pass and 1 (CD-111) is skipped | Fixed |
| D2 | "a fresh reproducer was written for it" (every defect) | C_DEFECTS.md:18 | OVERCLAIM | 9 entries have none (see R8) | Fixed: "for each one that can be triggered (112 of 121)" |
| D3 | trans-v2-spec3 tests marked "(unmerged)" | C_DEFECTS.md:16, 74 and 16 entries | STALE | spec3 merged in 8190c57; all cited tests exist in `spec-vs-c/tests/*.rs` | Fixed: paths on trans-v2, no "(unmerged)"; panic stays unmerged |
| D4 | "Each entry names the Rust test that pins the choice" | C_DEFECTS.md:74 | OVERCLAIM | CD-086 and CD-112 say "no dedicated test" | Fixed: "Most entries …", and the ignored strict pins are explained |
| D5 | 121 defects; severity 15/39/67; status 111/7/3; category counts; "Last run: 111 passed, 0 failed, 1 skipped" | C_DEFECTS.md:43, 126-128 | SUPPORTED | Recounted from the summary table; 19 reproducers re-run | — |
| D6 | Entries CD-004, 013, 023, 041, 045, 049, 050, 051, 061, 062, 064, 077, 080, 086, 095, 097, 111, 112, 121 | C_DEFECTS.md | SUPPORTED | The reproducer passes (CD-111 skipped as documented), the src_c line says what is claimed, and the named Rust test or code location exists | — |
| D7 | CD-044 "memory-out only, unreachable in Rust"; CD-089 NOT REPRODUCED | C_DEFECTS.md | STALE (known) | audit5 / SYNTH_UPDATE | — (SYNTH round) |
| B1 | "about 9% faster … over 28 workloads is 0.91" (headline) | bench/RESULTS.md:3-6 | STALE | Pass 2 (same file, :280, :353): 0.93 over 52 workloads; recomputed (0.90^28·0.97^24)^(1/52) ≈ 0.93 | Fixed: "about 7% faster … 0.93 over all 52", with the pass-1 history kept |
| B2 | "Results agree with C on every workload" plus "behaviour identical" | RESULTS.md:12-13 | OVERCLAIM (implied counters) | image:40:gc hard counters differ | Fixed: names the counter exception |
| B3 | "about 40% less peak memory everywhere" | RESULTS.md:268-269 | OVERCLAIM | autodyn-win3:12 is −18%; the pass-2 range is −18% to −46%; the geomean is 0.61 | Fixed: "18% to 46% less (about 40% in the geometric mean)" |
| B4 | "provably unchanged on these workloads" | RESULTS.md:256 | OVERCLAIM | Fingerprint equality over finitely many runs | Fixed: "bit-identical fingerprints; a test over these runs, not a proof" |
| B5 | nanotrav "not on trans-v2" | RESULTS.md:311-313 | STALE | `cudd-rs/nanotrav/` is on trans-v2 | Fixed: dated |
| B6 | "queens:11 and sift:13 the least (5%)" | RESULTS.md:160-161 | WRONG (minor) | queens:11 0.94 (6%), random:32 0.94 | Fixed |
| B7 | "nodes/s 1.00x to 1.35x C's" | RESULTS.md:116 | UNSUPPORTED in the doc | Not tabulated; comes from `cudd-bench suite` output | Fixed: "(not reproduced here)" |
| B8 | "Rust is faster than C on most of them already" (pass 2, before) | RESULTS.md:268 | OVERCLAIM (slight) | 13 of 24 below 1.00 | Fixed: "about half" |
| B9 | 16% faster (geomean 0.84), up to 34%; 1.3x instructions (1.31); node 20 B, cache entry 16 B | RESULTS.md | SUPPORTED | Recomputed 0.837; mult-bad:12 0.66; `cudd_int.rs` struct sizes | — |
| V1 | Inputs table: spec3 and defects "done, not merged" | VERIFICATION.md:23, 25 | STALE | Merged 8190c57 and 2a58e8f (PROGRESS.md:570, 584) | Fixed |
| V2 | "Every package passed method 1, 2 and (where they exist) 3 before merging" | VERIFICATION.md:99-100 | OVERCLAIM | `difftest/src/ops_*` exist only for core, support and G1-G6; X-cpp, nanotrav, capi and ergo have no lockstep difftest | Fixed: "Every C-library package (core, support, G1-G6) … The object layer, nanotrav and the C ABI were gated by golden outputs and C-program diffs" |
| V3 | "Results, DagSize, text and the hard counters are strict" | VERIFICATION.md:152 | OVERCLAIM | `difftest/src/lib.rs:1009-1045` | Fixed: hard counters strict until the first cache divergence, in the soft-rule harnesses |
| V4 | "COMMON.md rule since 22:30. **Every difftest** uses this shared rule" | VERIFICATION.md:165 | WRONG | `check_counters_soft` is used only by ops_g1b, ops_g5 and minus_termination_g3. ops_g3.rs:1059, g1a ADD-restrict and g4a use `keys - dead` (the measure the integrator rejected). Core, g1a BDD, g2 (ops_g2.rs:487-490), g4b and g6 are fully strict | Fixed: names which suites use what |
| V5 | "After a cache divergence, the keys and dead counts are no longer compared … CheckZeroRef, size and order still are" | VERIFICATION.md:208-209 | OVERCLAIM (understates the loss) | lib.rs:1033-1043: slots, minDead, GC count, peak and memory are dropped too | Fixed |
| V6 | spec "233 items … 228 names; AMBIGUITIES 122 entries, 21 open" | VERIFICATION.md:299-300, 322, 628 | STALE | spec/REPORT.md §2: 320 items, 330 names; AMBIGUITIES: 170 entries, 27 at least partly open | Fixed |
| V7 | "272 names and 92,015 cases; C fails 35, Rust 33"; spec3 pending paragraph (410 / 123,455) | VERIFICATION.md:303-309 | STALE | spec/REPORT.md §3.1 total row: 433 / 127,997; C 58, Rust 56 | Fixed, but see disputed item 1 (the REPORT's category rows sum to 432 / 127,357 / Rust 55) |
| V8 | Sanitizers: "every defect flagged under the harnesses was already known; 2 were new" | VERIFICATION.md:330-331 | WRONG (self-contradiction) | verif-san/REPORT.md marks Inequality and st_strhash "(b) NEW" | Fixed: "every other defect …" |
| V9 | "the harnesses produced 50 … signatures, from 22 distinct C defects" | VERIFICATION.md:329 | OVERCLAIM | 9 of the 22 appear only in the unguarded `known-defects.c` probes | Fixed: "the harnesses and the unguarded probes together" |
| V10 | capi: "`unsafe` is confined to this crate" | VERIFICATION.md:278 | OVERCLAIM (minor) | `unsafe` also appears in difftest, support-difftest, spec-vs-c, bench and verif (FFI test crates); `cudd` has none | Fixed: "Among the library crates …", plus "Identical output does not show that the FFI code is memory-safe" |
| V11 | Kani "C ≡ Rust **for all inputs** … **12** harnesses" | VERIFICATION.md:454 | WRONG | verif/REPORT.md: 10 C≡Rust harnesses verified (ddhash ×2, posn2, posn3, prime, apa ×5), each within stated bounds (p < 2^8, 2-digit numbers); the division ones timed out | Fixed: "for all inputs within the stated bounds: 10 harnesses" |
| V12 | Kani "Findings: 2 C defects" | VERIFICATION.md:463 | OVERCLAIM (minor) | verif/REPORT.md:50: the Cudd_Prime wrap was found by code review; "Kani cannot reach it" | Fixed |
| V13 | Verus: "annotated copies … token-compares … 183 VCs … covers a copy of one function, not the manager" | VERIFICATION.md:476-489 | SUPPORTED (scope stated correctly) | deduct journal and REPORT (unmerged); round 2 (261 VCs) is pending for SYNTH | — |
| V14 | P-01 "(pending: trans-v2-defects)"; P-14 "**pending**: trans-v2-spec3 (b4aa101)" | VERIFICATION.md:539, 552 | STALE | Both merged | Fixed |
| V15 | "12 bugs fixed on trans-v2 (P-01 to P-12); 6 more on unmerged branches" | VERIFICATION.md:559 | STALE | P-14 is merged (8190c57) | Fixed: 13 merged, 5 unmerged |
| V16 | (d) C defects "pending: trans-v2-defects (not yet merged)" | VERIFICATION.md:589 | STALE | 2a58e8f | Fixed, with a link |
| V17 | Risks 9 and 10, lesson 7: the DumpBlif collision is unmerged; README stale | VERIFICATION.md:653-656, 773 | STALE | b4aa101 and 8b41221 are in the tree | Fixed |
| V18 | "345 tests on trans-v2 at 08e76c6"; ignored tests not explained | VERIFICATION.md:670 | STALE / UNSUPPORTED (missing) | spec3 merge: 359 passed, 60 ignored = 55 strict spec tests + 4 child-process helpers + `reorder_g2::debug_groups` | Fixed |
| V19 | Difftest scale table, mutation, golden, C-ABI line counts, fault injection, integrator, sanitizer make check, C-defect counts, 2025 numbers, upstream 774ee84 | VERIFICATION.md | SUPPORTED | Traced to PROGRESS.md, MUTATION_REPORT.md, capi/gen/coverage.txt, verif-san/REPORT.md, review.md, journals | — |
| V20 | All relative links and paths in VERIFICATION.md | — | SUPPORTED | All resolve | — |

## Verdict counts

70 rows. Some rows group several numbers that share their evidence.

| Verdict | Rows |
|---|---|
| SUPPORTED (including "for this tree" and "sampled") | 23 |
| OVERCLAIM | 24 |
| STALE (including D7, already queued for SYNTH, and V18, which is also UNSUPPORTED) | 16 |
| WRONG | 6 |
| UNSUPPORTED | 1 |

Every OVERCLAIM, WRONG, UNSUPPORTED and STALE row is fixed on `trans-v2-review2` in doc-only commits, except D7. D7
(CD-044, CD-089) is left for the SYNTH round.

## Disputed and judgement-call items for the manager

1. **spec/REPORT.md §3.1 does not add up.** The total row says 433 names, 127,997 cases, C 58 failing and Rust 56. The
   category rows sum to 432, 127,357, 58 and 55. The pre-spec3 table had the same gap (rows 271 / 91,375 vs total
   272 / 92,015). `rust_port.rs` documents 3 C-only differences, so Rust = C − 3 = 55 is more plausible. VERIFICATION.md
   now quotes the total row and names the discrepancy. One `cargo run --release -p spec-vs-c --bin conformance` settles
   it (not run here, to save build time).
   **Resolved (SYNTH, 04:15):** SPEC3 re-ran the conformance run and corrected the REPORT on trans-v2-spec4 9edf869:
   432 distinct names, 127,997 cases, C 58 and Rust 55. The rows sum to 434 because two names are each in two
   categories. VERIFICATION.md now quotes these numbers without the caveat.
2. **The `keys - dead` harnesses** (G3 odd seeds, g1a ADD-restrict, g4a) still use the live measure that the
   integrator rejected for flakefix as GC-timing dependent. The docs now say so; whether to migrate them to
   `check_counters_soft` is a code decision.
3. **The title of the root README.** I replaced "a verified safe-Rust port" with "a safe-Rust port of CUDD, tested
   against the C original". If the project wants to keep "verified" in the sense of "checked by a verification
   campaign", qualify it ("verified by differential testing").
4. **"Faithful" with documented deviations.** I kept "faithful" (DESIGN.md defines it, and the deviations are listed).
   lib.rs line 1 still says "A faithful, 100% safe Rust port". "100% safe" holds for the `cudd` crate only; the
   workspace's `cudd-capi` is `unsafe`.
5. **C ABI memory safety.** No doc claimed it, and "unsafe only there" is accurate. The valgrind-found realloc heap
   overflow (trans-v2-audit6, unmerged) should be added to VERIFICATION.md's port-bug table when it merges. I added
   "tested, not proven memory-safe" to the README row and to VERIFICATION §4.
6. **EXPERIMENT.md "Subagents cannot write report files".** I softened it to a default rule that briefs can override,
   based on spec3, defects and synth writing their reports. If the harness restriction really was absolute for the
   early agents, the manager may prefer the original wording plus "later agents were authorised".
7. **"Every CUDD package is ported"** (VERIFICATION.md:57) is true per package, but 66 rows are unported (allocation
   helpers, `util_pipefork`, 47 C++ rows of which 41 are aliasing limits). Left as is; consider "the few unported
   rows are listed in README.md".
8. **Rediscovery counts** (VERIFICATION.md:568, 759; EXPERIMENT.md:149) say 4 rediscoveries and "3 times" for the
   hook walk. With P-17 (AUDIT2) and the 4th hook-walk find (SYNTH_UPDATE) they become 5 and 4. Left for the SYNTH round.
9. **C_DEFECTS "Corrections: 5 earlier claims"** (VERIFICATION.md:616). C_DEFECTS lists 7 entries, of which 5 are true
   corrections. Borderline; left.
10. **C_DEFECTS pins that are ignored tests.** Several entries are "pinned" by strict `spec-vs-c` tests that are
    `#[ignore]`d because they fail on C by design. I added one explanatory sentence. The manager may prefer to mark
    each such pin "(ignored; fails on C)".
11. **The bench RSS claim** "about 40% lower, thanks to smaller nodes" is a plausible causal explanation (20 B vs
    32 B nodes, 16 B vs 32 B cache entries), not a measured attribution. Left.
