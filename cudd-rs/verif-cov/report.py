#!/usr/bin/env python3
"""Merge profraw runs and report coverage of cudd-rs/cudd/src.

Usage: python3 -I report.py NAME RUNDIR [RUNDIR ...]

Writes under $S/reports/NAME/: all.profdata, export.json and export.lcov
(llvm-cov export), files.tsv (per-file line/region/function coverage),
zero_pub.tsv (public functions never executed), zero_fn.tsv (all functions
never executed), uncovered.tsv (uncovered line ranges >= 5 lines, largest
first), summary.txt.

Objects: every executable listed in $S/objects-*.txt plus the instrumented
libcudd_capi.so (a cdylib: it links all of the public cudd API, so functions
that no test binary links still appear, with count 0), nanotrav and the capi
C/C++ programs.

Unit-test modules inside cudd/src (`#[cfg(test)] mod tests { ... }`) are
excluded from all three metrics: they are test code, not port code.
Lines: lcov DA records. Regions: code regions of all instantiations merged by
source span (covered if any instantiation ran it). Functions: merged by
(file, first line); covered if any instantiation ran.
"""
import glob
import json
import os
import re
import subprocess
import sys

S = os.environ.get("S", "/utils/trans_proj/.temp/scratch-cov")
WS = os.environ.get("WS", "/utils/trans_proj/.temp/wt/cov/cudd-rs")
LLVM = os.environ.get("LLVM_BIN") or os.path.expanduser(
    "~/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-unknown-linux-gnu/bin")
SRC = os.path.join(WS, "cudd", "src") + "/"


def objects():
    objs = []
    for lst in sorted(glob.glob(os.path.join(S, "objects-*.txt"))):
        for line in open(lst):
            p = line.strip()
            if p and os.path.exists(p) and p not in objs:
                objs.append(p)
    extra = [os.path.join(S, "target/debug/libcudd_capi.so"),
             os.path.join(S, "target/debug/nanotrav")]
    extra += sorted(glob.glob(os.path.join(S, "capi_out/ctests/*.rs.bin")))[:1]
    extra += sorted(glob.glob(os.path.join(S, "capi_out/cpp/testobj.rs.bin")))
    for p in extra:
        if os.path.exists(p) and p not in objs:
            objs.append(p)
    return objs


def demangle(sym):
    """Legacy Rust mangling _ZN<len><name>...17h<hash>E -> a::b::c."""
    m = re.match(r"_ZN(.*)E$", sym)
    if not m:
        return sym
    s, parts = m.group(1), []
    while s and s[0].isdigit():
        n = re.match(r"(\d+)", s).group(1)
        s = s[len(n):]
        parts.append(s[:int(n)])
        s = s[int(n):]
    if parts and re.match(r"h[0-9a-f]{16}$", parts[-1]):
        parts.pop()
    out = "::".join(parts)
    for a, b in (("$LT$", "<"), ("$GT$", ">"), ("$u20$", " "), ("$RF$", "&"), ("$C$", ","),
                 ("$u7b$", "{"), ("$u7d$", "}"), ("$u5b$", "["), ("$u5d$", "]"), ("$BP$", "*"),
                 ("..", "::")):
        out = out.replace(a, b)
    return out


_src_cache = {}


def src_lines(rel):
    if rel not in _src_cache:
        _src_cache[rel] = open(SRC + rel).read().split("\n")
    return _src_cache[rel]


_excl = {}


def excluded(rel):
    """1-based line ranges of #[cfg(test)] modules in rel."""
    if rel in _excl:
        return _excl[rel]
    lines = src_lines(rel)
    rngs = []
    i = 0
    while i < len(lines):
        if re.match(r"^\s*#\[cfg\(test\)\]\s*$", lines[i]) and i + 1 < len(lines) and \
                re.match(r"^\s*(pub(\(crate\))?\s+)?mod\s+\w+\s*\{", lines[i + 1]):
            depth, j = 0, i + 1
            while j < len(lines):
                depth += lines[j].count("{") - lines[j].count("}")
                if depth == 0:
                    break
                j += 1
            rngs.append((i + 1, j + 1))
            i = j
        i += 1
    _excl[rel] = rngs
    return rngs


def is_excl(rel, ln):
    return any(a <= ln <= b for a, b in excluded(rel))


