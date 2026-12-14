#!/usr/bin/env python3
"""Print uncovered line blocks with source text.

Usage: python3 -I show_unc.py REPORT FILE_REL [MINLEN]
"""
import os
import sys

S = os.environ.get("S", "/utils/trans_proj/.temp/scratch-cov")
WS = os.environ.get("WS", "/utils/trans_proj/.temp/wt/cov/cudd-rs")
SRC = os.path.join(WS, "cudd", "src") + "/"
rep, rel = sys.argv[1], sys.argv[2]
minlen = int(sys.argv[3]) if len(sys.argv) > 3 else 1
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import report  # noqa: E402

da = {}
cur = None
for line in open(os.path.join(S, "reports", rep, "export.lcov")):
    if line.startswith("SF:"):
        cur = line[3:].strip() == SRC + rel
    elif cur and line.startswith("DA:"):
        ln, c = line[3:].strip().split(",")[:2]
        if not report.is_excl(rel, int(ln)):
            da[int(ln)] = max(da.get(int(ln), 0), int(c))
src = open(SRC + rel).read().split("\n")
bad = sorted(x for x, c in da.items() if c == 0)
blocks, start, prev = [], None, None
for x in bad + [None]:
    if x is not None and prev is not None and x == prev + 1:
        prev = x
        continue
    if start is not None:
        blocks.append((start, prev))
    start = prev = x


def enclosing_fn(ln):
    for k in range(ln - 1, -1, -1):
        t = src[k].strip()
        if (" fn " in " " + t) and t.endswith(("{", "(")) or t.startswith(("fn ", "pub fn ", "pub(crate) fn ")):
            return t[:90]
    return "?"


for a, b in blocks:
    if b - a + 1 < minlen:
        continue
    print("=== %s:%d-%d (%d lines) in %s" % (rel, a, b, b - a + 1, enclosing_fn(a)))
    for k in range(max(a - 2, 1), b + 1):
        print("%5d%s %s" % (k, "!" if a <= k <= b else " ", src[k - 1]))
