#!/usr/bin/env python3
"""Phase 2 for surviving mutants (scratch copy only).

  python3 -I survivors.py COPY_ROOT PRISTINE_ROOT MUTANTS.json RESULTS_GLOB OUT.jsonl WORKER NWORKERS

For each survivor of phase 1:
  (a) all difftest suites at the default scale (not only the relevant one);
  (b) the relevant difftest at larger scale with a fresh salt
      (core: the `difftest` binary on fresh seeds, three table configurations);
  (c) reachability probe: the mutated location is replaced by the original
      code preceded by a panic on a fresh statement line, and every layer is
      run; a layer "reaches" the site if it then fails with MUTPROBE.
"""
import glob
import json
import os
import re
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mutrun  # noqa: E402

ALL_DIFF = ["lockstep", "lockstep_g1a", "lockstep_g1b", "lockstep_g3", "lockstep_g5", "reorder_g2"]
SALT = "4242"
SCALE = "5"


def build(root, env):
    t0 = time.time()
    p = subprocess.run(
        ["timeout", "900", "cargo", "test", "--profile", "mut", "-p", "cudd-rs", "-p", "difftest",
         "--no-run", "--message-format=json"],
        cwd=root, capture_output=True, text=True, env=env,
    )
    subprocess.run(["timeout", "900", "cargo", "build", "--profile", "mut", "-p", "difftest", "--bins"],
                   cwd=root, capture_output=True, text=True, env=env)
    exes = {}
    for ln in p.stdout.splitlines():
        try:
            j = json.loads(ln)
        except ValueError:
            continue
        if j.get("reason") == "compiler-artifact" and j.get("executable") and j["target"]["kind"] == ["test"]:
            exes[j["target"]["name"]] = j["executable"]
    exes["difftest_bin"] = os.path.join(root, "target/mut/difftest")
    return p.returncode == 0, exes, time.time() - t0


def scaled(root, exes, group, env):
    runs = {}
    if group == "core":
        cfgs = {
            "difftest 60000 5000 60": ["60000", "5000", "60"],
            "difftest 61000 3000 15 20 200": ["61000", "3000", "15", "20", "200"],
            "difftest 62000 5000 40 12 48 16 16": ["62000", "5000", "40", "12", "48", "16", "16"],
        }
        for name, args in cfgs.items():
            t0 = time.time()
            p = subprocess.run(["timeout", "-k", "5", "600", exes["difftest_bin"]] + args,
                               cwd=os.path.join(root, "difftest"), capture_output=True, text=True,
                               env=env, preexec_fn=mutrun.limits, errors="replace")
            st = "pass" if p.returncode == 0 else ("timeout" if p.returncode in (124, 137) else "fail")
            runs[name] = {"status": st, "rc": p.returncode, "secs": round(time.time() - t0, 1),
                          "info": "" if st == "pass" else (p.stdout + p.stderr)[-300:]}
    else:
        b = mutrun.DIFF_BY_GROUP[group]
        e = dict(env)
        e["CUDD_DIFFTEST_SALT"] = SALT
        e["CUDD_DIFFTEST_SCALE"] = SCALE
        runs[b + " salt%s x%s" % (SALT, SCALE)] = mutrun.run_bin(root, exes[b], "difftest", ["--test-threads", "4"], 900, e)
    return {"status": mutrun.layer_status(runs), "runs": runs}


STMT_END = re.compile(r"[;{}]\s*$")


def probe_variants(orig, start):
    """Yield texts with a panic statement inserted before a statement line at or
    above the mutated line."""
    ln_start = orig.rfind("\n", 0, start) + 1
    tried = 0
    pos = ln_start
    while tried < 6 and pos > 0:
        prev_end = pos - 1
        prev_start = orig.rfind("\n", 0, prev_end) + 1
        prev = orig[prev_start:prev_end]
        cur_line = orig[pos: orig.find("\n", pos)]
        s = cur_line.strip()
        ok_prev = STMT_END.search(prev.split("//")[0]) is not None
        ok_cur = s and not s.startswith(("}", "else", ".", ")", "//", "#", "|", "&", "?", "=>")) and "=>" not in s.split("{")[0]
        if ok_prev and ok_cur:
            ins = 'if std::env::var_os("MUTPROBE_OFF").is_none() { panic!("MUTPROBE"); }\n'
            yield orig[:pos] + ins + orig[pos:]
            tried += 1
        pos = prev_start


