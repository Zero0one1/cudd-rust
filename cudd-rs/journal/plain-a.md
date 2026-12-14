# Journal: PLAIN-A (plain-language sections for upstream reports CD-001..CD-050)

Task: insert "## In plain words" + "**Who is affected:**" after the header table of each
`cudd-rs/upstream_reports/CD-NNN.md` in CD-001..CD-050 (49 files, CD-042 not written).
Brief: `.temp/briefs/PLAIN.md`. Progress: see latest entry below. Insertion is done by
`.temp/scratch-plain-a/insert.py` (inserts text before the first `## ` heading after the table).

## 2026-12-14 10:26 UTC
- Start. Worktree clean at eb9a6ac. All 49 reports have `## Summary` as first heading after the table.
- Plan: read each report (Summary, Analysis, C code when needed), write sections in batches of ~10,
  commit per batch.

## 2026-12-14 10:45 UTC
- CD-001..CD-010 done (sections drafted in `.temp/scratch-plain-a/sec/`, inserted with insert.py).
  No errors found in these reports.

## 2026-12-14 11:00 UTC
- CD-011..CD-020 done. Checked callers in src_c: Cudd_Prime only via C++ wrapper; Mtr_FindGroup only
  in testmtr; Mtr_MakeGroup also via Cudd_MakeTreeNode / Cudd_MakeZddTreeNode; EpdGetString used by
  CUDD only for Cudd_EpdPrintMinterm. No errors found in these reports.

## 2026-12-14 11:20 UTC
- CD-021..CD-030 done. No errors found in these reports. Linked clause reports (029/030) to the
  primer's `cnf` anchor for "clause".

## 2026-12-14 11:45 UTC
- CD-031..CD-040 done. Checked the documentation of Cudd_CofMinterm, Cudd_bddNPAnd,
  Cudd_SubsetWithMaskVars and Cudd_bddCharToVect in src_c to describe them correctly.
  No errors found in these reports.

## 2026-12-14 12:05 UTC
- CD-041, CD-043..CD-050 done (CD-042 has no report). All 49 reports in range now have
  "## In plain words" + "**Who is affected:**". Edited one sentence of my own CD-040 section
  (replaced "which is common" with the report's random-test numbers). No errors found in the
  reports' other sections; nothing else changed.

## 2026-12-14 12:10 UTC
- Checks: 49 files, +655 -0 lines vs eb9a6ac (only insertions); exactly one section per report;
  all primer links use the 34 allowed anchors; no mention of Rust/agents/P-ids in the new sections.
  Verified the CD-041 "who is affected" claim (bound > number of variables never clips) against
  cuddMinHammingDistRecur. DONE.
