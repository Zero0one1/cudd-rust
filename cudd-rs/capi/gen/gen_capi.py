#!/usr/bin/env python3
"""Generates capi/src/generated.rs: `extern "C"` wrappers for the cudd.h API.

Inputs
  * api/api_map.csv: the `signature` column of every public cudd.h function;
  * the `cudd` crate sources: the Rust function carrying
    `#[doc(alias = "Cudd_X")]` (parsed from its source text).

A wrapper is generated when every C parameter lines up, in order, with a
Rust parameter through one of the conversion rules in `conv_param` (the
C `DdManager *` maps to the `self` receiver), and the return type through
`conv_ret`. Array lengths come from `LEN` (or the C parameter `n`/`N`).
Functions that need anything else are written by hand in `manual.rs` (and
listed in `MANUAL`) or are reported as skipped.

Usage (from cudd-rs/):
    python3 -I capi/gen/gen_capi.py            # writes capi/src/generated.rs
                                               # and capi/gen/coverage.txt
"""
import csv
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '..', '..'))   # cudd-rs
API_MAP = os.path.join(ROOT, 'api', 'api_map.csv')
SRC = os.path.join(ROOT, 'cudd', 'src')
OUT = os.path.join(HERE, '..', 'src', 'generated.rs')
COV = os.path.join(HERE, 'coverage.txt')
MANUAL_RS = os.path.join(HERE, '..', 'src', 'manual.rs')

# Array lengths: function -> {C parameter: Rust expression}. `SIZE` is the
# number of BDD variables, `SIZEZ` the number of ZDD variables.
LEN = {
    'Cudd_addPermute': {'permut': 'SIZE'},
    'Cudd_bddPermute': {'permut': 'SIZE'},
    'Cudd_addVectorCompose': {'vector': 'SIZE'},
    'Cudd_addNonSimCompose': {'vector': 'SIZE'},
    'Cudd_bddVectorCompose': {'vector': 'SIZE'},
    'Cudd_addGeneralVectorCompose': {'vectorOn': 'SIZE', 'vectorOff': 'SIZE'},
    'Cudd_bddCorrelationWeights': {'prob': 'SIZE'},
    'Cudd_MinHammingDist': {'minterm': 'SIZE'},
    'Cudd_ShuffleHeap': {'permutation': 'SIZE'},
    'Cudd_zddShuffleHeap': {'permutation': 'SIZEZ'},
    'Cudd_Eval': {'inputs': 'SIZE'},
    'Cudd_CubeArrayToBdd': {'array': 'SIZE'},
    'Cudd_BddToCubeArray': {'array': 'SIZE'},
    'Cudd_ShortestLength': {'weight': 'SIZE'},
    'Cudd_zddCoverPathToString': {'path': 'SIZEZ'},
    'Cudd_SubsetWithMaskVars': {'vars': 'nvars', 'maskVars': 'mvars'},
    'Cudd_addMatrixMultiply': {'z': 'nz'},
    'Cudd_addTimesPlus': {'z': 'nz'},
    'Cudd_addTriangle': {'z': 'nz'},
    'Cudd_addHamming': {'xVars': 'nVars', 'yVars': 'nVars'},
    'Cudd_SplitSet': {'xVars': 'n'},
    'Cudd_bddPickOneMinterm': {'vars': 'n'},
    # dump functions: C reads only the input names of the variables of the
    # reachable nodes, USED:<roots>:<n> (see ffi::used_indices)
    'Cudd_DumpBlif': {'f': 'n', 'inames': 'USED:f_v:SIZE', 'onames': 'n'},
    'Cudd_DumpBlifBody': {'f': 'n', 'inames': 'USED:f_v:SIZE', 'onames': 'n'},
    'Cudd_DumpDot': {'f': 'n', 'inames': 'USED:f_v:SIZE', 'onames': 'n'},
    'Cudd_DumpDaVinci': {'f': 'n', 'inames': 'USED:f_v:SIZE', 'onames': 'n'},
    'Cudd_DumpDDcal': {'f': 'n', 'inames': 'USED:f_v:SIZE', 'onames': 'n'},
    'Cudd_DumpFactoredForm': {'f': 'n', 'inames': 'USED:f_v:SIZE', 'onames': 'n'},
    'Cudd_zddDumpDot': {'f': 'n', 'inames': 'USED:f_v:SIZEZ', 'onames': 'n'},
    'Cudd_FactoredFormString': {'inames': 'USED:[node_in(f)]:SIZE'},
}

