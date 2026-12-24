"""Does the compiler reject code outside the core that writes the tables?  Usage: wall_probe.py WORKDIR
Copies the crate to WORKDIR, adds one function per probe to a file outside `cudd/src/cudd/kernel`, and runs `cargo check`."""
import os, shutil, subprocess, sys
SRC = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')); W = os.path.abspath(sys.argv[1])
P = [  # (body of a method of DdManager, error that must come)
    ('let _ = self.keys;', None),  # reading is allowed: the control
    ('self.keys += 1;', 'E0594'),
    ('self.nodes[1].t = DdNode::NULL;', 'E0596'),
    ('self.nodes[1].ref_ -= 1;', 'E0596'),
    ('self.perm.swap(0, 1);', 'E0596'),
    ('self.subtables[0].nodelist[0] = DdNode::NULL;', 'E0596'),
    ('self.cache.clear();', 'E0596'),
    ('self.tables.keys += 1;', 'E0616'),
    ('let t = &mut self.tables; t.keys = 0;', 'E0616'),
    ('let Self { tables, .. } = self; tables.keys = 0;', 'E0451'),
    ('self.node_mut(DdNode::NULL).index = 3;', 'E0624'),
    ('<DdManager as std::ops::DerefMut>::deref_mut(self).keys = 0;', 'E0277'),
]
d = f'{W}/wall'
if not os.path.isdir(d):
    shutil.copytree(SRC, d, ignore=shutil.ignore_patterns('target', 'upstream_reports', 'journal', 'data', '.git'))
shutil.copytree(f'{SRC}/cudd/src', f'{d}/cudd/src', dirs_exist_ok=True)
f = f'{d}/cudd/src/cudd/solve.rs'; s = open(f'{SRC}/cudd/src/cudd/solve.rs').read(); bad = 0
for body, want in P:
    open(f, 'w').write(s + f'\nimpl DdManager {{\n    pub(crate) fn wall_probe(&mut self) {{\n        {body}\n    }}\n}}\n')
    o = subprocess.run(['cargo', 'check', '-q', '-p', 'cudd-rs'], cwd=d, capture_output=True, text=True).stderr
    got = [l for l in o.split('\n') if l.startswith('error[')]
    ok = not got and 'error' not in o if want is None else any(want in g for g in got)
    bad += not ok
    print('ok ' if ok else 'BAD', f'{body:60}', got[0] if got else 'accepted')
sys.exit(bad)
