/* CD-063: cuddZddGetCofactors2 computes *f1 = cuddZddSubset1(..) and then *f0 = cuddZddSubset0(..)
** without referencing *f1 in between. When the second recursion finds the fresh (ref 0, not
** counted dead) *f1 node in the unique table it "reclaims" it (ref 0 -> 1, deadZ--), so the dead
** counter of the ZDD subtable drifts. Cudd_DebugCheck then reports the subtable, and after enough
** operations cuddGarbageCollect aborts with "dead count != deleted". Results are unchanged.
** Used by Cudd_zddDivide, Cudd_zddDivideF, Cudd_zddUnateProduct (and the failure path derefs an
** unreferenced *f1).
** C location: src_c/cudd/cuddZddFuncs.c:1444-1451 (cuddZddGetCofactors2).
*/
//@ build: plain
//@ timeout: 60
//@ expect: CD-063 REPRODUCED: DebugCheck
//@ expect: CD-063 REPRODUCED: abort
//@ expect: dead count != deleted
#include "repro.h"
#include "cudd.h"

static DdNode *fam(DdManager *dd, const unsigned *sets, int ns, int nz) {
    DdNode *f = Cudd_ReadZero(dd); Cudd_Ref(f);
    for (int k = 0; k < ns; k++) {
        DdNode *s = Cudd_ReadOne(dd); Cudd_Ref(s); /* the ZDD {{}} */
        for (int i = nz - 1; i >= 0; i--)
            if (sets[k] >> i & 1) { DdNode *t = Cudd_zddChange(dd, s, i); Cudd_Ref(t); Cudd_RecursiveDerefZdd(dd, s); s = t; }
        DdNode *u = Cudd_zddUnion(dd, f, s); Cudd_Ref(u); Cudd_RecursiveDerefZdd(dd, f); Cudd_RecursiveDerefZdd(dd, s); f = u;
    }
    return f;
}

static unsigned long long rs = 99;
static unsigned long long nxt(void) { rs ^= rs << 13; rs ^= rs >> 7; rs ^= rs << 17; return rs; }

static void loop(void *arg) {
    (void) arg;
    int nz = 8;
    DdManager *dd = Cudd_Init(0, nz, 256, 4096, 0);
    for (int k = 0; k < 40; k++) {
        unsigned fs[30], gs[3];
        for (int i = 0; i < 30; i++) fs[i] = nxt() % 256;
        for (int i = 0; i < 3; i++) gs[i] = nxt() % 256;
        DdNode *f = fam(dd, fs, 30, nz), *g = fam(dd, gs, 3, nz);
        DdNode *r = Cudd_zddDivide(dd, f, g); Cudd_Ref(r);
        Cudd_RecursiveDerefZdd(dd, r); Cudd_RecursiveDerefZdd(dd, f); Cudd_RecursiveDerefZdd(dd, g);
    }
    printf("40 Cudd_zddDivide calls finished\n");
}

int main(void) {
    /* Part 1 (spec reproducer): nz = 3, F = {{0},{0,1},{2},{1,2}}, G = {{1}}; quotient {{0},{2}}. */
    DdManager *dd = Cudd_Init(0, 3, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    unsigned F[4] = {1, 1 | 2, 4, 2 | 4}, G[1] = {2};
    DdNode *f = fam(dd, F, 4, 3), *g = fam(dd, G, 1, 3);
    printf("before: Cudd_DebugCheck = %d\n", Cudd_DebugCheck(dd));
    DdNode *q = Cudd_zddDivide(dd, f, g); Cudd_Ref(q);
    printf("quotient has %d sets (expected 2)\n", Cudd_zddCount(dd, q));
    fflush(stdout);
    int dc = Cudd_DebugCheck(dd);
    printf("after Cudd_zddDivide: Cudd_DebugCheck = %d (expected 0)\n", dc);
    cd_result("CD-063", dc != 0, "DebugCheck fails after one Cudd_zddDivide");
    /* Part 2: repeated divisions until garbage collection notices the drift. */
    cd_outcome o = repro_child(loop, NULL, 30);
    printf("40 random divisions in one manager: child %s (expected normal exit)\n", cd_describe(o));
    cd_result("CD-063", o.sig == SIGABRT, "abort in cuddGarbageCollect: %s", cd_describe(o));
    return 0;
}