# Hand-written in manual.rs (out-parameters, callbacks, generators, ...).
# Filled by scanning manual.rs for `fn Cudd_...`.

NUM_C = {'int': 'c_int', 'unsigned int': 'c_uint', 'unsigned': 'c_uint', 'long': 'c_long',
         'unsigned long': 'c_ulong', 'size_t': 'usize', 'double': 'f64',
         'CUDD_VALUE_TYPE': 'f64', 'int32_t': 'i32', 'DdApaDigit': 'u32'}
NUM_R = {'i32', 'u32', 'i64', 'u64', 'usize', 'f64', 'CuddValueType', 'DdApaDigit', 'bool'}
ENUM_C = {'Cudd_ReorderingType': 'reord', 'Cudd_AggregationType': 'aggr',
          'Cudd_HookType': 'hookty', 'Cudd_LazyGroupType': 'lazyty',
          'Cudd_VariableType': 'varty', 'Cudd_ErrorType': None}
ENUM_R = {'CuddReorderingType': 'Cudd_ReorderingType', 'CuddAggregationType': 'Cudd_AggregationType',
          'CuddHookType': 'Cudd_HookType', 'CuddLazyGroupType': 'Cudd_LazyGroupType',
          'CuddVariableType': 'Cudd_VariableType', 'CuddErrorType': 'Cudd_ErrorType'}
PRIM = {'CuddValueType': 'f64', 'DdApaDigit': 'u32'}
ALIAS_RE = re.compile(r'#\[doc\(alias\s*=\s*"([A-Za-z_0-9]+)"\)\]')


class Skip(Exception):
    pass


def rust_sigs():
    """C alias -> list of (file, signature text) of the aliased Rust fns."""
    out = {}
    for dp, _dn, fns in os.walk(SRC):
        for f in sorted(fns):
            if not f.endswith('.rs'):
                continue
            p = os.path.join(dp, f)
            text = open(p).read()
            for m in ALIAS_RE.finditer(text):
                rest = text[m.end():]
                fm = re.search(r'\bfn\s+(\w+)', rest)
                if not fm:
                    continue
                between = rest[:fm.start()]
                if re.search(r'\b(struct|enum|type|const|mod|impl|trait)\b', between):
                    continue
                if not re.search(r'\bpub\s+fn\s*$', between + 'fn'):
                    continue
                i = j = fm.start()
                depth = 0
                while j < len(rest):
                    c = rest[j]
                    if c == '-' and rest[j + 1:j + 2] == '>':
                        j += 2
                        continue
                    if c in '(<[':
                        depth += 1
                    elif c in ')>]':
                        depth -= 1
                    elif c in '{;' and depth <= 0:
                        break
                    j += 1
                sig = ' '.join(rest[i:j].split())
                line_start = text.rfind('\n', 0, m.end() + fm.start()) + 1
                indented = text[line_start] == ' '
                out.setdefault(m.group(1), []).append((os.path.relpath(p, SRC), sig, indented))
    return out


def split_top(s):
    parts, depth, cur = [], 0, ''
    i = 0
    while i < len(s):
        ch = s[i]
        if ch == '-' and s[i + 1:i + 2] == '>':
            cur += '->'
            i += 2
            continue
        if ch in '(<[':
            depth += 1
        elif ch in ')>]':
            depth -= 1
        if ch == ',' and depth == 0:
            parts.append(cur.strip())
            cur = ''
        else:
            cur += ch
        i += 1
    if cur.strip():
        parts.append(cur.strip())
    return parts


def parse_rust(sig):
    m = re.match(r'fn\s+(\w+)\s*(<[^(]*>)?\s*\(', sig)
    if not m:
        raise Skip('unparsed rust sig')
    name = m.group(1)
    if m.group(2):
        raise Skip('generic rust fn')
    # matching paren
    i = m.end() - 1
    depth = 0
    for j in range(i, len(sig)):
        if sig[j] == '(':
            depth += 1
        elif sig[j] == ')':
            depth -= 1
            if depth == 0:
                break
    params = split_top(sig[i + 1:j])
    rest = sig[j + 1:].strip()
    ret = rest[2:].strip() if rest.startswith('->') else '()'
    recv = None
    ps = []
    for p in params:
        if p in ('&mut self', '&self', 'self', 'mut self'):
            recv = p
            continue
        pn, pt = p.split(':', 1)
        pn = pn.strip()
        if pn.startswith('mut '):
            pn = pn[4:].strip()
        ps.append((pn, pt.strip()))
    return name, recv, ps, ret


