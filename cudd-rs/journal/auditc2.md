# auditc2 journal (independent second audit of core: table/ref/cache/bdd_ite/reorder/init)

Status line: see latest entry. Worktree .temp/wt/auditc2, branch trans-v2-auditc2. Scratch .temp/scratch-auditc2.

## 2026-12-14 03:40 UTC
Plan: read C vs Rust side by side per function, list invariant checks; then lockstep tests in
difftest/tests/audit_core_c2.rs; fix only real port bugs (core-fix:). Not reading PROGRESS/C_DEFECTS/
PENDING_FIXES/journal of others until review done.

## 2026-12-14 03:50 UTC (clock of this host; seems slow)
Review done (C vs Rust, unanchored) for cuddTable.c (AllocNode, GC, UniqueInter/IVO/Zdd/Const,
Rehash, ShrinkSubtable, Insert/DestroySubtables, ddResizeTable, FindParent, FixLimits), cuddRef.c
(all), cuddCache.c (all), cuddBddIte.c (Ite/IteConstant/Leq/And/Xor/Intersect, VarToConst/Canonical),
cuddReorder.c (SwapInPlace, DynamicAllocNode, Pre/Postprocess, Shuffle, SiftUp), cuddAPI.c var
creation + zddVarsFromBddVars. No port bug found in these bodies.
Added difftest/tests/audit_core_c2.rs (5 lockstep scenarios, all green):
 terminal cases on 22 handles (all pairs: Leq vs oracle, and/or/nand/nor/xor/xnor/intersect;
 all 10648 ITE triples + IteConstant), reclaim via cuddUniqueInter and cache, rehash /
 insert-subtables / resize strict (400 steps, no deaths => hard state equal incl. free list),
 GC during recursion (4 seeds x 1500 steps, 11-15 GCs inside ops, never diverged, free list equal),
 ShuffleHeap/sifting after deaths (4 seeds x 6 reorders, strict).
Findings so far:
 F1 swap with dead nodes (pre-GC hook returning 0 / time limit expired => preprocess GC skipped):
    C double-derefs children of dead y nodes, frees referenced nodes; C result address-dependent
    (472 vs 496 keys in two runs, Rust 482). Not comparable; port debug_asserts (DD_DEBUG) fire.
 F2 cudd_reclaim/cudd_reclaim_zdd use `-=` on dead counters: debug builds panic (overflow) where
    C wraps, when an unreferenced fresh node is found by a cache lookup (API misuse only).
