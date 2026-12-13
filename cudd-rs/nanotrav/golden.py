#!/usr/bin/env python3
"""Run the 13 nanotrav golden tests of src_c/nanotrav/test_ntrv.test.in.

Usage: python3 -I golden.py [--exe PATH] [--out DIR] [--timeout SEC] [NAME ...]

Each test runs `EXE -p 1 ARGS src_c/nanotrav/NAME.blif`, filters its standard
output and the reference NAME.out with the sed command of test_ntrv.test.in
(delete line 2, delete from the first line containing "modifiable" to the
end, strip CPU times and recursive-call counts), and compares them as
`diff -b` does. The .tst outputs, stderr and diffs are written to DIR (never
deleted). Prints a TAP-like report and exits with the number of failures.
"""

import argparse
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
SRCDIR = os.path.join(ROOT, "src_c")

TESTS = [
    ("C17", "-cover"),
    ("C880", "-ordering dfs -autodyn -automethod sifting -reordering sifting -drop"),
    ("s27", "-ordering hw -reordering annealing -trav"),
    ("s27b", "-ordering dfs -reordering win4 -verify {srcdir}/nanotrav/s27.blif"),
    ("s27c", "-trav -image depend -depend"),
    ("mult32a", "-autodyn -reordering sifting -trav"),
    ("s382", "-trav -image part -autodyn -automethod sifting -drop -scc -shortpaths bellman"),
    ("s641", "-trav -autodyn -automethod group -drop -clauses -density -decomp -zdd"),
    ("closest", "-reordering genetic -drop -closest"),
    ("adj49", "-ordering dfs -reordering cogroup -drop -char2vect -cofest"),
    ("ham01", "-reordering linear"),
    ("miniFirst", "-second {srcdir}/nanotrav/miniSecond.blif"),
    ("rcn25", "-envelope"),
]

SEC = re.compile(r"[0-9][0-9]*\.?[0-9]* sec")
REC = re.compile(r"[0-9][0-9]* recursive")


def sed_filter(text):
    """sed -r -e 2d -e '/modifiable/,$d' -e 's/..sec//' -e 's/..recursive//'"""
    out = []
    for n, line in enumerate(text.split("\n"), start=1):
        if n == 2:
            continue
        if "modifiable" in line:
            break
        line = SEC.sub("", line, count=1)
        line = REC.sub("", line, count=1)
        out.append(line)
    return out


def norm_b(line):
    """diff -b: ignore changes in the amount of white space."""
    return re.sub(r"[ \t]+", " ", line.rstrip(" \t\r"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", default=os.path.join(ROOT, "cudd-rs", "target", "release", "nanotrav"))
    ap.add_argument("--out", default=os.path.join(ROOT, "..", "..", "scratch-nanotrav", "golden"))
    ap.add_argument("--timeout", type=float, default=600.0)
    ap.add_argument("names", nargs="*")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    failures = 0
    selected = [t for t in TESTS if not a.names or t[0] in a.names]
    print("TAP version 13")
    print("1..%d" % len(selected))
    for count, (name, args) in enumerate(selected, start=1):
        argv = [a.exe, "-p", "1"] + args.format(srcdir=SRCDIR).split() + [
            os.path.join(SRCDIR, "nanotrav", name + ".blif")
        ]
        print("# executing", " ".join(argv))
        status = None
        try:
            r = subprocess.run(argv, capture_output=True, timeout=a.timeout)
            status = r.returncode
            out, err = r.stdout, r.stderr
        except subprocess.TimeoutExpired as e:
            out, err = e.stdout or b"", e.stderr or b""
            status = "timeout"
        with open(os.path.join(a.out, name + ".tst"), "wb") as f:
            f.write(out)
        with open(os.path.join(a.out, name + ".err"), "wb") as f:
            f.write(err)
        failed = status != 0
        detail = "exit status %s" % status
        if not failed:
            with open(os.path.join(SRCDIR, "nanotrav", name + ".out"), encoding="latin-1") as f:
                ref = sed_filter(f.read())
            tst = sed_filter(out.decode("latin-1"))
            if [norm_b(x) for x in tst] != [norm_b(x) for x in ref]:
                failed = True
                for i, (p, q) in enumerate(zip(tst, ref)):
                    if norm_b(p) != norm_b(q):
                        break
                else:
                    i = min(len(tst), len(ref))
                detail = "first difference at filtered line %d" % (i + 1)
                with open(os.path.join(a.out, name + ".diff"), "w") as f:
                    f.write("--- %s.tst (filtered)\n+++ %s.out (filtered)\n" % (name, name))
                    f.write("line %d:\n- %r\n+ %r\n" % (
                        i + 1,
                        tst[i] if i < len(tst) else "<EOF>",
                        ref[i] if i < len(ref) else "<EOF>",
                    ))
        if failed:
            failures += 1
            missing = []
            for m in re.findall(rb"unimplemented feature: (\S+)", err):
                if m.decode() not in missing:
                    missing.append(m.decode())
            print("not ok %d %s # %s%s" % (
                count, name, detail,
                ("; missing: " + ", ".join(missing)) if missing else "",
            ))
        else:
            print("ok %d %s" % (count, name))
    print("# %d failed sub-tests out of %d" % (failures, len(selected)))
    return failures


if __name__ == "__main__":
    sys.exit(main())
