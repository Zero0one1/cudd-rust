# auditz journal

Role: AUDITZ reviewer. Line-by-line audit of ZDD code (cuddZdd*.c vs cudd/src/cudd/zdd_*.rs + ZDD parts of table.rs).
Status: see latest entry.

## Mon Dec 14 01:59:13 UTC 2026 start
Plan: reorder files (Reord/Symm, Lin/Group) audited by two read-only sub-reviewers whose findings I re-verify; I audit Setop, Funcs, Isop, Port, Util, Count, Misc and skim table.rs ZDD parts myself. Then lockstep tests for suspected divergences, fixes as core-fix commits, then PROGRESS.md comparison.

## Mon Dec 14 02:03:10 UTC 2026 own audit pass done (Setop, Funcs, Isop, Port, Util, Count, Misc, table.rs ZDD parts)
Faithful on control flow, cache tags (each C fn-pointer tag has its own CacheOp; DiffConst shares CuddZddDiff as in C; Isop shares CuddBddIsop + CuddZddIsop; MakeBddFromZddCover/PortToBdd use BDD lookup1, PortFromBdd lookup1Zdd as in C), deref order and error paths.
Candidates:
- C1 cuddCacheLookup2Zdd: Rust adds !data.is_null() guard. C does Cudd_Regular(DD_NON_CONSTANT)->ref = NULL->ref when Cudd_zddDiffConst / cuddZddDiff hits a NON_CONSTANT entry stored by DiffConst => C segfault (UB). To confirm with a C probe.
- C2 cuddZddGetCofactors2: Rust refs f1 across 2nd subset (C bug fix, documented in doc comment).
- C3 Isop U<L: exit(1) -> panic (doc comment).
- C4 WeakDiv/WeakDivF/Divide(F)(f, empty): v = CUDD_CONST_INDEX -> permZ OOB (C UB) / Divide: cuddUniqueInterZdd(CONST_INDEX) -> resize 2^31 vars. Rust: index panic / huge alloc.
- C5 odd sizeZ + Product/WeakDiv/MakeBdd on top var 2k: cofactors3 reads permZ[2k+1] beyond sizeZ (C uninitialised, Rust 0).
- C6 cuddZddWeakDiv(F): q deref'd before use in intersect (latent C UAF, replicated faithfully, not a divergence).

## Mon Dec 14 02:11:56 UTC 2026 sub-reviews in, probes written, fix 1
- Sub-reviewer Reord/Symm: no normal-path divergence; hook-list snapshot (Rust clones the hook Vec, C walks the live list) observable; OOM-only and C-OOB items.
- Sub-reviewer Lin/Group: no normal-path divergence; UndoMoves OOM unchecked in C (crash) vs Rust continues; zddFindNodeHiLo permZ past sizeZ (already a documented deviation in code); sizeZ==0 treeZ index invpermZ[0] uninit.
- difftest/tests/auditz_zdd.rs: lockstep probes for ZDD ops on index >= sizeZ (easy and reallocating resize after shuffle), PortFromBdd with sizeZ<size, PortToBdd with sizeZ>size, VarsFromBddVars with sizeZ>size*mult, Diff after DiffConst (Rust only; C crashes).
- FOUND: addMultiplicityGroups vmask/lmask (dd->size entries) indexed up to sizeZ/mult -> ASan heap-buffer-overflow in C (cuddAPI.c:4756); Rust panicked. Trigger: Cudd_Init(3,9,..)+Cudd_zddVarsFromBddVars(dd,2), or BDD tree past size. C result heap-dependent (fresh process: groups extra vars, reads invpermZ garbage e.g. index 97; in difftest process: skips them). Fix: deterministic, vmask past end = grouped, lmask past end = free + grow.

## Mon Dec 14 02:13:04 UTC 2026 fix 2 + PROGRESS comparison
- FOUND+FIXED (4baf3f1): hook lists ran on a clone() snapshot (zdd_reord, reorder, table GC x3). C walks the live list. Lockstep test hooks::hook_list_mutation: C a=2 b=1 c=0 g=2, Rust was a=1 c=1 g=1. New DdManager::cudd_run_hooks (api.rs) emulates hook=hook->next via fn address.
- PROGRESS already documents: DiffConst NON_CONSTANT guard, GetCofactors2 ref, Isop exit->panic, division by empty, FindNodeHiLo permZ past sizeZ, generic OOB->panic (G4b), Divide leak on OOM.
- NOT documented before: hook walk (fixed), multiplicity vmask overflow for sizeZ>m*size with size>=1 (fixed; spec only has size==0), Symm re-sift ZDD_MV_OOM unchecked (C crash, Rust continues), Lin UndoMoves OOM unchecked (same), MakeZddTreeNode with sizeZ==0 reads invpermZ[0] uninit (Rust 0), odd sizeZ cover ops read permZ[sizeZ] (C uninit, Rust 0), WeakDiv/WeakDivF intersect with q after deref (latent C UAF, kept), zddCount int overflow (C signed UB, Rust wraps).
- Next: full workspace test (running), fresh-salt difftest, PROGRESS row/deviations/log, commit.

## Mon Dec 14 02:22:37 UTC 2026 gates + wrap-up
- cargo test --workspace (default salt): 351 passed, 0 failed, no warnings. difftest with CUDD_DIFFTEST_SALT=24291713: 67 passed. (A first try with a hex salt parsed as 0, so it was the default salt again; salt() only takes decimal.) cargo doc: 0 warnings.
- Coordinator: 4baf3f1 (hook walk) is the third independent find; stress e56faad and audit b7bfb69 have the same fix, not merged yet. Kept as is for the integrator. e03fea3 is not in PENDING_FIXES.md (new).
- PROGRESS: V-auditz row, deviations subsection, design-issue bullets, log line.

## Mon Dec 14 03:09:13 UTC 2026 round 2
- 521b770: difftest::env_parse; salt()/scale()/G4A_CACHE and the test env_u64 helpers (also 3 cudd-crate tests, inlined) panic on malformed values. Test env_parse.rs.
- f428465: ops_g4b::run_script (additions only) + auditz_zdd_reorder.rs, 7 tests. No divergence.
- Two hangs found while writing them, both in C and Rust alike (AUDITZ_RUST_FIRST): SymmSiftConv on a non-fixed leaf (0,5) (known G4b class; my test flag was too loose), and realign with nested BDD groups: bddFixTree low = perm[index] stale (root low 2 size 6 on 6 vars) -> next ZDD sift loops. Pinned by realign_fix_tree_stale_low; documented.
- Gates: workspace 359 passed / 0 warnings; salt 91827364 difftest 75 passed; doc 0 warnings.
