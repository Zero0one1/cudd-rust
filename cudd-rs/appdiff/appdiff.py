#!/usr/bin/env python3
"""Application-level differential campaign: C CUDD binaries vs the Rust port.

Programs compared (same arguments, same inputs, separate working directories):

* ``nanotrav``: random BLIF circuits (combinational and sequential) and
  mutations of the 13 circuits of ``src_c/nanotrav``, under random option
  sets (every reordering method, -autodyn*, -ordering/-order, -tree, -trav
  with image/approx/from variants, -closure, -envelope, -scc, -maxflow,
  -shortpaths, -zdd/-cover, -char2vect, -density, -decomp, -cofest, -clauses,
  -closest, -sign, -part, -verify/-second/-clip/-dctest, -dumpfile in all
  formats, -store/-storefile then -loadfile, -p 0..4, ...).
* ``testcudd``: random ``.mat`` matrices (sizes and densities varied) under
  random option sets (-p 0..3, -a 0..17, -D, -c, -C, -g, -v, -n, -x, -S, -k,
  -d/-b dumps, -P).

Each run is compared on: exit status, filtered standard output, filtered
standard error, and every file the program writes (dumps byte for byte after
address renaming, dddmp files byte for byte).

Filters (applied identically to both sides):

* argv[0] in the echoed command line;
* times (``N.NN sec``) and the process statistics block printed by
  ``util_print_cpu_stats`` (from "Runtime Statistics" to the end);
* the address-dependent *soft* counters documented in PROGRESS.md (cache
  look-ups/hits/insertions/collisions/deletions, cache used slots, used
  buckets in the unique table, nodes reclaimed, average distance, recursive
  calls). Their values are masked; differences are tallied separately;
* node addresses (``0x...`` IDs at -p >= 3, ``Cudd_DumpBlif``/``DumpDot``/
  ``DumpDaVinci``/``DumpDDcal`` node names, the heap-profile address): renamed
  per block by order of first appearance, so the comparison still checks the
  DAG structure exactly.

Timeouts are CPU-time limits (RLIMIT_CPU: the kernel stops the process; the
driver never kills anything), memory is bounded with RLIMIT_AS, output files
with RLIMIT_FSIZE. A run where either side hits a limit is recorded as
``timeout``/``memout``/``fsize`` (with the side) and not compared.

Statuses: ``pass``; ``pass_aslr`` (C re-run up to 6 times under ASLR, one C
run equals the Rust run: the first difference came from C's address-hashed
computed table); ``c_nondet`` (every differing stdout line also differs
between C runs); ``c_crash`` (C killed by a signal, Rust not; gdb records the
C crash site and ``rust_prefix_ok`` says whether C's partial output is a
prefix of Rust's); ``limit``; ``cache_artefact`` (C and Rust agree when both run with a
2^20-entry computed table, where address-dependent collisions all but
vanish; reviewed by hand); ``mismatch`` (to be minimised with
minimize.py and classified).

Usage:
  python3 -I appdiff.py nanotrav --seed 1 --count 1000 [--jobs 6]
  python3 -I appdiff.py testcudd --seed 1 --count 500
  python3 -I appdiff.py nanotrav --seed 1 --only 17 --keep   # replay one case
  python3 -I appdiff.py summary   # tallies of all result logs

Results: ``SCRATCH/results/<prog>-<seed>.jsonl`` (one line per case);
mismatching cases are copied to ``SCRATCH/mismatch/<prog>-<seed>-<idx>/``
(inputs, command, outputs if small, first differences). Passing outputs are
overwritten by the next case of the same worker.
"""

import argparse
import json
import multiprocessing
import os
import random
import re
import resource
import shutil
import signal
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
SRC = os.path.join(ROOT, "src_c")
TEMP = "/utils/trans_proj/.temp"
SCRATCH = os.environ.get("APPDIFF_SCRATCH", os.path.join(TEMP, "scratch-appdiff"))

EXES = {
    "nanotrav": (
        os.path.join(TEMP, "cbuild", "nanotrav", ".libs", "nanotrav"),
        os.path.join(ROOT, "cudd-rs", "target", "release", "nanotrav"),
    ),
    "testcudd": (
        os.path.join(TEMP, "cbuild", "cudd", ".libs", "testcudd"),
        os.path.join(ROOT, "cudd-rs", "target", "release", "testcudd"),
    ),
}

NT_CIRCUITS = ["C17", "C880", "s27", "s27b", "s27c", "mult32a", "s382", "s641",
               "closest", "adj49", "ham01", "miniFirst", "rcn25"]

# ---------------------------------------------------------------- limits/run

# The Rust nanotrav runs its main in a thread with a 1 GiB stack (deep
# recursions); the C programs get the same 1 GiB main-thread stack limit, so
# stack depth is not a difference between the sides. RLIMIT_AS must cover
# the reserved stack, hence 3 GiB (resident memory stays far below).
LIMITS = {"cpu": 30, "mem_mb": 3072, "fsize_mb": 256, "stack_mb": 1024}


def _set_limits():
    cpu = LIMITS["cpu"]
    resource.setrlimit(resource.RLIMIT_CPU, (cpu, cpu + 2))
    mem = LIMITS["mem_mb"] << 20
    resource.setrlimit(resource.RLIMIT_AS, (mem, mem))
    fs = LIMITS["fsize_mb"] << 20
    resource.setrlimit(resource.RLIMIT_FSIZE, (fs, fs))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    st = LIMITS["stack_mb"] << 20
    resource.setrlimit(resource.RLIMIT_STACK, (st, st))


OOM_PAT = re.compile(rb"memory allocation of \d+ bytes failed|[Oo]ut of memory|"
                     rb"[Uu]nable to allocate|MEMORY_OUT|capacity overflow")


def run_one(argv, cwd, tag):
    """Runs argv in cwd, stdout/stderr to tag.out/tag.err. Returns a dict."""
    out = os.path.join(cwd, tag + ".out")
    err = os.path.join(cwd, tag + ".err")
    t0 = time.time()
    r0 = resource.getrusage(resource.RUSAGE_CHILDREN)
    with open(out, "wb") as fo, open(err, "wb") as fe:
        p = subprocess.run(argv, cwd=cwd, stdin=subprocess.DEVNULL, stdout=fo,
                           stderr=fe, preexec_fn=_set_limits)
    r1 = resource.getrusage(resource.RUSAGE_CHILDREN)
    rc = p.returncode
    cpu = (r1.ru_utime - r0.ru_utime) + (r1.ru_stime - r0.ru_stime)
    with open(err, "rb") as f:
        errb = f.read()
    limit = None
    # SIGXCPU comes only from RLIMIT_CPU (the measured CPU time can be a
    # little below the limit: 59.04 s for a 60 s limit, testcudd-2-1755).
    if rc == -signal.SIGXCPU or (rc == -signal.SIGKILL and cpu >= LIMITS["cpu"] - 0.5):
        limit = "timeout"
    elif rc == -signal.SIGXFSZ:
        limit = "fsize"
    elif OOM_PAT.search(errb):
        limit = "memout"
    return {"rc": rc, "cpu": round(cpu, 2), "wall": round(time.time() - t0, 2),
            "limit": limit, "out": out, "err": err}


# ------------------------------------------------------------------- filters

