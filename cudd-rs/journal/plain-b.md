# Journal: PLAIN-B

**What:** add an "## In plain words" section (+ "**Who is affected:**" line) right after the header table of
each upstream report CD-051..CD-100 (`cudd-rs/upstream_reports/`), per `.temp/briefs/PLAIN.md`.
**Where up to:** see the latest entry below. Each committed report already has the section
(`grep -L "## In plain words" CD-0{51..99}.md CD-100.md` lists what's left).

## 2026-12-14T10:26:57Z start
Plan: read each report (header, summary, analysis, relevant C), write 4-8 sentences, commit every 10.

## 2026-12-14T10:28:09Z CD-051..060 done
Helper scripts in .temp/scratch-plain-b/ (extract.py reads a report minus diffs; insert.py inserts sections from a batch file).

## 2026-12-14T10:29:54Z CD-061..070 done
Correction in CD-063 (Summary + Analysis): the report said the reclaim takes the node "0 -> 1" / "revived with
reference count 1". cuddReclaimZdd (cuddRef.c:591-626) ends with cuddSatDec(n->ref), so the root keeps ref 0 and is only
taken off the dead counts; reworded to that. Conclusion (abort at GC) unchanged.

## 2026-12-14T10:30:59Z CD-071..080 done

## 2026-12-14T10:31:48Z CD-081..090 in progress (081-089 inserted)

## 2026-12-14T10:32:04Z CD-081..090 done (091, 092 inserted too)

