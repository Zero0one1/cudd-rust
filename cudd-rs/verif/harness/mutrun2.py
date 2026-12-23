#!/usr/bin/env python3
"""Round 2 (V-mut2): run mutants against EVERY verification suite of the
workspace, staged and kill-fast, on a scratch COPY of the repository.

  python3 -I mutrun2.py baseline COPY_REPO OUT_DIR
  python3 -I mutrun2.py run COPY_REPO GIT_DIR BASE_REV MUTANTS.json OUT.jsonl BASELINE.json \
      WORKER NWORKERS [ID...]

COPY_REPO  repository root of the scratch copy (contains cudd-rs/ and src_c/); its
           cudd-rs/Cargo.toml must define profile `mut` (see MUTATION_REPORT.md, round 2)
GIT_DIR    any directory of the git repository (for `git show BASE_REV:file`)
BASE_REV   revision the mutant offsets refer to; mutants are relocated into the
           current sources by context (rerun.relocate), so an old set (406de0d)
           and a set generated on the current tree both work
BASELINE   written by the `baseline` mode: per-target pass/time on the unmutated
           copy, the C-side outputs of capi/ctests/t_*.c, and the target list

Suites (targets), in stages; a stage is built only if the mutant survived the
previous ones:
  1 cudd:     every test target of the `cudd` crate (lib unit tests, oracle_*,
              obj_*, dddmp, testcudd_g3, verif_c_defects, ...)
  2 difftest: every test target of `difftest` (lockstep against libcudd.a at the
              default salt/scale) and `support-difftest`
  3 other:    spec-vs-c (rust_port; the other spec-vs-c tests only check C), ctests
              (testcudd/testextra goldens), nanotrav goldens (nanotrav/golden.py,
              13 tests), capi run_diff (capi/ctests/t_*.c linked against
              libcudd_capi.a, normalized output compared with the C build)
All cargo builds use profile `mut` and `--features cudd/fault-injection`, so the
cudd library is compiled once per mutant. Within a mutant, targets run in this
order: the mutant's `prior` killer (if given in the mutant record), then by stage,
then by baseline time. Env MUT_STAGES (default cudd,difftest,other) restricts the
stages; explicit ids run in the given order; a file STOP next to OUT.jsonl ends the
run after the current mutant. A mutant is killed by the first target that fails,
crashes or times out (timeout = max(60, 6 x baseline), at most 600 s).
"""
import glob
import json
import os
import re
import resource
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rerun  # noqa: E402  (relocate)

MEM_LIMIT = 6 * 1024 ** 3
FEAT = ["--features", "cudd/fault-injection"]
STAGES = [
    ("cudd", ["-p", "cudd-rs"]),
    ("difftest", ["-p", "difftest", "-p", "support-difftest"]),
    ("other", ["-p", "spec-vs-c", "-p", "ctests"]),
]
# spec-vs-c tests that never call the Rust port (C against the spec only)
C_ONLY = {"spec-vs-c:add", "spec-vs-c:approx", "spec-vs-c:bdd", "spec-vs-c:bdd_util", "spec-vs-c:dddmp",
          "spec-vs-c:extra", "spec-vs-c:io", "spec-vs-c:mgr", "spec-vs-c:order", "spec-vs-c:zdd",
          "spec-vs-c:spec_vs_c_lib"}
SYSLIBS = ["-lm", "-lpthread", "-ldl", "-lgcc_s", "-lc"]
CINSTALL = os.environ.get("CUDD_C_PREFIX", "/utils/trans_proj/.temp/cinstall")


def limits():
    resource.setrlimit(resource.RLIMIT_AS, (MEM_LIMIT, MEM_LIMIT))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def mkenv():
    env = dict(os.environ)
    env["CARGO_BUILD_JOBS"] = env.get("CARGO_BUILD_JOBS", "4")
    env.pop("CUDD_DIFFTEST_SALT", None)
    env.pop("CUDD_DIFFTEST_SCALE", None)
    return env


def cargo_build(ws, stage_args, env, extra=None):
    """Build test targets of the stage; returns ok, {name: (exe, cwd)}."""
    cmd = ["timeout", "1200", "cargo", "test", "--profile", "mut"] + FEAT + stage_args + [
        "--no-run", "--message-format=json"]
    p = subprocess.run(cmd, cwd=ws, capture_output=True, text=True, env=env)
    exes = {}
    for ln in p.stdout.splitlines():
        try:
            j = json.loads(ln)
        except ValueError:
            continue
        if j.get("reason") != "compiler-artifact" or not j.get("executable"):
            continue
        kind = j["target"]["kind"]
        if not j["profile"]["test"]:
            continue
        pkg = j["package_id"].split("#")[0].rstrip("/").split("/")[-1]
        pkg = re.sub(r"@.*", "", pkg)
        name = pkg + ":" + j["target"]["name"] + ("_lib" if kind != ["test"] else "")
        cwd = os.path.dirname(j["manifest_path"])
        exes[name] = (j["executable"], cwd)
    ok = p.returncode == 0
    if ok and extra:
        q = subprocess.run(["timeout", "1200", "cargo", "build", "--profile", "mut"] + FEAT + extra,
                           cwd=ws, capture_output=True, text=True, env=env)
        ok = q.returncode == 0
    return ok, exes, p.stderr[-2000:]


