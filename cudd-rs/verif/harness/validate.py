#!/usr/bin/env python3
"""Apply mutant IDs one at a time to copy5 and run given test binaries.
python3 -I validate.py TESTS(comma) ID..."""
import json, os, subprocess, sys
S = "/utils/trans_proj/.temp/scratch-mut"
root = S + "/" + os.environ.get("VCOPY", "copy5") + "/cudd-rs"
pristine = "/utils/trans_proj/.temp/wt/mut/cudd-rs"
muts = {m["id"]: m for m in json.load(open(S + "/mutants.json"))["mutants"]}
tests = sys.argv[1].split(",")
for mid in sys.argv[2:]:
    m = muts[mid]
    path = os.path.join(root, m["file"])
    orig = open(os.path.join(pristine, m["file"])).read()
    assert open(path).read() == orig
    try:
        open(path, "w").write(orig[: m["start"]] + m["repl"] + orig[m["end"]:])
        args = ["timeout", "900", "cargo", "test", "--profile", "mut", "-p", "cudd-rs"]
        for t in tests:
            args += ["--test", t]
        p = subprocess.run(args + ["--", "-q"], cwd=root, capture_output=True, text=True,
                           env=dict(os.environ, CARGO_BUILD_JOBS="2"), errors="replace")
        out = p.stdout + p.stderr
        fails = [l for l in out.splitlines() if "panicked at" in l or l.startswith("    ") and "::" not in l and l.strip() and "failures" not in l]
        msg = [l for l in out.splitlines() if "panicked" in l or "returned NULL" in l or "wrong" in l or "never" in l or "overflow" in l]
        print(mid, m["op"], m["file"].split("/")[-1], m["line"], "KILLED" if p.returncode else "survived", "|", " / ".join(msg[:3])[:300], flush=True)
    finally:
        open(path, "w").write(orig)
