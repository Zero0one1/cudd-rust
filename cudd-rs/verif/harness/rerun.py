#!/usr/bin/env python3
"""V-gaps: re-run surviving mutants of the VERIF-2 study against the CURRENT
suite (scratch copy only).

  python3 -I rerun.py COPY_ROOT PRISTINE_ROOT BASE_REV MUTANTS.json OUT.jsonl BINS ID...

COPY_ROOT     cudd-rs directory of a scratch copy (gets mutated, restored after)
PRISTINE_ROOT any directory of the git repository (for `git show BASE_REV`)
BASE_REV      git revision the mutant offsets refer to (406de0d)
BINS          comma-separated test targets to run, in order, or `ALL` for
              every test target of the `cudd` and `difftest` crates
              (cheap targets first). A mutant is killed by the first target
              that fails, crashes or times out; later targets are skipped.

The mutants were generated on BASE_REV; the sources have moved since, so each
mutant is relocated: the original snippet with K characters of context on
both sides (K = 80, 160, 40, 20) must occur exactly once in the current file.
Mutants that cannot be relocated are reported as `unlocated`.
"""
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mutrun  # noqa: E402

T_BIN = 240
# Expensive or irrelevant targets go last; everything else first, by name.
LAST = ["lockstep_g1a", "reorder_g2", "reorder_g4b", "lockstep_g5", "zdd_g4a", "lockstep", "dddmp_g6"]


# Mutants whose context changed too much since BASE_REV, relocated by hand:
# id -> (anchor that starts the search, pattern after it, original snippet
# inside the pattern). Checked against the old context in V-gaps.
UI_FAIL = "None => {\n                self.recursive_deref(t);\n                self.recursive_deref(e);\n                return None;"
OVERRIDES = {
    "M031": ("fn cudd_cache_lookup2_zdd", "&& en.h == uptr(op.h())", "&&"),
    "M044": ("fn cudd_cache_lookup_zdd", "!en.data.is_null() && en.f == uf", "&&"),
    "M058": ("fn cudd_cache_lookup2(", "let data = en.data.regular();", ".regular()"),
    "M065": ("fn cudd_resize_table_zdd", "(SIZEOF_INT * 8) as i32 - cudd_compute_floor_log2(num_slots)", "-"),
    "M083": ("pub fn recursive_deref(&mut self", "let mut nn = n.regular();", ".regular()"),
    "M113": (
        "fn cudd_bdd_interpolate",
        "Some(r) => r,\n                None => {\n                    self.iter_deref_bdd(e);\n                    self.iter_deref_bdd(t);",
        "self.iter_deref_bdd(t);",
    ),
    "M232": ("fn cudd_add_apply_recur", UI_FAIL, "self.recursive_deref(t);"),
    "M242": ("fn cudd_add_monadic_apply_recur", UI_FAIL, "self.recursive_deref(t);"),
    "M249": ("fn cudd_add_monadic_apply_recur", UI_FAIL, "self.recursive_deref(e);"),
}


def relocate(old, new, m):
    if m["id"] in OVERRIDES:
        anchor, pat, orig = OVERRIDES[m["id"]]
        assert orig == old[m["start"]:m["end"]], m["id"]
        a = new.find(anchor)
        i = new.find(pat, a) if a >= 0 else -1
        if i < 0:
            return None
        off = i + pat.find(orig)
        return off, off + len(orig)
    s, e = m["start"], m["end"]
    for k in (80, 160, 40, 20):
        pat = old[max(0, s - k):e + k]
        i = new.find(pat)
        if i >= 0 and new.find(pat, i + 1) < 0:
            off = i + (s - max(0, s - k))
            return off, off + (e - s)
    return None


def build(root, env):
    p = subprocess.run(
        ["timeout", "900", "cargo", "test", "--profile", "mut", "-p", "cudd-rs", "-p", "difftest",
         "--no-run", "--message-format=json"],
        cwd=root, capture_output=True, text=True, env=env,
    )
    exes, crate = {}, {}
    for ln in p.stdout.splitlines():
        try:
            j = json.loads(ln)
        except ValueError:
            continue
        if j.get("reason") != "compiler-artifact" or not j.get("executable"):
            continue
        kind = j["target"]["kind"]
        if kind == ["test"] or (kind == ["lib"] and j["profile"]["test"]):
            name = j["target"]["name"] + ("_lib" if kind == ["lib"] else "")
            exes[name] = j["executable"]
            crate[name] = "difftest" if "/difftest/" in j["target"]["src_path"] else "cudd"
    return p.returncode == 0, exes, crate


def order(exes, bins):
    if bins != "ALL":
        return bins.split(",")
    names = sorted(n for n in exes if n not in LAST)
    return names + [n for n in LAST if n in exes]


def main():
    root, pristine, base, mpath, outp, bins = sys.argv[1:7]
    ids = sys.argv[7:]
    muts = {m["id"]: m for m in json.load(open(mpath))["mutants"]}
    env = dict(os.environ)
    env["CARGO_BUILD_JOBS"] = env.get("CARGO_BUILD_JOBS", "4")
    env.pop("CUDD_DIFFTEST_SALT", None)
    env.pop("CUDD_DIFFTEST_SCALE", None)
    done = set()
    if os.path.exists(outp):
        done = {json.loads(ln)["id"] for ln in open(outp)}
    for mid in ids:
        if mid in done:
            continue
        m = muts[mid]
        rel = "cudd-rs/" + m["file"]
        old = subprocess.run(["git", "show", base + ":" + rel], cwd=pristine, capture_output=True,
                             text=True, check=True).stdout
        path = os.path.join(root, m["file"])
        cur = open(path).read()  # the copy is restored after every mutant
        rec = {"id": mid, "file": m["file"], "op": m["op"], "line": m["line"]}
        loc = relocate(old, cur, m)
        t0 = time.time()
        if loc is None:
            rec["outcome"] = "unlocated"
        else:
            a, b = loc
            assert cur[a:b] == old[m["start"]:m["end"]]
            rec["new_line"] = cur[:a].count("\n") + 1
            try:
                open(path, "w").write(cur[:a] + m["repl"] + cur[b:])
                ok, exes, crate = build(root, env)
                if not ok:
                    rec["outcome"] = "unviable"
                else:
                    rec["outcome"] = "survived"
                    for name in order(exes, bins):
                        r = mutrun.run_bin(root, exes[name], crate[name], ["--test-threads", "4"], T_BIN, env)
                        if r["status"] != "pass":
                            rec["outcome"] = "killed"
                            rec["killed_by"] = name
                            rec["info"] = r["info"][:300]
                            break
            finally:
                open(path, "w").write(cur)
        rec["secs"] = round(time.time() - t0, 1)
        with open(outp, "a") as f:
            f.write(json.dumps(rec) + "\n")
        print(mid, rec["outcome"], rec.get("killed_by", ""), rec.get("info", "")[:120], rec["secs"], flush=True)


if __name__ == "__main__":
    main()
