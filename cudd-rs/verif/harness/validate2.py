#!/usr/bin/env python3
"""Round 2: check that the new tests kill the survivors they target, on a
scratch copy (the copy must already contain the new test files).

  python3 -I validate2.py COPY_REPO GIT_DIR BASE_REV MUTANTS.json OUT.jsonl TEST[,TEST...] ID...

BASE_REV is the commit the mutants were generated from; each mutant is placed in
the current file text as `mutrun2.py run` does. TEST names a target as in
mutrun2.py: `cudd:oracle_mut2`, `difftest:mut2_lockstep`, `cudd:cudd_lib`. The
targets must pass on the unmutated copy first. Then each mutant is applied, the
targets are built in profile `mut` and run, and the file is restored.
"""
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mutrun2  # noqa: E402


def run_tests(ws, tests, env):
    """("pass", "", "") or the first target that does not build or pass."""
    for t in tests:
        ok, exes, err = mutrun2.cargo_build(ws, mutrun2.one_target_args(t), env)
        if not ok:
            return "unviable", t, err[-300:]
        exe, cwd = exes[t]
        r = mutrun2.run_cmd([exe, "-q", "--test-threads", "4"], cwd, 300, env)
        if r["status"] != "pass":
            return r["status"], t, r["info"]
    return "pass", "", ""


def main():
    repo, gitdir, base_rev, mpath, outp, tests = sys.argv[1:7]
    ids = sys.argv[7:]
    tests = tests.split(",")
    muts = {m["id"]: m for m in json.load(open(mpath))["mutants"]}
    env = mutrun2.mkenv()
    ws = os.path.join(repo, "cudd-rs")
    status, name, info = run_tests(ws, tests, env)
    if status != "pass":
        sys.exit("unmutated copy: %s %s\n%s" % (name, status, info))
    for mid in ids:
        m = muts[mid]
        path = os.path.join(ws, m["file"])
        cur = open(path).read()
        old = subprocess.run(["git", "show", base_rev + ":cudd-rs/" + m["file"]], cwd=gitdir,
                             capture_output=True, text=True, check=True).stdout
        loc = (m["start"], m["end"]) if old == cur else (
            mutrun2.rerun.relocate(old, cur, m) or mutrun2.relocate_by_line(old, cur, m))
        rec = {"id": mid, "tests": ",".join(tests)}
        t0 = time.time()
        if loc is None:
            rec["outcome"] = "unlocated"
        else:
            a, b = loc
            assert cur[a:b] == old[m["start"]:m["end"]]
            try:
                open(path, "w").write(cur[:a] + m["repl"] + cur[b:])
                status, name, info = run_tests(ws, tests, env)
            finally:
                open(path, "w").write(cur)
            rec["outcome"] = {"pass": "survived", "unviable": "unviable"}.get(status, "killed")
            if status != "pass":
                rec.update(killed_by=name, how=status, info=info)
        rec["secs"] = round(time.time() - t0, 1)
        with open(outp, "a") as f:
            f.write(json.dumps(rec) + "\n")
        print(mid, rec["outcome"], rec.get("info", "")[:200], flush=True)


if __name__ == "__main__":
    main()
