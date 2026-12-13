#!/usr/bin/env python3
"""Deduplicate ASan/UBSan reports in the captured stdout/stderr files written by run-san.sh
(<dir>/<tag>.stderr; ASan log_path files <dir>/<tag>.<pid> are read too).

Usage: dedup-san.py [LOGDIR] [-v] [--only=TAGPREFIX,...] [--skip=TAGPREFIX,...]

A report is keyed by (sanitizer kind, first stack frame inside the C sources, normalised
message). For each key it prints: occurrences, the run tags (log file names without the pid)
that produced it, one full message and the top frames. -v prints all frames of one example.
"""
import os
import re
import sys
from collections import OrderedDict

LOGDIR = next((a for a in sys.argv[1:] if not a.startswith('-')),
              '/utils/trans_proj/.temp/scratch-san/logs2')
VERBOSE = '-v' in sys.argv
# --only=PREFIX[,PREFIX] / --skip=PREFIX[,PREFIX]: select log files by run tag prefix
ONLY = [p for a in sys.argv if a.startswith('--only=') for p in a[7:].split(',')]
SKIP = [p for a in sys.argv if a.startswith('--skip=') for p in a[7:].split(',')]
SRC_MARK = '/src_c/'

ASAN_HDR = re.compile(r'^==\d+==ERROR: AddressSanitizer: (\S+)(.*)$')
UBSAN_HDR = re.compile(r'^(\S+?):(\d+):(\d+): runtime error: (.*)$')
FRAME = re.compile(r'^\s+#(\d+) 0x[0-9a-f]+ in (\S+) (\S+)')
FRAME_NOLOC = re.compile(r'^\s+#(\d+) 0x[0-9a-f]+ (?:in (\S+) )?\((.*)\)')


def short(loc):
    i = loc.find(SRC_MARK)
    return loc[i + len(SRC_MARK):] if i >= 0 else loc


def norm(msg):
    msg = re.sub(r'0x[0-9a-f]+', 'ADDR', msg)
    return re.sub(r'-?\d+(\.\d+)?(e[+-]?\d+)?', 'N', msg)


def parse(path):
    reports, cur = [], None
    with open(path, errors='replace') as fh:
        for line in fh:
            line = line.rstrip('\n')
            m = ASAN_HDR.match(line)
            u = UBSAN_HDR.match(line)
            if m or u:
                if cur:
                    reports.append(cur)
                if m:
                    cur = {'san': 'asan', 'kind': m.group(1), 'msg': (m.group(1) + m.group(2)).strip(),
                           'loc': None, 'frames': [], 'stack': 0}
                else:
                    cur = {'san': 'ubsan', 'kind': 'ub', 'msg': u.group(4),
                           'loc': short(u.group(1)) + ':' + u.group(2), 'frames': [], 'stack': 0}
                continue
            if cur is None:
                continue
            f = FRAME.match(line) or FRAME_NOLOC.match(line)
            if f:
                if f.group(1) == '0' and cur['frames']:
                    cur['stack'] += 1   # second stack (allocation / free site)
                if cur['stack'] == 0:
                    cur['frames'].append((f.group(2) or '?', short(f.group(3))))
                elif cur['stack'] == 1:
                    cur.setdefault('alloc', []).append((f.group(2) or '?', short(f.group(3))))
            elif line.startswith('READ of size') or line.startswith('WRITE of size'):
                cur['access'] = line.split(' at ')[0]
            elif line.startswith('SUMMARY:'):
                pass
    if cur:
        reports.append(cur)
    return reports


def first_c_frame(frames):
    for fn, loc in frames:
        if loc.startswith(('cudd/', 'dddmp/', 'mtr/', 'st/', 'epd/', 'util/', 'cplusplus/', 'nanotrav/')):
            return fn, loc
    return frames[0] if frames else ('?', '?')


def main():
    groups = OrderedDict()
    files = sorted(f for f in os.listdir(LOGDIR) if re.search(r'\.(\d+|stderr)$', f)
                   and (not ONLY or f.startswith(tuple(ONLY))) and not f.startswith(tuple(SKIP) or ('\0',)))
    for f in files:
        tag = re.sub(r'\.(\d+|stderr)$', '', f)
        for r in parse(os.path.join(LOGDIR, f)):
            fn, loc = first_c_frame(r['frames'])
            if r['san'] == 'ubsan':
                loc = r['loc']
            key = (r['san'], r['kind'], re.sub(r':\d+$', '', loc) if r['san'] == 'asan' and r['kind'] == 'SEGV' else loc,
                   norm(r['msg']) if r['san'] == 'ubsan' else r.get('access', '').split(' of size')[0])
            g = groups.setdefault(key, {'n': 0, 'tags': OrderedDict(), 'ex': r, 'fn': fn})
            g['n'] += 1
            g['tags'][tag] = g['tags'].get(tag, 0) + 1
    print(f'{len(files)} log files, {sum(g["n"] for g in groups.values())} reports, {len(groups)} distinct\n')
    for i, (key, g) in enumerate(groups.items(), 1):
        san, kind, loc, _ = key
        r = g['ex']
        print(f'[{i}] {san} {kind} at {loc} in {g["fn"]}  x{g["n"]}')
        print(f'    msg: {r["msg"]}' + (f' ({r["access"]})' if r.get('access') else ''))
        frames = r['frames'] if VERBOSE else r['frames'][:6]
        for fn, l in frames:
            print(f'      {fn} {l}')
        if r.get('alloc'):
            print('    second stack (alloc/free site, or thread creation): ' + ' <- '.join(f'{fn} {l}' for fn, l in r['alloc'][1:4]))
        print('    runs: ' + ', '.join(f'{t}({c})' for t, c in g['tags'].items()))
        print()


if __name__ == '__main__':
    main()