SEC = re.compile(r"[0-9][0-9]*\.?[0-9]* sec")
HEX0X = re.compile(r"0x[0-9a-fA-F]+")

SOFT_LABELS = [
    "Number of cache look-ups:",
    "Number of cache hits:",
    "Number of cache insertions:",
    "Number of cache collisions:",
    "Number of cache deletions:",
    "Cache used slots",
    "Used buckets in unique table:",
    "Total number of nodes reclaimed:",
    "Average distance:",
    "recursive calls",
]
# Cache resizing is triggered by the (soft) hit rate; these follow it. They are
# compared strictly unless the cache counters differ, in which case they are
# soft too (tallied as "resize").
RESIZE_LABELS = [
    "Number of cache entries:",
    "Memory in use:",
]

# Counters that vary between C runs (computed-table hits revive dead nodes,
# which moves garbage collections). Ignored only when deciding whether C
# itself is unstable (c_unstable); always compared C vs Rust.
COUNT_LABELS = tuple(RESIZE_LABELS) + (
    "Peak number of live nodes:",
    "Total number of nodes allocated:",
    "Number of BDD and ADD nodes:",
    "Number of ZDD nodes:",
    "Number of dead BDD and ADD nodes:",
    "Number of dead ZDD nodes:",
    "Garbage collections so far:",
    "Time for garbage collection:",
)


def _canon_block(lines, names=None):
    """Renames address tokens by order of first appearance within the block."""
    mapping = {}

    def ren(m):
        t = m.group(0)
        if t not in mapping:
            mapping[t] = "A%d" % len(mapping)
        return mapping[t]

    out = []
    for ln in lines:
        ln = HEX0X.sub(ren, ln)
        out.append(re.sub(r"[ \t]+", " ", ln.rstrip()))
    return out


BLIF_HEX_NAME = re.compile(r"^[0-9a-f]+$")


def _canon_blif_dump(lines, names):
    """Cudd_DumpBlif: internal nodes are named by address (hex, no 0x).
    Positional: `.names ADDR` (constant), `.names ADDR ONAME` (output),
    `.names VAR ADDR ADDR ADDR` (node: variable name, then, else, self).
    Circuit names may look like hex (`a`, `c1`), so positions decide."""
    mapping = {}

    def ren(t):
        if t not in mapping:
            mapping[t] = "A%d" % len(mapping)
        return mapping[t]

    out = []
    for ln in lines:
        if ln.startswith(".names") or ln.startswith(".table"):
            toks = ln.split()
            args = toks[1:]
            if len(args) == 1:
                args = [ren(args[0])]
            elif len(args) == 2:
                args = [ren(args[0]), args[1]]
            elif len(args) == 4:
                args = [args[0]] + [ren(t) for t in args[1:]]
            else:
                args = [ren(t) if t not in names and BLIF_HEX_NAME.match(t) else t
                        for t in args]
            ln = " ".join([toks[0]] + args)
        out.append(ln)
    return out


def filter_output(text, names=frozenset()):
    """Common stdout filter. Returns (lines, soft) where soft maps label ->
    list of masked values."""
    lines = text.split("\n")
    res = []
    soft = {}
    block = []
    blif = []

    def flush():
        if block:
            res.extend(_canon_block(block))
            block.clear()

    def flush_blif():
        if blif:
            res.extend(_canon_blif_dump(blif, names))
            blif.clear()

    for n, ln in enumerate(lines):
        if ln.startswith("Runtime Statistics"):
            break
        if n == 1 and ln.startswith("# "):
            toks = ln.split(" ")
            if len(toks) > 1:
                toks[1] = "EXE"
            ln = " ".join(toks)
        ln = SEC.sub("<T> sec", ln)
        hit = None
        for lab in SOFT_LABELS + RESIZE_LABELS:
            if lab in ln:
                hit = lab
                break
        if hit is not None:
            soft.setdefault(hit, []).append(ln)
            ln = "<soft> " + hit
        if ln.startswith("*** DD heap profile for"):
            ln = "*** DD heap profile for <addr> ***"
        # Cudd_DumpBlif output on stdout (nanotrav -depend at -p 2).
        if ln.startswith(".model") or blif:
            flush()
            blif.append(ln)
            if ln.startswith(".end"):
                flush_blif()
            continue
        if HEX0X.search(ln):
            block.append(ln)
            continue
        flush()
        res.append(ln)
    flush()
    flush_blif()
    return res, soft


def filter_err(text):
    return [SEC.sub("<T> sec", ln).rstrip() for ln in text.split("\n")]


def struct_canon_dot(text):
    """DOT dumps list nodes per level in st-table order (address order in C,
    pseudo-address order in Rust). Replace every node address by a structural
    hash (level, children by edge style, constant label) and compare sorted
    lines: equal iff the two graphs are isomorphic as labelled DAGs."""
    lines = text.split("\n")
    level = {}
    cur = None
    for ln in lines:
        m = re.match(r'\{ rank = same; "(.*?)";', ln)
        if m:
            cur = m.group(1).strip()
            continue
        if cur is not None:
            m2 = re.match(r'^"(0x[0-9a-f]+)";$', ln.strip())
            if m2:
                level[m2.group(1)] = cur
            elif ln.strip() == "}":
                cur = None
    labels = {}
    for ln in lines:
        m = re.match(r'^"(0x[0-9a-f]+)" \[label = "(.*?)"\];', ln.strip())
        if m:
            labels[m.group(1)] = m.group(2)
    edges = {}
    for ln in lines:
        m = re.match(r'^"(0x[0-9a-f]+)" -> "(0x[0-9a-f]+)"(.*);', ln.strip())
        if m:
            edges.setdefault(m.group(1), []).append((m.group(3), m.group(2)))
    memo = {}

    def sig(a, depth=0):
        if a in memo:
            return memo[a]
        if depth > 100000:
            return a
        kids = sorted((st, sig(b, depth + 1)) for st, b in edges.get(a, []))
        s = "N%x" % (hash((level.get(a), labels.get(a), tuple(kids))) & 0xffffffffffff)
        memo[a] = s
        return s

    sys.setrecursionlimit(1000000)
    out = []
    for ln in lines:
        out.append(HEX0X.sub(lambda m: sig(m.group(0)), ln))
    return sorted(out)


def compare_files(cfile, rfile, kind, names):
    """Returns None if equal, else a short description."""
    ce = os.path.exists(cfile)
    re_ = os.path.exists(rfile)
    if ce != re_:
        return "file present only in %s" % ("C" if ce else "Rust")
    if not ce:
        return None
    with open(cfile, "rb") as f:
        cb = f.read()
    with open(rfile, "rb") as f:
        rb = f.read()
    if cb == rb:
        return None
    if kind == "bytes":
        return "files differ (byte comparison)"
    ct = cb.decode("latin-1")
    rt = rb.decode("latin-1")
    if kind in ("blif", "mv"):
        if _canon_blif_dump(ct.split("\n"), names) == _canon_blif_dump(rt.split("\n"), names):
            return None
    cl = _canon_block(ct.split("\n"))
    rl = _canon_block(rt.split("\n"))
    if cl == rl:
        return None
    if kind == "dot":
        if struct_canon_dot(ct) == struct_canon_dot(rt):
            return None
    return "dump differs after address renaming (%s)" % kind