def classify(rc):
    if rc == 0:
        return "pass"
    if rc in (124, 137) or rc == -9:
        return "timeout"
    if rc < 0 or rc > 128:
        return "crash"
    return "fail"


def run_cmd(cmd, cwd, tmo, env):
    t0 = time.time()
    p = subprocess.run(["timeout", "-k", "5", str(int(tmo))] + cmd, cwd=cwd, capture_output=True,
                       text=True, env=env, preexec_fn=limits, errors="replace")
    out = p.stdout + p.stderr
    st = classify(p.returncode)
    info = ""
    if st != "pass":
        m = re.search(r"panicked at ([^\n]+)\n([^\n]*)", out)
        info = (m.group(1) + " | " + m.group(2)) if m else out[-300:]
    return {"status": st, "rc": p.returncode, "secs": round(time.time() - t0, 2), "info": info[:300]}


def capi_progs(repo):
    return sorted(glob.glob(os.path.join(repo, "cudd-rs/capi/ctests/t_*.c")))


def capi_prepare(repo, work):
    """Compile each t_*.c once (object file) and record the C reference output."""
    here = os.path.join(repo, "cudd-rs/capi/ctests")
    inc = ["-I" + CINSTALL + "/include", "-I" + os.path.join(repo, "src_c/mtr"), "-I" + here]
    ref = {}
    os.makedirs(work, exist_ok=True)
    for prog in capi_progs(repo):
        name = os.path.basename(prog)[:-2]
        obj = os.path.join(work, name + ".o")
        subprocess.run(["cc", "-O1", "-c"] + inc + [prog, "-o", obj], check=True)
        cbin = os.path.join(work, name + ".c.bin")
        subprocess.run(["cc", obj, CINSTALL + "/lib/libcudd.a", "-lm", "-o", cbin], check=True)
        p = subprocess.run([cbin], capture_output=True, timeout=600)
        flt = subprocess.run(["python3", "-I", os.path.join(here, "normalize.py")], input=p.stdout + p.stderr,
                             capture_output=True, check=True).stdout
        ref[name] = {"rc": p.returncode, "flt": flt.decode("latin-1")}
    return ref


