# Journal: UPSTREAM-A (upstream-ready C defect reports CD-001..CD-050)

Status line (keep current at the top): see the latest entry at the bottom.
Brief: .temp/briefs/UPSTREAM.md. Output: cudd-rs/upstream_reports/CD-NNN.md. Scratch: .temp/scratch-upstream-a/
(tools/qt.sh = repro before/after a fix; tools/mkobjs.sh = pristine object sets; tools/clean.py = output sanitiser;
repro/cdNNN.c = standalone reproducers; fixes/CD-NNN.diff = suggested fixes, each against pristine src_c).

## 2026-12-14 09:02 UTC start
- Range CD-001..CD-050. Skip: CD-042 (NOT REPRODUCED: no run-to-run variation in 2000 calls x 18 runs; the cache
  key dependence is by design). Everything else is VERIFIED (CD-044: 2 sites verified, the rest SOURCE-ONLY).
- run_all.sh on my range: 49 passed, 0 failed (all still reproduce on 2026-12-14).
- Plan: pristine object sets (plain -O2, san) in scratch; per-defect qt.sh patches only the touched files.
  Final: all diffs applied to one full copy, configure + make -j4 + make check, plus all repros against it.
- Parallel: 4 forks write CD-002..012, 013..024, 025..036, 037..050 (no 042/044); I write CD-001 (model) and CD-044.

## 2026-12-14 09:25 UTC all 49 reports written; combined make check done
- Forks A-D wrote CD-002..CD-050 (minus 042/044); I wrote CD-001 and CD-044. Every report's diff block was
  extracted from the Markdown and dry-run applied to pristine src_c: all apply. Privacy grep clean.
- Combined patched tree (.temp/scratch-upstream-a/combined: all fixes; CD-030 instead of CD-029, since it contains
  it; CD-006/CD-024 conflict in Cudd_bddAndAbstractLimit merged by hand there): configure + make -j4 + make check:
  28/30 pass. The two failures are expected output changes, attributed by variants:
  - cudd basic (r7x8.1.out): "Number of keys 999 -> 991" only, from CD-004 (fewer constants created);
  - nanotrav s641 (-clauses after group sifting): from CD-030. 87 -> 89 clauses; every old clause is equal to or
    subsumed by a new one, 9 new ones are stronger (unit G75 replaces G22|G75, G11|G75). Reports say so.
  - Without CD-004/CD-030 (and with CD-029): 30/30 pass.
- First CD-021 fix (EpdNormalize zero case) broke testextra/testobj (EpdMultiply assertion exponent == EPD_MAX_BIN). Fork B reworked it into Cudd_EpdCountMinterm (EpdMakeZero for the zero BDD); make check clean.
- CD-044: new standalone fault-injection repro also reproduces Cudd_addXeqy (3 crashes / 11 failures) and
  Cudd_addOuterSum (5 / 29), previously SOURCE-ONLY. Patch: 0 crashes, 0 DebugCheck errors (Walsh keeps 1 = CD-003,
  gone with CD-003's fix). Squeeze c-remap not reached (114 injected failures). Decreasing site is benign
  (NULL cached; lookup ignores NULL data: it only evicts an entry). dddmp failure label leaks loaded nodes (noted).
- Skipped: CD-042 (NOT REPRODUCED).
- Catalogue errors found (not edited, per brief):
  - CD-002: plain -O2 build also segfaults (catalogue cites san only).
  - CD-003: the ZDD "dead count" message is an artefact of the reproducer (deref of s before ref of z == s).
  - CD-004: title says ADD; a BDD argument pollutes the constant table the same way.
  - CD-011: nothing in the library calls Cudd_Prime (only C++ Cudd::Prime); the arithmetic is unsigned (wrap is
    defined, not UB as the correction note says).
  - CD-013: ASan reports a READ at st.c:536 (FIND_ENTRY reads bins[-2]), the SEGV comes from that, not a write.
  - CD-014: misses CorrelHash (cuddBddCorr.c:441-443).
  - CD-017: the -O2 build also accepts the 40-character token.
  - CD-023: also used by Cudd_ApaPrintDensity; UBSan also reports line 326.
  - CD-027: understated: at -O2, N = 31 gives a wrong constant for every c; c+-1, c+2, mask<<1 also overflow;
    rated medium in the report.
  - CD-029: plain build crashes too ((x0^x1)&!x2, order x1 x0 x2); ASan line 794; report suggests high.
  - CD-032: NPAnd(f,f)=1 and NPAnd(0,0)=1 are wrong results, not only a doc mismatch.
  - CD-039: endless recursion is in mintermsFromUniverse (cuddSplit.c:549-564).
  - CD-044: Xeqy and OuterSum sites are reproducible (were SOURCE-ONLY); severity by the catalogue's own scale is
    medium (failure path), not low.
- New issues seen in passing (not in the catalogue, not reported): EpdNormalize mishandles subnormals
  (EpdPow2(-1030)); EpdGetString(+NaN) prints 2.696540e+308; Cudd_addResidue 'if (n < 1 && m < 2)' should use || 
  (cuddAddWalsh.c:154); CD-046 nested read at cuddCompose.c:1571.
