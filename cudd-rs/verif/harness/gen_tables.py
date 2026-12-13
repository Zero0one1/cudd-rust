#!/usr/bin/env python3
"""Merge phase 1/2/3 results and validation logs into markdown tables.

python3 -I gen_tables.py SCRATCH_DIR PRISTINE_ROOT CLASSIFY.json > tables.md
"""
import glob
import json
import os
import re
import sys
from collections import Counter, defaultdict

LAYERS = ["oracle", "difftest", "golden"]


def load(pattern):
    out = {}
    for f in sorted(glob.glob(pattern)):
        for ln in open(f):
            r = json.loads(ln)
            if "failed to run command" in ln and r["id"] in out:
                continue
            out[r["id"]] = r
    return out


def pct(a, b):
    return "%.0f%%" % (100.0 * a / b) if b else "-"


def main():
    sd, pristine, cls_path = sys.argv[1:4]
    muts = {m["id"]: m for m in json.load(open(os.path.join(sd, "mutants.json")))["mutants"]}
    p1 = load(os.path.join(sd, "results[0-9].jsonl"))
    p2 = load(os.path.join(sd, "surv_*.jsonl"))
    p3 = load(os.path.join(sd, "p3_*.jsonl"))
    cls = json.load(open(cls_path)) if os.path.exists(cls_path) else {}
    newkill = {}
    for f in sorted(glob.glob(os.path.join(sd, "validate_final*.txt"))):
        for ln in open(f):
            p = ln.split()
            if len(p) > 4 and p[0].startswith("M"):
                newkill[p[0]] = p[4] == "KILLED"
    # invalid mutants: inside /* */ comments
    invalid = set()
    texts = {}
    for mid, m in muts.items():
        t = texts.setdefault(m["file"], open(os.path.join(pristine, m["file"])).read())
        for x in re.finditer(r"/\*.*?\*/", t, re.S):
            if x.start() <= m["start"] < x.end():
                invalid.add(mid)
    rows = []
    for mid, r in sorted(p1.items()):
        if mid in invalid or r["outcome"] == "unviable":
            continue
        k = set(r["killed_by"])
        anydiff = "difftest" in k
        if not anydiff and mid in p3 and p3[mid]["all_difftests"]["status"] != "pass":
            anydiff = True
        if not anydiff and mid in p2 and p2[mid]["all_difftests"]["status"] != "pass":
            anydiff = True
        scaled = mid in p2 and p2[mid]["scaled"]["status"] != "pass"
        rows.append(dict(r, k=k, anydiff=anydiff, scaled=scaled))
    n_all = len([1 for m in p1.values()])
    print("## Totals\n")
    print("- mutants sampled and run: %d; invalid (mutation inside a `/* */` comment): %d; did not compile: %d; viable: %d" % (
        n_all, len(invalid & set(p1)), sum(1 for r in p1.values() if r["outcome"] == "unviable"), len(rows)))
    killed = [r for r in rows if r["k"]]
    print("- killed by the suite (any layer, default scale): %d / %d = %s" % (len(killed), len(rows), pct(len(killed), len(rows))))
    k2 = [r for r in rows if r["k"] or r["anydiff"]]
    print("- killed when every difftest suite runs on every mutant: %d / %d = %s" % (len(k2), len(rows), pct(len(k2), len(rows))))
    k3 = [r for r in rows if r["k"] or r["anydiff"] or r["scaled"]]
    print("- plus the module's difftest at scale x5 with a fresh salt: %d / %d = %s" % (len(k3), len(rows), pct(len(k3), len(rows))))
    k4 = [r for r in rows if r["k"] or r["anydiff"] or r["scaled"] or newkill.get(r["id"])]
    print("- plus the 5 new targeted tests: %d / %d = %s" % (len(k4), len(rows), pct(len(k4), len(rows))))
    print()
    print("### Kill rate per layer (each layer run on every viable mutant)\n")
    print("| layer | kills | rate |")
    print("|---|---|---|")
    for l in LAYERS:
        n = sum(l in r["k"] for r in rows)
        print("| %s | %d | %s |" % (l + (" (module's own suite)" if l == "difftest" else ""), n, pct(n, len(rows))))
    n = sum(r["anydiff"] for r in rows)
    print("| difftest (any of the 6 suites) | %d | %s |" % (n, pct(n, len(rows))))
    print()
    print("### Exclusive and overlapping kills (phase 1 layers)\n")
    print("| killed by | mutants | share of viable |")
    print("|---|---|---|")
    combo = Counter(" + ".join(l for l in LAYERS if l in r["k"]) or "none (survived)" for r in rows)
    order = ["oracle", "difftest", "golden", "oracle + difftest", "oracle + golden", "difftest + golden", "oracle + difftest + golden", "none (survived)"]
    for c in order:
        print("| %s | %d | %s |" % (c, combo.get(c, 0), pct(combo.get(c, 0), len(rows))))
    print()
    # kill kinds
    def kinds(layer):
        ks = set()
        for b, x in layer["runs"].items():
            if x["status"] == "pass":
                continue
            if x["status"] in ("timeout", "crash"):
                ks.add(x["status"])
            elif "cudd/src/" in x["info"].split("|")[0]:
                ks.add("library panic")
            else:
                ks.add("assertion")
        return ks
    print("### Cost per layer (wall time of the layer on mutants it did not kill, i.e. full runs; machine load 25-30 on 20 cores)\n")
    print("| layer | mean s | median s | kills per 100 s of layer time |")
    print("|---|---|---|---|")
    for l in LAYERS:
        ts = sorted(sum(x["secs"] for x in r["layers"][l]["runs"].values()) for r in rows if l not in r["k"])
        allt = sum(sum(x["secs"] for x in r["layers"][l]["runs"].values()) for r in rows)
        kills = sum(l in r["k"] for r in rows)
        if ts:
            print("| %s | %.1f | %.1f | %.1f |" % (l, sum(ts) / len(ts), ts[len(ts) // 2], 100.0 * kills / allt))
    for g in ("core", "bddops", "reorder", "add"):
        ts = sorted(sum(x["secs"] for x in r["layers"]["difftest"]["runs"].values()) for r in rows if "difftest" not in r["k"] and r["group"] == g)
        if ts:
            print("| difftest (%s suite) | %.1f | %.1f | |" % (g, sum(ts) / len(ts), ts[len(ts) // 2]))
    print()
    print("### How the killing layer noticed (per layer, a mutant can count in several)\n")
    print("| layer | assertion / mismatch | library panic (bounds, overflow, debug_assert) | timeout (hang) | crash (signal) |")
    print("|---|---|---|---|---|")
    for l in LAYERS:
        c = Counter()
        for r in rows:
            if l in r["k"]:
                for kk in kinds(r["layers"][l]):
                    c[kk] += 1
        print("| %s | %d | %d | %d | %d |" % (l, c["assertion"], c["library panic"], c["timeout"], c["crash"]))
    print()
    for key, title in (("group", "module group"), ("file", "file"), ("op", "mutation operator")):
        print("### Per %s\n" % title)
        print("| %s | viable | killed | rate | oracle | difftest (own) | difftest (any) | golden |" % title)
        print("|---|---|---|---|---|---|---|---|")
        d = defaultdict(list)
        for r in rows:
            d[r[key]].append(r)
        for k2 in sorted(d):
            v = d[k2]
            kl = sum(bool(r["k"]) for r in v)
            print("| %s | %d | %d | %s | %s | %s | %s | %s |" % (
                k2.replace("cudd/src/cudd/", ""), len(v), kl, pct(kl, len(v)),
                pct(sum("oracle" in r["k"] for r in v), len(v)), pct(sum("difftest" in r["k"] for r in v), len(v)),
                pct(sum(r["anydiff"] for r in v), len(v)), pct(sum("golden" in r["k"] for r in v), len(v))))
        print()
    # survivors
    surv = [r for r in rows if not r["k"]]
    print("### Survivors (%d)\n" % len(surv))
    print("| id | file:line | operator | mutation | other difftests | scale x5 | reached by | new tests | class | note |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    ccount = Counter()
    for r in surv:
        mid = r["id"]
        s = p2.get(mid)
        od = sc = reach = "n/r"
        if s:
            od = ",".join(b for b, x in s["all_difftests"]["runs"].items() if x["status"] != "pass") or "-"
            sc = "KILLED" if s["scaled"]["status"] != "pass" else "-"
            pr = s["probe"]
            if pr == "skipped":
                reach = "n/a"
            elif pr is None:
                reach = "probe failed"
            elif not any(pr.get(l) for l in LAYERS):
                reach = "UNREACHED"
            else:
                reach = ", ".join("%s(%d)" % (l, len(pr[l])) for l in LAYERS if pr.get(l))
        nk = {True: "KILLED", False: "survives"}.get(newkill.get(mid), "-")
        c = cls.get(mid, {})
        klass = c.get("class", "")
        if not klass:
            if sc == "KILLED":
                klass = "iii-scale"
            elif od not in ("-", "?"):
                klass = "other-suite"
            elif reach == "UNREACHED":
                klass = "ii-unreached"
        ccount[klass or "unclassified"] += 1
        orig = r["patch"]["orig"].replace("\n", " ").replace("|", "\\|")[:40]
        repl = r["patch"]["repl"].replace("\n", " ").replace("|", "\\|")[:30]
        print("| %s | %s:%d | %s | `%s` → `%s` | %s | %s | %s | %s | %s | %s |" % (
            mid, r["file"].replace("cudd/src/cudd/", ""), r["line"], r["op"], orig, repl, od, sc, reach, nk, klass,
            c.get("note", "")))
    print()
    print("Survivor classes:", dict(ccount))
    print()
    print("New tests: %d targeted survivors validated, %d killed" % (len(newkill), sum(newkill.values())))
    rt = sum(r["secs"] for r in p1.values()) + sum(r["secs"] for r in p2.values()) + sum(r["secs"] for r in p3.values())
    print("CPU-serial runtime of all phases: %.0f min (phase 1: %.0f min, mean %.0f s/mutant)" % (
        rt / 60, sum(r["secs"] for r in p1.values()) / 60, sum(r["secs"] for r in p1.values()) / max(1, len(p1))))


if __name__ == "__main__":
    main()