def first_diff(a, b):
    for i, (x, y) in enumerate(zip(a, b)):
        if x != y:
            return i
    if len(a) != len(b):
        return min(len(a), len(b))
    return None


def soft_diffs(cs, rs):
    d = []
    for lab in set(cs) | set(rs):
        if cs.get(lab) != rs.get(lab):
            d.append(lab)
    return sorted(d)


# ---------------------------------------------------------- BLIF generation

def _strhash_bad(name):
    """st_strhash overflows to INT_MIN for some names: C writes bins[-k]
    (known C defect, PROGRESS.md). Never generate such names."""
    val = 0
    for c in name.encode():
        val = (val * 997 + c) & 0xffffffff
    return val == 0x80000000


def _name(prefix, i):
    n = "%s%d" % (prefix, i)
    while _strhash_bad(n):
        n += "_"
    return n


def gen_cover(rng, k, wellformed=True):
    """Random SOP cover with k inputs; returns (rows, outval).

    Well-formed covers have at least one row and use every fanin in some row
    (not only '-'). nanotrav -drop dereferences a NULL BDD for a fanin that
    was never built because its column is all '-' or the cover is empty
    (C bug, bnet.c:763, see README); only a few raw covers are generated."""
    if k == 0:
        return (["1"] if rng.random() < 0.5 else []), "1"
    style = rng.random()
    rows = []
    if style < 0.25 and k <= 4:
        # full truth table rows (on-set)
        for m in range(1 << k):
            if rng.random() < 0.5:
                rows.append(format(m, "0%db" % k)[::-1])
        if not rows:
            rows.append(format(rng.randrange(1 << k), "0%db" % k))
    else:
        nrows = rng.randint(1, min(6, 1 + k))
        pdash = rng.choice([0.1, 0.3, 0.5, 0.7])
        for _ in range(nrows):
            rows.append("".join("-" if rng.random() < pdash else rng.choice("01")
                                for _ in range(k)))
        if wellformed:
            for c in range(k):
                if all(r[c] == "-" for r in rows):
                    j = rng.randrange(len(rows))
                    rows[j] = rows[j][:c] + rng.choice("01") + rows[j][c + 1:]
    outval = "0" if rng.random() < 0.15 else "1"
    return rows, outval


def gen_blif(rng, nin, nlatch, ngates, nout, maxfanin=4, model="rnd"):
    """Random valid BLIF network, gates in topological order (the .names
    blocks are then shuffled: BLIF does not require any order)."""
    ins = [_name("i", i) for i in range(nin)]
    ps = [_name("s", i) for i in range(nlatch)]
    gates = []
    avail = ins + ps
    blocks = []
    for g in range(ngates):
        gname = _name("g", g)
        # bias toward recent signals for depth
        k = rng.randint(1, maxfanin) if rng.random() < 0.95 else 0
        k = min(k, len(avail))
        fan = []
        while len(fan) < k:
            if rng.random() < 0.5 and len(avail) > 8:
                cand = avail[rng.randint(max(0, len(avail) - 12), len(avail) - 1)]
            else:
                cand = rng.choice(avail)
            if cand not in fan:
                fan.append(cand)
        rows, ov = gen_cover(rng, len(fan), wellformed=rng.random() < 0.97)
        blk = [".names " + " ".join(fan + [gname])]
        for r in rows:
            blk.append(("%s %s" % (r, ov)) if r else ov)
        blocks.append(blk)
        gates.append(gname)
        avail.append(gname)
    if not gates:
        gates = list(ins)
    outs = []
    pool = gates[-max(nout * 2, 4):] + gates
    while len(outs) < min(nout, len(set(pool))):
        o = rng.choice(pool)
        if o not in outs:
            outs.append(o)
    latches = []
    for i, s in enumerate(ps):
        src = rng.choice(gates if rng.random() < 0.9 else ins)
        init = rng.choice("0011" if rng.random() < 0.9 else "0123")
        latches.append(".latch %s %s %s" % (src, s, init))
    rng.shuffle(blocks)
    text = [".model %s" % model, ".inputs " + " ".join(ins),
            ".outputs " + " ".join(outs)]
    text += latches
    for b in blocks:
        text += b
    text.append(".end")
    names = set(ins) | set(ps) | set(gates)
    return "\n".join(text) + "\n", {"inputs": ins, "ps": ps, "gates": gates,
                                     "outputs": outs, "names": sorted(names)}


def parse_blif_names(text):
    """Collects the interface and node names of a BLIF text (one model)."""
    info = {"inputs": [], "ps": [], "gates": [], "outputs": []}
    toks_lines = []
    cur = []
    for ln in text.split("\n"):
        ln = ln.split("#")[0]
        if ln.endswith("\\"):
            cur.append(ln[:-1])
            continue
        cur.append(ln)
        toks_lines.append(" ".join(cur).split())
        cur = []
    for t in toks_lines:
        if not t:
            continue
        if t[0] == ".inputs":
            info["inputs"] += t[1:]
        elif t[0] == ".outputs":
            info["outputs"] += t[1:]
        elif t[0] == ".latch" and len(t) >= 3:
            info["ps"].append(t[2])
        elif t[0] == ".names" and len(t) >= 2:
            info["gates"].append(t[-1])
    info["names"] = sorted(set(info["inputs"]) | set(info["ps"]) |
                           set(info["gates"]) | set(info["outputs"]))
    return info


def mutate_blif(rng, text, nmut):
    """Semantics-changing but syntax-preserving mutations: cover characters,
    cover rows, latch initial values, .names block order, .inputs order."""
    lines = text.split("\n")
    # join continuation lines
    joined = []
    cur = ""
    for ln in lines:
        if ln.endswith("\\"):
            cur += ln[:-1] + " "
            continue
        joined.append(cur + ln)
        cur = ""
    lines = joined
    # split into header and .names blocks
    head, blocks, tail = [], [], []
    i = 0
    while i < len(lines):
        ln = lines[i]
        if ln.startswith(".names"):
            blk = [ln]
            i += 1
            while i < len(lines) and lines[i] and not lines[i].startswith("."):
                blk.append(lines[i])
                i += 1
            blocks.append(blk)
            continue
        if ln.startswith(".end") or (blocks and ln.startswith(".")):
            tail.append(ln)
        elif not blocks:
            head.append(ln)
        else:
            tail.append(ln)
        i += 1
    for _ in range(nmut):
        op = rng.random()
        cand = [b for b in blocks if len(b) > 1 and len(b[0].split()) > 2]
        if op < 0.45 and cand:
            b = rng.choice(cand)
            r = rng.randint(1, len(b) - 1)
            row = b[r].split()
            if len(row) == 2:
                cs = list(row[0])
                j = rng.randrange(len(cs))
                cs[j] = rng.choice([c for c in "01-" if c != cs[j]])
                b[r] = "".join(cs) + " " + row[1]
        elif op < 0.6 and cand:
            b = rng.choice(cand)
            if len(b) > 2 and rng.random() < 0.5:
                del b[rng.randint(1, len(b) - 1)]
            else:
                row = b[rng.randint(1, len(b) - 1)].split()
                if len(row) == 2:
                    cs = "".join(rng.choice("01-") for _ in row[0])
                    b.append(cs + " " + row[1])
        elif op < 0.7:
            idx = [k for k, ln in enumerate(head) if ln.startswith(".latch")]
            if idx:
                k = rng.choice(idx)
                t = head[k].split()
                if len(t) == 4:
                    t[3] = rng.choice("0123")
                    head[k] = " ".join(t)
        elif op < 0.8:
            rng.shuffle(blocks)
        elif op < 0.9:
            idx = [k for k, ln in enumerate(head) if ln.startswith(".inputs")]
            if idx:
                k = idx[0]
                t = head[k].split()
                names = t[1:]
                rng.shuffle(names)
                head[k] = " ".join([t[0]] + names)
        else:
            # change the output polarity of a cover (all rows)
            if cand:
                b = rng.choice(cand)
                rows = [r.split() for r in b[1:]]
                if all(len(r) == 2 for r in rows):
                    nv = "0" if rows[0][1] == "1" else "1"
                    b[1:] = ["%s %s" % (r[0], nv) for r in rows]
    out = list(head)
    for b in blocks:
        out += b
    out += tail
    return "\n".join(out) + ("\n" if not out[-1] == "" else "")


