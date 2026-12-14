#!/usr/bin/env python3
"""Phase 3: for mutants killed in phase 1 by oracle/golden but NOT by the
relevant difftest, run every other difftest suite at the default scale, so
"difftest (any suite)" is measured for all mutants.

  python3 -I phase3.py COPY_ROOT PRISTINE_ROOT MUTANTS.json RESULTS_GLOB OUT.jsonl
Claim-based (claims3/), so several workers can run at once.
"""
import glob
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mutrun  # noqa: E402
import survivors  # noqa: E402


def main():
    root, pristine, mpath, rglob, outp = sys.argv[1:6]
    root = os.path.abspath(root)
    sdir = os.path.dirname(os.path.abspath(outp))
    muts = {m["id"]: m for m in json.load(open(mpath))["mutants"]}
    todo = []
    for f in sorted(glob.glob(rglob)):
        for ln in open(f):
            r = json.loads(ln)
            if r["outcome"] == "killed" and "difftest" not in r["killed_by"]:
                todo.append(r["id"])
    env = dict(os.environ)
    env.pop("CUDD_DIFFTEST_SALT", None)
    env.pop("CUDD_DIFFTEST_SCALE", None)
    os.makedirs(os.path.join(sdir, "claims3"), exist_ok=True)
    for mid in sorted(set(todo)):
        try:
            os.close(os.open(os.path.join(sdir, "claims3", mid), os.O_CREAT | os.O_EXCL | os.O_WRONLY))
        except FileExistsError:
            continue
        m = muts[mid]
        path = os.path.join(root, m["file"])
        orig = open(os.path.join(pristine, m["file"])).read()
        assert open(path).read() == orig
        t0 = time.time()
        rec = {"id": mid}
        try:
            open(path, "w").write(orig[: m["start"]] + m["repl"] + orig[m["end"]:])
            ok, exes, _ = survivors.build(root, env)
            assert ok
            others = [b for b in survivors.ALL_DIFF if b != mutrun.DIFF_BY_GROUP[m["group"]]]
            rec["all_difftests"] = mutrun.run_layers(root, exes, m["group"], env, layers=("difftest",), diff_bins=others)["difftest"]
        finally:
            open(path, "w").write(orig)
        rec["secs"] = round(time.time() - t0, 1)
        with open(outp, "a") as f:
            f.write(json.dumps(rec) + "\n")
        print(mid, rec["all_difftests"]["status"], rec["secs"], flush=True)


if __name__ == "__main__":
    main()