def capi_run(repo, work, ref, name, tmo, env):
    here = os.path.join(repo, "cudd-rs/capi/ctests")
    lib = os.path.join(repo, "cudd-rs/target/mut/libcudd_capi.a")
    obj = os.path.join(work, name + ".o")
    rbin = os.path.join(work, name + ".rs.bin")
    t0 = time.time()
    q = subprocess.run(["cc", obj, lib] + SYSLIBS + ["-o", rbin], capture_output=True, text=True)
    if q.returncode != 0:
        return {"status": "fail", "rc": q.returncode, "secs": 0, "info": "link: " + q.stderr[-200:]}
    try:
        p = subprocess.run(["timeout", "-k", "5", str(int(tmo)), rbin], capture_output=True, timeout=tmo + 30,
                           preexec_fn=limits, env=env)
        rc = p.returncode
        raw = p.stdout + p.stderr
    except subprocess.TimeoutExpired:
        rc, raw = 124, b""
    secs = round(time.time() - t0, 2)
    if rc in (124, 137):
        return {"status": "timeout", "rc": rc, "secs": secs, "info": "timeout"}
    flt = subprocess.run(["python3", "-I", os.path.join(here, "normalize.py")], input=raw,
                         capture_output=True).stdout.decode("latin-1")
    r = ref[name]
    if rc != r["rc"]:
        return {"status": "crash" if rc < 0 or rc > 128 else "fail", "rc": rc, "secs": secs,
                "info": "exit status C=%s Rust=%s" % (r["rc"], rc)}
    if flt != r["flt"]:
        a, b = flt.splitlines(), r["flt"].splitlines()
        i = next((k for k, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
        return {"status": "fail", "rc": rc, "secs": secs,
                "info": "output differs at line %d: %r vs C %r" % (i + 1, a[i] if i < len(a) else "<EOF>",
                                                                   b[i] if i < len(b) else "<EOF>")}
    return {"status": "pass", "rc": rc, "secs": secs, "info": ""}


def nanotrav_run(repo, work, tmo, env):
    exe = os.path.join(repo, "cudd-rs/target/mut/nanotrav")
    out = os.path.join(work, "nt")
    r = run_cmd(["python3", "-I", os.path.join(repo, "cudd-rs/nanotrav/golden.py"), "--exe", exe, "--out", out,
                 "--timeout", str(int(tmo / 4) + 30)], repo, tmo, env)
    if r["status"] != "pass":
        r["info"] = " ".join(re.findall(r"not ok \d+ [^\n]*", r["info"]))[:300] or r["info"]
    return r


def build_stage(repo, stage, env):
    ws = os.path.join(repo, "cudd-rs")
    args = dict(STAGES)[stage]
    extra = ["-p", "nanotrav", "-p", "cudd-capi"] if stage == "other" else None
    return cargo_build(ws, args, env, extra)


def run_target(repo, work, name, exes, base, env, tmo):
    if name == "capi:run_diff":
        # all programs; fail on the first differing one
        tot = 0
        for prog in sorted(base["capi_ref"]):
            r = capi_run(repo, work, base["capi_ref"], prog, tmo, env)
            tot += r["secs"]
            if r["status"] != "pass":
                r["info"] = prog + ": " + r["info"]
                return r
        return {"status": "pass", "rc": 0, "secs": round(tot, 2), "info": ""}
    if name == "nanotrav:golden":
        return nanotrav_run(repo, work, tmo, env)
    exe, cwd = exes[name]
    return run_cmd([exe, "-q", "--test-threads", "4"], cwd, tmo, env)


def one_target_args(name):
    """cargo arguments that build only this test target (None: build its stage)."""
    pkg, tgt = name.split(":", 1)
    if pkg in ("nanotrav", "capi"):
        return None
    if pkg == "cudd":  # the directory name; the package is called cudd-rs
        pkg = "cudd-rs"
    if tgt.endswith("_lib"):
        t = tgt[:-4]
        if t in (pkg.replace("-", "_"), "cudd"):
            return ["-p", pkg, "--lib"]
        return ["-p", pkg, "--bin", t]
    return ["-p", pkg, "--test", tgt]


def relocate_by_line(old, cur, m):
    """Fallback: the whole source line of the mutant (stripped) occurs in the current
    file; take the occurrence nearest to the old line number."""
    ls = old.rfind("\n", 0, m["start"]) + 1
    le = old.find("\n", m["end"])
    le = len(old) if le < 0 else le
    line = old[ls:le]
    if len(line.strip()) < 12:
        return None
    oldno = old.count("\n", 0, ls)
    best, i = None, cur.find(line)
    while i >= 0:
        if i == 0 or cur[i - 1] == "\n":
            d = abs(cur.count("\n", 0, i) - oldno)
            if best is None or d < best[0]:
                best = (d, i)
        i = cur.find(line, i + 1)
    if best is None:
        return None
    off = best[1] + (m["start"] - ls)
    return off, off + (m["end"] - m["start"])


def stage_of(name):
    if name.startswith("cudd:"):
        return "cudd"
    if name.startswith("difftest:") or name.startswith("support-difftest:"):
        return "difftest"
    return "other"


def baseline(repo, outdir):
    env = mkenv()
    os.makedirs(outdir, exist_ok=True)
    work = os.path.join(outdir, "work")
    res = {"targets": {}, "build_secs": {}}
    allexes = {}
    for stage, _ in STAGES:
        t0 = time.time()
        ok, exes, err = build_stage(repo, stage, env)
        res["build_secs"][stage] = round(time.time() - t0, 1)
        assert ok, err
        allexes.update({k: v for k, v in exes.items() if k not in C_ONLY})
    res["capi_ref"] = capi_prepare(repo, work)
    names = sorted(allexes) + ["nanotrav:golden", "capi:run_diff"]
    for n in names:
        r = run_target(repo, work, n, allexes, res, env, 900)
        res["targets"][n] = {"status": r["status"], "secs": r["secs"], "info": r["info"]}
        print(n, r["status"], r["secs"], r["info"][:200], flush=True)
    json.dump(res, open(os.path.join(outdir, "baseline.json"), "w"), indent=1)


def order(base, prior, stages):
    tg = base["targets"]
    names = [n for n in tg if tg[n]["status"] == "pass" and stage_of(n) in stages]
    rank = {"cudd": 0, "difftest": 1, "other": 2}
    names.sort(key=lambda n: (rank[stage_of(n)], tg[n]["secs"], n))
    if prior and prior in names:
        names.remove(prior)
        names.insert(0, prior)
    return names


def main_run(argv):
    repo, gitdir, base_rev, mpath, outp, bpath, worker, nworkers = argv[:8]
    only = argv[8:]
    worker, nworkers = int(worker), int(nworkers)
    base = json.load(open(bpath))
    work = os.path.join(os.path.dirname(os.path.abspath(outp)), "work-w%d" % worker)
    os.makedirs(work, exist_ok=True)
    for prog in base["capi_ref"]:  # object files for this worker
        if not os.path.exists(os.path.join(work, prog + ".o")):
            here = os.path.join(repo, "cudd-rs/capi/ctests")
            subprocess.run(["cc", "-O1", "-c", "-I" + CINSTALL + "/include", "-I" + os.path.join(repo, "src_c/mtr"),
                            "-I" + here, os.path.join(here, prog + ".c"), "-o", os.path.join(work, prog + ".o")],
                           check=True)
    muts = json.load(open(mpath))["mutants"]
    env = mkenv()
    done = set()
    if os.path.exists(outp):
        done = {json.loads(ln)["id"] for ln in open(outp)}
    olds = {}
    byid = {m["id"]: m for m in muts}
    # with explicit ids: run them in the given order (worker k takes every n-th)
    queue = [byid[i] for i in only] if only else muts
    stages = os.environ.get("MUT_STAGES", "cudd,difftest,other").split(",")
    stop = os.path.join(os.path.dirname(os.path.abspath(outp)), "STOP")
    for k, m in enumerate(queue):
        if os.path.exists(stop):
            break
        if k % nworkers != worker or m["id"] in done:
            continue
        rel = "cudd-rs/" + m["file"]
        if rel not in olds:
            olds[rel] = subprocess.run(["git", "show", base_rev + ":" + rel], cwd=gitdir, capture_output=True,
                                       text=True, check=True).stdout
        old = olds[rel]
        path = os.path.join(repo, rel)
        cur = open(path).read()
        rec = {"id": m["id"], "file": m["file"], "op": m["op"], "line": m["line"], "group": m.get("group", "")}
        t0 = time.time()
        loc = (m["start"], m["end"]) if old == cur else rerun.relocate(old, cur, m)
        if loc is None:
            loc = relocate_by_line(old, cur, m)
            rec["relocated_by_line"] = loc is not None
        if loc is None:
            rec["outcome"] = "unlocated"
        else:
            a, b = loc
            assert cur[a:b] == old[m["start"]:m["end"]]
            rec["new_line"] = cur[:a].count("\n") + 1
            try:
                open(path, "w").write(cur[:a] + m["repl"] + cur[b:])
                rec["outcome"] = "survived"
                exes, built, ran = {}, set(), []
                first = True
                for name in order(base, m.get("prior"), stages):
                    st = stage_of(name)
                    one = one_target_args(name) if first else None
                    first = False
                    if one is not None:
                        # kill-fast: build just the first target before whole stages
                        tb = time.time()
                        ok, ex, err = cargo_build(os.path.join(repo, "cudd-rs"), one, env)
                        rec.setdefault("build_secs", {})["first"] = round(time.time() - tb, 1)
                        exes.update(ex)
                        if not ok:
                            rec["outcome"] = "unviable"
                            rec["info"] = err[-300:]
                            break
                    elif st not in built:
                        tb = time.time()
                        ok, ex, err = build_stage(repo, st, env)
                        rec.setdefault("build_secs", {})[st] = round(time.time() - tb, 1)
                        built.add(st)
                        exes.update(ex)
                        if not ok:
                            rec["outcome"] = "unviable"
                            rec["info"] = err[-300:]
                            break
                    if name not in exes and ":" in name and name.split(":")[0] not in ("nanotrav", "capi"):
                        continue
                    tmo = min(600, max(60, 6 * base["targets"][name]["secs"]))
                    r = run_target(repo, work, name, exes, base, env, tmo)
                    ran.append(name)
                    if r["status"] != "pass":
                        rec["outcome"] = "killed"
                        rec["killed_by"] = name
                        rec["how"] = r["status"]
                        rec["info"] = r["info"][:300]
                        break
                rec["ran"] = len(ran)
                rec["stages"] = stages
            finally:
                open(path, "w").write(cur)
        rec["secs"] = round(time.time() - t0, 1)
        with open(outp, "a") as f:
            f.write(json.dumps(rec) + "\n")
        print(rec["id"], rec["outcome"], rec.get("killed_by", ""), rec.get("info", "")[:100], rec["secs"], flush=True)


if __name__ == "__main__":
    if sys.argv[1] == "baseline":
        baseline(sys.argv[2], sys.argv[3])
    else:
        main_run(sys.argv[2:])
