#!/usr/bin/env python3
"""Per-WP port coverage of the CUDD API, measured by `#[doc(alias = "C_NAME")]` attributes.

Run with:  python3 -I cudd-rs/api/coverage.py [options]

A row of api_map.csv counts as covered when some .rs file under the source roots carries
`#[doc(alias = "<c_name>")]` (also `#[doc(alias = "a", alias = "b")]` and
`#[doc(alias("a", "b"))]`), or when it defines a `fn` whose name is the C name itself, its
snake_case, or the DESIGN §4 rust_name (rustdoc rejects an alias equal to the item name).
A name match only counts in the module DESIGN prescribes: `st/`, `mtr/`, `epd/`, `util/`,
`dddmp/` for module-qualified rust_names, else the per-C-file module (cuddApa.c -> apa.rs).
Same-named statics in different C files are told apart the same way (cuddExact.c -> exact.rs).
Coverage by alias only shows that a port exists; it says nothing about the §5 gates.

Options:
  --kinds public,internal,static   row kinds to count (add `macro`, `app` if wanted)
  --wp G1-bdd,G3-add               restrict to these work packages
  --missing                        list uncovered functions per WP (in port order)
  --src DIR [--src DIR ...]        Rust source roots (default: cudd-rs/ minus target/)
  --csv FILE                       api map (default: next to this script)
Exit status is 0; unknown aliases (no matching c_name) are reported as warnings.
"""
import argparse
import collections
import csv
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
CRATE_ROOT = os.path.normpath(os.path.join(HERE, ".."))
WP_ORDER = ["P0-core", "P0-support", "G1-bdd", "G2-reorder", "G3-add", "G4-zdd", "G5-approx",
            "G6-dddmp", "X-cpp", "G7-apps"]
DOC_RE = re.compile(r'#\[\s*doc\s*\((.*?)\)\s*\]', re.S)
ALIAS_ITEM_RE = re.compile(r'\balias\s*(?:=\s*"([^"]+)"|\(([^)]*)\))')
STR_RE = re.compile(r'"([^"]+)"')
FN_RE = re.compile(r'\bfn\s+(?:r#)?([A-Za-z_][A-Za-z0-9_]*)')


def snake(s):
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", s)
    s = re.sub(r"([a-z])([A-Z])", r"\1_\2", s)
    s = re.sub(r"([0-9])([A-Z])", r"\1_\2", s)
    return s.lower()


def norm(name):
    return name.rstrip("_")     # `ref_`, `gen_` (keyword escapes) match `ref`, `gen`


def name_candidates(r):
    last = r["rust_name"].split("::")[-1]
    return {norm(x) for x in (r["c_name"], snake(r["c_name"]), last) if x}


def in_expected_module(r, path):
    """Is this Rust file where DESIGN puts the port of row r?"""
    parts = path.replace(os.sep, "/").split("/")
    rn = r["rust_name"]
    if "::" in rn and not rn.startswith("cpp::"):
        return rn.split("::")[0] in parts[:-1] or parts[-1] == rn.split("::")[0] + ".rs"
    stem = parts[-1][:-3]
    if stem == "mod" and len(parts) > 1:
        stem = parts[-2]
    return stem == rust_stem(r["c_file"])


def rust_stem(c_file):
    """cudd/cuddBddIte.c -> bdd_ite, st/st.c -> st, dddmp/dddmpLoad.c -> load."""
    stem = os.path.basename(c_file).rsplit(".", 1)[0]
    for pre in ("cudd", "dddmp", "mtr"):
        if stem.startswith(pre) and len(stem) > len(pre):
            stem = stem[len(pre):]
            break
    stem = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", stem)
    stem = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", stem)
    return stem.lower()