# ------------------------------------------------------ nanotrav option sets

REORD = ["none", "random", "bernard", "pivot", "sifting", "converge", "symm",
         "cosymm", "tree", "group", "cotree", "cogroup", "win2", "win3", "win4",
         "win2conv", "win3conv", "win4conv", "annealing", "genetic", "linear",
         "linconv", "exact"]
SLOW_REORD = {"exact": 14, "annealing": 40, "genetic": 40}


def gen_tree_file(rng, nvars):
    """Random nested variable groups for Mtr_ReadGroups (low size attrib)."""
    lines = []

    def rec(low, size, depth):
        if size < 2 or depth > 3:
            return
        pos = low
        while pos < low + size:
            if rng.random() < 0.4:
                sz = rng.randint(1, min(6, low + size - pos))
                if not (pos == low and sz == size):
                    attr = rng.choice(["D", "F", "DF", "N", "D"])
                    lines.append("%d %d %s" % (pos, sz, attr))
                    rec(pos, sz, depth + 1)
                pos += sz
            else:
                pos += 1

    rec(0, nvars, 0)
    if not lines:
        lines.append("0 %d D" % min(2, nvars))
    return "\n".join(lines) + "\n"


def nt_case(rng, idx):
    """Builds one nanotrav case: files (name -> text), argv (without exe),
    extra phases and metadata."""
    files = {}
    meta = {}
    r = rng.random()
    if r < 0.35:
        # mutate a provided circuit
        name = rng.choice(NT_CIRCUITS)
        with open(os.path.join(SRC, "nanotrav", name + ".blif")) as f:
            base = f.read()
        nm = rng.choice([0, 1, 2, 4, 8])
        text = mutate_blif(rng, base, nm) if nm else base
        info = parse_blif_names(text)
        meta["source"] = "%s+%dmut" % (name, nm)
    else:
        # random circuit of increasing size with idx
        scale = min(1.0, 0.15 + idx / 3000.0)
        nin = rng.randint(10, 10 + int(50 * scale))
        seq = rng.random() < 0.6
        nlatch = rng.randint(1, max(1, int(3 + 14 * scale))) if seq else 0
        ngates = rng.randint(5, 20 + int(180 * scale))
        nout = rng.randint(1, 12)
        text, info = gen_blif(rng, nin, nlatch, ngates, nout,
                              maxfanin=rng.choice([2, 3, 4, 5]))
        meta["source"] = "rnd(in=%d,l=%d,g=%d,o=%d)" % (nin, nlatch, ngates, nout)
    files["c.blif"] = text
    nvars = len(info["inputs"]) + len(info["ps"])
    seq = len(info["ps"]) > 0
    a = []
    p = rng.choice([0, 1, 1, 1, 2, 2, 3, 4]) if rng.random() < 0.9 else rng.randint(0, 4)
    a += ["-p", str(p)]
    # ordering
    o = rng.random()
    if o < 0.25:
        a += ["-ordering", "dfs"]
    elif o < 0.4:
        a += ["-ordering", "hw"]
    elif o < 0.5 and nvars:
        order = info["inputs"] + info["ps"]
        rng.shuffle(order)
        files["order.txt"] = "\n".join(order) + "\n"
        a += ["-order", "order.txt"]
    # reordering
    def pick_method():
        while True:
            m = rng.choice(REORD)
            if m in SLOW_REORD and nvars > SLOW_REORD[m]:
                continue
            return m
    if rng.random() < 0.7:
        a += ["-reordering", pick_method()]
    if rng.random() < 0.3:
        a += [rng.choice(["-autodyn", "-autodynB", "-autodynZ"])]
        if rng.random() < 0.8:
            a += ["-automethod", pick_method()]
        if rng.random() < 0.3:
            a += ["-first", str(rng.choice([10, 50, 100, 500]))]
    if rng.random() < 0.15:
        a += ["-growth", str(rng.choice([0, 5, 20, 50]))]
    if rng.random() < 0.1:
        a += ["-countdead"]
    if rng.random() < 0.15:
        a += ["-groupcheck", rng.choice(["check", "nocheck", "check2", "check3",
                                         "check4", "check5", "check6", "check7",
                                         "check8", "check9"])]
    if rng.random() < 0.1:
        a += ["-recomb", str(rng.randint(0, 20))]
    if rng.random() < 0.1:
        a += ["-symmviolation", str(rng.randint(0, 30))]
    if rng.random() < 0.1:
        a += ["-arcviolation", str(rng.randint(0, 30))]
    if rng.random() < 0.1:
        a += ["-tree", "tree.txt"]
        files["tree.txt"] = gen_tree_file(rng, max(nvars, 1))
    if rng.random() < 0.05 and nvars <= 40:
        g = rng.choice(["-genetic", "-genepop", "-genexover"])
        a += [g] + ([str(rng.randint(2, 30))] if g != "-genetic" else [])
    if rng.random() < 0.2:
        a += ["-seed", str(rng.randint(-5, 100000))]
    if rng.random() < 0.3:
        a += ["-drop"]
    if rng.random() < 0.08:
        a += ["-cache", str(rng.choice([256, 1024, 4096, 65536]))]
    if rng.random() < 0.08:
        a += ["-slots", str(rng.choice([16, 64, 256, 1024]))]
    if rng.random() < 0.03:
        a += ["-local"]
    if rng.random() < 0.05 and info["gates"]:
        a += ["-node", rng.choice(info["gates"])]
    # features
    feats = []
    if seq:
        if rng.random() < 0.5:
            feats.append("trav")
        for f, pr in (("depend", 0.08), ("closure", 0.12), ("envelope", 0.12),
                      ("scc", 0.1), ("maxflow", 0.06), ("shortpaths", 0.1),
                      ("part", 0.08), ("store", 0.2)):
            if rng.random() < pr:
                feats.append(f)
    for f, pr in (("zdd", 0.08), ("cover", 0.06), ("char2vect", 0.1),
                  ("density", 0.1), ("decomp", 0.1), ("cofest", 0.1),
                  ("clauses", 0.1), ("closest", 0.08), ("sign", 0.06),
                  ("second", 0.05), ("verify", 0.06), ("clip", 0.05),
                  ("dctest", 0.05), ("dump", 0.12), ("nobuild", 0.02)):
        if rng.random() < pr:
            feats.append(f)
    if "trav" in feats or "store" in feats:
        a += ["-trav"]
        if rng.random() < 0.5:
            a += ["-image", rng.choice(["part", "clip", "depend", "mono"])]
        if rng.random() < 0.2:
            a += ["-depth", rng.choice(["0.5", "0.8", "1.0", "0.3"])]
        if rng.random() < 0.3:
            a += ["-from", rng.choice(["new", "reached", "restrict", "compact",
                                       "squeeze", "subset", "superset"])]
        if rng.random() < 0.15:
            a += ["-groupnsps", rng.choice(["none", "default", "fixed"])]
        if rng.random() < 0.2:
            a += ["-approx", rng.choice(["under", "over"])]
            if rng.random() < 0.7:
                a += ["-threshold", str(rng.choice([0, 10, 50, 200]))]
        if rng.random() < 0.1:
            a += ["-selective"]
        if rng.random() < 0.1:
            a += ["-delta"]
        if rng.random() < 0.05:
            a += ["-progress"]
    if "store" in feats:
        a += ["-store", str(rng.randint(0, 4)), "-storefile", "reached.bdd"]
        meta["store"] = True
    if "depend" in feats:
        a += ["-depend"]
    if "closure" in feats:
        a += ["-closure"]
        if rng.random() < 0.3:
            a += ["-cdepth", rng.choice(["0.5", "0.8", "1.0"])]
    if "envelope" in feats:
        a += ["-envelope"]
    if "scc" in feats:
        a += ["-scc"]
    if "maxflow" in feats:
        if rng.random() < 0.5:
            files["sink.txt"] = "".join(rng.choice("01x-") for _ in info["ps"]) + "\n"
            a += ["-sink", "sink.txt"]
        else:
            a += ["-maxflow"]
    if "shortpaths" in feats:
        a += ["-shortpaths", rng.choice(["bellman", "floyd", "square"])]
        if rng.random() < 0.3:
            a += ["-selective"]
    if "part" in feats:
        a += ["-part"]
    for f in ("zdd", "cover", "char2vect", "density", "decomp", "cofest",
              "clauses", "closest", "sign", "nobuild"):
        if f in feats:
            a += ["-" + f]
    if "density" in feats and rng.random() < 0.3:
        a += ["-quality", rng.choice(["0.5", "1.0", "1.5"])]
    second = None
    for f in ("second", "verify", "clip", "dctest"):
        if f in feats and second is None:
            files["c2.blif"] = mutate_blif(rng, text, rng.choice([0, 1, 3]))
            second = f
            if f == "second":
                a += ["-second", "c2.blif"]
            elif f == "verify":
                a += ["-verify", "c2.blif"]
            elif f == "clip":
                a += ["-clip", rng.choice(["0.3", "0.6", "1.0"]), "c2.blif"]
            else:
                a += ["-dctest", "c2.blif"]
    if "dump" in feats:
        fmt = rng.choice(["", "-dumpblif", "-dumpdaVinci", "-dumpddcal",
                          "-dumpfact", "-dumpmv"])
        a += ["-dumpfile", "dump.txt"] + ([fmt] if fmt else [])
        meta["dumpfmt"] = {"": "dot", "-dumpblif": "blif", "-dumpdaVinci": "davinci",
                           "-dumpddcal": "ddcal", "-dumpfact": "fact",
                           "-dumpmv": "mv"}[fmt]
    # randomise argument order a little (options are order independent
    # except for overrides, which both programs share)
    a.append("c.blif")
    meta["names"] = info["names"]
    meta["nvars"] = nvars
    meta["seq"] = seq
    return files, a, meta


