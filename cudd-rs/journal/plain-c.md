# Journal: PLAIN-C

Task: add an "## In plain words" section (+ "**Who is affected:**" line) right after the header table
of each upstream report CD-101..CD-151 (47 files that exist: 111, 131, 148, 150 not written).
Brief: /utils/trans_proj/.temp/briefs/PLAIN.md. Worktree .temp/wt/plain-c, branch trans-v2-plain-c.
Status line (update as I go): see the latest entry below.

## 2026-12-14 10:26 UTC start
Plan: read each report (summary, analysis, C code where needed), write section, commit every ~10.

## 2026-12-14 10:29 UTC progress
Done and committed: CD-101..110, 112..126 (25). Helper scripts in .temp/scratch-plain-c (extract.py prints
table/summary/analysis; insert.py inserts sec/CD-NNN.txt after the table, idempotent). Next: CD-127..151.