def scan(roots):
    found = collections.defaultdict(list)   # alias -> [rust file]
    fns = collections.defaultdict(list)     # normalised fn name -> [rust file]
    for root in roots:
        for dp, dns, files in os.walk(root):
            dns[:] = [d for d in dns if d not in ("target", ".git")]
            for fn in files:
                if not fn.endswith(".rs"):
                    continue
                path = os.path.join(dp, fn)
                with open(path, encoding="utf-8", errors="replace") as fh:
                    text = fh.read()
                for d in DOC_RE.finditer(text):
                    for m in ALIAS_ITEM_RE.finditer(d.group(1)):
                        names = [m.group(1)] if m.group(1) else STR_RE.findall(m.group(2))
                        for n in names:
                            found[n].append(path)
                for m in FN_RE.finditer(text):
                    fns[norm(m.group(1))].append(path)
    return found, fns


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--kinds", default="public,internal,static")
    ap.add_argument("--wp", default="")
    ap.add_argument("--missing", action="store_true")
    ap.add_argument("--src", action="append")
    ap.add_argument("--csv", default=os.path.join(HERE, "api_map.csv"))
    opt = ap.parse_args()
    kinds = set(opt.kinds.split(","))
    wps = set(opt.wp.split(",")) if opt.wp else None
    roots = opt.src or [CRATE_ROOT]

    with open(opt.csv, newline="") as fh:
        rows = [r for r in csv.DictReader(fh)]
    byname = collections.defaultdict(list)
    for r in rows:
        byname[r["c_name"]].append(r)

    found, fns = scan(roots)
    covered = set()
    unknown = []
    for alias, files in found.items():
        cands = byname.get(alias)
        if not cands:
            unknown.append((alias, files[0]))
            continue
        if len(cands) == 1:
            covered.add(id(cands[0]))
            continue
        for f in files:   # same-named statics: match on the Rust module file
            stem = os.path.basename(f)[:-3]
            hit = [r for r in cands if rust_stem(r["c_file"]) == stem]
            for r in hit or cands[:1]:
                covered.add(id(r))

    by_fn = 0
    for r in rows:
        if id(r) in covered:
            continue
        if any(in_expected_module(r, p) for n in name_candidates(r) for p in fns.get(n, ())):
            covered.add(id(r))
            by_fn += 1

    sel = [r for r in rows if r["kind"] in kinds and (wps is None or r["wp"] in wps)]
    print(f"{'WP':<12} {'covered':>8} {'total':>6} {'%':>6} {'LoC cov':>8} {'LoC tot':>8}")
    tot = collections.Counter()
    for wp in WP_ORDER:
        rs = [r for r in sel if r["wp"] == wp]
        if not rs:
            continue
        c = [r for r in rs if id(r) in covered]
        loc_t = sum(int(r["loc"]) for r in rs)
        loc_c = sum(int(r["loc"]) for r in c)
        print(f"{wp:<12} {len(c):>8} {len(rs):>6} {100.0 * len(c) / len(rs):>5.1f}% "
              f"{loc_c:>8} {loc_t:>8}")
        tot.update(c=len(c), t=len(rs), lc=loc_c, lt=loc_t)
    if tot["t"]:
        print(f"{'total':<12} {tot['c']:>8} {tot['t']:>6} {100.0 * tot['c'] / tot['t']:>5.1f}% "
              f"{tot['lc']:>8} {tot['lt']:>8}")
    if opt.missing:
        for wp in WP_ORDER:
            rs = sorted((r for r in sel if r["wp"] == wp and id(r) not in covered),
                        key=lambda r: (int(r["topo_layer"] or 0), r["c_file"], int(r["c_line"])))
            if rs:
                print(f"\n{wp}: {len(rs)} missing")
                for r in rs:
                    print(f"  L{r['topo_layer'] or '-'} {r['c_name']:<40} {r['c_file']}:{r['c_line']}"
                          f"  -> {r['rust_name']}")
    if unknown:
        print(f"\nwarning: {len(unknown)} doc aliases match no c_name in {os.path.basename(opt.csv)}:",
              file=sys.stderr)
        for a, f in sorted(unknown)[:50]:
            print(f"  {a}  ({os.path.relpath(f, CRATE_ROOT)})", file=sys.stderr)


if __name__ == "__main__":
    main()