def parse_c(sig):
    m = re.match(r'(.*?)\b(Cudd_\w+)\s*\((.*)\)\s*$', sig, re.S)
    ret = ' '.join(m.group(1).split())
    params = []
    for p in m.group(3).split(','):
        p = ' '.join(p.split())
        if p in ('', 'void'):
            continue
        pm = re.match(r'(.*?)(\w+)$', p)
        params.append((pm.group(1).strip(), pm.group(2)))
    return ret, params


def ctype_to_ffi(t):
    """C parameter type -> Rust FFI type."""
    t = ' '.join(t.split())
    if t in ('DdManager *', 'const DdManager *'):
        return '*mut DdManagerC'
    if t == 'DdNode *':
        return '*mut DdNodeC'
    if t == 'DdNode **':
        return '*mut *mut DdNodeC'
    if t == 'DdNode ***':
        return '*mut *mut *mut DdNodeC'
    if t in NUM_C:
        return NUM_C[t]
    if t in ENUM_C:
        return 'c_int'
    if t == 'FILE *':
        return '*mut FILE'
    if t == 'int *':
        return '*mut c_int'
    if t == 'unsigned int *':
        return '*mut c_uint'
    if t == 'double *' or t == 'CUDD_VALUE_TYPE *':
        return '*mut f64'
    if t == 'const char *const *':
        return '*const *const c_char'
    if t in ('const char *', 'char *'):
        return '*const c_char' if t.startswith('const') else '*mut c_char'
    if t == 'void *':
        return '*mut c_void'
    raise Skip('C type ' + t)


def len_expr(cname, pname, cparams):
    spec = LEN.get(cname, {}).get(pname)
    if spec is None:
        names = [n for _t, n in cparams]
        for cand in ('n', 'N', 'nz', 'nVars', 'nvars'):
            if cand in names:
                spec = cand
                break
    if spec is None:
        raise Skip('no length for ' + pname)
    if spec == 'SIZE':
        return 'dd.read_size()'
    if spec == 'SIZEZ':
        return 'dd.read_zdd_size()'
    return '%s as i32' % spec


def conv_param(cname, ct, cn, rt, cparams, pre, post):
    """Rust argument expression for C param `cn: ct` given Rust type `rt`."""
    ct = ' '.join(ct.split())
    if ct == 'DdNode *' and rt == 'DdNode':
        return 'node_in(%s)' % cn
    if ct == 'DdNode *' and rt == 'Option<DdNode>':
        return 'node_opt_in(%s)' % cn
    if ct in NUM_C and rt in NUM_R:
        if rt == 'bool':
            return '(%s != 0)' % cn
        return '%s as %s' % (cn, PRIM.get(rt, rt))
    if ct in ENUM_C and ENUM_C[ct] and ENUM_R.get(rt) == ct:
        return '%s(%s)' % (ENUM_C[ct], cn)
    if ct == 'FILE *' and rt == '&mut dyn Write':
        return '&mut CFile(%s)' % cn
    if ct == 'FILE *' and rt == 'Option<&mut dyn Write>':
        pre.append('let mut %s_w = CFile(%s);' % (cn, cn))
        return 'if %s.is_null() { None } else { Some(&mut %s_w as &mut dyn Write) }' % (cn, cn)
    if ct in ('DdManager *', 'const DdManager *') and rt in ('&mut DdManager', '&DdManager'):
        return 'unsafe { mgr(%s) }.0' % cn
    if ct == 'DdNode **' and rt == '&[DdNode]':
        pre.append('let %s_v = unsafe { nodes_in(%s, %s) };' % (cn, cn, len_expr(cname, cn, cparams)))
        return '&%s_v' % cn
    if ct == 'DdNode **' and rt == 'Option<&[DdNode]>':
        pre.append('let %s_v = unsafe { opt_nodes_in(%s, %s) };' % (cn, cn, len_expr(cname, cn, cparams)))
        return '%s_v.as_deref()' % cn
    if ct == 'DdNode **' and rt == '&mut DdNode':
        pre.append('let mut %s_v = node_in(unsafe { get(%s) });' % (cn, cn))
        post.append('unsafe { put(%s, node_out(slot_, %s_v)) };' % (cn, cn))
        return '&mut %s_v' % cn
    if ct == 'int *' and rt == '&[i32]':
        return 'unsafe { arr_in(%s, %s) }' % (cn, len_expr(cname, cn, cparams))
    if ct == 'int *' and rt == 'Option<&[i32]>':
        return 'unsafe { opt_arr_in(%s, %s) }' % (cn, len_expr(cname, cn, cparams))
    if ct == 'int *' and rt == '&mut [i32]':
        return 'unsafe { arr_out(%s, %s) }' % (cn, len_expr(cname, cn, cparams))
    if ct == 'double *' and rt == '&[f64]':
        return 'unsafe { arr_in(%s, %s) }' % (cn, len_expr(cname, cn, cparams))
    if ct == 'const char *const *' and rt == 'Option<&[&str]>' and \
            LEN.get(cname, {}).get(cn, '').startswith('USED:'):
        _u, roots, size = LEN[cname][cn].split(':')
        n = 'dd.read_size()' if size == 'SIZE' else 'dd.read_zdd_size()'
        pre.append('let %s_s = unsafe { names_in_used(%s, &used_indices(dd, &%s, %s)) };' % (cn, cn, roots, n))
        pre.append('let %s_r = strs(&%s_s);' % (cn, cn))
        return '%s_r.as_deref()' % cn
    if ct == 'const char *const *' and rt == 'Option<&[&str]>':
        pre.append('let %s_s = unsafe { names_in(%s, %s) };' % (cn, cn, len_expr(cname, cn, cparams)))
        pre.append('let %s_r = strs(&%s_s);' % (cn, cn))
        return '%s_r.as_deref()' % cn
    if ct in ('char *', 'const char *') and rt == 'Option<&str>':
        pre.append('let %s_s = unsafe { opt_cstr(%s) };' % (cn, cn))
        return '%s_s.as_deref()' % cn
    if ct in ('char *', 'const char *') and rt == '&str':
        pre.append('let %s_s = unsafe { cstr(%s) };' % (cn, cn))
        return '&%s_s' % cn
    if ct == 'void *' and rt == 'usize':
        return '%s as usize' % cn
    raise Skip('param %s %s -> %s' % (ct, cn, rt))