# ------------------------------------------------------ testcudd option sets

def gen_mat(rng, idx):
    scale = min(1.0, 0.2 + idx / 2000.0)
    big = 300 if rng.random() < 0.3 else 60
    m = rng.randint(1, max(2, int(4 + big * scale)))
    n = rng.randint(1, max(2, int(4 + big * scale)))
    if rng.random() < 0.1:
        m = rng.choice([1, 2, 3, 128, 256])
    if rng.random() < 0.1:
        n = rng.choice([1, 2, 3, 128, 256])
    dens = rng.choice([0.02, 0.05, 0.1, 0.3, 0.6, 1.0])
    vals = rng.choice(["small", "int", "float", "neg"])
    lines = ["%d %d" % (m, n)]
    cells = m * n
    k = max(1, int(cells * dens))
    if k > 20000:
        k = 20000
    seen = set()
    for _ in range(k):
        i = rng.randrange(m)
        j = rng.randrange(n)
        if (i, j) in seen and rng.random() < 0.9:
            continue
        seen.add((i, j))
        if vals == "small":
            v = str(rng.randint(0, 4))
        elif vals == "int":
            v = str(rng.randint(-100, 100))
        elif vals == "neg":
            v = str(-rng.randint(1, 5))
        else:
            v = repr(round(rng.uniform(-10, 10), rng.choice([1, 2, 6])))
        lines.append("%d %d %s" % (i, j, v))
    return "\n".join(lines) + "\n", "%dx%d d=%s %s" % (m, n, dens, vals)


def tc_case(rng, idx):
    files = {}
    meta = {}
    text, desc = gen_mat(rng, idx)
    files["m.mat"] = text
    meta["source"] = desc
    a = ["-p", str(rng.choice([0, 1, 2, 2, 3]))]
    if rng.random() < 0.85:
        a += ["-a", str(rng.randint(0, 17))]
    if rng.random() < 0.3:
        a += ["-D"]
    if rng.random() < 0.25:
        a += ["-c"]
    if rng.random() < 0.25:
        a += ["-C"]
    if rng.random() < 0.3:
        a += ["-g", str(rng.randint(0, 9))]
    if rng.random() < 0.3:
        a += ["-v", str(rng.choice([0, 1, 4, 8, 16, 30]))]
    if rng.random() < 0.4:
        a += ["-n", str(rng.randint(1, 10))]
    if rng.random() < 0.15:
        a += ["-x", str(rng.choice([16, 64, 512, 2048, 32768]))]
    if rng.random() < 0.1:
        a += ["-S", str(rng.choice([8, 32, 256]))]
    if rng.random() < 0.4:
        a += ["-k"]
    if rng.random() < 0.05:
        a += ["-P"]
    if rng.random() < 0.1:
        a += ["-d", "dump.txt"]
        meta["dumpfmt"] = "dot"
        if rng.random() < 0.5:
            a += ["-b"]
            meta["dumpfmt"] = "blif"
    a.append("m.mat")
    meta["names"] = []
    return files, a, meta


# ---------------------------------------------------------------- execution

WRITTEN = {"dump.txt", "reached.bdd"}


def _prep(dirpath, files):
    os.makedirs(dirpath, exist_ok=True)
    for sub in ("c", "r"):
        os.makedirs(os.path.join(dirpath, sub), exist_ok=True)
        # outputs of the previous case of this worker would be mistaken
        # for outputs of this one: overwrite them with a marker instead.
        for w in WRITTEN:
            p = os.path.join(dirpath, sub, w)
            if os.path.exists(p):
                os.replace(p, p + ".prev")
    for name, text in files.items():
        for sub in ("c", "r"):
            with open(os.path.join(dirpath, sub, name), "w") as f:
                f.write(text)


