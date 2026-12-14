#!/usr/bin/env python3
"""Lines of code of CUDD 3.0.0 (C) and of cudd-rs (Rust), as given in the root README.

Counts code lines only (no blank or comment lines) with cloc (tested with cloc 1.98).
Run from the repository root:  python3 -I cudd-rs/api/loc.py

C: the .c/.h/.cc/.hh files at the top of each package directory of src_c/ (no build
system, docs or test data). Files named test* are the C test programs.
Rust: cudd-rs/cudd/src is the library (inline #[cfg(test)] modules included; the Kani
harnesses in verif_kani.rs are counted under tests and verification). The library areas
follow the C files, one Rust module per C file.
"""
import collections
import csv
import io
import os
import subprocess
import sys

ROOT = sys.argv[1] if len(sys.argv) > 1 else '.'
RS = os.path.join(ROOT, 'cudd-rs')

# Areas of the cudd package, by C file stem; the Rust module names are the snake_case stems.
AREAS = {
    'core': 'cudd.h cuddInt.h cuddAPI cuddInit cuddTable cuddCache cuddLCache cuddRef cuddCheck cuddBddIte cuddUtil',
    'bdd': 'cuddAndAbs cuddBddAbs cuddBddCorr cuddClip cuddCof cuddCompose cuddEssent cuddGenCof cuddLiteral '
           'cuddPriority cuddSat cuddSign cuddSolve',
    'add': 'cuddAddAbs cuddAddApply cuddAddFind cuddAddInv cuddAddIte cuddAddNeg cuddAddWalsh cuddBridge '
           'cuddHarwell cuddMatMult',
    'reorder': 'cuddAnneal cuddExact cuddGenetic cuddGroup cuddInteract cuddLevelQ cuddLinear cuddReorder '
               'cuddSymmetry cuddWindow',
    'approx': 'cuddApprox cuddDecomp cuddExport cuddRead cuddSplit cuddSubsetHB cuddSubsetSP',
    'support': 'cuddApa',
}
# Rust modules without a C file of the same name.
RS_EXTRA = {
    'core': 'mod refs api_zdd cudd_h cudd_int util_g1 util_add port_util raw_handle fault',
    'bdd': 'sat_g1',
    'support': 'apa_dd',
}


def snake(stem):
    stem = stem[4:] if stem.startswith('cudd') else stem
    out = ''
    for i, ch in enumerate(stem):
        if ch.isupper() and i > 0 and not stem[i - 1].isupper():
            out += '_'
        out += ch.lower()
    return out


def cloc(paths):
    """Return {path: (language, code lines)}."""
    out = subprocess.run(['cloc', '--quiet', '--by-file', '--csv', '--skip-uniqueness', '--list-file=-'],
                         input='\n'.join(paths), capture_output=True, text=True, check=True).stdout
    res = {}
    for row in csv.reader(io.StringIO(out)):
        if len(row) >= 5 and row[0] not in ('language', 'SUM'):
            res[os.path.normpath(row[1])] = (row[0], int(row[4]))
    return res


def walk(d, exts):
    r = []
    for dp, dns, fns in os.walk(d):
        dns[:] = [x for x in dns if x not in ('target', '.git')]
        r += [os.path.normpath(os.path.join(dp, f)) for f in fns if os.path.splitext(f)[1] in exts]
    return sorted(r)


def area_of(stem, rust):
    for a, names in AREAS.items():
        stems = [n.split('.')[0] for n in names.split()]
        if rust:
            stems = [snake(n) for n in stems] + RS_EXTRA.get(a, '').split()
        if stem in stems:
            return a
    if stem.startswith('zdd_' if rust else 'cuddZdd'):
        return 'zdd'
    return None

c = collections.Counter()
cfiles = walk(os.path.join(ROOT, 'src_c'), {'.c', '.h', '.cc', '.hh'})
for f, (_, n) in cloc(cfiles).items():
    pkg, base = os.path.relpath(f, os.path.join(ROOT, 'src_c')).split(os.sep)
    stem = os.path.splitext(base)[0]
    if base.startswith('test'):
        key = 'tests'
    elif pkg == 'cudd':
        key = area_of(stem, False)
        assert key, f
    elif pkg in ('st', 'mtr', 'epd', 'util'):
        key = 'support'
    else:
        key = {'cplusplus': 'obj'}.get(pkg, pkg)
    c[key] += n
    c['all'] += n

r = collections.Counter()
lib = os.path.normpath(os.path.join(RS, 'cudd', 'src'))
ported_tests = {os.path.normpath(os.path.join(RS, 'cudd', 'tests', x)) for x in
                ('obj_testobj.rs', 'obj_testmulti.rs', 'dddmp_testdddmp.rs', 'support_mtr.rs', 'support_st.rs')}
other_lang = collections.Counter()
for f, (lang, n) in cloc(walk(RS, {'.rs', '.c', '.h', '.cc', '.py', '.sh'})).items():
    rel = os.path.relpath(f, RS).split(os.sep)
    if lang != 'Rust':
        other_lang[lang] += n
        continue
    r['all'] += n
    if f.startswith(lib + os.sep):
        sub = os.path.relpath(f, lib).split(os.sep)
        stem = os.path.splitext(sub[-1])[0]
        if stem == 'verif_kani':
            key = 'verif'
        elif stem == 'lib':
            key = 'core'
        elif sub[0] == 'cudd':
            key = area_of(stem, True)
            assert key, f
        elif sub[0] in ('st', 'mtr', 'epd', 'util'):
            key = 'support'
        else:
            key = sub[0]  # obj, dddmp
    elif rel[:2] == ['capi', 'src']:
        key = 'capi'
    elif rel[:2] == ['nanotrav', 'src'] and rel[-1] != 'fuzz_blif.rs':
        key = 'nanotrav'
    elif rel[:2] == ['ctests', 'src'] or f in ported_tests:
        key = 'tests'
    elif rel[:2] == ['cudd', 'examples']:
        key = 'examples'
    elif rel[0] == 'bench':
        key = 'bench'
    else:
        key = 'verif'
    r[key] += n
    if f.startswith(lib + os.sep) and key != 'verif':
        r['library'] += n
c['library'] = sum(c[k] for k in ('core', 'bdd', 'add', 'zdd', 'reorder', 'approx', 'support', 'obj', 'dddmp'))

rows = [('core', 'Core: manager, unique table, caches, GC, ITE, API'), ('bdd', 'BDD operations'),
        ('add', 'ADD'), ('zdd', 'ZDD (with ZDD reordering)'), ('reorder', 'Reordering'),
        ('approx', 'Approximation, subsetting, decomposition, export'),
        ('support', 'Support libraries (st, mtr, epd, util, apa)'),
        ('obj', 'C++ wrapper cuddObj / object layer cudd::obj'), ('dddmp', 'dddmp'),
        ('library', 'Library total'), ('nanotrav', 'nanotrav'), ('tests', 'C test programs and their ports'),
        ('capi', 'C-ABI layer cudd-capi'), ('examples', 'Examples'), ('bench', 'Benchmarks'),
        ('verif', 'Tests and verification (Rust)'), ('all', 'All')]
print(f"{'':52s} {'C':>8s} {'Rust':>8s}")
for k, name in rows:
    print(f'{name:52s} {c.get(k, 0):8d} {r.get(k, 0):8d}')
print('non-Rust test and verification code under cudd-rs/:', dict(other_lang))
