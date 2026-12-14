#!/usr/bin/env python3
"""Round 2: annotate the round-1 mutants with the cheapest test target that
killed them in round 1 (`prior`), so mutrun2.py tries it first. This only
changes the order in which targets run, not whether a mutant is killed.

  python3 -I prior.py DATA_DIR OUT.json            (round-1 set: prior = round-1 killer)
  python3 -I prior.py --by-file IN.json OUT.json    (new set: prior = the oracle of the file's package)
"""
import json
import os
import sys


BY_FILE = [("zdd_reord", "cudd:oracle_g4b"), ("zdd_symm", "cudd:oracle_g4b"), ("zdd_group", "cudd:oracle_g4b"),
           ("zdd_lin", "cudd:oracle_g4b"), ("zdd_", "cudd:oracle_g4a"), ("sat_g1", "cudd:oracle_g1b"),
           ("compose", "cudd:oracle_g1a"), ("mtr/", "cudd:oracle_g2"), ("reorder", "cudd:oracle_g2"),
           ("window", "cudd:oracle_g2"), ("group", "cudd:oracle_g2"), ("symmetry", "cudd:oracle_g2"),
           ("", "cudd:oracle_bdd_ite")]


def by_file(inp, outp):
    muts = json.load(open(inp))
    for m in muts["mutants"]:
        m["prior"] = next(t for k, t in BY_FILE if k in m["file"])
    json.dump(muts, open(outp, "w"), indent=1)


def main():
    if sys.argv[1] == "--by-file":
        return by_file(sys.argv[2], sys.argv[3])
    d, outp = sys.argv[1], sys.argv[2]
    muts = json.load(open(os.path.join(d, "mutants.json")))
    best = {}

    def offer(mid, name, secs):
        if mid not in best or secs < best[mid][1]:
            best[mid] = (name, secs)

    for ln in open(os.path.join(d, "phase1_results.jsonl")):
        r = json.loads(ln)
        for layer, v in r.get("layers", {}).items():
            for b, run in v["runs"].items():
                if run["status"] == "pass":
                    continue
                b = b.split("::")[0]
                crate = "difftest" if b.startswith(("lockstep", "reorder_")) else "cudd"
                offer(r["id"], crate + ":" + b, run["secs"])
    for ln in open(os.path.join(d, "phase3_all_difftests.jsonl")):
        r = json.loads(ln)
        for b, run in r["all_difftests"]["runs"].items():
            if run["status"] != "pass":
                offer(r["id"], "difftest:" + b, run["secs"])
    for m in muts["mutants"]:
        if m["id"] in best:
            m["prior"] = best[m["id"]][0]
    json.dump(muts, open(outp, "w"), indent=1)
    print(len(best), "mutants with a prior killer")


if __name__ == "__main__":
    main()