def conv_ret(ct, rt):
    """(FFI return type, wrapper of the Rust call expression `{}`)."""
    ct = ' '.join(ct.split())
    if ct == 'DdNode *' and rt == 'Option<DdNode>':
        return '*mut DdNodeC', 'node_opt_out(slot_, {})'
    if ct == 'DdNode *' and rt == 'DdNode':
        return '*mut DdNodeC', 'node_out(slot_, {})'
    if ct == 'void' and rt == '()':
        return None, '{};'
    if ct in NUM_C and rt in NUM_R:
        return NUM_C[ct], '{} as %s' % NUM_C[ct]
    if ct in ENUM_C and ENUM_R.get(rt) == ct:
        return 'c_int', '{} as c_int'
    if ct == 'int *' and rt == 'Vec<i32>':
        return '*mut c_int', 'malloc_copy(&{})'
    if ct == 'DdNode **' and rt == 'Option<Vec<DdNode>>':
        return '*mut *mut DdNodeC', 'match {} { Some(v) => malloc_nodes(slot_, &v), None => std::ptr::null_mut() }'
    if ct == 'char *' and rt == 'Option<String>':
        return '*mut c_char', 'match {} { Some(s) => malloc_str(&s), None => std::ptr::null_mut() }'
    raise Skip('return %s -> %s' % (ct, rt))


