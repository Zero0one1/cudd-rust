"""Output filter for run_diff.sh.

1. The upstream filter: drop `0x<hex>` (as cplusplus/test_obj.test.in).
2. BLIF dumps name internal nodes by address (C: pointer / sizeof(DdNode),
   Rust: pseudo address), without `0x`. On `.names` lines, every token that
   is not a variable name (`x<digits>`) or an output name (one capital
   letter) is renamed by order of first appearance, so the comparison is
   structural.
Usage: python3 -I normalize.py < in > out
"""
import re
import sys

ids = {}
for line in sys.stdin:
    line = re.sub(r'0x[0-9a-f]+', '', line)
    if line.startswith('.names'):
        toks = line.split()
        out = [toks[0]]
        for t in toks[1:]:
            if re.fullmatch(r'x\d+|[A-Z]', t):
                out.append(t)
            else:
                out.append('n%d' % ids.setdefault(t, len(ids)))
        line = ' '.join(out) + '\n'
    sys.stdout.write(line)
