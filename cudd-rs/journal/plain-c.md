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

## 2026-12-14 10:31 UTC done
All 47 reports in range (CD-101..110, 112..130, 132..147, 149, 151) have '## In plain words' + 'Who is affected'.
Validation script: every section sits between the header table and '## Summary', links use only the
brief's PRIMER anchors, 4-8 sentences, no Rust/agent/hype words. No other section of any report changed.
Notes for the manager (not edited, outside my remit): every report ends with 'Found while porting CUDD
3.0.0 to Rust (cudd-rust).' (pre-existing). No report found wrong; points I had to read the C to get right:
CD-101 (only the header is wrong, clauses fine: nVarInSupport used only at dddmpStoreCnf.c:512),
CD-147 (lazy sifting uses pairIndex only to break ties by distance, cuddGroup.c:1622-1645).