def crash_site(argv, cwd):
    """Re-runs a crashed C program under gdb (same limits) and returns its
    innermost frames, used to classify C crashes automatically."""
    try:
        p = subprocess.run(["gdb", "-batch", "-nx", "-ex", "set debuginfod enabled off",
                            "-ex", "run", "-ex", "bt 6", "--args"] + argv,
                           cwd=cwd, stdin=subprocess.DEVNULL, capture_output=True,
                           preexec_fn=_set_limits)
    except OSError:
        return None
    frames = []
    for ln in p.stdout.decode("latin-1").split("\n"):
        m = re.match(r"#(\d+)\s+(?:0x[0-9a-f]+ in )?(\S+) .*? at (\S+:\d+)", ln)
        if m:
            frames.append("%s %s" % (m.group(2), os.path.basename(m.group(3))))
    return frames[:4]


def _view(res, wd_side, meta):
    """Filtered observable behaviour of one run."""
    with open(res["out"], "rb") as f:
        out = f.read().decode("latin-1")
    with open(res["err"], "rb") as f:
        err = f.read().decode("latin-1")
    names = frozenset(meta.get("names", []))
    ol, soft = filter_output(out, names)
    return {"rc": res["rc"], "out": ol, "soft": soft, "err": filter_err(err),
            "dir": wd_side}


def _problems(cv, rv, meta):
    """Differences between a C view and a Rust view (None-free list)."""
    problems = []
    if cv["rc"] != rv["rc"]:
        problems.append("exit status C=%s R=%s" % (cv["rc"], rv["rc"]))
    sd = soft_diffs(cv["soft"], rv["soft"])
    # cache-resize-derived lines are only soft when the cache counters differ
    cache_soft = any(l in sd for l in SOFT_LABELS[:6])
    hard_resize = [l for l in sd if l in RESIZE_LABELS and not cache_soft]
    if hard_resize:
        problems.append("resize-dependent counters differ without cache divergence: %s"
                        % hard_resize)
    cl, rl = cv["out"], rv["out"]
    i = first_diff(cl, rl)
    if i is not None:
        problems.append("stdout line %d: C=%r R=%r" % (
            i + 1, cl[i] if i < len(cl) else "<EOF>", rl[i] if i < len(rl) else "<EOF>"))
    j = first_diff(cv["err"], rv["err"])
    if j is not None:
        ce, re_ = cv["err"], rv["err"]
        problems.append("stderr line %d: C=%r R=%r" % (
            j + 1, ce[j] if j < len(ce) else "<EOF>", re_[j] if j < len(re_) else "<EOF>"))
    names = frozenset(meta.get("names", []))
    both_failed = ("BDD dump failed." in cv["out"] and "BDD dump failed." in rv["out"])
    cdump = os.path.join(cv["dir"], "dump.txt")
    c_empty_r_none = (os.path.exists(cdump) and os.path.getsize(cdump) == 0
                      and not os.path.exists(os.path.join(rv["dir"], "dump.txt")))
    # An empty C dump and no Rust dump: C opened the file and then passed a
    # NULL BDD to the dump function (-cofest on a constant output: errorVar
    # stays NULL, ntrBddTest.c:1610; DaVinci/DDcal fail at once, dot/blif
    # crash), the port fails before opening the file (documented deviation).
    if "dumpfmt" in meta and not both_failed and not c_empty_r_none:
        # When both report "BDD dump failed." the dumped BDD was NULL (e.g.
        # -node naming an internal node whose BDD was freed after building):
        # C then dereferences NULL (SIGSEGV for dot/blif/mv; empty or partial
        # file for daVinci/DDcal/factored form) and the port fails cleanly
        # without creating the file. The file is then not compared.
        d = compare_files(os.path.join(cv["dir"], "dump.txt"),
                          os.path.join(rv["dir"], "dump.txt"), meta["dumpfmt"], names)
        if d:
            problems.append("dump: " + d)
    if meta.get("store"):
        d = compare_files(os.path.join(cv["dir"], "reached.bdd"),
                          os.path.join(rv["dir"], "reached.bdd"), "bytes", names)
        if d:
            problems.append("store: " + d)
    return problems, sd


ASLR_RERUNS = 6


