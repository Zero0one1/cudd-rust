#!/usr/bin/env python3
"""Round 2: check that the new tests kill the survivors they target, on a
scratch copy (the copy must already contain the new test files).

  python3 -I validate2.py COPY_REPO MUTANTS.json OUT.jsonl CRATE:TEST[,CRATE:TEST...] ID...

Each mutant is applied (offsets on the current file text), the listed test
targets are built in profile `mut` and run; the file is restored afterwards.
"""
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mutrun2  # noqa: E402


def main():
    repo, mpath, outp, tests = sys.argv[1:5]
    ids = sys.argv[5:]
    muts = {m["id"]: m for m in json.load(open(mpath))["mutants"]}
    env = mutrun2.mkenv()
    ws = os.path.join(repo, "cudd-rs")
    for mid in ids:
        m = muts[mid]
        path = os.path.join(ws, m["file"])
        cur = open(path).read()
        rec = {"id": mid, "tests": tests}
        t0 = time.time()
        try:
            open(path, "w").write(cur[:m["start"]] + m["repl"] + cur[m["end"]:])
            rec["outcome"] = "survived"
            for t in tests.split(","):
                pkg, name = t.split(":")
                ok, exes, err = mutrun2.cargo_build(ws, ["-p", pkg, "--test", name], env)
                if not ok:
                    rec["outcome"] = "unviable"
                    rec["info"] = err[-300:]
                    break
                exe, cwd = exes[pkg + ":" + name]
                r = mutrun2.run_cmd([exe, "-q", "--test-threads", "4"], cwd, 300, env)
                if r["status"] != "pass":
                    rec["outcome"] = "killed"
                    rec["killed_by"] = t
                    rec["info"] = r["info"]
                    break
        finally:
            open(path, "w").write(cur)
        rec["secs"] = round(time.time() - t0, 1)
        with open(outp, "a") as f:
            f.write(json.dumps(rec) + "\n")
        print(mid, rec["outcome"], rec.get("info", "")[:150], flush=True)


if __name__ == "__main__":
    main()
