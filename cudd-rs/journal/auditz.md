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
