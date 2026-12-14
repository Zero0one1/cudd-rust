#!/usr/bin/env python3
"""Markdown before/after table from two report dirs.

Usage: python3 -I table.py BEFORE AFTER
"""
import os
import sys

S = os.environ.get("S", "/utils/trans_proj/.temp/scratch-cov")


def load(name):
    rows = {}
    with open(os.path.join(S, "reports", name, "files.tsv")) as f:
        next(f)
        for line in f:
            p = line.rstrip("\n").split("\t")
            rows[p[0]] = [int(p[1]), int(p[2]), int(p[4]), int(p[5]), int(p[7]), int(p[8])]
    return rows


def pc(c, n):
    return "%.1f" % (100.0 * c / n) if n else "-"


b, a = load(sys.argv[1]), load(sys.argv[2])
print("| file | lines | line % before | after | region % before | after | functions | func % before | after |")
print("|---|---:|---:|---:|---:|---:|---:|---:|---:|")
groups = {}
for f in sorted(set(a) | set(b)):
    x = b.get(f, [0] * 6)
    y = a.get(f, [0] * 6)
    g = f.split("/")[0]
    gg = groups.setdefault(g, [[0] * 6, [0] * 6])
    for i in range(6):
        gg[0][i] += x[i]
        gg[1][i] += y[i]
    mark = "**" if pc(y[1], y[0]) != pc(x[1], x[0]) else ""
    print("| %s | %d | %s | %s%s%s | %s | %s | %d | %s | %s |" % (
        f, y[0], pc(x[1], x[0]), mark, pc(y[1], y[0]), mark, pc(x[3], x[2]), pc(y[3], y[2]),
        y[4], pc(x[5], x[4]), pc(y[5], y[4])))
print()
print("| group | lines | line % before | after | region % before | after | functions | func % before | after |")
print("|---|---:|---:|---:|---:|---:|---:|---:|---:|")
tot = [[0] * 6, [0] * 6]
for g, (x, y) in sorted(groups.items()):
    for i in range(6):
        tot[0][i] += x[i]
        tot[1][i] += y[i]
    print("| %s | %d | %s | %s | %s | %s | %d | %s | %s |" % (
        g, y[0], pc(x[1], x[0]), pc(y[1], y[0]), pc(x[3], x[2]), pc(y[3], y[2]), y[4], pc(x[5], x[4]), pc(y[5], y[4])))
x, y = tot
print("| **total** | %d | %s | %s | %s | %s | %d | %s | %s |" % (
    y[0], pc(x[1], x[0]), pc(y[1], y[0]), pc(x[3], x[2]), pc(y[3], y[2]), y[4], pc(x[5], x[4]), pc(y[5], y[4])))
