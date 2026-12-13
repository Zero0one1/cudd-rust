#!/usr/bin/env python3
"""Generate a stratified sample of source-level mutants for the cudd-rs crate.

Sources of candidates:
  * cargo-mutants (`cargo mutants --list --json`): FnValue / BinaryOperator /
    UnaryOperator mutants, mapped to operator classes;
  * custom domain operators (regex + paren matching): swap_te, drop_ref,
    drop_deref, not_for_regular, off_by_one, skip_cache_insert,
    skip_cache_lookup, drop_reordered_retry.

Output: JSON list of mutants {id, file, module_group, op, line, desc, start, end, repl}
where (start, end, repl) is a byte-offset patch on the ORIGINAL file text.
Run with `python3 -I mutgen.py COPY_ROOT OUT.json SEED`.
"""
import json
import os
import random
import re
import subprocess
import sys
from collections import defaultdict

FILES = {
    "core": ["table", "refs", "cache", "bdd_ite"],
    "bddops": ["bdd_abs", "and_abs", "gen_cof", "compose"],
    "reorder": ["reorder", "group"],
    "add": ["add_apply"],
}
QUOTA = {"core": 85, "bddops": 85, "reorder": 50, "add": 40}


def line_starts(text):
    starts = [0]
    for i, ch in enumerate(text):
        if ch == "\n":
            starts.append(i + 1)
    return starts


def lc_to_off(starts, text, line, col):
    # cargo-mutants columns are 1-based character columns
    base = starts[line - 1]
    # characters -> bytes: files are ASCII in practice; handle generally
    seg = text[base:]
    return base + len(seg[: col - 1])


def match_paren(text, i):
    """text[i] == '(' ; return index of matching ')'."""
    depth = 0
    j = i
    while j < len(text):
        c = text[j]
        if c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
            if depth == 0:
                return j
        j += 1
    raise ValueError("unbalanced")


def split_args(s):
    out, depth, cur = [], 0, ""
    for c in s:
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        if c == "," and depth == 0:
            out.append(cur)
            cur = ""
        else:
            cur += c
    out.append(cur)
    return out


def in_test_or_comment(text, starts, off, test_start):
    ln = text.rfind("\n", 0, off) + 1
    pre = text[ln:off]
    if "//" in pre:
        return True
    if test_start is not None and off >= test_start:
        return True
    return False


def find_test_module(text):
    m = re.search(r"#\[cfg\(test\)\]", text)
    return m.start() if m else None


def statement_span(text, off):
    """Span of the statement starting at `off` (call expression) up to ';'."""
    i = text.index("(", off)
    j = match_paren(text, i)
    k = j + 1
    while k < len(text) and text[k] in " \t":
        k += 1
    if k < len(text) and text[k] == ";":
        return off, k + 1
    return None


def custom_mutants(path, text):
    starts = line_starts(text)
    tstart = find_test_module(text)
    res = []

    def add(op, s, e, repl, desc):
        if in_test_or_comment(text, starts, s, tstart):
            return
        line = text.count("\n", 0, s) + 1
        res.append({"op": op, "start": s, "end": e, "repl": repl, "line": line, "desc": desc})

    # swap_te: unique_inter(index, T, E) -> (index, E, T); cudd_t <-> cudd_e
    for m in re.finditer(r"\bcudd_unique_inter(?:_ivo)?\s*\(", text):
        p = m.end() - 1
        q = match_paren(text, p)
        args = split_args(text[p + 1 : q])
        if len(args) == 3:
            new = "(" + args[0] + "," + args[2].rstrip() + ", " + args[1].strip() + ")"
            add("swap_te", p, q + 1, new, "swap T/E in unique_inter")
    for m in re.finditer(r"\bcudd_([te])\(", text):
        o = "e" if m.group(1) == "t" else "t"
        add("swap_te", m.start(), m.end(), "cudd_" + o + "(", "cudd_%s -> cudd_%s" % (m.group(1), o))

    # drop_ref
    for m in re.finditer(r"self\.cudd_ref\(", text):
        sp = statement_span(text, m.start())
        if sp:
            add("drop_ref", sp[0], sp[1], "if false { " + text[sp[0]:sp[1]] + " }", "drop cudd_ref")
    # drop_deref
    for m in re.finditer(r"self\.(recursive_deref|iter_deref_bdd|cudd_deref|cudd_recursive_deref_zdd)\(", text):
        sp = statement_span(text, m.start())
        if sp:
            add("drop_deref", sp[0], sp[1], "if false { " + text[sp[0]:sp[1]] + " }", "drop " + m.group(1))
    # not_for_regular
    for m in re.finditer(r"\.regular\(\)", text):
        add("not_for_regular", m.start(), m.end(), ".not()", "Cudd_Regular -> Cudd_Not")
    # skip_cache_insert
    for m in re.finditer(r"self\.cudd_cache_insert\w*\(", text):
        sp = statement_span(text, m.start())
        if sp:
            add("skip_cache_insert", sp[0], sp[1], "if false { " + text[sp[0]:sp[1]] + " }", "skip cache insert")
    # skip_cache_lookup
    for m in re.finditer(r"self\.cudd_cache_lookup\w*\(", text):
        p = m.end() - 1
        q = match_paren(text, p)
        add("skip_cache_lookup", q + 1, q + 1, ".filter(|_| false)", "cache lookup always misses")
    # drop_reordered_retry
    for m in re.finditer(r"if\s+(self|dd|manager|table)\.reordered\s*!=\s*1\s*\{", text):
        cond_s = m.start() + 2
        cond_e = m.end() - 1
        add("drop_reordered_retry", cond_s, cond_e, " true ", "no retry after reordering")
    for m in re.finditer(r"while\s+(self|dd|manager|table)\.reordered\s*==\s*1\s*\{", text):
        add("drop_reordered_retry", m.start() + 5, m.end() - 1, " false ", "no retry after reordering")
    # off_by_one: boundary flips and +/-1 on level/index lines
    for ln_no, (a, b) in enumerate(zip(starts, starts[1:] + [len(text)]), start=1):
        line = text[a:b]
        if not re.search(r"perm|level|index|\bsize\b|\btop\w*|\blow\b|\bhigh\b|\bx\b|\by\b|lower|upper|bound", line):
            continue
        for m in re.finditer(r"(?<![<>=!-])(<=|>=|<|>)(?![<>=])", line):
            op = m.group(1)
            # skip generics / arrows
            ctx = line[max(0, m.start() - 1) : m.end() + 1]
            if "->" in ctx or "=>" in ctx:
                continue
            if op in ("<", ">") and (line[m.end():m.end()+1] != " " or line[m.start()-1:m.start()] != " "):
                continue
            flip = {"<": "<=", "<=": "<", ">": ">=", ">=": ">"}[op]
            add("off_by_one", a + m.start(), a + m.end(), flip, "boundary %s -> %s" % (op, flip))
        for m in re.finditer(r"([+-]) 1\b(?!\.)", line):
            add("off_by_one", a + m.start(), a + m.end(), "", "drop '%s 1'" % m.group(1))
    return res


