# AUDIT journal (branch trans-v2-audit, worktree .temp/wt/audit)

Status (top lines = where I am): DONE. Review, tests, core-fix b7bfb69
(hook lists), PROGRESS.md V-audit row/deviations/log (90f30d9) committed;
gates green. Only the final report to the manager remains.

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

## 2026-12-14T02:40Z  D1 fixed, tests extended, PROGRESS updated

Status: core-fix b7bfb69 committed (run_hooks in api.rs; GC, ReduceHeap,
zddReduceHeap). PROGRESS.md: V-audit deviations subsection, Design issues
entry, work-package row, log lines. Remaining: commit PROGRESS + journal,
final report.

- Hook test extended to all 4 lists and BDD/ZDD reordering: 12/18 cases
  differed before the fix, 0 after.
- Random rare configs strengthened (tighter limits, autodyn with a
  threshold). At x50 they found: (a) C's cuddUniqueInterZdd keys++ before
  alloc (kept defect; DebugCheck fails identically on both sides), (b) C
  segfault after cuddZddInitUniv fails in cuddResizeTableZdd (univ NULL,
  sizeZ grown; port panics) -> test stops ZDD steps after a ZDD failure.
- Dead end: the Rust harness RSide::debug_check ORs check_keys into the
  result (Rust 3 vs C 1); compare Cudd_DebugCheck and Cudd_CheckKeys
  separately instead.
- PROGRESS.md read after the review: D5, D6, D7, D8, D10 and maxLive-only-
  on-empty-free-list were documented; D1 (fixed), ZDD keys defect, InitUniv
  failure UB, ResizeTable/InsertSubtables rollback, preprocess GC(0) on
  timeout, AutodynEnable(NONE), non-wrapping decrements, sentry/univ guards,
  swap OOM restore were not -> newly documented.
- Gates: build/doc 0 warnings; workspace 72 suites / 339 tests; fresh salt
  424242 difftest 20 suites / 64 tests; random salts 1-5 x50 green.

Correction: the previous entry's timestamp should read 2026-12-14T01:56Z
(date -u), not 02:40Z.
