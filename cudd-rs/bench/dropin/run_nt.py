#!/usr/bin/env python3
"""Drop-in benchmark: nanotrav and testextra linked with C CUDD vs libcudd_capi.

Usage: run_nt.py --bin DIR --src SRC_C [--cpu N] [--reps N] [--long-reps N] [--only REGEX] [--out DIR]

DIR is the output of build.sh. The 13 cases of nanotrav/test_ntrv.test run with
their options (".on"); the reordering ones run again without the reordering
options (".off"). C and Rust alternate; the table gives the minimum over the
repetitions. Outputs are compared with each other and with the golden files,
after the filter of the upstream test script and with 0x addresses removed.
"""
import argparse
import math
import pathlib
import re
import subprocess

CASES = [
    ("C17", "-cover"),
    ("C880", "-ordering dfs -autodyn -automethod sifting -reordering sifting -drop"),
    ("s27", "-ordering hw -reordering annealing -trav"),
    ("s27b", "-ordering dfs -reordering win4 -verify @/s27.blif"),
    ("s27c", "-trav -image depend -depend"),
    ("mult32a", "-autodyn -reordering sifting -trav"),
    ("s382", "-trav -image part -autodyn -automethod sifting -drop -scc -shortpaths bellman"),
    ("s641", "-trav -autodyn -automethod group -drop -clauses -density -decomp -zdd"),
    ("closest", "-reordering genetic -drop -closest"),
    ("adj49", "-ordering dfs -reordering cogroup -drop -char2vect -cofest"),
    ("ham01", "-reordering linear"),
    ("miniFirst", "-second @/miniSecond.blif"),
    ("rcn25", "-envelope"),
]
LONG = {"rcn25.on"}


def without_reordering(opts):
    return re.sub(r"\s+", " ", re.sub(r"-autodyn|-automethod \w+|-reordering \w+", "", opts)).strip()


def nt_filter(text):
    lines = text.split("\n")
    del lines[1:2]
    out = []
    for line in lines:
        if "modifiable" in line:
            break
        line = re.sub(r"[0-9][0-9]*\.?[0-9]* sec", "", line, count=1)
        line = re.sub(r"[0-9][0-9]* recursive", "", line, count=1)
        out.append(re.sub(r"\s+", " ", re.sub(r"0x[0-9a-f]+", "", line)).rstrip())
    return out


def extra_filter(text):
    out = []
    for i, line in enumerate(text.split("\n")):
        if "modifiable" in line:
            break
        if i in (1, 2) or re.search(r"Cache used slots|Average distance|so far", line):
            continue
        line = re.sub(r"[0-9][0-9]*\.?[0-9]* sec", "", line, count=1)
        out.append(re.sub(r"\s+", " ", re.sub(r"0x[0-9a-f]+", "", line)).rstrip())
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True, type=pathlib.Path)
    ap.add_argument("--src", required=True, type=pathlib.Path)
    ap.add_argument("--cpu", default="10")
    ap.add_argument("--reps", type=int, default=15)
    ap.add_argument("--long-reps", type=int, default=3)
    ap.add_argument("--out", type=pathlib.Path, help="directory for the program outputs (default: --bin); parallel runs need their own")
    ap.add_argument("--only", help="regular expression: run only the matching cases")
    a = ap.parse_args()
    nt = a.src / "nanotrav"
    jobs = []
    for name, opts in CASES:
        full = opts.replace("@", str(nt))
        jobs.append((f"{name}.on", "nanotrav", ["-p", "1", *full.split(), str(nt / f"{name}.blif")], nt / f"{name}.out"))
    for name, opts in CASES:
        off = without_reordering(opts)
        if off != opts and name != "mult32a":
            args = ["-p", "1", *off.replace("@", str(nt)).split(), str(nt / f"{name}.blif")]
            jobs.append((f"{name}.off", "nanotrav", args, None))
    jobs.append(("testextra", "testextra", ["2"], a.src / "cudd" / "extra.out"))

    if a.only:
        jobs = [j for j in jobs if re.search(a.only, j[0])]
    print("| case | C (s) | Rust capi (s) | capi/C | median/min C / capi | C peak RSS (MiB) | capi peak RSS (MiB) | output |")
    print("|---|---:|---:|---:|---:|---:|---:|:---:|")
    ratios = {"on": [], "off": [], "other": []}
    bad = 0
    for name, prog, args, golden in jobs:
        filt = extra_filter if prog == "testextra" else nt_filter
        t = {"c": [], "rs": []}
        rss, text = {}, {}
        for _ in range(a.long_reps if name in LONG else a.reps):
            for side in ("c", "rs"):
                out = (a.out or a.bin) / f"{name}.{side}.txt"
                cmd = ["taskset", "-c", a.cpu, str(a.bin / "runt"), str(out), str(a.bin / f"{prog}.{side}.bin"), *args]
                r = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout.split()
                assert r[2] == "0", (name, side, r)
                t[side].append(float(r[0]))
                rss[side] = int(r[1]) / 1024
                text[side] = filt(out.read_text(encoding="latin-1"))
        same = text["c"] == text["rs"]
        verdict = "identical" if same else "DIFFERENT"
        if golden:
            ok = text["rs"] == filt(golden.read_text(encoding="latin-1"))
            verdict += ", golden ok" if ok else ", GOLDEN DIFFERS"
            same &= ok
        bad += not same
        lo = {s: min(v) for s, v in t.items()}
        med = {s: sorted(v)[len(v) // 2] / lo[s] for s, v in t.items()}
        ratio = lo["rs"] / lo["c"]
        ratios[name.split(".")[1] if "." in name else "other"].append(ratio)
        print(f"| {name} | {lo['c']:.4f} | {lo['rs']:.4f} | {ratio:.2f} | {med['c']:.2f} / {med['rs']:.2f} | "
              f"{rss['c']:.1f} | {rss['rs']:.1f} | {verdict} |", flush=True)
    for k, v in ratios.items():
        if not v:
            continue
        print(f"geomean {k}: {math.exp(sum(map(math.log, v)) / len(v)):.2f} ({len(v)} cases)")
    print(f"cases with an output difference: {bad}")


main()
