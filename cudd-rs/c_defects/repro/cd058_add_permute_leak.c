/* CD-058: cuddAddPermuteRecur returns NULL without releasing T and E when cuddUniqueInter fails
** (e.g. because it triggered a dynamic reordering); Cudd_addPermute then retries and succeeds,
** but the references taken on T and E are never given back. Cudd_addSwapVariables goes through
** the same function.
** C location: src_c/cudd/cuddCompose.c:1076-1077 (var = cuddUniqueInter(..); if (var == NULL) return(NULL);).
** Observation: after every DD is released, Cudd_CheckZeroRef must be 0.
*/
//@ build: plain
//@ expect: CD-058 REPRODUCED
#include "repro.h"
#include "cudd.h"

#define N 8
static unsigned long long s = 0x1234abcdULL;
static unsigned long long nxt(void) { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return s; }

/* Random function from a truth table, built with BDD operations only and converted to an ADD,
** so that ADD projection functions do not exist yet and cuddUniqueInter has to create them. */
static DdNode *build(DdManager *dd, int *t, int len, int k) {
    if (len == 1) return t[0] ? Cudd_ReadOne(dd) : Cudd_ReadLogicZero(dd);
    int lo[256], hi[256];
    for (int i = 0; i < len / 2; i++) { lo[i] = t[2 * i]; hi[i] = t[2 * i + 1]; }
    DdNode *e = build(dd, lo, len / 2, k + 1); Cudd_Ref(e);
    DdNode *th = build(dd, hi, len / 2, k + 1); Cudd_Ref(th);
    DdNode *r = Cudd_bddIte(dd, Cudd_bddIthVar(dd, k), th, e); Cudd_Ref(r);
    Cudd_RecursiveDeref(dd, th); Cudd_RecursiveDeref(dd, e); Cudd_Deref(r);
    return r;
}

static int run(int forced) {
    DdManager *dd = Cudd_Init(N, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    s = 0x1234abcdULL;
    if (forced) Cudd_AutodynEnable(dd, CUDD_REORDER_SIFT);
    unsigned reord = 0;
    for (int k = 0; k < 12; k++) {
        int t[256];
        for (int m = 0; m < 256; m++) t[m] = nxt() % 2;
        DdNode *b = build(dd, t, 256, 0); Cudd_Ref(b);
        DdNode *f = Cudd_BddToAdd(dd, b); Cudd_Ref(f);
        int x = nxt() % N, y = (x + 1 + nxt() % (N - 1)) % N;
        int perm[N]; for (int i = 0; i < N; i++) perm[i] = i;
        perm[x] = y; perm[y] = x;
        unsigned before = Cudd_ReadReorderings(dd);
        if (forced) Cudd_SetNextReordering(dd, 0);
        DdNode *g = Cudd_addPermute(dd, f, perm);
        reord += Cudd_ReadReorderings(dd) - before;
        if (forced) Cudd_SetNextReordering(dd, 1u << 30);
        Cudd_Ref(g);
        Cudd_RecursiveDeref(dd, g); Cudd_RecursiveDeref(dd, f); Cudd_RecursiveDeref(dd, b);
    }
    int z = Cudd_CheckZeroRef(dd);
    printf("%s: 12 Cudd_addPermute calls, %u reorderings inside them, Cudd_CheckZeroRef = %d (expected 0)\n",
           forced ? "reordering forced inside the call" : "no reordering", reord, z);
    Cudd_Quit(dd);
    return z;
}

int main(void) {
    int base = run(0), forced = run(1);
    cd_result("CD-058", base == 0 && forced > 0, "%d nodes still referenced after reorderings inside addPermute", forced);
    return 0;
}