def main():
    name, runs = sys.argv[1], sys.argv[2:]
    out = os.path.join(S, "reports", name)
    os.makedirs(out, exist_ok=True)
    raws = []
    for r in runs:
        raws += sorted(glob.glob(os.path.join(S, "prof", r, "*.profraw")))
    prof = os.path.join(out, "all.profdata")
    subprocess.run([os.path.join(LLVM, "llvm-profdata"), "merge", "-sparse", "-o", prof] + raws, check=True)
    objs = objects()
    base = [os.path.join(LLVM, "llvm-cov"), "export", "-instr-profile", prof, objs[0]]
    for o in objs[1:]:
        base += ["-object", o]
    exp = os.path.join(out, "export.json")
    with open(exp, "w") as f:
        subprocess.run(base, stdout=f, check=True, stderr=subprocess.DEVNULL)
    lc = os.path.join(out, "export.lcov")
    with open(lc, "w") as f:
        subprocess.run(base[:2] + ["-format=lcov"] + base[2:], stdout=f, check=True, stderr=subprocess.DEVNULL)
    data = json.load(open(exp))["data"][0]

    # Lines (lcov).
    lines = {}
    rel = None
    for line in open(lc):
        if line.startswith("SF:"):
            fn = line[3:].strip()
            rel = fn[len(SRC):] if fn.startswith(SRC) else None
            if rel is not None:
                lines.setdefault(rel, {})
        elif line.startswith("DA:") and rel is not None:
            ln, c = line[3:].strip().split(",")[:2]
            ln = int(ln)
            if not is_excl(rel, ln):
                d = lines[rel]
                d[ln] = max(d.get(ln, 0), int(c))
        elif line.startswith("end_of_record"):
            rel = None

    # Functions and regions (json functions).
    funcs, regions = {}, {}
    for fe in data["functions"]:
        files = fe["filenames"]
        if not files or not files[0].startswith(SRC):
            continue
        r = files[0][len(SRC):]
        if not fe["regions"]:
            continue
        line = fe["regions"][0][0]
        if is_excl(r, line):
            continue
        key = (r, line)
        cur = funcs.get(key)
        if cur is None:
            funcs[key] = [demangle(fe["name"]), fe["count"]]
        else:
            cur[1] = max(cur[1], fe["count"])
        rg = regions.setdefault(r, {})
        for reg in fe["regions"]:
            ls, cs, le, ce, cnt, fid, _efid, kind = reg[:8]
            if fid != 0 or kind != 0:
                continue
            k = (ls, cs, le, ce)
            rg[k] = max(rg.get(k, 0), cnt)

    files = sorted(set(lines) | set(regions))
    tot = {k: [0, 0] for k in "lrf"}
    groups = {}
    rows = []
    for r in files:
        ld = lines.get(r, {})
        rd = regions.get(r, {})
        fd = [c for (fr, _l), (_n, c) in funcs.items() if fr == r]
        m = {"l": [sum(1 for c in ld.values() if c), len(ld)],
             "r": [sum(1 for c in rd.values() if c), len(rd)],
             "f": [sum(1 for c in fd if c), len(fd)]}
        rows.append((r, m))
        g = r.split("/")[0] if "/" in r else "lib.rs"
        gg = groups.setdefault(g, {k: [0, 0] for k in "lrf"})
        for k in "lrf":
            tot[k][0] += m[k][0]; tot[k][1] += m[k][1]
            gg[k][0] += m[k][0]; gg[k][1] += m[k][1]

    def pc(c):
        return 100.0 * c[0] / c[1] if c[1] else 100.0

    with open(os.path.join(out, "files.tsv"), "w") as f:
        f.write("file\tlines\tlines_cov\tline%\tregions\tregions_cov\tregion%\tfuncs\tfuncs_cov\tfunc%\n")
        for r, m in rows:
            f.write("%s\t%d\t%d\t%.1f\t%d\t%d\t%.1f\t%d\t%d\t%.1f\n" % (
                r, m["l"][1], m["l"][0], pc(m["l"]), m["r"][1], m["r"][0], pc(m["r"]),
                m["f"][1], m["f"][0], pc(m["f"])))

    zero_pub, zero_all = [], []
    for (r, line), (nm, cnt) in sorted(funcs.items()):
        if cnt:
            continue
        sl = src_lines(r)
        sig, k = "", line - 1
        while k < len(sl) and k < line + 6:
            if re.search(r"\bfn\s", sl[k]):
                sig = sl[k]
                break
            k += 1
        zero_all.append((r, line, nm, sig.strip()))
        if re.search(r"^\s*pub\s+(const\s+)?(unsafe\s+)?fn\s", sig):
            zero_pub.append((r, line, nm, sig.strip()))
    for fname, lst in (("zero_pub.tsv", zero_pub), ("zero_fn.tsv", zero_all)):
        with open(os.path.join(out, fname), "w") as f:
            for z in lst:
                f.write("%s\t%d\t%s\t%s\n" % z)

    unc = []
    for r in files:
        bad = sorted(x for x, c in lines.get(r, {}).items() if c == 0)
        start = prev = None
        for x in bad + [None]:
            if x is not None and prev is not None and x == prev + 1:
                prev = x
                continue
            if start is not None and prev - start + 1 >= 5:
                unc.append((prev - start + 1, r, start, prev))
            start = prev = x
    unc.sort(key=lambda t: (-t[0], t[1], t[2]))
    with open(os.path.join(out, "uncovered.tsv"), "w") as f:
        for n, r, a, b in unc:
            f.write("%d\t%s\t%d-%d\n" % (n, r, a, b))

    def p(c):
        return "%6.2f%% (%d/%d)" % (pc(c), c[0], c[1])
    with open(os.path.join(out, "summary.txt"), "w") as f:
        f.write("objects %d, profraw %d\n" % (len(objs), len(raws)))
        f.write("TOTAL    lines %s regions %s functions %s\n" % (p(tot["l"]), p(tot["r"]), p(tot["f"])))
        for g, gg in sorted(groups.items()):
            f.write("%-8s lines %s regions %s functions %s\n" % (g, p(gg["l"]), p(gg["r"]), p(gg["f"])))
        f.write("functions with 0 executions: %d (public: %d)\n" % (len(zero_all), len(zero_pub)))
    print(open(os.path.join(out, "summary.txt")).read())


if __name__ == "__main__":
    main()
