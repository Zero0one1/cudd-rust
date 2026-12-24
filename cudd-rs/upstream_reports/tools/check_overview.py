#!/usr/bin/env python3
"""Check OVERVIEW.md: every report appears in exactly one group table, with the severity of the report; links and
anchors exist; the short list names exactly the reports with severity high. Usage: check_overview.py upstream_reports"""
import collections
import glob
import os
import re
import sys

d = sys.argv[1]
text = open(os.path.join(d, "OVERVIEW.md"), encoding="utf-8").read()
primer = open(os.path.join(d, "PRIMER.md"), encoding="utf-8").read()
short, groups = text.split("\n# Part A", 1)
errors = []


def severity(name):
    m = re.search(r"^\| Severity \| \**(\w+)", open(os.path.join(d, name), encoding="utf-8").read(), re.M)
    return m.group(1).lower() if m else "?"


reports = {f for f in map(os.path.basename, glob.glob(os.path.join(d, "*.md"))) if re.match(r"CD-|CUDD4-|DDDMP-", f)}
rows = re.findall(r"^\| \[[^\]]+\]\(([^)]+)\) \| \**(\w+)\** \|", groups, re.M)
count = collections.Counter(f for f, _ in rows)
errors += [f"{f}: in {count[f]} groups" for f in sorted(reports | set(count)) if count[f] != 1 or f not in reports]
errors += [f"{f}: severity {s}, report says {severity(f)}" for f, s in rows if f in reports and s != severity(f)]
high = {f for f in reports if severity(f) == "high"}
listed = set(re.findall(r"^\| \[[^\]]+\]\((CD-[^)]+)\)", short, re.M))
errors += [f"{f}: high, but not in the short list, or the other way round" for f in sorted(high ^ listed)]
for target in re.findall(r"\]\(([^)]+)\)", text):
    name, _, anchor = target.partition("#")
    if name and not os.path.exists(os.path.join(d, name)):
        errors.append(f"dead link {target}")
    if anchor and f'<a id="{anchor}">' not in (primer if name == "PRIMER.md" else text):
        errors.append(f"dead anchor {target}")
print("\n".join(errors) or f"OK: {len(reports)} reports, {len(high)} high, {len(set(re.findall(r'^## [0-9]+', groups, re.M)))} groups")
sys.exit(bool(errors))