def compare_phase(prog, wd, argv, meta, label):
    cexe, rexe = EXES[prog]
    cdir = os.path.join(wd, "c")
    rdir = os.path.join(wd, "r")
    cres = run_one([cexe] + argv, cdir, label)
    rres = run_one([rexe] + argv, rdir, label)
    rec = {"phase": label, "c_rc": cres["rc"], "r_rc": rres["rc"],
           "c_cpu": cres["cpu"], "r_cpu": rres["cpu"]}
    lim = []
    if cres["limit"]:
        lim.append("C:" + cres["limit"])
    if rres["limit"]:
        lim.append("R:" + rres["limit"])
    if lim:
        rec["status"] = "limit"
        rec["limit"] = lim
        return rec
    if cres["rc"] < 0 and cres["rc"] != rres["rc"]:
        # The C program crashed (signal) and Rust did not: nothing after the
        # crash can be compared. Record where C crashed.
        rec["status"] = "c_crash"
        rec["c_crash"] = crash_site([cexe] + argv, cdir)
        rec["problems"] = ["C signal %d, Rust exit %s" % (-cres["rc"], rres["rc"])]
        # C's stdout is block-buffered and lost at the crash: what it did
        # write must be a prefix of the Rust output (last line may be cut).
        cv = _view(cres, cdir, meta)
        rv = _view(rres, rdir, meta)
        co = cv["out"][:-1]
        last = cv["out"][-1] if cv["out"] else ""
        n = len(co)
        rec["rust_prefix_ok"] = (rv["out"][:n] == co and
                                 (len(rv["out"]) > n and rv["out"][n].startswith(last)
                                  or last == ""))
        return rec
    rv = _view(rres, rdir, meta)
    cv = _view(cres, cdir, meta)
    problems, sd = _problems(cv, rv, meta)
    rec["soft"] = sd
    rec["out_lines"] = len(cv["out"])
    if not problems:
        rec["status"] = "pass"
        return rec
    rec["problems"] = problems
    # C's computed table hashes node addresses, which change from run to run
    # under ASLR. Re-run C: if one C run equals the Rust run, the difference
    # was address-dependent (status pass_aslr). If every differing stdout line
    # also differs between C runs, it is C nondeterminism (c_nondet).
    if rres["rc"] >= 0:
        views = [cv]
        for k in range(ASLR_RERUNS):
            cr = run_one([cexe] + argv, cdir, "%s.aslr%d" % (label, k))
            if cr["limit"] or cr["rc"] < 0:
                break
            v = _view(cr, cdir, meta)
            p2, _ = _problems(v, rv, meta)
            if not p2:
                rec["status"] = "pass_aslr"
                rec["aslr_runs"] = k + 1
                return rec
            views.append(v)
        n = len(cv["out"])
        if (len(views) > 1 and all(len(v["out"]) == n for v in views)
                and len(rv["out"]) == n
                and all(v["rc"] == rv["rc"] and v["err"] == rv["err"] for v in views)
                and not any(p.startswith(("dump", "store")) for p in problems)):
            unstable = {i for i in range(n) if len({v["out"][i] for v in views}) > 1}
            diff = {i for i in range(n) if cv["out"][i] != rv["out"][i]}
            if diff <= unstable:
                rec["status"] = "c_nondet"
                rec["c_nondet_lines"] = sorted({rv["out"][i].split(":")[0] for i in diff})[:10]
                return rec
        c_variants = len({tuple(ln for ln in v["out"] if not ln.startswith(COUNT_LABELS))
                          for v in views})
    else:
        c_variants = 1
    # Bnet_bddDump (bnet.c:860) allocates inames without initialising the
    #   entries of variables that are neither inputs nor present states and
    #   passes them to the dump (heap garbage, or "(null)" from glibc when the
    #   memory happens to be zero). The port prints "(null)" (documented in
    #   bnet.rs). Only the dump may differ, and Rust's dump must name such a
    #   variable.
    if (prog == "nanotrav" and "-dumpfile" in argv and "-cofest" not in argv
            and all(p.startswith("dump") for p in problems)):
        rdump = os.path.join(rdir, "dump.txt")
        if os.path.exists(rdump):
            with open(rdump, encoding="latin-1") as f:
                if "(null)" in f.read():
                    rec["status"] = "c_bug_uninit_inames"
                    return rec
    # Known C defects that change what follows (both reruns must agree):
    # - genetic roulette (cuddGenetic.c:882) reads wheel[numvars-1] past the
    #   popsize-entry array when popsize < numvars (-genepop N): rerun with
    #   N = numvars;
    # - Cudd_CofMinterm on a constant (cuddSign.c:137/140) reads out of
    #   bounds (-sign with a constant output): rerun without -sign.
    if rres["rc"] >= 0 and prog == "nanotrav":
        fixes = []
        if "-genepop" in argv:
            k = argv.index("-genepop")
            nv = meta.get("nvars") or len(meta.get("names", []))
            try:
                n = int(argv[k + 1])
            except (ValueError, IndexError):
                n = nv
            if n < nv:
                fixes.append(("c_bug_genetic_roulette",
                              argv[:k + 1] + [str(nv)] + argv[k + 2:]))
        if "-sign" in argv and any("Positive cofactor" in ln for ln in cv["out"]):
            fixes.append(("c_bug_cofminterm_oob", [x for x in argv if x != "-sign"]))
        if len(fixes) == 2:
            fixes.append(("c_bug_genetic_roulette+cofminterm_oob",
                          [x for x in fixes[0][1] if x != "-sign"]))
        for tag, fargv in fixes:
            cf = run_one([cexe] + fargv, cdir, label + ".fix")
            rf = run_one([rexe] + fargv, rdir, label + ".fix")
            if not cf["limit"] and not rf["limit"] and cf["rc"] >= 0:
                p4, _ = _problems(_view(cf, cdir, meta), _view(rf, rdir, meta), meta)
                if not p4:
                    rec["status"] = tag
                    rec["fix_argv"] = fargv
                    return rec
    # - ntrTestCofEstAux (ntrBddTest.c:1610) with a constant output leaves
    #   errorVar NULL and dumps {f, NULL, cof}: C truncates the dump file and
    #   then fails (empty file for daVinci/DDcal, "f = CONST0\nvar = " for the
    #   factored form; dot/blif crash). The port returns before opening the
    #   file (documented deviation: the API has no NULL handle), so the file
    #   keeps the previous output's dump. Only the dump may differ, and only
    #   when the last output tested is constant.
    if prog == "nanotrav" and "-cofest" in argv and "-dumpfile" in argv:
        tc = [ln for ln in cv["out"] if ln.startswith("TEST-COF::")]
        if (tc and "(0 vars)" in tc[-1] and rres["rc"] == cres["rc"]
                and all(p.startswith("dump") for p in problems)):
            rec["status"] = "c_bug_cofest_null_errorvar"
            return rec
    # C itself gives different (filtered) outputs from run to run, with
    # different line structure, so c_nondet cannot match lines. Typical
    # causes: results that depend on computed-table hits (the clipping
    # operations cache depth-limited approximations under (f, g) only,
    # cuddClip.c:288/423; Cudd_bddClosestCube caches bound-limited results).
    # Reported separately (c_unstable) and reviewed by hand.
    if c_variants > 1:
        rec["status"] = "c_unstable"
        rec["c_variants"] = c_variants
        return rec
    # Big-cache check: with a computed table large enough that collisions
    # (which depend on C addresses vs Rust pseudo-addresses) all but vanish,
    # do C and Rust agree? If so the difference is attributed to the
    # address-dependent cache (status cache_artefact; reviewed by hand).
    if rres["rc"] >= 0 and not meta.get("no_bigcache"):
        opt = {"nanotrav": "-cache", "testcudd": "-x"}[prog]
        bargv = argv[:-1] + [opt, str(BIG_CACHE), argv[-1]]
        cb = run_one([cexe] + bargv, cdir, label + ".big")
        rb = run_one([rexe] + bargv, rdir, label + ".big")
        if not cb["limit"] and not rb["limit"] and cb["rc"] >= 0:
            p3, _ = _problems(_view(cb, cdir, meta), _view(rb, rdir, meta), meta)
            rec["bigcache"] = p3 or "equal"
            if not p3:
                rec["status"] = "cache_artefact"
                return rec
    rec["status"] = "mismatch"
    return rec


BIG_CACHE = 1 << 20


def run_case(job):
    prog, seed, idx, keep = job
    rng = random.Random("%s:%d:%d" % (prog, seed, idx))
    if prog == "nanotrav":
        files, argv, meta = nt_case(rng, idx)
    else:
        files, argv, meta = tc_case(rng, idx)
    if keep:
        wd = os.path.join(SCRATCH, "replay", "%s-%d-%d" % (prog, seed, idx))
    else:
        wd = os.path.join(SCRATCH, "work", "w%d" % os.getpid())
    _prep(wd, files)
    with open(os.path.join(wd, "cmd.txt"), "w") as f:
        f.write(" ".join(argv) + "\n")
    t0 = time.time()
    phases = [compare_phase(prog, wd, argv, meta, "main")]
    # -loadfile phase: both programs load the file C stored in phase 1.
    stored = os.path.join(wd, "c", "reached.bdd")
    if (meta.get("store") and phases[0]["status"] in ("pass", "pass_aslr", "c_nondet",
                                                      "cache_artefact")
            and os.path.exists(stored)):
        for sub in ("c", "r"):
            shutil.copyfile(stored, os.path.join(wd, sub, "load.bdd"))
        largv = [x for x in argv]
        k = largv.index("-store")
        del largv[k:k + 4]
        largv = largv[:-1] + ["-loadfile", "load.bdd", largv[-1]]
        meta2 = dict(meta)
        meta2.pop("store")
        phases.append(compare_phase(prog, wd, largv, meta2, "load"))
        phases[-1]["argv"] = largv
    st = "pass"
    for ph in phases:
        if ph["status"] == "mismatch":
            st = "mismatch"
            break
        if (ph["status"] in ("limit", "c_crash", "c_nondet", "pass_aslr", "cache_artefact")
                or ph["status"].startswith("c_bug")) and st == "pass":
            st = ph["status"]
        elif ph["status"] in ("limit", "c_crash"):
            st = ph["status"]
    res = {"prog": prog, "seed": seed, "idx": idx, "status": st,
           "source": meta.get("source"), "dumpfmt": meta.get("dumpfmt"),
           "store": bool(meta.get("store")), "argv": argv, "phases": phases,
           "wall": round(time.time() - t0, 2)}
    if st in ("mismatch", "c_crash") and not keep:
        md = os.path.join(SCRATCH, "mismatch", "%s-%d-%d" % (prog, seed, idx))
        os.makedirs(md, exist_ok=True)
        for sub in ("c", "r"):
            os.makedirs(os.path.join(md, sub), exist_ok=True)
            for fn in os.listdir(os.path.join(wd, sub)):
                p = os.path.join(wd, sub, fn)
                if fn.endswith(".prev"):
                    continue
                if os.path.getsize(p) <= 8 << 20:
                    shutil.copyfile(p, os.path.join(md, sub, fn))
        with open(os.path.join(md, "result.json"), "w") as f:
            json.dump(res, f, indent=1)
    return res


