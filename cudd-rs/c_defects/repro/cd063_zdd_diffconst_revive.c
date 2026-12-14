/* CD-063: Cudd_zddDiffConst shares the computed table with cuddZddDiff. When the cached entry is a
** dead result of an earlier Cudd_zddDiff, cuddCacheLookup2Zdd revives it (cuddReclaimZdd) and
** Cudd_zddDiffConst returns it to a caller that only compares it (e.g. the C++ ZDD::operator<=)
** and never takes or releases a reference. The node's reference/dead bookkeeping is then
** inconsistent and the next garbage collection aborts ("dead count != deleted").
** C location: src_c/cudd/cuddZddSetop.c:235 (lookup shared with cuddZddDiff),
**             src_c/cudd/cuddCache.c:558-560 (reclaim of a dead cached result).
** Sequence: d = zddDiff(a, b); deref d; zddDiffConst(a, b); garbage collection.
*/
//@ build: plain
//@ expect: CD-063 REPRODUCED
//@ expect: dead count != deleted
#include "repro.h"
#include "cuddInt.h"

static DdNode *set(DdManager *dd, unsigned m, int nz) {
    DdNode *s = DD_ONE(dd); Cudd_Ref(s);
    for (int i = nz - 1; i >= 0; i--)
        if (m >> i & 1) { DdNode *t = Cudd_zddChange(dd, s, i); Cudd_Ref(t); Cudd_RecursiveDerefZdd(dd, s); s = t; }
    return s;
}

static void run(void *arg) {
    int with_diffconst = *(int *) arg;
    DdManager *dd = Cudd_Init(0, 4, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *s0 = set(dd, 1 | 4, 4), *s1 = set(dd, 2, 4);
    DdNode *a = Cudd_zddUnion(dd, s0, s1); Cudd_Ref(a);   /* {{0,2},{1}} */
    DdNode *b = s1;                                       /* {{1}} */
    DdNode *d = Cudd_zddDiff(dd, a, b); Cudd_Ref(d);       /* {{0,2}} (the same nodes as s0) */
    Cudd_RecursiveDerefZdd(dd, s0);                        /* d is now held only by us */
    Cudd_RecursiveDerefZdd(dd, d);                         /* d dead, still in the cache */
    if (with_diffconst) {
        DdNode *r = Cudd_zddDiffConst(dd, a, b);           /* revives d from the cache */
        printf("zddDiffConst(a, b) returned %s\n", r == DD_NON_CONSTANT ? "DD_NON_CONSTANT" : "a cached node");
    }
    fflush(stdout);
    int dc = Cudd_DebugCheck(dd);
    printf("Cudd_DebugCheck after zddDiffConst = %d\n", dc);
    fflush(stdout);
    cuddGarbageCollect(dd, 1);
    printf("garbage collection finished\n");
}

int main(void) {
    int no = 0, yes = 1;
    cd_outcome c = repro_child(run, &no, 20);
    printf("control without zddDiffConst: child %s\n", cd_describe(c));
    cd_outcome o = repro_child(run, &yes, 20);
    printf("with zddDiffConst: child %s (expected normal exit)\n", cd_describe(o));
    cd_result("CD-063", c.exited && c.code == 0 && o.sig == SIGABRT, "garbage collection after zddDiffConst: %s", cd_describe(o));
    return 0;
}
