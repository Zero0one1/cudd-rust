#!/usr/bin/env python3
"""Rewrites nanotrav's accesses to CUDD internals into cudd.h calls.

Usage: patch_nt.py <src_c/nanotrav> <outdir>

nanotrav includes cuddInt.h and touches DdNode and DdManager fields. With the
drop-in library those types are opaque, so an unpatched build corrupts memory.
The patched sources include only public headers: an access this script misses is
a compile error. Both the C and the Rust binary are built from them.
"""
import pathlib
import re
import sys

NODE = r"((?:\w+(?:\[\w+\])?->)*\w+(?:\[\w+\])?)"
SETTERS = {
    "siftMaxVar": "Cudd_SetSiftMaxVar",
    "siftMaxSwap": "Cudd_SetSiftMaxSwap",
    "nextDyn": "Cudd_SetNextReordering",
    "maxGrowth": "Cudd_SetMaxGrowth",
    "recomb": "Cudd_SetRecomb",
    "arcviolation": "Cudd_SetArcviolation",
    "symmviolation": "Cudd_SetSymmviolation",
    "populationSize": "Cudd_SetPopulationSize",
    "numberXovers": "Cudd_SetNumberXovers",
}
# The constants and the macro are those of cuddInt.h.
PUBLIC = """#include "util.h"
#include "st.h"
#include "epd.h"
#include "mtr.h"
#include "cudd.h"
#define DD_DEFAULT_RECOMB 0
#define DD_FIRST_REORDER 4004
#define ddMax(x,y) (((y) > (x)) ? (y) : (x))"""


def patch(text):
    out, changed = [], 0
    for line in text.split("\n"):
        new = line
        if new.strip() == '#include "cuddInt.h"':
            new = PUBLIC
        new = re.sub(r"\bdd->countDead = \(option->countDead == FALSE\) \? ~0 : 0;",
                     "if (option->countDead == FALSE) Cudd_TurnOffCountDead(dd); else Cudd_TurnOnCountDead(dd);", new)
        m = re.match(r"^(\s*)dd->(\w+) = (.*);\s*$", new)
        if m and m.group(2) in SETTERS:
            new = f"{m.group(1)}{SETTERS[m.group(2)]}(dd, {m.group(3)});"
        new = re.sub(NODE + r"->index\b", r"Cudd_NodeReadIndex(\1)", new)
        new = re.sub(r"\bcuddT\(", "Cudd_T(", new)
        new = re.sub(r"\bcuddE\(", "Cudd_E(", new)
        new = re.sub(r"\bcuddRef\(", "Cudd_Ref(", new)
        new = re.sub(r"\bDD_ONE\(", "Cudd_ReadOne(", new)
        new = re.sub(r"\bDD_ZERO\(", "Cudd_ReadZero(", new)
        new = new.replace("dd->tree == NULL", "Cudd_ReadTree(dd) == NULL")
        new = new.replace("dd->sizeZ", "Cudd_ReadZddSize(dd)")
        new = re.sub(r"\bdd->size\b", "Cudd_ReadSize(dd)", new)
        changed += new != line
        out.append(new)
    return "\n".join(out), changed


def main():
    src, dst = map(pathlib.Path, sys.argv[1:3])
    total = 0
    for f in sorted(src.glob("*.[ch]")):
        text, n = patch(f.read_text(encoding="latin-1"))
        (dst / f.name).write_text(text, encoding="latin-1")
        total += n
    print(f"patched {total} lines")


main()
