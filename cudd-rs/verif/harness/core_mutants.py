"""Break the BDD core on purpose, one line at a time, and see whether the specification test core_spec.rs notices.
Usage: core_mutants.py WORKDIR [NUMBER...]   (changes only copies in WORKDIR, about 300 MB each; 17 in parallel)"""
import os,shutil,subprocess,sys
from concurrent.futures import ThreadPoolExecutor
SRC=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..')); W=os.path.abspath(sys.argv[1])
T='cudd/src/cudd/table.rs'; R='cudd/src/cudd/refs.rs'; C='cudd/src/cudd/cache.rs'; I='cudd/src/cudd/bdd_ite.rs'; O='cudd/src/cudd/reorder.rs'; A='cudd/src/cudd/bdd_abs.rs'
# name, file, anchor (function start), old, new (first occurrence after the anchor)
M=[
('uniq: no reclaim of a dead hit',T,'pub fn cudd_unique_inter(','self.cudd_reclaim(looking);',''),
('uniq: T not referenced',T,'pub fn cudd_unique_inter(','self.cudd_ref(t);',''),
('uniq: insertion point not searched again after room',T,'/* Update pointer to insertion point.','previous = self.find_insertion_point(level, pos, t, e).0;',''),
('uniq: insertion point not searched again after GC',T,'if gc_number != self.garbage_collections {','previous = self.find_insertion_point(level, pos, t, e).0;',''),
('uniq: chain search stops early',T,'fn find_insertion_point(','e < nodes[looking.idx()].e','false'),
('gc: cache entry with dead g kept',T,'pub(crate) fn cudd_garbage_collect(','|| gr == 0','|| false && gr == 0'),
('gc: cache entry with dead h kept',T,'pub(crate) fn cudd_garbage_collect(','((c.f & 0x2) != 0','(false && (c.f & 0x2) != 0'),
('gc: cache entry with dead result kept',T,'pub(crate) fn cudd_garbage_collect(','(c.data != DD_NON_CONSTANT','(false && c.data != DD_NON_CONSTANT'),
('gc: death row not emptied',T,'pub(crate) fn cudd_garbage_collect(','self.cudd_clear_death_row();',''),
('gc: keys not updated',T,'pub(crate) fn cudd_garbage_collect(','self.tables.subtables[i].keys -= deleted as u32;',''),
('ref: reclaim forgets E',R,'pub(crate) fn cudd_reclaim(','stack[sp] = nd.e.regular();\n                        sp += 1;',''),
('ref: deref forgets E',R,'fn iter_deref_bdd_dies(','stack[sp] = nd.e.regular();\n                sp += 1;',''),
('ref: dead of the level not counted',R,'fn recursive_deref_dies(','subtables[ord].dead += 1;',''),
('cache: lookup ignores g',C,'pub(crate) fn cudd_cache_lookup2(','&& en.g == uptr(g.ptr())',''),
('cache: lookup3 ignores h',C,'pub(crate) fn cudd_cache_lookup(','&& en.h == uh',''),
('cache: no reclaim on a hit',C,'pub(crate) fn cudd_cache_lookup2(','self.cudd_reclaim(data);',''),
('and: complement not moved to the result',I,'pub(crate) fn cudd_bdd_and_recur(','Some(r) => r.not(),','Some(r) => r,'),
('and: E not complemented with T',I,'pub(crate) fn cudd_bdd_and_recur(','t.not(), e.not()','t.not(), e'),
('and: t leaked on failure of e',I,'pub(crate) fn cudd_bdd_and_recur(','self.iter_deref_bdd(t);\n                return None;','return None;'),
('and: t not protected',I,'pub(crate) fn cudd_bdd_and_recur(','self.cudd_ref(t);\n\n','self.cudd_ref(t); self.cudd_deref(t);\n\n'),
('ite: wrong terminal case',I,'pub(crate) fn cudd_bdd_ite_recur(','if g == h {','if g == h || g == h.not() {'),
('ite: cofactor of h by the wrong level',I,'pub(crate) fn cudd_bdd_ite_recur(','if toph == v {','if false && toph == v {'),
('xor: result complement lost',I,'pub(crate) fn cudd_bdd_xor_recur(','Some(r) => r.not(),','Some(r) => r,'),
('swap: f0 count not lowered',O,'/* Decrease ref count of f0. */','self.cudd_deref(f0);',''),
('swap: T child not looked up',O,'/* Check xlist for triple (xindex,f11,f01). */','if found {','if false && found {'),
('swap: E child keeps its complement mark',O,'/* Do the same for f0,','if newcomplement {\n                        newf0 = newf0.not();','if false && newcomplement {\n                        newf0 = newf0.not();'),
('swap: order not recorded',O,'pub(crate) fn cudd_swap_in_place(','self.tables.invperm[yu] = xindex;',''),
('swap: moved node not re-indexed',O,'let nodes = &mut self.tables.nodes[..];','fm.index = yidx;',''),
('swap: complement of f0 ignored',O,'/* Find f1, f0, f11, f10, f01, f00. */','f00 = f00.not();',''),
('reorder: cache not emptied',O,'fn dd_reorder_preprocess(','self.cudd_cache_flush();',''),
('exist: OR replaced by AND',A,'fn cudd_bdd_exist_abstract_recur(','(res1.not(), res2.not())','(res1, res2.not())'),
('ite: complement of the canonical form lost',I,'pub(crate) fn cudd_bdd_ite_recur(','Some(r.not_cond(comple))\n    }','Some(r)\n    }'),
('rehash: shift not changed',T,'pub(crate) fn cudd_rehash(','st.shift = shift;','st.shift = oldshift;'),
('ite: inserted under swapped operands',I,'pub(crate) fn cudd_bdd_ite_recur(','cudd_cache_insert(DD_BDD_ITE_TAG, f, g, h, r)','cudd_cache_insert(DD_BDD_ITE_TAG, g, f, h, r)'),
]
os.makedirs(W,exist_ok=True)
def one(a):
    k,(name,f,anchor,old,new)=a
    if old==new: return (k,name,'not a mutant')
    s=open(f'{SRC}/{f}').read()
    i=s.find(anchor)
    j=s.find(old,i) if i>=0 else -1
    if j<0: return (k,name,'NO MATCH')
    d=f'{W}/m{k}'
    if not os.path.isdir(d):
        shutil.copytree(SRC,d,ignore=shutil.ignore_patterns('target','upstream_reports','journal','data','.git'))
    # Bring an old copy up to date, and undo its mistake.
    for r,_,fs in os.walk(f'{SRC}/cudd/src'):
        for g in fs:
            a=os.path.join(r,g); b=d+a[len(SRC):]; os.makedirs(os.path.dirname(b),exist_ok=True)
            if not os.path.exists(b) or open(a,'rb').read()!=open(b,'rb').read(): shutil.copy(a,b)
    open(f'{d}/{f}','w').write(s[:j]+new+s[j+len(old):])
    try:
        p=subprocess.run(['cargo','test','-j2','-p','cudd-rs','--lib','core_spec::tests::random'],cwd=d,capture_output=True,text=True,timeout=200)
    except subprocess.TimeoutExpired: return (k,name,'killed: does not end')
    o=p.stdout+p.stderr
    if 'error: could not compile' in o: return (k,name,'BUILD ERROR '+[l for l in o.split('\n') if l.startswith('error')][0])
    if p.returncode==0: return (k,name,'SURVIVED')
    L=o.split('\n'); m=[L[i+1] for i,l in enumerate(L) if 'panicked at' in l and i+1<len(L)]
    return (k,name,'killed: '+(m[0] if m else '?')[:110])
sel=[int(x) for x in sys.argv[2:]] or range(len(M))
with ThreadPoolExecutor(17) as ex:
    for k,n,r in ex.map(one,[(k,M[k]) for k in sel]): print(f'{k:2} {n:52} {r}',flush=True)