CMP = {"==", "!=", "<", ">", "<=", ">="}
LOGIC = {"&&", "||"}


def cm_mutants(root, rel, text):
    out = subprocess.run(
        ["cargo", "mutants", "--list", "--json", "-f", rel],
        cwd=root, capture_output=True, text=True, timeout=300,
    )
    d = json.loads(out.stdout)
    starts = line_starts(text)
    tstart = find_test_module(text)
    res = []
    for m in d:
        sp = m["span"]
        s = lc_to_off(starts, text, sp["start"]["line"], sp["start"]["column"])
        e = lc_to_off(starts, text, sp["end"]["line"], sp["end"]["column"])
        if tstart is not None and s >= tstart:
            continue
        orig = text[s:e]
        g = m["genre"]
        if g == "FnValue":
            op = "ret_const"
        elif g == "UnaryOperator":
            op = "unary_del"
        elif g == "BinaryOperator":
            o = orig.strip()
            if o in CMP:
                op = "cmp_flip"
            elif o in LOGIC:
                op = "logic_flip"
            else:
                op = "arith"
        else:
            op = g.lower()
        # FnValue for whole bodies: wrap the replacement so the body still parses
        res.append({
            "op": op, "start": s, "end": e, "repl": m["replacement"],
            "line": sp["start"]["line"], "desc": m["name"].split(": ", 1)[1],
            "fn": m.get("function", {}).get("function_name", "") if m.get("function") else "",
        })
    return res


def main():
    root, outp, seed = sys.argv[1], sys.argv[2], int(sys.argv[3])
    rng = random.Random(seed)
    pool = defaultdict(list)  # (group, op) -> list
    for group, files in FILES.items():
        for f in files:
            rel = "cudd/src/cudd/%s.rs" % f
            text = open(os.path.join(root, rel)).read()
            cands = cm_mutants(root, rel, text) + custom_mutants(rel, text)
            seen = set()
            for c in cands:
                key = (c["start"], c["end"], c["repl"])
                if key in seen:
                    continue
                seen.add(key)
                c["file"] = rel
                c["group"] = group
                pool[(group, c["op"])].append(c)
    stats = {"%s/%s" % k: len(v) for k, v in sorted(pool.items())}
    chosen = []
    for group, quota in QUOTA.items():
        ops = sorted(op for (g, op) in pool if g == group)
        # round-robin over operators, random within each
        lists = {op: rng.sample(pool[(group, op)], len(pool[(group, op)])) for op in ops}
        picked = 0
        while picked < quota and any(lists.values()):
            for op in ops:
                if picked >= quota:
                    break
                if lists[op]:
                    chosen.append(lists[op].pop())
                    picked += 1
    for i, c in enumerate(chosen):
        c["id"] = "M%03d" % i
    json.dump({"pool_sizes": stats, "mutants": chosen}, open(outp, "w"), indent=1)
    print(json.dumps(stats, indent=1))
    print("chosen", len(chosen))


if __name__ == "__main__":
    main()
