# AUDIT5 journal (append-only)

Role: line-by-line C vs Rust audit of G5 (cuddApprox, SubsetHB, SubsetSP, Decomp, Split,
Export, Priority, Apa printing/counting, ZddUtil export) and G6 (dddmp/), hunting rare-path
divergences. Worktree .temp/wt/audit5, branch trans-v2-audit5. Scratch .temp/scratch-audit5/.
Status line (keep current): DONE (audit, tests, gates; awaiting integrator).

## 2026-12-14 02:18 UTC
Plan: G5 first (priority order of brief), then G6. For each suspected divergence a minimal
lockstep test in difftest/tests/audit5_*.rs; fixes as `core-fix:` commits. PROGRESS.md and
C_DEFECTS.md read only at the end.

## 2026-12-14 03:34 UTC
G5 side-by-side audit finished (raw C source, including #ifdef DD_DEBUG / #if 0 blocks):
cuddApprox.c 20/20, cuddSubsetHB.c 12/12, cuddSubsetSP.c 11/11, cuddDecomp.c 18/18,
cuddSplit.c 5/5, cuddExport.c 8 (DumpBlif, DumpBlifBody, DumpDot, DumpFactoredForm,
FactoredFormString, ddDoDumpBlif, ddDoDumpFactoredForm, ddDoFactoredFormString),
cuddPriority.c 5 (Cudd_bddClosestCube, cuddBddClosestCube, separateCube, createResult,
cuddMinHammingDistRecur), cuddApa.c printing/counting 10, cuddZddUtil.c 4 (zddDumpDot,
zp2, zdd_print_minterm_aux, zddPrintCoverAux). 93 functions. No port divergence found:
control flow, conditions, side-effect order, ref/deref on failure paths and format strings
match. St-table order: only Cudd_DumpDot / Cudd_zddDumpDot depend on it (documented).
G6 (forked sub-audit): ~75 dddmp functions, no port divergence; 14 byte-for-byte lockstep
tests in difftest/tests/audit5_g6.rs; dddmp_g6 sweep with salt 4242 passes.

Rare-path coverage added: difftest/tests/audit5_g5.rs runs the G5 sweep with automatic
sifting (both sides) so the reordered-retry loops of the G5 procedures execute (about 250
reorderings in C per 40 seeds; also passes with salts 77, 4242, 9001). run_g5_setup in
ops_g5.rs (setup hook + maps over generated core/G5 ops, sequence unchanged).

Findings (all C defects reproduced faithfully by the port; no port bug, so no core-fix):
1. cuddDecomp.c:1881-1889 BuildConjuncts h2==NULL path derefs factorsNv->g/factorsNnv->h a
   second time. C_DEFECTS CD-044 says memory-out only / unreachable in Rust, but a
   reordering reaches it: seed 323 salt 9001 step 990 (GenConjDecomp) -> DebugCheck fails
   on both sides (ref 4294967295); salt 77 seed 326 -> C aborts in GC 9 steps later.
   Regression test gen_conj_decomp_double_deref_under_reordering.
2. Autodyn with nextDyn > live keys but live < 10: spurious NULL, error NO_ERROR,
   maxReorderings decremented (CD-012, already documented). Test
   autodyn_below_minsize_spurious_null.
3. Raw Mtr_MakeGroup group tree (difftest Op::Tree(0)) + autodyn: ddGroupSiftingDown
   (cuddGroup.c:1310) loops forever, C and Rust at the same step (seed 308 salt 77).
   CD-089 says NOT REPRODUCED; this is a reproduction. Sweep maps Op::Tree away.
4. Known UB, port panics on index: SubsetSP pathLengthArray[numVars+1] when numVars < path
   lengths (caller error); dddmpLoad.c:735/859 invconvertids[-1] with MATCHPERMIDS into a
   smaller manager; dddmpLoadCnf.c:123 (CD-106, fixed in port). Split 1U<<index (index >=
   32) mimicked with wrapping_shl.

Lessons: comment-stripping filters also hide #ifdef DD_DEBUG blocks; read raw source before
claiming a missing print. Without ptrace, a SIGUSR1 handler calling backtrace_symbols_fd
(watchdog thread) gives native backtraces of a hung test. Run the Rust side first to tell
a port hang from a C hang.
Status: audit done; gates running.

## 2026-12-14 03:43 UTC
Gates: build --workspace --all-targets 0 warnings; test --workspace --exclude difftest 284
passed; release difftest 78 passed at default and CUDD_DIFFTEST_SALT=5150; audit5_g5 also
passes with salts 77, 4242, 9001; cargo doc -p difftest 0 warnings. PROGRESS row V-audit5 and
log line added. Then cargo clean.
