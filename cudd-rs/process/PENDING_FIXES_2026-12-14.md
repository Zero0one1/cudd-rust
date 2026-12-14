# Port fixes on branches NOT yet merged into trans-v2 (as of 2026-12-14 02:20 UTC)

> Branch names: `trans-v2` in this snapshot is the branch now called `main` (renamed on 2026-12-14); the 2025
> attempt's old `main` is now `attempt-2025`.

Check this list before writing a `core-fix:`. If your finding is here, don't fix it again.
Reference the existing fix in your report or journal (independent rediscovery is useful evidence), and add a test only if it adds coverage.
To see the code, use `git show <branch>:<path>` or `git log <branch>`.

| Branch (head) | Fix |
|---|---|
| trans-v2-panic | Cudd_SetVarMap / bdd/addSwapVariables with n<0 swap nothing (like C) |
| trans-v2-panic | ldbl_count_minterm huge nvars → OUT_OF_MEM |
| trans-v2-panic | Cudd_Inequality/Disequality wrap c±1 (port-only overflow) |
| trans-v2-panic | dddmp loader rejects malformed input; allocation can fail cleanly |
| trans-v2-panic | ddResizeTable → CUDD_MEMORY_OUT instead of abort (bdd_ith_var(huge)) |
| trans-v2-panic | addHarwell OOM; addRead/bddRead wrap INT_MIN sizes |
| trans-v2-panic | DddmpReadInt read error instead of assert abort |
| trans-v2-panic | obj deref_node released the node before applying queued refs |
| trans-v2-stress (e56faad), trans-v2-audit (b7bfb69) | run_hooks: walk the live hook list like C (table.rs, reorder.rs, zdd_reord.rs) |
| trans-v2-spec3 (b4aa101) | DumpBlif node ids offset so they can't collide with input or constant names |

Merged since 02:00 (already in trans-v2; do `git merge origin/trans-v2` to get them): perf2 WINDOW_CONV DD_DEBUG pass (5b9fde0), gaps.
| trans-v2-auditz (e03fea3) | addMultiplicityGroups no longer reads past its masks (C heap overflow; port panicked) |
| trans-v2-auditz (4baf3f1) | run_hooks again (3rd independent find; integrator keeps one) |
| trans-v2-audit2 (046df70) | Cudd_Decreasing caches an interrupted (NULL) result like C |
| trans-v2-cov (in progress) | window.rs:257 debug_assert removed (C DD_DEBUG fails it too) |
| trans-v2-cov (in progress) | PrintGroupedOrder defined after bddFixTree/zddFixTree moves the root group start (C OOB read) |
| trans-v2-cov (in progress) | ZDD SYMM_SIFT_CONV infinite loop broken, C-identical where C terminates (if feasible) |
| trans-v2-g1b-assert (faaa812+) | harness: skip Tree print when C's Mtr_PrintGroupedOrder would assert (mtrGroup.c:648) |
| trans-v2-auditr (7f1ae3d) | Cudd_MakeTreeNode MTR_MAXHIGH check is unsigned, as in C |
| trans-v2-auditr (9e50f77) | ddWindowConv2 with high==low returns 1 (matches the reference -O2 binary; the C source recurses forever) |
| trans-v2-auditr (393fb74) | Mtr_ReadGroups: '\v' is a separator and the flags stop at NUL, as with fscanf |
| trans-v2-stress (HOLD) | stress_timeout oracle: compare C retry vs Rust retry for order-dependent ops |
| trans-v2-audit7 (14d16a7) | addRead/Harwell parse numbers like glibc %lf (hex floats, a dangling 'e') |
| trans-v2-audit7 (1571204) | CStringStream shrink/grow/copy semantics as in C |
| trans-v2-audit7 (72923d1) | util_file_search fopen modes as in C |
| trans-v2-audit7 (26957ab) | Mtr_ReadGroups '\v'/NUL (duplicate of auditr 393fb74) |

- panic (final 74c0ec6): + b0e6cb5 OOM-handler on failed big allocations (interact matrix, CNF tables); fc1972e dddmp nvars renumber sort; 82e7aeb obj product/weak_div Err on odd ZDD size.
- cov (3fa45be): ZDD SYMM_SIFT_CONV hang breakers (zdd_symm.rs, zdd_group.rs), PrintGroupedOrder past size, window3/4 asserts dropped, EPD ADD zero leaf.
- auditn (7a86709): nanotrav/ctests I/O parsing fixes.
- usable (in progress): obj argument checks, Zdd::count overflow Err, mixed-manager Err, iterators.
