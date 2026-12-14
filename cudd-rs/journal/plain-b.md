# Journal: PLAIN-B

**What:** add an "## In plain words" section (+ "**Who is affected:**" line) right after the header table of
each upstream report CD-051..CD-100 (`cudd-rs/upstream_reports/`), per `.temp/briefs/PLAIN.md`.
**Where up to:** see the latest entry below. Each committed report already has the section
(`grep -L "## In plain words" CD-0{51..99}.md CD-100.md` lists what's left).

## 2026-12-14T10:26:57Z start
Plan: read each report (header, summary, analysis, relevant C), write 4-8 sentences, commit every 10.

## 2026-12-14T10:28:09Z CD-051..060 done
Helper scripts in .temp/scratch-plain-b/ (extract.py reads a report minus diffs; insert.py inserts sections from a batch file).