def probe(root, pristine_text, path, m, env):
    for text in probe_variants(pristine_text, m["start"]):
        open(path, "w").write(text)
        ok, exes, _ = build(root, env)
        if not ok:
            continue
        res = {}
        lay = mutrun.run_layers(root, exes, m["group"], env, diff_bins=ALL_DIFF)
        for l, v in lay.items():
            res[l] = sorted(b for b, r in v["runs"].items() if r["status"] != "pass" and "MUTPROBE" in r["info"])
            res[l + "_other_fail"] = sorted(b for b, r in v["runs"].items() if r["status"] != "pass" and "MUTPROBE" not in r["info"])
        return res
    return None


def main():
    root, pristine, mpath, rglob, outp, worker, nworkers = sys.argv[1:8]
    root = os.path.abspath(root)
    worker, nworkers = int(worker), int(nworkers)
    muts = {m["id"]: m for m in json.load(open(mpath))["mutants"]}
    surv = []
    for f in sorted(glob.glob(rglob)):
        for ln in open(f):
            r = json.loads(ln)
            if r["outcome"] == "survived":
                surv.append(r["id"])
    surv.sort()
    done = set()
    bad = set()
    for f in glob.glob(os.path.join(os.path.dirname(os.path.abspath(outp)), "surv_*.jsonl")):
        for ln in open(f):
            if "failed to run command" in ln:
                bad.add(json.loads(ln)["id"])
            else:
                done.add(json.loads(ln)["id"])
    env = dict(os.environ)
    env.pop("CUDD_DIFFTEST_SALT", None)
    env.pop("CUDD_DIFFTEST_SCALE", None)
    for k, mid in enumerate(surv):
        if mid in done:
            continue
        try:
            os.makedirs(os.path.join(os.path.dirname(os.path.abspath(outp)), "claims"), exist_ok=True)
            fd = os.open(os.path.join(os.path.dirname(os.path.abspath(outp)), "claims", mid + (".redo" if mid in bad else "")), os.O_CREAT | os.O_EXCL | os.O_WRONLY)
            os.close(fd)
        except FileExistsError:
            continue
        m = muts[mid]
        path = os.path.join(root, m["file"])
        orig = open(os.path.join(pristine, m["file"])).read()
        assert open(path).read() == orig
        rec = {"id": mid}
        t0 = time.time()
        try:
            open(path, "w").write(orig[: m["start"]] + m["repl"] + orig[m["end"]:])
            ok, exes, _ = build(root, env)
            assert ok
            others = [b for b in ALL_DIFF if b != mutrun.DIFF_BY_GROUP[m["group"]]]
            rec["all_difftests"] = mutrun.run_layers(root, exes, m["group"], env, layers=("difftest",), diff_bins=others)["difftest"]
            rec["scaled"] = scaled(root, exes, m["group"], env)
            if rec["all_difftests"]["status"] == "pass" and rec["scaled"]["status"] == "pass":
                rec["probe"] = probe(root, orig, path, m, env)
            else:
                rec["probe"] = "skipped"
        finally:
            open(path, "w").write(orig)
        rec["secs"] = round(time.time() - t0, 1)
        with open(outp, "a") as f:
            f.write(json.dumps(rec) + "\n")
        print(mid, rec["all_difftests"]["status"], rec["scaled"]["status"],
              rec["probe"] if not isinstance(rec["probe"], dict) else {l: v for l, v in rec["probe"].items() if not l.endswith("other_fail")},
              rec["secs"], flush=True)


if __name__ == "__main__":
    main()
