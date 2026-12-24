#!/usr/bin/env python3
"""Print a Markdown index table of the CD-*.md reports in the given directory (read-only).
Usage: python3 index_table.py cudd-rs/upstream_reports"""
import glob
import os
import re
import sys

d = sys.argv[1]
rows = []
for p in sorted(glob.glob(os.path.join(d, "CD-*.md"))):
    txt = open(p, encoding="utf-8").read()
    title = txt.splitlines()[0].lstrip("# ").split(":", 1)[1].strip()
    f = {}
    for m in re.finditer(r"^\|\s*(Kind|Severity|Evidence|Patch tested|Related)\s*\|\s*(.*?)\s*\|\s*$", txt, re.M):
        f[m.group(1)] = m.group(2)
    cid = os.path.basename(p)[:-3]
    sev = f.get("Severity", "?").split()[0].rstrip(",;:")
    ev = f.get("Evidence", "?")
    evl = ev.lower()
    if evl.startswith("reproduced"):
        ev = "reproduced (partly)" if "not reproduced" in evl else "reproduced"
    elif "not reproduced" in evl or "no visible" in evl or evl.startswith("source review"):
        ev = "source only"
    else:
        ev = "reproduced"
    pt = f.get("Patch tested", "?")
    pts = pt.split()[0].rstrip(",;(") if pt else "?"
    if "design" in pt.lower():
        pts = "no (design decision)"
    elif pts.lower() in ("n/a", "no", "documentation") and "doc" in pt.lower():
        pts = "n/a (docs)"
    kind = f.get("Kind", "?").replace("|", "/")
    title = title.replace("|", "\\|")
    rows.append((cid, title, kind, sev, ev, pts))

print("| Id | Title | Kind | Severity | Evidence | Patch tested |")
print("|---|---|---|---|---|---|")
for r in rows:
    print(f"| [{r[0]}]({r[0]}.md) | {r[1]} | {r[2]} | {r[3]} | {r[4]} | {r[5]} |")
from collections import Counter
print()
print("sev", dict(Counter(r[3] for r in rows)), file=sys.stderr)
print("pt", dict(Counter(r[5] for r in rows)), file=sys.stderr)
print("ev", dict(Counter(r[4] for r in rows)), file=sys.stderr)
