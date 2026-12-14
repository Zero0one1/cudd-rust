#!/usr/bin/env python3
"""Delta-debugging minimiser for appdiff mismatches.

Usage:
  python3 -I minimize.py CASE_DIR --pred EXPR [--out DIR] [--timeout SEC]

CASE_DIR is a directory saved by appdiff.py (SCRATCH/mismatch/<case>/, with
result.json and c/<input files>). EXPR is a Python expression evaluated on
``rec`` (the compare_phase record of the main phase: c_rc, r_rc, status,
problems, soft, ...) and ``P`` (the problems joined into one string); the
candidate is kept when EXPR is true. Example:
  --pred "rec['c_rc'] == -11"
  --pred "'Peak number of live nodes' in P"

Minimises the option list first (dropping each option with its arguments),
then the BLIF circuit (c.blif; c2.blif follows the same edits only when it is
not referenced) with syntax-preserving reductions: drop outputs, unused
gates, cover rows, gate fanins, latches (their present-state variable becomes
a primary input) and unused inputs. Writes the result to OUT (default
CASE_DIR/min/) as c.blif + cmd.txt and prints the final command.
"""

import argparse
import json
import os
import shutil
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import appdiff  # noqa: E402

ARGS1 = {"-p", "-image", "-depth", "-cdepth", "-approx", "-threshold", "-from",
         "-groupnsps", "-shortpaths", "-sink", "-quality", "-dctest", "-node",
         "-cache", "-maxmem", "-memhard", "-maxlive", "-slots", "-ordering",
         "-order", "-reordering", "-automethod", "-tree", "-first", "-growth",
         "-groupcheck", "-arcviolation", "-symmviolation", "-recomb",
         "-genepop", "-genexover", "-seed", "-dumpfile", "-store", "-storefile",
         "-loadfile", "-second", "-verify",
         # testcudd
         "-a", "-g", "-v", "-n", "-x", "-S", "-X", "-d"}
ARGS2 = {"-clip"}


def split_opts(argv):
    """Groups argv (without the final input file) into option units."""
    units = []
    i = 0
    body = argv[:-1]
    while i < len(body):
        o = body[i]
        n = 2 if o in ARGS2 else (1 if o in ARGS1 else 0)
        units.append(body[i:i + 1 + n])
        i += 1 + n
    return units, argv[-1]


