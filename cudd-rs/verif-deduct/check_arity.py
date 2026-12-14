#!/usr/bin/env python3
"""CacheOp arity discipline (companion of src/cache_keys.rs).

cudd_cache_lookup1 compares only `f` and `h` (as C does), so a CacheOp used
with both 1- and 2-operand entries could return a 2-operand result for a
1-operand query. This script checks, over the whole port, that every
CacheOp variant is used with one arity only. It reads:
  * static call sites `cudd_cache_{lookup,insert}{1,2}[_zdd](CacheOp::X, ..)`;
  * other `CacheOp::X` mentions (ops passed through a variable). Their arity
    was reviewed by hand and is listed in REVIEWED. A new unreviewed mention
    fails the check.
"""
import collections, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "..", "cudd", "src")

# variable-op sites, reviewed: arity and where the op flows
REVIEWED = {
    "AddMMRecur": 2,          # mat_mult: cache_op passed to lookup2/insert2
    "CuddZddIsop": 2,         # zdd_isop: op var, lookup2/insert2
    "CuddZddDivide": 2,       # zdd_funcs: zdd_divide_step(op), lookup2_zdd/insert2
    "CuddZddDivideF": 2,
    "AddRoundOff": 1,         # add_neg: lookup1/insert1
    "BddClippingAnd": 2,      # clip: lookup2/insert2
    "CuddBddClippingAnd": 2,
    "AddLog": 1,              # add_apply: DdMaop::cache_op (monadic) -> lookup1/insert1
    **{k: 2 for k in [        # add_apply: DdAop::cache_op (binary) -> lookup2/insert2
        "AddPlus", "AddTimes", "AddThreshold", "AddSetNZ", "AddDivide", "AddMinus",
        "AddMinimum", "AddMaximum", "AddOneZeroMaximum", "AddDiff", "AddAgreement",
        "AddOr", "AddNand", "AddNor", "AddXor", "AddXnor"]},
}

CALL = re.compile(r"cudd_cache_(?:lookup|insert)([12])(?:_zdd)?\(\s*CacheOp::(\w+)")


def main():
    arity = collections.defaultdict(set)
    other = collections.defaultdict(set)
    for root, _, files in os.walk(SRC):
        for f in files:
            if not f.endswith(".rs"):
                continue
            p = os.path.join(root, f)
            s = open(p).read()
            spans = []
            for m in CALL.finditer(s):
                arity[m.group(2)].add(int(m.group(1)))
                spans.append(m.span(2))
            if p.endswith(os.path.join("cudd", "cache.rs")):
                continue
            for m in re.finditer(r"CacheOp::(\w+)", s):
                if not any(a <= m.start(1) < b for a, b in spans):
                    other[m.group(1)].add(os.path.relpath(p, SRC))
    for k, a in REVIEWED.items():
        arity[k].add(a)
    ok = True
    for k, v in sorted(arity.items()):
        if len(v) > 1:
            print(f"BOTH ARITIES: CacheOp::{k} {sorted(v)}")
            ok = False
    for k, ps in sorted(other.items()):
        if k not in REVIEWED:
            print(f"UNREVIEWED variable-op use: CacheOp::{k} in {sorted(ps)}")
            ok = False
    print(f"{len(arity)} CacheOp variants in use, {len(REVIEWED)} via variables (reviewed): "
          + ("each has one arity" if ok else "FAIL"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
