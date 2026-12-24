# C defects of CUDD 3.0.0, round 2: re-verification of the late-audit candidates

This file holds the round-2 results of the defect agent. They are to be folded into `C_DEFECTS.md`.

- **What was checked:** the 26 provisional candidates CD-122 to CD-147 of SYNTH's addendum (`trans-v2-synth`, "Addendum:
  late-audit candidates"). Each was checked against the C source and the reference libcudd with a standalone reproducer,
  using the same standard as CD-001 to CD-121.
- **Duplicate checks:**
  - each candidate against the round-1 catalogue;
  - the 14 C-side items of STRESS item by item (SYNTH had only mapped them by reading);
  - AUDITC2's second trigger of CD-087.
- **New IDs:** STRESS gave four new candidates, CD-148 to CD-151. These IDs continue SYNTH's numbering and are
  provisional until the fold.

Date: 2026-12-14 (04:40-05:40 UTC). Branch `trans-v2-defects2`, from trans-v2 4cec0b9.

## Reproducing

```
CD_OUT=/path/to/scratch cudd-rs/c_defects/run_all.sh cd12 cd13 cd14 cd15 cd044b cd086b cd087b
c_defects/build-c-debug.sh OUT && CUDD_DEBUG_PREFIX=OUT cudd-rs/c_defects/run_all.sh cd136   # DD_DEBUG build
```

**run_all.sh changes:**
- **New `debug` build kind:** it links the `-DDD_DEBUG` library built by `c_defects/build-c-debug.sh`. When
  `CUDD_DEBUG_PREFIX` is unset, those reproducers are skipped.
- **Last run:** 32 passed, 0 failed, 2 skipped. The two skipped reproducers are the not-reproduced probes CD-148 and
  CD-150, kept as evidence.

**Dependencies:**
- **valgrind:** some reproducers drive the C nanotrav, testcudd or testdddmp binaries of `.temp/cbuild` under it
  (CD-137, CD-141, CD-142 b, CD-143).
- **Sanitizer build:** memory-error reproducers use `.temp/cinstall-san`.

**Pinning tests of the port:** 20 new tests, all passing with no warnings:
- `cudd/tests/c_defects_r2_f1.rs` (8);
- `cudd/tests/c_defects_r2_f2.rs` (3);
- `cudd/tests/c_defects_r2_f4.rs` (2);
- `ctests/tests/c_defects_r2_f3.rs` (3);
- `nanotrav/tests/c_defects_r2_f3.rs` (4).

Other entries cite existing tests: on trans-v2 by path, on unmerged branches marked "(unmerged)".

## Counts

*Update 2026-12-14 (CATFIX, from the upstream reports):* CD-140's memset part is now VERIFIED (malloc injection in
its upstream report), so round 2 has 27 VERIFIED; CD-127, CD-136, CD-143 and CD-151 got corrections in their entries.
Round 3 (CD-152 to CD-163, at the end of this file) adds 10 new VERIFIED defects (0 high, 1 medium, 9 low) and 2
duplicates (CD-161 of CD-119, CD-163 of CD-132); its 12 reproducers pass (`run_all.sh cd152 ... cd163`: 12 passed,
0 failed). CD-164, CD-165 and CD-166 were added on 2026-12-23 (VERIFIED, medium). CD-167 to CD-171 were added on 2026-12-24 (VERIFIED, medium). Overall totals are in C_DEFECTS.md "Counts". The text
below is the round-2 state.

**SYNTH's 26 candidates (CD-122 to CD-147):**
- **24 VERIFIED.**
- **1 DUPLICATE:** CD-131 is CD-130's rule applied to the root.
- **1 REFUTED:** CD-140's use after free is not real, because `FREE` sets the pointer to NULL. Its memset-before-NULL-check
  part is SOURCE-ONLY.
- **0 not reached.**
- **Sub-items:**
  - CD-124 (c) was refuted here as port-only. That was wrong: C does the same (see the entry, corrected 2026-12-23).
  - CD-124 (a) is re-scoped: an unknown `.mode` byte makes C call `cuddRef(NULL)`. Signedness was not the issue.
  - CD-142 (d) was not reproduced: the read stays inside the array.

**STRESS's 14 C-side items:**
- 10 are duplicates of catalogued defects. Of these, CD-044 (two sites), CD-086 and CD-087 now have extra reproducers.
- 2 are new and verified: CD-149 (`Cudd_addResidue` leaks `var`) and CD-151 (LCache one-key resize uses the wrong hash).
- 2 are new but were not reproduced then: CD-148 and CD-150 (CD-150 was reproduced on 2026-12-24).
- SYNTH's mapping was right except for one row: the NonSimCompose-reordering item is not CD-145, which is a leak. It is
  CD-148, and STRESS's crash there is CD-046.

**AUDITC2's vetoing pre-GC hook:** a duplicate of CD-087, now with a reproducer (SIGSEGV).

**Severity of the 26 verified new defects** (24 from SYNTH plus CD-149 and CD-151): 0 high, 5 medium, 21 low.
- Medium: CD-122, CD-126, CD-130, CD-132 and CD-135.
- Low: mostly misuse, failure paths, test programs and nanotrav.

**Corrections to the candidates:**
- **CD-124 (a):** the real defect is that unknown modes are accepted and the loader then calls `cuddRef(NULL)`.
- **CD-130:** the ZDD-sifting hang that AUDITZ reported does not happen in the minimal scenario. The stale `low` and the
  split FIXED group do.
- **CD-133:** for 29 variables the overflow is caught by UBSan, then the out-of-memory handler exits. For 30 to 32
  variables the size wraps to a positive, too-small allocation.
- **CD-134:** `Cudd_SetZddTree` has the same use after free.
- **CD-044:** its `cuddConjunctsAux` site is in fact `BuildConjuncts`.

## Summary table

