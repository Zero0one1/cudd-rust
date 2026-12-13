"""Output filter for run_diff.sh / run_cpp.sh.

1. The upstream filter: drop `0x<hex>` (as cplusplus/test_obj.test.in).
2. BLIF dumps name internal nodes by address (C: pointer / sizeof(DdNode),
   Rust: pseudo address), without `0x`. On `.names` lines, every token that
   is not a variable name (`x<digits>`) or an output name (one capital
   letter) is renamed by order of first appearance, so the comparison is
   structural.
3. With --sort-dot: the lines of each `digraph` block are sorted. Cudd_DumpDot
   lists nodes in the iteration order of an st table hashed by address, which
   differs between C and the Rust port (PROGRESS.md, Design issues); after
   (1) the remaining lines are compared as a multiset.
Usage: python3 -I normalize.py [--sort-dot] < in > out
"""
import re
import sys

sort_dot = '--sort-dot' in sys.argv[1:]
ids = {}
block = None
depth = 0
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
    if sort_dot and block is None and line.startswith('digraph'):
        block, depth = [], 0
    if block is not None:
        block.append(line)
        depth += line.count('{') - line.count('}')
        if depth <= 0 and '}' in line:
            sys.stdout.write(block[0])
            sys.stdout.writelines(sorted(block[1:]))
            block = None
        continue
    sys.stdout.write(line)
if block:
    sys.stdout.writelines(block)