class Blif:
    def __init__(self, text):
        self.head = []      # .model/.inputs/.outputs/.latch lines (tokens)
        self.blocks = []    # [(fanins, out, rows)]
        cur = ""
        lines = []
        for ln in text.split("\n"):
            if ln.endswith("\\"):
                cur += ln[:-1] + " "
                continue
            lines.append(cur + ln)
            cur = ""
        i = 0
        while i < len(lines):
            t = lines[i].split()
            if t and t[0] == ".names":
                rows = []
                i += 1
                while i < len(lines) and lines[i].strip() and not lines[i].startswith("."):
                    rows.append(lines[i].split())
                    i += 1
                self.blocks.append([t[1:-1], t[-1], rows])
                continue
            if t and t[0] != ".end":
                self.head.append(t)
            i += 1

    def text(self):
        out = [" ".join(t) for t in self.head]
        for fan, o, rows in self.blocks:
            out.append(" ".join([".names"] + fan + [o]))
            for r in rows:
                out.append(" ".join(r))
        out.append(".end")
        return "\n".join(out) + "\n"

    def copy(self):
        b = Blif("")
        b.head = [list(t) for t in self.head]
        b.blocks = [[list(f), o, [list(r) for r in rows]] for f, o, rows in self.blocks]
        return b

    def used(self):
        u = set()
        for t in self.head:
            if t[0] == ".outputs":
                u |= set(t[1:])
            elif t[0] == ".latch":
                u.add(t[1])
        for f, o, rows in self.blocks:
            u |= set(f)
        return u

    def candidates(self):
        """Yields reduced copies, largest reductions first."""
        # drop outputs
        for k, t in enumerate(self.head):
            if t[0] == ".outputs" and len(t) > 2:
                n = len(t) - 1
                for half in (n // 2, 1):
                    for s in range(1, n + 1 - half + 1, max(1, half)):
                        b = self.copy()
                        b.head[k] = t[:s] + t[s + half:]
                        if len(b.head[k]) > 1:
                            yield b
        # drop latches (present state becomes an input)
        for k, t in enumerate(self.head):
            if t[0] == ".latch":
                b = self.copy()
                del b.head[k]
                for t2 in b.head:
                    if t2[0] == ".inputs":
                        t2.append(t[2])
                yield b
        # drop unused gates
        u = self.used()
        for k, (f, o, rows) in enumerate(self.blocks):
            if o not in u:
                b = self.copy()
                del b.blocks[k]
                yield b
        # drop unused inputs
        for k, t in enumerate(self.head):
            if t[0] == ".inputs":
                for j in range(1, len(t)):
                    if t[j] not in u and len(t) > 2:
                        b = self.copy()
                        del b.head[k][j]
                        yield b
        # drop fanins
        for k, (f, o, rows) in enumerate(self.blocks):
            for j in range(len(f)):
                b = self.copy()
                del b.blocks[k][0][j]
                nr = []
                for r in b.blocks[k][2]:
                    if len(r) == 2:
                        r = [r[0][:j] + r[0][j + 1:], r[1]]
                        if r[0] == "":
                            r = [r[1]]
                    nr.append(r)
                b.blocks[k][2] = nr
                yield b
        # drop cover rows
        for k, (f, o, rows) in enumerate(self.blocks):
            for j in range(len(rows)):
                b = self.copy()
                del b.blocks[k][2][j]
                yield b
        # dashes in rows
        for k, (f, o, rows) in enumerate(self.blocks):
            for j, r in enumerate(rows):
                if len(r) == 2:
                    for c in range(len(r[0])):
                        if r[0][c] != "-":
                            b = self.copy()
                            rr = b.blocks[k][2][j]
                            rr[0] = rr[0][:c] + "-" + rr[0][c + 1:]
                            yield b


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("case")
    ap.add_argument("--pred", required=True)
    ap.add_argument("--out", default=None)
    ap.add_argument("--timeout", type=int, default=30)
    ap.add_argument("--max-tries", type=int, default=3000)
    a = ap.parse_args()
    appdiff.LIMITS["cpu"] = a.timeout
    with open(os.path.join(a.case, "result.json")) as f:
        res = json.load(f)
    prog = res["prog"]
    argv = res["argv"]
    out = a.out or os.path.join(a.case, "min")
    wd = os.path.join(out, "work")
    os.makedirs(wd, exist_ok=True)
    infile = argv[-1]
    files = {}
    for fn in os.listdir(os.path.join(a.case, "c")):
        if fn.endswith((".out", ".err")) or fn in appdiff.WRITTEN:
            continue
        with open(os.path.join(a.case, "c", fn), encoding="latin-1") as f:
            files[fn] = f.read()
    tries = [0]

    def check(files_, argv_):
        tries[0] += 1
        appdiff._prep(wd, files_)
        meta = {"names": appdiff.parse_blif_names(files_.get(infile, ""))["names"]
                if infile.endswith(".blif") else []}
        if res.get("dumpfmt") and ("-dumpfile" in argv_ or "-d" in argv_):
            meta["dumpfmt"] = res["dumpfmt"]
        if res.get("store") and "-store" in argv_:
            meta["store"] = True
        rec = appdiff.compare_phase(prog, wd, argv_, meta, "main")
        P = " | ".join(rec.get("problems", []) + rec.get("limit", []))
        try:
            return bool(eval(a.pred, {"rec": rec, "P": P}))
        except Exception:
            return False

    if not check(files, argv):
        print("predicate does not hold on the original case")
        return 1
    # 1. options
    units, last = split_opts(argv)
    changed = True
    while changed:
        changed = False
        for k in range(len(units)):
            cand = units[:k] + units[k + 1:]
            cargv = [x for u in cand for x in u] + [last]
            if check(files, cargv):
                units = cand
                changed = True
                print("opts:", " ".join(cargv), flush=True)
                break
    argv = [x for u in units for x in u] + [last]
    # 2. circuit
    if infile.endswith(".blif"):
        blif = Blif(files[infile])
        changed = True
        while changed and tries[0] < a.max_tries:
            changed = False
            for b in blif.candidates():
                if tries[0] >= a.max_tries:
                    break
                f2 = dict(files)
                f2[infile] = b.text()
                if check(f2, argv):
                    blif = b
                    files = f2
                    changed = True
                    print("blif: %d blocks, %d head lines (try %d)" % (
                        len(b.blocks), len(b.head), tries[0]), flush=True)
                    break
    for fn, t in files.items():
        with open(os.path.join(out, fn), "w") as f:
            f.write(t)
    with open(os.path.join(out, "cmd.txt"), "w") as f:
        f.write(" ".join(argv) + "\n")
    print("final (%d tries): %s" % (tries[0], " ".join(argv)))
    if infile.endswith(".blif"):
        print(files[infile])
    return 0


if __name__ == "__main__":
    sys.exit(main())
