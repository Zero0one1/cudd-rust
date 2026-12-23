#!/usr/bin/env python3
"""One mutant for every `if self.reordered != 1` in the C-style layer: the
operation doesn't retry after a reordering. Same record format as mutgen2.py.

  python3 -I mutgen_retry.py CUDD_RS_DIR OUT.json
"""
import glob
import json
import os
import re
import sys

root, out = sys.argv[1:3]
muts = []
for path in sorted(glob.glob(os.path.join(root, "cudd/src/cudd/*.rs"))):
    text = open(path).read()
    for m in re.finditer(r"if (self\.reordered != 1) \{\n\s*break", text):
        fn = re.findall(r"fn (\w+)", text[:m.start()])[-1]
        name = os.path.basename(path)[:-3]
        muts.append({"id": "R%03d" % len(muts), "op": "drop_reordered_retry", "file": os.path.relpath(path, root),
                     "group": name, "fn": fn, "desc": "no retry after reordering in " + fn,
                     "start": m.start(1), "end": m.end(1), "repl": "true",
                     "line": text.count("\n", 0, m.start(1)) + 1})
json.dump({"mutants": muts}, open(out, "w"), indent=1)
print(len(muts), "mutants")