| ID | Title | C location | Category | Severity | Verdict (round 2) | Port | Reproducer |
|---|---|---|---|---|---|---|---|
| [CD-122](#cd-122) | Dddmp load with DDDMP_VAR_MATCHPERMIDS into a manager with fewer levels writes invconvertids[-1] | `src_c/dddmp/dddmpLoad.c:733-736` | memory safety | medium | VERIFIED | defined behaviour for UB | `cd122_dddmp_matchpermids_smaller.c` |
| [CD-123](#cd-123) | SubsetShortPaths / SupersetShortPaths write past pathLengthArray when numVars is below a path length | `src_c/cudd/cuddSubsetSP.c:315` | memory safety | low | VERIFIED | defined behaviour for UB | `cd123_shortpaths_numvars_small.c` |
| [CD-124](#cd-124) | dddmp loaders: unknown `.mode` byte dereferences a NULL root; CNF clause buffer overflow; CNF ids of 2^30 and more are written negative | `(a) `src_c/dddmp/dddmpLoad.c:1316`` | memory safety | low | VERIFIED (a, b, c) | (a, b) fixed in the port; (c) kept faithful | `cd124_dddmp_unknown_mode.c, cd124_dddmp_cnf_clause_buffer.c` |
| [CD-125](#cd-125) | Cudd_Init never initialises dd->hooks: Cudd_ReadApplicationHook on a fresh manager returns heap garbage | `src_c/cudd/cuddTable.c:348` | memory safety | low | VERIFIED | fixed in the port | `cd125_init_hooks_uninitialised.c` |
| [CD-126](#cd-126) | Cudd_SolveEqn leaks the partial solutions G[j] when the recursion fails (retried after a reordering) | `src_c/cudd/cuddSolve.c:222-289` | ref leak | medium | VERIFIED | kept faithful | `cd126_solveeqn_leak_reorder.c` |
| [CD-127](#cd-127) | Cudd_SubsetWithMaskVars: unchecked NULL from Cudd_Cofactor/Cudd_Support (SIGSEGV); weight[] overflow with more mask variables than manager variables | `src_c/cudd/cuddUtil.c:1701-1702` | crash | low | VERIFIED | fixed in the port | `cd127_subsetmask_unchecked.c` |
| [CD-128](#cd-128) | Cudd_ApaPrintExponential drops the leading digit when rounding carries past it (9999999 prints "e+06") | `src_c/cudd/cuddApa.c:713-722` | wrong result | low | VERIFIED | kept faithful | `cd128_apa_exponential_carry.c` |
| [CD-129](#cd-129) | Mtr_MakeGroup for an existing group nests a duplicate group instead of returning it | `src_c/mtr/mtrGroup.c:203-207` | doc mismatch | low | VERIFIED | kept faithful | `c_defects/repro/cd129_mtr_makegroup_duplicate.c` |
| [CD-130](#cd-130) | bddFixTree (after ZDD reordering with BDD realignment) sets group lows from the creation index: stale tree, root past the last level, next BDD sifting splits groups | `src_c/cudd/cuddReorder.c:1946-1964` | wrong result | medium | VERIFIED | kept faithful | `c_defects/repro/cd130_bdd_fix_tree_stale_low.c` |
| [CD-131](#cd-131) | (duplicate of CD-130) bddFixTree/zddFixTree recompute the root's low: root above level 0 and past size, Cudd_PrintGroupedOrder reads invperm out of range | `src_c/cudd/cuddReorder.c:1946-1964` | memory safety | low | DUPLICATE of CD-130 | trans-v2: the port panics on the index in `Cudd_PrintGroupedOrder` | `c_defects/repro/cd130_bdd_fix_tree_stale_low.c` |
| [CD-132](#cd-132) | RANDOM, ANNEALING and GENETIC reordering loop forever on a one-level range; RANDOM_PIVOT swaps a non-existent level | `src_c/cudd/cuddReorder.c:609-612` | crash | medium | VERIFIED | kept faithful | `c_defects/repro/cd132_one_level_range_random_hang.c` |
| [CD-133](#cd-133) | cuddExact getMatrix: cols * rows overflows int for 29 or more variables | `src_c/cudd/cuddExact.c:411` | UB | low | VERIFIED | trans-v2: panics on the overflow in debug builds, tries a ~10 GB allocation in release | `c_defects/repro/cd133_exact_matrix_size_overflow.c` |
| [CD-134](#cd-134) | Cudd_SetTree(dd, Cudd_ReadTree(dd)) frees the tree it then keeps (use after free); same in Cudd_SetZddTree | `src_c/cudd/cuddAPI.c:2399-2405` | memory safety | low | VERIFIED | defined behaviour for UB | `c_defects/repro/cd134_settree_same_tree_uaf.c` |
| [CD-135](#cd-135) | Cudd_EpdCountMinterm / Cudd_EpdPrintMinterm of an ADD with a background (zero) leaf abort in EpdMultiply | `src_c/cudd/cuddUtil.c:3637-3653` | crash | medium | VERIFIED | fixed in the port on trans-v2-cov | `cd135_epd_minterm_zero_leaf.c` |
| [CD-136](#cd-136) | DD_DEBUG assertion keys - isolated == size of ddPermuteWindow3/4 fails after linear sifting | `src_c/cudd/cuddWindow.c:396-398` | accounting | low | VERIFIED (-DDD_DEBUG build) | trans-v2: kept as `debug_assert!` | `c_defects/repro/cd136_window3_debug_assert_after_linear.c` |
| [CD-137](#cd-137) | nanotrav Ntr_getStateCube uses uninitialised sink-state characters for an empty or short sink file | `src_c/nanotrav/ntr.c:1469-1474` | memory safety | low | VERIFIED | defined behaviour for UB | `cd137_nanotrav_getstatecube_uninit.c` |
| [CD-138](#cd-138) | nanotrav Bellman-Ford shortest paths stop one round early and report a spurious "Negative cycle" | `src_c/nanotrav/ntrShort.c:303-305` | wrong result | low | VERIFIED | kept faithful | `cd138_nanotrav_bellman_bound.c` |
| [CD-139](#cd-139) | nanotrav Bnet_bddDump writes past its outputs array when a latch input is also a primary output | `src_c/nanotrav/bnet.c:856-860` | memory safety | low | VERIFIED | defined behaviour for UB | `cd139_nanotrav_bdddump_outputs_overflow.c` |
| [CD-140](#cd-140) | nanotrav Bnet_ReadNetwork: read of the freed savestring (refuted); memset before the NULL check (verified by malloc injection) | `src_c/nanotrav/bnet.c:405` | memory safety | low | REFUTED (use after free); VERIFIED (memset of a NULL ALLOC, 2026-12-14 upstream report) | n/a for the refuted part | `cd140_nanotrav_readnetwork_savestring.c` |
| [CD-141](#cd-141) | nanotrav -f <options file> leaves argv[0] of the new argument vector uninitialised and prints it | `src_c/nanotrav/main.c:1066-1067` | UB | low | VERIFIED | defined behaviour for UB | `cd141_nanotrav_optfile_argv0.c` |
| [CD-142](#cd-142) | testcudd: -d - closes stdout; uninitialised m/n after a failed read; Cudd_Ref(NULL) in testHamming (testXor item not reproduced) | `src_c/cudd/testcudd.c:609-611` | crash | low | VERIFIED (a, b, c); NOT REPRODUCED (d) | Rust testcudd: | `cd142_testcudd_defects.c` |
| [CD-143](#cd-143) | testdddmp "bc": unchecked sscanf("%d-%d") leaves vi0/vi1 uninitialised and sizes an allocation with them | `src_c/dddmp/testdddmp.c:571-572` | UB | low | VERIFIED | the testdddmp port | `cd143_testdddmp_sscanf_uninit.c` |
| [CD-144](#cd-144) | Cudd_bddConstrainDecomp leaks the components already computed when the decomposition fails | `src_c/cudd/cuddGenCof.c:362-368` | ref leak | low | VERIFIED | kept faithful | `cd144_constraindecomp_failure_leak.c` |
| [CD-145](#cd-145) | Cudd_addNonSimCompose leaks the cube when building the replacement relation fails | `src_c/cudd/cuddCompose.c:698-711` | ref leak | low | VERIFIED | kept faithful | `cd145_nonsimcompose_failure_leak.c` |
| [CD-146](#cd-146) | cuddAddIteRecur takes cuddT/cuddE of a constant condition that is not 0 or 1 | `src_c/cudd/cuddAddIte.c:484-486` | memory safety | low | VERIFIED | defined behaviour for UB | `cd146_addite_nonbinary_condition.c` |
| [CD-147](#cd-147) | Cudd_bddSetPairIndex does not check pairIndex; lazy sifting then reads perm[pairIndex] out of bounds | `src_c/cudd/cuddAPI.c:4462-4471` | memory safety | low | VERIFIED | defined behaviour for UB | `cd147_setpairindex_unchecked.c` |
| [CD-148](#cd-148) | cuddAddNonSimComposeRecur calls Cudd_addIthVar, whose retry loop absorbs a reordering (suspected) | `src_c/cudd/cuddCompose.c:1494` | wrong result | low | NOT REPRODUCED | see entry | - |
| [CD-149](#cd-149) | Cudd_addResidue does not release its projection function when Cudd_addIte fails | `src_c/cudd/cuddAddWalsh.c:213-224` | ref leak | low | VERIFIED | kept faithful | `cd149_addresidue_failure_leaks_var.c` |
| [CD-150](#cd-150) | Cudd_DumpDDcal gives two nodes the same name when a reordering starts inside it | `src_c/cudd/cuddExport.c:745-771` | wrong result | medium | VERIFIED | C-style layer: kept faithful; object layer: fixed (no automatic reordering during the call) | `cd150_dumpddcal_mask_before_reorder.c` |
| [CD-151](#cd-151) | One-key local hash tables lose entries on resize (rehash uses ddLCHash2(k,k), lookups use ddLCHash1(k)) | `src_c/cudd/cuddLCache.c:1346` | accounting | low | VERIFIED | kept faithful | `cd151_lcache_resize_onekey_hash.c` |
| [CD-152](#cd-152) | EpdNormalize treats subnormal doubles as normal: EpdPow2(n < -1022) and EpdConvert(subnormal) are wrong by orders of magnitude | `src_c/epd/epd.c:802-816` | wrong result | low | VERIFIED | kept faithful | `cd152_epd_normalize_subnormal.c` |
| [CD-153](#cd-153) | The epd NaN tests recognise only the negative default NaN: EpdConvert(+NaN) gives 2.696540e+308, EpdGetString of a raw +NaN fails an assertion | `src_c/epd/epd.c:1021-1034` | wrong result | low | VERIFIED | kept faithful | `cd153_epd_positive_nan.c` |
| [CD-154](#cd-154) | Cudd_addResidue's sanity check uses `&&` (n < 1 && m < 2): m = 0 divides by zero, odd negative n dereferences NULL, n = 0 returns a constant | `src_c/cudd/cuddAddWalsh.c:154` | crash | low | VERIFIED | kept faithful (check); panics instead of SIGFPE | `cd154_addresidue_sanity_check.c` |
| [CD-155](#cd-155) | Cudd_DebugCheck crashes in debugFindParent when the node with a reference-count error is a constant | `src_c/cudd/cuddCheck.c:767` | crash | low | VERIFIED | fixed in the port | `cd155_debugcheck_constant_ref_error.c` |
| [CD-156](#cd-156) | A failed CNF load frees the caller's root-array variable (DDDMP_FREE(rootsPtrPtr) instead of rootsPtr) | `src_c/dddmp/dddmpLoadCnf.c:1070` | memory safety | medium | VERIFIED | fixed in the port | `cd156_dddmp_loadcnf_free_caller_var.c` |
| [CD-157](#cd-157) | Dddmp_cuddBddDisplayBinary leaks its input and output FILEs on every error | `src_c/dddmp/dddmpDbg.c:93-148` | ref leak | low | VERIFIED | fixed in the port | `cd157_dddmp_displaybinary_fd_leak.c` |
| [CD-158](#cd-158) | `make install` installs neither mtr.h nor the util.h / config.h that the installed dddmp.h includes; cudd.h hides the group-tree API behind `#ifdef MTR_H_` | `src_c/Makefile.am:3-8` | other | low | VERIFIED | not applicable (no install step) | `cd158_install_missing_headers.c` |
| [CD-159](#cd-159) | DD_NON_CONSTANT, a documented return value of four public functions, is not in cudd.h; Cudd_IsConstant on it dereferences NULL | `src_c/cudd/cuddInt.h:90` | doc mismatch | low | VERIFIED | fixed in the port (public `DD_NON_CONSTANT`) | `cd159_non_constant_not_public.c` |
| [CD-160](#cd-160) | testdddmp reads file names with fgets(..., 80): `make check` dddmp tests 2 and 4 fail when the source tree is at a long path | `src_c/dddmp/testdddmp.c:2281` | other | low | VERIFIED | kept faithful (test port) | `cd160_testdddmp_long_path.c` |
| [CD-161](#cd-161) | (duplicate of CD-119) `nanotrav -f` without a file name passes argv[argc] (NULL) to fopen and to printf %s | `src_c/nanotrav/main.c:625-626` | UB | low | DUPLICATE of CD-119 (missed site; reproduced) | defined behaviour (same message) | `cd161_nanotrav_f_without_file.c` |
| [CD-162](#cd-162) | cuddExact's checkSymmInfo compares an absolute level with a relative one: symmetry pruning is lost when the range does not start at level 0 | `src_c/cudd/cuddExact.c:934` | other | low | VERIFIED (performance only) | kept faithful | `cd162_exact_symm_prune_lower.c` |
| [CD-163](#cd-163) | (duplicate of CD-132) ANNEALING never returns on one variable with a group of size 2 | `src_c/cudd/cuddAnneal.c:172-175` | crash | medium | DUPLICATE of CD-132 (reproduced) | kept faithful | `cd163_annealing_one_var_group_of_two.c` |
| [CD-164](#cd-164) | The subset, superset and gen-decomposition functions return wrong results after linear sifting; Cudd_SubsetCompress crashes | `src_c/cudd/cuddSubsetSP.c:1500-1505` | wrong result | medium | VERIFIED | C-style layer: kept faithful (panics instead of the crash); object layer: `Err(InvalidArg)` | `cd164_subset_after_linear_sifting.c` |
| [CD-165](#cd-165) | Cudd_addOuterSum returns a wrong ADD, or crashes, when a reordering starts in its inner Cudd_addApply | `src_c/cudd/cuddMatMult.c:646` | wrong result | medium | VERIFIED | C-style layer: kept faithful (never crashes); the object layer does not offer the operation | `cd165_outer_sum_reordering.c` |
| [CD-166](#cd-166) | Cudd_bddMakePrime fails, returns a cube that is not prime, or crashes when a reordering starts inside it | `src_c/cudd/cuddSat.c:976-1000` | wrong result | medium | VERIFIED | C-style layer: kept faithful; object layer: fixed (no automatic reordering during the call) | `cd166_make_prime_reordering.c` |
| [CD-167](#cd-167) | The BDD and ADD stores generate variable names that overflow a 10-byte buffer or are given to two variables | `src_c/dddmp/dddmpStoreBdd.c:437-468` | memory safety | medium | VERIFIED | no overflow; duplicate names kept faithful | `cd167_dddmp_dummy_name_overflow.c` |
| [CD-168](#cd-168) | The dddmp header readers read past a list when its count comes later or changes, and use a NULL header after an error | `src_c/dddmp/dddmpLoad.c:1334-1425` | memory safety | medium | VERIFIED | defined behaviour (missing entries read as 0, a bad header fails) | `cd168_dddmp_header_list_before_count.c` |
| [CD-169](#cd-169) | The dddmp loaders use the id lists of the header without checking that they exist and are in range | `src_c/dddmp/dddmpLoad.c:690-1160` | memory safety | medium | VERIFIED | no memory error possible; cases not checked one by one | `cd169_dddmp_header_ids_unchecked.c` |
| [CD-170](#cd-170) | The dddmp loaders read words of any length into a stack buffer of 500 characters | `src_c/dddmp/dddmpUtil.c:237` | memory safety | medium | VERIFIED | can't happen | `cd170_dddmp_long_word_overflow.c` |
| [CD-171](#cd-171) | After a failed Cudd_bddIthVar the node counters are too high, and the next garbage collection aborts | `src_c/cudd/cuddTable.c:2793-2810` | accounting | medium | VERIFIED | fixed in the port | `cd171_ithvar_failure_counters.c` |

## STRESS's C-side items

Source: `trans-v2-stress:cudd-rs/journal/stress.md` "Findings" (14 rows) and PROGRESS "V-stress".
SYNTH's mapping was a reading only; each row below was checked against the C source and, where noted, re-run.

| # | STRESS item | Verdict | CD id | Evidence |
|---|---|---|---|---|
| 1 | GC veto inside reordering (`ddReorderPreprocess`, cuddReorder.c:1783) | DUPLICATE (verified) | CD-087 | same unchecked `cuddGarbageCollect`; new reproducer `cd087b_gc_veto_inside_reordering.c`: SIGSEGV with a vetoing pre-GC hook, control clean. SYNTH's mapping correct |
| 2 | `Cudd_addResidue` leaks var (cuddAddWalsh.c:215-224) | NEW, VERIFIED | CD-149 | `cd149_addresidue_failure_leaks_var.c`: 103 of 106 injected failures leak 1 reference. Not CD-048 (TC bug) |
| 3 | `addWalshInt` u/t typo (cuddAddWalsh.c:357-365) | DUPLICATE (now reproduced) | CD-044 | `cd044b_failure_paths_fault_injection.c` (a): 2 SIGSEGV in 15 injected failures |
| 4 | `Cudd_SolveEqn` leaks G[j] on retry (cuddSolve.c:122-125) | DUPLICATE | CD-126 | same leak as AUDIT6 (verified by fork r2f1, `cd126_solveeqn_leak_reorder.c`) |
| 5 | addMinus/negate reordering (dead counter underflow) | DUPLICATE | CD-045 | same site cuddAddApply.c:318; round-1 reproducer `cd045_addapply_terminal_null.c` (SIGSEGV) |
| 6 | `cuddAddPermuteRecur` leak (cuddCompose.c:1077) | DUPLICATE | CD-058 | same site and mechanism |
| 7 | NonSimCompose swallows reordering (Cudd_addIthVar inside the recursion, cuddCompose.c:1494) | NOT REPRODUCED (new candidate) | CD-148 | mechanism real in the source; 82 runs with a reordering inside the call stayed correct. STRESS's C crash is explained by CD-046: a probe without the lastsub guard crashed 64/150 only because sifting moved an unsubstituted variable above a substituted one. Not CD-145 (leak) |
| 8 | Squeeze NULL (cuddGenCof.c ~2063/2086) | DUPLICATE | CD-044 | same c-remap sites; not re-run here (round-1 probe with autodyn did not reach it; STRESS reached it under linear sifting via SupersetCompress) |
| 9 | CharToVect clean-up (cuddGenCof.c:502-504) | DUPLICATE | CD-035 | same site; round-1 reproducer crashes C |
| 10 | DumpDDcal mask (cuddExport.c:745-759 before :771) | NOT REPRODUCED (new candidate) | CD-150 | ordering defect real; 121 runs with a reordering inside the dump, 0 name collisions |
| 11 | BuildConjuncts double deref (cuddDecomp.c:1881-1886) | DUPLICATE (now reproduced) | CD-044 | `cd044b` (b): 6 SIGSEGV + 104 corrupt managers in 436 injected failures of `Cudd_bddGenConjDecomp`. CD-044 names the function wrongly (cuddConjunctsAux; it is BuildConjuncts) |
| 12 | `cuddUniqueConst` key drift (cuddTable.c:1570-1574) | DUPLICATE | CD-003 | same site |
| 13 | LCache one-key resize hash (cuddLCache.c:1346) | NEW, VERIFIED | CD-151 | `cd151_lcache_resize_onekey_hash.c`: 128 of 200 entries not found after resizes |
| 14 | Linear-sifting preconditions | DUPLICATE root cause (verified) | CD-086 | `cd086b_linear_sifting_projection_functions.c`: `Cudd_bddIthVar(3)`, `(4)` are not variable nodes after LINEAR (DagSize 3). Extend CD-086 |

Quirks listed by STRESS (not separate defects):
- autodyn with fewer than 10 live nodes returns NULL without an error code: CD-012;
- a vetoed reordering does the same (`reordered = 2`, cuddTable.c:1201): same NULL-without-error behaviour as CD-012, a second trigger;
- `Cudd_BddToAdd` never calls the timeout handler (cuddBridge.c:318): minor inconsistency, not catalogued.

Summary: 14 items -> 2 new verified (CD-149, CD-151), 2 new candidates not reproduced (CD-148, CD-150),
10 duplicates (CD-003, CD-035, CD-044 x3, CD-045, CD-058, CD-086, CD-087, CD-126), of which CD-044 (two sites),
CD-086 and CD-087 got new reproducers. SYNTH's "likely duplicates" were all correct except that NonSimCompose's
reordering item is not CD-145 (CD-145 is a leak).

## Additions to round-1 entries

**CD-087 — second trigger: a vetoing pre-GC hook (AUDITC2, STRESS).** Verdict: DUPLICATE of CD-087 (same root
cause: `ddReorderPreprocess`, cuddReorder.c:1783, and also cuddReorder.c:1227, cuddZddReord.c:340/1343, ignore a
failed `cuddGarbageCollect`; here it fails because a pre-GC hook returns 0, cuddTable.c:769-772). Reproducer
`c_defects/repro/cd087b_gc_veto_inside_reordering.c` (plain): 10 variables, 5081 dead of 5301 keys, a pre-GC hook
returning 0, `Cudd_ReduceHeap(SIFT)`. Control (no hook): `Cudd_ReduceHeap(SIFT) -> 1, keys 215 dead 0`, DebugCheck 0.
With the veto: the child is `killed by signal 11 (Segmentation fault)` inside the reordering. AUDITC2 saw C's result
vary between runs (472 vs 496 keys; address-dependent). Port: kept faithful; pinned by
`trans-v2-stress:cudd-rs/difftest/tests/stress_hooks.rs::c_bug_gc_veto_inside_reordering` (unmerged);
`trans-v2-auditc2:cudd-rs/difftest/tests/audit_core_c2.rs` does not compare it (address-dependent).

**CD-086 — second consequence: linear sifting breaks "variable" preconditions (STRESS "linear-sifting
preconditions").** Verdict: DUPLICATE of CD-086 (same root cause: `cuddLinearInPlace` rewrites the projection
functions `dd->vars[i]`). Reproducer `c_defects/repro/cd086b_linear_sifting_projection_functions.c` (plain): after
`Cudd_ReduceHeap(LINEAR)` on h = (x0^x3)(x1^x4) + x2x5, `Cudd_bddIthVar(3)` and `Cudd_bddIthVar(4)` have
`Cudd_bddIsVar = 0, DagSize = 3`. Every function that expects a variable or a cube of variables from
`Cudd_bddIthVar` then gets an XOR: STRESS lists `Cudd_Support` (its "does not reorder" comment), SubsetWithMaskVars
(cuddUtil.c:1719), SolveEqn (cuddSolve.c:213, out of bounds; the port panics on a bounds check in solve.rs),
MaximallyExpand, and SplitSet (`mintermsFromUniverse` recurses until the stack overflows, cuddSplit.c:564). Suggest
renaming CD-086 to "Linear sifting rewrites the projection functions" with both consequences.

**CD-044 — two sites now reproduced by fault injection (STRESS: addWalshInt u/t typo; BuildConjuncts double
deref).** Verdict: DUPLICATE of CD-044 (status can move from SOURCE-ONLY to partly VERIFIED). Reproducer
`c_defects/repro/cd044b_failure_paths_fault_injection.c` (plain; free list cut to k nodes + termination callback,
one child per k): (a) `Cudd_addWalsh(x, y, 4)`: `15 failing calls, 2 crashed` (SIGSEGV at k = 8; DebugCheck errors
after a failed ADD call are not counted because CD-003 also causes them); (b) `Cudd_bddGenConjDecomp` on a random
10-variable f: `436 failing calls, 6 crashed, 104 left DebugCheck errors` ("live node has dead children", ref
count errors), consistent with the double deref of `factorsNv->g` / `factorsNnv->h` (other failure paths of
cuddDecomp.c may contribute). Correction to CD-044's text: the site cuddDecomp.c:1882-1892 is in `BuildConjuncts`
(called by cuddConjunctsAux), not in cuddConjunctsAux itself. Port: fixed in the port for Walsh; the BuildConjuncts
double deref kept; `difftest/tests/fault_injection.rs` (trans-v2).

## Detailed entries

<a id="cd-122"></a>

### CD-122: Dddmp load with DDDMP_VAR_MATCHPERMIDS into a manager with fewer levels writes invconvertids[-1]

- **C location:** `src_c/dddmp/dddmpLoad.c:733-736` (`convertids[..] = Cudd_ReadInvPerm(ddMgr, Hdr->permids[i])`, -1 not checked), `:859-861` (`invconvertids[convertids[i]] = i`)
- **Category / severity:** memory safety / medium
- **Status:** VERIFIED — `c_defects/repro/cd122_dddmp_matchpermids_smaller.c` (san)
- **Verdict (round 2):** VERIFIED (new; not covered by CD-107, which is about ids read from the file: here the file is valid and the manager is smaller)
- **Found by:** AUDIT5 (trans-v2-audit5 journal, finding 4; `difftest/tests/audit5_g6.rs` avoids the case)
- **Trigger:** f = x3 stored in text mode from a 4-variable manager, loaded with `DDDMP_VAR_MATCHPERMIDS` into a 2-variable manager
- **Expected:** the load fails cleanly (or creates the missing levels); no access outside `invconvertids`
- **Actual (libcudd 3.0.0, 2026-12-14):** `AddressSanitizer: heap-buffer-overflow ... WRITE of size 4 ... in DddmpCuddDdArrayLoad dddmpLoad.c:860`, 4 bytes before the `invconvertids` block (`Cudd_ReadInvPerm(dd, 3)` = -1)
- **Port:** defined behaviour for UB: the port panics on the index (`index out of bounds`, cudd/src/dddmp/load.rs:550); pinned by `cudd/tests/c_defects_r2_f1.rs::cd122_matchpermids_into_smaller_manager_panics`
- **Suggested fix:** check `Cudd_ReadInvPerm` for -1 and fail with "variable position not in manager" (or create the levels)
- **Upstream report:** [upstream_reports/CD-122.md](upstream_reports/CD-122.md)

<a id="cd-123"></a>

### CD-123: SubsetShortPaths / SupersetShortPaths write past pathLengthArray when numVars is below a path length

- **C location:** `src_c/cudd/cuddSubsetSP.c:315` (`ALLOC(unsigned int, numVars+1)`), `:936-945` (`CreateBotDist`: `pathLengthArray[len]++/--`); doc `:170-174`
- **Category / severity:** memory safety / low
- **Status:** VERIFIED — `c_defects/repro/cd123_shortpaths_numvars_small.c` (san)
- **Verdict (round 2):** VERIFIED (new; CD-090/CD-091 are different ShortPaths bugs). Caller error in the sense of spec P-3 (numVars below the support size), but the doc only says numVars "should be as close as possible to the size of the support"
- **Found by:** AUDIT5 (trans-v2-audit5 journal, finding 4); V-panic listed the same precondition for the obj layer
- **Trigger:** f = x0 & x1 & ... & x7 (one path of length 8), `Cudd_SubsetShortPaths(dd, f, 2, 4, 0)`
- **Expected:** a subset of f, or NULL with an error code; no out-of-bounds access
- **Actual (libcudd 3.0.0, 2026-12-14):** `AddressSanitizer: heap-buffer-overflow ... READ of size 4 ... in CreateBotDist cuddSubsetSP.c:945` (array of 3 entries indexed by path lengths up to 8)
- **Port:** defined behaviour for UB: the port panics on the index (cudd/src/cudd/subset_sp.rs:495); the obj layer rejects such num_vars (trans-v2-panic, unmerged); pinned by `cudd/tests/c_defects_r2_f1.rs::cd123_short_paths_num_vars_below_path_length_panics`
- **Suggested fix:** size the array by the support size (or `max(numVars, Cudd_SupportSize(f))`) or return NULL with CUDD_INVALID_ARG
- **Upstream report:** [upstream_reports/CD-123.md](upstream_reports/CD-123.md)

<a id="cd-124"></a>

### CD-124: dddmp loaders: unknown `.mode` byte dereferences a NULL root; CNF clause buffer overflow; CNF ids of 2^30 and more are written negative

- **C location:** (a) `src_c/dddmp/dddmpLoad.c:1316` (`Hdr->mode = buf[0]`, unchecked), `:890` (`switch (mode)` without default), `:1108` (`cuddRef` of the NULL root); (b) `src_c/dddmp/dddmpLoadCnf.c:802` (`clause = DDDMP_ALLOC(int, 2*Hdr->nVarsCnf+1)`), `:832` (`clause[j++] = var`, no bound)
- **Category / severity:** memory safety / low
- **Status:** (a) VERIFIED — `c_defects/repro/cd124_dddmp_unknown_mode.c` (plain); (b) VERIFIED — `c_defects/repro/cd124_dddmp_cnf_clause_buffer.c` (san); (c) VERIFIED on 2026-12-23 — `difftest/tests/audit5_g6.rs::cnf_store_large_ids` (C and Rust side by side)
- **Verdict (round 2):** split into three sub-items. (a) `.mode` "character signedness": the signedness is irrelevant; the real C defect is that any `.mode` other than `A`/`B` is accepted with DDDMP_MODE_DEFAULT and crashes the loader: VERIFIED (re-scoped). (b) CNF clause buffer: VERIFIED (same class as CD-107, "loaders trust the file", but a different site). (c) CNF ids >= 2^30: round 2 refuted this as port-only, because C keeps `id << 1` in a pointer-sized field. **Corrected on 2026-12-23:** `DddmpSetVisitedCnf` and `DddmpClearVisitedCnf` (`dddmpNodeCnf.c:359`, `:489`) cast that field to `int`, so C reads these ids back negative and writes clauses with wrong signs (`--1073741821 0`). The port writes byte-identical files. Low severity: it needs ids or an `idInitial` of 2^30 or more. The casts are still in cuddorg/dddmp 4c9e9e1
- **Found by:** AUDIT5 (SYNTH summary of its dddmp notes); re-scoped here
- **Trigger:** (a) store f = x0 & x2 in text mode, change `.mode A` to `.mode X` (or byte 0xC1), load with DDDMP_MODE_DEFAULT; (b) a CNF file with header `p cnf 1 1` and the clause `1 1 1 1 1 0` loaded with `Dddmp_cuddBddLoadCnf` (Dddmp_Assert is compiled out without DDDMP_DEBUG)
- **Expected:** (a) the load fails ("unknown mode"); (b) the clause is read (duplicate literals are legal DIMACS) or the file is rejected
- **Actual (libcudd 3.0.0, 2026-12-14):** (a) `.mode byte 0x58: child killed by signal 11`, same for 0xc1 (ASan: `SEGV ... dddmpLoad.c:1108`, UBSan: member access within null pointer); (b) `AddressSanitizer: heap-buffer-overflow ... in DddmpReadCnfClauses dddmpLoadCnf.c:833`
- **Port:** (a) fixed in the port: the load returns `None`, pinned by `cudd/tests/c_defects_r2_f1.rs::cd124_unknown_mode_byte_fails_the_load`; (b) fixed in the port (the clause vector grows), pinned by `cudd/tests/c_defects_r2_f1.rs::cd124_cnf_clause_with_repeated_literals_loads`; (c) kept faithful, pinned by `difftest/tests/audit5_g6.rs::cnf_store_large_ids`
- **Suggested fix:** (a) reject a header mode other than A/B; (b) bound `j` by the buffer size (or grow it)
- **Upstream report:** [upstream_reports/CD-124.md](upstream_reports/CD-124.md)

<a id="cd-125"></a>

### CD-125: Cudd_Init never initialises dd->hooks: Cudd_ReadApplicationHook on a fresh manager returns heap garbage

- **C location:** `src_c/cudd/cuddTable.c:348` (`unique = ALLOC(DdManager,1)`, `hooks` never set; no other assignment than `Cudd_SetApplicationHook`), `src_c/cudd/cuddAPI.c:3945`
- **Category / severity:** memory safety / low
- **Status:** VERIFIED — `c_defects/repro/cd125_init_hooks_uninitialised.c` (plain)
- **Verdict (round 2):** VERIFIED (new)
- **Found by:** AUDIT6 (trans-v2-audit6, valgrind on `capi/ctests/t_audit6.c`)
- **Trigger:** fill a freed heap block of `sizeof(DdManager)` (1056) bytes with 0xA5, then `Cudd_Init` (glibc returns the same block) and `Cudd_ReadApplicationHook`
- **Expected:** NULL (no hook has been set)
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd_ReadApplicationHook(fresh manager) = 0xa5a5a5a5a5a5a5a5`; valgrind on a plain Cudd_Init + read reports "Conditional jump or move depends on uninitialised value(s)"
- **Port:** fixed in the port (the hook is an `Option`, `None` at creation; the C ABI shim returns NULL); pinned by `cudd/tests/c_defects_r2_f1.rs::cd125_fresh_manager_has_no_application_hook` and `trans-v2-audit6:cudd-rs/capi/tests/audit6.rs` (unmerged)
- **Suggested fix:** `unique->hooks = NULL;` in cuddInitTable
- **Upstream report:** [upstream_reports/CD-125.md](upstream_reports/CD-125.md)

<a id="cd-126"></a>

### CD-126: Cudd_SolveEqn leaks the partial solutions G[j] when the recursion fails (retried after a reordering)

- **C location:** `src_c/cudd/cuddSolve.c:222-289` (failure returns of `cuddSolveEqnRecur` release Fm1/Fn/Fv/Fvbar/w/T but not `G[i+1..n-1]`, set at :294), retry loop `:123-126`
- **Category / severity:** ref leak / medium
- **Status:** VERIFIED — `c_defects/repro/cd126_solveeqn_leak_reorder.c` (plain)
- **Verdict (round 2):** VERIFIED (new; STRESS reported the same leak, merged here)
- **Found by:** AUDIT6 (trans-v2-audit6, `capi/ctests/t_audit6.c`); STRESS (trans-v2-stress); merged duplicates: both
- **Trigger:** 60 `Cudd_SolveEqn` calls on random F over 12 variables with 6 unknowns, sifting enabled and `Cudd_SetNextReordering(dd, 1)` before each call; the caller releases the result and every G[i]
- **Expected:** `Cudd_CheckZeroRef` = 0 after the loop (it is 0 without reordering)
- **Actual (libcudd 3.0.0, 2026-12-14):** `without reordering: CheckZeroRef = 0`; `with sifting: CheckZeroRef = 70 (reorderings 110)`
- **Port:** kept faithful (the port leaks exactly 70 too); pinned by `cudd/tests/c_defects_r2_f1.rs::cd126_solve_eqn_under_autodyn_leaks_like_c` and `trans-v2-audit6:cudd-rs/cudd/tests/obj_audit6.rs::solve_eqn_under_autodyn_leaks_partial_solutions` (ignored, unmerged)
- **Suggested fix:** on failure, release `G[j]` for j > i (and clear them) before returning NULL
- **Upstream report:** [upstream_reports/CD-126.md](upstream_reports/CD-126.md)

<a id="cd-127"></a>

### CD-127: Cudd_SubsetWithMaskVars: unchecked NULL from Cudd_Cofactor/Cudd_Support (SIGSEGV); weight[] overflow with more mask variables than manager variables

- **C location:** `src_c/cudd/cuddUtil.c:1701-1702` (`Cudd_Support`, `cuddRef` without check), `:1717-1726` (`Cudd_Cofactor`, `cuddRef` without check; `weight[i]` for i < mvars with `weight` of `dd->size` entries); added 2026-12-14 (upstream report, source reading): the `Cudd_Support` result is never used (computed and released at once), and the `Cudd_bddAnd` result at `:1833` is not checked for NULL either (not in the report's diff)
- **Category / severity:** crash / low
- **Status:** VERIFIED — `c_defects/repro/cd127_subsetmask_unchecked.c` (san)
- **Verdict (round 2):** VERIFIED. (a) the missing NULL checks are new; (b) the weight[] overflow comes from the same mask-position indexing as CD-033 (related, same line), listed here as a second effect
- **Found by:** AUDIT7 (trans-v2-audit7 PROGRESS, "New C defects")
- **Trigger:** (a) f = x0 | x1, `maskVars = {Cudd_ReadOne(dd)}`: `Cudd_Cofactor(f, 0)` fails ("Invalid restriction") and returns NULL; (b) 2-variable manager, `maskVars = {x0, x1, x0, x1}` (mvars = 4)
- **Expected:** NULL with an error code (invalid argument / out of memory); no access outside `weight`
- **Actual (libcudd 3.0.0, 2026-12-14):** (a) `runtime error: member access within null pointer` and `AddressSanitizer: SEGV ... cuddUtil.c:1724`; (b) `AddressSanitizer: heap-buffer-overflow ... cuddUtil.c:1720` and `:1725`. The upstream report also reproduces both in the plain build: (a) SIGSEGV, (b) a glibc abort
- **Port:** fixed in the port for (a): returns `None` (support/cofactor failures propagate), pinned by `cudd/tests/c_defects_r2_f1.rs::cd127_subset_with_mask_vars_constant_mask_is_none` and `trans-v2-audit7:cudd-rs/difftest/tests/audit7_util.rs::audit7_subset_with_mask_vars_out_of_nodes_rust_only` (unmerged); (b) the port panics on the index (defined behaviour for UB, per AUDIT7)
- **Suggested fix:** check every result for NULL; index `weight` by `maskVars[i]->index` (CD-033) and reject constants
- **Upstream report:** [upstream_reports/CD-127.md](upstream_reports/CD-127.md)

<a id="cd-128"></a>

### CD-128: Cudd_ApaPrintExponential drops the leading digit when rounding carries past it (9999999 prints "e+06")

- **C location:** `src_c/cudd/cuddApa.c:713-722` (carry added to `decimal[first-1]`, `first` not moved back), `:724-735` (printing from `first`)
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd128_apa_exponential_carry.c` (plain)
- **Verdict (round 2):** VERIFIED (new; CD-022 is a different bug in the same function, negative precision)
- **Found by:** AUDIT7 (trans-v2-audit7, `support-difftest/tests/audit7_support.rs`)
- **Trigger:** `Cudd_ApaPrintExponential(fp, 1, {9999999}, p)` for p = 1..6 (also reached through `Cudd_ApaPrintMintermExp` / `Cudd_PrintSummary` mode 1 for such counts; not exercised here)
- **Expected:** `1e+07` for every precision (the value rounds up to 10^7)
- **Actual (libcudd 3.0.0, 2026-12-14):** `precision 1: "e+06"` ... `precision 6: "e+06"` (returns 1 each time); 6 of 6 precisions wrong
- **Port:** kept faithful (prints `e+06`); pinned by `cudd/tests/c_defects_r2_f1.rs::cd128_apa_exponential_carry_like_c` and `trans-v2-audit7:cudd-rs/support-difftest/tests/audit7_support.rs::audit7_apa_exponential_carry_past_first_digit_matches_c` (unmerged)
- **Suggested fix:** after the carry loop, if `decimal[first-1]` became non-zero set `first--` and increase the exponent accordingly
- **Upstream report:** [upstream_reports/CD-128.md](upstream_reports/CD-128.md)

<a id="cd-129"></a>

### CD-129: Mtr_MakeGroup for an existing group nests a duplicate group instead of returning it

- **C location:** `src_c/mtr/mtrGroup.c:203-207` (`Mtr_MakeGroup`, contained-in-`first` case recurses into the existing group) and `:164-175` (leaf case allocates the duplicate); doc at `:128-129`
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd129_mtr_makegroup_duplicate.c` (plain)
- **Verdict (round 2):** VERIFIED
- **Found by:** AUDIT7 (trans-v2-audit7, Deviations/V-audit7; source + probe). Related to CD-019 (partial overlap accepted) and CD-089 (index unset); a different code path.
- **Trigger:** `t = Mtr_InitGroupTree(0, 8)`, then `Mtr_MakeGroup(t, 2, 3, MTR_DEFAULT)` twice.
- **Expected:** "If the group already exists, the pointer to its root is returned" (mtrGroup.c:128-129): the second call returns the first group.
- **Actual (libcudd 3.0.0, 2026-12-14):** `first call -> 0x...2e0 (low 2 size 3)`; `second call -> 0x...320 (low 2 size 3), parent is the first group`; tree `(0(2(2,4)4)7)`.
- **Port:** kept faithful; pinned by `cudd/tests/c_defects_r2_f2.rs::cd129_make_group_twice_nests_a_duplicate` (new)
- **Suggested fix:** In the contained case, return `first` when `low == first->low && size == first->size` (and likewise for root).
- **Upstream report:** [upstream_reports/CD-129.md](upstream_reports/CD-129.md)

<a id="cd-130"></a>

### CD-130: bddFixTree (after ZDD reordering with BDD realignment) sets group lows from the creation index: stale tree, root past the last level, next BDD sifting splits groups

- **C location:** `src_c/cudd/cuddReorder.c:1946-1964` (`bddFixTree`: `low = perm[index]`), called at `:1244` (`cuddBddAlignToZdd`); ZDD twin `src_c/cudd/cuddZddReord.c:1561-1579` (`zddFixTree`, called at `:345`)
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd130_bdd_fix_tree_stale_low.c` (plain)
- **Verdict (round 2):** VERIFIED
- **Found by:** AUDITZ round 2 (trans-v2-auditz, lockstep `realign_fix_tree_stale_low`); COV (trans-v2-cov) reported the root/PrintGroupedOrder symptom separately (CD-131, merged here). BDD-side twin of the zddFixTree note behind CD-082/CD-083.
- **Trigger:** 6 BDD variables, `Cudd_zddVarsFromBddVars(dd, 2)`, BDD tree (0,6) > {(0,3), (3,2) FIXED}, `Cudd_zddShuffleHeap` putting the ZDD pair of x1 above the pair of x0, `Cudd_bddRealignEnable`, `Cudd_zddReduceHeap(SIFT)`; then `Cudd_ReduceHeap(SIFT)`.
- **Expected:** After realignment each group's `low` is the top level of its variables (group {x0,x1,x2} at levels 0..2, root 0..5); later BDD sifting keeps groups contiguous.
- **Actual (libcudd 3.0.0, 2026-12-14):** BDD order `1 0 2 3 4 5`; tree `(low 1 size 6 index 0) > (low 1 size 3 index 0), (low 3 size 2 FIXED)`: group {x0,x1,x2} has low 1 although its top level is 0, the root spans levels 1..6 on a 6-variable manager; `Cudd_PrintGroupedOrder` prints `(((0,2,3),(3,4|F)0))` (reads `invperm[6]`); the next `Cudd_ReduceHeap(SIFT)` gives perm `3 0 2 1 4 5`: x3 moved into the {x0,x1,x2} block and the FIXED group {x3,x4} split (levels 0 and 4). AUDITZ also saw the following ZDD sifting loop forever in its scenario (not in this one).
- **Port:** kept faithful; pinned by `cudd/tests/c_defects_r2_f2.rs::cd130_bdd_fix_tree_leaves_a_stale_low` (new; same stale tree as C) and `trans-v2-auditz:cudd-rs/difftest/tests/auditz_zdd_reorder.rs::realign_fix_tree_stale_low` (unmerged, C lockstep)
- **Suggested fix:** Compute each group's `low` as the minimum level of its variables (or keep the BDD tree in sync with Mtr_ReorderGroups as BDD reordering does) instead of `perm[index]`.
- **Upstream report:** [upstream_reports/CD-130.md](upstream_reports/CD-130.md)

<a id="cd-131"></a>

### CD-131: (duplicate of CD-130) bddFixTree/zddFixTree recompute the root's low: root above level 0 and past size, Cudd_PrintGroupedOrder reads invperm out of range

- **C location:** `src_c/cudd/cuddReorder.c:1946-1964` (`bddFixTree`), `src_c/cudd/cuddZddReord.c:1561-1579` (`zddFixTree`); symptom in `src_c/mtr/mtrGroup.c` (`Mtr_PrintGroupedOrder`)
- **Category / severity:** memory safety / low
- **Status:** DUPLICATE of CD-130 — symptom shown by `c_defects/repro/cd130_bdd_fix_tree_stale_low.c`
- **Verdict (round 2):** DUPLICATE of CD-130
- **Found by:** COV (trans-v2-cov, Design issues: "bddFixTree / zddFixTree also recompute the ROOT group's low"). Same root cause as CD-130 (low = perm[index]); the root is just the outermost group.
- **Trigger:** The CD-130 scenario.
- **Expected:** The root group starts at level 0 and covers levels 0..size-1.
- **Actual (libcudd 3.0.0, 2026-12-14):** Root `(low 1 size 6)` on a 6-variable manager; `Cudd_PrintGroupedOrder` prints `(((0,2,3),(3,4|F)0))`: the trailing `0` is `invperm[6]`, past the variables (not caught by ASan because `invperm` is allocated with slack).
- **Port:** trans-v2: the port panics on the index in `Cudd_PrintGroupedOrder`; trans-v2-cov be22dd4 prints levels past `size` as the level (defined), pinned by `trans-v2-cov:cudd-rs/cudd/tests/print_grouped_order_past_size.rs::root_moved_by_bdd_fix_tree_prints_without_panic` (unmerged); stale tree itself pinned by `c_defects_r2_f2.rs::cd130_bdd_fix_tree_leaves_a_stale_low`
- **Suggested fix:** As CD-130 (keep the root at level 0).
- **Upstream report:** none written: DUPLICATE of CD-130; covered by [upstream_reports/CD-130.md](upstream_reports/CD-130.md)

<a id="cd-132"></a>

### CD-132: RANDOM, ANNEALING and GENETIC reordering loop forever on a one-level range; RANDOM_PIVOT swaps a non-existent level

- **C location:** `src_c/cudd/cuddReorder.c:609-612` (`cuddSwapping`: `do y = ... while (x == y)`), `:585-606` (RANDOM_PIVOT), `src_c/cudd/cuddAnneal.c:175` (`while (x == y)`), `src_c/cudd/cuddGenetic.c:776` (`while (cut1 == cut2)`); one-level range from `ddFindNodeHiLo` (`src_c/cudd/cuddGroup.c`, upper clamped to `size - 1`), `ddReorderChildren` guards only `upper == -1`
- **Category / severity:** crash / medium
- **Status:** VERIFIED — `c_defects/repro/cd132_one_level_range_random_hang.c` (plain; hangs observed in forked children with an alarm)
- **Verdict (round 2):** VERIFIED
- **Found by:** AUDITR (merged on trans-v2; PROGRESS Deviations/V-auditr, `difftest/tests/audit_reorder.rs`); PANIC (trans-v2-panic journal: fuzz_api salt 91003 seed 24, annealing spinning with nvars == 1 under a partly existing leaf group) is the same route (merged here). The trigger group is the CD-072 kind (group past the last variable); CD-073 is the window-method consequence of the same one-level range.
- **Trigger:** 4 variables, `Cudd_MakeTreeNode(dd, 3, 2, MTR_DEFAULT)` (levels 3..4, only level 3 exists), one BDD over x0, x1, x3, then `Cudd_ReduceHeap(dd, m, 0)` for m = RANDOM, ANNEALING, GENETIC, RANDOM_PIVOT.
- **Expected:** A one-level range needs no reordering: the methods return 1 at once (as SIFT does).
- **Actual (libcudd 3.0.0, 2026-12-14):** RANDOM, ANNEALING, GENETIC: `child did not finish within the alarm (hang)` (5 s each); RANDOM_PIVOT returns 1 after printing `Permutation corrupted: invperm[0] = 0 perm[0] = 2` (swap of level 3 with the non-existent level 4).
- **Port:** kept faithful (the port loops too); documented and excluded by `difftest/tests/audit_reorder.rs::one_level_partial_group` (RANDOM/RANDOM_PIVOT/ANNEALING/GENETIC not run there)
- **Suggested fix:** In ddReorderChildren (and cuddZddTreeSifting's twin) return 1 when `lower == upper`; or make the random draws require `upper > lower`.
- **Related:** CD-163 (2026-12-14) is the 1-variable form (group of size 2, ANNEALING), a duplicate of this entry with its own reproducer.
- **Upstream report:** [upstream_reports/CD-132.md](upstream_reports/CD-132.md)

<a id="cd-133"></a>

### CD-133: cuddExact getMatrix: cols * rows overflows int for 29 or more variables

- **C location:** `src_c/cudd/cuddExact.c:411` and `:414` (`getMatrix`: `cols*rows` in `int`), called at `:179`/`:185` with `getMaxBinomial(size - unused)` rows
- **Category / severity:** UB / low
- **Status:** VERIFIED — `c_defects/repro/cd133_exact_matrix_size_overflow.c` (san; UBSan)
- **Verdict (round 2):** VERIFIED
- **Found by:** AUDITR (merged on trans-v2; PROGRESS Deviations/V-auditr, source review). Related to CD-075 (other cuddExact memory bugs).
- **Trigger:** 29 variables all used (x0 & ... & x28), `Cudd_ReduceHeap(dd, CUDD_REORDER_EXACT, 0)`: rows = getMaxBinomial(29) = 77558760, cols = 29.
- **Expected:** Exact reordering of 29 variables is impractical, but the library should fail cleanly (return 0, CUDD_MEMORY_OUT) without UB.
- **Actual (libcudd 3.0.0, 2026-12-14):** UBSan: `cuddExact.c:411:13: runtime error: signed integer overflow: 29 * 77558760 cannot be represented in type 'int'`; the wrapped negative size becomes an allocation of 18446744065526498592 bytes and the default out-of-memory handler exits the process (`CUDD: out of memory allocating 18446744065526498592 bytes`, exit 1). For n = 30..32 the product wraps to a positive, too-small size (e.g. 358558304 entries instead of 4653525600), so the row pointers would run past the allocation (computed, not run: it needs ~5 GB).
- **Port:** trans-v2: panics on the overflow in debug builds, tries a ~10 GB allocation in release (AUDITR note); no dedicated test
- **Suggested fix:** Compute the size in `size_t` with an overflow check and fail with CUDD_MEMORY_OUT.
- **Upstream report:** [upstream_reports/CD-133.md](upstream_reports/CD-133.md)

<a id="cd-134"></a>

### CD-134: Cudd_SetTree(dd, Cudd_ReadTree(dd)) frees the tree it then keeps (use after free); same in Cudd_SetZddTree

- **C location:** `src_c/cudd/cuddAPI.c:2399-2405` (`Cudd_SetTree`: `Mtr_FreeTree(dd->tree)` without checking `tree != dd->tree`, then `fixVarTree(tree, ...)`), `:2462-2468` (`Cudd_SetZddTree`)
- **Category / severity:** memory safety / low
- **Status:** VERIFIED — `c_defects/repro/cd134_settree_same_tree_uaf.c` (san)
- **Verdict (round 2):** VERIFIED
- **Found by:** AUDITR (merged on trans-v2; source + probe).
- **Trigger:** `Cudd_MakeTreeNode(dd, 0, 2, MTR_DEFAULT)`; `Cudd_SetTree(dd, Cudd_ReadTree(dd))`.
- **Expected:** Setting the current tree again is a no-op (or documented as invalid).
- **Actual (libcudd 3.0.0, 2026-12-14):** ASan: `heap-use-after-free ... READ of size 4 in fixVarTree cuddAPI.c:4696` called from `Cudd_SetTree cuddAPI.c:2405`; freed by `Mtr_FreeTree` from `Cudd_SetTree cuddAPI.c:2400`. The manager keeps the dangling tree for later reorderings and frees it again in Cudd_Quit.
- **Port:** defined behaviour for UB (the freed arena slot is detected: panic "use of a freed MtrNode"); pinned by `cudd/tests/c_defects_r2_f2.rs::cd134_set_tree_with_its_own_tree_panics` (new)
- **Suggested fix:** `if (tree == dd->tree) { fixVarTree(...); return; }` before freeing (same for treeZ).
- **Upstream report:** [upstream_reports/CD-134.md](upstream_reports/CD-134.md)

<a id="cd-135"></a>

### CD-135: Cudd_EpdCountMinterm / Cudd_EpdPrintMinterm of an ADD with a background (zero) leaf abort in EpdMultiply

- **C location:** `src_c/cudd/cuddUtil.c:3637-3653` (`ddEpdCountMintermAux`: `EpdMakeZero` for the background leaf, then `EpdMultiply(&minT, 0.5)`); `src_c/epd/epd.c:172` (`EpdMultiply` assert)
- **Category / severity:** crash / medium
- **Verdict (round 2):** VERIFIED
- **Status:** VERIFIED — `c_defects/repro/cd135_epd_minterm_zero_leaf.c` (plain)
- **Found by:** COV round 2 (trans-v2-cov beedbe5); SYNTH addendum. Related to CD-021 (EpdCountMinterm(0) of a BDD gives a tiny non-zero), a different path: here an ADD leaf equal to the background becomes the EPD zero, whose exponent field is not EPD_MAX_BIN, and the next EpdMultiply/EpdAdd3 assertion fails.
- **Trigger:** `x = Cudd_addIthVar(dd, 0)` (a 0-1 ADD, leaves 1 and the background 0), `Cudd_EpdPrintMinterm(dd, x, 1)`. Every ADD with a zero leaf (every 0-1 ADD) hits it; BDDs never do.
- **Expected:** prints the minterm count 1 (of 2) and returns 1.
- **Actual (libcudd 3.0.0, 2026-12-14):** `epd.c:172: EpdMultiply: Assertion 'epd1->type.bits.exponent == EPD_MAX_BIN' failed.`, child killed by signal 6 (Aborted). In an NDEBUG build the zero would instead be normalised to a tiny non-zero number (see CD-021).
- **Port:** fixed in the port on trans-v2-cov (core-fix beedbe5: a zero half stays zero, only non-zero halves are added; exact counts); pinned by `trans-v2-cov:cudd-rs/cudd/tests/obj_cov.rs::epd_count_of_an_add_with_a_zero_leaf` (unmerged). On trans-v2 (4cec0b9) the port still follows C (debug builds panic on the EPD assertion).
- **Suggested fix:** return the EPD zero for the background leaf and skip `EpdMultiply`/`EpdAdd3` on zero halves (or make `EpdMultiply` accept zero).
- **Upstream report:** [upstream_reports/CD-135.md](upstream_reports/CD-135.md)

<a id="cd-136"></a>

### CD-136: DD_DEBUG assertion keys - isolated == size of ddPermuteWindow3/4 fails after linear sifting

- **C location:** `src_c/cudd/cuddWindow.c:396-398` (`ddPermuteWindow3`), `:795-797` (`ddPermuteWindow4`); root cause (upstream report, 2026-12-14): `table->isolated` drifts in `cuddSwapInPlace` (`src_c/cudd/cuddReorder.c:774-780`, `:1123-1125`), which re-examines only the two swapped projection functions; after linear sifting some `vars[i]` are no longer single-variable nodes (CD-086), so their reference counts change in swaps of other variables and the counter misses it
- **Category / severity:** accounting / low
- **Status:** VERIFIED with a -DDD_DEBUG libcudd — `c_defects/repro/cd136_window3_debug_assert_after_linear.c` (`//@ build: debug`: run with `CUDD_DEBUG_PREFIX` set to the output of `c_defects/build-c-debug.sh`; skipped otherwise)
- **Verdict (round 2):** VERIFIED (-DDD_DEBUG build)
- **Found by:** COV (trans-v2-cov, Design issues; seed 631755711118 of cov_reorder; COV built its own DD_DEBUG library). Re-checked here with a fresh -DDD_DEBUG build of the same sources (`c_defects/build-c-debug.sh`, 89 objects).
- **Trigger:** 8 variables, 4 random sums of 6 random cubes (LCG seed 1 in the reproducer), `Cudd_ReduceHeap(LINEAR_CONVERGE)`, then `Cudd_ReduceHeap(WINDOW3_CONV)`. Control: the same BDDs without the linear step.
- **Expected:** The DD_DEBUG invariants hold (C's own debug build does not abort on valid input).
- **Actual (libcudd 3.0.0, 2026-12-14):** Control: `WINDOW3_CONV -> 1`, normal exit. After linear sifting: `cuddWindow.c:397: ddPermuteWindow3: Assertion 'table->keys - table->isolated == (unsigned) size' failed.` (SIGABRT). 3 of the first 30 (seed, n) pairs of a sweep abort the same way. Release builds skip the check, so after linear sifting the window code's size bookkeeping (`keys - isolated`) and the actual table disagree.
- **Port:** trans-v2: kept as `debug_assert!` (window.rs:267, :432), so debug builds of the port panic like C's DD_DEBUG build and release builds behave like release C; trans-v2-cov 2e2f565 removes both asserts, pinned by `trans-v2-cov:cudd-rs/difftest/tests/cov_reorder.rs::bdd_window_after_linear_lockstep` (unmerged)
- **Suggested fix:** ~~Find why `isolated` changes across the window permutation after linear transforms (projection-function references from the linear step), or drop the assertion.~~ The cause is now known (see C location): recount `isolated` after linear sifting, or fix CD-086 so that `vars[i]` stay projection functions; design decision, options in the upstream report (no tested diff).
- **Upstream report:** [upstream_reports/CD-136.md](upstream_reports/CD-136.md)

<a id="cd-137"></a>

### CD-137: nanotrav Ntr_getStateCube uses uninitialised sink-state characters for an empty or short sink file

- **C location:** `src_c/nanotrav/ntr.c:1469-1474` (read loop stores `c[0]` also on EOF and breaks without a length check), `:1486` (echo), `:1496` (switch on `state[i]`)
- **Category / severity:** memory safety / low
- **Verdict (round 2):** VERIFIED
- **Status:** VERIFIED — `c_defects/repro/cd137_nanotrav_getstatecube_uninit.c` (plain, runs valgrind on cbuild/nanotrav/.libs/nanotrav)
- **Found by:** AUDITN (trans-v2-auditn journal, fork "mflow"); SYNTH addendum.
- **Trigger:** `nanotrav -p 1 -maxflow -sink empty.txt cnt_2.blif` (2 latches, empty sink file) and `-sink short.txt` holding `1` on a 3-latch network.
- **Expected:** the sink file is rejected, or every latch gets a defined value.
- **Actual (libcudd 3.0.0, 2026-12-14):** valgrind: `Conditional jump or move depends on uninitialised value(s)` at `Ntr_getStateCube (ntr.c:1496)` (2 reports per run, also at :1486); the echo shows `Sink(s): ` (empty) and `Sink(s): 11` (the stale `1` repeated, third latch uninitialised).
- **Port:** defined behaviour for UB (Rust nanotrav: the state buffer is initialised, same echo, no uninitialised read); pinned by `nanotrav/tests/c_defects_r2_f3.rs::empty_sink_file_is_defined` (new).
- **Suggested fix:** check that `nlatches` characters were read; do not store `c[0]` when `fscanf` returns EOF.
- **Upstream report:** [upstream_reports/CD-137.md](upstream_reports/CD-137.md)

<a id="cd-138"></a>

### CD-138: nanotrav Bellman-Ford shortest paths stop one round early and report a spurious "Negative cycle"

- **C location:** `src_c/nanotrav/ntrShort.c:303-305` (loop `i = 1 .. i < 2^vars`), `:340-343` (negative-cycle test when `i == 2^vars` and `diff` is not +inf)
- **Category / severity:** wrong result / low
- **Verdict (round 2):** VERIFIED
- **Status:** VERIFIED — `c_defects/repro/cd138_nanotrav_bellman_bound.c` (plain, runs cbuild/nanotrav/nanotrav)
- **Found by:** AUDITN (trans-v2-auditn journal); SYNTH addendum.
- **Trigger:** 2-bit counter `cnt_2.blif` (4 states in one chain from 00), `nanotrav -p 1 -shortpaths bellman cnt_2.blif`.
- **Expected:** no negative cycle (all arcs have weight 1); `Terminating after 4 iterations`.
- **Actual (libcudd 3.0.0, 2026-12-14):** `Negative cycle` with bellman; `floyd` and `square` on the same network, and bellman on a network whose states are all one arc from the initial state, report none. The loop runs 2^vars - 1 relaxation rounds; a longest shortest path of 2^vars - 1 arcs needs one more round to detect convergence.
- **Port:** kept faithful (Rust nanotrav prints the same `Negative cycle`); pinned by `nanotrav/tests/c_defects_r2_f3.rs::bellman_reports_the_spurious_negative_cycle_like_c` (new).
- **Suggested fix:** run up to `i <= 2^vars` relaxation rounds (n rounds plus the convergence check).
- **Upstream report:** [upstream_reports/CD-138.md](upstream_reports/CD-138.md)

<a id="cd-139"></a>

### CD-139: nanotrav Bnet_bddDump writes past its outputs array when a latch input is also a primary output

- **C location:** `src_c/nanotrav/bnet.c:856-860` (ALLOC `noutputs` entries), `:864-877` (stores `nlatches + npos` entries); `bnet.c:430-448` (Bnet_ReadNetwork counts such a signal once in `noutputs`)
- **Category / severity:** memory safety / low
- **Verdict (round 2):** VERIFIED
- **Status:** VERIFIED — `c_defects/repro/cd139_nanotrav_bdddump_outputs_overflow.c` (plain, runs the ASan build cbuild-san/nanotrav/.libs/nanotrav)
- **Found by:** AUDITN (trans-v2-auditn PROGRESS, bnet.c:864-877); SYNTH addendum.
- **Trigger:** `.outputs n0` plus `.latch n0 s0 0`, then `nanotrav -p 1 -dumpfile d.out po.blif` (any dump format).
- **Expected:** the output dumped once (or under both names), no out-of-bounds write.
- **Actual (libcudd 3.0.0, 2026-12-14):** ASan: `heap-buffer-overflow ... WRITE of size 8` in `Bnet_bddDump bnet.c:872`, the block allocated at `bnet.c:858`.
- **Port:** defined behaviour for UB (Rust nanotrav dumps normally); pinned by `nanotrav/tests/c_defects_r2_f3.rs::dump_with_latch_input_as_output` (new).
- **Suggested fix:** allocate `nlatches + npos` entries, or skip latch inputs already listed as outputs as Bnet_ReadNetwork does.
- **Upstream report:** [upstream_reports/CD-139.md](upstream_reports/CD-139.md)

<a id="cd-140"></a>

### CD-140: nanotrav Bnet_ReadNetwork: read of the freed savestring (refuted); memset before the NULL check (verified by malloc injection)

- **C location:** `src_c/nanotrav/bnet.c:405` (`if ((!savestring) || savestring[0] != '.')`), `src_c/util/util.h:172` (`#define FREE(obj) (free(obj), (obj) = 0)`); memset-before-check at `bnet.c:219-220` and `:321-322` only (corrected 2026-12-14 from the upstream report: at `:205-206` and `:280-281` the NULL test comes first)
- **Category / severity:** memory safety / low
- **Verdict (round 2):** REFUTED (use after free); SOURCE-ONLY (memset of a NULL ALLOC)
- **Status:** REFUTED (use after free); memset part VERIFIED (2026-12-14; was SOURCE-ONLY) by injected `malloc` failures, reproducer `inject.c` in [upstream_reports/CD-140.md](upstream_reports/CD-140.md) (`-Wl,--wrap=malloc`; not copied to `c_defects/repro/`; it needs an `MMoutOfMemory` handler that returns, since the default handler exits first). The refutation probe is `c_defects/repro/cd140_nanotrav_readnetwork_savestring.c` (plain, runs the ASan nanotrav; expects `CD-140 REFUTED`)
- **Found by:** AUDITN (trans-v2-auditn journal, "reads freed savestring after .inputs/.outputs/.exdc (line 405)"); SYNTH addendum.
- **Trigger:** a BLIF with two `.inputs`, two `.outputs`, `.wire_load_slope` and an `.exdc` section, read by the ASan build of nanotrav.
- **Expected:** (claim) a heap-use-after-free at bnet.c:405.
- **Actual (libcudd 3.0.0, 2026-12-14):** no ASan report, exit 0. CUDD's `FREE` macro sets the pointer to NULL, so after `FREE(savestring)` the test `!savestring` is true and nothing freed is read. The second half of the report is real: `newnode = ALLOC(BnetNode,1); memset(newnode, 0, ...); if (newnode == NULL) goto failure;` dereferences NULL when malloc fails (not reachable without allocation failure). The upstream report's injection crashes at `bnet.c:220` and `:321`; other crashes under the same injection come from other unchecked allocations of `Bnet_ReadNetwork` (listed in the report, not fixed by its diff).
- **Port:** n/a for the refuted part (Rust nanotrav uses owned strings); allocation failure aborts in Rust.
- **Suggested fix:** (memset part) test for NULL before the memset.
- **Upstream report:** [upstream_reports/CD-140.md](upstream_reports/CD-140.md)

<a id="cd-141"></a>

### CD-141: nanotrav -f <options file> leaves argv[0] of the new argument vector uninitialised and prints it

- **C location:** `src_c/nanotrav/main.c:1066-1067` (`slot = ALLOC(char *,1024); index = 1;`, slot[0] never set), `:1012-1014` (echo loop from `i = 0`)
- **Category / severity:** UB / low
- **Verdict (round 2):** VERIFIED
- **Status:** VERIFIED — `c_defects/repro/cd141_nanotrav_optfile_argv0.c` (plain, runs valgrind on cbuild/nanotrav/.libs/nanotrav)
- **Found by:** AUDITN (trans-v2-auditn journal); SYNTH addendum. Related to CD-119 (argv[argc] read), a different site.
- **Trigger:** `nanotrav -f opts.txt` with `opts.txt` = `-p 1 cnt_2.blif`.
- **Expected:** the echo shows the program name (or only the options).
- **Actual (libcudd 3.0.0, 2026-12-14):** valgrind: `Conditional jump or move depends on uninitialised value(s)` in `ntrReadOptions (main.c:1014)`; the echo reads `# (null) -p 1 cnt_2.blif` only because the fresh block happened to be zero.
- **Port:** defined behaviour for UB (Rust nanotrav echoes the program path); pinned by `nanotrav/tests/c_defects_r2_f3.rs::options_file_echo_is_defined` (new).
- **Suggested fix:** set `slot[0] = (*argv)[0]` in ntrReadOptionsFile.
- **Upstream report:** [upstream_reports/CD-141.md](upstream_reports/CD-141.md)

<a id="cd-142"></a>

### CD-142: testcudd: -d - closes stdout; uninitialised m/n after a failed read; Cudd_Ref(NULL) in testHamming (testXor item not reproduced)

- **C location:** `src_c/cudd/testcudd.c:609-611` (`fclose(dfp)` with dfp == stdout), `:291` (prints `m`, `n` before checking `ok`), `:1007-1008` (`Cudd_Ref` of an unchecked `Cudd_bddPickOneMinterm`), `:924` (`dd->vars[nvars/2]`)
- **Category / severity:** crash / low
- **Verdict (round 2):** VERIFIED (a, b, c); NOT REPRODUCED (d)
- **Status:** VERIFIED — `c_defects/repro/cd142_testcudd_defects.c` (plain, runs cbuild/cudd/.libs/testcudd (b under valgrind))
- **Found by:** AUDITN (trans-v2-auditn, fork "ctests"); SYNTH addendum. Not a duplicate of CD-121 (testobj filter).
- **Trigger:** (a) `testcudd -p 1 -d - r7x8.1.mat`; (b) `testcudd -p 1 empty.mat` (empty file); (c) `testcudd -p 1 full.mat` with the 2x2 matrix whose 4 entries are 1; (d) a 1x1 matrix with `-n 0`.
- **Expected:** (a) the Walsh phase and statistics still printed; (b) no uninitialised read; (c) the Hamming test skipped or failing cleanly; (d) no read of an unset variable.
- **Actual (libcudd 3.0.0, 2026-12-14):** (a) the final statistics (`Context switch ...`, 70 lines for r7x8.1.mat) are missing with `-d -`; (b) valgrind: 4 uninitialised-value reports at `main (testcudd.c:291)`, which prints `:name: empty.mat: 0 rows 0 columns` by chance; (c) SIGSEGV (`Cudd_Ref` at cuddRef.c:102 from `testHamming testcudd.c:1008`); (d) `dd->vars[0]` lies inside the vars array (maxSize >= 10) and f is constant, so nothing is visible (valgrind silent).
- **Port:** Rust testcudd: (a) fixed (stdout stays open), (b) defined (`0 rows 0 columns`), (c) panics with the message `Cudd_bddPickOneMinterm` (exit 101) instead of a segfault; pinned by `ctests/tests/c_defects_r2_f3.rs` (`dump_to_stdout_keeps_the_rest_of_the_output`, `failed_read_prints_defined_dimensions`, `full_pattern_matrix_fails_with_a_message`, new).
- **Suggested fix:** (a) do not fclose stdout; (b) test `ok` before printing; (c) check the PickOneMinterm result.
- **Upstream report:** [upstream_reports/CD-142.md](upstream_reports/CD-142.md)

<a id="cd-143"></a>

### CD-143: testdddmp "bc": unchecked sscanf("%d-%d") leaves vi0/vi1 uninitialised and sizes an allocation with them

- **C location:** `src_c/dddmp/testdddmp.c:571-572` (`sscanf(row, "%d-%d", &vi0, &vi1); nv = vi1-vi0+1;`; corrected 2026-12-14 from the upstream report, previously `572-573`), `:576-579` (DDDMP_ALLOC(nv) and the `Cudd_bddIthVar(vi0+i)` loop)
- **Category / severity:** UB / low
- **Verdict (round 2):** VERIFIED
- **Status:** VERIFIED — `c_defects/repro/cd143_testdddmp_sscanf_uninit.c` (plain, runs valgrind on cbuild/dddmp/.libs/testdddmp under ulimit -v)
- **Found by:** AUDITN (trans-v2-auditn, fork "ctests"); SYNTH addendum.
- **Trigger:** stdin `mi`, `4`, `bc`, `0`, `x` (a range that does not match `%d-%d`), `2`, `mq`, `quit`.
- **Expected:** the bad range is rejected.
- **Actual (libcudd 3.0.0, 2026-12-14):** valgrind: uninitialised values used in `BddCreate (testdddmp.c:577)`; with the garbage range one run created 6.6 million variables (15 GB) before the timeout, so the probe runs under `ulimit -v`.
- **Port:** the testdddmp port (`cudd/tests/dddmp_testdddmp.rs`) drives scripted commands only and has no interactive `bc` with free-form input; no pinning test.
- **Suggested fix:** check that sscanf returned 2 and that vi0 <= vi1.
- **Upstream report:** [upstream_reports/CD-143.md](upstream_reports/CD-143.md)

<a id="cd-144"></a>

### CD-144: Cudd_bddConstrainDecomp leaks the components already computed when the decomposition fails

- **C location:** `src_c/cudd/cuddGenCof.c:362-368` (`Cudd_bddConstrainDecomp`: `if (res == 0) { FREE(decomp); ...` without `Cudd_IterDerefBdd` of the non-NULL entries)
- **Category / severity:** ref leak / low
- **Status:** VERIFIED — `c_defects/repro/cd144_constraindecomp_failure_leak.c` (plain)
- **Verdict (round 2):** VERIFIED (new)
- **Found by:** AUDIT2 (trans-v2-audit2, merged: `difftest/tests/audit2_algo.rs::audit2_out_of_nodes_at_every_allocation`)
- **Trigger:** random f over 8 variables; the free list is cut to k nodes and a termination callback makes every allocation from the empty free list fail; `Cudd_bddConstrainDecomp(dd, f)` for k = 0, 1, 2, ...
- **Expected:** after a failed call (NULL), `Cudd_CheckZeroRef` equals its value before the call
- **Actual (libcudd 3.0.0, 2026-12-14):** `67 failed calls, 46 of them leave extra referenced nodes (max 31); expected 0`
- **Port:** kept faithful (same CheckZeroRef count as C after each injected failure); pinned by `difftest/tests/audit2_algo.rs::audit2_out_of_nodes_at_every_allocation`
- **Suggested fix:** release the non-NULL entries of `decomp` (as the retry loop already does) before `FREE(decomp)`.
- **Upstream report:** [upstream_reports/CD-144.md](upstream_reports/CD-144.md)

<a id="cd-145"></a>

### CD-145: Cudd_addNonSimCompose leaks the cube when building the replacement relation fails

- **C location:** `src_c/cudd/cuddCompose.c:698-711` (`Cudd_addNonSimCompose`: the `piece == NULL` and the second `tmp == NULL` returns release `key`/`piece` but not `cube`)
- **Category / severity:** ref leak / low
- **Status:** VERIFIED — `c_defects/repro/cd145_nonsimcompose_failure_leak.c` (plain)
- **Verdict (round 2):** VERIFIED (new; distinct from CD-046 overflow and CD-047 cache key)
- **Found by:** AUDIT2 (trans-v2-audit2, merged)
- **Trigger:** f = x0 + 2x2 + 4x4 over 6 ADD variables, vector x0 := x1*x3, x2 := x5, x4 := x1 (others identity); allocation failure injected at every point (free list cut to k nodes + termination callback)
- **Expected:** a failed call leaves `Cudd_CheckZeroRef` unchanged
- **Actual (libcudd 3.0.0, 2026-12-14):** `33 failed calls, 21 of them leave extra referenced nodes (max 2); expected 0`. The source shows the `cube` leak in the two key-building paths; failures inside the recursion may contribute to the count.
- **Port:** kept faithful (same CheckZeroRef counts as C); pinned by `difftest/tests/audit2_algo.rs::audit2_out_of_nodes_at_every_allocation`
- **Suggested fix:** `Cudd_RecursiveDeref(dd, cube)` in both paths.
- **Upstream report:** [upstream_reports/CD-145.md](upstream_reports/CD-145.md)

<a id="cd-146"></a>

### CD-146: cuddAddIteRecur takes cuddT/cuddE of a constant condition that is not 0 or 1

- **C location:** `src_c/cudd/cuddAddIte.c:484-486` (`cuddAddIteRecur`, cofactors of f when topf <= v); doc `:92` ("assumes that f is a 0-1 ADD"); reached also from `Cudd_addXeqy`, `Cudd_addWalsh`, `Cudd_addComputeCube` with non-0/1 ADD arguments
- **Category / severity:** memory safety / low
- **Status:** VERIFIED — `c_defects/repro/cd146_addite_nonbinary_condition.c` (san)
- **Verdict (round 2):** VERIFIED (new; misuse of a documented precondition, but the callers that forward their arguments do not state or check it)
- **Found by:** PANIC (trans-v2-panic 74c0ec6, fuzzer marks it UB; unmerged)
- **Trigger:** `Cudd_addIte(dd, const 2, const 3, const 4)`
- **Expected:** rejected (NULL / error code) or a defined result
- **Actual (libcudd 3.0.0, 2026-12-14):** `AddressSanitizer: SEGV on unknown address ... in cuddAddIteRecur cuddAddIte.c:457` (the constant's value bits are used as child pointers; recursion from :502)
- **Port:** defined behaviour for UB: the port decodes the value bits as a handle and panics on the arena index for this input (`index out of bounds: the len is 1023 but the index is 67108864`); for other constant values the decoded handle could fall inside the arena, so the port is memory-safe but not guaranteed to panic. Pinned by `cudd/tests/c_defects_r2_f4.rs::cd146_add_ite_with_non_01_constant_condition_panics`
- **Suggested fix:** return NULL with CUDD_INVALID_ARG when f is a constant other than 0/1 (cheap test before the cofactors).
- **Upstream report:** [upstream_reports/CD-146.md](upstream_reports/CD-146.md)

<a id="cd-147"></a>

### CD-147: Cudd_bddSetPairIndex does not check pairIndex; lazy sifting then reads perm[pairIndex] out of bounds

- **C location:** `src_c/cudd/cuddAPI.c:4462-4471` (`Cudd_bddSetPairIndex` checks only `index`); `src_c/cudd/cuddGroup.c:1629-1630` (`ddGroupSiftingBackward`: `table->perm[Cudd_bddReadPairIndex(table, index)]`)
- **Category / severity:** memory safety / low
- **Status:** VERIFIED — `c_defects/repro/cd147_setpairindex_unchecked.c` (san)
- **Verdict (round 2):** VERIFIED (new)
- **Found by:** PANIC (trans-v2-panic 74c0ec6; unmerged)
- **Trigger:** 8 variables, a random BDD, `Cudd_bddSetPairIndex(dd, i, 100000 + i)` for all i (returns 1), `Cudd_ReduceHeap(dd, CUDD_REORDER_LAZY_SIFT, 0)`
- **Expected:** the setter rejects an out-of-range pair index (returns 0), or lazy sifting ignores it
- **Actual (libcudd 3.0.0, 2026-12-14):** `AddressSanitizer: SEGV ... in ddGroupSiftingBackward cuddGroup.c:1629` (from cuddTreeSifting / Cudd_ReduceHeap)
- **Port:** setter kept faithful (accepts the value); lazy sifting panics on the index (`index out of bounds: the len is 10 but the index is 100004`, group.rs). Pinned by `cudd/tests/c_defects_r2_f4.rs::cd147_out_of_range_pair_index_then_lazy_sift_panics`
- **Suggested fix:** check `0 <= pairIndex < dd->size` in Cudd_bddSetPairIndex.
- **Upstream report:** [upstream_reports/CD-147.md](upstream_reports/CD-147.md)

<a id="cd-148"></a>

### CD-148: cuddAddNonSimComposeRecur calls Cudd_addIthVar, whose retry loop absorbs a reordering (suspected)

- **C location:** `src_c/cudd/cuddCompose.c:1494` (`Cudd_addIthVar` inside `cuddAddNonSimComposeRecur`); outer retry loop `:722-731`
- **Category / severity:** wrong result / low
- **Status:** NOT REPRODUCED — probe `c_defects/repro/cd148_nonsimcompose_swallows_reordering.c` (`//@ skip`)
- **Verdict (round 2):** NOT REPRODUCED (the mechanism is real in the source; the crash STRESS observed is explained by CD-046)
- **Found by:** STRESS (trans-v2-stress 874aba1, PROGRESS V-stress: "NonSimCompose swallows reordering ... C crashes on a NULL entry"; Rust-only test `nonsim_compose_reordering_inside_recursion`, unmerged)
- **Trigger:** random 0-1 ADD f over 8 variables, odd variables substituted by functions of the even ones (so CD-047 cannot interfere) and the highest index substituted (lastsub = N, so the CD-046 overflow cannot happen); automatic sifting with the threshold swept over the first 50 allocations of the call; controls: no reordering, and an explicit sifting before the call
- **Expected:** the correct composition and a consistent manager
- **Actual (libcudd 3.0.0, 2026-12-14):** `control (no autodyn): 0 crashes, 0 wrong ...`; `control (sifting before the call): 0 ...`; `autodyn inside the call: 0 crashes, 0 wrong results, 0 DebugCheck failures` (82 of 150 runs reordered inside the call). A first version of the probe without the lastsub guard crashed in 64 of 150 runs with heap corruption (`malloc(): ... assertion failed`), but its controls show the cause: sifting moves an unsubstituted variable above a substituted one, which is the CD-046 heap overflow, not the swallowed reordering.
- **Port:** the port returns NULL, a wrong result or panics on a bounds check under the same trigger (STRESS, Rust-only test, unmerged); no C comparison possible
- **Suggested fix:** use the internal `cuddUniqueInter` (and propagate `dd->reordered`) instead of the public `Cudd_addIthVar` inside the recursion.
- **Upstream report:** none written: NOT REPRODUCED (UPSTREAM-C skipped it)

<a id="cd-149"></a>

### CD-149: Cudd_addResidue does not release its projection function when Cudd_addIte fails

- **C location:** `src_c/cudd/cuddAddWalsh.c:213-224` (`Cudd_addResidue`, `tmp == NULL` path releases both layer arrays but not `var`, referenced at :211)
- **Category / severity:** ref leak / low
- **Status:** VERIFIED — `c_defects/repro/cd149_addresidue_failure_leaks_var.c` (plain)
- **Verdict (round 2):** VERIFIED (new; CD-048 is a different Residue bug)
- **Found by:** STRESS (trans-v2-stress 874aba1: `difftest/tests/stress_hooks.rs::c_bug_add_residue_leaks_var_on_failure`, unmerged)
- **Trigger:** `Cudd_addResidue(dd, 6, 5, CUDD_RESIDUE_DEFAULT, 0)` with allocation failure injected at every point (free list cut to k nodes + termination callback)
- **Expected:** a failed call leaves `Cudd_CheckZeroRef` unchanged
- **Actual (libcudd 3.0.0, 2026-12-14):** `106 failed calls, 103 of them leave extra referenced nodes (max 1); expected 0`
- **Port:** kept faithful (C == Rust on the leak); pinned by `trans-v2-stress:cudd-rs/difftest/tests/stress_hooks.rs::c_bug_add_residue_leaks_var_on_failure` (unmerged)
- **Suggested fix:** `Cudd_RecursiveDeref(dd, var)` in the `tmp == NULL` path.
- **Upstream report:** [upstream_reports/CD-149.md](upstream_reports/CD-149.md)

<a id="cd-150"></a>

### CD-150: Cudd_DumpDDcal gives two nodes the same name when a reordering starts inside it

- **C location:** `src_c/cudd/cuddExport.c:745-759` (mask from node addresses), `:771` (`Cudd_VectorSupport`, uses `Cudd_bddAnd`, may trigger automatic reordering), `:802` (dump with the old mask)
- **Category / severity:** wrong result / medium (was nondeterminism / low until 2026-12-24)
- **Status:** VERIFIED — `c_defects/repro/cd150_dumpddcal_mask_before_reorder.c` (plain)
- **Verdict (round 2):** NOT REPRODUCED (121 dumps with a reordering inside, 0 collisions); reproduced on 2026-12-24
- **Found by:** STRESS (trans-v2-stress 874aba1, PROGRESS V-stress), by reading the source; the first collision was seen in the *port*, by `difftest/tests/audit5_g5.rs` with salt 2026122481
- **Trigger:** a small function built first, other functions after it, sifting enabled with a reordering due; `Cudd_DumpDDcal`
- **Expected:** every node name defined once
- **Actual (libcudd 3.0.0, 2026-12-24):** 340 of 2,000 files define a name twice, for example `n0x4e = v7 * n0xc + v7' * n0x4e` after another line for `n0x4e`; the call returns 1
- **Port:** C-style layer: kept faithful (it names nodes by arena index with the same mask, so names collide too; the earlier claim "names never collide" was wrong). Object layer: fixed on 2026-12-24 (no automatic reordering during the call; `cudd/tests/panic_regress.rs::dump_ddcal_with_automatic_reordering_names_each_node_once`)
- **Suggested fix:** compute the support before the mask.
- **Upstream report:** [upstream_reports/CD-150.md](upstream_reports/CD-150.md) (2026-12-24, patch tested)

<a id="cd-151"></a>

### CD-151: One-key local hash tables lose entries on resize (rehash uses ddLCHash2(k,k), lookups use ddLCHash1(k))

- **C location:** `src_c/cudd/cuddLCache.c:1340-1350` (`cuddHashTableResize`, keysize 1) vs `:762` (`cuddHashTableInsert1`) and `:800` (`cuddHashTableLookup1`)
- **Category / severity:** accounting / low
- **Status:** VERIFIED — `c_defects/repro/cd151_lcache_resize_onekey_hash.c` (plain, internal API)
- **Verdict (round 2):** VERIFIED (new)
- **Found by:** STRESS (trans-v2-stress 874aba1, PROGRESS V-stress); the port's resize quirk was already noted in PROGRESS Deviations/P0-core (`DdHashTable keeps C's resize quirk`)
- **Trigger:** `cuddHashTableInit(dd, 1, 2)`, insert the 200 projection functions with `cuddHashTableInsert1` (the table resizes several times), look each up with `cuddHashTableLookup1`
- **Expected:** every inserted key is found
- **Actual (libcudd 3.0.0, 2026-12-14):** `200 one-key entries inserted (the table resized from 2 buckets), 128 not found again (expected 0)` (129 in the upstream report's run the same day; the number depends on node addresses). Users (permute and vector-compose memo tables) silently recompute; which entries are lost depends on the node addresses, so C's amount of work (and, under automatic reordering, when a reordering fires) is address-dependent.
- **Port:** kept faithful (lcache.rs keeps the ddLCHash2(k,k) rehash; it loses entries according to handle bits, so C and the port recompute different subresults); no dedicated test
- **Suggested fix:** rehash one-key items with `ddLCHash1(key[0], shift)`.
- **Upstream report:** [upstream_reports/CD-151.md](upstream_reports/CD-151.md)

## Round 3: issues seen while writing the upstream reports (CD-152 onwards)

Added 2026-12-14 by CATFIX from the list "Seen while writing, not reported" in `upstream_reports/README.md` and the
UPSTREAM-A/B/C journals. Each was re-checked against the C source; VERIFIED means a reproducer in `c_defects/repro/`
shows it against `.temp/cinstall` (or `cinstall-san`). These entries have no upstream report yet. Items of that list that
are not new: the CNF load mode-1 cube leak is CD-098; the ADD store's failure path is a missed site of CD-103; the
nested read at cuddCompose.c:1571 is a missed site of CD-046 (all three noted in those entries).

<a id="cd-152"></a>

### CD-152: EpdNormalize treats subnormal doubles as normal: EpdPow2(n < -1022) and EpdConvert(subnormal) are wrong by orders of magnitude

- **C location:** `src_c/epd/epd.c:802-816` (`EpdNormalize`: overwrites the biased exponent field with `EPD_MAX_BIN` and adds `exponent - 1023`, which assumes the implicit leading 1 bit); reached from `EpdConvert` (`:142-147`) and `EpdPow2` (`:758-772`, `pow(2, n)` is subnormal for n < -1022)
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd152_epd_normalize_subnormal.c` (plain)
- **Verdict (round 2):** New (2026-12-14, CATFIX, from UPSTREAM-A's notes). Same root cause as CD-021 (the zero double also has exponent field 0 and is normalised to 1.0 * 2^-1023); CD-021 is the zero case, this entry the non-zero subnormals.
- **Found by:** UPSTREAM-A (journal `upstream-a.md`, 09:25 entry, "EpdNormalize mishandles subnormals (EpdPow2(-1030))"), seen while fixing CD-021
- **Trigger:** `EpdPow2(-1030, &e)`; `EpdConvert(2^-1074, &e)` (the smallest subnormal); control `EpdPow2(-1000, &e)`
- **Expected:** 8.691695e-311 and 4.940656e-324 (`%e` of the doubles); the control 9.332636e-302
- **Actual (libcudd 3.0.0, 2026-12-14):** `EpdPow2(-1030) = 1.116883e-308 (expected 8.691695e-311)`, `EpdConvert(2^-1074) = 1.112537e-308 (expected 4.940656e-324)`; control correct. A subnormal 0.m * 2^-1022 becomes 1.m * 2^-1023. No CUDD function feeds subnormals to the epd code (`Cudd_EpdCountMinterm` uses `EpdPow2(nvars)` with nvars >= 0 and multiplies normalised values by 0.5), so only users of the epd API (in libcudd, header `epd.h` not installed) see it.
- **Port:** kept faithful (`cudd/src/epd/mod.rs::epd_normalize` sets the exponent bits the same way; by reading, no dedicated test)
- **Suggested fix:** in `EpdNormalize`, treat exponent field 0 separately: return at once for 0.0 (see CD-021's report for the zero case), and for a subnormal multiply by 2^52 first (exponent -= 52), then normalise as now.
- **Correction (2026-12-24, from the upstream report):** this fix alone is not enough. `EpdPow2` and `EpdPow2Decimal` compute `pow(2, n)` as a double, which is 0 for n < -1074. With only `EpdNormalize` corrected, `EpdGetString` crashes for the small values, because it uses `EpdPow2Decimal` (CD-020). The report's patch changes all three functions.
- **Upstream report:** [upstream_reports/CD-152.md](upstream_reports/CD-152.md) (2026-12-24, patch tested)

<a id="cd-153"></a>

### CD-153: The epd NaN tests recognise only the negative default NaN: EpdConvert(+NaN) gives 2.696540e+308, EpdGetString of a raw +NaN fails an assertion

- **C location:** `src_c/epd/epd.c:1021-1034` (`IsNanDouble` requires sign 1, quiet bit 1 and a zero payload), `:1041-1053` (`IsNanOrInfDouble`, `sign == 1 || quiet_bit == 0`), `:802-816` (`EpdNormalize` then normalises the NaN as a finite number), `:104-118` (`EpdGetString`: assertion on the exponent field)
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd153_epd_positive_nan.c` (plain)
- **Verdict (round 2):** New (2026-12-14, CATFIX, from UPSTREAM-A's notes)
- **Found by:** UPSTREAM-A (journal `upstream-a.md`, 09:25 entry, "EpdGetString(+NaN) prints 2.696540e+308")
- **Trigger:** `EpdConvert(NAN, &e); EpdGetString(&e, s); EpdIsNan(&e)` (C's `NAN` is the positive quiet NaN 0x7ff8000000000000); control `EpdConvert(-NAN, &e)`; then an `EpDouble` holding a raw +NaN printed with `EpdGetString` (in a child)
- **Expected:** `NaN` and `EpdIsNan = 1`, as for -NaN
- **Actual (libcudd 3.0.0, 2026-12-14):** `control EpdConvert(-NaN): NaN, EpdIsNan = 1`; `EpdConvert(+NaN): 2.696540e+308, EpdIsNan = 0`; raw +NaN: `epd.c:117: EpdGetString: Assertion ... failed`, child killed by SIGABRT. On x86 the NaN of `0.0/0.0` is the negative default NaN (0xfff8000000000000), so CUDD's own arithmetic produces the recognised pattern; `NAN`, `strtod("nan")` and NaNs with a payload are not recognised. Reachable only through the epd API.
- **Port:** kept faithful (`cudd/src/epd/mod.rs::is_nan_double` / `is_nan_or_inf_double` test the same bits, and the comment there says so); for a raw +NaN, `epd_get_string` has a `debug_assert!` (panic in debug builds) and prints like C in release builds (by reading)
- **Suggested fix:** test NaN with `isnan(value)` (and infinity with `isinf`) instead of matching one bit pattern.
- **Upstream report:** [upstream_reports/CD-153.md](upstream_reports/CD-153.md) (2026-12-24, patch tested)

<a id="cd-154"></a>

### CD-154: Cudd_addResidue's sanity check uses `&&` (n < 1 && m < 2): m = 0 divides by zero, odd negative n dereferences NULL, n = 0 returns a constant

- **C location:** `src_c/cudd/cuddAddWalsh.c:154` (`if (n < 1 && m < 2) return(NULL);`; the documentation says "the modulus must be at least 2, and the number of bits at least 1"), `:236` (`residue = (2 * residue) % m`), `:243-251` (result taken from `array[(n - 1) & 1]`)
- **Category / severity:** crash / low
- **Status:** VERIFIED — `c_defects/repro/cd154_addresidue_sanity_check.c` (plain)
- **Verdict (round 2):** New (2026-12-14, CATFIX, from UPSTREAM-A's notes). Not CD-048 (TC option) or CD-149 (leak).
- **Found by:** UPSTREAM-A (journal `upstream-a.md`, 09:25 entry, "Cudd_addResidue 'if (n < 1 && m < 2)' should use ||")
- **Trigger:** `Cudd_addResidue(dd, n, m, CUDD_RESIDUE_DEFAULT, 0)` in a child for (n, m) = (0, 0) (control), (3, 0), (-1, 5), (0, 5)
- **Expected:** NULL for each (invalid arguments), as for (0, 0)
- **Actual (libcudd 3.0.0, 2026-12-14):** `n = 0, m = 0: exited with status 0` (NULL); `n = 3, m = 0: killed by signal 8 (Floating point exception)`; `n = -1, m = 5: killed by signal 11 (Segmentation fault)` (no layer is built, so the final loop releases `array[0][i]`, all NULL); `n = 0, m = 5`: returns the constant 0. (m = 1 with n >= 1 also passes the check and returns the constant 0, which is at least the correct residue.)
- **Port:** kept faithful for the check (`cudd/src/cudd/add_walsh.rs::add_residue`, comment "Faithful to C, which tests `n < 1 && m < 2`"); by reading: m = 0 panics on the remainder by zero (defined, instead of SIGFPE); odd negative n releases and returns the NULL handle (arena slot 0, the sentinel) instead of crashing, so the caller gets `Some` of a bogus handle. No dedicated test.
- **Suggested fix:** `if (n < 1 || m < 2) return(NULL);`.
- **Correction (2026-12-24, from the upstream report):** the patch also rejects m = 1, as the documentation says; until now m = 1 returned the constant 0.
- **Upstream report:** [upstream_reports/CD-154.md](upstream_reports/CD-154.md) (2026-12-24, patch tested)

<a id="cd-155"></a>

### CD-155: Cudd_DebugCheck crashes in debugFindParent when the node with a reference-count error is a constant

- **C location:** `src_c/cudd/cuddCheck.c:390-395` (a reference-count error calls `debugFindParent(table, f)`), `:767` (`for (i = 0; i < cuddI(table, node->index); i++)`: for a constant `cuddI` returns `CUDD_CONST_INDEX` = 0x7fffffff, so the loop reads `subtables[i]` past `dd->size`)
- **Category / severity:** crash / low
- **Status:** VERIFIED — `c_defects/repro/cd155_debugcheck_constant_ref_error.c` (plain)
- **Verdict (round 2):** New (2026-12-14, CATFIX, from UPSTREAM-B's notes)
- **Found by:** UPSTREAM-B (fork F5, journal `upstream-b.md`: "Cudd_DebugCheck segfaults in debugFindParent when a constant has a ref error"), seen while writing the CD-096/CD-097 reports
- **Trigger:** `c = Cudd_addConst(dd, 5.0)` referenced by the caller and by `f = Cudd_addIte(dd, x0, c, 0)`; the caller then calls `Cudd_Deref(c)` twice (c->ref = 0, one edge from f), then `Cudd_DebugCheck(dd)` in a child. Control: the same with an internal node `x1 * 5` in place of c.
- **Expected:** `ref count error at node ...`, the parent, and return 1 (as in the control)
- **Actual (libcudd 3.0.0, 2026-12-14):** control: `ref count error at node ..., id = 1, ref = 0`, `parent is at ...`, `Cudd_DebugCheck = 1`; constant: `ref count error at node ..., count = 1, id = 2147483647, ref = 0`, `parent is at ...`, then the child is `killed by signal 11 (Segmentation fault)`. The checker crashes on the kind of error it reports, e.g. the dropped references of the constant one of CD-097.
- **Port:** fixed in the port (`cudd/src/cudd/check.rs::debug_find_parent` bounds the loop by `min(cuddI(index), size)`; by reading, no dedicated test)
- **Suggested fix:** in `debugFindParent`, use `table->size` as the bound when `cuddIsConstant(node)` (and scan the ZDD subtables for ZDD nodes).
- **Correction (2026-12-24, from the upstream report):** a bound of `table->size` is not enough. For a ZDD node with a wrong count, `debugFindParent` also reads past the end of `subtables`, and it never finds the parent, because it looks only at the BDD subtables. The report's patch searches the right set of tables.
- **Upstream report:** [upstream_reports/CD-155.md](upstream_reports/CD-155.md) (2026-12-24, patch tested)

<a id="cd-156"></a>

### CD-156: A failed CNF load frees the caller's root-array variable (DDDMP_FREE(rootsPtrPtr) instead of rootsPtr)

- **C location:** `src_c/dddmp/dddmpLoadCnf.c:1066-1072` (`DddmpCnfClauses2Bdd`, failure label: `DDDMP_FREE(rootsPtrPtr)`, the caller's `DdNode ***` out-parameter, i.e. the address of the caller's `DdNode **` variable), `:977-979` (the only `goto failure`: allocation of the root array). Reached from `Dddmp_cuddBddArrayLoadCnf` and `Dddmp_cuddBddLoadCnf`.
- **Category / severity:** memory safety / medium (failure path: out of memory, or a file with a huge `.nroots`)
- **Status:** VERIFIED — `c_defects/repro/cd156_dddmp_loadcnf_free_caller_var.c` (plain)
- **Verdict (round 2):** New (2026-12-14, CATFIX, from UPSTREAM-C's notes). Not CD-106 (wrong root index in `Dddmp_cuddBddLoadCnf`) or CD-098 (root ranges, mode 1/2 references). The same path also leaks the clause BDDs `rel[i]` and the three cubes.
- **Found by:** UPSTREAM-C (journal `upstream-c.md`, 09:36 entry, "dddmpLoadCnf.c:1070 DDDMP_FREE(rootsPtrPtr) frees the caller's variable address")
- **Trigger:** store x0 & x1 with `Dddmp_cuddBddStoreCnf`; copy the file with `.nroots` set to 2^30 and the `.rootids` line dropped (nothing checks either); in a child, install `Cudd_OutOfMemSilent` (`Cudd_InstallOutOfMemoryHandler`, so `MMalloc` does not exit), limit the address space to 1 GB, and load the copy with `Dddmp_cuddBddArrayLoadCnf(..., mode 1, ..., &roots, &n)`. Control: the unmodified file.
- **Expected:** `DDDMP_FAILURE` from the load
- **Actual (libcudd 3.0.0, 2026-12-14):** control loads (1 root); the modified file: `FATAL ERROR: Error allocating memory. File .../dddmpLoadCnf.c -> Line 978`, then `free(): invalid pointer` and the child is `killed by signal 6 (Aborted)`
- **Port:** fixed in the port (`cudd/src/dddmp/load_cnf.rs`: the failed `try_reserve_exact` returns `DDDMP_FAILURE`; nothing is freed; by reading, no dedicated test)
- **Suggested fix:** remove the `DDDMP_FREE (rootsPtrPtr);` (`rootsPtr` is NULL there, so nothing takes its place) and release `rel[i]` and the three cubes.
- **Upstream report:** [upstream_reports/CD-156.md](upstream_reports/CD-156.md) (2026-12-24, patch tested)

<a id="cd-157"></a>

### CD-157: Dddmp_cuddBddDisplayBinary leaks its input and output FILEs on every error

- **C location:** `src_c/dddmp/dddmpDbg.c:93-96` (output `fopen` fails: the input `fp` stays open), `:108-148` (six `return (0)` without `fclose(fp)` / `fclose(fpo)`); also `:85`/`:99-101` (`nnodes` uninitialised when the header has no `.nnodes` line)
- **Category / severity:** ref leak / low
- **Status:** VERIFIED — `c_defects/repro/cd157_dddmp_displaybinary_fd_leak.c` (plain)
- **Verdict (round 2):** New (2026-12-14, CATFIX, from UPSTREAM-C's notes). Not CD-102 (misdecoding of valid files).
- **Found by:** UPSTREAM-C (journal `upstream-c.md`, 09:36 entry, "Dddmp_cuddBddDisplayBinary does not close files on error")
- **Trigger:** (a) 20 calls with the output path `no_such_dir/out.txt`; (b) 20 calls on a header-only file (`.nnodes 0`, `.rootids 1`, no `.end`); open descriptors counted in `/proc/self/fd`
- **Expected:** every call returns 0 and the number of open descriptors stays the same
- **Actual (libcudd 3.0.0, 2026-12-14):** `open descriptors: 3 before; 23 after 20 calls with a bad output path (all returned 0: 1); 63 after 20 calls on a header-only file (all returned 0: 1)`. The text written before the error stays in the unflushed buffer of the leaked output FILE.
- **Port:** fixed in the port (`cudd/src/dddmp/dbg.rs::cudd_bdd_display_binary`: both files are closed when they go out of scope; `nnodes` starts at 0; by reading)
- **Suggested fix:** close `fp` (and `fpo`) on every error return, e.g. through a common failure label; initialise `nnodes` to 0.
- **Upstream report:** [upstream_reports/CD-157.md](upstream_reports/CD-157.md) (2026-12-24, patch tested)

<a id="cd-158"></a>

### CD-158: `make install` installs neither mtr.h nor the util.h / config.h that the installed dddmp.h includes; cudd.h hides the group-tree API behind `#ifdef MTR_H_`

- **C location:** `src_c/Makefile.am:3-8` (`include_HEADERS` = cudd.h, dddmp.h, cuddObj.hh only); `src_c/dddmp/dddmp.h:40` (`#include "util.h"`); `src_c/util/util.h:67` (`#include "config.h"`); `src_c/cudd/cudd.h:968-977` (`Cudd_ReadTree`, `Cudd_SetTree`, `Cudd_FreeTree`, the ZDD twins, `Cudd_MakeTreeNode`, `Cudd_MakeZddTreeNode` declared only `#ifdef MTR_H_`)
- **Category / severity:** other / low
- **Status:** VERIFIED — `c_defects/repro/cd158_install_missing_headers.c` (plain; inspects `$CUDD_PREFIX/include` and runs `gcc -fsyntax-only` on two one-line programs)
- **Verdict (round 2):** New (2026-12-14, CATFIX, from UPSTREAM-B's and UPSTREAM-C's notes)
- **Found by:** UPSTREAM-B fork F3 ("mtr.h not installed") and fork F5 ("installed dddmp.h needs config.h/util.h"); UPSTREAM-C (its reports add `-I$SRC/util -I$SRC` to the build line)
- **Trigger:** compile `#include <dddmp.h>` with `-I$PREFIX/include` only; compile a call of `Cudd_MakeTreeNode` with `#include <cudd.h>` and `-Werror=implicit-function-declaration`
- **Expected:** every installed header compiles on its own, and every public function (with the `MTR_DEFAULT` / `MTR_FIXED` values of its `type` argument) can be used from the installed headers
- **Actual (libcudd 3.0.0, 2026-12-14):** `installed: cudd.h 1, dddmp.h 1, cuddObj.hh 1, mtr.h 0, util.h 0, config.h 0`; `'#include <dddmp.h>': exit 1`; `'#include <cudd.h>' + Cudd_MakeTreeNode(...)`: exit 1 (implicit declaration)
- **Port:** not applicable (the port is a Cargo workspace with no install step; the group-tree API is public in the `cudd` crate)
- **Suggested fix:** install `mtr/mtr.h` (and make `dddmp.h` include only what it needs: `stdio.h` and `cudd.h`, not the private `util.h` / `config.h`); or declare an opaque `MtrNode` and the `MTR_*` flags in cudd.h
- **Correction (2026-12-24, from the upstream report):** `epd.h` is missing too, so `Cudd_EpdCountMinterm` can't be called either. The 3.0.0 `cudd.h` also needs `<stdio.h>` to be included first (fixed in 4.0.0).
- **Upstream report:** [upstream_reports/CD-158.md](upstream_reports/CD-158.md) (2026-12-24, patch tested)

<a id="cd-159"></a>

### CD-159: DD_NON_CONSTANT, a documented return value of four public functions, is not in cudd.h; Cudd_IsConstant on it dereferences NULL

- **C location:** `src_c/cudd/cuddInt.h:90` (`#define DD_NON_CONSTANT ((DdNode *) 1)`, internal header only); documented as a return value at `src_c/cudd/cuddBddIte.c:164-165` (`Cudd_bddIteConstant`), `src_c/cudd/cuddAddIte.c:131-132` (`Cudd_addIteConstant`) and `:228-229` (`Cudd_addEvalConst`), `src_c/cudd/cuddZddSetop.c:208-209` (`Cudd_zddDiffConst`); `src_c/cudd/cuddAPI.c:550-552` (`Cudd_IsConstant`: `Cudd_Regular(node)->index`), `:555-575` (`Cudd_IsNonConstant`, the only public test, mentioned by none of the four functions' documentation)
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd159_non_constant_not_public.c` (plain; includes only cudd.h)
- **Verdict (round 2):** New (2026-12-14, CATFIX, from UPSTREAM-C's notes). Related: CD-113 (the C++ wrapper wraps this value in a DD and crashes), CD-062 / CD-063 (the value in the cache)
- **Found by:** UPSTREAM-C (journal "DD_NON_CONSTANT is not public (cudd.h)")
- **Trigger:** `r = Cudd_bddIteConstant(dd, x0, x1, x2)` (not constant), then `Cudd_IsConstant(dd, r)` in a child process
- **Expected:** the documented sentinel has a public name, or the functions' documentation says that the result must first be tested with `Cudd_IsNonConstant`
- **Actual (libcudd 3.0.0, 2026-12-14):** `DD_NON_CONSTANT defined by cudd.h: 0`; `Cudd_bddIteConstant(x0, x1, x2) = 0x1, Cudd_IsNonConstant = 1`; `Cudd_IsConstant on that result: killed by signal 11 (Segmentation fault)`
- **Port:** fixed in the port: `DD_NON_CONSTANT` is public (`cudd::DD_NON_CONSTANT`, cudd/src/lib.rs:247, = `DdNode(1)`), and `is_constant(DD_NON_CONSTANT)` reads the sentinel slot 0 (index 0) and returns 0 without a crash (cudd/src/cudd/api.rs:380-382); no dedicated test
- **Suggested fix:** move `DD_NON_CONSTANT` to cudd.h (it is part of the API contract), and add "test the result with Cudd_IsNonConstant" to the four functions' documentation
- **Upstream report:** [upstream_reports/CD-159.md](upstream_reports/CD-159.md) (2026-12-24, patch tested)

<a id="cd-160"></a>

### CD-160: testdddmp reads file names with fgets(..., 80): `make check` dddmp tests 2 and 4 fail when the source tree is at a long path

- **C location:** `src_c/dddmp/testdddmp.c:41-42` (`DDDMPTEST_MAX_FILENAME_LENGTH 256`, `DDDMPTEST_MAX_STRING_LENGTH 80`), `:2258` and `:2281` (`ReadString`: `fgets(localString, 80, stdin)`, then `sscanf("%s")` into the 256-byte `fileName`); same 80-byte `fgets` at `:568`, `:1956`, `:2231`; the scripts `src_c/dddmp/exp/test2.sh.in`, `test4.sh.in` pass `${top_srcdir}/dddmp/exp/<file>`
- **Category / severity:** other / low (test program and test suite)
- **Status:** VERIFIED — `c_defects/repro/cd160_testdddmp_long_path.c` (plain; runs `.temp/cbuild/dddmp/testdddmp` with `mi 10`, `hlb <path>`, `hw`)
- **Verdict (round 2):** New (2026-12-14, CATFIX, from UPSTREAM-C's notes)
- **Found by:** UPSTREAM-C (journal 09:15: `make check` dddmp tests 2 and 4 failed in its worker copies until the source directories were renamed `s`)
- **Trigger:** load `s27deltaDddmp1.bdd` through a 7-character path (symlink) and through a 177-character path
- **Expected:** the same load result for both paths
- **Actual (libcudd 3.0.0, 2026-12-14):** short path: `Number of roots: 3`; long path: `FATAL ERROR: Error opening file.` (the name was cut after 79 characters), then `Command not found: xxx.../s27.bdd` (the rest of the line is read as the next command), `DD TYPE: NONE - Error`
- **Port:** kept faithful in the testdddmp port (`cudd/tests/dddmp_testdddmp.rs`: `fgets` emulates the 79-character cut, lines 258-270); the port's scripted tests avoid the problem by running from a working directory with short relative paths (module doc, lines 18-22)
- **Suggested fix:** read answers with `fgets(localString, DDDMPTEST_MAX_FILENAME_LENGTH, stdin)` (and size `localString` accordingly), or run the scripts from `dddmp/exp` with relative names
- **Correction (2026-12-24, from the upstream report):** enlarging only `localString` is unsafe: `ReadString` also fills the 80-byte buffers `row` and `buf`, which then overflow. Both constants must have the same value; the report uses 4096.
- **Upstream report:** [upstream_reports/CD-160.md](upstream_reports/CD-160.md) (2026-12-24, patch tested)

<a id="cd-161"></a>

### CD-161: (duplicate of CD-119) `nanotrav -f` without a file name passes argv[argc] (NULL) to fopen and to printf %s

- **C location:** `src_c/nanotrav/main.c:625-626` (`ntrReadOptionsFile(argv[2], ...)` without checking `argc`), `:1062-1063` (`fopen(name, "r")`, `fprintf(stderr, "... %s\n", name)` with `name == NULL`)
- **Category / severity:** UB / low
- **Status:** DUPLICATE of CD-119 (missed site; reproduced) — `c_defects/repro/cd161_nanotrav_f_without_file.c` (plain; runs `.temp/cbuild/nanotrav/nanotrav -f`)
- **Verdict (round 2):** DUPLICATE of CD-119 (2026-12-14, CATFIX, from UPSTREAM-C's notes): same root cause, an option value read as `argv[i+1]` without checking `argc`. The catalogue entry of CD-119 lists only the `argv[++i]` sites of the option loop; its upstream report already names `-f` (`nanotrav/main.c:625-627`) and its diff covers it
- **Found by:** UPSTREAM-C (journal: "nanotrav `-f` without a file prints \"can not find cmd file (null)\"")
- **Trigger:** `nanotrav -f`
- **Expected:** the usage message, as for any other missing option value once CD-119 is fixed
- **Actual (libcudd 3.0.0, 2026-12-14):** `Error: can not find cmd file (null)`, exit status 255 (glibc fails `fopen(NULL)` with EFAULT and prints `(null)` for the NULL `%s`; both are undefined behaviour in ISO C, so another C library may crash)
- **Port:** defined behaviour: `ntr_read_options_file(None, ..)` prints the same `Error: can not find cmd file (null)` and exits with -1 (nanotrav/src/main.rs:620-621, :896-903); no dedicated test
- **Suggested fix:** part of CD-119's fix: check `argc > 2` before reading `argv[2]` and print the usage message
- **Upstream report:** none: DUPLICATE of CD-119, whose report [upstream_reports/CD-119.md](upstream_reports/CD-119.md) already covers `-f`

<a id="cd-162"></a>

### CD-162: cuddExact's checkSymmInfo compares an absolute level with a relative one: symmetry pruning is lost when the range does not start at level 0

- **C location:** `src_c/cudd/cuddExact.c:934` (`checkSymmInfo`: `table->perm[i] <= level`, `perm[i]` absolute), `:225` (`level = size - k`, an offset inside `[lower, upper]`), `:250` (the call)
- **Category / severity:** other (performance) / low
- **Status:** VERIFIED — `c_defects/repro/cd162_exact_symm_prune_lower.c` (plain, internal API: the same preparation as `ddReorderPreprocess`, then `cuddExact(dd, L, L + 7)`; work measured by `dd->ddTotalNumberSwapping`)
- **Verdict (round 2):** New (2026-12-14, CATFIX, from UPSTREAM-B's notes, where it was listed as unverified). It is a lost optimisation, not a wrong result: the buggy test can only be false where the intended `perm[i] <= lower + level` is true, so it never prunes an order that should be explored
- **Found by:** UPSTREAM-B fork F3 (side finding while writing CD-075's report: "checkSymmInfo absolute vs relative level (cuddExact.c:934)")
- **Trigger:** a random 8-variable function made symmetric in one pair (b0, b4), at levels 0..7, and the same function at levels 4..11 and 8..15 below 4 or 8 used variables (their conjunction is referenced, so the range is not shrunk); control: the same without the symmetric pair. Through the public API the same range arises from a group of the group tree (`ddReorderChildren` -> `cuddExact(table, lower, upper)`, cuddGroup.c:509)
- **Expected:** the same work for the same problem at every `lower`
- **Actual (libcudd 3.0.0, 2026-12-14):** control: `2208 / 2208 / 2208` swaps at lower 0 / 4 / 8; symmetric pair: `1355` swaps at lower 0 but `1867 / 1867` at lower 4 / 8 (same DagSize 46). With an instrumented copy of cuddExact.c linked before libcudd.a (scratch only), `checkSymmInfo` returned 0 in 36 of 243 calls at lower 0 and in 0 of 279 calls at lower 4 and 8; with the test changed to `perm[i] <= lower + level`, every lower gives 1355 swaps and 36 prunings. With 3 symmetric pairs the work roughly doubles (872 -> 1856 swaps, seed 1). In 3 of 12 symmetric configurations (6 seeds x 1 or 3 pairs) the final DagSize also differed between lower values (e.g. 38 at lower 0, 39 at lower 4): exact reordering is not always optimal (CD-075); this was not analysed further
- **Port:** kept faithful (`cudd/src/cudd/exact.rs:518-527`, `check_symm_info` compares `self.perm[i] <= level`); no dedicated test
- **Suggested fix:** pass `lower` to `checkSymmInfo` and test `table->perm[i] <= lower + level`
- **Correction (2026-12-24, from the upstream report):** the loss can be much larger than above. For three blocks of five symmetric variables (15 variables), a group at level 5 needs 2,429,111 swaps instead of 93,323 at level 0 (26 times). With the fix it is 93,323 at every level.
- **Upstream report:** [upstream_reports/CD-162.md](upstream_reports/CD-162.md) (2026-12-24, patch tested)

<a id="cd-163"></a>

### CD-163: (duplicate of CD-132) ANNEALING never returns on one variable with a group of size 2

- **C location:** `src_c/cudd/cuddAnneal.c:172-175` (`do y = Cudd_Random(table) % nvars; while (x == y)` with `nvars == 1`); one-level range from `ddFindNodeHiLo` (`src_c/cudd/cuddGroup.c`, upper clamped to `size - 1`)
- **Category / severity:** crash / medium (as CD-132)
- **Status:** DUPLICATE of CD-132 (reproduced) — `c_defects/repro/cd163_annealing_one_var_group_of_two.c` (plain; hang observed in a forked child with a 5 s alarm)
- **Verdict (round 2):** DUPLICATE of CD-132 (2026-12-14, CATFIX, from UPSTREAM-B's notes, where it was listed as unverified): a group of size 2 on a 1-variable manager is a group past the last variable (the CD-072 kind), clamped to a one-level range, on which ANNEALING draws two distinct positions forever. CD-132's trigger is the 4-variable form of the same case
- **Found by:** UPSTREAM-B fork F3 ("ANNEALING hang with 1 var + group of size 2", not finishing within 20 s)
- **Trigger:** `Cudd_Init(1, ...)`, `Cudd_MakeTreeNode(dd, 0, 2, MTR_DEFAULT)`, `Cudd_ReduceHeap(dd, CUDD_REORDER_ANNEALING, 0)`; controls: the same manager without the group, and 2 variables with the same group
- **Expected:** `Cudd_ReduceHeap` returns 1 at once (nothing to reorder)
- **Actual (libcudd 3.0.0, 2026-12-14):** `1 variable, no group: exited with status 0` (returns 1); `1 variable, group of levels 0..1: did not finish within the alarm (hang)`; `2 variables, group of levels 0..1: exited with status 0` (returns 1)
- **Port:** kept faithful, as for CD-132 (`cudd/src/cudd/anneal.rs:71-78` loops while `x == y`)
- **Suggested fix:** CD-132's fix (return 1 from `ddReorderChildren` when `lower == upper`)
- **Upstream report:** none: DUPLICATE of CD-132, covered by [upstream_reports/CD-132.md](upstream_reports/CD-132.md)

<a id="cd-164"></a>
### CD-164: The subset, superset and gen-decomposition functions return wrong results after linear sifting; Cudd_SubsetCompress crashes

- **C location:** `src_c/cudd/cuddSubsetSP.c:1500-1505` and `src_c/cudd/cuddSubsetHB.c:1274-1280` (`BuildSubsetBdd`), `src_c/cudd/cuddDecomp.c:1836` (`BuildConjuncts`) and `:1416` (`ZeroCase`); the crash is at `src_c/cudd/cuddGenCof.c:2010` (`cuddBddSqueeze`)
- **Category / severity:** wrong result / medium (silent, but only after `CUDD_REORDER_LINEAR` or `CUDD_REORDER_LINEAR_CONVERGE`)
- **Status:** VERIFIED — `c_defects/repro/cd164_subset_after_linear_sifting.c` (plain)
- **Found by:** the object-layer fuzz test `fuzz_obj` at fresh salts (2026-12-23); the decompositions by a follow-up probe of 33 functions
- **Cause:** these functions rebuild a node of f as `ITE(vars[index], T, E)`. Linear sifting rewrites `vars[index]` (CD-086), so it is no longer the function that a node with this index tests, and the rebuilt BDD is a different function. `Cudd_SubsetCompress` hands its wrong subset to `Cudd_bddSqueeze` as the lower bound; the recursion then goes below a constant node and follows a wild pointer.
- **Trigger:** random functions of 6 variables (three per manager), `Cudd_ReduceHeap(dd, CUDD_REORDER_LINEAR_CONVERGE, 0)`, then `Cudd_SubsetShortPaths(dd, f, 0, 2, 0)`, `Cudd_SubsetHeavyBranch(dd, f, 0, 2)`, `Cudd_bddGenConjDecomp`, `Cudd_bddGenDisjDecomp`, `Cudd_SubsetCompress(dd, f, 0, 2)`; control: `CUDD_REORDER_SIFT_CONVERGE`
- **Expected:** the subset implies f (f implies the superset), and the two factors give f back
- **Actual (libcudd 3.0.0, 2026-12-23):** after linear sifting, of 2,937 functions: 304 short-path and 217 heavy-branch "subsets" do not imply f, 108 conjunctive and 108 disjunctive decompositions do not give f back, and `Cudd_SubsetCompress` is killed by SIGSEGV. After ordinary sifting there is no error. The supersets are the complemented subsets of the complement and fail in the same way.
- **Port:** the C-style layer is kept faithful (same wrong functions; a panic instead of the wild pointer). The object layer returns `Err(CuddError::InvalidArg)` when a projection function in the support has been rewritten.
- **Suggested fix (tested in the upstream report):** build the node with `cuddUniqueInter(dd, index, T, E)`, through a small wrapper for T == E and for a complemented T. `ZeroCase` also needs its references corrected. For the decompositions the fix of CD-044 is necessary too.
- **Related:** CD-086 has the same mechanism (`vars[]` rewritten), but its fix (the leak check) would not repair these functions. In the same probe, functions that read a path of the BDD as an assignment to the variables were also wrong after linear sifting, because an index then stands for a linear combination of variables: `Cudd_Eval`, `Cudd_bddPickOneCube`, `Cudd_LargestCube`, `Cudd_ShortestPath`, `Cudd_FindEssential`, `Cudd_bddCharToVect`, `Cudd_bddRestrict` (also NULL results) and `Cudd_bddMakePrime` (NULL results). `Cudd_bddExistAbstract`, `Cudd_bddCompose` and other functions with a variable argument are wrong as well, see CD-086. They are not counted here: this is what linear sifting does to the meaning of an index, but the CUDD documentation does not warn about it (see the caveat in `README.md`).
- **Upstream report:** [upstream_reports/CD-164.md](upstream_reports/CD-164.md) (2026-12-24, patch tested)

<a id="cd-165"></a>
### CD-165: Cudd_addOuterSum returns a wrong ADD, or crashes, when a reordering starts in its inner Cudd_addApply

- **C location:** `src_c/cudd/cuddMatMult.c:646` (`cuddAddOuterSumRecur` calls the public `Cudd_addApply`); the stale values are `v` and the cofactors at `:660-667`, used again at `:679-680`
- **Category / severity:** wrong result / medium (needs a reordering inside the call)
- **Status:** VERIFIED — `c_defects/repro/cd165_outer_sum_reordering.c` (plain)
- **Found by:** the retry sweep `cudd/tests/oracle_retry.rs` (2026-12-23), which starts a reordering at every new node of an operation
- **Cause:** when `r` and `c` are constant and `M` is not, the recursion calls `Cudd_addApply(dd, Cudd_addMinimum, R, M)`. This public function handles a reordering itself: it repeats its work and returns with `dd->reordered == 0`. The callers further up the recursion therefore do not learn that the variable order has changed. They continue with the old level `v` and the old cofactors and create a node with index `invperm[v]` of the new order. Every other recursion in CUDD calls the internal `...Recur` functions, which return NULL so that the whole operation starts again.
- **Trigger:** random ADDs `M`, `r`, `c` of 6 variables, `Cudd_AutodynEnable(SIFT)`, and `Cudd_SetNextReordering` so that the reordering starts at the k-th new node of `Cudd_addOuterSum`, for every k (924 calls)
- **Expected:** min(M, r + c), and `Cudd_DebugCheck` = 0
- **Actual (libcudd 3.0.0, 2026-12-23):** 2 of the 924 results are wrong (56 of the 64 values in each), without any error, and `Cudd_DebugCheck` then reports an inconsistent manager. The nodes that are out of order can also crash the rest of the recursion: 2 of 8 repeated runs ended with SIGSEGV inside `Cudd_addOuterSum`. Which of these happens depends on node addresses. 20 calls without a reordering are all right.
- **Port:** the C-style layer is kept faithful (8 wrong results in the 931 calls of `difftest/tests/retry_lockstep.rs`, no crash; the other 923 match C). The object layer does not offer the operation, as C++ does not.
- **Suggested fix (tested in the upstream report):** call `cuddAddApplyRecur(dd, Cudd_addMinimum, R, M)` instead and return NULL when it does (after dereferencing `R`).
- **Related:** CD-044 (the same lines do not check for NULL).
- **Upstream report:** [upstream_reports/CD-165.md](upstream_reports/CD-165.md) (2026-12-24, patch tested)

<a id="cd-166"></a>
### CD-166: Cudd_bddMakePrime fails, returns a cube that is not prime, or crashes when a reordering starts inside it

- **C location:** `src_c/cudd/cuddSat.c:976-1000` (`cuddBddMakePrime`)
- **Category / severity:** wrong result / medium (needs a reordering inside the call)
- **Status:** VERIFIED — `c_defects/repro/cd166_make_prime_reordering.c` (plain)
- **Found by:** reading the code while classifying a surviving mutant of the retry sweep (2026-12-23), then confirmed by a test
- **Cause:** the function walks down the cube with `scan` and calls the public `Cudd_bddExistAbstract` on the way. A reordering inside that call rewrites the nodes of the cube. `scan` is not referenced, and the branches read after the call belong to another variable than the one that was abstracted. The retry loop in `Cudd_bddMakePrime` cannot help, because the public functions return with `dd->reordered == 0`.
- **Trigger:** a random function of 6 variables and the cube of its first minterm; a reordering that starts at the k-th new node of `Cudd_bddMakePrime`, for every k (145 calls)
- **Expected:** a prime implicant of f that contains the cube
- **Actual (libcudd 3.0.0, 2026-12-23):** in nine runs, 80 to 96 of the 145 calls returned NULL, 2 to 8 returned an implicant that is not prime, and one call in one run crashed with SIGSEGV; the numbers depend on node addresses. No returned cube left f. 40 calls without a reordering are all right.
- **Port:** the C-style layer is kept faithful (same inputs: 88 NULL, 3 not prime, no crash). The object layer (`Bdd::make_prime`) switches automatic reordering off during the call; test `make_prime_and_zdd_var_with_automatic_reordering` in `cudd/tests/panic_regress.rs`.
- **Suggested fix (tested in the upstream report):** switch automatic reordering off during the call. Using the internal recursions and returning NULL to the retry loop also works, except when linear sifting is the automatic method.
- **Related:** CD-065 (`Cudd_zddIthVar`), where work done before the retry loop is out of date after a reordering. The object layer now protects `Cudd::zdd_var` in the same way.
- **Upstream report:** [upstream_reports/CD-166.md](upstream_reports/CD-166.md) (2026-12-24, patch tested)

<a id="cd-167"></a>
### CD-167: The BDD and ADD stores generate variable names that overflow a 10-byte buffer or are given to two variables

- **C location:** `src_c/dddmp/dddmpStoreBdd.c:437-440` and `:463-468` (`DddmpCuddBddArrayStore`), `src_c/dddmp/dddmpStoreAdd.c:430-433` and `:456-461` (`DddmpCuddDdArrayStoreBdd`)
- **Category / severity:** memory safety / medium
- **Status:** VERIFIED — `c_defects/repro/cd167_dddmp_dummy_name_overflow.c` (plain)
- **Found by:** testing the dddmp reports on upstream (2026-12-14, the overflow); writing the report (2026-12-24, the duplicate names)
- **Cause:** for a NULL entry of the caller's `varnames`, the store writes `"DUMMY%d"` into a block of 10 bytes, which has room for 4 digits. The loop for `.suppvarnames` uses the variable index as the number, and the loop for `.orderedvarnames` uses the level.
- **Trigger:** (a) an unnamed variable with number 10000 or more; (b) two unnamed variables in the order x1 < x0, then a store of x0 and a load by name
- **Expected:** (a) no write past the block; (b) two different names, and the load returns x0
- **Actual (libcudd 3.0.0, 2026-12-24):** (a) both stores write past the block (killed by SIGSEGV when the block ends at an inaccessible page); (b) both variables are called `DUMMY0`, and the load returns x1
- **Port:** (a) can't happen (`format!`); (b) kept faithful (`cudd/src/dddmp/store_bdd.rs:261`, `:282`; `store_add.rs:222`, `:243`; by reading)
- **Suggested fix:** a buffer large enough for any `int`, and the variable index as the number in both loops
- **Related:** CD-105 (the generated root names in the same functions)
- **Upstream report:** [upstream_reports/CD-167.md](upstream_reports/CD-167.md) (2026-12-24, patch tested)

<a id="cd-168"></a>
### CD-168: The dddmp header readers read past a list when its count comes later or changes, and use a NULL header after an error

- **C location:** `src_c/dddmp/dddmpLoad.c:1343`, `:1351`, `:1359`, `:1409` (counts), `:1367-1425` (lists), `:435`, `:455`, `:474`, `:690`, `:706`, `:1146` (reads past a list), `:414`, `:652` (NULL header); the same in `src_c/dddmp/dddmpLoadCnf.c` (`:612-700`, `:269`, `:291`, `:312`, `:986-987`, `:249`, `:444`)
- **Category / severity:** memory safety / medium
- **Status:** VERIFIED — `c_defects/repro/cd168_dddmp_header_list_before_count.c` (plain)
- **Found by:** testing the dddmp reports on upstream (2026-12-14); the NULL header while writing the report (2026-12-24)
- **Cause:** each list is read with the value its count has at that moment, but used and freed with the final value. After any error the reader returns NULL, and its callers use the result without a check.
- **Trigger:** `.orderedvarnames` before `.nvars`, a second `.nvars` with a larger value, `.ids` before `.nsuppvars`, `.rootids` before `.nroots`, or a text file that isn't a DDDMP file; controls: the usual order
- **Expected:** the load fails and returns 0
- **Actual (libcudd 3.0.0, 2026-12-24):** 6 of 6 malformed headers end with SIGSEGV; the controls load
- **Port:** defined behaviour: missing entries of an integer list read as 0 and a failed header read returns failure (`cudd/src/dddmp/load.rs:221`, `:283-287`, `:378`; by reading). A header with a late count can therefore load without an error.
- **Suggested fix:** reject a count that arrives after its list or changes, and check the header for NULL in the callers
- **Related:** CD-101, CD-107, CD-124; possibly bug 2 of cuddorg/dddmp issue #1
- **Upstream report:** [upstream_reports/CD-168.md](upstream_reports/CD-168.md) (2026-12-24, patch tested)

<a id="cd-169"></a>
### CD-169: The dddmp loaders use the id lists of the header without checking that they exist and are in range

- **C location:** `src_c/dddmp/dddmpLoad.c:690` (`.permids`), `:730`, `:860` (writes), `:770` (`.auxids`), `:1132` (`.rootnames`), `:1146`, `:1160` (`.rootids`); `src_c/dddmp/dddmpLoadCnf.c:927`, `:943`, `:983`, `:993`; `src_c/dddmp/dddmpUtil.c:387` (a short list leaves entries unset)
- **Category / severity:** memory safety / medium
- **Status:** VERIFIED — `c_defects/repro/cd169_dddmp_header_ids_unchecked.c` (plain)
- **Found by:** writing the reports CD-167 and CD-168 (2026-12-24)
- **Trigger:** a small valid file with one or two header lines changed or missing; also a valid file that was stored without root names, loaded with `DDDMP_ROOT_MATCHNAMES`
- **Expected:** the load fails, or uses its fallback
- **Actual (libcudd 3.0.0, 2026-12-24):** 11 of 11 cases end with SIGSEGV; the two unchanged files load
- **Port:** not checked case by case; the crate has no `unsafe`, so an access out of range can only panic or fail
- **Suggested fix:** check presence and range of all lists once, before they are used
- **Related:** CD-101, CD-107, CD-168
- **Upstream report:** [upstream_reports/CD-169.md](upstream_reports/CD-169.md) (2026-12-24, patch tested)

<a id="cd-170"></a>
### CD-170: The dddmp loaders read words of any length into a stack buffer of 500 characters

- **C location:** `src_c/dddmp/dddmpUtil.c:237`, `src_c/dddmp/dddmpLoad.c:1275`, `:1290`, `:1312`, `:1331`, `src_c/dddmp/dddmpLoadCnf.c:560`, `:574`, `:588`, `:600`, `:814` (`fscanf` with `"%s"`)
- **Category / severity:** memory safety / medium
- **Status:** VERIFIED — `c_defects/repro/cd170_dddmp_long_word_overflow.c` (plain)
- **Found by:** writing the report CD-169 (2026-12-24)
- **Trigger:** a variable name of 5000 letters, stored with `Dddmp_cuddBddStore` and loaded again; or a file with one long word
- **Expected:** the stored file loads; the other file is rejected
- **Actual (libcudd 3.0.0, 2026-12-24):** both abort with "stack smashing detected"; a name of 400 letters loads
- **Port:** can't happen (words are read into a growing buffer, `cudd/src/dddmp/cstdio.rs`; by reading)
- **Suggested fix:** read names into allocated memory, and give all other words a width
- **Related:** CD-017 (the same mistake in `Mtr_ReadGroups`); possibly bug 3 of cuddorg/dddmp issue #1
- **Upstream report:** [upstream_reports/CD-170.md](upstream_reports/CD-170.md) (2026-12-24, patch tested)

<a id="cd-171"></a>
### CD-171: After a failed Cudd_bddIthVar the node counters are too high, and the next garbage collection aborts

- **C location:** `src_c/cudd/cuddTable.c:2793-2810` (`ddResizeTable`: the clean-up when a projection function can't be created)
- **Category / severity:** accounting / medium
- **Status:** VERIFIED — `c_defects/repro/cd171_ithvar_failure_counters.c` (plain)
- **Found by:** the core specification (rule S6), checked in all tests of the workspace; the violation was in the port of
  `testobj` (2026-12-24)
- **Trigger:** 4 variables, `Cudd_SetMaxLive(dd, 1000)`, `Cudd_bddIthVar(dd, 1999)`; also a memory limit or a timeout
- **Expected:** NULL, and the manager is as before
- **Actual (libcudd 3.0.0, 2026-12-24):** NULL, and `keys` and `dead` are both 1014 too high. The next `Cudd_ReduceHeap` or
  garbage collection aborts ("dead count != deleted")
- **Port:** fixed, `cudd/src/cudd/table.rs` (`dd_resize_table`); before the fix it panicked where C aborts. Test
  `cudd/tests/panic_regress.rs::failed_variable_creation_leaves_no_trace`
- **Suggested fix:** subtract the number of removed variables from both counters
- **Related:** CD-003 (a counter that is not lowered after a failure)
- **Upstream report:** [upstream_reports/CD-171.md](upstream_reports/CD-171.md) (2026-12-24, patch tested)
