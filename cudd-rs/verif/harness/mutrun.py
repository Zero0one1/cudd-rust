#!/usr/bin/env python3
"""Run mutants against the three verification layers, one mutant at a time,
on a COPY of the crate. Usage:

  python3 -I mutrun.py COPY_ROOT PRISTINE_ROOT MUTANTS.json RESULTS.jsonl WORKER NWORKERS [ID...]

COPY_ROOT     cudd-rs directory of the scratch copy that gets mutated
PRISTINE_ROOT cudd-rs directory of the read-only original (worktree)
Each mutant: patch file in copy -> incremental build (profile `mut`) ->
oracle layer, difftest layer (relevant suite), golden layer, each bounded by
`timeout` -> restore the file. Results are appended as JSON lines.
"""
import json
import os
import re
import resource
import subprocess
import sys
import time

GOLDEN_IN_ORACLE = ["testcudd_test_xor", "exact_with_unused_variables"]
ORACLE_BINS = ["oracle_bdd_ite", "oracle_g1a", "oracle_g1a_add", "oracle_g1b", "oracle_g2", "oracle_g3", "oracle_g5"]
DIFF_BY_GROUP = {"core": "lockstep", "bddops": "lockstep_g1a", "reorder": "reorder_g2", "add": "lockstep_g3"}
CRATE_OF = {b: "cudd" for b in ORACLE_BINS + ["testcudd_g3"]}
for b in ["lockstep", "lockstep_g1a", "lockstep_g1b", "lockstep_g3", "lockstep_g5", "reorder_g2"]:
    CRATE_OF[b] = "difftest"

T_ORACLE = 60
T_DIFF = 240
T_GOLDEN = 60
MEM_LIMIT = 6 * 1024 ** 3


def limits():
    resource.setrlimit(resource.RLIMIT_AS, (MEM_LIMIT, MEM_LIMIT))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def build(root, env):
    t0 = time.time()
    p = subprocess.run(
        ["timeout", "900", "cargo", "test", "--profile", "mut", "-p", "cudd-rs", "-p", "difftest",
         "--no-run", "--message-format=json"],
        cwd=root, capture_output=True, text=True, env=env,
    )
    exes = {}
    errs = []
    for ln in p.stdout.splitlines():
        try:
            j = json.loads(ln)
        except ValueError:
            continue
        if j.get("reason") == "compiler-artifact" and j.get("executable") and j["target"]["kind"] == ["test"]:
            exes[j["target"]["name"]] = j["executable"]
        if j.get("reason") == "compiler-message" and j["message"]["level"] == "error":
            errs.append(j["message"]["rendered"][:600])
    return p.returncode == 0, exes, errs, time.time() - t0


def run_bin(root, exe, crate, args, tmo, env):
    t0 = time.time()
    p = subprocess.run(
        ["timeout", "-k", "5", str(tmo), exe, "-q"] + args,
        cwd=os.path.join(root, crate), capture_output=True, text=True, env=env, preexec_fn=limits,
        errors="replace",
    )
    dt = time.time() - t0
    out = p.stdout + p.stderr
    rc = p.returncode
    if rc == 0:
        st = "pass"
    elif rc in (124, 137) or rc == -9:
        st = "timeout"
    elif rc < 0 or rc > 128:
        st = "crash"
    else:
        st = "fail"
    info = ""
    if st != "pass":
        m = re.search(r"panicked at ([^\n]+)\n([^\n]*)", out)
        if m:
            info = (m.group(1) + " | " + m.group(2))[:300]
        else:
            info = out[-300:]
    return {"status": st, "rc": rc, "secs": round(dt, 2), "info": info}


def layer_status(runs):
    sts = [r["status"] for r in runs.values()]
    for s in ("fail", "crash", "timeout"):
        if s in sts:
            return s
    return "pass"


