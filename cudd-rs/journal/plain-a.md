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
