#!/usr/bin/env python3
"""Round 2 (V-mut2) tables.

  python3 -I report2.py DATA_DIR

Reads DATA_DIR/round2_original.jsonl (round-1 mutants re-run with mutrun2.py),
DATA_DIR/round2_new.jsonl + round2_new_mutants.json (new sample), the round-1
phase-1 data and the round-2 classification (round2_classification.json), and
prints the Markdown tables of MUTATION_REPORT.md, round 2.
"""
import json
import os
import sys
from collections import Counter, defaultdict

# round-1 survivors after V-gaps (PROGRESS.md, V-gaps log) and the unplaceable one
VGAPS_SURV = set("M006 M014 M019 M024 M032 M045 M058 M071 M083 M104 M117 M143 M156 M200 M201 M211 M231 M248".split())
VGAPS_UNLOC = {"M170"}


def load(p):
    return [json.loads(ln) for ln in open(p)] if os.path.exists(p) else []


def pct(a, b):
    return "%d%%" % round(100.0 * a / b) if b else "-"


def base(f):
    return f.replace("cudd/src/cudd/", "").replace("cudd/src/mtr/", "mtr/")


def main():
    d = sys.argv[1]
    p1 = {r["id"]: r for r in load(os.path.join(d, "phase1_results.jsonl"))}
    r2 = {r["id"]: r for r in load(os.path.join(d, "round2_original.jsonl"))}
    print("## Original set: per file\n")
    print("| file | viable (r1) | r1 configured | after V-gaps | round 2 (placed) | round 2 rate |")
    print("|---|---|---|---|---|---|")
    rows = defaultdict(lambda: [0, 0, 0, 0, 0])
    for mid, r in p1.items():
        if r["outcome"] not in ("killed", "survived"):
            continue
        f = base(r["file"])
        rows[f][0] += 1
        rows[f][1] += r["outcome"] == "killed"
        rows[f][2] += mid not in VGAPS_SURV and mid not in VGAPS_UNLOC
        n = r2.get(mid)
        if n and n["outcome"] in ("killed", "survived"):
            rows[f][3] += 1
            rows[f][4] += n["outcome"] == "killed"
    tot = [0] * 5
    for f in sorted(rows):
        v = rows[f]
        tot = [a + b for a, b in zip(tot, v)]
        print("| %s | %d | %d (%s) | %d (%s) | %d/%d | %s |" % (f, v[0], v[1], pct(v[1], v[0]), v[2], pct(v[2], v[0]),
                                                           v[4], v[3], pct(v[4], v[3])))
    print("| **total** | %d | %d (%s) | %d (%s) | %d/%d | %s |\n" % (tot[0], tot[1], pct(tot[1], tot[0]), tot[2],
                                                                pct(tot[2], tot[0]), tot[4], tot[3], pct(tot[4], tot[3])))
    oc = Counter(r["outcome"] for r in r2.values())
    print("round-2 outcomes (original set):", dict(oc))
    surv = sorted(m for m, r in r2.items() if r["outcome"] == "survived")
    print("survivors:", " ".join(surv))
    print("killed although V-gaps survivors:", " ".join(sorted(m for m in VGAPS_SURV if r2.get(m, {}).get("outcome") == "killed")))
    print("killed by:", Counter(r.get("killed_by") for r in r2.values() if r["outcome"] == "killed").most_common())
    print("how:", Counter(r.get("how") for r in r2.values() if r["outcome"] == "killed"))
    print("previously killed (r1 configured) now surviving:",
          [m for m, r in r2.items() if r["outcome"] == "survived" and p1.get(m, {}).get("outcome") == "killed"])

    nm = {m["id"]: m for m in json.load(open(os.path.join(d, "round2_new_mutants.json")))["mutants"]} \
        if os.path.exists(os.path.join(d, "round2_new_mutants.json")) else {}
    rn = {r["id"]: r for r in load(os.path.join(d, "round2_new.jsonl"))}
    cls = json.load(open(os.path.join(d, "round2_classification.json"))) \
        if os.path.exists(os.path.join(d, "round2_classification.json")) else {}
    if not rn:
        return
    print("\n## New set: per file\n")
    print("| file | mutants | viable | killed | rate | survivors | after new tests |")
    print("|---|---|---|---|---|---|---|")
    rows = defaultdict(lambda: [0, 0, 0, [], 0])
    for mid, m in nm.items():
        f = base(m["file"])
        rows[f][0] += 1
        r = rn.get(mid)
        if not r:
            continue
        if r["outcome"] in ("killed", "survived"):
            rows[f][1] += 1
            rows[f][2] += r["outcome"] == "killed"
            if r["outcome"] == "survived":
                rows[f][3].append(mid)
                rows[f][4] += cls.get(mid, {}).get("new_test") == "KILLED"
    tot = [0, 0, 0, 0, 0]
    for f in sorted(rows, key=lambda f: -rows[f][0]):
        v = rows[f]
        tot = [tot[0] + v[0], tot[1] + v[1], tot[2] + v[2], tot[3] + len(v[3]), tot[4] + v[4]]
        print("| %s | %d | %d | %d | %s | %d | %d (%s) |" % (f, v[0], v[1], v[2], pct(v[2], v[1]), len(v[3]),
                                                           v[2] + v[4], pct(v[2] + v[4], v[1])))
    print("| **total** | %d | %d | %d | %s | %d | %d (%s) |\n" % (tot[0], tot[1], tot[2], pct(tot[2], tot[1]), tot[3],
                                                                tot[2] + tot[4], pct(tot[2] + tot[4], tot[1])))
    print("outcomes:", dict(Counter(r["outcome"] for r in rn.values())))
    print("\n| operator | viable | killed | rate |\n|---|---|---|---|")
    ops = defaultdict(lambda: [0, 0])
    for r in rn.values():
        if r["outcome"] in ("killed", "survived"):
            ops[r["op"]][0] += 1
            ops[r["op"]][1] += r["outcome"] == "killed"
    for op in sorted(ops):
        print("| %s | %d | %d | %s |" % (op, ops[op][0], ops[op][1], pct(ops[op][1], ops[op][0])))
    print("\nfirst killer (suite):")
    kb = Counter(r.get("killed_by", "").split(":")[0] + ":" + r.get("killed_by", "").split(":")[-1]
                 for r in rn.values() if r["outcome"] == "killed")
    print(kb.most_common())
    print("how:", Counter(r.get("how") for r in rn.values() if r["outcome"] == "killed"))
    print("\n| id | file:line | operator | mutation | class | note |\n|---|---|---|---|---|---|")
    for mid in sorted(m for m, r in rn.items() if r["outcome"] == "survived"):
        m, r = nm[mid], rn[mid]
        c = cls.get(mid, {})
        orig = m.get("orig", "")
        print("| %s | %s:%s | %s | %s | %s | %s |" % (mid, base(m["file"]), r.get("new_line", m["line"]), m["op"],
                                                     m["desc"].replace("|", "\\|")[:70], c.get("class", "?"),
                                                     c.get("note", "").replace("|", "\\|")))
    print("\nclasses:", dict(Counter(cls.get(m, {}).get("class", "?") for m, r in rn.items() if r["outcome"] == "survived")))


if __name__ == "__main__":
    main()