def cmd_run(a):
    LIMITS["cpu"] = a.timeout
    LIMITS["mem_mb"] = a.mem
    os.makedirs(os.path.join(SCRATCH, "results"), exist_ok=True)
    if a.only is not None:
        idxs = [int(x) for x in a.only.split(",")]
    else:
        idxs = list(range(a.start, a.start + a.count))
    jobs = [(a.prog, a.seed, i, a.keep) for i in idxs]
    log = os.path.join(SCRATCH, "results", "%s-%d.jsonl" % (a.prog, a.seed))
    counts = {}
    t0 = time.time()
    with multiprocessing.Pool(a.jobs) as pool, open(log, "a") as lf:
        for res in pool.imap_unordered(run_case, jobs):
            if a.only is None:
                lf.write(json.dumps(res) + "\n")
                lf.flush()
            counts[res["status"]] = counts.get(res["status"], 0) + 1
            if res["status"] != "pass" or a.verbose:
                pr = [p.get("problems") or p.get("limit") for p in res["phases"]]
                pr += [[p["c_crash"], "prefix_ok=%s" % p.get("rust_prefix_ok")] for p in res["phases"] if p.get("c_crash")]
                print("%s %d #%d %s %s %s" % (res["prog"], res["seed"], res["idx"],
                                             res["status"], " ".join(res["argv"]),
                                             json.dumps(pr)[:600]), flush=True)
    print("done %s seed %d: %s in %.0f s" % (a.prog, a.seed, counts, time.time() - t0))


def cmd_recheck(a):
    """Re-runs saved mismatches (SCRATCH/mismatch/<prog>-<seed>-<idx>) with
    up to --reruns C runs under ASLR and records the new classification in
    recheck.json next to result.json. Rust is re-run once as well."""
    global ASLR_RERUNS
    ASLR_RERUNS = a.reruns
    LIMITS["cpu"] = a.timeout
    md = os.path.join(SCRATCH, "mismatch")
    cases = []
    for d in sorted(os.listdir(md)):
        p = os.path.join(md, d, "result.json")
        if not os.path.exists(p) or (a.prefix and not d.startswith(a.prefix)):
            continue
        with open(p) as f:
            r = json.load(f)
        if r["status"] != "mismatch":
            continue
        rp = os.path.join(md, d, "recheck.json")
        if a.open_only and os.path.exists(rp):
            with open(rp) as f:
                if json.load(f).get("status") != "mismatch":
                    continue
        cases.append((os.path.join(md, d), r))
    jobs = [(d, r, a.reruns) for d, r in cases]
    with multiprocessing.Pool(a.jobs) as pool:
        for d, st, pr in pool.imap_unordered(_recheck_one, jobs):
            print("%s %s %s" % (os.path.basename(d), st, json.dumps(pr)[:300]), flush=True)


def _recheck_one(job):
    d, r, reruns = job
    global ASLR_RERUNS
    ASLR_RERUNS = reruns
    files = {}
    for fn in os.listdir(os.path.join(d, "c")):
        if fn.endswith((".out", ".err", ".prev")) or fn in WRITTEN:
            continue
        with open(os.path.join(d, "c", fn), encoding="latin-1") as f:
            files[fn] = f.read()
    wd = os.path.join(d, "recheck")
    _prep(wd, files)
    meta = {"names": []}
    if "c.blif" in files:
        info = parse_blif_names(files["c.blif"])
        meta["names"] = info["names"]
        meta["nvars"] = len(info["inputs"]) + len(info["ps"])
    if r.get("dumpfmt"):
        meta["dumpfmt"] = r["dumpfmt"]
    argv = r["argv"]
    bad = [p for p in r["phases"] if p["status"] == "mismatch"]
    if bad and bad[0].get("argv"):
        argv = bad[0]["argv"]          # the -loadfile phase
    elif r.get("store"):
        meta["store"] = True
    rec = compare_phase(r["prog"], wd, argv, meta, "main")
    with open(os.path.join(d, "recheck.json"), "w") as f:
        json.dump(rec, f, indent=1)
    return d, rec["status"], rec.get("problems")


def cmd_summary(a):
    rd = os.path.join(SCRATCH, "results")
    tot = {}
    for fn in sorted(os.listdir(rd)):
        if not fn.endswith(".jsonl"):
            continue
        prog = fn.split("-")[0]
        t = tot.setdefault(prog, {"cases": 0, "phases": 0, "status": {}, "limits": {},
                                  "soft": 0, "cpu_c": 0.0, "cpu_r": 0.0})
        with open(os.path.join(rd, fn)) as f:
            for ln in f:
                r = json.loads(ln)
                t["cases"] += 1
                t["phases"] += len(r["phases"])
                t["status"][r["status"]] = t["status"].get(r["status"], 0) + 1
                for p in r["phases"]:
                    t["cpu_c"] += p["c_cpu"]
                    t["cpu_r"] += p["r_cpu"]
                    if p.get("soft"):
                        t["soft"] += 1
                    for l in p.get("limit", []):
                        t["limits"][l] = t["limits"].get(l, 0) + 1
    print(json.dumps(tot, indent=1))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    for prog in ("nanotrav", "testcudd"):
        p = sub.add_parser(prog)
        p.add_argument("--seed", type=int, default=1)
        p.add_argument("--count", type=int, default=100)
        p.add_argument("--start", type=int, default=0)
        p.add_argument("--only", default=None, help="comma-separated case indices")
        p.add_argument("--keep", action="store_true",
                       help="run in SCRATCH/replay/<case> and keep everything")
        p.add_argument("--jobs", type=int, default=6)
        p.add_argument("--timeout", type=int, default=30, help="CPU seconds per run")
        p.add_argument("--mem", type=int, default=3072, help="MB address space per run")
        p.add_argument("--verbose", action="store_true")
        p.set_defaults(prog=prog)
    sub.add_parser("summary")
    p = sub.add_parser("recheck")
    p.add_argument("--reruns", type=int, default=40)
    p.add_argument("--jobs", type=int, default=6)
    p.add_argument("--timeout", type=int, default=60)
    p.add_argument("--prefix", default="")
    p.add_argument("--open-only", action="store_true",
                   help="skip cases whose recheck.json is already classified")
    a = ap.parse_args()
    if a.cmd == "summary":
        cmd_summary(a)
    elif a.cmd == "recheck":
        cmd_recheck(a)
    else:
        cmd_run(a)


if __name__ == "__main__":
    main()
