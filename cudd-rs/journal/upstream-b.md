# Journal: UPSTREAM-B (upstream-ready C defect reports CD-051..CD-100)

**What:** one upstream-ready Markdown report per VERIFIED / SOURCE-ONLY defect CD-051..CD-100
(`cudd-rs/upstream_reports/CD-NNN.md`), per `.temp/briefs/UPSTREAM.md`.
**Where up to:** see the latest entry at the bottom.
**Resume:** scratch `.temp/scratch-upstream-b/` (base = clean C copy, configured + built + make check
passed; fN = per-batch patched copies; tools/build-san.sh = ASan/UBSan libcudd.a from a source copy).

## 2026-12-14 09:03 UTC — plan

- Range CD-051..CD-100: VERIFIED 46 (all reproducers PASS against cinstall/cinstall-san today:
  48 incl. cd086b/cd087b), SOURCE-ONLY 3 (CD-071, CD-088, CD-092), CD-089 listed NOT REPRODUCED but the
  entry says "reproduced since" (lockstep only) -> treated as VERIFIED per brief; a standalone
  reproducer is attempted.
- Skipped: none (no DUPLICATE/REFUTED entries in the range).
- CD-086 and CD-087 reports include the round-2 additions (cd086b, cd087b; C_DEFECTS_R2.md).
- Baseline: clean copy of src_c built out of tree (`--enable-obj --enable-dddmp`, -O2 -g);
  `make check`: 30/30 PASS in 18 s. Autotools needed all source timestamps normalised
  (touch old, then aclocal.m4, then configure/Makefile.in/config.h.in), else make tries automake-1.14.
- Work split into 5 parallel forks by area (ADD 051-060, ZDD 061-071, reordering 072-080,
  ZDD trees/reordering 081-089, approx/export/dddmp 090-100); each patches its own copy, builds with
  make -j1/-j2, and returns notes that are appended here.

## 2026-12-14 (date -u: see commit) — all 50 reports drafted by 5 forks; committing

- F1 (051-060), F2 (061-071), F3 (072-080), F4 (081-089), F5 (090-100) all finished; reports in
  upstream_reports/CD-051..CD-100.md (50 files). Each fork: `make -j1 check` 30/30 with its whole patch set.
- Fork journal lines:
  - F1 09:05-09:12: repros public cudd.h only; all reproduce; patches CD-051..060, make check 30/30; ASan/UBSan
    clean after patch for 055/056/057. CD-056 catalogue fix insufficient (rhs merges into column 0: E(0)=4.5);
    CD-052/CD-060 line numbers off by ~3. CD-059 repro now public-API only (termination callback).
  - F2 09:16: CD-071 REPRODUCED (with CD-061 fixed, 200 zddDivide under ZDD autodyn: CheckZeroRef 60 -> 0), plus a
    second leak (tmp on intersect failure). CD-064 also segfaults in the plain build. CD-070 = design decision
    (root cause: pv-over-nv construction in cuddZddProduct :481/:553 and cuddZddWeakDivF :954/:964).
    CD-062 adds DD_ZDD_DIFF_CONST_TAG 0xaa next to CD-051's 0xa6 (textual conflict when combining).
  - F3 09:55: CD-075 C exact reordering non-optimal ~1% (8/1000 n=5, 8/500 n=6, 3/200 n=7); catalogue fix
    insufficient, second cause computeLB on stale table; tested fix 0/1900. CD-073 catalogue fix would return 0
    (ddWindow2 also returns 0 on one level); patched to return 1. CD-072 real sites ddCheckPermuation and
    ddUpdateMtrTree. Side findings (unverified): checkSymmInfo absolute vs relative level (cuddExact.c:934);
    ANNEALING hang with 1 var + group of size 2; mtr.h not installed. CD-077/079 design, CD-076 doc only.
  - F4 ~09:15-10:30: CD-088 REPRODUCED via --wrap=malloc (DebugCheck 1, CheckKeys 2); CD-089 REPRODUCED
    standalone (raw Mtr_MakeGroup, hang at cuddGroup.c:1310; Cudd_MakeTreeNode control OK); CD-084 BDD twin
    reproduced (seed 344). CD-086/CD-088 design decisions; CD-089 doc patch. CD-087 patch covers 4 unchecked GCs.
  - F5 09:05-09:19: CD-096 catalogue fix wrong (Cudd_Ref does not reclaim); CD-098 mode-2 DebugCheck failure
    is order dependent; CD-091 also leaks (ASan 200928 bytes) -> fixed. New, unreported: Cudd_DebugCheck
    segfaults in debugFindParent when a constant has a ref error; installed dddmp.h needs config.h/util.h.
    CD-094 design decision.
- Skipped: none. Status: drafts complete; next = my review pass (format, privacy, combined patch check).

## 2026-12-14 09:58 UTC — review pass and combined check; DONE

- Structure check: all 50 reports have the brief's table rows and sections in order; no local paths,
  user names or internal references (only the one closing line).
- Combined check: every inline diff of the 50 reports extracted and applied to one fresh pristine copy
  (skipping CD-063 = CD-062's patch, CD-064 = included in CD-065, CD-079 option 1 doc diff). Only
  conflict: CD-062's DD_ZDD_DIFF_CONST_TAG 0xaa line next to CD-051's 0xa6 (applies with fuzz 3; both
  reports mention it). Build clean (same 3 warnings as baseline), `make check` 30/30 PASS.
- Catalogue reproducers against the combined library (plain + ASan): 40 of 48 no longer reproduce;
  still reproduce as expected: 052, 068, 076 (doc-only), 070, 086/086b, 094 (design decisions, no code
  diff) and cd098. cd098 is a probe artefact: its unreferenced Cudd_bddAnd(x0,x1) makes DebugCheck
  fail once x0&x1 is no longer a loaded root; roots are right, and F5's standalone CD-098 repro is clean
  (CheckZeroRef 0, DebugCheck 0 in modes 1 and 2). cd074 under ASan shows only cuddGenetic.c:647
  (CD-014, pre-existing hash overflow).
- Totals: 50 written, 0 skipped. Patch tested yes 40; n/a doc-only 4 (052, 068, 076, 089); design
  decision 6 (070, 079 [code option tested], 086, 088, 094; 060 partly doc). Status changes vs
  catalogue: CD-071 and CD-088 (SOURCE-ONLY) and CD-089 (NOT REPRODUCED) are now reproduced standalone.
- Cleanup: review_queue/upstream-b-scratch-cleanup.py (+ .md) frees ~1.2 GB, keeps patched src copies,
  diffs and repro sources.
- 09:58 UTC correction to the totals above: Patch tested yes 41 (incl. CD-060, whose 0*inf part is doc-only, and CD-092, behaviour unchanged), n/a doc-only 4, no (design decision) 5 (070, 079, 086, 088, 094).