def gen_one(cname, csig, rfile, rsig, indented):
    cret, cparams = parse_c(csig)
    rname, recv, rparams, rret = parse_rust(rsig)
    pre, post, args = [], [], []
    cps = list(cparams)
    head = ''
    node_mgr = None
    if recv is not None:
        if cps and ' '.join(cps[0][0].split()) in ('DdManager *', 'const DdManager *'):
            mname = cps[0][1]
            cps = cps[1:]
        elif cps and cps[0][0] == 'DdNode *':
            # cudd.h function without a manager: the node pointer knows it.
            mname = None
            node_mgr = cps[0][1]
        else:
            raise Skip('receiver is not the manager')
        head = 'dd.'
    else:
        mname = None
    if len(cps) != len(rparams):
        raise Skip('arity C %d vs Rust %d' % (len(cps), len(rparams)))
    for (ct, cn), (_rn, rt) in zip(cps, rparams):
        args.append(conv_param(cname, ct, cn, rt, cparams, pre, post))
    ffi_ret, wrap = conv_ret(cret, rret)
    if recv in ('self', 'mut self'):
        raise Skip('consumes the manager')
    if recv is None and indented:
        call = 'cudd::DdManager::%s(%s)' % (rname, ', '.join(args))
    elif recv is None:
        mod = rfile[:-3].replace('/', '::')
        if mod.endswith('::mod'):
            mod = mod[:-5]
        call = 'cudd::%s::%s(%s)' % (mod, rname, ', '.join(args))
    else:
        call = '%s%s(%s)' % (head, rname, ', '.join(args))
    plist = ', '.join('%s: %s' % (cn, ctype_to_ffi(ct)) for ct, cn in cparams)
    body = []
    uses_s = 'slot_' in (' '.join(post) + wrap)
    if mname is not None:
        body.append('let (dd, %s) = unsafe { mgr(%s) };' % ('slot_' if uses_s else '_', mname))
    elif node_mgr is not None:
        body.append('let (dd, %s) = unsafe { mgr_of_node(%s) };' % ('slot_' if uses_s else '_', node_mgr))
    body += pre
    if post:
        if ffi_ret is None:
            body.append(wrap.replace("{}", call, 1))
            body += post
        else:
            body.append('let r = %s;' % wrap.replace("{}", call, 1))
            body += post
            body.append('r')
    else:
        body.append(wrap.replace("{}", call, 1))
    rt = (' -> ' + ffi_ret) if ffi_ret else ''
    lines = ['/// `%s` (cudd.h).' % csig.replace('`', ''),
             '#[no_mangle]',
             'pub unsafe extern "C" fn %s(%s)%s {' % (cname, plist, rt)]
    lines += ['    ' + b for b in body]
    lines.append('}')
    return '\n'.join(lines)


def main():
    rows = [r for r in csv.DictReader(open(API_MAP))
            if r['header'] == 'cudd.h' and r['kind'] == 'public']
    rs = rust_sigs()
    mtext = open(MANUAL_RS).read() if os.path.exists(MANUAL_RS) else ''
    # `fn Cudd_X(` and `decomp!(Cudd_X, ..)`: real wrappers; the
    # `unsupported_fns! { .. }` block: stubs that abort.
    stubs_block = mtext.rsplit('unsupported_fns! {', 1)[1] if 'unsupported_fns! {' in mtext else ''
    stubs = set(re.findall(r'^\s*(Cudd_\w+)\s*\(', stubs_block, re.M))
    manual = set(re.findall(r'\bfn\s+(Cudd_\w+)\s*\(', mtext)) | \
        set(re.findall(r'^\w+!\((Cudd_\w+)\s*,', mtext, re.M))
    out, cov = [], []
    ok = 0
    for r in rows:
        cname = r['c_name']
        if cname in stubs:
            cov.append('stub       %s: exported, aborts when called' % cname)
            continue
        if cname in manual:
            cov.append('manual     %s' % cname)
            continue
        cands = [c for c in rs.get(cname, []) if c[0].startswith('cudd' + os.sep)]
        if not cands:
            cov.append('skip       %s: no Rust function' % cname)
            continue
        if len(cands) > 1:
            cov.append('skip       %s: %d Rust functions carry the alias' % (cname, len(cands)))
            continue
        try:
            out.append(gen_one(cname, r['signature'], cands[0][0], cands[0][1], cands[0][2]))
            cov.append('generated  %s' % cname)
            ok += 1
        except Skip as e:
            cov.append('skip       %s: %s' % (cname, e))
    hdr = ('//! GENERATED by capi/gen/gen_capi.py from api/api_map.csv and the `cudd`\n'
           '//! sources. Do not edit; change the generator or write the function in\n'
           '//! manual.rs (the generator then leaves it out).\n'
           '#![allow(non_snake_case, clippy::missing_safety_doc)]\n\n'
           'use crate::ffi::*;\n'
           '#[allow(unused_imports)]\n'
           'use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};\n'
           '#[allow(unused_imports)]\n'
           'use std::io::Write;\n\n')
    open(OUT, 'w').write(hdr + '\n\n'.join(out) + '\n')
    nman = sum(1 for c in cov if c.startswith('manual'))
    nstub = sum(1 for c in cov if c.startswith('stub'))
    summary = ('cudd.h public functions: %d; generated %d, manual %d, stub (aborts) %d, '
               'not exported %d\n' % (len(rows), ok, nman, nstub, len(rows) - ok - nman - nstub))
    open(COV, 'w').write(summary + '\n'.join(cov) + '\n')
    sys.stdout.write(summary)


if __name__ == '__main__':
    main()
