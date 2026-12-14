#!/usr/bin/env python3
"""Checks that every verified copy in verif-deduct/src is the port's text.

For each item listed in ITEMS, the script extracts the item from the port
source and from the Verus copy, tokenizes both (comments and attributes
dropped), erases the Verus annotations from the copy and requires the two
token streams to be identical.

Erasure rules (the copy must follow these conventions):
  * `proof { ... }` blocks are removed;
  * `let ghost ...;` statements are removed;
  * clause regions starting with requires / ensures / recommends /
    decreases / invariant / invariant_except_break / returns at paren depth 0
    run up to the next `{` (or `;` for consts) at paren depth 0 and are
    removed. Spec expressions that contain braces must therefore be
    parenthesised;
  * a named return `-> (name: T)` becomes `-> T`;
  * a ghost iterator binding `for x in it: e` becomes `for x in e`.

Usage: python3 -I check_sync.py [--selftest]   (exit status 0 iff all items match)
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PORT = os.path.normpath(os.path.join(HERE, "..", "cudd", "src", "cudd"))

# (copy file, port file, kind, name)
ITEMS = [
    ("apa_consts.rs", "apa.rs", "type", "DdApaDigit"),
    ("apa_consts.rs", "apa.rs", "type", "DdApaDoubleDigit"),
    ("apa_consts.rs", "apa.rs", "const", "DD_APA_BITS"),
    ("apa_consts.rs", "apa.rs", "const", "DD_APA_BASE"),
    ("apa.rs", "apa.rs", "const", "DD_APA_MASK"),
    ("apa.rs", "apa.rs", "fn", "dd_lsdigit"),
    ("apa.rs", "apa.rs", "fn", "dd_msdigit"),
    ("apa.rs", "apa.rs", "fn", "apa_add"),
    ("apa.rs", "apa.rs", "fn", "apa_subtract"),
    ("apa.rs", "apa.rs", "fn", "apa_short_division"),
    ("apa.rs", "apa.rs", "fn", "apa_shift_right"),
    ("apa.rs", "apa.rs", "fn", "apa_set_to_literal"),
    ("apa.rs", "apa.rs", "fn", "apa_compare"),
    ("apa.rs", "apa.rs", "fn", "c_double_to_uint"),
    ("apa.rs", "apa.rs", "fn", "apa_int_division"),
    ("apa.rs", "apa.rs", "fn", "apa_add_in_place"),
    ("apa.rs", "apa.rs", "fn", "apa_short_division_in_place"),
    ("apa.rs", "apa.rs", "fn", "apa_shift_right_in_place"),
    ("apa.rs", "apa.rs", "fn", "apa_power_of_two"),
    ("handles.rs", "cudd_int.rs", "const", "DD_MAX_ARENA_NODES"),
    ("handles.rs", "cudd_int.rs", "struct", "DdNode"),
    ("handles.rs", "cudd_int.rs", "const", "NULL"),
    ("handles.rs", "cudd_int.rs", "fn", "not"),
    ("handles.rs", "cudd_int.rs", "fn", "not_cond"),
    ("handles.rs", "cudd_int.rs", "fn", "regular"),
    ("handles.rs", "cudd_int.rs", "fn", "complement"),
    ("handles.rs", "cudd_int.rs", "fn", "is_complement"),
    ("handles.rs", "cudd_int.rs", "fn", "is_null"),
    ("handles.rs", "cudd_int.rs", "fn", "idx"),
    ("handles.rs", "cudd_int.rs", "fn", "from_idx"),
    ("handles.rs", "cudd_int.rs", "fn", "raw"),
    ("handles.rs", "cudd_int.rs", "fn", "ptr"),
    ("handles.rs", "cudd_int.rs", "fn", "from_ptr"),
    ("handles.rs", "raw_handle.rs", "fn", "from_raw"),
    ("handles.rs", "cudd_int.rs", "fn", "uptr"),
    ("handles.rs", "cudd_int.rs", "fn", "cudd_clean"),
    ("hashes.rs", "cudd_int.rs", "const", "DD_P1"),
    ("hashes.rs", "cudd_int.rs", "const", "DD_P2"),
    ("hashes.rs", "cudd_int.rs", "const", "DD_P3"),
    ("hashes.rs", "cudd_int.rs", "fn", "dd_hash"),
    ("hashes.rs", "cudd_int.rs", "fn", "dd_chash"),
    ("hashes.rs", "cudd_int.rs", "fn", "dd_chash2"),
    ("hashes.rs", "cache.rs", "fn", "cudd_compute_floor_log2"),
    ("random.rs", "cudd_int.rs", "const", "STAB_SIZE"),
    ("random.rs", "util.rs", "const", "MODULUS1"),
    ("random.rs", "util.rs", "const", "LEQA1"),
    ("random.rs", "util.rs", "const", "LEQQ1"),
    ("random.rs", "util.rs", "const", "LEQR1"),
    ("random.rs", "util.rs", "const", "MODULUS2"),
    ("random.rs", "util.rs", "const", "LEQA2"),
    ("random.rs", "util.rs", "const", "LEQQ2"),
    ("random.rs", "util.rs", "const", "LEQR2"),
    ("random.rs", "util.rs", "const", "STAB_DIV"),
    ("random.rs", "util.rs", "fn", "random"),
    ("random.rs", "util.rs", "fn", "srandom"),
    ("unique.rs", "table.rs", "type", "PrevP"),
    ("unique.rs", "table.rs", "fn", "find_insertion_point"),
    ("qsort.rs", "../util/qsort.rs", "const", "THRESH"),
    ("qsort.rs", "../util/qsort.rs", "const", "MTHRESH"),
    ("qsort.rs", "../util/qsort.rs", "fn", "util_qsort"),
    ("qsort.rs", "../util/qsort.rs", "fn", "qst"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_ADD_ITE_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_BDD_AND_ABSTRACT_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_BDD_XOR_EXIST_ABSTRACT_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_BDD_ITE_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_ADD_BDD_DO_INTERVAL_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_BDD_CLIPPING_AND_ABSTRACT_UP_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_BDD_CLIPPING_AND_ABSTRACT_DOWN_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_BDD_COMPOSE_RECUR_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_ADD_COMPOSE_RECUR_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_ADD_NON_SIM_COMPOSE_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_EQUIV_DC_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_ZDD_ITE_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_ADD_ITE_CONSTANT_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_ADD_EVAL_CONST_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_BDD_ITE_CONSTANT_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_ADD_OUT_SUM_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_BDD_LEQ_UNLESS_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_ADD_TRIANGLE_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_BDD_MAX_EXP_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_VARS_SYMM_BEFORE_TAG"),
    ("cache_keys.rs", "cudd_int.rs", "const", "DD_VARS_SYMM_BETWEEN_TAG"),
    ("cache_keys.rs", "cache.rs", "enum", "CacheOp"),
    ("prime.rs", "table.rs", "fn", "cudd_prime"),
    ("ite.rs", "cudd_int.rs", "const", "CUDD_MAXINDEX"),
    ("ite.rs", "cudd_int.rs", "const", "CUDD_CONST_INDEX"),
    ("ite.rs", "cudd_int.rs", "fn", "index_of"),
    ("ite.rs", "cudd_int.rs", "fn", "cudd_i"),
    ("ite.rs", "cudd_int.rs", "fn", "dd_one"),
    ("ite.rs", "bdd_ite.rs", "fn", "bdd_var_to_canonical"),
    ("ite.rs", "bdd_ite.rs", "fn", "bdd_var_to_canonical_simple"),
    ("ite.rs", "bdd_ite.rs", "prefix", 'cudd_bdd_ite_recur|let (comple, topf, topg, toph) = self.bdd_var_to_canonical_simple(&mut f, &mut g, &mut h);'),
    ("ite.rs", "bdd_ite.rs", "prefix", 'cudd_bdd_and_recur|if f > g {'),
    ("ite.rs", "bdd_ite.rs", "prefix", 'cudd_bdd_xor_recur|if let Some(r) = self.cudd_cache_lookup2(CacheOp::BddXor, f, g) {'),
    ("cache_keys.rs", "cache.rs", "fn", "h"),
    ("cache_keys.rs", "cache.rs", "snippet", "let uf = uptr(f.ptr()) | (op & 0xe) as u32;"),
    ("cache_keys.rs", "cache.rs", "snippet", "let ug = uptr(g.ptr()) | (op >> 4) as u32;"),
    ("cache_keys.rs", "cache.rs", "snippet", "let uh = uptr(h.ptr());"),
    ("../kani/src/lib.rs", "apa.rs", "fn", "c_double_to_uint"),
    ("../kani/src/lib.rs", "apa.rs", "fn", "apa_int_division"),
    ("../kani/src/lib.rs", "apa.rs", "const", "DD_APA_BASE"),
]

TOKEN_RE = re.compile(
    r"""
    (?P<ws>\s+)
  | (?P<lcomment>//[^\n]*)
  | (?P<bcomment>/\*.*?\*/)
  | (?P<str>"(?:\\.|[^"\\])*")
  | (?P<char>'(?:\\.|[^'\\])')
  | (?P<life>'[A-Za-z_][A-Za-z_0-9]*)
  | (?P<num>[0-9][0-9A-Za-z_]*(?:\.[0-9][0-9A-Za-z_]*)?)
  | (?P<ident>[A-Za-z_][A-Za-z_0-9]*)
  | (?P<punct>::|->|=>|==|!=|<=|>=|&&|\|\||<<=|>>=|<<|>>|\+=|-=|\*=|/=|%=|\^=|&=|\|=|\.\.=|\.\.|[{}()\[\];:,.<>=!+\-*/%^&|#@?~$])
    """,
    re.VERBOSE | re.DOTALL,
)


def tokenize(text):
    toks = []
    pos = 0
    while pos < len(text):
        m = TOKEN_RE.match(text, pos)
        if not m:
            raise SystemExit(f"tokenizer stuck at: {text[pos:pos+40]!r}")
        pos = m.end()
        kind = m.lastgroup
        if kind in ("ws", "lcomment", "bcomment"):
            continue
        toks.append(m.group(kind))
    return strip_attributes(toks)


def strip_attributes(toks):
    out = []
    i = 0
    while i < len(toks):
        if toks[i] == "#" and i + 1 < len(toks) and toks[i + 1] in ("[", "!"):
            j = i + 1
            if toks[j] == "!":
                j += 1
            end = match_close(toks, j)
            i = end + 1
            continue
        out.append(toks[i])
        i += 1
    return out


PAIRS = {"(": ")", "[": "]", "{": "}"}


def match_close(toks, i):
    """Index of the bracket closing toks[i]."""
    stack = []
    for j in range(i, len(toks)):
        t = toks[j]
        if t in PAIRS:
            stack.append(PAIRS[t])
        elif t in (")", "]", "}"):
            if not stack or stack.pop() != t:
                raise SystemExit(f"unbalanced bracket near token {j}")
            if not stack:
                return j
    raise SystemExit("unterminated bracket")


def find_item(toks, kind, name, where):
    """Token slice of the item `kind name`; it must occur exactly once."""
    hits = [i for i in range(len(toks) - 1) if toks[i] == kind and toks[i + 1] == name]
    if len(hits) > 1:
        raise SystemExit(f"{where}: item `{kind} {name}` is ambiguous ({len(hits)} occurrences)")
    for i in hits:
        if toks[i] == kind and toks[i + 1] == name:
            # include leading `pub`, `pub(crate)`, `const` (for const fn)
            start = i
            while start > 0 and toks[start - 1] in ("pub", "const", "exec"):
                start -= 1
            if start > 2 and toks[start - 1] == ")" and toks[start - 3] == "(" and toks[start - 4] == "pub":
                start -= 4
            if kind in ("const", "type", "struct"):
                j = i
                while toks[j] != ";":
                    j += 1
                return toks[start : j + 1]
            # fn: body is the first `{` at paren depth 0 after the name
            j = i + 2
            depth = 0
            while True:
                t = toks[j]
                if t in ("(", "["):
                    depth += 1
                elif t in (")", "]"):
                    depth -= 1
                elif t == "{" and depth == 0:
                    break
                j += 1
            end = match_close(toks, j)
            return toks[start : end + 1]
    raise SystemExit(f"{where}: item `{kind} {name}` not found")


CLAUSES = {"requires", "ensures", "recommends", "decreases", "invariant",
           "invariant_except_break", "returns", "opens_invariants"}


def erase(toks):
    out = []
    i = 0
    n = len(toks)
    while i < n:
        t = toks[i]
        # annotated closure  |x: T| -> (o: T) ensures ... { body }  ==>  |x| body
        if t == "|" and i + 3 < n and re.match(r"[A-Za-z_]", toks[i + 1]) and toks[i + 2] == ":":
            j = toks.index("|", i + 1)
            if j + 2 < n and toks[j + 1] == "->" and toks[j + 2] == "(":
                k = match_close(toks, j + 2) + 1
                depth = 0
                while not (toks[k] == "{" and depth == 0):
                    if toks[k] in ("(", "["):
                        depth += 1
                    elif toks[k] in (")", "]"):
                        depth -= 1
                    k += 1
                close = match_close(toks, k)
                out.extend(["|", toks[i + 1], "|"])
                out.extend(erase(toks[k + 1 : close]))
                i = close + 1
                continue
        # proof { ... }
        if t == "proof" and i + 1 < n and toks[i + 1] == "{":
            i = match_close(toks, i + 1) + 1
            continue
        # let ghost ... ;
        if t == "let" and i + 1 < n and toks[i + 1] == "ghost":
            depth = 0
            while not (toks[i] == ";" and depth == 0):
                if toks[i] in PAIRS:
                    depth += 1
                elif toks[i] in (")", "]", "}"):
                    depth -= 1
                i += 1
            i += 1
            continue
        # clause regions
        if t in CLAUSES:
            depth = 0
            while i < n:
                u = toks[i]
                if u in ("(", "["):
                    depth += 1
                elif u in (")", "]"):
                    depth -= 1
                elif u in ("{", ";", "=") and depth == 0:
                    break
                i += 1
            continue
        # named return  -> ( name : T )
        if t == "->" and i + 3 < n and toks[i + 1] == "(" and re.match(r"[A-Za-z_]", toks[i + 2]) and toks[i + 3] == ":":
            close = match_close(toks, i + 1)
            out.append("->")
            out.extend(toks[i + 4 : close])
            i = close + 1
            continue
        # for x in it: e
        if t == "in" and i + 2 < n and re.match(r"[A-Za-z_]", toks[i + 1]) and toks[i + 2] == ":":
            out.append("in")
            i += 3
            continue
        out.append(t)
        i += 1
    return out


GHOST_WORDS = {"proof", "ghost", "tracked", "spec", "final", "old"} | CLAUSES


def count_occ(toks, sn):
    return sum(1 for i in range(len(toks) - len(sn) + 1) if toks[i : i + len(sn)] == sn)


def selftest(pairs):
    """Every single-token mutation of a port item must be detected, and no
    Verus keyword may survive erasure."""
    bad = 0
    for name, c, p in pairs:
        left = GHOST_WORDS.intersection(c)
        if left:
            print(f"SELFTEST {name}: ghost tokens survive erasure: {sorted(left)}")
            bad += 1
        for k in range(len(p)):
            m = list(p)
            m[k] = m[k] + "_mut"
            if m == c:
                print(f"SELFTEST {name}: mutation at token {k} not detected")
                bad += 1
        if p and p[:-1] == c:
            bad += 1
    print(f"selftest: {sum(len(p) for _, _, p in pairs)} single-token mutations, {bad} undetected")
    return bad == 0


def main():
    ok = True
    pairs = []
    cache = {}

    def load(path):
        if path not in cache:
            with open(path) as f:
                cache[path] = tokenize(f.read())
        return cache[path]

    for copy_file, port_file, kind, name in ITEMS:
        cpath = os.path.join(HERE, "src", copy_file)
        ppath = os.path.join(PORT, port_file)
        if kind == "snippet":
            # a statement restated in a proof: its tokens must occur in the
            # erased copy and in the port
            sn = tokenize(name)
            hc = count_occ(erase(load(cpath)), sn)
            hp = count_occ(load(ppath), sn)
            pairs.append((name, sn if hc else [], sn))
            if hc and hp:
                print(f"ok       snippet `{name}`  (copy x{hc}, port x{hp})")
            else:
                ok = False
                print(f"MISSING  snippet `{name}`  (copy x{hc}, port x{hp})")
            continue
        if kind == "prefix":
            # copy fn = port fn up to the end snippet, then `self.<name>_rest(..)`
            fname, endsn = name.split("|", 1)
            c = erase(find_item(load(cpath), "fn", fname, cpath))
            p = find_item(load(ppath), "fn", fname, ppath)
            rest = ["self", ".", fname + "_rest", "("]
            kc = count_occ(c, rest)
            ck = next((k for k in range(len(c)) if c[k : k + 4] == rest), len(c))
            sn = tokenize(endsn)
            pk = next((k for k in range(len(p)) if p[k : k + len(sn)] == sn), None)
            c, p = c[:ck], (p[:pk] if pk is not None else p)
            pairs.append((fname + " prefix", c, p))
            if kc == 1 and pk is not None and c == p:
                print(f"ok       prefix {fname}  ({len(p)} tokens, up to `{endsn}`)")
            else:
                ok = False
                k = next((k for k in range(min(len(c), len(p))) if c[k] != p[k]), min(len(c), len(p)))
                print(f"MISMATCH prefix {fname} at token {k} (rest calls {kc}, end found {pk is not None}):")
                print("   copy:", " ".join(c[max(0, k - 8) : k + 12]))
                print("   port:", " ".join(p[max(0, k - 8) : k + 12]))
            continue
        c = erase(find_item(load(cpath), kind, name, cpath))
        p = find_item(load(ppath), kind, name, ppath)
        pairs.append((name, c, p))
        if c == p:
            print(f"ok       {kind} {name}  ({copy_file} == cudd/src/cudd/{port_file})")
        else:
            ok = False
            k = next((k for k in range(min(len(c), len(p))) if c[k] != p[k]), min(len(c), len(p)))
            print(f"MISMATCH {kind} {name}  ({copy_file} vs cudd/src/cudd/{port_file}) at token {k}:")
            print("   copy:", " ".join(c[max(0, k - 8) : k + 12]))
            print("   port:", " ".join(p[max(0, k - 8) : k + 12]))
    print("all copies in sync" if ok else "COPIES OUT OF SYNC")
    if "--selftest" in sys.argv:
        ok = selftest(pairs) and ok
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