def run_layers(root, exes, group, env, layers=("oracle", "difftest", "golden"), diff_bins=None, diff_env=None):
    res = {}
    if "oracle" in layers:
        runs = {}
        for b in ORACLE_BINS:
            args = []
            for g in GOLDEN_IN_ORACLE:
                args += ["--skip", g]
            runs[b] = run_bin(root, exes[b], "cudd", args, T_ORACLE, env)
        res["oracle"] = {"status": layer_status(runs), "runs": runs}
    if "difftest" in layers:
        runs = {}
        denv = dict(env)
        if diff_env:
            denv.update(diff_env)
        for b in (diff_bins or [DIFF_BY_GROUP[group]]):
            runs[b] = run_bin(root, exes[b], "difftest", ["--test-threads", "4"], T_DIFF, denv)
        res["difftest"] = {"status": layer_status(runs), "runs": runs}
    if "golden" in layers:
        runs = {}
        runs["testcudd_g3"] = run_bin(root, exes["testcudd_g3"], "cudd", [], T_GOLDEN, env)
        runs["oracle_g1a::testcudd_test_xor"] = run_bin(root, exes["oracle_g1a"], "cudd", ["--exact", "testcudd_test_xor"], T_GOLDEN, env)
        runs["oracle_g2::exact_with_unused_variables"] = run_bin(root, exes["oracle_g2"], "cudd", ["--exact", "exact_with_unused_variables"], T_GOLDEN, env)
        res["golden"] = {"status": layer_status(runs), "runs": runs}
    return res


def main():
    root, pristine, mpath, outp, worker, nworkers = sys.argv[1:7]
    only = set(sys.argv[7:])
    worker, nworkers = int(worker), int(nworkers)
    muts = json.load(open(mpath))["mutants"]
    done = set()
    if os.path.exists(outp):
        for ln in open(outp):
            done.add(json.loads(ln)["id"])
    env = dict(os.environ)
    env["CARGO_BUILD_JOBS"] = env.get("CARGO_BUILD_JOBS", "4")
    env.pop("CUDD_DIFFTEST_SALT", None)
    env.pop("CUDD_DIFFTEST_SCALE", None)
    order = list(enumerate(muts))
    if os.environ.get("MUT_REVERSE"):
        order.reverse()
    for k, m in order:
        if k % nworkers != worker or m["id"] in done:
            continue
        if os.environ.get("MUT_REVERSE"):
            # helper mode: skip mutants another worker already finished
            import glob as _g
            seen = set()
            for f in _g.glob(os.path.join(os.path.dirname(os.path.abspath(outp)), "results*.jsonl")):
                for ln in open(f):
                    seen.add(json.loads(ln)["id"])
            if m["id"] in seen:
                break
            # and stop once the forward worker is about to reach this index
            
        if only and m["id"] not in only:
            continue
        path = os.path.join(root, m["file"])
        orig = open(os.path.join(pristine, m["file"])).read()
        cur = open(path).read()
        assert cur == orig, "copy not pristine before " + m["id"]
        mutated = orig[: m["start"]] + m["repl"] + orig[m["end"]:]
        assert mutated != orig
        open(path, "w").write(mutated)
        rec = {k2: m[k2] for k2 in ("id", "file", "group", "op", "line", "desc")}
        rec["patch"] = {"orig": orig[m["start"]:m["end"]][:200], "repl": m["repl"][:200]}
        t0 = time.time()
        try:
            ok, exes, errs, bt = build(root, env)
            rec["build_secs"] = round(bt, 1)
            if not ok:
                rec["outcome"] = "unviable"
                rec["build_errors"] = errs[:2]
            else:
                rec["layers"] = run_layers(root, exes, m["group"], env)
                killed = [l for l, v in rec["layers"].items() if v["status"] != "pass"]
                rec["killed_by"] = killed
                rec["outcome"] = "killed" if killed else "survived"
        finally:
            open(path, "w").write(orig)
        rec["secs"] = round(time.time() - t0, 1)
        with open(outp, "a") as f:
            f.write(json.dumps(rec) + "\n")
        print(rec["id"], rec["group"], rec["op"], rec["outcome"], rec.get("killed_by"), rec["secs"], flush=True)


if __name__ == "__main__":
    main()
