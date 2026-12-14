#!/usr/bin/env python3
"""Round 2 (V-mut2) mutant sample: the generator of mutgen.py (same candidate
operators: cargo-mutants plus the domain operators), with per-file quotas
weighted toward the files in which the audits found bugs, and a new seed.

  python3 -I mutgen2.py COPY_ROOT OUT.json SEED

COPY_ROOT is the cudd-rs directory of a scratch copy (cargo mutants --list runs
there). Candidates inside `/* ... */` comments are dropped (round 1 lost 3
mutants to them). Ids are N000, N001, ... (round 1 used M000...).
"""
import json
import os
import random
import re
import sys
from collections import defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mutgen  # noqa: E402

C = "cudd/src/cudd/"
# file -> quota (sum 250). Audit-bug files get most of the sample.
QUOTA = {
    C + "table.rs": 30,
    C + "api.rs": 16,
    C + "reorder.rs": 24,
    C + "window.rs": 18,
    C + "group.rs": 22,
    "cudd/src/mtr/group.rs": 14,
    C + "compose.rs": 18,
    C + "sat_g1.rs": 18,
    C + "zdd_reord.rs": 12,
    C + "zdd_symm.rs": 10,
    C + "zdd_group.rs": 8,
    C + "zdd_lin.rs": 8,
    C + "zdd_setop.rs": 8,
    C + "zdd_funcs.rs": 8,
    C + "zdd_isop.rs": 6,
    C + "zdd_util.rs": 6,
    # unflagged core files, as a control
    C + "cache.rs": 6,
    C + "refs.rs": 6,
    C + "bdd_ite.rs": 6,
    C + "symmetry.rs": 6,
}


def block_comment_spans(text):
    return [(m.start(), m.end()) for m in re.finditer(r"/\*.*?\*/", text, re.S)]


def main():
    root, outp, seed = sys.argv[1], sys.argv[2], int(sys.argv[3])
    rng = random.Random(seed)
    chosen, stats = [], {}
    for rel, quota in QUOTA.items():
        text = open(os.path.join(root, rel)).read()
        spans = block_comment_spans(text)
        cands = mutgen.cm_mutants(root, rel, text) + mutgen.custom_mutants(rel, text)
        pool, seen = defaultdict(list), set()
        for c in cands:
            key = (c["start"], c["end"], c["repl"])
            if key in seen or any(a <= c["start"] < b for a, b in spans):
                continue
            seen.add(key)
            c["file"] = rel
            c["group"] = os.path.basename(rel)[:-3] if "/mtr/" not in rel else "mtr_group"
            pool[c["op"]].append(c)
        stats[rel] = {op: len(v) for op, v in sorted(pool.items())}
        ops = sorted(pool)
        lists = {op: rng.sample(pool[op], len(pool[op])) for op in ops}
        picked = 0
        while picked < quota and any(lists.values()):
            for op in ops:
                if picked >= quota:
                    break
                if lists[op]:
                    chosen.append(lists[op].pop())
                    picked += 1
    for i, c in enumerate(chosen):
        c["id"] = "N%03d" % i
    json.dump({"seed": seed, "pool_sizes": stats, "mutants": chosen}, open(outp, "w"), indent=1)
    print("chosen", len(chosen), "pool", sum(sum(v.values()) for v in stats.values()))


if __name__ == "__main__":
    main()
