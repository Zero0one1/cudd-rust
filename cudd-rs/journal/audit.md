# AUDIT journal (branch trans-v2-audit, worktree .temp/wt/audit)

Status (top lines = where I am): review of core C files done; difftest
`difftest/tests/audit_core.rs` written and passing except the hook test,
which confirms divergence D1 (hook lists). Next: core-fix for D1, gates,
then read PROGRESS.md "Deviations", document, V-audit row, final report.

## 2026-12-14T01:40Z  start of journal (work began earlier this session)

Plan: line-by-line side-by-side audit of the C core vs the port, focused on
rare paths (alloc failure, table resize/shrink, death row + GC + reordering,
timeouts/termination, autodyn triggers, cache vs GC, reclaim, maxLive /
maxMemory, free list, counters). Independent judgement first; PROGRESS.md
read only after the review and tests.

Functions audited so far (C file -> Rust file):
- cuddTable.c (all 30 functions) -> table.rs: faithful except the hook loop.
- cuddRef.c (13) -> refs.rs: faithful.
- cuddCache.c (~14) -> cache.rs: faithful (Lookup2Zdd NON_CONSTANT guard
  documented in code).
- cuddReorder.c (23) -> reorder.rs: faithful except the hook loop and the
  swap out-of-memory restore (C is UB there).
- cuddInit.c (4) -> init.rs; cuddLCache.c (~22) -> lcache.rs; cuddAPI.c
  Set*/Read* thresholds (~50) -> api.rs; cuddBddIte.c (21) -> bdd_ite.rs:
  faithful.

Divergences found (independent list, before reading PROGRESS.md):
- D1 hooks: C walks the live hook list, Rust iterates a clone of the Vec.
  A hook added by a running hook is called in the same pass by C, not by
  Rust; a later hook removed by a running hook is skipped by C, called by
  Rust. CONFIRMED by audit_hook_lists_changed_by_running_hooks
  (AddB: C "ZACB|ZACB|", Rust "ZAC|ZACB|"). Sites: table.rs GC pre/post,
  reorder.rs reduce_heap pre/post, zdd_reord.rs pre/post.
- D2 swap_in_place out-of-memory restores the lists (C UB/corrupt).
- D3 GC free-list sentry NULL guard (unreachable).
- D4 non-wrapping u32 decrements on corrupted ref counts (debug panic vs C
  wrap; ddReportRefMess panics instead of abort).
- D5 timeout handler taken out during its call (no recursion).
- D6 cuddCacheLookup2Zdd NON_CONSTANT guard.
- D7 ShuffleHeap tree_level_entry (C reads uninitialised).
- D8 cache entries u32 + CacheOp tag spacing; address hashing.
- D9 zdd_free_univ empty guard.
- D10 allocation-failure branches emulated only by the arena limit.
- C defects mirrored: ddResizeTable / cuddInsertSubtables rollback,
  timeout-expired GC(0) in ddReorderPreprocess, AutodynEnable(NONE) NULL
  without error code, maxLive checked only on empty free list,
  UniqueInterZdd/UniqueConst keys++ before alloc.

Lessons / dead ends:
- Op::IthVar(i % size) divides by zero with 0 variables: use NewVar.
- Sample rows must be computed after a step (NewVar grows the size).
- Leaving strict mode as soon as cache stats differ loses most coverage;
  following the shared rule (drift accepted only when counters differ AND
  cache stats differ) keeps ~90% of steps strict.
- grep -v '^\s*\*' hides C lines starting with a pointer deref.

Test numbers (first passing run): max_live 203/203 strict (TOO_MANY_NODES
hit), max_memory_hard 189/189 (MAX_MEM_EXCEEDED hit), termination in
reorder 120/120 (CUDD_TERMINATION hit), random rare configs 689/762 strict.
