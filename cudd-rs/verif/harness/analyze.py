#!/usr/bin/env python3
"""Summarise mutation results: python3 -I analyze.py RESULTS_GLOB [SURVIVORS_GLOB]"""
import glob
import json
import sys
from collections import Counter, defaultdict

LAYERS = ["oracle", "difftest", "golden"]


def load(g):
    out = {}
    for f in sorted(glob.glob(g)):
        for ln in open(f):
            r = json.loads(ln)
            if "failed to run command" in ln and r["id"] in out:
                continue
            out[r["id"]] = r
    return out


def kill_kind(layer):
    """'assert' if a test assertion/mismatch fired, 'libpanic' if the library itself
    panicked (index out of bounds, overflow, debug_assert, unwrap), 'timeout', 'crash'."""
    kinds = set()
    for b, r in layer["runs"].items():
        if r["status"] == "pass":
            continue
        if r["status"] in ("timeout", "crash"):
            kinds.add(r["status"])
        elif "cudd/src/" in r["info"].split("|")[0]:
            kinds.add("libpanic")
        else:
            kinds.add("assert")
    return kinds


def pct(a, b):
    return "%.1f%%" % (100.0 * a / b) if b else "-"


def main():
    res = load(sys.argv[1])
    surv2 = load(sys.argv[2]) if len(sys.argv) > 2 else {}
    rs = list(res.values())
    viable = [r for r in rs if r["outcome"] != "unviable"]
    killed = [r for r in viable if r["outcome"] == "killed"]
    print("total %d unviable %d viable %d killed %d survived %d kill rate %s" % (
        len(rs), len(rs) - len(viable), len(viable), len(killed), len(viable) - len(killed), pct(len(killed), len(viable))))
    for l in LAYERS:
        k = [r for r in viable if l in r["killed_by"]]
        print("  %-8s kills %3d / %d = %s" % (l, len(k), len(viable), pct(len(k), len(viable))))
    combo = Counter("+".join(r["killed_by"]) or "none" for r in viable)
    print("combinations:")
    for c, n in combo.most_common():
        print("  %-24s %3d %s" % (c, n, pct(n, len(viable))))
    kk = Counter()
    for r in killed:
        ks = set()
        for l in r["killed_by"]:
            ks |= kill_kind(r["layers"][l])
        kk["/".join(sorted(ks))] += 1
    print("kill kinds:", dict(kk))
    per_layer_kind = defaultdict(Counter)
    for r in killed:
        for l in r["killed_by"]:
            per_layer_kind[l]["/".join(sorted(kill_kind(r["layers"][l])))] += 1
    for l in LAYERS:
        print("  kinds", l, dict(per_layer_kind[l]))
    for key in ("group", "file", "op"):
        print("per", key)
        d = defaultdict(list)
        for r in viable:
            d[r[key]].append(r)
        print("  %-28s %5s %5s %7s %7s %7s %7s" % (key, "n", "kill", "rate", "oracle", "diff", "golden"))
        for k2 in sorted(d):
            v = d[k2]
            kl = sum(r["outcome"] == "killed" for r in v)
            print("  %-28s %5d %5d %7s %7s %7s %7s" % (k2.replace("cudd/src/cudd/", ""), len(v), kl, pct(kl, len(v)),
                  *[pct(sum(l in r["killed_by"] for r in v), len(v)) for l in LAYERS]))
    unv = Counter(r["op"] for r in rs if r["outcome"] == "unviable")
    print("unviable per op", dict(unv))
    secs = sum(r["secs"] for r in rs)
    print("runtime phase1 %.0f s (%.1f s/mutant)" % (secs, secs / max(1, len(rs))))
    # survivors
    print("survivors:")
    for r in sorted(viable, key=lambda r: r["id"]):
        if r["outcome"] != "survived":
            continue
        s = surv2.get(r["id"])
        extra = ""
        if s:
            ad = [b for b, x in s["all_difftests"]["runs"].items() if x["status"] != "pass"]
            sc = s["scaled"]["status"]
            pr = s["probe"]
            if pr is None:
                reach = "probe?"
            elif pr == "skipped":
                reach = ""
            elif not any(pr[l] for l in LAYERS if l in pr):
                reach = "UNREACHED"
            else:
                reach = "reach=" + ",".join("%s:%s" % (l, "+".join(pr[l])) for l in LAYERS if pr.get(l))
            extra = " | otherdiff=%s scaled=%s %s" % (",".join(ad) or "-", sc, reach)
        print("  %s %-7s %-20s %s:%d %s -> %s%s" % (r["id"], r["group"], r["op"], r["file"].replace("cudd/src/cudd/", ""),
              r["line"], r["patch"]["orig"].replace("\n", " ")[:60], r["patch"]["repl"].replace("\n", " ")[:40], extra))


if __name__ == "__main__":
    main()
