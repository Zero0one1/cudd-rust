# PRIMER agent journal

Task: write `cudd-rs/upstream_reports/PRIMER.md` (plain-language intro to CUDD for undergrads, 250-450 lines,
fixed anchors listed in `.temp/briefs/PLAIN.md`), then insert a 2-3 line "New to CUDD?" paragraph in
`upstream_reports/README.md` after its first paragraph. Branch trans-v2-primer, worktree .temp/wt/primer.
Status: see latest entry below.

## 2026-12-14 10:26 UTC start
- Read briefs. Plan: survey report topics (Kind/Affects), check facts in src_c (cuddInt.h, cudd.h, cuddTable.c,
  cuddRef.c, cuddCache.c, cuddReorder.c, ...), write PRIMER.md, then README paragraph. Commit.
## 2026-12-14 10:30 UTC facts checked, writing
- Verified in src_c: DdNode layout (index/ref halfwords, next, T/E or value), complement bit macros (cudd.h:293-347),
  logical zero = Not(one) and != ADD zero, epsilon 1e-12 with bit-hash of constants (cuddTable.c:1540-1560),
  64-bit ref counts do not saturate (cuddInt.h:907-929), RecursiveDeref (cuddRef.c:120), GC clears cache
  (cuddTable.c:812), dead count != deleted message (cuddTable.c:3208), reorder trigger + reordered flag
  (cuddTable.c cuddUniqueInter, cuddReorder.c:259), swap rewrites nodes in place, error codes (cudd.h:152-159),
  util MMout_of_memory exits (util/safe_mem.c), make check = 6 TAP scripts, 30 tests.
- Ran small C programs against cinstall (scratch-primer): x&y DagSize 3; (x&y)|z DagSize 4, 5 minterms;
  pairs function 7 nodes vs 15 with bad order, sifting back to 7; ZDD {{a,b},{c}} DagSize 5; ADD x+y DagSize 6;
  Cudd_addConst(0.5) and (0.5+1e-13) are different nodes (different buckets).
## 2026-12-14 10:37 UTC PRIMER.md written, README paragraph added
- PRIMER.md: 481 lines (a little over the 450 target after two trimming passes; content kept), all 34 anchors
  from the brief, in the brief's order; internal links checked (none broken). Reflowed at 105 columns with
  .temp/scratch-primer/reflow.py (word-level diff empty).
- Corrections made while checking against src_c: CountMinterm negates children on complement edges (not
  max - count, that is the Ldbl variant); ADD abstractions are sum/product/OR (not max/min); sifting orders
  variables by subtable size; ref counts saturate only on 32-bit; 'ivmai' named as user only; cuddorg
  README says develop branch + tag 4.0.0-rc1 (no '4.0.0 branch'); swap step has linear/ZDD variants.
- README.md: inserted one 3-line paragraph after the first paragraph; nothing else touched.
- Status: DONE (pending commit).
## 2026-12-14 10:38 UTC committed 510cbd0. Task complete. Scratch files (small test programs) left in .temp/scratch-primer/.
